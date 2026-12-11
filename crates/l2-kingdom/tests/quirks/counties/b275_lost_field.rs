use super::*;
use l2_kingdom::event::{fire, EventKind, RealmPurse};
use l2_kingdom::map::{index, CampaignMap};
use l2_kingdom::{field, land, movement, Pass, SEASON_PIPELINE};

fn sown(fields: usize) -> (County, CampaignMap) {
    let mut c = County::new();
    let mut map = CampaignMap::default();
    for slot in 0..fields {
        let tile = index(10 + slot as u8, 10);
        c.set_field_tile(slot, Some(tile));
        map.terrain[tile] = 7;
    }
    let n = fields as i32;
    (c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = (n, n, n);
    (c.crop[1], c.weather, c.fertility) = (1_000, Weather::Cloudy, 0);
    c.labour[T.job.grain_farming] = 10_000;
    (c, map)
}

fn grow_to_harvest(c: &mut County, quirks: Quirks) -> [i32; 3] {
    land::grain_season_tick(T, c, Season::Summer, false, quirks);
    let summer = c.crop[1];
    land::grain_season_tick(T, c, Season::Autumn, false, quirks);
    let autumn = c.crop[1];
    land::grain_season_tick(T, c, Season::Winter, false, quirks);
    [summer, autumn, c.crop[2]]
}

fn raided(quirks: Quirks) -> (i32, [i32; 3]) {
    let (mut c, mut map) = sown(4);
    movement::destroy_field(&mut c, &mut map, 10, 10);
    (c.crop[1], grow_to_harvest(&mut c, quirks))
}

fn eaten_by_locusts(quirks: Quirks) -> [i32; 3] {
    let (mut c, mut map) = sown(2);
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, EventKind::Locusts, Season::Summer, quirks, &mut map));
    field::recount(&mut c, &map);
    assert_eq!(c.fields_grain, 1, "the recount follows the painted tile");
    grow_to_harvest(&mut c, quirks)
}

/// Ablation: field_share dividing by `fields_grain_sown` when fixed.
#[test]
fn b275_a_raided_field_is_charged_at_every_step_only_while_reproduced() {
    let (faithful, fixed) = pair(Quirk::LostFieldCutsCropAgain);
    assert_eq!(raided(faithful), (750, [562, 421, 315]), "reproduced, bugs.md B275");
    assert_eq!(raided(fixed), (750, [750, 750, 750]), "fixed");
}

/// Ablation: the B275 `fields_grain_standing.min(..)` in grain_season_tick.
#[test]
fn b275_a_field_lost_to_locusts_is_charged_once_when_fixed() {
    let (faithful, fixed) = pair(Quirk::LostFieldCutsCropAgain);
    assert_eq!(eaten_by_locusts(faithful), [500, 250, 125], "reproduced");
    assert_eq!(eaten_by_locusts(fixed), [500, 500, 500], "fixed");
}

/// `Season_Advance` rolls events before `County_RecountFieldsAll` (`0x00469B51`)
/// and the grain tick, so a field the locusts take is out of the count it cuts by.
#[test]
fn the_recount_runs_between_the_event_roll_and_the_grain_tick() {
    let at = |p: Pass| SEASON_PIPELINE.iter().position(|q| *q == p).unwrap();
    assert!(at(Pass::EventRoll) < at(Pass::CountyRecountFields));
    assert!(at(Pass::CountyRecountFields) < at(Pass::GrainSeasonTick));
}
