//! `.l2map` against the downloaded community maps in `$LORDS2_FIXTURES/l2map`.

use l2_formats::maps::{MapSet, SLOT_LEN};
use l2_formats::L2Map;

fn maps() -> Vec<(String, Vec<u8>)> {
    let Some(dir) = l2_testkit::fixtures_dir().map(|d| d.join("l2map")) else { return vec![] };
    let Ok(rd) = std::fs::read_dir(&dir) else { return vec![] };
    let mut out: Vec<_> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("l2map")))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
        .collect();
    out.sort();
    out
}

#[test]
fn every_community_map_parses_into_a_used_slot_and_two_rasters() {
    let all = maps();
    if all.is_empty() {
        l2_testkit::skip!("no $LORDS2_FIXTURES/l2map");
    }
    for (name, bytes) in &all {
        let m = L2Map::parse(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let slot = m.slot();
        assert!(!slot.is_empty(), "{name}: an empty slot");
        assert!((4..=16).contains(&slot.county_count()), "{name}: {} counties", slot.county_count());
        assert!(!m.name.is_empty(), "{name}: no map name");
        assert!(m.minimap_counties.iter().all(|&c| c <= 16), "{name}: county raster");
        let named = m.counties.iter().take(slot.county_count()).filter(|c| !c.is_empty()).count();
        assert_eq!(named, slot.county_count(), "{name}: a used county has no name");
    }
}

/// The pack's `L2_maps.dat` slots 24..39 hold twelve of these files' first 32,961 bytes.
#[test]
fn the_slot_part_is_byte_for_byte_a_map_pack_slot() {
    let all = maps();
    let pack = l2_testkit::fixtures_dir().and_then(|d| std::fs::read(d.join("l2map/pack/L2_maps.dat")).ok());
    let Some(pack) = pack.filter(|_| !all.is_empty()) else {
        l2_testkit::skip!("no $LORDS2_FIXTURES/l2map/pack/L2_maps.dat");
    };
    assert_eq!(MapSet::parse(&pack).unwrap().slot_count(), 80);
    let in_pack = all
        .iter()
        .filter(|(_, b)| (24..40).any(|s| pack[s * SLOT_LEN..(s + 1) * SLOT_LEN] == b[..SLOT_LEN]))
        .count();
    assert_eq!(in_pack, 12);
}
