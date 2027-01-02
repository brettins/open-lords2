use super::*;

/// A row's state word comes from one of two `L2.eng` groups, and one panel uses
/// both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    YesNo,
    OnOff,
    /// [D] ours, C283: no `L2.eng` group names a control scheme.
    Controls,
    /// [D] ours, C469: nor a size.
    Sizes,
}

impl Words {
    pub fn group(self) -> Option<usize> {
        match self {
            Words::YesNo => Some(YES_NO_GROUP),
            Words::OnOff => Some(GROUP_ON_OFF),
            Words::Controls | Words::Sizes => None,
        }
    }

    /// The word itself: the group's string, or ours where there is no group.
    pub fn word(self, a: &crate::shell::ShellAssets, on: bool) -> String {
        match self.group() {
            Some(g) => a.text(g, self.index(on)).to_string(),
            None if self == Words::Sizes => if on { "Small" } else { "Normal" }.to_string(),
            None => if on { "Modern" } else { "Classic" }.to_string(),
        }
    }

    pub fn index(self, on: bool) -> usize {
        usize::from(!on)
    }
}

