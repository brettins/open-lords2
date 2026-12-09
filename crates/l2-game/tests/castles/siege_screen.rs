use super::*;

/// A palisade in `county` with 40 men inside, and `owner`'s 800 one tile west, ordered onto it
/// before the first turn opens, so the siege is laid by `run_phase_tick`'s sweep.
fn besiege(g: &mut Game, owner: u8, county: u8) -> usize {
    let keep = visible_in(g, county);
    plot(g, county, keep);
    g.kingdom.counties[county as usize].castle_type = 1;
    l2_kingdom::map::stamp_castle_terrain(&mut g.kingdom.campaign.map, county, 1);
    let holder = g.kingdom.counties[county as usize].owner;
    let garrison = army_at(g, holder, county, 40, keep);
    g.kingdom.campaign.units.get_mut(garrison).unwrap().garrison_county = county;
    g.kingdom.counties[county as usize].garrison_unit = garrison;

    let besieger = army_at(g, owner, owner, 800, (keep.0 - 1, keep.1));
    let map = g.kingdom.campaign.map.clone();
    let units = &mut g.kingdom.campaign.units;
    l2_kingdom::movement::order_move(&map, units, besieger, keep, l2_kingdom::movement::Routing::Direct)
        .expect("one tile");
    besieger
}

fn laid(m: &mut Machine, g: &mut Game, a: &Assets, besieger: usize, county: u8) {
    run_until(m, g, a, "the siege", |_, g| {
        g.kingdom.campaign.units.get(besieger).is_some_and(|u| u.besieging_county == county)
    });
    tick(m, g, a);
}

/// `Siege_Link` (`0x004A7E0A`) `004a0000.c:3292` `g_screenId = 0x1d;`, whatever the turn phase [V].
/// Ablation: `ask_siege` removed from `run_phase_tick`: the top stays Campaign.
#[test]
fn a_siege_the_players_army_lays_inside_a_turn_opens_the_siege_screen() {
    let (mut g, a, mut m) = on_the_map();
    let besieger = besiege(&mut g, 1, 2);
    laid(&mut m, &mut g, &a, besieger, 2);
    assert_eq!(m.top_id(), Some(ScreenId::Siege(besieger)));
}

/// `Siege_Link` (`0x004A7E0A`) `004a0000.c:3291` `if ((char)g_units[unit].owner == g_localPlayer)`.
/// Ablation: `u.owner == game.player` dropped from `ask_siege`: the map opens `Siege` on the AI's unit.
#[test]
fn an_ai_army_that_lays_a_siege_opens_no_screen_on_the_players_map() {
    let (mut g, a, mut m) = on_the_map();
    let besieger = besiege(&mut g, 2, 1);
    laid(&mut m, &mut g, &a, besieger, 1);
    assert_eq!(g.siege_ask, None);
    assert_eq!(m.top_id(), Some(ScreenId::Campaign));
}
