use std::io::Cursor;

use rusty_anvil::RegionFileReader;
use rusty_anvil::chunks::heightmaps::HeightmapType;

#[test]
fn base_heightmap_test() {
    let mut region =
        RegionFileReader::create(Cursor::new(&include_bytes!("data/complex-terrain.mca"))).unwrap();
    let chunk = region.get_chunk(0, 5).unwrap();
    let heightmap = chunk
        .get_heightmap(HeightmapType::WorldSurface)
        .expect("No world surface heightmap");

    todo!("Heightmap test needs a complete do-over, both to test for more cases and to make it look better")
}
