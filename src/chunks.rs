use std::io::Read;

use bytes::{Buf, Bytes};
use crab_nbt::{Nbt, NbtTag};
use enum_utils::TryFromRepr;
use flate2::bufread::{GzDecoder, ZlibDecoder};

use crate::chunks::heightmaps::{Heightmap, HeightmapType};
use crate::chunks::sections::{BlockState, ChunkSection};
use crate::error::ChunkLoadError::*;
use crate::error::{ChunkLoadError, malformed_chunk_str};

pub mod heightmaps;
pub mod iterators;
pub mod sections;
mod utils;

const CHUNK_HEIGHT: i16 = 16;

/// A supported compression format.
#[derive(Debug, TryFromRepr)]
#[repr(u8)]
#[non_exhaustive]
pub enum CompressionFormat {
    Gzip = 1,
    Zlib = 2,
    Uncompressed = 3,
    Lz4 = 4,
    // There could be Custom = 127 here, but we couldn't support it anyway
}

/// The generation progress of this chunk.
/// 
/// TODO: Check what guarantees different stages of ChunkStatus make regarding its Nbt structure.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChunkStatus {
    Empty,
    StructureStarts,
    StructureReferences,
    Biomes,
    Noise,
    Surface,
    Carvers,
    LiquidCarvers,
    Features,
    Light,
    InitializeLight,
    Spawn,
    Full,
}
impl ChunkStatus {
    pub const VARIANTS: &[ChunkStatus] = &[
        Self::Empty,
        Self::StructureStarts,
        Self::StructureReferences,
        Self::Biomes,
        Self::Noise,
        Self::Surface,
        Self::Carvers,
        Self::LiquidCarvers,
        Self::Features,
        Self::Light,
        Self::InitializeLight,
        Self::Spawn,
        Self::Full
    ];
}
impl TryFrom<&str> for ChunkStatus {
    type Error = ChunkLoadError;

    /// Parse a namespaced id into the given chunk status.
    /// 
    /// Tolerates a namespace-less id equivalent.
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Ok(match value.strip_prefix("minecraft:").unwrap_or(value) {
            "empty" => ChunkStatus::Empty,
            "structure_starts" => ChunkStatus::StructureStarts,
            "structure_references" => ChunkStatus::StructureReferences,
            "biomes" => ChunkStatus::Biomes,
            "noise" => ChunkStatus::Noise,
            "surface" => ChunkStatus::Surface,
            "carvers" => ChunkStatus::Carvers,
            "liquid_carvers" => ChunkStatus::LiquidCarvers,
            "features" => ChunkStatus::Features,
            "light" => ChunkStatus::Light,
            "initialize_light" => ChunkStatus::InitializeLight,
            "spawn" => ChunkStatus::Spawn,
            "full" => ChunkStatus::Full,
            s => return Err(MalformedChunk(format!("Chunk has unexpected status {s})"))),
        })
    }
}

const HEIGHTMAPS_KEY: &str = "Heightmaps";
const STATUS_KEY: &str = "Status";

/// Stores an uncompressed version of the raw chunk data
/// and provides access to various chunk properties.
#[derive(Debug)]
pub struct Chunk {
    pub status: ChunkStatus,
    pub data: Nbt,
}
impl Chunk {
    /// Reads chunk data from its compressed region file format.
    /// 
    /// Also asserts that the read chunk has a heightmap.
    pub(crate) fn read(buf: &[u8]) -> Result<Self, ChunkLoadError> {
        let size = buf
            .get(0..4)
            .ok_or_else(malformed_chunk_str(
                "Header is too short, should be 4 bytes",
            ))?
            .try_into()
            .map(|b| u32::from_be_bytes(b) - 1)
            .unwrap(); // converting this &[u8] into a [u8;4] will never fail
        let compression_format = buf
            .get(4)
            .ok_or_else(malformed_chunk_str("Chunk is too short for header (len<5)"))
            .map(|x| CompressionFormat::try_from(*x))?
            .map_err(|_| ChunkLoadError::UnknownCompressionFormat(buf[4]))?;

        let mut decompressed: Box<dyn Buf>;
        {
            let compressed = &buf[5..((size + 5) as usize)];
            // FIXME: I am reasonably sure this should be a compilation error since CompressionFormat is non-exhaustive.
            decompressed = match compression_format {
                // FIXME: Gzip & Zlib decoders constantly reallocate vec
                //  (It appears the implementation is slightly stupid)
                CompressionFormat::Gzip => {
                    let mut vec = Vec::new();
                    GzDecoder::new(compressed).read_to_end(&mut vec)?;
                    Box::new(Bytes::from(vec))
                }
                CompressionFormat::Zlib => {
                    let mut vec = Vec::new();
                    ZlibDecoder::new(compressed).read_to_end(&mut vec)?;
                    Box::new(Bytes::from(vec))
                }
                CompressionFormat::Lz4 => {
                    let mut vec = Vec::new();
                    lz4::Decoder::new(compressed)?.read_to_end(&mut vec)?;
                    Box::new(Bytes::from(vec))
                }
                CompressionFormat::Uncompressed => Box::new(compressed),
            };
        }
        let nbt = Nbt::read(&mut decompressed)?;
        // This is not a nice way to do it and fails various safetys.
        //  However: I don't care (right now)
        // FIXME: Don't.
        let _ = nbt
            .get_compound(HEIGHTMAPS_KEY)
            .ok_or_else(malformed_chunk_str("Chunk has no heightmaps"))?;
        Ok(Chunk {
            status: nbt
                .get_string(STATUS_KEY)
                .ok_or_else(malformed_chunk_str("Chunk has no status"))?
                .as_str()
                .try_into()?,
            data: nbt,
        })
    }

    /// Eagerly load all [`ChunkSection`]s.
    /// 
    // That's it. Were you expecting anything more?
    pub fn load(&'_ self) -> Result<LoadedChunk<'_>, ChunkLoadError> {
        let it = self.get_subchunks()?;
        let mut sections = Vec::with_capacity(it.size_hint().1.unwrap_or(it.size_hint().0));
        for s in it {
            sections.push(s?);
        }
        Ok(LoadedChunk { sections })
    }

    /// Get an iterator over all [`ChunkSection`]s in order of their appearance,
    /// skipping any that have a y-value of less than the chunk's `yPos`.
    // Such subchunks happen sometimes for whatever reason and in my experience are usually empty.
    // However it might be prudent to investigate the possibility of a different behaviour in the future.
    pub fn get_subchunks(&self) -> Result<SectionIterator<impl Iterator<Item = &NbtTag>>, ChunkLoadError> {
        let lowest_y = self.data.get_int("yPos").map(|x| x as i8);
        self.get_sections().map(|sections| SectionIterator {
            // FIXME: LoadedChunks drop some impossible subchunks silently
            //  This is a patch to fix some chunks with a y=-5 section failing to parse.
            //  If this library develops into a full MC-anvil manipulator, this is probably bad.
            section_tags: sections.iter()
                .skip_while(move |&x|
                    x.extract_compound().is_some_and(|c|
                        c.get_byte("Y").is_some_and(|test_y| 
                            lowest_y.as_ref().is_some_and(|&y| test_y < y)
                        )
                    )
                )
        })
    }

    /// Get a subchunk located at the current index. 
    /// 
    /// Since there is no guarantee for the order or starting subchunk,
    /// it is often better to use [`Self::load`] instead.
    pub fn get_subchunk(&self, index: usize) -> Result<ChunkSection<'_>, ChunkLoadError> {
        parse_chunk_section(self.get_sections()?.get(index).ok_or(MissingSection)?)
    }

    /// Gets a list of all raw section data.
    fn get_sections(&self) -> Result<&Vec<NbtTag>, ChunkLoadError> {
        self.data
            .get_list("sections")
            .ok_or_else(malformed_chunk_str("Chunk has no sections list object"))
    }

    /// Get a view of a heightmap of this chunk, if it exists.
    pub fn get_heightmap(&self, heightmap: HeightmapType) -> Option<Heightmap<'_>> {
        self.data
            .get_compound(HEIGHTMAPS_KEY)
            .unwrap()
            .get_long_array(heightmap.get_identifier())
            .map(Heightmap::new)
    }
}

fn parse_chunk_section<'a>(tag: &'a NbtTag) -> Result<ChunkSection<'a>, ChunkLoadError> {
    tag.extract_compound()
        .ok_or_else(malformed_chunk_str("Chunk section is not a compound"))
        .and_then(ChunkSection::new)
}

/// Iterates through the given raw section data and parses it
pub struct SectionIterator<I> {
    section_tags: I,
}
impl<'a, I> Iterator for SectionIterator<I>
    where I: Iterator<Item = &'a NbtTag>
{
    type Item = Result<ChunkSection<'a>, ChunkLoadError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.section_tags.next().map(parse_chunk_section)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.section_tags.size_hint()
    }
}
impl<'a, I> ExactSizeIterator for SectionIterator<I>
    where I: Iterator<Item = &'a NbtTag> + ExactSizeIterator
{
    fn len(&self) -> usize {
        self.section_tags.len()
    }
}

/// A parsed version of a chunk's subchunk data.
/// 
/// Allows accessing the contained block data,
/// but not modifying it.
// Yet.
pub struct LoadedChunk<'a> {
    sections: Vec<ChunkSection<'a>>,
}
impl<'a> LoadedChunk<'a> {
    pub fn get_block(&'a self, x: u8, y: i16, z: u8) -> Option<&'a BlockState<'a>> {
        // FIXME: This code assumes that the contained chunk sections are ordered.
        //  This is not guaranteed to be the case.
        let lowest_y = self.sections[0].y as i16 * CHUNK_HEIGHT;
        let target_section: usize = ((y - lowest_y) / CHUNK_HEIGHT).try_into().ok()?;
        let target_section = self.sections.get(target_section)?;
        let chunk_relative_y: u8 = (y - (target_section.y as i16 * CHUNK_HEIGHT))
            .try_into().expect("mathematical error in rusty-anvil: Failed to convert y coordinate into chunk-relative y");
        Some(target_section.blocks.get_block(x, chunk_relative_y, z))
    }
}
