use crate::common::*;
use crate::{save_png, save_with};
use l2_game::screens::setup::{SetupPage, SetupScreen};

/// The menu bar, its three drop-downs, the title page and the setup options.
pub fn shoot() {
    let (mut game, assets) = world!();
    save_png(&draw(&mut MapScreen::new(), &mut game, &assets), &assets, "menubar");
    for menu in 0..3usize {
        let mut m = over_the_map(ScreenId::MenuBar(menu));
        save_png(&draw_stack(&mut m, &mut game, &assets), &assets, &format!("dropdown_{menu}"));
    }
    let palette = assets.shell.palette("Gateway.256").unwrap_or(&assets.palette);
    for page in [SetupPage::Title, SetupPage::Options] {
        let canvas = draw(&mut SetupScreen::new(page), &mut game, &assets);
        save_with(&canvas, palette, &format!("setup_{}", page.number()));
    }
}
