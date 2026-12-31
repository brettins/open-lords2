use super::*;
use crate::input::Event;

fn desk(arrival: Arrival) -> Desk {
    Desk::new(arrival, true)
}

/// Ablation: `restart_args` in `install`, by an arm at a time.
#[test]
fn a_restart_keeps_the_arguments_and_not_the_lobbys() {
    let args = |s: &str| s.split_whitespace().map(OsString::from).collect::<Vec<_>>();
    let got = |s: &str| restart_args(args(s).into_iter());
    assert_eq!(got("/games/lords2 --no-sound --mods m"), args("/games/lords2 --no-sound --mods m"));
    assert_eq!(got("--host 4712 --players 2 --name A d"), args("--name A d"));
    assert_eq!(got("--host d"), args("d"), "the port is optional");
    assert_eq!(got("--join ABCDEF d"), args("d"));
}

/// Ablation: the write in `Desk::presented`.
#[test]
fn the_first_picture_tells_the_old_version_it_may_go() {
    let mark = std::env::temp_dir().join(format!("l2-desk-{}", std::process::id()));
    let _ = std::fs::remove_file(&mark);
    let mut d = desk(Arrival::Updated { mark: mark.clone() });
    let mut shown = Shown::default();
    d.tick(&mut shown, true);
    assert!(!mark.exists());
    d.presented();
    assert!(mark.exists());
    std::fs::remove_file(&mark).unwrap();
}

/// Ablation: `self.news = None` in `Desk::tick`.
#[test]
fn the_news_of_an_update_is_said_until_the_player_leaves_the_page() {
    let mut d = desk(Arrival::Updated { mark: PathBuf::new() });
    let mut shown = Shown::default();
    d.tick(&mut shown, true);
    assert!(matches!(shown.notice, Some(Notice::Updated { .. })));
    d.tick(&mut shown, false);
    assert_eq!(shown.notice, None);
    d.tick(&mut shown, true);
    assert_eq!(shown.notice, None);
}

/// Ablation: `!title` in `Desk::tick`.
#[test]
fn nothing_is_shown_away_from_the_title_page() {
    let mut d = desk(Arrival::PutBack { failed: "0.4.2".into(), by_hand: false });
    let mut shown = Shown { notice: None, hover: true, clicked: true };
    assert!(!d.tick(&mut shown, false));
    assert_eq!(shown, Shown::default());
    d.tick(&mut shown, true);
    assert!(matches!(shown.notice, Some(Notice::PutBack { .. })), "still true when the player is back");
    assert_eq!(shown.notice.unwrap().button(), None, "nothing to retry before GitHub offers it");
}

/// Ablation: `button()` in `Shown::event`.
#[test]
fn only_the_button_takes_a_click() {
    let b = plate::BUTTON;
    let mut shown = Shown { notice: Some(Notice::Out { version: "0.4.2".into() }), ..Shown::default() };
    assert!(!shown.event(Event::Click { x: b.x - 1, y: b.y }));
    assert!(!shown.event(Event::Pointer { x: b.x, y: b.y }), "the menu hears the pointer too");
    assert!(shown.hover);
    assert!(shown.event(Event::Click { x: b.x, y: b.y }) && shown.clicked);
    let mut starting = Shown { notice: Some(Notice::Starting { version: "0.4.2".into() }), ..Shown::default() };
    assert!(!starting.event(Event::Click { x: b.x, y: b.y }));
    assert!(!Shown::default().event(Event::Click { x: b.x, y: b.y }));
}
