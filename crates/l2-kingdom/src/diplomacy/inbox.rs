#![allow(unused_imports)]
use super::*;
use super::standing::*;
use super::replies::*;
use super::ai::*;
use super::tests::*;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use l2_net::Pcg32;

/// `Diplo_Post` (`0x004A2621`) — **the only writer of the inbox**, and the
/// player's whole outgoing side in single player.
pub fn post(
    realms: &mut [Realm],
    diplomacy: &mut Diplomacy,
    from: u8,
    to: u8,
    kind: Kind,
    gold: i32,
    county: u8,
) {
    let to_i = (to as usize).min(MAX_REALMS - 1);
    let Some(slot) = diplomacy.inbox[to_i].iter_mut().find(|s| s.from == 0) else { return };
    slot.from = from;
    slot.kind = kind.byte();
    slot.county = county;
    slot.gold = gold;
    if kind == Kind::Compliment {
        let p = realms[to_i].pair_mut(from);
        p.compliments_from = p.compliments_from.wrapping_add(1);
    }
    realms[to_i].pair_mut(from).has_mail = true;
    if gold == 0 {
        return;
    }
    let gold = gold.min(realms[from as usize].gold);
    realms[from as usize].gold -= gold;
    realms[to_i].gold += gold;
}

/// `NetAct_DiploReply` (`0x00448339`), action 0x2B of opcode 0x4A: a human lord's
/// gift lands only if the sender still holds it, and `+0x8C + from * 0x10` is
/// overwritten, not maxed. [V]
/// #29: it also pays only gold `from` offered `to` by letter, once; the original's
/// `0x4A` checks no offer, and netcode is the exception (`docs/netcode.md`).
pub fn gift_reply(realms: &mut [Realm], to: u8, from: u8, gold: i32) -> bool {
    let (to, from) = (to as usize, from as usize);
    if to >= realms.len() || from >= realms.len() {
        return false;
    }
    let offered = &mut realms[to].pair_mut(from as u8).gift_offered;
    if gold < 0 || gold > *offered {
        return false;
    }
    *offered -= gold;
    if gold > realms[from].gold {
        return false;
    }
    realms[to].gold += gold;
    realms[from].gold -= gold;
    realms[to].pair_mut(from as u8).best_gift = gold;
    true
}

/// #29: `NetCmd_ReadDiploLetter` (`0x00445960`) kind 0, on every peer: what a
/// [`gift_reply`] from `to` may later take.
pub fn offer_gift(realms: &mut [Realm], from: u8, to: u8, gold: i32) {
    if gold > 0 && usize::from(to) < realms.len() && usize::from(from) < realms.len() {
        let offered = &mut realms[usize::from(to)].pair_mut(from).gift_offered;
        *offered = offered.saturating_add(gold);
    }
}

/// #160: an alliance `from` offered `to`, by an AI's prompt or a letter of kind 3
/// (`NetCmd_ReadDiploLetter` `0x00445960`), on every peer: what a `FormAlliance` from
/// `to` may take up.
pub fn offer_alliance(realms: &mut [Realm], from: u8, to: u8) {
    if from != to && usize::from(to) < realms.len() && usize::from(from) < realms.len() {
        realms[usize::from(to)].pair_mut(from).alliance_offered = true;
    }
}

/// #160 [D]: `FUN_00436872` (`0x00436872`) forms the alliance unchecked; we form it only
/// from an offer, and not while `me` has an ally, the test `Msg_DrawWindow` (`0x0047309E`,
/// `00470000.c:1872`) and `Msg_DrawDiplomacy` (`0x00475E07`) make before they show one.
pub fn accept_alliance(realms: &mut [Realm], me: u8, offerer: u8) -> bool {
    let n = realms.len().min(MAX_REALMS);
    if me == offerer || usize::from(me.max(offerer)) >= n {
        return false;
    }
    let mine = &mut realms[usize::from(me)];
    if !mine.pair(offerer).alliance_offered || mine.ally != 0 {
        return false;
    }
    mine.pair_mut(offerer).alliance_offered = false;
    form_alliance(realms, me, offerer);
    true
}

/// #29: no reply to `to`'s offers is coming once its seat goes or the game is resumed.
pub fn forget_offers(realms: &mut [Realm], to: u8) {
    if let Some(r) = realms.get_mut(usize::from(to)) {
        r.pairs.iter_mut().for_each(|p| (p.gift_offered, p.alliance_offered) = (0, false));
    }
}

/// **AI turn step 1** — `Diplo_AnswerInbox` (`0x004A277D`).
///
/// Because a human realm's AI turn is skipped entirely (`realm +0x05`), a
/// letter posted to a person's inbox would never be answered. In single player
/// nothing posts one; in multiplayer the send goes through the netcode instead.
pub fn answer_inbox(
    realms: &mut [Realm],
    diplomacy: &mut Diplomacy,
    tables: &Tables,
    realm: u8,
) -> Vec<Letter> {
    let mut out = Vec::new();
    let me = (realm as usize).min(MAX_REALMS - 1);
    for slot in 0..INBOX_SLOTS {
        let entry = diplomacy.inbox[me][slot];
        if entry.from == 0 {
            break;
        }
        if entry.from == realm {
            continue;
        }
        let Some(kind) = Kind::from_byte(entry.kind) else { continue };
        out.extend(match kind {
            Kind::Gift => reply_gift(realms, tables, realm, entry.from, entry.gold),
            Kind::Compliment => reply_compliment(realms, realm, entry.from),
            Kind::Insult => reply_insult(realms, realm, entry.from),
            Kind::OfferAlliance => {
                reply_alliance_offer(realms, diplomacy, realm, entry.from, realms_active(realms))
            }
            Kind::EndAlliance => reply_alliance_end(realms, realm, entry.from),
            Kind::AskHelp => {
                reply_help_request(realms, diplomacy, tables, realm, entry.from, entry.county)
            }
            Kind::AskAttack => {
                reply_attack_request(realms, diplomacy, tables, realm, entry.from, entry.county)
            }
        });
    }
    diplomacy.inbox[me] = [InboxSlot::default(); INBOX_SLOTS];
    for other in 0..MAX_REALMS {
        realms[me].pair_mut(other as u8).has_mail = false;
    }
    out
}

/// `g_realmsActive` (`0x00554004`) as *"realms still in play"*.
pub fn realms_active(realms: &[Realm]) -> usize {
    realms.iter().skip(1).take(MAX_REALMS - 1).filter(|r| r.strength != 0).count()
}

#[cfg(test)]
mod gift_reply_tests {
    use super::*;

    /// Ablation: `gold > realms[from].gold` or `best_gift = gold` in `gift_reply`.
    #[test]
    fn a_seats_gift_lands_only_while_the_sender_holds_it() {
        let mut realms = vec![Realm::new(); MAX_REALMS];
        (realms[1].gold, realms[2].gold) = (300, 0);
        realms[2].pair_mut(1).best_gift = 900;
        offer_gift(&mut realms, 1, 2, 301);
        assert!(gift_reply(&mut realms, 2, 1, 300));
        assert_eq!((realms[1].gold, realms[2].gold), (0, 300));
        assert_eq!(realms[2].pair(1).best_gift, 300, "`+0x8C + from * 0x10` = gold, not max");
        assert!(!gift_reply(&mut realms, 2, 1, 1), "spent since sending");
        assert_eq!((realms[1].gold, realms[2].gold), (0, 300));
        assert_eq!(realms[2].pair(1).gift_offered, 0, "a refused reply spends its offer too");
    }

    /// #29. Ablation: `gold > *offered` in `gift_reply`.
    #[test]
    fn a_reply_takes_only_what_was_offered() {
        let mut realms = vec![Realm::new(); MAX_REALMS];
        realms[1].gold = 1000;
        assert!(!gift_reply(&mut realms, 2, 1, 1000), "no letter, no gold");
        offer_gift(&mut realms, 1, 2, 100);
        assert!(!gift_reply(&mut realms, 3, 1, 100), "offered to 2, not 3");
        assert!(!gift_reply(&mut realms, 2, 1, 101), "more than the letter");
        assert!(gift_reply(&mut realms, 2, 1, 100));
        assert!(!gift_reply(&mut realms, 2, 1, 100), "a reply pays once");
        assert_eq!((realms[1].gold, realms[2].gold, realms[3].gold), (900, 100, 0));
    }

    /// #29. Ablation: `gold < 0` in `gift_reply`, or `gold > 0` in `offer_gift`.
    /// A 0-crown gift still lands: `NetAct_DiploReply` 00440000.c:6227-6230.
    #[test]
    fn no_gift_moves_gold_backwards() {
        let mut realms = vec![Realm::new(); MAX_REALMS];
        realms[2].gold = 500;
        offer_gift(&mut realms, 1, 2, -400);
        assert_eq!(realms[2].pair(1).gift_offered, 0);
        assert!(!gift_reply(&mut realms, 2, 1, -400));
        assert_eq!((realms[1].gold, realms[2].gold), (0, 500));
        realms[2].pair_mut(1).best_gift = 70;
        assert!(gift_reply(&mut realms, 2, 1, 0), "an empty purse's gift");
        assert_eq!(realms[2].pair(1).best_gift, 0, "overwritten, as `+0x8C + from * 0x10`");
    }

    /// #160. Ablation: the `alliance_offered` or `ally != 0` test in `accept_alliance`.
    #[test]
    fn an_alliance_forms_only_from_an_offer_once() {
        let mut realms = vec![Realm::new(); MAX_REALMS];
        assert!(!accept_alliance(&mut realms, 2, 1), "nobody offered");
        assert_eq!((realms[1].ally, realms[2].ally), (0, 0));
        offer_alliance(&mut realms, 1, 2);
        offer_alliance(&mut realms, 3, 2);
        offer_alliance(&mut realms, 4, 1);
        assert!(accept_alliance(&mut realms, 2, 1));
        assert_eq!((realms[1].ally, realms[2].ally), (2, 1));
        assert!(!accept_alliance(&mut realms, 2, 1), "taken up once");
        assert!(!accept_alliance(&mut realms, 2, 3), "not while 2 has an ally");
        assert_eq!(realms[3].ally, 0);
        break_alliance(&mut realms, 2, 1);
        assert!(accept_alliance(&mut realms, 2, 3), "3's offer stands once that ends, as it shows again");
        offer_alliance(&mut realms, 4, 4);
        offer_alliance(&mut realms, 9, 4);
        assert!(realms[4].pairs.iter().all(|p| !p.alliance_offered), "no offer from itself or past the end");
        (realms[4].pair_mut(4).alliance_offered, realms[4].pair_mut(5).alliance_offered) = (true, true);
        assert!(!accept_alliance(&mut realms, 4, 4) && realms[4].ally == 0, "no realm allies itself");
        assert!(!accept_alliance(&mut realms, 4, 9), "nor one past the end");
    }
}
