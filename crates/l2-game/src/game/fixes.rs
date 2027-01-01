//! C315, `[D]` ours, #133: the bugs page's choices as `prefs.ini` keeps them, one `docs/bugs.md` entry each.

use super::{Prefs, Quirks, PRESENTATION};
use l2_net::Quirk;

pub fn ids(p: &Prefs) -> String {
    let rules = Quirk::ALL.iter().filter(|q| p.fixes.is_fixed(**q)).map(|q| q.entry());
    let screen = PRESENTATION.iter().filter(|(f, _, _)| p.screen_fixes.is_fixed(f)).map(|(_, id, _)| *id);
    rules.chain(screen).collect::<Vec<_>>().join(",")
}

/// An entry this build does not know is dropped, as `Quirks::from_bits` drops a bit.
pub fn read(p: &mut Prefs, list: &str) {
    for id in list.split(',').map(str::trim) {
        if let Some(q) = Quirk::ALL.iter().find(|q| q.entry() == id) {
            p.fixes.set_reproduced(*q, false);
        }
        if let Some((field, _, _)) = PRESENTATION.iter().find(|(_, e, _)| *e == id) {
            p.screen_fixes.set_fixed(field, true);
        }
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
}
