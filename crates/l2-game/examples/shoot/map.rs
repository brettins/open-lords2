use crate::common::*;
use crate::save_png;
use l2_game::screens::county;

/// The campaign map near and far, the field brush, a county town, units, and each county panel.
pub fn shoot() {
    let (mut game, assets) = world!();
    let mut screen = MapScreen::new();
    for (name, zoomed) in [("near", false), ("far", true)] {
        if zoomed {
            send(&mut screen, &mut game, &assets, l2_game::screens::map::MINIMAP_MODE_BUTTONS[3].click());
        }
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, &format!("campaign_{name}"));
    }

    let county = (1..=game.kingdom.county_count as u8)
        .find(|&id| game.is_players(id))
        .expect("the player holds a county");
    game.select(county);
    let (tile, _) = game
        .kingdom
        .field_tiles(county as usize)
        .into_iter()
        .find(|&(_, k)| k == l2_kingdom::field::FieldType::Fallow)
        .expect("a fallow field");

    let mut screen = MapScreen::new();
    let (x, y) = on_screen(&mut screen, tile);
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "brush_before");

    let opened = send(&mut screen, &mut game, &assets, Event::Click { x, y });
    let target = l2_game::screens::info::Target::Tile(tile);
    assert_eq!(opened, Transition::Push(ScreenId::Info(target)));
    let mut panel = l2_game::screens::info::InfoScreen::new(target);
    let mut canvas = draw(&mut screen, &mut game, &assets);
    {
        let ctx = Ctx { game: &mut game, assets: &assets };
        panel.draw(&ctx, &mut canvas);
    }
    save_png(&canvas, &assets, "brush_open");

    send(&mut panel, &mut game, &assets, Event::Click { x: 328, y: 400 });
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "brush_after");

    let mut screen = MapScreen::new();
    let ctx = Ctx { game: &mut game, assets: &assets };
    if let Some(&tile) = MapScreen::town(&ctx, county).first() {
        let (tx, ty) = l2_kingdom::map::coords(tile);
        screen.centre_on_tile(tx as usize, ty as usize);
    }
    let canvas = draw(&mut screen, &mut game, &assets);
    save_png(&canvas, &assets, "county_town");

    {
        let realm = game.kingdom.realms[game.player as usize].clone();
        let basket = l2_kingdom::LevyBasket::seed(&realm, 300);
        let _ = game.raise_army(county, &basket, 10, None);
        let (ax, ay) = {
            let c = &game.kingdom.counties[county as usize];
            (c.anchor_x, c.anchor_y)
        };
        let merchant = game
            .kingdom
            .campaign
            .units
            .iter()
            .find(|(_, u)| u.kind == l2_kingdom::UnitKind::Merchant)
            .map(|(id, _)| id);
        if let Some(u) = merchant.and_then(|id| game.kingdom.campaign.units.get_mut(id)) {
            u.x = ax.saturating_sub(1);
            u.y = ay;
            u.county = county;
        }
        let mut screen = MapScreen::new();
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, "units_and_flags");
    }

    {
        let c = &mut game.kingdom.counties[county as usize];
        let cattle = l2_kingdom::tables::JOB_CATTLE_FARMING;
        c.labour[l2_kingdom::tables::JOB_IDLE_TOWNSFOLK] = 40;
        c.labour[cattle] = c.labour[cattle].max(120);
        c.labour_useful[cattle] = 40;
        c.labour_wanted[cattle] = -1;
        c.herd = c.herd.max(300);
        c.fields_cattle = c.fields_cattle.max(3);
    }
    let mut m = Machine::new(ScreenId::Campaign);
    let mut c = Ctx { game: &mut game, assets: &assets };
    let mut canvas = Canvas::screen();
    m.draw(&c, &mut canvas);
    let _ = &mut c;
    save_png(&canvas, &assets, "sidebar_blue_outline");

    for panel in county::PANELS {
        let mut m = Machine::new(ScreenId::County(county, panel));
        let mut c = Ctx { game: &mut game, assets: &assets };
        let mut canvas = Canvas::screen();
        m.draw(&c, &mut canvas);
        let _ = &mut c;
        save_png(&canvas, &assets, &format!("panel_{panel:?}").to_lowercase());
    }
}
