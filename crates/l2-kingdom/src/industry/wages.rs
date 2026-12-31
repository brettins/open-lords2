use super::*;
use crate::realm::Realm;
use crate::report::Message;

/// `had_mercenaries` is `FUN_004AD230`'s return: it dismisses the realm's
/// mercenaries as a side effect and reports whether there were any. Armies are
/// not this crate's, so the caller answers,
/// [`BankruptcyAction`] tells the caller what to do to them.
pub fn pay(
    realm: &mut Realm,
    id: u8,
    had_mercenaries: bool,
    out: &mut Vec<Message>,
) -> BankruptcyAction {
    if realm.gold >= realm.wages {
        realm.gold -= realm.wages;
        realm.bankrupt_stage = 0;
        return BankruptcyAction::None;
    }
    let action = match realm.bankrupt_stage {
        0 => {
            realm.bankrupt_stage = 1;
            if had_mercenaries {
                BankruptcyAction::MercenariesDesert
            } else {
                BankruptcyAction::Warned
            }
        }
        1..=3 => {
            realm.bankrupt_stage += 1;
            BankruptcyAction::Desertion
        }
        4 => {
            realm.bankrupt_stage = 5;
            BankruptcyAction::LastWarning
        }
        _ => {
            realm.bankrupt_stage = 0;
            BankruptcyAction::Mutiny
        }
    };
    out.push(Message::Bankrupt { realm: id, stage: realm.bankrupt_stage, action });
    action
}
