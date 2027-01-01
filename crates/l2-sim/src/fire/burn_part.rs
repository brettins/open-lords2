use crate::figure::{Figure, State};

/// **A man stands in fire** — `BattleMan_BurnTick` (`0x0049459A`), one frame.
///
/// …against a threshold of **100** hits a man, or **160** for an engine, and
/// **one** man a frame at most: `hits -= threshold; men -= 1`. The remainder is
/// carried. `engine` is the figure's `+0x194`, which `BattleUnit_Create` sets
/// for troop types 7, 8 and 9 — **not 10**: a pot of oil burns as a man does,
/// at a man's threshold, whatever its own table says.
pub fn burn(f: &mut Figure, size_class: u8, engine: bool) -> bool {
    if f.state == State::Dead {
        return false;
    }
    const MAN: [u16; 4] = [3, 6, 9, 12];
    const ENGINE: [u16; 4] = [1, 3, 5, 7];
    let rung = match size_class {
        0 | 1 => 0,
        2 => 1,
        3 => 2,
        _ => 3,
    };
    let (threshold, add, human) =
        if engine { (160u16, ENGINE[rung], 2u16) } else { (100u16, MAN[rung], 1u16) };
    f.hits = f.hits.saturating_add(add);
    if f.owner_is_human {
        f.hits = f.hits.saturating_add(human);
    }
    if f.hits >= threshold {
        f.hits -= threshold;
        f.men = f.men.saturating_sub(1);
    }
    if f.men < 1 {
        f.state = State::Dead;
        f.opponent = None;
        return true;
    }
    false
}

/// The surfaces `Battle_UpdateAllMen` (`0x004822ED`, `00480000.c:884-889`) burns a figure on: 10 and 0x11. `[V]`
pub fn burns_men(surface: u8) -> bool {
    matches!(surface, super::SURFACE_BURNING | super::SURFACE_WOOD_BURNING)
}

/// Whether a troop's figure carries `+0x194`, `isSiegeEngine` —
/// `BattleUnit_Create`: `6 < troopType && troopType < 10`. Oil is not one.
pub fn is_engine(troop: crate::Troop) -> bool {
    (7..=9).contains(&troop.index())
}

