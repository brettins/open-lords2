use crate::common::*;
use crate::{save_png, save_presented};
use l2_game::screens::options::{OptionsScreen, Page, QUIRK_SCROLL};

/// Advanced, Display (full screen and windowed) and Help.
pub fn options() {
    let (mut game, assets) = world!();
    for (name, page, windowed) in [
        ("options_advanced", Page::Advanced, false),
        ("options_display", Page::Display, false),
        ("options_display_windowed", Page::Display, true),
        ("options_help", Page::Help, false),
    ] {
        game.prefs.full_screen = !windowed;
        let mut map = MapScreen::new();
        let mut canvas = draw(&mut map, &mut game, &assets);
        let mut panel = OptionsScreen::new(page);
        let ctx = Ctx { game: &mut game, assets: &assets };
        panel.draw(&ctx, &mut canvas);
        save_png(&canvas, &assets, name);
    }
}

/// Issues #107, #108, #110, #276: the bugs page at the top, scrolled to the end, in a network game, and with a bug pointed at.
pub fn bugs_page() {
    let (mut game, assets) = world!();
    for (name, lockstep, down, point) in [
        ("quirks_top", false, 0, false),
        ("quirks_end", false, 11, false),
        ("quirks_online", true, 0, false),
        ("quirks_online_end", true, 11, false),
        ("quirks_pointed", false, 0, true),
    ] {
        game.net.lockstep = lockstep;
        game.kingdom.options.quirks =
            if lockstep { l2_kingdom::Quirks::FAITHFUL.online() } else { l2_kingdom::Quirks::FAITHFUL };
        let mut map = MapScreen::new();
        let mut canvas = draw(&mut map, &mut game, &assets);
        let mut panel = OptionsScreen::new(Page::Quirks);
        let (x, y) = (QUIRK_SCROLL[1].0 + 12, QUIRK_SCROLL[1].1 + 12);
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        for _ in 0..down {
            panel.handle(Event::Click { x, y }, &mut ctx);
            panel.handle(Event::Release { x, y }, &mut ctx);
        }
        if point {
            // #276: the pointer on the fourth line, so the strip explains that bug.
            let r = OptionsScreen::quirk_hit(false, 0, 3);
            panel.handle(Event::Pointer { x: r.x + 40, y: r.y + r.h / 2 }, &mut ctx);
        }
        panel.draw(&ctx, &mut canvas);
        save_png(&canvas, &assets, name);
    }
}

/// Issues #107-#111: the bugs page over the map through `Machine`, at 640 and two wide frames.
pub fn bugs_page_wide() {
    let (mut game, mut assets) = world!();
    for fw in [640usize, 854, 1138] {
        assets.frame_w = fw as i32;
        let mut m = Machine::new(ScreenId::Campaign);
        m.push(ScreenId::Options(Page::Quirks));
        let mut canvas = Canvas::new(fw, 480);
        m.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        save_presented(&m, &canvas, &assets, &format!("quirks_wide_{fw}"));
    }
}
