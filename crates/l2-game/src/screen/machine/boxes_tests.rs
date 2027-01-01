//! C469: a box drawn small answers a press as the same box does at the original's size.

use crate::game::{Assets, Game};
use crate::input::Event;
use crate::screen::{Ctx, Machine, ScreenId};
use crate::screens::confirm::Ask;
use crate::screens::county::Panel;
use crate::screens::options::Page;
use crate::screens::village::VillageScreen;
use l2_view::village as vill;
use l2_view::Canvas;

pub(super) fn world() -> Option<(Game, Assets)> {
    let dir = l2_testkit::install_dir()?;
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = Assets::art(&platform.vfs).expect("assets load");
    let save = l2_testkit::fixture_save("battle-before.sav").ok()?;
    let mut game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT).expect("the fixture loads");
    game.messages = Default::default();
    game.prefs.tip_screens = false;
    let own = game.kingdom.county_ids().find(|&c| game.is_players(c as u8)).expect("the player holds a county");
    game.select(own as u8);
    Some((game, assets))
}

macro_rules! world {
    () => {
        match world() {
            Some(w) => w,
            None => l2_testkit::skip!("no game install or no battle-before.sav"),
        }
    };
}

pub(super) fn open(id: Option<ScreenId>, game: &mut Game, assets: &Assets) -> Machine {
    let mut m = Machine::new(ScreenId::Campaign);
    id.into_iter().for_each(|id| m.push(id));
    frame(&mut m, game, assets);
    m
}

fn frame(m: &mut Machine, game: &mut Game, assets: &Assets) -> Canvas {
    let mut c = Canvas::new(assets.frame_w as usize, 480);
    m.draw(&Ctx { game, assets }, &mut c);
    c
}

pub(super) fn press(m: &mut Machine, (x, y): (i32, i32), game: &mut Game, assets: &Assets) {
    for e in [Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }] {
        m.handle(e, &mut Ctx { game, assets });
    }
    for _ in 0..24 {
        m.update(&mut Ctx { game, assets });
    }
}

/// Everything a press changed, but for the sizes themselves and the edge the pointer itself rests on.
fn after(m: &Machine, game: &Game) -> (Vec<ScreenId>, String, Game) {
    let mut g = game.clone();
    (g.prefs.small_menus, g.prefs.small_panel) = (None, false);
    g.scroll_dir = None;
    (m.ids(), format!("{:?}", m.top_screen_byte(game)), g)
}

/// Ablation, run: `nav.for_box(place, round, x, y)` for the frame's own `(x, y)` in `seen_by`.
#[test]
fn a_small_box_answers_every_press_as_the_full_size_one_does() {
    let (game, mut assets) = world!();
    let county = game.selected;
    let dir = std::env::temp_dir().join(format!("l2-small-boxes-{}", std::process::id()));
    let _saves = crate::saves::scoped_dir(&dir);
    let boxes = [
        ScreenId::MenuBar(0), ScreenId::MenuBar(1), ScreenId::MenuBar(2),
        ScreenId::Options(Page::Display), ScreenId::Options(Page::Sound), ScreenId::Options(Page::Advanced),
        ScreenId::Confirm(Ask::Quit), ScreenId::ExitToMenu, ScreenId::About, ScreenId::Diplomacy,
        ScreenId::County(county, Panel::Tax), ScreenId::County(county, Panel::Ration), ScreenId::Village(county),
    ];
    for (fw, k) in [(853, 3)] {
        (assets.frame_w, assets.window_scale) = (fw, k);
        for id in boxes {
            let mut differ = 0;
            let mut small = game.clone();
            small.prefs.small_menus = Some(true);
            let probe = open(Some(id), &mut small, &assets);
            let nav = probe.nav(&small, &assets).expect("something is small");
            let (_, place, round) = *probe.boxes.only().expect("one box");
            let at = (0..480).step_by(16).flat_map(|y| (0..fw).step_by(13).map(move |x| (x, y)));
            for (x, y) in at.filter(|&(x, y)| { let p = nav.within(place, x, y); round.contains(p.0, p.1) }) {
                let (ax, ay) = nav.within(place, x, y);
                let mut a = small.clone();
                let mut m = open(Some(id), &mut a, &assets);
                press(&mut m, (x, y), &mut a, &assets);
                let mut b = game.clone();
                let mut n = open(Some(id), &mut b, &assets);
                let (ox, oy) = (n.placed(fw).origins[1], n.stack[1].origin_y());
                press(&mut n, (ax + ox, ay + oy), &mut b, &assets);
                let (a, b) = (after(&m, &a), after(&n, &b));
                assert!(a == b, "{id:?} at {k}x: {ax},{ay} gives {:?} small and {:?} full", a.0, b.0);
                differ += usize::from(a.0 != probe.ids());
            }
            assert!(differ > 0, "{id:?} at {k}x: no press did anything");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation, run: `for_map` for the frame's own columns in `seen_by`.
#[test]
fn the_side_panel_and_the_bar_answer_as_at_full_size() {
    let (game, mut assets) = world!();
    for (fw, k) in [(853, 3), (960, 4)] {
        (assets.frame_w, assets.window_scale) = (fw, k);
        for (menus, panel) in [(true, false), (true, true)] {
            let mut small = game.clone();
            (small.prefs.small_menus, small.prefs.small_panel) = (Some(menus), panel);
            let nav = open(None, &mut small, &assets).nav(&small, &assets).expect("something is small");
            let (mut seen, side) = (std::collections::BTreeSet::new(), fw - 640);
            for (x, y) in (0..480).step_by(17).flat_map(|y| (1..fw - 1).step_by(19).map(move |x| (x, y))) {
                let (ax, ay) = nav.for_map(x, y);
                if y == 0 || ay == 0 || ay >= 478 || (ax < 478 && ay >= 24) {
                    continue;
                }
                let mut a = small.clone();
                let mut m = open(None, &mut a, &assets);
                press(&mut m, (x, y), &mut a, &assets);
                let mut b = game.clone();
                let mut n = open(None, &mut b, &assets);
                press(&mut n, (ax + side, ay), &mut b, &assets);
                let (a, b) = (after(&m, &a), after(&n, &b));
                assert!(a == b, "{nav:?} at {x},{y}: {ax},{ay} gives {:?} small and {:?} full", a.0, b.0);
                seen.insert(format!("{:?}", a.0));
            }
            assert!(seen.len() > 4, "{nav:?}: only {seen:?}");
        }
    }
}

/// The frame's place nearest to a picture's `want`, and the picture's place there.
fn reach(fw: i32, want: (i32, i32), seen: impl Fn(i32, i32) -> (i32, i32)) -> ((i32, i32), (i32, i32)) {
    let all = (0..480).flat_map(|y| (0..fw).map(move |x| (x, y)));
    let at = all.min_by_key(|&(x, y)| { let (a, b) = seen(x, y); (a - want.0).abs() + (b - want.1).abs() }).unwrap();
    (at, seen(at.0, at.1))
}

/// The split slider on the side panel, and a person picked up and dropped on another job in the village.
/// Ablations, run: those of the two press tests above, in `seen_by`.
#[test]
fn a_drag_on_the_small_ones_moves_what_it_moves_at_full_size() {
    let (game, mut assets) = world!();
    let county = game.selected;
    let top = VillageScreen::top_y(&Ctx { game: &mut game.clone(), assets: &assets });
    let slide: &[(i32, i32)] = &[(588, 276), (580, 276), (556, 278), (570, 276)];
    let icons = VillageScreen::icons(&game.kingdom.counties[county as usize]);
    let standing = |c: usize| (0..vill::ICONS_PER_CLUSTER).find(|&s| icons[c][s] != 0 && icons[c][s] != vill::ICON_SHORTFALL).map(|s| (c, s));
    let (from, slot) = (0..vill::CLUSTER_COUNT).find_map(standing).expect("someone works");
    let (px, py) = vill::icon_hit_point(from, slot, top);
    let art = assets.village.as_ref().expect("vill_gd8.pl8");
    let onto = |c: usize| (0..320 * 363).step_by(5).map(|i| (vill::SCENE_X + i % 363, top + i / 363)).find(|&(x, y)| art.cluster_at(x, y, top) == c + 1);
    let mut drops = (0..vill::CLUSTER_COUNT).filter(|&c| c != from && icons[c].iter().any(|&i| i != 0));
    let drop = drops.find_map(onto).expect("another job's place");
    let carry: &[(i32, i32)] = &[(px - 12, py - 6), (px, py), (px + 2, py + 2), drop];
    for (fw, k) in [(853, 3), (960, 4)] {
        (assets.frame_w, assets.window_scale) = (fw, k);
        for (id, path) in [(None, slide), (Some(ScreenId::Village(county)), carry)] {
            let (mut a, mut b) = (game.clone(), game.clone());
            (a.prefs.small_menus, a.prefs.small_panel) = (Some(true), true);
            let (mut m, mut n) = (open(id, &mut a, &assets), open(id, &mut b, &assets));
            let nav = m.nav(&a, &assets).expect("something is small");
            let place = m.boxes.only().map(|b| (b.1, b.2));
            let side = n.placed(fw).top();
            let events: [fn(i32, i32) -> Event; 3] = [|x, y| Event::Pointer { x, y }, |x, y| Event::Click { x, y }, |x, y| Event::Release { x, y }];
            let mut send = |e: usize, want: (i32, i32)| {
                let (at, own) = reach(fw, want, |x, y| place.map_or(nav.for_map(x, y), |p| nav.for_box(p.0, p.1, x, y)));
                m.handle(events[e](at.0, at.1), &mut Ctx { game: &mut a, assets: &assets });
                n.handle(events[e](own.0 + side, own.1), &mut Ctx { game: &mut b, assets: &assets });
                frame(&mut m, &mut a, &assets);
                m.update(&mut Ctx { game: &mut a, assets: &assets });
                n.update(&mut Ctx { game: &mut b, assets: &assets });
                let (a, b) = (after(&m, &a), after(&n, &b));
                assert!(a == b, "{id:?} at {k}x: {want:?}, event {e}");
            };
            send(1, path[0]);
            path[1..3].iter().for_each(|&p| send(0, p));
            send(2, path[2]);
            send(0, path[3]);
            send(1, path[3]);
            send(2, path[3]);
            let set = |g: &Game| { let c = &g.kingdom.counties[county as usize]; (c.labour, c.industry_share) };
            let moved = |g: &Game| set(g) != set(&game);
            assert!(moved(&a) && moved(&b), "{id:?} at {k}x: the drag moved no one");
        }
    }
}

/// Ablations, run: `small.unwrap_or` out of `run_tooltips`; the pointer's own place for the panel's in `place`.
#[test]
fn a_tip_names_what_is_under_the_pointer_and_stays_in_the_frame() {
    let (game, mut assets) = world!();
    for (fw, k) in [(853, 3), (960, 4)] {
        (assets.frame_w, assets.window_scale) = (fw, k);
        let mut small = game.clone();
        (small.prefs.small_menus, small.prefs.small_panel) = (Some(true), true);
        let nav = open(None, &mut small, &assets).nav(&small, &assets).expect("something is small");
        let mut ids = std::collections::BTreeSet::new();
        for (x, y) in (0..480).step_by(5).flat_map(|y| (fw - 110..fw - 1).step_by(6).map(move |x| (x, y))) {
            let Some(own) = nav.on_panel(x, y) else { continue };
            let tip = |mut g: Game, at: (i32, i32)| {
                let mut m = open(None, &mut g, &assets);
                m.handle(Event::Pointer { x: at.0, y: at.1 }, &mut Ctx { game: &mut g, assets: &assets });
                (0..120).for_each(|_| m.run_tooltips(&mut Ctx { game: &mut g, assets: &assets }));
                m.tooltips().shown()
            };
            let (a, b) = (tip(small.clone(), (x, y)), tip(game.clone(), (own.0 + fw - 640, own.1)));
            assert_eq!(a.map(|t| t.id), b.map(|t| t.id), "{nav:?} at {own:?}");
            if let Some(t) = a {
                ids.insert(t.id);
                let px = x - (fw - 640);
                assert!((t.x - px).abs() <= 0xDC && (t.y - y).abs() <= 0x1E && t.x <= 0x1B8, "{nav:?}: {t:?} for {px},{y}");
            }
        }
        assert!(ids.len() > 8, "{ids:?}");
    }
}
