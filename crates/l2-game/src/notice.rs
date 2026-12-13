//! [D] ours, #322: the window a Linux desktop with neither `zenity` nor `kdialog`
//! gets in place of a dialog. Glyphs are `font8x8`'s: no game font is loaded yet.

use std::sync::Arc;

use pixels::{Pixels, SurfaceTexture};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const W: usize = 720;
const H: usize = 336;
const MARGIN: usize = 24;
const CELL: usize = 16;
const LINE: usize = 24;
const COLS: usize = (W - 2 * MARGIN) / CELL;
const PAPER: [u8; 4] = [0x1c, 0x1a, 0x17, 0xff];
const INK: [u8; 4] = [0xe8, 0xe0, 0xd0, 0xff];

/// Blocks until the window is closed. No display or no adapter: returns at once.
pub(crate) fn show(title: &str, text: &str) {
    let Ok(event_loop) = EventLoop::new() else { return };
    let mut notice = Notice { title: title.into(), lines: wrap(text, COLS), window: None, pixels: None };
    let _ = event_loop.run_app(&mut notice);
}

struct Notice {
    title: String,
    lines: Vec<String>,
    window: Option<Arc<Window>>,
    pixels: Option<Pixels<'static>>,
}

fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            if !line.is_empty() && line.len() + 1 + word.len() > cols {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

fn paint(frame: &mut [u8], lines: &[String]) {
    for px in frame.chunks_exact_mut(4) {
        px.copy_from_slice(&PAPER);
    }
    for (row, line) in lines.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let glyph = font8x8::legacy::BASIC_LEGACY[if ch.is_ascii() { ch as usize } else { b'?' as usize }];
            for y in 0..CELL {
                for x in 0..CELL {
                    let (px, py) = (MARGIN + col * CELL + x, MARGIN + row * LINE + y);
                    if glyph[y / 2] >> (x / 2) & 1 == 1 && px < W && py < H {
                        frame[(py * W + px) * 4..][..4].copy_from_slice(&INK);
                    }
                }
            }
        }
    }
}

impl ApplicationHandler for Notice {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.title.as_str())
            .with_inner_size(winit::dpi::LogicalSize::new(W as f64, H as f64))
            .with_resizable(false);
        let Ok(window) = event_loop.create_window(attrs).map(Arc::new) else { return event_loop.exit() };
        let size = window.inner_size();
        let surface = SurfaceTexture::new(size.width.max(1), size.height.max(1), Arc::clone(&window));
        let Ok(pixels) = Pixels::new(W as u32, H as u32, surface) else { return event_loop.exit() };
        window.request_redraw();
        self.window = Some(window);
        self.pixels = Some(pixels);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && matches!(event.logical_key, Key::Named(NamedKey::Escape | NamedKey::Enter)) =>
            {
                event_loop.exit()
            }
            WindowEvent::Resized(size) => {
                if let Some(p) = &mut self.pixels {
                    let _ = p.resize_surface(size.width.max(1), size.height.max(1));
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(p) = &mut self.pixels {
                    paint(p.frame_mut(), &self.lines);
                    let _ = p.render();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_wraps_at_a_word_and_a_blank_line_stays() {
        assert_eq!(wrap("aa bb cc\n\ndd", 5), ["aa bb", "cc", "", "dd"]);
    }

    #[test]
    fn text_puts_ink_on_the_paper_inside_the_margin() {
        let mut frame = vec![0u8; W * H * 4];
        paint(&mut frame, &["I".into()]);
        let ink = |x: usize, y: usize| frame[(y * W + x) * 4..][..4] == INK;
        assert!(!ink(0, 0));
        assert!((0..CELL).any(|y| (0..CELL).any(|x| ink(MARGIN + x, MARGIN + y))));
    }
}
