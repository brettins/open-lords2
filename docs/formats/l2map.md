# `.l2map` — one community map in a file

The format of the community map editor's exported maps (L2EditII, 2018; the
obsidian-storm map packs). `Lords2.exe` never reads one: a player installs a map by
writing it into `L2_maps.dat` slots 24–39, `L2.eng` groups 100/101 and `map07…map10.pl8`,
which is all a "map pack" is. We read the file directly (`l2_formats::l2map`).

**[V]** for every claim below, measured on 21 files from three authors on 2026-11-28
against `Lords2MapPackUpdated.rar`, whose `L2_maps.dat` differs from the shipped one in
slots 24–39 and nowhere else.

## Layout

| Offset | Length | Contents |
|---:|---:|---|
| `0` | 32,961 (`0x80C1`) | one `L2_maps.dat` slot (`maps.md` §1.1) |
| `0x80C1` | 49,345 | the slot's quarter of a `mapNN.pl8`: five frames' pixel data |
| `0x140C2` | rest | 18 NUL-terminated strings |

Every file's binary part is exactly 82,306 bytes; only the strings vary.

**The slot.** Twelve of the files are byte-identical to the pack's slots 24–39
(Austria = 24, Arbitration = 29, …, Westeros = 39); the other nine are not in the pack.

**The minimap quarter.** `mapNN.pl8` is a 328-byte header (8 + 20 frames × 16) and four
of these 49,345-byte runs, slot `s` at `328 + (s & 3) × 49,345` — checked at quarters 0,
1 and 3 of the pack's `map07`, `map08` and `map10`. The header and all twenty frame
entries are byte-identical across `Map01…MAP15.PL8` and the pack's four, so a quarter's
frames sit at fixed offsets:

| Frame | Size | Shape | Offset in the run | Used by us |
|---:|---|---|---:|---|
| 0 | 128 × 128 | raw | `0x0000` | county id per pixel — `Minimap::counties` |
| 1 | 128 × 128 | raw | `0x4000` | shade per pixel — `Minimap::shades` |
| 2 | 64 × 64 | raw | `0x8000` | not read |
| 3 | 64 × 64 | raw | `0x9000` | not read |
| 4 | 65 × 129 | raw | `0xA000` | not read |

**The strings**, in order: the map's name (`L2.eng` group 101 at the slot), the name of
county 0 (the land outside every county — "Empty Lands", "Laguna"; the editor's default
is `CTY0 unused map here`), then counties 1–16 (group 100 at `slot × 20 + n`). A county
the map does not use keeps the editor's `CTYn`. Group 100's indices 17–19 of a slot have
no string here.

## What the files do that shipped maps do not

Every one of the 24 distinct maps (the 21 files, and Britannia, Gauntlet and InnerRealm from the pack) passes `l2_scenario::newgame::build`. Two break
invariants the 44 shipped maps keep (custom-map county invariants, issue #49):

* InnerRealm: county 8 has three bare `0x80` tiles, `(48,36)`, `(49,36)` and `(49,37)`, and no fourth.
* Patches V2: county 7 has 5 `0x10` dwelling plots and county 11 has 3 instead of 4 (`New_Patches.l2map`);
  the other copy, `New_Patches (1).l2map`, also has 3 in counties 1 and 13.

**What the original does, and we copy.**

* **A short castle plot.** `County_FindCastleTile` (`0x00468121`) stamps terrain `0x14` on every bare
  `0x80` tile it meets but returns 0 unless it met four, and `Counties_PlaceSites` (`0x00468D4F`)
  stores that 0 as `castleTile` (`+0x78`). `castleX`/`castleY` (`+0x74`/`+0x75`) are the first tile it
  stamped, or, with none, the town anchor. **[V]** InnerRealm county 8 read out of the real game's
  `lastturn.sav` (Lords2.exe 1.03 under Wine, headless, a new custom game on the pack's slot 28):
  `castleTile` 0, `castleX`/`castleY` `(48,36)`, the three tiles `0x14` and `(48,37)` a road tile.
  `Castle_StampTile` (`0x0046826C`) and `Castle_ClearTile` (`0x00468349`) then work on tile offset 0:
  a castle ordered there is drawn on the map's top-left 2×2 `[I]`: `Castle_StampTile` has no zero guard `[V]`; the drawing follows, and the county's own plot is not built on.
* **Three dwelling plots.** The fourth `dwellingPlots` slot (`+0x8C`) is never written and `Game_NewGame` zeroes the county records, so it is 0, tile 0 `[V]`.
  `County_UpdateDwellings` (`0x004684C6`) walks all four slots with no zero guard, so tile 0 is raised
  or razed with the county's population `[V]` read from the function, not watched. Ours does the same
  (`CampaignMap::update_dwellings`, #429).
* **Five dwelling plots.** The fifth offset lands on `fieldProgress[0..2]` (`+0x90`, `u16[20]`).
  `County_CollectFieldTiles(1)` (`0x0046DA4B`) clears all twenty at new-game setup, after
  `Counties_PlaceSites` and before anything reads them, so the overrun is inert `[V]`; we drop the fifth.
* **Not read.** Patches V2 was not started in the original: with its slot installed, Lords2.exe
  stopped answering as soon as the custom-game list selected it (cause unknown).
