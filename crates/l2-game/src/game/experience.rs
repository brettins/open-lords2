//! C315, `[D]` ours, #133: Classic or Enhanced, one choice that sets our added view settings.
//! `App_WinMain` has no such question; `g_options` (`0x0053F1E0`) holds none of these fields.

use super::Prefs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Experience {
    Classic,
    Enhanced,
}

/// The rows a choice owns. Battle controls, WASD, the pointer hold, tips and the bug fixes are not among them (C315).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    wide: bool,
    battle_zoomed_out: bool,
    minimap_view: bool,
    video_scanlines: bool,
}

impl Rows {
    fn of(p: &Prefs) -> Rows {
        Rows {
            wide: p.wide,
            battle_zoomed_out: p.battle_zoomed_out,
            minimap_view: p.minimap_view_on(),
            video_scanlines: p.video_scanlines,
        }
    }
}

impl Experience {
    pub const ALL: [Experience; 2] = [Experience::Classic, Experience::Enhanced];

    pub fn name(self) -> &'static str {
        match self {
            Experience::Classic => "Classic",
            Experience::Enhanced => "Enhanced",
        }
    }

    /// C315: the card's words, one line per row of `rows`, in its order.
    pub fn lines(self) -> [&'static str; 4] {
        match self {
            Experience::Classic => [
                "4:3 picture, as in 1996",
                "Battles at original size",
                "Plain battle minimap",
                "Films with scanlines",
            ],
            Experience::Enhanced => [
                "Wide screen",
                "Battles open zoomed out",
                "Your view on the minimap",
                "Films without scanlines",
            ],
        }
    }

    fn rows(self) -> Rows {
        let on = self == Experience::Enhanced;
        // C299: the scanlines are `_SmackToBuffer@28`'s (`0x403AF0`), so Classic keeps them.
        Rows { wide: on, battle_zoomed_out: on, minimap_view: on, video_scanlines: !on }
    }

    pub fn apply(self, p: &mut Prefs) {
        let r = self.rows();
        p.wide = r.wide;
        p.battle_zoomed_out = r.battle_zoomed_out;
        p.minimap_view = Some(r.minimap_view);
        p.video_scanlines = r.video_scanlines;
    }

    /// C315: read off the rows, never stored; `None` is neither.
    pub fn of(p: &Prefs) -> Option<Experience> {
        Experience::ALL.into_iter().find(|e| e.rows() == Rows::of(p))
    }
}

/// C315: no `prefs.ini` was read. `skip` in `LORDS2_FIRST_START` is `tools/run/agent.sh`'s, for scripted runs.
pub fn first_start(p: &Prefs, env: Option<&std::ffi::OsStr>) -> bool {
    !p.experience_asked && env.is_none_or(|v| v != "skip")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::BattleControls;

    /// Ablation: `!p.experience_asked` or `v != "skip"` in `first_start`.
    #[test]
    fn only_a_new_install_is_asked_and_a_scripted_run_can_skip_it() {
        use std::ffi::OsStr;
        let (new, asked) = (Prefs::default(), Prefs { experience_asked: true, ..Prefs::default() });
        assert!(first_start(&new, None));
        assert!(first_start(&new, Some(OsStr::new("ask"))));
        assert!(!first_start(&new, Some(OsStr::new("skip"))));
        assert!(!first_start(&asked, None));
    }

    /// Ablation: drop any one assignment in `apply` and that preset reads `None`.
    #[test]
    fn a_choice_applied_reads_back_as_that_choice() {
        for e in Experience::ALL {
            let mut p = Prefs::default();
            e.apply(&mut p);
            assert_eq!(Experience::of(&p), Some(e));
        }
    }

    /// v0.3.0's defaults: wide on, the rest the original's. Ablation: compare `wide` only in `Rows` and this reads Enhanced.
    #[test]
    fn the_defaults_and_any_row_changed_by_hand_read_custom() {
        assert_eq!(Experience::of(&Prefs::default()), None);
        let mut p = Prefs::default();
        Experience::Enhanced.apply(&mut p);
        p.video_scanlines = true;
        assert_eq!(Experience::of(&p), None);
    }

    /// Ablation: assign `battle_controls`, `wasd_pan`, `keep_pointer`, `tips_once` or `full_screen` in `apply`.
    #[test]
    fn a_choice_leaves_the_rows_it_does_not_own() {
        let before = Prefs {
            battle_controls: BattleControls::Modern,
            wasd_pan: false,
            keep_pointer: false,
            tips_once: false,
            full_screen: false,
            sharp_text: false,
            ..Prefs::default()
        };
        for e in Experience::ALL {
            let mut p = before;
            e.apply(&mut p);
            let mut back = p;
            back.wide = before.wide;
            back.battle_zoomed_out = before.battle_zoomed_out;
            back.minimap_view = before.minimap_view;
            back.video_scanlines = before.video_scanlines;
            assert_eq!(back, before, "{e:?}");
        }
    }

    /// C307: unset, the minimap row follows the controls, so Modern alone can complete Enhanced's rows.
    #[test]
    fn the_minimap_row_is_read_as_the_player_sees_it() {
        let mut p = Prefs { wide: true, battle_zoomed_out: true, battle_controls: BattleControls::Modern, ..Prefs::default() };
        assert_eq!(p.minimap_view, None);
        assert_eq!(Experience::of(&p), Some(Experience::Enhanced));
        p.battle_controls = BattleControls::Classic;
        assert_eq!(Experience::of(&p), None);
    }
}
