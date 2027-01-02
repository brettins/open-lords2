# Modern battle controls — plan

**Proposal, 2026-11-01.** Owner's brief: bring the battle up to modern RTS controls, StarCraft II
as the reference; redesign the interface; no new battlefield art. Agreed 2026-11-01: C272; Q270 Classic stays the default, Q271 `sc2` (§8).

## 0. Verdict

* **Realistic:** nearly all of SC2's *control* layer: select/command split, per-man
  selection, control groups, command hotkeys, attack-move, stop, hold, shift-queue, smart
  right-click, camera keys, and a bigger, zoomable view. None of it needs figure art.
* **The thing you order is a formation; the thing you click is one of its men** (issue 201; this
  plan first selected whole formations). So the control layer is SC2's and a
  few conventions come from Total War, which solved formations: the tactical map, formation
  verbs. Not reinventing either.
* **One change unlocks everything: selection leaves the simulation.** Today a selection *is*
  a unit: releasing a box runs `FUN_00478987`, which moves the picked men into a **new unit**
  (`docs/battle.md` §15.5 [V]). That is the "they form up because I selected them" a player
  sees. Every multi-unit feature depends on undoing it.
* **Most new verbs need almost no new simulation.** The original's AI already has them:
  `Enemy_NearestUnit`, `Order_ChargeNearest`, `Order_ShootAtUnit`, `Order_HoldPosition`,
  `BattleUnit_JoinMelee`, all ported (`l2-sim/src/ai/world/methods/moves.rs`,
  `runner/combat/melee.rs`). A modern verb composes them and names them, so rule 5 holds.
* **Not worth it:** anything needing figure art (portraits, new animations, ability
  effects), patrol, subgroup Tab-cycling (no per-type abilities to cycle to), fractional zoom.

## 1. What a battle does today: the original's scheme, reproduced

| gesture | does | evidence |
|---|---|---|
| left drag | box picks **figures by cell**; release **regroups them into one unit** | `FUN_0043BF07`, `FUN_00478987`, §15.5 [V] |
| left release on ground | move order to **one unit**, `DAT_0053E984` | `FUN_0043C57D` → `BattleUnit_Order`, §15.6 [V] |
| left release on an enemy | attack that figure, gated by a stale index | §15.6; `docs/bugs.md` B100 |
| right release | deselect all | `FUN_0043C55C`, §15.7 [V] |
| click a banner | drop that figure, regroup | `FUN_0043C4C6` [V] |
| minimap left | **orders** when anything is selected, else looks | `BattleMap_Click`, §15.8 [V] |
| `1`…`9`, `Ctrl`+digit | recall (camera always jumps), store | `FUN_0043C910`, `FUN_0043C885`, §15.9 [V]: ours already, and nothing tells a player |
| `H`, `V` | line, column; one unit | `FUN_0043C77A` [V] |
| screen edge | scroll one whole cell a step | `Map_ScrollStep` [V] |
| pause | a battle starts paused; **no orders while paused** (`H`/`V` excepted) | §15.3 [V] |
| charge | every figure the player has, once a battle | `FUN_0047A76D` [V] |

Two facts about fighting, not controls, that a modern scheme runs into: **a player's unit does
not join a melee on contact; an AI unit does** (`BattleUnit_JoinMelee` skips `human`,
`docs/battle-ai.md` §4.2 [D]); and the view is 15 × 14 of 80 × 80 cells, 3 % of the field.

## 2. The principle (C272)

Two schemes, `BattleControls=Classic|Modern` in prefs, chosen per seat. **Classic is the
default** (Q270); Modern is opt-in.

1. **Classic stays 1:1.** It is what `arms.rs`, the oracle checks and the arms count in
   `CLAUDE.md` rule 5 measure. Nothing here edits a classic arm.
2. **Modern is ours, like the netcode:** the second place the original is not the authority.
   Its arms are `ours/…`, the inventions bucket `docs/arms.json` already keeps.
3. **The scheme owns input; the quirk menu owns rules.** Modern does not reproduce classic's
   input defects because it does not run classic's input code (B100 is `Battle_UpdateHover`'s
   gate). Rule defects (B45–B50, B76, B267) stay under `docs/bugs.md` §6 in both schemes.
4. **A new order composes the original's primitives and names them.** Behaviour with no
   original equivalent (shift-queue, one block for several units) is `[I] ours` with its C-number.
5. **Determinism is untouched.** Selection, groups, camera and keys are presentation: out of
   the digest, never sent. Every order is one canonical `BattleOp` (`docs/netcode.md` §4, D-10).

## 3. The keystone: selection out of the simulation

Today `BattleOp::Pick/Drop/Clear/Recall` write `figure.selected` (record `+0x09`, saved and
hashed) and regroup units. Modern keeps a list of **men** (fighter indices) on the seat
(`LiveBattle`), never sent; `figure.selected` stays 0. It was a list of unit ids until issue 201:
a click then took the whole unit and nothing took fewer, where the original picks figures
(`BattleMen_SelectInBox` `0x00479B58` [V]). [V] by grep: nothing in `l2-sim/src` reads `selected`
outside the selection verbs (`runner/movement/pathfinding.rs`) and the save codec.

One new op carries every modern order:

```
BattleOp::Command { men: Vec<u8>, verb: Verb, at: (u8, u8), target: Option<usize>, queue: bool }
Verb = Move | AttackMove | Stop | Hold | Line | Column | Merge
```

* **Units moved together form one block** (#653, C437), about twice as wide as deep, centred on `at`:
  every unit's destination is `at` (siege engines excepted), and the reform gives each man a place in
  one rectangle over all the units sent there (`runner/modern_block.rs`). Water, walls and other units cut the
  rectangle, and the men left over take the nearest cells they can walk to; a click on a rock takes the nearest open
  cell. Siege engines line up behind the block, or in front of it at the map's edge; sent at a hut they all go to it (C442). A man stopped by a comrade already
  in place trades places with him. Line and Column turn the units within 8 cells of the selection's middle as one block.
  Stop and Hold leave a block that stands as it is, and gather a moving one round the middle of its men, within the same 8 cells,
  as they do one whose charge is over. A stopped block
  that leaves to fight comes back to its place. No unit is created or merged. The original has one
  unit and one rectangle (`BattleUnits_RegroupSelection` `0x00478987`, `Formation_ComputeRect` `0x0048A1C9`) [V];
  the rest is [I] ours.
* **The keep's flag is the exception, for the besieger** (#239). One man's step at the flag's
  cell wins the siege (`docs/battle.md` §14.3a), so a group order on that cell converges, and
  while a unit's destination is that cell `keep_men_on_the_flag` sends it the unit's man
  with the shortest walk who is free to walk, every `FLAG_LOOK` frames; a man with an enemy
  beside him is left to fight. The original offers the cell once an order
  and at most once every 500 frames to the nearest man, fighting or not, and Classic keeps that: there a
  second click is what puts a new man on the flag. [I] ours.
* **Men cannot attack a raised drawbridge** (#698, C463): only a ram can, as in the original (`Cell_TryEnter` `0x00490A44`) [V].
  Men ordered at it, or at the gatehouse over it, form up beside it and stand there; rams go at the bridge. Men merged with `M` into a unit of rams keep the order as it was. [I] ours.
* **A besieger's order at the castle is an attack on it** (#442): a wall, a rampart or the
  keep, also when a melee unit is sent at an enemy standing there. A man hitting a wall under that order keeps
  hitting it until he is ordered away or an enemy attacks him. Under attack-move a melee unit also leaves when
  it joins a fight, but not for a near enemy or an arrow; bows still shoot an enemy in range. The group
  converges on that cell. Under any other order, and once the ordered wall is down, a man held up at a wall
  turns to an enemy beside him. The original has one order for men, and a man at a wall looks for no enemy
  (`BattleMan_StateAttackWall` `0x00483A88`) [V]; Classic keeps that. The Modern rule is [I] ours.
* **An order to part of a unit splits it first.** The sim groups `men` by unit; a unit all of
  whose men are named is ordered as it is, and the named part of any other leaves it for a new
  unit (`FUN_00478987` over those men), with the stance of the unit it left. The original splits
  on the selection's release; Modern on the order, so a click alone changes nothing. [I] ours.
  With no unit slot free the regroup does nothing, as in the original, and the order goes to the
  man's whole unit.
* **Merge** is the old regroup made explicit: `FUN_00478987` over the chosen men,
  for a player who wants one block. Its quirks come with it (the last figure decides the
  category; it does nothing when all 80 unit slots are taken).
* The sim refuses the op when a named man is another seat's (today's `turn::concerns` side
  check, per man), and drops the dead: a man may die before a network order lands.

## 4. The work, in four tiers

### Tier 1 — easy wins: the input layer, days each

| | what | note |
|---|---|---|
| 1 | Left selects, right commands: ground moves, an enemy is attacked | needs §3 |
| 2 | A click picks **one man**, a double click or Ctrl-click his kind on screen, a box the men in it; Shift adds or removes; F2 the whole army (§6 *Selecting*, issue 201) | presentation |
| 3 | Groups the SC2 way: Ctrl+N set, Shift+N add, N select, N twice centres the camera | classic's store/recall stays as it is |
| 4 | Command hotkeys, §6 | |
| 5 | Camera: arrows pan, middle-drag pans, **pixel-smooth** scrolling (classic jumps 32 px), minimap left looks and right commands, Ctrl+F5…F8 store and F5…F8 recall a view | presentation |
| 6 | **Orders while paused**, single player: the order lands, men move on unpause | one classic guard, skipped in modern |
| 7 | Speed ½× / 1× / 2×, single player | sim steps per frame; deterministic |
| 8 | Feedback: player-colour brackets under selected men, a strength bar per unit (men left of men at start), move and attack marks, queued waypoints while Shift is held, hover names the troop and its men from `L2.eng` | drawn, palette colours, no art |
| 9 | An "under attack" ping on the minimap when an off-screen unit is hit (unit `+0x0C`, `docs/battle-ai.md` §3.2); Backspace jumps there | presentation |

### Tier 2 — new verbs: small sim changes, each a composition

| verb | built from | sim change |
|---|---|---|
| **Attack-move** (A, click) | the move; each unit sweep, an enemy near (§8) → melee `Order_ChargeNearest`, missile `Order_ShootAtUnit` in range; no enemy left, re-issue the move | a unit flag and one check in the sweep |
| **Stop** (S) | `Order_HoldPosition` | none |
| **Hold** (H) | `Order_HoldPosition`, and the unit's men do not enter the chase (state 8); bows still shoot, state 5 fires by itself (`docs/battle.md` §6.2) | a flag on chase entry |
| **Stances** (Q271) | see §8: Move and Hold are the original's player behaviour; idle, Stop and attack-move engage on touch (`BattleUnit_JoinMelee` without the `human` skip), on a hit (unit `+0x0A`, `docs/battle-ai.md` §3.2) or near an enemy (§8) | a stance byte; the stop-when-clear radius is [I] ours |
| **Queue** (Shift) | up to 8 orders a unit, the next taken when its men stand idle at the target, or where a chase ended (C352) | [I] ours: the one new rule |
| **Line / column for every selected unit** | `FUN_0043C77A` per unit (classic turns one) | none |
| **Merge** (M) | §3 | none |

Charge stays a rule: every man, once a battle. Attack-move is the per-unit version of it.

### Tier 3 — the interface

The player, mouse and keyboard, mid-campaign, wants to win this fight and keep the army:

1. The battle opens paused. I see both strengths and my units; I place them (orders while
   paused), set lines, unpause with Space.
2. The lines close. I select and command on the field; the HUD says what I hold and what it
   can do, and nothing else.
3. A unit off-screen is hit: a ping, Backspace, I am there.
4. Losing: retreat and autocalc are present, out of the way, each behind its confirm.

A bottom HUD replaces the right column; SC2's arrangement, built from the game's own parts:

```
+-------------------------------------------------------------------+
| A 1,240 men ######....  B 980 men                    1x  || Menu  |  top strip
|                                                                   |
|                    the battlefield, full width                    |
|                                                                   |
+-----------+-------------------------------------+-----------------+
| minimap   | [1 Kn 12] [2 Ar 40] [3 Pk 30]       | Move   AtkMv    |
| camera    | one tile per selected unit: banner, | Stop   Hold     |
| box,      | men, strength bar; click = only it, | Line   Col      |
| pings     | Shift-click = drop it               | Merge  Charge   |
|           |                                     | Gate Retr Auto  |
+-----------+-------------------------------------+-----------------+
```

* Troop tiles use `Misc_bat`, the classic panel's own troop banners; the five battle
  buttons keep `misc_cty` frame 1's icons; plates are the `Panels.pl8` kit. Verbs with no
  icon are words in the game font, `L2.eng`'s where a group has them (rule 6). A dozen
  24 px glyphs later is optional, not needed.
* The group bar is the nine control groups as tabs above the tiles: largest troop's banner
  and men.
* Mocked as a static page with the real assets and shown before it is built (the
  `interface-designer` skill).

### Tier 4 — the view: bigger and zoomable

The owner allows other resolutions, and the 3× sharp plane (C259) already composes a second
scale over the 640 × 480 one. For a battle this is the largest single gain: armies deploy at
opposite ends of an 80-cell field, and a player sees 15 × 14 of it.

* **The battle canvas takes the window's size**, the HUD drawn on its own fixed-scale plane.
  At 1440p and 2× that is about 40 × 19 cells over a 120 px HUD, three and a half times
  today's view, with the same art.
* **Integer zoom on the wheel:** 1×, 2×, 3× on the field plane only. Crisp, nothing
  resampled; at 1× on 1080p the field shows 60 × 30 cells. No fractional zoom: 48 px pixel
  art shimmers.
* **Tactical map** (Tab, Total War's key): the whole 80 × 80 at about 6 px a cell, units as
  their banners, orders accepted. The original already orders from its 2 px overview
  (§15.8); this is that at a usable size.
* Whether it is fun: a battle here is lines, flanks, archers on high ground and the moat,
  not micro. A wider view rewards exactly that; 2× and 3× keep the close look.

## 5. Order of work

| phase | delivers | needs | size |
|---|---|---|---|
| P0 | the C-entry; the `BattleControls` pref; the modern key table; `BattleOp::Command` and group moves (one block, C437) in `l2-sim`, with codec, purity and determinism tests | — | small |
| P1 | Tier 1 rows 1–8 on today's 640 × 480 screen, the right column reused for unit tiles and verbs | P0 | medium |
| P2 | Tier 2 | P0 | medium |
| P3 | HUD mock, then built; Tier 1 row 9 | P1 | medium |
| P4 | the window-sized battle canvas, the HUD plane, zoom, the tactical map | P3's layout | large |
| P5 | rebinding in prefs; a lobby lock on the scheme; tooltips | P1 | small |

**P1 and P2 are the point:** after them the battle plays like a modern RTS on the old
screen. P1 does not wait for the HUD (`interface-does-not-block-features`).

## 6. Modern keys

SC2's key where SC2 has the verb; classic's where it does not collide.

| key | verb |
|---|---|
| right | move, or attack the enemy or burn the castle hut under the cursor (C442); a siege engine by any part of it (B399) |
| A, then left | attack-move, on the field or the minimap; the attack cursor shows while A is armed (#168) |
| right or Escape, while A is armed | cancel attack-move; nothing is sent, and the next Escape opens the quit box |
| left on the minimap, held | the view follows the pointer, shown by the original's chequered outline on the minimap; nothing is sent (#169, C307, C467) |
| S / H | stop / hold (classic's `H` is line; modern moves line to `L`) |
| L / C | line / column; `V` stays an alias for column |
| M | merge the selected units |
| G | charge, once |
| Shift + an order | queue it |
| Ctrl / Shift + 1–9; 1–9; twice | set / add / select / centre |
| F2 | the whole army |
| Space | pause; Backspace jumps to the last ping |
| + / − | speed, single player |
| arrows, middle-drag | pan (classic's arrows walk the debug figure; modern takes them) |
| Z | zoom the field out to 16-pixel cells and back, both schemes (C291, built) |
| wheel / Tab | zoom / tactical map (P4) |
| Alt | strength bars on every unit |

**A garrison stays in its castle (C458).** A garrison's archers or crossbowmen, most of the unit inside and ordered at
an enemy outside, go to the nearest place inside that reaches him, or form up where they are when none does. A
garrison's man sent from one place inside to another takes no route outside. A move or
attack-move at a castle cell no man can stand on, such as the wall's outer face, sends every chosen unit to the nearest
place inside, a hut aside (C442). An order to ground outside still takes them out.

### Selecting (issue 201)

| gesture | holds |
|---|---|
| left click a man | that man (one figure) |
| double click, or Ctrl + click, a man | every man of his kind in view |
| drag a box | the men standing in it |
| Shift + any of these | adds; Shift + click on a held man drops him |
| click an icon in the right column | that man alone |
| Ctrl + click an icon | every held man of his kind |
| Shift + either of those | drops them |
| left click the ground | nothing |

**The list in the game** (issue 205): Help ▸ *Battle controls*, a row a Modern battle alone has, opens
the main gestures and keys of §6, `screens/battle_keys.rs`. A key added there is added to the list.

lords2-hd's Modern scheme selects whole groups on a click and has no way to hold part of one.

## 7. Risks, and what this leaves alone

* **Balance.** The AI was tuned against classic hands: one unit at a time and no contact
  join. Attack-move and engage-on-contact make a player far stronger. Measure it with the
  fought-battle harness after P2. It is not a reason to hold back. **The battle AI is not
  changed here** (owner, 2026-11-01: it needs strengthening, later).
* **Multiplayer.** A modern seat can face a classic one with better tools. Recommended:
  allowed, and the host may lock one scheme for the room (P5).
* **The new ops change the ruleset version** (D-12), as they should; recorded games replay
  under the version that made them.
* **The 80-unit ceiling** (`docs/battle.md` §5.4) is under less pressure than in classic,
  which creates a unit with nearly every box.
* **Left alone:** combat, movement, the pathfinder, the battle AI, every classic arm, and the
  battle's rules: it starts paused, one charge, retreat is the autocalc (B76) unless B381 is fixed (C453), the drawbridge.

## 8. Open questions

* **Q270 — answered: Classic.** Classic is the default; Modern is a pref. Nothing switches it.
* **Q271 — answered: `sc2`, as recommended below.** What a modern unit does when an enemy comes at it.
  *Contact in the original* **[D]** (`docs/battle-ai.md` §4.2, `docs/battle.md` §7): a man's
  step into an enemy's cell (`Cell_TryEnter` 999). The two duel; a computer unit then charges
  whole (`BattleUnit_JoinMelee`), a player's does not, so only the men touching fight. Being
  shot is not contact: it marks the unit hit for 50 frames, read only by the AI.
  *StarCraft II*, as it plays: Move ignores enemies; an idle unit attacks what enters its
  acquire range and chases it, and goes after a shooter it cannot see; attack-move is idle
  behaviour while walking; Hold fights what is in reach and never moves.
  *Recommended (`sc2`)*: the stance is the last order. Move: the original's player
  behaviour. Idle, Stop, attack-move: engage when touched, when hit, or when an enemy is near
  (below), at the AI's own acquire radius (`Enemy_NearestUnit`: 8 cells foot, 9 melee); melee
  charges (`Order_ChargeNearest`), bows and crossbows shoot in weapon range and do not walk,
  and a struck archer or crossbowman fights hand to hand, then shoots again (C441);
  with no enemy picked by the player, each shoots the nearest, looking again before every shot (C452);
  a unit of archers and crossbowmen alone, pointed at one enemy by a right-click or `A` and a click: those in range
  stand and shoot him, and the others walk until they are in range (C459);
  the unit stops and reforms when no enemy is left within that radius ([I] ours: a charged AI
  unit's chase has no range limit, `Melee_ChooseChaseTarget`). With no attack-move point, its
  siege engines stay at their work through that reform (`[I]` ours, C384).
  Hold: the original's player behaviour, standing. Built `[I]` (C373): under every stance a man at rest strikes an enemy man
  beside him, where the original's idle man waits to be struck `[V]`. Alternatives: `touch` (a touch alone pulls the unit in), `no`.

  *Near, for a melee unit* (`[I]` ours, C430): any one enemy man within those 8 or 9 cells of one of the unit's men, whom a
  walk of at most twice as many steps, round any fire (C442), reaches, one standing on a wall included. `Enemy_NearestUnit(unit, 8|9, 3)` measures between the units' centres,
  passes over a unit of fewer than 3 figures, and looks through walls and water `[V]`. Bows keep the centres and count
  a unit of one.

## 9. Built so far (branch `agent/battle-controls`)

* **P0, P2 sim** — `l2-sim` `runner/modern.rs`: `BattleRunner::command` (Move, AttackMove, Stop, Hold,
  Line, Column, Merge; Shift-queue of 8; group moves in one block, C437), the engaging stance
  (`modern_sweep` after `Battle_UpdateAllUnits`; `BattleUnit_JoinMelee` without the `human` skip for a
  Modern realm's engaging unit), `Modern` in the runner's save and digest. Empty until a seat commands,
  so a Classic frame is untouched. `BattleOp::Command` and its codec in `l2-game`.
* **P1 core** — `methods/modern.rs`, `modern_keys.rs`: left selects men (§6 *Selecting*; F2 the
  army), right commands (move, or attack the enemy under the
  pointer), minimap left looks and right commands, SC2 control groups (Ctrl/Shift+N, N, N N), the §6
  command keys, orders while paused, arrows pan, `+`/`-` speed (single player). Selection is
  `LiveBattle::sel`, men; `figure.selected` is never written. The right column shows one icon per
  held man, ordered by troop type and then unit, with his strength marker (issue 205). All 80
  men a battle can have get one. Past 12 the 45 x 50 plate shrinks in its own proportions, in
  five steps down to 18 x 20 (`ICONS`, `view/icons.rs`); past 20 no number is drawn (the original's
  numbers stop at 18, `FUN_004239D5` [V]) and the weapon fills the room over the marker.
* **Not built:** pixel-smooth scroll and middle-drag pan, F5-F8 saved views, queued-waypoint drawing,
  Backspace ping jump (P3), hover text, `docs/arms.json` records for the `ours/modern-*` arms, Shift+digit
  on a non-US layout (the window reports the shifted glyph; rebinding is P5), `A` while Shift is
  held as a queue modifier for hotkeys other than click.
* **Unknown:** the bow trigger radius is `range - 2` of the unit's first man (`closing.rs`), measured
  centre to centre, so a deep archer block may have its back rank out of range and idle; balance
  against the AI is unmeasured (§7).
