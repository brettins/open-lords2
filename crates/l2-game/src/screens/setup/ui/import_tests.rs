use super::*;
use crate::game::map_import::Reason;
use crate::game::{Assets, Game};
use crate::screen::Screen;
use l2_formats::l2map::BINARY_LEN;

fn l2map(name: &str, mark: u8) -> (String, Vec<u8>) {
    let mut b = vec![0u8; BINARY_LEN];
    b[0] = mark;
    b.extend_from_slice(name.as_bytes());
    b.push(0);
    (format!("{name}.l2map"), b)
}

fn picks_two() -> Picked {
    Picked::Files(vec!["/m/a.l2map".into(), "/m/b.l2map".into()])
}

fn custom() -> SetupScreen {
    let mut s = SetupScreen::new(SetupPage::Custom);
    s.import.picker = picks_two;
    s
}

fn plate() -> Event {
    Event::Click { x: PLATE.x + 10, y: PLATE.y + 10 }
}

#[test]
fn the_plate_offers_local_import_and_its_files_go_to_the_app() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = custom();
    assert_eq!(screen.handle(plate(), &mut ctx), Transition::Stay);
    assert!(screen.import.picking.is_none());
    screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    let t0 = std::time::Instant::now();
    while ctx.game.map_import.picked.is_none() && t0.elapsed().as_secs() < 5 {
        screen.poll_import(&mut ctx);
    }
    assert_eq!(ctx.game.map_import.picked, Some(vec!["/m/a.l2map".into(), "/m/b.l2map".into()]));
    assert!(screen.import.report.is_none(), "the app has not answered yet");
}

#[test]
fn the_report_selects_the_first_new_map_and_holds_the_page_until_ok() {
    let mut assets = Assets::placeholder();
    assert!(assets.add_custom_maps(vec![l2map("Austria", 1), l2map("Venice", 2)]).is_empty());
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = custom();
    let venice = assets.custom_maps()[1].slot;
    ctx.game.map_import.report = Some(Report {
        imported: vec![("Venice".into(), "Venice.l2map".into())],
        first_slot: Some(venice),
        ..Report::default()
    });
    screen.poll_import(&mut ctx);
    assert_eq!(screen.map, venice);
    let slots = assets.scenario_slots();
    assert_eq!(slots[screen.map_top + screen.map_row], venice, "the list shows the row it selected");
    assert!(screen.import.report.is_some());

    let start = Event::Click { x: CUSTOM_BUTTONS[1].0 + 10, y: CUSTOM_HIT_Y + 10 };
    assert_eq!(screen.handle(start, &mut ctx), Transition::Stay, "Start waits for OK");
    assert!(screen.import.report.is_some());
    screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    assert!(screen.import.report.is_none());
}

#[test]
fn a_cancelled_pick_changes_nothing() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.import.picker = || Picked::Cancelled;
    screen.handle(plate(), &mut ctx);
    screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    let t0 = std::time::Instant::now();
    while screen.import.picking.is_some() && t0.elapsed().as_secs() < 5 {
        screen.poll_import(&mut ctx);
    }
    assert_eq!((ctx.game.map_import.picked.clone(), screen.import.report.is_none()), (None, true));
}

#[test]
fn a_pack_is_one_file_line_and_its_names_wrap_within_the_box() {
    let shell = crate::shell::ShellAssets::empty();
    let imported = (0..16).map(|i| (format!("Map number {i}"), "L2_maps.dat".to_string())).collect();
    let refused = vec![("Lords2MapPackUpdated.rar".to_string(), Reason::Archive)];
    let lines = layout(&Report { imported, refused, ..Report::default() }, &shell);
    let smalls = lines.iter().filter(|l| matches!(l, Line::Small(s, _) if s == "L2_maps.dat")).count();
    assert_eq!(smalls, 1);
    assert!(rows(&lines) < MAX_ROWS, "{} rows", rows(&lines));
    let (_, oy, top) = ok_at(&lines);
    assert!(top >= 8 && oy + 24 <= top + rows(&lines) * 16);
}

/// Ablate: `lines.push(Line::Body(format!("And {} more."` and the box runs off the screen.
#[test]
fn thirty_refused_files_end_in_a_count_and_the_box_still_fits() {
    let shell = crate::shell::ShellAssets::empty();
    let refused = (0..30).map(|i| (format!("map {i}.rar"), Reason::Archive)).collect();
    let lines = layout(&Report { refused, ..Report::default() }, &shell);
    assert!(lines.iter().any(|l| matches!(l, Line::Body(s, _) if s.starts_with("And ") && s.ends_with(" more files."))));
    assert!(total(&lines) + PAD_TOP + PAD_BOTTOM <= MAX_ROWS * 16, "{}", total(&lines));
    let two = layout(&Report { refused: vec![("a.rar".into(), Reason::Archive), ("b.rar".into(), Reason::Archive)], ..Report::default() }, &shell);
    assert!(!two.iter().any(|l| matches!(l, Line::Body(s, _) if s.starts_with("And "))), "two files fit whole");
}

#[test]
fn while_the_file_window_is_open_the_page_waits() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.import.picker = || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        Picked::Cancelled
    };
    screen.handle(plate(), &mut ctx);
    screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    let start = Event::Click { x: CUSTOM_BUTTONS[1].0 + 10, y: CUSTOM_HIT_Y + 10 };
    assert_eq!(screen.handle(start, &mut ctx), Transition::Stay);
    assert_eq!(screen.handle(Event::KeyDown(Key::Escape), &mut ctx), Transition::Stay, "Escape does not leave the page");
    assert!(screen.import.picking.is_some());
}

#[test]
fn a_map_name_with_a_space_stays_on_one_line() {
    let shell = crate::shell::ShellAssets::empty();
    let names = ["Arbitration", "Austria", "Britannia", "CompactTest", "Gauntlet", "GuerillaWar", "InnerRealm", "Islands", "Mid-Earth", "San Andreas", "Sunflower"];
    let imported = names.iter().map(|n| (n.to_string(), "L2_maps.dat".to_string())).collect();
    let lines = layout(&Report { imported, ..Report::default() }, &shell);
    let bodies: Vec<&str> = lines.iter().filter_map(|l| if let Line::Body(s, _) = l { Some(s.as_str()) } else { None }).collect();
    assert!(bodies.iter().any(|b| b.contains("San Andreas")), "{bodies:?}");
}
