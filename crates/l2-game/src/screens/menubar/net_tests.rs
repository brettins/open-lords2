//! C257, C403: what every seat sees in the menus of a network game.

use super::dropdown::DropdownScreen;
use super::items::*;
use crate::game::{Assets, Game};
use crate::input::Event;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::options::Page;
use crate::screens::leave::{Choice, LeaveScreen, Leaving};
use crate::screens::setup::SetupPage;

fn seat(hosting: bool) -> Game {
    let mut g = Game::new(1);
    (g.net.lockstep, g.net.hosting) = (true, hosting);
    g
}

fn file_menu(game: &mut Game) -> Vec<(Item, String)> {
    let assets = Assets::placeholder();
    let ctx = Ctx { game, assets: &assets };
    let rows = rows(ctx.game, 0);
    (0..rows.len()).map(|i| (rows[i].2, item_text(&ctx, 0, i))).collect()
}

/// Ablation: the `(0, true)` arm of `rows` (New Game, Load, Save, Quit).
#[test]
fn the_host_and_a_joiner_see_the_same_file_menu() {
    for hosting in [true, false] {
        let menu = file_menu(&mut seat(hosting));
        assert_eq!(menu.iter().map(|m| m.0).collect::<Vec<_>>(), [Item::Save, Item::LeaveGame]);
        assert_eq!(menu[1].1, "Leave game");
    }
}

#[test]
fn single_player_keeps_the_originals_four() {
    let mut g = Game::new(1);
    let items: Vec<Item> = file_menu(&mut g).iter().map(|m| m.0).collect();
    assert_eq!(items, vec![Item::NewGame, Item::Load, Item::Save, Item::Quit]);
    g.net.lockstep = true;
    let assets = Assets::placeholder();
    let options = rows(Ctx { game: &mut g, assets: &assets }.game, 1);
    assert_eq!(options.len(), 7, "the other menus are unchanged");
}

/// Ablation: `Item::LeaveGame => Replace(Leave)` in `DropdownScreen::run`.
#[test]
fn the_item_opens_the_leave_box_and_its_yes_asks_to_leave() {
    let assets = Assets::placeholder();
    let mut game = seat(true);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let t = super::items::titles(&ctx);
    let r = row_rect(&t, 0, NET_FILE[1].0);
    let mut menu = DropdownScreen::new(0);
    let opened = menu.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
    assert_eq!(opened, Transition::Replace(ScreenId::Leave));
    assert_eq!(LeaveScreen::CHOICES, [Choice::Leave, Choice::Back]);
    let mut leave = LeaveScreen::new();
    let yes = LeaveScreen::rects(&ctx)[0];
    let t = leave.handle(Event::Click { x: yes.x + 4, y: yes.y + 4 }, &mut ctx);
    assert_eq!(t, Transition::Goto(ScreenId::Setup(SetupPage::Title)));
    assert_eq!(ctx.game.leaving, Some(Leaving::Leave));
}

/// Ablation: `AdvancedFarming if lockstep => {}` in `options::page::toggle`.
#[test]
fn advanced_farming_only_shows_in_a_network_game() {
    let assets = Assets::placeholder();
    let mut game = seat(false);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    crate::screens::options::toggle(crate::screens::options::Setting::AdvancedFarming, &mut ctx);
    assert!(ctx.game.net.outbox.is_empty(), "a seat changed the rule for everyone");
    ctx.game.net.lockstep = false;
    let was = ctx.game.kingdom.options.advanced_farming;
    crate::screens::options::toggle(crate::screens::options::Setting::AdvancedFarming, &mut ctx);
    assert_ne!(ctx.game.kingdom.options.advanced_farming, was, "single player still flips it");
}

/// #687: `Menu_AdvancedOptions` (`0x004344F2`). Ablation: the `Page::Advanced` arm of `DropdownScreen::run`; its `map_click_latch`; either half of `Link::is_joiner`.
#[test]
fn a_joiner_is_refused_advanced_options_and_keeps_our_own_box() {
    let assets = Assets::placeholder();
    for (lockstep, hosting, refused) in [(true, false, true), (true, true, false), (false, false, false)] {
        for (item, page) in [(0, Page::Advanced), (5, Page::Enhanced)] {
            let mut game = seat(hosting);
            game.net.lockstep = lockstep;
            let mut ctx = Ctx { game: &mut game, assets: &assets };
            let r = row_rect(&titles(&ctx), 1, MENUS[1].items[item].0);
            let t = DropdownScreen::new(1).handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
            let no = refused && page == Page::Advanced;
            assert_eq!(t, if no { Transition::Pop } else { Transition::Replace(ScreenId::Options(page)) });
            assert_eq!(ctx.game.messages.waiting().last().map(|r| r.group), no.then_some(crate::message::group::NO_ACCESS));
            assert_eq!(ctx.game.map_click_latch, no);
        }
    }
}

/// #687. Ablation: each setting out of the joiner's arm of `options::page::toggle`; `!hosting` in `Link::is_joiner`.
#[test]
fn only_the_host_changes_the_rules_of_a_network_game() {
    use crate::screens::options::{toggle, Setting as S};
    let assets = Assets::placeholder();
    for rule in [S::ArmyForaging, S::Exploration, S::FightHumansOnly, S::SiegePackEvents] {
        for hosting in [false, true] {
            let mut game = seat(hosting);
            toggle(rule, &mut Ctx { game: &mut game, assets: &assets });
            assert_eq!(game.net.outbox.is_empty(), !hosting, "{rule:?}");
        }
    }
}
