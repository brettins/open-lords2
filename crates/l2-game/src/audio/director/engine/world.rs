use super::*;

impl Director {
    /// [V] `Save_Read` (`0x004ADFE6`), the `FUN_004976A1` it ends on and `Game_NewGame`
    /// (`0x00497CED`) list no `Sound_RestartSlot` among their calls (`dossier.js`); slot 3's six
    /// are `00460000.c:4562`, `:5629`-`:5667`, `:5699`. `FUN_0049B973`, the network resync, is a
    /// caller of `Save_Read`. Issues #285, #178.
    pub(super) fn meet_the_world(&mut self, audio: &mut Audio, game: &crate::Game) {
        if self.worlds == game.worlds {
            return;
        }
        self.worlds = game.worlds;
        // `Sound_LoadBank`: `FUN_004976A1` `00490000.c:3143`, `:3146`; `Game_NewGame` `:3389`. [V] #445
        audio.free_slots();
        if game.battle_music_loaded {
            audio.load_battle_music(game.battle_music, game.battle.is_some());
        }
        self.terrain.clear();
        self.tiles.clear();
        self.weapons.clear();
        self.brush_tile = None;
        self.nobles_spoken = None;
        self.zoom_far = None; // `FUN_004976A1` runs `Map_SetZoom` (0x00451FCC), which calls nothing: a load plays no zoom sound [V]
        self.spoken = None;
        self.march_sweeps = None;
        self.battles = game.turn.as_ref().map_or(0, |p| p.battle_reports().len());
    }
}
