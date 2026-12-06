use super::*;

fn pack_dir() -> Option<PathBuf> {
    let d = l2_testkit::fixtures_dir()?.join("l2map").join("pack");
    d.join("L2.eng").exists().then_some(d)
}

fn installed() -> Option<Vec<u8>> {
    std::fs::read(l2_testkit::install_dir()?.join("L2_maps.dat")).ok()
}

fn slot_of(dat: &[u8]) -> impl Fn(usize) -> Option<Vec<u8>> + '_ {
    move |s| dat.get(s * SLOT_LEN..(s + 1) * SLOT_LEN).map(<[u8]>::to_vec)
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("l2-pack-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn the_updated_pack_yields_its_sixteen_maps_and_westeros_matches_its_l2map() {
    let (Some(dir), Some(dat)) = (pack_dir(), installed()) else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map/pack with L2.eng");
    };
    let maps = read(&dir.join("L2_maps.dat"), slot_of(&dat)).unwrap();
    assert_eq!(maps.len(), PACK_SLOTS.len(), "l2map.md: the pack differs in slots 24-39");
    let (name, built) = &maps[39 - 24];
    assert_eq!(name, "Westeros");
    let file = std::fs::read(dir.parent().unwrap().join("Westeros.l2map")).unwrap();
    assert_eq!(built[..l2map::BINARY_LEN], file[..l2map::BINARY_LEN], "slot and minimap quarter");
    assert_eq!(L2Map::parse(built).unwrap().counties[0], L2Map::parse(&file).unwrap().counties[0]);
}

#[test]
fn a_pack_without_its_l2_eng_is_incomplete_and_the_games_own_file_is_unchanged() {
    let (Some(dir), Some(dat)) = (pack_dir(), installed()) else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map/pack with L2.eng");
    };
    let alone = scratch("alone");
    std::fs::copy(dir.join("L2_maps.dat"), alone.join("L2_MAPS.DAT")).unwrap();
    assert_eq!(read(&alone.join("L2_MAPS.DAT"), slot_of(&dat)).err(), Some(PackError::Incomplete));

    let own = scratch("own");
    std::fs::write(own.join("L2_maps.dat"), &dat).unwrap();
    std::fs::copy(dir.join("L2.eng"), own.join("l2.ENG")).unwrap();
    assert_eq!(read(&own.join("L2_maps.dat"), slot_of(&dat)).err(), Some(PackError::Unchanged));
}

#[test]
fn slots_24_to_27_are_in_map07() {
    assert_eq!((minimap_file(24), minimap_file(27), minimap_file(28), minimap_file(39)),
        ("map07.pl8".into(), "map07.pl8".into(), "map08.pl8".into(), "map10.pl8".into()));
    assert!(is_pack("l2_MAPS.dat") && !is_pack("L2_maps.dat.bak"));
}
