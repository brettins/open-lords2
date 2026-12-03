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
invariants the 44 shipped maps keep (#49):

* InnerRealm: county 8 has no castle plot.
* Patches V2: counties with 3 or 5 `0x10` dwelling plots instead of 4.
