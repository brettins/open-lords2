//! #544: a skirmish lord flies his own shield, `g_battleLordShield` (`0x004D4CA8`), read by `FUN_0042BA40`.
use super::skirmish_tests::page12;
use super::*;
use l2_game::screens::ratings::skirmish_opponent;
use l2_game::screens::setup::skirmish::Skirmish;
use l2_view::Canvas;

const GO: (i32, i32) = (600, 440);

fn foe_shield_in_battle(s: &mut SetupScreen, game: &mut Game, assets: &Assets) -> u8 {
    assert_eq!(click(s, game, assets, GO.0, GO.1), Transition::Push(ScreenId::Battlefield));
    game.kingdom.realms[skirmish_opponent(game.player) as usize].shield_index
}

/// The four lords against the five shields. Rows 0 to 3 of category 0 are the Baron, the Knight, the
/// Countess and the Bishop. Ablation: `foe_shield` without its equality test.
#[test]
fn each_lord_has_his_shield_and_the_alternate_when_the_player_holds_it() {
    let shields = |row| {
        let s = Skirmish { row, ..Skirmish::default() };
        [1, 2, 3, 4, 5].map(|mine| s.foe_shield(mine))
    };
    assert_eq!(shields(1), [2, 4, 2, 2, 2], "the Knight");
    assert_eq!(shields(0), [5, 1, 1, 1, 1], "the Baron");
    assert_eq!(shields(2), [5, 5, 5, 5, 1], "the Countess");
    assert_eq!(shields(3), [4, 4, 4, 2, 4], "the Bishop");
}

/// Ablation: the `shield_index` write in `go_skirmish`; the foe keeps the realm's 3.
#[test]
fn go_gives_the_foe_his_lords_shield() {
    let (mut game, assets) = world!();
    let me = game.player as usize;
    let foe = skirmish_opponent(game.player) as usize;
    for (row, mine, theirs) in [(0, 1, 5), (0, 4, 1), (2, 1, 5), (3, 1, 4)] {
        game.kingdom.realms[me].shield_index = mine;
        game.kingdom.realms[foe].shield_index = 3;
        let mut s = page12(&mut game, &assets);
        s.skirmish_mut().pick_row(row);
        assert_eq!(foe_shield_in_battle(&mut s, &mut game, &assets), theirs, "row {row}, player on {mine}");
        assert_eq!(game.kingdom.realms[me].shield_index, mine);
    }
}

/// `FUN_00433155` `00430000.c:833`, `FUN_004330C6`: page 4's *Continue* gives the player's realm the shield he
/// picked. Ablation: the write in `continue_pressed`; the player keeps the last game's 5 and the Baron takes 1.
#[test]
fn the_shield_picked_on_page_4_is_the_players_in_a_skirmish() {
    let (mut game, assets) = world!();
    let me = game.player as usize;
    game.kingdom.realms[me].shield_index = 5;
    let mut s = SetupScreen::new(SetupPage::Options);
    s.set_troops(super::skirmish_tests::table());
    click(&mut s, &mut game, &assets, 320, 174);
    assert_eq!(s.page(), SetupPage::Shield);
    click(&mut s, &mut game, &assets, 0x150 + 96, 0xD7 + 12);
    assert_eq!(s.page(), SetupPage::Skirmish);
    assert_eq!(game.kingdom.realms[me].shield_index, 1, "red is lit when page 4 opens");
    assert_eq!(foe_shield_in_battle(&mut s, &mut game, &assets), 5, "so the Baron takes blue");
}

/// `FUN_00420DE4` `00420000.c:337-362`: the *Cust.* page draws the shields the battle will have, whatever the
/// foe's realm last held. Ablation: draw the foe's from his realm.
#[test]
fn the_cust_page_shows_the_foes_shield_before_go() {
    let (mut game, assets) = world!();
    let me = game.player as usize;
    let foe = skirmish_opponent(game.player) as usize;
    game.kingdom.realms[me].shield_index = 1;
    let mut s = page12(&mut game, &assets);
    s.skirmish_mut().custom = true;
    let mut picture = |stale: u8| {
        game.kingdom.realms[foe].shield_index = stale;
        let mut canvas = Canvas::new(640, 480);
        s.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        canvas
    };
    let first = picture(3);
    let second = picture(2);
    assert!(first.pixels == second.pixels, "the realm's old shield is not drawn");
    let sheet = assets.shell.sheet("Misc_ske.PL8").expect("the page's sheet");
    let blue = sheet.frame(5 + 0xD).expect("shield 5's plate");
    let mut stamped = first.clone();
    stamped.blit(&blue, 0xE6, 0x152);
    assert!(stamped.pixels == first.pixels, "the Baron's plate is blue");
}
