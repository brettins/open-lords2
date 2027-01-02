use super::*;
use l2_game::screens::job::{BUILDING_NEXT, REPAIRS_NEXT, STONE_PAID, WOOD_PAID};
use l2_game::scenario;
use l2_kingdom::tables::{Tables, JOB_BLACKSMITH, JOB_CASTLE_BUILDING, JOB_IRON_MINING};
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
    (c.castle_switch, c.industry_share, c.labour_share[JOB_CASTLE_BUILDING]) = (true, 50, 100);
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
        (stone, wood, is_at(&canvas, f, REPAIRS_NEXT, INK, 0x40, 0xF0))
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

/// B354, C450: the line under the bill. Ablations: `CASTLE_DEGRADED_DAMAGED`; `paid_castle_gets_builders` in
/// `castle_status_block`; `refresh_castle` in `paid_castle_gets_builders`.
#[test]
fn a_paid_castle_says_what_starts_next_season_only_if_builders_will_come() {
    let (mut game, assets) = england_world!();
    let (player, f) = (game.player, body(&assets));
    let id = county_where(&game.kingdom, "the player's, with a keep", |c| c.owner == player && c.castle_type == 3);
    for c in game.kingdom.counties.iter_mut().filter(|c| c.owner == player) {
        c.castle_degraded = 0;
        c.industry[2].next_season = 0;
    }
    game.kingdom.realms[player as usize].wood = 20;
    game.presentation_quirks.castle_panel_says_when_it_is_paid = true;
    let (repairs, building, none) = ((true, false), (false, true), (false, false));
    // The castle's share is 0 after a siege: then only hands the other industries leave go to it.
    for (degraded, on, industry, share, others, want) in [
        (2, true, 50, 100, 0, repairs),
        (1, true, 50, 100, 0, building),
        (2, false, 50, 100, 0, none),
        (1, false, 50, 100, 0, none),
        (2, true, 0, 100, 0, none),
        (2, true, 50, 0, 0, repairs),
        (2, true, 50, 0, 1_000_000, none),
    ] {
        let c = &mut game.kingdom.counties[id];
        (c.castle_degraded, c.castle_switch, c.castle_wood_owed, c.castle_wood_total) = (degraded, on, 20, 20);
        (c.castle_stone_owed, c.castle_stone_total, c.castle_work_left, c.castle_work_total) = (0, 0, 30, 30);
        (c.industry_share, c.pop_band) = (industry, 0);
        c.industry.iter_mut().for_each(|i| i.enabled = true);
        for job in JOB_IRON_MINING..=JOB_BLACKSMITH {
            (c.labour_share[job], c.labour_useful[job]) = (if share == 0 { 25 } else { 0 }, others);
        }
        c.labour_share[JOB_CASTLE_BUILDING] = share;
        let canvas = draw_job(&mut game, &assets, id, JOB_CASTLE_BUILDING);
        let says = |s| is_at(&canvas, f, s, INK, 0x40, 0xF0);
        assert_eq!((says(REPAIRS_NEXT), says(BUILDING_NEXT)), want, "{degraded} {on} {industry} {share} {others}");
        if want == none {
            let at = count_at(&canvas, &assets, game.kingdom.counties[id].labour[JOB_CASTLE_BUILDING], 0x26, 0x40, 0xF0);
            assert!(is_at(&canvas, f, &eng(&assets, 71, 8), INK, at, 0xF0), "71/8");
        }
    }
}

/// C480: workers put on a castle build at this season's end, `Castle_BuildTick` (`0x004508DE`) [V], so 71/8 counts them.
/// Ablation: `builders == 0` in `castle_status_block`.
#[test]
fn a_paid_castle_with_builders_counts_them_and_their_seasons() {
    let (mut game, assets) = england_world!();
    let (player, f) = (game.player, body(&assets));
    let id = county_where(&game.kingdom, "the player's, with a keep", |c| c.owner == player && c.castle_type == 3);
    for c in game.kingdom.counties.iter_mut().filter(|c| c.owner == player) {
        c.castle_degraded = 0;
        c.industry[2].next_season = 0;
    }
    game.kingdom.realms[player as usize].wood = 64;
    let c = &mut game.kingdom.counties[id];
    (c.castle_degraded, c.castle_switch, c.castle_wood_owed, c.castle_wood_total) = (1, true, 64, 400);
    (c.castle_stone_owed, c.castle_stone_total, c.castle_work_left, c.castle_work_total) = (0, 40, 200, 200);
    c.labour[JOB_CASTLE_BUILDING] = 81;
    (c.industry_share, c.labour_share[JOB_CASTLE_BUILDING]) = (50, 100);
    game.presentation_quirks.castle_panel_says_when_it_is_paid = true;
    let canvas = draw_job(&mut game, &assets, id, JOB_CASTLE_BUILDING);
    let at = count_at(&canvas, &assets, 81, 0x26, 0x40, 0xF0);
    let words = eng(&assets, 71, 8);
    assert!(is_at(&canvas, f, &words, INK, at, 0xF0), "71/8");
    count_at(&canvas, &assets, 3, 0x42, at + advance(f, &words), 0xF0);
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
