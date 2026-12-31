//! `BattleMan_RecomputeStrength` (`0x00481ABB`) and `g_strengthBandTable` (`0x004D9800`). C404

use crate::figure::{Figure, State};
use crate::runner::*;
use crate::{melee, Troop, SIDE_A, SIDE_B};

/// `0x004D9800`, twelve bytes a size class.
const BANDS: [[u16; 3]; 9] = [
    [3, 2, 1],
    [6, 4, 2],
    [12, 8, 3],
    [24, 16, 6],
    [48, 32, 12],
    [96, 64, 24],
    [192, 128, 48],
    [384, 256, 96],
    [768, 512, 192],
];

/// Ablation: `* 3` as `* 4` in the last arm of `strength_band`.
#[test]
fn the_bands_are_the_originals_table_at_every_battle_size() {
    for (class, row) in BANDS.iter().enumerate() {
        let mut f = Figure::new(Troop::Peasants, SIDE_A, MEN_PER_FIGURE_TABLE[class] as u16);
        for men in 1..=f.full_men {
            f.men = men;
            let band = row.iter().filter(|&&t| men < t).count() as u8;
            assert_eq!(f.strength_band(), band, "class {class}, {men} men");
        }
    }
}

/// `Battle_LoadStrengthBands` (`0x0047F42D`). Ablation: `mpf` for the table in `raise_troop`.
#[test]
fn a_small_army_drawn_at_fewer_men_a_figure_starts_weaker() {
    let r = BattleRunner::deploy_muster(
        blank_field(),
        1,
        Muster { troops: &[(Troop::Swordsmen, 60)], mercenaries: None, owner: 1, human: false },
        Muster { troops: &[(Troop::Pikemen, 500)], mercenaries: None, owner: 2, human: false },
    );
    let small = r.fighters.iter().find(|f| f.troop == Troop::Swordsmen).unwrap();
    let f = &r.sim.figures[small.sim];
    assert_eq!((r.battle_size_class(), f.full_men), (1, 8));
    assert_eq!((f.men, f.strength_band()), (4, 1));
}

/// `Melee_Tick` (`0x00494908`, `00490000.c:1798`). Ablation: `attack(0)` in `melee::tick`.
#[test]
fn a_soldier_strikes_for_the_men_he_has_left() {
    for (men, hits) in [(8, 15), (6, 15), (5, 12), (4, 12), (3, 10), (2, 10), (1, 6)] {
        let mut figs = [Figure::new(Troop::Pikemen, SIDE_A, 8), Figure::new(Troop::Swordsmen, SIDE_B, 8)];
        figs[1].men = men;
        for (i, o) in [(0, 1), (1, 0)] {
            figs[i].state = State::Melee;
            figs[i].opponent = Some(o);
        }
        melee::tick(&mut figs, 0);
        assert_eq!(figs[0].hits, hits, "{men} of 8");
    }
}
