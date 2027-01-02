use super::*;

use super::MARCH_STOPS_KEPT;
use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::Kingdom;

impl Game {
    /// `Minimap_DrawOverlay` (`0x00410CBD`): the ramp row of a county `owner` holds, 0 for nobody's.
    pub fn minimap_ramp(&self, owner: u8) -> u8 {
        match owner {
            0 => 0,
            r => l2_view::chrome::realm_colour(self.realm_colour.get(r as usize).copied().unwrap_or(0)),
        }
    }

    pub fn new(seed: u64) -> Game {
        Game {
            kingdom: Kingdom::new(seed),
            player: 1,
            map_slot: 0,
            custom_map: None,
            realm_colour: [0; MAX_REALMS],
            player_names: [crate::text::PlayerName::EMPTY; MAX_REALMS],
            selected: 0,
            event_posted: [false; MAX_COUNTIES],
            season: Default::default(),
            anchor_x: [0; MAX_COUNTIES],
            anchor_y: [0; MAX_COUNTIES],
            gold_last: [0; MAX_REALMS],
            last_report: None,
            turns_played: 0,
            ai_granted: false,
            campaign: crate::victory::Campaign::new(crate::victory::Track::First),
            field_policy: crate::engagement::Answer::Decline,
            turn: None,
            prefs: Prefs::default(),
            debug_keys: Default::default(),
            presentation_quirks: Quirks::default(),
            levy: LevyOrder::default(),
            battle: None,
            begin_move_order: None,
            siege_ask: None,
            map_zoom_far: false,
            map_click_latch: false,
            loaded_view: None,
            loaded_far: false,
            loaded_far_view: None,
            map_near_view: None,
            messages: crate::message::MessageQueue::new(),
            tips: crate::tip::Tips::new(),
            chosen_gold: 0,
            multiplayer: false,
            game_type: crate::victory::GameType::Unchosen,
            seats: Vec::new(),
            owners: Vec::new(),
            leaving: None,
            map_import: Default::default(),
            season_save: None,
            after_battle: Default::default(),
            unsaved: false,
            shift_held: false,
            ctrl_held: false,
            net: Default::default(),
            updates: Default::default(),
            turn_clock: crate::turn_clock::TurnClock::default(),
            films: crate::movie::Reel::default(),
            pace: Default::default(),
            pulses: Default::default(),
            scroll_dir: None,
            unit_frames: UnitFrames::default(),
            // `Game_NewGame` (`0x00497CED`) writes 0 into `DAT_0055CE7C`,
            // new game opens the standings on *"Most counties,"*.
            nobles_category: 0,
            nobles_spoken: 0,
            spoken: (0, ""),
            music_cues: 0,
            march_sweeps: 0,
            march_stops: Vec::new(),
            worlds: 0,
            battle_music: Default::default(),
            battle_music_loaded: false,
            battle_master: crate::screens::ratings::BattleMaster::default(),
        }
    }

    /// C320: a host's save or rejoin payload carries the host's map view; a seat opens on its own county.
    pub fn forget_map_view(&mut self) {
        (self.loaded_view, self.loaded_far, self.loaded_far_view, self.map_near_view) = (None, false, None, None);
        self.map_zoom_far = false;
    }

    /// [`Game::worlds`] for the world about to replace this one. Issue #285.
    pub fn next_world(&self) -> u32 {
        self.worlds.wrapping_add(1)
    }

    /// `Sidebar_Button`'s hotspot 1 (`0x0043AE30`) — **open the levy.**
    ///
    /// ```c
    /// if (county.owner != g_localPlayer) { Msg_Enqueue(0x70); return; }
    /// Levy_SetPercent(county, g_levyPercent);     /* the slider is NOT reset */
    /// FUN_004AA90A(county, g_levyMen);            /* seed the basket        */
    /// g_screenId = 0x17;  DAT_005679D0 = 0;  DAT_0055446C = 0;
    /// ```
    pub fn open_levy(&mut self, county: u8) -> bool {
        if !self.is_players(county) {
            return false;
        }
        self.levy.county = county;
        self.set_levy_percent(self.levy.asked);
        self.seed_levy_basket();
        self.levy.hire = false;
        true
    }

    /// A network game: `g_multiplayer`, or our lockstep, which has no byte in the original.
    pub fn networked(&self) -> bool {
        self.multiplayer || self.net.lockstep
    }

    pub fn set_levy_percent(&mut self, percent: i32) {
        self.levy.percent = percent.clamp(0, 100);
        self.levy.asked = self.levy.percent;
        let Some(county) = self.kingdom.counties.get(self.levy.county as usize) else { return };
        let levy = l2_kingdom::levy::set_percent(&self.kingdom.tables, county, self.levy.percent);
        // B13 fixed: Levy_SetPercent 0x00435EBC never writes g_levyPercent back. At happiness 0 it gives nobody.
        if self.presentation_quirks.levy_slider_shows_the_levy {
            self.levy.percent = if county.happiness < 1 { 0 } else { levy.settled };
        }
        self.levy.men = levy.men;
        self.levy.happiness_cost = levy.happiness_cost;
    }

    /// `FUN_004AA90A(county, g_levyMen)` — re-seed the basket from the realm's
    /// weapon stocks and the levy's headcount, and forget the selected rack.
    ///
    /// **Every door into the armoury calls it.** `Sidebar_Button` on the way in
    /// to `0x17`, `FUN_00435CBF` on the *Continue* button, and the right-release
    /// arm of `0x17`. So walking back to the levy screen and forward again
    /// throws away everything the player equipped — the original's behaviour,
    /// slider itself never touches the basket.
    ///
    /// `g_armourySelectedType = 0; DAT_005679D0 = 0; _DAT_0057C8E4 = 0;`. The
    /// first is why the first rack a player opens after any door never sends a
    /// soldier — `FUN_004AABD8` is handed type 0 and its `0 < type` guard
    /// refuses — and the second ends a walk that was still on the floor.
    ///
    /// `[V]`, `0x004AA90A`. See [`crate::screens::armoury::Walker`].
    pub fn seed_levy_basket(&mut self) {
        let realm = self.player as usize;
        let Some(realm) = self.kingdom.realms.get(realm) else { return };
        self.levy.basket = l2_kingdom::LevyBasket::seed(realm, self.levy.men);
        self.levy.rack = 0;
        self.levy.walker.active = false;
    }

    /// Whether this game has ended, and how. `DAT_0053F0C4`.
    pub fn outcome(&self) -> l2_kingdom::victory::Outcome {
        self.campaign.outcome
    }

    /// `FUN_0049B42B` for one realm, then `Score_RankRealms` — the ending chain's
    /// two halves in the order the original runs them, with the messages landing
    /// in [`Game::campaign`].
    pub fn recount_realm(&mut self, realm: u8) {
        let msg = l2_kingdom::victory::recount_strength(
            &mut self.kingdom.realms,
            &self.kingdom.counties,
            self.kingdom.county_count,
            &self.kingdom.campaign.units,
            realm,
            self.player,
        );
        if let Some(msg) = msg {
            self.post_ending(msg);
        }
        self.rank_realms();
    }

    fn post_ending(&mut self, msg: l2_kingdom::victory::Ending) {
        let player = self.player;
        self.messages.enqueue(crate::message::Record::from(msg), player);
    }

    pub fn rank_realms(&mut self) {
        let mut out = Vec::new();
        self.campaign.ranking = l2_kingdom::victory::rank_and_crown(
            &self.kingdom.tables,
            &mut self.kingdom.realms,
            self.player,
            self.kingdom.options.quirks,
            &mut out,
        );
        for msg in out {
            self.post_ending(msg);
        }
    }

    /// #300: the rule fixes this player chose, which a network game's world does not hold.
    /// C315: kept in `Prefs::fixes`, which a loaded save's set does not replace.
    pub fn own_quirks(&self) -> l2_kingdom::Quirks {
        self.net.own_fixes.unwrap_or(self.prefs.fixes)
    }

    /// #300: C291's zoom as this game plays it: the host's in a network game, so no
    /// seat sees more of a battlefield than another; else `Prefs::battle_zoomed_out`.
    pub fn battle_zoomed_out(&self) -> bool {
        match self.net.lockstep {
            true => self.net.roster.far_battles,
            false => self.prefs.battle_zoomed_out,
        }
    }

    pub fn gold(&self) -> i32 {
        self.kingdom.realms.get(self.player as usize).map_or(0, |r| r.gold)
    }

    pub fn gold_change(&self) -> i32 {
        self.gold() - self.gold_last.get(self.player as usize).copied().unwrap_or(0)
    }

    pub fn owned_by(&self, realm: u8) -> usize {
        self.kingdom
            .county_ids()
            .filter(|&id| self.kingdom.counties[id].owner == realm)
            .count()
    }

    pub fn is_county(&self, id: u8) -> bool {
        id >= 1 && (id as usize) <= self.kingdom.county_count
    }

    pub fn is_players(&self, id: u8) -> bool {
        self.is_county(id) && self.kingdom.counties[id as usize].owner == self.player
    }

    pub fn is_players_unit(&self, unit: usize) -> bool {
        self.kingdom.campaign.units.get(unit).is_some_and(|u| u.owner == self.player)
    }

    pub fn hides_tile(&self, tile: usize) -> bool {
        l2_kingdom::explore::hides(
            self.kingdom.options.exploration,
            &self.kingdom.campaign.explored,
            self.player,
            tile,
        )
    }

    /// **`Units_Tick` (`0x004650B0`) as the frame loop runs it** — the sweep,
    /// with the frame each unit's tick handler writes before it steps held for
    /// the painter. See [`UnitFrames`]. Both doors into the sweep in this crate,
    /// [`crate::turn::tick_units_only`] and the turn machine's phase tick, come
    /// through here,
    pub fn sweep_units(&mut self) -> l2_kingdom::units_tick::UnitsTick {
        let written = UnitFrames::written(&self.kingdom.campaign.units);
        let moved = self.kingdom.tick_units();
        self.march_sweeps = self.march_sweeps.wrapping_add(1);
        let sweeps = self.march_sweeps;
        self.march_stops.retain(|&(s, _)| sweeps.wrapping_sub(s) < MARCH_STOPS_KEPT);
        self.march_stops.extend(moved.stopped.iter().map(|&id| (sweeps, id)));
        self.unit_frames.hold(written, &self.kingdom.campaign.units);
        moved
    }

    /// **The frame `Map_DrawArmies` reads out of this unit's `+0x07`** — the
    /// one its tick handler wrote on the way into the last sweep, while nothing
    /// has touched the unit since, and otherwise the one its record gives now.
    pub fn unit_frame(&self, id: usize, unit: &l2_kingdom::Unit) -> usize {
        self.unit_frames.frame(id, unit)
    }

    pub fn player_units(&self) -> Vec<usize> {
        self.kingdom
            .campaign
            .units
            .iter()
            .filter(|(_, u)| u.owner == self.player)
            .map(|(id, _)| id)
            .collect()
    }

    pub fn unit_at(&self, x: u8, y: u8) -> Option<usize> {
        self.kingdom.campaign.units.at(x, y)
    }

    /// **Raise an army** — `FUN_00435B4D`, the raise-army screen's yes-button,
    /// end to end.
    ///
    /// ```c
    /// if (levyTotal == 0   && !hireMercs) message 0xA8;   /* group 168 */
    /// else if (levyTotal < 0x32 && !hireMercs) message 0x94;   /* group 148 */
    /// else if (Army_Create(localPlayer, county, hireMercs, g_levyHappinessCost) == 0)
    ///     message 0xDD;                                   /* group 221 */
    /// ```
    ///
    /// `hire` is the county's standing offer, `county +0x1AD`, or `None` for a
    /// pure levy. The band's price is checked neither here nor in
    /// [`l2_kingdom::MercenaryBands::hire`]: the armoury confirm refuses first, `L2.eng` 69/3.
    pub fn raise_army(
        &mut self,
        county: u8,
        basket: &l2_kingdom::LevyBasket,
        happiness_cost: i32,
        hire: Option<u8>,
    ) -> Result<usize, l2_kingdom::LevyRefusal> {
        if !self.is_players(county) {
            return Err(l2_kingdom::LevyRefusal::NowhereToStand);
        }
        if let Some(no) = l2_kingdom::levy::refuse_levy(basket.total(), hire.is_some()) {
            return Err(no);
        }
        let k = &mut self.kingdom;
        let muster = l2_kingdom::levy::Muster {
            realm: self.player,
            county,
            happiness_cost,
            year: k.year,
        };
        let (difficulty, restore) = (k.options.difficulty, k.restore());
        let l2_kingdom::Kingdom { tables, counties, realms, campaign, .. } = k;
        let l2_kingdom::kingdom::Campaign { units, map, mercenaries, names, explored, .. } = campaign;
        let hire = hire.map(|band| (mercenaries, band));
        l2_kingdom::levy::create_army(
            tables, map, counties, realms, units, names, basket, muster, hire, explored, difficulty, restore,
        )
    }

    /// [D] #160: `FUN_00435B4D` (`0x00435B4D`) takes these from its screen; a peer could send any.
    pub(crate) fn levy_offered(&self, county: u8, basket: &l2_kingdom::LevyBasket, cost: i32, hire: Option<u8>) -> bool {
        let k = &self.kingdom;
        let (c, realm) = (&k.counties[county as usize], &k.realms[self.player as usize]);
        // `Army_Create` (`0x004A9A9A`) hires `+0x1AD`; `Screen_RaiseArmy` (`0x00418653`) offers it at `gold >= price`.
        let band = hire.is_none_or(|b| {
            b != 0 && b == c.mercenary_offer && realm.gold >= l2_kingdom::mercenary::ROSTER[b as usize].price
        });
        band && basket.fits(realm) && l2_kingdom::levy::slider_gives(&k.tables, c, basket.total(), cost)
    }

    /// **Split an army** — `FUN_00437AFB` then `Army_Split` (`0x00437FD7`).
    pub fn split_army(
        &mut self,
        army: usize,
        basket: &l2_kingdom::SplitBasket,
        into: l2_kingdom::SplitInto,
    ) -> Result<usize, l2_kingdom::SplitRefusal> {
        if !self.is_players_unit(army) {
            return Err(l2_kingdom::SplitRefusal::NotAnArmy);
        }
        let k = &mut self.kingdom;
        let (difficulty, restore) = (k.options.difficulty, k.restore());
        let l2_kingdom::Kingdom { tables, counties, realms, campaign, year, .. } = k;
        let l2_kingdom::kingdom::Campaign { units, map, mercenaries, names, move_cost, .. } = campaign;
        l2_kingdom::divide::split(
            tables, map, move_cost, counties, realms, units, names, mercenaries, army, basket, into, *year, difficulty, restore,
        )
    }

    /// **Disband an army** — `Panel_DisbandButton` (`0x0043733A`) then
    /// `Army_Disband` (`0x00438681`). Returns the county the men joined and how
    /// many joined it.
    pub fn disband_army(&mut self, army: usize) -> Result<(u8, i32), l2_kingdom::DisbandRefusal> {
        if !self.is_players_unit(army) {
            return Err(l2_kingdom::DisbandRefusal::NotAnArmy);
        }
        let k = &mut self.kingdom;
        let (difficulty, restore) = (k.options.difficulty, k.restore());
        let l2_kingdom::Kingdom { tables, counties, realms, campaign, .. } = k;
        let l2_kingdom::kingdom::Campaign { units, map, mercenaries, names, .. } = campaign;
        // `00430000.c:4080-4084`: the button's test, which `Army_Disband` does not repeat [V].
        // [D] #160: a network order is tested again when it falls due, since a peer could send any disband;
        // `NetAct_DisbandArmy` (`0x00447D9D`) has no test.
        l2_kingdom::divide::disband_county(counties, units, army)
            .ok_or(l2_kingdom::DisbandRefusal::NowhereToGo)?;
        l2_kingdom::divide::disband(
            tables, counties, realms, units, names, mercenaries, army, difficulty, map, restore,
        )
        .ok_or(l2_kingdom::DisbandRefusal::NotAnArmy)
    }

    pub fn select(&mut self, id: u8) -> bool {
        if id == 0 {
            self.selected = 0;
            return true;
        }
        if !self.is_county(id) {
            return false;
        }
        self.selected = id;
        true
    }

    /// **`Tax_IncreaseCounty` (`0x0043AA83`) and `Tax_DecreaseCounty`**, whose
    /// second statement is `Tax_RecomputePreview` and whose third is a repaint.
    pub fn set_tax_rate(&mut self, id: u8, rate: i32) -> bool {
        if !self.is_players(id) {
            return false;
        }
        self.kingdom.set_tax_rate(id as usize, rate)
    }

    /// It writes `rationWanted` (`+0x15E`), never `rationAchieved` (`+0x15D`):
    ///
    /// **`Ration_IncreaseCounty` (`0x0043A23F`)**, whose second statement is the
    /// food pass and whose fourth is a repaint — see
    /// [`l2_kingdom::Kingdom::set_ration_wanted`].
    pub fn set_ration(&mut self, id: u8, level: i32) -> bool {
        if !self.is_players(id) {
            return false;
        }
        self.kingdom.set_ration_wanted(id as usize, level)
    }

    /// Set a county's grain-to-livestock split (`+0x15F`), clamped 0 … 100.
    pub fn set_ration_split(&mut self, id: u8, split: i32, sweep: bool) -> bool {
        if !self.is_players(id) {
            return false;
        }
        self.kingdom.set_ration_split(id as usize, split, sweep)
    }
}



