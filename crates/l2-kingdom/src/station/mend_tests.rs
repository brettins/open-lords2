use super::*;
use crate::ai_army::Mission;
use crate::kingdom::Kingdom;
use crate::unit::Unit;
use l2_net::canonical::Canonical;

/// County 1's castle tile with no castle terrain: its anchor, (5, 5).
fn kingdom() -> Kingdom {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    (k.counties[1].anchor_x, k.counties[1].anchor_y) = (5, 5);
    k
}

fn posted(k: &mut Kingdom, at: (u8, u8)) -> usize {
    let a = k.campaign.units.spawn(Unit::new(UnitKind::Army, 1, at.0, at.1)).expect("a free slot");
    restore(&mut k.counties, &mut k.campaign.units, &[(a, 1)]).expect("one garrison");
    a
}

fn mend_all(k: &mut Kingdom) {
    let Kingdom { counties, realms, campaign, .. } = k;
    mend(&campaign.map, counties, realms, &mut campaign.units);
}

/// What a build of `version` wrote: this body less the sections added since, `cut` bytes, an empty `castle_ruins`,
/// `castles_building` and `siege_pack_events` (one byte).
fn as_version(bytes: &[u8], version: u32, cut: usize) -> Vec<u8> {
    let h = crate::save::HEADER_LEN;
    let body = &bytes[h..bytes.len() - 8 - cut - RUINS_BYTES - crate::realm::MAX_REALMS - 1];
    let mut out = bytes[..h].to_vec();
    out[8..12].copy_from_slice(&version.to_le_bytes());
    out[20..24].copy_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    let mut c = Canonical::hashing();
    c.raw(body);
    out.extend_from_slice(&c.finish().hash.to_le_bytes());
    out
}

/// The last five sections: `merge_targets` (MAX_UNITS bytes), `ai_rally` (9), `dwellings`, `castle_ruins` (empty),
/// `castles_building` (MAX_REALMS bytes).
const RUINS_BYTES: usize = crate::county::MAX_COUNTIES * 4;
const AI_RALLY_BYTES: usize = 9;
/// Version 41's `dwellings` with an empty `savedFrame` plane.
const DWELLING_BYTES: usize = crate::county::MAX_COUNTIES * 8 + 4;

fn as_version_38(bytes: &[u8]) -> Vec<u8> {
    as_version(bytes, 38, crate::unit::MAX_UNITS + AI_RALLY_BYTES + DWELLING_BYTES)
}

/// #59: a garrison on its castle tile with another mission and a path. Its ablation: the
/// `!settled` arm in `mend`.
#[test]
fn mend_settles_a_garrison_on_its_castle_tile() {
    let mut k = kingdom();
    let a = posted(&mut k, (5, 5));
    let u = k.campaign.units.get_mut(a).expect("the garrison");
    (u.mission, u.path) = (Mission::SEEK_ENEMY, vec![(6, 5)]);
    mend_all(&mut k);
    let u = k.campaign.units.get(a).expect("the garrison");
    assert_eq!((u.mission, u.path.len(), u.garrison_county()), (Mission::GARRISON, 0, 1));
    assert_eq!(check(&k.counties, &k.campaign.units), Ok(()));
}

/// #59: a garrison the AI walked off its castle is a field army, as `FUN_00437535` leaves it.
/// Its ablation: the `tile != Some(u.tile())` test in `mend`.
#[test]
fn mend_turns_out_a_garrison_off_its_castle_tile() {
    let mut k = kingdom();
    let a = posted(&mut k, (9, 9));
    k.campaign.units.get_mut(a).expect("the garrison").mission = Mission::SEEK_ENEMY;
    mend_all(&mut k);
    assert_eq!(k.campaign.units.get(a).map(|u| u.garrison_county()), Some(0));
    assert_eq!(k.counties[1].garrison_unit(), 0);
    assert_eq!(check(&k.counties, &k.campaign.units), Ok(()));
}

/// #59: a settled garrison off our `castle_tile` keeps its post; an imported one keeps the
/// original's `+0x74`/`+0x75`. Its ablation: the `!settled &&` in `mend`.
#[test]
fn mend_keeps_a_settled_garrison_where_it_stands() {
    let mut k = kingdom();
    let a = posted(&mut k, (9, 9));
    k.campaign.units.get_mut(a).expect("the garrison").mission = Mission::GARRISON;
    mend_all(&mut k);
    assert_eq!(k.campaign.units.get(a).map(|u| (u.garrison_county(), u.tile())), Some((1, (9, 9))));
    assert_eq!(k.counties[1].garrison_unit(), a);
}

/// Two postings of one castle: the army `+0x1BC` names keeps it. Its ablation: the sort in `mend`.
#[test]
fn mend_keeps_the_army_the_castle_named() {
    let mut k = kingdom();
    let a = posted(&mut k, (5, 5));
    let b = k.campaign.units.spawn(Unit::new(UnitKind::Army, 1, 5, 5)).expect("a free slot");
    let u = k.campaign.units.get_mut(b).expect("the second");
    (u.posting, u.mission) = (Posting::from_raw(1), Mission::GARRISON);
    k.counties[1].keep = Keep::from_raw(b);
    k.campaign.units.get_mut(a).expect("the first").mission = Mission::GARRISON;
    mend_all(&mut k);
    assert_eq!(k.counties[1].garrison_unit(), b);
    assert_eq!(k.campaign.units.get(a).map(|u| u.garrison_county()), Some(0));
    assert_eq!(check(&k.counties, &k.campaign.units), Ok(()));
}

/// The pre-C311 `unit::destroy` left `+0x1BC` naming a freed slot. Its ablation: the keep reset loop.
#[test]
fn mend_empties_a_castle_that_names_a_freed_slot() {
    let mut k = kingdom();
    k.counties[1].keep = Keep::from_raw(7);
    mend_all(&mut k);
    assert_eq!(k.counties[1].garrison_unit(), 0);
    assert_eq!(check(&k.counties, &k.campaign.units), Ok(()));
}

/// C239, #214: a version-38 save with a half-linked garrison loads, mended. Its ablation: the
/// `version < 39` call of `mend` in `save::decode`, or `MIN_READABLE` at 39.
#[test]
fn a_version_38_save_loads_with_its_castle_link_mended() {
    let mut k = kingdom();
    let a = posted(&mut k, (5, 5));
    k.campaign.units.get_mut(a).expect("the garrison").path = vec![(6, 5)];
    let bytes = crate::save::encode(&k);
    assert!(crate::save::decode(&bytes, k.tables.clone()).is_err(), "39 is checked, not mended");
    let old = crate::save::decode(&as_version_38(&bytes), k.tables.clone()).expect("38 loads");
    let u = old.campaign.units.get(a).expect("the garrison");
    assert_eq!((u.garrison_county(), u.path.len()), (1, 0));
    assert_eq!(old.counties[1].garrison_unit(), a);
}

/// C311: `+0x152` survives a save. Its ablation: the `merge_targets` section's read in `decode`.
#[test]
fn a_merge_target_is_saved() {
    let mut k = kingdom();
    let a = k.campaign.units.spawn(Unit::new(UnitKind::Army, 1, 9, 9)).expect("a free slot");
    k.campaign.units.get_mut(a).expect("the army").merge_target = 4;
    let back = crate::save::decode(&crate::save::encode(&k), k.tables.clone()).expect("loads");
    assert_eq!(back.campaign.units.get(a).map(|u| u.merge_target), Some(4));
}

/// B295, #32: a version-39 save loads with no rally request, a version-40 one keeps it. Its ablation:
/// the `version >= 40` read in `save::decode`.
#[test]
fn an_ai_rally_request_is_saved_and_a_version_39_save_has_none() {
    let mut k = kingdom();
    k.campaign.ai_rally = (true, 33, 41);
    let bytes = crate::save::encode(&k);
    let back = crate::save::decode(&bytes, k.tables.clone()).expect("40 loads");
    assert_eq!(back.campaign.ai_rally, (true, 33, 41));
    let old = crate::save::decode(&as_version(&bytes, 39, AI_RALLY_BYTES + DWELLING_BYTES), k.tables.clone()).expect("39 loads");
    assert_eq!(old.campaign.ai_rally, (false, 0, 0));
}

/// #429: county `+0x80` and `savedFrame` survive a save; a version-40 save finds its plots from the
/// map's plot bits. Its ablation: the `version < 41` sweep in `save::decode`.
#[test]
fn dwelling_plots_are_saved_and_a_version_40_save_finds_them_on_the_map() {
    use crate::map::{flags, index};
    let mut k = kingdom();
    for (n, x) in [3u8, 9, 20, 30].into_iter().enumerate() {
        let t = index(x, 7);
        k.campaign.map.flags[t] = flags::PLOT;
        k.campaign.map.county[t] = 2;
        k.counties[2].dwelling_plots[n] = t as u16;
    }
    k.campaign.map.saved_frame = vec![9; crate::map::MAP_TILES];
    let bytes = crate::save::encode(&k);
    let back = crate::save::decode(&bytes, k.tables.clone()).expect("41 loads");
    assert_eq!((back.counties[2].dwelling_plots, &back.campaign.map.saved_frame), (k.counties[2].dwelling_plots, &k.campaign.map.saved_frame));
    k.campaign.map.saved_frame.clear();
    let mut old = crate::save::encode(&k);
    old = as_version(&old, 40, DWELLING_BYTES);
    let old = crate::save::decode(&old, k.tables.clone()).expect("40 loads");
    assert_eq!(old.counties[2].dwelling_plots, k.counties[2].dwelling_plots);
}

/// Ablation: drop the version-41 plot check in `decode` and the map screen indexes past `g_tiles`.
#[test]
fn a_dwelling_plot_off_the_map_is_refused() {
    let mut k = kingdom();
    k.counties[2].dwelling_plots[0] = crate::map::MAP_TILES as u16;
    let err = crate::save::decode(&crate::save::encode(&k), k.tables.clone()).err();
    assert!(matches!(err, Some(crate::save::LoadError::DwellingPlot(_))), "{err:?}");
}

/// #515: `castles.dat`'s block survives a save; a version-41 save has none. Ablation: the
/// `version >= 42` read in `save::decode`, or its length check.
#[test]
fn a_castles_ruins_are_saved_and_a_version_41_save_has_none() {
    let mut k = kingdom();
    let old = crate::save::decode(&as_version(&crate::save::encode(&k), 41, 0), k.tables.clone()).expect("41 loads");
    assert!(old.counties.iter().all(|c| c.castle_ruins.is_empty()));
    k.counties[2].castle_ruins = (0..crate::siege::CASTLE_RUINS_LEN).map(|i| i as u8).collect();
    let back = crate::save::decode(&crate::save::encode(&k), k.tables.clone()).expect("42 loads");
    assert_eq!(back.counties, k.counties);
    k.counties[2].castle_ruins.truncate(9);
    let err = crate::save::decode(&crate::save::encode(&k), k.tables.clone()).err();
    assert!(matches!(err, Some(crate::save::LoadError::CastleRuins(9))), "{err:?}");
}
