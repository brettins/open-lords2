//! `[D]` C403: what a game needs to go on without its host. The original's session opens with
//! `MIGRATEHOST` (`_DAT_004e5ab4 = 0x44`, `004b0000.c:5471`) `[V]`, and
//! on the Sierra service `Net_PumpReceive` (`0x004B8C3A`, `004b0000.c:6201-6221`) makes the lowest-numbered
//! player left the host `[V]`, as ours does. That DirectPlay chooses on the other services is `[I]`.

use crate::canonical::{Canonical, CodecError, Decode, Encode, Reader};
use crate::command::PlayerSlot;
use crate::packet::Message;

/// Where a seat that lost the host finds the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    Address(String),
    Code { relay: String, code: String },
}

/// The join code and what lets its next host take it over (`l2_relay` `TAKE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    pub relay: String,
    pub code: String,
    pub key: String,
}

/// The host's word to the seat that goes on for it. With no `pass` that seat opens a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heir {
    pub pass: Option<Pass>,
    /// C260: a player is taken back by its install, here as [`crate::mark`]: the id itself would let
    /// this seat come back as another player (#172).
    pub salt: [u8; 16],
    pub marks: Vec<(PlayerSlot, [u8; 16])>,
}

pub(crate) const TAG_HEIR: u8 = 24;
const TAG_OPEN: u8 = 25;
const TAG_WAYS: u8 = 26;
pub(crate) const TAG_HELD: u8 = 27;

pub(crate) fn encode(m: &Message, out: &mut Canonical) {
    match m {
        Message::Heir(h) => {
            out.u8(TAG_HEIR);
            out.option(h.pass.as_ref(), |c, p| [&p.relay, &p.code, &p.key].into_iter().for_each(|s| c.str(s)));
            out.raw(&h.salt);
            out.seq(&h.marks, |c, (s, i)| {
                c.u8(s.index());
                c.raw(i);
            });
        }
        Message::Open(at) => {
            out.u8(TAG_OPEN);
            out.str(at);
        }
        Message::Ways(ways) => {
            out.u8(TAG_WAYS);
            out.seq(ways, |c, w| w.encode(c));
        }
        Message::Held => out.u8(TAG_HELD),
        _ => unreachable!("packet.rs encodes the rest"),
    }
}

pub(crate) fn decode(tag: u8, input: &mut Reader<'_>) -> Result<Message, CodecError> {
    Ok(match tag {
        TAG_HEIR => Message::Heir(Box::new(Heir {
            pass: input.option(|r| Ok(Pass { relay: r.str()?.into(), code: r.str()?.into(), key: r.str()?.into() }))?,
            salt: input.raw(16)?.try_into().expect("sixteen bytes"),
            marks: input.seq(|r| Ok((crate::seat::slot(r)?, r.raw(16)?.try_into().expect("sixteen bytes"))))?,
        })),
        TAG_OPEN => Message::Open(input.str()?.into()),
        TAG_WAYS => Message::Ways(input.seq(Way::decode)?),
        _ => Message::Held,
    })
}

impl Encode for Way {
    fn encode(&self, out: &mut Canonical) {
        match self {
            Way::Address(a) => {
                out.u8(0);
                out.str(a);
            }
            Way::Code { relay, code } => {
                out.u8(1);
                out.str(relay);
                out.str(code);
            }
        }
    }
}

impl Decode for Way {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let at = input.position();
        Ok(match input.u8()? {
            0 => Way::Address(input.str()?.into()),
            1 => Way::Code { relay: input.str()?.into(), code: input.str()?.into() },
            tag => return Err(CodecError::BadTag { tag, expected: "way to a game", at }),
        })
    }
}
