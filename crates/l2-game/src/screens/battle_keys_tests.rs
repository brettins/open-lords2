//! Issue 205: the list opens from a Modern battle's Help menu alone and fits its window.

use super::*;
use crate::battlefield::LiveBattle;
use crate::game::{Assets, BattleControls, Game};
use crate::screens::menubar::{row_rect, rows, titles, DropdownScreen};
use l2_sim::{runner::Army, Troop};

const HELP: usize = 2;

fn in_battle(controls: BattleControls) -> Game {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| Army { troops: &[(Troop::Peasants, 8u16)], owner, human: true };
    let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 0x5EED, army(1), army(2));
    let mut live = LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
    live.latch_controls(controls);
    let mut game = Game::new(1);
    game.battle = Some(Box::new(live));
    game
}

/// Ablate the `is_modern` arm of `rows`: a Classic battle and the map get an eighth row. Ablate
/// `Item::BattleKeys` in `MENUS`: a Modern battle has seven.
#[test]
fn only_a_modern_battles_help_menu_has_the_row_and_it_opens_the_list() {
    assert_eq!(rows(&Game::new(1), HELP).len(), 7, "the map");
    assert_eq!(rows(&in_battle(BattleControls::Classic), HELP).len(), 7, "a Classic battle");
    let (mut game, assets) = (in_battle(BattleControls::Modern), Assets::placeholder());
    assert_eq!(rows(&game, HELP).len(), 8, "a Modern battle");
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let r = row_rect(&titles(&ctx), HELP, 140);
    let t = DropdownScreen::new(HELP).handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::BattleKeys));
}

/// Ablate either arm of `handle`: that click leaves the list up.
#[test]
fn ok_and_the_right_button_close_the_list() {
    let (mut game, assets) = (in_battle(BattleControls::Modern), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = BattleKeysScreen;
    assert_eq!(s.handle(Event::Click { x: 100, y: 100 }, &mut ctx), Transition::Stay);
    assert_eq!(s.handle(Event::Click { x: OK.0 + 4, y: OK.1 + 4 }, &mut ctx), Transition::Pop);
    assert_eq!(s.handle(Event::RightClick { x: 100, y: 100 }, &mut ctx), Transition::Pop);
}

/// Measured in the install's own font. Lengthen a gesture past `DOES_X`, or a row past the OK button.
#[test]
fn every_row_fits_its_column_and_the_window() {
    let dir = l2_testkit::install!();
    let bytes = std::fs::read(dir.join(font::BODY)).expect("Fntl2_14.pl8");
    let f = crate::shell::Font::new(bytes, 16).expect("Fntl2_14.pl8 decodes");
    for (gesture, does) in ROWS {
        let column = if does.is_empty() { OK.0 } else { DOES_X };
        assert!(GESTURE_X + f.width(gesture) + 8 <= column, "{gesture}");
        assert!(DOES_X + f.width(does) + 8 <= OK.0, "{does}");
    }
    assert!(TOP + ROWS.len() as i32 * ROW_H <= BOX_Y + (BOX.3 - 1) * 16);
}

/// Ablate `S::BattleKeys` in `tooltip::screen_byte`'s `None` arm (0x31, the campaign's tips): *Go to
/// treasury* answers beside OK. Ablate `BattleKeys => 0x31` in `screen_byte`: the battle runs on.
#[test]
fn the_list_shows_no_campaign_tip_and_holds_the_battle() {
    use crate::screens::options::Page;
    use crate::turn_clock::screen_byte;
    assert_eq!(crate::tooltip::screen_byte(ScreenId::BattleKeys, &in_battle(BattleControls::Modern), None), None);
    assert_eq!(screen_byte(ScreenId::BattleKeys), screen_byte(ScreenId::Options(Page::Help)));
}
