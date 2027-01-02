use super::*;
use l2_game::input::Event;
use l2_game::screen::Ctx;
use l2_game::screen::Screen;
use l2_game::screens::map::MapScreen;
use l2_view::Canvas;

/// `FUN_0041062E` (wood): `Ui_DrawDelta(next, 0, " ", " ", 0x22C, pitch*row +
/// 0x139, &g_font10, 0xFA, 0xF9)` inside `g_dropShadow = 1`. The coordinate is
/// typed from that line, and wood is made the column's only row, so `row` is 0.
#[test]
fn the_industry_forecast_is_a_dropped_font_10_number() {
    let (mut game, assets) = world!();
    const POS: u8 = 0xFA;
    let ten = assets.shell.ten.as_ref().expect("Font_10.pl8");
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");

    let county = 8;
    game.select(county as u8);
    {
        let c = &mut game.kingdom.counties[county];
        for i in &mut c.industry {
            i.enabled = false;
        }
        c.castle_degraded = 0;
        c.industry[l2_kingdom::tables::Commodity::Wood.index()].enabled = true;
        c.industry[l2_kingdom::tables::Commodity::Wood.index()].next_season = 5;
    }
    let canvas = draw(&mut MapScreen::new(), &mut game, &assets);

    let wood = find_font_text(&canvas, ten, "+5 ", POS).expect("the wood forecast, in Font_10.pl8");
    assert_eq!(wood, (0x22C + 8, 0x139), "FUN_0041062E's delta, row 0");
    assert!(is_dropped(&canvas, ten, "+5 ", wood), "g_dropShadow is set around the wood row");
    assert!(find_font_text(&canvas, small, "+5 ", POS).is_none(), "and not in Fntl2_9.pl8");
}

/// `CountyStrip_DrawCastleIcon` (`0x004107D1`), with the materials paid:
///
/// The castle is the column's only row, so `row` is 0 and `nudge` is 6 (the
/// function's `DAT_0056D68C < 2`). Coordinates are typed from the lines above.
///
/// Ablations, all run: drawing the number as `"{seasons} "` with no lead finds
/// the digits at `(572, 320)`, not `(576, 320)`; pointing `small_dropped` at
/// `shell.ten` loses the word (*"Seasons" is not on the castle cell*);
/// deleting the shadow blit from `Font::draw_dropped` fails the number's shadow
/// claim. Two assertions were never separately red and say so: the word's ink
/// count cannot fail while its glyph search passes, and the word's shadow claim
/// sits behind the number's, which fires first on the same ablation.
#[test]
fn the_castle_cell_puts_its_number_in_font_10_and_its_word_in_fntl2_9() {
    let (mut game, assets) = world!();
    const POS: u8 = 0xFA;
    let ten = assets.shell.ten.as_ref().expect("Font_10.pl8");
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");

    let county = 8;
    game.select(county as u8);
    {
        let c = &mut game.kingdom.counties[county];
        for i in &mut c.industry {
            i.enabled = false;
        }
        c.castle_degraded = 1;
        c.castle_switch = true;
        c.castle_stone_owed = 0;
        c.castle_wood_owed = 0;
        c.labour[l2_kingdom::tables::JOB_CASTLE_BUILDING] = 0;
    }
    let seasons = l2_kingdom::industry::castle_seasons_left(
        &game.kingdom.tables,
        &game.kingdom.counties[county],
    );
    assert_eq!(seasons, 100, "setup: an unstaffed castle is a hundred seasons off");
    let canvas = draw(&mut MapScreen::new(), &mut game, &assets);

    let number = find_font_text(&canvas, ten, "100 ", POS).expect("the seasons, in Font_10.pl8");
    assert_eq!(number, (0x23C + 4, 0x13A + 6), "lead ' ' at 0x23C, digits after; nudge 6");
    assert!(is_dropped(&canvas, ten, "100 ", number), "g_dropShadow is set around the castle cell");

    // The word: group 8 index 0x43, plural because the value is not 1.
    let noun = assets.shell.text(8, 0x43).to_string();
    assert!(
        noun.chars().any(|c| c.is_ascii_lowercase()),
        "setup: L2.eng 8/0x43 should be a lowercase-bearing word, got {noun:?}"
    );
    let at = find_font_text(&canvas, small, &noun, POS)
        .unwrap_or_else(|| panic!("{noun:?} is not on the castle cell in Fntl2_9.pl8"));
    assert_eq!(at, (0x234, 0x146 + 6), "Ui_DrawUnitNoun's x and y");
    let (w, h) = (small.width(&noun), small.height(&noun));
    let drawn = ink_in(&canvas, at.0, at.1, w, h, POS);
    assert!(drawn >= 20, "{noun:?} must render something in its box: {drawn} pixels of 0xFA");
    assert!(is_dropped(&canvas, small, &noun, at), "and the word is dropped too");
}

/// B354, C480: `CountyStrip_DrawCastleIcon` (`0x004107D1`) with a bill the store covers. Ablations: the switch in
/// `says_paid_at_season_end`; `paid` in `draw_castle_row`; the season added, and `labour > 0`, in `paid_castle_seasons`;
/// `as u8` in `draw_castle_row`; what is owed put back to `castle_materials_percent` in `paid_at_season_end`.
#[test]
fn a_castle_the_store_can_pay_for_counts_its_seasons_instead_of_needed() {
    let (mut game, assets) = world!();
    let ten = assets.shell.ten.as_ref().expect("Font_10.pl8");
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    let (county, job) = (8, l2_kingdom::tables::JOB_CASTLE_BUILDING);
    game.select(county as u8);
    let owner = usize::from(game.kingdom.counties[county].owner);
    for c in game.kingdom.counties.iter_mut().filter(|c| usize::from(c.owner) == owner) {
        c.castle_degraded = 0;
        c.industry[2].next_season = 0;
    }
    let c = &mut game.kingdom.counties[county];
    c.industry.iter_mut().for_each(|i| i.enabled = false);
    (c.castle_degraded, c.castle_switch, c.population, c.industry_share) = (1, true, 400, 50);
    (c.castle_wood_owed, c.castle_wood_total, c.castle_stone_owed, c.castle_stone_total) = (64, 400, 0, 40);
    (c.castle_work_left, c.castle_work_total) = (200, 200);
    c.labour_share[job] = 100;
    let mut says = |owed: i32, wood: i32, builders: i32, fixed: bool, seasons: &str| {
        game.kingdom.counties[county].castle_wood_owed = owed;
        game.kingdom.realms[owner].wood = wood;
        game.kingdom.counties[county].labour[job] = builders;
        game.presentation_quirks.castle_panel_says_when_it_is_paid = fixed;
        let canvas = draw(&mut MapScreen::new(), &mut game, &assets);
        let needed = find_font_text(&canvas, small, assets.shell.text(71, 18), 0xFA).is_some();
        (needed, find_font_text(&canvas, ten, seasons, 0xFA).is_some())
    };
    assert_eq!(says(64, 64, 81, true, "3 "), (false, true), "200 over 81 builders");
    assert_eq!(says(64, 63, 81, true, "3 "), (true, false), "one short");
    assert_eq!(says(64, 64, 81, false, "3 "), (true, false), "the bug kept");
    assert_eq!(says(64, 64, 0, true, "2 "), (false, true), "200 builders come next season");
    assert_eq!(says(1, 1, 81, true, "3 "), (false, true), "1 of 400 owed rounds to paid");
    game.kingdom.counties[county].castle_work_left = 300;
    game.kingdom.counties[county].labour[job] = 1;
    let canvas = draw(&mut MapScreen::new(), &mut game, &assets);
    assert!(find_font_text(&canvas, ten, "44 ", 0xFA).is_some(), "300 seasons in the byte");
}

/// A player: *"in the original, the text 'END TURN' would disappear when you
/// click it, until the new turn was ready."* `Screen_DrawEndTurn`
/// (`0x0041A734`) blits the strip unconditionally and draws the label only when
/// `g_realms[g_localPlayer].aiStep < 999` — `Turn_End` (`0x0043AC23`) sets that
/// to 999 on the click and `Turn_BeginPlayersTurn` puts it back to 0 at the top
/// of the next turn. So it is a **conditional draw**, and the interval is
/// exactly *turn in flight*.
#[test]
fn the_end_turn_label_disappears_while_the_turn_runs() {
    let (mut game, assets) = world!();
    game.select(8);
    let mut screen = MapScreen::new();

    let label_band = |canvas: &Canvas| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 460..480usize {
            for x in 478..640usize {
                out.push(canvas.at(x, y));
            }
        }
        out
    };

    let idle = draw(&mut screen, &mut game, &assets);
    let idle_again = draw(&mut screen, &mut game, &assets);
    assert_eq!(label_band(&idle), label_band(&idle_again), "an idle repaint is idempotent");

    send(&mut screen, &mut game, &assets, Event::Click { x: 500, y: 470 });
    {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        screen.update(&mut ctx);
    }
    assert!(
        l2_game::turn::turn_in_flight(&game),
        "the click should have started a turn, or this test asserts nothing",
    );
    let running = draw(&mut screen, &mut game, &assets);
    assert_ne!(
        label_band(&idle),
        label_band(&running),
        "the End Turn strip is unchanged while the turn runs, so the label never went",
    );

    run_turn(&mut screen, &mut game, &assets);
    assert!(!l2_game::turn::turn_in_flight(&game), "the turn should have finished");
    let done = draw(&mut screen, &mut game, &assets);
    assert_eq!(
        label_band(&idle),
        label_band(&done),
        "the label did not come back the way it went",
    );
}

