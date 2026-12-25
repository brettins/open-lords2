#![allow(unused_imports)]
use super::*;
use super::population::*;
use super::tax::*;
use super::turns_and_sidebar::*;
use super::*;
use super::strip_and_sidebar::*;
use super::drawing_and_emboss::*;
use super::produce_and_pastures::*;
use super::layout_and_labels::*;
use common::*;
use l2_game::game::Assets;
use l2_game::game::MAX_TAX_RATE;
use l2_game::input::Event;
use l2_game::input::Key;
use l2_game::screen::Ctx;
use l2_game::screen::Machine;
use l2_game::screen::Screen;
use l2_game::screen::ScreenId;
use l2_game::screen::Transition;
use l2_game::screens::county::{self as county};
use l2_game::screens::county::CountyScreen;
use l2_game::screens::county::Panel;
use l2_game::screens::map;
use l2_game::screens::map::MapScreen;
use l2_game::screens::village::{self as village_screen};
use l2_game::screens::village::VillageScreen;
use l2_game::shell::font;
use l2_game::Game;
use l2_view::campaign;
use l2_view::Canvas;

#[test]
fn the_ration_split_slider_sets_the_field_the_original_sets() {
    let (mut game, assets) = world!();
    let mut screen = CountyScreen::new(8, Panel::Tax);
    screen.open(Panel::Ration);

    let track = county::split_track();
    send(&mut screen, &mut game, &assets, Event::Click { x: track.x + 37, y: track.y + 8 });
    assert_eq!(game.kingdom.counties[8].ration_split, 37, "the track jumps to mouseX - 224");

    let down = county::split_down_button();
    send(&mut screen, &mut game, &assets, Event::Click { x: down.centre_x(), y: down.y + 8 });
    assert_eq!(game.kingdom.counties[8].ration_split, 36, "the left cap steps down one");

    let up = county::split_up_button();
    for _ in 0..3 {
        send(&mut screen, &mut game, &assets, Event::Click { x: up.centre_x(), y: up.y + 8 });
    }
    assert_eq!(game.kingdom.counties[8].ration_split, 39);

    let a = draw(&mut screen, &mut game, &assets);
    game.kingdom.counties[8].ration_split = 90;
    let b = draw(&mut screen, &mut game, &assets);
    assert!(a.diff_count(&b) > 0, "the knob moves with the value");
}

#[test]
fn moving_the_ration_slider_changes_a_number_on_the_panel_in_the_same_frame() {
    let (mut game, assets) = world!();
    let county = 8; // the player's, in the England turn-one fixture
    assert_eq!(game.kingdom.counties[county].owner, game.player);

    game.kingdom.counties[county].herd = 20;
    game.kingdom.counties[county].grain = 400;

    let mut screen = CountyScreen::new(county as u8, Panel::Ration);
    let track = county::split_track();

    send(&mut screen, &mut game, &assets, Event::Click { x: track.x, y: track.y + 8 });
    let before = draw(&mut screen, &mut game, &assets);
    let split_before = game.kingdom.counties[county].ration_split;

    send(&mut screen, &mut game, &assets, Event::Click { x: track.x + 4, y: track.y + 8 });
    for step in (4..=track.w).step_by(8) {
        send(
            &mut screen,
            &mut game,
            &assets,
            Event::Pointer { x: track.x + step, y: track.y + 8 },
        );
    }
    send(&mut screen, &mut game, &assets, Event::Release { x: track.x + track.w, y: track.y + 8 });
    let after = draw(&mut screen, &mut game, &assets);

    assert_ne!(
        game.kingdom.counties[county].ration_split, split_before,
        "the drag did not reach the field at all",
    );

    let masked = |c: &l2_view::Canvas, other: &l2_view::Canvas| {
        let mut n = 0usize;
        for y in 0..l2_view::canvas::HEIGHT {
            for x in 0..l2_view::canvas::WIDTH {
                let (xi, yi) = (x as i32, y as i32);
                let in_slider = yi >= track.y - 8
                    && yi < track.y + track.h + 8
                    && xi >= track.x - 64
                    && xi < track.x + track.w + 64;
                if !in_slider && c.at(x, y) != other.at(x, y) {
                    n += 1;
                }
            }
        }
        n
    };
    let changed = masked(&before, &after);
    assert!(
        changed > 0,
        "the slider moved and nothing else on the panel did. The thumb is not the \
         effect: Ration_SetSplit runs the food pass on the spot, so `Eaten`, `Achieved` \
         and the happiness deltas move with it. docs/decisions.md C118.",
    );
}


/// `Ui_DrawHappinessDelta` (`0x0041AC95`) at (340, 186), the health row: `Ui_DrawDelta` (`0x00402E0C`)
/// in mode 1 leads a zero with `'@'`, as wide as `Ui_DrawText`'s blank, 4 (`00400000.c:1381`, `:1131`) `[V]`.
/// Ablation: the `'@'` lead in `happiness_delta`.
#[test]
fn a_zero_happiness_delta_keeps_the_blank_sign_column() {
    let (mut game, assets) = world!();
    let county = 8usize;
    game.kingdom.counties[county].d_hap_health = 0;
    let mut m = over_the_map(ScreenId::County(county as u8, Panel::Ration));
    let canvas = draw_stack(&mut m, &mut game, &assets);
    let row = crop(&canvas, 340, 180, 60, 24);
    let digits = body_width(&assets, "(") + 4 + 4;
    assert_eq!(find_body(&row, &assets, "0", font::TEXT).map(|p| p.0), Some(digits));
}

/// `Trade_DrawPanel` calls `Ui_DrawHappinessDelta` (`0x0041AC95`) at `g_penAdvance + 0x90`, 0x6E
/// (`00410000.c:2520`): the empty prefix advances the pen 4 past the bracket (`00400000.c:1191`) `[V]`.
/// Ablation: `after_bracket + TRAILING` in `happiness_delta` without the `+ TRAILING`.
#[test]
fn the_ale_preview_stands_four_pixels_right_of_its_bracket() {
    use l2_game::screens::merchant::{ceiling_button, TradeScreen};
    let (mut game, assets) = world!();
    let county = 8usize;
    game.kingdom.counties[county].population = 1000;
    game.kingdom.realms[game.player as usize].gold = 1000;
    let units = &mut game.kingdom.campaign.units;
    let id = units.iter().find(|(_, u)| u.kind == l2_kingdom::UnitKind::Merchant).expect("a merchant").0;
    units.get_mut(id).unwrap().county = county as u8;
    let mut panel = TradeScreen::new(id, l2_kingdom::trade::Good::Ale.id() as u8);
    let max = ceiling_button();
    send(&mut panel, &mut game, &assets, Event::Click { x: max.x + 2, y: max.y + 2 });
    let canvas = draw(&mut panel, &mut game, &assets);
    let after = body_width(&assets, "(") + 4;
    let row = crop(&canvas, 0x88, 0x66, 0x180, 32);
    let five = 0x88 + find_body(&row, &assets, "+5", font::TEXT).expect("the preview").0;
    let bracket = crop(&canvas, five - after, 0x66, 2 * after, 32);
    assert_eq!(find_body(&bracket, &assets, "(", font::TEXT).map(|p| p.0), Some(0));
}
