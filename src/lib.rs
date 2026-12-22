pub use crate::chunks::{
    Chunk,
    LoadedChunk,
    ChunkStatus,
    CompressionFormat,
    heightmaps::{Heightmap, HeightmapType},
    sections::BlockState,
};
pub use metadata::{TimestampTable, ChunkTimestamp};


use std::io::{BufReader, Read, Seek, SeekFrom};

use crate::{
    error::ChunkLoadError,
    metadata::{LocationTable},
};

pub mod chunks;
pub mod error;
pub mod metadata;

/// TODO: Purpose?
const TABLE_SIZE: usize = 1024;
/// TODO: Purpose? (suspect already but must confirm)
const ENTRY_SIZE: usize = 4;
const BLOCK_SIZE: usize = TABLE_SIZE * ENTRY_SIZE;
// These ones are pretty clear.
const LOCATION_SIZE_FACTOR: usize = 4096;
const CHUNKS_PER_AXIS: u8 = 32;

/// Entrypoint for working with region files.
/// Holds a reader for a single region file
/// and its location as well as timestamp table.
/// 
/// Accessing either of those tables is a zero-cost action,
/// but accessing the data of a chunk may require file I/O.
pub struct RegionFileReader<R: Read + Seek> {
    reader: BufReader<R>,
    location_table: LocationTable,
    timestamp_table: TimestampTable,
}
impl<R: Read + Seek> RegionFileReader<R> {
    /// Creates a new reader, wrapping the passed... reader.
    /// 
    /// Note that the reader is buffered internally
    /// so no external buffer should be needed.
    /// 
    /// Returns a [`std::io::Error`] if loading either the location table or the timestamp table failed.
    pub fn create(mut reader: R) -> std::io::Result<Self> {
        reader.seek(SeekFrom::Start(0))?;
        Ok(RegionFileReader {
            location_table: LocationTable::read(&mut reader)?,
            timestamp_table: TimestampTable::read(&mut reader)?,
            // order is weird because of mutable borrows above
            reader: BufReader::with_capacity(BLOCK_SIZE, reader),
        })
    }

    /// Get an immutable reference to the [`TimestampTable`] of this region file.
    pub fn get_timestamps(&self) -> &TimestampTable {
        &self.timestamp_table
    }

    /// Get the timestamp for a given chunk.
    /// 
    /// Note that this does not check its bounds on neither `chunk_x` nor `chunk_z`
    /// so [`None`] is only returned, when the calculated chunk index is out of bounds.
    pub fn get_timestamp(&self, chunk_x: u8, chunk_z: u8) -> Option<ChunkTimestamp> {
        self.get_timestamps()
            .as_ref()
            .get(get_chunk_index(chunk_x, chunk_z))
            .copied()
    }

    /// Read the selected chunk's data. Note that this only loads and parses the chunk's NBT data.
    /// 
    /// If you need access to the block and subchunk data, use [`LoadedChunk`].
    pub fn get_chunk(&mut self, chunk_x: u8, chunk_z: u8) -> Result<Chunk, ChunkLoadError> {
        let location = &self.location_table[get_chunk_index(chunk_x, chunk_z)];

        let (seek, size) = location.to_offset_form();
        if size == 0 {
            return Err(ChunkLoadError::ChunkDoesNotExist);
        }
        self.reader.seek(SeekFrom::Start(seek))?;
        let mut buf = vec![0u8; size];
        self.reader.read(&mut buf)?;

        Chunk::read(&buf)
    }

    /// Returns an iterator over the chunks iterating in x first, then z order starting from [0, 0].
    /// 
    /// The iterator also returns the coordinates of each chunk in `[x, z]` format.
    pub fn get_chunks(
        &mut self,
    ) -> impl Iterator<Item = ([u8; 2], Result<Chunk, ChunkLoadError>)> {
        ChunkIterator {
            x: 0,
            z: 0,
            reader: self,
        }
    }
}

fn get_chunk_index(chunk_x: u8, chunk_z: u8) -> usize {
    chunk_z as usize * 32 + chunk_x as usize
}

/// Iterator over all chunks in a region file in x-first, z-second order.
pub(crate) struct ChunkIterator<'a, R: Read + Seek> {
    x: u8,
    z: u8,
    reader: &'a mut RegionFileReader<R>,
}
impl<'a, R: Read + Seek> Iterator for ChunkIterator<'a, R> {
    type Item = ([u8; 2], Result<Chunk, ChunkLoadError>);

    fn next(&mut self) -> Option<Self::Item> {
        let result = if self.z >= CHUNKS_PER_AXIS {
            None
        } else {
            Some((
                [self.x, self.z],
                if self.reader.get_timestamp(self.x, self.z).unwrap() == 0 {
                    Err(ChunkLoadError::ChunkDoesNotExist)
                } else {
                    self.reader.get_chunk(self.x, self.z)
                },
            ))
        };
        self.x += 1;
        if self.x >= CHUNKS_PER_AXIS {
            self.x = 0;
            self.z += 1;
        }
        result
    }
}
