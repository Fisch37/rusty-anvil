use std::fmt::Display;

use crab_nbt::{NbtCompound, NbtTag};

use crate::chunks::iterators::BlockIter;
use crate::chunks::utils::{calculate_bits_per_block, get_index_offset_form, unpack_value};
use crate::error::{ChunkLoadError, malformed_chunk_str};

static EMPTY_VEC_I64: Vec<i64> = Vec::new();
static EMPTY_VEC_BLOCK_PROPERTIES: Vec<(String, NbtTag)> = Vec::new();

/// A loaded version of a subchunk,
/// providing access to its block structure.
#[derive(Debug)]
pub struct ChunkSection<'a> {
    pub y: i8,
    pub blocks: SectionBlocks<'a>,
}
impl<'a> ChunkSection<'a> {
    pub(crate) fn new(compound: &'a NbtCompound) -> Result<Self, ChunkLoadError> {
        Ok(Self {
            y: compound
                .get_byte("Y")
                .ok_or_else(malformed_chunk_str("Section missing Y value"))?,
            blocks: SectionBlocks::new(compound.get_compound("block_states").ok_or(ChunkLoadError::EmptySection)?)?,
        })
    }

    pub(crate) fn from_tag(tag: &'a NbtTag) -> Result<Self, ChunkLoadError> {
        tag.extract_compound()
            .ok_or_else(malformed_chunk_str("Chunk section is not a compound"))
            .and_then(ChunkSection::new)
    }
}

/// An accessor for block data contained in a subchunk.
#[derive(Debug)]
pub struct SectionBlocks<'a> {
    pub(super) palette: Vec<BlockState<'a>>,
    pub(super) data: &'a Vec<i64>,
}
impl<'a> SectionBlocks<'a> {
    fn new(compound: &'a NbtCompound) -> Result<Self, ChunkLoadError> {
        let palette = match compound.get_list("palette") {
            None => Vec::new(),
            Some(palette_raw) => {
                let mut palette = Vec::with_capacity(palette_raw.len());
                for raw in palette_raw {
                    let compound = raw
                        .extract_compound()
                        .ok_or_else(malformed_chunk_str("Palette entry is not a compound"))?;
                    palette.push(BlockState::new(compound).ok_or_else(malformed_chunk_str(
                        "Palette entry is not a valid block state",
                    ))?)
                }
                palette
            }
        };
        Ok(Self {
            palette,
            data: compound.get_long_array("data").unwrap_or(&EMPTY_VEC_I64),
        })
    }

    pub fn get_palette(&self) -> &Vec<BlockState<'a>> {
        &self.palette
    }

    /// Get a block in this subchunk
    pub fn get_block(&'a self, x: u8, y: u8, z: u8) -> &'a BlockState<'a> {
        assert!(x < 16, "x too large");
        assert!(y < 16, "y too large");
        assert!(z < 16, "z too large");
        if self.palette.len() == 1 {
            return &self.palette[0]
        }

        let i: u16 = x as u16 + 16 * (z as u16) + 16 * 16 * (y as u16);
        let bpb = calculate_bits_per_block(&self.palette);
        let (index, offset) = get_index_offset_form(i, bpb, i64::BITS as u8);
        let palette_index = unpack_value(self.data[index], offset, bpb) as usize;
        &self.palette[palette_index]
    }
}
impl<'a> IntoIterator for &'a SectionBlocks<'a> {
    type Item = &'a BlockState<'a>;
    type IntoIter = BlockIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        BlockIter::new(self)
    }
}

/// The state of a block, in borrowed form.
#[derive(Debug, PartialEq)]
pub struct BlockState<'a> {
    /// The namespaced id of the Block
    pub name: &'a String,
    /// A list of block state properties. Empty, if no properties exist
    pub properties: &'a Vec<(String, NbtTag)>,
}
impl<'a> BlockState<'a> {
    fn new(compound: &'a NbtCompound) -> Option<Self> {
        let name = compound.get_string("Name")?;
        let properties = compound
            .get_compound("Properties")
            .map(|x| &x.child_tags)
            .unwrap_or(&EMPTY_VEC_BLOCK_PROPERTIES);
        Some(BlockState { name, properties })
    }
}
/// Serializes the block state into its Minecraft text form.
/// Roughly results in `<id>[(<property>=<state>),*]`.
impl<'a> Display for BlockState<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)?;
        if !self.properties.is_empty() {
            write!(f, "[")?;
            for (name, value) in self.properties {
                write!(f, "{}={:?}", name, value)?;
            }
            write!(f, "]")?;
        }
        Ok(())
    }
}
