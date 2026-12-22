//! C315, `[D]` ours, #133: the bugs page's choices as `prefs.ini` keeps them, one `docs/bugs.md` entry each.

use super::{Prefs, PRESENTATION};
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: drop either `chain` half in `ids`, or either arm in `read`.
    #[test]
    fn the_list_names_both_kinds_and_reads_back() {
        let mut p = Prefs::default();
        assert_eq!(ids(&p), "");
        read(&mut p, "B2, B64,B9999");
        assert!(p.fixes.is_fixed(Quirk::EventDeckParityLocksOutEvenCounties));
        assert!(p.screen_fixes.grey_county_name);
        assert_eq!(ids(&p), "B2,B64");
        let mut back = Prefs::default();
        read(&mut back, &ids(&p));
        assert_eq!(back, p);
    }
}
