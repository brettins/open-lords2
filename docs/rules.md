# How the game works

Plain language, with the real numbers. Every other document here is written to help you
*find* something in the binary — offsets, function names, addresses. This one is written to
explain what the game **does**, so a person who has played it can read a paragraph and say
"no, that's wrong", and so an agent can understand a rule without first decoding a struct.

Where a number appears, it is verified against `Lords2.exe` unless marked otherwise. The
reference documents are `docs/kingdom.md`, `docs/battle.md`, `docs/armies.md` and
`docs/diplomacy.md`; this is the readable summary of all four.

---

## 1. The shape of a turn

A turn is one **season**. Four seasons make a year, and the year rolls over when Winter
*begins* — so the label runs Winter, Spring, Summer, Autumn.

Each turn has seven phases in a fixed order:

1. **Unowned counties** get their tax rates and fields set.
2. **Armies move**, and any battles are fought.
3. **Supply transports** walk toward their destinations.
4. **The players' turn** — you give orders; the AI lords run their fourteen-step program.
5. **Revolting peasants** move.
6. **Merchants** walk their routes.
7. **End of season** — everything below happens here, then the turn wraps to phase 1.

---

## 2. What happens between seasons

**The order is the rule.** Taxation reads the happiness that migration has not yet changed;
population growth reads the happiness this turn already wrote. Thirty passes, in this
sequence — and one of them, between the merchants and the muster, is an empty function:

| # | pass | what it does |
|---:|---|---|
| 1 | Clock | advance season; roll the year if Winter is beginning |
| 1a | Ledger | photograph every realm's gold, ore, timber and weapons, so the panels can show a change |
| 2 | Events | deal one random event per eligible county; the original campaign leaves out the Siege Pack's sixteen unless switched on (C455) |
| 3 | Weather | roll each county's weather for the season |
| 4 | **Tax** | collect; write the tax happiness terms |
| 5 | Wages | pay the army |
| 6 | **Rations** | feed everyone; this is where food is spent |
| 7 | Health | move each county's health meter by how well it ate |
| 8 | **Happiness** | sum the terms into one number |
| 9 | Unrest | move each county towards or away from revolt |
| 9a | **Secession** | any county cut off from your main block declares independence |
| 9b | Field census | recount each county's fallow, grain and pasture strips off the map |
| 10 | Fertility | age the soil |
| 11 | Field reclamation | turn wasteland into usable fields |
| 12 | **Grain** | sow, grow or harvest, depending on the season |
| 13 | **Herd** | cattle births and deaths |
| 14–17 | Industry | weapons, then iron, then stone, then wood — **in that order** |
| 18 | Castle building | advance anything under construction |
| 19 | **Labour** | reassign every county's peasants to jobs, from scratch |
| 20 | Migration | move people between neighbouring counties |
| 21 | **Population** | births and deaths |
| 22 | Merchants | note which merchant is standing in which county |
| 23 | Muster | recount the men under arms in each county |
| 24 | Events expire | clear this season's event swings, so they last exactly one season |
| 25 | **Labour, again** | and once more, now that the newborns and the levies are counted |
| 26 | History | write this season's line into the 400-season ring |
| 27 | Ration preview | recompute each job's thresholds and what next season *would* cost |

**Scoring is not one of these passes.** It used to be listed here. `Score_RankRealms` is
called when the turn phase advances and when a realm's strength is recounted, not at the end
of the season — `docs/kingdom.md` §3.4.

Weapons are made **first**, before the ore is mined — so the blacksmith always spends last
season's iron.

**The labour pass runs twice**, and both times immediately after something changed how many
people there are. That is what keeps a county's nine job records summing to its population
exactly, every season, which is the invariant the whole record layout was proved from.

---

## 3. Happiness — the centre of everything

Happiness drives births, and births drive everything else. It is a running total, not
recomputed from scratch: each season a set of **deltas** are added to last season's value,
and the result is clamped 0–100.

The terms:

| term | how it works |
|---|---|
| **Tax** | `5 − rate`. A rate of 5 is free; below that you *gain* happiness, above it you lose |
| **Other counties' tax** | a table, not a formula. **Zero until rate 19**, then a slow slide to −15 at the maximum rate of 50 |
| **Health** | −10 diseased, −5 sick, 0 average, +1 good, +2 perfect |
| **Rations** | `3 × level − 8`: −8 at starvation, −5 quarter, −2 half, +1 normal, +4 double, +7 triple |
| **Ale** | +1 for every **10% of the population** you spend crowns on, cap +5 |
| **Army** | raising men costs happiness, scaled by what fraction of the county you took |
| **Events** | whatever the random event did |

An **unowned** county gets a flat bonus that an owned one does not, so the shipped
save has owned counties at 72 and unowned at 77.

**The tax panel's two happiness lines behave differently on purpose, and one of them looks
broken.** *This county* is `5 − rate` plus your realm's empire term, and it moves on every
click of the arrow. *Other counties* is the table above — **flat zero from rate 0 to 19** — so
over the whole range most players use, it sits at nothing and does not budge. That is the
panel being right. The line only starts moving once you are taxing above a
fifth, which is also the point at which your *other* counties begin to resent it.

This half of the mechanic is **human-only**: the highest
rate an AI lord sets in a hundred turns of our own long game is 12, so nothing an AI does ever
leaves the flat part of the table.

**And the tax panel can lie to you, in one specific way.** *"People pay N crowns"* is what the
county's population at that rate and that castle **would** hand over. It is **not** what
reaches your treasury, and the two come apart when a county's tax is *suppressed* — the
collection zeroes the take, and the panel goes on showing the same number as before. So a
county in that state reads as a healthy earner on its own panel while contributing nothing,
and the place to catch it is the treasury.

That is the game's own arrangement: the figure is computed by the panel's
refresh, which has no suppression test in it, and the take is computed by the collection,
which does.

Two things worth knowing because they surprise people:

- **Taxing at 19% costs your other counties nothing at all.** The empire-wide penalty is
zero until rate 20, and only reaches −15 at rate 50.
- **The tax ceiling is 50**, not 100.
- **The ale cap is for the entire game, not per season.** The county remembers the total
  happiness ale has ever given it and the bonus is clamped to `5 − that`. Nothing anywhere
  in the binary resets the counter, so once a county has had its five points, ale is worth
  nothing there again, forever.

---

## 4. Food, and why counties starve

Feeding a county happens in one pass:

1. Work out what the county needs: `population ÷ divisor × multiplier`, where the divisor and
   multiplier come from the ration level. Normal rations need one sack per ten people.
2. **Dairy first, and free.** Every head of cattle feeds **5 people** without being killed.
It is subtracted before anything else happens.
3. **The rest is split, not ordered.** A single percentage — the county's own setting — says
   how much of the remaining requirement comes from slaughtered cattle; the balance comes
   from grain. One head feeds 10 people, one sack feeds 6.
4. Each side is capped at what is in store, and if the total still will not fit the
   ration level drops and everyone is unhappier.

So it is a dial, not a queue, and it really is per county: in the shipped England save four
counties sit at 0% livestock and ten at 100%.

### The slider does nothing when the herd is big enough, and that is correct

**A county whose cattle can feed it on dairy alone eats nothing at all, and the dial has
nothing to divide.** Step 2 subtracts `herd × 5` people before step 3 runs; if that covers
the population, the remaining requirement is zero, no grain is eaten, no beast is killed, and
**every position of the slider produces the same numbers**. The thumb moves and the panel does
not, in the original.

England, turn one, county 8 is that county: 435 people and 101 head, so 505 mouths' worth of
dairy against 435 mouths. A player moved the slider there, saw nothing change, and reported it
as broken. It is not.

**The panel tells you with a number.** The
**Fed** row's third figure is *people fed by the standing herd*; when it is at or above the
county's population, the herd is feeding everybody, nothing is being eaten, and the dial has
nothing to divide.
the words that sound like it (*"Dairy produce feeds"*, *"RATIONS MET."*) belong to `L2.eng`
group 62, the ration screen that was cut. So the Fed row is the whole of the explanation, and
it is the first thing to look at when the slider seems dead.

The slider also **refuses to sit on a value that changes nothing**, which is the other half of
why it feels odd. If the county *is* eating its herd, moving the dial re-runs the food pass on
the spot; if the new setting kills the same number of beasts as the old one, the game walks the
value one point at a time looking for a setting that differs:

* dragging **the track** and finding nothing puts the dial **back where it was** — it springs
  back under the cursor;
* clicking **an arrow** does not stop at one point. It keeps stepping in the same direction
  until the number of beasts changes, so a single click can move the dial a long way.

Neither is a bug and both are `Ration_SetSplit` (`0x0043A5A9`); the point of the search is that
a dial with a hundred positions and perhaps six distinct outcomes should not let you park it
between two of them.

**A correction, because this section used to say otherwise.** It said the player could
reorder five foods, on the strength of the ration-screen text *"Click on a food to swap its
priority"* and the five foods beside it — *"Dairy produce feeds"*, *"Grain feeds"*, *"Sheep
feed"*, *"Cows feed"*, *"Barrels swilled."*

**Those strings are not the ration panel the game draws.** They are `L2.eng` group 62; the
panel is `Panel_Ration`, it reads group **87**, and it shows three foods. The code agrees:
the food pass has no priority list in it and the county record has no field for a food order,
for sheep, or for ale in store. Group 62 looks like a ration screen that was cut — though
that is an inference, and `docs/mechanics.md` says why it is weaker
evidence than it appears.

Armies standing in a county are **extra mouths at the county's ration level** — so they make
the bill bigger, and an unpayable bill drops *everyone's*
rations, soldiers and peasants alike.

Separately, an army whose men outnumber the county's entire larder starts starving: a
warning, then 10% desertion a season, then it dissolves.

### Cattle need tending

**Three labourers per head is full staffing.** Below that, the shortfall is added to the herd's
death rate; above it, the benefit caps at twice. A county with cattle and **no pasture at
all** loses half its herd — or all of it, if there are fewer than six head.

Crowding matters too, and it is `herd ÷ pasture fields` in four bands:

| head per field | the game says | births | deaths |
|---:|---|---:|---:|
| 1–10 | *Low herd crowding* | 14% | **1%** |
| 11–20 | *Average herd crowding* | 9% | **3%** |
| 21–30 | *Herd overcrowded* | 5% | **5%** |
| 31+, or no pasture | *Massive overcrowding!!* | 2% | **7%** |

*(The deaths column read 0.01% … 0.07% until it was checked against
`Herd_BirthsAndDeaths`. The rate is per **ten thousand** and it is applied to `herd × 100`,
not to `herd`, so it comes out as whole percent. A hundredfold error, and it made the whole
table look like a births table with a rounding error attached.)*

That is the whole point of the table: **an overcrowded herd dies seven times as fast and
breeds a seventh as often** — and at the worst band births and deaths are within a whisker of
each other, so an overcrowded herd barely grows at all. Small herds that are fully staffed
also get a birth bonus on top, so a handful of well-tended cattle recovers much faster than
the percentage suggests.

**Births and deaths are also seasonal, which nothing here used to say.** *"Do births depend on
the season?"* — yes, directly: **spring gives half again as many calves** and **winter takes
half again as many cows**, applied on top of everything above. Nothing happens in summer or
autumn beyond the ordinary rates.

**Crowding and staffing are separate axes, and this is the thing that surprises people.**
Crowding is `herd ÷ pasture fields`; staffing is `labourers ÷ (herd × 3)`. **A large pasture
with few milkmaids reads *Low herd crowding* and is badly understaffed at the same time** — and
because the shortfall is added to the *death* rate, that county can be losing double digits a
season while the panel shows the best crowding line there is. At zero labourers the death rate
reaches 34%.

Crowding is also drawn on the map, so you can see it without opening a panel.

**And the game does tell you when the herd is short-staffed — in four places at once.** The
same search that finds the milkmaid ceiling also finds the **break-even staffing**: the
fewest milkmaids at which births stop trailing deaths. Below it the county draws its milkmaid
count **red**, the sidebar's cow swaps to its *short* frame, the village cluster grows extra
unselectable icons for the people it wishes it had, and the minimap's labour overlay paints
the shortage band. A herd that is quietly dying is never drawn in black.

Two things about that number are worth knowing. It is capped by the population, so a county
of 150 people with 80 head asks for all 149 the search may name and is short whatever you do
— **the herd will shrink until the county can tend it**, and that is the design
fault. And it is *not* the same as the ceiling: between break-even and the ceiling the herd is
stable and growing, so a county sitting in that band is fine even with the slot not full. The
two coincide only for a herd that cannot break even at all. `docs/decisions.md`
C187, which is what a player asking *"I don't know why 16 cows are being lost
this season"* was owed.

**There is a ceiling on milkmaids, and for a small herd it is low.** A player: *"I had lots of
milk maids with low herd crowding and we were only getting 1 cow, and if I added more milk
maids they were idle."* Both halves are the same arithmetic. The dairy's labour ceiling is not
a formula the game stores — `Herd_LabourEstimate` **searches** for the fewest workers that
reach the best `births − deaths`, and assigns exactly that many. Six a head is as high as it
can ever go, because that is where staffing hits its 200% cap and births stop rising. But
`births = herd × birthRate ÷ 10000` is an integer division, so on a small herd the count stops
moving well before then and the search stops with it:

| herd | milkmaids it can use | calves a season |
|---:|---:|---:|
| 1 | **1** | 1 |
| 5 | **15** — three a head | 3 |
| 74 | 431 | 20, or 30 in spring |

So *"only getting 1 cow"* is the birth rate rounding down on a small herd, and *"more milk
maids were idle"* is the county having reached that ceiling — the sidebar puts a blue ring on
the cow the moment more people are assigned than the herd can use. **Neither has anything to do
with the pasture**: more fields lower crowding, which raises the *rate*, but the number of
animals the rate is applied to is still the herd.

One consequence worth knowing, because it looks like a bug and is one we keep on purpose: **a
smaller herd can outbreed a larger one.** The small-herd birth bonus steps down at 5, 10 and 25
head, and each step is worth more than the animal that crosses it. Fully staffed at low
crowding in spring, **4 cows give 7 calves and 5 give 4; 9 give 10 and 10 give 6; 24 give 16
and 25 give 10.** `docs/bugs.md` B98.

**What the sidebar's cattle figure includes.** The campaign sidebar's cattle row is `L2.eng`
group 220's *"Cattle, and change next season"*, and it is the **whole** change: births, minus
deaths, minus the animals your people are about to eat. The cattle job popup splits the same
arithmetic into the three lines it is made of — *Change due to farming* (births − deaths),
*Change due to eating*, and *Overall change* — and **the sidebar shows the third.** So a
negative number there with a healthy herd usually means your people are eating well, not that
your cattle are dying.

**It is a forecast of the farm, not of the year.** `Herd_LabourEstimate`'s tail is births,
deaths and the slaughter and nothing else — the weather's percentage swing and any random
cattle event are applied by `Herd_SeasonTick` when the season runs, and the forecast
does not see either. So the number the sidebar showed and the number the herd moved by will
differ whenever the weather was anything but fair, and that is the original's own behaviour

### Fields are painted on the map, and you start with none sown

A county owns up to twenty fields, and **what each one is being used for is a property of
the map tile, not of the county**. The county's "6 grain, 8 pasture, 3 fallow" is recounted
from those twenty tiles every time one of them changes.

**You paint them by clicking them on the campaign map.**
county panel. Clicking one of your own fields opens a small popup of three buttons — fallow,
grain, pasture — and clicking a tile that is waste or already being reclaimed offers two
instead: begin reclaiming, or abandon it. A field ruined by this season's drought or flood
offers nothing until the weather moves on.

Every county begins with **no grain fields at all**. That is what the first winter of a game
is for: a county that is not painted grows nothing, because sowing multiplies the number of
grain fields by the sacks it can afford, and nought times anything is nought.

Three consequences worth knowing:

- **Painting reassigns the county's labour immediately.** The game recounts the fields,
  works out how many farmers the new arrangement can use, and reallocates. Paint a field to
  grain and farmers appear on it in the same click.
- **An empty granary means no farmers.** The ceiling on grain farmers is worked out by
  asking how many people would improve the sowing, and sowing is limited by the seed in the
  store — so a county with no grain is told it has no use for a farmer. Buy grain *before*
  you paint.
- **A drought or a flood turns a field to waste, not back to fallow**, and waste has to be
  reclaimed — 800 units of work, at most a quarter of a field a season, so four seasons.

**Reclamation is paid for by the hour.** One unit of that 800 costs one worker-season, so
200 people is a quarter of a field and 800 is a whole one — and **a county with nobody on
reclamation reclaims nothing at all**, however many fields it has started. The gang works
the nearest-to-finished field first and moves on to the next when it is done, so putting a
handful of people on it finishes one field slowly.

### The crop has to be tended all year

Sowing is only the first of three demands the year makes on your grain farmers, and the
other two are just as capable of losing you the harvest:

- **In summer and autumn the crop is capped at what the farmhands can tend** — ten sacks a
  worker with *Advanced Farming*, two without. Sow a full crop, then move everyone off the
  fields, and you reap nothing.
- **At harvest it is capped again, and much harder**: with *Advanced Farming* only half your
  grain farmers count as reapers and each brings in three sacks, so **one and a half sacks a
  head**. A crop that took a hundred people to grow takes far more than a hundred to get in.
- **Fertility multiplies the crop, twice.** The soil rating runs −100 to +100 and is worth
  half of itself as a percentage at *each* of the two growing steps, so perfect soil reaps
  **two and a quarter times** what neutral soil does and ruined soil about a quarter. One
  fallow field per two grain fields is exactly break-even, and cattle fields do not count.
- **Ploughing a wheat field under in midsummer costs you a share of that year's crop**, in
  proportion to the fields you have left against the fields you sowed. Painting *more* grain
  mid-year adds nothing until the next sowing, except that a new field makes up for one
  ploughed under since: the cut applies only while you have fewer grain fields than you sowed.
  The map still draws every late field at the stage of the sown ones, so it looks as if it
  grows, and it takes no extra farmers. With *Advanced Farming* on it costs fertility like any
  grain field. `docs/bugs.md` B294. The list of the original's bugs (Options, Advanced, *The original's bugs*) can turn
  this off.

None of this shows up if you leave the labour dials alone, because the game recomputes how
many farmers the fields can use and reassigns people to them every single season. It shows
up the moment you move people off the land by hand.

The same click switches **industries** on and off: clicking a mine, quarry, forest or smithy
on the map toggles it. **[V]**, and confirmed by a
player from play before we had asked him: *"you can click on the forest or mine on the main
map to turn them off for that county. 'Forestry off'. 'Forestry On'."* Those are the game's
own words — `L2.eng` groups 228–237, ten one-string groups the toggle picks by arithmetic:

| industry | off | on |
|---|---|---|
| castle building | 228 *"Building off"* | 229 *"Building on"* |
| 0, wood — forestry | 230 *"Forestry off"* | 231 *"Forestry on"* |
| 1, iron — mining | 232 *"Mining off"* | 233 *"Mining on"* |
| 2, weapons — the blacksmith | 234 *"Blacksmith off"* | 235 *"Blacksmith on"* |
| 3, stone — quarrying | 236 *"Quarrying off"* | 237 *"Quarrying on"* |

The shipped `Readme.txt` describes the same mechanic in English a third time, from the other
end: *"turning a blacksmith on will reduce the resources available to other blacksmiths"*, and
castle construction *"'off'"* as the way to choose which castle gets materials first. The original does not
do that last one: `Castle_DeliverMaterials` (`0x00450CCD`) never reads the switch `[V]` (C454).

---

## 5. People

**Births are two numbers multiplied.** A base rate off a **population** ladder, scaled by a
**happiness** factor:

- The ladder falls as the county fills: 100% up to 40 people, 50% at 100, 20% at 500, 11% at
  1,100, and 2% by 2,000.
- The happiness factor is five coarse bands — **25%** below 26, **50%** below 51, **75%**
  below 76, **100%** below 100, and **120%** at exactly 100.

That ladder is the soft population cap players talk about: **at 2,000 people a county births
2% and Winter kills 8%**, so it cannot grow past it no matter how happy it is.

**Deaths** come from the health band plus the season, added together. A Diseased county in
Winter loses **43%** of its people in a single season.

**A plague adds to the deaths you were already going to have, not to your people.** It takes
20% (Summer), 30% (Spring, Autumn) or 40% (Winter) *of the season's deaths*, adds ten, and
never costs more than a fifth of the county. *Wedding fever* does the same to births, at 60%,
50%, 40% and 30% from Spring to Winter. The letter's *"N extra deaths."* is exactly that
number. So a healthy county in Summer, which was going to lose nobody, loses ten; a sick one
in Winter can lose much more; and a village of forty loses its whole fifth. Only these two
events move people.

**Dwellings on the campaign map follow the population** at the end of each season: none below
601 people, then one, two, three and four at 601, 1,001, 1,401 and 1,601, on the county's four
fixed plots in order. A county that shrinks loses them in reverse. A dwelling an army burnt
in a county not its own is rebuilt over three seasons, if the county still has the people for it.

**Migration** moves people between neighbouring counties, driven by the happiness gap. The
formula makes small gaps produce *nothing*: a county at 72 next to one at 77 moves nobody at
all, so the England turn-one fixture's numbers work out with no migration in them.

Peasants are assigned to **nine jobs**: grain farming, cattle farming, field reclamation,
castle building, iron mining, stone quarrying, wood cutting, blacksmith, and **Idle
Townsfolk**. A county without a mine shows the slot; it produces nothing.

The village draws them as **eight** clusters of people standing around the picture, not
nine, because **iron and stone share one** — a county's mine and its quarry are painted at
the same spot, and which one you see is which one the county has. Idle Townsfolk is the
cluster in the middle.

One icon on screen stands for `ceil(population ÷ 25)` people, so a cluster has
twenty-five slots.

### Nobody chooses their own job

You *can* move people, by dragging a box round some icons and clicking another cluster. But
between seasons the game **reassigns everybody from scratch**, twice, and your drag only
lasts as long as the numbers it was based on:

1. Each county keeps a percentage split — three numbers across the farm jobs and five across
   the industry jobs, each set summing to 100 — and a single percentage saying how much of
   the county is industry at all. Dragging peasants rewrites all of them from where people
ended up.
2. Each job also carries **two thresholds** the game works out for itself: how many workers
   it *wants* before it stops going backwards, and how many it can *usefully* take. Grain
   and cattle get real numbers by trying every possible staffing and seeing which pays;
   mines, quarries and forests are told "as many as you like"; a job whose resource the
   county has not got is told **nought**.
3. Then everyone is dealt out: each job gets its percentage of its half, or as much of it as
   its ceiling allows, and the leftovers are walked round the jobs that still have room —
   grain and cattle get five turns of the wheel to reclamation's one.
4. Whoever nobody can use becomes an **idle townsman**.

That last rule is the whole difference between a county you own and one you do not. An owned
county's forestry has no ceiling, so its spare people cut wood; an unowned county has no
forestry at all, so the same people stand in the square doing nothing. In the shipped save
that is 217 foresters and nobody idle, against nought foresters and 133 idle, from
identical populations.

**A job that is short is drawn short.** The workers it wants and has not got appear as extra
figures in the cluster that cannot be picked up, and the job's own panel prints its worker
count in red. Past the useful ceiling the surplus is drawn in the idle figure instead. Both
are how the interface says "you have this wrong" without a word of text.

**And "the idle figure" is meant literally: it is the same picture.** A worker past his job's
ceiling and an idle townsman are drawn with the *same sprite*, out of the game's own icon
table. So a mine full of surplus men and an empty square full of idle ones look identical,
the interface says they amount to the same thing.

### Switching an industry off, and switching it on again by accident

Each of a county's four industry sites — wood, iron, stone, the smithy — has an **on/off
switch of its own**, thrown by clicking the site on the map. Off is a real state and not
"nobody is working here": the production pass reads the switch, and a site that is off
is told its useful ceiling is **nought**, so the seasonal reallocation will not staff it and
anybody you put there is surplus.

**Dragging peasants onto the site turns it back on.** That is the part nobody guesses. The
drop is accepted — the men land in the job — and the same call sets the switch, provided the
county has that resource. So in practice you cannot hold a site switched off *with
men on it*: putting men on it is how you switch it on. A player described the off state as
*"basically the same as not having anyone on the mining area"*, which is the right description
of what you can observe and the wrong description of the mechanism — the switch is real, it
gates production, and it is impossible to see it clear and staffed at the same time.

Two corollaries worth knowing:

* **The resource is the guard and the switch is the effect.** Dropping men on a quarry in a
  county that has no stone does nothing at all — no switch, no production — and those men sit
  there drawn as idle figures for ever. That is the one case where a staffed site really is
  dead.
* **Castle building has the same switch**, at a different address, and it is thrown the same
  two ways: by clicking the castle on the map, and by dropping peasants on the castle cluster. In Enhanced
  the click opens the information panel on the castle instead (`docs/decisions.md` C454).

The tile panel — right-click a site on the map — says whether it is operational, which is a
read-out of exactly this switch.

---

## 5a. Two ways to lose a county without a battle

**Your empire must be in one piece.** At the end of every season the game works out which of
your counties are joined to which, and you keep only your **largest connected block, by
population**. Anything cut off from it declares independence that same season:

> *"Deeming itself too far from the heart of your empire, this county has declared
> independence and thrown out your officials."*

Two counties count as joined if they are on each other's **neighbour list** — the adjacency
the map was authored with. If two blocks are equally
populous the game keeps the later one it found, which in practice means you cannot rely on
keeping the half you expect.

**This is the cheapest attack in the game and it is easy to miss.** Taking the one county
that *bridges* an enemy's territory takes that county: everything on the far
side of it goes free at the end of the same season, without a siege, without a battle, and
without costing you a man. A lord holding a long thin realm can be halved by one well-chosen
assault, and the counties that fall off do not become yours — they become neutral, so you
have to go back for them, but so does he. The same rule runs the other way: **do not let
anyone take a county in the middle of yours**, and think twice before pushing a lone army
deep behind someone's lines, because a county you capture out there is cut off from *your*
empire and secedes at the end of the season.

You get told — *"Your lands divide."* when it is more than one — but the AI lords lose theirs
in silence. Nothing else about the rule treats you differently from them.

> **How well is this known?** Less well than everything around it. Every saved game we can
> test has each lord holding exactly one county, so none shows this rule doing
> anything. What it rests on is the code, the two messages above,
> one player's memory of counties seceding in play, and since then a run of the original from
> hand-edited saves that did what this section says (`docs/oracle-answers.md`). `docs/kingdom.md` §6.1.

**Or the peasants take it.** A human-owned county whose happiness stays under 25 climbs an
unrest counter one step a season, with a warning at each step — *"Murmurs of unrest."*,
*"Trouble in the county."*, *"Uproar in the shire."*, *"Revolution in your lands."* At the
fourth step **30% of the population walks out** and the county goes neutral. The mob is
unarmed peasants and it wanders the map like any other army.

Five details that decide whether you ever see one:

- **The clock starts on the second bad season, not the first.** The season a county first
  drops below **30** it gets a warning and nothing else — the warning and the counter are
  alternatives in the code, not both. So the revolt lands on the **fifth** consecutive
  season below 25, which is what the manual means by *"more than four seasons"*.
- **One good season wipes the counter completely.** Get the county back to happiness 25 and
  the count goes to zero, not down by one. A county you rescue and then neglect again starts
  from scratch.
- **A revolt needs somewhere to stand.** The mob is placed on a free road tile, or failing
  that a free patch of open ground, within three tiles of the county's centre. If every
such tile is occupied the county stays at maximum unrest and never rises.
- **A mob under 30 men vanishes.** `PeasantMob_Tick` (`0x00465486`) removes it, so a revolt in a
  county of fewer than 100 people takes the 30% and leaves no mob on the map `[V]`.
- **AI-owned counties revolt too**, and their lord is not told — the four warning messages
  are the human's only. What differs is the ladder, not the outcome: an AI county climbs
  only below happiness 1 and recovers between 11 and 40, so the peasants rise against you
  far more readily than against them.

> **How well is this known?** The mechanism is read out of the binary and the *"more than
> four seasons"* half is the manual's own words. A run of the
> original has since shown the season count, the wiped counter and the AI revolt as written (`docs/oracle-answers.md` *Revolt*);
> `docs/oracle-requests.md` §2 still wants the saves.

**And your army can leave you.** Miss the wages and your mercenaries go at once; miss them
again and your men start deserting; miss them for six seasons and *"Furious at their ill
treatment, all your troops have deserted. All your armies are disbanded."* Paying in full
once resets the whole ladder. A lord who is short pays nothing at all (B14); a network game takes what
he has.

---

## 6. How the score is calculated

Six weighted numbers, plus a bonus for gold. The weights are wildly uneven and that is the
point:

| what | weight |
|---|---:|
| **Castles held** | **×50** |
| Share of the map (percent of all counties) | ×10 |
| Mean county happiness | ×2 |
| Mean county health | ×2 |
| Total men under arms | ÷5 |
| Total population | ÷10 |

Then the treasury is added as a **bracket, not a rate**. The table clearly means three steps
— +50 over 2,000, +100 over 5,000, +200 over 10,000 — and **the shipped executable pays 50
for all three**:

| gold | bonus |
|---|---:|
| 0 – 2,000 | 0 |
| 2,001 and up | **+50** |

`Score_RankRealms` tests its *smallest* threshold first (`cmp gold, 2000; jle …`), adds the
50 and jumps straight to the next realm, so the 5,000 and 10,000 arms are reached only by a
treasury that has already failed `> 2000` — which is impossible. They are dead code. Verified
from the instruction bytes at `0x0049AED1`, not from the decompiler alone, and reproduced:
`l2_kingdom::tables::score_gold_bracket` pays 50 flat and carries the disassembly.

So hoarding past **2,000** crowns adds nothing at all, and the whole treasury is worth **one
castle**, not four.

**Castles outweigh everything else combined.** The standings screen shows the categories
separately — *Most counties, Most castles, Most troops, Most crowns, Happiest people, Most
people* — and then *Greatest noble* for the overall winner, or *undecided* for a tie.

**And the standings screen is not the score.** Reading it as a scoreboard is the mistake it
invites: the *Greatest noble* tab is the only one that shows the weighted score above, and
the other six show **one raw number each**, as a percentage of whoever is leading that one
category. You can be flying the tallest banner under *Most troops* and be last overall.
The categories are `+0x29` counties, `+0x4C` **finished** castles (a castle still being
built does not count, `Castle_BuildTick`), `+0x54` men in armies, `+0x118` crowns in the
treasury, `+0x0C` mean happiness and `+0x10` total population — six raw fields, none of
them weighted against another. `GreatestNoble_Value` (`0x00415E42`).

**Two years of it are a blank.** *Greatest noble* scores every lord a flat 2 while the year
is under **1270**, so it reads *"Greatest noble, undecided."* for the first two years of
every game whatever anyone has done — the categories beside it work from turn one. And a
category where every lord is level does not pick a winner either: it draws all five banners
at exactly half height and says *undecided*, which is what a turn-one game looks like on
every tab. `crates/l2-game/src/screens/nobles/mod.rs`.

---

## 7. The four AI lords

There are five realms and **four AI personalities**, because one realm is you. They are the
**Knight**, the **Baron**, the **Countess** and the **Bishop**, and they differ concretely:

| | best castle, and its price | builds at once | conscripts | offers alliance every |
|---|---|---:|---:|---:|
| Knight | royal, **10,000** | 4 | 30% | 12 turns |
| Baron | stone, 4,000 — never royal | 3 | 30% | 10 turns |
| Countess | stone, 2,000 — never royal | 2 | 40% | 8 turns |
| **Bishop** | **royal, 2,000** | **1** | **50%** | **4 turns** |

Each lord is offered only *some* castle types, and a type he is not offered is absent
from his ladder. The Knight builds palisades (200), Norman keeps
(1,000) and royal castles (10,000) and never a motte or a stone castle; the Bishop builds
Norman keeps at **100** and royal castles at 2,000 and nothing else.

**They are handed free gold every turn, and you are not.** Per turn, by difficulty:

```
Knight     0,  400,  700, 1200
Baron    100,  500,  800, 1400
Countess   0,  400,  700, 1200
Bishop   250,  600, 1100, 1800
You        0,    0,    0,    0
```

So the Bishop gets the most money *and* buys the most expensive castle at the lowest
threshold *and* builds only one at a time, concentrating it.

**The grants reward whoever is already winning.** This reads backwards to anyone expecting
rubber-banding, and it is verified in two separate tables:

- A realm holding **fewer than three counties** draws from a *smaller* gold table — the
  Bishop's 1,800 becomes 600. Being cornered gets you less, not more.
- The free people, cattle and grain go `d × 20 / 5 / 40` per county at one or two counties,
  halve at three or four, and stop **entirely** at five. A realm with no counties at all is
  gated out one level up and gets nothing, gold included.

### Diplomacy

Each pair of realms has a **standing**, −30 to +30. You can send seven things: a gift,
a compliment, an insult, an alliance offer, a termination, a request for help, or a request
to attack someone. Replies arrive on the recipient's next turn.

Three rules that catch people out:

- **Gold gifts ratchet.** Each gift is judged against the *largest you have ever sent*. A
  small follow-up gift costs you 8 standing — more than the best gift ever gains.
- **Compliments sour.** +15, then +8, then **−4 for every one after that, forever**.
- **An AI's opinion of you never heals.** It recovers +1 a turn towards other AIs and
  **never** towards a human player.

Alliances are exclusive — one at a time — and decay on their own through a grudge counter.
Two warnings, and then war permanently.


## 7a. Which lord flies which colour — the description and the rule

**A player, from play:** *"the game will always try to give the Knight yellow, the Countess
blue, the Bishop purple/pink — I can't remember for Baron — and it'll move a noble's colour
around if you pick it."*

Every colour in that sentence is right, and the Baron he could not remember is **black**. But
the sentence is a true description of what you see and a **false description of the rule**,
and the two come apart the moment you pick a colour in the middle. This section gives both
halves, because the description is the useful one at the table and the rule is the one a
reimplementation has to build.

### What you see

Start England, take red, and you get exactly what he describes:

| shield | colour | lord |
|---:|---|---|
| 1 | red | *you* |
| 2 | yellow | the Knight |
| 3 | black | the Baron |
| 4 | magenta | the Bishop |
| 5 | blue | the Countess |

Confirmed against `england-turn1.sav`: realms 2 … 5 hold shields 2 … 5 and lords 1, 2, 4, 3
— Knight, Baron, Bishop, Countess — which is this table exactly.

### What the game does  **[V]**

`Realms_AssignLords` (`0x0049CAAA`), in order:

1. Mark every **human's** chosen shield as taken. The colour comes off setup page 4,
   *"Choose your title and your shield"*, and is stored in the player record at
   `g_playerSlots + realm * 0x2C + 0x25` — the six-slot table `g_playerNames`
   (`0x00553D54`) is the `+0x04` of, so four bytes lower than the name.
2. Walk realms **1 … 5 in realm order**. For each realm that is not human, and while there
   are AI lords left to hand out:
   - **give it the lowest shield 1 … 5 that nobody has taken yet**, and mark it taken;
   - then **choose its lord from that shield**: `g_lordChoice[(scenario & 3) * 0x14 +
     shield * 4 + n]` for `n` = 0 … 3, taking the first lord no earlier realm has taken.
     The campaign (C269) and a network game (C390) use group 0 on every map, in place of `scenario & 3`.
3. Copy the shield's two text pens out of `g_realmColour` into realm `+0x08` and `+0x09`
   (§2.2a of `docs/screens-county.md`).

**The causality runs colour → lord, not lord → colour.** No lord has a preference and none
is consulted; the shield is handed out by *position in the walk*, and the lord is a function
of the shield. A default England game looks like preference because `g_lordChoice`'s group 0
leads slot 2 with the Knight, slot 3 with the Baron, slot 4 with the Bishop and slot 5 with
the Countess — the appearance of ownership is the table's first column, not a rule.

### Where the two readings come apart

**Take yellow — shield 2 — and the Knight does not move to another colour. He becomes the
black lord, and the Baron becomes the red one:**

| you take | realm 2 | realm 3 | realm 4 | realm 5 |
|---|---|---|---|---|
| 1 red | Knight yellow | Baron black | Bishop magenta | Countess blue |
| **2 yellow** | **Baron red** | **Knight black** | Bishop magenta | Countess blue |
| 3 black | Baron red | Knight yellow | Bishop magenta | Countess blue |
| 4 magenta | Baron red | Knight yellow | **Countess black** | **Bishop blue** |
| 5 blue | Baron red | Knight yellow | Countess black | Bishop magenta |

Read down the Knight's column and *"the game always tries to give the Knight yellow"* holds
in four rows out of five — so it is a good description. Read row 2 and it fails,
and it fails in a way no preference rule would produce: the Knight ends up on the colour that
was left when the walk reached him, and it is the **Baron** who takes red because red's own
candidate list names him first.

The derivation, for row 2: shields taken = {2}. Realm 2 is the first AI, takes the lowest
free shield, **1**; slot 1's list is `[Baron, Knight, Countess, Bishop]`, so it is the Baron.
Realm 3 takes 3; slot 3's list is also `[Baron, Knight, …]`, the Baron is gone, so it is the
Knight.

### The one place a lord *does* own a colour  **[V]**

There is a genuine per-lord preference table, and it is not on this path.
`g_battleLordShield` (`0x004D4CA8`) is two words per lord — `{preferred, alternate}` — and
`FUN_0042BA40`, which invents an opponent for a **custom battle**, reads it as *"if the human
already has my preferred colour, take my alternate"*:

| lord | prefers | falls back to |
|---|---|---|
| Knight | 2 yellow | 4 magenta |
| Baron | 1 red | 5 blue |
| Countess | 5 blue | 1 red |
| Bishop | 4 magenta | 2 yellow |

That is preference-then-fallback, exactly the mechanism the player described — and three of
his four colours are in its first column. It governs the skirmish and nothing else. Checked
against the fixtures: the battle triple and the turn pair all have the human on shield 5 and
the Baron on shield 1, which is the Baron's preferred colour taken because the human's 5 is
not it.

**So the player was remembering a real table.** It is per-lord, it is in the binary, and it
belongs to a different screen from the one he was describing.

### What we implement, and what we do not

`l2_scenario::newgame::assign_lords` is now the whole walk: the human's chosen shield marked
taken, realms 1 … 5 in order each taking the lowest free shield, then the lord out of
`LORD_CHOICE` keyed by that shield. `NewGame::shield` carries the choice, setup page 4's
click writes it (`FUN_00432EE6` → `FUN_00432FAB`, `docs/arms.json`
`0x00432EE6/pick-shield`), and it travels beside the seed
`l2_game::setup::Settings` — because a campaign row rewrites all twelve options and must
not rewrite the colour.

**This section used to say the opposite, and the sentence that mattered was the excuse.**
It read *"hard-codes the shield half as `shield = realm` … the gap is latent
live: `NewGame` has no shield field at all, so nothing can yet pick a colour to break it."*
The picker had been on the screen the whole time; what it lacked was a reader. A player:
*"I picked a colour and it didn't get honoured once the game opened."*
`docs/decisions.md` C130.

**No fixture can settle the table above.** All eleven `.sav` files this project keeps have
the human on shield 1 or shield 5 — never a middle colour — so none of them exercises a
collision that the two readings disagree about, and it is marked **[V]** from the walk
What *can* be checked, and now is, is the road: four tests in
`crates/l2-game/tests/newgame/main.rs` drive page 4 with real coordinates, take each of the five
colours in turn, press *Continue* and then *Start*, and compare the realms against this
table typed out by hand. The one row a save can confirm — the default — is checked against
`england-turn1.sav` in `crates/l2-scenario/tests/newgame/main.rs`, which now diffs both the
shields and the lords of the world built from `L2_maps.dat` against the world the original
program wrote.

---

## 8. Battle

Battles are real-time. Your men are drawn as **figures**, each standing for several real
soldiers, grouped into **units**.

- **Recovery is the only melee defence.** A figure can only be hit
once its recovery counter runs down, so slow-recovering troops are hit less often.
  Pikemen recover slowest and are the hardest to kill.
- **The heavy blow lands once per figure, for the whole battle** — 300 for macemen, 200 for
  knights, 100 for swordsmen, nothing for anyone else. At 100 hits per casualty, a maceman's
  opening swing kills three men outright.
- **Macemen and swordsmen have identical base damage.** They differ only in that opening blow
  (300 vs 100) and armour (12 vs 35) — glass cannon against durable.
- **Armour only stops missiles.** It is never read during a melee exchange.
- Siege engines take 160 hits per casualty where everyone else takes 100.

The AI runs on **one number**: its total strength as a percentage of yours, minus 100,
recomputed every 101 frames with a random jitter. Field units attack when it is above 5;
castle garrisons sortie only above 260, which is close to never.

---

## 8a. How a game ends, and what a campaign is

**A game ends one way: somebody runs out of everything.**
target and no date. A realm's *strength* is

> **strength = 3 × counties held + 1 × armies**

recounted at the top of **every** realm's turn — the human's included — and a realm whose
strength comes out zero is out of the game. Armies only: merchants, transports and peasant
mobs are in the same array and do not count.

The messages are asymmetric, and the split is on **"is this me"**
human":

| who died | what is raised |
|---|---|
| you | group 224, *"Defeat!"* — *"You have fallen from your once-mighty position…"* |
| an AI | group 194, *"Foiled again."* |
| another human, in a network game | **nothing at all** |

**You win when the last opponent's obituary is shown.** That is worth reading twice, because
it is not where you would look for it. The victory is not decided by a rule at the end of the
turn; it happens in the *message window*. When any elimination notice is displayed and no
realms but yours are left in play, the window enqueues group 225, *"Victory!"* — and when
*that* message is dismissed, the game is over. There is a second path in `Score_RankRealms`,
which crowns whoever is left when the ranking table has one live entry; if that realm is an
AI it gets group 195, *"Just call me king."*, once, and the *next* time the function runs it
sends you the Victory message instead — in a game you have already lost.

The outcome is one byte: **10 won, 11 lost**, and screen `0x1C` reads it.

### A campaign is eight maps and nothing carries between them

Pressing OK on the between-maps screen calls **`Game_NewGame`** — the same function the front
end calls. No gold, no armies, no counties, no diplomacy survives a map boundary. Three
numbers do: which of the two campaigns, how many of its maps you have won, and how the last
one ended.

The first campaign is **Quaintville, Rose, Ireland, Italy, England, France, Crusades,
Germany**; the second is **Australia, Central Am., S. America, U.S.A., Imperium, The World**
and is six maps because its counter starts at 2 and the same "counter < 8" test ends it. The
difficulty climbs 0, 0, 1, 1, 2, 2, 2, 2 and the starting purse is 5,000, 2,500 or 1,000 —
resetting to 5,000 at the top of each difficulty tier. A loss
does not advance the counter, so you fight the same country again.

---

## 8b. Sieges

**A county holding both a castle and a garrison cannot be walked into at all.** That single
rule is why sieges exist: the game's own errata say it in as many words — *"If a garrisoned
castle is present in the county, it must be attacked instead of the county town to gain
control of the county."* Run out of undefended counties and you have run out of ways to
win.

**Siege engines are built on the spot, not carried.** You march up, and the whole army
spends its seasons building:

| | man-seasons each | most you may order |
|---|---:|---:|
| catapult | 200 | 4 |
| siege tower | 200 | 4 |
| battering ram | 400 | 2 |

A season of work is **one point per man**, so the wait is `ceil(work ÷ men)`. A 43-man army
building one catapult waits five seasons; a 400-man army building two towers is ready next
season. Ordering more of one kind is not free and ordering a cheaper kind is not weaker —
each row maxes out at the same 800 man-seasons.

**The army is pinned while it builds**, in the sense that matters: *any* successful move
order lifts the siege. The *"Lift the siege?"* prompt is a warning, not a veto.

**Castles below a Norman keep can be stormed bare-handed; nothing above one can.** Order no
engines against a stone or royal castle and your captains refuse outright — *"you must
build some siege engines to besiege this castle"* — and the siege is lifted, not stalled.

**The castle is worth 160 %, 200 %, 250 %, 320 % or 400 %** of the garrison's strength, by
castle size, when a siege is settled by arithmetic. That multiplier is
the whole of what a castle is worth on the strategic layer, and it is steep: 43 men against
a 149-man garrison in the *smallest* castle in the game lose without killing 20 of them.

**The defenders get boiling oil** — 1, 2, 3, 4 or 6 pots by castle size — and only the
defenders. The attacker's engines and the defender's oil exist for the length of the battle
and no longer; nothing survives it.

**In the battle itself there are three ways to take a castle.** Break the gate (20,000 hits,
one-shot — a battering ram is worth 20 men a frame at it, so one ram opens a gate in a
thousand and one frames where a lone swordsman needs twenty thousand and one); chew through the rampart
(5,000 hits a patch, and the counter resets, so a wall can be breached repeatedly); or
**get one man to the keep's door**, which ends the siege with the garrison
untouched. And if the attacker runs out of engines with no breach, a small castle sends him
back to try again and a large one has beaten him.

**Losing an assault does not destroy the besieging army.** It loses its siege and keeps its
men — so sieges are attritional.

**The AI lords each besiege differently**, and it is fixed per lord:

| | orders | man-seasons |
|---|---|---:|
| the Knight | four siege towers | 800 |
| the Baron | one ram, two towers | 800 |
| the Countess | three catapults, two towers | 1,000 |
| the Bishop | the same | 1,000 |

The Countess and the Bishop add a ram against a stone or royal castle late in the year,
taking them to 1,400. **The Knight is the only lord who brings no artillery.**

---

## 9. Where this is *not* the whole story

Things the engine does not yet do, so this document describes the original:
the castle designer, the castle's own layout on the battlefield (ours is a plain concentric
keep and is marked as ours wherever it is drawn), most of the interface, and merchants and
transports as things that move. `docs/mechanics.md` tracks what is implemented against what
is known.

And a standing caution, learned twice the hard way: **the England turn-one fixture exercises one narrow
slice of these rules.** Every county in it sits at tax rate 0 with a well-staffed herd, which
is exactly why two wrong rules survived **932 passing tests** — a frozen figure, the size of
the suite on the day it happened (`docs/decisions.md` C26), not a current count. A rule that looks right in the
save may still be wrong everywhere else.
