//! [D] ours, #232: Ctrl+F shows what the last second's frames cost, in the frame's top left corner.
//! App state: outside the save, the command stream and the digest.

use l2_game::game::Assets;
use l2_game::screen::Machine;
use l2_view::{ink, text, Canvas};

use super::frame_log::Span;
use super::perf::{Perf, Second};
use super::App;

const PAD: i32 = 4;
/// Under the menu bar, `Ui_DrawBevelRect(0, 0, 0x280, 0x18)` in `Screen_DrawMenuBar` (`0x00419C78`).
const TOP: i32 = l2_view::campaign::TOP_BAR_H + 2;

/// `None` before the first whole second.
pub(crate) fn lines(s: Option<&Second>) -> Vec<String> {
    let Some(s) = s else { return vec!["MEASURING".into()] };
    let cost = |name: &str, span: Span| {
        let (mean, most) = s.cost(span);
        format!("{name:<8}{mean:>6.2} MS, MOST {most:.2}")
    };
    let mut out = vec![
        format!("{:<8}{:>6} A SECOND", "FRAMES", s.frames()),
        cost("DRAWING", Span::Draw),
        cost("COLOURS", Span::Convert),
        cost("DISPLAY", Span::Render),
        cost("GAME", Span::Tick),
    ];
    if let Some(cpu) = s.cpu_pct {
        out.push(format!("{:<8}{cpu:>6.0}% OF ONE CORE", "CPU"));
    }
    out
}

pub(crate) fn draw(canvas: &mut Canvas, palette: &l2_formats::Palette, left: i32, lines: &[String]) {
    let w = lines.iter().map(|l| text::width(l)).max().unwrap_or(0) + PAD * 2;
    let h = lines.len() as i32 * text::LINE + PAD * 2;
    let origin = std::mem::take(&mut canvas.origin);
    canvas.fill_rect(left, TOP, w, h, ink::nearest(palette, [0, 0, 0]));
    let white = ink::nearest(palette, [255, 255, 255]);
    for (i, line) in lines.iter().enumerate() {
        text::draw(canvas, left + PAD, TOP + PAD + i as i32 * text::LINE, line, white);
    }
    canvas.origin = origin;
}

/// The box over a drawn frame, when it is on.
pub(crate) fn over(perf: Option<&Perf>, machine: &Machine, assets: &Assets, canvas: &mut Canvas) {
    let Some(perf) = perf.filter(|p| p.on_screen) else { return };
    let left = machine.shown(canvas.width as i32).0;
    draw(canvas, &machine.shown_palette(assets), left, &lines(perf.last.as_ref()));
}

impl App {
    /// `App_WndProc` (`0x004B29BE`) tests no letter under `WM_KEYDOWN`, and Ctrl+F's `WM_CHAR`, 0x06, is
    /// rejected by `Edit_TypeChar` (`0x00401A20`).
    // arm: ours/frame-times-toggle key
    pub(crate) fn toggle_frame_times(&mut self) {
        let perf = &mut self.frame_log.perf;
        match perf.take() {
            Some(p) if p.on_screen => *perf = p.hidden(),
            p => *perf = Some(p.unwrap_or_else(|| Perf::new(None)).shown()),
        }
        self.machine.mark_dirty();
    }
}

#[cfg(test)]
#[path = "perf_box_tests.rs"]
mod tests;
