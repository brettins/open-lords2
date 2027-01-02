use super::field_costs::{fields, walk};
use super::*;

fn fields_with(k: &mut Kingdom, kind: UnitKind) {
    fields(k, &[(6, 19), (6, 20), (6, 21)], 5);
    for y in 19..=21 {
        let id = k.campaign.units.spawn(Unit::new(kind, 2, 6, y)).unwrap();
        crate::movement::link_to_tile(&mut k.campaign.units, id);
    }
}

/// B401: with every number of moves, `arrives` is what the march then does. Ablations: the sum to
/// `field.cost_to` of the square before (the road row fails), `STEP_COST_OPEN` in `charge` to `i32::MAX`
/// (the merchant row), `over` to any unit (the transport row), the `ally` clause dropped (the ally row), and the last square left in the sum (open ground).
#[test]
fn arrives_says_where_the_march_ends() {
    type Lay = fn(&mut Kingdom);
    let cases: [(&str, (u8, u8), Lay); 6] = [
        ("open ground", (8, 20), |_| {}),
        ("a road left at a corner", (12, 22), |k| {
            (5..=20).for_each(|x| k.campaign.map.set_flags(x, 20, flags::ROAD));
        }),
        ("a field to end on", (6, 20), |k| fields(k, &[(6, 20)], 5)),
        ("a merchant on a field between", (7, 20), |k| fields_with(k, UnitKind::Merchant)),
        ("an enemy transport on a field between", (7, 20), |k| fields_with(k, UnitKind::Transport)),
        ("an ally's army on a field between", (7, 20), |k| {
            (k.realms[1].ally, k.realms[2].ally) = (2, 1);
            fields_with(k, UnitKind::Army);
        }),
    ];
    for (name, dest, lay) in cases {
        let mut both = [false; 2];
        for left in 0..=15 {
            let mut k = kingdom();
            lay(&mut k);
            let a = army(&mut k, 1, 5, 20);
            let u = k.campaign.units.get_mut(a).unwrap();
            u.moves_used = u.move_allowance - left;
            let says = k.arrives(a, dest);
            assert_eq!(walk(&mut k, a, dest) == dest, says, "{name}, {left} moves");
            both[usize::from(says)] = true;
        }
        assert_eq!(both, [true; 2], "{name}: some arrive and some do not");
    }
}
