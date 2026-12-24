use derive_more::{From, Into};

const VERSION_1_18_EXPERIMENTAL_SNAPSHOT_1: u32 = 2825;

#[derive(Clone, Copy)]
#[derive(Debug)]
#[derive(PartialEq, Eq, PartialOrd, Ord)]
#[derive(From, Into)]
pub struct DataVersion(u32);
impl DataVersion {
    /// The Y-offset of the real world height from the heightmap.
    pub fn heightmap_offset(self) -> i16 {
        // TODO: This is likely oversimplified, especially with regards to different dimensions.
        //  If this is true, actually finding the correct world height would require parsing
        //  the associated level.dat
        match self.0 {
            0..VERSION_1_18_EXPERIMENTAL_SNAPSHOT_1 => 0,
            VERSION_1_18_EXPERIMENTAL_SNAPSHOT_1.. => -64
        }
    }
}