//! #133: Classic or Enhanced, asked once and changed from the title page or Options.

use super::*;
use crate::game::{Assets, BattleControls, Game};
use crate::screens::setup::SetupPage;

fn world() -> (Game, Assets) {
    (Game::new(1), Assets::placeholder())
}

fn mid(r: Rect) -> (i32, i32) {
    (r.x + r.w / 2, r.y + r.h / 2)
}

fn click(s: &mut StyleScreen, game: &mut Game, assets: &Assets, r: Rect) -> Transition {
    let (x, y) = mid(r);
    s.handle(Event::Click { x, y }, &mut Ctx { game, assets })
}

/// Ablation: `selected: 1` as `selected: 0` in `StyleScreen::new` and Enter takes Classic.
#[test]
fn enter_on_the_first_start_takes_enhanced_and_moves_on() {
    let (mut game, assets) = world();
    let mut s = StyleScreen::new(Mode::First);
    let t = s.handle(Event::KeyDown(Key::Enter), &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(t, Transition::Pop);
    assert_eq!(Style::of(&game.prefs), Some(Style::Enhanced));
    assert!(game.prefs.style_chosen);
}

/// Ablation: `style.apply` in `pick` for the first start's Classic and the rows stay Custom.
#[test]
fn a_click_on_classic_sets_classic_and_escape_leaves_the_question_open() {
    let (mut game, assets) = world();
    let mut s = StyleScreen::new(Mode::First);
    let t = s.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(t, Transition::Pop);
    assert!(!game.prefs.style_chosen, "asked again next start");
    let mut s = StyleScreen::new(Mode::First);
    let classic = s.buttons()[0];
    assert_eq!(click(&mut s, &mut game, &assets, classic), Transition::Pop);
    assert_eq!(Style::of(&game.prefs), Some(Style::Classic));
    assert!(!game.prefs.wide);
}

/// Ablation: the `_ =>` arm of `pick` falling into `Style::Enhanced`.
#[test]
fn an_upgrade_can_keep_its_rows() {
    let (mut game, assets) = world();
    let before = game.prefs;
    let mut s = StyleScreen::new(Mode::Upgrade);
    assert_eq!(s.buttons().len(), 3);
    let keep = s.buttons()[2];
    assert_eq!(click(&mut s, &mut game, &assets, keep), Transition::Pop);
    assert!(game.prefs.style_chosen);
    assert_eq!(game.prefs.wide, before.wide);
    assert_eq!(Style::of(&game.prefs), None, "still Custom");
    assert_eq!(StyleScreen::new(Mode::First).buttons().len(), 2);
    let (mut fresh, _) = world();
    let mut s = StyleScreen::new(Mode::Upgrade);
    let t = s.handle(Event::KeyDown(Key::Enter), &mut Ctx { game: &mut fresh, assets: &assets });
    assert_eq!((t, Style::of(&fresh.prefs)), (Transition::Pop, None), "Enter keeps an upgrade's rows");
    assert!(fresh.prefs.style_chosen);
}

/// Ablation: drop the `custom && self.pending != Some(style)` guard and the first click applies.
#[test]
fn over_custom_rows_the_panel_names_the_changes_before_a_second_click_applies_them() {
    let (mut game, assets) = world();
    let mut s = StyleScreen::new(Mode::Panel);
    let enhanced = s.buttons()[1];
    assert_eq!(click(&mut s, &mut game, &assets, enhanced), Transition::Stay);
    assert_eq!(s.pending(), Some(Style::Enhanced));
    assert!(!game.prefs.sharp_text, "nothing changed yet");
    let line = note(&Ctx { game: &mut game, assets: &assets }, s.pending());
    assert!(line.contains("Sharp text") && line.contains("again"), "{line}");
    assert_eq!(click(&mut s, &mut game, &assets, enhanced), Transition::Stay, "the panel stays up");
    assert_eq!(Style::of(&game.prefs), Some(Style::Enhanced));
    let classic = s.buttons()[0];
    click(&mut s, &mut game, &assets, classic);
    assert_eq!(Style::of(&game.prefs), Some(Style::Classic), "Enhanced to Classic needs no second click");
}

fn press_row(s: &mut StyleScreen, game: &mut Game, assets: &Assets, i: usize) -> Transition {
    let (x, y) = mid(s.row_hit(i));
    let mut ctx = Ctx { game, assets };
    s.handle(Event::Click { x, y }, &mut ctx);
    s.handle(Event::Release { x, y }, &mut ctx);
    let mut out = Transition::Stay;
    for _ in 0..crate::press::DELAYED_FRAMES {
        let t = s.update(&mut ctx);
        if out == Transition::Stay {
            out = t;
        }
    }
    out
}

/// Ablation: `part.set(&mut ctx.game.prefs, !on)` in `fire`, or the `Row::OriginalBugs` arm.
#[test]
fn a_row_flips_its_own_setting_and_the_last_opens_the_bugs_page() {
    let (mut game, assets) = world();
    let mut s = StyleScreen::new(Mode::Panel);
    let i = ROWS.iter().position(|r| *r == Row::Part(Part::ModernControls)).unwrap();
    assert_eq!(press_row(&mut s, &mut game, &assets, i), Transition::Stay);
    assert_eq!(game.prefs.battle_controls, BattleControls::Modern);
    let bugs = ROWS.len() - 1;
    let t = press_row(&mut s, &mut game, &assets, bugs);
    assert_eq!(t, Transition::Push(ScreenId::Options(Page::Quirks)));
    let (x, y) = mid(s.ok_hit());
    let t = s.handle(Event::Release { x, y }, &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(t, Transition::Pop);
}

/// Ablation: drop `v.push((TITLE_PLATE, Action::Style))` from the title page's hotspots.
#[test]
fn the_title_pages_plate_opens_the_panel() {
    let (mut game, assets) = world();
    let mut m = crate::screen::Machine::new(ScreenId::Setup(SetupPage::Title));
    let (x, y) = mid(TITLE_PLATE);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    m.handle(Event::Pointer { x, y }, &mut ctx);
    m.handle(Event::Click { x, y }, &mut ctx);
    m.handle(Event::Release { x, y }, &mut ctx);
    assert_eq!(m.top_id(), Some(ScreenId::Style(Mode::FrontPanel)));
    assert!(TITLE_PLATE.y >= 250, "below the original's box");
}

/// Ablation: the `(1, _, _)` arm of `menubar::rows`.
#[test]
fn the_options_drop_down_ends_with_classic_or_enhanced() {
    use crate::screens::menubar::{rows, row_rect, titles, DropdownScreen, Item};
    let (mut game, assets) = world();
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let options = rows(ctx.game, 1);
    assert_eq!(options.len(), 6);
    let (y, _, item) = options[5];
    assert_eq!(item, Item::Style);
    let r = row_rect(&titles(&ctx), 1, y);
    let mut menu = DropdownScreen::new(1);
    let t = menu.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Style(Mode::Panel)));
}
