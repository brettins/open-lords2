use super::*;
use crate::kingdom::Kingdom;
use crate::unit::Unit;
use std::path::Path;

/// CNEW-garrison-lifecycle: the station is the only writer of unit `+0x198` and county `+0x1BC`; the save codec
/// reads them in through `from_raw`.
const FORBIDDEN: &[&str] = &[".posting =", ".keep =", "Posting::from_raw", "Keep::from_raw"];
const CODEC: &[&str] = &["save/domain/unit.rs", "save/domain/county.rs"];

fn scan(dir: &Path, root: &Path, hits: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("src is readable").flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let path = e.path();
        let rel = path.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if rel != "station" && rel != "tests" && !rel.ends_with("/tests") && !rel.contains("tests_part") {
                scan(&path, root, hits);
            }
            continue;
        }
        if !rel.ends_with(".rs") || rel.ends_with("tests.rs") || CODEC.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if let Some(p) = FORBIDDEN.iter().find(|p| code.contains(*p)) {
                hits.push(format!("{rel}:{}: `{p}`", n + 1));
            }
        }
    }
}

/// Its ablation: a `c.keep = Keep::default();` line added in `conquest/`.
#[test]
fn only_the_station_writes_the_castle_link() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    scan(&root, &root, &mut hits);
    assert!(hits.is_empty(), "unit +0x198 or county +0x1BC written outside station: {hits:#?}");
}

fn world() -> ([County; MAX_COUNTIES], Units) {
    (core::array::from_fn(|_| County::new()), Units::new())
}

fn army(units: &mut Units, x: u8, y: u8) -> usize {
    units.spawn(Unit::new(UnitKind::Army, 1, x, y)).expect("a free slot")
}

/// Its ablation: the keep rebuild loop in `restore`.
#[test]
fn restore_derives_the_keep_from_the_posting() {
    let (mut counties, mut units) = world();
    let a = army(&mut units, 5, 5);
    restore(&mut counties, &mut units, &[(a, 2)]).expect("one garrison");
    assert_eq!(counties[2].garrison_unit(), a);
    assert_eq!(garrison_of(&counties, &units, 2).map(Garrison::unit), Some(a));
    assert_eq!(field_army(&units, a), None);
}

/// Its ablation: the `TwoGarrisons` return in `restore`.
#[test]
fn restore_refuses_two_garrisons_of_one_castle() {
    let (mut counties, mut units) = world();
    let (a, b) = (army(&mut units, 5, 5), army(&mut units, 6, 5));
    assert_eq!(
        restore(&mut counties, &mut units, &[(a, 1), (b, 1)]),
        Err(StationError::TwoGarrisons { county: 1, first: a, second: b })
    );
}

/// `Army_GarrisonApply` (`0x004A79A3`) writes `+0x1C = 0`. Its ablation: the path test in `check`.
#[test]
fn restore_refuses_a_garrison_with_a_path() {
    let (mut counties, mut units) = world();
    let a = army(&mut units, 5, 5);
    units.get_mut(a).expect("the army").path = vec![(6, 5)];
    assert_eq!(
        restore(&mut counties, &mut units, &[(a, 1)]),
        Err(StationError::GarrisonOnTheMove { unit: a })
    );
}

/// `Unit_LinkToTile` (`0x0046EDDF`) leaves a garrison out of its tile's chain. Its ablation: the
/// `is_linked` test in `Units::at`.
#[test]
fn a_garrison_is_not_on_its_tile() {
    let (mut counties, mut units) = world();
    let a = army(&mut units, 5, 5);
    restore(&mut counties, &mut units, &[(a, 1)]).expect("one garrison");
    assert_eq!(units.at(5, 5), None);
    let b = army(&mut units, 5, 5);
    assert_eq!(units.at(5, 5), Some(b));
}

/// CNEW-garrison-lifecycle: a save whose county `+0x1BC` drops a garrison is refused. Its ablation: the `check` call
/// in `save::decode`.
#[test]
fn a_save_whose_castle_names_nobody_is_refused() {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    let a = army(&mut k.campaign.units, 5, 5);
    restore(&mut k.counties, &mut k.campaign.units, &[(a, 1)]).expect("one garrison");
    assert!(crate::save::decode(&crate::save::encode(&k), k.tables.clone()).is_ok());
    k.counties[1].keep = Keep::from_raw(0);
    let refused = crate::save::decode(&crate::save::encode(&k), k.tables.clone());
    assert_eq!(
        refused.err(),
        Some(crate::save::LoadError::Station(StationError::Unnamed { unit: a, county: 1 }))
    );
}

/// `Army_Split` (`0x00437FD7`) writes `+0x14C = 2` on its parent, a garrison included, so a save
/// taken the same turn still loads. Its ablation: `|| u.moving` added back in `check`.
#[test]
fn a_garrison_split_this_turn_still_saves_and_loads() {
    use crate::divide::{split, SplitBasket, SplitInto};
    use crate::unit::TroopType;
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    let a = army(&mut k.campaign.units, 5, 5);
    let u = k.campaign.units.get_mut(a).expect("the army");
    (u.men, u.troops[TroopType::Peasant.index()]) = (200, 200);
    restore(&mut k.counties, &mut k.campaign.units, &[(a, 1)]).expect("one garrison");
    let mut basket = SplitBasket::seed(k.campaign.units.get(a).expect("the garrison"));
    basket.to_daughter(TroopType::Peasant, 100);
    let Kingdom { tables, counties, realms, campaign, year, .. } = &mut k;
    let cost = campaign.map.cost_map();
    split(tables, &campaign.map, &cost, counties, realms, &mut campaign.units, &mut campaign.names,
        &mut campaign.mercenaries, a, &basket, SplitInto::Field, *year)
    .expect("a field split");
    assert!(k.campaign.units.get(a).is_some_and(|g| g.moving && g.garrison_county() == 1));
    assert!(crate::save::decode(&crate::save::encode(&k), k.tables.clone()).is_ok());
}

/// `Army_GarrisonApply` (`0x004A79A3`) writes no `+0x10`: a garrison keeps the county byte it
/// arrived with (check-59, CNEW-garrison-lifecycle). Its ablation: a `u.county = county` line in `enter`.
#[test]
fn a_garrison_keeps_the_county_byte_it_arrived_with() {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    k.counties[1].castle_type = 1;
    let a = army(&mut k.campaign.units, 5, 5);
    k.campaign.units.get_mut(a).expect("the army").county = 2;
    let field = field_army(&k.campaign.units, a).expect("a field army");
    let Kingdom { tables, counties, realms, campaign, .. } = &mut k;
    let (map, units, names) = (&campaign.map, &mut campaign.units, &mut campaign.names);
    let bands = &mut campaign.mercenaries;
    let got = enter(tables, map, counties, realms, units, names, bands, field, 1, 0, l2_net::Quirks::FAITHFUL);
    assert_eq!(got, crate::conquest::CastleArrival::Garrisoned(a));
    assert_eq!(k.campaign.units.get(a).map(|u| (u.county, u.garrison_county())), Some((2, 1)));
}
