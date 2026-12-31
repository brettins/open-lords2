//! Screens drawn in-process at 640x480 (a few at wide frames) into the gitignored `out/`, as PNG.
//! `cargo run -p l2-game --example shoot -- [map] [menus] [options] [armoury] [lobby]`; no name draws all.
//! `L2_SHOT_DIR` names another folder.

#[macro_use]
#[path = "../../tests/common/mod.rs"]
mod common;

mod armoury;
mod lobby;
mod map;
mod menus;
mod options;
mod png;

use common::{Assets, Canvas, Machine};

const SETS: [(&str, &[fn()]); 5] = [
    ("map", &[map::shoot]),
    ("menus", &[menus::shoot]),
    ("options", &[options::options, options::bugs_page, options::bugs_page_wide]),
    ("armoury", &[armoury::shoot]),
    ("lobby", &[lobby::lobby_room]),
];

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    if let Some(bad) = asked.iter().find(|a| SETS.iter().all(|(n, _)| n != a)) {
        eprintln!("shoot: no set named {bad}; the sets are {}", SETS.map(|(n, _)| n).join(", "));
        std::process::exit(2);
    }
    for (_, shots) in SETS.iter().filter(|(n, _)| asked.is_empty() || asked.iter().any(|a| a == n)) {
        for shot in *shots {
            shot();
        }
    }
}

fn save_png(canvas: &Canvas, assets: &Assets, name: &str) {
    save_with(canvas, &assets.palette, name);
}

fn save_with(canvas: &Canvas, palette: &l2_formats::Palette, name: &str) {
    let mut rgba = vec![0u8; canvas.width * canvas.height * 4];
    canvas.to_rgba(palette, &mut rgba);
    write(canvas, &rgba, name);
}

/// The frame as the window gets it, `Machine::present`'s palette and fade included.
fn save_presented(m: &Machine, canvas: &Canvas, assets: &Assets, name: &str) {
    let mut rgba = vec![0u8; canvas.width * canvas.height * 4];
    m.present(assets, canvas, &mut rgba);
    write(canvas, &rgba, name);
}

fn write(canvas: &Canvas, rgba: &[u8], name: &str) {
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let dir = std::env::var("L2_SHOT_DIR").unwrap_or_else(|_| "out".into());
    std::fs::create_dir_all(&dir).expect("the folder");
    let path = format!("{dir}/{name}.png");
    std::fs::write(&path, png::encode(canvas.width, canvas.height, &rgb)).expect("the picture writes");
    println!("{path}");
}
