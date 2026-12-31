//! `Music_StartBattle` (`0x00477B2F`) around a save, and with music off. C381, #557.

use super::*;
use track::{BattleCycle, BattleKind};

impl Audio {
    /// `Save_Read` (`0x004ADFE6`) reads both toggles back, blocks 195 and 196; `Game_StartTurnClock` (`0x004976A1`) then
    /// stops the one-shot (`00490000.c:3141`) and, with `in_battle` its `g_battlePhase == 2` (`:3129`), starts the
    /// battle's music: the next battle scene is the load's. [V]
    pub fn load_battle_music(&mut self, saved: BattleCycle, in_battle: bool) {
        self.stop_one_shot();
        self.battle = saved;
        self.battle_loaded = in_battle;
    }

    pub fn battle_music(&self) -> BattleCycle {
        self.battle
    }

    /// `Music_StartBattle` steps its toggle whatever `g_optMusic` is; only `Music_Play` (`0x004263AD`) reads it. [V]
    pub(super) fn step_unheard(&mut self, kind: BattleKind, loaded: bool) {
        match loaded {
            true => self.battle.resume(kind),
            false => self.battle.next(kind),
        };
    }
}
