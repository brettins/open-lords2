#![allow(unused_imports)]
use super::*;
use super::page::*;
use super::screen::*;
use l2_view::Canvas;
use crate::game::PRESENTATION;
use crate::input::{Event, Key, Rect};
use crate::press::{Kind, Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};

/// A row's state word comes from one of two `L2.eng` groups, and one panel uses
/// both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    YesNo,
    OnOff,
    /// [D] ours, C283: no `L2.eng` group names a control scheme.
    Controls,
    /// [D] ours, #192: three states; the word is `page::state_word`'s, never `word` below.
    Keep,
}

impl Words {
    pub fn group(self) -> Option<usize> {
        match self {
            Words::YesNo => Some(GROUP_YES_NO),
            Words::OnOff => Some(GROUP_ON_OFF),
            Words::Controls | Words::Keep => None,
        }
    }

    /// The word itself: the group's string, or ours where there is no group.
    pub fn word(self, a: &crate::shell::ShellAssets, on: bool) -> String {
        match self.group() {
            Some(g) => a.text(g, self.index(on)).to_string(),
            None if self == Words::Keep => unreachable!("page::state_word"),
            None => if on { "Modern" } else { "Classic" }.to_string(),
        }
    }

    pub fn index(self, on: bool) -> usize {
        usize::from(!on)
    }
}

