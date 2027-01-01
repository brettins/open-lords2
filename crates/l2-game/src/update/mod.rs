//! [D] ours, C420: the updater's words and its box on the title page. `l2-update` does the work.

pub mod plate;

mod desk;
pub use desk::{install, Arrival, Desk};

use crate::input::Event;

/// The box as the title page shows it, and the click it took. [`Desk`] fills the one and
/// empties the other between ticks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    pub notice: Option<Notice>,
    pub hover: bool,
    pub clicked: bool,
}

impl Shown {
    /// True when the event was the box's own.
    pub fn event(&mut self, event: Event) -> bool {
        let on = |x, y| self.notice.as_ref().is_some_and(|n| n.button().is_some()) && plate::BUTTON.contains(x, y);
        match event {
            Event::Pointer { x, y } => {
                self.hover = on(x, y);
                false
            }
            Event::PointerLeft => {
                self.hover = false;
                false
            }
            Event::Click { x, y } if on(x, y) => {
                self.clicked = true;
                true
            }
            _ => false,
        }
    }
}

/// What the box says; `None` of these draws no box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Out { version: String },
    Downloading { version: String, done: u64, total: u64 },
    /// Downloaded and checked while the player was away from the title page.
    Ready { version: String },
    Starting { version: String },
    Updated { version: String },
    /// Offline, cut off, or not the file GitHub lists.
    Stopped { have: String },
    /// The update failed and this version runs again. `started`: the new one ran and ended.
    /// `retry` once GitHub offers that version again.
    PutBack { version: String, have: String, started: bool, retry: bool },
    /// The game cannot write to its folder, or the system refused the swap.
    InDownloads { version: String },
}

impl Notice {
    /// `fits` says whether a line has room; one that has none breaks after the version.
    pub fn lines(&self, fits: impl Fn(&str) -> bool) -> Vec<String> {
        let named = |version: &str, then: &str| {
            let one = format!("Open-Lords2 v{version} {then}");
            if fits(&one) { vec![one] } else { vec![format!("Open-Lords2 v{version}"), then.into()] }
        };
        match self {
            Notice::Out { version } => named(version, "is out"),
            Notice::Downloading { version, .. } => vec![format!("Downloading v{version}")],
            Notice::Ready { version } => named(version, "is ready"),
            Notice::Starting { version } => vec![format!("Starting Open-Lords2 v{version}")],
            Notice::Updated { version } => {
                let (have, name) = ("You now have", format!("Open-Lords2 v{version}"));
                let one = format!("{have} {name}");
                if fits(&one) { vec![one] } else { vec![have.into(), name] }
            }
            Notice::Stopped { have } => {
                vec!["The download failed".into(), format!("You still have v{have}")]
            }
            Notice::PutBack { version, have, started, .. } => {
                vec![format!("v{version} {}", if *started { "did not start" } else { "not installed" }), format!("You still have v{have}")]
            }
            Notice::InDownloads { version } => named(version, "is in your Downloads"),
        }
    }

    pub fn button(&self) -> Option<&'static str> {
        match self {
            Notice::Out { .. } => Some("Update"),
            Notice::Downloading { .. } => Some("Cancel"),
            Notice::Ready { .. } => Some("Restart"),
            Notice::Stopped { .. } | Notice::PutBack { retry: true, .. } => Some("Retry"),
            Notice::InDownloads { .. } => Some("Show me"),
            Notice::Starting { .. } | Notice::Updated { .. } | Notice::PutBack { .. } => None,
        }
    }

    pub fn progress(&self) -> Option<(u64, u64)> {
        match self {
            Notice::Downloading { done, total, .. } => Some((*done, *total)),
            _ => None,
        }
    }
}
