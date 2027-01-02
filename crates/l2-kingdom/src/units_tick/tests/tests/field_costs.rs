use super::*;
use crate::map::terrain::FIELD_STANDING_FROM;

pub(super) fn fields(k: &mut Kingdom, tiles: &[(u8, u8)], terrain: u8) {
    for &(x, y) in tiles {
        k.campaign.map.set_flags(x, y, flags::FARMLAND);
        k.campaign.map.set_terrain(x, y, terrain);
    }
}

pub(super) fn walk(k: &mut Kingdom, id: usize, to: (u8, u8)) -> (u8, u8) {
    let field = crate::station::field_army(&k.campaign.units, id).expect("a field army");
    k.march(field, to, 0).expect("a way");
    for _ in 0..600 {
        if !k.units_moving(UnitKind::Army) {
            break;
        }
        k.tick_units();
    }
    k.campaign.units.get(id).expect("alive").tile()
}

/// C460, B390: every field square costs a marching army 6, whatever grows there. Its ablation:
/// `CampaignMap::army_cost_map` returning `cost_map`.
#[test]
fn an_army_is_charged_what_its_cost_map_says_on_every_kind_of_field() {
    for terrain in [0, 1, FIELD_STANDING_FROM, 0x16, 0x17, 0x18, 0x19] {
        let mut k = kingdom();
        fields(&mut k, &[(6, 20)], terrain);
        let a = army(&mut k, 1, 5, 20);
        let says = k.campaign.map.army_cost_map().at(6, 20) as i32;
        assert_eq!(walk(&mut k, a, (6, 20)), (6, 20));
        assert_eq!(k.campaign.units.get(a).map(|u| u.moves_used), Some(says), "terrain {terrain:#x}");
    }
}

/// C460: two bare fields straight ahead cost 12 and the open squares beside them 6. Its ablation:
/// `move_cost` in `Kingdom::march`.
#[test]
fn a_players_march_goes_round_bare_fields_when_that_is_cheaper() {
    let mut k = kingdom();
    fields(&mut k, &[(6, 20), (7, 20), (6, 21), (7, 21)], 0);
    let a = army(&mut k, 1, 5, 20);
    assert_eq!(walk(&mut k, a, (8, 20)), (8, 20));
    assert_eq!(k.campaign.units.get(a).map(|u| u.moves_used), Some(9));
}

/// C460: `g_moveCost` keeps the original's 3, which the computer's units and carts read.
/// Its ablation: `army_cost_map` in `Campaign::rebuild_move_cost`.
#[test]
fn the_stored_cost_map_is_still_the_originals() {
    let mut k = kingdom();
    fields(&mut k, &[(6, 20)], 0);
    let a = army(&mut k, 1, 5, 20);
    walk(&mut k, a, (5, 21));
    assert_eq!(k.campaign.move_cost.at(6, 20), 3);
}
