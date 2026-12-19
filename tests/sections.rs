use std::io::{Cursor, Read, Seek};

use rusty_anvil::{RegionFileReader, error::ChunkLoadError};

fn load_region(bytes: &[u8]) -> RegionFileReader<impl Read + Seek> {
    RegionFileReader::create(Cursor::new(
        bytes,
    )).unwrap()
}

#[test]
fn can_load() {
    let mut reader = load_region(include_bytes!("data/superflat-colored.mca"));
    let chunk = reader.get_chunk(0, 31).unwrap();

    let subchunk = chunk.get_subchunk(1).unwrap();
    for ([x, y, z], block) in (&subchunk.blocks).into_iter().with_coordinates() {
        let b2 = subchunk.blocks.get_block(x, y, z);
        assert_eq!(
            block, b2,
            "{x},{y},{z} failed to match with iterator. {block}!={b2}"
        )
    }
}

#[test]
fn test_every_block() {
    let mut reader = load_region(include_bytes!("data/complex-terrain.mca"));
    let chunk = reader.get_chunk(11, 12).unwrap();

    for subchunk in chunk.get_subchunks().unwrap() {
        let subchunk = subchunk.unwrap();
        for x in 0..16u8 {
            for y in 0..16u8 {
                for z in 0..16u8 {
                    subchunk.blocks.get_block(x, y, z);
                }
            }
        }
    }
}

#[test]
fn eof_before_size() {
    let mut reader = load_region(include_bytes!("data/surprise-eof.mca"));
    let _chunk = reader.get_chunk(19, 31).unwrap();
}

#[test]
fn load_empty_sections() {
    let mut reader = load_region(include_bytes!("data/empty-section.mca"));
    for (coord, chunk) in reader.get_chunks() {
        let chunk = match chunk {
            Ok(x) => x,
            Err(ChunkLoadError::ChunkDoesNotExist) => continue,
            Err(e) => panic!("Failed to load chunk {coord:?}: {e}")
        };
        for subchunk in chunk.get_subchunks().unwrap() {
            if let Err(e) = subchunk {
                panic!("Failed to load subchunk for {coord:?}: {e}")
            }
        }
    }
}