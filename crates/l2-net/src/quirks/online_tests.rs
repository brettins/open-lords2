//! #17: the bugs every network game plays fixed.

use super::*;

/// Ablation: `online` returning `self` unchanged.
#[test]
fn online_fixes_the_enforced_quirks_and_leaves_the_rest() {
    let online = Quirks::FAITHFUL.online();
    for q in Quirk::ALL {
        assert_eq!(online.is_fixed(*q), q.fixed_online(), "{}", q.name());
    }
    assert!(online.is_fixed(Quirk::SplitShortfallGoesUneaten));
    // #17: a bug a player can use against another; the AI's own bugs and the luck of the start stay the host's.
    for entry in ["B4", "B8", "B10", "B14", "B51", "B52", "B53", "B109", "B274", "B279", "B295", "B381"] {
        assert!(Quirk::ALL.iter().any(|q| q.entry() == entry && q.fixed_online()), "{entry}");
    }
    for entry in ["B2", "B3", "B17", "B267"] {
        assert!(Quirk::ALL.iter().any(|q| q.entry() == entry && !q.fixed_online()), "{entry}");
    }
    assert_eq!(Quirks::FIXED.online(), Quirks::FIXED);
    assert_eq!(online.online(), online);
}
