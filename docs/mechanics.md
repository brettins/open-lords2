# Game mechanics — what is mapped, and what is not

> **Looking for how the game works?**
> That is [`rules.md`](rules.md) — the same mechanics in plain language
> numbers. This document is the *inventory*: what has been looked at, and what has not.
>
> **A mechanic that looks wrong is often the original being wrong**, and we reproduce it on
> purpose. [`bugs.md`](bugs.md) is the catalogue of those, separated from our own corrections
> and from the original's dead code — check it before ticking anything ⚠️ wrong.

**This document exists to be read by someone who has played the game**, so that they can
point at what is missing. That is a check nothing else here can perform: you cannot grep for
an absence, and every other document in `docs/` describes what we found
failed to look for.

Two mechanics were added to this project in a single conversation because a player mentioned
them in passing — cattle needing peasants to tend them, and herd crowding in four bands.
Neither was in any document. Both are real, both are traced to the instruction stream, and
both are now implemented and checked against the England turn-one fixture (`docs/kingdom.md` §13).

## The game states its own rules in three places, and we had read one

Before adding to this inventory, check whether the game already answers the question. Three
shipped files are the game speaking English about itself, and they are **oracles in the same
sense `Lords2.exe` is** — evidence, not prior art.

| | what it is | why it matters |
|---|---|---|
| `L2.eng` | every string the game draws, in 318 groups | a function that draws group *N* is a function about whatever group *N* is about — `docs/method.md` §7.2 |
| **`Readme.txt`** | **the v1.03 patch's rules errata, with manual page references** | **the game correcting its own manual, and it post-dates the manual** |
| the printed manual | the rules as intended | wrong twice, and superseded by `Readme.txt` wherever they disagree — C8, C10 |

**`Readme.txt` had not been read by anyone on this project until today**, and it is 192
34: lines. It confirms or extends, in the game's own words: herd overcrowding's **four** states
35: and their names; the ale **1:10** ratio and the +1…+5 happiness ladder; that **multiple
fields reclaim at once**, a field taking at least four seasons and taking its full worker
requirement before any labour spills to the next; that **blacksmiths share one global
resource pool** divided by how many are switched on; that castle construction **cannot be
given labour until every material has been delivered**, and that turning it off is how you
choose which castle gets materials first; that castle garrisons **forage for themselves** and
so do not eat county stores; and that armies may be **split three different ways**, including
below 50 men when splitting *into* a castle.

Several of those are mechanics this tree has traced from the instruction stream and several
45: are not implemented at all. Where it and the manual disagree, `Readme.txt` is later and
wins. Treat a claim it makes as **[V]**-adjacent: it is a statement by the authors about the
shipped build, not a recollection.

Legend:

| | meaning |
|---|---|
| **✅ done** | traced in the binary *and* implemented, with tests |
| **📖 traced** | understood and written down, not implemented |
| **⚠️ wrong** | implemented, and known to disagree with the original |
| **🕳 gap** | we know it exists and have not done it |
| **❓ unknown** | nobody has looked |

---

## The kingdom — the turn-based half

### Money and taxes
- ✅ Tax rate per county, collection, treasury
- ✅ **Tax's effect on happiness — fixed.** It is two separate fields: `+0x0F` is
  66: `5 − rate` and the "Other counties" term `+0x16` is a lookup in `g_taxHappinessOther`,
  now transcribed as `TAX_HAPPINESS_OTHER`. We computed `min(5 − rate, 0)` for both, which
  agrees with the table at six rates out of 51 — one of them rate 0, which is every rate in
  the one save we test.
- ✅ Tax ceiling is **50**, and it lives in `l2-kingdom` beside the table whose length
  fixes it (was wrongly 100, and was in the application crate)
- ✅ **Merchant buying and selling, 14 goods with prices.** `Merchant_Trade` (`0x004284CE`)
  is the only thing that moves a good: positive quantity buys, negative sells, no partial
  fills, and an unowned county trades out of a purse of its own at `+0x1F4`. Which good goes
  where, and what that says about the armoury and about sheep, is `docs/kingdom.md` §7.6.
  `crates/l2-kingdom/src/trade/mod.rs` is the rule and `crates/l2-game/src/screens/merchant/mod.rs`
  the two screens; a player reaches it by clicking a merchant standing in a county he owns.

  **[V] The price is the base table plus the clicked merchant's own morale as a percentage
  of it**, floored at one crown, and ale is exempt. Every merchant the game creates carries
  morale 100 and nothing ever changes it, so the buy price is exactly twice the sell price —
  82: which is the manual's *"30/60"* and the guides' doubled table, both. **A merchant's stock
  is infinite**: the fifteen-entry table at `0x004D8950` that looks like one is read by
  84: nothing, and the live stall's per-good counter is zeroed once and never written.
  `docs/kingdom.md` §7.6, `docs/decisions.md` C54.

  **Not reproduced, and named:** `County_EnsurePasture` (`0x0046921D`), the tail call that
  turns a fallow — or failing that a grain — field into pasture when cattle are bought into
  a county that has none. It walks a per-county round-robin cursor at `+0x15A` we do not
  model.
- 📖 Wages: traced, and now joined to the army records that pay them — `docs/armies.md` §6.4
- 📖 **Bankruptcy: six seasons, not five stages.** Named end to end and pinned to the
  messages that announce each rung — `docs/kingdom.md` §7.7. Still never exercised.

### Food and farming
- ✅ Grain: sowing (which debits the store for seed), growing, harvest, four-season cycle
- ✅ Ration levels: none / quarter / half / normal / double / triple, and their happiness cost
- ✅ Dairy feeds five people a head; cattle are slaughtered to make up the shortfall
- ✅ Field types: fallow, grain, pasture — and reclamation
100: - ✅ Fertility, and the *Advanced Farming* option that changes how it works
101: - ✅ Weather: six kinds, and their effect on sowing, growth, harvest and the herd
- ✅ **Cattle tending.** Three labourers per head is full staffing; below it the shortfall
  is added to the death rate, and a county with no pasture at all loses half its herd. Our
  herds no longer survive unattended, and all fifty-six of the save's own herd forecasts
  reproduce.
- ✅ Herd crowding, `herd / fieldsCattle`, four bands, stored and fed back into births and
  deaths
108: - ✅ **Ale.** Bought at the merchant, and the merchant screen exists now.

**[V]** `Merchant_Trade` hands `Ale_Apply`
  111: (`0x00428C42`) the **crowns spent** and the happiness lands immediately; ale has no county
  field and no production. The ladder is one point per tenth of the population's worth of
  crowns, capped at five, then capped again at `5 − aleHappinessGiven`. `Ale_PreviewGain`
  (`0x00435673`) is the same ladder copied out for the panel, which matters for modding:
  **two places, not one.** `docs/kingdom.md` §7.6.

  **Corrected: the allowance is per season.** This entry said *"nothing resets that byte, so
  five points is a county's lifetime allowance"*. `Happiness_UpdateAll` (`0x0044BAEA`) zeroes
  `+0x219` every season, one line above the `shownAle` reset this document already described
  — and `Readme.txt`'s *"Ale Limitations"* says the benefit is per season in English. The
  errata also says *"+3 happiness per purchase"* and this binary's ladder caps at **5**; both
are recorded. `docs/decisions.md` C53.

  **[V] Ale is base game, not the expansion.** A player doubted it was ever in the shipped
  product. `L2.eng` in the stock GOG install settles it: group 68 index 19 is the merchant
  tooltip *"Buy ale for your county, as a gift for its people."*, group 85 index 6 is the
  happiness line *"From ale"*, group 6 index 4 is the goods entry, group 62 has the ration
  readout *"No Ale quaffed"* / *"Barrels swilled."*, and group 295 lists it among what a
  129: merchant sells. It is easy to miss in play — one line on a breakdown panel — but it ships.
130: - 📖 **Sheep, and the food priority order** — both found on the ration screen (`L2.eng`
  group 62) while checking the above. **Both are now traced, and group 62 is the answer to
  both:**

  > **[V] The shipped ration panel is group 87, and it has three foods.** `Panel_Ration`
  > (`0x00411B72`) draws dairy, grain and cattle out of county `+0x16C`, `+0x170` and
> `+0x174`.
  137: > priority array in it — dairy is unconditional and the rest is one percentage. **That is
> the evidence**, and it is about code and record layout.
  >
  > **[I] Group 62 is corroboration, and weaker than it first looked.** Every string quoted
  > below — *"swap its priority"*, *"Sheep feed"*, *"Barrels swilled."*, *"Dairy produce
  > feeds"* — occurs in group 62 and nowhere else in `L2.eng`, and no literal anywhere in
  > the corpus passes 62 to any of the six primitives that take a group. But **135 of the
  > 317 groups are unreached by a literal**, and some of those are certainly live: 94…98 are
  145: > the army names, and the event and help texts are indexed by a computed id through the
  > 70 call sites whose group argument is a variable. So "nothing references group 62" is
  > one fact in a set of 135, not a proof of death. It is consistent with a cut screen; it
  > does not establish one on its own.
  >
  > *This paragraph was first written the other way round, claiming the silence as the
  > finding. Re-deriving it without `anchor.js` — after the `litNum` escape bug — produced
  > the denominator that made the claim ordinary. The conclusion survives because it never
> rested on the strings.*

  - **Sheep and wool look like a cut subsystem.** The evidence, all `[V]`:
    - They have names — `L2.eng` group 6 lists all fourteen goods, and 3 is *"Sheep"*,
      5 is *"Wool"*.
    - They have ration-screen text: *"No sheep eaten."*, *"Sheep feed"*, *"Sheep will
      remain."* — sheep are eaten like cattle.
    - **They are the only two goods priced zero** in the merchant table, and in this
binary's idiom a zero is *"not offered"* — the same convention
      that stops the Baron building a royal castle.
- There are nine peasant jobs.
    - Group 68 gives ale its own merchant tooltip and gives sheep none.
    - Two people who have played the game do not remember them.
    - **`Merchant_Trade` has no branch for good 3 or good 5, in either direction.** This is
      the one that upgrades the case from strong to closed, because it answers the obvious
      objection to the price of zero: *a zero price would still let you sell them for
      nothing, if the code could move them.* It cannot. Twelve goods have a branch; these
      two have none, buying or selling. `docs/kingdom.md` §7.6.
    - **The game's own tutorial text lists the goods and omits them.** Group 295 index 4:
      *"Visit a merchant … and buy cows, grain, weapons, ale, wood, iron, or stone."*
    173: - **And the artwork says it too, twice.** `g_goodsStall` (`0x004D2B70`) places every
      good's price plaque on `Merchant.pl8` and puts sheep and wool at **(0, 0)** — no place
      on the stall. `mercgrid.pl8`, the 80 × 60 byte map that *is* the screen's hit test,
      holds exactly twelve ids and **neither 3 nor 5 appears in a single one of its 4,800
cells**. Those two are the statement made by the *pictures*
      the strings, and they were the last two independent sources available.

    180: Sheep make wool; both are cut; the names, the goods slots and the ration strings were
    left behind. **Whether a scenario can grant sheep is still untraced** — but even if one
    could, nothing would eat them and nothing could sell them.

    **Reproduce them anyway.** The decision is to carry whatever the original carries,
    vestigial or not: keep sheep and wool as goods, keep their price of zero, and keep their
    ration lines. At parity the game itself demonstrates you cannot buy them, which is a
    better answer than our deciding in advance that they do not exist — and it costs two
    rows in a table. **Do not prune content on a judgement that it looks dead.**
- ✅ *"Click on a food to swap its priority."*
    string is group 62's, and nothing reads group 62. What ships is `Ration_Apply`: dairy is
    191: subtracted first and free, and the remainder is divided between slaughter and grain by
    **one percentage**, county `+0x15F`, which the player moves with `Ration_SetSplit`. A
dial.

    So the earlier note here was wrong in both halves: the original does *not* let you
    reorder five foods, and our pass's *"dairy → grain → slaughter"* is not the shipped rule
    either — grain and slaughter are simultaneous, weighted, and per county. `l2-kingdom`
    already carries the split (`docs/kingdom.md` §4.3 reproduces all fourteen counties with
    it); it was this inventory and `docs/rules.md` §4 that had the sequential story.

### People
- ✅ Population, births by happiness, deaths by health and season
- ✅ Health: five bands, and how rations move them
- ✅ Happiness: the sum of tax, health, ration, events, ale and army terms
- ✅ Migration between neighbouring counties
- ✅ Population bands — one icon on screen stands for `ceil(pop/25)` people
- ✅ **Peasant jobs: nine of them, and all three ints of every record import.** The worker
  208: count is word 0; word 1 is a **wanted floor** and word 2 a **useful ceiling**, and the
`0x0C` stride is three `i32`s.

  Their writers are traced and named: `Grain_LabourEstimate` (`0x0044D374`) and
  `Herd_LabourEstimate` (`0x0044DD4D`) each walk `workers = 0 … population` and store the
  first count that stops the job going backwards; every other job writes −1. The ceiling is
  the count past which more workers do no good — **100,000 for iron, stone and wood**,
  because more miners always help, and **0 for a resource the county has not got**.

  The shipped save checks it: seven of the nine floors are −1 in all fourteen counties, and
  wood's ceiling is exactly 100,000 in every owned county and exactly 0 in every unowned
  one. That one byte is the whole explanation of the save's labour split.

  **Importing all three is not the same as computing all three, and for a long time this
The cattle floor (`+0xD4`) arrived from a save.
  recomputed by any pass, so it held zero in every game this engine played from a new start
  and in every loaded one after its first season — and it is the *only* thing that draws an
  understaffed herd red. Both words of `Herd_LabourEstimate` are computed now, `[V]` against
  every save on the machine; `docs/decisions.md` C187.
- ✅ **The labour allocator** — `Labour_Allocate` (`0x0044F6E7`), 2,147 bytes, the only
  writer of the nine records. It splits the population into a farm half and an industry half
  by county `+0x08`, gives each job `Pct(half, share)` people or as many as its ceiling
  allows, walks the leftovers round the jobs with room, and drops the remainder into *Idle
  townsfolk*. `l2_kingdom::labour` reproduces it and **all fourteen of the save's counties
  come back exactly**.

  On the way it named three fields `docs/screens-county.md` §9 had given up on: `+0x130`,
  `+0x134` and `+0x138` are the first three of **eight job percentages** at
  `+0x130 + job*4`, in two groups that each sum to 100.

  ✅ **It runs where a player's click reaches it** — `Field_SetType` and
  `Industry_ToggleFromMap` both allocate straight afterwards, and both do here.

  241: ✅ **And it is in the season pipeline now, twice.** It was not for a long time, and the
  obstruction was worth naming: `Season_Advance` (`0x00448440`, *not* `0x0044C1EE` — that
  address is inside `Field_ReclaimTick`) never calls `County_RefreshEstimates` before either
  `Labour_AllocateAll`, because **each estimate is the tail call of the pass that invalidates
245: it**. So wiring the allocator was six tail calls, and the missing
  seventh piece was that `County_RefreshEstimates` *does* run every season — as the middle
  statement of `Panels_RefreshAll`, `Season_Advance`'s last call.

  All nine ceilings are computed now. The three that could not be written before took real
  work: `Grain_Grow` and `Grain_Harvest` are now `land::grow_step` and `land::harvest_step`,
  which cap the crop at `labour * multiplier` and apply fertility (`docs/kingdom.md` §7.1);
  the four industry ceilings read the owning realm and `Industry_WeaponShares`
  (`0x0044F15B`); and `Field_ReclaimTick` now spends `labour[2]` as a budget, which is what
  kept wiring it from being a *silent* no-op. **The invariant closes** — the nine records sum
  to the population in every county in every season, for ten seasons of the England
  position. `crates/l2-kingdom/tests/labour_gap.rs`.

  ✅ The castle ceiling follows the materials: `Castle_Order` takes what the realm has and records the rest
  as owed (`county +0x1D0`, `+0x1D4`), and a computer lord buys it (C397).

  ✅ And one worry retired: **`Labour_Allocate` never reads `labour_wanted`** — verified by
  exhaustion over its 2,147 bytes, which read `+0xCC + slot*0x0C` eight times and
  `+0xC8 + slot*0x0C` not once. The floors are a display value.
- ✅ Moving peasants between jobs: a rubber-band drag on the village screen — see below
- 📖 **Unrest and revolt — traced to the end now.** The ladder was known; what it *does* was
  not. `County_RaiseRevolt` (`0x004AC185`) puts 30% of the population on a free road tile as
  a kind-2 mob at morale 50, all of them in `troops[0]` — unarmed peasants — takes them out
of the population, and hands the county to `County_MakeIndependent`.
  271: tile it returns 0, the counter stays at 4, and the county never revolts. There is also a
  **dead branch**: the "happiness 0 revolts instantly" arm is guarded by a test identical to
  its own parent and can never run. `docs/kingdom.md` §6.
- ✅ **Territorial contiguity — a mechanic that was in none of these documents.** Every
  season, a realm keeps only its **most populous connected block of counties** and everything
  cut off from it declares independence. `Realm_SecedeIsolatedCounties` (`0x0044AE3C`), and
  the game names it itself: `L2.eng` 127 *"Deeming itself too far from the heart of your
  empire …"* and 128 *"Your lands divide."* It changes what conquest is worth in both
  directions: taking the county that *bridges* an enemy's territory costs him the far half
  for free, and a county taken behind his lines cannot be held. Implemented in
  `crates/l2-kingdom/src/territory/mod.rs` as `Pass::SecedeIsolatedCounties`;
  `docs/kingdom.md` §6.1 and `docs/rules.md` §5a.

  **It still has no data-side oracle.** Every realm in every fixture holds exactly one
  county, so the invariant the pass maintains is trivially true in all six saves. What moved
  it from unanchored to corroborated is **a player's recollection that cut-off counties do
  287: secede in play**, and that plus two strings and the code is the whole of the anchor — it is
  the weakest-anchored thing this crate implements, and worth a real test the day a
  multi-county save exists. The original has since done the same from hand-edited saves:
  `docs/oracle-answers.md`.

### Land and building
- ✅ Castle types, costs, workforce, garrison caps, free archers
- ✅ **No castle designer exists.** `Screen_CastleBuild` (`0x00419789`) is a picture-and-stats
  browser over one level 0…4, and ours reproduces it. `docs/decisions.md` C230.
- 📖 Industry: wood, iron, stone, weapons, with an efficiency ramp that compounds seasonally
- 📖 **A county's resources come from the map**, not from the county record —
  `County_PlaceResourceSites` reads plane 2 on `Town`-bank tiles at load. And an enemy army
  marching over a site disables it for three seasons, which is the writer of
  `disabled_seasons` we could not find — `docs/armies.md` §3.5
- ✅ **Field painting — choosing what a field grows, by brush, on the map.** This was the
  largest gameplay hole in the project: every county of the England position starts with
  `fieldsGrain = 0`, the counts had exactly one production writer (the scenario import), and
  so **the whole grain economy was finished, tested and unreachable in play** — for the
  player *and* for the AI. `docs/decisions.md` C27.

  305: The five brushes are read out of the executable's own hotspot tables, and the counts turn
  out to be a *cache* over the twenty map tiles' terrain bytes. `docs/kingdom.md` §7.2.
- ✅ **Switching an industry on and off**, which is also only reachable by clicking its
  308: building on the map — `Industry_ToggleFromMap` (`0x0043D309`) and the enable byte at
  `+0x297 + industry*0x18`. **Found in the binary and then confirmed by a player the same
  day, unprompted**: *"you can click on the forest or mine on the main map to turn them off
  for that county. 'Forestry off'. 'Forestry On'."* Those are the game's own strings —
  `L2.eng` groups 228–237, ten one-string groups the function picks by
  `230 + industry*2 + on`, which also confirms the industry numbering. `docs/kingdom.md`
  §7.4.1.

### The game's own three rule switches

The original ships **behaviour toggles**, and a player has
confirmed using all three: *"i recall foraging, exploration and advanced farming to be
options I saw and tried. Fallow fields on advanced farming, a fog of war of some sort."*
They are `g_optAdvancedFarming`, `g_optArmiesEat` and `g_optExploration` — `L2.eng` group 50
indices 1, 2 and 3, toggled by `Opt_ToggleExploration` (`0x00434693`) and its siblings. They
are the precedent for anything this project ships as an option; see [`bugs.md`](bugs.md) §5.

- ✅ **Advanced Farming.** Fertility exists and this option changes how it works; the harvest
  halves the workforce under it, so the effective rate is one and a half sacks a reaper
  against two without it; industry efficiency has a separate without-Advanced-Farming table.
  It also flips the **AI's** planting ladder — with the option *off* an AI plants far more
  grain, not less (`crates/l2-kingdom/src/ai_farm/mod.rs`, and [`bugs.md`](bugs.md) §4).
- ✅ **Foraging** (`g_optArmiesEat`). An army eats county stores only while the option is on,
  331: and `Readme.txt` adds the consequence in the game's own words: *"Armies in castles forage
  for themselves, and therefore do not eat from county stores. When foraging is on, building
  large castles and keeping your army inside is an effective way of avoiding starvation
  problems."* The garrison exemption is modelled — `l2_kingdom::unit`, `l2_kingdom::ration`.
  **Switching it mid-game takes effect at once**: `Opt_ToggleArmyForaging` re-runs the ration
  336: pass and the forecasts over every county on the flip, so the ration panel already counts
  the armies when the options panel closes. Ours flipped the flag and left every county
  describing the old rule until the season turned; `Kingdom::toggle_army_foraging` is the fix.
- ✅ **Exploration — the fog of war.** The game states the rule itself, in `L2.eng` group 218
  index 3: *"When Exploration is turned on, the world outside your county is blacked out. It
  is gradually revealed as your armies move through and conquer new counties."* For a long
  342: time the switch reached `Options::exploration` and the save and **nothing read it** — it
  looked like it worked and did not. `docs/decisions.md` C172.

  **What a player sees, `[V]` from the decompilation.** An unseen tile is drawn as the
  `base` bank's first frame with nothing standing up out of it; while the option is on, the
  whole sea round the map is that frame too, seen or not. **What that frame looks like
  depends on the zoom**, measured on the player's files in all four seasons: at the near zoom
it is blank — every pixel palette index 0 — so the dark is black; at the far zoom it
  is a filled green diamond, so zoomed out the dark is plain grass. Nothing on an unseen tile is drawn —
  no army or merchant, no town banner, no mercenary band, no cattle, no garrison flag, and a
  mine there does not turn. **What it does not hide:** the minimap (no reader), the right-hand
  353: panel, the path balls of an order, and *clicks* — no input arm tests the bit, so a click on
a dark tile resolves.
  no rule and no simulation pass reads the option or the bit.

  **What lifts it, `[V]`.** A new game shows the start county with a one-tile border round
  it; an army sees thirteen tiles square round every tile centre it stops on, and round the
  tile it is raised on; taking a county shows it and its border. Merchants, transports and
  peasant mobs see nothing. **Nothing ever darkens a tile again** — a county lost stays seen —
  and **the bits are written whether the option is on or off**, so turning it on mid-game
  blacks out only what the armies have not walked. The England turn-one fixture, saved with
  the option off, carries exactly its player's county and border
  (`crates/l2-scenario/tests/explored.rs`).

  **Built:** `l2_kingdom::explore` (the plane and its writers), the reveals in `levy`,
  `units_tick` and `conquest`, the import from a `.sav`, the new-game reveal, save version 20,
  and every painter above honouring it. Its one divergence is representation: the original's
  plane is the local player's, ours holds a bit per realm so lockstep peers agree.

**Every switch on the four options panels waits before it acts.** Tick a box and it goes
372: down at once, and the setting changes twenty frames later — the same delay as the yes/no
gauntlets. Ours changed it on the click. `docs/arms.json` group `options-panels`.

- ✅ **Animations** (Display options) — five reads in four functions, each tested: the tall
  battle-result box with its film recess, the castle-building films and the rest. C221.
- ✅ **Tool tips** (Help options) — the tooltip layer is built. C167; a nudged tip returns
  without the one-second rest, `docs/bugs.md` B107.
- ✅ **Full screen** — on any desktop that is not 256 colours the original closes the panel and
  says *"Cannot change display."*; ours closes it and switches, the function's third branch
  (C283). ✅ **Start game help** opens our own help
  window over `L2help.hlp`'s contents topic — chapter links, Back, scroll arrows, OK — where
  the original called `WinHelpA` (`Opt_GameHelpContents`, `0x00434942`). C241.

- ✅ **The setup screen's twelve options start the game they show.** This used to read *"no
  option on the setup screen starts a game with the setting it shows"* — all twelve were
  local screen state. They now go through `l2_game::setup`, which is
  `Setup_SetOption`/`Setup_DefaultOptions`/`Setup_CommitOptions` and their five value tables;
  `docs/kingdom.md` §15 is the whole table and `docs/decisions.md` C44 is the reading. The
  six that are *rules* reach `Options`; the six that are *starting conditions* — gold,
  castle, armoury, garrison, county stores, lord count — are applied to the world by
  `Settings::apply_to`.

  393: Two things in that list are still short of the original, and both are marked on the page:

  - ✅ **The starting garrison is raised.** *Army Size*'s `g_startTroops` row goes to
    `Army_Create` from `Settings::apply_to`, as `Game_SetupRealmsAndCounties` does. C229.
  - ✅ **A new game starts on the map the list names.** This entry used to be the largest
    single thing between here and *"playable from start to finish"*, and it said so.
    `Map_InitScenario` is written — `l2_scenario::newgame`: the planes, the county
    adjacency, `Counties_PlaceSites` with its town, dwelling plots, resource sites and
    blacksmith, `Map_PlaceStartingFields`' difficulty ladder, `County_CollectFieldTiles`,
    404: `Merchant_PickStartCounties` and the six merchants. All 44 shipped maps start and take a
    turn, and England built from `L2_maps.dat` reproduces England read from a save on every
    fact the map decides. `docs/decisions.md` C62.
  - ✅ **You pick a colour on page 4 and you get it.** This entry used to be a hole and it
    was wrong about why: the picker was *there*, drawn and clickable, and had been since
    the front end existed. What was missing was every step after the click. `NewGame` now
    carries the chosen shield, `l2_scenario::newgame::assign_lords` is
    `Realms_AssignLords`' real walk — mark every human's shield taken, then give each AI
    in realm order **the lowest shield nobody has taken**, then pick that realm's lord
    *from its shield* — and `crates/l2-game/tests/newgame/main.rs` drives page 4 with real
    414: coordinates for all five colours. Take yellow and the Knight becomes the **black**
    lord while the **Baron** becomes the red one, which is `docs/rules.md` §7a's second
    416: row and the thing no fixture can check. The line that stood in the way read
    `let shield = realm` under a doc comment stating that default as the mechanism;
    `docs/decisions.md` C130.
  - 🕳 **Two halves of the picker are still the lobby's.** `FUN_00432FAB`'s claim table
    `DAT_0057CB40` — what stops two people both being blue — is not reproduced, and with
    one person it has exactly one consequence, that re-clicking your own colour does
    422: nothing. And the original re-runs `Realms_AssignLords` on **every click**
(`FUN_00432EE6`); we run it once at world construction, which
    is the same world because the walk is a pure function of the slot, the lord count and
    the choice. Both are recorded in `docs/arms.json` at `0x00432EE6/pick-shield`.
  - 🕳 **The castle on the plot is the castle work's.** The world builder stamps the *bare*
    plot, terrain `0x14`, which is `County_FindCastleTile`; raising the chosen level on it
is `FUN_0046826C`, keyed on the castle's level and build percentage
    map. Until that lands, a new game's start counties have the castle level the options
committed and a plot on the ground.

### The wider game
433: - ✅ Random events: a 256-slot deck, 24 distinct (sixteen of them off in the original campaign, C455), and the bug that exempts even-numbered counties
- 📖 The AI's fourteen-step turn, its four personalities and tax ladders
435: - 📖 **The four lords are the Knight, the Baron, the Countess and the Bishop** — `L2.eng`
  436: group 7, and the `Kt`/`Bn`/`Ct`/`Bp` prefixes on 448 shipped voice files. Four
  personality records, not five. `docs/diplomacy.md` §0
438: - 📖 **The Bishop builds royal castles at 2,000 gold** where the Knight needs 10,000 and the
  Baron and Countess never build one — and he is also the lord handed the most free gold
  every turn. It is the same byte, `lord == 4`, in both tables. §8.1–8.2
441: - ✅ Scoring — and the treasury bonus is **50 flat above 2,000 gold**, not the three-rung
  ladder the table describes: `Score_RankRealms` tests its smallest threshold first, so the
  +100 and +200 arms are dead code. `docs/decisions.md` C33
- ✅ **Winning and losing.** `strength = 3 × counties + armies`, recounted at the top of every
  realm's turn including the human's; the last opponent's death notice is what raises
  *"Victory!"*; the outcome byte is 10 won / 11 lost and screen `0x1C` reads it.
  `docs/kingdom.md` §8.4, `crates/l2-kingdom/src/victory/mod.rs`
- ✅ **The campaign** — eight maps, both tables read out of the executable, and **nothing
  carries between them**: the next map is a whole new game. `docs/kingdom.md` §8.5
- ✅ **Diplomacy — traced end to end and implemented.** `l2_kingdom::diplomacy` and
  `l2_game::screens::diplomacy`; `docs/diplomacy.md`, whose §10 is the nine things
  implementing it corrected
  - 📖 **A standing per pair of realms**, −30 … +30, in the realm record at `+0x84 + n*0x10`.
    It heals +1 a turn towards other AIs and **never towards a human player**
  - 📖 **Seven messages you can send**: gift, compliment, insult, offer alliance, terminate
    alliance, ask an ally for help, ask an ally to attack. Five inbox slots per realm; the AI
    457: answers on its next turn, so a reply lags one turn
  - 📖 **Gold gifts ratchet.** Each gift is judged against the largest you have ever sent, and
    one under half the increment costs 8 standing — more than the best gift gains
  - 📖 **Compliments sour.** +15, +8, then −4 for every one after the third, forever
  - 📖 **Alliances are exclusive** — one ally at a time, one byte. They gate asking for help
    and they gate the offence hook. An AI's grudge against its own ally grows every turn and
    breaks the alliance at a per-lord threshold
  - 📖 **Two warnings then war.** Once an AI's standing bottoms out it sends *"Warning."*
    twice and then *"Notice of revenge."*, after which it will never ally with you again
  - 📖 **A message is an `L2.eng` group id**, and its voice file is
    `<Kt|Bn|Ct|Bp><group>_<1..4>.wav` — all 448 are in the install
  - ✅ The diplomacy screen — `0x0B`, *"the other lords"*: a card per rival with the
    469: standing thermometer and the allied/at-war/mail icons, all four menu layouts, and the
    compose dialog `0x1A` behind it in its three shapes
  - ✅ **Answering a lord.** *"Accept alliance ?"* and *"Pay -"* are answered on the message
    window (`FUN_00436872`); a compliment's letter opens on its `L2.eng` group 226 draft.
    C231. 🕳 Letters between two human lords are not drawn as letters (ledger
    `diplomatic-letter-painters`).
  - ✅ ~~Whether the Baron favours peasant armies.~~ **Settled against it**: the rota fields
    476: are `g_weaponCost` indices, pinned by the lookup the rota loop makes next, and the
    Baron's ten-step rota contains no crossbows at all. §8.3
478: - ✅ **Armies on the campaign map.** The unit record, the levy and the armoury, the cost map,
  479: the flood fill and the path extractor, the stepper with its trampling and field-crossing,
  480: and the season hooks — wages, foraging, the starvation ladder, the move reset. In
  `crates/l2-kingdom`: `unit`, `map`, `movement`, `levy`, `conquest`. `docs/armies.md`
- ✅ **Taking a county.** Stepping onto a county's castle tile is the attack; a castle *and* a
  garrison that is not yours is the siege gate; a neutral county below happiness 11 surrenders
  and anything else raises a defence. `docs/armies.md` §8 — a section that did not exist until
  it was implemented
- ✅ **Mercenaries.** Twelve fixed bands, one per nationality, walking the map; you hire the
  one standing in your county when you raise an army there. Sizes, prices, troop types and
  the walk come out of six static tables — `docs/armies.md` §5
- ❓ **Whether any of it matches the original in play.** There is **no army in
  `lastturn.sav`** — six units, all merchants — so nothing above has a data-side oracle, and
  the whole layer is code-only. `docs/armies.md` §9 lists the falsifiable predictions.
- 📖 Merchants and transports as things that move — `docs/formats/plane4.md` for the routes,
  493: `docs/armies.md` §2 for the mover, the cost map and the pathfinder they share with armies

---

497: ## The battle — the real-time half

- ✅ Figures, units, formations, the 80-figure ceiling
- ✅ Movement, elevation, cell swapping
- ✅ Pathfinding, including two reproduced original bugs
- ✅ Melee: attack bands, recovery as the only defence, the heavy blow
- ✅ **Missiles, and they fly.** Three weapon classes, range, reload, armour — *and* the
  504: arrow. A shot is an object stepping a Bresenham line four sub-steps a tick, and the
  question that had to be settled before any of it could be written is whether the original
resolves a hit at launch and animates it. `Missile_Step` reads the
  victim out of the cell the missile has just entered, fresh, every sub-step; nothing on the
  508: record remembers who the shot was aimed at. So a body in the flight path takes the arrow, a
  miss keeps flying past the target, and a target that dies is not tracked. `docs/battle.md`
  §6.2 and §14.7
- ✅ Battle AI: the strength advantage, the 200-frame think, **all 17 order handlers
  reachable**. The fourteen siege ones had never been dispatched once, because nothing could
  produce a siege; `crates/l2-sim/tests/siege/main.rs` runs one and enumerates every handler it
  reaches. `docs/battle-ai.md` §6
- ✅ **Sieges, both halves.** Campaign: laying one, the engine order and its ceilings, the
  build over seasons, breaking it, the assault and its gate — `crates/l2-kingdom/src/siege/mod.rs`,
  checked against **five snapshots of a real siege** (`crates/l2-kingdom/tests/siege/main.rs`).
  Battle: the two damage accumulators, the three siege end conditions, the wall, the gate and
  the way in — `crates/l2-sim/src/siege/mod.rs`.
- ✅ **The castle on the battlefield is the one the player built** — `stnfield.pl8`'s two
  layers are read. C203. A castle's garrison is raised by the siege rules: its own order,
  archer and crossbow units of three on the wall slots by troop type, oil on the rampart.
- ✅ Siege engines and boiling oil as things that act: they are raised into the battle with
  the right counts (`Army_PrepareForBattle`, verified against `siege-sieging.sav`), the ram
  526: is the only figure that can reach the wall-breaking state, and the oil unit gets the
  defender-only handler. What they *look like* doing it is the renderer's, and is not done.
- ❓ Moat filling (traced: figures raise the terrain 15 times)
- ✅ **When a battle ends, and what happens after** — `Battle_CheckOutcome` (`0x00477DFC`),
  which was in no document at all until the seam was wired. A field battle ends **two** ways:
  one side's living men reaching zero, or a withdrawal, which is tested first.
  **No morale break, no rout threshold, no clock.** Seven `L2.eng` group 82 outcome banners,
  four of them sieges. `docs/armies.md` §7.3
- ✅ **The autocalc** — `Battle_AutoResolve` (`0x004AAD07`), the other of the two ways a
  535: battle can end, and the one every AI-versus-AI battle takes. A strength ratio into a
  ten-rung ladder; an evenly matched fight leaves the winner **a tenth of its army**.
  `docs/armies.md` §7.2
- ✅ **The campaign–battle seam** — an army that reaches an enemy county now fights and hands
  the result back: `crates/l2-kingdom/src/battle/mod.rs` and `crates/l2-game/src/engagement/mod.rs`,
  checked end to end against the battle fixture triple in `crates/l2-game/tests/seam/main.rs`.
  **`g_battleLoser` holds the winner**; four sites say so and `docs/armies.md` §7 lists them.
  Implementing it on the name destroys the winner and hands the county to the corpse
- ✅ **"Will you take the field?"** — screens `0x12` and `0x13`
  (`crates/l2-game/src/screens/battle/mod.rs`), `L2.eng` groups 80 and 81, and a turn that
  **suspends** while the question is up. `end_turn` used to answer `Decline` for the player
  because there was no screen to ask on; the campaign now stops mid-tick with both armies
  standing, and neither the autocalc nor the fought battle runs until a thumb is clicked.
  Right-release declines, and **nothing times out** — the timeout gate returns 0 outright
  unless `g_multiplayer`
- ✅ **A battle the player fights is one the player steers**: selection, orders, an ordered
  volley that lights a wood (C231), retreat and surrender behind the original's confirms.
- ✅ **A mercenary band fights as its own units** (`Battle_RaiseSide`, `0x0047FEA7`) and its
  survivors go back to the band (`Battle_WriteBackCasualties`, `0x0047F474`).
- ✅ **Battlefield markers.** A field battle's AI marches to `Battlefield_BuildRandom`'s enemy-end
  and rally markers; a siege and a skirmish castle keep the last open field's tables, saved and
  hashed with the campaign.
- ✅ **Screen `0x2B`, the outcome banner** — `Screen_BattleOutcome` (`0x00423241`)'s three arms.
  C231. The film is still pushed after the banner paints; that ordering is the gap.
- ✅ **Capture — prisoners and ransom are not in the original.** A beaten lord is eliminated.
  C230.

---

## The interface

- ✅ Campaign map: a scrolling viewport, two zooms, edge-scroll
- ✅ The minimap is a *picture* in `MAPnn.PL8`, tinted per county
- ✅ Four county panels — population, tax, happiness, rations
- ✅ **The village** (screen `0x02`) — the county's picture, its eight peasant clusters, and
  the rubber-band drag that moves people between jobs.

  ⚠️ **This entry said "a full screen" and was wrong.** The village is an **inset over the
  campaign map** — a 363 × 320 picture at (64, 64), with the menu bar, the county sidebar
  and a band of map showing around it. A player opened the game, clicked the town square and
  574: said he saw a dialogue with the map still around it; he was right and the decompiled
  reasoning was not. `docs/decisions.md` C22, and `docs/screens-county.md` §6.4.4.

  The drag is three screen ids in the original — `0x02` idle, `0x05` while the band is
  drawn, `0x06` while the selection is carried — so the gesture is **press, drag nine
  pixels, release, then a second click**, not drag-and-drop. Where a drop lands is a
  *painted file*: `vill_gd8.pl8` is a 45 × 40 grid of 8-pixel cells naming the cluster under
  every part of the picture.
- ✅ **Clicking the campaign map** — `Map_Click` (`0x0043CE1A`) dispatches every left click
  on it: your army, your merchant, the town square (the village), and **an industry
  building, which toggles that industry on or off**. That last one is the writer of the
  enable byte the labour allocator gates each mining job on, and nothing on any county panel
  does it — **player-confirmed**, `docs/kingdom.md` §7.4.1.
  `docs/screens-county.md` §6.4.5
588: - ✅ **The job popup** (screen `0x0F`) — the window and the head of it: the job's name, its
  589: worker count, and the three-colour rule that reads the record's other two words. Its nine
  per-job bodies are drawn. C177, C191.
- ✅ **The village's animations** — `Village_Animate` draws **six** overlays, three of them
  unconditional, off eight counters on a 80 ms / 160 ms pulse chain; two of the eight are
  stepped and drawn by nothing (`docs/bugs.md` B65). `villani1.pl8` is the iron mine's
  eighteen-frame loop and its only use in the binary.
  `docs/screens-county.md` §6.3a
- 📖 **`Screen_Draw` has 39 arms**, 35 of them with a named painter. Drawn with real
  contents: the front end and its setup pages, the campaign map, the county panels, the
  village, the job popup, the conquest screen, and **five military screens that graduated
  out of the shell table**: siege preparation (`0x1D`), **the raise-army screen (`0x17`)**,
  **army division (`0x11`)**, **the armoury (`0x0A`)** and **one weapon's rack (`0x0D`)**.
  Between them a player can now levy an army, walk it into the armoury, arm it weapon by
  weapon, hire the county's mercenary band, create it, march it from the map, split it,
  disband it and lay or lift a siege — the three verbs `docs/decisions.md` C45 is about.
  Merchant, court, send-supplies, castle-building and eleven more remain shells — right
  artwork and hotspots, contents unbuilt.
  The raise-army screen's name was the finding: the shell table called it *"hire
  mercenaries"* and — the offer is a block on the only
  608: door to the armoury a player has. C45. And the *armoury's* row was the second finding:
  filed under the wrong `L2.eng` group, with `arm_grid.pl8` called a "buy grid", it looked
like optional content and it holds the button that creates the army. C61.
- ✅ **The original's fonts** — `Fntl2_9/14/22.pl8` and `Font_10.pl8`, with `Glyph_Draw`'s
  raised characters. C163, C175.
- ✅ **Escape asks to exit** over any screen in a game, the battlefield included: `Menu_Quit`
  (`0x004343F8`) raises the confirm box `0x1E`. C234. With B300 fixed, the default, it first closes an
  open menu, box or panel (C444).
- ✅ **A march asks first.** *Slaughter villagers?*, *Destroy field?*, *Besiege castle?* and
  *Garrison castle?* from `Map_ConfirmMoveOrder` (`0x004A9252`), with its refusals.
- ✅ **The turn stops under the original's pausing screens and an open letter** —
  `FUN_004BB978`'s table (battle prompt and result, conquest, menus, options, save/load,
  films), and not under the confirm box. C197, amended. In Enhanced the only letters that stop it are a
  yes or no question and the ending's (C451).
- ✅ **The season turn closes every screen above the map** (`FUN_0043AD25`, `g_screenId = 0`),
  a film included, and ends move mode.
- ✅ **The mouse pointer changes shape**: the seven `RT_GROUP_CURSOR` resources are read from
  `Lords2.exe` at run time (C219, C234). A player
  reported *"an alternative mouse icon in the town square, it's like a question mark"*,
  *"only when you're not selecting"* — and he is right twice over. `docs/screens.md` §9 has
  the whole mapping; the short version:

  | where | pointer |
  |---|---|
  | the village, idle (`0x02`) | **arrow + question mark** |
  | the village, carrying peasants (`0x06`) | arrow + a human figure |
  | the campaign map giving an army its destination (`0x10`) | arrow + a scythe |
  | a battlefield figure of yours under the pointer | a ring |
  | the battlefield with a selection in hand | a cross |
  | an enemy figure under the pointer | a cross with a target in it — the game's own help calls this *"when the cursor turns red"* |
  | **everywhere else, all 59 other screens** | the plain arrow |

  It is **one 64-entry table** (`g_cursorByScreen`, `0x004E3098`) indexed by `g_screenId`,
  plus a hand-written ladder for the three battle ids, read once per frame by `Cursor_Set`
  (`0x004B1CF3`) — the only `SetCursor` call in the binary. Five table rows are non-zero.

  **The twelve `Cursor1…12.cur` files in the install are a red herring.** Nothing reads
  them: `Lords2.exe` has no `LoadCursorFromFile` import and no `.cur` filename anywhere in
  it, and they are installed only because `INSTALL.HST` lists them. Eight are unused
  634: eight-way edge-scroll arrows and the other four are drafts, of which exactly one
  (`Cursor9.cur`, the question mark) shipped byte-identical to the resource the game loads.
  The pictures that matter live in `Lords2.exe`'s own `.rsrc`, as `RT_GROUP_CURSOR` 102,
  103, 104, 105, 110, 111 and 113.

  **Cost:** a `.rsrc` walk plus seven 32 × 32 1-bpp AND/XOR decodes out of the user's own
  binary — the same shape as the realm ramp `crates/l2-view` already reads at `0x004D2900` —
  and one lookup table. No new file format: an `RT_CURSOR` is a `.cur` with the 22-byte
  directory swapped for a 4-byte hotspot. The pointer is not simulation state, so it costs
  nothing in `docs/netcode.md` terms.
- ✅ **Sound: the music plays — and for weeks this line was wrong.** 771 `.wav` files,
  396 MB. The layer is `crates/l2-game/src/audio`, and it is in `l2-game` for the same
  reason `winit` is (`docs/netcode.md` D-3).
  647: `Audio` is not in `Ctx`, so no screen can reach it, and the event loop derives what
  648: should be audible from what already happened.

  **The number that keeps this row honest is 704 of 771.** 669 of them are measured
`crates/l2-game/tests/audio_wiring/main.rs` and `tests/audio_battle.rs`
652: drive the real paths and read back what was opened — and the other
  the tip screens**, of which `crates/l2-game/tests/tips/main.rs` drives one tip's three clips
  654: end to end and the rest are counted from the take table and the install's listing, not
  driven. **565 of those 678 are the narrator** — 448 lord takes, 93 system clips and 24
  tip takes — because 646 of the install's 771 files, **84 %**, are somebody speaking;
  66 more are the troop cries and 17 the fighting. A player: *"that guy's voice acting is
  half the personality of the game."* By file count he understates it.

  **The last 25 are the narrator too, and they are not `Msg_PlayVoice`'s**: the screen
voices, played by name from the function that opens the screen
  an `L2.eng` group — the mercenary offer a county is holding, the population panel's
  health line, and what the information panel says about the unit or castle it opened on.
  A player reported the first of them missing by quoting it. See `docs/decisions.md`
  665: C188; **and the same correction is where the narrator learned to *stop*,** which
  no count of files can show.

  It was **0 of 771** from the day the layer landed until a player said he heard
  nothing — `audio::scene` derived the music from the *bottom* of the screen stack, and
the front end is pushed under the campaign, so it answered
  *"front end"* forever (`docs/decisions.md` C116) — then 11, then 555 when the message
  672: window arrived and the voice class came with it, then 572 when the screens that speak
  as they open were wired, then 573 with the pointer click — then **560**, when thirteen tip clips
turned out to be counted because their names resolved
  game could ask for them — then **595**, when the tip screens were built
  (`crates/l2-game/src/tip/mod.rs`) and 35 of their 40 files could be asked for — and then
  **674**, when the battlefield got an event stream — and then **678**, when a siege could
  pour oil, dock a tower, burn a bridge and bounce a shot off a wall four high
  679: (`docs/battle.md` §17). Everything below this paragraph is
  680: about the original and; what was in doubt was whether anything
  called it.

  The fraction hides one thing: **the three battle tips cannot be posted**, so five tip
  files ship and stay silent — `S212_01`, `S212_02`, `S214_01`, `S214_02`, `S214_03`
  (215 has no clip). `Tip_Update` guards them on `g_screenId == 0` *during* a battle,
  every writer of `g_battlePhase = 2` writes `0x29` beside it, and `Msg_Pump` closes
  any message while the phase is 2. `[I]` — no path was found, not every path was
  searched. The chain of takes was once filed as *"a per-message take cursor"* and
  blamed for `S010_13.wav`; the cursor is two globals and a table, and `S010_13.wav` is
  not in the chain at all.

  694: **And the count that says what to do next is 80 of 143**, in `docs/audio.json` — the
  audio equivalent of the input-arm audit, and it now has the same two checks behind it
  that `docs/arms.json` has: `node tools/oracle/sounds.js --check` compares it with the
  decompilation, and `crates/l2-game/tests/sfx/main.rs` compares it with the `// sfx:` markers
  in `crates/`. Every site is `reproduced` (80), `blocked` (29), `missing` (31) or `dead` (3), and a
  `blocked` record is required by the test to **name the mechanic** it is waiting for.

  **The denominator moved from 134 to 143 and that is the interesting part.** The audit
  was cheap because *"the original funnels every sound through **eight** leaf
  functions"*, and there are nine: `Music_Play` (`0x004263AD`) has nine call sites of its
  own, every one of them the front end, and it was invisible because two of the eight
  call it. The title screen was silent for weeks with nothing in the inventory saying a
  sound was missing. `docs/decisions.md` C143.

  **The two counts disagree by a factor of twenty and both are right**: 13 of the fired
  sites carry 530 of the 639 reachable files, because `Msg_PlayVoice` is a table lookup
  710: and the other primitives are mostly constants — and six more, the troop cries, carry 66.
  A site count weights every trigger equally and a player does not.

  **The battlefield sounds**, 24 of its 31 sites. This row used to call its 25 per-man
sites *"a limit of the design"*: a sword swing is an event inside a
  715: tick and the director derives sound from the world after it. The world kept no record of
  the event, and that was the whole gap — `l2_sim::cue` records it, the battle never reads
  it, and because every battlefield call drops while its buffer is sounding, a count that
  moved since the last tick is exactly what the original could have made audible. The
  troop cries are a round robin per troop and order, **not random**, so they draw on no
  generator at all. `docs/audio-triggers.md` has both. State 17 — an archer sent onto an
  enemy closes to its range less two cells and looses its own arrows — is built and
  722: sounds, and fire, boiling oil, a tower docking and the high-rampart catapult miss sound
  from `l2_sim::fire`. The one left, a realm eliminated mid-battle, **cannot happen in a
  single-player game** (`docs/bugs.md` `D42`).

**The pointer click is fired**, and it was two sites. `click3.wav`
  is `Sound_RestartSlot(1)` inside `Widget_Test` (`0x0040DA1E`), at its kind-4 and kind-5
  arms, on the **press** — never on the auto-repeat, never from a hotspot or an OK
  button. The two sites once counted beside it are the arrows of a slider widget that
  nothing in the executable instantiates (`docs/bugs.md` `D39`).
  `tests/click.rs` is mostly the silent cases.

  | | files | size | |
  |---|---:|---:|---|
  | `PUMKIN.WAV` / `PUMKIN2.WAV` | 2 | **320 MB** | byte-identical; see below |
  | Lord voices | 449 | 32 MB | 448 in `Kt`/`Bn`/`Ct`/`Bp` × groups 170–197 × 4 takes, **plus one stray `Bp100_3.wav`** the executable never names — which is where the 448/449 disagreement in this file came from |
  | `S`-numbered speech | 197 | 8 MB | |
  | Music | 10 | 27 MB | `Scroll1‑5` (map and county), `Battle1‑5` |
  | Troop and combat effects | 70+ | 1 MB | |

  **[V] The campaign music is a progress bar.** `Music_StartCampaign` (`0x00499ACA`,
  reached from `Opt_ToggleMusic` when `g_battlePhase` is 0) is a ladder on **how much of
  the map you hold**:

  | condition | track |
  |---|---|
  | `countyCount < 2` | `Scroll1` |
  | `shareOfMapPct < 8` | `Scroll1` |
  | `< 15` | `Scroll2` |
  | `< 29` | `Scroll3` |
  | `< 43` | `Scroll4` |
  | otherwise | `Scroll5` |

  `shareOfMapPct` is realm `+0x60`, rebuilt each season by `FUN_0049D1E0` as
  `PctOf(countyCount, g_countyCount)` — **counties over counties, and nothing else**.
  Armies are not in it. The player remembered *"music changed based on how far you were
  757: in the game, possibly army sizes or number of counties owned"* and *"scroll1 almost
  758: always played in the first map right away"*; both halves hold, and the **first** clause
  is why the second is *almost* always — one county is `Scroll1` at any map size, and only
  from the second does the percentage decide.

  **[V] It is checked only at eight moments**, not continuously: a new game, a load, music
  switched on, a battle's end, any film's end over the map (the castle order's included), and
  the player taking a county. That last check reads the share **before** the county just
  taken (`docs/bugs.md` B293), so the step up is heard at the next of the others — usually a
  castle order. Issue #57.

  **[V] The battle music alternates in pairs**, it does not choose. `Music_StartBattle`
  (`0x00477B2F`) keeps two 0/1 toggles: a field battle flips `DAT_00553D28` between
  `Battle1` and `Battle2`, a siege flips `DAT_00553540` between `Battle3` and `Battle4`,
  and a skirmish, field or siege (`DAT_0057A0F0`), flips the siege's toggle between
  `Battle4` and `Battle5` (C366). Each toggle is stepped *before* use from zero, so the
  first battle to step it plays the **second** track of its pair.
  A battle begun with music off steps its toggle too, and a save keeps both toggles, so a
  loaded battle plays the track it was saved with (C381).

  **[V] Both pickers open with a branch that cannot run.** `FUN_004AF841("scroll2.wav")`
  and `("battle2.wav")` are **file-existence probes** — open, close, retry once after a
  `chdir` — and only a *missing* file plus multiplayer reaches a shortened ladder. Both
  files ship, so on any complete install those three branches are dead. They are the
  fallback for a minimal install.

  776: **[V] Effects are two preloaded banks, and the same slot means two things.**
  `Sound_LoadBank(names, count)` (`0x00425E4B`) fills a cache of DirectSound buffers, and
  the game fills it twice: `FUN_00499D7D` loads twelve for the campaign (`0x004DAF00`:
  click3, *null*, dest_ind, moo_2, rioters, fallow, wheat, stonecut, woodcut, iron,
  merchant, army) and `FUN_00499D97` loads seventeen for a battle (`0x004DAFC0`: click3,
  *null*, pouroil, sword5/2/3, bowmen1, bow_hit, crossbow, cros_hit, deadguy2/3/4,
  catfire, cathit, catmiss, siegedoc). Entry 1 of both is `null.wav`, which is in neither
  install — a deliberate hole in a fixed-size table.

  785: **[V] Slot numbers are 1-based and the tables are not: `slot n` is `BANK[n − 1]`.**
  `Sound_LoadBank` *stores* at `&DAT_00522B00 + i × 4` from `i = 0`; `Sound_PlaySlot` and
  `Sound_RestartSlot` *read* from `&DAT_00522AFC + slot × 4`, four bytes lower. Reading
  the slots 0-based is entirely plausible and makes nine separate things wrong at once —
  see `docs/decisions.md` C51.

  791: **[V] There are exactly two verbs, and the difference is the whole mixing policy.**
  `Sound_PlaySlot` (`0x00426120`) checks `GetStatus` and **drops the request if that
  buffer is still playing**; `Sound_RestartSlot` (`0x00426216`) calls `Stop` then
  `Play`, busy or not; a sound still playing plays on from where it was (`[I]`, #445).
  That is why `Unit_MoveInFacing` (`0x00466D84`) can ask for a movement sound on
  *every step of every moving unit* — slot 12 `Army.wav` for an army, 11
  `Merchant.wav` for a merchant or transport, 5 `Rioters.wav` for a peasant mob — and get
a continuous march. Twelve units crossing the map at once cost one
  voice.

  **[V] The click has a trigger after all.** `Widget_Test` (`0x0040DA1E`) and
  `FUN_0040D6AD` play slot 1 — `click3.wav` — whenever a widget is pressed.

  **[V] The village job panel has its own sound map**, `g_jobSound` at `0x004D2950`,
  `i32` indexed by `g_jobPanelJob`, into the campaign bank. Its first twelve entries are
  `[0, 7, 4, 6, 0, 10, 8, 9, 0, 0, 0, 2]`, where 0 means no sound; 1-based those are
  wheat, cattle, fallow, iron, stone and wood for jobs 1, 2, 3, 5, 6 and 7 — six for six,
  which is the second independent proof of the indexing. Job 8 never consults the table:
  `Panel_JobDetail` (`0x00412B33`), the only reader, special-cases it to play `fire.wav`
  *and* slot 8.

  **[V] Troop cries are 11 × 4 × 4.** `FUN_00499CB1` indexes `0x004DB0D0` as
  `unit * 0x100 + class * 0x40 + take * 0x10`: eleven unit types (the seven troops, then
  catapult, siege tower, ram and oil — `Movcat`/`Movsiege`/`Movbat`/`Movoil` fill only
  814: their class-1 slots and the rest of those four blocks is `null.wav`), four event
  classes, four takes round-robined by a per-(unit, class) counter at `DAT_0053EF60`.
  **Class 3 forces take 0**, so takes 1–3 of class 3 — three cells per block — are
  unreachable. That is where the `_F1` names sit, and `Peas_F1.wav`, `Cros_F1.wav` and
  their siblings are named by the binary and **are not in the install**: the shipping
  build knew they were dead.

  Nothing on the `Turn_End` / `Season_Advance` /
  822: phase-7 path plays anything, the End Turn button is silent, and the two call sites of
  the end-of-turn screen fade (`FUN_004B0CB4` from `0x00499...`, once either side of
  824: `Season_Advance` and the autosave) carry no sound call either — checked by reading both.

  **[V] The fade itself is entirely in the palette, and it is built.** `FUN_004B0CB4`'s two
  call sites are `Turn_Tick` phase 7 with `rawFlag = 1` right after `Season_Advance`, and
  `FUN_0049A3E6` with `0` after reloading the seasonal art. The two branches differ by a
  factor of four, so it is a fade to **one quarter brightness and back**; the stepper at
  `0x004B0E03` moves each channel by at most 12 per ~20 ms over palette entries **10 … 245
  only**, which is 16 steps ≈ 320 ms each way and is why the interface chrome stays lit while
the map goes dark. `l2_view::fade`.

  **[V→confirmed] What the dark window is for.** It was recorded as inferred cover for the
  835: seasonal art reload and the autosave, purely from where the two calls sit. A player who has
  never seen that reasoning describes it as *"it fades out then in which hides the season
  change visuals just abruptly changing"* — the same claim from the other side, which is what
  promotes it. `docs/decisions.md` C59.
  **What a player hears at the end of a turn is three other things**: the units moving,
  which is `Unit_MoveInFacing`'s per-step effect above; the message window's chime; and
  the narration.

  **[V] The chime is `Ff_msg.wav`**, and it belongs to the *message window*, not to the
  turn. `Msg_DrawWindow` (`0x0047309E`) fires it on the frame `g_messageTimer` reaches
  2000 for category 1 — a letter from another lord — and `Ff_capt.wav` instead for
  category 0 with the group in `0x72 ..= 0x7E`. The lord's voice follows **90 ticks
  later**, at timer `0x776`. The end of a turn is a run of message windows, so the chime
  is what a player remembers as the end-of-turn sound.

  **[V] 753 of the 771 shipped sounds are named in `Lords2.exe`; 18 are not** — asserted
  by name over the user's own install. `Ff_win.wav` is one of them: `Battle_ReturnToCampaign`
  (`0x004AB383`) plays a fanfare at two sites and **both name `ff_lose.wav`**, from two
  separate string literals holding the same text. `docs/bugs.md`.

  **[V] One file in 771 is not 11 kHz.** `Bp180_4.wav` is 44,100 Hz where every other is
  856: 11,025 — same 9.2-second take at four times the resolution, so a mastering slip
  than a wrong file. It is harmless only because the rate is read per file; 768 files
  would have let an 11 kHz assumption pass. 737 are mono, 31 stereo (the ten tracks and
  the fanfares), all 8-bit unsigned PCM.

  **[V] The two 160 MB files are never played.** `FUN_004AEF7E` opens `pumkin.wav` — or
  `pumkin2.wav` if it is missing — calls `__filelength`, tests it against **151,000,000**,
  and closes it. It is a full-install check: the file exists to be *measured*. Its content is
  the soundtrack at CD quality, 44.1 kHz 16-bit stereo and 15.9 minutes, against every
  in-game track's 11 kHz 8-bit. That is the CD audio the original played through the drive,
  866: left on disk where the game only ever weighs it. A player confirmed by ear that `Scroll1`
  begins about 8:37 into it, so the tracks really are concatenated — and there is **no index**
  868: anywhere: none in the executable, and the WAV carries no `cue ` chunk.
  needed, because from the CD the game asked for a *track number*.

  **[V] The check is also inert.** `DAT_005C9A74` is set to 1 before the test, set to 1 again
  in both success branches, and never set to any other value anywhere in the binary. Its
  three readers ask `(flag < 1) || (2 < flag)`, which cannot be true. So **81% of this game's
  audio exists to satisfy a test whose answer is already fixed.** The flag is persisted in
  saves, so one could in principle carry a failing value; nothing writes one.
- ✅ **Video.** All 45 `.smk` files decode (`crates/l2-smk`, MIT, written from the format
  description; every frame's pixels, palette and samples match an independent decoder), and
  878: the game plays them where the original does: the intro, the Impressions logo and the
  credits at start-up, the *Lords of Magic?* trailer, a castle going up, a lord falling
  880: (cart, pillory, jail, gallows or axe, by how long the game has run) and the end of a
  battle the player fought — each with its own sound track, over the music bed it stops.
  A captured county's film plays over the capture letter (C233). One gap: the CD's
  fast-media ending layout. `crate::movie` has the table of all seven `Smk_Play` callers.

---

## ❓ `mapl2.exe` — a second executable nobody has analysed

The install ships **two** PE binaries. `mapl2.exe` is 253,440 bytes, dated 16 July 1997, and
its own error strings call it the **"L2 Battlemap editor"**. Nothing in this project has
looked at it.

894: It is worth a task on its own for one reason:
battlefield format by the original authors**, so it is a potential second oracle in the same
way `Lords2.exe` is the first — and a disagreement between the two would be far more
informative than either alone.

It is also a **debug build**, which is unusual and useful:

* the CodeView record still carries the PDB path `C:\tools\map_l2\Debug\mapl2.pdb`;
* it links the *debug* CRT — `dbgheap.c`, `dbgrpt.c` and friends are named in it.

Its error strings name six data files, and which of them ship is itself informative:

| file | ships? |
|---|---|
| `l2.sg2` | **yes**, 74,480 bytes, 14 Jul 1997 |
| `l2map.inf` | **yes**, 268 bytes, 28 May 1997 |
| `status.txt` | present, but the game **writes** it at runtime — not an input |
| `battles.txt` | no |
| `troops.txt` | no |
| `batfiel2.lbm` | no |

It also reads `l2.eng`, `*.skr` and `my_maps1.skr`. `tools/audit/mapl2.js` is a scratch
probe of its PE structure and a couple of tables; it is not analysis and nothing is written
down from it. **`l2.sg2` in particular is a shipped 74 KB file this project has never
opened.**

A player who ran it reports a battlefield editor with terrain tiles only, no walls or towers (`docs/oracle-answers.md`).

## The saved games worth producing

**A save is twenty minutes of play and has repeatedly beaten weeks of reading.** Three battle
saves made in one sitting caught a bug in code merged hours earlier; five siege saves verified
the siege build twelve numbers deep. `docs/plan.md` §11 keeps the list in order of yield, and
the top three are a **late-game save** (turn 40 or later, one realm holding several counties —
the largest single gap in this project's evidence), **several seasons with the AI running and
an unowned county on a merchant route**, and **a castle under siege with engines building**.

929: Two things about that list are worth knowing before producing one. `Save_RotateAndWrite`
rotates `safeturn.sav ← old_turn.sav ← lastturn.sav` at every turn boundary, so **one played
turn gives a before/after pair for free**. And C23 is the warning that goes with it: name each
save, fingerprint it, and put it in `%LORDS2_FIXTURES%` — never read one out of an install,
because the install rewrites it.

**A save is the witness of last resort, not the first.** Three of the fields that list has
936: asked for longest were settled by reading the binary instead (C53, C54), and the ask is
sharper for it: the merchant item now needs no trading skill at all, only that the game be
left to run.

## What to look for when reading this

The useful gaps are the ones that are **not on the list at all**. A mechanic you remember
that has no row here has never been looked at — and two of those turned up in twenty
minutes the first time anyone asked.

Particularly worth doubting: anything involving **things that move on the campaign map**
(armies, merchants, transports), anything about **what happens between turns**, and any
rule that only shows up at values the England turn-one fixture never reaches — that last category has
already produced two wrong rules today, both invisible to **932 tests** — that count is
frozen at the day it happened (`docs/decisions.md` C26); the suite is far larger now and
that is exactly the point.
