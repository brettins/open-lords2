# The original's bugs, and which of them we copy

This project reproduces *Lords of the Realm II* **including its defects**, because
reproducing it is the point. Since C444 a plain bug is fixed unless the player keeps it. That has accumulated a real list, and until now it was
scattered across `kingdom.md`, `battle.md`, `battle-ai.md`, `armies.md`, `diplomacy.md`,
`rules.md`, source comments and the corrections log.
what the original gets wrong, and we copy it on purpose"*.

This is that place. It exists so that **"make them switchable" is a small job later rather
than a rediscovery exercise** — §6 works out what the mechanism would have to be, and
deliberately does not build it.

## Three things this document keeps apart

Blurring these is the failure mode; the line between them is the whole value of the document.

| | what it is | where it lives |
|---|---|---|
| **1. The original's bugs, which we reproduce** | the subject | §2 |
| **2. Our bugs, which we fix** | corrections, not content. **Not here at all** | [`decisions.md`](decisions.md), C1 upward |
| **3. Dead or unreachable code in the original** | a rung that can never fire, a handler nothing calls. No behaviour, nothing to switch | §5 |

Two more sections exist because they are the ones people get wrong in the *other* direction:
**§3, the original's bugs we do *not* reproduce** — every one of those is a decision somebody
made, and three of them are undeclared — and **§4, behaviour that looks like a bug and is
not.** Each §4 entry would have been a real balance change if someone had "fixed" it.

## How to read an entry

Every entry carries the project's evidence mark, meant literally (`kingdom.md`'s legend):

* **[V] verified** — read out of the binary *and* cross-checked against a second independent
  source: an `L2.eng` string, a shipped file's bytes, an arithmetic invariant that closes, or
  the shipped `lastturn.sav`.
* **[D] decompiled** — a straightforward reading of decompiled C or of the instruction
  stream, with no second source.
* **[I] inferred** — consistent with everything measured, not proven.

**The mark is on the reading, not on the word *bug*.** Several entries are `[V]` on what the
code does and `[D]` on calling it a mistake, and say so. Where the entry is a *suspicion*, it
is in §4.3 and not in §2 at all.

Addresses are the GOG Windows build, `ImageBase 0x400000`, no ASLR.

---

# 2. The catalogue — the original's bugs, reproduced

## 2.1 The nine that change play the most

These are the ones a player could notice, written out in full. §2.2 onward is the long tail,
in tables, with the same columns.

### B1 — The harvest weather band throws away the labour cap

**What the original does.** `Grain_Harvest` (`0x0044D1E5`) computes what the reapers can
bring in — `min(fieldShare(crop), reapers × perWorker)` — and then four of the six
weather bands **overwrite** that result with a multiple of `crop[1]`, the *standing* crop, in
four separate `if`s that read the wrong word. *Sunny* stores `3/2` of everything the county
grew; *Frost* and *Storms* store `1/2`; *Flooding* stores `1/4`. Only *Cloudy* and *Drought*
leave the labour-capped figure standing.

**Why it is a bug.** The two neighbouring branches — at sowing and at growing — are
self-sourced; only the harvest's four read `crop[1]`. A county that sends one reaper into a
sunny field reaps 150 % of the whole crop. The labour cap, which is the entire point of
`Grain_Harvest`, is discarded in four cases out of six.

**Evidence.** **[V]** on the reading. `kingdom.md` §7.1.

**Reproduced.** `crates/l2-kingdom/src/land/mod.rs:485` — `harvest` computes `reaped` and then
deliberately ignores it for four of six bands.

**Reachability, which matters here.** It only bites with **Advanced Farming on**:
`Weather_UpdateAll` ends with `if (!g_optAdvancedFarming) band = Cloudy`, and *Cloudy* is one
of the two bands that leave the labour cap standing. The basic game never sees this bug; the
advanced game sees it in four seasons out of six. **[V]**, `crates/l2-kingdom/src/weather/mod.rs`.

**Switching it off** is one line in `harvest`: use `reaped` as the base. Not a data change —
the weather factors are a Rust `match` (§6.2).

### B2 — Half the counties can never draw a random event

**What the original does.** The event deck is 256 slots with 26 filled; one number is drawn
per **season**, not per county, and the counties then walk consecutive slots. The seed is
`g_seasonRandom * 2` and so always even; the wrap resets the index to 0, also even; and every
filled slot sits at `index ≡ 7 (mod 8)`, which is odd. County *k* therefore always lands on a
slot of parity *k*.

**Why it is a bug.** Counties 2, 4, 6 … 16 are permanently exempt from every random event in
the game, at every seed, for the whole game. Nothing in play reveals it, because the counties
that do draw behave

**Evidence.** **[V]** — arithmetic over the dumped deck, checked exhaustively across all 128
seeds, not sampled. `00448822 MOV EAX,[0x0058FD60] / ADD EAX,EAX` quoted from the
disassembly, not the decompiler, per `decisions.md` C13. `kingdom.md` §8.1.

**Reproduced.** `crates/l2-kingdom/src/event/mod.rs:998`, with
`only_odd_numbered_counties_can_ever_draw_an_event` and
`a_kingdom_of_even_numbered_counties_never_sees_an_event`.

**Switching it off** means changing the seed's parity or re-laying the deck. `EVENT_DECK` and
`EVENT_DECK_SLOTS` are Rust `const`s, not ruleset data (§6.2).

### B3 — The weapon a county finds is chosen by its county number

**What the original does.** Event `0x130` *"Weapons found."* and event `0x139`
*"Corruption."* both index the realm's weapon array with `(countyId & 3) + 1`.
with the county's own weapon type at `+0x290`. `FUN_0044938C` and `FUN_00449688` compute the
same index the same way, so it is a shared idiom, not a slip in one place.

A county finds and has embezzled a weapon unrelated to what its blacksmith makes.
what its blacksmith makes — and weapon type 0, the **crossbow, can never be found or stolen
at all** (§5, D6).

**Evidence.** **[D]** — two call sites, no second source.

**Reproduced.** `crates/l2-kingdom/src/event/mod.rs:319` — *"This is a bug and it is reproduced."*

### B4 — The empire tax happiness term is summed into a signed byte

**What the original does.** `Tax_SumEmpireHappiness` (`0x0044B99A`) sums every owned county's
`+0x16` — a signed byte from `g_taxHappinessOther`, as low as −15 at the top rate — into
realm `+0x28`, **also a signed byte**, and nothing clamps it. `Tax_CollectAll` then adds
`5 - rate` and that sum into county `+0x0E`, a third signed byte (`0x0044B76E`), and
`Happiness_UpdateAll` adds the result into `+0x0C`, a fourth (`0x0044BB4E`). Six counties at
50 % tax make 5 − 50 − 90 = −135, which wraps to +121. That usually wraps the happiness byte as
well, to 0; with six counties only a county at 6 or less gains, and at nine one at 51 or less.

**Why it is a bug.** Taxing a large empire hard enough can make its people *happier*. This entry has the largest
potential effect on play in the document, and **whether it wraps in an actual game has never
been tested** — `kingdom.md` §4.1 says so.

**Evidence.** **[V]** on all four byte widths, at the instructions; **[D]** on the consequence.

**Reproduced.** `Realm::tax_hap_empire` is an `i8` deliberately
(`crates/l2-kingdom/src/realm/mod.rs`) and `add_empire_tax_happiness` uses `wrapping_add`
(`realm/methods.rs`). `tax::collect` and `happiness::update` cut their sums to a signed byte
behind the same `Quirk::EmpireTaxHappinessWraps` (C392).

### B5 — The pathfinder never clears 36 % of its visit counters

**What the original does.** `Path_Search` clears its counters with
`FUN_004B3E51(0x004F6470, 0x1000)`, and that helper counts **bytes**. `0x1000` is 4,096 bytes
against an array of 6,400 one-byte counters.

**Why it is a bug.** Cells 4,096 and above — **rows 51 to 79, the bottom 36 % of the
battlefield** — begin each search holding whatever the *previous* search left there. A cell
down there whose stale counter already exceeds its step cost expands on its first pop, so its
terrain cost is silently not charged. Three independent checks fix the extent: the sibling
call passes `0x3200` for the `u16` cost array, `battle.md` records the counters as one byte
per cell, and `0x004F6470 + 6400` lands exactly on the next global the same function uses.

**Evidence.** **[V]**, from the instruction bytes.

**Not reproduced in play `[D]`.** `Scratch` (`crates/l2-sim/src/pathfind/mod.rs`) models the carry-over and a
test holds it, but the game's one call, `pathfind::search`, makes a new `Scratch` each time. Castles
charge step costs since C351 (`docs/decisions.md`), so the difference is live there. Carrying the
counters would put them in the save and the digest.

**Reachability.** Inert on `.skr` skirmish maps, where every step costs zero (§5, D15). Live
on random and castle battlefields.

**Note for §6.** This makes pathfinding **order-dependent**: a search's result depends on
which searches ran before it. Lockstep peers run the same searches in the same order and stay
identical, but a caller that reorders searches changes the paths. That makes it the entry
least safe to expose as a switch — §6.4.

### B6 — Every revolting mob walks to a shared cursor's county, not to its own destination

**What the original does.** `FUN_004AC499` and its picker `FUN_004AC5BA`:

```c
if ((g_season == 2) || (unit.destCounty == 0)) {
    if (++cursor > g_countyCount) cursor = 1;
    if (unit.county == cursor && ++cursor > g_countyCount) cursor = 1;
    unit.destCounty = cursor;
}
if (unit.destCounty != 0) {
    unit.destX = county[cursor].anchorX;      /* <- cursor, not destCounty */
    unit.destY = county[cursor].anchorY;
}
```

**Why it is a bug.** The county **id** comes from `destCounty` and the **coordinates** come
from `cursor`, and outside spring those are not the same county. A mob that kept last
season's `destCounty` walks to *this* season's cursor county's anchor while believing it is
going somewhere else. (The shared cursor itself, and the guard that can only skip one county
so that a mob on a one-county map lands back where it started.
bugs — but they are the same three lines.)

**Evidence.** **[D]**.

**Reproduced.** `crates/l2-kingdom/src/units_tick/mod.rs:422`, with
`phase_five_walks_one_cursor_for_every_mob`. The comment gives the second reason for keeping
it: *"a lockstep peer that 'fixed' it would desync."*

### B7 — A defending unit takes the rampart cell nearest the corner of the search box

**What the original does.** `Siege_FindCellSurface5` saves the query cell into two locals,
then **overwrites its own parameters** with the clipped top-left corner of the search box, and
then calls `Dist_Manhattan` with the parameters, not the saved locals. Its sibling
`Siege_FindCellSurface4` saves the query point first and does not have the fault.

**Why it is a bug.** `Order_ToSurface5Near` puts a defending unit on the rampart cell nearest
the **corner of the search box**, not the one nearest the post it was reserving. The
same overwrite pattern appears harmlessly in `FUN_00496768`.

**Evidence.** **[D]** — stated flatly as an original bug in `battle-ai.md` §10, from the
decompiled body and its sibling.

**Reproduced.** `crates/l2-sim/src/ai/mod.rs:909` — *"Reproduces an original bug… Left as
written."*

### B8 — A thirteenth unit deploys on the enemy's first slot

**What the original does.** `Deploy_SlotForUnit` (`0x0048169E`) does not bound-check the
ordinal, and the two twelve-slot deployment tables are adjacent — side 0 at `0x00553150`,
side 4 at `0x005531B0`.

**Why it is a bug.** A side-0 army of more than twelve units deploys its thirteenth on the
enemy's first slot. Reachable in practice, because boiling oil holds one figure per unit and
so inflates the unit count cheaply.

**Evidence.** **[V]**-grade — asserted from the two table addresses and `Battle_RaiseSide`
(`0x0047FEA7`). `battle-ai.md` §11.

An army of 620 knights and 90 each of the six other troop types also makes more than twelve,
with no oil: `runner/deploy_slot_tests.rs`.

**Reproduced.** `deploy_slot` (`crates/l2-sim/src/runner/simulation/queries.rs`) behind
`Quirk::ThirteenthUnitDeploysWithEnemy`; fixed, the thirteenth unit shares its own side's first slot `[D]`.
**Always fixed in a network game** (#17). Past the twenty-fourth entry the original
reads unidentified bytes and we clamp instead, and say so — see §3.

### B9 — The battle AI's attack jitter is not centred

**What the original does.** `Battle_UpdateStrengthAdvantage` (`0x0047FC01`) jitters the
strength ratio by `(rand & 0x1F) - 10`, which is **−10 … +21**, not ±10.

**Why it is a bug.** It looks like a `- 16` that became a `- 10`. With the attack threshold at
5, the AI is biased about half a point *toward* attacking, permanently.

**Evidence.** **[D]**.

**Reproduced.** `crates/l2-sim/src/ai/mod.rs:430` — the bias is a real behaviour.
is a real behaviour."*

## 2.2 The county economy

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B10** | **Any ale at all buys the full five happiness in a village under ten people.** `Ale_Apply` (`0x00428C42`) walks rungs of `crowns >= rung × (population / 10)`; below ten people the step is 0, so `crowns >= 5 × 0` is true at the top rung. | [D] | `happiness.rs:136`, and the test at `:404` |
| ~~**B11**~~ | ~~The ale allowance is never reset.~~ **RETRACTED — this was not a bug and the "[V]" was wrong.** `Happiness_UpdateAll` (`0x0044BAEA`) zeroes `+0x219` every season for every county, in the same run of statements that clears `shownAle`. The claim rested on a search for writers *in the ale code*; the writer is in the happiness code, one line from a field the same paragraph described. `Readme.txt`'s *"Ale Limitations"* had said the benefit was per season in English. | the reset is quoted in `decisions.md` C53 | `happiness.rs::update` clears it; `trade.rs`, and the seasonal test in `crates/l2-game/tests/merchant/main.rs` |
| ~~**B11a**~~ | ~~An unowned county trading on its own account is checked for neither stock nor gold.~~ **RETRACTED — unreachable.** Both guards in `Merchant_Trade` (`0x004284CE`) are inside `if (realm != 0)`, and no caller sells with realm 0, or buys with realm 0 past a purse test of its own. Selling: `Ai_SellGood` (`0x004A4A3F`) is called by `Ai_TradeForCounty` (`0x0049E39B`), which the three AI-realm farming styles call under `Ai_ManageCountyFarms` (`0x0049DD01`, realms 1 to 5), and by `FUN_0049F431`, a lord's turn step 7; `AI_ManageFields(0)` (`0x0049DFC6`) dispatches `Ai_FarmStyleNeutralArable` and `Ai_FarmStyleNeutralGrazing`, which only buy. Buying: `Ai_BuyGood` (`0x004A4B12`) tests `price * qty <= purse` before its `Merchant_Trade` call; `Ai_BuyGoodDownTo` (`0x004A4C41`) is reached only from `Ai_TradeForCounty`. A player's trade passes `g_localPlayer`. So a trade never takes the store or the purse below zero. Issue #299. | [V] — every caller of `Ai_SellGood`, `Ai_BuyGood`, `Ai_BuyGoodDownTo` and `Merchant_Trade` read 2026-12-12; [I] that `NetCmd_ReadMerchantTrade`'s realm byte is always the sender's own | `trade::engine::trade` keeps both guards inside `owned`; `Quirk` bit 5 is retired; `an_unowned_county_trades_out_of_its_purse_and_is_never_refused` pins the realm 0 skip, a state no caller reaches |
| **B109** | **A ration split aimed at an empty store eats less food than the level costs.** `Ration_Apply` (`0x0044DF5F`) passes the wanted level against the whole larder, totals what Triple's split could fetch with each side capped at its store, lowers the level until demand fits that total, then re-splits the lower level and caps each side again. Nothing moves the capped side's share to the other store. 600 people with no herd, wanted Triple, slider at 33 % livestock: **Double achieved, 134 sacks eaten**, where Double asked for directly eats 200. A herd county with the slider at grain leaks the same way in heads. Reported by a player with a video; issue #15. Jen With a B's `RationFix` (lords2-hd 1.7.0) patches the same second cut (`0x0044E4A2`–`0x0044E523`), and only with the slider between its ends. | [V] — both descents and both caps read in `00440000.c` | `ration.rs::pay_in_full` behind `Quirk::SplitShortfallGoesUneaten`: the original's level, paid in full from the other store. **Always fixed in a network game** (`Quirk::fixed_online`, `Quirks::online`), because it is an exploit one player uses against another |
| **B275** | **A grain field lost after sowing is charged at the loss and again at every later grain step.** `County_DestroyField` (`0x00469E5B`) and `FUN_0046965A` take the field's share out of the standing crop `crop[1]` and step `+0x206` down, but leave `+0x202` as sown. `Grain_FieldShare` (`0x0044D281`) then scales by `fieldsGrain / +0x202` at the top of `Grain_Grow`, whose result is written back to `crop[1]` in Summer and Autumn, and of `Grain_Harvest`. Four fields sown, one lost in Spring, 1,000 standing: 750 after the loss, then 562, 421 and 315 before labour, fertility and weather, where one charge leaves 750. Reported by lords2-hd (`WheatFix`, which scales by `+0x206` instead); issue #22. | [D] — both cuts (`00460000.c:6073`, `:6357`) and the three steps (`00440000.c:8603–8640`) read; not run | `land/fertility.rs::field_share` behind `Quirk::LostFieldCutsCropAgain`: fixed, it divides by `+0x206` (lords2-hd's `WheatFix`), and `land/grain/actions.rs::grain_season_tick` lowers `+0x206` to the field count after each step, so a loss with no cut of its own (*Locusts*, the brush) is charged once too. The cut at the loss (`field/operations.rs::grain_to_pasture`, `movement/stepper.rs::destroy_field`) is kept either way |
| **B294** | **A grain field painted after the sowing is drawn as a growing crop, though nothing was sown in it.** `Field_SetType` (`0x00438BEC`) paints the grain brush as terrain `2` in any season. Every arm of `Grain_SeasonTick` (`0x0044C8AE`) ends at `0x0044CF3B`, which calls `FUN_00469D21(county, band, variant, 2, 0x0E)`, and the sweep tests only the tile's county, its farmland bit `0x20` and its terrain against `2 … 0x0E` (`0x00469D92`, `0x00469DA0`). So a field painted in Spring is drawn in Summer and Autumn at the stage of the fields sown in Winter. It adds no crop of its own: `Grain_FieldShare` (`0x0044D281`) only scales the crop down, by `fieldsGrain / +0x202` while `fieldsGrain` is below `+0x202`, so a late field makes up for a sown field ploughed under since. A field lost to a raid (`County_DestroyField`, `0x00469E5B`) or turned to pasture (`FUN_0046965A`) has already taken its share of `crop[1]`, and a late field only stops the repeated cut (B275). The grain ceilings after the sowing search over `crop[1]`, not the field count. With *Advanced Farming* on it costs fertility like any grain field. It also misdirects raids: `Ai_FindStandingCropTile` (`0x004A689D`) aims at terrain above 2, so an AI can raid a field with nothing in it. A player read it as wheat that grew without a Winter sowing. | [V] — the sweep read at the instruction, and a side-by-side run under Wine on 2026-12-05 with *Advanced Farming* off: the original drew the Spring field at the sown field's stage and moved no crop word and no grain farmer. The `Grain_FieldShare` and `County_DestroyField` readings are `[D]`, read and not run (`docs/oracle-requests.md` §14) | `land/grain/display.rs::grain_repaint_fields` and `field/ui.rs::set_type` behind `Quirk::UnsownFieldLooksSown`: fixed, the Summer, Autumn and Winter repaints draw `+0x202` fields growing, those already staged first, and the rest bare; the grain brush keeps a sown field's stage. [D] ours, #109: the switch redraws every county's grain at once, `Kingdom::repaint_grain_fields` |
| **B274** | **A county at full health is banded Good, not Perfect.** `Health_UpdateAll` (`0x0044BD9F`) bands the meter with `Table_Lookup(meter, g_healthBandLadder, 5, 3)`, and `Table_Lookup` (`0x00404E4B`) is strict (`404e8a cmp [ebp+8],eax / jge`): the ladder's last row is `(100, 4)` and the meter is clamped to 100, so 100 matches no row and takes the fallback, 3. Good is 3 % deaths for Perfect's 0 and +1 happiness for +2, and band 3 adds +1/+2/+3 on Normal/Double/Triple, so a county fed Normal or better that reaches 100 stays Good for as long as it is fed. Reported by a player (Jen With a B); issue #16. | [D] — the decompilation and the instruction agree; the player's in-game observation agrees; an oracle read of a county at 100 would make it [V] | `health.rs::band` behind `Quirk::FullHealthBandsGood`: fixed, 100 is Perfect and every other threshold stays strict. **Always fixed in a network game** (`Quirk::fixed_online`) |
| **B279** | **Upgrading an unfinished castle credits its full bill and forgives what it still owed.** `Castle_Order` (`0x00436D02`) writes `castleType` at the order, so a second order subtracts `g_castleMaterial[castleType-1]` for a castle not yet paid for, refunds any negative column into the realm, and overwrites `+0x1D0`/`+0x1D4`. `CastleBuild_Confirm` refuses only same type (`0x93`) and smaller (`0x122`), never a build in progress. On empty stores, stone castle then royal leaves 400 wood and 1,000 stone owing for a royal castle (800 and 3,000); palisade, motte, keep, stone in a row owes 1,000 stone and refunds 400 wood never paid. Named by a player (Socius) as "the free stone castle exploit"; that this is the one meant is [I]. Issue #21. | [V] on the code | `industry::castle_bill` behind `Quirk::UpgradeForgivesUnpaidCastle`: fixed, the unpaid remainder joins the new bill while a build is in progress; a finished castle still refunds. The build panel prints the same bill. **Always fixed in a network game** (`Quirk::fixed_online`) |
| **B280** | **Game Speed is lopsided: 90 to 100 is six times faster, and 0 stops the world.** `FUN_004BB978` (`0x004BB978`) ticks every `((100 - g_optGameSpeed) / 10) * 10 + 2` ms and never at `iVar3 >= 10` (`004b0000.c:7638`), so the eleven settings run 92, 82, … 22, 12 then 2 ms a step: each notch adds a fixed 10 ms, the top notch jumps from 83 to 500 steps a second, and speed 0 freezes the turn and the battle with nothing on screen saying so. Measured under Wine 11.22: every gap 12 ms at 90 and 2 ms at 100. Issue #58. | [V] on the code and measured | `Pace` (`crates/l2-game/src/screen/pace.rs`) behind the presentation quirk `even_game_speed`: fixed, 90 keeps its 12 ms and each notch scales the pace by 2^(1/3), from 10 steps/s at 0 to 105 at 100. A pacing preference, never a number in the world, and a network game ignores the setting either way |
| ~~**B12**~~ | ~~Turning castle building on removes its labour share.~~ **RETRACTED — misread.** `Industry_ToggleFromMap` (`0x0043D309`) calls `Labour_ToggleIndustryShare(county,3,local_c)` with the pre-flip value, flips `+0x1B0`, then **recomputes** `local_c = (+0x1B0 != 0)` and falls through to the common `Labour_ToggleIndustryShare(county,local_8,local_c)` with `local_8 = 3`. The toggle is a guarded setter (it acts only when share `== 0` and `on == 1`, or share `!= 0` and `on == 0`), so the first call is a no-op when share and switch agree and the second lands the share on the new state. | [D] — both calls and the guard read 2026-09-23 | **ours is wrong**: `industry/ui.rs::toggle_from_map` makes one call with the pre-flip value under `CastleSwitchMovesShareBackwards`; the faithful order is two calls, stale then fresh |
| **B13** | **The levy slider lies about what it took.** `Levy_SetPercent` (`0x00435EBC`) walks the requested percentage down until the county can afford it, but `pct` is a by-value parameter, so `g_levyPercent` is never written back: the slider can read 80 % while the county gives up 59 %. | [D] | `Levy::settled` is the lowered figure, and `Game::set_levy_percent` writes it back when fixed. **Switchable**, fixed unless the player keeps it (C444). Presentation switch `levy_slider_shows_the_levy`. |
| **B14** | **A realm one crown short of its wage bill pays nothing and loses nothing.** The `else` branch of `Wages_PayAll` is the only place the treasury is debited. And the bankruptcy escalation counter at `+0x158` **wraps to 0 after stage 5** instead of saturating, so a realm that never pays loses its armies once every six seasons, not permanently. | [V] | `industry/wages.rs::pay` behind `Quirk::ShortWageBillIsFree`, `kingdom.md` §7.4. Fixed, a short realm pays what it has and the counter holds at 5 until a bill is paid in full `[D]`. **Always fixed in a network game** (#17) |
| **B15** | **The migration inflow list is written with no `break`**, so a county's sixteen `inflowSources` bytes hold one repeated value instead of a list, and `largestInflow` and its source come from that one county. Nothing outside `Migration_UpdateAll` (`0x0044A6BA`) reads the three fields, so no screen shows it. | [V] | `population/migration.rs` (C392) |
| **B16** | **A county that dies out records a negative death count.** `deaths = pop` with `pop` already negative — almost certainly a lost negation or a `popLast`. | [D] | `population.rs:190`, `lib.rs:94` |
| **B17** | **The AI unrest ladder has a dead band from happiness 1 to 10.** ≥ 41 resets the counter, 11 … 40 walks it down, below 1 walks it up; 1 … 10 does nothing at all, so an AI county deep in revolt territory has its unrest frozen. | [D], and hedged — the source doc may have abbreviated `< 11` into `< 1` | `unrest.rs:17`, `lib.rs:92` — *"reproduced literally"* |
| **B18** | **The herd forecast subtracts the slaughter twice.** `FUN_0044DD4D` runs off `herd − herdEaten` while also assuming next season slaughters as many again. | — | `land.rs:718` |
| **B98** | **Every one of the small-herd bonus's three steps makes the smaller herd breed faster than the larger one.** The bonus in `FUN_0044DA99` is a *step*, not a taper — `+10000` below 5 head, `+5000` below 10, `+2000` below 25, per ten thousand — and each step down is worth more than the animal that triggers it. Fully staffed at low crowding in spring: **4 cows → 7 calves, 5 → 4; 9 → 10, 10 → 6; 24 → 16, 25 → 10.** So at three points on the ladder a player is better off eating a cow than keeping it, and buying one is worse than buying none. Each band is individually sensible — the whole point is that a nearly-wiped-out county can recover | [V] — the three constants are `docs/kingdom.md` §13's instruction stream, and the six calf counts come out of `land::herd_growth` at the ceiling `Herd_LabourEstimate` picks | `land.rs::herd_growth` reproduces the ladder as written. **Kept**: a taper would be ours, and the effect is small, invisible above 25 head, and arguably part of the comeback mechanic the bonus exists for. A ruleset can smooth it — `HerdTable::small_bonus` is three `(below, bonus)` pairs and nothing else reads them |
| **B19** | **A county can never want every one of its people on the fields.** `Grain_Sow`'s worker search loops `workers < population`, stopping one short; and when the search finds nothing the floor/ceiling pair is left at its initialisers, −1 and 0. | [D] | `land.rs:819`, reproduced by search, not closed form because the integer truncation is part of the answer |
| **B20** | **A county with no pasture is forced to maximum crowding twice** — once through a sentinel density and again as an explicit override after the bands. | — | `land.rs:563`; both reproduced *because they are separable* — a ruleset that lowered `no_pasture_density` would find the override still holding |
| **B21** | **The history ring records counties 1 … 16 unconditionally**, not `1..=g_countyCount`, so slots above the map's county count are filled from unused records. | — | `kingdom.rs:202` — *"what a reader of the ring has to expect"* |
| **B21a** | **The village's "put everybody to work" gesture reads two words past the end of its table.** `Village_BalanceAll` (`0x00439EDB`) loops `for (i = 0; i < 10; i++)` over `g_jobClusterToSlot` (`0x004D6780`), which has **eight** entries. The two past the end are the head of the table that follows, and they are **4** and **6** — read out of the shipped executable, not inferred. The effect is benign and arguably useful: slot 4, *Iron mining*, is otherwise unreachable from a cluster number unless cluster 0 has been overridden to it, so the overrun is what makes the gesture cover all nine slots. Slot 6 is balanced twice, which is idempotent. | [V] — the ten words are asserted against the user's own `Lords2.exe` in `crates/l2-view/tests/install/main.rs` | `l2_view::village::CLUSTER_TO_SLOT_BALANCE`, ten entries with the overrun written down; `Game::balance_all_labour` loops the same ten |
| **B92** | **Summer's climate ladder skips band 3 and has an arm that can never run.** `FUN_00449D6E` returns the local weather swing for the chosen county and its neighbours, off the county's climate band at `+0x21E`. The five bands plainly want `+4, +2, −8, −12, −24`, and the fourth test reads `field_0x21e == 4` where it wants `== 3`: so **band 3 (counties 10 and 11) gets nothing at all in Summer**, band 4 takes the −12 written for band 3, and the −24 arm is unreachable. Winter's ladder, three lines further down, is complete — which is what makes this a slip, not a design. | [V] — the two identical `== 4` tests are in the decompiled body, and Winter's parallel ladder is the control | `weather.rs::local_modifier`, reproduced literally with the hole named; `the_summer_climate_ladder_skips_band_three_and_never_reaches_minus_24` asserts the dead arm cannot be reached from any county index |
| **B104** | **An event letter keeps its headline and loses its number.** `Event_RollAll` (`0x00448819`) sets `eventFired` and `eventId` and clears neither again; the *only* thing that clears `eventFired` is `Event_Post` (`0x00448D7E`), which `Battle_Frame` runs once a frame for `g_selectedCounty` alone. So a letter for a county the player is not looking at **waits**, and arrives the frame he clicks it — a season later, or ten. Meanwhile `Population_UpdateAll` zeroes county `+0x2F8` every season and rewrites it only when `+0x1FB` is non-zero, and `Event_RollAll` clears `+0x1FB` — so the Wedding-fever letter opened two seasons late prints **`0 extra births.`**, and the Plague's prints `0 extra deaths.` The headline and the body are still right; only the figure has been taken away underneath them. And `eventId` is cleared by *nothing at all*, so the county panels go on quoting a finished event until the county draws another. | [V] — `Event_RollAll`'s loop head clears four fields and neither flag; `Event_Post`'s whole body is nine lines with one caller (`RefsTo`); `siege-aftersie.sav` holds a county with `eventId` `0x8E`, `eventFired` set and `+0x2F8` at zero | `l2_kingdom::event::roll_all` clears the three modifiers and the tax gate only; `l2_game::message::post_event` is `Event_Post`. `a_letter_left_waiting_for_seasons_prints_a_figure_its_season_has_zeroed` reads the zero off the player's own save. The letter still waits for its county, which is the rule. **Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::WaitingLetterLosesItsNumber`: the county keeps the figure until its letter is read. `docs/decisions.md` C210 |
| **B22** | **`Grain_Sow`'s two early exits do not clear the shortfall flag.** An empty store or an empty workforce returns 0 with the flag left as it was. | — | `land.rs:295`. Reproduced, and listed only for completeness: nothing observable turns on it, because a county that sowed no seed grows no crop either way |

## 2.3 The AI

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B23** | **The AI turn's completion sentinel is stored as 1000.** The increment below the dispatch sits outside the `if` that writes 999. Every reader tests `< 999`. | [V] from the disassembly (`0049A985 INC dword ptr [aiStep]`) | `ai.rs:240`; `Realm::turn_done` tests `>= 999` because of it |
| **B24** | **Later realms in the array get a longer turn.** The finish test is `15 + 2 × realmIndex <= aiStep`, so realm 5 gets ten more steps than realm 1. Steps above 14 dispatch nowhere, so what they buy is extra chances for the army-launch condition to come good. | [D] on calling it a mistake | `ai.rs:216` |
| **B25** | **A zero gold threshold takes a castle type out of a lord's ladder** instead of meaning "free", so two of the four lords can never build the largest castle at any treasury (§5, D7). | [V] scoped to what realm `+0x4D` counts | `ai.rs:497` |
| **B26** | **The castle concurrency count is not refreshed as builds are ordered.** The limit is tested inside the county loop against a count that still reads what the season started with, so a lord with a limit of 4 and five castle-less counties can start **five** builds in one pass if he began it with none. | [D] — confirmed again from lords2-hd's `CastleCapFix`, whose limit table at `0x004D8AE8` is `g_aiPersonality` `+0x90` by lord, not difficulty | `ai/economy/construction.rs:24` |
| **B27** | **The AI's ration ladder punishes a county fed on cattle.** `Ai_SetRations` (`0x004A4782`) sizes the larder as `herd*5 + herd*10 + grain*6` — counting the herd twice — and puts two dairy rungs above two store rungs. The Double dairy rung lowers the answer, so a cattle county is fed Double where a grain county holding the same food is fed Triple. Two of the four lords are graziers. | [V] on the arithmetic, [D] on calling it a bug | `ai_farm.rs:475` |
| **B28** | **The Winter grain quota underflows for a tiny county.** The subtraction is unsigned and passed to a signed parameter, so a small county gets a negative quota and **every grain field is returned to fallow**. | [V] | `ai_farm.rs:579`, reproduced exactly by `i32` |
| **B29** | **"Add a field" does nothing while a field is already reclaiming.** `FUN_0044C6C4` paints a reclamation order onto a wasteland tile, and a tile already reclaiming spends a place in the quota without anything happening — so at four seasons a field, the AI's expansion is stalled most of the time. | [V] | `field.rs::order_reclamation`, `ai_farm.rs:71` |
| **B30** | **Farm style 9 ends on allocate with no closing estimate**, so a style-9 county's panel forecast is permanently one allocation stale. | — | `ai_farm.rs:670` — *"reproduced, not an oversight"* |
| **B31** | **An unowned county holding farm style 9 is dispatched nowhere.** `Ai_ManageCountyFarms` writes county `+0x1FE` from the lord's personality; `AI_ManageFields` — the only pass that runs on unowned counties — only reads it and dispatches styles 0 and 1. An unowned county farms the way its last lord farmed, and one holding style 9 is never managed at all. | [V] | `kingdom.md` §8.6, `ai_farm.rs` |
| **B32** | **Siege engines fall off the end of the strength-weight ladder and count 1** — a missing `else` in the original. | [D] | `l2-sim/src/ai.rs:114` |
| **B33** | **A shooter on surface 1 will not take a target on surface 5.** An exclusion with no evident reason. | — | `l2-sim/src/ai.rs:686` |
| **B34** | **A failed wall search leaves the destination changed but unordered.** `Order_ToWallBelowKeep` writes the offset destination *before* the search and only re-issues the order when the search succeeds. | — | `l2-sim/src/ai.rs:899` |
| **B70** | **An eliminated realm below the leader's index switches off the gang-up rule for the rest of the game.** `FUN_004A01EA` picks the realm each AI treats as the threat, and its loop is `for i in 1..6 { if (realms[i].rank < 2) { … } }` with `return` inside. `crate::ai::rank_realms` leaves rank 0 on a realm that is out of play, and 0 is `< 2` — so the loop stops at the first eliminated realm and the searcher ends with no threat at all. On a map where realm 1 is knocked out early, nobody ever concentrates on the leader again. | [D], and the early `return`s are in the disassembly | `ai_army.rs::pick_threat` |
| **B71** | **`FUN_004A6270` returns 1 after disbanding its own army.** Mission 4 disbands an army that can find no castle with room for it, and then returns the "re-path me" value — so `Ai_AdvanceArmies` flood-fills from and writes `moving = 1` into a record `Army_Destroy` has already cleared. | [D] | `ai_army.rs::mission_join_garrison` — the slot is empty here, which is the same observable outcome by a route that cannot read freed memory |
| **B72** | **Mission 2's "attack where you stand" arm never updates `destCounty`.** `FUN_004A5B1F`'s last branch walks the army at the county it is standing in while unit `+0x151` still names the county the branch above it rejected. In the same arm, an *ally*-owned county with no alternative target aims the army at **county 0**, whose anchor is `g_counties[0]`'s. | [D] | `ai_army.rs::mission_seek_enemy` — both reproduced, both named |
| **B73** | **A dead call with two identical arms.** `FUN_004A5B1F` calls `FUN_00467F2E(county)` — *"does this county border a foreign-owned one?"* — between two branches and **discards the result**; the two arms it was written to choose between are the same code. Not reproduced, because a call with no side effect and an unread result is nothing to reproduce. | [D] | `ai_army.rs::mission_seek_enemy`, stated in the doc comment |
| **B74** | **`Diplo_ActionAllowed` is not a predicate, and the AI's own map search corrodes its alliances.** Every time it is asked about a county or a unit belonging to the asker's ally it increments the asker's own grudge against that ally. Both AI county choosers call it once per county, and the mission-3 and mission-6 enemy searches call it once per unit slot — so an AI hemmed in by its ally accumulates grudge by looking at the map, and the Knight's tolerance of 5 is reached in a handful of turns. | [D]; `symbols.json` already marks the function `[inferred]`, this is the per-turn volume | `ai_army.rs::action_allowed` — reproduced |
| **B75** | **Tile (0, 0) can never be a destination.** All three of the AI's destination finders keep their best candidate as a byte *offset* into the tile array and use **0** as the "nothing found" sentinel, so offset 0 is indistinguishable from failure and the county's fallback tile is used instead. Harmless on every shipped map. | [D], three functions with identical bodies | `ai_army.rs::aim_tile` — reproduced, because the alternative is a difference nobody would ever find |
| **B35** | **Siege attack scripts stall the unit that is doing its job.** `UnitOrder_SiegeAttCatapult` and `UnitOrder_SiegeAttTower` `return` before the `orders` increment on their wall-found path, so a unit successfully doing its job stops advancing its script. The catapult's stall lasts one think where the unit's destination is at elevation 1 to 3: `Formation_SendFigure` puts the man into state 12 and the next think skips him (`00480000.c:5670-5671`, issues #19, #378); on elevation 0 it persists. The catapult's own wall search takes only cells at elevation 2 or lower (`00480000.c:5672`, issue #377) `[V]`. The tower's stall is real. | [D], the state-12 part [I] | `battle-ai.md` §1.3 |
| **B86** | **Two of the three envy tiers in `AI_Diplomacy` are unreachable.** The ally-is-winning rung reads `if (v < 0x15) { if (v < 0x22) { if (0x32 < v) grudge += 4; } else grudge += 2; } else grudge += 1;` over the ally's share of the map. `v < 0x15` implies `v < 0x22`, which makes `+= 2` dead, and implies `!(0x32 < v)`, which makes `+= 4` dead. **Only `v >= 21 → +1` can fire**, so envy of a runaway leader accumulates at the same rate whether the ally holds 21 % of the map or 90 %. | **[V]** — arithmetic over three constants, not a reading | `diplomacy.rs::ai_diplomacy` — reproduced by writing **only the rung that can fire**, which is what the code does |
| **B87** | **An alliance with an eliminated realm survives reconciliation if the dead realm's index is higher.** `Diplo_ReconcileAlliances` drops a pairing whose partner it has already marked dead — but the "already marked" array is one the same ascending loop is filling, so at realm *n* it can only see realms below *n*. A realm allied to a higher-indexed dead realm falls into the `else`, where the partner still points back, and the function **writes the alliance back on both sides**. | [D] | `diplomacy.rs::reconcile_alliances` — reproduced, and the doc comment says which half of the test is the bug |
| **B88** | **`Diplo_ReconcileAlliances` invents alliances.** A realm whose `ally` byte points at a partner that points at nobody causes the function to write `ally` back onto the partner and set `allied` in both directions. So a one-sided write anywhere in the game becomes a real, mutual alliance at the next `Turn_Tick`. | [D] | `diplomacy.rs::reconcile_alliances` — reproduced |
| **B89** | **Asking an ally to attack a county of your own is refused with the wrong sentence.** `Diplo_SendClicked`'s kind-6 ladder answers `owner == localPlayer` with `L2.eng` **244**, *"This county is part of our alliance, my Lord. We can only ask that those territories belonging to our enemies be attacked"*, which is what the *next* rung is for. No group says that the county is the player's own: 242, *"does not belong to us"*, is kind 5's and would be false here. | **[V]** — the two branches send the same group id | `screens/diplomacy/compose/helper.rs::refusal`. **Switchable**, fixed unless the player keeps it (C444). Presentation switch `own_county_has_its_own_refusal`: 244 with its first sentence made *"This county is ours, my Lord."* `[D]`, the words ours. |
| **B90** | **Declining an AI's alliance offer does nothing at all — not even a refusal.** `FUN_00436872`, the *"Accept alliance ?"* prompt, guards its whole body with `(realms[offerer].isHuman != 0) || (hotspot != 0)`. In single player the offerer is an AI, so a **no** fails the guard and the function returns having stored the answer in a global nothing reads. The offer lapses silently when the offering realm clears `offerPending`. | [D] | not reproduced — the prompt is not built, because `Msg_DrawWindow`'s window layouts have never been read. `docs/arms.json` `0x00436872/accept-alliance-prompt`, status `missing` |

## 2.4 Things that move

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B36** | **The pathfinder never relaxes a cell.** `Path_Search` (`0x0047095E`) considers a neighbour only while `cost[neighbour] == 0`, so the first cost written stands even when a cheaper route arrives later. It is a weighted search with no mechanism for the weights to win. | [D] | `pathfind.rs:23` — *"the original's paths are the specification, and 'fixing' this changes where armies walk"* |
| **B37** | **The battle frontier queue wraps at `0x1900`.** A search that outgrows 6,400 entries silently overwrites its own frontier and returns a path derived from a corrupted queue instead of failing. | [V] | `pathfind.rs:50` (`QUEUE_CAP`) |
| **B38** | **The campaign flood-fill queue wraps at 1,024**, so a fill that outgrows it stops early with a **half-filled distance field**. Its head and tail cursors are globals shared by both distance fields even though the buffers are per-field. | [D] | `movement.rs:72` — *"reproducing it costs one modulo"* |
| **B39** | **An unreachable destination comes back as an empty path, not as a failure.** `dist[dest] == 0` satisfies `Move_ExtractPath`'s first `< 2` test immediately, so the original returns success with `pathLen = 0`, the caller sets `moveState = 2`, and the army does not move. | [D] | `movement.rs:280` — *"the order is accepted and nothing happens, which is observable and therefore not ours to improve"* |
| **B390** | **The route marks promise a march the army cannot finish.** `Move_BuildCostMap` (`0x0046FF43`) writes 3 for a field square with terrain below 2 or from `0x17` up: fallow, waste, flooded or parched. `Unit_CrossField` (`0x0046673C`) tests no terrain and adds 3 to the usual 3 on every field square. So the route marks (`Map_DrawPathMarker`, `0x004081A6`) and the route count a bare field at half what the march charges, and the army stops short. | **[V]** both functions, instructions read | `CampaignMap::army_cost_map` prices a player's order and its marks at 6 on every field. **Always fixed, no switch**, so *Keep every original bug* does not bring it back. Computer lords' armies, mobs, merchants and carts still route by the original's map, and so do a player's men stepping off a shared square (`FUN_00467196`) or split off into a castle. C460. |
| **B401** | **An army that reaches its target on a short last step goes in without asking.** `Move_FloodFill` (`0x0046F700`) writes 1, not 0, on the army's own square (`0x0046F76F`). `Map_HoverUnitTarget` (`0x004A8E0B`) takes a square counted at 100 or more (castle, county town, village) as its cheapest neighbour plus one (`0x004A8E80`, `FUN_00470678`), and when the moves left are below the count (`0x004A9152`) it clears all six targets, so `Map_ConfirmMoveOrder` (`0x004A9252`) orders the march with no question and no refusal. `Unit_Step` (`0x00465D28`) still takes a step while any move is left, whatever it costs. So *Garrison castle?*, *Besiege castle?*, *Slaughter villagers?* and the `Castle in county.` refusal (`L2.eng` 286) are skipped with one move left for the last step, and *Combine armies?* and *Destroy field?* whenever fewer moves are left than that step costs, or just as many. | **[V]** instructions read; **[D]** on calling it a mistake | `Kingdom::arrives` asks whenever the march gets there this season. **Always fixed, no switch.** An army that stops short is still not asked. C479. |
| **B40** | **`Move_FloodFill`'s first argument is not really a player.** Every call site but one passes literal 0 and `Unit_OrderMove` ignores its own parameter, so the two distance fields are "local player's" and "everyone else's" — and when the human is realm 0, the AI's searches land in the local field too. | — | `movement.rs:102` (`Routing`) |
| **B41** | **`Units_Tick` returns the moment a battle opens**, leaving every higher slot unmoved: an army in slot 9 does not move on the tick an army in slot 4 picks a fight. | — | `units_tick.rs:180` |
| **B42** | **A mercenary band overshoots a county after making an offer.** The second `nextCounty++` has no wrap guard, so the band sits at `countyCount + 1` for a season until the next call's guarded increment wraps it — costing the band a county. | [D] | `mercenary.rs:252` — *"Reproduce the sequence, not the invariant."* |
| **B309** | **Merging an army that has hired mercenaries frees the band for hire again, while the merged army keeps its men.** `Army_Combine` (`0x004AA181`) copies the band bytes `+0x195`..`+0x197` to the survivor and does not clear them on the absorbed army; its `Army_Destroy` (`0x004AA039`) then runs `Unit_Free` (`0x0046F0A9`) and `Mercenary_Release` (`0x004AC6FE`), which writes the band's hire record to 0. The band walks the map again and can be offered and hired by a second army, so one band's men can stand in two armies. Merging a garrison reinforcement through `Army_GarrisonApply` (`0x004A79A3`) does the same. | [V] on the code | `unit::combine` behind `Quirk::MergeFreesMercenaryBand`: fixed, the hire record names the survivor and the absorbed army's band is cleared before `Army_Destroy` (`docs/decisions.md` C311); a band killed to the last man in the surviving army, whose id the merge writes over, is freed too (C393) |
| **B321** | **An army with no ally, standing in a county nobody owns, is counted as friendly troops.** `Army_RecountCountyTroops` (`0x004AD6C0`) tests `g_realms[unit.owner].ally == county.owner` with no "has an ally" test, and an unallied realm has `ally == 0` as an unowned county has `owner == 0`. The men land in `+0x198`, not `+0x19C`. Rations and the county screen add the two together and the two readers of `+0x19C` (`ally_request_still_stands`, the diplomacy helper) test an owned county, so no screen shows a difference. | [D] on the code; [V] in `old_turn.sav` and `battle-before.sav`: county 3 is unowned, realm 1's 178 men stand in it, `+0x198` = 178, `+0x19C` = 0 | `Units::recount_county_troops`, reproduced; `an_unallied_army_in_an_unowned_county_is_friendly`; `tests/differential` compares both fields. No switch. Issue #159. |
| **B339** | **A peasant mob that crosses a border is still fed by the county it left.** `PeasantMob_Tick` (`0x00465486`) calls `Army_RecountCountyTroops` when the mob's county byte differs from the tile's (`00460000.c:4132`), and only then `Unit_SetCounty` (`0x004ABD0F`), which writes the byte (`:4134`). The count sees the old county until something else recounts: an army crossing a border, a levy, the season. `Army_Tick` writes the byte first (`:4088`). With Army foraging on the food shows it; with it off, a player who asks an ally for help in the county the mob entered is refused, because it *"does not have an enemy in it"* (`00430000.c:3553`), unless other enemy troops stand there. | [V] on the code; [D] on calling it a mistake | `Kingdom::step_one`, reproduced; `a_mob_is_fed_by_the_county_it_left_until_the_next_recount`. **Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::MobCountsWhereItWas`. Issue #461. |
| **B341** | **Soldiers split off from a garrison are not counted at once.** `Army_RecountCountyTroops` (`0x004AD6C0`) leaves a garrison out, and `Army_Split` (`0x00437FD7`, `00430000.c:4461-4542`) never calls it, so the men who come out stand in the county uncounted until an army crosses a border, or a levy, a battle or the season counts again. With Army foraging on, the county's food and farm-work figures leave them out as long. | **[V]** on the code; **[D]** on calling it a mistake | `divide::split` behind `Quirk::SplitGarrisonIsNotCounted`: fixed unless the player keeps it (C444); fixed, the count runs at the split. `decisions.md` C355. |
| **B342** | **The wages are out of date after a split, or after a defence goes home.** `Army_Split` (`0x00437FD7`) never calls `Wages_ForRealm` (`0x004AD495`): the new army's page reads 0 and the old one keeps the wage it had. `Defence_Disband` (`0x004ABA5A`, `004a0000.c:4832-4850`) frees the unit with `Unit_Free` (`0x0046F0A9`), not `Army_Destroy` (`0x004AA039`), after `FUN_004AD426` (`0x004AD426`) has counted the wages with the defenders in the field (`:4813`): the total stays too high and the army's name stays taken. `Wages_PayAll` (`0x004ACBD4`) counts again before it pays, so what is paid is right. Issue #508. | **[V]** on the code; **[D]** on calling it a mistake | `divide::split` and `battle::disband_defence` behind `Quirk::WagesWaitToBeCounted`: fixed unless the player keeps it (C444); fixed, both count at once, and the army's name is released, as `Army_Destroy` does. `decisions.md` C355. |
| **B359** | **A skirmish abandoned with File > New Game scores 800 to 0 with nothing fought.** `FUN_00433DEB` (`0x00433DEB`) answers yes by calling `FUN_0042C64F` (`0x0042C64F`) with no `Battle_WriteBackCasualties` first, so every army still holds its full count: kills 0% each way, the local side's survivors 100%. With `g_battleWithdrawal` and `g_castleEntered` both 0 the local side takes `Pct(600,0) + Pct(300,100) + 500` and the other `Pct(600,0)`. That holds while the local army still has men; with none left the 500 goes to the other side. The player who walked away is the winner. | **[D]** — both bodies read in `00420000.c` and `00430000.c`; the original was not run through this case | `screens/ratings/score_part.rs::score` is that formula and `BattlefieldScreen::settle` skips `finish` when `abandoned`, so the sheet charges no losses. **Switchable**, fixed unless the player keeps it (C444). Presentation switch `leaving_a_skirmish_is_a_withdrawal`: the battle is a withdrawal (`Ending::Withdrew`), 0 to the player who left. Issue #266. |
| **B43** | **`Merchant_PickStartCounties` has a buggy dedup loop.** When it runs off the end of a row it switches to odd entries 3, 5, 7 …, **never trying entry 1**, gives up after five retries, and is unguarded against the value `0`. Two observable consequences: slot 15 *"Rorschach"* gives two merchants the **same** start county, and a zero start county `break`s `Merchant_SpawnAll` (`0x00427ED0`) instead of skipping it, leaving **12 non-empty routes across the 44 shipped maps that nothing ever walks** (slot 23 *"YinYang"* has six routes and two merchants). | [V] | reproduced by the route script; `formats/plane4.md` |
| **B44** | **An out-of-range move click does nothing at all.** `Map_HoverUnitTarget` (`0x004A8E0B`) re-runs the pathfind against the hovered tile and, when the budget is short, **zeroes every interaction target it had collected** — so the click is discarded instead of walking as far as it can. | [D] | `armies.md` §2.3; the campaign UI is not built yet, so this is traced, not reproduced |

## 2.5 The battle

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B45** | **A figure's times-hit counter is a `u8` and wraps.** | — | `l2-sim/src/unit.rs:83` — *"reproduced, not widened"* |
| **B345** | **A soldier taken from one duel to the next in quick succession can lose his defence.** `Melee_ResetRecovery` (`0x00494DF9`) adds his recovery interval to a signed byte (`+0x17B`) each time an enemy takes him on while he is not already in a duel. Past 127 it wraps below 0, and `Melee_Tick` (`0x00494908`, `00490000.c:1796`) then lands an ordinary blow on each of his ticks until it is above 0 again. A pikeman needs about five meetings with hardly a blow between. Issue #586. | **[V]** on the code; **[I]** that play reaches it | `step_recovery` in `l2-sim/src/melee.rs`: reproduced, not widened. `decisions.md` C380. |
| **B346** | **A dead enemy beside a soldier holds him, and hides the living ones.** `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959-2966`) takes the first enemy in facing order and never asks if he is dead, and `BattleMan_Step` (`0x0048F1DD`, `00480000.c:6473-6502`) asks it once. With a body first in that order, a soldier on the move stands there until the body is cleared, 80 ticks after the death, and does not start a fight with a living enemy further round. Issue #609. | **[V]** on the code; **[D]** on calling it a mistake | `held_by_body` in `l2-sim/src/runner/orders/movement.rs`: reproduced in every mode. `decisions.md` C405. |
| **B46** | **The formation offset ladder caps at five rows.** `Formation_OffsetX`/`OffsetY` are five-way ladders, so six rows or more behave as five — which changes the shape. | — | `formation.rs:88`, `:96` |
| **B47** | **The formation rectangle clamps its two axes differently.** `y` is pulled back by `bottom − 79` with `bottom = origin + depth`, not `origin + depth − 1`, one cell more generous than `x`. And the width collapses to 1 for a single-figure unit even at footprint 3, so a lone catapult forms up on one cell. | [V] against the disassembly | `formation.rs:132` |
| **B48** | **A battle that wipes both sides out on the same frame is won by B**, because the original tests A first. | — | `runner.rs:672` |
| **B49** | **The terrain variant LFSR is stepped once per cell whether or not the result is used**, which is what keeps the sequence aligned. | — | `terrain.rs:56` |
| **B50** | **Figures are drawn centred using the sprite width for both axes**, so a 48-pixel man sits eight pixels left of and sixteen above his cell's corner. | — | `l2-view/src/scene.rs:191` |
| **B100** | **Whether you can order an attack depends on a figure index left over from another sweep.** `Battle_UpdateHover` (`0x0047ED9B`) counts the local player's selected non-siege figures into `DAT_00565404`, which gates `g_battleHoverEnemy` and so gates the attack cursor and the attack order. Its loop tests `g_battleMen[local_8].owner` and `.selected` — and then `g_battleMen[**g_curBattleMan**].troopType`, a *different global*, for the third clause. `g_curBattleMan` is the shared sweep index 74 functions share and every one of them leaves it at `0x51`, one record past the end of the 80-record array. | **[V] at instruction level**: `a1 f8 e8 53 00` (`mov eax,[g_curBattleMan]`) where the two clauses either side use `mov eax,[ebp-4]`. **[I]** on the effect: `0x554480 + 81 × 0x1B0` is `0x562000`, past `.data`'s raw extent and so in zeroed BSS, where `troopType` reads 0 and the clause is true — so the count is probably right in play and the bug invisible. | **Not reproduced**, deliberately: `battlefield.rs`'s `update_hover` uses the loop variable, and says so. Reproducing an out-of-bounds read of a byte we do not model would be reproducing the *address*, not the behaviour. |
| **B102** | **A cell set alight while all hundred missile records are in flight burns for the rest of the battle.** `FUN_00485675` (`0x00485675`) — the routine that sets a pour's cross, a bridge, and every other surface-10 fire burning — calls `Missile_Spawn` and does not test the result. With no free slot it writes the fire's class, life and remembered surface into a hundred-and-first record past the array, and then writes surface 10 onto the cell regardless. Nothing counts that record down, so nothing ever writes the surface back, and a man standing there burns until he dies. Its sibling for a wood, `FUN_00485861`, tests the same call — `if (iVar1 != 0)` — and does nothing without a slot. `docs/battle.md` §17.1. | [V] — both bodies read; the difference is the one `if` | `l2-sim/src/fire.rs::ignite` reproduces the cell's writes and the fire that never goes out; the overrun into memory past the array is not reproduced. **Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::FireWithNoSlotNeverDies`. |
| **B267** | **An archer who has just died can be ordered to fire, and keeps shooting at half damage.** `Order_ShootAtUnit` (`0x0048C974`) picks a unit's men by `owner != 0` alone (`00480000.c:5137`), and a body keeps its `owner` for the 80 frames `BattleMan_StateDead` counts before freeing the slot. An AI missile order in that window writes state 17 over state 2: the body stops counting down, fires with `men` 0 and so at band 3, `missileDamage / 2` (`:2082`), and is a target to `Missile_FindTarget` (`state != 2`) until any hit sets state 2 again (`00490000.c:1443-1445`, outside the casualty threshold). | [D] — the one test read in each function; the effect in play is unobserved | `ai/world/methods/moves.rs::shoot_at_unit` behind `Quirk::DeadArcherKeepsShooting`. No player's order reaches it (#17): both callers, `UnitOrder_FieldMissile` and `UnitOrder_SiegeAttMissile`, run from `Battle_UpdateAllUnits` (`0x00489401`, `:3636`) for a unit without `humanControlled` alone, and a player's order goes through `Formation_NearestFreeFigure` (`0x00489A62`), which skips state 2 `[V]`; ours let a Modern player's unit do it, now not. So it stays the host's choice online; `runner::is_corpse`, `missile::apply_hit`. The risen body is not given its cell back |
| **B277** | **On Mop-Up a soldier stops after his first kill.** `BattleMan_StateMelee` (`0x004831D8`) sends the winner to chase (state 8) with `target` still the man he killed (`00480000.c:1388`). `BattleMan_StateChase` (`0x00483E55`) searches only when the target's `owner` is 0, which a corpse keeps for `BattleMan_StateDead`'s 80 frames, then sees state 2 and goes idle (`:1661–1669`). `BattleMan_StateIdle` (`0x004832EA`) is `Anim_Stand` and a missile shot, so only an enemy walking into him wakes him. The manual (p. 83) has Mop-Up attack the nearest enemy *"to end it quickly"*. Reported by lords2-hd (`MopUpFix`); issue #23. | [D]; [I] on calling it a bug, against the manual | `l2-sim/src/runner/orders/targeting.rs::retarget` behind `Quirk::MopUpSoldierStopsAfterKill`: fixed, a target in state 2 is re-chosen, so the soldier goes on to the nearest enemy |
| **B278** | **A unit on Mop-Up ignores every later order.** `Battle_ChargeAll` (`0x0047A76D`) sets `halted`. `BattleUnit_Order` (`0x00479E90`) only sets the unit's target; figures move through `BattleUnit_Reform`, which `BattleUnit_NeedsReform` (`0x00489654`) refuses while `halted` is set (`00480000.c:3682`). `halted` is cleared only by `UnitOrder_FieldFoot`/`FieldMelee` (`:4407`, `:4496`), which never run for a human unit. A box selection that is not exactly one whole unit escapes it: `BattleUnits_RegroupSelection` (`0x00478987`) allocates a fresh, zeroed unit. Reported by lords2-hd; issue #27. | [D] | `runner/movement/pathfinding.rs::order_with` and `runner/modern.rs::run_verb` behind `Quirk::MopUpIgnoresOrders`: fixed, any order from the player clears `halted` |
| **B295** | **An AI rally request outlives its battle.** `UnitOrder_FieldFoot` and `UnitOrder_FieldMelee` (`00480000.c:4400`, `:4489`) set `g_aiRallyRequest` (`0x0056D89C`) and `g_aiRallyX`/`Y` (`0x00522F70`/`74`); `Order_StepTowardRallyPoint` (`0x0048B7FC`, `:4678`) is the only clear. `Battle_Start` (`0x004778A0`) zeroes `g_aiCommitCounter` and `g_aiEngagementCount` but not these three, and the save table holds them (blocks 187–189). So a request no missile unit answered before the battle ended sends the next battle's first AI missile unit through `UnitOrder_FieldMissile`'s arm (`0x0048A9D2`, `:4313`) two cells toward the old battle's point, in single player too. Found by the LotR2 Fix in multiplayer, where each peer keeps its own copy: its author reports a battle desynced within 54 s of setting them on one peer, and clears them in `Battle_Start`. Issue #32. | [D] on the writers and the missing clear; [I] on the effect in play, unobserved; the desync is the LotR2 Fix author's report | `l2-game/src/engagement/fight/fight_session.rs` behind `Quirk::AiRallyOutlivesBattle`: `Campaign::ai_rally` (save version 40) carries the three values from `conclude_fight` into the next `begin_fight_in`. Fixed unless the player keeps it (C444); **always fixed in a network game** (`Quirk::fixed_online`), and the fixed battle starts with none, as `Ai::new_for_battle` does |
| **B324** | **A bow is drawn facing one way and its arrow flies another.** `BattleMan_FireMissile` (`0x00483337`, `00480000.c:1467-1470`) and `BattleMan_StateCloseToAttack` (`:2043-2047`) turn the man by `Dir_FromDeltaOctant` (`0x0046F525`, `00460000.c:9223`), an axis only when `|major| >= 3|minor|`; `Missile_Spawn` (`0x0046E767`, `:8682`) takes the arrow's direction from `Dir_FromDelta` and `Missile_SetupLine` (`00490000.c:1538-1563`) snaps it to an axis when `2|minor| < |major|`. A target with `|major|/|minor|` between 2 and 3 (five across, two along) shows a bow drawn on the diagonal and an arrow flying along the line; a target that moves in the 11 ticks between picking it and loosing can change the man's octant too. Issue #60. | [D] the two rules and where each is written. [I] that it shows in play; not yet seen in the original (`oracle-requests.md`). | `l2-view` `scene/render.rs::arrow_facing` behind `Quirks::bow_faces_its_arrow`: fixed, a shooting man is drawn by the arrow's rule. Presentation only. Fixed unless the player keeps it (C444). Where we turned no man at all (he drew the facing of his last step) that was ours and is fixed outright: `reload_tick` and `close_to_attack_tick` write `facing` where the original writes `dirc` |
| **B322** | **A selection box dragged out over the side panel, with the view at the field's east end, picks men from the next row down.** `BattleMen_SelectInBox` (`0x00479B58`, `00470000.c:4169-4215`) walks `(y * 0x50 + x) * 8`, adding a stride at each row's end, so column 80 to 84 is column 0 to 4 of the row below. `FUN_004BC346` bounds the far column only by the view, so the camera at its east limit, column 65 (`FUN_0047ED34`), and a box over the panel reach column 84. Issue #92. | **[V]** the walk's arithmetic, read off the decompilation. **[I]** that the bytes past the last row read as empty (`g_battlefield` ends at `0x005508E0`, zeroed data) and that it shows in play: not yet run in the original (`oracle-requests.md` §18). | `select_box` in `l2-sim/src/runner/movement/pathfinding.rs` reproduces it; `Quirk::BoxWrapsPastLastColumn` fixed clamps the far column to 79. **[D]** Only Classic controls wrap: Modern's box tests each man's own cell. **[D]** Zoomed out the box reaches up to ten wrapped cells, not five. Fixed unless the player keeps it (C444). |

### B76 — Leaving a battle early throws the battle away, and only in single player

**What the original does.** Retreat (`0x0043BA29`) and Autocalc (`0x0043BD67`) both open a
confirm box, and every *yes* reaches `FUN_0043BE65` — 129 bytes that are
`Battle_AutoResolve()` and the return to the campaign, with **no call to
`Battle_WriteBackCasualties`**. `Battle_AutoResolve` reads the *campaign* records at
`+0x16C`, which nothing has written since `Battle_Start`, so the strength ladder is applied
to the two armies **as they marched onto the field**. Every man killed in the battle so far
is unkilled.

Except on one of the two paths, in one configuration. `FUN_0043BDCD`, the Autocalc confirm's
own callback, splits on `g_multiplayer`:

```c
if (g_confirmAnswer == 1) {
    if (g_multiplayer == 0) { FUN_0043be65(); }               /* discard        */
    else { Battle_WriteBackCasualties(); ... Net_SendCommand(0x33,0); ... }
}
```

**Why it is a bug.** The same button means two different things depending on whether anybody
else is playing: in a network game the casualties are kept, in a single-player game they are
thrown away. Whichever half was intended, both cannot be. The Retreat confirms
(`FUN_0043BAF9`, `FUN_0043BB68`) have no such arm at all — they reach
`FUN_0043BBD7` → `FUN_0043BE65` in both modes — so a *retreat* discards even in
multiplayer, which makes the asymmetry autocalc-only and harder to read as design.

**Evidence.** **[V]** — the four functions read end to end, and
`Battle_WriteBackCasualties` has exactly five call sites in the whole binary: this one, two
in `Battle_CheckOutcome`'s post-banner arm, two in `FUN_004782C5`'s, and nothing else.
**[I]** on calling it a mistake, not a network-protocol requirement.

Because `Battle_AutoResolve`'s first statement clears `g_battleWithdrawal`, pressing Retreat does not perform a retreat.
`Battle_AutoResolve`'s **first statement clears `g_battleWithdrawal`**, pressing *Retreat*
does not perform a retreat: it auto-resolves, and a player who loses the ladder has his army
**destroyed**, not withdrawn with half its men (`armies.md` §7.4a). The withdrawal
rules are reachable only from `UnitOrder_SiegeAttKnight`.

**Switchable**, the Autocalc half, fixed unless the player keeps it (C445). Behavioural switch
`Quirk::AutocalcRevivesTheDead`: `BattleOrder::run` (`command/battle.rs`) writes the casualties back before
`l2_game::turn::finish_battle` runs the sum, as the original does in a network game (C417). With this and B381 both kept,
a single-player Autocalc drops the battle. This switch leaves Retreat alone; B381's does not. `armies.md` §7.1.

### B381 — Autocalc, Retreat and Surrender in a battle ignore the battle

**What the original does.** All three confirms (`FUN_0043BDCD`, `FUN_0043BB68`, `FUN_0043BAF9`) end in `Battle_GiveUp` (`0x0043BE65`),
which settles by `Battle_AutoResolve` (`0x004AAD07`): each side's men by troop weight, and for a garrison 160 to 400 per
cent by castle level. Nothing it reads says where anybody stands, which walls are down or whether the besiegers are
inside. Its first statement clears `g_battleWithdrawal` (`0x0056D5C8`), so neither Retreat nor Surrender is one. **[V]**

**Why it is a bug.** A garrison being cut down in its own yard is still multiplied by its walls. Over 117 measured sieges with
the player's garrison down to half its men, the sum saved the castle in 48; fought on, in none. So Surrender can save the castle it
gives up, and Retreat can destroy the army that was leaving. The manual (p. 82) has a retreating army lose men and escape, and the
v1.03 Readme eliminates one with under 50 left; `Battle_ReturnToCampaign` (`0x004AB383`) holds that rule, which the button never reaches. **[I]** on
calling it a mistake: the sum is the one used before a battle, where it is right.

**Switchable**, a rule change: off in Classic, on in Enhanced, always fixed in a network game (C445, C453). Behavioural switch
`Quirk::GivingUpIgnoresTheBattle`. Autocalc: once the opening pause has ended, `engagement::fight_out` fights the battle to its end
from where it stands; not in a skirmish. Retreat and Surrender: `LiveBattle::give_up` hands the other side the win; a retreating army is halved
by `withdraw_casualties`, and a garrison is lost with its castle. **[D]** ours.

## 2.6 Victory, defeat and the score

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B51** | **A game with nobody in play is won by the array slot.** Leader and trailer are both 0, `0 == 0` passes, and the original crowns `g_realms[0]`. | — | `victory.rs:38`, test at `:614` |
| **B52** | **The human can win a game in which the human is dead.** When the last realm standing is an AI, the first call sends group 195 and sets the one-shot guard `+0xED`; the *next* call takes the other branch and sends the human group 225 *"Victory!"*. | — | `victory.rs:41`, test at `:604` — *"Reproduced deliberately."* |
| **B53** | **Dying at the same moment as the last opponent is scored a win**, because the opponents test is checked before the is-it-me test. | — | `victory.rs:670` — *"Strange, and reproduced."* |
| **B54** | **`County_ChangeOwner` cannot eliminate anybody.** `Realm_RecountStrength` runs one statement *before* `g_counties[c].owner = newOwner`, so the county being lost is still counted and a realm losing its last county survives until its own step 0. | — | `victory.rs:199`; reproduced by our caller doing the same in the same order |
| **B55** | **The realm message variant goes negative for a human.** `lord * 4 + rot − 4` with lord byte 0. | — | `realm.rs:365`, reproduced with a wrapping subtraction *"so the shape of the expression stays visible"* |
| **B302** | **Taking the last county is told with an ordinary capture letter.** `County_ChangeOwner` (`0x004A72FE`) tests `countyCount == g_countyCount - 1` (`dec eax; cmp ecx,eax; jne` at `0x004A73EF`) for group 123 and has no test for `g_countyCount` itself, so the final capture falls to the share ladder, which reads the share without the county just taken (B293). On four counties that is 75 (on five, 80) and group 122, *"…brings the whole country within your grasp"* (`cmp ecx,0x50; jg` at `0x004A763E`); on six and more it is 125. Group 124, *"Congratulations, Sire! Your final victory…"*, sits between 123 and 125 and no call site passes it. The rival's 194 and the 225 it raises follow at his step 0 (B54), or at once when the capture was a battle that killed his last army. [V] on the code; [I] that 124 was meant for this capture. | issue #189 | `arrival.rs` `capture_record`; `tests/arrival` `taking_the_last_county_of_four_…`. **Switchable**, fixed unless the player keeps it (C444). Presentation switch `final_county_has_its_letter`. |
| **B347** | **A realm of three or more healthy counties is scored as if it were sick.** `Realm_UpdateTotals` (`0x0049D1E0`) sums the counties' health meters in realm `+0x58` itself, which is one byte (`mov cl` at `0x0049D30E` and `0x0049D332`), and divides after. Four counties at 90 make 360, kept as 104, so the mean is 26. The score counts it twice over, so the realm loses 128 points against its true mean. | [V] on the code; [D] on calling it a mistake | `ai::update_realm_totals`, reproduced; `a_realms_mean_health_is_summed_in_one_byte`. **Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::RealmHealthOverflows`. |
| **D1 →** | The score's gold bracket pays 50 flat, not 50/100/200. That is **dead code**, not a behavioural bug, and it is §5's D1 — the shipped *behaviour* is what we reproduce, and it is the one entry already switchable by data (§6.1). | [V] from the bytes | `tables.rs:1315` |

## 2.6a Starting and reloading a game

### B55a — Two of the game's own options do not survive a save, and one of them still matters

**[V] on the block table, [D] on calling it a mistake.**

`Save_Write` walks a table of `{address, length}` records at `0x004DE960`; a global not in it
is not in the file. Seven four-byte entries fall in the option block `0x0053F2xx`:
`g_optDifficulty`, `g_campaignMap`, `g_optAdvancedFarming`, `g_optArmiesEat`,
`g_optExploration`, `g_aiLordCount` and `g_optTimeLimit`. **`g_optFightHumansOnly`
(`0x0053F284`) is not one of them**, and neither are the twelve custom-game selections at
`0x0053F288` or the five committed starting-condition globals.

Most of that is harmless: the starting gold, castle, armoury, garrison and county status are
spent once while the world is built and are never read again, so there is nothing to
remember. **`g_optFightHumansOnly` is different** — it is read on every battle for the rest of
when it is 0 and the local player is not a participant, the fight is auto-resolved.
auto-resolved instead of prompting), and it is a setting the person deliberately chose. Load a
saved game in a fresh session and the flag is whatever `Setup_DefaultOptions` last wrote,
which in a single-player game is *all* — so a game explicitly started on *humans only* comes
back fighting every AI-versus-AI battle by hand.

`g_optTimeLimit` being saved while the drop-down that set it is not is the same asymmetry
landing the right way round: the committed *value* is stored, the *index* is not, which is all
that is needed.

**How it was found**, and this is the useful half: `l2-formats` had a comment saying the
option was *not exposed*, and adding `0x0053F284` to its list of globals turned the
battle fixtures red with `NotSaved { va: 5501572 }` on the first run. The save reader refuses
an address in no block instead of returning a plausible number from the wrong offset, which
is `save.rs`'s design doing exactly its job. `docs/decisions.md` C44.

**What we do.** `l2-scenario` takes `FIGHT_HUMANS_ONLY_DEFAULT` on import and says at the
field that the file does not answer the question — the honest reproduction, since the original
cannot answer it either. `l2_kingdom::save` (**our** format, version 12) stores it, along with
`exploration` and `time_limit`, so a game saved by this engine does not lose them. That is a
divergence and a deliberate one: it is our save format, and D11 already separates the two.

### B108 — After a load, nothing but the player's own orders can find a path until the season ends

**[D] on the reading, [D] on calling it a mistake.**

`g_moveCost` (`0x004F4080`), the 64×64 cost map every `Move_FloodFill` reads, is in no
`Save_Write` block, and `Save_Read` (`0x004ADFE6`) does not rebuild it. Its one writer,
`Move_BuildCostMap` (`0x0046FF43`), has four callers: `Game_NewGame`, `Turn_Tick` phase 7,
`Unit_OrderMove` and `Map_BeginMoveSelection`. A load
therefore keeps whatever the process last built: the previous game's map, stale against the
loaded terrain, roads and castles. Only the first game loaded in a process sees it `.bss`
zero, every cell impassable, so that `Move_ExtractPath` returns a zero-length path and
`Ai_AdvanceArmies` (`0x004A5667`), `PeasantMob_AdvanceAll`, `Merchant_AdvanceAll`,
`Transport_RetargetAll`, `Army_Split` and `FUN_00467196` (the stacked unit's step aside) order
nothing until phase 7 rebuilds it. The player opening a move order rebuilds it for everyone.

**What it looks like** `[I]`. End the first turn after launching and loading: each merchant steps one tile north-west or not at
all, computer armies stay put, and the turn is over at once with hardly a sound.

**What we do.** `Quirk::LoadKeepsLastMoveCosts`: fixed for everyone unless the player keeps it (`decisions.md` C427, C444). Fixed, a load builds
the map from the loaded world, by the player's own setting and not the save's. Reproduced, `Campaign::move_cost` is not saved or hashed; the load screen
moves the running game's map into the loaded one, so a first load in a process sees zeros and a
later one the last game's map. The world behind the title page, `scenario::title_world`, starts with it zeroed (#392).
It is rebuilt only where the original rebuilds it, including `Map_BeginMoveSelection`. **Determinism** (docs/netcode.md D-11): no peer reads a
carried map. A new network game rebuilds it as `Game_NewGame` does; a resumed one loads the host's save on
every peer and rebuilds it there (`net::resume::build`, C263); a resync or a rejoin takes the host's own map
(`net::resync::adopt`, C256). The save box's Load is refused in a network game (C245).
A save made before #392's fix, or a load over another game's map (above), can hold armies standing in the sea;
a load sets each on a free land tile with its order cleared (`Kingdom::land_stranded_armies`, [D] #423). No `Quirk` for that repair:
the state leaves the lord unbeatable and nothing in the game can undo it. With the bug kept, a second load in one run can still strand new
ones on its first turn, until the map is rebuilt as above. Mobs and transports are not repaired.

### B66 — `Options_SetDefaults` defaults one sound flag twice and, apparently, another not at all

**[V]** on the duplicate; **[I]**, and no more than that, on what was meant.

`Options_SetDefaults` (`0x004AE310`) stores 1 into `g_optSpeech` (`0x0053F20C`) **twice**, at
`0x004AE369` and again at `0x004AE389`, with `g_optMusic` and `g_optSoundEffects` between them:

```text
004ae369  MOV dword ptr [0x0053f20c],0x1     ; g_optSpeech
004ae373  MOV dword ptr [0x0053f218],0x1     ; g_optMusic
004ae37d  MOV dword ptr [0x0053f214],0x1     ; g_optSoundEffects
004ae387  MOV dword ptr [0x0053f20c],0x1     ; g_optSpeech AGAIN
```

Read out of the instruction bytes and confirmed independently by a 32-bit scan of the image
for absolute references: `0x0053F20C` has exactly two inside this function and no others.

**Why it is a bug.** Four consecutive stores where one target is repeated is what a
copy-and-paste with a missed edit looks like. It is **completely harmless as shipped** —
storing the same constant twice is storing it once — so it changes no behaviour and there is
nothing to switch.

**What it does not establish.** `g_options+0x30` (`0x0053F210`) sits in the sound block, is
defaulted to 1, and is read by nothing; it is the obvious candidate for the store that lost
its target. **That is a guess and it stays one.** `CLAUDE.md` rule 4 is why this paragraph
The shape is suggestive and no second source has been found.

**Reproduced?** There is nothing to reproduce. `l2_game::game::Prefs::default()` sets the
three sound flags once each, and the note lives on `Prefs::speech` so that whoever writes a
preferences file meets the fact, not the assumption.

## 2.7 Multiplayer — catalogue only

### B56 — The shipped build silences one of its own eight checksum blocks

**What the original does.** `Sync_BuildDigest` (`0x00440231`) fills a ten-byte digest per
player: byte 1 counties, 2 realms, 3 units in the campaign phase; 5 battle men, 6 missiles, 7
battle units in battle. Its **last statement before totalling** is

```c
(&g_syncDigest)[g_localPlayer * 10 + 7] = 1;
```

which overwrites the battle-unit block's sum with the constant 1, unconditionally, after
computing it.

**Why it is a bug.** Byte 7 is then identical on every peer, so `Sync_BlockAgrees(7)` always
agrees, and the constant contributes the same 1 to byte 0's total. **Divergence in the battle
units is invisible to the shipped desync detector.** `L2.eng` group 14 names the block
*"AI GROUP"*, so it was meant to be checked. A debugging line left in is the obvious story;
that is **[I]**, and the write itself is **[V]**.

**Evidence.** **[V]** — read out of the decompiled function, whose six `(size, skip)`
descriptors match `g_syncBlocks` (`0x004D5B10`) byte for byte. `netcode.md`, `symbols.md`
(`0x00440231`).

**Reproduced?** **No, and not yet applicable.** Multiplayer replication is paused and
`l2-net`'s checksum is our own (`Canonical`), not a port of this one. **Catalogue-only** — it
It is here so whoever builds the replication layer decides deliberately.
inheriting a blind spot. Our answer should almost certainly be *don't*: §6.4.

### B296 — A network End Turn tests an uninitialised local

**What the original does.** `NetAct_EndTurn` (`0x004479E9`) is the deferred action that runs
when a realm's End Turn falls due. Its frame has one local, `[ebp-4]`, and it compares that
local with `g_localPlayer` before it writes it:

```
0x00447A0D  39 45 fc        cmp  [ebp-4], eax        ; eax = g_localPlayer
            0f 85 0a 00 00 00  jne  skip
            c7 05 3c 40 55 00 02 00 00 00  mov [0x0055403C], 2
            a1 e8 58 51 00  mov  eax, [0x005158E8]   ; the realm, from the journal record
            89 45 fc        mov  [ebp-4], eax        ; the only write
```

So whether `DAT_0055403C` becomes 2 depends on what `NetJournal_RunDue`'s stack left in that
slot. `Turn_End` (`0x0043AC23`) sets it to 1, and to 2 at once only in single player, and
the phase-4 arm of `Turn_Tick` restarts the turn timer only when it is above 1
(`crates/l2-game/src/turn_clock/mod.rs`). The intended test is almost certainly
`DAT_005158E8 == g_localPlayer`.

**Evidence.** **[V]** on the order: the instruction bytes read from the GOG `Lords2.exe`
(SHA-256 `6fec043e…`) and `00440000.c:5423-5435` agree. **[I]** on the intent. Matthew
Wolfe's LotR2 Fix multiplayer source found it independently: his code cave changed what the
slot held, `DAT_0055403C` never reached 2, and the map stayed locked from turn 2 on, so he
patched the compare to read `0x005158E8`. In the stock game the effect depends on the stack
and is unobserved.

**Reproduced?** **No.** Our turn clock has no network arm (`turn_clock/mod.rs`) and our End
Turn is a lockstep command with its own seat; there is no stack to read. Catalogue only.

### B297 — A network game's last realm standing is not crowned when its last opponent goes remotely

**What the original does.** `Score_RankRealms` (`0x0049AA0E`) is the only writer of
`g_opponentsRemaining`. `Msg_DrawWindow`'s category-`0x0E` arm turns an elimination letter
into the victory, `Msg_Enqueue(0, g_localPlayer, 0xE1, …)`, only when that count is 0
(`00470000.c:1998`, `:2033`); with the count above 0 and a foreign sender it does nothing.
Three paths remove a remote realm and none of them calls `Score_RankRealms`:

* `NetCmd_Read_24` (`0x00443587`), command `0x24`, *"my realm is eliminated"*, sets the
  realm's `strength` to 0 and its `+0x26` flag the moment the packet arrives. It has no
  direct caller; `g_netCmdHandlers` entry `0x24` (`0x004D5A10`) holds it.
* `Realm_Eliminate` (`0x0049CF20`) called from `Net_OnSessionEvent` at `0x0043E726`
  (a player left).
* `Realm_Eliminate` called from `Mp_DropDepartedPlayers` at `0x0049B331`.

`Realm_Eliminate` posts group 224 from the departed realm, or 258, and returns. On the
survivor the count still holds the departed realm, so the letter ends nothing.
`Realm_RecountStrength` (`0x0049B42B`) does call `Score_RankRealms`, but its body is guarded
on `strength != 0`, so once command `0x24` has zeroed the strength the survivor's own
recount of that realm is skipped. The third `Realm_Eliminate` caller, `FUN_0049CEBE`, calls
`Score_RankRealms` itself after its loop.

**Evidence.** **[V]** on the call graph: the three bodies read, the two `call 0x0049CF20` and the table entry read as bytes from the exe, and `Score_RankRealms`'s nine
callers listed by `dossier.js` do not include them. **[D]** on the letter arm. **[I]** on
how long the survivor waits: `Turn_Tick`'s phase 7 calls `Score_RankRealms`, which crowns
a sole survivor with group 225 itself, so the victory should come at the next season's end
if the game reaches it. Matthew Wolfe's LotR2 Fix reports no victory screen and wraps all
three paths to call `Score_RankRealms` after them; which of the two a stock game shows is
for `docs/oracle-requests.md`.

**Reproduced?** **No, and no equivalent gap.** We send no strength packet: every seat runs
`recount_realm` (`crates/l2-game/src/game/game_methods/game_methods/game_methods.rs`) for
each realm on the same tick as the other seats, from `turn::ai_part::step_zero` and after a battle, and it
always ends in `rank_realms`. A seat that leaves is handed to the computer (C260,
`command::turn::ToComputer`), not eliminated, so its realm still has to be beaten.

## 2.8 Sieges

B57–B61 arrived with the siege branch. Every one is reproduced.

| | the original's bug | evidence | our code |
|---|---|---|---|
| **B57** | **The siege engine order is cumulative where it reads as alternative.** `Siege_Prepare` writes the tower count **before** the personality tests, and only the `== 8` arm overwrites it — so the Countess builds 3 catapults *and* 2 towers, 600 + 400 = **1,000** man-seasons, not 600. Whether the `default:` arm was meant to be exclusive is unjudged; the arithmetic is not. | [V] | `l2-kingdom/src/siege.rs:289` |
| **B58** | **`Siege_ValidateLink` increments `g_siegeCount` for the link it has just broken.** The increment is unconditional, so the count means *"armies that were besieging when the phase began"*, not *"armies besieging now"*. Harmless in the original, whose one consumer only asks whether it is above 1. | — | `siege.rs:556` — *"Reproduced"* |
| **B59** | **The engines that go into an assault are what was *ordered*, not what was finished.** The original copies each engine record's `ordered` field with no reference to the build percentages, and gets away with it only because the phase tick reaches the assault when `siegeSeasonsLeft` is zero. That byte (`+0x19C`) wraps (`0x004A80DB`, `0x004A8507`): exactly 256 seasons of work, such as 1,024 for 4 men, read as 0 and the assault begins with every engine; 300 read as 44. A caller that assaults early gets engines it has not paid for — and so does the original. | — | `siege.rs:731` — *"Reproduced as written"*; the wrap, C393 |
| **B60** | **`Army_BeginSiege`'s guard does not check whose garrison it is.** Besieging your own castle is refused only by the map's hover test never offering the order, not by the function. | — | `siege.rs:212` — *"Reproduced as the original has it"* |
| **B61** | **A besieger starved to nothing reports stale readiness.** The whole body of the build-time recompute is inside `if (menTotal > 0)`, so an army with no men leaves `siegeSeasonsLeft` at whatever it held. | — | `siege.rs:361` |
| **B276** | **An army arriving at its own besieged castle joins the garrison.** Readme.txt *Besieged Castles*: no army may enter the castle or strengthen the garrison until the siege is lifted. Only the order checks it: `MoveOrder_ConfirmGarrison` (`0x004A9372`) refuses on `besiegedBy` (unit `+0x19A`) with `L2.eng` 289. The arrival, `Unit_ReachCastleBuilding` (`0x004686A0`) → `Army_Garrison` (`0x004A78EA`) → `Army_GarrisonApply` (`0x004A79A3`), tests only room (`004a0000.c:3191`). So AI reinforcements (`FUN_0049F12F`, `Ai_MissionJoinGarrison` `0x004A6270`), and a human army ordered there before the siege began, merge into it. Reported by lords2-hd (`SiegeGarrisonFix`); issue #24. | [D] on the code; [I] that an army can reach the castle tile during a siege, not traced | `conquest/castle.rs::reach_castle_building` behind `Quirk::BesiegedCastleTakesArmies`: fixed, the arrival is turned away as a full castle turns it (`station::turn_away`: stops, seeks an enemy, no letter). The host's choice online; a finished castle's free archers are not stopped |
| **B325** | **A sortie the season's end hands up is never asked, and a reported one loses its scroll.** `County_MakeIndependent` (`0x004AC3C6`) marches a besieged garrison out through `FUN_00437535`, whose tail `Battle_BeginFromCampaign` (`0x004A7158`) sets `g_screenId = 0x12` (`004a0000.c:2996`) inside `Turn_Tick` phase 7. The same call starts the season fade: `FUN_004B0CB4` sets `g_screenId = 0x23` (`004b0000.c:418`) and the fade ends on `DAT_004E65C8` (`:526`). Only three places write `0x12` and nothing raises it again, so a prompted sortie of the season pass is dropped and the garrison stands beside its besieger. A silent one is fought; a reported one (`Battle_ChooseSettlement` `0x004A6A30` autocalculates it when "Fight humans only?" shows Yes) is fought and its scroll lost (the fade overwrites screen `0x13` as well) **[V]**. Sorties of phases 4 and 5 have no fade and do ask. Issue #41. | **[V]** the writers of `0x12` and the fade, read off the decompilation. **[I]** the effect in play: the original has not been watched on this path. | `seasonal_sorties` in `turn/engine/tick.rs`: fixed unless the player keeps it (C444); `Quirk::SeasonSortieIsNeverAsked` fixed asks each such battle, one after another, and shows the reported scroll (`TurnProgress::sorties`). The host's choice online. **[D]** The dropped prompt also skips what `Battle_BeginFromCampaign` does before the fade (the battle sound, `Army_ClearBattleSlots`): not reproduced. **[D]** The queue is ours: the original's later sortie overwrites `g_battleArmyA/B` and `g_battleCounty` (`004a0000.c:2970-2976`). |
| **B326** | **A man's hit on a broken gate adds 4 to both siege scores again, every time.** `BattleMan_StateAttackWall` (`0x00483A88`) puts the +4 to `g_siegeBreachScore` and `g_siegeApproachScore` inside the `20000 < g_wallHitsGate` test and outside the already-breached guard, so every man's hit after the gate has broken adds it, even from a man standing on the rampart. `BattleMan_StateRamGate` (`0x00484A0C`) guards it, so a ram adds it once. The siege AI reads both scores, so a crowd at an open gate pushes them past the breach's own 4. | [V] — `00480000.c:1570-1576` against `:1929-1933` | `siege::wall_score` — reproduced; the repeated add is the `!is_ram` arm |
| **B340** | **Soldiers cannot attack a siege engine by walking at it.** `FUN_0049207E` (`0x0049207E`) writes `0x80` on the engine's 3 × 3 and `Cell_TryEnter` (`0x00490A44`, `00490000.c:286`) refuses such a cell to every man, so no man walks up to a ram, siege tower or catapult. `Melee_AdjacentEnemyDir` (`0x004972F9`) counts engines as enemies and `Melee_Tick` (`0x00494908`, `00490000.c:1801`) takes one of its men for every 100 hits: the fight is written and almost never reached. An engine whose attacker is gone would then be aimed at the nearest enemy (`BattleMan_StateChase` `0x00483E55`, `00480000.c:1658-1673`). Issue #531. | **[V]** the marks, the refusal, the scan and the re-aim. **[I]** the effect in play, and calling it a bug: the original has not been watched. | `no_entry_for`, `may_reach_engine` in `l2-sim/src/runner/movement/movement.rs` behind `Quirk::EnginesCannotBeReached`: fixed unless the player keeps it (C444); fixed, a man sent at a live enemy engine is routed up to it and fights it, and an engine whose attacker is gone keeps its destination. `decisions.md` C354. |
| **B358** | **A siege engine left standing still blocks its cells at the next assault.** `Castle_SaveRuins` (`0x004AE968`) keeps the whole flags byte of every cell, and an engine marks the nine cells it stands on `0x80` (`FUN_0049207E`). `Castle_LoadRuins` (`0x004AEA70`) puts the marks back with no engine there, and only an engine leaving a cell clears one, so no man enters those cells (`Cell_TryEnter`, `0x00490A44`). | **[V]** from the decompiles, not watched | **Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::EngineMarksOutliveTheSiege`, `l2_sim::siege::without_engine_marks`. Test `an_engine_left_standing_leaves_its_marks`. Filed as N515 until C444; C361. |

## 2.9 Sound

### B62 — A won battle has no fanfare; `Ff_win.wav` ships and is never played

**What the original does.** `Battle_ReturnToCampaign` (`0x004AB383`) plays a fanfare at two
sites, one per branch. Both name **`ff_lose.wav`**, from two separate string literals at
`0x004DE8F8` and `0x004DE904`:

```c
if (g_battleLoser == g_battleArmyA) {
  if (g_units[g_battleArmyB].owner == g_localPlayer) Sound_PlayFile("ff_lose.wav", 0, 0);
} else if (g_battleLoser == g_battleArmyB) {
  if (g_units[g_battleArmyA].owner == g_localPlayer) Sound_PlayFile("ff_lose.wav", 0, 0);
}
```

`g_battleLoser` holds the **winner** (`docs/symbols.md`, four sites; the first branch hands
the county to A's owner and destroys B). So each arm plays to the **losing** army's owner:
the defeat fanfare sounds when the local player loses, field or siege, and a win is silent.
**[V]** on the decompilation, and on the original's trace of `field-battle-manual`:
`bat_los1.smk`, then `ff_lose.wav` from `0x004AB80D`.

**Why it is a bug.** `Ff_win.wav` **ships**, 8-bit 11 kHz like every other effect, and
`Lords2.exe` does not contain its name anywhere: a byte scan for each of the install's 771
`.wav` filenames finds 753, and `Ff_win.wav` is one of the 18 missing
(`l2-game/tests/audio_install.rs::the_shipped_sounds_the_executable_never_names_are_the_eighteen_we_wrote_down`).
**[I]** that a victory fanfare was meant and never wired.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `won_battle_has_its_fanfare`: `audio::after_battle` plays `Ff_win.wav` to the winner's owner. Kept, it plays `ff_lose.wav` to the loser's owner only. An
earlier reading took `g_battleLoser` at its name and played it on a win instead: our
`field-battle-manual` trace showed `bat_win1.smk`, then `ff_lose.wav`.

### B293 — Taking a county moves the campaign music one county late

`County_ChangeOwner` (`0x004A72FE`) calls `Realm_UpdateTotals(newOwner)` (`004a0000.c:3039`)
before it writes the owner, bumps `+0x29` by hand and leaves `+0x60` alone; its
`Music_StartCampaign` (`:3045`) then reads the share **without** the county just taken. The
county that crosses 8/15/29/43 % does not change the bed. The next recount fixes `+0x60`, and the
next of `Music_StartCampaign`'s eight callers plays it — a castle order's film is the one a
player hears (issue #57). The capture letter's share rungs (`0x77`–`0x7D`) read the same stale
value. [V] on the code; [I] that the order is a slip.

Reproduced: `conquest::change_owner` runs the recount first, `audio::Audio::follow` re-picks
only on a caller. Presentation switch `l2_game::game::Quirks::music_hears_new_county`: fixed,
the music reads the share with the new county; the stored `+0x60` the AI and the letter read
is unchanged.

### B298 — A unit on the campaign map is drawn over every herd and flag, even one in front of it

`Map_DrawFrame` (`0x004050F6`) makes three whole-view passes (`00400000.c:2829-2831`):
`Map_RenderIso` for the terrain; `FUN_00405602`, which for each tile calls `Sprite_TopIt`
(`0x004071A0`) and then `Map_DrawPathMarker`; and `FUN_00405487` for `Map_DrawArmies`
(`0x00408438`). `Sprite_TopIt` draws the town banner, the mercenary marker, the damage
animation, the pasture herd, the besieger's mark and the garrison banner, so every one of them is
drawn before every army, mob, merchant and transport. A merchant one row behind a pasture stands
on its cows, and one behind a castle covers the garrison's flag. Reported by the maintainer;
issue #156. [D] on the code; not watched in the original.

Reproduced: ours draws each overlay kind over the whole view, then the path balls, then
`draw_units`. Presentation switch `l2_game::game::Quirks::units_in_depth_order`: fixed, the
overlays, the path balls and the units are drawn in one pass, tile by tile in
`FUN_00405602`'s lattice order (`screens::map::row_order`): a tile's overlay, then its ball, then
its units. A unit part-way across a step sorts with the tile its feet are on: the one it left for
the first half, the new one after it. The terrain pass, buildings and trees included, stays under
every unit, as in the original.

### B299 — A lord's last words, and the narrator's on a capture, are cut off by the next message

With Animations on, `Msg_DrawWindow` (`0x0047309E`) draws a capture (category `0x0D`) or a
lord's fall (`0x0E`) as a window with a film in it: it calls `Msg_Dismiss`, `Smk_Play`, then
`Msg_PlayVoice(DAT_004F0374, DAT_004F0354)` (`00470000.c:1930-1942`, `:2011-2028`), so the clip
starts with the film and nothing ties their lengths. `FUN_00475B41` picks the film by the game's
age, and in the first six years a lord's film is the shortest of the five films; some of a lord's four takes
of group 194 outlast it, as do some of the capture lines over the shortest capture film
(`tests/movies/speech_wait.rs` measures the film and the clip from the install). `SmackWait` is
`timeGetTime`, so Game Speed is not in it.

**The film's end does not stop the clip.** `Smk_PlayLoop` (`0x0042DBC7`) calls `Smk_OnFinished`
(`0x0042E060`) on the last frame and the window goes; `Smk_OnFinished` does not call
`Sound_StopOneShot` (`0x00427D19`), so the line carries on over the map. While the film is up
`g_screenId` is `0x22`, where `Msg_Pump` (`0x00472E46`) pulls nothing. With no message queued
the line plays to its end.

**The next message stops it**, three ways:

* its own line: `Msg_PlayVoice` (`0x004B35C1`) calls `Sound_StopOneShot` before each clip it plays;
* its window closing: `Msg_Dismiss` (`0x00476768`) calls `Sound_StopOneShot` unless the message
  closed is group 194 (`0xC2`);
* its own film: a category `0x0D` or `0x0E` message with `g_messageTimer` over `0x7C6` calls
  `Msg_Dismiss` on its first draw, so the earlier line stops on that frame.

The last opponent's fall always meets the third way. `Msg_DrawWindow` queues group 225, *Victory!*
(`Msg_Enqueue(0, g_localPlayer, 0xE1, 0, 0x0E, …)`, `00470000.c:2009`), before it starts the
lord's film; `Msg_Pump` pulls it on the frame after the film ends and its `Msg_Dismiss` cuts the
lord off. Reported by the maintainer; issues #224 and #299. [V] on the code; not watched in the
original.

Reproduced: `screens::movie::MovieScreen` ends on the last frame and leaves the clip playing.
Presentation switch `l2_game::game::Quirks::film_waits_for_speech`: fixed, the window
closes on the film's last frame, and `Machine::pump_messages` pulls no new message until the
clip's length has passed since the film opened (`Reel::speech_wait`), so the line ends over the
map before the next message can stop it. A click or a key on the film closes it
and ends the wait, so the next message cuts the line as before. With Speech off nothing waits. Issue #304.
[D] #307: fixed, such a film skips on a release only after it saw the press, so the end of a click begun on the map
does not skip it; a double click skips. A key held from the map still does.
[D] the wait, and its end on a skip, are ours: `Msg_Pump` pulls as soon as the film is gone and
`Smk_Skip` (`0x0042DF30`) leaves the clip playing.

## 2.10 Screens and navigation

### B300 — Escape opens the exit box over anything, and a second Escape locks it

`App_WndProc` (`0x004B29BE`) `case 0x1B` calls `Menu_Quit` (`0x004343F8`) on every Escape in a game,
whatever `g_screenId` is. `Menu_Quit` is `Ui_OpenConfirm(0, 0xA0, 0xA0, FUN_0043441C)`
(`0x0040E6F2`), which saves `g_screenId` and writes `0x1E`, the prompt and the callback, with no guard for a box
already up. Two things follow. Both are **[V]** from the code; the first, and Escape twice over the
exit box, were also watched in the original (Lords2.exe 1.03 under Wine, headless, the maintainer's
`lastturn.sav`); Escape over any other box was read, not watched.

* **An open menu** (screen `0x32`, a drop-down) keeps its drop-down and gets the exit box on top.
  No gives the menu back. Reported as #269.
* **A box already up**, the exit box or any other yes/no box (Autocalc, Garrison, …): Escape saves
  `0x1E` as the return screen and overwrites the box's prompt and callback with the exit box's.
  No sets `g_screenId = g_screenIdSaved`, which is the box, so it stays up and the menu bar does
  not answer; only Yes gets out (it quits, or in a network game leaves for setup). Reported as #20.

Lords2 HD fixes the second `[I, not read by us]`: a comment on #20 says its `h_yesno_open` answers No on a second open.

Reproduced: `ConfirmScreen::handle` turns the box into the exit box on Escape and `answer` makes No
leave it up; with a menu open `Machine::handle_event` opens the exit box on top.
Presentation switch `l2_game::game::Quirks::escape_closes_what_is_open`: fixed, Escape closes an open
menu and opens no exit box, over a yes/no box it answers No, and over a panel it does what Click Right
to Exit does there; a screen whose right-click is no plain close keeps the exit box. [D] the fix is ours (#355). On unless the player keeps it (C444).
In a network game with the fix off, Escape over a box opens our leave box (`ScreenId::Leave`, C257, C316) over the
question, so No comes back to it; the original's exit box replaces the question. The leave box itself closes on Escape.
[D] A held Escape is one press in ours, whichever way the switch is set (C443).

### B357 — A letter is thrown away unread when a battle or another screen opens

`Msg_Pump` (`0x00472E46`) runs every frame. With `g_battlePhase == 2` and a letter open it calls `Msg_Dismiss`
(`0x00476768`), and with nothing open it pulls the next, so a battle empties the ring a letter every two frames.
On any screen outside its ladder (the map, a tip's, the blacksmith's page) an open letter is dismissed the same way.
**[V]** on the code, **[D]** on calling it a mistake.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `letters_wait_to_be_read`, in `Machine::pump_messages`: the open
letter goes back to the slot it came from (`MessageQueue::put_back`), and the ring waits for the battle's end. A
tip raised by the battle itself still shows in it. An ending's letter has already acted when it opens, and a floating
tip belongs to its click; both are dismissed as before.

### B360 — Game Speed 0 stops the game and nothing says so

`FUN_004BB978` (`0x004BB978`, `004b0000.c:7638`) runs no tick at speed 0, so the turn and the battle stand still
under a map that still scrolls and opens its panels. **[V]**; **[I]** that it reads as a hang.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `stopped_game_says_so`: the map draws `L2.eng` 13/5, *"Game
Paused"*, and the battle its own 32/0, where `FUN_00423B4F` puts it. Only while speed alone has stopped the game: not
with B280's even scale, and not in a network game.

### B79 — Typing your name over the default one leaves the tail of it behind

It is the first thing anybody meets in the game.

`Edit_Insert` (`0x00401D26`) has two branches and the *overwrite* one is the default:

```c
if (!g_editActive) return;
Edit_Clamp();
if (g_editState == 2) return;                     /* full: dropped in silence */
if (g_editInsert == 0) { buf[caret++] = ch; }     /* OVERWRITE — g_editInsert starts at 0 */
else if (g_editLength < g_editMaxLen) { shift right; buf[caret++] = ch; }
```

`g_editInsert` is `0x005C9280`, it is BSS, and the **only** thing in the binary that writes it
is `Edit_ToggleInsert` (`0x00401CA3`) on `VK_INSERT` — `Edit_Begin` does not reset it. So a
fresh game starts in overwrite.

Setup page 4 seeds the field with the name you already have (`Edit_Begin(&g_options, 0x10,
0xC0, 0)`, and `g_options`'s name field defaults to `Player1`) and puts the caret at 0. So:

| you type | you get |
|---|---|
| `Richard` | `Richard` — seven over seven, and it looks like it works |
| `Ed` | **`Edayer1`** |
| `Ed`, then Delete five times | `Ed` |
| Insert, then `Ed` | `EdPlayer1` |

It is what the shipped game does.
does, and a person who has played the original and types `Ed` expects `Edayer1`. The two ways
out — `VK_DELETE` and `VK_INSERT` — are both the original's and both are wired, which is the
main reason those four keys were added at all, not only backspace.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `typing_replaces_the_name`: page 4 opens with the
name selected, light on dark as in the save list (C410), and typing replaces it. No rule reads the name.

**Where:** `crates/l2-game/src/text/mod.rs`, `TextField::put`; `docs/arms.json`
`0x00401D26/overwrite-default`; tested in `crates/l2-game/tests/text/main.rs`.

### B101 — The invasion tip is lost if its crossing is noticed while another tip is up

**[D]** on what the code does, **[I]** on calling it a mistake.

`Tip_Update` (`0x00476AA7`) ends its ladder with the only arm that has no screen test:

```c
else if ((DAT_00553210 != 0) && (DAT_00553210 = 0, g_tipShown[211] == 0)) Tip_Show(211);
```

The flag — set by `Unit_EnterCounty` (`0x004ABB36`) when one of your armies crosses into a
county you do not own — is **cleared before** anything else is asked. Two ways that loses the
tip, and both are ordinary:

* **on screen `0x27`.** No other arm matches `0x27`, so a frame with a tip already up reaches
  this one, clears the flag, and calls `Tip_Show`, which refuses because `g_screenId` is `0x27`.
  `g_tipShown[211]` stays clear and the flag is gone: the *"Invasions:"* tip waits for the next
  crossing.
* **after it has been shown.** Harmless, but the same shape: every later crossing sets the flag
  and the next frame that reaches the arm throws it away.

An army marching during the turn is exactly when the campaign map's own three tips are likely
to be on screen, so the first case is not exotic. It was presumably meant to be *"test, then
clear on show"*.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `invasion_tip_waits`: the flag waits
while another tip is up.

**Where:** `crates/l2-game/src/tip/mod.rs`, `update`; `docs/arms.json`
`0x00476AA7/tip-screen-ladder`; tested in `crates/l2-game/tests/tips/main.rs`.

### B80 — The End key cancels a save you have just confirmed

**[V]**, single player, and nobody would find it by playing carefully.

The window procedure's `VK_END` arm calls **two** functions:

```c
case 0x23:                 /* VK_END */
  Edit_End();              /* 0x00401D11 — caret to the end of the text     */
  Chat_Close();            /* 0x004360F2 — and this is the interesting half */
```

and `Chat_Close`'s whole body is `g_chatTimer = 0; g_saveLoadConfirm = 0; g_redrawRequest = 2;`.

`g_saveLoadConfirm` (`0x005CD41C`) is the save/load box's confirm latch: `VK_RETURN`
(`Edit_Confirm`, `0x00401C5B`) and the tick widget (`FUN_004342F3`) both set it to 100, and
`SaveLoad_Tick` (`0x004AD9F0`) is what reads it, builds the path and does the work — **150
frames later**, because the same block sets `g_fileOpDelay = 0x96`. So there is a window of
about two and a half seconds after pressing Enter in which End throws the save away.

**Neither half is guarded on `g_multiplayer`**, so this is reachable in a single-player game on
a real save box. The two counters are cleared by one function because chat and the save box are
the only two things Return arms, and nothing ever separated them again.

**Not reproduced, and the reason is structural, not a choice:** our save is immediate and
has no latch to cancel. `docs/arms.json` records it as `0x004360F2/end-cancels-confirm`,
`missing`, so that a future change which gives the save a delay has the arm waiting for it.

### B63 — Closing a screen opened over the village closes the village with it

**Reported by a player, checked by the same player in the original.** *"Things that open a
dialog will open it and when you close that dialogue it will close town square and that
dialogue, probably something to fix so it only closes the dialog you opened, but list that in
future bug fixes that diverge from the game."* That last clause is why this is here rather
than fixed: the improvement is wanted **recorded**, not applied.

**What the original does. [V]** Open the village (screen `0x02`), click any sidebar button
while it is up — which works, because the village's arm hands the whole right-hand column
through (§below) — and the screen that opens replaces the village outright. Close it and you
are on the **campaign map**, not back in the village.

`g_screenId` is one byte.
**100** writes to `g_screenId` inside `Screen_FrameInput` (`0x0042FF10`), **57 are the literal
`0`** — the campaign map. A screen's exit is a **constant compiled into its own arm**, not a
memory of where it was opened from. The `0x0A` arm is the shape of all of them:

```c
if (g_screenId == '\n') {                       /* 0x0A, opened from the sidebar */
  if (g_mouseRightReleased == '\0') {
    if (Ui_OkButtonClicked()) { g_screenId = '\0'; Gfx_LoadCountyMode(); g_redrawRequest = 1; }
  } else                      { g_screenId = '\0'; Gfx_LoadCountyMode(); g_redrawRequest = 1; }
}
```

The counted alternative exists and is rare: **11** writes restore `g_menuPrevScreen` (the menu
bar's drop-downs), **2** restore `g_screenIdSaved` and **2** `g_sliderPrevScreen`. So the game
*can* remember where it came from — it does it in fifteen places out of a hundred, and none of
them is the village. The one screen that does come back to the village is the **job popup**,
and it does so by a constant too, not a memory: `0x0F`'s arm is
`if (DAT_005533F4 == 0) g_screenId = 0x02; else g_screenId = 0;` — a flag saying *"this popup
set at the two call sites.

So the collapse is not one arm closing two screens, and not a dismissal walking a stack.
**There is nothing to walk.** The village is not "closed" at all: it stops being what
`g_screenId` names, and every draw pass after that draws something else.

**Reproduced?** **Yes, deliberately, and structurally, not by a special case.**
`Machine::apply_at` truncates the stack to the depth of the screen that acted before applying
its transition, so a `Push` from the campaign map — reached through the village by
[`Transition::Pass`] — discards the village on the way. That makes our stack behave like one
byte in exactly the situation the original has one byte, and leaves it a stack everywhere
else. Test:
`l2-game/tests/screens_village.rs::a_screen_opened_over_the_village_takes_the_village_with_it_when_it_closes`.
**Switchable**, fixed unless the player keeps it (C444). Presentation switch `village_stays_open`: `Machine::over_the_village` applies a push the map makes under the village one screen higher.

**What a switch would cost.** Small, and the cost is not in the code. `apply_at` would keep
the intervening screens instead of truncating, which is three lines; the work is deciding what
the *rest* of the screen set does once a stack is real, because the original's constants become
wrong everywhere at once — every one of those 57 literal zeroes is a screen that would now
return to whatever was under it, not to the map, and some of them (the menu-bar
drop-downs, the job popup) already have their own idea of where to go and would start
disagreeing with the stack. So it is one flag and a pass over 49 arms, not one flag.

**Where the flag would live: `Quirks` on `Options`, not on `Tables`.** `Tables` is hashed into
the save header (`docs/modding.md`), so a quirk added there changes the hash and invalidates
every existing save. §6.3 has the general argument; this is the first entry that would use it.

### B63a — The sidebar goes dead for as long as a peasant is in the air

**Not a divergence of ours — the original's own asymmetry, and worth the row because it looks
like an inconsistency somebody would tidy.** **[V].**

`Screen_FrameInput`'s `g_screenId == 0x02` arm runs six sidebar guards before any village verb:

```c
if (FUN_0043292d() ||        /* Hotspot_Test(0x262, 0x20, &g_minimapModeButtons, 4) */
    FUN_00432967() ||        /* Hotspot_Test(0x1DE, 0x1AE, &g_sidebarButtons, 6)    */
    CountyStrip_Click() || Labour_SplitSliderDrag() ||
    CountyStrip_JobClick() || FUN_00439079()) goto done;
```

The village's **other two screen ids do not.** `0x05` (banding) runs `Village_BandRelease` and
`Village_BoxSelect`; `0x06` (carrying) runs `Village_Drop`. Neither tests a single sidebar
guard. So the entire right-hand column — minimap modes, the six buttons, the county strip, the
farm/industry slider — is live in the idle village and dead from the moment a rubber band
starts until the peasants are dropped.

Reproduced (`VillageScreen::handle` passes only in `Phase::Idle`) and asserted, in the half of
`the_sidebar_slider_still_works_with_the_village_open_but_not_mid_drag` that exists to stop it
being "fixed" into uniformity. `docs/decisions.md` C59.

### B64 — A county's name is embossed in parchment colours over a background that is not parchment

**Reported by a player, in the original.** *"There's a bug in the original where the town
name's embossing against the cloudy background, e.g. when you don't own it, still has the
emboss colour of the parchment that you see on a town you own, that blends it in with the
parchment. But the OG correctly has the 'sovereign land of the baron' properly tinged in
grey."* Both halves check out.

**What the original does. [V]** `CountyStrip_Draw` (`0x0040F7D3`) draws the county's name
through `Ui_DrawCentred` → `Ui_DrawText` (`0x00402637`), and `Ui_DrawText` takes its emboss
colours from `g_screenId` and two globals — **never from the caller**:

```c
local_1c = 0x10; local_20 = 0x1f;                       /* the campaign pair */
if (g_screenId == 0x1f || g_screenId == 0x1c) { local_1c = 0x36; local_20 = 0x2c; }
...
else if (g_flatText == 0) {
  if (g_embossGrey != 0) {                              /* 0x0058FE9C */
    y-1 in 0x3f;  y+1 in 0x26;  y in colour;            /* the grey pair   */
  } else if (g_dropShadow != 0) { ... }                 /* 0x005AEB90     */
  else { y-1 in local_1c; y+1 in local_20; y in colour; }
}
```

`CountyStrip_Draw` sets `g_embossGrey` around the three *Sovereign land of …* lines and
around nothing else, so the **name** — drawn before that block, on either plate — always gets
the default pair. In `Base01.256` those are `0x10` = `rgb(81, 73, 53)` and `0x1F` =
`rgb(247, 223, 134)`: a dark olive under a pale parchment yellow, which is the colour of the
`Misc_cty` frame `0x37` plate an **owned** county's strip stands on. A county you do not hold
gets frame `0x3A`, the cloudy one, and the name keeps the parchment highlight over a
background with no parchment in it. The grey pair the banner beneath it uses — `0x3F` =
`rgb(0, 0, 0)` over `0x26` = `rgb(202, 202, 202)` — is what the same plate calls for and what
the same function is already able to ask for, four lines further down.

So the two colours are not a judgement about what looks right: **both pairs are palette
indices in the executable and both are used in this plate**, and the defect is that the name
is on the wrong side of a switch the function flips a moment later.

**Reproduced?** **Yes, and switchable.** Fixed unless the player keeps it (C444):
`l2_game::game::Quirks::grey_county_name` moves the name onto the grey pair. Tests:
`l2-game/tests/screens_county.rs::the_county_name_keeps_the_parchment_emboss_and_the_sovereign_lines_do_not`
reads both pairs back off the canvas by their palette index, and
`the_grey_county_name_quirk_changes_the_emboss_and_nothing_else` runs the pair.

**Where the switch lives, and why it is not `Options`.** §6.3 argues for `Options` as the home
for a quirk set and is right about every quirk it is arguing about — all of them change a
*rule*, which is where its three constraints come from. **A text shadow changes no rule.**
`Quirks` is on `Assets`, whose definition is *"everything the screens draw with, not part of
the world"*: it cannot reach `l2-kingdom` or `l2-sim`, it is not in the save body, it is not in
the lockstep state, and two players running with different values compute identical turns.
`netcode.md` D-12 makes that a requirement, not a convenience — display state must not
a shadow colour in the hashed options would be wrong.
expensive. **A behavioural quirk still belongs on `Options` and still costs a `save::VERSION`
bump.** The two sets are different things; see §6.3a.

**Not to be confused with our own bug, which was the mirror image.** We drew the *Sovereign
land* lines with the parchment pair too, having collapsed the two into one, and we drew them
for **unclaimed** counties, which the original never does — its guard is `owner != 0` and
`L2.eng` group 15 has only the two strings `"Sovereign land"` and `"of"`, with the third line
a lord's name out of `g_playerNames`. Both are fixed; neither was the original's.

### B65 — Two of the village's eight animation counters are stepped every frame and drawn by nothing

**[V] on every number, [I] on the explanation.**

`Village_Animate` (`0x00412421`) steps **eight** counters and draws **six** overlays.
`DAT_004D2934` (wrapping at `0x14`, so 21 states, on the 160 ms pulse) and `DAT_004D2948`
(wrapping at `0x0F`, 16 states, on the 80 ms pulse) are incremented on every frame the village
is up, and `RefsTo` finds **no other reader of either address in the executable**. Two
animations were cut and their clocks were left running.

One number is worth writing down beside it. **`villani1.pl8` holds 21 frames** — 21 cells of
40 × 62, laid out 8, 8 and 5 on the artist's sheet with nothing to divide them — and the
counter that draws it, `DAT_004D2938`, wraps at `0x11`, so the iron mine plays 18 of
the 21 and three are never shown. The dead counter has **exactly 21 states.**

That is as far as this goes. The coincidence is real, it is asserted in
`every_village_overlay_run_fits_inside_its_own_sheet` so that it stays visible, and it is
**not** a demonstration that the mine was meant to run off `DAT_004D2934` — nothing in the
binary connects them and `CLAUDE.md` rule 4 is the reason this paragraph stops here.

**Reproduced?** The visible behaviour is: `l2_view::village::OVERLAYS` is the six that draw,
the iron mine's run is 18 frames and stops there, and
`l2_view::village::DEAD_COUNTER_PERIODS` records the two that do not draw.
implementing them. There is nothing to see either way — a counter with no consumer has no
pixels — so this is catalogued, not switched.

### B67 — A castle's materials bill is settled to the nearest whole per cent

**Reproduced.** **[V].**

`Castle_MaterialsPercent` (`0x00450FB4`) is
`min(100 - Pct(woodOwed, woodTotal), 100 - Pct(stoneOwed, stoneTotal))` in integer
arithmetic, and `Castle_BuildTick` opens the labour gate at `> 99`. `Pct(1, 400)` is 0, so a
wooden palisade **one stick of wood short of its bill** reads as fully delivered and the
builders start. The bigger the castle the more generous it gets: a royal castle is 3,000
stone, so up to 29 of them are free.

Reproduced, not tightened, and the reasoning is not sentiment: the gate is two `PctOf`
calls and a `min`, a rule that rounded the other way would idle a whole county over a
rounding error, and the outcome — work starts a season earlier than a strict reading would
allow — is invisible to a player and harmless. `the_castle_ceiling_is_shut_until_the_wood_and_stone_have_arrived`
in `crates/l2-kingdom/tests/labour_gap.rs` asserts both sides of the boundary: one stick
short opens it, four sticks short (`Pct(4, 400) == 1`) shuts it.

### B69 — A siege bills the repair in the material the castle is made of

**Reproduced.** **[V].**

`Siege_RecordCastleDamage` (`0x004784CA`) is the only writer of `castleDegraded = 2`, and it
bills the repair from `g_castleLevel`: below 2 — a palisade or a motte and bailey — it charges
`wallDamage * 10` in **wood**, and at 2 or above `wallDamage * 15` in **stone**, with the work
at `moatFilled * 5 + wallDamage * 15` either way. When a build was already under way it
**adds** to the existing totals, so besieging a half-built castle makes the job bigger than
the castle was.

> **The entry used to say *"identified and not yet reproduced"*, and the reason it gave was
> half right.** *"Every number comes from two battle-side accumulators `l2-sim` does not
> keep"* — it keeps both now, as `SiegeState::moat_filled` and `SiegeState::wall_damage`,
> written by the moat fill and by a catapult's wall collapse.
>
> *"And the autocalc path produces no wall damage at all"* — that half is **not** a gap, it
> is the rule, and it is stronger than it looked. `Siege_RecordCastleDamage` has exactly one
> caller and it is **not** `Battle_ReturnToCampaign`: it is `FUN_004782C5`, the outcome
> banner's frame counter, which runs it at frame 5001 and then the write-back and then the
> return. `Battle_Decline`, the Retreat button and the Autocalc button all leave for screen
> `0x13` without passing that counter. So **a battle you gave up on un-does the castle
damage as it undoes the casualties.
> somebody watched to its end. `crates/l2-game/tests/siege_battle/main.rs` asserts both halves —
> the bill after the banner, and no bill after the Autocalc button — through played clicks.
>
> **`docs/symbols.md` called the first accumulator `breachDamage` and that is a misnomer.**
> `DAT_0057A0D8` has three writers in the whole binary: `Battle_Start` zeroes it,
> `Siege_RestoreCastleDamage` restores it from the county, and **`Moat_Fill` adds one**.
It counts cells of ditch shovelled full.
it reaches the work line.
> of wood.

The three readers of `l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED` are reachable from a
played route now, which is what the note on that constant existed to ask for.

### B84 — a repeat assault bills the same repair twice

**Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::RepairIsBilledAgain`. **[V]** on the round trip, **[I]** that nobody
meant it.

`Siege_RestoreCastleDamage` (`0x004787A4`) is the last statement but one of
`Battlefield_BuildCastle`, and when the county is mid-repair it copies the *previous* siege's
two accumulators back into `DAT_0057A0D8` and `DAT_0056D648`. Nothing zeroes them again. So
the next assault on the same castle opens with both non-zero, `Siege_RecordCastleDamage`'s
first `if` passes however peacefully that assault went, and the whole of the first siege's
bill is added to the totals a second time.

The round trip is what makes the six stored fields state, so it stays. Fixed, `[D]`, only what the
new assault adds to the counts is billed.

### B85 — the drawbridge search is missing a `break`

**Reproduced, because there is nothing to reproduce.** **[V]** on the control flow, **[I]**
that it is harmless.

`Siege_LowerDrawbridge` (`0x00496B9F`) scans for the first cell flagged `0x40` with

```c
for (y = 0; y < 0x50; y++)
    for (x = 0; x < 0x50; x++) {
        if (flags[off] & 0x40) { found = true; break; }
        off += 8;
    }
```

The `break` leaves only the **inner** loop, and the offset is not advanced on the iteration
that broke — so every remaining row re-tests the same cell, finds `0x40` again and breaks
again. The answer is unaffected: the offset stops at the first such cell either way. What it
leaves behind is `g_foundTileX = 0` and `g_foundTileY = 0x50`, a battlefield-wide scratch
pair that half the siege code writes before reading. Nothing was found that reads them
this is `[I]`.
§2.

### B68 — Building a castle stops a county mining, and only the AI knows

**Reproduced, and it is the rule, not a defect — filed here because it reads as one.**
**[V].**

`Labour_Allocate` serves the industry half of a county by quota, then deals the people left over one
each to wood, stone, iron and the blacksmith and one to the castle, on every pass. `Industry_LabourEstimate`
gives wood, iron and stone a ceiling of **100,000** wherever the site exists, so their quotas leave
nobody over, and a castle whose share is 0 gets nobody from them.

The human's way out is to click the buildings off on the campaign map. The AI's is
`AI_ChooseIndustry`, which switches iron and the blacksmith off outright while a castle is up
and keeps wood and stone only while `+0x1D4` / `+0x1D0` are still owed, which
leaves the builders more people. `docs/kingdom.md` §7.5.2.

**Correction, and half of this entry goes with it.** `Castle_Order` (`0x00436D02`) ends
with `Labour_ToggleIndustryShare(county, 3, 1)`, so in the original the castle job leaves
the order **holding a share**. Ours did not call it; the share stayed 0, and *"none on the
walls, for ever"* was measured against that. With the share ported a palisade's 200
man-seasons are done in four seasons with every industry still running —
`the_orders_labour_share_is_what_gets_a_castle_built` in `crates/l2-game/tests/castles/main.rs`.
What survives is the ceiling asymmetry above: wood, iron and stone at 100,000 are never
full, so the castle gets its share and no more. `[V]` on the call.

### B105 — A county with no castle is told it has barracks for 2500 troops

`Castle_DrawStatusBlock` (`0x0041DEDB`) indexes both of its tables one word low:
`&DAT_004D8A0C + type*4` and `&DAT_004D8A24 + type*4` are right for types 1 … 5,
and at type **0** they read `g_castleWorkforce[4].1` and `g_castleGarrisonCap[5]` —
bytes `c4 09 00 00` and `00 00 00 00`. So the castle block of a county with no
castle says *"Boosts tax revenues by 0 %"* and *"Barracks for 2500 troops."*

`[V]` on the bytes and on the painter; `siege-aftersie.sav` holds such a county of
the player's. Reproduced on both screens that draw the block: `screens::job::castle_word`
is the one function, and the job page and the tile panel both call it.
**Switchable**, fixed unless the player keeps it (C444). Presentation switch `no_castle_no_barracks`: 0.

### B106 — `score.dat` carries 80 bytes of the battles text

`FUN_0042D216` reads `0xA0` bytes at `0x51FD00` (`00420000.c:5169`) and `FUN_0042D2DC`
writes the same `0xA0` back, but the two ten-score tables end at `0x51FD50`, where
`FUN_0042AA90` loads `battles.eng` (`:4268`). So every save of the scores writes the first
80 bytes of the battles text into the file, and every load writes the file's 80 bytes over
that text. `[V]` on the lengths and addresses; what a player sees of it is `[I]` (the
battles text is read by `Skirmish_Setup` `0x0042B7F7`, `:4566`, and whether it is reloaded
after the scores load is unchecked). Ours writes the spill as zeros and ignores it on load
(`screens/ratings/score_dat.rs` `SPILL`) `[D]`: the file keeps the original's length, the
text is not ours to carry.

### B107 — Nudge the pointer off a tool tip and it comes straight back, with no rest

`ToolTip_Draw` (`0x00476E95`) hides a shown tip through `FUN_004770B8`, which clears
`tipId` on `g_mouseInputChanged` and **does not touch the rest stamp**; only
`FUN_00477131`'s own change arm restamps. So once a tip has been up a second, a one-frame
move hides it and the next still frame shows it again at the new pointer, with no
1,000 ms rest. `[D]` on both functions; calling it a slip is `[I]`, from the waiting arm
restamping where the hiding arm does not. Reproduced: `tooltip::Tooltips::frame`, tested
by `tests/tooltips/behavior.rs` *"no rest after a one-tick nudge"*.
**Switchable**, fixed unless the player keeps it (C444). Presentation switch `tool_tip_rests_again`.

### B94 — *"No"* on the garrison prompt does not close the prompt

`L2.eng` group 166, *"Cannot garrison castle."*, arrives as message category `0x11` when an
army is ordered into a castle that cannot hold it, and it carries a thumb-up / thumb-down
pair from the widget table at `0x004DDB50`. Both buttons run one handler, `FUN_004376BB`
(`0x004376BB`), and its first two statements are outside the test:

```c
void FUN_004376bb(void) {
    g_screenId = 0;                 /* the campaign map          */
    g_redrawRequest = 2;
    if (g_uiHotspotId != 0) {       /* ...only the thumb-UP...   */
        …seed the levy basket from the army…
        Msg_Dismiss();              /* ...dismisses the window   */
        g_screenId = 0x11;          /* ...and opens the divide screen */
        …
    }
}
```

So **the thumb-down puts you back on the campaign map with the prompt still on it.** The
scroll has to be closed a second time, with the corner button or the right button — both of
which work, so nothing is stuck; the button just does not do the one thing a *No* looks like
it should.

It is a placement, not a missing call: `Msg_Dismiss` is *in* the function, two lines
inside the branch it should be above. The sibling prompts do it the other way round —
`Diplo_PayHelpClicked` and `FUN_00436872` both open with `Msg_Dismiss()` before they look at
the hotspot at all — which is what makes this look like a slip, not a design.

**Reproduced**, in `crates/l2-game/src/screens/message/mod.rs`: the `Prompt::Garrison` arm returns
`Transition::Stay` for the thumb-down, leaving the scroll up and swallowing the click [V] (`Msg_HandleInput`, `0x0047685D`). **Switchable** (#393), a presentation
switch (`Quirks::thumbs_down_closes_split_prompt`): fixed, the thumb-down dismisses the scroll and
returns to the campaign map. Fixed unless the player keeps it (C444).

### B343 — With Animations off, the "You have lost." screen closes when the button is let go

`Msg_HandleInput` (`0x0047685D`) closes the "Defeat!" letter (`L2.eng` 224) on the press, and with no film to play screen `0x1C` ("You have lost.", `L2.eng` 36) opens
under the held button. `Screen_FrameInput` (`0x0042FF10`, `00420000.c:7525`) closes that screen on any release, so the
release of the same click does it: the next campaign map starts, or the title page after the last. A right click closes the letter on the release and leaves the
screen up. **[V]** on the code, **[D]** on calling it a mistake; the original was not watched. Issue #524.

**Reproduced**, in `ConquestScreen::handle` (`crates/l2-game/src/screens/conquest.rs`). **Switchable**, a presentation
switch (`Quirks::end_screen_waits_for_its_click`): fixed, a release counts only after a press on the screen itself.
Fixed unless the player keeps it (C444). `decisions.md` C356.

### B344 — An order given on the overview can bring the moat cry

`Battle_UpdateHover` (`0x0047ED9B`) writes the surface under the pointer only on the field (`00470000.c:6451`) and does
not clear it off the field (`:6425-6429`). `Battle_OrderSelection` (`0x0043C634`, `00430000.c:7295-7301`) plays the moat
cry (3) when that surface is 2. So with the pointer moved off the field from a moat cell, an order on the overview is
answered with the moat cry, wherever it sends the men. **[V]** on the code, **[D]** on calling it a mistake. Issue #519.

**Reproduced**, in `LiveBattle::update_hover` (`crates/l2-game/src/battlefield/logic/methods/view.rs`), with Classic
controls; a Modern order reads the cell it is sent to. **Switchable**, a presentation switch
(`Quirks::overview_order_forgets_the_moat`): fixed, the plain order cry. Fixed unless the player keeps it (C444). `decisions.md` C357.

### B349 — An army's panel says it is fed in a county with no food

With *Army foraging* on, `UnitPanel_Draw` (`0x0041B19D`) picks the food line, *"Fed in your county."* or
*"Foraging in other lands."* (`L2.eng` 31/23, 31/24), from the army's owner and the county's, and never reads the county's food.
The line below, *"These troops are healthy."* (31/27), is picked by `+0x155`, which only `Army_Starve` (`0x004ACE5E`) changes, when the season
turns. So an army outside a castle in an empty county reads as healthy until `Army_Starve` finds `menTotal >= Food_Available(county)`
and leaves it unfed. **[V]** on the code, **[D]** on calling it a mistake. Issue #647.

**Reproduced**, in `draw_unit` (`crates/l2-game/src/screens/info/painters/unit.rs`). **Switchable**, a presentation switch
(`Quirks::army_panel_says_when_food_is_short`): fixed, the food line of the player's own army reads *"Not enough food here this
season."* in red when `Army_Starve`'s test would leave it unfed. Enhanced turns it on. `decisions.md` C429.

### B348 — The edge of the screen closes the information panel

With the panel a right click on the map opens (screen `0x04`) up, `Screen_FrameInput` (`0x0042FF10`,
`00420000.c:6935-6945`) calls `Map_EdgeScroll` (`0x00432221`). With the pointer on the outermost pixel of the screen,
`Map_EdgeScroll` steps the map when its throttle lets it and returns 1, and the arm closes the panel; with a letter open or the
map at the far zoom it returns 0. No other panel opened over the map closes at the edge. **[V]** on the
code, **[D]** on calling it a mistake. Issue #640.

**Reproduced**, in `InfoScreen::update` (`crates/l2-game/src/screens/info/screen/screen_impl.rs`). **Switchable**, a
presentation switch (`Quirks::edge_leaves_the_panel_open`): fixed, the panel stays up and the map does not move. Fixed unless the
player keeps it (C444). `decisions.md` C426.

### B354 — A castle asks for wood or stone the lord already has

`Castle_DeliverMaterials` (`0x00450CCD`) takes what a castle owes from the store in `Castle_BuildTick` (`0x004508DE`),
when the season turns, and in `Merchant_Trade` (`0x004284CE`). Between them `Castle_DrawStatusBlock` (`0x0041DEDB`)
prints the bill with *"of stone needed,"* and *"of wood needed."* (`L2.eng` 71/6, 71/7) and never reads the store, and
`Castle_BuildEstimate` (`0x00450E46`) allows no builders, so the line below counts 100 seasons. A siege repair is billed
with the store untouched (`Siege_RecordCastleDamage`, `0x004784CA`), so a lord with 1,000 wood is asked for 20.
**[V]** on the code, **[D]** on calling it a mistake. Issue #660.

**Reproduced**, in `castle_status_block` (`crates/l2-game/src/screens/job/castle.rs`). **Switchable**, a presentation
switch (`Quirks::castle_panel_says_when_it_is_paid`): fixed, when the store covers the bill each line owed ends *"of
stone due at season end,"* or *"of wood due at season end."*, and the builders line reads *"Repairs start next season."* or *"Building starts next season."*. With no builders to come it stays as the original's (C450). Fixed unless the player keeps it (C444). `decisions.md` C440.

### B387 — Each campaign map resets the Advanced options

`Campaign_LoadEntry` (`0x00499E5D`, `00490000.c:4661-4685`) writes 0 into `g_optAdvancedFarming`, `g_optArmiesEat` and
`g_optExploration` and 1 into `g_optFightHumansOnly` on every campaign row it loads. `Campaign_EnterConquest`
(`0x00497879`) calls it after a win and after a loss, and nothing asks or says so. The player can set all four on the
Advanced page of the Options menu, and sets them again on each map. **[V]** on the code, **[D]** on calling it a mistake.

**Switchable**, fixed unless the player keeps it (C444). Presentation switch `next_map_keeps_the_rules`, since it only
chooses what a single-player campaign's next map starts with: fixed, the next map, or the same map replayed after a loss,
keeps the four, and our Siege Pack choice (C455). A new campaign still starts at the defaults. Kept, the reset is
`CampaignMap::settings` (`crates/l2-game/src/victory.rs`), and `start_campaign_row` for the Siege Pack choice.
`decisions.md` C456.

### B395 — The menu bar answers on its words alone

`Menu_HitTitle` (`0x0040E00A`) tests each title from its own x to the x after its last glyph, and 12 rows from y 6 of a
24-row bar. So *File*, *Options* and *Help* (`L2.eng` groups 1 to 3) have no room on the left, 4 pixels on the right, and
32 dead pixels between them. In an open menu `FUN_0040E099` (`0x0040E099`) answers on 144 x 15 of each row of a 192-wide
plate at a 20-row pitch, so a press between two rows, or right of the 144, closes the menu. **[V]** on the code, **[D]** on
calling it a mistake.

**Fixed** for every player, with no switch. `decisions.md` C470. Issue #709.

### B329 — At the far zoom, the click that should close a letter zooms in and leaves it up

`Map_Click` (`0x0043CE1A`) closes an open letter (`Msg_DismissUnlessQuestion`). `Screen_FrameInput`
(`0x0042FF10`, `00420000.c:6805-6813`) reaches it on the left button's release. The arm above it takes the press
first: at `g_mapZoom == 2` it calls `Map_ZoomInAtTile` (`0x004350A1`) with no test of `g_messageGroup`. That sets
`DAT_0052AFA4`, and `Map_Click` spends the release on clearing it. So the map zooms in and the letter
stays; the next click on the map closes it, unless it asks a question. **[V]** on the code, **[D]** on calling it a mistake. The letter's
own corner button and a right click still close it, because `Msg_HandleInput` (`0x0047685D`) runs first.

**Reproduced**: `MapScreen::map_click` (`crates/l2-game/src/screens/map/map_click.rs`), pinned by
`the_far_view_zoom_click_leaves_an_open_message_alone`. **Switchable**, fixed unless the player keeps it (C444). Presentation switch `far_click_closes_letter`.

### B81 — A supply shipment with nowhere to stand is lost, in silence

`Transport_Spawn` (`0x004292AF`) looks for a free road tile near the source county's anchor
and then any free open tile. If **neither** answers, it spawns nothing and — because the
no sound: `FUN_0043B04C` has already set `g_screenId = 0`, so the send-supplies screen closes
on the way in and the player is looking at the map.

The visible symptom is nothing at all. The grain and cattle stay in the source county, so the
shipment did not happen, and the only way to tell is to notice that no cart appeared.

**Reproduced**, as `l2_kingdom::supply::Sent::Nowhere`.
raised as an error: a shipment that evaporates *with a warning* is not the shipment the
original loses. The three-tile search radius is `County_FindFree*Tile`'s own and is the same
one `docs/decisions.md` C47 corrected for raising an army, so a county crowded enough to
refuse an army will refuse a cart for the same reason and just as quietly.
**Switchable**, fixed unless the player keeps it (C444). Presentation switch `lost_shipment_is_told`: a letter says the supplies were
not sent. `[D]` the words are ours; `L2.eng` 221, the army's, is *"INTERNAL ERROR"*.

### B97 — the industry row forecasts at a full workforce's efficiency, whatever the workforce is

`Industry_LabourEstimate` (`0x0044F318`) computes two efficiencies and multiplies by the
wrong one.

```c
for (w = 0; w < population + popBand; w += popBand) {
    n = min(w, population);
    local_28 = Industry_EfficiencyRamp(county, industry, n, base);   /* the loop's */
    …
}
iVar3 = Industry_EfficiencyRamp(county, industry, labour[slot].workers, base);
county.industry[industry].efficiency = (char)iVar3;
made = Pct(labour[slot].workers / divisor, local_28);                /* …and it uses the loop's */
```

`local_28` is assigned inside the search loop and read after it, so it holds the ramp at the
loop's **last** trial — and the loop always ends with `n == population`, for every population
and every band, including zero. `iVar3`, the ramp at the county's actual staffing, is computed
on the line before and used only for the efficiency write.

The sidebar's industry row draws what the real workforce would make.
efficiency a full workforce would have earned"* — a mixture of two staffings. With **Advanced
Farming off** the ramp is a flat 80 either way and the two are the same number; with it on, an
understaffed mine's forecast differs by exactly the difference the ramp makes.

**And the sign of that difference is fixed, which the first draft of this entry had backwards.**
`Industry_EfficiencyRamp` scales its increment by `capacity * 100 / n`, so it is
**non-increasing in `n`** — a larger trial earns a *smaller* efficiency. The staffing is a
subset of the population, so `ramp(population) <= ramp(workers)` always, and the row therefore
**understates**: a mine whose `capacity` sits between its miners and its people forecasts less
than it will make. It was written here as *optimistic*, from the word "full", not from the
ramp. `crates/l2-kingdom/tests/industry_forecast/main.rs` asserts the inequality, so the word cannot
drift back.

**Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::ForecastAtFullStaffing`:
the forecast ramps on the workers who are there.
`l2_kingdom::industry::preview` carries it with the derivation of why `local_28` is always the
full-population ramp.

## 2.11 The turn timer

### B99 — End a turn early and a slow turn can end the next one before you see it

**What the original does.** `Turn_Tick`'s phase-4 arm (`0x0049A010`) is three clauses, in
this order:

```c
if (-1 < DAT_005440C8 && 0 < g_optTimeLimit) {                                   /* count   */
    DAT_005440C8 = g_optTimeLimit - (timeGetTime() - _DAT_00568D9C) / 1000;
    if (DAT_005440C8 < 0) { DAT_005440C8 = -1; Turn_End(); Screen_DrawEndTurn(1); }
}
if (aiStep == 999 && 10000 < timeGetTime() - _DAT_004EE8C0) { ...; Turn_End(); }  /* resend  */
if (1 < DAT_0055403C && g_realms[g_localPlayer].aiStep != 999) {                  /* restart */
    ...; DAT_005440C8 = g_optTimeLimit; _DAT_00568D9C = timeGetTime();
}
```

The start, `_DAT_00568D9C`, is written by that restart, by the start and load handlers and by
`Battle_ReturnToCampaign(1)` — and by nothing while phases 5, 6, 7, 1, 2 and 3 run. So on the
first frame of the person's next turn the count computes `limit − (the time he took + the time
the turn took)`. If that is below zero it calls `Turn_End`, whose own guard is
`aiStep != 999` — and `Turn_BeginPlayersTurn` cleared his counter to 0 when phase 7 wrapped to
1, so it passes, and **his new turn is ended on its first frame.** The restart clause, after
it, now sees 999 and does nothing. The turn after that gets the whole limit, because the count
is −1 and the first clause is switched off.

**When it bites.** Only after the person ends a turn **with time left** — running out writes
−1, which switches the count off — and only when his thinking time and the turn's running time
together pass `limit + 1` seconds. With *30 secs*: twenty seconds of play and a turn whose
armies and merchants take twelve to walk.

**A sibling on the same flag.** The phase-2 arm writes `DAT_0055403C = 0` before every
`Siege_LaunchAssault` — anybody's, refused or fought. After a turn with a siege assault in it
the person's next turn counts on from the old start.
getting the limit back, and ends on its first frame when that is below zero.

**Why it is a bug.** `[D]` on calling it one: nothing in a *Time limit* drop-down suggests a
budget shared between turns, and the restart clause exists to give each turn its own.
The fix the code wants is the restart above the count, or the start moved in `Turn_End`.

**Evidence.** **[D]** on the order, and on every writer of `DAT_005440C8`, `_DAT_00568D9C` and
`DAT_0055403C`, which were enumerated: the third clause is the **only** per-turn reset, it runs
after the count, and its gate is set by `Turn_End` (`0x0043AC23`) and cleared by
`Turn_BeginPlayersTurn` (`0x0049B6D3`). **[I]** only on **how often** it bites on real
hardware, which is a matter of how long a turn takes to run. `docs/oracle-requests.md` §12 was
a stopwatch request and was retired on that reading; nothing a person could watch would change
the order of three clauses.

**Reproduced.** `crates/l2-game/src/turn_clock/mod.rs`, `TurnClock::tick` — the three clauses in
the original's order, the count before the restart, with the turn's running time counted in
ticks. Tests `a_turn_ended_early_hands_its_running_time_to_the_next_turn` and
`a_siege_assault_leaves_the_next_turn_without_a_restart`.

**Switchable**, fixed unless the player keeps it (C444). Behavioural switch `Quirk::EarlyTurnEndSpendsTheNext`: the restart runs above the
count, and a siege assault leaves it standing. The clock ticks inside a network game's step, so the switch is the game's.

---

# 3. The original's bugs we do **not** reproduce

Every line here is a decision. Three of them — N1, N2 and N3 — have their reasoning in a code
comment and **nowhere else**, which under a faithful-by-default policy is the weakest place
for it to live (§6.5).

| | the original's bug | why we do not reproduce it |
|---|---|---|
| **N1** | **`dryness` is a signed byte that nothing clamps**, so a long run of Summers rolls it through +127 into −128 and turns a drought into a flood. [D]; `kingdom.md` §7.3. | `County::dryness` is an `i32` clamped to the `i8` range on every write, with the reasoning in a field comment. This is the clearest undeclared divergence in the tree. |
| **N2** | **`local_modifier`'s Summer chain tests `== 4` twice**, leaving band 3 unhandled and the `−24` arm dead. **[V]** by instruction bytes (`83 f9 04` at both `0x449E06` and `0x449E2C`); `audit-method.md` F5. | `weather.rs::local_modifier` is stubbed to 0. When somebody traces it, the mistyped `case 3` must be reproduced or declined deliberately. |
| **N3** | **`army_happiness_cost` is indexed without a bound**, so for any county under 50 people the read lands on the first entry of the merchant price table — 0. | Clamped (`tables.rs:1161`). |
| **N4** | **The campaign flood fill has no bounds guard at all**: stepping east from `x = 63` wraps into the next row, and expanding in row 0 writes *before* the array — into the fill's own queue cursor. [D] on the absence, [I] that every shipped map's sea border always saves it. | Not reproduced, and correctly so: *"reproducing the wrap would let a path teleport across the map edge, and reproducing the underflow is not reproducible behaviour at all, it is memory corruption."* |
| **N5** | **Player move orders can overrun `g_pathBuf`.** `Move_ExtractPath` has no length cap and `Unit_OrderMove` does not check one; the AI tests `g_pathLen < 0x96` and the player's path does not. | Clamped. |
| **N6** | **`Diplo_Offend` indexes a five-realm table with 6**, because its only guard is `owner != 0` and an ownerless militia's owner byte is 6. | We refuse to reproduce an out-of-bounds write (`battle.rs:505`). |
| **N7** | **`Deploy_SlotForUnit` past the twenty-fourth entry reads unidentified memory.** | Clamped (`runner.rs:463`). The first twelve-past-the-end case **is** reproduced — that is B8. |
| **N8** | **A fresh army has a move allowance of 0** until the next tick, because `Army_Create` sets neither `moveAllowance` nor `movesUsed`. [V]. | Judged a rendering artefact of the original's frame loop, not a rule; `Unit::new` sets the allowance from the kind (`levy.rs:401`). |
| **N9** | **The DirectPlay `guidApplication` is different on every run**, with a byte pattern that looks like a module address repeated into the field | Not reproduced. `netcode.md` rule D-6 exists to forbid this class of defect in our engine. |
| **N10** | **Two of the three alliance-envy tiers are unreachable** — `v < 0x15` implies `v < 0x22` and implies `!(0x32 < v)`, so only the `+1` arm can fire and envy of a winning ally accumulates at a fifth to a quarter of the intended rate. **[V]**, *"arithmetic over three constants, not a reading."* | **Diplomacy is traced and implemented nowhere.** Whoever implements it must reproduce this and move the row into §2 — or decline it and say so here. Same for two siblings: an AI's standing towards a **human** never heals (the +1 per turn is guarded on the other realm being non-human, **[V]**), and the **Bishop does not declare war** when his alliance breaks because `lord != 4` guards the `atWar` write, so he can be allied with again later ([D]; `diplomacy.md` declines to call that one a bug). |
| **N11** | **`Map_PickTile` is pure geometry, so the top of a tall building belongs to the tile behind it.** The mine sprite is 58 × 47 on a 58 × 30 tile: in the original its upper half resolves to a tile where `Map_Click` finds no flags and does nothing at all. The forest is worse, at 22 rows of overhang. | **We test the frame's opacity mask when the diamond misses.** It can add an answer where the original had none; it can never move one. Reproducing the dead zone faithfully would reproduce a defect that **our own county-selection arm makes worse than it is in the original** — `Map_Click` has no such arm, so there a missed click does nothing, while ours falls through to selecting the county and opening a screen. A player reported it twice. `docs/decisions.md` C57. |
| **N13** | **26 cells of `arm_grid.pl8` are hotspots that index the levy basket out of bounds.** The armoury's hit test (`FUN_0043582A`) accepts any non-zero cell as `g_uiHotspotId` and `FUN_004358B0` then reads `basket[id].available` — an eight-slot, 16-byte-stride array. The shipped grid holds 60…63 in 26 cells: column 0 for the first fifteen rows (x 0…7, y 0…119) and an eleven-cell sliver at y 216…223 between x 512 and 599. `basket[62]` is `0x0053F6A4 + 0x3E0`, past the end of all six realms' baskets. **[V]** on the cells and on the absence of a bound in both functions. | The 26 cells are asserted by position in `crates/l2-game/tests/armoury/main.rs` so a different `arm_grid.pl8` fails loudly. |
| **N12** | **`g_moveOrderClickGuard` deadens the map for forty frames after a move order opens.** `Screen_FrameInput` polls the level of the mouse button, so without the guard the press that opens move-order mode is read again on the next frame as the press that confirms the destination. | Our `Event::Click` is edge-triggered: one press produces one event. The property is asserted, not the constant reproduced. `docs/decisions.md` C60. |
| **N14** | **Escape over any yes/no box locks the game behind the exit box.** Filed as **B300** (§2.10), watched in the original. Issues #20, #269. | **Reproduced**, switch `escape_closes_what_is_open`; C316. |
| **N310** | **`FUN_004A60B9` turns out an AI army that is already out.** `County_MakeIndependent` (`0x004AC3C6`) marches a garrison out through `FUN_00437535` (`0x00437535`), which leaves the mission byte at 5, so on the army's next AI step `FUN_004A60B9` calls `FUN_00437535(unit, destCounty)` again: the army steps to another free tile and its old castle's county `+0x1BC` is written 0. If another realm has garrisoned that castle since, the castle is emptied with that realm's army still posted inside. [V] from both decompiles. | The step is reproduced (`l2_kingdom::station::step_out`); the `+0x1BC = 0` is not, because it breaks a castle link the station refuses (`docs/decisions.md` C311). Test `an_ai_army_turned_out_by_independence_steps_out_once_more_and_spares_the_new_keep`. |
| **N326** | **A sortie that resolves without a screen leaves `g_battleCounty` at `g_units[DAT_00553f8c].county`.** `Battle_BeginFromCampaign` (`0x004A7158`) sets it (`004a0000.c:2973`); `FUN_00437535` overwrites it with the castle's county only when the battle screen opens (`00430000.c:4171`). `DAT_00553f8c` has seven write lines (`Unit_NeighbourTile`, `Unit_TryEnterTile`, `FUN_004673B8`, `FUN_00467532`), none on the `Season_Advance` to `County_MakeIndependent` path: **[I]** the unit it names is whatever the last unit step or AI search touched, often unit 0. Issue #45. | `raise_sortie` hands `engagement::resolve` the castle's county. **[I]** The county decides neither the verdict, the casualties nor who owns what; it shows only as the county name on a reported scroll and in which county a later skirmish restores (`Battlefield_BuildCastle` `0x0047C4BA`). The original's value depends on the sweep's tile-probe scratch, which ours does not keep, so there is no switch. |
| **N345** | **A finished game stays finished through a load.** `g_gameOutcome` (`0x0053F0C4`) is in no `g_saveBlocks` entry, and only the ending letters, `Game_NewGame` (`0x00497CED`) and the start of the program (`FUN_004975D3`) clear it. After a win or a loss, `Msg_Dismiss` (`0x00476768`) sends the first letter dismissed in a loaded game to the end screen (`00470000.c:2467`). [V] on the code; a player saw it in the original (`docs/oracle-answers.md`). | The outcome is part of our save (`crates/l2-game/src/save/codec.rs`), so a load sets it to what the saved game had. |
| **N500** | **A `.skr` file picked while the category is castles is not the battle fought.** `FUN_00434174` (`0x00434174`, `00430000.c:1391-1398`) sets the category to 3 and builds the file's field, but only the category arm `FUN_0043DC1D` (`0x0043DC1D`, `:8193`, `:8204`) writes `g_battleIsSiege` and reloads the page's sheets. The battlefield picture draws the file's field from castle tiles, and *Go* takes the siege arm of `Battle_Start` (`0x004778A0`, `00470000.c:3148-3157`), which builds the castle of that row. **[V]** from the decompiles. | **[D]** The category alone decides both, so the file picked is shown in its own tiles and fought. `docs/decisions.md` C348. |
| **B388** | **The happiness page counts a random event into *"Last season"* and leaves *"From events"* blank.** `Season_Advance` (`0x00448440`) runs `Event_RollAll` before `Happiness_UpdateAll`. *Witch !!* (`FUN_0044949B`, +10), *Holy Relic* (`FUN_00449438`, +5) and *No songs* (`FUN_00449826`, −7) write county `+0x0C` alone; `Happiness_UpdateAll` (`0x0044BAEA`) then copies it to `+0x0D` and zeroes `+0x17`. A county that ended spring on 67 and met the witch reads *Last season 77*. **[V]**, `0x0044949B` from the instructions, the rest from the decompiles. | **Not reproduced**, no switch: ours reads 67 and +10. The happiness is unchanged. `docs/decisions.md` C457. |

---

# 4. Surprising, and **not** a bug

## 4.1 Three that came off the candidate list

Each of these was suspected and came off after being read properly. Each would have been a
real balance change if someone had "fixed" it.

### S1 — Turning Advanced Farming **off** makes the AI plant far more grain

True, and **intended**. The option's `else` limb overwrites the whole planting ladder:
neutral style 0 plants `total − 3`, realm style 0 plants `total − 1` — nearly every field —
and style 9 plants `total / 2` instead of `total / 3`. **[V]**, `ai_farm.rs:57`.

It reads as a bug until you notice what else the option controls. With Advanced Farming off:

* `Weather_UpdateAll` ends with `if (!g_optAdvancedFarming) band = Cloudy`.
  weather at all**, in any county, ever;
* `update_fertility` ends with `if (!advanced_farming) fertility = 0`.
  fertility**, so leaving a field fallow buys nothing;
* industry uses a separate `without_advanced_farming` efficiency constant.

So Advanced Farming off is a coherent *simplified farming mode* with no weather risk and no
crop rotation, and in that mode planting the whole county is correct. A player has
independently described the option from play as the one that adds *"fallow fields"* — crop
rotation — which is exactly this. Do not touch it.

### S2 — The AI's free gold gets **smaller** when a realm is losing; its free goods get **larger**

Both halves are real and they point in opposite directions. `AI_SetTaxRates` (`0x0049D638`),
for a realm in play, not human, holding at least one county:

* **gold** comes from `g_aiGoldGrant` at **three or more** counties and from the uniformly
  smaller `g_aiGoldGrantSmall` below that. A losing AI is paid **less** — a snowball, not a
  rubber band;
* **goods** — free population, herd and grain, **per county** — are `d×20 / d×5 / d×40` at
  1 … 2 counties, `d×10 / d×2 / d×20` at 3 … 4, and **zero at 5 or more**. A losing AI is
  given more per county and a winning one nothing at all. That is a rubber band.

**[V]** on the code and both tables. Neither is a bug; both are difficulty scaling, and the
human gets nothing from either mechanism — the human's `lord` byte is 0 and row 0 of both
gold tables is all zeros. **[V]**

Two things worth recording, because nothing else does:

* `kingdom.md` §8.2 currently reads *"both grants therefore reward a realm that is already
  ahead … the goods stop entirely once a realm is doing well. That is the opposite of
  rubber-banding."* The second sentence does not follow from the first. Goods stopping when a
  realm is ahead is a catch-up mechanism by any reading.
* Because the goods are granted **per county**, the per-realm *total* is not monotone:
  `d×20` at one county, `d×40` at two, `d×30` at three, `d×40` at four, zero at five. A realm
  is better off in free grain holding two counties than three. **[V]** on the arithmetic,
  **unjudged** on intent — odd enough to be an oversight, with no evidence either way, so it
  stays here, not in §2.

### S3 — An AI's farms run before the economy reads them; the human's do not

True, and by construction. `Season_Advance` (`0x00448440`)'s **first statement**, before
`Rand_Advance` and before the season and year roll, is `Ai_ManageFarmsAll` (`0x0049A990`),
which runs `Ai_ManageCountyFarms` for every realm in play and not human. So an AI's field
layout, rations and labour split are already this season's when tax, rations and industry read
them, while the human's county carries whatever the player left. **[V]**.

It is an AI advantage, not a defect: the AI has to act somewhere, and this is where. The one
thing worth flagging is that it runs **before the season counter rolls**, so the AI
lays its fields against the season that is *ending*. Whether that is intended is **[I]** and
untested; it is a candidate for §2 if anyone can show the AI plants for the wrong season.

**A documentation gap this exposes.** `rules.md` §2's pass table starts at "1 — Clock". There
is a pass 0, and it is this one.

## 4.2 Five more that read as bugs and are probably design

* **A plague barely touches a healthy county, and a wedding's cap only bites on a small one.**
  `Population_UpdateAll` (`0x00449EF3`) takes the event's percentage of the season's **deaths**
  (plague) or **births** (wedding), adds 10, and caps the result at 20 % of the county. So a
  Summer plague on a Perfect-health county, which was going to lose nobody, costs exactly ten;
  and the cap, which looks written for a percentage of the whole county, only binds below a few
  hundred people. It reads as design, not a slip: `L2.eng` group 142 describes the
  wedding as *"a jump in the number of children born"*, and the letters label the figure
  *"extra deaths."* / *"extra births."* (group 77, indices 29 and 30). **[V]** on the arithmetic,
  **[I]** on calling it intended. **This one was "fixed" by accident**: we took the percentage
  of the county until `docs/decisions.md` C169, which is five times the plague
  in the example the correction works.
* **The AI stops making weapons the moment it starts a castle.** `AI_ChooseIndustry`
  (`FUN_0049E77D`) switches iron and the blacksmith off outright while a castle is going up,
  keeping forestry and quarrying only while the build still wants wood or stone. A real
  strategic quirk, and not an obvious one, but it reads as a deliberate priority.
  `ai.rs:589`.
* **An army whose owner is human fights worse.** With realm `+0x05` set, a figure gets *less*
  protection from high ground, takes more crossbow damage as a siege engine, and burns faster.
  Whether that is a deliberate handicap, an inverted test, or a different meaning for `+0x05`
  is **not established**; `battle-ai.md` judges a deliberate handicap *"the more economical
  reading than an inverted test, but it is not proof, and one instance of the four points away
  from it."*
* **In a network game a letter closes itself.** `Msg_Pump` (`0x00472E46`, `00470000.c:1459`) counts
  `g_messageTimer` down from 2000. With `g_multiplayer` clear, or for category `0x0E`, it stops at 1 and the
  letter waits for the player. With it set, a tip (category 4) closes below 1, and any other letter
  once the timer is below `0x641`, 400 counts after it opened. **[V]** on the code, **[I]** on calling it intended: the
  world keeps running under a letter in a network game. Ours is `MessageQueue::advance`
  (`l2-game/src/message/queue/mod.rs`).
* **A blue lord's shield is grey on the battle screen.** `Screen_DrawBattlefield` (`0x004233F7`) and
  `FUN_00423530` draw `Misc_bat.pl8` frame `shield + 6` at (`0x1E2`, `0x19D`) and (`0x230`, `0x19D`)
  (`00420000.c:1025-1026`, `:1069-1070`). Shield 5, blue everywhere else, is frame 11. Its field, 448 of its 980
  pixels, is palette indices 51 to 56, the same six greys in all 27 `.256` files. **[V]** on the code and the data, **[I]** that
  the artist meant it. `draw_column_chrome` draws the same frame.

## 4.2a Ours, latent: crashes nothing can currently reach

Not the original's bugs and not behaviour — **our own panics that no current caller can
provoke.** They are here, not in `decisions.md`, because there is nothing to correct
yet: the code is right for every input it is given today, and wrong for an input a future
caller could hand it.

* **`movement::order_move` panics on an off-grid destination.** Unreachable from the
interface: `pick_tile` yields a tile that exists.
  why it has never fired. Any caller that computes a destination instead of picking one
  (a script, an AI order, a replayed command) can reach it. It wants a `Result` or a clamp,
  and it wants deciding, not defaulting: an off-grid order is a caller's bug and
  silently clamping it would hide one. Found by the agent that rewrote `pick_tile`, which
  correctly declined to touch `l2-kingdom` while other agents were working in it.

## 4.3 Suspected, unresolved — do not treat these as findings

* **The heavy blow may fire once per battle.** `+0x18C` (`blowUsed`) is set to 1 and, in the
  paths examined, never cleared. If that holds, a figure lands one heavy blow in the whole
  battle — *"which would be a bug worth reproducing."* **Not established**: the writers of
  `+0x18C` outside `Melee_Tick` were never traced. Reproduced faithfully and flagged rather
  than quietly fixed (`l2-sim/src/figure.rs:87`).
* **A man beside a slot another unit stands on paces between two cells.** `FUN_004904EC`
  (`0x004904EC`) side-steps a blocked man who is within one cell of his target, through up to
  four rotations either way, and the next blocked step can take him back. `[D]` on the rule,
  which ours runs (`BattleRunner::side_step`); that the original paces in play is **not
  established**, nobody has watched it. Kept. `cargo test -p l2-sim --lib swap_loop_scan --
  --ignored --nocapture` lists the seeds that show it (#206).
* **Font overhang rows appear to be stored and never painted.** Plausible readings: a
  localised build, or a bug in the shipped exe. **Not established**; `formats/pl8-failures.md`.
  A decoder should consume the bytes either way.
* **A possible off-by-one in the mode-2 type-4 overhang column mapping** — the one place the
  shipped binary and the stored data disagree; the literal reading discards 186 non-zero bytes
  across the corpus. Unresolved; `formats/pl8-mode2.md`.

---

# 5. Dead and unreachable code in the original

Nothing here changes play, so there is nothing to switch. It is a separate section because the
two are easy to confuse, and someone will.

## 5.1 The five worth reading in full

### D1 — The score's gold bracket is dead from the second rung up

`Score_RankRealms` (`0x0049AA0E`) tests the **smallest** threshold first:

```text
0049aed1  cmp  [eax+57c018], 2000
0049aedb  jle  0049aefb
0049aee1  add  [eax+57bf50], 50        ; and then jmp straight to the next realm
0049af19  add  [eax+57bf50], 100       ; unreachable
0049af51  add  [eax+57bf50], 200       ; unreachable
```

so the 5,000 and 10,000 arms are reached only by a treasury that has already failed `> 2000`.
**The shipped bonus is 0 below 2,001 and 50 above it**, and a full treasury is worth one
castle, not four. Read out of the instruction bytes, not the decompiler's nesting.
**[V]**. `decisions.md` C33, `tables.rs:1315`.

**This is the only entry in the document already switchable by data**, and §6.1 explains why
it is the model for everything else.

### D2 — The instant-revolt arm can never run

```c
if (happiness < 0x19) {
  if (happiness < 0x19)      { if (unrest < 4) unrest++; }
  else if (happiness < 1)    { unrest = 4; }      /* unreachable */
}
```

Outer and inner tests are identical, so the "happiness 0 revolts instantly" arm never fires; a
county at happiness 0 climbs the counter one season at a time like any other.
`Unrest_UpdateAll` (`0x0044AA41`). **[V]**. Reproduced as a dead branch — `kingdom.md` §6.

### D3 — Six `a3` animation handlers have no caller and no table entry

Twelve animation functions sit in `0x00486249 … 0x00488240` in six adjacent pairs, reached
through six sixteen-byte thunks at `0x004861E9 … 0x00486239`. Every thunk calls the *first* of
a pair; the second of every pair has **no caller and no table entry anywhere in the binary**,
and is otherwise the same code with four constants substituted.

| a2, live | a3, unreachable |
|---|---|
| `Anim_StrikeA2` `0x00486249` | `Anim_StrikeA3` `0x004867CC` |
| `Anim_WalkA2` `0x00486D83` | `Anim_WalkA3` `0x0048702F` |
| `Anim_StandA2` `0x004872AE` | `Anim_StandA3` `0x004875F7` |
| `Anim_DyingA2` `0x00487908` | `Anim_DyingA3` `0x00487AF6` |
| `Anim_CollapseA2` `0x00487CE4` | `Anim_CollapseA3` `0x00487EB1` |
| `Anim_DrawBowA2` `0x0048804A` | `Anim_DrawBowA3` `0x00488240` |

This is the shape of C3 — six things matching six other things — so it is anchored **outside**
the binary, in the shipped art: the `a3` sheets hold `8N + 13` frames for exactly the six
frames-per-facing the `a3` handlers use, `A3_horse.pl8` has 8 frames against `A2_horse.pl8`'s
48, and `Anim_CollapseA3` plays the one frame the remaining space allows. Five identities over
four troop groups, none from the code. **[V]** that these are the `a3` handlers and that
nothing calls them; **not established** why they were compiled in — the skirmish and roster
screens do load the `a3` sheets, so something draws them, just not this state machine.
`battle.md` §14.4. Two data tables are dead with them: `g_strikeCycleA3Mace` (`0x004D9A78`)
and `g_drawBowArcherA3` (`0x004D9B68`).

### D4 — Screen `0x28` is dispatched and never entered

`Screen_Draw` (`0x0040F1A0`) and `Screen_DrawWidgets` (`0x004BA26E`) treat `0x28 … 0x2A` as
one range and hand it to `Screen_DrawBattlefield` (`0x004233F7`). `g_screenId` (`0x004EAC50`)
has exactly three dispatchers and every literal write to it is enumerable: `0x29`, `0x2A` and
`0x2B` are all written, **`0x28` is written nowhere**, by literal or by any of the saved-value
copies. **[D]** — the indirect writers (`g_menuPrevScreen`, `g_screenIdSaved`) can only carry
a value something wrote first.

### D5 — Campaign zoom level 1 is unreachable

`g_mapZoom` (`0x0057CB18`) has exactly three writers in 2,452 functions, and `FUN_00451FCC`'s
seven callers pass `2`, `0`, `0`, `0`, `0` and the global three times. **Nothing can ever set
it to 1**, so `Map_SetZoom`'s third case — 26 × 14 tiles — is dead. Corroborated three ways:
`Map_DrawTile` has no zoom-1 blitter branch; the two loaders disagree about the art size; and
no shipped PL8 holds 26 × 14 map tiles. **[V]**, and **[I]** that it is the DOS build's middle
zoom left in. `screens.md` §2.2, `l2-view/src/campaign.rs:25`.

## 5.2 The rest

| | what is dead | evidence |
|---|---|---|
| **D43** | **The AI's garrison steps test a county flag nothing sets.** `FUN_0049F12F` and `FUN_004A07F2` skip on, and `Ai_MissionJoinGarrison` (`0x004A6270`) branches on, county `+0x1C2` (`g_county0_castleRuined`, `0x0053FB72`). Its one writer is `= 0` in `Castle_Order` (`00430000.c:3878`). Whether a save or scenario can carry a non-zero byte is unchecked. | [D] |
| **D44** | **`BattleMan_LookForMelee` (`0x00483CE1`), the 5-cell search after a fight, is state 7, and nothing sets state 7.** No `.state = 7` in the decompilation and no immediate-7 store to `+0x5544B1` in the exe. The two register stores (`0x483086`, `0x483CD6`) restore `delayState`, whose writers store 8, 3 or the current state. lords2-hd's `BATTLE-RULES.md` describes this search as live. | [D] on the direct writes; [I] on unreachable, since a store through a computed pointer is not excluded |
| **D6** | **Weapon slot 0, the crossbow, can never be found or embezzled** — `(countyId & 3) + 1` is never 0. The behavioural half is B3. | — |
| **D7** | **The royal-castle branch is unreachable for two of the four lords**, because a zero gold threshold takes the type out of the ladder instead of making it free. The behavioural half is B25. | [V] scoped |
| **D8** | **The Winter grain quota's `fertility < -50` rung never runs**, because `< -20` is tested first: a ruined county gets the same one-field discount as a tired one. Reproduced verbatim, with the line annotated `/* dead code */`. | [V], from the branch order in all three functions that carry it |
| **D9** | **`Ai_SetRations`' Triple dairy rung can never change an answer**, because the store term counts the herd twice. Its sibling the Double rung is reachable and can only lower the answer. | [V] on the arithmetic |
| **D10** | **AI steps above 14 dispatch nowhere**, so the extra steps B24 grants later realms run no handler. | — |
| **D11** | **The `-1` labour floor gates nothing.** Every writer but grain's and cattle's stores −1, and both readers compare `labour < wanted`, which −1 can never satisfy. | [D] |
| **D12** | **The 52nd row of the tax happiness table is unreachable** — `Tax_IncreaseCounty` (`0x0043AA83`) guards `taxRate < 0x32`. `0x004D63D8 + 52 × 4` is exactly where `g_healthDeltaTable` begins, which is what fixes the length. | [V] |
| **D13** | **The siege sortie branches write nothing, and are unreachable anyway.** `UnitOrder_SiegeDefMissile` (`0x0048E097`) discards `Enemy_NearestUnit`'s result and then calls `Order_HalfwayToUnit` on the unit's own index, so both separations are zero and it returns without writing; `SiegeDefFoot` has the same discarded call. Both read as a missing assignment — and both sit behind a 260 % strength gate that is almost never met. Reproduced deliberately, because *"a reimplementation that 'fixes' them would change observable behaviour."* | [D] |
| **D14** | **`UnitOrder_SiegeDefWallMissileA` (`0x0048E234`) does nothing but count `orders` up** — the unit holds its deployment wall slot for the whole battle. Not a stub: the original body is the think gate and the increment, and nothing else. | — |
| **D15** | **Battlefield step costs are inert on `.skr` maps.** `Path_BuildStepCost` (`0x00471DA6`) charges only cells flagged `0x20` or `0x40`, and `Battlefield_BuildFromSkr` sets neither — so skirmish pathfinding is a plain breadth-first search and the whole weighting mechanism is dead there. This is also why B5's stale counters are harmless on `.skr`. | [D] |
| **D16** | **High-ground protection is inert on `.skr` maps** — elevation is a missile-defence bonus only, nothing in melee reads it. | [V] |
| **D17** | **Two terrain-variant tables have entries behind their own catch-alls.** The hills table (`0x004D7550`) declares 11 entries whose tenth is a catch-all, so the eleventh is unreachable; the 49-entry water table (`0x004D7610`) has its last two behind its own. Both kept as found so the tables match the binary. | — |
| **D18** | **`Msg_Enqueue`'s sender tests are vestigial.** The guard resolves to `to == 0 \|\| to == g_localPlayer` down all three branches. | [V] |
| **D19** | **Two bytes of the diplomacy pair record are never initialised and never read** — `pair +0x06` / `+0x07`, padding. | [D] |
| **D20** | **Sheep and wool are goods with no code path in either direction.** Twelve goods have a merchant branch; goods 3 and 5 have none, buying or selling. Priced 0, produced by nobody, omitted from the game's own tutorial list. Carried anyway — *"do not prune content on a judgement that it looks dead."* | [V], closed from a third direction |
| **D21** | **`L2.eng` groups 62 and 63 are dead content** — *"Click on a food to swap its priority."*, *"Barrels swilled."*, *"A new field will be ready next season."* describe a richer ration and field panel than the one that shipped, and five of group 62's strings are literally `FREE`. No *literal* group id in 2,452 decompiled functions passes 62 or 63; a computed one is not excluded. | bounded claim |
| **D22** | **The "Group Information" panel (`L2.eng` group 47) has no caller** — five category names plus *"Morale"*, with no backing field found for morale. The panel may not ship enabled at all. | — |
| **D23** | **`TROOPS*.ENG`'s four non-Normal difficulty groups are dead data.** The engine applies its own ±8 % / ±16 % curve via `FUN_00404D6B` and only to troop types 0 … 6, so 402 of 3,080 populated rows in `TROOPS.ENG` are overwritten. Pinned by `l2-mods`' `the_shipped_difficulty_rows_are_dead_data_and_not_the_engines_curve`. | [V] |
| **D24** | **Four `Misc_cty` frames the job-icon table never names** — 5, 6, 11 and 12, which are exactly the four 2 × 2 stubs in that range. Nothing is left over. | [V] |
| **D25** | **`IID_IDirectPlay2A` and `IID_IDirectPlay` sit in `.rdata` and are referenced nowhere in `.text`.** Related to N9. | — |
| **D37** | **Screen `0x28` is a whole battlefield screen that nothing can enter.** It has a `Screen_FrameInput` arm (edge scroll, and a right release that goes to `0x29` and **clears the pause word** — the only site other than the pause button that does) and a `Screen_Draw` arm that paints the battlefield. Neither can run. `docs/battle.md` §15.1. Not built. | **[V]** by exhaustion, not by failing to find: all 212 `mov byte ptr [g_screenId], imm8` sites in the binary were enumerated, they cover `0x00` … `0x45`, and `0x28` is absent while `0x29`, `0x2A` and `0x2B` are present. No decompiled function assigns it, and the five indirect writes can only restore a value `g_screenId` already held. |
| **D38** | **The battle's pause sound can never play.** `FUN_0043B9A1` toggles `DAT_0053F238` with a bitwise NOT — `Battle_Start` seeds it `0xFFFFFFFF`, so it alternates between `-1` and `0` — and then guards the sound on `if (DAT_0053F238 == 1)`. `s032_01.wav` and the flag `_DAT_005533F0` beside it are unreachable. **Corroborated from the other side:** the word has one writer that is neither a NOT nor a constant, `FUN_00434E68` — `DAT_0053F238 ^= 1`, which from `-1` would make `-2` and let the next press produce exactly `1` — and that function has **zero** rel32 calls or jumps and **zero** absolute references anywhere in the image. `docs/audio.json` `Battle_PauseButton#1`, which was filed `missing` until this was read. | **[V]** on the two writes and the test, and on the unreferenced XOR. **[I]** that the author meant `== 0` and wanted a sound on *unpause*, which is the only reading in which the branch means anything. |
| **D39** | **A whole slider widget that nothing instantiates** — painter `FUN_0040D271` (`g_systemSheet` frames `0x4A` left arrow, `0x4B` right arrow, `0x4C` thumb, over a trough), hit-tester `FUN_0040D3F5`, thumb drag `FUN_0040D5A0`, and the two arrows `FUN_0040D6AD` / `FUN_0040D7B8`. The arrows each play `Sound_RestartSlot(1)`, `click3.wav`, and the thumb drag does not. The consequence worth recording is audio's: **the pointer click is two live call sites, not four** — `docs/audio-triggers.md` had corrected *"one site behind one hit-tester"* to *"four, behind three"*, and the truth is *two, behind one* (`Widget_Test`). `docs/audio.json` `FUN_0040d6ad#1`, `FUN_0040d7b8#1`. | **[V]** from the player's own `Lords2.exe`: `FUN_0040D3F5` and `FUN_0040D271` have zero `E8` rel32 calls, zero `E9`/`EB`/`0F 8x` jumps and zero absolute dword references across the whole image; the three inner functions' only callers (`0x0040D4A6`, `0x0040D50D`, `0x0040D566`) are inside `FUN_0040D3F5`. **The control:** `Widget_Test` scores 36 rel32 callers and also zero absolute references, so an absolute scan alone proves nothing in this binary. |
| **D42** | **A realm eliminated mid-battle cannot happen in a single-player game.** `Realm_Eliminate` (`0x0049CF20`) opens with `if (g_battlePhase == 2) FUN_0047FE0B(realm)`, which puts every figure of that realm to `men = 0`, state 2, nobody's selection, and plays `FUN_004262CF(0xD)` — `deadguy4.wav` — once per figure. Nothing single player runs calls it. Its three call sites are `0x0043E726` in `Net_OnSessionEvent` (event 2, a player leaving, once `g_appPhase` is 3 or more), `0x0049B331` in `Mp_DropDepartedPlayers`, and `0x0049CF09` in `FUN_0049CEBE` — which eliminates every realm from 2 to 5 that still has strength and re-ranks, **[I]** a debug *win* left unwired. The first is reached only from `Net_PumpReceive` (`0x004B8C3A`), whose whole body sits inside `if (g_multiplayer != 0)`; the second's body sits inside the same test; the third has no reference at all. `g_multiplayer` (`0x00553030`) is set to 1 in one place, `Net_JoinGame` (`0x004B7250`), after `Net_ConnectWizard` succeeds. **Not dead in a network game:** a peer who drops during a battle loses his whole army on the field, with a death cry per figure. That path belongs to the session layer `docs/netcode.md` replaces rather than ports, so it is filed here and not built. `docs/audio.json` `FUN_0047fe0b#1`. | **[V]** from the player's own `Lords2.exe` by `tools/oracle/reaches.js`: `FUN_0049CEBE` has zero `E8` calls, zero `E9` jumps and zero absolute dwords; `Realm_Eliminate` has exactly the three `E8` calls above and nothing else; `FUN_0047FE0B`'s one call is `0x0049CF3A`, inside `Realm_Eliminate`. The two `g_multiplayer` gates, `Net_OnSessionEvent`'s one caller and `g_multiplayer`'s writers are read from the decompilation; no block copy to a literal address covers `0x00553030`. A write through a computed pointer is not excluded. |
| **D40** | **The degraded castle has three spoken lines and nothing says them.** `FUN_004B39E8(county)` is `if (castleDegraded != 0 && castleType != 0)`, then a three-way pick on the pair at `+0x1D0`/`+0x1D4` — `S075_04.wav` when both are non-zero, `S075_03.wav` when only the first is, `S075_02.wav` when only the second — and `Sound_PlayFile(name, 1, 0)`. All three files ship. **The function has no caller.** It is the odd one out of eight sibling voice thunks (`FUN_004B36C0` … `FUN_004B3B92`), every one of which is called from exactly the screen its table belongs to; this one is called from nowhere, so `S075_02/03/04` are three narrated lines about a crumbling keep that the shipped game cannot reach. `docs/audio.json` `FUN_004b39e8#1`. | **[V]** from the player's own `Lords2.exe`: zero `E8` rel32 calls and zero `E9` jumps target `0x004B39E8` anywhere in the image, and no dword in any section holds that address, so no function-pointer table reaches it either. **The control is D39's:** `Widget_Test` scores 36 rel32 callers under the same scan, and its sibling `FUN_004B3714` scores exactly one — `0x0043AF1D`, inside `Sidebar_Button`. **[I]** that it was written for the map information panel's castle arm, where `FUN_004B37BC` speaks `S071_*` for an *intact* castle and says nothing about a degraded one. |
| **D26** | **Two one-past-the-end reads saved by adjacent padding.** `Score_RankRealms`' bubble sort reads one pair past the five-entry rank table, and the function zeroes the two dwords at `0x00565438` two statements earlier; and rows 8 and 9 of both campaign tables are zeroed padding, which is what makes the eighth win's read harmless. | [V] |
| **D27** | **The far campaign zoom shows 40 of 64 usable lattice columns and cannot scroll**, so 24 columns are unreachable in the original's view. | — |
| **D28** | **One of the fourteen AI turn steps is an empty function** — step 8. Listed here, not in §2, because an empty step is not wrong, only unexplained. | [D] |
| **D29** | **The 50-men withdrawal-survival rule is unreachable under the autocalc**, which zeroes the loser's men. It is gated on `DAT_0056D5C8`, raised in exactly one place (`UnitOrder_SiegeAttKnight`). Note this is the *inner* test only: the **outer** `else` — a loser still linked as a besieger and still holding men keeps them and has its siege lifted — is reachable from a fought siege, and C31 stopped before it. | [V] (corrections C31 and **C38**) |
| **D32** | **The siege-preparation default of two towers is unreachable for every shipped lord.** `Siege_Prepare` tests the lord's doctrine byte against three constants, and the four shipped values are `8, 9, 7, 7` — so every lord takes a named arm and the `default:` never runs. | [V] — three of the four values are exactly the three constants tested and the fourth repeats one of them |
| **D30** | **Phase 5's wait predicate covers a unit nothing creates** — a player-owned peasant mob. The guard is reproduced anyway. | — |
| **D34** | **Three of every sixteen troop cries are unreachable, and the shipping build knew.** `FUN_00499CB1` round-robins four takes within an event class but forces take 0 for class 3, so cells 13, 14 and 15 of each unit's block at `0x004DB0D0` can never be selected. That is where the `_F1` names sit. Cells 13 and 14 mostly name real files, but cell 14 of the swordsmen and the archers is `Swor_U3.wav` and `Arch_U3.wav`, neither of which ships. So nine unreachable names do not ship. The counter is stepped before it is read, so the first cry of every (troop, class) pair is take 1 and take 0 comes fourth. | [V] — the index arithmetic, plus the absence of all nine files from both installs |
| **D35** | **Both sample banks reserve a slot for a file that has never existed.** Slot 1 of each is `null.wav`, which is in neither the Windows install nor the DOS one; the bank loader takes a count and the slot is how the original spells a hole in a fixed-size table. | [V] on both installs |
| **D31** | **81 % of the game's audio exists to satisfy a test whose answer is fixed.** `FUN_004AEF7E` opens `pumkin.wav` (320 MB across two byte-identical copies), measures it against 151,000,000 and closes it. `DAT_005C9A74` is set to 1 before the test, set to 1 again in both success branches, and never set to any other value anywhere; its three readers ask `(flag < 1) \|\| (2 < flag)`, which cannot be true. | [V] |
| **B77** | **The DirectDraw re-acquisition path cannot run, and it is the path that would have handled the crash already on file.** `g_displayLost` (`0x004E65D0`) has four references in the whole decompiled corpus: two readers and two writers, and both writers write zero — `App_OnPaused` and `App_OnResumed` alike. Nothing ever sets it. `App_WndProc`'s `WM_ACTIVATEAPP` arm `if (g_displayLost && g_windowActive)` is unreachable. `docs/symbols.md` recorded a crash with `g_ddPrimary` NULL when the window was deactivated during startup under DxWnd. | **[V]** by exhaustion over all 2,452 decompiled functions. **[I]** that a missing `= 1` is the whole of it. |
| **B78** | **The dirty rectangle is accumulated and never read, and its bottom-edge clamp is wrong.** `Gfx_MarkDirty` (`0x00452306`) grows a box in `g_dirtyLeft`/`Top`/`Right`/`Bottom`; those four addresses have **five references each in the whole corpus** and every one is inside `Gfx_MarkDirty` or `Gfx_Present`'s reset. Nothing turns the box into a blit rectangle — `Gfx_Present` always blits the whole frame — so fourteen wrappers spend their time maintaining state with no consumer. The vestigiality hides a plain copy-paste defect in the same function: the bottom clamp reads `if (0x27F < g_dirtyBottom) g_dirtyBottom = 0x1DF;` — the **right edge's** bound with the **bottom edge's** value, so a bottom between 480 and 639 passes through unclamped. Harmless only because nobody reads it. Not reproduced: our renderer has no dirty box. | **[V]** on both — the reference counts are exhaustive and the mismatched constants are in one statement. |
| **D41** | **A besieged castle carries no mark at the far zoom, and the call that would draw one is made.** `Sprite_TopIt`'s castle arm calls `FUN_00407F82(seasonsLeft, 8, -0x38)` at `g_mapZoom == 0` and `FUN_00407F82(seasonsLeft, 2, -0x28)` at `g_mapZoom == 2` — and the whole body of `FUN_00407F82` is inside `if (g_mapZoom == 0)`, so the second call returns having drawn nothing. The offsets for a picture that cannot appear were computed and shipped. Harmless, and **reproduced**: `Zoom::besieger_at` carries the far pair and `campaign::besieger_marker` returns `None` for any zoom but `NEAR`, asserted by `crates/l2-game/tests/screens_map/main.rs` `a_besieged_castle_carries_the_besiegers_mark_and_his_seasons_left`. | **[V]** on the guard, from the shipped bytes, not the decompiler: `0x00407F8C` is `83 3D 18CB5700 00` (`cmp dword [g_mapZoom], 0`), `0F 84 05 00 00 00` (`je +5` → the body at `0x00407F97`) and `E9 07 02 00 00` (`jmp` → the epilogue at `0x0040819E`). The call sites are the only two in the image. |
| **D36** | **`L2.eng` 163/4 — *"This lesser castle will reduce the tax collected in the county."* — describes something no code path can produce.** `castleType` has two writers in the whole binary: `g_startCastle` at new-game, and `Castle_Order`, whose OK guard sends message `0x122` and returns whenever the type picked is below the one standing. Nothing lowers it, and a siege lowers `+0x1F9` instead. **Bounded claim:** what is verified is that the two writers cannot lower it. Which of group 163's indices message `0xA3` renders was not traced, so "unreachable" is a reading of the writers and not of the renderer. | bounded claim |

---

# 6. The mechanism — what switching these off would take

> **Built, as of `docs/decisions.md` C62.** This section was written as material for a
> decision and the decision has been taken; it is kept as the *argument*, because the
> What matters is what a later reader needs to change the answer.
> shipped, and where it differs from the recommendation below:
>
> | | recommended here | built |
> |---|---|---|
> | home | `Options` | `Options::quirks` for a **behavioural** quirk; `Assets` for a **presentation** one — §6.3a, which §6.3 did not anticipate |
> | shape | *"a struct of named `bool`s, or a bitfield"* | a `u64` bitfield, `l2_net::Quirks`, with the sense **inverted** so that faithful is zero |
> | version bumps | paid once. A new quirk sets a bit that was already written as zero. |
> | default | faithful | faithful until C444; now every plain bug is fixed, and the ones that change play are not |
> | scope | *"roughly a dozen worth exposing"* | fourteen wired |
>
> **The switch list is generated from this document**, not written beside it:
> `crates/l2-testkit/tests/quirks_catalogue/main.rs` reads §2 and both switch lists as text and
> fails if they disagree — including if a quirk is filed in the wrong home, which §6.3a's
> price asymmetry makes the likely drift. §2 is now load-bearing: **adding an entry here
> turns the suite red until somebody says what its switch is.**

**The argument, as it was written.** The owner said *"make a call later"*; this was the
material for that call.

## 6.1 What is already switchable through the ruleset: one entry

**D1, the score gold bracket, and only D1.** The stock ruleset carries the three thresholds as
data with the *shipped* behaviour encoded in the points
(`crates/l2-mods/rulesets/core/rules/kingdom.toml`):

```toml
[[kingdom.score.gold_bracket]]
at_least = 10001
points   = 50
[[kingdom.score.gold_bracket]]
at_least = 5001
points   = 50
[[kingdom.score.gold_bracket]]
at_least = 2001
points   = 50
[[kingdom.score.gold_bracket]]
at_least = 0
points   = 0
```

`Tables::score_gold_bracket` walks it **richest-first**, so all-50 reproduces the original's
smallest-first behaviour exactly, and a ruleset that wants the ladder the designers wrote
changes **two numbers** — `points = 100` and `points = 200` on the top two rows.

The bug was not the pattern.
made switchable by adding a flag. It was made switchable by choosing a data *shape* that can
express both answers — a richest-first ladder — and then filling it with numbers that
reproduce the defect. The switch costs nothing at run time, nothing in the save format, and
nothing in the netcode.

**It generalises only where the bug is a number.** Where the bug is control flow — a branch
order, a wrong variable, a missing `break`, a byte width — no value of any table changes the
answer.

## 6.2 What the ruleset can and cannot express today

| | |
|---|---|
| **Namespaces** | `unit.<id>.*`, `kingdom.*` (21 sub-tables), and `troop.*` / `difficulty.*` / `battle.*`, which load but are not yet wired into the simulation. The registry is the three loader functions, which name every path as a string literal |
| **Vocabulary** | integers, fixed-length integer arrays, and arrays-of-tables with a **fixed row count**. Nothing else. Floats parse and are reported unusable |
| **Ranges** | every scalar is range-checked and **refused, not clamped** |
| **Ladders** | row counts pinned by `expect_rows`. The one exception is the AI tax ladders, which accept 1 … 8 rows and repeat the last to fill 8 — a convenience for omission, not extensibility |
| **Ordering** | not expressible. Named rows carry an `index` checked against their slot; ladder walk order is a Rust `for` loop |
| **Booleans** | **effectively none.** One key exists in the whole vocabulary (`unit.<id>.siege_engine`) and it is near-inert. `kingdom.toml` and `units.toml` contain no boolean at all |
| **Options** | `l2-mods` has no knowledge of `l2_kingdom::Options`. Options arrive from a scenario or save |

Against that vocabulary:

| entry | data today? | why |
|---|---|---|
| **D1** gold bracket | **yes** (§6.1) | the ladder shape can express both answers |
| **B1** harvest weather | no | `harvest_factor` is a Rust `match`, and the bug is *which variable* the band multiplies |
| **B2** event deck | no | `EVENT_DECK` and `EVENT_DECK_SLOTS` are Rust `const`s; the only event keys are `population_cap_pct` and `first_year` |
| **B4** empire tax `i8` | no | the bug is a **type**, not a value |
| **B27 / D8 / D9** AI ladders | no | literal `if`/`else if` chains in `ai_farm.rs`; in B27's case the *order* is the bug |
| **B5, B36, B37** pathfinder | no | `l2-sim` has no rules seam at all beyond `TroopTable` |
| everything else | no | control flow or Rust literals |

**One entry of about ninety is switchable by data today, and it is switchable because somebody
chose the shape deliberately.** Everything else needs a behavioural flag.

## 6.3 Where a behavioural flag would have to live

Two candidate homes, with very different costs.

**`Tables` (the ruleset) — the expensive one.** `ruleset_fingerprint(tables)` is hashed into
the save header and `decode` **refuses** any save whose supplied `Tables` hashes differently
(`LoadError::RulesetMismatch`). Adding a field therefore invalidates every existing save,
needs an entry in `impl Encode for Tables` and in `kingdom::render_toml`, and needs the
shipped `.toml` regenerated. It also frames a quirk as a *rule*, which it is not.

**`Options` (the game settings) — the right one.** `Options` already holds `difficulty`,
`advanced_farming`, `armies_eat` and `fight_humans_only_byte`; it is already in the save body
and in the lockstep state; and it is already **exactly the shape the original uses for this**
(§6.4). Cost: one `save::VERSION` bump.

**Recommendation: `Options`, and add the whole set at once.** Each new field is another
version bump, so a quirk set introduced one flag at a time costs one save-format version per
bug. Introduce a single `Quirks` value — a struct of named `bool`s, or a bitfield with a
documented assignment and room to grow — and pay the bump once.

Three constraints, none optional:

1. **It must reach the simulation as a value**, never as a global and never as a file read
   inside `l2-sim` / `l2-kingdom` (`netcode.md` D-12).
2. **It must be agreed in the lobby and stamped into replays.** A quirk that changes the
   simulation and is not agreed before the first tick is a desync, and a replay recorded under
   one setting does not reproduce under the other. Every peer takes the host's set from the
   roster and `Start` (#300, `netcode.md` D-12); a replay holds that `Start`.
3. **`decisions.md` C12 applies**: no quirk may be described as taking effect unless a
   simulation test reads a different answer with it flipped. Much of §2 currently has a test
   that asserts the *buggy* answer; each of those becomes a pair.

`l2-mods` could reasonably own the **defaults** for the quirk set — a `kingdom.quirks.*`
boolean table feeding `Options::default()`, which would also be the first real use of a
boolean in the ruleset. The authoritative value still has to travel in the save and the
host's roster.

## 6.3a Presentation quirks are a second set, and they do not go on `Options`

**§6.3's argument is about quirks that change a rule.** All three of its constraints follow
from that — reach the simulation as a value, be agreed in the lobby, be stamped into
replays — and all three are the reason a behavioural quirk costs a `save::VERSION` bump.

**None of them applies to a defect you can only see.** B64 is a text shadow colour. It cannot
change a turn, so it must not be in the state that decides one: `netcode.md` D-12 says display
state does not reach the simulation.
the expensive one. Two players running with different values compute identical turns, and a
save that recorded the setting would be recording the reader's preferences in the world.

So there are two sets and they live in different places:

| | where | cost of a new flag | example |
|---|---|---|---|
| **behavioural** | `Options`, in the save body and the lockstep state | one `save::VERSION` bump, a roster field, a replay stamp | B63's screen stack |
| **presentation** | `l2_game::game::Quirks`, on `Assets` | one `bool` | B64's emboss |

The test that tells them apart is the one §6.3 already implies: **if flipping it can change a
number in a saved game, it is behavioural.** If it can only change which pixels are painted
from the same numbers, it is presentation. A flag that is hard to classify is a flag that is
doing two things.

One exception: B387 (C456) changes which options the next campaign map starts with and is filed as presentation. No
campaign is a network game, and the options it picks are in the save, so neither needs to know the switch.

`l2-mods` can reasonably own the defaults for either set. The authoritative value for a
behavioural quirk still has to travel in the save and the host's roster; a presentation quirk has
nowhere to travel to.

## 6.4 A coherent option group — and the game's own precedent for one

**The original ships four behaviour switches on one panel, and a player has confirmed using
three of them.**

> **Corrected: four, not three.** This paragraph said *"three behaviour switches"* and named
> `g_optAdvancedFarming`, `g_optArmiesEat` and `g_optExploration` as *"`L2.eng` group 50
> indices 1 … 3"*. **Group 50 has five strings** — a heading and four rows — and
> `g_advancedOptWidgets` (`0x004DDC10`) holds **four** 24-byte widget records whose callbacks
> are `Opt_ToggleAdvancedFarming`, `Opt_ToggleArmyForaging`, `Opt_ToggleExploration` and
> `Opt_ToggleFightHumansOnly`. Index 4 is *"Fight humans only?"*, it is on the same panel, and
> it changes a rule: `FUN_004A6A30` auto-resolves a battle the local player is not in when
> `g_optFightHumansOnly` (`0x0053F284`) is 0. **[V]** on both counts — the string count out of
> `L2.eng` and the record count out of `.data`. `crates/l2-game/src/screens/options/mod.rs` draws
Nothing turned on the number; it was wrong.
> been discussing that fourth option's *save* behaviour for weeks without either half noticing
> the other.

They are `g_optAdvancedFarming`, `g_optArmiesEat`, `g_optExploration` and
`g_optFightHumansOnly` — `L2.eng` group 50 indices 1 … 4, toggled by `Opt_ToggleExploration`
(`0x00434693`) and its siblings. They change *rules*, not presentation:

* **Advanced Farming** turns on weather, fertility and crop rotation — S1 above, and *"fallow
  fields"* in the player's own words;
* **Foraging** (`g_optArmiesEat`) decides whether armies eat county stores at all, and
  `Readme.txt` states the consequence in the authors' words: *"Armies in castles forage for
  themselves, and therefore do not eat from county stores. When foraging is on, building large
  castles and keeping your army inside is an effective way of avoiding starvation problems."*
* **Exploration** is fog of war, and the game specifies it itself in `L2.eng` group 218 index
  3: *"When Exploration is turned on, the world outside your county is blacked out. It is
  gradually revealed as your armies move through and conquer new counties."*

So **an options page that changes simulation rules is idiomatic to this game**, not an
That is the strongest evidence for the group.
taste. (Exploration was for a long time imported from the save, drawn on the setup screen,
and implemented nowhere. It is built now — `l2_kingdom::explore`, and
[`mechanics.md`](mechanics.md) says what it hides and what lifts it.)

**The shape.** One group, on the advanced-options page beside the original's own three, with a
single control that sets all of them and per-entry overrides underneath:

* **Faithful** — every quirk on. What the original does. The default until C444.
* **Fixed** — every *behavioural* quirk off.
* per-entry, for the ones that visibly change play.

**Not everything in §2 belongs in the group**, and saying so now is most of this section's
value:

* **The pathfinder (B5, B36, B37, B38) should not be exposed per-entry.** B5 makes a search's
  result depend on what ran before it, so a per-search toggle is meaningless; and any of them
  invalidates every recorded battle replay. If exposed at all, one all-or-nothing switch,
  clearly marked as changing every path in every battle.
* **B56, the sync digest, is catalogue-only, and the project rule already answers it.**
  `CLAUDE.md`: *"Networking is the one place the original is not the authority… the original's
  multiplayer sync is the reason for the rewrite — it is the defect being replaced, not a
  model."* So the answer is *don't reproduce this one*, and it is not even a judgement call:
  reproducing a defect in the mechanism that **detects** divergence buys nothing a player can
  see and costs the ability to find real desyncs. Note the same rule quietly settles N9, the
  per-run DirectPlay GUID, for the same reason.
* **The invisible ones stay off the menu** — B23's 1000 sentinel has no observable effect at
  all, B21, B22, B49 and B55 likewise. They belong in the model, not in a settings page.

That leaves a group of roughly a dozen worth exposing, all of them things a player could
notice: **B1** harvest weather, **B2** the event deck's parity, **B3** the weapon slot,
**B4** the empire tax byte, **B10**/**B11** ale, **B13** the levy
slider, **B14** the free wage bill, **B27** the AI ration ladder, **B25**/**B26** the AI's
castle ladder, **B42**/**B43** the merchant and mercenary walks, **B51**–**B54** the victory
oddities.

**Always fixed in a network game** (`Quirk::fixed_online`): B4, B8, B10, B14, B51, B52, B53, B109, B274, B279, B295 and B381. The luck of the start (B2, B3) and
the AI's own bugs stay the host's choice.

## 6.5 The default: faithful, and here is the argument

The instinct is right.
instinct.

1. **It is the project's premise, and the premise is load-bearing, not sentimental.**
   `CLAUDE.md`: *"Two of our own implementations agreeing proves only that we ported our own
   misunderstanding faithfully."* The original is the oracle. If the default diverges, every
   differential test against a running `Lords2.exe` has to know which mode it is in, and the
   cheapest oracle we have gets more expensive to use. Fidelity-by-default keeps the default
   configuration the one we can *check*.

2. **The bugs are load-bearing on balance, and nobody has measured by how much.** B4 can flip
   the sign of a large empire's tax happiness. B1 multiplies a harvest by 1.5 regardless of
   labour. B2 halves the number of counties that see events. B14 makes an insolvent realm's
   wage bill free. Fixing all of these at once produces a game nobody has ever balanced, and
   calling that the default means shipping an untested balance as the reference.

3. **Determinism makes the default a wire format, not a preference.** Saves, replays and
   lockstep peers all have to agree on the quirk set, so whatever the default is becomes the
   value the vast majority of saves and replays are recorded under. Choosing the
   *reproducible* value is worth more than choosing the *nicer* one, and it can be changed
   later at the cost of one version bump — whereas a corpus of saves recorded under a "fixed"
   default is permanent.

4. **The counter-argument, stated honestly.** Some of these are not interesting defects, just
   annoying: B13's lying levy slider is an interface fault
   nobody has ever enjoyed, and a new player meeting them will file bugs against us. The honest
   answer is that the group exists so they can be turned off in one click, and that
   the *documented* default is worth more than the *pleasant* one. If any entry is ever
   promoted to fixed-by-default it should be one of those two, individually, and with a
   correction number.

**And three things to settle regardless of the decision.** §3's N1, N2 and N3 are already
inconsistent with faithful-by-default: we clamp `dryness` where the original wraps, we clamp
`army_happiness_cost` where the original hands out a free army, and `local_modifier` is a stub
that will silently "fix" a mistyped `case 3` the moment anybody traces it. Each has its
reasoning in a code comment and nowhere else. Under faithful-by-default each should either be
reproduced, or recorded as a deliberate exception with a number. Leaving them undeclared is the
worst of the three options.

---

# 7. What is deliberately not here

**Our own bugs.** `decisions.md`'s numbered corrections are mistakes *we* made and fixed —
misread formats, wrong summaries, claims retracted. They are not content, they are not
switchable, and mixing them in would destroy the only distinction this document is for. C31
and C33 appear above as **citations for evidence**, not as entries.

**Missing features.** A rule we have not implemented is a 🕳 in
[`mechanics.md`](mechanics.md), not a bug here. Exploration was the example for a long
time — the game read the setting, showed the player the switch, and our engine ignored it —
until it was built.

**Third-party bugs.** The `smacker` crate's failure on `Pill_brn.smk` is a bug in a
dependency, not in `Lords2.exe`.

**Divergences we chose.** Where we knowingly differ — the save-load scroll clamp
(*"reproducing an off-by-fifteen in a list of our own files would be superstition, not
fidelity"*), our own checksum, `Pcg32` in place of the two LFSRs — the reason belongs at the
code and in `decisions.md`. §3's N1, N2 and N3 have neither and should.

### B82 — `L2.eng` 37/1, *"Before"*, is drawn by nothing

The Battle Master ratings screen has three rows per player. Two are labelled — 37/2
*"Killed"* at the second row's y and 37/3 *"Kills"* at the third's — and the **first row has
no label**, although the string for it sits in the file directly above them.

Every group-37 access in the binary was enumerated: eight, all in
`Screen_BattleMasterRatings` and `Screen_BattleMasterRank`, and **none uses index 1**. So
unless `score1.pl8` paints the word into the background image, the top row of both blocks is
a row of numbers with nothing saying what they are.

Not reproduced *as a fix*: we draw what the painter draws, which is nothing, and
`ratings::BEFORE` names the string so the next reader does not go hunting for the draw call.
`shell.rs`'s eng test asserts the string exists, which is the other half of the claim.

### B83 — `L2.eng` 70/1, *"Arms"*, is drawn by nothing either

The same shape on the court screen. Group 70 is *"Gold, Arms, Iron, Stone, Wood"* and the
painter draws Gold, Iron, Stone and Wood as labelled rows. The six weapon stocks below them
are drawn as **icons with numbers under them and no heading**, and index 1 is never passed to
anything. `court::ARMS` names it.

### B91 — one network command handler schedules against the *local* clock

`NetCmd_Read_61` (`0x00446D4E`), the read half of network command `0x61`, unpacks the
sender's due tick into `DAT_00542CC0` as its ninety-six siblings do.
passes `DAT_00553E70` to `NetJournal_Schedule` instead of it.

```c
Mem_CopyBytes(0x512f9c, 0x542cc0, 3);              /* the RECEIVED due tick   */
...
NetJournal_Schedule(0x2e, DAT_00553e70, ...);      /* the LOCALLY SENT one    */
```

`DAT_00553E70` is written only by the **write** halves, so on a receiving peer it holds
whatever tick the last command *this* machine sent was scheduled for — or zero if it has
sent none. Every other read half in the table passes `DAT_00542CC0`. It is a one-token
copy-paste slip and it is the only one of its kind in 97 pairs, which is what identifies
it as a slip, not a design.

**Two reasons the blast radius is small, and both are worth stating instead of leaving
the entry sounding worse than it is.** No literal `Net_SendCommand(0x61, …)` call site
exists anywhere in the binary, so the opcode may be unreachable in the shipped build; and
deferred action `0x2E`, the one it schedules, is an eleven-byte empty stub. The observable
effect is therefore a journal slot armed for the wrong tick and then retired doing nothing
— unless something reaches the opcode through a computed argument, which was not searched
for.

**We do not reproduce it.** Our command layer has one arrival discipline and no second
tick to confuse it with; `docs/netcode.md` §*The original's command layer* says why.

### B93 — the tile panel's one widget survives the tile that gave it a count

`Screen_FrameInput`'s `0x04` arm runs `FUN_00438A91`, which is exactly one statement:

```c
Widget_Test(8, 0x20, &g_tilePanelWidgets, DAT_00568474);
```

The **count is a runtime global**, and the only thing in the binary that writes it is
`TileInfo_DrawCastle` (`0x0041DA2F`), on its first line:

```c
DAT_00568474 = (uint)(g_counties[g_pickedTileCounty].garrisonUnit != 0);
```

`TileInfo_DrawCastle` runs only for a **castle tile**. Every other tile takes a different
branch of `TileInfo_Draw` and writes nothing, so the count keeps whatever the last castle
panel left in it — and the panel is repainted from `Screen_Draw` every frame, so the value
is as durable as the session.

So: right-click a castle with a garrison in it (the count becomes 1), close the panel,
right-click a *field*, and the *"View these troops?"* widget is still hit-tested at
(344, 414) with nothing drawn there. `FUN_00438ACC` then sets
`g_pickedTileUnit = g_counties[g_pickedTileCounty].garrisonUnit` for **the field's** county
and repaints — so an invisible 24 × 24 box on the field panel flips it to that county's
garrison, or to unit 0 if it has none.

**`[I]`, and the inference is narrow.** The two writes and the one read were enumerated and
what has not been established is whether `Widget_Test` refuses a record.
`Widget_Draw` has not touched this frame — the record carries a state byte at `+0x0C` and a
press timer at `+0x0D`, and neither's lifecycle was read. That is the one thing that would
make this unreachable, and it is a twenty-minute read for whoever needs the answer.

**Not reproduced.** Ours offers the widget only when the panel's own tile is a castle whose
county holds a garrison, because our count is a function of the target, not a global
left over from a previous paint. Reproducing it would mean modelling the leftover, which is
a global we do not have and a switch nobody has asked for.

### B95 — The message ring's slot clear ignores the slot it is given

`FUN_00472B40` (`0x00472B40`) takes a ring index and clears one 24-byte record. It uses the
index for **one** of the seven fields:

```c
void __cdecl FUN_00472b40(int param_1) {
  *(undefined4 *)(&g_messageQueue + 8 + param_1 * 0x18) = 0;              /* group   */
  *(undefined4 *)(&g_messageQueue + 0xC + g_messageQueueTail * 0x18) = 0; /* variant */
  *(undefined4 *)(&g_messageQueue + 0x14 + g_messageQueueTail * 0x18) = 0;/* payload */
  (&g_messageQueue)[0x12 + g_messageQueueTail * 0x18] = 0;                /* county  */
  (&g_messageQueue)[0x13 + g_messageQueueTail * 0x18] = 0;                /* spare   */
  (&g_messageQueue)[0x11 + g_messageQueueTail * 0x18] = 0;                /* category*/
  *(undefined4 *)(&g_messageQueue + 4 + g_messageQueueTail * 0x18) = 0;   /* from    */
}
```

Six of the seven clear `g_messageQueueTail`'s slot whatever they were asked for. It has two
it is harmless in both.

* `Msg_Pump` passes `g_messageQueueTail` itself, so the argument and the global agree and the
  clear is correct.
* `Msg_Reset` sets `g_messageQueueTail = 0` and then loops `i` from 0 to 49. The group field
  is therefore cleared in every slot — and `group == 0` *is* the emptiness test `Msg_Pump`
  makes — while the other six are cleared fifty times in slot 0. Every slot ends up empty; a
  few of them keep a stale sender and county that nothing will ever read, because the next
  `Msg_Enqueue` overwrites all 24 bytes with a `memcpy`.

**Not reproduced, and not reproducible.** `MessageQueue::reset` writes a fresh ring. There is
no observable difference to preserve: the defect's entire effect is a value in a field the
emptiness test does not consult, in a slot the next write replaces wholesale. Recorded
because the *next* reader of that function will see the mismatched indices and have to work
out whether it matters, and this is the answer.

### B96 — five of the ration panel's twelve strings are drawn by nothing

`L2.eng` group 87 is the ration panel's vocabulary and has **exactly one consumer in the whole
binary**: `Panel_Ration` (`0x00411B72`). Every access was enumerated — seven `Eng_DrawString`
and `Ui_DrawCentred` calls, indices 0, 1, 2, 3, 4, 5 and 8 — and **five indices are never
passed to anything**:

| index | string |
|---:|---|
| 6 | *"Feeds"* |
| 7 | *"Feeds"* |
| 9 | *"growing"* |
| 10 | *"harvested"* |
| 11 | *"planted"* |

6 and 7 are the same word twice, which is the shape the file uses for a singular/plural pair
(`Ui_DrawUnitNoun` picks between two adjacent indices on the count) — so they look like the
label for the Fed row's numbers, *"n Feeds"*, that the panel ends up not drawing. 9, 10 and 11
are field states and belong to a crop readout this panel does not have; the three words appear
nowhere else in the group and the group has nowhere else to be.

**Third and fourth of this shape**, after B82 (`37/1` *"Before"*) and B83 (`70/1` *"Arms"*),
and the first where the dead strings outnumber a whole row of the panel, not one label.

Not reproduced *as a fix*: we draw what the painter draws. `screens/county.rs`'s `mod g87`
names all twelve indices so the next reader does not go hunting for the draw call.
### B103 — a growth season parks its newborns in Idle, and the next click hires them

A player: *"it shows idle and +8 cows, then I click the slider towards industry, then
suddenly +12 cows, should be less since I moved toward industry instead of farming."*

He is right that it makes no sense and wrong that it is ours. Three facts, and the quirk is
their product:

* `Herd_LabourEstimate` (`0x0044DD4D`) searches `workers = 0 … population`, so on a county
  whose herd would keep repaying milkmaids past its own headcount — the argmax runs to about
  six a head — **the cattle ceiling is the population**, and it rises whenever the
  population does.
* `Season_Advance`'s order is `[V]` (`docs/kingdom.md` §3.4): `Population_UpdateAll`, …,
  `Labour_AllocateAll`, `History_Record`, `Panels_RefreshAll` — and
  `County_RefreshEstimates` is the **middle statement of `Panels_RefreshAll`**, so the
  ceilings are refreshed *after* the last allocation of the season.
* `Labour_Allocate` (`0x0044F6E7`) fills each job to its ceiling and drops the remainder into
  Idle townsfolk, and the farm pool's leftovers never reach the industry jobs.

So the second allocation — the one the call list annotates *"again, now the newborns are
counted"* — deals the new people against **last season's** cattle ceiling and sends them
home. Measured on the player's save: across `Panels_RefreshAll` the ceiling goes 305 → 344
with the labour left at 305, and the county rests with 53 idle. Then **any** later
`Labour_Allocate` hires them, and the slider is one of its callers
(`Labour_SetIndustryShare`, `0x0043933B`). Dragging towards industry moved 15 people to wood
and 33 *more* onto the cattle, so the forecast went up.

**Reproduced**, and the switch is not cheap. Suppressing it means either refreshing the
estimates before the second `Labour_AllocateAll` — a pass the original does not run there,
which moves every county's allocation and therefore the lockstep digest on every season — or
bounding the cattle ceiling by something other than the population, which is a different
`Herd_LabourEstimate`. Neither is a flag on a row; both are a different economy. The number
the player is shown is the original's in both states, before the click and after it.

`l2_kingdom::Kingdom::set_industry_share` carries the pointer, since that is where a reader
arrives from. `docs/decisions.md` C187 separates this from the *other* cattle
report it arrived with, which was ours.
