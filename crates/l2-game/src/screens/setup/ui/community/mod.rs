//! Custom Game > Import. This extension has no counterpart in the original.
//! Only the explicit Community maps choice starts a connection. The app
//! installs the result between ticks, just like the desktop file picker.
mod catalog;
mod draw;
pub(super) use draw::fit;
#[cfg(test)]
mod tests;

use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::*;
use crate::input::Key;
use catalog::{Catalogue, Reply, Request, PAGE};

const ROWS: usize = 10;
const LIST: Rect = Rect::new(54, 100, 250, 190);
const ROW_H: i32 = LIST.h / ROWS as i32;
const PREV: Rect = Rect::new(54, 382, 84, 30);
const NEXT: Rect = Rect::new(220, 382, 84, 30);
const BACK: Rect = Rect::new(327, 382, 92, 30);
const GET: Rect = Rect::new(430, 382, 156, 30);
const FILE: Rect = Rect::new(181, 190, 278, 42);
const ONLINE: Rect = Rect::new(181, 241, 278, 42);
const CANCEL: Rect = Rect::new(261, 298, 118, 32);

#[derive(Default, Debug, PartialEq, Eq)]
enum View {
    #[default]
    Closed,
    Choose,
    Loading,
    Offline,
    List,
    Downloading,
    Failed,
    Installing,
}

#[derive(Default)]
pub(super) struct Browser {
    view: View,
    pointer: Option<(i32, i32)>,
    choice: usize,
    list: Catalogue,
    offset: usize,
    selected: usize,
    preview: Option<Vec<u8>>,
    preview_failed: bool,
    worker: Worker,
}

// At most one request in flight and one waiting. Rapid scrolling replaces the
// waiting preview. Even closing and reopening the window cannot pile up threads.
#[derive(Default)]
struct Worker {
    running: Option<Receiver<Option<Reply>>>,
    discard: bool,
    next: Option<Request>,
}

impl Worker {
    fn schedule(&mut self, next: Option<Request>) {
        self.discard = self.running.is_some();
        self.next = next;
    }

    fn poll(&mut self) -> Option<Option<Reply>> {
        if let Some(rx) = &self.running {
            let result = match rx.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Disconnected) => None,
                Err(TryRecvError::Empty) => return None,
            };
            self.running = None;
            if !self.discard {
                return Some(result);
            }
        }
        if let Some(job) = self.next.take() {
            let (tx, rx) = mpsc::channel();
            self.running = Some(rx);
            self.discard = false;
            // A failed spawn disconnects the channel and becomes an ordinary retry.
            let _ = std::thread::Builder::new().name("community-maps".into()).spawn(move || {
                let _ = tx.send(job.fetch());
            });
        }
        None
    }
}

impl Browser {
    pub(super) fn open(&mut self) {
        self.view = View::Choose;
        self.choice = 0;
        self.pointer = None;
    }

    pub(super) fn active(&self) -> bool {
        self.view != View::Closed
    }

    fn close(&mut self) {
        self.worker.schedule(None);
        self.view = View::Closed;
        self.list = Catalogue::default();
        self.preview = None;
    }

    fn load(&mut self, offset: usize, selected: usize) {
        self.view = View::Loading;
        self.offset = offset;
        self.selected = selected;
        self.preview = None;
        self.list = Catalogue::default();
        self.worker.schedule(Some(Request::List(offset)));
    }

    fn select(&mut self, index: usize, ctx: &Ctx) {
        self.selected = index.min(self.list.maps.len().saturating_sub(1));
        self.preview = None;
        self.preview_failed = false;
        self.view = View::List;
        if let Some(entry) = self.list.maps.get(self.selected) {
            let palette = ctx.assets.shell.palette(SetupPage::Custom.palette()).unwrap_or(&ctx.assets.palette);
            self.worker.schedule(Some(Request::Preview(entry.slug.clone(), Box::new(palette.clone()))));
        }
    }

    fn top(&self) -> usize {
        self.selected / ROWS * ROWS
    }

    fn can_advance(&self) -> bool {
        self.top() + ROWS < self.list.maps.len() || self.list.next_offset.is_some()
    }

    fn turn(&mut self, forward: bool, ctx: &Ctx) {
        let top = self.top();
        if self.list.maps.is_empty() {
            if !forward && self.offset >= PAGE {
                self.load(self.offset - PAGE, PAGE - ROWS);
            }
        } else if forward {
            if top + ROWS < self.list.maps.len() {
                self.select(top + ROWS, ctx);
            } else if let Some(offset) = self.list.next_offset {
                self.load(offset, 0);
            }
        } else if top > 0 {
            self.select(top - ROWS, ctx);
        } else if self.offset >= PAGE {
            self.load(self.offset - PAGE, PAGE - ROWS);
        }
    }

    fn download(&mut self) {
        if let Some(map) = self.list.maps.get(self.selected) {
            self.worker.schedule(Some(Request::Download(map.slug.clone(), map.size_bytes)));
            self.view = View::Downloading;
        }
    }

    fn poll(&mut self, ctx: &mut Ctx) -> bool {
        let Some(reply) = self.worker.poll() else { return false };
        match reply {
            Some(Reply::Listed(list)) => {
                self.list = list;
                self.select(self.selected, ctx);
            }
            Some(Reply::Preview(pixels)) => self.preview = Some(pixels),
            Some(Reply::Downloaded(slug, bytes)) => {
                ctx.game.map_import.downloaded = Some((slug, bytes));
                self.view = View::Installing;
            }
            None => match self.view {
                View::Loading => self.view = View::Offline,
                View::Downloading => {
                    self.view = View::Failed;
                    self.preview_failed = self.preview.is_none();
                }
                _ => self.preview_failed = true,
            },
        }
        true
    }

    // True hands off to the existing system file picker.
    fn event(&mut self, event: Event, ctx: &Ctx) -> bool {
        if self.view == View::Installing {
            return false;
        }
        if matches!(event, Event::KeyDown(Key::Escape) | Event::RightClick { .. }) {
            self.close();
            return false;
        }
        if let Event::Pointer { x, y } = event {
            self.pointer = Some((x, y));
        } else if event == Event::PointerLeft {
            self.pointer = None;
        }
        let click = |r: Rect| matches!(event, Event::Click {x, y} if r.contains(x, y));
        let enter = matches!(event, Event::KeyDown(Key::Enter | Key::Space));
        if self.view == View::Choose {
            let choices = [FILE, ONLINE, CANCEL];
            match event {
                Event::KeyDown(Key::Up) => self.choice = (self.choice + 2) % 3,
                Event::KeyDown(Key::Down) => self.choice = (self.choice + 1) % 3,
                Event::Pointer { x, y } => {
                    if let Some(i) = choices.iter().position(|r| r.contains(x, y)) {
                        self.choice = i;
                    }
                }
                _ => {}
            }
            if click(FILE) || (enter && self.choice == 0) {
                self.close();
                return true;
            }
            if click(ONLINE) || (enter && self.choice == 1) {
                self.load(0, 0);
            } else if click(CANCEL) || enter {
                self.close();
            }
        } else if click(BACK) {
            self.close();
        } else if matches!(self.view, View::Offline | View::List | View::Failed) {
            if click(GET) || enter {
                if self.view == View::Offline || self.list.maps.is_empty() {
                    self.load(self.offset, self.selected);
                } else {
                    self.download();
                }
            } else if click(PREV) || event == Event::KeyDown(Key::Left) {
                self.turn(false, ctx);
            } else if click(NEXT) || event == Event::KeyDown(Key::Right) {
                self.turn(true, ctx);
            } else {
                let target = match event {
                    Event::KeyDown(Key::Up) | Event::Wheel(1..) => self.selected.saturating_sub(1),
                    Event::KeyDown(Key::Down) | Event::Wheel(..=-1) => self.selected + 1,
                    Event::Click { x, y } if LIST.contains(x, y) => self.top() + ((y - LIST.y) / ROW_H) as usize,
                    _ => return false,
                };
                if target == self.list.maps.len() && self.list.next_offset.is_some() {
                    self.turn(true, ctx);
                } else if target != self.selected && target < self.list.maps.len() {
                    self.select(target, ctx);
                }
            }
        }
        false
    }
}

impl SetupScreen {
    pub(super) fn browse_import(&mut self, event: Event, ctx: &Ctx) -> bool {
        if !self.import.browser.active() {
            return false;
        }
        if self.import.browser.event(event, ctx) {
            self.start_import();
        }
        self.clock_redraw = true;
        true
    }

    pub(super) fn poll_community(&mut self, ctx: &mut Ctx) {
        let browser = &mut self.import.browser;
        if ctx.game.map_import.report.is_some() && browser.view == View::Installing {
            browser.close();
        }
        self.clock_redraw |= browser.poll(ctx);
    }
}
