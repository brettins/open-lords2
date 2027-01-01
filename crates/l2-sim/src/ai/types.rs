use super::*;
use crate::figure::Figure;
use crate::troop::Troop;
use crate::unit::{pct_of, MAX_UNITS};
use l2_net::Pcg32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiField {
    /// `g_rallyWaypoints`, `[side][group][index]`. `side` is 0 for side 0 and 1
    /// for side 4; `group` is `g_battleRallyGroup`. **[D]**
    pub rally: [[[(i16, i16); 3]; 2]; 2],
    /// `BattleUnit_OrderToEnemyEnd`'s two tables: the four slots of the
    /// **opposing** side's deployment marker, `[side][slot]`. **[D]**
    pub enemy_end: [[(i16, i16); 4]; 2],
    /// `0x0055CD90`, `[index][lane]` — the castle approach points, chosen by
    /// `g_battleApproachLane`. **[V]** on the [`crate::castle::ai_field`] path,
    /// where they are the structure layer's own markers
    /// (`Battlefield_ReadStructureLayer`); **[I]** only on
    /// [`crate::siege::our_castle_ai_field`]'s, which invents them.
    pub castle_approach: [[(i16, i16); 4]; 6],
    /// `0x0055CDD0` — the castle's reference cell, which several orders offset
    /// from. `castle_approach[2][0]` in the original: the same memory.
    ///
    /// **[V]** from the structure layer, **[I]** from the stand-in.
    pub castle_ref: (i16, i16),
    /// `0x0055CDF0`, by lane — the secondary staging table, which is
    /// `castle_approach[3]` in the original: the same memory.
    ///
    /// **[V]** from the structure layer, **[I]** from the stand-in.
    pub staging: [(i16, i16); 4],
    /// `0x00554180`, `[group][slot]`: **sixteen** slots per group, empties
    /// skipped by scanning forward and wrapping. `docs/battle-ai.md` describes
    /// nine/four/one *used*; the table itself is sixteen wide. **[D]**
    pub wall_slot: [[(i16, i16); 16]; 3],
    /// `0x00553274` and `0x00553EE4`, as cell indices (`y * 80 + x`). The
    /// builder's code ladder seeds them — the first code-6 cell (one row north of it for a player's attack)
    /// and the first code-8 cell at `off − 0x278` — so **[V]** on the
    /// [`crate::castle::ai_field`] path and **[I]** on the stand-in's.
    pub castle_objective: [usize; 2],
    /// `Siege_ClaimDefencePost`'s twenty candidate cells. A zero entry is
    /// empty and never claimed. **[D]** for the mechanism, **[I]** for the
    /// contents.
    pub defence_posts: [usize; 20],
    /// `0x004EEB64`: 1 and 2 name the two fixed field corners `(6, 74)` and
    /// `(74, 74)`; anything else sends the unit to a castle approach point
    /// instead — `Order_ToFieldCorner` (`0x0048BECD`), its only reader.
    /// Derived by [`crate::castle::layout`] from [`Self::staging`] and the
    /// battle's lane, `Battlefield_BuildCastle` 00470000.c:5254-5262. **[V]**
    /// on the tables path, **[I]** (1) on the stand-in's.
    pub layout: u8,
    /// `0x004EEB6C`. Drawn by [`crate::castle::orientation`] off [`Ai::rng`],
    /// our stand-in for the `Rand_Advance` A stream — one advance, `[D]` on the
    /// value — and cleared the
    /// frame the last ram dies. It rotates nothing: at 1 every besieger but
    /// the ram abandons the four approach lanes for a fixed offset from
    /// [`Self::castle_ref`] — `Order_ToCastleApproach` (`0x0048BCFB`) +(10,10)
    /// for category 1 and +(2,15) for the rest, `Order_ToSiegeStaging`
    /// (`0x0048D013`) +(2,12). Rams (category 7) keep the lane table, so the
    /// wall the ram reaches never changes. **[V]**
    pub orientation: u8,
    /// `0x00542CD4`, the castle layout flag two handlers jump their `orders` to
    /// 100 on. **[I]**
    pub castle_layout_flag: bool,
    /// `DAT_0056D590`, a skirmish's list row (`Order_ToCastleObjective` 0x0048BFF9, 00480000.c:4897);
    /// 13 sends a unit to the keep even with no gap in the wall **[V]**. [D] Our campaign holds 0 and the stand-in castle 13: C383.
    pub castle_index: u8,
    pub surface: Vec<u8>,
    pub elevation: Vec<u8>,
}

impl AiField {
    /// `[V]` `Battlefield_BuildFromSkr` (`0x0047B8B2`) fills these tables as
    /// [`crate::terrain::tables_at_homes`] does. A `batfield.pl8` field reads its marker blocks instead
    /// ([`crate::terrain::build_field`]; `ai_field_for` copies them).
    /// `docs/decisions.md` C186.
    pub fn field(home_side0: (i16, i16), home_side4: (i16, i16)) -> Self {
        let (enemy_end, rally) = crate::terrain::tables_at_homes(home_side0, home_side4);
        AiField {
            rally,
            enemy_end,
            castle_approach: [[(0, 0); 4]; 6],
            castle_ref: (0, 0),
            staging: [(0, 0); 4],
            wall_slot: [[(0, 0); 16]; 3],
            castle_objective: [0; 2],
            defence_posts: [0; 20],
            layout: 0,
            orientation: 0,
            castle_layout_flag: false,
            castle_index: 0,
            surface: Vec::new(),
            elevation: Vec::new(),
        }
    }

    pub(super) fn surface_at(&self, x: i32, y: i32) -> Option<u8> {
        if !(0..DIM as i32).contains(&x) || !(0..DIM as i32).contains(&y) {
            return None;
        }
        self.surface.get(y as usize * DIM + x as usize).copied()
    }

    pub(super) fn elevation_at(&self, x: i32, y: i32) -> u8 {
        if !(0..DIM as i32).contains(&x) || !(0..DIM as i32).contains(&y) {
            return 0;
        }
        self.elevation
            .get(y as usize * DIM + x as usize)
            .copied()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NoThink,
    DoNothing,
    HoldPosition,
    OntoUnit(usize),
    HalfwayToUnit(usize),
    StepAwayFromUnit(usize),
    StepTowardRallyPoint,
    ToRallyWaypoint(usize),
    ToEnemyEnd(usize),
    Charge,
    ShootAtUnit(usize),
    ToFieldCorner,
    ToCastleApproach(usize),
    ToSiegeStaging,
    ToMoatCell,
    ToCastleObjective(usize),
    ToWallSlot(usize, usize),
    ToWallBelowKeep,
    ToNearestWallCell,
    ToWallNearPreferredTarget,
    ToWallNearAvoidedTarget,
    ToSurface5Near,
    ToSecondTarget,
    ToCell,
    PourOil,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ai {
    pub strength_advantage: i32,
    pub advantage_timer: i32,
    pub commit_counter: i32,
    pub engagement_count: i32,
    /// `(&DAT_00553080)[DAT_005653f8]`, filled by `PlayerStart_Shuffle` 00490000.c:3455-3461;
    /// the battle sets it from `Session::engagement_budget`.
    pub engagement_budget: i32,
    pub rally_request: bool,
    pub rally_x: i32,
    pub rally_y: i32,
    pub men_total: i32,
    pub men_missile: i32,
    pub men_knight: i32,
    pub season: u8,
    pub approach_lane: usize,
    pub rally_group: usize,
    pub is_siege: bool,
    /// `g_multiplayer` (`0x00553030`) — **a network game is in progress**. When
    /// set, the jitter is dropped entirely and the two selectors above advance
    /// cyclically instead of at random: the original's own answer to "this is a
    /// networked game, so nothing may diverge". `[V]`.
    pub multiplayer: bool,
    /// not-encoded: copied from the encoded `kingdom.options.quirks` at battle start
    /// (fight_session.rs, skirmish_start.rs), on load (save/codec.rs) and on a bugs-page tick
    /// (command/run.rs, #370), so the digest covers it there.
    pub quirks: l2_net::Quirks,
    pub rng: Pcg32,
    /// The mechanism is read; the names are **[I]**.
    pub approach_score: i32,
    pub breach_score: i32,
    /// `AiField` carried it as `moat_flag`, `[I]`, on the strength of nothing.
    ///
    /// * **initialised** by `Battlefield_BuildCastle` — hard-coded to 1 for
    ///   campaign castle levels **0 and 3** and 0 for the rest, or, on the
    ///   skirmish path, from a twenty-entry table at `0x004D4A98` whose values
    ///   are `1 0 0 0 0 1 0 0 1 0 1 0 0 0 0 0 0 1 1 1` — a per-layout flag,
    ///   one per castle raster;
    /// * **incremented** by `BattleMan_StateAttackWall` and
    ///   `BattleMan_StateRamGate`, in each case at the 5,000-hit rampart
    /// threshold, beside `Wall_Smash` and the counter reset. Nothing else
    ///   writes it — `Wall_Collapse` does **not**;
    /// * **read** three times: `BattleMan_StateRamGate` sends a ram away
    ///   (`1 < it`), and `Order_ToCastleObjective` and
    ///   `UnitOrder_SiegeDefMissile` branch on `it < 1`.
    ///
    /// So it counts gaps in the wall, it is seeded because two of the five
    /// castle layouts ship with one, and no moat function in the binary
    /// touches it. `[V]` on the writers and readers, `[I]` on *"a gap"* as
    /// against some other per-layout property that a rampart breach also
    /// creates.
    pub ramparts_breached: i32,
    /// `g_attackersOnWall`, recounted every frame. **[I]**
    pub attackers_on_wall: i32,
    /// `g_siegeEngineCount`: live figures of troop type 7, 8 or 9. **[D]**
    pub siege_engine_count: i32,
    /// `_DAT_00569588`, the gate is open: `SiegeState::gate_breached`, copied in every frame.
    /// Written by the ram, a man, the bridge and the restored damage (`00480000.c:1574`, `:1931`,
    /// `00490000.c:2730`, `00470000.c:3617`) **[V]**
    pub gate_open: bool,
    /// A garrison handler called `Siege_LowerDrawbridge` this pass.
    /// not-encoded: `BattleRunner::step` takes it in the same frame, so it is false between frames.
    pub sally: bool,
    /// **`g_battleWithdrawal` (`0x0056D5C8`) and `DAT_005656F8`** — a side has
    /// given up and left the field, and which side it was.
    ///
    /// The original stores the withdrawing unit's **owner** in `DAT_005656F8`
    /// and `Battle_CheckOutcome` turns it back into a side by comparing it with
    /// `g_units[g_battleArmyA].owner`; this keeps the side, which is the same
    /// answer with the round trip left out.
    ///
    /// **[V]** — one write, in one handler, against the exhaustive search for
    /// the global.
    pub withdrawal: Option<crate::figure::Side>,

    pub(super) rot_missile3: i32,
    pub(super) rot_missile16: i32,
    pub(super) rot_missile_objective: i32,
    pub(super) tick_missile: i32,
    pub(super) rot_foot3: i32,
    pub(super) tick_foot: i32,
    pub(super) rot_melee6: i32,
    pub(super) rot_knight3: i32,
    pub(super) wall_slot_cursor: usize,
    pub(super) inner_slot_cursor: usize,
    pub(super) defence_post_owner: [u16; 20],

    /// not-encoded: a trace of the last handler to run, read by
    /// `crate::ai::tests` and by nothing the simulation branches on.
    pub last_action: Vec<Action>,
    /// not-encoded: every `BattleUnit_Order` of this sweep, drained by the runner's pour.
    pub orders: Vec<(usize, i16, i16)>,
    /// not-encoded: every unit charged this sweep, drained by the runner's `drop_charged_routes`.
    pub charged: Vec<usize>,
    /// [D] ours, C445: whose men these globals lead where a battle fought out has two sets; `None` is every
    /// non-human's, the original's one set. not-encoded: `lead_as_one` clears it in the call that `lead_both` set it in.
    pub owner: Option<u8>,
}

impl Ai {
    /// `prev` is the previous battle's pair, `g_battleApproachLane`
    /// (`0x0056D6B0`) and `g_battleRallyGroup`, which are session globals the
    /// next `Battle_Start` reads; `l2_kingdom`'s `Campaign::battle_selectors`
    /// carries them between battles.
    pub fn new_for_battle(seed: u64, multiplayer: bool, prev: (usize, usize)) -> Self {
        // `Battle_Start` (`0x004778A0`, 00470000.c:3104-3118):
        //   if (g_multiplayer == 0) {
        //     FUN_00404b2c();
        //     g_battleApproachLane = DAT_005c9a84 & 3;
        //     g_battleRallyGroup   = DAT_005c9a84 & 1;
        //   } else { lane = lane + 1; if (3 < lane) lane = 0;
        //            group = group + 1; if (1 < group) group = 0; }
        // The draw is one step of the `FUN_00404B2C` LFSR
        // ([`crate::terrain::Lfsr`]) masked twice, so the two agree in their
        // low bit; the network arm never draws.
        let (lane, group) = if multiplayer {
            (if prev.0 >= 3 { 0 } else { prev.0 + 1 }, if prev.1 >= 1 { 0 } else { prev.1 + 1 })
        } else {
            let r = crate::terrain::Lfsr::new(seed as u32).next() as usize;
            (r & 3, r & 1)
        };
        Ai {
            strength_advantage: 0,
            advantage_timer: 0,
            commit_counter: 0,
            engagement_count: 0,
            engagement_budget: 6,
            rally_request: false,
            rally_x: 0,
            rally_y: 0,
            men_total: 0,
            men_missile: 0,
            men_knight: 0,
            season: 0,
            approach_lane: lane,
            rally_group: group,
            is_siege: false,
            multiplayer,
            quirks: l2_net::Quirks::FAITHFUL,
            rng: Pcg32::from_seed(seed),
            approach_score: 0,
            breach_score: 0,
            ramparts_breached: 0,
            attackers_on_wall: 0,
            siege_engine_count: 0,
            gate_open: false,
            sally: false,
            withdrawal: None,
            rot_missile3: 0,
            rot_missile16: 0,
            rot_missile_objective: 0,
            tick_missile: 0,
            rot_foot3: 0,
            tick_foot: 0,
            rot_melee6: 0,
            rot_knight3: 0,
            wall_slot_cursor: 0,
            inner_slot_cursor: 0,
            defence_post_owner: [0; 20],
            last_action: vec![Action::NoThink; MAX_UNITS + 1],
            orders: Vec::new(),
            charged: Vec::new(),
            owner: None,
        }
    }

    pub fn new(seed: u64) -> Self {
        Ai::new_for_battle(seed, false, (0, 0))
    }

    pub(super) fn leads(&self, owner: u8, human: bool) -> bool {
        self.owner.map_or(!human, |o| o == owner)
    }

    /// `Battle_CountMenByType` (`0x00481B9A`), the three totals the handlers
    /// read. Only **non-human-owned** figures of troop type 0…6 are counted:
    pub fn count_men(&mut self, figures: &[Figure]) {
        self.men_total = 0;
        self.men_missile = 0;
        self.men_knight = 0;
        self.siege_engine_count = 0;
        for f in figures {
            if !f.is_alive() {
                continue;
            }
            match f.troop {
                Troop::Catapults | Troop::SiegeTowers | Troop::BatteringRams => {
                    self.siege_engine_count += 1;
                }
                _ => {}
            }
            if f.troop.index() >= 7 || !self.leads(f.owner, f.owner_is_human) {
                continue;
            }
            let men = f.men as i32;
            self.men_total += men;
            match f.troop {
                Troop::Crossbowmen | Troop::Archers => self.men_missile += men,
                Troop::Knights => self.men_knight += men,
                _ => {}
            }
        }
    }

    /// `Battle_UpdateStrengthAdvantage` (`0x0047FC01`).
    pub fn update_strength_advantage(&mut self, figures: &[Figure]) {
        let (mut ai_men, mut human_men) = (0i32, 0i32);
        for f in figures {
            if !f.is_alive() {
                continue;
            }
            let weighted = f.men as i32 * STRENGTH_WEIGHT[f.troop.index()];
            if !self.leads(f.owner, f.owner_is_human) {
                human_men += weighted;
            } else {
                ai_men += weighted;
            }
        }
        self.strength_advantage = pct_of(ai_men, human_men) - 100;
        if !self.multiplayer {
            self.strength_advantage += (self.rng.next_u32() & 0x1F) as i32 - 10;
        }
        l2_net::trace!("ai", 0x0047FC01, "Battle_UpdateStrengthAdvantage", ai = ai_men, human = human_men, advantage = self.strength_advantage);
    }

    pub(super) fn record(&mut self, unit: usize, action: Action) {
        self.last_action[unit] = action;
    }
}


