//! The original raises these through its message system by numeric id, and
//! **the id is the `L2.eng` group number** — message `0x92` is group 146,
//! *"Uncertain times."*. The ids are carried here because
//! that correspondence is the only thing linking a rule to the string a player
//! and it is how the event table and the bankruptcy escalation
//! were both cross-checked: the prose says what the code does.

use crate::phase::Pass;

pub const MSG_UNREST_WARNING: u16 = 0x92;

pub const MSG_UNREST_LEVEL: [u16; 4] = [0x96, 0x97, 0x98, 0x99];

/// `Territory_SecedeMinorBlocks` raises `0x7F` — `L2.eng` group 127,
/// *"Deeming itself too far from the heart of your empire, this county has
/// declared independence and thrown out your officials."* — when **exactly
/// one** county was cut off.
pub const MSG_COUNTY_SECEDED: u16 = 0x7F;

/// …and `0x80`, group 128 *"Your lands divide."*, when more than one was.
pub const MSG_LANDS_DIVIDE: u16 = 0x80;

/// The three messages `Army_Starve` (`0x004ACE5E`) raises, by starvation stage.
///
/// `0x116` = `L2.eng` group 278 *"Unfed troops."*, `0x117` = 279 *"Starving
/// troops."*, `0x118` = 280 *"Army perishes."* — and the group number equalling
/// the message id is the rule three subsystems have already established.
pub const MSG_ARMY_UNFED: u16 = 0x116;
pub const MSG_ARMY_STARVING: u16 = 0x117;
pub const MSG_ARMY_PERISHES: u16 = 0x118;

/// `Weather_UpdateAll` (`0x00449889`) raises `0x8F` — `L2.eng` group 143,
/// *"Drought."* — for a county the recipient owns that banded Drought, and
/// `0x90`, group 144 *"Flooding."*, for one that flooded. Each sits directly in
/// front of the `FUN_00469A9C` call that ruins the field. `docs/formats/eng.md`
/// §5 had both rows as `[D]`; the two `Msg_Enqueue` sites make them `[V]`.
pub const MSG_DROUGHT: u16 = 0x8F;
pub const MSG_FLOODING: u16 = 0x90;

/// `Castle_BuildTick` (`0x004508DE`) raises `0xA3`, `L2.eng` group 163 *"Castle complete"*:
/// `Msg_Enqueue(0, to, 0xa3, castleDegraded == 2, 0x12, county, 0, 0)`, `00450000.c:358-361`.
pub const MSG_CASTLE_COMPLETE: u16 = 0xA3;

/// `Msg_DrawWindow` (`0x0047309E`) category `0x10`: `Army_Starve`'s three letters.
pub const CATEGORY_COUNTY_TALL: u8 = 0x10;
/// `Msg_DrawWindow` (`0x0047309E`) category `0x12`: `Castle_BuildTick`'s letter.
pub const CATEGORY_CASTLE: u8 = 0x12;

/// The test a `Season_Advance` (`0x00448440`) pass makes before `Msg_Enqueue` (`0x00472BC5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// `Msg_Enqueue(0, realm, …)`: no test at the site.
    Realm(u8),
    /// `if (realm == g_localPlayer) Msg_Enqueue(0, g_localPlayer, …)`.
    LocalIs(u8),
    /// `Wages_PayAll` (`0x004ACBD4`) `004a0000.c:5341`: the `else` of `g_localPlayer == realm`.
    LocalIsNot(u8),
}

/// One `Msg_Enqueue` (`0x00472BC5`) call of a season pass, with the recipient as the
/// site named it. The ring's peer keeps or drops it (`docs/netcode.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    pub reader: Reader,
    pub group: u16,
    pub variant: u8,
    pub category: u8,
    pub county: u8,
    /// `+0x13`: the realm `0x111` names.
    pub spare: u8,
    /// [D] C451, ours: the county the letter is about, set even where the site passes 0
    /// (`Weather_UpdateAll`, `0x00449889`). 0 for a realm's.
    pub about: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    UnrestWarning { county: u8 },
    UnrestRising { county: u8, level: u8 },
    /// The counter reached 4 and `FUN_004AC185` raised the peasant mob. The
    /// counter resets.
    Revolt { county: u8 },
    Bankrupt { realm: u8, stage: u8, action: crate::industry::BankruptcyAction },
    Event { county: u8, kind: crate::event::EventKind },
    CastleBuilt { county: u8, castle_type: u8 },
    CountySeceded { realm: u8, county: u8 },
    LandsDivide { realm: u8, counties: u8 },
    ArmyStarving { realm: u8, unit: usize, county: u8, stage: i32 },
    Drought { county: u8 },
    Flooding { county: u8 },
}

impl Message {
    pub fn original_id(self) -> Option<u16> {
        match self {
            Message::UnrestWarning { .. } => Some(MSG_UNREST_WARNING),
            Message::UnrestRising { level, .. } => {
                MSG_UNREST_LEVEL.get(level.saturating_sub(1) as usize).copied()
            }
            // The event id *is* the `L2.eng` group, so there is nothing to look
            // up: see `crate::event`.
            Message::Event { kind, .. } => Some(kind.id()),
            Message::Bankrupt { action, .. } => action.message_id(),
            Message::CastleBuilt { .. } => Some(MSG_CASTLE_COMPLETE),
            Message::Drought { .. } => Some(MSG_DROUGHT),
            Message::Flooding { .. } => Some(MSG_FLOODING),
            Message::CountySeceded { .. } => Some(MSG_COUNTY_SECEDED),
            Message::LandsDivide { .. } => Some(MSG_LANDS_DIVIDE),
            Message::ArmyStarving { stage, .. } => Some(match stage {
                1 => MSG_ARMY_UNFED,
                2..=4 => MSG_ARMY_STARVING,
                _ => MSG_ARMY_PERISHES,
            }),
            _ => None,
        }
    }
}

impl Message {
    pub fn county(self) -> Option<u8> {
        match self {
            Message::UnrestWarning { county }
            | Message::UnrestRising { county, .. }
            | Message::Revolt { county }
            | Message::Event { county, .. }
            | Message::CastleBuilt { county, .. }
            | Message::ArmyStarving { county, .. }
            | Message::CountySeceded { county, .. }
            | Message::Drought { county }
            | Message::Flooding { county } => Some(county),
            Message::Bankrupt { .. } | Message::LandsDivide { .. } => None,
        }
    }

    /// The `Msg_Enqueue` calls the original makes where this was raised. `owner` is the
    /// county's owner at that instant: `Unrest_UpdateAll` (`0x0044AA41`) enqueues before
    /// `County_RaiseRevolt` (`0x004AC185`) clears it. `Revolt` and `Event` have none here:
    /// `County_RaiseRevolt` enqueues nothing and `Event_Post` (`0x00448D7E`) posts events.
    pub fn notices(self, owner: u8) -> Vec<Notice> {
        let Some(group) = self.original_id() else { return Vec::new() };
        let about = self.county().unwrap_or(0);
        let plain = |reader, category, county| Notice { reader, group, variant: 0, category, county, spare: 0, about };
        match self {
            // `00440000.c:7572-7599`
            Message::UnrestWarning { county } | Message::UnrestRising { county, .. } => {
                vec![plain(Reader::Realm(owner), crate::mob::CATEGORY_COUNTY_NOTICE, county)]
            }
            // `00440000.c:7209-7217`: the county argument is 0.
            Message::Drought { .. } | Message::Flooding { .. } => vec![plain(Reader::LocalIs(owner), 0, 0)],
            // `004a0000.c:5318-5341`
            Message::Bankrupt { realm, action, .. } => {
                let mut out = Vec::new();
                if let Some(rival) = action.rival_message_id() {
                    out.push(plain(Reader::LocalIs(realm), 0, 0));
                    out.push(Notice { group: rival, spare: realm, ..plain(Reader::LocalIsNot(realm), 0, 0) });
                } else {
                    out.push(plain(Reader::Realm(realm), 0, 0));
                }
                out
            }
            // `Territory_SecedeMinorBlocks` (`0x0044AE51`) `00440000.c:7683-7689`: `0x80` carries no county.
            Message::CountySeceded { realm, county } => vec![plain(Reader::LocalIs(realm), 0, county)],
            Message::LandsDivide { realm, .. } => vec![plain(Reader::LocalIs(realm), 0, 0)],
            // `004a0000.c:5388-5395`
            Message::ArmyStarving { realm, county, .. } => {
                vec![plain(Reader::Realm(realm), CATEGORY_COUNTY_TALL, county)]
            }
            Message::CastleBuilt { county, .. } => vec![plain(Reader::Realm(owner), CATEGORY_CASTLE, county)],
            Message::Revolt { .. } | Message::Event { .. } => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeasonReport {
    pub passes: Vec<Pass>,
    pub messages: Vec<Message>,
    pub revolts: Vec<u8>,
    /// Sorties that `County_MakeIndependent` (`0x004AC3C6`) starts in this pass. The tick that
    /// makes one raises it at once, so the save codec does not carry the field.
    pub sorties: Vec<crate::units_tick::Encounter>,
    /// The season's `Msg_Enqueue` (`0x00472BC5`) calls in the original's order. The turn
    /// posts them the tick they are made, so the save codec does not carry the field.
    pub notices: Vec<Notice>,
}

impl SeasonReport {
    pub fn new() -> SeasonReport {
        SeasonReport::default()
    }

    pub fn message(&mut self, m: Message) {
        if let Message::Revolt { county } = m {
            self.revolts.push(county);
        }
        self.messages.push(m);
    }

    /// [`SeasonReport::message`], and the letter the original enqueues beside it.
    pub fn tell(&mut self, m: Message, owner: u8) {
        self.notices.extend(m.notices(owner));
        self.message(m);
    }

    /// [`SeasonReport::tell`] for a pass that pushed onto `messages` from index `from`.
    pub fn address_from(&mut self, from: usize, owner_of: impl Fn(u8) -> u8) {
        for i in from..self.messages.len() {
            let m = self.messages[i];
            self.notices.extend(m.notices(owner_of(m.county().unwrap_or(0))));
        }
    }

    pub fn for_county(&self, county: u8) -> impl Iterator<Item = &Message> {
        self.messages.iter().filter(move |m| m.county() == Some(county))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrest_messages_carry_the_ids_the_document_records() {
        assert_eq!(Message::UnrestWarning { county: 1 }.original_id(), Some(0x92));
        for level in 1..=4u8 {
            assert_eq!(
                Message::UnrestRising { county: 1, level }.original_id(),
                Some(MSG_UNREST_LEVEL[level as usize - 1])
            );
        }
    }

    #[test]
    fn a_revolt_is_recorded_in_both_places() {
        let mut r = SeasonReport::new();
        r.message(Message::Revolt { county: 4 });
        assert_eq!(r.revolts, vec![4]);
        assert_eq!(r.for_county(4).count(), 1);
        assert_eq!(r.for_county(5).count(), 0);
    }

    /// `Wages_PayAll` (`0x004ACBD4`) `004a0000.c:5314-5341`; ablation: the `rival_message_id` arm.
    #[test]
    fn each_bankruptcy_stage_enqueues_what_wages_pay_all_does() {
        use crate::industry::BankruptcyAction as A;
        let of = |action| Message::Bankrupt { realm: 3, stage: 1, action }.notices(0);
        for (action, group) in
            [(A::Warned, 0x10E), (A::MercenariesDesert, 0xA0), (A::Desertion, 0x11F), (A::LastWarning, 0x10F)]
        {
            let n = of(action);
            assert_eq!(n.len(), 1);
            assert_eq!((n[0].reader, n[0].group, n[0].spare), (Reader::Realm(3), group, 0));
        }
        let n = of(A::Mutiny);
        assert_eq!((n[0].reader, n[0].group, n[0].spare), (Reader::LocalIs(3), 0x110, 0));
        assert_eq!((n[1].reader, n[1].group, n[1].spare), (Reader::LocalIsNot(3), 0x111, 3));
    }

    /// `County_RaiseRevolt` (`0x004AC185`) has no `Msg_Enqueue`; `Event_Post` (`0x00448D7E`) posts events.
    #[test]
    fn a_revolt_and_an_event_enqueue_nothing_here() {
        assert!(Message::Revolt { county: 4 }.notices(1).is_empty());
        assert!(Message::Event { county: 4, kind: crate::event::EventKind::Plague }.notices(1).is_empty());
    }
}
