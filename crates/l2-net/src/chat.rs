//! `[D]` C386: a line one player types to the others. Command 6 (`NetCmd_WriteChatLine`, `0x00441D2A`) carries the
//! sender's realm and 0x41 bytes `[V]`; ours carries the seat. No tick, no digest: nothing simulated reads it.

use crate::canonical::{Canonical, CodecError, Decode, Encode, Reader};
use crate::command::PlayerSlot;

/// `[D]` C472, B398. `Chat_Toggle` (`0x0043600C`) opens the field with `Edit_Begin(…, 0x40, 0x1D6, 0)`: 64. [V]
pub const MAX_CHAT: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// The host overwrites a joiner's with the seat of its connection (#28).
    pub from: PlayerSlot,
    pub text: String,
}

/// `[D]` #28: no blank line, none longer than a game's field takes, no control character. The font drops what it
/// has no glyph for.
fn typed(text: &str) -> bool {
    text.chars().any(|c| c != ' ') && text.chars().count() <= MAX_CHAT && !text.chars().any(|c| (c as u32) < 0x20)
}

impl Chat {
    /// `text` without the spaces after it, if [`Chat::new`] takes it.
    pub fn trimmed(text: &str) -> Option<&str> {
        let text = text.trim_end_matches(' ');
        typed(text).then_some(text)
    }

    pub fn new(from: PlayerSlot, text: &str) -> Option<Chat> {
        typed(text).then(|| Chat { from, text: text.to_string() })
    }
}

impl Encode for Chat {
    fn encode(&self, out: &mut Canonical) {
        out.u8(self.from.index());
        out.str(&self.text);
    }
}

impl Decode for Chat {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let from = crate::seat::slot(input)?;
        let at = input.position();
        let text = input.str()?;
        Chat::new(from, text).ok_or(CodecError::BadTag { tag: 0, expected: "chat line", at })
    }
}
