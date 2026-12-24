//! C315, `[D]` ours, #133: Classic or Enhanced sets our view settings, battle controls and bug fixes.
//! `g_options` (`0x0053F1E0`) holds none of them `[I]`.

use super::{BattleControls, Prefs, Quirks};
use l2_net::Quirk;

/// C315, the maintainer's list on #133: what Enhanced fixes. Kept: B1, B17 and B280 (B280 is `even_game_speed`).
const FIXED: [Quirk; 16] = [
    Quirk::AnyAleFillsATinyVillage,
    Quirk::SplitShortfallGoesUneaten,
    Quirk::LostFieldCutsCropAgain,
    Quirk::UnsownFieldLooksSown,
    Quirk::EventDeckParityLocksOutEvenCounties,
    Quirk::FoundWeaponFollowsCountyId,
    Quirk::EmpireTaxHappinessWraps,
    Quirk::InflowListHasNoBreak,
    Quirk::ExtinctCountyRecordsNegativeDeaths,
    Quirk::FullHealthBandsGood,
    Quirk::UpgradeForgivesUnpaidCastle,
    Quirk::MercenaryBandOvershoots,
    Quirk::DeadArcherKeepsShooting,
    Quirk::EmptyGameIsWonBySlotZero,
    Quirk::DeadHumanCanStillWin,
    Quirk::MutualDestructionIsAWin,
];
const SCREEN_FIXED: [&str; 6] = [
    "grey_county_name",
    "music_hears_new_county",
    "units_in_depth_order",
    "film_waits_for_speech",
    "escape_closes_what_is_open",
    "thumbs_down_closes_split_prompt",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Experience {
    Classic,
    Enhanced,
}

/// The rows a choice owns (C315).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    wide: bool,
    battle_zoomed_out: bool,
    minimap_view: bool,
    video_scanlines: bool,
    battle_controls: BattleControls,
    fixes: l2_net::Quirks,
    screen_fixes: Quirks,
}

impl Rows {
    fn of(p: &Prefs) -> Rows {
        Rows {
            wide: p.wide,
            battle_zoomed_out: p.battle_zoomed_out,
            minimap_view: p.minimap_view_on(),
            video_scanlines: p.video_scanlines,
            battle_controls: p.battle_controls,
            fixes: p.fixes,
            screen_fixes: p.screen_fixes,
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

    /// C315: the card's words, in the order of `Rows`.
    pub fn lines(self) -> [String; 6] {
        let own: [&str; 6] = match self {
            Experience::Classic => [
                "4:3 picture, as in 1996",
                "Battles at original size",
                "Battle minimap, no box",
                "Films with scanlines",
                "Classic battle controls",
                "Original bugs kept",
            ],
            Experience::Enhanced => [
                "Wide screen",
                "Battles open zoomed out",
                "Battle minimap view box",
                "Films without scanlines",
                "Modern battle controls",
                "",
            ],
        };
        let mut lines = own.map(String::from);
        if self == Experience::Enhanced {
            lines[5] = format!("{} original bugs fixed", FIXED.len() + SCREEN_FIXED.len());
        }
        lines
    }

    fn rows(self) -> Rows {
        let on = self == Experience::Enhanced;
        let (mut fixes, mut screen_fixes) = (l2_net::Quirks::FAITHFUL, Quirks::default());
        if on {
            FIXED.iter().for_each(|q| fixes.set_reproduced(*q, false));
            SCREEN_FIXED.iter().for_each(|f| screen_fixes.set_fixed(f, true));
        }
        Rows {
            wide: on,
            battle_zoomed_out: on,
            minimap_view: on,
            // C299: the scanlines are `_SmackToBuffer@28`'s (`0x403AF0`), so Classic keeps them.
            video_scanlines: !on,
            battle_controls: if on { BattleControls::Modern } else { BattleControls::Classic },
            fixes,
            screen_fixes,
        }
    }

    pub fn apply(self, p: &mut Prefs) {
        let r = self.rows();
        p.wide = r.wide;
        p.battle_zoomed_out = r.battle_zoomed_out;
        p.minimap_view = Some(r.minimap_view);
        p.video_scanlines = r.video_scanlines;
        p.battle_controls = r.battle_controls;
        p.fixes = r.fixes;
        p.screen_fixes = r.screen_fixes;
    }

    /// C315: read off the rows, never stored; `None` is neither.
    pub fn of(p: &Prefs) -> Option<Experience> {
        Experience::ALL.into_iter().find(|e| e.rows() == Rows::of(p))
    }
}

impl super::Game {
    /// C315: a new game, a load and a network world build a fresh `Game`; the screen fixes follow `prefs`.
    pub fn keep_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
        self.presentation_quirks = prefs.screen_fixes;
    }
}

/// C315: `experience_asked` is off and `LORDS2_FIRST_START` is not `skip`, which `tools/run/agent.sh` sets for scripted runs.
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

    /// Ablation: assign `wasd_pan`, `keep_pointer`, `tips_once` or `full_screen` in `apply`.
    #[test]
    fn a_choice_leaves_the_rows_it_does_not_own() {
        let before = Prefs { wasd_pan: false, keep_pointer: false, tips_once: false, full_screen: false, ..Prefs::default() };
        for e in Experience::ALL {
            let mut p = before;
            e.apply(&mut p);
            let mut back = p;
            back.wide = before.wide;
            back.battle_zoomed_out = before.battle_zoomed_out;
            back.minimap_view = before.minimap_view;
            back.video_scanlines = before.video_scanlines;
            back.battle_controls = before.battle_controls;
            back.fixes = before.fixes;
            back.screen_fixes = before.screen_fixes;
            assert_eq!(back, before, "{e:?}");
        }
    }

    /// The maintainer's list on #133. Ablation: drop an entry of `FIXED` or `SCREEN_FIXED`, or add B1, B17 or B280.
    #[test]
    fn enhanced_fixes_the_listed_bugs_and_keeps_three() {
        let mut p = Prefs::default();
        Experience::Enhanced.apply(&mut p);
        assert_eq!(p.battle_controls, BattleControls::Modern);
        assert_eq!(
            crate::game::fixes::ids(&p),
            "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B94,B293,B298,B299,B300"
        );
        Experience::Classic.apply(&mut p);
        assert_eq!(p.battle_controls, BattleControls::Classic);
        assert_eq!(crate::game::fixes::ids(&p), "");
    }

    /// Ablation: compare `fixes` or `battle_controls` out of `Rows`.
    #[test]
    fn a_fix_or_the_controls_changed_by_hand_reads_custom() {
        let mut p = Prefs::default();
        Experience::Enhanced.apply(&mut p);
        p.fixes.set_reproduced(l2_net::Quirk::HarvestIgnoresLabourCap, false);
        assert_eq!(Experience::of(&p), None);
        Experience::Enhanced.apply(&mut p);
        p.battle_controls = BattleControls::Classic;
        assert_eq!(Experience::of(&p), None);
    }
}
