pub use crate::chunks::{
    Chunk,
    LoadedChunk,
    ChunkStatus,
    CompressionFormat,
    heightmaps::{Heightmap, HeightmapType},
    sections::BlockState,
};
pub use metadata::{TimestampTable, ChunkTimestamp};
pub use data_version::DataVersion;


use std::io::{BufReader, Read, Seek, SeekFrom};

use crate::{
    error::ChunkLoadError,
    metadata::{LocationTable},
};

pub mod chunks;
pub mod error;
pub mod metadata;
mod data_version;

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

    /// Read the selected chunk's data. Note that this only loads and parses the chunk's NBT data.
    /// 
    /// Errors with [`ChunkLoadError::CoordinatesOutOfBounds`] if the arguments are out of bounds.
    /// 
    /// If you need access to the block and subchunk data, use [`LoadedChunk`].
    pub fn get_chunk(&mut self, chunk_x: u8, chunk_z: u8) -> Result<Chunk, ChunkLoadError> {
        let location = self.location_table.get_entry(chunk_x, chunk_z)
            .ok_or(ChunkLoadError::CoordinatesOutOfBounds)?;

        if location.is_empty() {
            return Err(ChunkLoadError::ChunkDoesNotExist);
        }
        let (seek, size) = location.to_offset_form();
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
    ) -> ChunkIterator<'_, R> {
        ChunkIterator::new(
            self,
            0,
            0,
        )
    }
}
impl<R: Read + Seek> AsRef<TimestampTable> for RegionFileReader<R> {
    fn as_ref(&self) -> &TimestampTable {
        self.get_timestamps()
    }
}

/// Gets the index of a chunk by its chunk coordinates
/// if they are in bounds.
fn try_get_chunk_index(chunk_x: u8, chunk_z: u8) -> Option<usize> {
    if chunk_x < CHUNKS_PER_AXIS && chunk_z < CHUNKS_PER_AXIS {
        Some(chunk_z as usize * 32 + chunk_x as usize)
    } else {
        None
    }
}

/// Iterator over all chunks in a region file in x-first, z-second order.
pub struct ChunkIterator<'a, R: Read + Seek> {
    x: u8,
    x_end: u8,
    z: u8,
    z_end: u8,
    reader: &'a mut RegionFileReader<R>,
}
impl<'a, R: Read + Seek> ChunkIterator<'a, R> {
    fn new(reader: &'a mut RegionFileReader<R>, x: u8, z: u8) -> Self {
        Self {
            x,
            x_end: CHUNKS_PER_AXIS,
            z,
            z_end: CHUNKS_PER_AXIS,
            reader
        }
    }

    /// Set the current position of the iterator.
    /// 
    /// If the chunk input is out of bounds
    /// or would seek past the end of the iterator,
    /// the iterator position remains unchanged
    /// and an [`Err`] is returned.
    pub fn seek(&mut self, chunk_x: u8, chunk_z: u8) -> Result<(), ()> {
        try_get_chunk_index(chunk_x, chunk_z).ok_or(())?;
        if chunk_z < self.z_end || chunk_x < self.x_end {
            return Err(());
        }
        self.x = chunk_x;
        self.z = chunk_z;
        Ok(())
    }

    /// Resets the iterator to its initial state.
    pub fn reset(&'a mut self) {
        *self = self.reader.get_chunks();
    }

    fn has_next(&self) -> bool {
        self.x < self.x_end && self.z < self.z_end
    }
}
impl<'a, R: Read + Seek> Iterator for ChunkIterator<'a, R> {
    type Item = ([u8; 2], Result<Chunk, ChunkLoadError>);

    fn next(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }
        Some((
            [self.x, self.z],
            self.reader.get_chunk(self.x, self.z)
                .inspect(|_| {
                    self.x += 1;
                    if self.x >= CHUNKS_PER_AXIS {
                        self.x = 0;
                        self.z += 1;
                    }
                })
                .inspect_err(|e| match e {
                    &ChunkLoadError::CoordinatesOutOfBounds => panic!("Position of ChunkIterator should always be in bounds"),
                    _ => { }
                })
        ))
    }
}
// TODO: Test this a lot
//  Might be a good subject for trying out fuzzers.
//  Random input would just be a sequence of `next` vs `next_back` calls (basically a sequence of bools)
impl<'a, R: Read + Seek> DoubleEndedIterator for ChunkIterator<'a, R> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }
        let (x, z) = self.x_end.checked_sub(1)
            .map(|x| (x, self.z_end))
            .unwrap_or_else(|| (CHUNKS_PER_AXIS, self.z_end - 1))
            ;
        self.x_end = x;
        self.z_end = z;
        Some((
            [x, z],
            self.reader.get_chunk(x, z)
                .inspect_err(|e| match e {
                    &ChunkLoadError::CoordinatesOutOfBounds => panic!("Position of ChunkIterator (end) should always be in bounds"),
                    _ => { }
                })
        ))
    }
}
