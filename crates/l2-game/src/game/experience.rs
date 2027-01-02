//! C315, `[D]` ours, #133: Classic or Enhanced sets our view settings, battle controls and bug fixes.
//! `g_options` (`0x0053F1E0`) holds none of them `[I]`.

use super::{fixes, BattleControls, Prefs, Quirks};
use l2_net::Quirk;

/// C315, the maintainer's list on #133: what Enhanced changes in how the original plays, on top of C444's plain fixes.
/// Kept: B1, B8, B14, B17, B276, B280 and B309 (B280 is `even_game_speed`).
const ENHANCED: [Quirk; 8] = [
    Quirk::AnyAleFillsATinyVillage,
    Quirk::SplitShortfallGoesUneaten,
    Quirk::EventDeckParityLocksOutEvenCounties,
    Quirk::FoundWeaponFollowsCountyId,
    Quirk::EmpireTaxHappinessWraps,
    Quirk::UpgradeForgivesUnpaidCastle,
    Quirk::MercenaryBandOvershoots,
    Quirk::GivingUpIgnoresTheBattle,
];

/// [D] C429: [`ENHANCED`] for the screen's half. B349.
const SCREEN_ENHANCED: [&str; 1] = ["army_panel_says_when_food_is_short"];

/// C444: whether Enhanced turns this rule change on.
pub fn enhanced_changes(q: Quirk) -> bool {
    ENHANCED.contains(&q)
}

/// C444: [`enhanced_changes`] for a field of `game::Quirks`.
pub fn enhanced_changes_screen(field: &str) -> bool {
    SCREEN_ENHANCED.contains(&field)
}

/// C471: `to`, and the rule changes fixed in `from` that Enhanced does not make.
fn with_extras(mut to: (l2_net::Quirks, Quirks), from: (l2_net::Quirks, Quirks)) -> (l2_net::Quirks, Quirks) {
    for (id, on, enhanced) in super::fixes::rule_changes(&from.0, &from.1) {
        if on && !enhanced {
            super::fixes::fix(&mut to.0, &mut to.1, id);
        }
    }
    to
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Experience {
    Classic,
    Enhanced,
}

/// The rows a choice owns (C315).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    wide: bool,
    save_list: bool,
    castle_opens: bool,
    boxes_hold: bool,
    season_scroll: bool,
    exit_to_menu: bool,
    battle_zoomed_out: bool,
    battle_controls: BattleControls,
    fixes: l2_net::Quirks,
    screen_fixes: Quirks,
}

impl Rows {
    fn write(self, p: &mut Prefs) {
        p.wide = self.wide;
        p.save_list = self.save_list;
        p.castle_opens = self.castle_opens;
        p.boxes_hold = self.boxes_hold;
        p.season_scroll = self.season_scroll;
        p.exit_to_menu = self.exit_to_menu;
        p.battle_zoomed_out = self.battle_zoomed_out;
        p.battle_controls = self.battle_controls;
        p.fixes = self.fixes;
        p.screen_fixes = self.screen_fixes;
    }

    fn of(p: &Prefs) -> Rows {
        Rows {
            wide: p.wide,
            save_list: p.save_list,
            castle_opens: p.castle_opens,
            boxes_hold: p.boxes_hold,
            season_scroll: p.season_scroll,
            exit_to_menu: p.exit_to_menu,
            battle_zoomed_out: p.battle_zoomed_out,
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

    /// C477: the card's words.
    pub fn lines(self) -> [&'static str; 2] {
        match self {
            Experience::Classic => ["The original,", "with all its bugs"],
            Experience::Enhanced => ["The same game with a wide", "screen and modern controls"],
        }
    }

    /// C477: every row of [`Rows`] but the fixes: what it is, in Classic, in Enhanced.
    pub const DIFFERENT: [[&'static str; 3]; 8] = [
        ["Picture shape", "4:3", "Wide"],
        ["Battle controls", "Classic", "Modern"],
        ["Battles open", "Close up", "Zoomed out"],
        ["List of saved games", "Names only", "With maps"],
        ["County letters each season", "One by one", "On one scroll"],
        ["Clicking the small map with a box open", "Closes the box", "Does nothing"],
        ["Clicking your castle", "Starts or stops work", "Opens its panel"],
        ["Leaving a game", "Closes the program", "Opens the main menu"],
    ];

    fn rows(self) -> Rows {
        let on = self == Experience::Enhanced;
        let (mut fixes, mut screen_fixes) = (l2_net::Quirks::PLAIN, Quirks::plain());
        if on {
            ENHANCED.iter().for_each(|q| fixes.set_reproduced(*q, false));
            SCREEN_ENHANCED.iter().for_each(|f| screen_fixes.set_fixed(f, true));
        }
        Rows {
            wide: on,
            save_list: on,
            castle_opens: on,
            boxes_hold: on,
            season_scroll: on,
            exit_to_menu: on,
            battle_zoomed_out: on,
            battle_controls: if on { BattleControls::Modern } else { BattleControls::Classic },
            fixes,
            screen_fixes,
        }
    }

    /// C471: rule changes the player ticked outside Enhanced's list stay in Enhanced; Classic puts them away.
    pub fn apply(self, p: &mut Prefs) {
        let none = Prefs::default().set_aside;
        let own = [p.put_away, p.set_aside, (p.fixes, p.screen_fixes)].into_iter().fold(none, with_extras);
        self.rows().write(p);
        (p.set_aside, p.put_away) = (none, none);
        match self {
            Experience::Classic => p.put_away = own,
            Experience::Enhanced => (p.fixes, p.screen_fixes) = with_extras((p.fixes, p.screen_fixes), own),
        }
        // C469: `of` does not read the sizes; changing one keeps the Experience.
        (p.small_menus, p.small_panel) = match self {
            Experience::Classic => (Some(false), false),
            Experience::Enhanced => (None, false),
        }
    }

    /// C315: read off the rows; `None` is neither. C471: Enhanced with the player's own rule changes is still Enhanced.
    pub fn of(p: &Prefs) -> Option<Experience> {
        let have = Rows::of(p);
        let mut enhanced = Experience::Enhanced.rows();
        (enhanced.fixes, enhanced.screen_fixes) =
            with_extras((enhanced.fixes, enhanced.screen_fixes), (p.fixes, p.screen_fixes));
        if have == enhanced {
            return Some(Experience::Enhanced);
        }
        (have == Experience::Classic.rows()).then_some(Experience::Classic)
    }

    pub fn from_name(name: &str) -> Option<Experience> {
        Experience::ALL.into_iter().find(|e| e.name() == name.trim())
    }
}

/// C315, #404: what `Experience=` in `prefs.ini` said; an absent key is a `prefs.ini` written before the key existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    Absent,
    Card(Experience),
    Custom,
}

impl Written {
    pub fn parse(value: &str) -> Written {
        Experience::from_name(value).map_or(Written::Custom, Written::Card)
    }
}

/// C315, #404: Enhanced's `Fixes=` list at 1ed03d1bf (2026-12-22, Classic or Enhanced added), at a62b6317d (2026-12-23, B300 added) and at c4dd206ab (B94 added), the last one `main` wrote before `Experience=` existed.
const PAST_ENHANCED: [&str; 3] = [
    "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B293,B298,B299",
    "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B293,B298,B299,B300",
    "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B94,B293,B298,B299,B300",
];

/// C315, #437: whether the fix list is Enhanced's, whatever the other rows read.
pub fn fixes_are_enhanced(p: &Prefs) -> bool {
    let e = Experience::Enhanced.rows();
    (p.fixes, p.screen_fixes) == (e.fixes, e.screen_fixes)
}

/// C315, #404, #437: a fix list that was Enhanced's when saved is brought up to this build's; no other row is written.
/// `list` is what `FixesFrom=` said, `None` in a file from before that key.
pub fn carry_forward(p: &mut Prefs, saved: Written, list: Option<bool>) {
    carry_to(p, saved, list, Experience::Enhanced.rows());
}

fn carry_to(p: &mut Prefs, saved: Written, list: Option<bool>, enhanced: Rows) {
    let have = fixes::ids(p);
    let past = PAST_ENHANCED.contains(&have.as_str());
    let was_enhanced = list.unwrap_or_else(|| match saved {
        Written::Card(card) => card == Experience::Enhanced,
        // [D] #437: with every other row Enhanced's, the list is taken as changed by hand; a view row changed and changed back reads the same.
        Written::Custom => past && Rows { fixes: enhanced.fixes, screen_fixes: enhanced.screen_fixes, ..Rows::of(p) } != enhanced,
        Written::Absent => past,
    });
    let full = Prefs { fixes: enhanced.fixes, screen_fixes: enhanced.screen_fixes, ..*p };
    let mut within = full;
    fixes::read(&mut within, &have);
    let held_back = within == full;
    if was_enhanced && held_back {
        *p = full;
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

    /// C477: a row added to `Rows` needs a line in `DIFFERENT`. Ablation: any line of it.
    #[test]
    fn more_info_has_a_line_for_every_row_but_the_fixes() {
        let Rows {
            wide: _, save_list: _, castle_opens: _, boxes_hold: _, season_scroll: _, exit_to_menu: _,
            battle_zoomed_out: _, battle_controls: _, fixes: _, screen_fixes: _,
        } = Experience::Enhanced.rows();
        assert_eq!(Experience::DIFFERENT.len(), 8);
        let named = Experience::ALL.map(|e| e.rows().battle_controls.name());
        assert!(Experience::DIFFERENT.contains(&["Battle controls", named[0], named[1]]));
        assert!(Experience::DIFFERENT.iter().all(|[_, classic, enhanced]| classic != enhanced));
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
        p.battle_zoomed_out = false;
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
            back.save_list = before.save_list;
            back.castle_opens = before.castle_opens;
            back.boxes_hold = before.boxes_hold;
            back.season_scroll = before.season_scroll;
            back.exit_to_menu = before.exit_to_menu;
            back.battle_zoomed_out = before.battle_zoomed_out;
            back.battle_controls = before.battle_controls;
            back.fixes = before.fixes;
            (back.small_menus, back.small_panel) = (before.small_menus, before.small_panel);
            back.screen_fixes = before.screen_fixes;
            assert_eq!(back, before, "{e:?}");
        }
    }

    /// The maintainer's list on #133, and C444. Ablation: drop an entry of `ENHANCED` or `SCREEN_ENHANCED`, or add B1 to it; add B267 to `Quirk::changes_play`.
    #[test]
    fn both_fix_the_plain_bugs_and_enhanced_nine_rules_more() {
        let mut p = Prefs::default();
        Experience::Enhanced.apply(&mut p);
        assert_eq!(p.battle_controls, BattleControls::Modern);
        assert_eq!(
            crate::game::fixes::ids(&p),
            "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B277,B278,B295,B322,B325,B340,B341,B342,B358,B102,B97,B339,B347,B84,B104,B99,B108,B76,B381,B13,B62,B63,B64,B79,B81,B89,B94,B101,B105,B107,B293,B298,B299,B300,B302,B324,B329,B343,B344,B348,B349,B354,B357,B359,B360,B387"
        );
        Experience::Classic.apply(&mut p);
        assert_eq!(p.battle_controls, BattleControls::Classic);
        assert_eq!(
            crate::game::fixes::ids(&p),
            "B15,B16,B51,B52,B53,B267,B274,B294,B275,B277,B278,B295,B322,B325,B340,B341,B342,B358,B102,B97,B339,B347,B84,B104,B99,B108,B76,B13,B62,B63,B64,B79,B81,B89,B94,B101,B105,B107,B293,B298,B299,B300,B302,B324,B329,B343,B344,B348,B354,B357,B359,B360,B387"
        );
    }

    /// Ablation: compare `fixes` or `battle_controls` out of `Rows`.
    #[test]
    fn a_fix_or_the_controls_changed_by_hand_reads_custom() {
        let mut p = Prefs::default();
        for q in [Quirk::AnyAleFillsATinyVillage, Quirk::DeadArcherKeepsShooting] {
            Experience::Enhanced.apply(&mut p);
            p.fixes.set_reproduced(q, true);
            assert_eq!(Experience::of(&p), None, "{q:?}");
        }
        Experience::Classic.apply(&mut p);
        p.fixes.set_reproduced(Quirk::HarvestIgnoresLabourCap, false);
        assert_eq!(Experience::of(&p), None, "Classic changes no rule");
        Experience::Enhanced.apply(&mut p);
        p.battle_controls = BattleControls::Classic;
        assert_eq!(Experience::of(&p), None);
    }

    /// C471. Ablation, run: `with_extras` out of `of`; out of `apply`'s Enhanced arm; `p.put_away = own` in its Classic arm.
    #[test]
    fn the_players_own_rule_changes_stay_in_enhanced_and_come_back_to_it_after_classic() {
        let mut p = Prefs::default();
        p.fixes.set_reproduced(Quirk::HarvestIgnoresLabourCap, false);
        p.screen_fixes.set_fixed("even_game_speed", true);
        let own = |p: &Prefs| (p.fixes.is_fixed(Quirk::HarvestIgnoresLabourCap), p.screen_fixes.even_game_speed);
        for _ in 0..2 {
            Experience::Enhanced.apply(&mut p);
            assert_eq!(Experience::of(&p), Some(Experience::Enhanced));
            assert_eq!(own(&p), (true, true));
            Experience::Classic.apply(&mut p);
            assert_eq!(Experience::of(&p), Some(Experience::Classic));
            assert_eq!(own(&p), (false, false));
        }
    }

    const BEFORE_B94: &str = "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B293,B298,B299,B300";
    const BEFORE_B300: &str = "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B293,B298,B299";

    const BEFORE_THIS: &str = "B2,B3,B4,B10,B15,B16,B42,B51,B52,B53,B267,B109,B274,B279,B294,B275,B64,B94,B293,B298,B299,B300";

    fn enhanced_with_list(list: &str) -> Prefs {
        let mut p = Prefs::default();
        Experience::Enhanced.apply(&mut p);
        (p.fixes, p.screen_fixes) = (l2_net::Quirks::FAITHFUL, Quirks::default());
        fixes::read(&mut p, list);
        p
    }

    /// #404. Ablation: make the `Written::Card` arm of `carry_to` `false`.
    #[test]
    fn enhanced_chosen_before_a_fix_joined_it_still_reads_enhanced() {
        for list in [BEFORE_B94, BEFORE_B300] {
            let mut p = enhanced_with_list(list);
            assert_eq!(Experience::of(&p), None);
            carry_forward(&mut p, Written::Card(Experience::Enhanced), None);
            assert_eq!(Experience::of(&p), Some(Experience::Enhanced), "{list}");
        }
    }

    /// #404. Ablation: drop `&& held_back` in `carry_to`.
    #[test]
    fn a_card_file_holding_a_fix_enhanced_does_not_list_is_left_alone() {
        let mut p = enhanced_with_list(BEFORE_B94);
        p.fixes.set_reproduced(Quirk::HarvestIgnoresLabourCap, false);
        let before = p;
        carry_forward(&mut p, Written::Card(Experience::Enhanced), None);
        assert_eq!(p, before);
    }

    /// #404: a file written after B94 joined and before the key existed, when one more fix joins Enhanced. Ablation: drop the last `PAST_ENHANCED` entry.
    #[test]
    fn a_keyless_file_from_after_b94_gets_the_next_fix() {
        let next = one_more_fix();
        let mut p = enhanced_with_list(BEFORE_THIS);
        carry_to(&mut p, Written::Absent, None, next);
        assert!(p.fixes.is_fixed(Quirk::HarvestIgnoresLabourCap));
        assert_eq!(Rows::of(&p), next);
    }

    /// #404, files written before the key. Ablation: make the `Written::Absent` arm of `carry_to` `false`, or `true`.
    #[test]
    fn a_file_with_no_card_gets_the_fix_only_when_its_list_is_an_earlier_enhanced_list() {
        for list in [BEFORE_B94, BEFORE_B300] {
            let mut old = enhanced_with_list(list);
            carry_forward(&mut old, Written::Absent, None);
            assert_eq!(Experience::of(&old), Some(Experience::Enhanced), "{list}");
        }
        let mut by_hand = enhanced_with_list(BEFORE_B94);
        by_hand.fixes.set_reproduced(Quirk::DeadHumanCanStillWin, true);
        carry_forward(&mut by_hand, Written::Absent, None);
        assert_eq!(Experience::of(&by_hand), None);
    }

    /// #404. Ablation: `past` alone in the `Written::Custom` arm of `carry_to`.
    #[test]
    fn a_fix_switched_off_by_hand_stays_off() {
        let mut p = enhanced_with_list(BEFORE_B94);
        carry_forward(&mut p, Written::Custom, None);
        assert_eq!(Experience::of(&p), None);
    }

    fn one_more_fix() -> Rows {
        let mut next = Experience::Enhanced.rows();
        next.fixes.set_reproduced(Quirk::HarvestIgnoresLabourCap, false);
        next
    }

    /// #437. Ablation: `enhanced.write(p)` in place of `*p = full` in `carry_to`, or return early unless the other rows are Enhanced's.
    #[test]
    fn a_changed_view_row_does_not_stop_the_next_fix_and_is_kept() {
        for (saved, list) in [(Written::Custom, Some(true)), (Written::Custom, None), (Written::Absent, None)] {
            let mut p = enhanced_with_list(BEFORE_THIS);
            p.battle_zoomed_out = false;
            p.battle_controls = BattleControls::Classic;
            carry_to(&mut p, saved, list, one_more_fix());
            let want = Rows { battle_zoomed_out: false, battle_controls: BattleControls::Classic, ..one_more_fix() };
            assert_eq!(Rows::of(&p), want, "{saved:?} {list:?}");
        }
    }

    /// #437. Ablation: make the `Written::Custom` arm of `carry_to` `false`.
    #[test]
    fn a_custom_file_from_before_the_key_gets_the_fixes_it_missed() {
        for list in [BEFORE_B94, BEFORE_B300] {
            let mut p = enhanced_with_list(list);
            p.battle_zoomed_out = false;
            carry_forward(&mut p, Written::Custom, None);
            assert!(fixes_are_enhanced(&p), "{list}");
            assert!(!p.battle_zoomed_out);
        }
    }

    /// #437. Ablation: drop `past &&` in the `Written::Custom` arm of `carry_to`.
    #[test]
    fn a_custom_file_from_before_the_key_with_an_edited_list_is_left_alone() {
        let mut p = enhanced_with_list(BEFORE_THIS);
        p.battle_zoomed_out = false;
        p.fixes.set_reproduced(Quirk::DeadHumanCanStillWin, true);
        let before = p;
        carry_forward(&mut p, Written::Custom, None);
        assert_eq!(p, before);
    }

    /// #437. Ablation: ignore `list` in `carry_to`.
    #[test]
    fn a_list_saved_as_the_players_own_is_left_alone() {
        let mut classic = Prefs::default();
        Experience::Classic.apply(&mut classic);
        for (before, saved) in [
            (enhanced_with_list(BEFORE_THIS), Written::Custom),
            (enhanced_with_list(BEFORE_B94), Written::Absent),
            (classic, Written::Card(Experience::Classic)),
        ] {
            let mut p = before;
            carry_to(&mut p, saved, Some(false), one_more_fix());
            assert_eq!(p, before, "{saved:?}");
        }
    }
}
