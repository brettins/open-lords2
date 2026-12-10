//! [D] ours, #133, C301: Classic or Enhanced. No original; lords2-hd's defaults are Enhanced's.
use super::{BattleControls, Prefs};
use l2_kingdom::{Quirk, Quirks};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Classic,
    Enhanced,
}

/// A row a preset sets: off in Classic, on in Enhanced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Wide,
    SharpText,
    BattleZoom,
    ModernControls,
    BattleFixes,
}

/// [D] #133: the battle bugs Enhanced fixes, in single player only.
pub const BATTLE_FIXES: &[Quirk] = &[Quirk::DeadArcherKeepsShooting];

impl Part {
    pub const ALL: [Part; 5] = [Part::Wide, Part::SharpText, Part::BattleZoom, Part::ModernControls, Part::BattleFixes];

    pub fn label(self) -> &'static str {
        match self {
            Part::Wide => "Wide screen",
            Part::SharpText => "Sharp text",
            Part::BattleZoom => "Zoomed-out battles",
            Part::ModernControls => "Modern battle controls",
            Part::BattleFixes => "Battle bug fixes",
        }
    }

    pub fn get(self, p: &Prefs) -> bool {
        match self {
            Part::Wide => p.wide,
            Part::SharpText => p.sharp_text,
            Part::BattleZoom => p.battle_zoomed_out,
            Part::ModernControls => p.battle_controls == BattleControls::Modern,
            Part::BattleFixes => p.battle_fixes,
        }
    }

    pub fn set(self, p: &mut Prefs, on: bool) {
        match self {
            Part::Wide => p.wide = on,
            Part::SharpText => p.sharp_text = on,
            Part::BattleZoom => p.battle_zoomed_out = on,
            Part::ModernControls => {
                p.battle_controls = if on { BattleControls::Modern } else { BattleControls::Classic }
            }
            Part::BattleFixes => p.battle_fixes = on,
        }
    }
}

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Classic => "Classic",
            Style::Enhanced => "Enhanced",
        }
    }

    pub fn wants(self) -> bool {
        self == Style::Enhanced
    }

    /// `None` is Custom: the label is read off the rows, so it cannot drift from them.
    pub fn of(p: &Prefs) -> Option<Style> {
        [Style::Classic, Style::Enhanced].into_iter().find(|s| s.changes(p).is_empty())
    }

    pub fn changes(self, p: &Prefs) -> Vec<Part> {
        Part::ALL.into_iter().filter(|part| part.get(p) != self.wants()).collect()
    }

    pub fn apply(self, p: &mut Prefs) {
        for part in Part::ALL {
            part.set(p, self.wants());
        }
        p.style_chosen = true;
    }
}

/// [D] #133: a single-player start's quirks; a network start never comes through here.
pub fn single_player(p: &Prefs, mut q: Quirks) -> Quirks {
    if p.battle_fixes {
        for &bug in BATTLE_FIXES {
            q.set_reproduced(bug, false);
        }
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: `of` as `changes(p).len() < 2` and the default reads Classic.
    #[test]
    fn todays_defaults_read_custom_and_each_preset_reads_itself() {
        let mut p = Prefs::default();
        assert_eq!(Style::of(&p), None);
        assert_eq!(Style::Classic.changes(&p), vec![Part::Wide]);
        Style::Enhanced.apply(&mut p);
        assert_eq!(Style::of(&p), Some(Style::Enhanced));
        assert!(p.style_chosen && p.wide && p.sharp_text && p.battle_fixes);
        assert_eq!(p.battle_controls, BattleControls::Modern);
        Style::Classic.apply(&mut p);
        assert_eq!(Style::of(&p), Some(Style::Classic));
        assert!(p.full_screen && p.wasd_pan, "neither preset sets these");
    }

    /// Ablation: drop the `if p.battle_fixes` and the off case keeps the bug fixed.
    #[test]
    fn a_single_player_start_fixes_the_battle_bugs_only_when_asked() {
        let mut p = Prefs::default();
        assert!(single_player(&p, Quirks::FAITHFUL).reproduces(Quirk::DeadArcherKeepsShooting));
        p.battle_fixes = true;
        let q = single_player(&p, Quirks::FAITHFUL);
        assert!(!q.reproduces(Quirk::DeadArcherKeepsShooting));
        assert!(q.reproduces(Quirk::HarvestIgnoresLabourCap));
    }
}
