//! #232: a view brought from the last picture is the view painted whole.

use super::super::*;

macro_rules! world {
    () => {{
        let Some(dir) = l2_testkit::install_dir() else {
            l2_testkit::skip!("no game install, so there are no assets to draw with");
        };
        let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = crate::game::Assets::art(&platform.vfs).expect("assets load");
        let save = l2_testkit::england!();
        let game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT)
            .expect("the fixture loads");
        (game, assets)
    }};
}

/// A map screen `fw` wide at `view`, its ground painted.
fn at(game: &mut crate::Game, assets: &crate::game::Assets, fw: i32, view: Viewport) -> MapScreen {
    let mut s = MapScreen::new();
    s.fit(fw, Ratio::ONE);
    s.opened = true;
    s.view = view.clamped(&s.zoom);
    s.ensure(&Ctx { game, assets });
    s
}

/// Ensures `s`, and holds its picture and tags to those of a screen painted whole.
fn check(s: &mut MapScreen, game: &mut crate::Game, assets: &crate::game::Assets, what: &str) {
    let ctx = Ctx { game, assets };
    s.ensure(&ctx);
    let (base, tags) = (s.base.clone(), s.tags.clone());
    let kept = s.painted.take();
    (s.built, s.coast) = (None, None);
    s.ensure(&ctx);
    let wrong = base.diff_pixels(&s.base);
    assert!(wrong.is_empty(), "{what} at {:?}: {} pixels, first {:?}", s.view, wrong.len(), wrong[0]);
    assert!(tags == s.tags, "{what} at {:?}: the county tags", s.view);
    assert_eq!(kept, s.painted, "{what}");
}

const DIRS: [Dir; 8] = [Dir::N, Dir::NE, Dir::E, Dir::SE, Dir::S, Dir::SW, Dir::W, Dir::NW];

/// Every direction from views over the whole map, near and far. The far view shows every row, so it
/// scrolls sideways only, and at 960 not at all.
/// Ablation, run: `edges` without the `below` part leaves mountain tops at the view's foot; without
/// either `dx` part, a stale column.
#[test]
fn a_scrolled_view_is_the_view_painted_whole() {
    let (mut game, assets) = world!();
    for (fw, zoom) in [(640, NEAR), (960, NEAR), (640, FAR), (853, FAR)] {
        let mut s = at(&mut game, &assets, fw, Viewport::new(0, 0));
        s.zoom_to(zoom);
        let mut checked = 0;
        for (row, col) in (0..100).step_by(14).flat_map(|r| (0..57).step_by(14).map(move |c| (r, c))) {
            for dir in DIRS {
                s.view = Viewport::new(row, col).clamped(&s.zoom);
                s.ensure(&Ctx { game: &mut game, assets: &assets });
                if s.scroll(dir) {
                    check(&mut s, &mut game, &assets, &format!("{fw} wide, zoom {}, {dir:?}", zoom.id));
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "{fw} wide, zoom {}: only {checked} scrolls", zoom.id);
    }
}

/// A held key and a changed tile together, in the light and in the dark.
/// Ablation, run: `changed` answering no boxes leaves the old mine; `add_coast` keeping its first
/// coast leaves the shore where the sea was.
#[test]
fn a_changed_tile_is_painted_again_and_nothing_else_moves() {
    let (mut game, assets) = world!();
    for dark in [false, true] {
        game.kingdom.options.exploration = dark;
        let mut s = at(&mut game, &assets, 960, Viewport::new(40, 20));
        for step in 0..24 {
            s.scroll(DIRS[step * 3 % 8]);
            for site in &mut s.industry_sites {
                site.frame = campaign::industry_step(site.commodity, site.frame);
            }
            check(&mut s, &mut game, &assets, &format!("dark {dark}, step {step}"));
        }
        let county = game.kingdom.county_ids().next().expect("a county");
        game.kingdom.counties[county].population = 2000;
        game.kingdom.turn_count += 1;
        game.kingdom.season = game.kingdom.season % 4 + 1;
        check(&mut s, &mut game, &assets, "a season later");
        let (x, y) = l2_view::campaign::cell_to_tile(s.view.row + 10, s.view.col + 6).expect("a tile in view");
        let map = &mut game.kingdom.campaign.map;
        map.flags[l2_kingdom::map::index(x as u8, y as u8)] ^= l2_kingdom::map::flags::NO_COUNTY;
        game.kingdom.turn_count += 1;
        check(&mut s, &mut game, &assets, "the sea moved");
    }
}

/// #232's budget as cells painted, which no busy machine changes.
/// Ablation, run: `repaint` that never keeps the last picture paints all of them.
#[test]
fn a_scroll_paints_under_half_the_view_and_a_working_mine_a_few_tiles() {
    let (mut game, assets) = world!();
    let mut s = at(&mut game, &assets, 960, Viewport::new(40, 20));
    let whole = s.painted_cells;
    for dir in DIRS {
        s.view = Viewport::new(40, 20).clamped(&s.zoom);
        s.ensure(&Ctx { game: &mut game, assets: &assets });
        assert!(s.scroll(dir), "{dir:?} moves the view");
        s.ensure(&Ctx { game: &mut game, assets: &assets });
        assert!(s.painted_cells * 2 < whole, "{dir:?}: {} of {whole}", s.painted_cells);
    }
    let tile = s.industry_sites[0].tile;
    let (x, y) = l2_kingdom::map::coords(tile);
    s.centre_on_tile(x as usize, y as usize);
    s.ensure(&Ctx { game: &mut game, assets: &assets });
    s.industry_sites[0].frame = campaign::industry_step(s.industry_sites[0].commodity, s.industry_sites[0].frame);
    s.ensure(&Ctx { game: &mut game, assets: &assets });
    assert!((1..20).contains(&s.painted_cells), "one mine's frame: {}", s.painted_cells);
}
