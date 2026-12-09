use super::*;

fn shot(game: &mut Game, assets: &Assets, at: (u8, u8)) -> Vec<u8> {
    let mut screen = MapScreen::new();
    let mut canvas = Canvas::screen();
    screen.draw(&Ctx { game, assets }, &mut canvas);
    screen.centre_on_tile(at.0 as usize, at.1 as usize);
    let mut canvas = Canvas::screen();
    screen.draw(&Ctx { game, assets }, &mut canvas);
    let mut rgba = vec![0u8; 640 * 480 * 4];
    canvas.to_rgba(&assets.palette, &mut rgba);
    rgba
}

/// B298: `Map_DrawFrame` 0x004050F6 00400000.c:2830-2831 draws the herds (`FUN_00405602`)
/// before the units (`FUN_00405487`); `Quirks::units_sorted_with_herds` sorts them together.
///
/// **Ablation.** Make the `units_sorted_with_herds` test in `MapScreen::draw` read `false` and
/// the two frames are the same.
#[test]
fn the_herd_switch_changes_what_covers_a_unit_behind_a_pasture() {
    let (mut game, assets) = world!();
    game.kingdom.options.exploration = false;
    let map = &game.kingdom.campaign.map;
    let herds: Vec<(u8, u8)> = (0..map.terrain.len())
        .filter(|&t| map.flags[t] & l2_kingdom::map::flags::FARMLAND != 0)
        .filter(|&t| (0x14..=0x16).contains(&map.terrain[t]))
        .map(l2_kingdom::map::coords)
        .filter(|&(_, y)| y > 0)
        .collect();
    let Some(id) = game.kingdom.campaign.units.iter()
        .find(|(_, u)| u.kind == l2_kingdom::UnitKind::Merchant).map(|(id, _)| id)
    else {
        l2_testkit::skip!("no merchant in the fixture");
    };
    let covered = herds.iter().take(40).any(|&(hx, hy)| {
        let u = game.kingdom.campaign.units.get_mut(id).expect("the merchant");
        (u.x, u.y, u.sub_tile) = (hx, hy - 1, 0); // one lattice row behind the herd
        game.presentation_quirks.units_sorted_with_herds = false;
        let faithful = shot(&mut game, &assets, (hx, hy));
        game.presentation_quirks.units_sorted_with_herds = true;
        faithful != shot(&mut game, &assets, (hx, hy))
    });
    assert!(covered, "a herd in front covers part of the merchant only when fixed");
}
