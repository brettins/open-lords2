//! [D] ours, #109: the B294 order redraws the map when it runs.
use super::*;
use l2_kingdom::map::{flags, index};
use l2_net::Quirk;

fn summer_with_a_late_field(reproduced: bool) -> Game {
    let mut g = Game::new(7);
    g.kingdom.set_county_count(1);
    (g.kingdom.season, g.kingdom.season_next) = (2, 3);
    let c = &mut g.kingdom.counties[1];
    (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 0], 2, 1, 1);
    for (x, terrain) in [(10, 11), (11, 2)] {
        let m = &mut g.kingdom.campaign.map;
        m.set_county(x, 10, 1);
        m.set_flags(x, 10, flags::FARMLAND);
        m.set_terrain(x, 10, terrain);
    }
    g.kingdom.options.quirks.set_reproduced(Quirk::UnsownFieldLooksSown, reproduced);
    g
}

fn late_field(g: &Game) -> u8 {
    g.kingdom.campaign.map.terrain[index(11, 10)]
}

/// Ablation: the `UnsownFieldLooksSown` arm of `SetQuirk::run`.
#[test]
fn the_b294_switch_redraws_a_late_field_in_the_season_it_is_pressed() {
    let mut g = summer_with_a_late_field(true);
    g.kingdom.repaint_grain_fields();
    assert_eq!(late_field(&g), 11, "reproduced: grown");
    SetQuirk { quirk: Quirk::UnsownFieldLooksSown, reproduced: false }.run(&mut g);
    assert_eq!(late_field(&g), 2, "fixed: bare at once");
    SetQuirk { quirk: Quirk::UnsownFieldLooksSown, reproduced: true }.run(&mut g);
    assert_eq!(late_field(&g), 11, "reproduced again: grown at once");
}

/// Ablation: the B294 repaint under the `LostFieldCutsCropAgain` arm of `SetQuirk::run`.
#[test]
fn the_b275_switch_redraws_the_paid_fields_while_b294_is_fixed() {
    let mut g = summer_with_a_late_field(false);
    g.kingdom.campaign.map.set_terrain(11, 10, 11);
    g.kingdom.options.quirks.set_reproduced(Quirk::LostFieldCutsCropAgain, true);
    let c = &mut g.kingdom.counties[1];
    (c.fields_grain_sown, c.fields_grain_standing) = (2, 1);
    g.kingdom.repaint_grain_fields();
    assert_eq!((g.kingdom.campaign.map.terrain[index(10, 10)], late_field(&g)), (11, 11), "B275 reproduced: two paid");
    SetQuirk { quirk: Quirk::LostFieldCutsCropAgain, reproduced: false }.run(&mut g);
    assert_eq!((g.kingdom.campaign.map.terrain[index(10, 10)], late_field(&g)), (11, 2), "B275 fixed: one paid");
}
