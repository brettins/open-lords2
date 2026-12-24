use super::*;
use l2_kingdom::field::{terrain, FieldType};
use l2_kingdom::map::{flags, index};
use l2_kingdom::report::SeasonReport;
use l2_kingdom::{land, Pass};

const A: (u8, u8) = (20, 20);
const C: (u8, u8) = (21, 20);

fn two_fields(quirks: Quirks, a: u8, c: u8) -> Kingdom {
    let mut k = furnished_kingdom(11);
    k.options.quirks = quirks;
    for ((x, y), terrain) in [(A, a), (C, c)] {
        k.campaign.map.set_county(x, y, 3);
        k.campaign.map.set_flags(x, y, flags::FARMLAND);
        k.campaign.map.set_terrain(x, y, terrain);
    }
    k
}

fn tick(k: &mut Kingdom, season: u8) -> (u8, u8) {
    (k.season, k.season_next) = (season, season + 1);
    k.run_pass(Pass::GrainSeasonTick, &mut SeasonReport::new());
    (k.campaign.map.terrain_at(A.0, A.1), k.campaign.map.terrain_at(C.0, C.1))
}

fn summer_after_a_late_paint(quirks: Quirks) -> (u8, u8) {
    let mut k = two_fields(quirks, 11, 2);
    let c = &mut k.counties[3];
    (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 0], 2, 1, 1);
    tick(&mut k, 2)
}

/// Ablation: seasonal.rs passing Quirks::FAITHFUL to grain_repaint_fields.
#[test]
fn b294_a_field_painted_after_the_sowing_grows_on_the_map_only_while_reproduced() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    assert_eq!(summer_after_a_late_paint(faithful), (11, 11), "reproduced");
    assert_eq!(summer_after_a_late_paint(fixed), (11, 2), "fixed");
}

/// Ablation: dropping `season != Season::Spring &&` in grain_repaint_fields.
#[test]
fn b294_the_sowing_is_drawn_as_the_original_draws_it_either_way() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    for quirks in [faithful, fixed] {
        let mut k = two_fields(quirks, 2, 2);
        k.counties[3].fields_grain = 2;
        let (a, c) = tick(&mut k, 1);
        assert_eq!(c, a, "{quirks:?}");
        assert_ne!(c, 2, "{quirks:?}");

        let mut k = two_fields(quirks, 2, 11);
        let county = &mut k.counties[3];
        (county.crop, county.fields_grain_sown, county.fields_grain_standing, county.sow_shortfall) =
            ([5, 60, 0], 1, 1, true);
        land::grain_repaint_fields(3, &k.counties[3], Season::Spring, quirks, &mut k.campaign.map);
        let short = (k.campaign.map.terrain_at(A.0, A.1), k.campaign.map.terrain_at(C.0, C.1));
        assert_eq!(short, (7, 2), "{quirks:?}: a short sowing greens the first tile in index order");
    }
}

fn brushed_sown_field(quirks: Quirks) -> u8 {
    let mut k = two_fields(quirks, 11, 2);
    let tile = index(A.0, A.1);
    k.counties[3].set_field_tile(0, Some(tile));
    k.paint_field(3, tile, FieldType::Grain).unwrap();
    k.campaign.map.terrain_at(A.0, A.1)
}

fn summer_after_brushing(quirks: Quirks, strokes: &[((u8, u8), FieldType)]) -> (u8, u8) {
    let mut k = two_fields(quirks, 11, terrain::FALLOW);
    for (slot, (x, y)) in [A, C].into_iter().enumerate() {
        k.counties[3].set_field_tile(slot, Some(index(x, y)));
    }
    let c = &mut k.counties[3];
    (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 0], 1, 1, 1);
    let farmers = k.counties[3].labour;
    for &((x, y), brush) in strokes {
        k.paint_field(3, index(x, y), brush).unwrap();
    }
    k.counties[3].labour = farmers;
    tick(&mut k, 2)
}

/// `Grain_FieldShare` 0x0044D281 pays for a bare field while fieldsGrain < +0x202.
/// Ablation: repaint_paid_fields leaving the bare tiles out, as a sweep from 3 does.
#[test]
fn b294_a_bare_field_the_crop_pays_for_is_drawn_growing_either_way() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    let undo = [(A, FieldType::Fallow), (A, FieldType::Grain)];
    let (grown, _) = summer_after_brushing(faithful, &undo);
    assert_ne!(grown, 2, "reproduced");
    assert_eq!(summer_after_brushing(fixed, &undo), (grown, terrain::FALLOW), "brushed away and back");

    let swap = [(A, FieldType::Fallow), (C, FieldType::Grain)];
    assert_eq!(summer_after_brushing(faithful, &swap), (terrain::FALLOW, grown), "reproduced");
    assert_eq!(summer_after_brushing(fixed, &swap), (terrain::FALLOW, grown), "in place of a ploughed one");
}

/// Ablation: removing the B294 skip in field::set_type.
#[test]
fn b294_the_grain_brush_keeps_a_sown_fields_stage_only_when_fixed() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    assert_eq!(brushed_sown_field(faithful), 2, "reproduced");
    assert_eq!(brushed_sown_field(fixed), 11, "fixed");
}

/// Ablation: grain_repaint_fields passing `fields_grain_sown` as `paid` with B275 fixed.
#[test]
fn b294_with_b275_fixed_a_field_painted_after_a_raid_stays_bare() {
    let summer = |b275_fixed: bool| {
        let mut quirks = pair(Quirk::UnsownFieldLooksSown).1;
        quirks.set_reproduced(Quirk::LostFieldCutsCropAgain, !b275_fixed);
        let mut k = two_fields(quirks, 11, 2);
        let c = &mut k.counties[3];
        (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 0], 2, 2, 1);
        tick(&mut k, 2)
    };
    let (grown, late) = summer(false);
    assert_ne!(late, 2, "B275 reproduced: the late field stops the cut, so it is paid for");
    assert_eq!(summer(true), (grown, 2), "B275 fixed: the crop pays for +0x206 fields");
}

fn terrain_pair(k: &Kingdom) -> (u8, u8) {
    (k.campaign.map.terrain_at(A.0, A.1), k.campaign.map.terrain_at(C.0, C.1))
}

/// #109 [I]: with nothing changed since the tick, the stage worked out mid-season is the tick's; Winter reads `crop[2]`.
/// Ablation: `repaint_grain_fields` taking another season than `self.season()`.
#[test]
fn b294_a_repaint_mid_season_draws_what_the_last_tick_drew() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    for (quirks, season) in [(faithful, 2), (fixed, 2), (faithful, 3), (fixed, 3), (faithful, 4), (fixed, 4)] {
        let mut k = two_fields(quirks, 11, 2);
        let c = &mut k.counties[3];
        (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 60], 2, 1, 1);
        let drawn = tick(&mut k, season);
        k.repaint_grain_fields();
        assert_eq!(terrain_pair(&k), drawn, "{quirks:?} season {season}");
    }
}

/// #109. Ablation: the call in `SetQuirk::run`, `Kingdom::repaint_grain_fields` returning early.
#[test]
fn b294_the_switch_redraws_a_late_field_at_once_both_ways() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    let mut k = two_fields(faithful, 11, 2);
    let c = &mut k.counties[3];
    (c.crop, c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = ([10, 120, 0], 2, 1, 1);
    assert_eq!(tick(&mut k, 2), (11, 11), "reproduced");
    k.options.quirks = fixed;
    k.repaint_grain_fields();
    assert_eq!(terrain_pair(&k), (11, 2), "fixed, drawn bare at once");
    k.options.quirks = faithful;
    k.repaint_grain_fields();
    assert_eq!(terrain_pair(&k), (11, 11), "reproduced again, drawn growing at once");
}

/// Ablation: the `!land::b294_shows(season)` return in `repaint_grain_fields`.
#[test]
fn b294_the_switch_leaves_a_spring_map_alone() {
    let (faithful, fixed) = pair(Quirk::UnsownFieldLooksSown);
    let mut k = two_fields(faithful, 11, 2);
    k.counties[3].crop = [10, 120, 0];
    (k.season, k.season_next) = (1, 2);
    k.options.quirks = fixed;
    k.repaint_grain_fields();
    assert_eq!(terrain_pair(&k), (11, 2));
}
