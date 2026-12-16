use super::*;

/// `Unit_OrderMove` (`0x004A98FE`) writes `+0x152`, and `Unit_EnterOccupiedTile` (`0x004658C1`)
/// `Army_Combine`s the mover with the occupant it names. Its ablation: the `merge_target` write in
/// `Kingdom::march`.
#[test]
fn an_army_ordered_onto_its_own_merges_on_arrival() {
    let mut k = kingdom();
    let a = army(&mut k, 1, 5, 10);
    let b = army(&mut k, 1, 8, 10);
    let field = crate::station::field_army(&k.campaign.units, a).expect("a field army");
    k.march(field, (8, 10), b).expect("a road runs the whole way");
    for _ in 0..200 {
        if !k.units_moving(UnitKind::Army) {
            break;
        }
        k.tick_units();
    }
    assert!(k.campaign.units.get(b).is_none(), "absorbed");
    assert_eq!(k.campaign.units.get(a).map(|u| u.men), Some(200));
}

/// `Unit_OrderMove` (`0x004A98FE`) calls `Siege_Break` (`0x0043B917`) on a kind-1 unit. Its
/// ablation: the `break_siege` line in `Kingdom::march`.
#[test]
fn a_march_lifts_the_siege_of_the_army_it_moves() {
    let mut k = kingdom();
    k.counties[2].owner = 2;
    k.counties[2].castle_type = 1;
    let g = army(&mut k, 2, 40, 12);
    crate::station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 2)]).expect("one garrison");
    let b = army(&mut k, 1, 41, 10);
    k.campaign.units.get_mut(b).expect("the besieger").besieging_county = 2;
    k.campaign.units.get_mut(g).expect("the garrison").besieged_by = b as u8;
    let field = crate::station::field_army(&k.campaign.units, b).expect("a field army");
    k.march(field, (45, 10), 0).expect("a road");
    assert_eq!(k.campaign.units.get(b).map(|u| u.besieging_county), Some(0));
    assert_eq!(k.campaign.units.get(g).map(|u| u.besieged_by), Some(0));
}
