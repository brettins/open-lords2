# The battle simulation

The real-time tactical battle in `Lords2.exe`: the structures, where they live
damage, movement and orders are computed.

This is the first document about game *rules*, not a file format, and rules are
much harder to validate — no end-offset invariant to close. Read the status
legend as a real claim about evidence:

* **[V] verified** — read directly out of the binary and cross-checked against a second,
  independent source: the game's own debug labels, an exact invariant over the shipped
  data, a `L2.eng` string, or a statement in the printed manual.
* **[D] decompiler-only** — a straightforward reading of decompiled C with no second
  source. Almost certainly right about *what the code does*; the *name* may be wrong.
* **[I] inferred** — consistent with everything measured, not proven.

`docs/decisions.md` C3 is the failure mode to avoid: three functions matched three
storage modes, the numbers lined up. Nothing below is asserted
because it "makes sense".

Addresses are from the GOG Windows build (1,031,680 bytes, `ImageBase 0x400000`, no
ASLR), and every name used here is in [`symbols.json`](symbols.json) and applied to the
Ghidra database.

---

## 0. The headline

**A battle is two arrays of 80 records at fixed addresses.**

| | Address | Stride | Count | What it is |
|---|---|---|---|---|
| **units** | `0x00566520` | `0x34` | 1 … 80 | what the player selects, orders and sees a banner for |
| **figures** | `0x00554480` | `0x1B0` | 1 … 80 | the drawn men; each stands for `g_menPerFigure` real soldiers |
| battlefield | `0x005440E0` | `8` | 80 × 80 | one cell |
| missiles | `0x0057A100` | `0x4C` | 1 … 100 | arrows, bolts, catapult shot and its debris, burning cells, boiling oil — classes 1, 2, 3, 4, 5 and 7 |

**[V]** All four counts are loop bounds in the binary: `BattleMen_ClearAll` and
`BattleUnits_ClearAll` both run `for (i = 1; i < 0x51; i++)`, `Missile_UpdateAll` runs
`i < 0x65`
`Battlefield_BuildFromSkr` fills. Index 0 is never used in any of them; it is the "none"
value, and a zero owner byte marks a free slot.

No allocation and no dynamic sizing anywhere in the battle. **An army that needs
more than the free slots is silently truncated** — `BattleMan_Create` returns 0
caller breaks out of its loop. §5.4 shows this happens in shipped data.

### The single best piece of evidence in this whole subsystem

`BattleDebug_Panel` (`0x00424992`) is the **developers' own debug overlay**, still in the
retail binary. It prints figure and unit fields next to their original labels:

```
FIGURE  map x  map y  tg x  tg y  routed  hold it  state  on route  hits  walking
        barred  target  dirc  delay  dly state  targeted  selected  selctd seen
        polar dirc  mov straff
GROUP   re targ  map x  map y  targ x  targ y  orders  firing
```

Every field name in §1 and §2 marked **[V]** comes from that panel. It is as close to an
original symbol table as this binary offers, and it is why `+0x19A` is called *hits* and
not "damage accumulator", and why `+0x18` is *dirc*.

It also killed one plausible-but-wrong story. `routed` (`+0x166`) sits next to `on route`
(`+0x164`), and "routed" in a battle game reads as *morale broken*. It is not: both fields
are only touched by the mover, and `+0x166` is incremented every time the figure has
to ask the pathfinder for a new **route**. See §8.3.

---

## 1. The battle unit — `g_battleUnits`, `0x00566520`, stride `0x34`

A unit is the thing the player clicks: one banner, one order, one formation. It owns a
contiguous *range* of figure indices.

| Off | Type | Name | Ev | Meaning |
|---|---|---|---|---|
| `+0x00` | u8 | owner | [V] | player index. **0 means the slot is free** — this is the allocation test in `BattleUnit_Alloc`. |
| `+0x01` | u8 | humanControlled | [V] | copied from realm record `+0x05`. When set, `Battle_UpdateAllUnits` skips the unit's order handler entirely, so this is "a person is driving this unit". |
| `+0x02` | u8 | figureCount | [V] | number of figures created, counted up in `BattleUnit_Create`. |
| `+0x03` | u8 | side | [V] | **0 or 4**, not 0/1. See §4.3. |
| `+0x04` | i16 | firstFigure | [V] | lowest figure index belonging to this unit. |
| `+0x06` | i16 | lastFigure | [V] | highest. Every sweep over a unit's men is `for (i = first; i <= last; i++)` plus a check that the figure's `+0x178` points back here. |
| `+0x08` | u8 | category | [V] | 1 missile, 2 peasants/pikemen, 3 macemen/swordsmen, 4 knights, 5 catapult, 6 tower, 7 ram, 8 oil, 9/10 siege-defender specials. Selects the order handler. Recomputed by `BattleUnit_Classify`. |
| `+0x0F` | u8 | firing | [V] | set to 120 when a figure of this unit **looses a missile** — its only three writers are `BattleMan_FireMissile`, `BattleMan_StateCloseToAttack` and `BattleMan_StateEngineFire`, all before their `Missile_Spawn`; no melee site writes it. Counts down once per `BattleUnits_RebuildFromFigures`, and is forced to 0 there while `+0x2D` is set. |
| `+0x14` | i16 | reTarg | [V] | re-target countdown, decremented once per frame; at zero it is reset to 500. Initialised to 20, set to 50 when engaged. |
| `+0x1A` | i16 | orders | [V] | order state within the category handler. |
| `+0x1E` `+0x20` | i16 | map x, map y | [V] | the unit's own position: the centre of the bounding box of its live figures (`BattleUnit_Recentre`). |
| `+0x22` `+0x24` | i16 | targ x, targ y | [V] | ordered destination. |
| `+0x26` `+0x28` | i16 | dest2 x, dest2 y | [V] | where the unit was raised (`BattleUnit_Create`, `00480000.c:282-284`); the rams go back there, `Order_ToSecondTarget` `0x0048B546`. |
| `+0x2C` | u8 | orderedTarget | [V] | index of an enemy **figure** the player told this unit's bows to shoot (`BattleUnit_Order`, `00470000.c:4376`). Dropped when his owner is 0 (`00480000.c:1447`, `00490000.c:2068`), when nobody is in range (`00480000.c:1463`), or when side 0 is ordered to burn a wood (`00470000.c:4361`). |
| `+0x30` | i32 | targetCell | [D] | destination as a battlefield cell byte offset, `(y*80 + x)*8`. |

`+0x2D` **the shots are not landing** [V]: `Missile_Step` (`0x00492C8B`) writes 200 when a shot
is stopped by terrain (`00490000.c:1247`, `:1253`), 1 when it runs out of range (`:1264`) and 0
when it hits a man (`:1353`). Its one reader is `BattleUnits_RebuildFromFigures`
(`00480000.c:3529-3532`), which counts it down and, while it is set, **forces `+0x0F` to 0** — so
a missile unit whose shots are blocked is free to step away from its attacker even while it shoots.

Unnamed and untraced: `+0x09`, `+0x0D`, `+0x0E`, `+0x10`, `+0x13`.

---

## 2. The battle figure — `g_battleMen`, `0x00554480`, stride `0x1B0`

A figure is one animated man on screen. It represents `g_menPerFigure` real soldiers
(§5.1), and it carries a `men` counter that ticks down as they die. When that counter
reaches zero the figure enters the dead state and is removed.

### 2.1 Identity and position

| Off | Type | Name | Ev | Meaning |
|---|---|---|---|---|
| `+0x09` | u8 | selected | [V] | debug-panel label. |
| `+0x0A` | u8 | selctd seen | [V] | debug-panel label. |
| `+0x0B` | u8 | fidget tick | [V] | counts up once per frame in `Anim_StandA2`. |
| `+0x0C` | u8 | fidget period | [V] | seeded once in `BattleMan_Create` as `((index*9 + x*16) & 0x3F) + 0xB4`, so 180 … 243. **This is not an animation phase** — §13.8 was right that the handlers step `+0x0E` instead, and this is what `+0x0C` is for: when `+0x0B` passes it, `Anim_StandA2` resets `+0x0B` and turns `facingDrawn` one step, left on an even map x and right on an odd one. A standing figure shifts its feet every 180–243 frames and no two neighbours do it together. One writer, two readers (`Anim_StandA2` and `Anim_StandA3`). |
| `+0x12` | u8 | troopType | [V] | 0 … 10, the `TROOPS*.ENG` column order: peasant, crossbowman, maceman, swordsman, pikeman, archer, knight, catapult, siege tower, ram, oil. |
| `+0x13` | u8 | ownerIsHuman | [I] | 1 when the owning realm's byte `+0x05` is set. Same source as unit `+0x01`. **This byte changes the damage this figure takes** — §6.2. |
| `+0x14` | u8 | mercenary | [D] | set for the mercenary contingent of an army. |
| `+0x18` | u8 | **dirc** | [V] | facing, 0 … 7. **0 = N (−y), 1 NE, 2 E (+x), 3 SE, 4 S, 5 SW, 6 W, 7 NW** |
| `+0x1C` | i32 | cellOffset | [V] | `(y*80 + x) * 8`, kept in step with x and y. |
| `+0x20` `+0x22` | i16 | **map x**, **map y** | [V] | cell coordinates. |
| `+0x24` `+0x26` | i16 | **tg x**, **tg y** | [V] | where this figure is walking to. |
| `+0x28` `+0x2A` | i16 | **aim x**, **aim y** | [V] | the figure's own aim point. **Corrected:** this row used to say "filled from unit `+0x26`/`+0x28`". It is not. Once `g_battleMen` and `g_battleUnits` were given struct types (`docs/records.json`), the whole corpus could be searched for writers, and there is exactly one non-zero writer — `FUN_004843bc`, the ranged-figure handler, copying the unit's `+0x16`/`+0x18`, which is the aim point §7 of `docs/battle-ai.md` already described. The three other writers only zero it. |
| `+0x2C` | u8 | owner | [V] | player index; **0 means the slot is free**. |
| `+0x2E` | u8 | — | [D] | 0 for side 4, 1 for side 0. |
| `+0x17A` | u8 | side | [V] | 0 or 4, copied from the unit. |
| `+0x178` | i16 | unit | [V] | owning unit index. |

### 2.2 State and animation

| Off | Type | Name | Ev | Meaning |
|---|---|---|---|---|
| `+0x2F` | u8 | **dly state** | [V] | the state to return to after a delay. |
| `+0x30` | u8 | **delay** | [V] | debug-panel label. |
| `+0x31` | i8 | **state** | [V] | 0 … 17, index into `g_manStateTable` (`0x004D9170`). **All eighteen slots are now named — §14.2.** Initialised to 5 for troop types 0–6 and 11 for 7–10. The bound is the game's own: every one of the eleven per-troop tick handlers tests `state < 0 || state > 0x11` and calls `BattleMan_Destroy` outside it. |
| `+0x32` | i8 | **walking** | [V] | sub-cell progress; +2 per step, a cell is crossed at 17. |
| `+0x33` | i8 | — | [D] | tick counter against the move delay. |
| `+0x34` | u8 | — | [D] | bit 0 "ready to leave this cell", bit 1 "was interrupted". |
| `+0x35` | u8 | — | [D] | per-frame scratch, cleared at the top of every sweep. |
| `+0x18A` | u8 | animSet | [D] | 0 … 4 by troop type; also picks the melee exchange length (§6.1). |
| `+0x18B` | u8 | recovery | [V] | ticks between blows this figure can absorb. **This is the melee defence.** §6.1. |
| `+0x189` | u8 | moveDelay | [V] | ticks per movement sub-step. §7. |
| `+0x1A8` | i32 | — | [D] | age in frames. |

### 2.3 Combat

| Off | Type | Name | Ev | Meaning |
|---|---|---|---|---|
| `+0x172` | u8 | armour | [V] | subtracted from **missile** damage only. Rewritten every tick from the troop type, so it is a constant per type, not per figure. §6.2. |
| `+0x174` | u8 | **target** | [V] | figure index this one is shooting at. |
| `+0x175` | u8 | **targeted** | [V] | countdown while somebody is shooting at this figure. |
| `+0x17B` | i8 | — | [D] | melee recovery counter; the attacker decrements it, and a blow lands when it reaches 0. |
| `+0x17E` | u8 | opponent | [D] | the other figure in a melee duel. |
| `+0x180` | i16 | — | [D] | reload / swing timer. |
| `+0x182` | u8 | **firing** | [V] | 0x78 beside each of the three unit-level writes — `BattleMan_FireMissile` `00480000.c:1478`, `BattleMan_StateEngineFire` `:1837`, `BattleMan_StateCloseToAttack` `:2053` — and counted down by `Battle_UpdateAllMen` (`0x004822ED`, `:896-897`), which is its only other reference. The figure-level twin of unit `+0x0F`, and unlike that one it has no reader. `Figure::firing`. |
| `+0x183` | u8 | engaged | [V] | set by state 17 while it walks to close the range and cleared as it looses; set by `Missile_Step` on the shooter when a blocked shot is given up or a shot runs out of range. Read by state 17 to hold an AI unit's reform, and by `BattleMan_StateEngineFire`. §14.2a. |
| `+0x184` | i8 | exchange | [D] | ticks left holding the attacker role in a duel. |
| `+0x185` | u8 | role | [D] | 1 = attacker this exchange, 2 = defender. |
| `+0x18C` | u8 | blowUsed | [D] | set once the heavy-blow bonus has been spent. |
| `+0x194` | u8 | isSiegeEngine | [V] | 1 for troop types 7, 8, 9 — **not 10**. `BattleUnit_Create` writes it as `6 < troopType && troopType < 10`, beside the call that stamps `0x80` on the engine's 3 × 3. |
| `+0x197` | u8 | band | [V] | strength band 0 … 3 from the men left (§5.3). Scales melee attack and missile damage. |
| `+0x198` | i16 | heavyBlow | [V] | extra hits landed **once per figure for the whole battle** (§6.1): maceman 300, knight 200, swordsman 100, everyone else 0. |
| `+0x19A` | i16 | **hits** | [V] | accumulated damage. **100 hits kills one man** (160 for a siege engine). |
| `+0x19C` | i16 | meleeAttack | [V] | hits per blow, from `g_meleeAttackTable[type][band]`. |
| `+0x19E` | i16 | missileDamage | [V] | hits per hit, from `g_missileStats[class][3]`. |
| `+0x1A0` | i16 | men | [V] | real soldiers still alive in this figure. |
| `+0x1A2` | i16 | menLastFrame | [D] | previous value, for the UI. |
| `+0x16A` | u8 | weaponClass | [V] | 0 melee, 1 bow, 2 crossbow, 3 catapult. |
| `+0x16B` | i8 | reloadTicks | [V] | `g_missileStats[class][1]`. |
| `+0x16C` | u8 | missileSubSteps | [V] | `g_missileStats[class][2]`, always 4. |
| `+0x16E` | i16 | missileSprite | [V] | `g_missileStats[class][4]` — **0 bow, 8 crossbow, 16 catapult** |
| `+0x170` | i16 | range | [V] | `g_missileStats[class][0]`, in **eighths of a cell** — every consumer computes `range >> 3`. |

### 2.4 Movement and routing

| Off | Type | Name | Ev | Meaning |
|---|---|---|---|---|
| `+0x164` | u8 | **on route** | [V] | 1 while the figure is following a stored path. |
| `+0x165` | u8 | **hold it** | [V] | ticks to wait before asking the pathfinder again; set to 64 after each attempt. |
| `+0x166` | i16 | **routed** | [V] | how many times this figure has been **re-routed**. Not morale — §8.3. |
| `+0x168` | u8 | **polar dirc** | [V] | facing chosen when knocked back or thrown. |
| `+0x176` | u8 | **barred** | [V] | consecutive pathfinding failures; at 4 the figure stops trying. |
| `+0x36` | i16 | pathLength | [D] | waypoints left. |
| `+0x38…` | u8×2 | path | [D] | up to 150 `(x, y)` waypoint pairs, consumed from the end. |
| `+0x1A4` | i16 | **mov straff** | [V] | set when the figure attacks without closing. |

---

## 3. The battlefield cell — `g_battlefield`, `0x005440E0`, 8 bytes, index `(y*80 + x)*8`

The record is typed as `BattleCell` in [`docs/records.json`](records.json) and applied to the
Ghidra database before every corpus rebuild, so the decompiled corpus reads
`g_battlefield[y * 0x50 + x].surface` and `(&g_battlefield[0].figure)[cellOffset]` rather
than a synthetic global per plane. All eight bytes are named, and `RecordProbe` finds all
566 references to it in the binary are one byte wide but two, and those two are
`PUSH 0x5440e0` — the array's own address, not a read of a cell. The 80 × 80 × 8 shape is confirmed from the game's
own side: both callers of the isometric grid renderer pass
`FUN_004bc020(bank, bank2, g_battlefield, 0x50, 0x50, 8, 0, …)`.

| Off | Ev | Meaning |
|---|---|---|
| `+0` | [V] | terrain id (`skr.md`'s "Lords2 id" column: 1 open, 3 rocks, 4 hills, 6 unused, 7/8/9 bridge parts, 11 water, 12 woodland, 13 the `0x15` lines). |
| `+1` | [V] | flags. **`0x10` and `0x80` make the cell impassable** — `Cell_TryEnter` rejects `flags & 0x90`. `0x40` blocks everyone too; `0x20` blocks side ≠ 0 only and makes the figure wait, not reroute. |
| `+2` | [D] | further flags; bits `0x1C` are cleared and rewritten per cell during the build. |
| `+3` | [D] | graphic index. |
| `+4` | [V] | **elevation**. Governs missile damage (§6.2) and blocks movement between cells more than 1 apart (§7). |
| `+5` | [V] | index of the figure standing here, 0 for none. |
| `+6` | [V] | head of the linked list of missiles in this cell. |
| `+7` | [V] | surface type. **Every value is now traced from its writers — §3.2.** In one line: 1 the open field, 2 the moat, 3 ground beside the castle, **4 the rampart walk**, **5 the bailey and what a smashed wall joins**, 6 the keep, 7 the bridge, **8 an intact wall**, **9 a wall a catapult brought down**, 0x0B a raised drawbridge, **10 burning**, 15 woodland, **0x10 a wood catching and 0x11 a wood burning** — this row said *"10 and 17"*, and 17 is 0x11 — and **0 what a burnt wood leaves** (§17). |

**[V] `Battlefield_BuildFromSkr` never writes byte `+4`.** On a `.skr` battlefield every
cell is at elevation 0, so the elevation rules in §6.2 and §7 are inert there. Elevation
must come from the two other builders, `Battlefield_BuildRandom` (`0x0047AAA3`) and
`Battlefield_BuildCastle` (`0x0047C4BA`), which also write this array.

**Both of those builders are now traced.** They were opaque because every access to this
array was a synthetic global; giving the record a struct type (`BattleCell` in
`docs/records.json`) made them read. Two corrections follow, and they matter for anyone
implementing against the table above.

### 3.0 The `terrain` column above is a translation's output, and it is incomplete  **[V]**

`Battlefield_BuildRandom` reads a byte per cell out of `batfield.pl8`'s raster and
*translates* it into the runtime `terrain` id:

| source byte | → terrain | | source byte | → terrain |
|---:|---:|---|---:|---:|
| `0` | 1 | | `0x0F` | **0x1E** |
| `2` | 4 | | `0x10` | 7 |
| `4` | **0x14** | | `0x12` | 8 |
| `7` | **0x28** | | `0x14` | 9 |
| `8` | **0x29** | | `0x15` | 0x0D |
| `9` | 0x0B | | `0x20…0x3F` | 3, `frame` = source, `flags \|= 0x10` |
| `0x0A` | 0x0C | | `0x50…0x5F` | **6**, `frame` = source + 0x2C, `flags \|= 0x10` |
| | | | anything else | passed through **verbatim** |

Three things the §3 table gets wrong as a result:

* **`6` is not "unused".** It is written for every source byte in `0x50…0x5F` — sixteen
  variants of an impassable object, distinguished by the frame.
* **`0x14`, `0x1E`, `0x28` and `0x29` are live ids that the table does not list at all.**
  The sweep immediately after the translation pairs a `0x14` with the cell one row south
  (`+0x280`) and a `0x28` with a `0x29` at `+8`, `+0x10` or `+0x18` — they are multi-cell
  structures, matched the way the campaign map's 2×2 blocks are.
* The pass-through case means the id space is **open**: a source byte outside every arm
  lands in `terrain` unchanged.

`Battlefield_BuildCastle` uses the byte differently again: its first sweep writes `terrain`
= 11 (water — the moat) where the source byte is `0xEE` and 1 (open) everywhere else, so on
a castle battlefield `terrain` only holds those two values
the other planes.

### 3.0.1 Byte `+4` is escape-encoded during a castle build  **[V]**

`Battlefield_BuildCastle` seeds `elevation` from a 256-entry, 2-byte-per-frame table —
`0x004D7D80`, or `0x004D7B80` when the other tile set is selected — indexed by the cell's
own frame byte. The table's **second** byte is the passability flag: zero sets `flags |= 0x10`.

The first byte is *not* always a height. Values 5…12 are structure codes
consumes each one immediately, replacing it with a real elevation and writing `surface` and
`flags` as it goes:

| code | `surface` ← | `elevation` ← | `flags` |
|---:|---:|---:|---|
| 5 | — | 3 | `= 0`, then `\| 0x04` |
| 6 | 6 | 1, or 4 on the other tile set | `= 0`, `\| 0x08`; `flags2 \| 0x80` |
| 7 | 7 (bridge) | 2 | — |
| 8 | 8 | 1 | `= 0`, `\| 0x20`, `\| 0x04` |
| 9 | 0x0B | 0 | `= 0`, `\| 0x40` |
| 10 | 0x0E | 0 | `\| 0x04` |
| 11 | — | 1 | `= 0`, `\| 0x04` |
| 12 | — | 2 | `= 0`, `\| 0x04` |

So `+4` is only an elevation once the build has finished, the `surface` values `8`, `0x0B`
and `0x0E` are written here and appear nowhere in §3's list, and `flags` bits `0x04` and
`0x08` — undocumented above — are set on six of the eight codes. Each code also records a
landmark: code 6 remembers the first such cell in `DAT_00553274` (offset by one row for a
human attacker), code 8 the first in `DAT_00553EE4` and the fifth in `DAT_0053E9D4`.

### 3.2 The surface byte, end to end — and two of its values were the wrong way round  **[V]**

Byte `+7` was the last plane nobody had enumerated, and `crates/l2-sim` carried a reading of it
that was inverted. Settling it needed an exhaustive search for **writers**, of which there are 36,
and they fall into three groups: `Battlefield_BuildCastle`'s structure codes (§3.0.1), a **flood
classifier** that runs immediately afterwards

**The classifier had not been read at all.** `Battlefield_ClassifySurfaces` is the last thing
but three that `Battlefield_BuildCastle` calls, and it is six flood fills in a fixed order,
each looping until nothing changes:

| # | function | fills | from |
|---|---|---|---|
| 1 | `Battlefield_ClassifyKeep` | **6** | a cell of surface `0x0E`, or surface 0 above elevation 3, next to a 6 |
| 2 | `Battlefield_ClassifyBailey` | **5** | any remaining `0x0E`; and surface 0 below elevation 2 next to the keep's `0x08` door, the bridge, or another 5 |
| 3 | `Battlefield_ClassifyRampartWalk` | **4** | surface 0 at non-zero elevation next to a 5 or a 4 |
| 4 | `Battlefield_ClassifyOutsideGround` | **3** | surface 0 at elevation 0 next to a 4 or a 3, eight-way |
| 5 | `Battlefield_ClassifyField` | **1** | seeded at cells `(0,0)` and `(0,79)` and flooded outward |
| 6 | `Battlefield_ClassifyLeftovers` | 3 or 6 | whatever is left, by its neighbour |

So the surfaces are **concentric zones**, numbered inward

| surface | what it is |
|---:|---|
| 1 | the open field |
| 2 | the moat |
| 3 | ground-level ground beside the castle |
| **4** | **the rampart walk** — the raised castle ground `Siege_FindCellSurface4` hunts |
| **5** | **the bailey**, and what `Wall_Smash` leaves where it opens a wall |
| 6 | the keep |
| 7 | the bridge |
| **8** | **an intact, breakable wall** — the cell that carries flag `0x20` |
| **9** | **a wall cell a catapult brought down** — `Wall_Collapse`, flags 2, elevation 0 |
| 0x0B | a **raised** drawbridge — the cell that carries flag `0x40` |
| 0x0E | the classifier's placeholder; nothing survives pass 2 |
| 10 | burning — boiling oil and a bridge (§17.1) |
| 0x10, 0x11 | a wood catching, and a wood burning (§17.5) |

Three readings are decisive and each is a single unambiguous site:

* `BattleMan_StateAttackWall` keeps swinging while `Cell_NeighbourHasSurface(x, y−1, off, **8**)`
  or its two siblings (`x±1`, `y−1`) find a wall, and drops back to `dly state` when none is left.
  All three pass the man's own `off`, so they read his own four neighbours; `x` and `y` only clip
  at the field's edge (C335). **8 is the standing wall.**
* `FUN_0047DFE0` writes `surface = **9**`, `flags = 2`, `elevation = 0`. **A collapsed wall is 9.**
* **Nothing anywhere writes surface 4 outside the classifier**, so 4 cannot be *"what a breach
  leaves behind"*, which is what `crates/l2-sim` called it. `docs/decisions.md` `C99`.

And one consequence worth carrying, because it makes §14.3's two thresholds stop looking
arbitrary: the accumulator test is *the attacker is standing on a 5*, and 5 is **the inside**. A
besieger still outside chews the gate at 20,000; one who is already through a breach — which
`Wall_Smash` has joined to the bailey by writing 5 over it — chews the next wall at 5,000. That is
what makes a breach spread.

### 3.1 This settles two open questions in `skr.md`

**`0x10` on byte `+1` means impassable.** `skr.md` records the bit as set from terrain but
does not say what it does. `Cell_TryEnter` is the consumer
get it are `0x02` (hills), `0x09` (water), `0x15`, `0x20` (rocks) and `0x50`. **[V]**

So **`0x02` is an obstacle, not high ground.** `skr.md` reads it as "**[I]** hills / high
ground"; the elevation byte is never written from `.skr` terrain
set is the impassability flag. And **`0x15`, listed as unidentified, is impassable** —
consistent with a fence or palisade, drawn from the woodland sprite bank at a lower index
range and, unlike woodland, not marked as woodland on byte `+7`. **[V]** for impassable,
**[I]** for the interpretation.

---

## 4. Bringing a battle up

```
Battle_Start                 0x004778A0
├── Battlefield_BuildRandom / Battlefield_BuildFromSkr / Battlefield_BuildCastle
├── Battle_InitArmies        0x0047EFEE
│   ├── size class from the two armies                      §5.1
│   ├── BattleMen_ClearAll / BattleUnits_ClearAll
│   └── Battle_RaiseSide  (×2)                              §5.2
└── the first update passes
```

### 4.1 The two armies

**[V]** `g_battleArmyA` (`0x00568210`) and `g_battleArmyB` (`0x00568218`) are indices into
the **campaign unit array** `g_units` (`0x0052F0B0`, stride `0x1A4`). Two fields of that
record drive the battle:

| Off | Meaning |
|---|---|
| `+0x168` | i32, total men over troop types 0 … 6 |
| `+0x16C + t*2` | u16 × 11, the troop counts, in `TROOPS*.ENG` column order |
| `+0x195`, `+0x196`, `+0x197` | a mercenary contingent: troop type, count, present flag |

**[V]** This is the same `+0x16C` offset the prior art reports for the campaign strategic
resolver
three independent sources agreeing on the column order.

### 4.2 Autocalc strength is not the battle

`Battle_InitArmies` also computes `sum(count[t] * g_troopStrengthWeight[t])` for each side.
`g_troopStrengthWeight` (`0x004D4B98`) is eleven ints. The seven men types:

```
peasant 2   crossbowman 16   maceman 8   swordsman 13
pikeman 9   archer 13        knight 22
```

The other four are the engines, 100, 100, 100 and 150, which `Skirmish_FillArmies` (`0x0042BF46`) counts `[V]`.

**[V]** — and independently published by a third-party decompile of the same binary, which
gives the identical seven values at the identical address. But **it is used only for the
"is one side outnumbered by more than a third" flag.** No
part of the real-time simulation reads it. Anyone tuning battle balance from this table
would be tuning the wrong thing.

### 4.3 Sides are 0 and 4, and side 0 is the `0x04` marker

**[V]** `Battle_InitArmies` raises army A with `side = 4` and army B with `side = 0`.
`Deploy_SlotForUnit` then reads the deployment slots as
`0x00553150 + unitOrdinal*8 + (side != 0) * 0x60`, and `skr.md` establishes that
`0x00553150` is filled from the `0x04` marker and `0x005531B0` from the `0x0F` marker.

> **Side 0 deploys at the `0x04` marker (the editor's blank map puts it at y = 20); side 4
> deploys at the `0x0F` marker (y = 60).**

`BattleUnit_OrderToEnemyEnd` looks like a contradiction — it sends side 0 to the `0x0F`
marker's centre — until you notice it is the order that sends a unit to the *enemy's* end
of the field. `0x0048B43C` confirms the geometry independently: it moves side 0 to
`homeY + 10` and side 4 to `homeY − 10`, so side 0 starts at low y and advances down the
field. **[V]**

Which side is the *attacker* is a separate question and is **not settled here**. The one
piece of evidence: in a siege, army B (side 0) is the side raised by
`Battle_RaiseSideSiege`, the castle-aware path — so army B is the defender. **[I]**

#### A save taken during a battle names the frame it is being fought on

**[V]** The *n*-th unit of a side is created standing on that side's *n*-th deploy marker,
so unit `+0x04` (firstFigure) resolved through figure `+0x20`/`+0x22` is a marker cell of
the `batfield.pl8` frame. `g_battleUnits` (block 9) and `g_battleMen` (block 7) are both
saved, so a save taken with a battle up carries seven or so of those cells — and in
`noorders-start.sav` **exactly one of the 48 frames carries all seven**, frame 17. The
playlist cursor `DAT_005653F8` *is* saved (block 56, beside the playlist, block 178, and the
engagement budgets `DAT_00553080`, block 191) [V] `g_saveBlocks` 0x004DE960; the frame is
`playlist[cursor - 1]`.
`g_battleApproachLane` (`0x0056D6B0`) and `g_battleRallyGroup` (`0x0053F654`) *are* saved,
as their own 4-byte blocks (92 and 93): that save holds 3 and 1.
`crates/l2-game/tests/seam/no_orders_field.rs` does the search and fights the result.

### 4.4 Where a skirmish army comes from

**[V]** `Skirmish_Setup` sets army A = campaign unit 1 and army B = unit 2, loads
`BATTLES.ENG`
`g_troopsTable` into each. It does **not** read the `.skr` army table on this path;
`Skr_ReadMap` reads only the 6,400-byte terrain layer.

### 4.4a The third battle mode is the **custom battle**, and its flag is `DAT_0057A0F0`

**[V]** The six films `bat_win5/6`, `bat_los5/6`, `cas_win3` and
`cas_los3` hang off one branch. `Battle_CheckOutcome` (`0x00477DFC`) picks
between **two name tables** of 16-byte slots indexed `(g_battleOutcome * 4 +
DAT_0053F084) * 0x10`: `s_bat_win1_smk` (`0x004D9278`) when `DAT_0057A0F0` is 0 and
`s_bat_win5_smk` (`0x004D93F8`) when it is not. `DAT_0057A0F0` is set to 1 by
`Skirmish_Setup` (`0x0042B7F7`) and `FUN_0042B919` and cleared everywhere a campaign
starts, so **the mode is the stand-alone custom battle**, not a third kind of fight:
`NetCmd_Write_56` (`0x004463D9`) calls its 121-byte payload *"the whole custom-battle
definition"*, and `Skirmish_Setup`'s three front-end callers are `FUN_00433155`,
`FUN_0043338E` and `FUN_00433551`. The same flag is read in three other places on the way
in and out: it takes the `.skr` terrain (`Battlefield_BuildFromSkr` when `DAT_0053E91C`
is 3), it bypasses the `g_siegeCount < 2` gate on the outcome film, and it suppresses the
campaign-map tip ladder at `g_screenId == 0` with `g_battlePhase == 2`. Our skirmish is this
mode, and `movie::battle_films` picks between the two tables (C358).

---

## 5. Raising an army: size class, units and figures

### 5.1 How many men one drawn figure represents

```
scale     = Table_Lookup((totalA + totalB) / 76, g_siegeScaleLadder, 1024)
sizeClass = Table_Lookup(totalA + totalB + scale * siegeEngines, g_sizeClassLadder, 8)
menPerFigure = g_menPerFigureTable[sizeClass]
```

**[V]** `g_menPerFigureTable` (`0x004D9658`) is `4, 8, 16, 32, 64, 128, 256, 512, 1024`
and `g_sizeClassLadder` (`0x004D95D8`) breaks at total men of
`305, 609, 1217, 2433, 4865, 9729, 19457, 38913`.

This is the mechanism the manual describes without numbers: *"in one battle, a unit may be
four men, in another it may be 16."* The smallest figure is exactly four men. **[V]**

**[V]** Each side then gets a finer scale if it would otherwise be nearly invisible: if
`sideTotal / menPerFigure < 9` and `menPerFigure > 7`, it is reduced to the next power of
two down (4, 8, 16, 32 or 64).

### 5.2 Splitting into units and figures

`Battle_RaiseSide` walks the eleven troop types in `g_raiseOrder` (`0x004D9870`) —
**ram, oil, knight, sword, mace, pike, crossbow, archer, peasant, tower, catapult** — and
for each cuts the men into units of at most `maxFigures[t] * menPerFigure`:

```
for t in g_raiseOrder:
    men = count[t]
    if t > 6: men *= menPerFigure          # one engine = one figure
    while men > 0:
        make a unit of min(men, maxFigures[t] * menPerFigure)
        men -= that
```

`BattleUnit_Create` then makes `ceil(unitMen / menPerFigure)` figures, laid out in a
rectangle `ceil(figures / maxPerRow)` deep, and gives the last figure the remainder rather
than a full complement. Formation offsets are `Formation_OffsetX` / `Formation_OffsetY`:
column `i / rows`, row `i % rows`, times the troop's cell footprint, with the row offset
negated for side 0 so the two armies face each other. **[V]**

The siege defender uses `Battle_RaiseSideSiege` instead: eight troop types from
`g_raiseOrderSiege` with no catapults, towers or rams, and archers and crossbowmen capped
at three figures per unit, the band included. `Battle_InitArmies` (`00470000.c:6556-6561`) calls it
for army B, side 0, whenever `g_battleIsSiege`. Each unit is placed by `Deploy_SlotForUnitSiege`
(`0x004816F9`): peasants and knights at garrison slot 8, foot at 4, the first missile unit at
1 and the rest at 0, oil round the first nine entries of `0x00554200`. **[V]** (`runner/raise.rs`).

### 5.3 Strength bands

`BattleMan_RecomputeStrength` classifies a figure by how many of its men are left, against
three thresholds loaded per size class from `g_strengthBandTable` (`0x004D9800`):

| band | men remaining | melee attack | missile damage |
|---|---|---|---|
| 0 | ≥ 75 % | full | full |
| 1 | ≥ 50 % | reduced | × 4/5 |
| 2 | ≥ ~19–25 % | reduced | × 3/4 |
| 3 | below | lowest | × 1/2 |

**[V]** The thresholds really are 75 %, 50 % and 18.75–25 % of a full figure at every size
class (`3,2,1` of 4; `12,8,3` of 16; `768,512,192` of 1024). The melee column is
`g_meleeAttackTable`, §6.1.

A "full figure" is the men per figure of the battle's size class: `Battle_LoadStrengthBands`
(`0x0047F42D`) reads the class. A small army raised at half the men per figure (§5.1) therefore starts
in band 1, and its part-filled soldiers in a weaker band still `[V]` (C404).

### 5.4 The 80-figure ceiling is real

`tools/battle/armysim.js` reimplements §5.1 and §5.2 from the tables above and counts
figures.

```
$ node tools/battle/armysim.js skr "$LORDS2_DIR/USER.SKR"
map  0    600 vs   450 men  class 2    16 men/figure  units  8+ 6  figures 41+33 =  74
map  1    150 vs   150 men  class 0     4 men/figure  units  6+ 6  figures 39+39 =  78
...
  OK   allocations exceeding the 80-figure array: 0
```

**[V] All 20 `.skr` maps land between 74 and 78 figures and none exceeds 80.** That is the
strongest check available here: the model has four independent moving parts (the size
ladder, the men-per-figure table, the per-type `maxFigures`)
and getting any of them wrong scatters the result.

> **Weaker than it first reads.** `USER.SKR` holds only **two distinct army
> pairings**: map 0 at 600 v 450 (class 2, 16 men/figure, 74 figures) and maps
> 1-19, which are all the identical blank template at 150 v 150 (class 0,
> 4 men/figure, 78 figures). So the ladder is exercised at **two** points, not
> twenty, and "20 for 20" counts eighteen copies of one case. Real evidence that
> the chain is right where it is tested, but two samples, not twenty.

Landing those two inside a six-wide
band just under the array bound does not happen by accident.

Running the same model over the three `TROOPS*.ENG` files — with the four derived
difficulty groups reconstructed the way `Troops_Load` does, Normal ± 8 % and ± 16 % — gives:

```
checked 525 (battle, difficulty) pairs, difficulty groups derived as the game does
  note field-battle allocations exceeding the 80-figure array: 6
       TROOPS.ENG  row 13 difficulty 1 -> 82        TROOPS2.ENG row 13 difficulty 2 -> 81
       TROOPS.ENG  row 15 difficulty 2 -> 81        TROOPS2.ENG row 24 difficulty 2 -> 81
       TROOPS.ENG  row 34 difficulty 2 -> 82        TROOPS3.ENG row 18 difficulty 2 -> 83
```

519 of 525 fit. **[I]** the reading:
those armies really are truncated in the shipped game, losing their last figure or two —
the tail of `g_raiseOrder` is peasants, siege towers and catapults
first thing to vanish. Six rows also use the *field* raise order where a siege would use
the shorter one, so some of the six may not arise in play. Not observed in a running game.

Related and untested: `Deploy_SlotForUnit` indexes a **12-entry** slot array by unit
ordinal with no bound check, so the 13th unit of a side reads into the other side's slots.
The shipped `.skr` armies produce at most 8 units per side. **[D]**

---

## 6. Combat resolution

Damage is measured in **hits**. `100 hits = one dead man`, or 160 for a siege engine.
That single constant governs melee, missiles and fire.

### 6.1 Melee

**[V]** Melee is a *duel between two figures*, not an area effect.

It starts when a step runs into an enemy: `BattleMan_Step`'s 999 arm
(`0x0048F1DD`, `00480000.c:6474–6497`) calls `BattleUnit_JoinMelee` for both units and,
unless the other figure is dying (state 2) or the mover is troop type 10, puts both in state 4.
`BattleMan_LookForMelee` (state 7) would do it by calling `Melee_FindAdjacentEnemy`, which
tests the eight neighbouring cells in the order N, NW, NE, W, E, SW, SE, S and returns the
first live enemy figure, skipping siege engines (troop types 7–10), but nothing sets
state 7 (`bugs.md` D44). Both figures in state 4 record each other in `+0x17E`, turn to
face, and one is flagged attacker (`+0x185 = 1`), the other defender.

`Melee_Tick` (`0x00494908`), once per frame for each figure in state 4:

```c
if (self.recoveryCounter <= 0) {                  /* +0x17B */
    self.hits += opponent.meleeAttack;            /* +0x19A += +0x19C */
    self.recoveryCounter += self.recovery;        /* +0x18B */
}
if (self.hits > 99) { self.hits -= 100; self.men -= 1; }
if (self.men < 1) { self.state = 2; }             /* dead */
else if (self.role == 1) {                        /* this figure is attacking */
    if (!self.blowUsed) { opponent.hits += self.heavyBlow; self.blowUsed = 1; }
    opponent.recoveryCounter -= 1;
    if (--self.exchange < 1) { swap the attacker role }
}
```

Three things fall out of that

* **Damage per blow is the attacker's `meleeAttack`**, from `g_meleeAttackTable`
  (`0x004D98F8`), which is per troop type and strength band.
* **The interval between blows is the *defender's* `recovery`.** A figure that recovers
  slowly is hit rarely. This is the only melee defence in the game: `armour` (`+0x172`) is
  never read by `Melee_Tick`.
* **The heavy blow lands once per figure, for the whole battle** — not once per exchange, as
  this line read until a player said macemen felt like steady high damage, not one
  spike. Checking settled it: `blowUsed` (`+0x18C`, `0x0055460C`) has exactly three
  references in the binary — set in `Melee_Tick`, read in `Melee_Tick`, and zeroed in
  `BattleUnit_Create`, which is figure *initialisation* beside a dozen other fields. Nothing
  resets it per exchange. **[V]**, with one caveat: this is an absolute-reference search, so
  code reaching the field through a computed pointer would not appear in it.

  The player's impression is still right
  Macemen and swordsmen have **identical** base attack; they differ only in the heavy blow
  (300 against 100) and armour (12 against 35). At 100 hits per casualty a maceman's opening
  swing kills **three men outright**, from every figure in the unit — which reads as high
  damage output without ever presenting itself as a separate mechanic. It is also exactly
  the manual's *"macemen are good attackers but weak defenders."*

| troop | melee attack (band 0/1/2/3) | recovery | heavy blow | armour | exchange |
|---|---|---|---|---|---|
| Peasants | 5 / 4 / 3 / 2 | 6 | 0 | 0 | 40 |
| Crossbowmen | 5 / 4 / 3 / 2 | 8 | 0 | 12 | 40 |
| Macemen | 15 / 12 / 10 / 6 | 12 | **300** | 12 | 80 |
| Swordsmen | 15 / 12 / 10 / 6 | 12 | 100 | **35** | 80 |
| Pikemen | 10 / 8 / 6 / 5 | **30** | 0 | 35 | 80 |
| Archers | 5 / 4 / 3 / 2 | 6 | 0 | 0 | 40 |
| Knights | **20 / 15 / 11 / 6** | 16 | 200 | 25 | **120** |
| Catapults | 0 | 20 | 0 | 33 | 0 |
| Siege towers | 0 | 15 | 0 | 35 | 0 |
| Battering rams | 0 | 30 | 0 | 50 | 0 |
| Oil | 0 | 8 | 0 | 40 (25 if the owner is human) | 0 |

**[V]** Attack values and bands are `g_meleeAttackTable`; the other four columns are set
every tick by the per-troop-type handlers in `g_troopTickTable` (`0x004D9140`), one
function each.

Cross-check against the printed manual, which gives no numbers at all but does rank things:

| manual | table |
|---|---|
| pikemen's hand-to-hand attack is less than macemen, swordsmen and knights | 10 vs 15, 15, 20 ✓ |
| pikemen's defence value is relatively high | recovery 30, the longest by far ✓ |
| macemen are good attackers but weak defenders | heavy blow 300 (highest), armour 12 ✓ |
| knights have the highest attack | 20 |
| archers are nearly useless against swordsmen and knights | attack 5, no bonus, no armour ✓ |

**`+0x18C` (`blowUsed`, `0x0055460C`) has exactly three absolute references in the
executable**, counted over `.text`: `BattleUnit_Create` zeroes it at `0x00480D47`, and
`Melee_Tick` (`0x00494908`, 1024 bytes) reads it at `0x00494BE7` and sets it at
`0x00494C46`. Nothing clears it per exchange
whole battle. **[V]**, with the one caveat an absolute-reference count carries: a write
through a computed pointer would not appear in it.

**And the maceman's 300 is in the bytes.** `TroopTick_Maceman` (`0x00482789`) reloads the
figure's constants every tick, and at `0x004827D5` stores
`66 c7 80 18 46 55 00 2c 01` — `mov word [eax + 0x554618], 0x12C`, which is `+0x198` off
the figure base. The same instruction at the same offset in each of the eleven handlers
carries `0x64` for the swordsman (`0x004828B1`), `0xC8` for the knight (`0x00482B3C`) and
`0x0000` for everyone else. There is **no separate maceman attack routine**: all eleven
handlers are the same 217 bytes with four immediates changed, and `g_troopTickTable`
(`0x004D9140`) holds them in troop order. So the heavy blow *is* the distinct maceman
blow, and it is one swing per figure, not a repeated special.

### 6.2 Missiles

`BattleMan_FireMissile` (state 5, only for figures with a weapon class) counts `+0x180` up
each tick. Ten ticks before the reload interval expires it acquires a target with
`Missile_FindTarget`; when the interval expires it spawns a missile whose power is the
figure's `missileDamage` scaled by its strength band, and resets.

| weapon class | used by | range | reload | damage |
|---|---|---|---|---|
| 1 bow | archers | 120/8 = **15 cells** | **50 ticks** | **50** |
| 2 crossbow | crossbowmen | 64/8 = **8 cells** | **100 ticks** | **200** |
| 3 catapult | catapults | 160/8 = **20 cells** | 100 ticks | 200 |

**[V]** `g_missileStats` (`0x004D97B0`): *"archers have greater range
and a faster rate of fire than crossbowmen but do less damage per shot"* — 15 > 8 cells,
50 < 100 ticks, 50 < 200 damage. Three independent agreements from one sentence.

#### A shot traverses, and can be intercepted

**[V]**, and it is the question everything else about missiles turns on. A shot is **not**
resolved at launch and animated afterwards. `Missile_Step`'s hit test is:

```c
g_otherBattleMan = g_battlefield[missile.cellOffset].figure;   /* cell byte +5 */
if (missile.class < 3 && g_otherBattleMan != 0
    && g_battleMen[g_otherBattleMan].state != 2                /* not dead */
    && missile.owner != g_battleMen[g_otherBattleMan].owner)   /* owner, not side */
```

The victim is read out of the cell the missile has **just entered**, fresh, every sub-step.
Nothing anywhere in the 0x4C-byte record remembers who the shot was aimed at — `+0x06` is the
*shooter* — so an arrow cannot check whether it hit the right man, and does not. Five
consequences, all of them visible in play:

* **A body in the flight path takes the arrow.** Anyone who has walked into it is hit
  instead, which is what makes a screening line work.
* **A miss keeps flying.** When the Bresenham line is exhausted the missile switches to
  `FUN_00494265` and coasts on in its launch direction until range, the map edge or somebody
  else stops it. Overshoot can kill a second rank.
* **A target that dies or walks away is not tracked.** The impact point is frozen at launch.
* **Friendly fire is impossible**, and a friendly body does not stop the arrow either: the
  test is on the **owner** byte, not the side. *[I]* — if a battle can ever hold two owners
  on one side, allies would be both targetable and shootable; whether it can was not
  established.
* **One hit per missile is structural, not a rule.** The whole impact block is gated on
  `ttl == 0`, and a hit sets `ttl = 2`, which `Missile_UpdateAll` counts down to nothing.

**Blocking is real too.** Ground more than one level above the launch point, or a cell with
`flags & 0x80` (which `FUN_0049207E` stamps over a siege engine's 3 × 3 footprint), sets a
sticky `blocked` flag. A blocked arrow or bolt is discarded once `blockedTicks` passes `0x20`
— the counter is seeded `(shooterIndex & 0x10) + 4`, so 4 or 20, and a blocked volley gives
up raggedly, not all at once — or the moment the ground comes back down to the launch
elevation. Catapults are exempt.

#### The damage

`Missile_Step` (`0x00492C8B`) advances the missile 4 sub-steps per tick and, on entering a
cell holding a live enemy figure, resolves the hit:

```c
power = missile.power;                              /* already band-scaled */
dh    = cellElevation(impact) - missile.launchElevation;
if (!target.ownerIsHuman) { if (dh > 3) power /= 5;  else if (dh > 1) power /= 3; }
else                      { if (dh > 3) power /= 4;  else if (dh > 1) power /= 2; }
power -= target.armour;                             /* +0x172 */
if (target.troopType >= 7) {                        /* shooting at a siege engine */
    threshold = 160;
    if (missile.class == 2) power /= target.ownerIsHuman ? 2 : 3;
    else if (missile.class == 1 && power < 1) power = target.ownerIsHuman ? 6 : 4;
    cap = 2 * (sizeClass * 5 + (target.ownerIsHuman ? 10 : 5));
    if (power > cap) power = cap;
} else threshold = 100;
if (power < 2) power = 2;
target.hits += power;
if (target.hits >= threshold) {                     /* 1..4 men at once */
    target.men -= (hits >= 4*threshold) ? 4 : (hits >= 3*threshold) ? 3
                : (hits >= 2*threshold) ? 2 : 1;
    target.hits = 0;                                /* remainder discarded */
}
if (target.men < 1) target.state = 2;               /* dead */
```

**[V]** as a reading of the code. Consequences worth stating plainly:

* **High ground is a defensive bonus against missiles, and only against missiles.** A
  target 4 or more levels above the shooter takes a fifth of the damage. Nothing in melee
  reads elevation. It is inert on `.skr` maps (§3).
* **Armour is a flat subtraction from missile damage.** A crossbow bolt (200) minus a
  swordsman's armour (35) still kills a man and a half; an arrow (50) minus 35 leaves 15,
  so an archer needs about seven hits to kill one swordsman and two to kill one peasant.
  This is the mechanism behind the folklore that crossbows are the anti-armour weapon.
* **A hit always does at least 2.** No target is immune.
* **The remainder is thrown away** on a missile kill but carried on a melee kill.

**The `ownerIsHuman` asymmetry is real and I cannot explain it.** The byte comes from
realm record `+0x05`
`Battle_UpdateAllUnits` skips the AI order handler for units whose owner has it set — so
"a person is driving this side". With it set, a figure gets *less* protection from high
ground, takes more crossbow damage as a siege engine, and burns faster (§6.3). Whether
this is a deliberate handicap, an inverted test, or a different meaning for realm `+0x05`
entirely is **not established**. It is flagged here because it is the kind of
finding that is easy to over-narrate.

### 6.3 Fire

**[V]** A figure standing on a cell whose byte `+7` is 10 or 0x11 takes `BattleMan_BurnTick`
damage every frame: 3, 6, 9 or 12 hits by battlefield size class (1, 3, 5, 7 for a siege
engine), plus 1 (or 2) if the owner is human. Same 100/160 threshold, one man per
crossing.

**Corrected.** This paragraph ended *"those surface values are written by `0x00485675` and
`0x00485861`"*. Three routines write them, not two
value: `0x00485675` writes **10** (oil, a bridge), `0x00485861` writes **0x10** — a wood in the
frame it caught, which burns **nobody** — and `FUN_004859E5` turns 0x10 into **0x11** a frame
later. And the 160 is for troop types 7 to 9 only: a pot of oil burns at 100. §17 has the whole
of it, and it is built.

### 6.4 What is *not* in the model

Traced and absent, as far as this investigation went:

* **No random numbers in the damage path.** None of `Melee_Tick`, `Missile_Step`,
  `BattleMan_BurnTick`, the eleven per-troop tick handlers, the melee and missile state
  handlers, `BattleMan_Step`, `Cell_TryEnter`, `Path_Search` or `Path_Extract` touches
  `FUN_00404B2C` / `DAT_005C9A84`, the counter the battlefield builder uses for its
  terrain variants. Damage is deterministic given positions and timings. **[V]** — the
  [D] this was is now exhaustive: grepping the whole 2,452-function corpus for every
  PRNG symbol (`Rand_Advance`, `FUN_00404B2C`, `FUN_00404B99`, `g_randStateA/B`,
  `DAT_00591564`, `g_rand7A`, `g_rand7B`, `DAT_005AEA58`, `DAT_005AEA5C`,
  `DAT_005C9A84`, `_DAT_0058FD6C`, `_DAT_0058FD70`) names **eight** draw sites in
  battle code and no more: `Battle_Start` (`0x004778A0`, 00470000.c:3060 — approach
  lane and rally group), `Battlefield_BuildRandom` (`0x0047AAA3`:4674),
  `Battlefield_BuildFromSkr` (`0x0047B8B2`:4929), `FUN_0047E1DC`:5864 and
  `Battlefield_BuildCastle` (`0x0047C4BA`:5137) — all four terrain frame bytes —
  `Battlefield_BuildCastle`:5271 (`DAT_004EEB6C`, the orientation coin), and
  `Battle_UpdateStrengthAdvantage` (`0x0047FC01`:6596, the AI's ±jitter) with
  `Battle_Frame` (`0x004B99C0`, 004b0000.c:6930) stepping the generator once a frame.
  **No `BattleMan_*`, `BattleUnit_*`, `Missile_*`, `Formation_*`, `UnitOrder_*`,
  `Anim_*`, `Melee_*` or `Path_*` function names any of them.** A fight varies run to
  run through the AI's orders, not through its hit rolls.
* **No morale.** `L2.eng` group 47 — the battle "Group Information" panel — does contain
  the string `Morale`, alongside `Heavy Infantry / Light Infantry / Slingers / Mixed Troops
  / Auxiliaries / Men`. **The unit field it displays was not found**: no literal `47` is
  pushed to `Eng_DrawString` or `Eng_GroupBase` anywhere in the binary. Whether the panel
  ships enabled, and what backs the number, is open. Nothing in the combat path reads a
  morale-like value
  "flank" zero times.
* **No fatigue.** The four-band degradation in §5.3 is attrition — men lost — not tiredness;
  a figure that loses no men never leaves band 0.
* **No flanking or facing bonus.** Facing is set from the direction of travel or of the
  opponent and is read only by the renderer and the melee pairing.
* **No prisoners and no ransom.** **[V]** `ransom`, `captive` and `hostage` appear zero
  times in `Lords2.exe` and zero times in `L2.eng`; `prisoner` appears once, at `L2.eng`
  offset 79178, inside the winner's ending speeches — *"Does the prisoner have anything to
  say before the execution?"* — which is a taunt, not a mechanic. `Battle_CheckOutcome`
  (`0x00477DFC`) names `g_battleLoser` and `g_battleWinnerOwner` from the two army slots
  and then calls only `Battle_WriteBackCasualties`, `Battle_SelectOutcomeBanner`,
  `Screen_BattleOutcome`, `Battle_ReturnToCampaign`, `Music_Stop`, `Smk_Play` and
  `Net_SendCommand` — none of its 32 globals is a captive. A beaten lord is not taken: the
  post-battle resolution calls `Realm_RecountStrength` (`0x0049B42B`), and a realm whose
  count reaches zero is **eliminated** with `L2.eng` group 224 *"Defeat!"* (group 194 for
  an AI). The `0x0D` capture letters, groups 114–126, are all **county** capture. So there
  is nothing here for us to be missing.

---

## 7. Movement

`BattleMan_Step` (`0x0048F1DD`), once per frame per figure. **It moves first and counts
afterwards**, and bit 0 of `stepFlags` (`+0x34`) is the gate:

```c
if ((stepFlags & 1) == 0) {                 /* mid-crossing: count, decide nothing */
    if (++moveTick <= moveDelay) return 1;  /* +0x33, moveDelay+1 ticks a sub-step */
    moveTick = 0;  walking += 2;            /* +0x32 */
    if (walking < 17) return 1;
    stepFlags |= 1;  walking = 0;           /* landed */
    if (noInterrupt == 1) return 1;         /* …and fall through to decide */
} else { walking = 0;  moveTick = 0; }
/* --- the decision: Melee_AdjacentEnemyDir, then the direction, then --- */
if (BattleMan_TryStepDir(dir) == 1) {
    barred = 0;  holdIt = 0;  stepFlags &= ~1;
    dirc = dir;  walking = 1;  FUN_00491b1f(man);   /* mapX/mapY/cellOffset step HERE */
}
```

so `walking` runs **1, 3 … 15 — eight sub-steps, not nine** — and one cell costs
`8 * (moveDelay + 1)` ticks, the landing tick being the next cell's commit:

| troop | moveDelay | ticks per cell |
|---|---|---|
| Knights | **0** | **8** |
| Macemen | 1 | 16 |
| Peasants, Crossbowmen, Archers | 2 | 24 |
| Swordsmen | 3 | 32 |
| Pikemen | 4 | 40 |
| Catapults, towers, rams, oil | 5 | 48 |

**[V]** — `g_troopBattleStats[t][4]` for the delay column
*"macemen are second only to knights in speed"*, *"pikemen move very slowly"*. Knight to
pikeman is exactly 1 : 5.

**Corrected.** This section read `walking += 2; if (walking < 17) return; commit`, counting
2, 4 … 18 from zero, and gave `9 * (moveDelay + 1)`. `walking` is never zero during a
crossing — the commit seeds it at 1 — so the ninth increment does not exist
commit is at the *start* of the crossing, not the end. `docs/symbols.json`'s entry
for `BattleMan_Step` carried the same reading. Every relative speed the manual states is a
ratio and is unchanged; what changed is that a figure is on the cell it is walking into for
the whole crossing, which is what §13.6 draws.

**Two consequences a player can see.** A man who has committed *cannot be interrupted*: the
mid-crossing return is above `Melee_AdjacentEnemyDir`, above the direction choice and above
`Cell_TryEnter`, so `dirc` is fixed for the crossing and no refusal half-way
through one. And `BattleMan_StateMelee` (`0x004831D8`) says the same from the other side —
a figure locked into a duel mid-crossing runs `if ((stepFlags & 1) == 0 &&
BattleMan_Step(1)) Anim_Walk();`, finishing the crossing before it strikes. **[V]**
`docs/decisions.md` C200.

Direction each cell:

1. `Melee_AdjacentEnemyDir` — if an enemy figure stands in one of the eight neighbours **at
   the same elevation**, go for it and stop moving. The first in facing order is taken, siege
   engines count, and a man on the outermost row or column finds nobody `[V]` (C353).
2. otherwise `BattleMan_NextPathDir` if the figure is *on route*, else `Dir_FromDelta`
   straight at `tg x, tg y`.
3. `BattleMan_TryStepDir` → `Cell_TryEnter`, which returns 1 free, 0 blocked by a friendly
   figure or flag `0x40`, 2 impassable, 5 side-gated (`0x20`), 999 enemy present.

**[V] A step is only allowed when the two cells' elevations differ by at most 1**, unless
the destination's elevation is exactly 5. That is the whole terrain-height rule of the step. A route has no level 5
arm: `Path_Search`, `Path_LineIsClear` and `Path_Extract` take one level either way (C334).

Blocked by a figure of his own unit and the same troop type, bound somewhere *else*?
`BattleMen_SwapPlaces` (`0x0049005F`) exchanges `mapX`, `mapY`, `cellOffset`, `hits` and `men`
between the two records and writes neither `walking` nor `dirc` (`00490000.c:59-76`). **[D]**
So no body moves: each cell keeps the man, the wounds and the head-count it had, and the two
records trade which of them they are. Nothing is drawn walking.

It returns 0, and `BattleMan_Step` waits `(other & 1) + 1` frames (`00480000.c:6465-6469`), when:

* the blocker is in state 2, 3 or 8 (`00490000.c:35-42`). State 3 is `BattleMan_StateWalk`,
  held from `Formation_SendFigure` (`00480000.c:3887`) until the man arrives
  (`stepFlags & 2`, `:1362-1365`), so a marching man is never swapped with, blocked or not;
* the two share a target (`00490000.c:53-56`), so a marching unit never swaps through itself.

A blocker in state 1, the wait, is in neither refusal list and is swapped with. **[D]**
`BattleRunner::swap_verdict`, `swap_places` and `friendly_step`. Until #206 ours walked both
men across and read state 3 as "mid-crossing".

---

## 8. Orders and pathfinding

### 8.1 The two update sweeps

`Battle_UpdateAllMen` (`0x004822ED`) sweeps figures 1…80 and dispatches
`g_troopTickTable[troopType]()` — which reloads that troop's per-tick constants (armour,
recovery, heavy blow) and tail-calls
`g_manStateTable[state]()`.

`Battle_UpdateAllUnits` (`0x00489401`) sweeps units 1…80, recentres each on its figures,
and — **unless unit `+0x01` is set** — dispatches its order handler from one of three
tables by unit category:

| table | address | entries | when |
|---|---|---|---|
| field battle | `0x004D91B8` | 5 | `g_battleIsSiege == 0` |
| siege attacker | `0x004D91D0` | 9 | siege, unit side ≠ 0 |
| siege defender | `0x004D91F8` | 11 | siege, unit side == 0 |

It also counts unit `+0x14` down from 500 and re-targets at zero. **[V]** The individual
order handlers (`0x0048A9C7`, `0x0048ACD2`, `0x0048B02B`) were
**not** decompiled.

### 8.2 Giving a unit a destination

`BattleUnit_Order` (`0x00479E90`) is the single entry point. Two behaviours stand out:

* **Missile units stop short.** `Order_StopShortOfTarget` pulls the destination back so the
  unit halts `(range/8 − 3)` cells from its target — 12 cells for archers, 5 for
  crossbowmen. This is why ranged units do not close. **[V]**
* **Mixed units split.** If a unit contains both missile and melee figures and is ordered
  onto an enemy, `BattleUnit_Alloc` makes a *new* unit, the melee figures move into it and
  go, and the missile figures stay in the old one (`00470000.c:4417-4450`, C375). **[V]**

`Dest_FindReachableNear` then does an expanding-ring search of radius 0…19 around the
requested cell for one with the same surface and elevation, so an order onto impassable
ground lands beside it instead of failing. **[V]**

### 8.2a The tables, checked against the oracle

Every number in `crates/l2-sim` came out of a decompiler *listing* — a reading of the
binary, not the binary. `tools/oracle/tables.ps1` closes that gap by reading the tables
straight out of `Lords2.exe`
project. **[V]**

| table | address | verdict |
|---|---|---|
| `g_meleeAttackTable` | `0x004D98F8` | **11/11 rows identical** to `TroopTable::DEFAULT`'s `melee_attack` |
| `g_troopBattleStats` moveDelay | `0x004D96D0` | **11/11 identical** to `movement::move_delay` |
| `g_missileStats` | `0x004D97B0` | identical to the values recorded in `docs/symbols.json` |

Three things came out of it beyond the confirmation.

**A reading-comprehension failure worth recording, because it was mine and not the
document's.** The first version of the tool read `g_meleeAttackTable` as 32-bit and produced
`262149`, `131075`, `387389207` — numbers that look like data, not obvious garbage,
which is C3's failure mode exactly. The giveaway is that `262149` is `0x00040005`: two small
numbers in a trenchcoat. The table is 11 rows × 4 **`u16`** = 88 bytes
32-bit reading consumes run past its end into an unrelated array. `docs/symbols.json`
already said "11 rows of 4 shorts", and had the tool been written from the symbol entry
the error would never have happened. C8 says to verify prior art
against the data; the converse also holds — **verify your reading against the notes you
already wrote.**

**The binary's troop order is confirmed, not assumed**, and it is exactly the order of the
`Troop` enum in `crates/l2-sim`. The `weaponClass` column of `g_troopBattleStats` is 2 at row
1, 1 at row 5 and 3 at row 7, which pins crossbow, bow and catapult to those rows and admits
only one ordering: Peasants, Crossbowmen, Macemen, Swordsmen, Pikemen, Archers, Knights,
Catapults, SiegeTowers, BatteringRams, Oil.

**The file is authoritative for these three tables, so the game need not be launched again
for them.** Running `-Source Both` launches the game, confirms the image base is still
`0x00400000` in a live process, and compares disk against memory: all three tables are
byte-identical. `Rules_InitConstants` does not touch them. That matters because reading the
file needs no process, no window and no focus — the cheap check is now known to be the
sufficient one.

`g_troopBattleStats` carries three further columns: maximum figures per unit (12 peasants or
archers, 8 crossbowmen, macemen and swordsmen, 10 pikemen, 6 knights, 2 per siege engine, 1
oil), the cell footprint (1 for infantry, 3 for siege engines, 2 for oil), and maximum
figures per formation row. **[V]** All three are now modelled, in
`crates/l2-sim/src/formation.rs`: the first decides where one unit ends and the next begins
when an army is raised
up in, both at deployment and at every reform.

### 8.3 The pathfinder

This is what "routed" means, and it is the part of the system the project most wants to
change, so it is worth being precise.

Figures normally walk **straight at their target** — `Dir_FromDelta`, no search at all. The
pathfinder only runs when a figure is blocked, and then only if it has not already failed
four times (`barred`) and its `hold it` timer has expired.

`Path_Search` (`0x0047095E`) is a **weighted breadth-first flood fill** over the whole
80 × 80 grid. It is not Dijkstra or uniform-cost — see the correction below.

| structure | address | what |
|---|---|---|
| `g_pathCost` | `0x00504030` | `u16` per cell: 0 unvisited, 1 the start, **998 a friendly figure or an engine's eight neighbours, 999 impassable** |
| `g_pathQueue` | `0x004FA820` | circular frontier queue of `0x1900` cell indices |
| `g_pathStepCost` | `0x004F2770` | `u8` per cell, the terrain cost |
| `g_pathVisitCount` | `0x004F6470` | `u8` per cell, times reached so far |
| `g_pathElevation` | `0x004F7D80` | `u8` per cell |

**[V]** Mechanics, in order:

* an early out: if the target is adjacent (`Dist_Chebyshev < 2`) or `Path_LineIsClear`
  succeeds, no search happens at all — **but see §8.3a, because that sentence is true and
  misleading**;
* the cost field is seeded from a blocked-cell template and the visit counters zeroed;
* the start cell is set to cost 1 and pushed; the loop runs until the destination has a
  cost or the queue empties;
* **terrain cost is charged twice over, by weighting *and* by deferral.** An earlier
  revision of this section said "by deferral, not by a priority queue", and that was wrong
  on the first half. Both mechanisms are present in the same loop:

  ```c
/* deferral: an expensive cell is re-queued */
  if (g_pathStepCost[cur] == 0 || g_pathVisitCount[cur]++ >= g_pathStepCost[cur]) {
      sVar3 = g_pathCost[cur] + 1;
      ...
      /* weighting: the recorded cost carries the neighbour's surcharge */
      g_pathCost[nb] = g_pathStepCost[nb] + sVar3;
  ```

  accumulated cost, not hop count. See correction **C12** in `docs/decisions.md`;
* **the cost field is never relaxed.** A neighbour is considered only while
  `g_pathCost[nb] == 0`, so the first cost written to a cell stands even when a cheaper
  route reaches it later. The field is therefore not a metric, and this is not Dijkstra;
* **[D] on a `.skr` battlefield every step costs zero.** `Path_BuildStepCost`
  (`0x00471DA6`) only charges cells flagged `0x20` or `0x40`, and `Battlefield_BuildFromSkr`
  sets neither. Field pathfinding is a plain breadth-first search; the weighting exists for
  castles, where a `0x20` or `0x40` cell costs 100 and the four rows south of it 12, 8, 4 and 4
  (`Grid::build_step_cost`, `decisions.md` C351);
* all eight neighbours are expanded, each only if its elevation is within 1 of the current
  cell's;
* the queue index wraps at `0x1900`
  silently overwrites its own queue.

**998 and 999 are not interchangeable.** `Path_BuildBlockedMap` (`0x00471F45`) writes 998
where a *friendly* figure stands and on the eight cells around every siege engine, whoever owns it
(`00470000.c:909-954`); `Path_BuildTerrainTemplate` (`0x00471C1F`) writes 999 for
terrain and the map border. The 998 lands over a 999. They part company at the destination: 998 is cleared to 0 and
the search proceeds — the figure paths onto the occupied cell
while ≥ 999 abandons the search before the first pop. Enemy *men* are never marked,
so the pathfinder routes straight through them and leaves contact to the mover; an enemy engine's
eight neighbours are marked, so a route plans round its 3 x 3.

`Path_Extract` (`0x00472392`) then walks the cost field **downhill from the destination
back to the start**, writing up to 150 `(x, y)` byte pairs into `g_pathWaypoints`
(`0x004F9680`), breaking ties towards the straight-line direction and enforcing the same
elevation rule. `BattleMan_SetPath` copies that list into the figure at `+0x38`, sets the
count at `+0x36`, and sets **`on route`**; `BattleMan_NextPathDir` consumes it from the
end.

So `routed` (`+0x166`) is incremented once per call to this machinery, and `barred`
(`+0x176`) counts consecutive failures. **[V]** The names are the game's own, from the
debug panel

### 8.3a `Path_LineIsClear` is not a line, not a predicate **[V]**

`0x004710F2`
and what everyone including us built. It is none of the three
whether an army can press through a gap.

* **It marks friendly figures.** It opens by copying the blocked template over `g_pathCost` and
  calling `Path_BuildBlockedMap` — the routine that writes **998** under every friendly figure and round every engine — and
  then tests that array as it walks. A comrade in the way blocks it
  destination is the one exception: a 998 there is cleared to 0 first, so walking *onto* an occupied
  cell is allowed and the mover settles it by swapping or waiting.
* **It is two greedy walkers, not a line.** Both set out from the start. Each step takes the
  eight-way direction toward the target and, when that cell is taken, rotates — walker A clockwise,
walker B anticlockwise, up to eight tries — so the walk *slips around* obstacles
  stopping at them. It runs 80 rounds of the pair and then gives up. On an open field it is a
  straight line; against a wall with a gap in it, it can round the wall.
* **It leaves its cost field behind** When `Path_Search` skips the flood
  fill because this succeeded, `BattleMan_Step` runs `Path_Extract` on `g_pathCost` **anyway** — so
  the figure comes away with the walked route, comrade-avoiding detours and all.
  in which a blocked figure is given nothing.

That third property is the one with teeth, and `docs/decisions.md` `C103` records what
its absence cost: a figure whose next step was taken by a comrade asked for a path, was told none
was needed, was handed an empty one, and retried the same blocked step for ever with `barred` at 0.
An army pressing a breach does that as a permanent deadlock — 45 figures frozen for 200,000 frames.

**And the whole block below `local_10 == 2 || local_10 == 3` in `BattleMan_Step` is worth reading
for two more things this section does not have.** Before it re-routes at all, the mover calls
`FUN_004904EC` — a **side-step**: it re-derives the direction to the target and tries it and its
two rotations, up to five each way, taking the first that `BattleMan_TryStepDir` accepts. It is
guarded by `field_0x169 < 2`, and `field_0x169` is the Chebyshev distance to the target set a few
lines above — so **a figure only side-steps within one cell of where it is going**, which is a
figure shuffling for a slot, not one navigating. And after the search, `Path_DetourTooLong`
can make the figure **give up and stand where it is** by setting `tgX, tgY` to its own position.
Both are reproduced: `side_step` and `detour_too_long`; a Modern besieger is exempt from the second
(`decisions.md` C351, `[D]`).

**When no route comes back, the figure is routed to where the search got to.**
`Path_NearestReachedNear` (`0x0047265D`), called at `00480000.c:6547` after `barred + 1`: squares
of radius 0 to 29 round the destination, each scanned whole, for the cheapest cell the flood
reached at the destination's elevation; `Path_Extract` then runs to that cell. So a man sent
inside a shut castle walks to the wall nearest his destination. `[V]`. Built in #239
(`pathfind::nearest_reached_near`); until then ours stood where the search failed.

---

## 9. Reading a live battle

`Lords2.exe` has no ASLR, so all of the above can be read out of a running game from
another process.

```powershell
powershell -File tools/battle/battlestate.ps1                     # globals, units, figures
powershell -File tools/battle/battlestate.ps1 -Action units
powershell -File tools/battle/battlestate.ps1 -Action cell -X 40 -Y 20
powershell -File tools/battle/battlestate.ps1 -Action raw -Addr 0x554480 -Length 432
```

It opens the process read-only and never writes. **It has been tested against a live
process for its memory-read path, but not against a running battle** — nothing in this
investigation launched the game, per `docs/decisions.md` D8 and the "clean up processes you
start" rule.

The obvious first differential test, once the game is driven: start a `.skr` battle,
compare `armysim.js`'s predicted unit and figure counts against the live arrays. Map 0 of
`USER.SKR` should give size class 2, 16 men per figure, 8 units and 41 figures for the
attacker and 6 units and 33 figures for the defender.

---

## 10. Corrections to other documents

These are for the owners of those files; nothing outside `battle.md`, `symbols.json`,
`symbols.md` and `tools/battle/` was touched.

**`docs/formats/eng.md` §3.1 — the in-memory `TROOPS*.ENG` layout.** The document says the
table is `short[35][5][2][11]` (difficulty outer, side inner). It is the other way round:
**`short[35][2][5][11]`**, row stride `0xDC`, **side stride `0x6E`, difficulty stride
`0x16`**. **[V]** twice: the zeroing loop at the top of `Troops_Load` writes offsets
`0x00, 0x16, 0x2C, 0x42, 0x58` and `0x6E, 0x84, 0x9A, 0xB0, 0xC6` — five of one thing then
five of another — and `Skirmish_FillArmies` reads
`base + row*0xDC + difficulty*0x16 + side*0x6E`. The *file* parse order in §3.1 is not
affected; only the description of the array in memory.

**`docs/formats/eng.md` §3.3 — which of the three troops files is used.** Listed as open.
`Troops_Load` picks `troops.eng` when `DAT_00553030` is non-zero; otherwise `troops2.eng`
when `DAT_0053EF5C == g_localPlayer` and `troops3.eng` when not. So the choice between
`troops2` and `troops3` is **attacker versus defender**, not field versus siege. **[V]** on
the branch, **[I]** on `DAT_0053EF5C` being the attacking player.

**`docs/formats/skr.md` — cell flag `0x10`.** It means **impassable**; see §3.1.

**`docs/formats/skr.md` — terrain `0x02`.** Recorded as "**[I]** hills / high ground". It
is an impassable obstacle, and `Battlefield_BuildFromSkr` never writes the elevation byte,
so nothing on a `.skr` map is high ground. §3.

**`docs/formats/skr.md` — terrain `0x15`, unidentified.** Impassable. §3.1.

**`docs/formats/skr.md` — which deployment marker belongs to which side.** Side 0 deploys
at the `0x04` marker, side 4 at the `0x0F` marker, and side is 0 or 4, not 0 or 1.
Which side is the *attacker* remains open. §4.3.

---

## 11. What is still unknown

* **The unit order handlers.** Twenty-five functions across three dispatch tables
  (`0x0048A9C7` … `0x0048ECA9`) decide what an unordered unit does — advance, hold, flank,
  man a wall. None was decompiled. This is where any battle "AI" lives.
* **Elevation.** Where cell byte `+4` comes from on a field or castle battlefield.
  `Battlefield_BuildRandom` and `Battlefield_BuildCastle` were not read.
* **`ownerIsHuman`.** §6.2. The asymmetry is in the code; its intent is not established.
* **The "Morale" display.** `L2.eng` group 47 index 9. No caller found; no backing field
  found.
* **Ticks.** Everything above is in frames. The battle frame rate
  or wall-clock, was not established, so no timing here can be converted to seconds.
* **Siege specifics** — walls, gates, drawbridges, the `0x20` and `0x40` cell flags, the
  oil and boiling-water effects, and `Battle_RaiseSideSiege`'s slot placement.
* **The `.skr` army table.** `Lords2.exe` reads only the terrain layer of a `.skr` on the
  path examined; where (or whether) it reads the 44-byte army records was not found.
* **No runtime confirmation of anything.** Every claim is static: the binary, the shipped
  data files. No battle was observed running.

---

## 12. Reproduction

```bash
# figure allocation model vs the shipped data
node tools/battle/armysim.js troops "$LORDS2_DIR"
node tools/battle/armysim.js skr    "$LORDS2_DIR/USER.SKR"
node tools/battle/armysim.js one 200 25 100 75 25 150 25 -- 100 50 50 50 100 100 0

# locate a UI string's (group, index) in L2.eng
node tools/battle/engfind.js "$LORDS2_DIR/L2.eng" Morale "Heavy Infantry"
```

```powershell
# decompile, cross-reference and dump, into tools/battle/out/
powershell -File tools/battle/ghraw.ps1 -postScript BDecomp out.c 00494908 00492c8b
powershell -File tools/battle/ghraw.ps1 -postScript BRefs   r.txt range 566500 566600
powershell -File tools/battle/ghraw.ps1 -postScript BDump   b.txt bytes 4d98f8 88
powershell -File tools/battle/ghraw.ps1 -postScript BCallArg c.txt 00402d37

# read a live battle
powershell -File tools/battle/battlestate.ps1
```

Ghidra scripts live in `ghidra_scripts_battle/` (`BDecomp`, `BRefs`, `BDump`, `BCallArg`),
kept separate from `ghidra_scripts/` so parallel agents do not edit the same files. The
names are pushed into the database with `ghidra_scripts/ApplySymbols.java` as described in
[`symbols.md`](symbols.md).

---

## 13. Drawing a battle

Everything above is state. This section is how it becomes a picture
what `crates/l2-view` implements. Same status legend: **[V]** verified against a
second independent source, **[D]** a straightforward reading of decompiled C,
**[I]** inferred.

### 13.1 The screen

**[V]** `Battle_LoadAssets` (`0x004987B7`) hands the tile renderer its geometry
in one call:

```c
FUN_004bc020(tileset, tileset2, &g_battlefield, 0x50, 0x50, 8, 0, 0x18, 0xf, 0xe, 0x20);
//                                               80    80   8  0    24   15   14    32
```

array of 8-byte cells. The consumer (`0x004BCBDC`) steps the destination by
`0x20` in both axes: the battlefield is a **plain square grid seen from above**,
not isometric like the campaign map. 15 x 32 = 480 wide leaves 160 pixels for the
panel; 24 + 14 x 32 = 472 leaves 8 at the bottom.

`0x004BC142` is the whole frame, `(cameraTileX, cameraTileY)` its only
arguments, and it dispatches on the tile size: **16 and 32 are the two zoom
levels**, with a parallel renderer for each. **[V]**

**The 16 is never used, and has no art.** `FUN_004BC020` is the only writer of
the size and both its callers pass `0x20`. At 16, `FUN_004BC8FC` blits the same
sheet by the same cell byte `+3`, and figures are placed by the table at
`0x004E3BF0` (centre `8 − w/2`, `+4`), half of `0x004E4030` except at `walking`
16, which is never reached. `FUN_004BD233` and `FUN_004BE33F` step by a literal
`0x20`. `T16_bat1.pl8` (360 frames, 281 empty outline squares, numbered unlike
`T32_bat1`) is not named in the binary; the `a3` sheets are full-size men
(§14.4). **[V]** Ours zooms out by drawing the 32-pixel art at half size in a
plane at twice the frame's pixels: C291.

### 13.2 Cell byte `+3` is a PL8 frame index

Section 3 lists byte `+3` as "graphic index" **[D]**. It is now **[V]**, and it
indexes `T32_bat1.pl8` specifically on a field battlefield.

The renderer reads `tileset + cell[+3] * 0x10 + 8` — literally the address of
that frame's record in the PL8 frame table (`pl8.md`: 8-byte header, 16-byte
records). No other interpretation of the byte is possible.

Which tileset is fixed two ways. `Battle_LoadAssets` passes slot 0 of the battle
asset table, which is `t32_bat1.pl8` for a field battle and `t32_stn1.pl8` /
`t32_wod1.pl8` for the two siege variants. And two pieces of arithmetic in
`Battlefield_BuildFromSkr` only fit a 252-frame file:

* woodland's high branch computes `base - 0x17` **as a signed char**, and its
  three highest bases (`0x10`, `0x11`, `0x12`) wrap to **249, 250, 251** — the
  last three frames of `T32_bat1.pl8`, which has exactly 252;
* the `0x15` lines compute `base - 0x1A`, giving **230 … 248**, which is exactly
  the gap between the highest water index (229) and those three.

The index space closes with no overlap and no overflow:

| range | terrain |
|---|---|
| 0 … 15 | open ground, 16 random variants |
| 16 … 31 | woodland |
| 32 … 39 | rocks (`0x20`) |
| 64 … 111, 159 | hills / obstacles (`0x02`) |
| 112 … 123 | ground bordering an obstacle |
| 124 … 131 | terrain id 6, the unused one |
| 140 … 159 | bridge parts |
| 160 … 229 | water |
| 230 … 248 | the `0x15` lines |
| 249 … 251 | woodland, three interior tiles |

**[V]** as arithmetic over the tables; the *appearance* of each range is
**[I]** and has not been checked against a screenshot of the original.

### 13.2a A siege has **two** tile sheets, and cell byte `+2` picks between them

A field battle draws from one sheet. A siege draws from two, and which one a
cell uses is bits `0x1C` of byte `+2` — `Battlefield_Draw32` (`0x004BCBDC`)
takes slot 0 at `0`, slot 1 at `4`, and draws nothing at all for any other
value. **[V]**

`Battle_LoadAssets` (`0x004987B7`) fills the two slots from the asset table at
`0x004DA550` with one ladder, run twice — once for the 32-pixel sheets at
logical slots 0 and 1, once for the overview panel's 2-pixel sheets at `0x0B`
and `0x0C`:

```c
if (g_battleIsSiege == 0)   { if (slot == 1) continue; entry = 0; }
else if (DAT_0057C910 == 0) { entry = slot == 1 ? 5 : 4; }
else                        { entry = slot == 1 ? 3 : 2; }
```

In the campaign (a skirmish reads `DAT_004D4B58`, below) `DAT_0057C910` is `(uint)(1 < g_castleLevel)` — `Siege_LaunchAssault`
(`0x004A8AAB`) — so **levels 0 and 1 are wooden and 2, 3 and 4 stone**; `FUN_00498DCB`, the skirmish loader, reads
the same flag out of its copy `DAT_0057C96C`. The table's first six entries and
`0x0B`…`0x10` are: **[V]**, read out of `Lords2.exe`.

| entry | file | size | entry | file | size |
|---:|---|---:|---:|---|---:|
| 0 | `t32_bat1.pl8` | 263100 | `0x0B` | `t2_bat1.pl8` | 5100 |
| 1 | `t32_bat2.pl8` | **0** | `0x0C` | `t2_bat2.pl8` | **0** |
| 2 | `t32_stn1.pl8` | 220000 | `0x0D` | `t2_stn1.pl8` | 5200 |
| 3 | `t32_stn2.pl8` | 215000 | `0x0E` | `t2_stn2.pl8` | 5200 |
| 4 | `t32_wod1.pl8` | 218000 | `0x0F` | `t2_wod1.pl8` | 5200 |
| 5 | `t32_wod2.pl8` | 225000 | `0x10` | `t2_wod2.pl8` | 5200 |

**Slot 0 is the castle and slot 1 is the ground it stands on.**
guess about the pictures; it is where the selector is written.
`Battlefield_BuildCastle` copies each raster byte into `frame` with
`flags2 &= 0xE3` — selector 0 — and only its three escape codes set it to 4:

| raster byte | routine | what it writes |
|---|---|---|
| `0xEF` | `FUN_0047E1DC` | `frame = rand & 0x0F`, selector **4** — open ground, sixteen variants |
| `0xEE` | `Battlefield_PlaceMoatCell` | the 49-variant water auto-tile out of `0x004D7610`, selector **4**, `flags \|= 0x10`, `surface = 2` — the moat |
| `0xED` | `FUN_0047DC9C` | `frame = 0xED`, selector 0 |

and two routines later in the battle do the same: `Wall_Collapse`
(`FUN_0047DFE0`) auto-tiles rubble out of `0x004D7930` on selector 4, and a
siege tower docking stamps a 3 × 3 from `0x004D9DD0` on selector 4. So
`t32_stn1.pl8` holds masonry, wall tops, towers, gates, doors, the keep and
the drawbridge — `Siege_LowerDrawbridge` (`FUN_00496B9F`) also clears the
selector when it lays its 7 × 4 patch of frames from `0x004D9E18` — and
`t32_stn2.pl8` holds grass, water, rubble and debris. Confirmed by decoding
both sheets. **[V]**

**The palette does not split the same way.** `Screen_DrawBattlefield`
(`0x004233F7`) ends on `Palette_Set(0x568EE0)` for a field battle and
`Palette_Set(0x5675A0)` for *any* siege, and record 1 of `g_preloadTable` is
`t32_stn1.256`.

#### The second pass is **damage**, not terrain

After the base tile, the same cell gets a transparent, clipped blit out of
**slot 1** at frame `cell[+0] + 0x8B` (capped at `0x9A`), whenever `cell[+0]`
is non-zero and `cell[+4]` is 1, 2 or 3. `Battlefield_BuildCastle` seeds `cell[+0]`
with 1 or `0x0B` for the moat autotile and the surface floods, and
`Battlefield_ClassifySurfaces` (`0x0047E230`) ends `push 0; call FUN_0046C7FC` at
`0x0047E254`, which zeroes it on all 6400 cells. **[V]** So on a built castle it is a
counter from 0, and both writers are damage:

* `Missile_Step` (`0x00492C8B`): `if (cell.elevation < 4) { cell.terrain++; if (0xF <
  cell.terrain) Wall_Collapse(cell); }` — a catapult shot.
* `BattleMan_StateFillMoat` (`0x00483FE1`): the same byte, from 0 up to
  `g_moatFillSteps` = 15, then zeroed and `Moat_Fill` run.

**Both writers are now the cell's byte in this tree too**, and one of them was
not: the catapult's count lived in a `wall_hits` vector beside the field, so the
wall came down on the right shot and nothing on screen moved between the first
and the last. The ditch animated only because `fill_moat_tick` already wrote
`cell.terrain`. `C209`. A wall takes **sixteen** shots.

Decoded, `t32_stn2.pl8` frames `0x8C`…`0x9A` are one rubble pile growing from a
speck to a full tile. And the elevation gate is the shot's own — `Missile_Step`
refuses to count a hit on a rampart 4 or more high
draw damage on one, the same `1 ..= 3` from two unrelated functions. **[V]** on
the formula and the gate; **[I]** on the word *damage*. `0x8B` is unreachable,
because at `cell[+0] == 0` the pass does not run.

#### The raster is `stnfield.pl8`, and it is read

`Battlefield_BuildCastle` (`0x0047C4BA`) reads **two** 6400-byte layers per
castle out of `stnfield.pl8` — `s_Q_Q_Qbatfield_pl8 + local_8 * 0x0E + 5`, a
14-byte-stride string table whose four entries from `0x004D9108` are
`batfield.pl8`, `stnfield.pl8`, `batfiel2.pl8`, `stnfiel2.pl8`, indexed 1 for
a campaign castle and 3 for a skirmish one (`DAT_0057A0F0`) — through a
32-byte directory entry per castle:

* offset at `+0x0C`…`+0x0E` — the **frame** layer, which is `cell[+3]` directly,
  with `0xED`/`0xEE`/`0xEF` as the escapes above and `0xEE` also setting
  `terrain = 0x0B`;
* offset at `+0x1C`…`+0x1E` — the **structure** layer, which `Battlefield_ReadStructureLayer`
  walks for the wall slots, approach lanes, staging points and gate positions.

Every frame byte is then read through a 256-entry two-byte table —
`0x004D7B80` for stone and `0x004D7D80` for wood, chosen by the same
`DAT_0057C910` — whose first byte is a height 0…4 or a structure code 5…12 and
whose second byte is passability. The codes are in
`l2_sim::siege::code`. Two things the pair of tables says by itself: the stone
table files four frames (`0xA4`…`0xA7`) under code 9, the drawbridge
wooden table files **none** — which is `Readme.txt`'s *"only the Stone and
Royal castles have drawbridges"* from inside the art.

Both tables are in-tree (`l2_sim::siege::STRUCTURE_STONE` / `_WOOD`) and
`crates/l2-game/tests/siege_picture/main.rs` re-reads the player's own `Lords2.exe`
at file offsets `0xD5D80` and `0xD5F80` to hold them there.

**The "directory" is an ordinary PL8 directory**, and that is what makes the
`castle * 0x20` stride read: `0x20` is two 16-byte PL8 frame records, so castle
*c* is frames `2c` and `2c + 1`
record's own 24-bit offset field. The shipped `Stnfield.pl8` is **64,168
bytes** = 8 header + 160 directory + 10 × 6,400 — ten uncompressed 80 × 80
frames, five castles of two layers, `castle` being `g_castleLevel` 0…4. **[V]**,
and `the_layout_file_holds_five_castles_of_two_layers_each` re-derives it from
the player's own file.

**`stnfiel2.pl8` is the skirmish's, in the same format**: 192,488 bytes, fifteen castles of two
layers, `castle` being the list row `DAT_0056D590` (`00470000.c:5130-5137`). Rows 5 and 6 hold
the frames of the campaign's castles 3 and 4. The row is not a level: wood or stone is
`DAT_004D4B58[row]` (0 at rows 0 to 3), and whether a drawbridge lowers is `DAT_004D4B18[row]` (1 at
rows 5, 6 and 9 to 13). **[V]**, `docs/decisions.md` C337.

**The structure layer is a grammar, not a raster.**
`Battlefield_ReadStructureLayer` (`0x0047CEC1`) walks it for 2 × 2 marker
blocks: byte `+0` is `0x04` for the garrison's side or `0x0F` for the
besieger's, byte `+1` is the kind (`Marker_TakeKind`)
the row below — four bits for side 0 (`Marker_Index4Bit`), two for side 4
(`Marker_Index2Bit`), and for a marker whose kind equals its side byte, a
deployment slot numbered `byte[+2] − 0x40` (`Marker_DeploySlot`). Kinds `0x40`,
`0x41`, `0x44` and `0x47` fill the four wall-slot groups on side 0 and the
approach lanes on side 4 — `0x43` puts one point into all four lanes — so
`AiField`'s `wall_slot`, `castle_approach`, `castle_ref` and `staging`, which
were `[I]` for as long as this file was unread, are the layer's own bytes.
**The walker zeroes each byte as it consumes it**, so it has to be run on a
copy of the layer.

**The decode checks itself.** `Deploy_SlotForUnitSiege` (`0x004816F9`) maps a
troop type only to garrison slots **0, 1, 4 and 8** of the twelve, and every
one of the five shipped layouts fills exactly those four and no others —
nothing in the decode arranges for that.

What the five contain, measured from the shipped file:

| level | family | moat (`0xEE`) | keep (6) | curtain (8) | drawbridge (9) | cells at elevation 2 |
|---:|---|---|---:|---:|---:|---:|
| 0 | wood | **no** | 1 | 4 | 0 | 157 |
| 1 | wood | yes | 1 | 8 | 0 | 358 |
| 2 | stone | **no** | 1 | 8 | 0 | 134 |
| 3 | stone | yes | 1 | **0** | 4 | 256 |
| 4 | stone | yes | 1 | 4 | 4 | 278 |

Two premises of the old stand-in ring are wrong against that: **the moat is at
levels 1, 3 and 4**, not "level 2 and up", and level 3 has no curtain cell at
all, so `wall > 0` is false there. What does hold at every level is that there
is something the besieger can open — a curtain block or a drawbridge, asserted
by `every_castle_offers_the_besieger_something_to_open`.

**`DAT_004EEB6C` is not an orientation; it is a ram escort.** The builder's
last act before `Path_BuildStepCost` (`Battlefield_BuildCastle` (`0x0047C4BA`),
00470000.c:5265-5272) is one draw:

```c
local_18 = (g_units[g_battleArmyA].troops[9] == 0) ? 0 : 0x80;   /* battering rams */
Rand_Advance();
DAT_004eeb6c = (uint)(g_rand7A < local_18 + troops[8] * -0x14 + troops[7] * -10);
```

The draw is `Rand_Advance` (`0x00404A46`), which steps `g_randStateA/B` and
writes `g_rand7A = g_randStateA & 0x7f` (00400000.c:2421) — **the A stream**,
shared with `Battle_Frame` and the kingdom AI, and *not* the `FUN_00404B2C` /
`DAT_00591564` generator the frame loop at :5137 steps per escape cell. So the
flag is not a function of the layout at all.

`0x0047CE58` is `cmp [g_rand7A], eax` then `jge` — a **signed** compare, read
off the bytes of the player's own `Lords2.exe` — so with no ram the threshold
is `-20 x towers - 10 x catapults <= 0` and `g_rand7A` (0…127) is never under
it. **No ram, no flag**; one ram alone is `0x80`, which beats every draw. Slot
9 is the ram, 8 the tower, 7 the catapult (`docs/armies.md`, the engine table),
and `g_battleArmyA` is the aggressor. **[V]**

It rotates nothing. Two order handlers read it, and at 1 they abandon the four
approach lanes for a fixed offset from `0x0055CDD0` (`AiField::castle_ref`,
approach row 2 lane 0): `Order_ToCastleApproach` (`0x0048BCFB`) sends category 1
to `+(10, 10)` and everyone else to `+(2, 15)`, `Order_ToSiegeStaging`
(`0x0048D013`) to `+(2, 12)`. **Rams — category 7 — always keep the lane
table**, so the wall the ram reaches never changes; what changes is that the
storming column packs in behind it instead of fanning out. And
`Battle_CountMenByType` (`0x00481B9A`, 00480000.c:739 and :790) clears the flag
on any frame no living figure has troop type 9 — **the escort lasts exactly as
long as a ram does**. **[V]**

Ours is `l2_sim::castle::orientation`, drawn in `deploy_muster_on` from
`Ai::rng` — our Pcg32 stand-in for the A stream, D-3a of `docs/netcode.md` — and
cleared in `BattleRunner::recount_siege`. One advance, taken where
`Battle_Start` (`0x004778A0`) builds the castle, ahead of
`Battle_UpdateStrengthAdvantage`, that stream's other battle consumer: the
**count** of advances is `[V]`, the **value** `[D]`, because the original's
stream is not reproduced. On the stand-in castle neither the draw nor the
flag happens, `[D]`: `our_castle_ai_field` invents `castle_ref`, the cell the
flag's readers aim at, so a 1 there would send the storming party at a
fabricated point — and not drawing leaves the existing stand-in siege fixtures
on their stream.

`l2_sim::castle` is the reader — `parse`, `build` (`Battlefield_BuildCastle`),
`orientation`, `classify` (`Battlefield_ClassifySurfaces`), `tables`
(`Battlefield_ReadStructureLayer`), `ai_field` — and it takes bytes, never a
path; `l2_game::castle` does the read, into a `OnceLock`, because the original
reads the file from a process global too and `begin_fight` is reached through
six `Kingdom`-only signatures. With no install, `l2_sim::siege::our_castle` is
still the fallback and is still described truthfully where it is defined.
`docs/decisions.md` C203.

### 13.3 The variants are an auto-tiler, not a random pick

`skr.md` records "49-variant set" and similar without saying what picks the
variant. `Battlefield_BuildFromSkr` does, and it is **[V]**:

1. `0x0047D816` builds an eight-entry mask of "is this neighbour the same
   terrain id", in the order **N, NE, E, SE, S, SW, W, NW** — derived from the
   cell offsets it indexes (`-80, -79, +1, +81, +80, +79, -1, -81` cells).
   Off-map neighbours take a caller-supplied value: `1` for hills, water,
   woodland and lines, `0` when open ground is asking about hills.
2. `0x0046C2DE` matches that mask against a table of 12-byte entries: eight
   pattern bytes where `0` means "must not", `1` means "must" and `2` means
   "don't care", then a base graphic index, an untraced byte, a variant count,
   and a **rotating counter**.
3. The graphic is `base + counter`, where the counter is post-incremented and
   wrapped on every match. So the variants cycle deterministically; they are not
   drawn at random.

Four tables, all in `.data`:

| Address | Entries | Used by |
|---|---:|---|
| `0x004D7550` | 11 | hills / obstacles, id 4 |
| `0x004D75C8` | 6 | open ground bordering an obstacle |
| `0x004D7610` | 49 | water, id 11 |
| `0x004D7860` | 17 | woodland (id 12) |

The first table's declared 11 entries physically overlap the second's first
entry, but its tenth is a catch-all, so the eleventh is unreachable. Likewise
the water table's last two entries sit behind its own catch-all. Reproduced as
found, not tidied.

The random cases are open ground with no obstacle neighbour
(`rand & 0x0F`), rocks (`(rand & 7) + 0x20`) and id 6 (`(rand & 7) + 0x7C`).
`rand` is `0x00404B2C`, **a 31-bit LFSR with taps at bits 0 and 4, stepped 31
times per call and returning the low seven bits** — and it is stepped **once per
cell** whether the result is used or not, so the sequence depends only on the
seed. **[V]** as a reading of the code. **The seed a battle starts from was not
traced**, so our build takes it as a parameter; the choice only moves which of
sixteen grass tiles a cell gets.

### 13.4 Sprite banks

**[V]** `0x004DA550` holds a table of 120 twenty-byte filenames in two parallel
sets of 60. Set A is `t32_*` tiles, `a2_miss`, `a2_horse`, `engine`,
`catarm1/2`, `t2_*` minimap tiles, `t2_spri`, then **six colours of seven troop
sheets**; set B is identical but with `a3_horse` and the `a3` sheets.

* Colour order is `w, r, y, k, p, b` — white, red, yellow, black, purple, blue —
  indexed by the owning realm's colour byte (campaign unit `+0x02`). `a2g_*`
  files exist on disk and are **not** in the table.
* Troop order within a colour is `psnt, cros, mace, swor, pike, arch, knig`, the
  `TROOPS*.ENG` column order and troop types 0 … 6. **[V]**
* `Battle_Start` loads set A (`a2`); the skirmish and roster screens load set B
  (`a3`). Both sets have their own animation handlers
  give different poses-per-facing.
  state machine never uses `a3` at all: all six `a3` handlers are unreachable
  code.** §14.4. `crates/l2-view` draws `a2` at 32 pixels, which is right.

`0x00480F8B` then writes a sprite-sheet pointer into each figure at `+0x00`,
choosing by troop type and by figure byte `+0x2E` — **`+0x2E` is what selects
army A's bank from army B's**. Knights also get a horse sheet pointer at `+0x04`.
**[V]**

### 13.5 The figure frame layout

**[V]** A sheet is **eight facings of N poses, then eighteen shared frames**:

```
frame = facing * N + pose
  pose 0 … 5            walking, one pose every 4 ticks over a 24-tick loop
  pose 6 …              striking, from a per-troop cycle table
  pose N-1              standing
  pose 10 … 12          drawing a bow          (crossbowmen and archers only)

8 * N + 0 … 5           dying: six collapse frames; the corpse holds the last
8 * N + 6 …             shovelling (filling the moat): 4 half-facings of 3 frames
```

**Corrected: walking and striking were the wrong way round here**, and §13.8's
`+0x18` / `+0x19` row carried the same swap. §14.5 gives the evidence.

| troop | N | standing pose | strike cycle | strike frames | dying base | shovel base |
|---|---:|---:|---|---|---:|---:|
| peasants | 10 | 9 | `0,0,1,1,2,2,1,1,0,0` | 6 … 8 | 80 | 86 |
| crossbowmen | 13 | 9 | `0,0,1,1,2,2,1,1,0,0` | 6 … 8 | 104 | 110 |
| macemen | 12 | 11 | `0,1,2,3,4,4,3,2,1,0` | 6 … 10 | 96 | 102 |
| swordsmen | 12 | 11 | `0,1,2,3,4,4,3,2,1,0` | 6 … 10 | 96 | 102 |
| pikemen | 8 | 7 | `0,0,1,1,1,1,1,0,0,0` | 6 … 7 | 64 | 70 |
| archers | 13 | 9 | `0,0,1,1,2,2,1,1,0,0` | 6 … 8 | 104 | 110 |

from `Anim_WalkA2` (`0x00486D83`, walking), `Anim_StrikeA2` (`0x00486249`,
striking and standing), `Anim_StandA2` (`0x004872AE`, standing with the fidget),
`Anim_CollapseA2` (`0x00487CE4`, dying), `Anim_DyingA2` (`0x00487908`, shovelling,
named before its caller was read) and
`Anim_DrawBowA2` (`0x0048804A`), which all write the frame index to figure
`+0x10`. Strike cycles are `g_strikeCycleMace` (`0x004D9A00`), `g_strikeCycleBow`
(`0x004D9A28`) and `g_strikeCyclePike` (`0x004D9A50`), stepped every fourth tick
of a forty-tick loop; shovelling is `base + (facing & 6) / 2 * 3 + phase / 32`.

**[V]** `Anim_DyingA2`'s only caller is `BattleMan_StateFillMoat` (`0x00483FE1`,
state 9), so `8N+6` is a living man's band. The corpse (`BattleMan_StateDead`
`0x004830E9`) plays only `Anim_CollapseA2`'s six frames at `8N+0`. Knights:
`Anim_CollapseA2` (decomp 3103-3109) draws the standing pose; `Anim_DyingA2`
(3004-3006) returns with the frame untouched. The old "dying" label drew every
corpse from the shovel band.

**The layout closes with nothing spare.** Peasants: 0–5 walk, 6–8 strike (the
cycle's maximum is 2), 9 stand — ten. Macemen: 0–5, 6–10 (maximum 4), 11 —
twelve. Crossbowmen and archers: 0–5, 6–8, 9, and **10–12 the bow draw**, which
is exactly where `Anim_DrawBowA2`'s otherwise unexplained `+ 10` puts it —
thirteen. Pikemen at N = 8 are the one squeeze: the cycle's maximum is 1, so the
strike's second frame is the standing pose. Getting the two blocks the wrong way
round leaves the `+ 10` with nowhere to point.

**Why this is more than a decompiler reading.** Every one of the **36** shipped
`a2` sheets — six colours by six troop types — has exactly
`8 * N + 18` frames, and in all four handler groups the shovel base is exactly
`8 * N + 6`. Getting N wrong for any troop breaks both identities at once. The
corpus check is `crates/l2-view/tests/install/main.rs`.

Knights are the exception: their frame comes from an **8 x 8 `(body facing,
target facing)` table at `0x004D9C30`**
outward until it finds a non-zero entry. The sixteen live entries are spaced
three apart and top out at 53, which with the walk cycle's maximum of 2 reaches
frame 55 — and `A2*_knig.pl8` holds exactly 56 real frames plus four 2 x 2
stubs. `A2_horse.pl8` is 48 frames, eight facings of six, indexed from figure
`+0x11`. **[V]**

### 13.6 Where a figure is drawn

**[V]** `BattleFigure_Draw` (`0x004BDC31`):

```
screen = (mapXY - cameraXY) * tileSize + origin
       + g_walkOffset[facing][walking]
       + (tileSize/2 - spriteWidth/2,  8 - spriteWidth/2)
```

`g_walkOffset` is an 8 x 17 table of `(i32, i32)` at `0x004E4030` for 32-pixel
tiles and `0x004E3BF0` for 16, indexed by facing (`+0x18`) and sub-cell progress
(`+0x32`). Every entry is `(±(32 - 2*step), ±(32 - 2*step))` on the axes the
facing moves along, so all 136 entries collapse to one expression — asserted
against the bytes in `tests/install.rs`.

**This independently confirms the facing numbering.** Facing 0 is north, and its
offset is *positive* y: a figure walking north is drawn trailing to the south of
the cell it is entering. All eight signs are the negation of the facing's own
delta. That is a second source for section 2.1's `dirc` table.

The height term uses the sprite **width** for both axes
48-pixel man sits 8 pixels left of and 16 above his cell's corner. Reproduced

**`mapXY` is the cell he is walking *into*.** **[V]** `BattleMan_Step`
(`0x0048F1DD`) tries the cell first and walks second — §7 has the whole
function. The nine pictures of a crossing are the offsets 30, 26 … 2 behind the
new cell, then the cell.

**`l2_sim`'s runner crosses in that order now**, and `drawn_cell` is a plain
read of `mapX`/`mapY` and `walking` with nothing to compensate for. It used to
count `substep` 2 … 16 on the cell being left and call `enter` on the last one;
the renderer applied `g_walkOffset[facing][substep]` to the *old* cell, so every
man was drawn up to 28 pixels behind his own square and jumped a cell — units
*"reset on their square once as they move"*. C183 fixed the picture by drawing
from the cell the facing pointed into; **a compensation cannot fix an order**,
and two faults survived it:

* a step refused *after* the count put the man back on the square he never
  left — the original refuses before it walks;
* the runner re-chose his direction every tick of the count, so he could turn
  mid-crossing and be drawn jumping sideways — the original's `dirc` is fixed
  at the commit and the mid-crossing return is above the direction choice.

Measured over a 42-figure battle, 1,200 ticks, ~7,000–9,000 walking figure-ticks
(`no_drawn_man_ever_jumps_half_a_cell_in_one_tick`, in
`crates/l2-game/tests/battle_picture/main.rs`): drawn jumps of 16 pixels or more went
**1,317 → 504 → 324 → 0**. The 504 and the 324 are the same defect measured on
two scenarios; the last step is the runner taking `BattleMan_Step`'s order, and
the last fifteen of the 324 were figures engaged mid-crossing, which
`BattleMan_StateMelee` (`0x004831D8`) lets finish the crossing and we did not.
No `BattleMen_SwapPlaces` fires in that battle — a swap *is* a teleport in the
original, and one would have shown as a 32-pixel jump.

The drawing still reads the runner without writing it: a battle's saved bytes
are identical with and without painting.

### 13.7 Draw order

**[V]** Per frame: terrain pass, then figures, then a per-cell pass over the
viewport plus a one-cell ring that draws what overlaps the men and then that
cell's missiles, then the arches.

**Corrected: the overlap test is byte `+2` bit `0x80`, not byte `+1` bit
`0x04`** `FUN_004BD355`
(`0x004BD355`) is the whole pass — `FUN_004BD938`, `FUN_004BDA92`,
`FUN_004BDB95`, then the loop — and each flagged cell dispatches on its
graphic byte `+3`: zero to `FUN_004BD574` (an eight-frame banner out of
`A2_miss.pl8`), anything else to `FUN_004BD759`, which answers exactly four
codes and draws a **docked siege tower's stair** out of `Engine.pl8`. §13.11.

**Then the arches.** **[V]** `FUN_004BC142` (`0x004BC142`) calls `FUN_004BD07F` (`0x004BD07F`)
after that pass: every cell in view with byte `+1` bit `0x04` is drawn from slot 0, so a
gate's arch and the roof over its passage cover men, engines and missiles. The terrain pass
(`0x004BCBDC`) skips those cells. The bit is set by structure codes 5, 8, 10, 11 and 12 (§3.0.1).
`l2_view::scene::draw_arches`, C439.

Figures are collected if they lie within one cell of the viewport
(`0x004BD938`), **bubble-sorted by map y ascending** (`0x004BDA92`) and drawn in
by y reproduces it. Both read `mapX`/`mapY`, the cell a walking man is entering.

**Every sprite is clipped to the viewport.** **[V]** `FUN_004BC020` stores
`DAT_004E6564 = 0`, `DAT_004E5D54 = 480`, `DAT_004E5D48 = 24` and
`DAT_004E5D6C = 472` beside the geometry, and `BattleFigure_Draw`, the horse
(`FUN_004BE4DF`) and the tile overlay blit all call
`Clip_Horizontal(DAT_004E6564, DAT_004E5D54)` / `Clip_Vertical(DAT_004E5D48,
DAT_004E5D6C)` before blitting. A man in the top row is drawn 16 pixels above
his cell and a man one cell outside the view is still collected, so the clip is
what keeps them out of the menu bar, the right column and the strip under the
field. **Ours had no clip**, and nothing on our battlefield screen repaints those
pixels, so every man who passed an edge left his picture there: the *"ghosting"*.
`l2_view::scene::FIELD_CLIP`.

**The palette.** **[V]** `Res_LoadStatic` (`0x00499859`) preloads
`t32_bat1.256` into `0x00568EE0` and `t32_stn1.256` into `0x005675A0` (records 2
and 1 of `g_preloadTable`, `0x004D9F48`); `Screen_DrawBattlefield`
(`0x004233F7`) ends with `Palette_Set(0x568EE0)` for a field battle and
`Palette_Set(0x5675A0)` for a siege. `Palette_Set` (`0x004B0AB5`) copies the
triples ×4 and forces entry 0 black; no remap, shade or dither table
on this path. `Battle_LoadAssets` reads no `.256` at all. Ours named
`T32_bat1.256` and loaded it into no table the presenter reads
shown through `base01.256`: a grass index 77 is `(64, 85, 12)` in the first and
`(0, 97, 190)` in the second.

### 13.8 Figure and cell fields this section adds

New, and not in section 2 or section 3:

| Off | Ev | Meaning |
|---|---|---|
| figure `+0x00` | [V] | pointer to this figure's sprite sheet, set by `0x00480F8B` |
| figure `+0x04` | [V] | pointer to the horse sheet, knights only |
| figure `+0x0E` | [V] | **animation phase**. Counts up and wraps at a bound the state handler chooses: `0x27` walking, `0x17` attacking, `0x5F` shovelling (`Anim_DyingA2`) |
| figure `+0x10` | [V] | **sprite frame index**, what the renderer draws |
| figure `+0x11` | [V] | horse frame index, knights only |
| figure `+0x19` | [V] | a **second** facing byte. `+0x18` drives the sub-cell offset and the **walk** frame; `+0x19` drives the **strike** frame and is the column of the knight table. `+0x0D` is a copy of it, written at the end of every animation handler. **Corrected:** this row used to attach `+0x18` to the attack and `+0x19` to the walk, |
| cell `+2` bit `0x01` | [V] | dirty; the renderer clears it after drawing |
| cell `+2` bit `0x02` | [V] | set on the viewport border |
| cell `+2` bits `0x1C` | [V] | tileset selector: 0 picks **slot 0** of the battle asset table and 4 picks **slot 1** — see §13.2a. A field battle's slot 1 is `t32_bat2.pl8` at size 0 and no cell ever asks for it; a siege's is `t32_stn2` / `t32_wod2` and most of the map does |
| cell `+2` bit `0x80` | [V] | **an overlap sprite belongs on this cell.** `FUN_004BD355` branches on the frame byte: zero takes `BattleBanner_Draw` (`0x004BD574`), anything else `FUN_004BD759(gfx)`. Two writers — `Battlefield_BuildCastle`'s structure code 6 (the keep, whose frame byte **is** zero in both tables) and `FUN_00491492`'s docked tower, which writes a stair code. So the bit is not "drawn this frame"; the pass sets `+2` bit `0x01` for that |

Section 2.1's `+0x0C` — "animation phase, seeded as `(index*9 + x*16) & 0x3F +
0xB4`" — is **not** the counter the animation handlers step; they step `+0x0E`.
**It is now established:** `+0x0C` is the *fidget period* and `+0x0B` its
counter, and §2.1 has been rewritten. See also §14.5, which corrects the frame
layout above.

### 13.9 What is not established here

* **The frame rate.** Still open, as section 11 says. Poses advance every four
  ticks and a walk cycle is forty ticks, but nothing converts a tick to a second.
* ~~**Which sprite set (`a2` or `a3`) the battlefield uses at which zoom.**~~
  Settled: the `a3` animation handlers are unreachable — §14.4.
* **Why `Anim_DrawBowA2` reads `g_mapRotation`**, which is the *campaign* map's
  orientation. §14.8. It is the only function in the battle that does.
* **The LFSR seed** a battle starts from, and therefore which grass tile any
  particular cell gets.
* ~~**Missiles, siege engines and the panel.**~~ Settled and built — §13.11 for
  the six painters and the frame map. ~~`FUN_004BD574`'s banner~~ is built too:
  the keep cell, `shield × 8 + phase + 0x21` out of `A2_miss.pl8`, `C209`.
  `Misc_bat.pl8` is the right column's chrome and is drawn by
  `l2_game::screens::battlefield`, not by this pass.
* **Nothing has been compared against the original's framebuffer.** Every claim
  here is arithmetic over the binary and the shipped art. The renderer produces
  an indexed 640 x 480 buffer so that comparison stays possible, but
  it has not been made — D8 blocks driving the original's UI
  route has not been taken this far.

### 13.10 Reproduction

```powershell
# decompile and dump, into tools/view/out/ (gitignored)
powershell -File tools/view/ghraw.ps1 -postScript VBDecomp out.c 0047b8b2 004bdc31
powershell -File tools/view/ghraw.ps1 -postScript VBDump   t.txt bytes 4d7540 1024
```

```bash
# every check in 13.2 - 13.6, headless, no window and no process
LORDS2_DIR="$LORDS2_DIR" cargo test -p l2-view

# watch one
cargo run -p l2-view -- --battle "$LORDS2_DIR" 1
```

Ghidra scripts live in `ghidra_scripts_view/` (`VBDecomp`, `VBRefs`, `VBDump`,
`VBCallArg`), kept separate from `ghidra_scripts_battle/` so parallel agents do
not edit the same files.

---

### 13.11 Missiles and siege engines, end to end  **[V]**

The two sheets §13.9 listed as located and undrawn. `docs/decisions.md`
`C202`; built in `crates/l2-view/src/missiles.rs` and
`crates/l2-view/src/engines.rs`.

**One sheet for all the missiles and one for all the engines, and neither is a
colour.** `FUN_00480F8B` (`0x00480F8B`) writes `DAT_00566518` into all hundred
missile records' `+0x00`, and gives troop types **7, 8, 9 and 10 the same
`DAT_00553250` in both banks** — slots 6 and 8 of the asset table at
`0x004DA550`, `a2_miss.pl8` and `engine.pl8`. The catapult's arm is a second
sprite from slots 9 and 10, `catarm1.pl8` and `catarm2.pl8`.

#### The six painters

| function | draws | sheet |
|---|---|---|
| `FUN_004BEED4` (`0x004BEED4`) | every missile in flight, by walking cell byte `+6` | `A2_miss.pl8` |
| `BattleFigure_Draw` (`0x004BDC31`) | an engine's carriage | `Engine.pl8` |
| `FUN_004BE7BE` (`0x004BE7BE`) | the catapult's **arm**, over the carriage | `Catarm1/2.pl8` |
| `FUN_004BEAB9` (`0x004BEAB9`) | a ram's beam, two strips, **only in state 14** | `Engine.pl8` |
| `FUN_004BD759` (`0x004BD759`) | a docked tower's stair, over the men | `Engine.pl8` |
| `FUN_004BD574` (`0x004BD574`) | an eight-frame banner, `shield × 8 + 0x21` on `g_pulse80` | `A2_miss.pl8` |

#### `A2_miss.pl8`, 81 frames

| frames | what | written by |
|---|---|---|
| 0 … 7 | an arrow, by flight direction `+0x2E` | `BattleMan_FireMissile`, once at spawn |
| 8 … 15 | a crossbow bolt | the same |
| 16 | the catapult shot — **no direction** | `BattleMan_StateEngineFire` (`0x004843BC`) |
| 17 … 24 | catapult debris, `DAT_004D9950[ttl >> 1]` | `Missile_UpdateAll`, every tick |
| 25 … 40 | a burning cell, `DAT_004D99A8[ttl >> 4]` | the same |
| `0x21 + shield × 8 + 0 … 7` | the banner | `FUN_004BD574` |
| — | **class 7, boiling oil: not drawn at all** | — |

The banner block ends on frame 80 with the sixth shield, which is what closes
the file. Debris and fire count *down* through their tables, so the picture
walks 17 → 24 as rubble settles.

#### `Engine.pl8`, 46 frames, and `Catarm1/2.pl8`, 20 each

Three functions write an engine's frame — `FUN_00488436` (from `Anim_WalkA2`),
`FUN_00488793` (from `Anim_StrikeA2`, `Anim_StandA2`, `Anim_DyingA2`,
`Anim_DrawBowA2`) and `FUN_0048895E` (from `Anim_CollapseA2`
state handlers 12 … 15). The first two differ only in whether a tower's
`polarDirc` is recomputed; the third is the one that changes the picture.

| frames | size | what | formula |
|---|---|---|---|
| 0 | 88 × 122 | the ram, every facing | `0` |
| 1 … 4 | 96 × 96 | the siege tower | `(polarDirc >> 1) + 1` |
| 5 … 12 | 128 × 120 | the catapult's carriage | `dirc + 5` |
| 13 … 21 | 48 × 35 | the ram's lower beam strip | `+0x11 + 0x0D`, `FUN_004BEAB9` |
| 22 … 30 | 48 × 22 | its upper strip | `+0x11 + 0x16` |
| 31 … 34 | 96 × 96 | a docked tower's stair | `FUN_004BD759`, by gfx code |
| 35 … 40 | 32 × 32 | a pot of oil, idling | `(animPhase >> 3) + 0x23` |
| 41 | 32 × 32 | **nothing reaches it** | — |
| 42 … 45 | 32 × 32 | a pot of oil, pouring | `(polarDirc >> 1) + 0x2A` |

The arm is `dirc % 4 × 5 + g_horseWalkCycle[animPhase >> 2]` out of
`catarm1.pl8` for `dirc < 4` and `catarm2.pl8` otherwise: four facings of five
poses is each file's twenty. `g_horseWalkCycle` (`0x004D9C08`) is the
**horse's** curve, reused — and `FUN_0048895E` steps `animPhase` only while
`swingTimer >= 100`, so the arm is still while the crew winds and arcs over
during the eighty ticks after the shot.

**Every block was derived from the code and then found to be one sprite size in
the file.** That is a second, independent witness: no wrong base reproduces it.

#### Where a missile is drawn

```
screen = origin + (missile[+0x0A] − camX·0x20, missile[+0x0C] − camY·0x20) + tileSize/2
```

**A missile's position is already in pixels** — `+0x0A`/`+0x0C` are
thirty-seconds of a cell and a battle tile is 32 pixels — and
sprite-width centring**, where every figure has one. `DAT_004E5D44` is
`param_11 / 2`, stored by `FUN_004BC020`.

A class-5 record also takes one of sixteen `(i32, i32)` offsets at
`0x004E4470`, chosen by `DAT_004E5B1C`: a render-side global, pre-incremented

Cell byte `+6` is the head and missile `+0x04` the link; `Missile_LinkToCell`
appends to the tail and `Missile_UpdateAll` relinks slots 1 … 100 ascending
so an eleventh missile on one cell is not drawn.

#### The engine y nudges

`BattleFigure_Draw` adds one more offset, on y only and to two troop types:
**`+0x0C` for a ram (9), `+8` for a pot of oil (10)**. Nothing for a catapult
or a tower

#### What `FUN_004BD759` is

`FUN_00491492` (§17.6) writes `DAT_004D9DD0[k + polarDirc × 9]` into the
graphic byte of every cell of a docked tower's 3 × 3 and sets byte `+2` bit
`0x80` on the **centre**. The four centre codes read out of that table are
`0x49`, `0x4C`, `0x61`, `0x64` — exactly the four `FUN_004BD759` answers, and
each maps to one of `Engine.pl8` 31 … 34. So the tower's top is redrawn over
the men once the tower itself is gone.

## 14. The dispatch tables, read end to end

Sections 1–13 were assembled function by function. This one was assembled by
**constraint propagation**: pick something that cannot lie — a dispatch table
read out of the file — and let each slot's index constrain what the function in
it can be. Where the prediction held, the survivor became an anchor for its
neighbours. Where it failed, the failure is recorded, because that is the only
part of the method that is evidence about the method.

The anchors this section rests on, in order of how much work they did:

1. **`g_troopTickTable` and `g_manStateTable`, read out of `Lords2.exe`.** A
   slot index is a fact, not a guess.
2. **The frame counts of the shipped `.pl8` sheets.** Numbers from outside the
   binary, which is the one thing `decisions.md` C3 could not have had.
3. **The `Cell_TryEnter` return vocabulary**, already **[V]** in §3.
4. **`BattleDebug_Panel`'s own field labels**, §0.

### 14.1 `g_troopTickTable` names itself

`0x004D9140`, eleven function pointers and a null. Slot *t* is the per-frame
handler for troop type *t*, and each one reloads that type's constants into the
figure before tail-calling `g_manStateTable[state]`. The constants are §6.1's
table, and **all eleven handlers agree with all eleven rows**:

| # | function | name | recovery | heavy blow | armour |
|---:|---|---|---:|---:|---:|
| 0 | `0x004825D1` | `TroopTick_Peasant` | 6 | 0 | 0 |
| 1 | `0x004826B0` | `TroopTick_Crossbowman` | 8 | 0 | 12 |
| 2 | `0x00482789` | `TroopTick_Maceman` | 12 | 300 | 12 |
| 3 | `0x00482862` | `TroopTick_Swordsman` | 12 | 100 | 35 |
| 4 | `0x0048293B` | `TroopTick_Pikeman` | 30 | 0 | 35 |
| 5 | `0x00482A14` | `TroopTick_Archer` | 6 | 0 | 0 |
| 6 | `0x00482AED` | `TroopTick_Knight` | 16 | 200 | 25 |
| 7 | `0x00482BC6` | `TroopTick_Catapult` | 20 | 0 | 33 |
| 8 | `0x00482CA8` | `TroopTick_SiegeTower` | 15 | 0 | 35 |
| 9 | `0x00482D8A` | `TroopTick_BatteringRam` | 30 | 0 | 50 |
| 10 | `0x00482E6C` | `TroopTick_Oil` | 8 | 0 | 40 / 25 |

**[V]** — a check that could have failed eleven times over. A wrong table order
scatters the constants across the wrong troops; a wrong reading of §6.1 would
disagree somewhere. Neither happens.

They also settle the `animSet` column §2.2 records as **[D]**: 1, 1, 2, 3, 2, 1,
4, 0, 0, 0, 0. That maps one-to-one onto §6.1's exchange lengths — animSet 1 is
40 ticks, 2 and 3 are 80, 4 is 120, 0 is a siege engine with no exchange.

### 14.2 `g_manStateTable` has eighteen slots and all eighteen are named

`0x004D9170`. The bound is the game's own: every tick handler above tests
`state < 0 || state > 0x11` and calls `BattleMan_Destroy` outside it, and slot
18 is the first entry of `g_battleUnitOrderField` — the two tables are adjacent.

| # | function | name | Ev |
|---:|---|---|---|
| 0 | `0x00482F86` | `BattleMan_StateNone` — `ret` | [V] |
| 1 | `0x00482F91` | `BattleMan_StateDelay` | [V] |
| 2 | `0x004830E9` | `BattleMan_StateDead` | [V] |
| 3 | `0x0048314E` | `BattleMan_StateWalk` | [V] |
| 4 | `0x004831D8` | `BattleMan_StateMelee` | [V] |
| 5 | `0x004832EA` | `BattleMan_StateIdle` | [V] |
| 6 | `0x00483A88` | `BattleMan_StateAttackWall` | [V] |
| 7 | `0x00483CE1` | `BattleMan_LookForMelee` | [V] |
| 8 | `0x00483E55` | `BattleMan_StateChase` | [V] |
| 9 | `0x00483FE1` | `BattleMan_StateFillMoat` | [V] |
| 10 | `0x004842C6` | `BattleMan_StateEngineWalk` | [I] |
| 11 | `0x0048437E` | `BattleMan_StateEngineHalt` | [I] |
| 12 | `0x004843BC` | `BattleMan_StateEngineFire` | [V] |
| 13 | `0x004849FC` | `BattleMan_StateEngineWork` | [I] |
| 14 | `0x00484A0C` | `BattleMan_StateRamGate` | [V] |
| 15 | `0x00484B89` | `BattleMan_StateEngineDead` | [V] |
| 16 | `0x00484BEE` | `BattleMan_StateUnused16` — `ret` | [I] |
| 17 | `0x00484BF9` | `BattleMan_StateCloseToAttack` | [V] |

The **[I]** rows live in `docs/hypotheses.json`, not `symbols.json`.

**§2.2's state list had two entries wrong**, and both are the kind of error a
propagating network catches and a reading does not:

* **State 6 is not "blocked".** It is a figure hitting the castle wall it just
  walked into. A figure gets there from `BattleMan_Step` when
  `BattleMan_TryStepDir` returns **5**, and §3 already established **[V]** that
  `Cell_TryEnter` returns 5 for cell flag `0x20` against a non-zero side.
* **State 9 is the moat fill**, not "siege-wall movement". `docs/battle-ai.md`
  §5 already said so; §2.2

Two more states carry the game's own vocabulary. **State 1 is the wait state**:
it counts `delay` (`+0x30`) down and restores `dly state` (`+0x2F`) — the two
labels `BattleDebug_Panel` prints — and `BattleMan_Step` is the writer at the
other end, saving the current state and setting `delay` to `(other & 1) + 1`
when a friendly figure blocks the step. **State 2 is a corpse**: it steps the
collapse animation and counts `+0x173` to 80 before freeing the slot, a wreck's
too: state 15, its siege-engine twin at 120, is never written (C405). `+0x173` is a field §2.3 does not list.

### 14.2a State 17 closes, shoots its own arrows, and holds  **[V]**

`BattleMan_StateCloseToAttack` (`0x00484BF9`; slot 17 is the dword at `0x004D91B4`,
its one absolute reference). It is the shooting state a player reaches by sending a
missile unit **onto an enemy**, and it never calls `BattleMan_FireMissile`: it carries
its own copy of the spawn, the band scaling, the eight launch steps and both sounds.
`l2-sim`: `runner::close_to_attack_tick`.

**Who enters it.** Two writers.

* `Formation_SendFigure` (`0x00489B8D`): a figure with weapon class 1 or 2, when
  `DAT_005681FC` holds a figure of another owner **or** the unit's `targetCell` (`+0x30`)
  is set. Its walk destination becomes its own cell. `DAT_005681FC` is the occupant of
  the **unit's** destination, cached by `Formation_RectIsClear` (`0x00489F9D`) before any
  slot is assigned — so every bow and crossbow in the unit takes the same target.
  `l2-sim` read the slot's occupant until this section was written, which put almost
  nobody into state 17.
* `Order_ShootAtUnit` (`0x0048C974`): every figure of an AI unit that `Missile_FindTarget`
  found a target for, unless the shooter stands on surface 1 and the target on surface 5.

**One frame**, in the handler's order:

| test | does |
|---|---|
| unit `reTarg` > 0, unit not human, figure not `engaged` (`+0x183`) | `reTarg = 50`. `Battle_UpdateAllUnits` has already counted it down this frame, so a shooting AI unit's reform is **held**, and runs out 50 frames after its last figure stops |
| target's `owner == 0` and `targetCell == 0` | walk to its own cell; on arrival (`stepFlags & 2`) state 5 |
| `stepFlags & 1` clear — between cells | keep walking |
| `range >> 3 < Dist_Chebyshev + 2` — out of range | walk at the target, or stand if `movStraff`; `engaged = 1` |
| otherwise | face it; `+0x180` += 1; past `reloadTicks`, loose |

**The loose** clears `engaged` and the reload counter, sets `movStraff`, sets the
figure's and the unit's `firing` to 120, **writes the unit's `targX`/`targY` to the
shooter's own cell**, and spawns at the target's current cell with `+0x44 =
targetCell`. The blocked counter is seeded `((Gtime + figure) & 0x10) + 4` where
`BattleMan_FireMissile` seeds `(figure & 0x10) + 4`; `Gtime` is `DAT_0057C998`, the
debug panel's own label. After the launch steps it plays slot 9 for class 2 and 7 for
class 1, **reading the class byte back out of the record** — a shot the launch steps
retired has been zeroed by `FUN_0046EB78`, and is silent.

**What a player sees.**

* **An archer shoots from its range less two cells**: 13 for a bow, 6 for a crossbow.
  That is how far it will *walk to*, where state 5's `Missile_FindTarget` is how far it
  will *look* (15 and 8).
* **After its first shot it holds its ground.** `movStraff` is cleared only by
  `BattleUnit_Order`, so a target that steps back out of range is let go until the unit
  is ordered again. `movStraff` has no symbol; `mov straff` is the debug panel's label
  (`00420000.c:1521`).
* **A shooter keeps aiming at a body for 80 frames.** `BattleMan_StateDead` frees the
  slot past 80, and `owner == 0` is the only
  test that lets go. Then it drops to state 5 and picks its own targets. A target
  a soldier picks himself is shot at as long `[V]` (C405).
* **A body fills its cell for as long.** Only `BattleMan_Destroy` (`0x0046EBE4`) clears
  the cell's figure byte. Nobody walks through, and an enemy's body holds a soldier who comes beside it (`docs/bugs.md` B346) `[V]` (C405).
* **An archer or crossbowman waiting in state 1 shoots until 5 ticks of the wait are left** (`BattleMan_StateDelay`
  `0x00482F91`, `00480000.c:1305`) `[V]` (C405).
* **The unit's destination follows its shots**, so its next reform forms it up where it
  last shot from.
* `Missile_Step` writes `engaged = 1` on the shooter when a blocked shot is given up and
  when a shot runs out of range.

**Not built: the cell arm.** `BattleUnit_Order` writes `targetCell` on one branch only
— a side-0 missile unit ordered at a cell with no figure target and the woodland
argument set — and parks figure 0 on the cell as a stand-in target. `Missile_Step` then
sets surface 15 alight from `+0x44` (on any cell for an AI shooter, on that cell only
for a human's) and zeroes `targetCell` and figure 0's owner. That is fire.

**What the no-orders pair says.** `$LORDS2_FIXTURES\noorders-start.sav` is the
battle screen the frame it opened and `noorders-end.sav` the campaign map after it: the
player's 52 men (2 peasants, 25 swordsmen, 25 archers, `g_units` slot 5 `+0x168`) against
a county levy of 129 (69 peasants, 60 archers, slot 6), and **the player gave no order at
all**. The defence held — slot 5 free, county 1 `owner` still 0, `population` 388 → 448,
realm 1 `strength` 4 → 3 — so **60 of its 129 walked home**. `[V]`
`crates/l2-game/tests/seam/no_orders.rs` fights it unordered over eight seeds: the
defence holds all eight and the player's army is destroyed in every one; the defence
keeps 60 of 129, the save's count, in 3,799 ticks on a featureless field and 5,199 on the save's (C406). The eight are identical — with no order issued
nothing in this position reads the seed, which is a finding about the position and not
about the seed.

**State 17 is not reached on the featureless field.** All 260 arrows leave state 5, 57 of
them before the first blow. On the save's own field a few leave state 17. An AI archer closing before contact needs the
order arm of `UnitOrder_FieldFoot` (`docs/battle-ai.md`).

### 14.3 How a castle comes down

Not written down anywhere before. Two accumulators, and they are not
interchangeable:

| | counter | fed when | threshold | effect |
|---|---|---|---:|---|
| rampart | `g_wallHitsRampart` `0x00554034` | the figure stands on surface **5** — the bailey, or a stretch already opened (§3.2) | 5,000 (`5000 <`) | **`Wall_Smash` opens the whole 9 × 9 around the attacker**, the counter **resets**, `_DAT_0055307C` + 1; **no score** |
| gate | `g_wallHitsGate` `0x00568DA4` | anything else | 20,000 (`20000 <`) | one-shot: `_DAT_00569588` = 1, the **same 9 × 9** comes down, and `g_siegeApproachScore` and `g_siegeBreachScore` both + 4; a man's hit adds the 4 again every time while the counter is past 20,000, a ram's does not (`BattleMan_StateAttackWall`, `BattleMan_StateRamGate`) |

> **Both thresholds call `FUN_0049694F(mapX, mapY, 4)` — `Wall_Smash` — and this row used to say
> *"that patch becomes surface 4"*, which is wrong twice.** It is not one patch: the radius is 4,
> so the square is 9 × 9 and *every* cell in it carrying flag `0x20` or `0x40` is opened. And it is
> not surface 4: the routine writes **5**, joining the hole to the bailey behind it. The elevation
> is deliberately left alone — flattening a cell is `Wall_Collapse`'s job and a different function.
> `docs/decisions.md` `C100`. A one-cell breach is a funnel an army cannot press through, and
> `crates/l2-sim` had one.
>
> `_DAT_0055307C` is not the moat flag either — see §14.3c.

A man on foot adds **1** per frame; a battering ram in state 14 adds **20**. So
one ram opens a gate in a thousand and one frames where a lone swordsman needs twenty thousand and one.
The gate breaks once; the rampart counter resets, so a wall can be chewed through repeatedly.
Surface 4 is what `Siege_FindCellSurface4` then hunts for, which is how the
order layer learns the wall is down.

State 14 is reachable **only by a ram**, and that is a fact, not a
reading: `BattleMan_TryStepDir` sends any siege engine to `Cell_TryEnterEngine`,
whose two leaf tests — `Cell_TryEnterEngineOrtho` and `Cell_TryEnterEngineDiag`,
sweeping the engine's leading edge from `g_engineEdgeOrtho` (three cells for a
orthogonal step) and `g_engineEdgeDiag` (five for a diagonal one, which is what a
3 × 3 footprint exposes, and a second statement of that footprint) — return `6` for a cell flagged `0x20` or `0x40` **only when
`troopType == 9`**. `Cell_TryEnter` itself never returns 6, and `6` is the one
value `BattleMan_Step` turns into state 14.

`Cell_TryEnter` also carries a flag §3 does not list: **`0x08` is impassable for
side 4 and occupied for side 0**, and it raises `0x00553F3C` on the way
past. A side-4 figure entering a **surface-7** cell — the bridge — calls
`0x0048551D` first.

### 14.3a `0x00553F3C` is a **third way to win a siege**

The flag above is not bookkeeping. `Battle_CheckOutcome` (§7.3) tests it inside
the siege arm and, when it is set, ends the battle with **army A — the besieger
— as the winner**. Its only writer is the `0x08` arm of `Cell_TryEnter`, and it
fires only for a side-4 figure.

So: **an attacker does not have to kill the garrison.** Getting one man to a
cell carrying flag `0x08` wins the siege outright, with the defenders standing.
`[V]` off the instructions: `test al, 8` at `0x00490C09`, `cmp eax, 4` on the
side at `0x00490C26`, the write at `0x00490C2F`, and `Battle_CheckOutcome`'s read
at `0x00478014`. The arm is reached only for a cell within one level of the man,
with no figure on it and neither `0x10` nor `0x80` (`test al, 0x90`,
`0x00490BA0`), so an engine's 3 × 3 over the cell shuts it. No count of men, no
timer. An engine cannot take it: neither leaf of `Cell_TryEnterEngine` tests
`0x08`. Issue 239.
`[D]` for the mechanism — one write, one read, both unambiguous — and `[I]` for
reading the cell as the keep's door, which is what `Battlefield_BuildCastle`'s
structure codes and `L2.eng` 214/1 (*"Get your soldiers inside the castle to
fight the defenders"*) suggest and neither states.

Nothing before today had this. `armies.md` §7.3 listed the arm as *"the escape
tile flag `DAT_00553F3C`"* without saying who escapes or what it settles; it is
neither an escape nor the defender's.

### 14.3b Flag `0x40` is the drawbridge

`docs/battle-ai.md` §6.3 describes the defender's routine at `0x00496B9F` as a
one-shot latch that *"scans for any cell carrying flag `0x40`, and if one exists"*
lays down a patch of passable ground — and calls the drawbridge reading `[I]`,
because nothing outside the code said so.

The shipped `Readme.txt` says so. *Drawbridge (pg95)*: **"Only the
Stone and Royal castles have drawbridges. Within a siege, drawbridges can not be
closed once they have been opened."** Both halves land: a routine written as a
search that can *fail* is exactly what a feature only two of five castle types
have needs, and *"cannot be closed"* is the latch. **[V]**

The same document settles two more readings in this chapter:

* *Battering Rams*: **"Battering rams are only effective at attacking either
  gatehouses and keeps."** §14.3's two accumulators say the same thing from the
  other side — a ram cannot stand on a rampart, so the only counter it can ever
  feed is the gate's.
* *Siege Towers*: **"Once siege towers reach a wall and 'dock' with it, they can
  not be moved again."** **Located, §17.6.** This bullet called the rule
  unlocated, having looked in `UnitOrder_SiegeAttTower` and in the mover's
  obvious arms. It is `FUN_00491492`, which the mover calls when an engine's step
  is refused: a tower that docks is handed to `BattleMan_Destroy` and a ramp is
  written where it stood. It cannot be moved again because it is no longer a
  figure.

### 14.3c `_DAT_0055307C` counts gaps in the wall, and it is seeded per castle  **[V]**

Six sites, and they settle a field `crates/l2-sim` had called *"the moat flag"* on no evidence:

* **initialised** by `Battlefield_BuildCastle` as `(g_castleLevel == 0 || g_castleLevel == 3) ? 1 : 0`
  on the campaign path, and on the other path from a twenty-entry `int32` table at `0x004D4A98`
  holding `1 0 0 0 0 1 0 0 1 0 1 0 0 0 0 0 0 1 1 1` — one entry per castle layout, seven of twenty
  set. Two sibling flags are seeded from the same place: `DAT_00542CD4` (the layout flag two order
  handlers jump `orders` to 100 on) from `0x004D4AD8`, and `DAT_0057CB48` from `0x004D4A18`;
* **incremented** by `BattleMan_StateAttackWall` and `BattleMan_StateRamGate`, in both cases at the
  5,000 rampart threshold, beside `Wall_Smash` and the counter reset.
  touch it**;
* **read** three times — `BattleMan_StateRamGate` sends a ram off the wall at `1 < it`, and
  `Order_ToCastleObjective` and `UnitOrder_SiegeDefMissile` both branch on `it < 1`;
* and **carried between assaults** at county `+0x1F0` by the pair `Siege_RecordCastleDamage` /
  `Siege_RestoreCastleDamage`.

The seed rules the old name out on its own: a moat appears at castle levels 1, 3 and 4 only and this is
set at levels **0 and 3**. `[V]` on the writers and readers; `[I]` on *"a gap in the outer wall"*
as against some other per-layout property a rampart breach also creates.
`docs/decisions.md` `C102`.

### 14.4 The six `a3` animation handlers are unreachable code

Twelve animation functions sit in `0x00486249 … 0x00488240` in six adjacent
pairs, reached through six sixteen-byte thunks at `0x004861E9 … 0x00486239`.
Every thunk calls the *first* of a pair. The second of every pair has **no
caller and no table entry anywhere in the binary**, and is otherwise the same
code with four constants substituted.

| a2, live | a3, unreachable | what changes |
|---|---|---|
| `Anim_StrikeA2` `0x00486249` | `Anim_StrikeA3` `0x004867CC` | N 12/13/8/10 → 7/8/5/6 |
| `Anim_WalkA2` `0x00486D83` | `Anim_WalkA3` `0x0048702F` | phase wrap `0x17` → `0x0B` |
| `Anim_StandA2` `0x004872AE` | `Anim_StandA3` `0x004875F7` | the same N substitution |
| `Anim_DyingA2` `0x00487908` | `Anim_DyingA3` `0x00487AF6` | base 102/110/70/86 → 57/65/41/49 |
| `Anim_CollapseA2` `0x00487CE4` | `Anim_CollapseA3` `0x00487EB1` | base 96/104/64/80 → 56/64/40/48 |
| `Anim_DrawBowA2` `0x0048804A` | `Anim_DrawBowA3` `0x00488240` | N 13 → 8, base +10 → +6 |

**This is the shape of C3 — six things matching six other things — so it is
anchored outside the binary, in the shipped art:**

* The `a3` sheets hold `8 * N + 13` frames for N = 6, 8, 7, 7, 5, 8: `A3*_psnt`
  61, `A3*_cros` 77, `A3*_mace` 69, `A3*_swor` 69, `A3*_pike` 53, `A3*_arch` 77.
  Those are exactly the six frames-per-facing the `a3` handlers use.
* `Anim_DyingA3`'s bases are `8 * N + 1`, and `13 − 1 = 12` = four half-facings
  of three shovelling frames, the same twelve as `a2`.
* `Anim_CollapseA3`'s bases are `8 * N + 0` and it plays **one** frame, not the
  six `a2` plays — which is all the remaining space allows.
* `Anim_StrikeA3` writes `horseFrame = dirc` where `a2` writes `dirc * 6`.
  `A3_horse.pl8` has **8** frames; `A2_horse.pl8` has 48.

Five identities over four troop groups, none of them from the code. The **[V]**
claim is that these are the `a3` handlers *and* that nothing calls them. What is
**not** established is why they were compiled in: the skirmish and roster screens
do load the `a3` sheets (§13.4), so something draws them — not this state machine.

### 14.5 Walking and striking were the wrong way round

§13.5 is corrected above. Five agreements, no two of the same kind:

1. `Anim_WalkA2` gives poses 0…5 over a 24-tick loop and is called at the **top**
   of `BattleMan_StateWalk` and `BattleMan_StateChase` — the two states that walk.
2. `Anim_StrikeA2` gives poses from base 6 and is called at the top of
   `BattleMan_StateMelee` and `BattleMan_StateAttackWall` — the two that hit.
3. `BattleMan_StateMelee` calls `Anim_WalkA2` **only** when `BattleMan_Step`
   reports the figure moved; `BattleMan_StateWalk` calls `Anim_StandA2` when it
   did not. Under the old labelling a walking figure would play the attack every
   frame and a duelling figure would attack only while shuffling sideways.
4. `Anim_StrikeA2` plays the cycle only while the figure holds the **attacker**
   role (`+0x185 == 1`) and otherwise shows the standing pose — §6.1's
   attacker/defender mechanic, drawn.
5. The index space closes only one way round. Crossbowmen and archers have
   N = 13: walk 0–5, strike 6–8, stand 9, **bow draw 10–12**. That is where
   `Anim_DrawBowA2`'s `+ 10` points, and there is nowhere else for it to point.

`Anim_WalkA2` reads `dirc` (`+0x18`); `Anim_StrikeA2` reads `dirc2` (`+0x19`).
§13.8's row had those two the other way round as well, for the same reason.

The five cycle tables and four draw curves tile `0x004D9A00 … 0x004D9C08`
exactly — five of `0x28` then four of `0x50` — which is a second reason to
believe the `a3` pairing: the `a3` tables are in the block, sized like the
others, and nothing reads them.

### 14.6 `+0x0C` is the fidget period

§13.8 recorded that `+0x0C` is seeded at creation and is not the counter the
animation steps, and left it there. It has one writer (`BattleMan_Create`) and
two readers, both `Anim_Stand*`. `+0x0B` counts up each frame and, when it
passes `+0x0C`, resets and turns `facingDrawn` one step — one way on an even map
x, the other on an odd one. The seed is `((index * 9 + x * 16) & 0x3F) + 0xB4`,
so **180 to 243 frames**. A rank of men standing still shuffles, and no two
neighbours shuffle together.

### 14.7 The missile flight is a Bresenham line

`Missile_SetupLine` (`0x00493CB9`), called by `Missile_Spawn`, writes `|dx|` to
missile `+0x20`, `|dy|` to `+0x24` and `2 * min − max` to the error term at
`+0x28` — **and 0 when the two are equal**, the perfect diagonal — then snaps
the flight direction `+0x2E` to the nearer octant when one axis is more than
twice the other. The snap moves the *direction* only, never the position; it
matters because `dir` is what the missile coasts along once its line is spent.
`Missile_StepError` (`0x00493B61`) is one error update per sub-step over the
**remaining** counts, not the original ones (they shrink together, so the
slope it re-derives is the same slope), and it decrements the major axis.
`Missile_StepTowardTargetX` / `…Y` move the 1/32-cell position one unit at a
time. `Missile_OffMap` retires a missile that leaves 0…79 in either axis — the
battlefield bound again. `Missile_LinkToCell` and `Missile_ClearCellLists` are
the two ends of the per-cell missile list §3 records at cell byte `+6`; the link
walk gives up after ten.

**That list is for drawing and nothing else.** Cell `+6` has exactly three
touchers in the whole binary — the two above and the renderer `FUN_004BEED4`
which walks `head → +0x04 → …` blitting each missile. Hit detection does not use
it: `Missile_Step` reads cell byte `+5`, the figure, directly.

#### The timing is one number wearing two hats

**[V]**, and it is the elegant part. Four sub-steps a tick, one sub-step is
`+0x36` (`ticksFlown`) counts up once per tick and is compared against `+0x38`,
which is loaded with the raw `g_missileStats` range **in eighths of a cell**. So
the same number is both the distance and the tick budget
the range in cells with no conversion anywhere: bow 120 = 15 cells, crossbow
64 = 8, catapult 160 = 20.

`BattleMan_FireMissile` also runs **eight `Missile_Step`s on the spot** before
the missile is linked to a cell or drawn. Eight ticks is thirty-two sub-steps is
one cell: a missile is born a whole cell out from its shooter, those eight come
out of its range budget, and **a shot can already have hit something before
anybody sees it**.

#### `Missile_Step` does not raise the breach score

**Corrected.** It was reasonable to read it as doing so and it does not. A class-3
(catapult) shot entering a surface-4 cell adds **one** to that cell's own counter
in byte `+0` and becomes class-4 debris; only when the counter passes `0x0F` —
the **sixteenth** hit — does `Wall_Collapse` (`FUN_0047DFE0`) run, and *that* is
what brings the cell down — surface **9**, elevation **0**
over it — and adds `g_siegeBreachScore` **one per orthogonal neighbour still in
the bailey at surface 5** (C99), so 0 to 4 a collapse. The other writers of the score are
the hand and ram gate breaches; none of them is on the missile path.

**Resolved, by C99** What
stood here was an open question: our surface model read **4** as *what a breach
leaves behind* and **5** as the rampart, the catapult path shoots **at** 4 and
scores per adjacent **5**, and that does not fit. The observation was right and
both proposed answers were wrong. An exhaustive search for writers of cell byte
`+7` settles it — **4 is the rampart walk, 5 is the bailey, 8 is the standing
wall and 9 is what this routine leaves** — so `Wall_Collapse` bills the besieger
one point per neighbour that is *inside*
`docs/decisions.md` `C99`.

Two things about how it sat here are worth more than the answer. It was closed by
a branch that came looking for something else, five weeks after it was written;
and while it stood, the paragraph immediately above it went on describing the
score as *"one per orthogonal neighbour that is still surface 5"* with **the wrong
gloss on 5 three lines away from a note saying that gloss did not fit.** Marking a
reading as doubtful does not stop it being read. That is the same mechanism as
`docs/audit.md` F21 and the stale font comment — see `docs/agents.md`.

#### Class 7 is boiling oil, not a falling man

**Corrected.** §0 and `docs/symbols.json` both call missile class 7 a *falling
figure*. The only spawner of class 7 in the binary is `FUN_0047A814`, whose only
callers are the two boiling-oil paths, and what it does is paint a cross of
burning cells around itself every tick — 16 sub-steps, 16 ticks of range, zero
power, invisible to the renderer. There is **no class 6**, and no missile class
anywhere corresponds to a man thrown off a wall. Classes 4 and 5 are catapult
debris and a burning cell.

### 14.8 One thing that stayed coherent and unanchored

`Anim_DrawBowA2` is **the only function in the battle that reads
`g_mapRotation`** — the *campaign* map's orientation, 0/2/4/6 — and it rotates
the figure's facing by it before choosing a frame. Two readings fit equally
well: the battlefield honours a rotation nothing else in §13 implements, or the
routine is a paste from the campaign unit renderer (which does
`facing − g_mapRotation` on the same idiom) and only its `== 0` branch ever
runs. Nothing in the corpus separates them. **Recorded, not narrated** — it is in
`docs/hypotheses.json` under `corrections`, and settling it needs either the
16-pixel renderer read or a live battle.

### 14.9 `g_deterministicBattle` was the wrong name

`0x00553030` is **the multiplayer flag** — a network game is in progress — and it
is now `g_multiplayer` in `docs/symbols.json`, `[V]`. The battle layer is where
the old name became visibly wrong, so the evidence is recorded here:

* It is written to **1 in exactly one place**, `FUN_004B7250`, immediately after
  `FUN_004B7585` succeeds, and to **0 on every failure and teardown path** there
  and in `FUN_004B743B`. Both teardowns then call `vtable+0x24` on the interface
  pointer at `0x004E2A2C`, which `FUN_004B8243` fills from `DirectPlayCreate`.
  `Lords2.exe` imports `DPLAYX.dll`.
* `Net_SendCommand` (`0x0043EDA0`) **returns immediately unless it is set**, so
  every one of the 112 network opcodes is dead in single player.
* `FUN_0043B593` uses it to choose between calling `Battle_Start` locally and
  sending network message `0x3C`, whose serialiser (`0x00444A2F`) packs
  `g_battleApproachLane` and `g_battleRallyGroup` — the two values §8 of
  `docs/battle-ai.md` says are randomised in single player and advanced
  cyclically otherwise.

**The determinism is a consequence, not the subject.** Cycling those two values,
dropping `Battle_UpdateStrengthAdvantage`'s jitter and loading the side-neutral
`TROOPS.ENG` are all things a *networked* game must do so that peers cannot
diverge. The old name asserted the opposite direction of causation and invited
the reading that the original has a determinism switch one could lean on. It
does not; it has a network session, and determinism is what the session costs
it. Nothing in `docs/netcode.md` ever cited the flag — its case for lockstep is
made from first principles about our own engine — so no argument there had to be
withdrawn, but the flag is now positive evidence *for* that case, not a
name that happened to agree with it: the original ships commands, not state
(`docs/armies.md` §8c), and checksums the result (`Sync_Checksum`).

### 14.10 Reproduction

```bash
# every dispatch table in this section, straight out of the PE
node tools/battle/petable.js "$LORDS2_DIR/Lords2.exe" 4d9140 12
node tools/battle/petable.js "$LORDS2_DIR/Lords2.exe" 4d9170 18
node tools/battle/petable.js "$LORDS2_DIR/Lords2.exe" 4d9a00 50

# the a2/a3 frame identity, from the shipped art
node tools/battle/sheetframes.js "$LORDS2_DIR"
```

---

## 15. Playing a battle: every input arm of `0x28` … `0x2B`

Sections 1–14 are what a battle *is*. This one is what a **player** can do to
it, and it exists because the input audit (`docs/decisions.md` C61) measured the
battlefield at **0 of 49** and there was no list to build from. Same status
legend: **[V]** verified against a second independent source, **[D]** a reading
of decompiled C, **[I]** inferred.

### 15.1 There are three screens, not four

**[V] Screen `0x28` is unreachable.** Every immediate write of `g_screenId`
(`0x004EAC50`) in the shipped binary was enumerated — 212 `mov byte ptr
[0x004EAC50], imm8` sites, values covering `0x00` … `0x45` — and `0x28` is not
among them, while `0x29`, `0x2A` and `0x2B` all are. No decompiled function
assigns it, and the only indirect writes (`g_screenIdSaved`, `g_menuPrevScreen`
`DAT_004E65C8`, `DAT_004EAFB0`, `DAT_004F0350`) can restore only a value
`g_screenId` already held. It has a live `Screen_FrameInput` arm and a live
`Screen_Draw` arm, and neither can run — `docs/bugs.md` D37.

Its arm is worth reading anyway, because of what it says the screen *was*:

```c
if (g_screenId == '(') {            /* 0x28 */
    Map_EdgeScroll();
    if (g_mouseRightReleased) { g_screenId = ')'; DAT_0053f238 = 0; DAT_0053e9ac = 1; }
}
```

`DAT_0053F238` is the **pause** word (§15.3), and this is the only place other
than the pause button that clears it. So `0x28` was a look-around-before-it-
starts screen, and leaving it started the fighting. **[I]** on that reading;
**[V]** on the two writes.

| id | what | its arm |
|---|---|---|
| `0x28` | dead | `Screen_FrameInput` `0x0042FF10`, arm `'('` |
| `0x29` | the field | arm `')'` |
| `0x2A` | **the selection drag** | arm `'*'` |
| `0x2B` | the outcome banner | arm `'+'` |

`Screen_HandleInput` (`0x004BA9C8`) has **no arm for any of the four**, so the
battlefield has no widget table: its buttons are a `Hotspot_Test` inside
`Screen_FrameInput`'s own ladder. `Screen_Draw` (`0x0040F1A0`) has arms for
`0x28`, `0x29` and `0x2B` and **none for `0x2A`** — during a drag the screen is
not repainted by the dispatcher at all; `Battle_Frame` paints the field
directly. **[V]**

### 15.2 The screen, in pixels

`Battle_LoadAssets` (`0x004987B7`) fixes the viewport and `BattleMap_Click`,
`FUN_004329A4` and the banner table fix the rest.

```
  x   0 … 479   y  24 … 471   the battlefield, 15 x 14 tiles of 32
  x 480 … 639   y  24 … 183   the overview: the whole 80 x 80 field at 2 px a cell
                y 184 … 411   the banner panel, `misc_cty` frame 0 at (480,184)
                y 412 … 447   the strength boxes, frame 2 at (480,412); counts at y 422
                y 448 … 479   five buttons, frame 1 at (480,448), 32 x 32 each
```

**[D]** Positions are `Screen_DrawBattlefield`'s blits (`0x004233F7`:
`Pl8_DrawFrameHere(g_miscCtySheet, 0|2|1, 0x1E0, 0xB8|0x19C|0x1C0)`,
`Ui_DrawNumberRight(..., 0x1A6, ...)`). The banner table's rows (185 … 404) sit
inside the panel; they are where the banners go, not where the panel is.

### 15.3 A battle starts paused

`Battle_Start` writes `DAT_0053F238 = 0xFFFFFFFF` before it raises
`g_screenId = 0x29`. Battle button 0 (`FUN_0043B9A1`) toggles that word with a
bitwise NOT, so it flips between `-1` and `0`
does in every battle is press pause, to unpause it**.

While it is set, `FUN_0043C57D` refuses to issue an order, `BattleMap_Click`
refuses to order from the overview, and `Battle_Frame` paints `L2.eng` group 32
index 0 across the bottom of the field through `FUN_00423B4F`.

The same function ends:

```c
DAT_0053f238 = ~DAT_0053f238;
...
if (DAT_0053f238 == 1) { _DAT_005533f0 = 1; Sound_PlayFile("s032_01.wav", 1, 0); }
```

A word that only ever holds `0` or `-1`
plays**. `docs/bugs.md` D38.

### 15.4 The five buttons — `DAT_004DC710`, `Hotspot_Test(0x1E0, 0x1C0, …, 5)`

**[V]** The table is five 32 × 32 records at x 0, 32, 64, 96, 128, offset by
(480, 448), so the strip is exactly the panel's width.

| # | handler | what | guard |
|---:|---|---|---|
| 0 | `FUN_0043B9A1` | **pause** | `g_battleChoiceOwner != 0` |
| 1 | `FUN_0043BA29` | **retreat** — `Ui_OpenConfirm(12)` *"Retreat from field?"*, or `Ui_OpenConfirm(11)` *"Surrender castle?"* for a siege garrison | `== 1` |
| 2 | `FUN_0043BBE7` | the **siege gate** — `FUN_00496B9F` | siege, garrison, castle ≥ 3, once |
| 3 | `FUN_0043BD02` | **charge** — `FUN_0047A76D` | `!= 0`, once (`DAT_0055322C`) |
| 4 | `FUN_0043BD67` | **autocalc** — `Ui_OpenConfirm(9)` | `== 1` |

**Retreat and autocalc are the same action.** Both confirms land in
`FUN_0043BE65`, which is `Battle_AutoResolve` and `Battle_ReturnToCampaign(1)`.
And `Battle_AutoResolve` reads the **campaign** records (§4.2) while
`FUN_0043BE65` never calls `Battle_WriteBackCasualties` — so **retreating
discards every casualty the battle has produced** and computes the result from
the armies as they walked on. **[V]**

**Charge is not `Order_ChargeNearest`.** `FUN_0047A76D` walks the local player's
figures of troop type < 7 and sets `unit.halted = 1` and `figure.state = 8`; the
AI's `Order_ChargeNearest` (`0x0048C8AF`) also clears the withdraw flag, on
`g_curBattleUnit` rather than the unit it is given, and each figure's `onRoute`
and `barred`, not its target (`00480000.c:5105–5113`). And it is one-shot: `DAT_0055322C` is set on the first press
and never cleared inside a battle.

### 15.5 Selecting: the drag is a screen  **[V]**

`FUN_0043BF07` (`0x0043BF07`) is four arms in one function, gated on
`DAT_00568964 == 1` (input armed by `Battle_Start`) and `DAT_00553C6C == 0`.

1. **left press, pointer on the field, not already `0x2A`** — record the anchor
   cell (`_DAT_0055CE60/64`) and the anchor pixel (`DAT_0057A0F4/0E8`)
   `g_screenId = 0x2A`, and set the debug panel's figure to whatever is under
   the press;
2. **button held on `0x2A`, pointer moved** — `FUN_0043C247(player, 0, …)`:
   clear the selection and re-box it, live;
3. **release, or `g_mouseLeftDoubleClick`, on `0x2A`** — `g_screenId = 0x29`,
   then `FUN_00479CF7` classifies the gesture;
4. anything else — decline, and fall through to the next guard.

`FUN_00479CF7` (`0x00479CF7`) returns **1** when the pointer moved 25 pixels or
more on either axis, **2** when it barely moved
own men is under it, and **0** otherwise. The three land differently:

* **1** → `FUN_0043C247(player, 1, …)`: clear, box, `FUN_00478987`,
  `FUN_00478F0B`, `Battle_CountMenByType`;
* **2** → the anchor is moved **−8, −8** and the pointer **+8, +8**
* **0** → **nothing at all**, and in particular the selection is *not* cleared.
  Clearing is the right button's job (§15.7).

The box itself rounds with a quarter-tile tolerance: the near corner rounds up
when it is more than three quarters of the way into a tile
(`FUN_004BC2E5`/`FUN_004BC3AC`) and the far corner rounds down when it is less
than a quarter in (`FUN_004BC346`/`FUN_004BC40D`). And it reads the **occupant
of each cell**, not the sprites the box overlaps
and standing outside is not picked. **[V]**

**The commit rearranges the unit array, so selection is simulation
state.** `FUN_00478987` (`0x00478987`) asks whether the selection is exactly one
whole unit; if it is not — the player boxed half a unit, or figures from two —
it calls `BattleUnit_Alloc` and moves every selected figure into a **new unit**.
the new one. Two details reproduced, not tidied: the new unit's category
is written **inside** the move loop, so the **last** selected figure decides
whether the whole unit is missile (1) or melee (3); and if `BattleUnit_Alloc`
finds no free slot the regroup silently does nothing, at which point
`FUN_00478F0B` (`0x00478F0B`) **truncates the selection to the first figure's
unit** instead. **[V]**

`DAT_00553078`, the count every order arm gates on, is not written by any of
this: `Battle_CountMenByType` (`0x00481B9A`) recounts it from the figure array
every frame. **[V]**

### 15.6 Ordering — `FUN_0043C57D` → `FUN_0043C634` → `BattleUnit_Order`

**[V]** Five guards, all refusals: the pointer must be on the field, it must
**not** be over one of your own men (either hover flag blocks it, which is what
makes a click on a friend a selection and never a destination), the button must
have been *released*, `DAT_00553078` must be non-zero, and `DAT_0053F238` — the
pause — must be clear.

`FUN_0043C634` then plays a troop cry (2 with an enemy under the cursor, 3 on
surface 2, else 1), sets a 30-frame cooldown, and calls

```c
BattleUnit_Order(DAT_0053e984, x, y, g_battleHoverEnemy, DAT_0053e874, 0);
```

on **one unit** — `DAT_0053E984`, which `FUN_00478987` has just made the
selection be.

#### `BattleUnit_Order`'s fifth argument is not `fromPlayer`

`docs/symbols.json` names it that. It is **`DAT_0053E874`, and its only writer is
`Battle_UpdateHover`, which sets it when the hovered cell's surface byte is 15
and clears it otherwise.** All twenty-five AI call sites pass a literal 0. Its
effect inside `BattleUnit_Order` is that a **missile** unit of **side 0** ordered
onto such a cell has `Order_StopShortOfTarget` and `Dest_FindReachableNear`
applied to its destination. **[V]** on the writer and the branch; the name is a
correction, and *why* the game cares about surface 15 specifically is **not
established**.

### 15.7 The right button is a deselect  **[V]**

`FUN_0043C2A9` (`0x0043C2A9`) holds the two panel arms:

* **left press** — walk the local player's selected figures in index order,
  hit-testing rectangles from `DAT_004D31F4`. The base offset is chosen by
  `DAT_00553078`: **0** under 13 figures, **12** under 19, **30** otherwise —
  three layouts of 12, 18 and 50 slots. A hit calls `FUN_0043C4C6`, which
  **drops that figure from the selection**. The loop breaks at
  `0x31 < local_c`, so **only the first fifty banners are clickable** whatever
  the layout;
* **right release** — `FUN_0043C55C` → `FUN_00479A71`, **clear the whole
  selection**. Refused inside `x >= 0x1E1 && 0x18 <= y <= 0xB7`, which is the
  overview panel *minus its leftmost column* — the panel starts at `0x1E0` and

The three layouts, read out of `DAT_004D31F4` (28-byte records whose first four
`i32`s are `x, y, w, h` for `FUN_004B1DEB`):

| slots | grid | origin | size | pitch |
|---:|---|---|---|---|
| 12 | 3 × 4 | (488, 189) | 45 × 50 | 53 × 55 |
| 18 | 3 × 6 | (488, 186) | 45 × 35 | 53 × 37 |
| 50 | 6 × 9 | (484, 185) | 22 × 18 | 26 × 19 |

### 15.8 The overview panel orders at battlefield scale  **[V]**

`BattleMap_Click` (`0x00432443`) accepts x 480 … 639, y 24 … 183 and maps it to
a cell by `(x − 480) / 2, (y − 24) / 2`. Left button, something selected, no oil
selected and unpaused → `FUN_0043C634`, **a real order from a two-pixel click**.
Anything else, the right button included → the camera goes there
(`cam = cell − 7`).

It is reached from `Screen_FrameInput`'s **epilogue** —
`if ((leftPressed || rightPressed) && g_screenId != 0x12 && FUN_004323FE())` —
which runs after every per-screen arm on every screen but `0x12`. So the
overview is live on `0x29`, `0x2A` and `0x2B` alike, and under the boxes whose press
reaches it: `0x1E`, `0x25`, `0x31`, `0x39`, `0x42`, `0x43` and the tip `0x27`.
`g_battlePhase` is 2, so the press leaves the box up (`00420000.c:7708`) **[V]**.

### 15.9 The keyboard — the window procedure, `0x004B29BE`

**[V]** The battlefield is the only screen in the game with real keyboard verbs
and they are dispatched from `WndProc`, not from `Screen_FrameInput`.

| key | arm | gate |
|---|---|---|
| `1` … `9` | `FUN_0043C910` — recall a control group **and put the camera on it** | `g_battlePhase == 2` |
| `Ctrl` + `1` … `9` | `FUN_0043C885` — store one | `g_battlePhase == 2` |
| `H` | `FUN_0043C77A(0)` — form a **line** | `g_battlePhase == 2` |
| `V` | `FUN_0043C77A(1)` — form a **column** | `g_battlePhase == 2` |
| `←` `→` | step `g_debugSelectedMan` | none |
| `F2` | cycle `DAT_00568960`, the debug panel's mode | none, but see below |
| `F3` | toggle `DAT_0055402C`, which is what makes the panel draw | `DAT_0053F684 == 1` |
| `F4` | add one hit to figures 1 … 20 | `DAT_0053F684 == 1` |

`VK_CONTROL` is latched into `DAT_004DF3A8` on key-down and cleared on key-up,
and the digit arm is `if (DAT_004DF3A8 == 0) FUN_0043C910(key); else
FUN_0043C885(key);` — two different functions. Nine
groups are reachable (`0x30 < key && key < 0x3A`) and `Battle_Start` clears ten
slots of `DAT_00553400`, stride `0x18`.

**`BattleDebug_Panel` is not on by default**, which §0 leaves open. All three
panel modes open with `if (DAT_0055402C != 0 && g_battlePhase == 2)`, and
`DAT_0055402C` is written only by F3, which is gated on `DAT_0053F684`. So F2
cycles a mode nothing draws unless the debug flag is set.

#### `H` and `V` settle unit `+0x09`  **[V]**

§1 lists `+0x09` as "unnamed and untraced". `FUN_0043C77A` re-issues
`BattleUnit_Order` at the unit's *own* position with the sixth argument set to
1 or 2, and `BattleUnit_Order` stores `facing − 1` there. The **one** reader is
`Formation_ComputeRect` (`0x0048A1C9`), whose whole use of it is

```c
if (g_battleUnits[unit].field_0x9 == '\x01') { g_formationCols = 2; }
```

It picks between the troop type's own figures-per-row and
a two-wide column. **Line and column**, which is what the two keys are.

### 15.10 The cursor

**[V]** `Battle_Frame`'s ladder for `0x28 ≤ g_screenId ≤ 0x2A` chooses among four
cursor kinds — 0 arrow, 4 move, 5 attack, 6 select — in seven leaves. An enemy
under the pointer beats everything; `0x2A` is always the plain arrow; and with a
selection in hand a pointer **outside** the field still shows the move cursor as
long as it is above y 184, which is the overview panel, where a click really
does order. Note `Battle_UpdateHover` runs *after* the cursor is chosen, so the
original's battle pointer is one frame stale.

`0x2B`'s whole arm is one line: a right release sets `DAT_00568470 = 0x1389`.
`Battle_CheckOutcome` counts that word up once a frame and gives way past 5000,

### 15.11 The count

| screen | arms | note |
|---|---:|---|
| `0x28` | 2 | both dead |
| `0x29` | 23 | 5 buttons, 5 pointer arms, 8 keys, the menu bar, the edge scroll, the two overview outcomes, the cursor |
| `0x2A` | 10 | four of `FUN_0043BF07`, the three drag classes, the two exits, the cursor |
| `0x2B` | 3 | the skip |
| **total** | **38** | |

**This is not 49
disagreement about the code.** One (screen, gesture, guard) a player can tell
apart is one arm here; a table of N identical widgets hit-tested in one call is
**one** arm (the menu bar's three titles, the nine control-group keys) and a
ladder with N distinct outcomes is N. C61's 49 was reached with a finer rule
somewhere — most likely the menu bar's titles, the cursor's leaves, or the digit
keys counted individually — and `0x28`'s two are in both totals and should be in
neither.

**`docs/arms.json` holds 33 battlefield records for these 38 arms
the same rule applied from the other end.** This table counts an arm once **per
screen it is live on**, which is how C61 counted (`screens/map/mod.rs`'s table lists
the edge scroll under both `0` and `0x10`); the file counts it once **per
implementation**
has one function. The five that differ are the overview panel, live on all three
screens and one record; the cursor ladder, live on two and one record; and the
drag's three release classes, which are one branch of one function. Both numbers
are in each file so that neither can be quoted without the other.

**One number does agree exactly, and it is the one that would have caught a
disagreement about the code.** C61 records *"Battle: 6 of 6"* right-button arms
missing. There are exactly six, and they are: `0x28`'s dead right release;
`0x29`'s deselect; `0x29`'s right press in the overview, which recentres;
`0x2A`'s cancel; `0x2B`'s skip; and the message scroll's dismissal
every screen's. Two enumerations reaching the same six by different routes is
the cross-check this section could otherwise not have.

`docs/arms.json` is the machine-readable form, and
`crates/l2-game/tests/arms.rs` holds it to the code in both directions.

### 15.12 What is still unknown here

* **`Menu_SaveGame` during a battle.** The menu bar is live on `0x29` and
  `Screen_HandleInput` has no `0x29` arm; whether the original refuses, saves a
  broken file, or saves the campaign underneath was not established.
* **The banner painter's own bound.** The click loop stops at fifty. The painter
  (`FUN_004238B8` / `FUN_004239D5`) is handed a count clamped to `0x50`;
  the small layout has 72 records, so it draws those and reads past the table for
  banners 72 … 79 [V].
* **Why surface 15 specifically** makes a missile unit stop short (§15.6).
* **`DAT_00553C6C`**, which gates the whole selection and order path, and is
  written where nothing here looked.

---

## 16. The ditch, the drawbridge, and what a siege bills the county

The three things a siege *does to the castle*. All three
were named in earlier sections and none of them had been followed to the end; doing so
turned up four defects of our own, which are `C81`,
`C82`, `C79` and `C80` in
`docs/decisions.md`.

### 16.1 Two accumulators, and only one of them costs materials  **[V]**

`Siege_RecordCastleDamage` (`0x004784CA`) bills a repair out of two globals
of what they mean is which function increments them:

| global | incremented by | what it counts | billed as |
|---|---|---|---|
| `DAT_0057A0D8` | `Moat_Fill` (`0x0047DD86`), **once per cell** | cells of ditch shovelled full | **work only** — 5 man-seasons a cell |
| `DAT_0056D648` | `Wall_Collapse` (`0x0047DFE0`), **once per rampart neighbour** | rampart cells left hanging by a collapse | 15 man-seasons **and** the material |

```c
if (castleLevel < 2) wood  += wallDamage * 10;   /* a palisade is repaired in wood  */
else                 stone += wallDamage * 15;   /* a keep in stone                 */
work += moatFilled * 5 + wallDamage * 15;
```

> **`docs/symbols.md` called `DAT_0057A0D8` `breachDamage`.** It is a misnomer and it was
> load-bearing: read that way, filling a ditch in looks like knocking a wall down
> asymmetry — *shovelling the moat costs the defender labour and not a stick of wood* —
> disappears. The correction is an exhaustive search for writers: three, of which one adds,
> and it is the moat fill. `docs/bugs.md` B69.

**The bill is drawn from one place and it is not `Battle_ReturnToCampaign`.**
`Siege_RecordCastleDamage` has exactly one caller — `FUN_004782C5`, the outcome banner's
frame counter — which runs it at frame 5001, then `Battle_WriteBackCasualties`, then
`Battle_ReturnToCampaign(1)`. So:

* **only a battle watched to its banner bills a repair.** Declining, retreating
  Autocalc button all leave for screen `0x13` without reaching that counter, so giving up
un-does the castle damage as it un-does the casualties;
* the county is billed **before** it can change hands
  the bill;
* `g_multiplayer` skips it entirely, which is not reproduced — see `docs/netcode.md`.

`Siege_RestoreCastleDamage` (`0x004787A4`) is the other half, and it is the **last statement
but one of `Battlefield_BuildCastle`**. A besieger thrown off a half-wrecked castle comes back to
its own progress. `Siege_RestoreCastleDamage` restores the six numbers at county `+0x1E4..+0x1F1`, then calls `Castle_LoadRuins` (`0x004AEA70`), which lays the frame
and flags of every cell, kept in `castles.dat` by `Castle_SaveRuins` (`0x004AE968`), over the fresh castle:
rubble, filled ditch, opened walls and tower ramps are there again `[V]`. A smashed wall is open but stands on
surface 8, not the 5 `Wall_Smash` had left. `docs/decisions.md` C361.

> **This paragraph used to end *"so it overwrites the fresh `g_siegeApproachScore = 500` that
> `Battle_Start` wrote a moment earlier"*, and all three halves of that are wrong.** The 500 is
> `Battlefield_BuildCastle`'s own, written before the layout raster is read. The restore is guarded
> by `if (g_counties[g_battleCounty].castleDegraded == 2)` — it fires only on a **repeat** assault,
> and on a first one it zeroes the county's six fields and leaves the globals alone. And what does
> overwrite the 500 is the **moat**: the raster's second pass hands terrain byte `0xEE` to
> `Battlefield_PlaceMoatCell`, whose first statement is `g_siegeApproachScore = 0`, so one ditch cell anywhere
> on the field puts it back to zero.
>
> The pair is a design, and reads straight against
> `Order_ToBreachOrStaging`'s three arms — under 16 hunt the ditch, 16 to 400 fall back on staging,
> over 400 do nothing at all. **A moated castle opens at 0**, so the besieger's whole approach
> ladder is spent shovelling and `Moat_Fill`'s one-to-four points a cell is what eventually carries
> it past the `approach_score < 3` gate that four attacker handlers open with. **A dry castle opens
> at 500**, the approach is already done
> `breach_score == 0` — which the siege engines answer. Start a dry castle at 0, as
> `crates/l2-sim` did
> `docs/decisions.md` `C101`.

### 16.2 The moat fill is fifteen loads  **[V]**

`BattleMan_StateFillMoat` (`0x00483FE1`), slot 9:

```c
if (latched) {
    Anim_Dying();                                    /* the shovelling animation */
    if (cell.surface == 2) {
        if (cell.terrain < g_moatFillSteps)          /* 15 */
            if (++load > (ownerIsHuman ? 100 : 0x50)) { load = 0; cell.terrain++; }
        else { cell.terrain = 0; Moat_Fill(cell); unlatch; }
    } else unlatch;
}
if (!latched) {
    if (Siege_FindCellSurface2(cur) == 0) state = 5;  /* no ditch left within 19 */
    else {
        Anim_Walk();                                  /* go to the next one      */
        if (BattleMan_Step(0) == 0 && !latched && distance to the target < 5)
            if (FUN_004927FA(cur) == 0) state = 5;    /* the nearest ditch again */
    }
}
```

**A moat cell takes fifteen loads.** `Battlefield_BuildCastle` writes `terrain = 11` into
every moat cell, and `Battlefield_ClassifySurfaces` zeroes it again at `0x0047E254` before the
battle starts, so the counter runs 0 to 15.

**A fifth `ownerIsHuman` asymmetry**, to add to §6.2's four: the threshold is `100` for a
human's man and `0x50` for an AI's, tested `threshold < counter`, so 101 frames a load
against 81. Fifteen loads is 1515 frames against 1215 — an AI fills a ditch a quarter faster than
a person does.

`Moat_Fill` (`0x0047DD86`) ends with a sweep over the field: every cell still surface 2 gets a new
frame from its eight neighbours, out of `0x004D7610` (`00470000.c:5903-5917`). The table's variant
counters (byte `+0x0B`) are not reset first, so each sweep goes on counting and open water can change variant.

`DAT_00553FE4` is the flag that puts a figure in state 9, and **it is the unit's ordered
destination and not the figure's slot**. `Formation_RectIsClear` caches
sent at the ditch has *every* figure enter state 9 while walking to a **dry** slot beside
it. Reading it off the slot instead is what made the state unreachable here for as long as
it existed: no slot is ever chosen on water, because both slot choosers reject an impassable
empty cell.

### 16.3 The drawbridge — `Siege_LowerDrawbridge` (`0x00496B9F`)  **[V]**

Battlefield button 2, the garrison's own. `FUN_0043BBE7` guards it four ways — a siege, the
local player owning **army B**, `g_castleLevel >= 3`
refuses with `L2.eng` 110 *"Sieges only!"*, 111 *"No drawbridge!"* or 157 *"Drawbridge is
down."*. In multiplayer it sends `Net_SendCommand(0x45, 0)`
which is the original agreeing that this is an **order that enters the simulation**.

The routine scans row-major for the first `flags & 0x40` cell and writes a **7-row by
4-column** patch running south and east from it: `flags = 0`, `surface = 3`,
`frame = DAT_004D9E18[i]`, `flags2 |= 1` then `&= 0xE3`. Then `_DAT_00569588 = 1`,
`DAT_0052AF9C = 1`, four on each siege score

`DAT_004D9E18` is **28 `int32`s at file offset `0xD8018`**, read out of `Lords2.exe`:

```
198 198 198 198 | 198 198 197 197 | 198 196 197 197 | 198 195 197 197
193 194 197 197 | 192 197 197 197 | 197 197 197 197
```

Fifteen cells of the filler 197 and thirteen tracing the bridge into the corner nearest the
gate. That shape is the check on the *reading*: 28 `int32`s misread as bytes, or bytes as
`int32`s, would be uniform or noise.

**Those three writes are the same three `BattleMan_StateRamGate` makes on the
twenty-thousandth gate hit.** So the besieger's AI cannot tell a garrison that has opened its
own gate from a gate it broke itself — which is the mechanical reading of the Readme's
*"within a siege, drawbridges can not be closed once they have been opened."*

The scan is missing a `break` on its outer loop; the offset is unaffected and
`g_foundTileX`/`Y` are left at `(0, 0x50)`. `docs/bugs.md` `B85`.

### 16.4 A breach is at ground level  **[V]**

Two different routines, and they leave different marks:

* **`Wall_Smash` (`0x0049694F`)** — the radius-4 square both wall-hitting states run on their
  threshold — turns every `0x20` cell in the 9 × 9 into `surface = 5`, joining the hole to the
  bailey, and every `0x40` cell likewise. **It does not touch the elevation.** A smashed wall
  stands at the height `Battlefield_BuildCastle`'s structure code 8 gave it, which is **1**, and
  §7's rule allows exactly one — so it is walkable from the field outside and from the courtyard
  inside. Build the wall two high and it is a hole nobody can walk through
  ever with its gate open. That was ours and it is `docs/decisions.md` `C99`.
* **`Wall_Collapse` (`0x0047DFE0`)** — one cell, from a catapult's fourth hit — writes
  `surface = 9`, `flags = 2` and `elevation = 0`. *That* is the routine that flattens, and it is
  also the one that bills: one point of `g_siegeBreachScore` and one of `DAT_0056D648` for each
  orthogonal neighbour still at surface 5, plus a call to `FUN_0048EE46` filing that neighbour in
  the garrison's defence-post table (§14.3d).

### 14.3d The defence posts are the holes  **[V]**

`FUN_0048EE46` appends a cell to the twenty-entry table at `DAT_00553C80` that
`Siege_ClaimDefencePost` (`0x0048ED95`) reserves from. It is the table's **only** appender in the
posts at all, `Siege_ClaimDefencePost` returns 0 for every unit
their `cellOffset == 0` arm — the wall slots — for the whole of that siege. The posts are the holes,
and they arrive when the holes do. `docs/decisions.md` `C105`.

**A second caller, found with §17.6:** `FUN_00491492` files the wall cell a siege tower docks
against. So the posts are the holes *and the ramps*. And the appender is
above implies about a full table: it scans nineteen slots, and when all nineteen are taken it
**overwrites the twentieth**, every time, with no test for a cell already filed. `[V]`.

---

## 17. Fire, boiling oil

Five mechanics a siege has and `crates/l2-sim` did not, each read end to end and each now
built: `crates/l2-sim/src/fire/mod.rs` for fire and oil, the tower half of `siege.rs`, and their
places in `runner.rs`. `crates/l2-sim/src/proving.rs` is a constructed siege on which all of them
must happen, and `runner_fire_tests.rs` asserts each against it. `[V]` throughout unless a line
says otherwise. `docs/decisions.md` `C181`.

### 17.1 A fire is a missile that does not move

`FUN_00485675(x, y, param)` has no table of its own. It calls `Missile_Spawn(1, x, y, x, y)` —
**one of the same hundred records the arrows use** — and writes class **5**, no sub-steps, a
range of 20,000, a life `+0x3C = 0x280 − param`, `+0x2F = 6`, the cell's surface into `+0x3E`,
and **10** onto the cell. A **bridge** (surface 7) is flattened on the spot: flags 0, elevation 0,
frame 0, and `flags2 = (flags2 & 0xE3) | 4`, so it is frame 0 of the **ground** sheet (§13.2a),
grass. The round thatched hut in a wooden bailey is surface 7 (#194).

`Missile_UpdateAll`'s class-5 arm writes the remembered surface back on the frame the count reads
**2** — except that a bridge becomes **surface 5 at elevation 0 with no flags** and a wood becomes
**surface 0**. So what burns away is exactly a bridge and a wood; everything else comes back.

**A fire
with a different rule: §17.2's stream, §17.3's bridge, §17.5's wood. And `FUN_00485675` **does
not test `Missile_Spawn`'s result** — with the array full the cell burns for good. `docs/bugs.md`
`B102`.

### 17.2 Boiling oil — `FUN_0047A814`

Two callers, and `docs/audio.json` named one.

* **`Melee_Tick` (`0x00494908`)**, whose first statement is `if (troopType == 10)
  FUN_0047A814(me, opponent.mapX, opponent.mapY)`. A pot reaches melee only through
  `BattleMan_Step`'s 999 arm — somebody **steps at it** — and that happens because
  `Melee_AdjacentEnemyDir` (`0x004972F9`), which picks the direction a walker turns towards,
  **does not skip siege engines**, where `Melee_FindAdjacentEnemy` does. A walker that is itself
  oil returns before engaging.
* **`BattleUnit_Order` (`0x00479E90`)**'s oil loop: a pot of the ordered unit standing on surface
  **6** ordered to a destination below 6, on **4** below 4, or on **5** below 4. **An order
  downhill is a pour**, not a walk to somewhere to pour from.

What it does: a class-**7** record from the pot toward the cell — 16 sub-steps a frame, a range of
16, power 0, `+0x2F = 4` — four `Missile_Step`s on the spot, the pot to state 2, the pot turned to
the longer axis (x wins a tie), and `FUN_004262CF(3)`. **The pot is spent by its own pour.**

`Missile_UpdateAll`'s class-7 arm, every frame the stream flies, sets **the cell under it and its
four orthogonal neighbours** burning — each unless it is already 7 or 10 — with argument
(ticksFlown − 1) × 32 + bias, the bias `0x28` for the centre and the north, **0** for the south,
`0x19` east, 10 west. Half a cell a frame for sixteen frames is a strip about eight cells long and
three wide, the head burning longest (≈ 470 frames) and the tail shortest (≈ 120).
only by that fire**: nothing in `Missile_Step` can hurt a man with class 7. Why the south arm's
bias differs is not established.

`[D]`, not reproduced: `BattleUnit_Order`'s loop tests a figure's owner, not its state, and a pot
window pours again. `crates/l2-sim` now **has** the lifetime — `Fighter::corpse`, `+0x173`,
`C209` — but the oil loop still tests the living, so the re-pour stays `[D]`.

### 17.3 A bridge goes up — `FUN_0048551D`

Two callers: **`Missile_Step`**, when any missile with `+0x3C == 0` enters a surface-7 cell — the
missile's count becomes 8 and it is spent — and **`Cell_TryEnter` (`0x00490A44`)**, whose first
statement sets alight a surface-7 cell a **side-4** figure tries, before the step is decided.

It plays `dest_ind.wav`, sets the cell burning with `0x78` (520 frames), and then walks rings 1 to
5 round it, rows top to bottom: a cell with a burning orthogonal neighbour
(`Cell_NeighbourHasSurface`, `0x00496F72`) catches if it is a bridge — argument `0x78 − c`,
`c += 7`, capped at `0x78` — and is scorched, its frame masked to the low nibble and moved to the
ground sheet by `FUN_00485B47`, if it is surface 5. So **a bridge fire walks five cells along the
bridge**, each later cell burning seven frames longer than the last. `docs/audio.json` had it as *"that cell and its neighbours"*.

**The path maps keep the hut.** `FUN_00485675` rebuilds neither `g_pathBlockedTemplate` nor `g_pathElevation` `[V]`,
so a route goes round a burning hut while a man walking straight at his target goes in. `FUN_004904EC`, the
side-step, asks `Cell_TryEnter` for each cell it considers, so it lights a hut too `[V]`. `runner/huts.rs`, C442.

### 17.4 A man burns — `BattleMan_BurnTick`

`Battle_UpdateAllMen` (`0x004822ED`) calls it for a figure on surface 10 or 0x11, before the troop
tick: 3, 6, 9, 12 hits by size class (0–1, 2, 3, 4+), 1, 3, 5, 7 for an engine, one or two more for
a human's; thresholds **100** and **160** as literals
reach them; one man a frame, remainder carried; the dying figure's side picks `0xB` or `0xC`.
**An engine is `+0x194`, troop types 7–9**,

### 17.5 A wood goes up — fire arrows

`BattleMan_FireMissile` writes `+0x44 = 1` on an arrow when the shooter's unit is an AI's, of side
0, and `DAT_005530E8 > 3` — a human's figures on surface 0x0F, counted during `Battle_UpdateAllMen`'s
own sweep. `Missile_Step`'s **first** test: a missile with `+0x44` over woodland — for an AI's arrow
anywhere, for a human's only on the cell `+0x44` names — calls `FUN_00485861`, raises
`DAT_0053E9D0`, and frees the arrow. `FUN_00485861` checks its slot, writes **0x10**, and gives the
fire a life of `0x280 − 10 × ((x + y) & 0x1F)`.

`FUN_004859E5`, after the unit sweep, while `DAT_0053E9D0`: every 0x10 becomes 0x11, then every
0x0F beside a 0x11 catches. **One ring a frame through a connected wood**, until a frame turns
nothing from catching to burning. The garrison burns out an army hidden in a wood.

**And this answers §15.12's *"why surface 15 specifically"*.** A human's `+0x44` is not 1: it is
the unit's `targetCell`, copied by `BattleMan_StateCloseToAttack`, and `BattleUnit_Order` writes
`targetCell` only under its fifth argument — `DAT_0053E874`, *the hovered cell is surface 15* — for
wood alight**. `[V]` on each write; `[I]` on how often a player's unit is in state 17 to shoot it,
which is not built here.

### 17.6 A siege tower docks — `FUN_00491492`

`BattleMan_Step` (`0x0048F1DD`) calls it when a siege engine's step is refused. An engine tests a
**leading edge**, not a cell — `Cell_TryEnterEngine` (`0x00490C59`) over the three cells of
`g_engineEdgeOrtho` or the five of `g_engineEdgeDiag`, decoded from the executable as two cells
stops it**, friend or foe.

For troop type 8 only: from its polar facing (`+0x168`, which `FUN_00488436` keeps on the nearest
orthogonal with hysteresis on a diagonal) through the four orthogonals clockwise, the first where
the cell two ahead is **not
wall cell's flags cleared; **`BattleMan_Destroy` (`0x0046EBE4`)**; `FUN_004921E5` writes a ramp —
the tower's cell and the far step at 1, the flanks and diagonals `|= 0x10`; the 3 × 3's flags
`|= 1` and frames from `DAT_004D9DD0[k + d × 9]`; the wall cell's frame 1 or 2; the near step at
**2**; the pathfinding planes rebuilt; `FUN_0048EE46` files the wall cell as a defence post; breach
score **+3**, approach **+4**; `FUN_004262CF(0x11)`.

A staircase from the field to the wall top, one level a step, walled on both sides —
Readme's *"can not be moved again"*, because the tower is gone. **A tower docks only at height
exactly 2
docks: that is our invented layout, not the rule, and it is why `proving.rs` exists.

When the edge is refused and nothing docks, the original tries `FUN_004912EC` (`0x004912EC`):
`dir + k` then `dir − k` for k = 1, 2, 3, the first the edge test answers 1 to. Figure `+0x195`
keeps the way it turned (1 or 2) and only that way is tried until a straight step succeeds
(`00480000.c:6449`) or three tries fail. Then, refused within three cells of its destination
(`cmp ecx, 3; jge` at `0x0048FAE9`), it takes where it stands for it, and this comes before the
side-step is used; otherwise it steps aside, or waits a hundred frames. No engine is given a route:
`BattleMan_SetPath`'s one caller is the men's arm (`:6559`). Built for all three engines,
`runner/movement/engine.rs`, issue 239. `[I]`: that a ram ordered at a cell it cannot reach walks
round the castle in the original as it does here (`docs/oracle-requests.md` §17).

### 17.7 A rampart too high to shoot down — `Missile_Step#2`

The class-3 arm is gated `elevation != 0 && surface == 4 && frame > 2`. Below elevation 4 the hit
is counted in the cell's terrain byte, the cell collapses after sixteen, and `FUN_004262CF(0xF)`
plays; **at 4 and above nothing is counted**, the catapult is marked engaged — which its fire state
reads as *withdraw and try again* — and `Sound_PlaySlot(0x10)` plays. Either way the shot becomes
debris. A counted hit clears the mark and the debris never sets it, so the catapult stays `[V]` (C373).

**Our gate was the wall flag `0x20` and is now the surface**, `siege::shot_damages_wall`:
`elevation != 0` and surface 4. The flag was a defect and not a simplification — surface 4
carries no `0x20`, and `UnitOrder_SiegeAttCatapult` (`0x0048DB84`) aims the engine at surface 4
(`Siege_FindCellSurface4`, `0x00496566`), so **every shot that arrived where it was aimed counted
nothing** and a walk cell's byte `+0` stayed at the builder's seed of 1 for a whole siege. `frame >
2` has no counterpart here: our stand-in raster has no frames, `[D]`. Surface 8 — structure code 8,
flags `0x24`, elevation 1 in `Battlefield_BuildCastle` — fails `surface == 4`, so a shot does not
count on it; we accepted it until #9. The elevation split is the original's.

### 17.8 Found here and not built

* ~~**Men attack siege engines in the original.**~~ **Built**, C353: the 999 arm engages *any* enemy
  figure a walker steps at, and the scan before it counts engines `[V]`. An engine's `0x80` cells let
  no man in `[V]`, so one rarely gets beside it `[I]`. Enhanced lets in a man sent at one: B340, C354.
* ~~**Rams and catapults still step as one cell.**~~ **Built**, issue 239: every engine takes
  `Cell_TryEnterEngine`'s leading edge, and a ram's 6 (a wall or a raised bridge in the edge) is
  the battering, from two cells off. A one-cell ram drove into the gap beside the keep and its
  `0x80` shut the flag's cell.
* ~~**The player's fire arrow (state 17).**~~ **Built.** `BattleUnit_Order` writes unit
  `+0x30` under its fifth argument (`BattleUnit::target_cell`), `BattleMan_StateCloseToAttack`
  (`0x00484BF9`) looses on `BattleMan_FireMissile`'s own cadence and stamps `+0x44` from it, and
  `Missile_Step`'s first test lights that one cell and clears `targetCell` again — one ordered
  volley, one cell. `Order_StopShortOfTarget` and `Dest_FindReachableNear`, the same arm's
  destination pull-back, are still not built.
* `g_battleSizeClass`'s `scale × siegeEngines` term — `size_class` is fed the two armies' total
  alone
* ~~**A corpse's eighty frames now costs a picture too.**~~ **Built**, `C209`.
  `FUN_0047A814` puts a spent pot into state 2, whose collapse tick reaches `FUN_0048895E`
  and the pour frames 42 … 45. `Fighter::corpse` is `+0x173`, counted to 80, and `BattleRunner::corpse_gone` stands in for the original's
  freed slot, because an index here is a key and is not in the original.
  `BattleUnit_Order`'s re-pour inside that window is still `[D]`: §17.2's loop tests the
  owner and ours tests the living. §13.11.
