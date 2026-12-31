//! `[D]` C386: a line one player types to the others. Command 6 (`NetCmd_WriteChatLine`, `0x00441D2A`) carries the
//! sender's realm and 0x41 bytes; ours carries the seat. No tick, no digest: nothing simulated reads it.

use crate::canonical::{Canonical, CodecError, Decode, Encode, Reader};
use crate::command::PlayerSlot;

/// `Chat_Toggle` (`0x0043600C`) opens the field with `Edit_Begin(…, 0x40, 0x1D6, 0)`. [V]
pub const MAX_CHAT: usize = 0x40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// The host overwrites a joiner's with the seat of its connection (#28).
    pub from: PlayerSlot,
    pub text: String,
}

/// `[D]` #28: a line the field could have made.
fn typed(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= MAX_CHAT && !text.chars().any(|c| (c as u32) < 0x20)
}

impl Chat {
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
