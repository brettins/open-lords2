use super::*;
use l2_formats::l2map::BINARY_LEN;

fn l2map(name: &str, mark: u8) -> Vec<u8> {
    let mut b = vec![0u8; BINARY_LEN];
    b[0] = mark;
    for s in [name, "Outside", "North", "South"] {
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    }
    b
}

fn file(name: &str, mark: u8) -> (String, Vec<u8>) {
    (format!("{name}.l2map"), l2map(name, mark))
}

#[test]
fn maps_take_slots_from_sixty_in_name_order_and_duplicates_collapse() {
    let p = parse_all(
        vec![file("venice", 1), file("Austria", 2), ("copy.l2map".into(), l2map("venice", 1))],
        FIRST_CUSTOM_SLOT,
        &[],
    );
    let got: Vec<_> = p.maps.iter().map(|(c, _)| (c.name.as_str(), c.slot)).collect();
    assert_eq!(got, vec![("Austria", 60), ("venice", 61)]);
    assert!(p.refused.is_empty());
}

#[test]
fn an_empty_or_short_file_is_refused_by_name() {
    let p = parse_all(
        vec![file("Blank", 0), ("short.l2map".into(), vec![1, 2, 3])],
        FIRST_CUSTOM_SLOT,
        &[],
    );
    assert!(p.maps.is_empty());
    assert_eq!(p.refused.len(), 2);
    assert!(p.refused[0].starts_with("Blank.l2map"), "{:?}", p.refused);
    assert!(p.refused[1].starts_with("short.l2map"), "{:?}", p.refused);
}

#[test]
fn a_map_already_loaded_is_skipped_and_the_u8_limit_holds() {
    let known = [l2_net::hash::xxhash64(&l2map("A", 1), 0)];
    let p = parse_all(vec![file("A", 1), file("B", 2)], 61, &known);
    assert_eq!(p.maps.len(), 1);
    assert_eq!(p.maps[0].0.slot, 61);

    let full = FIRST_CUSTOM_SLOT + MAX_CUSTOM - 1;
    let p = parse_all(vec![file("C", 3), file("D", 4)], full, &[]);
    assert_eq!(p.maps.len(), 1);
    assert_eq!(p.maps[0].0.slot, 255);
    assert_eq!(p.refused.len(), 1);
}

#[test]
fn names_fill_group_101_and_all_twenty_of_group_100() {
    let m = L2Map::parse(&l2map("Venice", 1)).unwrap();
    let n = names(61, &m);
    assert_eq!(n[0], (GROUP_MAP, 61, "Venice".to_string()));
    assert_eq!(n.len(), 1 + COUNTY_STRIDE);
    assert_eq!(n[1], (GROUP_COUNTY, 61 * 20, "Outside".to_string()));
    assert_eq!(n[2], (GROUP_COUNTY, 61 * 20 + 1, "North".to_string()));
    assert_eq!(n[20], (GROUP_COUNTY, 61 * 20 + 19, String::new()));
}

#[test]
fn the_slot_table_is_cut_or_padded_to_whole_slots() {
    let mut maps = vec![1u8; 80 * SLOT_LEN];
    resize_slots(&mut maps, 60);
    assert_eq!(maps.len(), 60 * SLOT_LEN);
    let mut dos = vec![1u8; 40 * SLOT_LEN];
    resize_slots(&mut dos, 60);
    assert_eq!(dos.len(), 60 * SLOT_LEN);
    assert_eq!(dos[40 * SLOT_LEN], 0);
}

#[test]
fn a_save_finds_its_custom_map_after_another_is_added_ahead_of_it() {
    let one = parse_all(vec![file("Venice", 1)], FIRST_CUSTOM_SLOT, &[]);
    let mut game = crate::Game::new(7);
    game.map_slot = one.maps[0].0.slot;
    game.custom_map = Some(one.maps[0].0.map_ref());
    let bytes = crate::save::encode(&game);
    let mut back = crate::save::decode(&bytes, game.kingdom.tables).unwrap();
    assert_eq!(back.custom_map, game.custom_map);

    let two = parse_all(vec![file("Venice", 1), file("Austria", 2)], FIRST_CUSTOM_SLOT, &[]);
    let maps: Vec<CustomMap> = two.maps.into_iter().map(|(c, _)| c).collect();
    bind(&mut back, &maps).unwrap();
    assert_eq!(back.map_slot, 61, "Austria sorts first and takes 60");

    let mut lost = back.clone();
    assert_eq!(
        bind(&mut lost, &maps[..1]),
        Err(crate::save::LoadError::MissingMap("Venice".into()))
    );
}

#[test]
fn a_built_in_save_past_slot_59_is_still_refused() {
    let mut game = crate::Game::new(7);
    game.map_slot = FIRST_CUSTOM_SLOT;
    let bytes = crate::save::encode(&game);
    assert_eq!(
        crate::save::decode(&bytes, game.kingdom.tables).err(),
        Some(crate::save::LoadError::MapSlot(FIRST_CUSTOM_SLOT as u32))
    );
}

#[test]
fn two_files_with_one_map_name_are_told_apart_by_file() {
    let p = parse_all(vec![file("Patches", 1), ("Patches (1).l2map".into(), l2map("Patches", 2))], FIRST_CUSTOM_SLOT, &[]);
    let names: Vec<_> = p.maps.iter().map(|(c, m)| (c.name.as_str(), m.name.as_str())).collect();
    assert_eq!(names, vec![("Patches (Patches (1))", "Patches (Patches (1))"), ("Patches (Patches)", "Patches (Patches)")]);
}
