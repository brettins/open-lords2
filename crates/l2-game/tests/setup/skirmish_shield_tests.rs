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

fn picture(s: &mut SetupScreen, game: &mut Game, assets: &Assets) -> Canvas {
    let mut canvas = Canvas::new(640, 480);
    s.draw(&Ctx { game, assets }, &mut canvas);
    canvas
}

/// Whether `frame` of `g_miscCtySheet` is on the page at `at`: drawing it again changes nothing.
fn shows(page: &Canvas, assets: &Assets, frame: usize, at: (i32, i32)) -> bool {
    let sheet = assets.shell.sheet("Misc_ske.PL8").expect("the page's sheet");
    let mut again = page.clone();
    again.blit(&sheet.frame(frame).expect("the plate"), at.0, at.1);
    again.pixels == page.pixels
}

/// `FUN_00420DE4` `00420000.c:337-362`: *Cust.* draws the shields the battle will have, whatever the foe's
/// realm last held, and the defender's small one. Ablations: the foe's shield from his realm; swap
/// `shield1` and `shield2` in `attacker`.
#[test]
fn the_cust_page_shows_the_shields_the_battle_will_have() {
    let (mut game, assets) = world!();
    let foe = skirmish_opponent(game.player) as usize;
    game.kingdom.realms[game.player as usize].shield_index = 1;
    game.kingdom.realms[foe].shield_index = 3;
    let mut s = page12(&mut game, &assets);
    s.skirmish_mut().custom = true;
    let page = picture(&mut s, &mut game, &assets);
    assert!(shows(&page, &assets, 1 + 0xD, (0xE6, 0x73)), "the player is red");
    assert!(shows(&page, &assets, 5 + 0xD, (0xE6, 0x152)), "the Baron is blue");
    assert!(shows(&page, &assets, 1 + 0x12, (0x114, 0x1AF)), "the player defends");
    s.skirmish_mut().swap_sides();
    let page = picture(&mut s, &mut game, &assets);
    assert!(shows(&page, &assets, 5 + 0x12, (0x114, 0x1AF)), "the Baron defends");
}

/// `FUN_004209C1` `00420000.c:249-273`, the page as it opens: role plates, shields and seesaw.
/// Ablation: any one `plate` call in `paint_skirmish_armies`.
#[test]
fn the_page_as_it_opens_shows_the_plates_of_both_sides() {
    let (mut game, assets) = world!();
    game.kingdom.realms[game.player as usize].shield_index = 1;
    let mut s = page12(&mut game, &assets);
    let page = picture(&mut s, &mut game, &assets);
    let is = |page: &Canvas, plates: &[(usize, (i32, i32))]| {
        for &(frame, at) in plates {
            assert!(shows(page, &assets, frame, at), "plate {frame:#x}");
        }
    };
    is(&page, &[(0x1D, (0x7F, 0x10C)), (0x1C, (0x18A, 0x10C)), (1 + 8, (0x38, 0x166)), (5 + 8, (0x144, 0x166))]);
    is(&page, &[(0x20, (0xD6, 0x15E))]);
    s.skirmish_mut().swap_sides();
    s.skirmish_mut().handicap(1);
    let page = picture(&mut s, &mut game, &assets);
    is(&page, &[(0x1C, (0x7F, 0x10C)), (0x1D, (0x18A, 0x10C)), (0x1F, (0xBF, 0x16B))]);
    s.skirmish_mut().handicap(2);
    s.skirmish_mut().handicap(2);
    let page = picture(&mut s, &mut game, &assets);
    is(&page, &[(0x1E, (0xC6, 0x16C))]);
}
