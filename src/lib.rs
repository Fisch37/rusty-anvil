pub use crate::chunks::{
    Chunk,
    LoadedChunk,
    ChunkStatus,
    CompressionFormat,
    heightmaps::{Heightmap, HeightmapType},
    sections::BlockState,
};
pub use metadata::{TimestampTable, ChunkTimestamp};


use std::io::{Read, Seek, SeekFrom};

use crate::{
    error::ChunkLoadError,
    metadata::{LocationTable},
};

pub mod chunks;
pub mod error;
pub mod metadata;

const TABLE_SIZE: usize = 1024;
const ENTRY_SIZE: usize = 4;
const LOCATION_SIZE_FACTOR: usize = 4096;
const CHUNKS_PER_AXIS: u8 = 32;

pub struct RegionFileReader<R: Read + Seek> {
    reader: R,
    location_table: LocationTable,
    timestamp_table: TimestampTable,
}
impl<R: Read + Seek> RegionFileReader<R> {
    pub fn create(mut reader: R) -> std::io::Result<Self> {
        reader.seek(SeekFrom::Start(0))?;
        Ok(RegionFileReader {
            location_table: LocationTable::read(&mut reader)?,
            timestamp_table: TimestampTable::read(&mut reader)?,
            reader, // order is weird because of mutable borrows above
        })
    }

    pub fn get_timestamps(&self) -> &TimestampTable {
        &self.timestamp_table
    }

    pub fn get_timestamp(&self, chunk_x: u8, chunk_z: u8) -> Option<ChunkTimestamp> {
        self.get_timestamps()
            .as_ref()
            .get(get_chunk_index(chunk_x, chunk_z))
            .copied()
    }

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

pub struct ChunkIterator<'a, R: Read + Seek> {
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
