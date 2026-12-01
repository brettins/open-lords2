use l2_kingdom::map::{flags, index, terrain, MAP_TILES};
use l2_kingdom::tables::Tables;
use l2_kingdom::unit::{Unit, UnitKind};

const CASTLE: (u8, u8) = (20, 20);

/// **#59's saves.** A garrison saved with mission 2: on the castle tile it gets 5 back, off it both
/// links are cleared. Ablation: the `repair_garrison_missions` call in `saves::read_path`.
#[test]
fn a_save_from_the_59_bug_loads_with_its_garrisons_repaired() {
    let mut game = l2_game::Game::new(l2_game::scenario::SEED);
    let k = &mut game.kingdom;
    assert!(k.set_county_count(2));
    for i in 0..MAP_TILES {
        k.campaign.map.county[i] = 1;
    }
    let i = index(CASTLE.0, CASTLE.1);
    k.campaign.map.flags[i] |= flags::SETTLEMENT;
    k.campaign.map.terrain[i] = terrain::CASTLE_PLOT + 1;
    k.realms[2].in_play = true;
    let mut garrison = |at: (u8, u8), county: u8| {
        let mut u = Unit::new(UnitKind::Army, 2, at.0, at.1);
        u.men = 100;
        u.garrison_county = county;
        u.mission = l2_kingdom::ai_army::Mission::SEEK_ENEMY;
        let id = k.campaign.units.spawn(u).expect("a free slot");
        k.counties[county as usize].owner = 2;
        k.counties[county as usize].castle_type = 1;
        k.counties[county as usize].garrison_unit = id;
        id
    };
    let home = garrison(CASTLE, 1);
    let walked = garrison((30, 30), 2);

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("garrison_59");
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let path = dir.join("bug59.sav");
    std::fs::write(&path, l2_game::save::encode(&game)).expect("written");
    let k = l2_game::saves::read_path(&path, Tables::DEFAULT).expect("it loads").kingdom;

    assert_eq!(k.campaign.units.get(home).expect("home").mission, 5, "on the castle: +0x1A = 5");
    assert_eq!(k.counties[1].garrison_unit, home);
    assert_eq!(k.counties[2].garrison_unit, 0, "off the castle: county +0x1BC cleared");
    assert_eq!(k.campaign.units.get(walked).expect("walked").garrison_county, 0, "unit +0x198");
}
