use crate::{DataVersion, chunks::{SUBCHUNK_SIZE, utils::{get_index_offset_form, unpack_value}}};

const BITS_PER_VALUE: u8 = 9;

/// The different types of heightmaps that may exist in a chunk.
#[non_exhaustive]
pub enum HeightmapType {
    MotionBlocking,
    MotionBlockingNoLeaves,
    OceanFloor,
    WorldSurface,
}
impl HeightmapType {
    pub fn get_identifier(&self) -> &'static str {
        match self {
            HeightmapType::MotionBlocking => "MOTION_BLOCKING",
            HeightmapType::MotionBlockingNoLeaves => "MOTION_BLOCKING_NO_LEAVES",
            HeightmapType::OceanFloor => "OCEAN_FLOOR",
            HeightmapType::WorldSurface => "WORLD_SURFACE",
        }
    }
}

/// A heightmap in borrowed form
#[derive(Clone, Copy)]
pub struct Heightmap<'a> {
    data_version: DataVersion,
    data: &'a Vec<i64>,
}
impl<'a> Heightmap<'a> {
    /// Create a new heightmap from a packed format.
    /// See the [chunk data format](https://minecraft.wiki/w/Chunk_format) for more.
    pub fn new(data_version: DataVersion, data: &'a Vec<i64>) -> Self {
        Heightmap { data_version, data }
    }

    /// Returns the distance from the world floor at the relative xz position in a chunk.
    pub fn get_raw(&self, x: u8, z: u8) -> Option<u16> {
        if !(x < 16 && z < 16) {
            return None
        }
        let i = x as u16 + (z as u16) * 16;
        let (index, offset) = get_index_offset_form(i, BITS_PER_VALUE, i64::BITS as u8);
        Some(
            unpack_value(self.data[index], offset, BITS_PER_VALUE).try_into().unwrap()
        )
    }

    /// Returns the logical y-height at the relative xz position in a chunk.
    /// 
    /// If you need the distance from the world floor, use [`Heightmap::get_raw`] instead.
    pub fn get(&self, x: u8, z: u8) -> Option<i16> {
        self.get_raw(x, z)
            .map(|x| x as i16 + self.data_version.heightmap_offset())
    }

    /// Returns an iterator over this heightmap in x first, z second order.
    pub fn iter(&self) -> HeightmapIterator<'_, i16> {
        HeightmapIterator::new(self, Heightmap::get)
    }

    /// Returns an iterator over this heightmap in x first, z second order.
    /// 
    /// This iterator returns the raw height from the world floor.
    pub fn iter_raw(&self) -> HeightmapIterator<'_, u16> {
        HeightmapIterator::new(self, Heightmap::get_raw)
    }
}

type HeightmapGetter<'a, T> = fn(&'a Heightmap<'a>, u8, u8) -> Option<T>;

/// An iterator over all positions in this chunk and their corresponding heightmap.
pub struct HeightmapIterator<'a, T> {
    heightmap: &'a Heightmap<'a>,
    x: u8,
    z: u8,
    getter_fn: HeightmapGetter<'a, T>
}
impl<'a, T> HeightmapIterator<'a, T> {
    fn new(heightmap: &'a Heightmap<'a>, getter_fn: HeightmapGetter<'a, T>) -> Self {
        Self { heightmap, x: 0, z: 0, getter_fn }
    }

    /// Wraps this iterator and returns a new iterator, providing chunk-relative [x, z] coordinates
    /// with the corresponding height.
    pub fn with_coordinates(self) -> impl Iterator<Item = ([u8; 2], T)> {
        struct Wrapper<'b, T>(HeightmapIterator<'b, T>);
        impl<'b, T> Iterator for Wrapper<'b, T> {
            type Item = ([u8; 2], T);
        
            fn next(&mut self) -> Option<Self::Item> {
                let pos = [self.0.x, self.0.z];
                self.0.next().map(|h| (pos, h))
            }
        }
        Wrapper(self)
    }
}
impl<'a, T> Iterator for HeightmapIterator<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        (self.getter_fn)(self.heightmap, self.x, self.z)
            .inspect(|_| {
                self.x += 1;
                if self.x >= SUBCHUNK_SIZE as u8 {
                    self.x = 0;
                    self.z += 1;
                }
            })
    }
}
