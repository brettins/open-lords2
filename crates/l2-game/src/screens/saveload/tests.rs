#[cfg(test)]
use super::*;
#[cfg(test)]
use l2_view::Canvas;
#[cfg(test)]
use crate::input::Rect;
#[cfg(test)]
use crate::saves::{self, Entry};
#[cfg(test)]
use crate::screen::{Ctx, Transition};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_screens_are_one_painter_with_a_mode_flag() {
        assert_eq!(Mode::Load.screen_id(), 0x35);
        assert_eq!(Mode::Save.screen_id(), 0x36);
        assert_eq!(Mode::Load.heading_index(), 0);
        assert_eq!(Mode::Save.heading_index(), 1);
        assert_eq!(Mode::Load.working_index(), 2);
        assert_eq!(Mode::Save.working_index(), 3);
    }

    #[test]
    fn the_thirty_rows_fill_the_rectangle_the_painter_reserves_for_them() {
        let interior = Rect::new(INTERIOR.0, INTERIOR.1, INTERIOR.2, INTERIOR.3);
        let first = SaveLoadScreen::row_rect(0);
        let last = SaveLoadScreen::row_rect(PAGE - 1);
        assert_eq!(first.x - interior.x, 2, "the first name is two pixels into the interior");
        assert_eq!(first.y - interior.y, 2);
        assert_eq!(
            (last.y - first.y) / ROW_H,
            ROWS as i32 - 1,
            "ten rows, and the last one is the tenth"
        );
        assert!(last.y + 14 <= interior.y + interior.h, "the tenth name at {} spills", last.y);
        for i in 0..PAGE {
            let r = SaveLoadScreen::row_rect(i);
            assert!(r.x >= interior.x, "row {i} starts left of the list: {}", r.x);
            assert!(r.x + r.w <= interior.x + interior.w, "row {i} runs past the list");
        }
        assert_eq!(PAGE, 30, "the loop breaks after thirty names");
    }

    #[test]
    fn the_rows_run_across_before_they_run_down() {
        assert_eq!(SaveLoadScreen::row_rect(0).y, SaveLoadScreen::row_rect(2).y);
        assert_eq!(SaveLoadScreen::row_rect(1).x - SaveLoadScreen::row_rect(0).x, COL_W);
        assert_eq!(SaveLoadScreen::row_rect(3).x, SaveLoadScreen::row_rect(0).x);
        assert_eq!(SaveLoadScreen::row_rect(3).y - SaveLoadScreen::row_rect(0).y, ROW_H);
    }

    #[test]
    fn every_rectangle_this_screen_draws_is_inside_the_box() {
        let box_r = Rect::new(BOX_X, BOX_Y, BOX_COLS * 16, BOX_ROWS * 16);
        for (x, y, w, h) in INSETS {
            assert!(x >= box_r.x && y >= box_r.y, "inset ({x}, {y}) is outside the window");
            assert!(x + w <= box_r.x + box_r.w, "inset ({x}, {y}) is {} wide", x + w);
            assert!(y + h <= box_r.y + box_r.h, "inset ({x}, {y}) is {} tall", y + h);
        }
        for w in [CONFIRM, CANCEL, SCROLL_UP, SCROLL_DOWN] {
            let r = widget_rect(w, (0, 0));
            assert!(
                r.x >= box_r.x
                    && r.y >= box_r.y
                    && r.x + r.w <= box_r.x + box_r.w
                    && r.y + r.h <= box_r.y + box_r.h,
                "widget at ({}, {}) is outside the box it belongs to",
                r.x,
                r.y
            );
        }
    }

    #[test]
    fn the_confirm_and_cancel_buttons_do_not_overlap_anything_clickable() {
        for w in [CONFIRM, CANCEL, SCROLL_UP, SCROLL_DOWN] {
            let r = widget_rect(w, (0, 0));
            for i in 0..PAGE {
                let row = SaveLoadScreen::row_rect(i);
                let overlaps = r.x < row.x + row.w
                    && row.x < r.x + r.w
                    && r.y < row.y + row.h
                    && row.y < r.y + r.h;
                assert!(!overlaps, "widget ({}, {}) sits on list row {i}", r.x, r.y);
            }
        }
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        let mut s = SaveLoadScreen::new(Mode::Load);
        s.entries = (0..40)
            .map(|i| Entry {
                name: format!("save{i:02}"),
                path: std::path::PathBuf::from(format!("save{i:02}.l2sav")),
                bytes: 0,
                original: false,
            })
            .collect();
        s.scroll(-9);
        assert_eq!(s.top, 0, "a list cannot scroll above its first row");
        for _ in 0..20 {
            s.scroll(SCROLL_STEP as i32);
        }
        assert_eq!(s.top, s.max_top());
        assert!(s.top + PAGE >= s.entries.len(), "the last name must be reachable");
        assert_eq!(s.max_top() % SCROLL_STEP, 0, "the top is always a whole row of three");

        s.entries.truncate(PAGE);
        s.top = 0;
        s.scroll(SCROLL_STEP as i32);
        assert_eq!(s.top, 0);
    }

    /// C245. Ablation: the `net.lockstep` gate in `confirm`'s Load arm.
    #[test]
    fn a_network_game_refuses_to_load_and_keeps_its_world() {
        let dir = std::env::temp_dir().join(format!("l2-netload-{}", std::process::id()));
        let _scope = saves::scoped_dir(&dir);
        saves::write("other", &crate::Game::new(1)).expect("write a save");
        let assets = crate::game::Assets::placeholder();
        let load = |lockstep: bool| {
            let mut game = crate::Game::new(7);
            game.net.lockstep = lockstep;
            let mut s = SaveLoadScreen::new(Mode::Load);
            let t = s.confirm(&mut Ctx { game: &mut game, assets: &assets });
            (t, s.status().clone(), game.net.lockstep)
        };
        assert_eq!(load(true), (Transition::Stay, Status::NetworkGame, true), "the world was swapped");
        assert_ne!(load(false).1, Status::NetworkGame, "single player loads as before");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// C468. Ablations: `unsaved = false` in `confirm`'s Save arm; `unsaved` kept over the load.
    #[test]
    fn a_save_and_a_load_leave_nothing_to_save() {
        let dir = std::env::temp_dir().join(format!("l2-unsaved-{}", std::process::id()));
        let _scope = saves::scoped_dir(&dir);
        let assets = crate::game::Assets::placeholder();
        let mut game = crate::Game::new(7);
        game.unsaved = true;
        saves::write("mine", &game).expect("write a save");
        for mode in [Mode::Save, Mode::Load] {
            game.unsaved = true;
            let mut s = SaveLoadScreen::new(mode);
            if mode == Mode::Save {
                crate::screen::Screen::handle(&mut s, crate::input::Event::Text('m'), &mut Ctx { game: &mut game, assets: &assets });
            }
            s.confirm(&mut Ctx { game: &mut game, assets: &assets });
            assert!(!game.unsaved, "{mode:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// B108 kept, #392: the first load after launch finds `g_moveCost` zero, not a map built for the title page.
    /// Ablation: delete the `move_cost` line in `scenario::title_world` and the load carries slot 0's map.
    #[test]
    fn the_first_load_after_launch_finds_no_move_cost_map() {
        let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
        let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = crate::game::Assets::load(&platform.vfs).expect("assets load");
        let tables = l2_kingdom::tables::Tables::DEFAULT;
        let saves_dir = std::env::temp_dir().join(format!("l2-firstload-{}", std::process::id()));
        let _scope = saves::scoped_dir(&saves_dir);
        let settings = crate::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
        let other = crate::scenario::new_game(&assets, 1, &settings, 1, 1, crate::scenario::SEED, tables).expect("a map");
        saves::write("other", &other).expect("write a save");
        let mut game = crate::scenario::title_world(&assets, l2_kingdom::Quirks::default(), tables).expect("the title world");
        game.prefs.fixes = l2_kingdom::Quirks::FAITHFUL;
        let mut s = SaveLoadScreen::front_end();
        s.confirm(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(game.map_slot, 1, "the save was not loaded");
        assert_eq!(game.kingdom.campaign.move_cost, l2_kingdom::kingdom::Campaign::unbuilt_move_cost());
        let _ = std::fs::remove_dir_all(&saves_dir);
    }

    /// C411. Ablation: `fit` in `draw_status`'s rows, and the first name draws over the second column.
    #[test]
    fn a_long_name_stays_in_its_column() {
        let assets = crate::game::Assets::placeholder();
        let pixels = |names: &[&str]| {
            let mut s = SaveLoadScreen::new(Mode::Save);
            s.set_entries(names.iter().map(|n| Entry { name: n.to_string(), path: "x".into(), bytes: 0, original: false }).collect());
            let mut game = crate::Game::new(1);
            let mut c = Canvas::new(640, 480);
            s.draw_status(&Ctx { game: &mut game, assets: &assets }, &mut c);
            c.pixels
        };
        let (none, long) = (pixels(&[]), pixels(&["the winter i lost york to the bishop"]));
        let r = SaveLoadScreen::row_rect(0);
        let touched: Vec<i32> = (0..none.len()).filter(|&i| none[i] != long[i]).map(|i| (i % 640) as i32).collect();
        assert!(!touched.is_empty());
        assert!(touched.iter().all(|&x| x <= r.x + r.w), "to {:?}, column ends {}", touched.iter().max(), r.x + r.w);
    }

    /// C257. Ablation: the `is_joiner` gate in `confirm`'s Save arm.
    #[test]
    fn a_joiner_writes_no_save_and_the_host_does() {
        let dir = std::env::temp_dir().join(format!("l2-netsave-{}", std::process::id()));
        let _scope = saves::scoped_dir(&dir);
        let assets = crate::game::Assets::placeholder();
        for hosting in [false, true] {
            let mut game = crate::Game::new(7);
            (game.net.lockstep, game.net.hosting) = (true, hosting);
            let mut s = SaveLoadScreen::new(Mode::Save);
            s.set_name(if hosting { "hosts" } else { "joiners" });
            let _ = s.confirm(&mut Ctx { game: &mut game, assets: &assets });
        }
        let names: Vec<String> = saves::list().into_iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["hosts".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// FUN_004148E4 / Widget_Draw(0x60, 10, g_saveLoadWidgets, 4), 004b0000.c:7067:
    /// ablate `s.shift = ..` in `front_end` and it fails.
    #[test]
    fn the_front_end_box_sits_at_0x60_10() {
        let s = SaveLoadScreen::front_end();
        let r = s.row(0);
        assert_eq!((r.x, r.y), (0x60 + 0x20, 10 + 0x6C), "SaveLoad_DrawStatus local_14/local_18");
        let cancel = widgets(s.shift)[1].rect;
        assert_eq!((cancel.x, cancel.y), (0x60 + 352, 10 + 64));
        assert!(!SaveLoadScreen::new(Mode::Load).is_front_end());
    }

    /// `Ui_DrawText` 0x00402637, `cmp eax,0x1f` at 0x402655: 0x36 / 0x2C on screen 0x1F. #186.
    /// Ablation, run: `shadow: Some(font::SHADOW)` in `draw_status` and the front end's name holds 0x1F.
    #[test]
    fn the_front_end_box_shadows_its_names_in_0x36_and_0x2c() {
        let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
        let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = crate::game::Assets::art(&platform.vfs).expect("assets load");
        let name_colours = |mut s: SaveLoadScreen| {
            s.set_entries(Vec::new());
            s.set_name("Mm");
            let mut game = crate::Game::new(1);
            let mut c = Canvas::new(640, 480);
            s.draw_status(&Ctx { game: &mut game, assets: &assets }, &mut c);
            let (x, y) = ((NAME.0 + s.shift.0) as usize, (NAME.1 + s.shift.1) as usize);
            let mut seen = std::collections::BTreeSet::new();
            for row in y - 2..y + 18 {
                seen.extend(c.pixels[row * 640 + x..row * 640 + x + 24].iter().copied());
            }
            seen
        };
        let front = name_colours(SaveLoadScreen::front_end());
        assert!(front.contains(&0x36) && front.contains(&0x2C), "{front:?}");
        assert!(!front.contains(&0x1F) && !front.contains(&0x10), "0x1F is purple in Gateway.256: {front:?}");
        let game = name_colours(SaveLoadScreen::new(Mode::Load));
        assert!(game.contains(&0x10) && game.contains(&0x1F), "screens 0x35 / 0x36 keep 0x10 / 0x1F: {game:?}");
    }
}
