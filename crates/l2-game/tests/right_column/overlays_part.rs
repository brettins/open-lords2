#![allow(unused_imports)]
use super::*;
use super::geometry::*;
use super::end_turn::*;
use l2_game::game::Assets;
use l2_game::input::{Event, Rect};
use l2_game::screen::{Ctx, Machine, ScreenId, Transition};
use l2_game::screens::{county, divide, info, map};
use l2_game::Game;

pub(super) fn world() -> (Game, Assets) {
    let mut g = Game::new(7);
    g.player = 1;

    for realm in 2..g.kingdom.realms.len() as u8 {
        g.kingdom.counties[realm as usize].owner = realm;
        g.kingdom.realms[realm as usize].in_play = true;
    }
    g.kingdom.realms[1].in_play = true;
    g.kingdom.counties[1].owner = 1;
    g.selected = 1;
    (g, Assets::placeholder())
}

fn overlays() -> Vec<(&'static str, ScreenId)> {
    vec![
        ("information panel 0x04", ScreenId::Info(info::Target::Tile(0))),
        ("village 0x02", ScreenId::Village(1)),
        ("job popup 0x0F", ScreenId::Job(1, 0)),
        ("ratings 0x2E", ScreenId::Ratings),
    ]
}

/// #121: `Screen_FrameInput` (`0x0042FF10`) epilogue, through `Machine::minimap_press`, for the screens
/// whose arm falls through to it (#124). The press is where the player sees the raster: the map's
/// columns under an overlay, the page's own under a page (ratings).
/// Ablation: `minimap_press` testing every screen in its own columns fails at 960.
#[test]
fn no_overlay_swallows_the_campaign_minimap() {
    let raster = l2_view::chrome::minimap_hit_area();
    let at = ((raster.x0 + raster.x1) / 2, (raster.y0 + raster.y1) / 2);
    for fw in [640, 960] {
        for (name, id) in overlays() {
            let (mut g, mut a) = world();
            a.frame_w = fw;
            let origin = if id == ScreenId::Ratings { (fw - 640) / 2 } else { fw - 640 };
            let mut m = Machine::new(ScreenId::Campaign);
            m.push(id);
            let mut ctx = Ctx { game: &mut g, assets: &a };
            m.handle(Event::Click { x: at.0 + origin, y: at.1 }, &mut ctx);
            assert_eq!(
                m.top_id(),
                Some(ScreenId::Campaign),
                "{name} at {fw}: a press on the minimap raster closes the box. \
                 `docs/arms.json` 0x0042FF10/minimap-closes-the-surface.",
            );
        }
    }
}

/// #394: the four county panels' arms end past the epilogue, and none of their six guards covers the
/// raster (`00420000.c:7206-7318`). Ablation: drop the raster test from the panel's `handle` and it closes.
#[test]
fn the_county_panels_leave_the_raster_dead() {
    let raster = l2_view::chrome::minimap_hit_area();
    let at = ((raster.x0 + raster.x1) / 2, (raster.y0 + raster.y1) / 2);
    for fw in [640, 960] {
        for panel in [county::Panel::Population, county::Panel::Tax, county::Panel::Happiness, county::Panel::Ration] {
            let (mut g, mut a) = world();
            a.frame_w = fw;
            let id = ScreenId::County(1, panel);
            let mut m = Machine::new(ScreenId::Campaign);
            m.push(id);
            let mut ctx = Ctx { game: &mut g, assets: &a };
            m.handle(Event::Click { x: at.0 + fw - 640, y: at.1 }, &mut ctx);
            assert_eq!(m.top_id(), Some(id), "{id:?} at {fw}");
        }
    }
}

#[test]
fn only_the_five_screens_with_the_sidebar_guards_claim_the_column() {
    let (mut g, a) = world();
    let with_guards = [
        ScreenId::Village(1),
        ScreenId::County(1, county::Panel::Population),
        ScreenId::County(1, county::Panel::Tax),
        ScreenId::County(1, county::Panel::Happiness),
        ScreenId::County(1, county::Panel::Ration),
    ];
    let mut points: Vec<(String, (i32, i32))> = map::SIDEBAR_BUTTONS
        .iter()
        .map(|b| (b.name.to_string(), (b.rect().centre_x(), b.rect().y + b.rect().h / 2)))
        .collect();
    points.push((
        "END TURN".into(),
        (
            map::END_TURN_BUTTON.centre_x(),
            map::END_TURN_BUTTON.y + map::END_TURN_BUTTON.h / 2,
        ),
    ));

    for id in with_guards {
        for (what, at) in &points {
            let mut screen = id.build();
            let mut ctx = Ctx { game: &mut g, assets: &a };
            let t = screen.handle(Event::Click { x: at.0, y: at.1 }, &mut ctx);
            assert!(
                matches!(t, Transition::Pass),
                "{id:?} answered {t:?} to a press on {what} at {at:?}. \
                 The six guards this screen's arm opens with all test x >= 0x1DE and the \
                 column stays live; a BACK TO MAP button of ours used to be here, on End Turn.",
            );
        }
    }
}

