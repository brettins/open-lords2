
use crate::troop::{Troop, TroopStats, TroopTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Attacking,
    Defending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Melee,
    Dead,
    Chasing,
    /// The original's **state 17**, `BattleMan_StateCloseToAttack`
    /// (`0x00484BF9`) — `crate::runner`'s `close_to_attack_tick`. Two writers:
    /// `Formation_SendFigure` (`0x00489B8D`) and `Order_ShootAtUnit`
    /// (`0x0048C974`). `[V]`
    Shooting,
    FillingMoat,
    /// The original's **state 12**, `BattleMan_StateEngineFire` (`0x004843BC`); its one writer is
    /// `Formation_SendFigure` (`00480000.c:3910-3917`). `[V]`
    EngineFire,
    /// The original's **state 14**, `BattleMan_StateRamGate` (`0x00484A0C`); its one writer is
    /// `BattleMan_Step` (`00480000.c:6443`). A battering ram only. `[V]`
    Battering,
    /// The original's **state 6**, `BattleMan_StateAttackWall` (`0x00483A88`); its one writer is
    /// `BattleMan_Step` (`00480000.c:6436-6438`). A man on foot only. `[V]`
    AttackingWall(Resume),
    /// The original's **state 5** (`BattleMan_StateIdle`, `0x004832EA`) of a man away from his tgX/tgY, written by
    /// `BattleMan_StateChase` (`00480000.c:1669`). He never steps. `[V]` `[D]` C352: ours
    /// finishes the crossing he is on and fights an enemy beside him, as `Idle` does. Where the original writes state 5
    /// elsewhere, ours writes `Idle`.
    Standing,
}

/// `delayState` (figure `+0x2F`) of a man in state 6: the state he struck the wall from,
/// `00480000.c:6437`, given back at `:1588`. `[V]`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    Idle,
    Chasing,
    Shooting,
    FillingMoat,
}

impl Resume {
    /// Our states that step (`BattleMan_Step`, `0x0048F1DD`) and can meet a wall; any other gives
    /// `Idle`. `[D]` `Idle` stands for the original's states 3 and 5.
    pub fn from_state(s: State) -> Resume {
        match s {
            State::Chasing => Resume::Chasing,
            State::Shooting => Resume::Shooting,
            State::FillingMoat => Resume::FillingMoat,
            _ => Resume::Idle,
        }
    }

    pub fn state(self) -> State {
        match self {
            Resume::Idle => State::Idle,
            Resume::Chasing => State::Chasing,
            Resume::Shooting => State::Shooting,
            Resume::FillingMoat => State::FillingMoat,
        }
    }
}

/// [`State`] is the original's state byte and decides what the figure will do
/// next; this is the reduction of it that the original's animation handlers key
/// off — one handler per variant, and each writes the frame index to figure
/// `+0x10`:
///
/// | variant | handler | poses |
/// |---|---|---|
/// | `Idle` | `Anim_StandA2` `0x004872AE` | the figure index `& 7`, with 6 → 1 and 7 → 2 (`00480000.c:2873`), plus the fidget |
/// | `Walking` | `Anim_WalkA2` `0x00486D83` | 0 … 5, one every 4 ticks over 24 |
/// | `Attacking` | `Anim_StrikeA2` `0x00486249` | 6 …, from the strike cycle |
/// | `Shooting` | `Anim_DrawBowA2` `0x0048804A` | 10 … 12, archers and crossbowmen |
/// | `Dying` | `Anim_CollapseA2` `0x00487CE4` | `8N+0 … 8N+5` |
/// | `Shovelling` | `Anim_DyingA2` `0x00487908` | `8N+6 …` |
///
/// **Corrected.** This comment had `0x00486249` as idle/walk and `0x00486D83`
/// as attacking; `docs/battle.md` §14.5 has the five agreements that put them
/// the other way round, and `l2_view::figures` drew the two bands swapped
/// because of it — a fighting man marched and a marching man swung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Idle,
    Walking,
    Attacking,
    /// `BattleMan_FireMissile` ends `if (target != 0) Anim_DrawBow();`
    /// (`00480000.c:1531`), so the draw is held every tick a target is held,
    /// and the pose comes from a curve indexed by `reload_counter`.
    Shooting,
    /// **Dead** — state 2, `BattleMan_StateDead` (`0x004830E9`), whose whole
    /// body is `Anim_Collapse(); if (0x50 < ++field_0x173) Destroy();`. The six
    /// frames of falling over come off the *death timer*, not `animPhase`.
    Dying,
    /// **Filling the moat** — state 9, `BattleMan_StateFillMoat`
    /// (`0x00483FE1`), the **only** caller of `Anim_Dying` → `Anim_DyingA2`
    /// (`0x00487908`) in the binary: a living man bent double over a shovel,
    /// twelve frames at `8N+6`.
    Shovelling,
}

pub type Side = u8;
pub const SIDE_A: Side = 0;
pub const SIDE_B: Side = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    pub troop: Troop,
    pub side: Side,
    pub men: u16,
    pub hits: u16,
    pub recovery_counter: i32,
    pub state: State,
    pub role: Role,
    pub opponent: Option<usize>,
    pub exchange: i32,
    /// The heavy blow lands **once per figure for the whole battle**. `+0x18C`
    /// (`0x0055460C`) has exactly three absolute references in the executable:
    ///
    /// `BattleUnit_Create` zeroes it (`0x00480D47`) and `Melee_Tick`
    /// (`0x00494908`) reads and sets it (`0x00494BE7`, `0x00494C46`). Nothing
    /// resets it per exchange. **[V]** — a computed pointer would not appear in
    /// an absolute-reference count.
    pub blow_used: bool,
    pub owner_is_human: bool,
    pub owner: u8,
    pub unit: u16,
    /// Figure record `+0x15`: this figure was hit since the last unit rebuild.
    pub was_hit: bool,
    /// Figure record `+0x16`: who hit it. The rebuild looks up *that figure's
    /// unit* and stores it as the victim unit's remembered attacker. This is
    /// the only way a unit ever acquires a target it did not walk into or find
    /// by proximity —.
    pub hit_by: Option<usize>,
    pub target: Option<usize>,
    /// Figure record `+0x175`, the debug panel's own label **`targeted`**: how
    /// many men are currently running at this one, times two.
    pub targeted: u8,
    pub stats: TroopStats,
    pub hits_per_casualty: u16,
    /// Figure record `+0x180` — **the reload counter**, which
    /// `BattleMan_FireMissile` counts up once a tick.
    pub reload_counter: u16,
    /// Figure record `+0x182` — the man's own firing countdown, set to `0x78`
    /// at each of the three looses (`00480000.c:1478`, `:1837`, `:2053`) beside
    /// the unit's `+0x0F`. `Battle_UpdateAllMen` (`0x004822ED`, `:896-897`) is
    /// its only other reference, its own decrement. `[V]`
    pub firing: u8,
    /// Figure record `+0x183`, **`engaged`**. State 17
    /// (`BattleMan_StateCloseToAttack`) sets it while it closes and clears it
    /// on the tick it looses; `Missile_Step` (`0x00492C8B`) sets it on the
    /// *shooter* on both give-up arms. `[V]` on every write named.
    pub engaged: bool,
    /// The debug panel's **`mov straff`** (`00420000.c:1521`). Set by state 17
    /// as it looses, cleared for a whole unit by `BattleUnit_Order`
    /// (`0x00479E90`) and by nothing else `[V]`: a closing archer that has shot
    /// holds its ground until it is ordered again.
    pub straffed: bool,
    pub full_men: u16,
    /// Figure record `+0x09`, and the debug panel's own label **`selected`**:
    ///
    /// A player index
    /// stores — `FUN_00479B58` writes `selected = param_1` and `FUN_00479A71`
    /// clears only the figures whose `selected` equals the player being cleared,
    /// so two players can hold disjoint selections in the same battle at the
    /// same time.
    ///
    /// **Selection is simulation state, not interface state**
    /// modelling choice: `FUN_00478987` (`0x00478987`) walks the selection and
    /// *allocates a new unit* for it whenever the picked figures are not exactly
    /// one whole unit. A box drawn round half a unit therefore **splits** that
    /// unit in the original, which changes what every later order applies to and
    /// what the AI's own sweeps see. It has to be in this crate, and it has to
    /// be in the lockstep digest.
    pub selected: u8,
    /// `mercenary` — `BattleUnit_Create` (`0x00480662`, `00480000.c:260-264`).
    pub mercenary: bool,
}

impl Figure {
    pub fn new(troop: Troop, side: Side, men: u16) -> Self {
        Figure::with_table(&TroopTable::DEFAULT, troop, side, men)
    }

    pub fn with_table(table: &TroopTable, troop: Troop, side: Side, men: u16) -> Self {
        let stats = table.stats(troop);
        Figure {
            troop,
            side,
            men,
            hits: 0,
            recovery_counter: 0,
            state: State::Idle,
            role: Role::Defending,
            opponent: None,
            exchange: stats.exchange as i32,
            blow_used: false,
            owner_is_human: false,
            owner: 0,
            unit: 0,
            was_hit: false,
            hit_by: None,
            target: None,
            targeted: 0,
            stats,
            hits_per_casualty: table.hits_per_casualty(troop),
            reload_counter: 0,
            firing: 0,
            engaged: false,
            straffed: false,
            full_men: men,
            selected: 0,
            mercenary: false,
        }
    }

    /// **[V]** on the three fractions; the table itself is not in this tree, and
    /// deriving it from the scale is what makes an arbitrary
    /// [`Figure::full_men`] work.
    pub fn strength_band(&self) -> u8 {
        let full = self.full_men.max(1) as u32;
        let men = self.men as u32;
        if men * 4 >= full * 3 {
            0
        } else if men * 2 >= full {
            1
        } else if men * 16 >= full * 3 {
            2
        } else {
            3
        }
    }

    pub fn stats(&self) -> TroopStats {
        self.stats
    }

    pub fn is_alive(&self) -> bool {
        self.state != State::Dead && self.men > 0
    }

    pub fn armour(&self) -> u16 {
        match (self.troop, self.owner_is_human) {
            (Troop::Oil, true) => 25,
            _ => self.stats().armour,
        }
    }

    pub fn take_hits(&mut self, amount: u16) -> u16 {
        self.take_hits_at(amount, self.hits_per_casualty)
    }

    pub fn take_hits_at(&mut self, amount: u16, threshold: u16) -> u16 {
        self.hits = self.hits.saturating_add(amount);
        let mut killed = 0;
        // Melee_Tick 0x00494908 00490000.c:1801: one `if`, one man a tick [V]
        if self.hits >= threshold && self.men > 0 {
            self.hits -= threshold;
            self.men -= 1;
            killed = 1;
        }
        if self.men == 0 {
            self.state = State::Dead;
            self.opponent = None;
        }
        killed
    }
}
