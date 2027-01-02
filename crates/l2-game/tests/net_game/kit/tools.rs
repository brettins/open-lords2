//! C260's harness: what its tests share beside the seats.

/// A save's decode needs more than a test thread's 2 MB in a debug build; the app's
/// main thread has 8.
pub fn big_stack(body: impl FnOnce() + Send + 'static) {
    let t = std::thread::Builder::new().stack_size(32 << 20).spawn(body).expect("a thread");
    if let Err(e) = t.join() {
        std::panic::resume_unwind(e);
    }
}

/// Saves, dumps and replays go under a scratch directory, never the player's (thread-local).
pub fn scope(tag: &str) -> l2_game::saves::ScopedDir {
    let dir = std::env::temp_dir().join(format!("l2-c260-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    l2_game::saves::scoped_dir(dir.join("saves"))
}

/// `LORDS2_SHOT_DIR` set: the whole screen as `<name>.ppm`, for a person to look at.
pub fn shot(m: &mut l2_game::screen::Machine, ctx: &l2_game::screen::Ctx, name: &str) {
    let Ok(dir) = std::env::var("LORDS2_SHOT_DIR") else { return };
    let mut canvas = l2_view::Canvas::screen();
    m.draw(ctx, &mut canvas);
    let mut rgba = vec![0u8; 640 * 480 * 4];
    m.present(ctx.assets, &canvas, &mut rgba);
    let mut out = b"P6 640 480 255\n".to_vec();
    out.extend(rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
    std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
}

/// C451: a report with a letter about a county of each of `realms`.
pub fn a_letter_each(g: &mut l2_game::Game, realms: &[u8]) {
    let mut report = l2_kingdom::report::SeasonReport::default();
    for &r in realms {
        let county = g.kingdom.county_ids().find(|&c| g.kingdom.counties[c].owner == r).expect("a county") as u8;
        report.message(l2_kingdom::report::Message::UnrestWarning { county });
    }
    g.last_report = Some(report);
}

pub fn reads_its_own_letters(g: &l2_game::Game) {
    let to: Vec<u8> = g.season.letters.iter().map(|r| g.kingdom.counties[usize::from(r.county)].owner).collect();
    assert_eq!(to, [g.player], "{:?}", g.season);
}
