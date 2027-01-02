
use crate::canonical::{Canonical, CodecError, Decode, Encode, Reader};
use crate::command::{Command, PlayerSlot, Tick};

// C311: `MoveUnit` carries `+0x152`, and command 1 (`CombineArmies`) is retired.
// `[D]` #123: 12 adds `NoSeat::Name` and `NoSeat::Full`.
// `[D]` #365: 13 adds `Seated`.
// `[D]` #360: 14 adds `Finished`.
// `[D]` C386: 15 adds `Chat`.
// `[D]` C431: 24, a battle's report is its seat's own. 16 to 23 and 25 are reserved.
// `[D]` C444: 26, no message changed; the switches' word and eight more fixes in the step.
// `[D]` C393: 27, since a seed gives other starting counties.
// `[D]` C455: 27, `ToggleOption` carries a fifth option.
// `[D]` 27 adds no message: a stalled host repeats `Delay` (C389), and a network game deals other lords (C390).
// `[D]` C460: 27, no message changed; a march order picks another route over bare fields.
// `[D]` C430, C452, C459, C462, C463: 28, no message changed; Modern archers, drawbridge orders and hit answers follow other rules, and a soldier sent back to the moat walks to it.
// `[D]` #600: 29 adds battle order 12, Retreat (C417), and the step's B76 and B381 (C445, C453).
// `[D]` #719: 30, no message changed; `ToggleOption` is refused from a seat that does not host.
// `[D]` #359: 30 adds `ComputerPlays`, and C403's `Heir`, `Open`, `Ways` and `Held`.
// `[D]` C405, C458, #710, #715: 31, no message changed; a blocked soldier waits longer, an order ends the wait, a garrison sent at its own wall stays inside, and a route search tries squares in the original's order.
pub const PROTOCOL_VERSION: u16 = 31;

/// `[D]` ours; any free port serves.
pub const DEFAULT_PORT: u16 = 4712;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickPacket {
    pub tick: Tick,
    pub from: PlayerSlot,
    pub commands: Vec<Command>,
    pub acks: Vec<Ack>,
}

pub const MAX_ACKS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub tick: Tick,
    pub state_hash: u64,
}

impl TickPacket {
    pub fn empty(tick: Tick, from: PlayerSlot) -> TickPacket {
        TickPacket { tick, from, commands: Vec::new(), acks: Vec::new() }
    }
}

impl Encode for TickPacket {
    fn encode(&self, out: &mut Canonical) {
        out.u32(self.tick.0);
        out.u8(self.from.index());
        out.seq(&self.commands, |c, command| command.encode(c));
        out.seq(&self.acks, |c, ack| {
            c.u32(ack.tick.0);
            c.u64(ack.state_hash);
        });
    }
}

impl Decode for TickPacket {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let tick = Tick(input.u32()?);
        let at = input.position();
        let from = PlayerSlot::from_wire(input.u8()?)
            .ok_or(CodecError::BadTag { tag: 0, expected: "player slot", at })?;
        let commands = input.seq(Command::decode)?;
        let acks = input.seq(|r| {
            let tick = Tick(r.u32()?);
            let state_hash = r.u64()?;
            Ok(Ack { tick, state_hash })
        })?;
        Ok(TickPacket { tick, from, commands, acks })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub protocol: u16,
    pub engine: String,
    pub ruleset_hash: u64,
    pub seed: u64,
    pub slot: PlayerSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    Protocol { ours: u16, theirs: u16 },
    Engine { ours: String, theirs: String },
    Ruleset { ours: u64, theirs: u64 },
    Seed { ours: u64, theirs: u64 },
    SameSlot(PlayerSlot),
}

impl core::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Mismatch::Protocol { ours, theirs } => {
                write!(f, "protocol version {theirs} does not match ours ({ours})")
            }
            Mismatch::Engine { ours, theirs } => {
                write!(f, "engine build '{theirs}' does not match ours ('{ours}')")
            }
            Mismatch::Ruleset { ours, theirs } => write!(
                f,
                "the mod set differs: their rules hash to {theirs:016x}, ours to {ours:016x}"
            ),
            Mismatch::Seed { ours, theirs } => {
                write!(f, "session seed {theirs:016x} does not match ours ({ours:016x})")
            }
            Mismatch::SameSlot(slot) => write!(f, "both peers claim {slot}"),
        }
    }
}

impl Hello {
    pub fn check(&self, theirs: &Hello) -> Vec<Mismatch> {
        let mut out = Vec::new();
        if self.protocol != theirs.protocol {
            out.push(Mismatch::Protocol { ours: self.protocol, theirs: theirs.protocol });
            return out;
        }
        if self.engine != theirs.engine {
            out.push(Mismatch::Engine {
                ours: self.engine.clone(),
                theirs: theirs.engine.clone(),
            });
        }
        if self.ruleset_hash != theirs.ruleset_hash {
            out.push(Mismatch::Ruleset { ours: self.ruleset_hash, theirs: theirs.ruleset_hash });
        }
        if self.seed != theirs.seed {
            out.push(Mismatch::Seed { ours: self.seed, theirs: theirs.seed });
        }
        if self.slot == theirs.slot {
            out.push(Mismatch::SameSlot(self.slot));
        }
        out
    }

    /// `[D]` #123: what a joiner can know beforehand; the host seats and seeds.
    pub fn joinable(&self, theirs: &Hello) -> Vec<Mismatch> {
        let mut out = self.check(theirs);
        out.retain(|m| !matches!(m, Mismatch::SameSlot(_) | Mismatch::Seed { .. }));
        out
    }
}

impl Encode for Hello {
    fn encode(&self, out: &mut Canonical) {
        out.u16(self.protocol);
        out.str(&self.engine);
        out.u64(self.ruleset_hash);
        out.u64(self.seed);
        out.u8(self.slot.index());
    }
}

impl Decode for Hello {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let protocol = input.u16()?;
        let engine = input.str()?.to_string();
        let ruleset_hash = input.u64()?;
        let seed = input.u64()?;
        let at = input.position();
        let slot = PlayerSlot::from_wire(input.u8()?)
            .ok_or(CodecError::BadTag { tag: 0, expected: "player slot", at })?;
        Ok(Hello { protocol, engine, ruleset_hash, seed, slot })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HaltReason {
    Left,
    Timeout,
    Protocol { detail: String },
    /// C260: the host ended the game for everyone.
    Ended,
}

impl core::fmt::Display for HaltReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            HaltReason::Left => write!(f, "the player left"),
            HaltReason::Timeout => write!(f, "a peer stopped responding"),
            HaltReason::Protocol { detail } => write!(f, "protocol error: {detail}"),
            HaltReason::Ended => write!(f, "the host ended the game"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Hello(Hello),
    Tick(TickPacket),
    Halt(HaltReason),
    Join(crate::lobby::Join),
    Ready(bool),
    Roster(crate::lobby::Roster),
    Start(crate::lobby::Start),
    Refused(Vec<Mismatch>),
    /// C256: the host's state is replaced in at this tick; no seat steps past it until it has.
    ResyncAt(Tick),
    Resync(Resync),
    /// C260: a joiner leaves on purpose; what it sealed before is already sent.
    Leaving,
    /// C260: the host expects nothing from `slot` from tick `from` on.
    Retire { slot: PlayerSlot, from: Tick },
    /// C260: the host lost `slot` without a goodbye and waits for it.
    Away(PlayerSlot),
    /// C260: `slot` is back on a new connection.
    Back(PlayerSlot),
    Rejoin(Box<crate::seat::Rejoin>),
    /// C260: a game under way has no seat for this join.
    NoSeat(crate::seat::NoSeat),
    /// `[D]` #26: the host's [`crate::Pace`] delay, for every seat.
    Delay(u8),
    /// `[D]` #365: the seat the host gave a joiner, sent before the roster that holds it.
    Seated(PlayerSlot),
    /// C342: a joiner whose game is over keeps its connection for the room, and says so until
    /// it is seated; the host answers the same while the others play on.
    Finished,
    /// `[D]` #359: a joiner stops waiting for `slot`; the host hands its realm to the computer.
    ComputerPlays(PlayerSlot),
    /// C386: the host passes a joiner's line on to the others.
    Chat(crate::chat::Chat),
    /// C403: the host to the seat that takes over if it is lost; with no marks, to one that no longer does.
    Heir(Box<crate::takeover::Heir>),
    /// C403: that seat's answer, the port it listens on.
    Open(String),
    /// C403: where the others go if they lose the host.
    Ways(Vec<crate::takeover::Way>),
    /// C403: the host has this player back and seats it once its last packets are run.
    Held,
}

/// C256: the host's world after `tick`, and its digest, which the joiner's load must reproduce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resync {
    pub tick: Tick,
    pub hash: u64,
    pub state: Vec<u8>,
}

impl Encode for Message {
    fn encode(&self, out: &mut Canonical) {
        match self {
            Message::Hello(h) => {
                out.u8(TAG_HELLO);
                h.encode(out);
            }
            Message::Tick(t) => {
                out.u8(TAG_TICK);
                t.encode(out);
            }
            Message::Join(j) => {
                out.u8(TAG_JOIN);
                j.encode(out);
            }
            Message::Ready(r) => {
                out.u8(TAG_READY);
                out.bool(*r);
            }
            Message::Roster(r) => {
                out.u8(TAG_ROSTER);
                r.encode(out);
            }
            Message::Start(s) => {
                out.u8(TAG_START);
                s.encode(out);
            }
            Message::Refused(reasons) => {
                out.u8(TAG_REFUSED);
                out.seq(reasons, |c, m| m.encode(c));
            }
            Message::ResyncAt(tick) => {
                out.u8(TAG_RESYNC_AT);
                out.u32(tick.0);
            }
            Message::Resync(r) => {
                out.u8(TAG_RESYNC);
                out.u32(r.tick.0);
                out.u64(r.hash);
                out.bytes(&r.state);
            }
            Message::Halt(reason) => {
                out.u8(TAG_HALT);
                match reason {
                    HaltReason::Left => out.u8(1),
                    HaltReason::Timeout => out.u8(2),
                    HaltReason::Protocol { detail } => {
                        out.u8(3);
                        out.str(detail);
                    }
                    HaltReason::Ended => out.u8(4),
                }
            }
            Message::Delay(d) => {
                out.u8(TAG_DELAY);
                out.u8(*d);
            }
            Message::Seated(slot) => {
                out.u8(TAG_SEATED);
                out.u8(slot.index());
            }
            Message::Finished => out.u8(TAG_FINISHED),
            Message::ComputerPlays(slot) => {
                out.u8(TAG_COMPUTER_PLAYS);
                out.u8(slot.index());
            }
            Message::Chat(c) => {
                out.u8(TAG_CHAT);
                c.encode(out);
            }
            next @ (Message::Heir(_) | Message::Open(_) | Message::Ways(_) | Message::Held) => crate::takeover::encode(next, out),
            seat => crate::seat::encode(seat, out),
        }
    }
}

impl Decode for Message {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let at = input.position();
        match input.u8()? {
            TAG_HELLO => Ok(Message::Hello(Hello::decode(input)?)),
            TAG_TICK => Ok(Message::Tick(TickPacket::decode(input)?)),
            TAG_JOIN => Ok(Message::Join(crate::lobby::Join::decode(input)?)),
            TAG_READY => Ok(Message::Ready(input.bool()?)),
            TAG_ROSTER => Ok(Message::Roster(crate::lobby::Roster::decode(input)?)),
            TAG_START => Ok(Message::Start(crate::lobby::Start::decode(input)?)),
            TAG_REFUSED => Ok(Message::Refused(input.seq(Mismatch::decode)?)),
            TAG_RESYNC_AT => Ok(Message::ResyncAt(Tick(input.u32()?))),
            TAG_RESYNC => Ok(Message::Resync(Resync {
                tick: Tick(input.u32()?),
                hash: input.u64()?,
                state: input.bytes()?.to_vec(),
            })),
            TAG_HALT => {
                let at = input.position();
                let reason = match input.u8()? {
                    1 => HaltReason::Left,
                    2 => HaltReason::Timeout,
                    3 => HaltReason::Protocol { detail: input.str()?.to_string() },
                    4 => HaltReason::Ended,
                    tag => {
                        return Err(CodecError::BadTag { tag, expected: "halt reason", at });
                    }
                };
                Ok(Message::Halt(reason))
            }
            TAG_DELAY => Ok(Message::Delay(input.u8()?)),
            TAG_FINISHED => Ok(Message::Finished),
            TAG_COMPUTER_PLAYS => Ok(Message::ComputerPlays(crate::seat::slot(input)?)),
            TAG_CHAT => Ok(Message::Chat(crate::chat::Chat::decode(input)?)),
            TAG_SEATED => Ok(Message::Seated(crate::seat::slot(input)?)),
            tag @ crate::seat::TAG_LEAVING..=crate::seat::TAG_NO_SEAT => crate::seat::decode(tag, input),
            tag @ crate::takeover::TAG_HEIR..=crate::takeover::TAG_HELD => crate::takeover::decode(tag, input),
            tag => Err(CodecError::BadTag { tag, expected: "message kind", at }),
        }
    }
}

const TAG_HELLO: u8 = 1;
const TAG_TICK: u8 = 2;
const TAG_HALT: u8 = 3;
const TAG_JOIN: u8 = 4;
const TAG_READY: u8 = 5;
const TAG_ROSTER: u8 = 6;
const TAG_START: u8 = 7;
const TAG_REFUSED: u8 = 8;
const TAG_RESYNC_AT: u8 = 9;
const TAG_RESYNC: u8 = 10;
const TAG_DELAY: u8 = 17;
const TAG_SEATED: u8 = 18;
const TAG_FINISHED: u8 = 19;
const TAG_COMPUTER_PLAYS: u8 = 22;
const TAG_CHAT: u8 = 20;

impl Encode for Mismatch {
    fn encode(&self, out: &mut Canonical) {
        match self {
            Mismatch::Protocol { ours, theirs } => {
                out.u8(0);
                out.u16(*ours);
                out.u16(*theirs);
            }
            Mismatch::Engine { ours, theirs } => {
                out.u8(1);
                out.str(ours);
                out.str(theirs);
            }
            Mismatch::Ruleset { ours, theirs } => {
                out.u8(2);
                out.u64(*ours);
                out.u64(*theirs);
            }
            Mismatch::Seed { ours, theirs } => {
                out.u8(3);
                out.u64(*ours);
                out.u64(*theirs);
            }
            Mismatch::SameSlot(slot) => {
                out.u8(4);
                out.u8(slot.index());
            }
        }
    }
}

impl Decode for Mismatch {
    fn decode(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let at = input.position();
        match input.u8()? {
            0 => Ok(Mismatch::Protocol { ours: input.u16()?, theirs: input.u16()? }),
            1 => Ok(Mismatch::Engine {
                ours: input.str()?.to_string(),
                theirs: input.str()?.to_string(),
            }),
            2 => Ok(Mismatch::Ruleset { ours: input.u64()?, theirs: input.u64()? }),
            3 => Ok(Mismatch::Seed { ours: input.u64()?, theirs: input.u64()? }),
            4 => {
                let slot = PlayerSlot::from_wire(input.u8()?)
                    .ok_or(CodecError::BadTag { tag: 0, expected: "player slot", at })?;
                Ok(Mismatch::SameSlot(slot))
            }
            tag => Err(CodecError::BadTag { tag, expected: "mismatch kind", at }),
        }
    }
}
