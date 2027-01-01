//! C315, `[D]` ours, #133: the bugs page's choices as `prefs.ini` keeps them, one `docs/bugs.md` entry each.

use super::{enhanced_changes, enhanced_changes_screen, Prefs, Quirks, PRESENTATION};
use l2_net::Quirk;

pub fn ids(p: &Prefs) -> String {
    let rules = Quirk::ALL.iter().filter(|q| p.fixes.is_fixed(**q)).map(|q| q.entry());
    let screen = PRESENTATION.iter().filter(|(f, _, _)| p.screen_fixes.is_fixed(f)).map(|(_, id, _)| *id);
    rules.chain(screen).collect::<Vec<_>>().join(",")
}

/// An entry this build does not know is dropped, as `Quirks::from_bits` drops a bit.
pub fn read(p: &mut Prefs, list: &str) {
    for id in list.split(',').map(str::trim) {
        fix(&mut p.fixes, &mut p.screen_fixes, id);
    }
}

pub(super) fn fix(fixes: &mut l2_net::Quirks, screen: &mut Quirks, id: &str) {
    if let Some(q) = Quirk::ALL.iter().find(|q| q.entry() == id) {
        fixes.set_reproduced(*q, false);
    }
    if let Some((field, _, _)) = PRESENTATION.iter().find(|(_, e, _)| *e == id) {
        screen.set_fixed(field, true);
    }
}

/// [D] C444: [`kept`] of a player who keeps every plain bug, the ones a later build learns to fix too.
const ALL: &str = "all";

/// [D] C444: the plain bugs the player keeps, as `KeptBugs=` holds them.
pub fn kept(p: &Prefs) -> String {
    let rules = Quirk::ALL.iter().filter(|q| !q.changes_play()).map(|q| (q.entry(), p.fixes.reproduces(*q)));
    let screen = PRESENTATION.iter().filter(|(f, _, _)| !Quirks::changes_play(f)).map(|(f, id, _)| (*id, !p.screen_fixes.is_fixed(f)));
    let rows: Vec<_> = rules.chain(screen).collect();
    if rows.iter().all(|(_, kept)| *kept) {
        return ALL.into();
    }
    rows.iter().filter(|(_, kept)| *kept).map(|(id, _)| *id).collect::<Vec<_>>().join(",")
}

/// [D] C444: every plain bug fixed but those in `kept`; `None` is a file from before the key.
pub fn fix_plain(p: &mut Prefs, kept: Option<&str>) {
    let kept: Vec<&str> = kept.unwrap_or("").split(',').map(str::trim).collect();
    let keeps = |id: &str| kept.contains(&ALL) || kept.contains(&id);
    for q in Quirk::ALL.iter().filter(|q| !q.changes_play()) {
        p.fixes.set_reproduced(*q, keeps(q.entry()));
    }
    for (field, id, _) in PRESENTATION.iter().filter(|(f, _, _)| !Quirks::changes_play(f)) {
        p.screen_fixes.set_fixed(field, !keeps(id));
    }
}

/// [D] C464: the rule changes, each with whether it is ticked and whether Enhanced takes it.
pub(super) fn rule_changes(fixes: &l2_net::Quirks, screen: &Quirks) -> Vec<(&'static str, bool, bool)> {
    let rules = Quirk::ALL.iter().filter(|q| q.changes_play()).map(|q| (q.entry(), fixes.is_fixed(*q), enhanced_changes(*q)));
    let shown = PRESENTATION
        .iter()
        .filter(|(f, _, _)| Quirks::changes_play(f))
        .map(|(f, id, _)| (*id, screen.is_fixed(f), enhanced_changes_screen(f)));
    rules.chain(shown).collect()
}

/// [D] C464: the rule changes ticked, as `SetAside=` holds them.
pub fn changes_taken(p: &Prefs) -> String {
    rule_changes(&p.fixes, &p.screen_fixes).iter().filter(|(_, on, _)| *on).map(|(id, _, _)| *id).collect::<Vec<_>>().join(",")
}

/// [D] C464: the rule changes left unticked, as `LeftOff=` holds them: one in neither list is newer than the file.
pub fn left_off(p: &Prefs) -> String {
    rule_changes(&p.fixes, &p.screen_fixes).iter().filter(|(_, on, _)| !on).map(|(id, _, _)| *id).collect::<Vec<_>>().join(",")
}

/// [D] C464: Enhanced's rule changes in the nightly and numbered versions from before `LeftOff=`. Never add to it.
const BEFORE_LEFT_OFF: [&str; 7] = ["B2", "B3", "B4", "B10", "B42", "B109", "B279"];

/// [D] C464: a rule change newer than the file takes the value of the choice its ticks are closer to. Classic ticks
/// none, so a tick outside Enhanced's list is as far from both, and most of Enhanced's own decide it.
pub fn join_newer(p: &mut Prefs, left_off: Option<&str>) {
    let rows = rule_changes(&p.fixes, &p.screen_fixes);
    let seen: Vec<&str> = left_off.map_or(BEFORE_LEFT_OFF.to_vec(), |l| l.split(',').map(str::trim).collect());
    let is_newer = |id: &str| !seen.contains(&id);
    let of_enhanced = rows.iter().filter(|(_, _, enhanced)| *enhanced);
    let (newer, known): (Vec<_>, Vec<_>) = of_enhanced.partition(|(id, on, _)| !on && is_newer(id));
    let ticked = known.iter().filter(|(_, on, _)| *on).count();
    if 2 * ticked > known.len() {
        newer.iter().for_each(|(id, _, _)| read(p, id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: drop either `chain` half in `ids`, or either arm in `read`.
    #[test]
    fn the_list_names_both_kinds_and_reads_back() {
        let none = Prefs { fixes: l2_net::Quirks::FAITHFUL, screen_fixes: Quirks::default(), ..Prefs::default() };
        let mut p = none;
        assert_eq!(ids(&p), "");
        read(&mut p, "B2, B64,B9999");
        assert!(p.fixes.is_fixed(Quirk::EventDeckParityLocksOutEvenCounties));
        assert!(p.screen_fixes.grey_county_name);
        assert_eq!(ids(&p), "B2,B64");
        let mut back = none;
        read(&mut back, &ids(&p));
        assert_eq!(back, p);
    }

    /// C444. Ablation: drop the `ALL` arm of `kept` or of `keeps`, or swap `keeps` for `!keeps`.
    #[test]
    fn the_kept_bugs_read_back_and_no_list_keeps_none() {
        let mut p = Prefs::default();
        assert_eq!(kept(&p), "");
        fix_plain(&mut p, Some("B267, B64"));
        assert!(p.fixes.reproduces(Quirk::DeadArcherKeepsShooting) && !p.screen_fixes.grey_county_name);
        assert_eq!(kept(&p), "B267,B64");
        fix_plain(&mut p, Some("all"));
        assert_eq!((p.fixes, p.screen_fixes, kept(&p).as_str()), (l2_net::Quirks::FAITHFUL, Quirks::default(), "all"));
        fix_plain(&mut p, None);
        assert_eq!(p, Prefs::default());
    }

    /// Every rule change Enhanced had before B349, and five of the seven it keeps (not B8 or B14).
    const ALL_TICKED: &str = "B1,B2,B3,B4,B10,B17,B42,B109,B279,B309,B276,B280";

    fn ticked(list: &str) -> Prefs {
        let mut p = Prefs::default();
        read(&mut p, list);
        p
    }

    /// C464. Ablation: name B349 in `BEFORE_LEFT_OFF`, or make `is_newer` true where `LeftOff=` names the id.
    #[test]
    fn a_rule_change_newer_than_the_file_joins_the_ticks_and_one_left_off_stays_off() {
        let on = |p: &Prefs| p.screen_fixes.is_fixed("army_panel_says_when_food_is_short");
        for (list, left, want) in [
            (ALL_TICKED, None, true),
            (ALL_TICKED, Some("B8,B14"), true),
            (ALL_TICKED, Some("B8,B14,B349,B381"), false),
            ("B2,B3,B4,B10", None, true),
        ] {
            let mut p = ticked(list);
            join_newer(&mut p, left);
            assert_eq!(on(&p), want, "{list} {left:?}");
            let mut with = ticked(list);
            with.fixes.set_reproduced(Quirk::GivingUpIgnoresTheBattle, !want);
            assert_eq!(p.fixes, with.fixes, "B381 is as new, and no other tick moves");
        }
    }

    /// C464. Ablation: `>=` or a dropped `2 *` in `join_newer`; count the ticks outside Enhanced's list.
    #[test]
    fn a_file_closer_to_classic_gets_no_rule_change() {
        for list in ["", "B2,B3,B4", "B1,B17,B309,B276,B280,B2,B3,B4"] {
            let mut p = ticked(list);
            join_newer(&mut p, None);
            assert_eq!(p, ticked(list), "{list}");
        }
        let half = "B2,B3,B4";
        let mut p = ticked(half);
        join_newer(&mut p, Some("B109,B279,B349"));
        assert_eq!(p, ticked(half), "three of the six the file knew");
    }

    /// C464. Ablation: `on` for `!on` in `left_off`.
    #[test]
    fn the_rule_changes_left_off_are_named() {
        assert_eq!(left_off(&ticked("B2,B3,B4,B10,B17,B42,B109,B279,B309,B276,B280,B8,B14")), "B1,B381,B349");
    }
}
