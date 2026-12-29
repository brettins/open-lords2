# Answers from the original — issue 10

One reporter with a Steam copy of the original ran most of `docs/oracle-requests.md`; the full
text, with every table, is [issue 10](https://github.com/brettins/open-lords2/issues/10). This
page holds what each answer settles and where our reading of it differs from the report's.

**Marks.** *Played* is unedited play. *Edited* is a save changed by hand before the turn was
ended. **[V]** here means the observation agrees with a rule read from the binary separately.
The saves are with the reporter, not in our fixtures, so no test reads them.

| request | answer | how | our rule |
|---|---|---|---|
| §1 averages | realm `+0x0C`, `+0x10`, `+0x14`, `+0x29` are the mean and totals of three counties, rounded down. `+0x58` was read with three equal meters, so it proves nothing | edited | agrees [V], `docs/kingdom.md` §2 |
| §1 tax | local term `5 - rate`, empire term −15 at 50%, −5 at 35%, 0 at 0% | edited | agrees [V] |
| §2 revolt | all four rules, below | played, edited | agrees [V], `docs/kingdom.md` §6 |
| §3 bankruptcy | the whole ladder, below | edited | agrees [V], `docs/kingdom.md` §7.4 |
| §4 foraging | grain drawn in six county-seasons, below | edited | agrees [V], `docs/armies.md` §3.3 |
| §5 secession | cut-off counties go neutral, the most populous block survives, an AI lord loses his in silence | edited | agrees [V], `docs/kingdom.md` §6.1 |
| §6 neutral purses | eight purchases in 24 seasons, below | played | agrees |
| §7 weather | *Flooding* leaves dryness at 30, *Drought* at 70; a flood is announced with *Advanced Farming* off too | played; the drought on the player's county edited | agrees [V], `docs/kingdom.md` §7.3 |
| §8 AI farms | no fields or styles reported. In 35 seasons of the first campaign level the AI took no unowned county | played | bears on §16 |
| §9 endings | a win and a loss both end the session, below | loss played, win edited | see below |
| §10 | no castle designer in this copy; `mapl2.exe` edits battlefields only. Two AI counties fell to nobody in play, revolt or empty land not told apart | played | — |
| §11 sounds | six lines, below | machine transcription | — |

## Revolt (§2)

- Germany, played: happiness 33, 20, 7, 0, 0 gave no letter, *Uncertain times*, then counter 1, 2, 3
  with their letters, and *Revolution in your lands* the season after. That is the fifth season counting from *Uncertain times*.
- A county at happiness 40 with counter 3 read counter 0 and warning 0 after one turn.
- Player county of 713: a mob of 213 (30%), no weapons, morale 50, owner 6, kind 2; the county goes
  to owner 0 with counter 0. AI county of 643: a mob of 192, no letter.
- An AI county at happiness 6 with counter 3 stayed at 3: the dead band of `AiUnrestDeadBand`.

## Bankruptcy and wages (§3)

- Three slots of 100 men, never paid: 100, 90, 81, 73, 66, gone. The *Mutinous troops* season costs
  its tenth as well.
- Paid in full, the men stayed at 81 and no letter came for five seasons. Broke again, the ladder
  restarted at *Unpaid troops*.
- Mercenaries left on the first unpaid season. *Mercenaries desert!* replaced *Unpaid troops*, and
  the regulars lost nobody that season.
- A human's 150 hired men cost `men / 4` with everyone else's: 5 + 150 men, 38 crowns. The hire screen quoted
  75. The hire price was taken once.

## Foraging (§4)

One army in one county, starting at 169 people and 50 cattle, *Army foraging* on. Grain drawn, against
`DivCeil(people + soldiers - 5 × cattle, 6)`, which is `Ration_Apply`
(`0x0044DF5F`) with dairy first and, at a slaughter share (`+0x15F`) of 0, grain for the rest. The report does
not give the share; 0 is what fits [I]:

| soldiers | people | cattle | rule | observed |
|---:|---:|---:|---:|---:|
| 300 | 169 | 50 | 37 | 37 |
| 800 | 169 | 50 | 120 | 120 |
| 300 | 127 | 43 | 36 | 36 |
| 800 | 127 | 43 | 119 | 119 |
| 800 | 169 | 0 | 162 | 162 |
| 800 | 169 | 200 | 0 | 0 |

**The report reads this as soldiers eating cattle first, one head to 12 men. That is not the
rule.** Dairy feeds five a head, soldiers and people alike, and kills nothing; the 81 men who cost no grain are
250 dairy rations less 169 people. The herd did fall, by 7 of 50 and 67 of 200. We take those for
herd deaths (`docs/kingdom.md` *The herd needs tending*) [I]: the county's pasture and herders were not reported. The
43 cattle of the second season are 50 less those 7 [I].

With foraging off the same armies drew nothing. A hungry army's ladder in the field and at home was
the same: a warning, then a tenth a season.

## Neutral purses (§6)

24 seasons of England bought eight times. The richest purse reached 6,031 crowns. Our engine, run 24
turns from `england-turn1.sav` on 2026-12-29, bought nine times and reached 5,389. The games differ
in shield and setup, so equal counts were not expected. `docs/decisions.md` C149's eight purchases
in sixty turns were counted on an older engine.

## The end of a game (§9)

- A loss in a campaign restarts the level; in a custom game it returns to the main menu, as *Victory!* does. So no turn is played after either, and the "lost for one turn, then won
  for ever" state of a headless run is not reachable by a player.
- A realm with one county and no army, or one army and no county, is alive. Unowned land does not
  hold back a win. Both follow from `3 × counties + armies` (`docs/kingdom.md` §8.4) [V].
- Four lords eliminated in one turn gave three *Foiled again* letters and then *Victory!*. Why the
  fourth letter is missing has not been read, nor compared with ours.
- **A finished game stays finished through a load**, until a new game or a restart: the first letter
  dismissed goes to the end screen. `docs/bugs.md` N345.

## Six sounds (§11)

| file | words heard |
|---|---|
| `S021_01.wav` | *"All your people are fed by dairy, my lord."* |
| `S021_02.wav` | *"Your people are starving, my lord."* |
| `S033_01.wav` | *"Send supplies to which county?"* The first words were heard unclearly |
| `S033_02.wav` | *"Click on the county you wish to view."* |
| `S017_01.wav` | *"Split this army."* |
| `S011_02.wav` | *"Please enter your name and select your shield."* |

## What nobody had asked for

- **Autocalc: 13 of 13 field battles as `Battle_AutoResolve` (`0x004AAD07`) reads**, including a ratio of exactly 110
  (keeps 20%) and a tie (the attacker wins). Three castle assaults match 160%, 250% and 400%. Edited. [V]
  `docs/armies.md` §7.2.
- **Siege work:** 147 men took 3 seasons for one ram and 6 for two, `ceil(400 / 147)` and
  `ceil(800 / 147)`. Played. [V]
- **Random events:** 138 across 285 saves, all in the human's counties. [V] `docs/kingdom.md` §8.1.
- **Reloading and events.** The dice, `g_randStateA` and `g_randStateB`, are in the save, and
  `Battle_Frame` steps them once a game tick in a single-player game [V]. So a reload repeats an
  event only if the same number of ticks passes before the turn ends [I]. That fits a report of
  11 saves in 12 repeating and one flooding on 5 reloads of 14.
- **A long march needs its order again each season.** `Units_ResetMoves` (`0x004651B9`) clears
  `moving`, and `Army_Tick` (`0x0046521F`) sets it again only for an army no player drives. [V]
- **Realm totals in `lastturn.sav` are one turn old**, and the first End Turn after a load kept them. Not
  compared with ours.
- After the split in §5 the AI's surviving county read castle type 5. Not explained.
