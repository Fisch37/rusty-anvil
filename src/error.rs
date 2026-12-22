use std::{error::Error, fmt::Display};
// this import is used for the docstring.
#[allow(unused_imports)]
use crate::ChunkStatus;

/// Collection of all errors that may occur while loading a chunk.
#[derive(Debug)]
#[non_exhaustive]
pub enum ChunkLoadError {
    /// Used when the user requests a chunk of a specific index, but that section index is out of bounds.
    MissingSection,
    /// Used when a given section exists, but holds no data.
    EmptySection,
    /// General purpose error indicating that a given action failed because the chunk has an invalid format
    MalformedChunk(String),
    /// Indicates that the targeted chunk could be present in a region file, but has never been generated whatsoever.
    /// 
    /// Note that this is different from a chunk having started generating, but never completing the first generation step.
    /// Such chunks are instead marked with [`ChunkStatus::Empty`].
    ChunkDoesNotExist,
    /// Used when a passed coordinate argument is out of bounds.
    CoordinatesOutOfBounds,
    /// An I/O error occurred while trying to read from the file.
    IOError(std::io::Error),
    /// The chunk exists, but its data is compressed with an unsupported format (such as format 127: custom)
    /// and thus unreadable.
    /// 
    /// Note that it is technically possible for multiple chunks in the same file use distinct compression algorithms.
    UnknownCompressionFormat(u8),
    /// The chunk data is theoretically readable, but its NBT is invalid.
    MalformedNbt(crab_nbt::error::Error),
}
impl From<std::io::Error> for ChunkLoadError {
    fn from(value: std::io::Error) -> Self {
        ChunkLoadError::IOError(value)
    }
}
impl From<crab_nbt::error::Error> for ChunkLoadError {
    fn from(value: crab_nbt::error::Error) -> Self {
        ChunkLoadError::MalformedNbt(value)
    }
}
impl Display for ChunkLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}
impl Error for ChunkLoadError {}

pub(crate) fn malformed_chunk_str(error: &str) -> impl Fn() -> ChunkLoadError {
    || ChunkLoadError::MalformedChunk(error.to_owned())
}
