use super::*;
use l2_game::screens::job::{NO_BUILDERS_YET, STONE_PAID, WOOD_PAID};
use l2_game::scenario;
use l2_kingdom::tables::{Tables, JOB_CASTLE_BUILDING};
use l2_mods::Platform;

/// B354, C440: `Castle_DrawStatusBlock` (`0x0041DEDB`) with a repair the store covers.
/// Ablations: the switch, `castle_bill_in_store`, and `owed > 0` in `castle_status_block`; `- smithies`, `i <= id` and
/// either `take_from` in `castle_bill_in_store`.
#[test]
fn a_castle_the_store_can_pay_for_says_when_it_is_paid() {
    let (mut game, assets) = england_world!();
    let (player, f) = (game.player, body(&assets));
    let id = county_where(&game.kingdom, "the player's, with a keep", |c| c.owner == player && c.castle_type == 3);
    for c in game.kingdom.counties.iter_mut().filter(|c| c.owner == player) {
        c.castle_degraded = 0;
        c.industry[2].next_season = 0;
    }
    let c = &mut game.kingdom.counties[id];
    (c.castle_degraded, c.castle_wood_owed, c.castle_wood_total) = (2, 20, 20);
    (c.castle_stone_owed, c.castle_stone_total, c.castle_work_left, c.castle_work_total) = (0, 0, 30, 30);
    let mut says = |wood: i32, stone: i32, fixed: bool, edit: &dyn Fn(&mut Kingdom)| {
        let mut k = game.kingdom.clone();
        (k.realms[player as usize].wood, k.realms[player as usize].stone) = (wood, stone);
        edit(&mut k);
        std::mem::swap(&mut game.kingdom, &mut k);
        game.presentation_quirks.castle_panel_says_when_it_is_paid = fixed;
        let canvas = draw_job(&mut game, &assets, id, JOB_CASTLE_BUILDING);
        std::mem::swap(&mut game.kingdom, &mut k);
        let c = &k.counties[id];
        let at = count_at(&canvas, &assets, c.castle_stone_owed, 0x0E, 0x40, 0xD0);
        let stone = is_at(&canvas, f, STONE_PAID, INK, at, 0xD0);
        assert_ne!(stone, is_at(&canvas, f, &eng(&assets, 71, 6), INK, at, 0xD0));
        let at = count_at(&canvas, &assets, c.castle_wood_owed, 0x10, 0x40, 0xE0);
        let wood = is_at(&canvas, f, WOOD_PAID, INK, at, 0xE0);
        assert_ne!(wood, is_at(&canvas, f, &eng(&assets, 71, 7), INK, at, 0xE0));
        (stone, wood, is_at(&canvas, f, NO_BUILDERS_YET, INK, 0x40, 0xF0))
    };
    let none = (false, false, false);
    assert_eq!(says(20, 0, true, &|_| ()), (false, true, true));
    assert_eq!(says(20, 0, false, &|_| ()), none, "Classic");
    assert_eq!(says(19, 0, true, &|_| ()), none, "one short");
    assert_eq!(says(20, 0, true, &|k| k.counties[id].castle_wood_owed = 0), none, "already paid");

    let both = |k: &mut Kingdom| (k.counties[id].castle_stone_owed, k.counties[id].castle_stone_total) = (45, 45);
    assert_eq!(says(20, 45, true, &both), (true, true, true));
    assert_eq!(says(20, 44, true, &both), none, "the wood alone does not start the work");

    let smithy = |k: &mut Kingdom| {
        k.counties[id].weapon_type = (0..6).find(|&w| k.tables.weapon[w].wood > 0).expect("a wooden weapon");
        k.counties[id].industry[2].next_season = 1;
    };
    assert_eq!(says(20, 0, true, &smithy), none, "the smithy is fed first");
    let other = |at: usize| move |k: &mut Kingdom| {
        (k.counties[at].owner, k.counties[at].castle_degraded, k.counties[at].castle_wood_owed) = (player, 1, 1);
        k.counties[at].industry[2].next_season = 0;
    };
    assert_eq!(says(20, 0, true, &other(id - 1)), none, "a lower county is paid first");
    assert_eq!(says(20, 0, true, &other(id + 1)), (false, true, true), "a higher one after");
    let stone = |k: &mut Kingdom| {
        other(id - 1)(k);
        (k.counties[id - 1].castle_wood_owed, k.counties[id - 1].castle_stone_owed) = (0, 1_000);
    };
    assert_eq!(says(20, 5, true, &stone), (false, true, true), "a lower county's unpaid stone does not hold back the wood");
}

/// A royal castle's 3,000 stone, the longest bill: its line ends inside the tile panel's frame, `TileInfo_Draw`
/// (`0x0041C208`)'s well at `0x20`, 400 wide. Ablation: *taken* for *due* in `STONE_PAID`.
#[test]
fn the_longest_paid_line_fits_the_tile_panel() {
    let (_, assets) = england_world!();
    let f = body(&assets);
    let line = format!(" 3000 {} {STONE_PAID}", eng(&assets, 8, 0x0F));
    assert!(0x68 + advance(f, &line) - 4 <= 0x20 + 400, "{line}: {}", advance(f, &line));
}
