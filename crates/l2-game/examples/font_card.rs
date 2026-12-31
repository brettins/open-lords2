
use std::path::PathBuf;

use l2_formats::Palette;
use l2_game::shell::font::{self, Font, Style};
use l2_view::Canvas;

#[path = "shoot/png.rs"]
mod png;

const LINES: &[&str] = &[
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "abcdefghijklmnopqrstuvwxyz",
    "0123456789",
    "!\"#%&'()*+,-./:;<=>?[]",
    "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG",
    "the quick brown fox jumps over the lazy dog",
    "Is it? Yes - jumpy fjords, vexing quilt.",
];

const FONTS: &[(&str, i32)] = &[(font::SMALL, 12), (font::BODY, 16), (font::HEADING, 24)];

const WIDTH: usize = 900;

const BACKGROUND: u8 = 0x2C;
const CAPTION: u8 = 0x20;
const RULE: u8 = 0xF9;

fn main() {
    let Some(dir) = l2_testkit::install_dir() else {
        eprintln!("set LORDS2_DIR to a Lords of the Realm II install");
        std::process::exit(1);
    };
    let out: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("lords2-font-card.png"));

    let palette = std::fs::read(dir.join("gateway.256"))
        .ok()
        .and_then(|b| Palette::from_bytes(&b).ok())
        .unwrap_or_else(|| {
            eprintln!("gateway.256 missing - falling back to a grey ramp");
            Palette::from_bytes(&grey_ramp()).expect("the ramp is 768 bytes")
        });

    let mut rows: Vec<(String, Font)> = Vec::new();
    for (name, line) in FONTS {
        match std::fs::read(dir.join(name)).map_err(|e| e.to_string()).and_then(|b| Font::new(b, *line))
        {
            Ok(f) => rows.push((name.to_string(), f)),
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    if rows.is_empty() {
        eprintln!("no fonts loaded from {}", dir.display());
        std::process::exit(1);
    }

    let height: usize = rows.iter().map(|(_, f)| 24 + LINES.len() * (f.line as usize + 16)).sum();
    let mut canvas = Canvas::new(WIDTH, height + 16);
    canvas.clear(BACKGROUND);

    let mut y: i32 = 8;
    for (name, f) in &rows {
        l2_view::text::draw(&mut canvas, 8, y, &format!("{name}  (our render)"), CAPTION);
        y += 16;
        let step = f.line + 16;
        for line in LINES {
            // Flat, in the colour the setup painters pass. `DAT_005AEA40` is
            // set around every menu item and body line, so flat is what those
            // screens
            let flat = Style { colour: font::TEXT, shadow: None, caps: None };
            f.draw(&mut canvas, 24, y, line, &flat);
            if let Some(b) = baseline(f, y) {
                for x in 0..WIDTH {
                    if x % 3 != 2 {
                        canvas.set(x, b, RULE);
                    }
                }
            }
            y += step;
        }
        y += 8;
    }

    let rgb = to_rgb(&canvas, &palette);
    match std::fs::write(&out, png::encode(WIDTH, canvas.height, &rgb)) {
        Ok(()) => println!("wrote {}", out.display()),
        Err(e) => {
            eprintln!("{}: {e}", out.display());
            std::process::exit(1);
        }
    }
}

fn baseline(f: &Font, y: i32) -> Option<usize> {
    let mut probe = Canvas::new(64, y as usize + 64);
    let flat = Style { colour: font::TEXT, shadow: None, caps: None };
    f.draw(&mut probe, 2, y, "l", &flat);
    (0..probe.height).rfind(|&r| (0..probe.width).any(|x| probe.at(x, r) != 0))
}

fn grey_ramp() -> Vec<u8> {
    (0..256u32).flat_map(|i| [(i * 63 / 255) as u8; 3]).collect()
}

fn to_rgb(canvas: &Canvas, palette: &Palette) -> Vec<u8> {
    canvas.pixels.iter().flat_map(|&i| palette.rgb(i)).collect()
}
