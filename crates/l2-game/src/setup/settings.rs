use super::*;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::unit::TROOP_TYPES;
use crate::game::Game;

impl Settings {
    pub fn kingdom_options(&self) -> l2_kingdom::kingdom::Options {
        l2_kingdom::kingdom::Options {
            difficulty: self.difficulty,
            advanced_farming: self.advanced_farming,
            armies_eat: self.armies_eat,
            fight_humans_only_byte: self.fight_humans_only_byte,
            exploration: self.exploration,
            time_limit: self.time_limit,
            siege_pack_events: self.siege_pack_events,
            quirks: self.quirks,
        }
    }

    /// B387 fixed, `[D]` ours, C456: the four rows of the Advanced page (`docs/screens-county.md`), which
    /// `Campaign_LoadEntry` (`0x00499E5D`, `00490000.c:4661-4685`) resets on every row it loads. `[V]`
    pub fn keep_rules(&mut self, played: &l2_kingdom::kingdom::Options) {
        self.advanced_farming = played.advanced_farming;
        self.armies_eat = played.armies_eat;
        self.exploration = played.exploration;
        self.fight_humans_only_byte = played.fight_humans_only_byte;
        self.siege_pack_events = played.siege_pack_events; // C455
    }

    /// **`FUN_0049BD99` over a world that is already built.**
    ///
    /// | `FUN_0049BD99` does | here |
    /// |---|---|
    /// | every county's grain, herd, population and happiness from the county-status row | yes |
    /// | `+100` grain to every unowned county | yes |
    /// | `realm.gold` from the crowns row, `iron`/`wood`/`stone` = 50 | yes |
    /// | `realm.weapons` from the armoury row, `+ difficulty * 20` mail for an AI | yes |
    /// | the start county's `castleType` from the castle row | yes |
    /// | realms past the lord count get `strength = 0` and no county — but keep `countyCount`/`peakCounties` 1 | yes |
    /// | `Army_Create` for the starting garrison | yes — see the arm below |
    /// | seating the realms from the map's player-start table | **no** — the save already seats them |
    pub fn apply_to(&self, game: &mut Game) {
        game.kingdom.options = self.kingdom_options();

        // **`County_Reset` (`0x00451150`)'s tail, and it has to be first.**
        //
        // `Game_NewGame` runs the whole of `County_Reset` before `FUN_0049BD99`,
        // so its `Labour_Allocate` deals at *its own* opening numbers — 150
        // people, 40 head — which the county-status loop below then overwrites
        // without reallocating. `Scenario::from_map` reproduced the numbers and
        // not the six calls that close the loop; this is them.
        for id in game.kingdom.county_ids() {
            game.kingdom.reset_county_for_new_game(id);
        }

        // Which realms are in the game at all. `Realms_AssignLords`
        // (`0x0049C6C1`) hands a lord to at most `ai_lords` non-human realms
        // and writes `strength = 0` into the rest; `FUN_0049BD99` then skips
        // every realm without one, so it gets no county, no gold and no
        // armoury. Ascending by realm id, which is the order the original walks
        // them in — so two peers drop the same realms.
        let mut given = 0;
        let mut dropped = [false; MAX_REALMS];
        for id in 1..MAX_REALMS {
            let realm = &mut game.kingdom.realms[id];
            if !realm.in_play && realm.lord == 0 && !realm.is_human {
                continue;
            }
            if realm.is_human {
                continue;
            }
            if given < self.ai_lords {
                given += 1;
            } else {
                dropped[id] = true;
            }
        }

        for id in 1..MAX_REALMS {
            if dropped[id] {
                let realm = &mut game.kingdom.realms[id];
                // `strength = 0` (`+0x04`) and `lord = 0` (`+0x07`) are
                // `Realms_AssignLords`' (`0x0049CAAA`) own writes for an
                // unbudgeted realm (`00490000.c:5807`, `:5842`).
                // `+0x29`/`+0x2A` are **not**: its tail loop writes 1 into
                // both for every realm 1 … 5 (`00490000.c:5800-5801`), and
                // `Game_SetupRealmsAndCounties` skips the realm entirely
                // (`:5561-5566`), so zeroing them here was ours alone.
                realm.strength = 0;
                realm.in_play = false;
                realm.lord = 0;
                realm.county_count = 1;
                realm.peak_counties = 1;
                // Gold: `carry_chosen_gold`, FUN_0049C995 0x0049C995.
                continue;
            }
            let realm = &mut game.kingdom.realms[id];
            if !realm.in_play && !realm.is_human {
                continue;
            }
            realm.gold = self.gold;
            realm.iron = STARTING_MATERIALS;
            realm.wood = STARTING_MATERIALS;
            realm.stone = STARTING_MATERIALS;
            realm.weapons = self.armoury;
            if !realm.is_human {
                realm.weapons[AI_EXTRA_WEAPON_SLOT] +=
                    self.difficulty as i32 * AI_EXTRA_MAIL_PER_DIFFICULTY;
            }
            realm.wages = 0;
        }

        for id in game.kingdom.county_ids() {
            let owner = game.kingdom.counties[id].owner as usize;
            if owner < MAX_REALMS && dropped[owner] {
                game.kingdom.counties[id].owner = 0;
            }
        }

        for id in game.kingdom.county_ids() {
            let owned = game.kingdom.counties[id].owner != 0;
            let county = &mut game.kingdom.counties[id];
            county.grain = self.county.grain;
            county.herd = self.county.herd;
            county.population = self.county.population;
            county.pop_last = self.county.population;
            county.health_meter = self.county.health_meter;
            county.health_band = l2_kingdom::tables::NEW_GAME_HEALTH_BAND;
            county.happiness = self.county.happiness;
            county.happiness_last = self.county.happiness;
            if owned {
                county.castle_type = self.castle_type;
            }
            // ```c
            // g_counties[county].castleType = g_startCastle;
            // if (g_counties[county].castleType != 0) {
            //   Castle_StampTile(county, g_counties[county].castleType - 1);
            // }
            // ```
            // `FUN_0049BD99`, and the `if` was missing here. A starting castle
            // sat in the record with nothing on the map, so
            // `Ai_FindCastleBuildingTile` (`0x004A65A3`) found no castle tile in
            // the AI's own county and `Unit_ReachCastleBuilding` (`0x004686A0`)
            // had nothing to fire on: every garrison the AI raised for it walked
            // at the county town and stopped there for the rest of the game.
            let castle_type = county.castle_type;
            if owned && castle_type != 0 {
                l2_kingdom::map::stamp_castle_terrain(
                    &mut game.kingdom.campaign.map,
                    id as u8,
                    castle_type,
                );
            }
            // `FUN_0049BD99`'s first loop closes on
            // `County_RecountFields(county); Herd_UpdateCrowding(county);`
            // (`0x00469B8D`, `0x0044D913`) — the row above has just replaced the
            // herd, so the crowding level it is tended at is stale. Without this
            // a county keeps `County_Reset`'s opening 10 into the opening
            // `Herd_SeasonTick` and breeds at the *low*-crowding rate: the
            // person's England county came out at 109 head against the save's
            // 101, and only the AI's counties were right because
            // `Ai_ManageFarmsAll` calls `Herd_UpdateCrowding` for its own.
            //
            // The recount is the binary's line and finds nothing to move on this
            // path — the world came from a save with its fields already counted;
            // ablating it alone leaves the suite green.
            let map = &mut game.kingdom.campaign.map;
            l2_kingdom::field::recount(&mut game.kingdom.counties[id], map);
            l2_kingdom::field::herd_update_crowding(
                &game.kingdom.tables,
                &mut game.kingdom.counties[id],
                map,
            );
        }

        // **The starting garrison** — `FUN_0049BD99`'s `g_startArmySize` arm
        // (`0x0049BF9E`)
        //
        // `FUN_0049BD99` runs the two lines after `Army_Create` unconditionally,
        // so a failed spawn adds a stale `g_lastUnitIndex`' wages; ours runs them
        // only on success. [I]
        for id in 1..MAX_REALMS {
            let in_game = !dropped[id] && (game.kingdom.realms[id].in_play || game.kingdom.realms[id].is_human);
            let county = game.kingdom.county_ids().find(|&c| game.kingdom.counties[c].owner as usize == id);
            if let (true, Some(county)) = (in_game && self.garrison.iter().any(|&n| n != 0), county) {
                let mut basket = l2_kingdom::LevyBasket::default();
                for t in 0..TROOP_TYPES {
                    basket.slots[t].chosen = self.garrison[t];
                    basket.slots[l2_kingdom::levy::BASKET_TOTAL].chosen += self.garrison[t];
                }
                let k = &mut game.kingdom;
                k.counties[county].population += basket.total();
                let muster = l2_kingdom::levy::Muster {
                    realm: id as u8,
                    county: county as u8,
                    happiness_cost: 0,
                    year: k.year,
                };
                // `Levy_ConsumeWeapons` debits an armoury that is still zero at
                // this line — `FUN_0049BD99` writes the `g_startArmoury` row
                // *after* the garrison (`0x0049C15B`) — so the garrison's
                // weapons are free. Ours has already written the row, so it is
                // put back. [V]
                let armoury = k.realms[id].weapons;
                let restore = k.restore();
                let raised = k.with_industries_off(county, |k| {
                    l2_kingdom::levy::create_army(
                        &k.tables,
                        &k.campaign.map,
                        &mut k.counties,
                        &mut k.realms,
                        &mut k.campaign.units,
                        &mut k.campaign.names,
                        &basket,
                        muster,
                        None,
                        &mut k.campaign.explored,
                        k.options.difficulty,
                        restore,
                    )
                });
                k.realms[id].weapons = armoury;
                if let Ok(unit) = raised {
                    k.counties[county].levy_surcharge = 0;
                    k.realms[id].gold += k.campaign.units.get(unit).map_or(0, |u| u.wages);
                }
            }
            // `00490000.c:5708-5713`: the two `Labour_Allocate / Ration_Apply / County_RefreshEstimates` rounds, before
            // the next realm's `Army_Create` recounts every county. The only allocation a person's county gets
            // before the opening season. [V]
            for c in game.kingdom.county_ids() {
                if game.kingdom.counties[c].owner as usize == id {
                    game.kingdom.settle_start_county(c);
                }
            }
        }

        // `00490000.c:5590-5597`: the unowned counties' hundred sacks come after every garrison. [V]
        for id in game.kingdom.county_ids() {
            let county = &mut game.kingdom.counties[id];
            if county.owner == 0 {
                county.grain += UNOWNED_COUNTY_GRAIN_BONUS;
            }
        }

        // `Diplo_Init` (`0x004A1C53`), and **it has to be here
        // the world builder**: the opening standing it writes is 5 for an
        // in-play AI realm and 0 for a person or a dropped one, so it has to
        // run *after* the loop above has decided which realms exist. Run it
        // before and every dropped realm would open with an opinion.
        game.kingdom.init_diplomacy();

        for (id, realm) in game.kingdom.realms.iter().enumerate() {
            game.gold_last[id] = realm.gold;
        }
        game.selected = game
            .kingdom
            .county_ids()
            .find(|&id| game.kingdom.counties[id].owner == game.player)
            .unwrap_or(0) as u8;
    }

    /// **What this build cannot honour**, as `L2.eng` group 102 labels.
    ///
    /// `docs/decisions.md` C21: an option wired to nothing must say so where
    /// somebody can see it
    /// grid. **It is empty**: all twelve are honoured.
    ///
    /// The two that used to be here: *Exploration* (`l2_kingdom::explore`,
    /// C172) and *Army Size* (`FUN_0049BD99`'s `Army_Create` arm, in
    /// [`Settings::apply_to`]).
    pub fn unhonoured(&self) -> Vec<usize> {
        Vec::new()
    }
}


/// FUN_0049C995 0x0049C995 (00490000.c:5760-5763) writes `g_startingGoldChosen` into realms
/// 1..5 at lobby entry, before Setup_CommitOptions 0x00499DC3 sets this game's value; only
/// seated realms are overwritten (Game_SetupRealmsAndCounties :5691). So an unseated realm
/// holds the previous game's chosen gold, 0 in a fresh run. [V]
pub fn carry_chosen_gold(game: &mut Game, before: i32, chosen: i32) {
    for id in 1..MAX_REALMS {
        let r = &mut game.kingdom.realms[id];
        if !r.in_play && !r.is_human {
            r.gold = before;
        }
    }
    game.chosen_gold = chosen;
}

/// `DAT_00544050`/`DAT_00544070`/`g_rallyWaypoints`/`DAT_00522D60` are `.bss`, zeroed once per
/// process [V]: `Game_NewGame` 0x00497CED does not clear them, so a new game reads the last
/// battle's, campaign or skirmish.
/// So are `g_battleRallyGroup` (00470000.c:3104-3118) and `g_battleCounty`; `g_battleApproachLane`
/// is not: Game_NewGame 00490000.c:3362 sets it to 0 (and FUN_00497500 :3029).
pub fn carry_battle_markers(game: &mut Game, before: BattleProcess) {
    let c = &mut game.kingdom.campaign;
    (c.battle_markers, c.battle_selectors, c.battle_county) = before;
    c.battle_selectors.0 = 0;
}

/// What is the process's and not the game's, from `from` to the world taking its place.
pub fn carry_process(from: &Game, to: &mut Game) {
    // `Game_NewGame` does not call `FUN_00476A5D`: a tip seen in the last game stays seen. `crate::tip`.
    to.tips = from.tips;
    // Only start-up zeroes g_battleTrackField/Siege (`FUN_00497500`), and this game's autosave holds them. [V] C381
    to.battle_music = from.battle_music;
    to.worlds = from.next_world();
    carry_battle_markers(to, battle_process(from));
    // g_options is a global `Game_NewGame` does not touch: `g_optTipScreens` has two writers in the image
    // (`Options_SetDefaults` 004a0000.c:6090, `Opt_ToggleTipScreens` `0x00434787` 00430000.c:1716). `crate::prefs`.
    to.keep_prefs(from.prefs);
}

/// The battle globals no new game clears: markers, (lane, rally), `g_battleCounty`.
pub type BattleProcess = (l2_kingdom::kingdom::BattleMarkers, (u8, u8), u8);

pub fn battle_process(game: &Game) -> BattleProcess {
    let c = &game.kingdom.campaign;
    (c.battle_markers, c.battle_selectors, c.battle_county)
}

/// A skirmish's `Battle_Start` 0x004778A0 reads the same process tables and selectors, and its
/// `UnitOrder_FieldFoot` 0x0048ACD2 reads the last campaign's `g_season` [V].
pub fn skirmish_session(game: &Game) -> l2_sim::Session {
    battle_session(&game.kingdom)
}

pub(crate) fn battle_session(kingdom: &l2_kingdom::Kingdom) -> l2_sim::Session {
    let c = &kingdom.campaign;
    let (lane, rally) = (usize::from(c.battle_selectors.0), usize::from(c.battle_selectors.1));
    let engagement_budget = Some(c.field_playlist.budget());
    let season = kingdom.season;
    let quirks = kingdom.options.quirks;
    l2_sim::Session { markers: c.battle_markers, lane, rally, engagement_budget, season, quirks, ..l2_sim::Session::default() }
}
