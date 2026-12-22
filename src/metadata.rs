use std::{
    io::Read,
    ops::{Deref, Index},
};

use crate::{ENTRY_SIZE, LOCATION_SIZE_FACTOR, TABLE_SIZE, check_chunk_coordinate_bounds, get_chunk_index};

#[derive(Debug)]
pub(crate) struct LocationTableEntry {
    // position within the file (starting at 0) in 4096 bytes
    position: u32,
    // size in 4096 bytes
    size: u8,
}
impl LocationTableEntry {
    /// Read the entry from bytes
    fn from_bytes(bytes: &[u8]) -> Self {
        LocationTableEntry {
            position: u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]),
            size: bytes[3],
        }
    }

    /// Whether the table entry marks that the chunk does not exist.
    // TODO: Use this at that spot where we test for .size == 0.
    pub fn is_empty(&self) -> bool {
        self.position == 0 && self.size == 0
    }

    /// Converts this entry into the offset form.
    /// This means the first value is the offset within the file in bytes,
    /// and the second is the size of the chunk in bytes (rounded up to the nearest factor of 4096)
    pub(crate) fn to_offset_form(&self) -> (u64, usize) {
        (
            self.position as u64 * LOCATION_SIZE_FACTOR as u64,
            self.size as usize * LOCATION_SIZE_FACTOR,
        )
    }
}

pub(crate) struct LocationTable {
    internal: Vec<LocationTableEntry>,
}
impl LocationTable {
    /// Read the location table 
    pub(crate) fn read<R: Read>(reader: &mut R) -> std::io::Result<Self> {
        let mut buf = [0u8; TABLE_SIZE * ENTRY_SIZE];
        reader.read_exact(&mut buf)?;

        // Not all that happy with using a Vec here (array could work to, because constant-tiem size)
        // but I can't really work safely with uninitialised arrays in Rust :(
        // TODO: Consider using one of the std::array functions to create this as a Box<[LocationTableEntry; TABLE_SIZE]> instead.
        let mut location_table = Vec::with_capacity(TABLE_SIZE);
        for i in 0..TABLE_SIZE {
            let pos = i * 4;
            location_table.push(LocationTableEntry::from_bytes(&buf[pos..pos + 4]))
        }
        Ok(LocationTable {
            internal: location_table,
        })
    }
}
impl Index<usize> for LocationTable {
    type Output = LocationTableEntry;

    fn index(&self, index: usize) -> &Self::Output {
        &self.internal[index]
    }
}

pub type ChunkTimestamp = i32;

/// Table of [TODO: latest modification or creation?] times for each chunk.
pub struct TimestampTable {
    internal: Vec<ChunkTimestamp>,
}
impl TimestampTable {
    /// Read this table from a file, returning an [`std::io::Error`] on failure.
    pub(crate) fn read<R: Read>(reader: &mut R) -> std::io::Result<Self> {
        let mut buf = [0u8; TABLE_SIZE * ENTRY_SIZE];
        reader.read_exact(&mut buf)?;
        // TODO: Consider using one of the std::array functions to create this as a Box<[LocationTableEntry; TABLE_SIZE]> instead.
        let mut timestamp_table = Vec::with_capacity(TABLE_SIZE);
        for raw_timestamp in buf.as_chunks::<ENTRY_SIZE>().0 {
            timestamp_table.push(ChunkTimestamp::from_be_bytes(*raw_timestamp))
        }
        Ok(TimestampTable {
            internal: timestamp_table,
        })
    }

    /// Get the timestamp for a given chunk.
    /// 
    /// Returns [`None`] if the given chunk coordinates are out of bounds.
    pub fn get_timestamp(&self, chunk_x: u8, chunk_z: u8) -> Option<ChunkTimestamp> {
        if check_chunk_coordinate_bounds(chunk_x, chunk_z) {
            None
        } else {
            Some(self.internal[get_chunk_index(chunk_x, chunk_z)])
        }
    }
}
impl Index<usize> for TimestampTable {
    type Output = ChunkTimestamp;

    fn index(&self, index: usize) -> &Self::Output {
        &self.internal[index]
    }
}
impl From<TimestampTable> for Vec<ChunkTimestamp> {
    fn from(value: TimestampTable) -> Self {
        value.internal
    }
}
impl AsRef<Vec<ChunkTimestamp>> for TimestampTable {
    fn as_ref(&self) -> &Vec<ChunkTimestamp> {
        self.deref()
    }
}
impl Deref for TimestampTable {
    type Target = Vec<ChunkTimestamp>;

    fn deref(&self) -> &Self::Target {
        &self.internal
    }
}
