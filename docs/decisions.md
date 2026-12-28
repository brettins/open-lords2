# Decisions and corrections

Append-only. The corrections matter as much as the decisions — they stop us re-deriving
conclusions already tried and found wrong.

## Decisions

**D1 — Reimplement the engine; don't build a mod framework on the original.**
A hook-based framework would have taken weeks rather than years, but it is permanently
bounded by the 1996 binary: 256 colours, DirectDraw, fixed resolution. The goal is an
OpenXcom-style moddable engine, so the ceiling matters more than the speed.

**D2 — Incremental replacement, not a big-bang rewrite.**
Each subsystem is reimplemented behind a seam and verified against the original, so
something runs and is verified at every step. This is unusually workable here: no ASLR
plus ~955 KB of game state in fixed `.data` globals means our code can read the original's
live state directly. We don't need to replicate the whole world model before testing one
piece of it.

**D3 — Rust for formats and engine; MSVC C++ only if in-process hooks are needed.**
Binary parsing is Rust at its best. A hook DLL living inside a 32-bit 1996 process is the
one place C++ is less friction.

**D4 — `winit` + `pixels`; not SDL, and definitely not a game engine.**
This is a software-rendered 8-bit palettized 640×480 game. Its entire renderer is a byte
array plus a blitter — roughly 300 lines. We must own a plain `Vec<u8>` framebuffer,
because the endgame is diffing our output against the original's pixel for pixel. An
engine that hides the framebuffer behind a render graph actively fights that requirement.
OpenXcom chose SDL in 2010, when the pure-Rust option didn't exist; that's not evidence
for SDL today.

**D5 — MIT licence; GPL-3 prior art is reference-only.**
Formats are facts and not copyrightable, so their documentation is usable. Their code is
not. See `CLAUDE.md`.

**D5a — OPEN, and not ours to settle: Smacker decoding forces an LGPL choice.**
D5 says "MIT" without qualification. That may not survive contact with the 45 `.smk`
videos.

There is **no permissively licensed Smacker decoder**. `libsmacker` has been LGPL-2.1
since January 2020; the `smk` Rust crate is a declared port of it and is LGPL-2.1 too;
FFmpeg's decoder is likewise unavailable to us on permissive terms. The only public-domain
implementation parses headers and has no codec at all. Transcoding at install time is not
an escape hatch, because transcoding needs a decoder.

**Corrected: transcoding *is* an escape hatch, and probably the right one.**
An earlier revision here said transcoding is no escape because it needs a decoder anyway.
True, but irrelevant — the distinction is **linking versus invoking**. Copyleft obligations
attach to a decoder linked into our binary. They do not attach when the *user* runs a
separate program on their own machine. So a one-time install step that shells out to an
external FFmpeg leaves our binary permissive, and the transcoded files stay in the user's
own directory, which also keeps us clear of the game's copyright.

That yields four options, not three:

1. **Transcode at install via external FFmpeg.** Our binary stays MIT. Costs an install
   step and a dependency on a tool the user supplies.
2. Link an LGPL decoder — workable, but adds notice obligations and, for the one candidate
   crate, an unmaintained dependency with a bug to patch around.
3. Write a Smacker decoder from the format description. A project in itself.
4. Ship without in-game video.

Option 1 has an especially clean variant: the videos are 8-bit palettized at 12 fps and
small resolutions, and our engine already works in palette indices. Transcoding to a
trivial palettized format of our own means **no third-party decoder at runtime at all** —
only our code. The install-time tool does the hard part once, outside our licence boundary.

**Still the user's call**, because it trades a licence constraint for an install step.

If we do adopt one, put it behind our own trait in a leaf crate so swapping it later is a
one-crate change. Note also that the `smk` crate is unmaintained (single release) and has a
real bug — one shipped video dies on a spurious overlap guard — so adopting it means
carrying a patch.

**D6 — Node prototypes are disposable.**
Node answered "can we read this data at all?" quickly. Rust is the implementation. The
Node decoders survive only while they're useful as a porting check.

**D7 — The Node decoders and the differential harness are retired.**
They were built to validate the Node → Rust port, and they did that: 21,344 frames
byte-identical, plus a mutation test proving the harness could actually fail. Once
Rust gained isometric support the two implementations diverged on 2,534 lines — not
a bug, just Rust outgrowing the prototype. Keeping a prototype that silently
disagrees with the real implementation is a liability, and re-porting isometric
decoding into throwaway JavaScript would have added no confidence: two
implementations by the same author on the same day are correlated, so agreement was
always weaker evidence than it sounded. The end-offset invariant, which is a
property of the data rather than of our code, is the stronger check and it lives in
the Rust corpus test.

**D8 — The oracle is driven by code injection, not by synthetic input.**
Phase 5 originally assumed we could drive the original game through its UI and compare
what it did. That is blocked, and the block is empirical rather than theoretical:

- Synthetic input needs window focus, and `SetForegroundWindow` fails silently from a
  background process. Posting `WM_KEYDOWN` directly does not help — verified by minimising
  a window so it could not be focused, then posting keys: no events arrived.
- A fullscreen DirectDraw game generally captures as pure black, so the screen cannot be
  read either.
- Every process spawned to *attempt* input risks stealing focus from the game, which both
  blocks input and, during startup, crashes it outright. An agent tasked with visual
  comparison got the game to its start screen and then stalled; the game's own
  `status.txt` ended `Minimizing. / Paused. / Not active.`

What does work, and needs no focus at all: **reading the game's memory from another
process** (`tools/probe.ps1`, verified against a live `Lords2.exe`), and **running our own
code inside the process** via a `ddraw.dll` proxy. The game imports exactly one function
from DirectDraw, so the proxy is small.

This makes the proxy loader more important than it looked, not less: it sidesteps input
entirely. Differential testing should call the original's functions and read its state
directly rather than pantomiming a player.

**Corollary on the read-only rule:** a proxy DLL has to sit beside the executable, but
`CLAUDE.md` rule 2 says the installs are read-only. Resolve it with a sibling directory of
**hard links** to the original files plus our own DLL — no copying, no space, and the
install stays untouched.

**D9 — A conversion between two crates that may not know about each other gets its own
crate.**
`l2-kingdom` must have no loader, no I/O and no knowledge of a byte layout: it takes plain
data, which is the property that lets a lockstep peer, a replay, a mod and a test all reach
the same state by handing it values. `l2-formats` must stay dependency-free and parse
bytes; teaching it about counties would point the dependency arrow backwards. Importing the
shipped scenario needs both vocabularies, so it belongs to neither.

`crates/l2-scenario` is the seam, and it is the only crate in the workspace allowed to know
a file format *and* a simulation. `Scenario` is plain data in between, with two
constructors that are two different products: `kingdom()` is load-a-save, `starting_kingdom()`
is new-game-on-this-map. A save it has misread is refused — a bad owner, weather, neighbour,
county count or local player each has its own error — because the arithmetic in
`Save::open` having closed is exactly why a surprise at that level should stop.

The cost is one more crate and a **dev-dependency cycle**: `l2-kingdom`'s tests dev-depend
on `l2-scenario`, which depends on `l2-kingdom`. Cargo permits this precisely because a
dev-dependency is not part of the library's own graph, and it is what keeps the
reproduction test where it belongs — next to the rules it is testing — without the library
gaining a dependency it must not have.

**D10 — Our own save format writes through `l2-net`'s canonical encoder, not its own.**
`crates/l2-kingdom/src/save/mod.rs` is the format we write, as against the original's memory
dump that `l2-formats` reads. `docs/netcode.md` §5 and §6 already required a byte-exact
encoding of simulation state — for the tick checksum, the late-join snapshot and the desync
dump — so a second encoder here would mean a save whose bytes and a checksum whose bytes
could disagree, which is the failure `canonical.rs` exists to prevent. The save's trailer
*is* the state checksum, and a test asserts it. Two of the four determinism rules come free
with the type: `Canonical` has no method that writes a float and none that writes a
`usize`.

The header carries a magic, a version and a **ruleset fingerprint**. An unknown version is
refused rather than reinterpreted. The ruleset is fingerprinted rather than stored, because
`Tables` is what a mod replaces and a save carrying its own copy would silently override
whatever mod set the player has enabled: the rules come from the mod layer, and the save
only checks that they are the same rules.

**D11 — A saved game is `l2_kingdom::save` plus ten fields; it lives under the user's
profile; and its extension is `.l2sav`.**

D10 settled the *world's* encoding. A saved **game** is that file with a short prefix —
the ten plain fields `l2_game::Game` adds on top of `Kingdom`: the local player, the map
slot, the realm colours, the selected county, the county anchors, last turn's treasuries,
the last season's report and the turns played. `l2_game::save` writes that prefix through
the same `Canonical` and then calls `l2_kingdom::save::encode` for the rest, unchanged, so
there is exactly one kingdom encoder in the workspace and no way for a save and a lockstep
checksum to disagree about how an integer is spelled.

**Two version numbers, and both refuse rather than guess.** The prefix has its own, and the
world keeps `l2_kingdom::save::VERSION`. Either being unfamiliar names itself and stops;
neither is ever read on the assumption that the fields happen to line up.

**Saves live in `%APPDATA%\open-lords2\saves`** (`$XDG_DATA_HOME/open-lords2/saves`
elsewhere), overridable with `LORDS2_SAVES`, and the directory is created on the first
write. Three places were considered and rejected: *inside the game install*, which rule 2
forbids and which is where the original's volatile `lastturn.sav` already lives; *inside
the repository*, where `.gitignore` and the census both refuse it; and *beside the
executable*, which works for a portable build and fails for an installed one because
`%PROGRAMFILES%` is not writable by the player.

**The extension is deliberately not `.sav`.** Theirs is an unversioned memory dump whose
schema comes out of `Lords2.exe` and which we read as an oracle; ours is a versioned format
we write. Writing *their* format is a separate job that nothing needs yet. `.l2sav` also
keeps `*.sav` in `.gitignore` meaning exactly one thing.

## Corrections

**C1 — "The PL8 format is fully decoded."** Claimed after one sprite rendered correctly.
The corpus check immediately found 153 of 291 files failing. *A single working example
proves nothing about a format.*

**C2 — "All 23 `raw:2` files fail, so sub-mode 2 changes the raw layout."** Wrong. The
count of `raw:2` files and the count of failures were both 23, and that coincidence was
over-read. 13 of those files decode correctly.

**C3 — "The three blitters are the three storage modes, so mode 2 is raw with a row
stride."** Wrong, and retracted. `Clip_Horizontal` sets that selector from clipping
geometry; the blitters are unclipped / clipped-left / clipped-right variants of the same
copy. Three functions happened to match three modes and a plausible story assembled
itself. *Decompiler output invites exactly this error.*

**C4 — Frame count reported as 16,638.** That was the Node checker counting frames inside
files that later failed validation. The figure quoted as the correction, 16,435,
does not reproduce either; an audit could recover neither number. The count that
matters now is 21,344 frames across all 291 files, which does reproduce.

**C5 — Assumed no prior art existed.** The single largest waste of effort so far. The PL8
format — including the per-frame tile-type byte that governs the "unknown" storage mode 2 —
is documented in the GPL-3 `pl8image` package, and `L2_maps.dat`'s slot structure in
OpenLotR2's docs. Both were found by a five-minute search *after* days of equivalent work
had been commissioned. **Search for prior art before reverse-engineering anything.**

**C6 — "Header byte 1 is a sub-mode."** It is the **map zoom level**: 0 → 58×30
tiles, 1 → 26×14, 2 → 10×6, correlating perfectly across all 32 isometric files.
Related: reading bytes 0x00–0x01 as one `u16` is wrong, since byte 1 varies
independently of byte 0.

**C7 — Treating the storage family byte as the encoding.** It is not. The per-frame
`shape` byte at record offset 0x0C decides, a text record is 183
ever fit: one isometric file holds raw rectangles and diamonds side by side.

**C8 — "Search for prior art first" needs a second half: verify it.**
C5 was right that not searching cost real effort. But prior art is a *lead*, not an
authority. OpenLotR2's `.skr` documentation is wrong in three places, each caught only by
checking bytes: the battlefield layer is 80×80 rather than 64×64, a text record is 183
bytes rather than 182, and the layers do not begin where it says — an unexplained 328-byte
pad precedes them. A decoder built on the document alone would have desynchronised
immediately.

The rule is therefore: **find prior art, then validate every claim against the data before
building on it.** Its real value is telling you *what to look for*, which is worth a great
deal even when the specifics are wrong.

**C9 — `git add -A` swept agents' files twice before the rule stuck.**
Commit `38278d0` took an agent's in-progress `ghidra_scripts_skr/`, `tools/maps/dump.ps1`
and a whole findings document under a commit message about something else. The explicit-
path rule in `docs/agents.md` was written immediately after and did hold for the next
commit — but the lesson is that a rule written *after* the damage still leaves misleading
history behind.

**C10 — The printed manual is not an oracle either.**
Seven of its rankings have been asserted as tests against tables read out of the
decompiler, and they were the strongest validation available for numbers of that kind. But
the kingdom work found the manual **wrong twice**: it says up to 5 sacks per field where
the constant is 10, and it advises keeping a third of your fields fallow where the rule is
one fallow per *two* grain fields. In both cases long-standing player measurements were
right and the manual wrong.

So manual agreement remains good evidence and stays in the tests, but it is corroboration,
not proof. Where the manual and the binary disagree, **the binary is what the game does**.

**C11 — All kingdom rules live in the executable, not in data files.**
`TROOPS*.ENG` set an expectation that rules would be reachable as data. They are not: every
economic constant — tax, happiness, rations, births, deaths, yields, wages — is in
`Lords2.exe`, clustered in two regions around `0x004D6300` and `0x004D8900`. The only
non-obvious data file, `castles.dat`, is working state created zeroed at new-game, not
rules.

Two consequences. Modding the *original* means patching the binary.
engine is worth building at all. And our own engine has to carry these constants as its
own ruleset data — which is exactly what `crates/l2-mods` is for, so they become editable
for the first time.

**C12 — "Terrain cost is charged by deferral, not by weighting."** Wrong, and it reached
shipped code. `docs/battle.md` §8.3 said it, `crates/l2-sim/src/pathfind/mod.rs` repeated it in
a module doc comment, and the implementation weighted nothing — it recorded plain hop count.
The decompiled `Path_Search` does **both**: `cost[nb] = stepCost[nb] + (cost[cur] + 1)`, and
separately re-queues an expensive cell until it has been popped `stepCost` extra times.

Two things made this survive longer than it should have. The claim was load-bearing enough
to be written into a module doc as the file's headline fact, which made it feel settled. And
the test guarding it, `expensive_ground_is_deferred_rather_than_weighted`, asserted only that
the path still ran through the expensive gap — which is true under either reading, because
the gap was the only way through. **A test that passes before and after the change is not
testing the thing its name claims.** It has been replaced by a differential one that measures
the recorded cost with and without the surcharge, and reads 0 under the old code.

Also corrected at the same time, from the same function: 998 and 999 are different blocked
values (a friendly figure versus terrain) and the destination treats them differently, and
the cost field is never relaxed, so the first cost written to a cell stands.

**C13 — An agent's summary is a lead, not a finding.** C12 arrived as a line in an agent's
report. The right response was neither to take it (it contradicted tested code) nor to
dismiss it (it was specific and gave addresses), but to open the raw decompiler output the
agent had left in `tools/battleai/out/path.c` and read the loop. It said something slightly
*stronger* than the summary did — the summary omitted that the cost field is never relaxed.
Extending C8 to our own agents: **the artefact an agent leaves behind is evidence; its prose
is a claim.**

**C14 — The oracle splits into two tiers, and only one of them is cheap.**
Reading the binary is now a routine check rather than an aspiration — `tools/oracle/`
verifies `l2-sim`'s battle tables and `docs/kingdom.md`'s economy tables straight out of
`Lords2.exe`. But the attempt to extend it to the constants `Rules_InitConstants` writes
found a hard line through the middle of the idea.

**Tier one: stored data.** Anything initialised in the image can be read from the file with
no process, no window and no focus. `-Source Both` proved the file is authoritative here:
`g_troopBattleStats`, `g_missileStats` and `g_meleeAttackTable` are byte-identical on disk
and in a live process. This tier is free, repeatable, and needs nothing from the user.

**Tier two: anything written at runtime.** These addresses are uninitialised `.data` — the
file has no bytes for them at all — so the file read is not merely unhelpful but
*confidently wrong*, returning zero for every one. And they cannot be sampled from a
scripted launch, because of D8 seen from a new angle: started from a script, `Lords2`
survives about **2.6 seconds** and its own `status.txt` ends `Window moved. / Not active.`
The launching process holds the foreground, the game sees itself deactivated and exits —
before `Rules_InitConstants` has run. Every constant reads 0, which is evidence about focus
and not about the constants.

So `tools/oracle/runtime.ps1` refuses to launch by default and tells the user to start the
game themselves; it attaches to a running instance. Ten constants remain **unverified**,
including `g_grainMaxSacksPerField`, which is C10's evidence that the printed manual is
wrong. They are not in doubt, but they are not confirmed either, and the difference should
stay visible.

The lesson generalises past this project: *"read it from the binary" is two different
techniques with two different costs*, and conflating them makes the expensive one look done.

**C15 — D8's focus claim is overturned, and the ten runtime constants are verified.**
D8 said synthetic input is blocked because "`SetForegroundWindow` fails silently from a
background process". That is true *on its own*, and it is not the whole story: Windows only
lets the process that already owns the foreground give it away, and the documented way round
that is `AttachThreadInput`. Joining our input queue to the current foreground thread's makes
us count as that owner for as long as we stay attached, at which point the foreground can be
handed over and the attachment dropped. `tools/oracle/runtime.ps1` does exactly this and the
game now survives being launched from a script.

That immediately paid for itself. All ten constants `Rules_InitConstants` writes are now
**verified against a live process** — every one reads zero from the file, so nothing but a
running game could have confirmed them:

| constant | value | why it matters |
|---|---:|---|
| `g_aiAggressionThreshold` | 5 | every field handler attacks above this |
| `g_aiSortieThreshold` | 260 | every siege defender sorties above this |
| `g_moatFillSteps` | 15 | |
| `g_grainMaxSacksPerField` | **10** | **the printed manual says 5** |
| `g_grainYieldPerSack` | 12 | |
| `g_foodPerHead` / `g_foodPerSack` | 10 / 6 | |
| `g_dairyPerHead` | 5 | |
| `g_grainLabourDivisor` / `…Adv` | 2 / 5 | |

`g_grainMaxSacksPerField = 10` is **C10 confirmed at the source**. That correction rested on
long-standing player measurement contradicting the manual; it now rests on the binary.

What this does *not* establish is that driving the original's UI is viable. Focus was one of
D8's three blockers; a fullscreen DirectDraw game still captures as black, and a game that
quits on deactivation is still hostile to automation. But the reason to prefer injection was
partly that input was impossible, and it is now merely difficult — so the tier-two oracle in
C14 is no longer closed, and reaching a running battle is worth another attempt.

The general lesson: **"it fails" and "it fails the way I called it" are different claims.**
D8 recorded a real observation and generalised it one step too far, and that extra step shut
a door for weeks.

**C16 — C14's second tier was mostly imaginary. Read the code, not the data.**
C14 divided the oracle into "stored data, free to read from the file" and "runtime-written
data, which needs a live process". The second half was wrong, and the error was a failure of
imagination rather than of fact.

The reasoning went: `Rules_InitConstants` writes into uninitialised `.data`, the file has no
bytes at those addresses, therefore only a running process can supply the values. Every step
is true and the conclusion does not follow. **The values are not in `.data`, but they are in
`.text`** — the function writes them with `MOV dword ptr [addr], imm32`, and the immediate
sits in the instruction stream:

```text
C7 05 <addr:u32> <imm:u32>      MOV dword ptr [addr], imm32
```

`tools/oracle/initconsts.ps1` disassembles those writes. It recovers all ten constants with
**the same values the live read returned**, with no process, no window, no focus and nothing
a screen lock can spoil — and it finds **five more** that nobody had named
(`0x00553004`=25, `0x00553538`=10, `0x00553218`=3, `0x0052AFC4`=500, `0x00568950`=200),
because a memory read only answers about addresses you already knew to ask about, while the
function tells you everything it writes.

So the live-memory path is not the way to get constants, and `tools/oracle/runtime.ps1` is
kept only as the cross-check that proved the static reading correct. The focus work in C15
stands as a fact about Windows, and its conclusion — "reaching a running battle is worth
another attempt" — is now much weaker: static reading reaches further than assumed, and
running the game should be the last resort rather than the second.

**The general form, and the one worth remembering:** when a value is absent from the data,
look at the code that produces it. "The bytes aren't there" is a statement about where you
looked. This is C3's failure inverted — there, a plausible story was fitted to the
decompiler's output; here, a true observation about the data was allowed to settle a
question the code answers better.

**C17 — "Not resolvable from the decompilation alone" was C16 again, and I wrote it.**
An open question here read: *whether `Path_Search`'s visit counters are fully cleared between
searches … not resolvable from the decompilation alone — it needs the callee's signature.*

The callee's **body** was on disk, in `tools/oracle/decomp/004b0000.c`. `FUN_004B3E51` counts
**bytes**: its tail loop stores one `undefined1` and decrements by one. The call site is
`push 0x1000; push 0x004F6470`, so it clears **4,096 bytes of a 6,400-byte array** — one
counter per cell. Three things fix the extent: the sibling call passes `0x3200` for
`g_pathCost`, exactly 6,400 × `u16`; `docs/battle.md` already recorded the counters as one
byte per cell; and `0x004F6470 + 6400` lands precisely on the next global `Path_Search` uses.

**So cells 4,096 and above — rows 51 to 79, the bottom 36% of the battlefield — begin each
search holding the previous search's counts.** `crates/l2-sim` zeroed all 6,400 and therefore
diverged from the original on every castle map, where step costs are non-zero. Now
reproduced: `Scratch` carries the counters between searches and clears only
`CLEARED_COUNTERS`, with a test that fails if the array is fully cleared. Correction (C351): the game's
own call makes a new `Scratch` each time, so play does not carry them.

Two things worth keeping. The question said what it *needed* rather than what had been
*tried*, and "needs the callee's signature" was false — it needed the callee's body, which
cost one `rg`. And this is C16 restated: the answer was in the code, and I looked at the
data. **A claim about what is unknowable should name the technique that was tried and
failed.** Ours named a technique nobody had attempted.

**C18 — C9's rule was necessary and not sufficient: `git commit` commits the index.**
C9 said never `git add -A` while agents are running, and stage explicit paths instead. An
agent followed that exactly and still swept another agent's staged file renames into its
commit, because **`git add <paths>` controls what you add and `git commit` commits the whole
index** — including whatever somebody else staged before you got there.

The form that holds names the paths on the commit: `git commit -F msg -- <paths>`, which
bypasses the index for those paths and takes exactly what you name. `docs/agents.md` now
says so.

The general shape is worth more than the git detail: **a rule aimed at the tool you noticed
can leave the actual mechanism untouched.** C9 blamed `-A` because `-A` was what did the
damage that day; the real hazard was a shared index, and `-A` was only the loudest way to
walk into it.

**C19 — Some rules have no address at all, and the oracle now reads control flow.**
Every oracle check so far has read a *table*: an address, a stride, a count. The last five
mod-controllable rules had no table to read, which is exactly why they were the leftovers —
the AI's four tax ladders are `if`/`else if` chains in `AI_SetTaxRates` (`0x0049D638`), and
the ale bounds and efficiency ceiling are immediates inside their own functions.

`tools/oracle/kingdom.ps1` now recovers them from the instruction stream: 20
`CMP EAX, imm8` thresholds interleaved with 24 `MOV byte ptr [...], imm8` rate stores, which
are the four ladders exactly. This is C16 generalised — there, a constant's value lived in
the `MOV` that wrote it rather than in the `.data` it wrote to; here, an entire *rule* lives
in branch structure rather than in data. **"Where is the table?" is the wrong first question
when the answer may be "there isn't one".**

**C20 — C12 had a second instance, in the test named after the save it never opened.**
`crates/l2-kingdom/tests/reproduction/main.rs` was headed *"The reproduction from the shipped
save"*, declared `const OWNED: usize = 4`, handed counties 1–4 to the human realm, and
asserted numbers quoted out of `docs/kingdom.md` against rules built from the same
document. It could not fail, and its scenario was invented: the file holds **five owned
counties, one for each of realms 1 to 5**, at indices 1, 4, 8, 11 and 13, with nine
unowned and the person holding county 8 alone. The realm records say the same thing from
the other side — `+0x29` is 1 apiece. `docs/kingdom.md` §9 carried the same wrong count,
which is where the test got it.

It now imports the save through `crates/l2-scenario`, rewinds it one season using the
file's own `popLast` and `happinessLast`, runs `Season_Advance`, and compares twenty-six
stored fields across all fourteen counties. **No rule had to change.**

Two things fell out of doing it properly.

**§4.3's open question is answered.** It said the food fields reproduced for the unowned
counties and not the owned ones, and that it *"did not untangle which write survives"*.
County 1 unties it: it stores `dHapRation = −2` and `shownRation = +1`, which is the two
`Ration_Apply` calls disagreeing — the display copy is taken while happiness is computed,
so the *first* call fed it at Normal and the *second*, next season's preview, says Half.
Feeding it at Normal on an all-grain split costs `DivCeil(417 − 74×5, 6) = 8` sacks and
the county holds none, so **the first call debits the store and the preview does not**.
Read that way every county reproduces. §4.3 was also wrong about the number it quoted: the
owned counties store `+0x17C = 0`, not 3 — the 3 is `rationAchieved`, one field along.

**A save can be inverted, and that turns a fudge into a measurement.** The file records no
opening food store, so the rewind starts county 1 with the grain it *finished* on and it
starves where the real one did not. Rather than hand it a number to make the test pass, the
test searches for every opening `(herd, grain)` that both feeds the county at the level
`shownRation` records and leaves the stores the file holds — and asserts there is exactly
**one**. Nine unowned counties opened on 73 head; county 1 on 8 sacks. Uniqueness is what
makes those numbers evidence: under different rules the solution moves or vanishes.

The general form, and the reason this is worth a numbered entry rather than a bug fix:
**C12's failure mode is not rare and it is not obvious from the test's name — the name is
what hides it.** Both instances were caught by asking what the body actually reads, and in
both cases the answer was "nothing that could disagree with it".

**C21 — An entire layer went un-analysed because no phase was named after it.**
The roadmap has eight phases: foundations, formats, the Rust base, the renderer, the battle
sandbox, the oracle, the kingdom, netcode, modding. Every one of them got the treatment this
project is careful about — decompile, verify against the binary, corpus-test, mark [V]
versus [I]. The result is 899 tests and an economy checked table by table.

**None of them is the user interface**, and so nobody ever decompiled a screen.
`docs/symbols.json` reached 394 named symbols across battle, battleai, kingdom, units,
sprite, map, fileio and text with **no `ui` section at all** — 2,452 functions decompiled and
not one screen among them.

The bill arrived in a single sentence. Shown one screenshot of the campaign map, the user
said *"the map looks nothing like the original game… this looks like a minimap maybe?"*
Reading `Map_RenderIso` took minutes and proved them right: the original walks a **window**
into the lattice and **never shows the whole 64-column map at any zoom.** Ours showed all of
it. See `docs/screens.md`, which is the whole screen written up.

*(One thing that first reading got wrong, corrected while fixing it: it said "three zooms —
tile width 60/28/12, visible columns 8/17/40", taken from `Map_SetZoom`'s three cases. The
campaign screen has **two**. `g_mapZoom` has three writers in the whole binary and none of
them can make it 1; no shipped PL8 holds 26 × 14 map tiles; and `Map_DrawTile` has no zoom-1
branch. Reading one function's cases as the set of reachable states is C3's shape again — a
tidy count believed before its callers were checked.)*

Nobody was careless. The agent that built it had verified map *data*, a blank where the
screen layout should be, and a task that said "build a campaign map screen" rather than
"decompile the campaign map screen, then build it". It filled the blank reasonably and
wrote down that it had — the giveaway is sitting in its own comment, *"fits on one 640 × 480
screen with no scrolling viewport to build."*

Three things worth keeping:

**A plan's categories decide what gets rigour.** Work outside every named phase gets none,
and its absence is invisible precisely because nothing tracks it. The roadmap did not have a
gap labelled "unknown"; it had no label at all.

**"Verified" attaches to a layer, not to a screen.** Every factual claim under that map was
sound — the tile→lattice mapping is checked 4,096/4,096 against a live process. The *data*
was verified and the *presentation* was invented, and a screenshot showing both makes them
look equally finished.

**The cheapest oracle in this project turned out to be a person glancing at a picture.** It
cost one sentence and beat 899 tests, because none of those tests could ask "is this what
the game looks like". Show screens early, to someone who knows the game.

**C22 — "What does the painter paint?" is not "what does the player see?", and only the
caller answers the second.**

The village screen was built and documented as a **full screen** — a page that owns the
framebuffer. It is not. It is a picture blitted into a rectangle over the campaign map,
with the menu bar, the county sidebar and a band of map showing around it.

The false inference, in one line: *"`Village_Draw` is its own case in `Screen_Draw`, and it
calls neither the sidebar nor `CountyStrip_Draw`, therefore it is a full screen."* Every
clause of that is true and the conclusion does not follow. **This engine has no screen clear
anywhere.** Not redrawing the sidebar does not mean the sidebar is not there; it means the
sidebar is still there from the previous frame. The evidence was in the same function all
along — `Village_Draw` blits at (64, 64) and never touches a pixel above or beside it.

It was overturned by a player. He opened a game, clicked the town square, and said *"it
opened up a dialog or however you describe still being able to see the map around it and the
rest of the screen."* His first instinct had been "dialogue"; the decompiled reasoning
talked us out of it, and he was right.

Three things worth keeping.

**Read the site that sets `g_screenId`, not only the painter it dispatches to.** `g_screenId
= 2` appears **exactly once in the whole binary**, in `Map_Click` (`0x0043CE1A`), and that
one site settles the question on its own:

```c
if (county.townTile != 0) {
    g_selectedCounty = clickedCounty;
    Map_CentreOnTile(county.townTile);      /* recentre the campaign map */
    FUN_004050C0();                         /* ... and repaint one frame of it */
}
g_screenId = 2;
Village_Draw(1);
```

**The game centres the map on the town immediately before opening the village.** That is
only worth doing if the map remains visible behind it. One grep, one hit, and it needed no
knowledge of the blit at all.

*(`FUN_004050C0` turns out to be the second half of the same proof: it steps an animation
counter and calls `FUN_004CFB08`, which calls **`Map_DrawFrame`**. The village's own painter
repaints the campaign map and then draws over it.)*

**The absence of the window primitive is not evidence of a page.** This engine has *two*
overlay mechanisms and only one had been characterised:

| | how | who uses it |
|---|---|---|
| a framed window | `Ui_DrawBox` (`0x00409397`) and the `Panels.pl8` 16-pixel kit | the four county panels, the job popup, the merchant, the court |
| a raw blit | one sprite straight to the framebuffer at a fixed origin, no frame, no clear | **the village**, at (64, 64) |

So *"`Village_Draw` contains no `Ui_DrawBox` call"* reads as evidence **for** a full screen
and actually means only that the village is the other kind. A reader who knows one mechanism
and not the other will get this wrong every time, which is why both are now written down in
`docs/screens-county.md` §3.1.

**This is C21's shape at one screen's scale.** There too the *data* was verified and the
*presentation* was invented on top of it; there too a player looking at a picture beat the
test suite. The difference is that C21 had a blank where the layout should be, and this had
something worse — a confident paragraph, `[V]`-adjacent, in three documents and a module
header. A wrong answer written down is more expensive than no answer, and it survives longer
because it stops anyone looking.

**C23 — "The shipped save" was three words that hid a rolling autosave, and a test
suite that passes identically whether or not it ran.**

Nine tests in `crates/l2-formats/tests/save/main.rs` asserted one saved game's numbers against
`lastturn.sav` *inside the game install*. That file is the **rolling autosave**: the game
rewrites it every turn a human plays. Ten minutes of play replaced it and all nine went
red at once, with bare assertion diffs that read like a broken reader.

**A clean GOG install ships no saves at all** — verified by diffing a pristine copy of the
install against a played one, where exactly six files differ and five of them are saves.
The file was produced by somebody in an earlier session of this project starting a
campaign. "Shipped" was simply wrong, and the wrong word is what made a volatile file look
permanent: nobody protects a fixture they believe the publisher supplied.

Three separate defects came out of one breakage, and only the first is the obvious one.

**1. A path is not an identity.** Three directories on this machine now hold a
`lastturn.sav` and they are three different games. A fixture is now a *name* plus a
*fingerprint* — `l2_testkit::england_turn1()` reads
`%LORDS2_FIXTURES%\england-turn1.sav`, checks it is that position, and returns one of
three states: **ready**, **absent** (skip, with a reason) or **wrong game** (fail, naming
the fixture). The last two were the same state before, which is exactly why this was not
noticed earlier. There is deliberately no fall back to any install's autosave.

**2. Three of the nine were asserting per-playthrough noise under an invariant's name.**
This was settled empirically, by comparing two independently created England turn-one
saves rather than by argument. The five starting counties are always 1, 4, 8, 11 and 13
and realms 1 to 5 always take one each — but **which realm takes which is rolled per
game**, and so are `g_weatherCounty`, which lord sits behind which realm, and which county
the person ends up on. County 11 falls to realm 3 in both saves, which is chance, and is a
fair warning about how convincingly one playthrough reads as a rule.

The third of those is the interesting one. `the_food_configuration_has_three_shapes_and_county_one_is_alone_in_the_third`
asserted that **county 1** is the odd one out on food. In the second save the odd county is
8 — and county 1 there and county 8 here are both **realm 5's**. *One lord always begins
short of food, and it is always realm 5.* A real piece of scenario design had been pinned
to a coincidence, in three test files and in `docs/kingdom.md` §4.3, and would have gone on
passing against the file it was written from. Two more constants had the same shape:
`reproduction.rs`'s `const DEAD_END: usize = 1` conflated "the map's dead end" with "the
county that starves", which happen to coincide in exactly one save.

Note what the failure told us and what it did not. `the_neighbour_lists_are_symmetric_and_name_only_real_counties`
also went red — on `assert_eq!(real.len(), 14)`. **The invariant its name promises held
perfectly on all eleven saves this machine can reach.** A scenario value wearing an
invariant's name is indistinguishable from a broken invariant until somebody separates
them.

**3. A silent skip is worse than a red test, and the suite was full of them.**
`cargo test --workspace` printed `989 passed; 0 failed` with the game present and
`989 passed; 0 failed` with it absent. **116 tests** — the reproduction against a real
save, the renderer against real sprites, every screen test — did not exist on CI, and
nothing said so. Two of those files used `env::var` with no fall back, so all 22 of their
tests had never run on any machine that did not export `LORDS2_DIR`; twelve of them failed
the moment they were made to run, because they took the *assets* and the *position* from
the same directory.

`crates/l2-testkit/tests/census/main.rs` now reads the source, works out which gate each
`#[test]` sits behind, and asserts the count against a written-down inventory. Adding a
gate fails the build until the inventory is updated. It also prints what the current
environment satisfies, so a run that asserted an eighth of what it looks like it asserted
says so.

The general form, and the one worth keeping: **a test's failure mode is not only "wrong
answer" — it is also "did not run" and "ran against something else".** This project had
careful machinery for the first and none at all for the other two. And the naming matters
more than it looks: three of these defects are downstream of calling a file "shipped".

**C24 — The oracle existed, printed to a console, and was wired to nothing.**

`tools/oracle/*.ps1` has read the battle and economy tables straight out of `Lords2.exe`
since C14. `crates/l2-view/tests/install/main.rs` has had `va_to_offset` — the four lines that
turn a documented virtual address into a file offset — since it was written. Neither had
ever been applied to `l2-kingdom::tables` or `l2-sim`, the two crates carrying the most
hand-transcribed numbers, and the test guarding `l2-sim`'s was named
`the_unit_size_and_footprint_tables_match_the_oracle_reading` while opening nothing: it
compared a constant against a second spelling of itself, both typed on the same afternoon.

C10, C12, C17 and C20 are four instances of one mechanism — **nothing re-checks** — and
the apparatus to fix it was already in the tree, split across a script that printed and a
test that never ran anywhere useful.

`crates/l2-sim/tests/oracle.rs` and `crates/l2-kingdom/tests/oracle.rs` close it: 66
battle values and eleven economy tables, read from the image. Two things fell out
immediately. `MissileStats::range` is in cells and the table stores **eighths of a cell**,
which nothing had ever confirmed. And 25 of `g_healthDeltaTable`'s 30 entries had never
been read by any test at all, because every county in the England turn-one position sits
on Normal rations at health band 3 — the reproduction test is strong evidence about the
rules that *one save exercises*, and silent about everything else.

The general form: **"we have a tool that could check this" is not a check.** The distance
between a script that prints a table and a test that fails is the whole of the value.

**C25 — Plane-0 bits `0x40` and `0x80` were labelled the wrong way round. `0x40` is the
county town; `0x80` is the castle.**

Found while naming functions by their `L2.eng` string ids, and it is the game correcting us
in English. `TileInfo_Draw` (`0x0041C208`) is the tile info panel, and it picks a heading out
of group 30 by the plane-0 flag byte. Bit `0x40` gets string 7, **"County town."**, with
description `0x1B`, *"Your troops may capture a castleless county by attacking its county
town."* Bit `0x80` gets string 8, **"Castle."**, or 14/15 for under construction and repair.

Three independent checks agree, and each could have failed:

- **The construction field.** The `0x80` branch reads county `+0x1C3` to choose between
  "Castle.", "Castle under construction." and "Castle under repair." `Army_BeginSiege`
  refuses a siege when that same field is 1. Only the castle has a build state.
- **The garrison tile.** `County_FindCastleTile` (`0x00468121`) scans for bit `0x80` and
  writes the result to county `+0x74`/`+0x75` — which is exactly the tile `FUN_004A79A3`
  moves a garrisoning army onto. Its sibling `County_FindTownTile` (`0x00467FD1`) scans for
  bit `0x40` and produces the county *anchor*, the tile `County_FindFreeRoadTile` searches
  around.
- **The mercenary offer.** The `0x40` branch prints *"Mercenaries are available for hire in
  the county."* when county `+0x1AD` is set — the field `Mercenary_AdvanceAll` writes. Bands
  are offered in the town, not the keep.

A fourth, weaker but pleasing: `TileInfo_DrawCastle` prints the barracks capacity out of
`g_castleGarrisonCap`, the same table `FUN_004A79A3` caps a garrison against.

**What was wrong, and what was not.** No code behaves differently — the bits were read
consistently everywhere, just described backwards. `Unit_TryEnterTile`'s return codes are
unchanged; only the words beside them move. `Map_LoadPlanes`'s plane-4 dispatch reads *better*
after the swap: `0x40` → `Merchant_RouteAppend` makes a trade route a list of **market
towns**, and `0x80` → `PlayerStart_Record` makes a player start a **castle**. Both are what
those things are, which is a sign the original label was never checked against meaning.

**`docs/formats/maps-layers.md` had the evidence sitting beside the wrong conclusion.** Its
table says bit `0x40` draws from the **town** graphics bank (`Town1a.pl8`, frames 0–3) and
labels the row "castle site"; bit `0x80` draws from the **base** bank and is labelled
"settlement". The bank names come from the game's own `g_resourceTable`. A row that reads
"town → castle site" should have been read twice. That table is marked **[V]**, and it was:
the *counts* were verified, the *names* were never evidence at all. This is C21's second
lesson in a smaller frame — verification attaches to the measurement, not to the sentence it
sits in.

One loose end kept deliberately: the `0x80` rows in that table are split between the base
bank (1,681 tiles, frames 6–21) and the town bank (725, frames 0/20/30), and the base-bank
range is the same one bit `0x10` uses for dwelling plots. That is consistent with `0x80`
being an *empty plot the castle gets built on* — `County_FindCastleTile` stamps terrain
`0x14` over it at load, and `Unit_TryEnterTile` has a special case for exactly that stamp —
but the 725-tile town-bank half is not explained, and the table has not been rewritten on
one function's say-so.

**C26 — Taxation's effect on happiness was one rule. It is two fields with two rules, and
the second is not a formula at all.**

We wrote `min(5 - rate, 0)` and applied it to both. `Tax_RecomputePreview` (`0x0044B80B`)
is the only writer of either field anywhere in the binary, and its last three statements
separate them:

```c
county[0x0F] = 5 - taxRate;                        /* the county's own term  */
county[0x16] = g_taxHappinessOther[taxRate * 4];   /* every OTHER county's   */
Tax_SumEmpireHappiness(county.owner);
```

`5 - rate` was real, and it belongs to `+0x0F`. `+0x16` — what one county's tax rate does
to the rest of its realm — is a **lookup**, `g_taxHappinessOther` (`0x004D63D8`), 51 `i32`
entries now transcribed as `TAX_HAPPINESS_OTHER`. Its shape is nothing like a formula:
**flat zero from rate 0 through 19**, then a shallow ramp reaching only **−15** at rate 50.
Ours bit from rate 6 and reached −45. Taxing at 19% costs your other counties nothing at
all, and we had it costing them thirteen.

**The two agree at six of the fifty-one rates. One of the six is rate 0, and rate 0 is the
tax rate of every county in the only save the suite tested against.** So the rule was wrong
at 45 of its 51 possible inputs and 932 tests passed. Not a near miss that the fixture
happened not to catch — a rule that was wrong almost everywhere, sitting behind a green
suite, because the fixture exercised one value of its input.

**The general form: a rule can be wrong almost everywhere and still be invisible, when the
only fixture exercises one value of its input.** Coverage of the *code* says nothing here.
`empire_contribution` was called constantly and every call passed rate 0.

**It happened twice in the same session, which is why it is a shape and not an anecdote.**
The cattle-tending rule had the identical failure: `Herd_SeasonTick` passes a labour figure
into the births/deaths function and staffing is `PctOf(labour, herd * 3)`, so an unattended
herd dies. Ours took no labour argument at all — a county could keep cattle with nobody
tending them and lose nothing — and every test passed, because the tested save's counties
are not short-staffed. Two rules, both wrong only in a region one scenario never visits,
found the same afternoon.

That is the argument for the two corrections either side of this one. **C23** is why there
is now more than one fixture and why a fixture is a name plus a fingerprint; **C24** is why
the tables are diffed against the image instead of against a second copy of themselves.
`TAX_HAPPINESS_OTHER` has since been checked byte for byte against `Lords2.exe`, **51 of 51
exact** — and that check earns its place twice over, because the hand transcription *did*
go wrong the first time, off by one at the start of the ramp. A table typed by a person is
a place a silent error lives; the oracle is the only thing that reads it back.

Two smaller things fell out of the same reading. **The tax ceiling is 50, not 100** —
`Tax_Increase` (`0x0043AA32`) guards `taxRate < 0x32`, and the table's 51 entries say the
same thing independently. And `MAX_TAX_RATE` had been living in `l2-game`, where a rule has
no business being: 50 is not a widget's range, it is part of the ruleset, and a mod that
replaces the table is entitled to move it. An arithmetic bound standing in for a rule is
its own small version of this entry.

**C27 — A rule with no way in is not a rule the game has. The grain economy was
finished, tested and unreachable for the whole of a game.**

Every county of the England turn-one position stores `fieldsGrain = 0`, all fourteen. The
three field counts had exactly one production writer in this tree — the scenario import —
so sowing, the seed debit, growth, harvest, `g_grainLabourDivisor`,
`g_grainMaxSacksPerField` and the fallow-per-two-grain rule were all correct, all covered
by tests, and **none of them could ever run for a human player**. `AI_ManageFields` does not
close the gap either: its ladder only adds *fallow* fields, and the grain comes from a
lord's farming style, which this tree does not implement. Nobody farmed.

Nothing was broken and no test could have caught it, because every test that exercised the
grain rules set `fieldsGrain` itself. **Coverage of a rule says nothing about whether the
game can reach it.** That is C26's shape moved one level out: there a rule was wrong at 45
of its 51 inputs because the fixture exercised one; here a rule was right and unreachable
because no fixture had to reach it.

Two things fell out of fixing it, and both are the same lesson about *where* state lives.

**The counts are a cache.** `County_RecountFields` (`FUN_00469B8D`) rebuilds them every
time from the terrain byte of the twenty map tiles in `g_countyFieldTiles`. A field's type
is a property of the **map**, and the county record only counts them — which is why nothing
in the county record could be the writer. Applying the ladder to the tiles the save names
reproduces all three stored counts for all fourteen counties, 168 field tiles, with none of
our rules in the loop.

**And the map was empty.** `Kingdom::new` builds a blank `CampaignMap` and `l2-scenario`
never overwrote it, so every imported game had been running its pathfinding, its
field-crossing and its trampling against 4,096 zero tiles since those were written. The
planes are in the save — `g_tiles` is block 0, at file offset 0 — and were simply not read.
A whole plane of simulation input can be missing without a single test noticing, when every
test that needs a map builds its own.

One more correction rides along, and it is C25 confirmed from the other side.
`Map_Click`'s plane-0 dispatch is three bits in one order:

```c
if      (flags & 0x80) { ...the industry / castle toggle ladder... }
else if (flags & 0x40) { g_screenId = 2; Village_Draw(1); }   /* the village */
else if (flags & 0x20) { g_screenId = 4; }                    /* the field brush */
```

**Clicking a `0x40` tile opens the village**, so `0x40` is the county town — which C25
argued from `L2.eng`'s own words and this settles from behaviour. `crates/l2-kingdom`'s
constant is still called `flags::CASTLE`, because `cost_map` and `movement` read it under
that name in half a dozen places and renaming it means re-reading `Unit_TryEnterTile`'s
return codes alongside; the doc comment carries the correction instead. The fixture agrees
on all three bits and closes C25's loose end as well: every county's `0x80` tiles are one
iron site, one stone, one weapons, one wood and a 2 × 2 block at terrain `0x14` or `0x17`,
and the five counties with a `0x17` block are exactly the five that start owned. `0x17` is
a standing castle; `0x14` is the plot it gets built on.

**C28 — Two names were doing work nobody had checked, and both were wrong. A name is a
claim, and a claim that reaches an artefact gets believed.**

Two unrelated corrections landed in one pass and they are the same failure.

**`conquest::find_defender` was a plausible reading, recorded as `[I]`, and then relied
on.** `docs/armies.md` §9 modelled `FUN_0046D42C` as *"the lowest-numbered army of the
county's owner standing in the county"* and said in the same sentence that the function had
not been read. The crate implemented it, four tests exercised it, and it was **wrong in both
halves**: the original scans a 4×4 tile block around the county *town* and returns the
**largest** army, not a slot-order scan of the county. Neither half of the guess survived.

The part worth keeping is *how it was checked*. The two readings disagree on a file that has
been in `LORDS2_FIXTURES` the whole time — `battle-before.sav` has county 2's town at
(31, 50) and its garrison on the castle tile at (30, 46), four rows away, so ours returned an
army and the original returns nothing. That test was written first, watched fail, and then
fixed (`crates/l2-kingdom/tests/defence.rs`, which runs *both* readings on the same bytes and
asserts they differ). **A correction that cannot be made to fail first is not a correction, it
is a preference** — C12 in the shape it takes when the thing under test is a model rather than
a number.

**`g_deterministicBattle` was `g_multiplayer` all along**, and `docs/audit-method.md`'s own
measurement had already flagged it without anyone acting: an *inferred* global name reaches
the decompiled corpus through `ApplySymbols`, where it appeared **155 times** with no marker
saying it was a guess, while the caveat sat in a document. `0x00553030` is written to 1 in
exactly one place — after a DirectPlay session opens — and to 0 on every teardown. The
determinism-shaped effects that produced the name (cyclic battle selectors, no strength
jitter, the side-neutral `TROOPS.ENG`) are *consequences* of being on a wire.

Nothing in `docs/netcode.md` had leaned on it — its case for lockstep is made from first
principles about our own engine and never cites the flag — so no argument had to be
withdrawn. But it was one refactor away from mattering: a name asserting that *the original
has a deterministic-battle mode* is exactly the sort of thing a later pass builds on. The
cost of being wrong here was 155 call sites and a rename across nine documents; the cost of
being wrong one document later would have been an architecture.

**`hypotheses.json` is the file that exists to stop this, and its own `confidence` key had
two shapes** — 36 entries an enum, 29 a paragraph — so nothing could count it. It is one enum
now (`docs/method.md` §7.6), the prose moved verbatim to `caveat`, and both rules are checked
by `tools/symbols/symbols_md.js`, which CI already runs: a non-enum `confidence` fails, and so
does an address that sits in `symbols.json` *and* `hypotheses.json` at once. The tier
discipline was written down for a year and enforced by nothing.

**C29 — `Map_PlaceDwellings` placed no dwelling. It is the starting-field allocator, and it
is scaled by difficulty.**

Found while typing the campaign tile grid, and it is C25's shape in miniature: the evidence
was already written down beside the wrong name. The function's own `symbols.json` comment
said it sweeps for **plane-0 bit `0x20`** and writes "Roads frame 80, 84 or 104 — the three
crop states", and `maps-layers.md` §2.4 had *already* corrected `maps.md`'s reading of bit
`0x20` from "dwelling / housing site" to **farmland**. The name kept the superseded reading;
nobody re-read it against the sentence underneath it.

Renamed to **`Map_PlaceStartingFields`** (`0x00467A36`). Retyped, it says more than the old
comment did: for each of a county's farm tiles, in scan order, it writes `content` and
`frame` by **difficulty**, so the harder settings start you with fewer improved fields —

| difficulty | pasture (`content` `0x14`) | fallow (`1`) | wild (`0`) |
|---|---|---|---|
| 0, easiest | first 8 | the rest | — |
| 1 | first 6 | next 2 | 8th on |
| 2 | first 4 | next 2 | 6th on |
| 3, hardest | first 4 | — | 5th on |

— with `frame` = base + `((storedFrame + 0xB0) & 3)`, a four-variant pick, and the three
bases 104 / 84 / 80 being exactly the crop frames §2.4 identifies farmland by. That the
three `content` values line up with `County_RecountFields`'s pasture / fallow / wild bands is
the check that could have failed.

**The real dwellings were two unnamed functions all along**, and naming them closes
`maps-layers.md` §8's "what gets built on the four `0x10` plots": `County_FindDwellingPlots`
(`0x00468C41`) records the four plots, `County_UpdateDwellings` (`0x004684C6`) raises or
razes a dwelling on each once a season from the county's population.

**What this costs, and what it does not.** No behaviour changes and no other document
depended on the name; `Map_InitScenario`'s call-order comment is the only other place it
appeared. The lesson is the one C25 already paid for once — **a name is not evidence, and a
`verified` mark attaches to the measurement, not to the label on top of it.** Two documents
in this tree had the correct reading of bit `0x20` while a third named a function after the
wrong one, for long enough that the function was cited by name in the scenario bring-up.

**C30 — Four county fields were in no save and in no checksum, and the test written to
catch exactly that did not, because the catching was a hand-written list.**

`l2_kingdom::save` did not encode `County::labour_wanted`, `labour_useful`, `labour_share`
or `industry_share`. A kingdom decoded from a save came back with `County::new`'s defaults
in all four — `labour_share` at 40/15/15/15/15, `industry_share` at 25 — whatever the
county actually held.

**Two of them are simulation state, not display.** `labour_useful` is the ceiling the
labour allocator (`FUN_0044F6E7`) fills each job up to before dropping the remainder into
*Idle townsfolk*, and `labour_share` is its only instruction about where people should go.
So this was a hole in the **lockstep checksum** (`docs/netcode.md` §5) and not only in the
save: two peers could disagree about all four and the per-tick digest would agree, because
the digest is `Canonical::hash_of(kingdom)` and runs through the same `Encode` impl the
save does. One encoder is D10's whole point, and it cuts both ways — a field missing from
it is missing from everything at once.

**How it was found, and why it took a second format to find it.** The game save's round
trip over the England turn-one position produced a kingdom whose checksum was *equal* and
whose `PartialEq` was *not*. That combination can only mean a field outside the encoding,
and it is not reachable from inside `l2-kingdom`'s own suite: `tests/save.rs` compares
decoded against original with `assert_eq!` too, but over `furnished()`, a kingdom this
file builds by hand — and `furnished()` never sets any of the four, so both sides held the
default and matched.

**The guard that should have caught it was a list.** `every_part_of_the_state_reaches_the_bytes`
exists precisely for fields that round-trip perfectly because neither side writes them; it
mutates a field and requires the bytes to move. It has forty-odd entries, hand-written, and
it simply had no line for these four. **A completeness check that enumerates what to check
is only as complete as the enumeration** — the same shape as C25 and C29, where the evidence
was already in the tree and the label on top of it was not re-read. The four lines are added
and `l2_kingdom::save::VERSION` is 5; a version 4 save is refused rather than loaded with the
defaults, because there is no way to recover what the fields held.

**What would actually close it** is deriving the field list from the struct rather than
retyping it — a `Kingdom` walked by reflection, or an encoding generated from the
definition. That is not written, and until it is, this correction is the reason to add a
line to that list every time a field is added to `County`.

**C31 — A battle had no end. The function that ends one was in no document, and the two
rules we thought we had about the end of a battle were both somebody else's.**

Found while wiring the campaign–battle seam. `crates/l2-sim` was a frame loop with no
victory test, no outcome and no return: you could get *into* a battle and there was nothing
to come back from. The original's answer is **`Battle_CheckOutcome` (`0x00477DFC`)**, 1,225
bytes, and it was in neither `symbols.json` nor `hypotheses.json` — so nothing in this tree
pointed at the one function that decides whether a battle is over.

**What it says, and it is shorter than anyone expected.** A field battle ends exactly two
ways: one side's living-men counter reaching zero, or a withdrawal flag, which is tested
first and outranks annihilation. **No morale break, no rout threshold, no clock.** Three
further arms are sieges, including an *assault repulsed, repeat* that resets the breach and
approach scores and carries on. The outcome then picks one of seven `L2.eng` group 82
heading/body pairs, and `Battle_WriteBackCasualties` (`0x0047F474`) — the *"path not traced
here"* `armies.md` §7 left open — turns the surviving figures back into troop counts.

**Two corrections ride along, and both are the same mistake in different places.**

1. **`docs/armies.md` §7 and `symbols.md` both said the ≥ 50-men survival rule was an
   *autocalc* rule.** It is not. Its gate is `g_battleWithdrawal` (`0x0056D5C8`), and
   `Battle_AutoResolve`'s **first statement clears it**. The flag is raised in exactly one
   place, `UnitOrder_SiegeAttKnight`, when an all-knight AI besieger faces an unbreached
   wall. So it is a *siege-withdrawal* rule, and under autocalc the loser is always
   destroyed. Four sites in the whole binary touch that flag; reading all four is what
   settles it, and reading one is what produced the wrong sentence.
2. **`armies.md` §8.1 still said a county is attacked "by stepping onto its castle tile".**
   C25 corrected `0x40` from castle to county town two entries ago; the sentence was written
   before that and kept the old label. `L2.eng` group 30 says it outright — *"Your troops
   may capture a castleless county by attacking its county town"* — and `battle-before.sav`
   has the player's army sitting **on** county 3's castle tile with no battle at all.

**What paid for this.** The battle fixture triple, which `armies.md` had declared could not
exist. `Battle_AutoResolve`'s ladder, read out of `Lords2.exe` at `0x004DE710`, reproduces
`battle-after.sav` to the man: strengths 926 against 1044, ratio 112, the ladder's second
rung 20 %, and 20 % of 122 peasants and 60 archers is the 36 people county 3 gets back.
Four independent numbers had to be right at once.

**The lesson is not C3's and not C25's.** Nothing here was a plausible story assembled from
decompiler output; the readings were *correct about the code they had read*. What was wrong
was the **scope** of that reading — one branch stood in for a function, one function stood
in for a subsystem, and a flag named in one place was assumed to mean the same thing in
another. **A `[V]` on a branch is not a `[V]` on the rule the branch belongs to**, and the
cheapest defence is the one this correction used: grep every site that touches the flag, and
count them.
**C32 — Nothing detected a winner, and the victory condition everybody had written down
was a paraphrase that changed what it says.**

Found while wiring the ending. `Realm::is_eliminated` and `Realm::in_play` were implemented
and tested; nothing read either as an ending, so a game could not be won, lost, or finished.
The chain the plan named — `Realm_RecountStrength` → `Score_RankRealms` → the outcome byte →
screen `0x1C` — is real and now implemented. **Four things it does are not what the plan said,
and all four were checked against the binary rather than argued about.**

1. **"`Score_RankRealms` fires group 225 when the trailing realm equals the leader" is a
   sentence that reads as a scores comparison and is not one.** `g_rankLeader` and
   `g_rankTrailer` are the first and last *realm indices* left in the sorted ranking table
   after every eliminated realm has been struck out of it. Two indices are equal exactly when
   one realm is left. The condition is the ordinary one, written as a table scan; the plan
   warned it "reads strange", and the strangeness is entirely in the paraphrase. It also
   passes with **nobody** in play — both are then 0 — and the original goes on to crown
   `g_realms[0]`, the slot that is never a realm.
2. **That is not how a person wins, though.** The ordinary human victory is in
   `Msg_DrawWindow`: any ending message displayed while `g_opponentsRemaining` is zero
   *enqueues* group 225 at the local player, and the win lands when that message is shown.
   Killing the last AI raises group 194 about **that AI**, and displaying 194 with nobody
   left is what wins the game. A reading that stopped at `Score_RankRealms` would have
   produced a game that could only be won by the second, redundant path.
3. **`AI_RunTurnStep` is not skipped for a human, and `symbols.json` said it was.** The
   `isHuman` test guards the fourteen handlers and the counter's increment, not the step-0
   initialisation above them. Step 0 — the strength recount, and therefore *the detection of
   the human's own defeat* — runs for every realm. Skipping humans there is the one way to
   build a game that cannot be lost, and our `ai::run_step` skipped them. Entry corrected.
4. **The asymmetry is on "is this the local player", not on "is this a human".** The local
   player gets group 224, an AI gets 194, and a **second human in a network game is
   eliminated in silence**. Three arms, and only two of them are about humanity.

**Two bugs of ours that only the ending could expose.** `ai::all_realms_done` asked every
realm for its sentinel rather than every *in-play* realm, which is fine while `begin_turn` is
the only writer of `in_play` and hangs phase 4 the moment a realm is eliminated during it —
that is, on the turn the game ends. And `County_ChangeOwner`'s recount of the outgoing owner
happens one statement *before* the owner is written, so it can never eliminate anybody; a
realm losing its last county survives until its own step 0. Both are now reproduced and named.

**C33 — The score's gold bracket is dead code from the second rung up, and we had
implemented the table's intent instead of the executable's behaviour.**

`docs/rules.md`, `docs/kingdom.md` §8.3 and `l2_kingdom::tables::score_gold_bracket` all gave
the treasury bonus as +50 over 2,000, +100 over 5,000, +200 over 10,000. The shipped
`Score_RankRealms` tests the **smallest threshold first**:

```text
0049aed1  cmp  [eax+57c018], 2000
0049aedb  jle  0049aefb
0049aee1  add  [eax+57bf50], 50        ; and then jmp straight to the next realm
```

so the 5,000 and 10,000 arms are reached only by a treasury that has already failed
`> 2000`. **The bonus is 0 below 2,001 and 50 above it**, and a full treasury is worth one
castle rather than four. Read out of the instruction bytes, because the decompiler's nesting
is exactly the kind of evidence C3 warns about and this claim deserved better than one
rendering of it. The stock ruleset now pays 50 on all three brackets and keeps the
thresholds, so a ruleset that wants the ladder the table was designed for changes three
numbers.

**The lesson is C13's, sharpened.** Every one of these six corrections came from a *summary*
of a function — the plan's, `symbols.json`'s, or a doc comment's — that was faithful to the
shape of the code and wrong about what it does. A paraphrase is a lead. The bytes are the
finding.

**C34 — A tie in the secession pass was said to go to the lowest block index. It goes to
the highest. The operator was read correctly and the conclusion drawn backwards.**

`Territory_SecedeMinorBlocks` (`0x0044AE51`) picks the block a realm keeps with

```c
for (i = 0; i < 17; i++)
    if (blocks[i].owner == realm && best <= blocks[i].population) { kept = i; best = ...; }
```

and `symbols.json` and `docs/kingdom.md` §6.1 both said *"ties go to the lowest block index,
**because** the comparison is `<=`"*. The `because` is where it went wrong: `<=` is exactly
what makes a later equal block **overwrite** the incumbent. `<` would have given the lowest.

It is a one-word error in a sentence whose reasoning is visible, which is what makes it worth
a number: **the citation was carried forward twice without anyone re-deriving it**, once into
`symbols.md` by the generator and once into the prose. The check that catches this class is
cheap and was not run — write the tie-break down as a test with two equal blocks and read
which one survives (`territory.rs`,
`an_equal_population_hands_the_realm_the_higher_numbered_block`).

Three smaller readings in the same pass are corrected with it, all in the same direction —
the code says more than the summary did. The realm loop is **1 … 5 guarded on
`strength != 0`**, so an eliminated realm is skipped and realm 0 is never considered. The
key is the **sum of the block's members' populations**, not its county count. And the
message is suppressed unless the realm held more than one block, which is a second guard on
top of "something actually seceded".

**And the honest note about the anchor, which is not a correction but belongs beside one.**
This mechanic still has no data-side oracle: every realm in all six fixtures owns exactly one
county. A player has now confirmed from memory that cut-off counties secede in play, and that
is what moved it from unanchored to corroborated and got it implemented. Recorded in
`docs/kingdom.md` §6.1 and `docs/rules.md` §5a **as a recollection plus two `L2.eng`
strings**, because writing it down as anything stronger is how C5 and C8 happened.

**C35 — Phase 2 is not army movement, and nothing on the campaign map moves inside a phase
at all.**

`kingdom.md` §3.1's table has read *"phase 2 — army movement, including battle resolution —
waits for armies (unit type 1)"* since the phase machine was first traced, and
`crates/l2-kingdom`'s `Phase::ArmyMovement.wait()` was written from it as
`PhaseWait::Units(UnitKind::Army)`. Both are wrong, and the second was wrong in a way that
would have been very hard to see: with no units in the array the predicate is vacuously
true, so the phase settled correctly for the wrong reason for as long as there was nothing
to move.

`Turn_Tick`'s phase-2 arm, in full:

```c
if (g_turnPhaseStep % 100 == 2) {
    if (Siege_TickPhase() == 0) Turn_AdvancePhase();
    else { DAT_0055403C = 0; Siege_LaunchAssault(g_siegeCursor); }
}
```

No unit sweep, no type-1 predicate, nothing that reads `moving`. The three phases that
*do* wait on units call `FUN_004A4F5B(type)` (3 and 6) or `FUN_004A4E3D(2, 6)` (5), and
phase 2 calls neither; its first step, `Siege_StartPhase` (`0x004A82B9`), touches only
`besiegedBy`, `besiegingCounty` and `garrisonUnit`. Phase 2 is the three-function siege
machine `armies.md` §2.1 already described correctly — validate, build, assault — and §3.1's
row was never reconciled with it. Two documents in this tree disagreed about the same phase
and the newer, more specific one was right.

**The larger half.** Asking where army movement *is*, if it is not phase 2, answers a
question nobody had asked: `Units_Tick` (`0x004650B0`) has exactly one call site, and it is
the frame loop, immediately after `Turn_Tick` —

```c
if ((g_battlePhase == 0) && (ticksDue != 0)) { FUN_0040490D(); Turn_Tick(); Units_Tick(); }
```

— and it never reads `g_turnPhase`. **Every unit that is walking takes a step on every tick
of the whole turn.** The phases only *originate* the game's own move orders — transports in
3, mobs in 5, merchants in 6 — and then wait for them to stop; a player's order does not
involve a phase at all, because `Unit_OrderMove` sets the unit walking directly.

This is a structural fact rather than a detail, and building the mover as a phase handler —
which is what §3.1 invited, and what this work started out doing — would have produced a
game where an army ordered during the player's turn stood still until the phase came round
again. `crates/l2-kingdom/src/units_tick/mod.rs` is the reading, `kingdom.md` §3.1 is corrected,
and `PhaseWait::Sieges` replaces the unit wait on phase 2.

**What made it findable.** The phase-2 row carried **[D]**, derived from "the unit type each
phase waits on", and §3.1 says so in as many words. The derivation is right for 3, 5 and 6
and the marking was honest; what was missing was that a **[D]** row disagreeing with a
**[V]** section elsewhere in the same repository is a contradiction somebody has to spend,
not a difference of emphasis. C13's shape once more: the summary and the branch disagreed
and the summary was load-bearing.

**C36 — `AI_ManageFields` and `Ai_ManageCountyFarms` are two functions, and treating them as
one hid two of the five farming styles and left the AI's field expansion doing nothing at
all.**

C28's shape again, and this time the collapsed name reached the code rather than a document.
`crates/l2-kingdom/src/ai/mod.rs` gave AI turn step 5 as *"`AI_ManageFields` (`0x0049DD01`)"*,
dispatching into *"one of three labour allocators"* that *"were not traced"*. Every clause is
wrong in a different way:

| the claim | what the corpus says |
|---|---|
| step 5 is `AI_ManageFields` | step 5 is **`Ai_ManageCountyFarms`** (`0x0049DD01`). `AI_ManageFields` is `0x0049DFC6` |
| `AI_ManageFields` is the AI's pass | its **only** caller is `AI_ManageFields(0)` in turn phase 1 — the **unowned** counties |
| three allocators | **five**: `0x004A4052` / `0x004A42E3` / `0x004A440F` for an AI realm, `0x004A3C67` / `0x004A3ED3` for the neutral counties |
| they were not traced | all five decompile cleanly and are 300–660 bytes each |

The cost was not only the missing behaviour. A briefing built on the collapsed reading told a
previous agent that **`FUN_004A3C67` is "the AI's farming style"**; it is the one allocator
**no AI realm can reach**, and the wrong version had already been propagated once before it
was checked. The check that settles it is two lines of `grep`: `AI_ManageFields` has exactly
one call site and its argument is the literal `0`.

**And the field ladder had never added a field.** `AI_FIELD_LADDER` reads as *"give the
county another field"* and this crate implemented it by adding one to `County::fields_fallow`.
Since the field counts became **tile-derived** (`crate::field`, save version 4) that counter
is recomputed from the map on the next pass, so **every field the AI ever ordered evaporated
before it could be farmed**. The original paints terrain `0x19` onto a *wasteland tile*
(`Field_OrderReclamation`, `0x0044C6C4`) — and a tile already reclaiming spends a place in the
quota without anything happening, so a county told to add one while one is under way adds
nothing at all. Two rules, both wrong, both invisible because nothing downstream read the
result: `docs/audit.md`'s C26 exactly.

Three smaller findings came out of the same read and are worth having on the record because
each of them is a rung of a ladder that can never fire:

* the Winter grain quota's `fertility < -50` branch sits **after** `fertility < -20`, so a
  ruined county gets the same one-field discount as a tired one;
* the AI's ration ladder tests dairy above store, and because its store term counts the herd
  **twice**, its Triple dairy rung can never change an answer and its Double rung can only
  ever *lower* the level — a cattle county is fed Double where a grain county with the same
  food is fed Triple;
* turning *Advanced Farming* **off** makes the AI plant far **more** grain, because the
  option's `else` limb replaces the whole fertility ladder with `total - 1` / `total - 3` /
  `total / 2`.

`0x004A13A6` was corrected in the same pass and is a straight mis-naming rather than a
collapse: `docs/kingdom.md` §3.2 had step 13 as *"offer or break an alliance"*. It is
**`AI_Taunt`** — a two-stage gloat at the human, on a timer, with no effect on any alliance.
Alliances are step 2.

**C37 — `anchor.js` was reading two of the five `L2.eng` primitives as zero call sites,
because a rename in `symbols.json` silently unhooked its table. A key that matches nothing
looks exactly like a primitive nobody calls.**

`anchor.js`'s `ENG_CALLS` table keys on the *decompiled* function name, and `symbols.json`
named `0x004017BF` `Eng_CopyString`. `decompile-all.ps1` duly emits that name, and the
table's `FUN_004017bf` key stopped matching anything at all. Nothing failed. The scanner
just returned a number two groups smaller than the truth — 65 instead of 67 — and the two
it lost were group 7, the four lord titles, which is how new-game setup names the AI, and
group 89.

Two lessons, and only the second is new:

1. This is `docs/method.md` §4's *"a tool that is wrong is worse than an analysis that is
   wrong"* again, and the same fix applies: **the count was re-derived by a scanner
   written from the corpus rather than from `anchor.js`, and the two now agree
   set-for-set, all 67 groups.** That agreement is the check. Renaming a symbol is
   therefore not a `symbols.json` edit; it is a `symbols.json` edit plus a sweep of every
   tool that keys on a name.
2. **A number quoted off a tool's printed output is not the tool's answer.**
   `anchor.js strings` shows the top 40 functions by size and stops, so counting distinct
   groups off its output gives 40 — a third wrong number, from a correct tool, with no
   bug involved. The `--limit` was in the usage text the whole time. When a census is the
   point, check whether what you are counting is the result or the *display* of the
   result.

Recorded because three different "how many groups are reached" figures were in
circulation at once — 40, 52 and 65 — and only one of them came from anything wrong. The
52 could not be reproduced from any query and is written down as unexplained in
`docs/formats/eng.md` §5.1 rather than quietly dropped.

**C38 — C31 stopped one branch short. A besieger that loses a fight but still has men is
not destroyed, and that rule has no flag on it.**

C31 read `Battle_ReturnToCampaign`'s loser branch, found that the ≥ 50-men survival rule is
gated on `g_battleWithdrawal` rather than on the autocalc, and concluded — correctly — that
*"under autocalc the loser is always destroyed"*. It read one `if` and stopped at it. The
branch is two nested tests:

```c
if (loser.besiegingCounty == 0 || loser.menTotal == 0) {
    if (withdrawal) {
        if (loser.menTotal < 50) { message 0x120; Army_Destroy(loser); }
        else                       loser.besiegingCounty = 0;
    } else Army_Destroy(loser);
} else loser.besiegingCounty = 0;          /* <- the outer else, which C31 never reached */
```

**The outer `else` is the rule a siege needs and neither `armies.md` §7 nor C31 has it**: a
loser that is still linked as a besieger and still has living men keeps them, and all that
happens is that its siege is lifted. C31's conclusion about the autocalc is *true* and its
reason was wrong — under autocalc the loser's men are set to zero, so the outer test passes
and the inner one runs. The rule is reachable only from a **fought** siege, where
`Battle_CheckOutcome`'s *assault repulsed* and *siege lost* arms can end a battle with the
besieger still standing. So a repulsed assault costs an army its siege and not its life,
which is why sieges are a war of attrition rather than a coin toss.

**And the shipped `Readme.txt` describes the inner rule as something the code does not.**
*Retreats (pg82)*: *"Armies that retreat will suffer some casualties. Any army that would
have less than 50 men after retreating is eliminated instead."* That is exactly the inner
branch, stated as a general rule about retreating. In the shipped binary
`g_battleWithdrawal` is written in **one** place — `UnitOrder_SiegeAttKnight`, an all-knight
AI besieger giving up on an unbreached wall — so the rule the errata generalise is one the
player can never trigger. The errata are authoritative about *intent*; the code is what
shipped. Both are recorded, and `crates/l2-kingdom`'s `return_to_campaign` takes
`withdrawal` as a parameter so the branch is reachable honestly rather than by inventing a
retreat.

**The lesson is the same shape as C31's own and it is worth stating twice, because C31
stated it and then fell for it.** *"A `[V]` on a branch is not a `[V]` on the rule the
branch belongs to."* C31 wrote that sentence about a **flag** — grep every site — and did
not apply it to the **control flow** around the flag it had just read. Counting the sites
that touch a global is not the same as reading the function to its closing brace.

**C39 — The completeness check for the lockstep checksum was a list, so it kept finding
nothing. Deriving it from the struct definitions found twelve more fields in neither the
save nor the digest, one of which is the entire diplomatic matrix.**

C30 recorded four `County` fields missing from `l2_kingdom::save`'s `Encode` impl — and
therefore, since `docs/netcode.md` §6's per-tick digest is `Canonical::hash_of(kingdom)` over
that same impl, missing from the lockstep checksum. It restored the four, and it said in as
many words that **the mechanism was not fixed**: `every_part_of_the_state_reaches_the_bytes`
was a hand-written enumeration of ~130 mutations and a hand-written enumeration cannot fail
for a field nobody listed.

**It then failed three more times, each in a way C30 predicted.** Three commits after C30 the
four lines had to be added to the enumeration by hand with nothing forcing it. The next
branch added two saved fields and did not add them either. Matching the list against `County`
by hand turned up **six** fields outside it — all six encoded correctly, which is luck rather
than the test working. And matching it against `Realm` turned up **eleven that were in neither
`Encode` nor `Decode`**, including `pairs`: standing, alliance, grudge, at-war and the gift
history between every pair of realms. Two peers could have diverged on the whole diplomatic
state of a game and every checksum they exchanged would have reported agreement. `Unit`'s
`defence_mark` — which decides whether winning a battle also wins the county — made twelve.

**What replaces it is two halves, and neither is a list.**

1. **A fixture with every field holding something other than its default**, round-tripped and
   compared with `#[derive(PartialEq)]` — the only exhaustive reader of a struct this project
   has. Saturation is the whole point: a field that *both* sides ignore round-trips perfectly
   when the source also holds the default, which is exactly why all four C30 fields survived
   the old round-trip tests. Over a saturated fixture that single `assert_eq!` *is* the
   completeness check.
2. **A census that derives the field list from the source.**
   `every_field_of_the_state_is_furnished` parses every `struct` in `crates/l2-kingdom/src`,
   walks the types from `Kingdom`, and requires each field it finds to be furnished. A field
   added tomorrow fails by name. Its two exemption tables have the right polarity — inclusion
   is the default, a line is a claim with a reason attached, and a line naming a field that no
   longer exists fails too, because a stale exemption looks like a decision and covers
   nothing.

Twenty-five ablations were run to check that this is not theatre: each of the four C30 fields
alone and together, each of the six later `County` fields, each of the eleven `Realm` fields,
`defence_mark`, and two fields *inside* `Pair` — deleted from the encoding one at a time.
**All twenty-five fail the round trip.** The hand-written enumeration is deleted, along with
`tests/save_gap.rs`, which pinned eleven of them; leaving either beside a derived check is how
the derived one rots.

**A second property, easy to miss, and the original has the bug.** A *field* can go missing
from a record; a whole *record* can go missing from the walk over an array, and no amount of
field checking sees that. `no_record_slot_is_silenced` loops over the array lengths instead.
The original game has exactly this defect in its own multiplayer sync: `Sync_BuildDigest`
(`0x00440231`) fills eight per-block digest bytes and, as its last statement before summing
them, overwrites byte 7 — the battle-unit block — with the constant 1, so that block's
divergences are silenced in the shipped build. **This class of bug is not a mark of our
carelessness — it is what happens whenever a completeness check is written by hand, in 1996
or now.**

**The generalisable rule, and it is not only about saves: completeness must be derived, not
remembered.** Whenever a test enumerates what to check, the enumeration is the thing that
will be wrong, and it will be wrong silently and in the safe-looking direction. C25, C29 and
C30 are the same shape. Where a derive macro is unavailable — `l2-kingdom` is
dependency-free on purpose — reading the source in a test is the available substitute, and
`crates/l2-testkit/tests/census/main.rs` had already established it as the house style.

**The same disease one file over, and two branches independently caught it.**
`l2_kingdom::save::VERSION` collided in four consecutive merges: two branches bumped 5 → 6
with different field sets (so the merged encoding had to become 7), then two collided at 7,
then two at 8, then this branch's entry had to move 8 → 9 → 10. Nothing checked it; the
changelog above the constant was the only guard, and only if somebody read it. This work and
C36's were both written to fix that, arrived at the same rule and even the same test name —
`the_version_is_ahead_of_its_own_changelog`, requiring the `* N —` entries to be `1..=VERSION`
with no gap and no repeat, for these
correction numbers.

**Only one survived, deliberately.** C36's landed first and reads the changelog through
`include_str!` rather than a path, and additionally requires every entry to carry a
description; this branch's duplicate was deleted rather than kept alongside it. Two tests
asserting the same property is how one of them rots, which is the whole subject of this
correction. The fourth collision, this one, is the first that a machine caught rather than an
integrator reading a doc comment — the check working on the day it was written, on the branch
that wrote it.

**C40 — A unit standing in the way was treated as an obstacle for everybody. Merchants and
transports walk straight through, and so does anything walking through a merchant.
`Unit_EnterOccupiedTile`'s three opening guards were paraphrased in two places and
implemented in neither.**

`docs/armies.md` §2.7 read *"types 3 and 4 return immediately — merchants and transports are
non-combatants"*, and `units_tick::classify_occupied` opens its ladder with *"the mover is a
merchant or a transport — **walk through**"*. Both describe the guards. Neither *does* them:
`movement::try_enter` returned `Entry::Occupied` for every occupied tile, `Entry::ends_the_move`
makes that the end of the move, and `classify_occupied` then reported `Contact::Blocked` for
the two cases its own comment says walk through. The function opens:

```c
local_8 = (flags & 1) ? 3 : 1;               /* an ordinary road or open step */
if (mover.kind == 3) return local_8;
if (mover.kind == 4) return local_8;
if (occupant.kind == 3) return local_8;
...the ladder...
```

**3 and 1 are not stop codes.** `Unit_StepOnce` returns early only above 4, so those three
returns are the tile classified as ordinary ground — the mover steps onto it and keeps going,
at the tile's ordinary cost and *without* the field surcharge, the trample or the castle
capture the tile's other bits would have earned, because the occupancy test happens first in
`Unit_TryEnterTile`.

It stood because **nothing in the workspace had ever put two units on the map at once**: the
seam that loads a save dropped `g_units` on the floor, so every unit in existence was one a
test had built by hand for a scenario about one unit. Importing the block found it in two
seasons — the England position's six merchants converge on the road junction between counties
11 and 12, each stops in front of the next, and none of them reaches a county again. In the
original they pass through each other.

The class is a new one and worth naming: **a guard that everybody described and nobody
executed.** Two documents and a doc-comment all carried the words "return immediately" and
"walk through", which read as *this is handled*; the code path they described did not exist,
and the prose was accurate enough that re-reading it never raised the question. C13 is the
summary disagreeing with the branch; this is the summary agreeing with the branch and the
*code* agreeing with neither.

The fix is one function, `movement::pass_through`, applied where the tile is classified, so
rungs 1 and 2 of `classify_occupied`'s ladder are now unreachable by construction rather than
by comment. The check is cheap and is now written down —
`a_merchant_walks_through_whatever_is_standing_in_its_way` walks six mover/blocker pairs and
asserts which four pass.
**C41 — `L2_maps.dat` is not what the game draws. Every county town on the map was rendered
as four stone quarries, because that is literally what the file says and the original
overwrites it before the first frame.**

A player looked at his county and said *"there is no town square, just 4 quarries where it
should be"*. He was describing the pixels exactly.

The town's 2 × 2 block is stored as bank `0x0c` (`Town1a.pl8`), frames 0 … 3
(`maps-layers.md` §1.2's own worked example). We rendered the file. **`Town1a.pl8` frames
0 … 3 are the quarry artwork** — four dark excavated pits — and that is not a coincidence
of appearance, it is how the game itself identifies a quarry:
`County_PlaceResourceSites` (`0x00468E61`) scans for `bank & 0x1c == 0x0c` and reads the
frame, `frame == 0` giving stone, `20` wood and `30` iron.

The stored frames are a placeholder. `Counties_PlaceSites` (`0x00468D4F`) runs
`County_FindTownTile` first, which calls `FUN_0046AC22('/', 2, county, 0x0c, 0)` and stamps
`bank &= 0xE3; bank |= 0x0c; frame = quadTable[part] + base`, and the population pass
re-stamps it **every season**:

| county population | town frames |
|---|---|
| `< 0x321` (801) | 47 … 50 (`'/'`) |
| `< 0x4B1` (1201) | 51 … 54 (`'3'`) |
| otherwise | 55 … 58 (`'7'`) |

So the town is a **village whose size is its population**, redrawn as the county grows, and
the frames the file holds are never on screen in the original at all.

**What we do now, and what it costs.** `l2-view` gains a sparse
[`campaign::Overrides`](../crates/l2-view/src/campaign/mod.rs) plane — `None` everywhere means
"draw the file" — and the map screen fills in the towns from the counties' populations.
That is one of the rewrites `Counties_PlaceSites` performs; the others (the castle into
bank `0x10`, the four resource sites) are not reproduced, and any of them may turn out to be
drawing a placeholder too. The plane exists so that finding the next one is a fill rather
than a redesign.

Two documentation errors fall out of it, both in `docs/formats/maps-layers.md`:

- §2's table labels bit `0x40` *"castle site"* and `0x80` *"settlement"*, which is C25's
  swap surviving in the one place that mattered most, because that table is the reader's
  map of the file. `County_FindTownTile` (`0x00467FD1`) scans `0x40`; `County_FindCastleTile`
  (`0x00468121`) scans `0x80` and stamps terrain `0x14`.
- §5.4 explains the 47 … 50 rewrite as *"the game was started with Starting Castle: keep"*.
  It is not a castle option; 47 / 51 / 55 are the three **village sizes** and the selector is
  the county's population.

**What made it findable, and what did not.** Nothing in the workspace could have caught
this: two of our own implementations agreeing proves nothing, and here we had only one, and
it agreed with the file. It took somebody who has played the game looking at a screenshot.
That is the third time — C21 and C22 were the others — and the pattern is now explicit
enough to state: **a renderer verified against its input file is verified against the wrong
thing.** The oracle is the running game's framebuffer, and until we diff against it, a
player's eye is the only instrument we have.

**C42 — The county strip's happiness figure was right-anchored on a coordinate that is a
left origin, and its two captions were dimmed where the original draws them in the same
colour as everything else.**

`CountyStrip_Draw` (`0x0040F7D3`) draws the two numbers with the same function and the same
argument shape:

```c
Ui_DrawNumber(pop,       ' ', " ", 0x1fc, 0xbd, &g_fontSmall, 0x3f);
Ui_DrawNumber(happiness, ' ', " ", 0x25a, 0xbd, &g_fontSmall, 0x3f);
```

**`Ui_DrawNumber` has no anchoring argument.** The calls differ in their value and their x
and in nothing else, so if `0x1FC` is where the population starts — and it is, immediately
right of the plate's peasant icon — then `0x25A` is where the happiness starts. We drew it
so that it *ended* at 602, which put a two-digit number on top of the plate's heart and
would have walked a three-digit one further left still. `docs/screens-county.md` §2.1's
table gives both as bare coordinates, and the ambiguity was resolved by guessing.

Two more from the same function, both in §2.1:

- **The county name is `g_fontBody` (`Fntl2_14.pl8`)**, not the strip's 9-pixel font. §2.1
  ends *"all of it in the 9-pixel font, which is the only place that font is used"* — the
  second half is right and the first is not. `DAT_005AEA40` is set to 1 *after* the name and
  cleared after the numbers, so the name is embossed and the numbers are flat.
- **The *Tax* and *Ration* captions are colour `0x3F`**, the same as every number beside
  them. Ours were drawn in the dim ink, which against the plate's own texture is very nearly
  invisible — a legibility bug produced entirely by inventing an emphasis the original does
  not have.

**What made it findable.** A screenshot of the running game, cropped and enlarged four
times. The layout was already asserted to the pixel by
`the_county_strip_shows_the_saves_numbers_where_the_original_puts_them`, and that test
passed throughout, because it asserted the coordinate we had chosen rather than the one the
call gives. C28's lesson at a smaller scale: a test written from the same reading as the
code confirms the reading, not the behaviour.

**C43 — The campaign sidebar's five buttons were one button of ours, drawn over.**

`crates/l2-game/src/screens/map/mod.rs` said, of the 162 × 30 strip at (478, 430): *"the
original puts a status line here, not a button; we use it to open the county panel"*. The
original puts **five buttons** there — `g_sidebarButtons` (`0x004DC680`), dispatched by
`Sidebar_Button` (`0x0043AE30`) — and the artwork for all five is painted into `Misc_cty`
frame `0x39`, which we were already drawing and then writing *COUNTY PANEL* and a status
line across.

| id | rect | sets | what |
|---:|---|---|---|
| 1 | x 478 … 510 | `g_screenId = 0x17` | raise an army, after `Levy_SetPercent` |
| 2 | x 512 … 542 | `= 0x09` | the court |
| 3 | x 544 … 574 | `= 0x18` | send supplies |
| 4 | x 576 … 606 | `= 0x1B` | castle building |
| 5 | x 608 … 638 | `= 0x0B` | the other lords |

`docs/screens-county.md` §2.4 had the table and named the last two only by the address they
dispatch to; both are read now. All five are `screens::shells` entries, so all five are
wired.

The same click sweep carries two more controls the sidebar was swallowing: the
**farm/industry labour split slider** (`FUN_00439122`, x 478 … 639, y 257 … 296), which is
the one control on the campaign screen that moves peasants in bulk and was reported as *"I
can't assign peasants"*; and the **four minimap mode buttons** (`g_minimapModeButtons`,
`0x004DC620`), of which the fourth is the zoom toggle `docs/screens.md` §7 records us having
replaced with a key.

**What made it findable.** A player said the icons in the bottom right did nothing and had
text over them. The comment claiming they were a status line had been in the file since the
sidebar was written, and it was never checked against the hotspot table sitting three
sections away in a document this repository already had.

**C44 — The custom game's twelve drop-downs do not write `g_optDifficulty` and its
neighbours. They write a different block, and one function stands between the two.**

The setup screen's twelve options had never reached a game — every one was local screen
state — and the obvious repair was twelve assignments into the `g_opt*` globals
`l2-formats` already imports. That would have been wrong for **seven of the twelve**, and
wrong in a way nothing would have caught for forty turns.

Three functions, all **[V]**:

| | | |
|---|---|---|
| `Setup_SetOption` | `0x00433BA2` | twelve arms, each writing one global in `0x0053F288 … 0x0053F2B4` — a **second** block, a hundred bytes above `g_optDifficulty` |
| `Setup_DefaultOptions` | `0x004AE539` | writes all twelve at once |
| `Setup_CommitOptions` | `0x00499DC3` | runs at *Start*, and turns those twelve into the eleven values a game is played with |

Only five of the twelve are direct copies. One is arithmetic —
`g_aiLordCount = (Nobles + 2) - humanPlayers` — and **five go through a lookup table**:
`g_timeLimitSeconds` (`0x004DBBF8`), `g_startingGold` (`0x004DBC18`), `g_startArmoury`
(`0x004DC070`), `g_startTroops` (`0x004DC110`) and `g_countyStatus` (`0x004DC0D0`). A
*Time limit* of *"4 mins"* is index 3 and **240**; wiring the index to `g_optTimeLimit`
would have produced a three-second turn.

Three things fell out of reading it that were not the point:

1. **The *Defaults* button is not twelve zeroes.** It is `[0, 0, 3, 0, 0, 0, 3, 2, 2, 1, 6, 1]`
   — five lords, a keep, some weapons, a thousand crowns, a medium county — and this tree's
   *Defaults* wrote zeroes, which is a game the original never offers.
2. **`docs/kingdom.md` §8.5 and `l2_game::victory` name the wrong campaign column.**
   Column `+0x0C` was marked **[D]** *"the opponent count"* because it runs 1, 1, 2, 3, 4, 4,
   5, 5. `Setup_CommitOptions` assigns that global from the *Starting Castle* drop-down, so
   the column is the **castle**, climbing wooden → royal up the ladder; the opponent count is
   `+0x1C`, which runs 1, 2, 3, 4, 4, 4, 4, 4. Both are corrected, and the hypothesis
   `g_startForcesSetting` is promoted to `g_startWeapons`.
3. **`g_optFightHumansOnly` is in no saved block, and the original therefore cannot reload
   it.** Adding `0x0053F284` to `l2-formats`' global list turned the battle fixtures red
   with `NotSaved`; the block table covers seven four-byte entries in that range and this is
   not one of them. `docs/bugs.md` has it. The old comment in `l2-scenario` said the option
   was merely *not exposed*; it is not *saved*, which is a different and worse thing.

The lesson is C25's and C29's again in a third shape: **a global's name tells you what
somebody thought it was, and the function that writes it tells you what it is.** Every one
of the twelve had a plausible destination one block away.

**C45 — The shell table called screen `0x17` "Hire mercenaries". It is the raise-army screen,
it is the only door to `Army_Create` a player has, and there is no mercenaries screen in the
game at all. The name set the priority.**

`docs/symbols.json` has called `0x00418653` **`Screen_RaiseArmy`** since it was read, with the
comment *"the levy slider, the six weapon stocks from realm `+0x140`, the happiness cost, and
the mercenary offer for county `+0x1AD`"*. `crates/l2-game/src/screens/shells.rs` called the
same screen **"Hire mercenaries"**, and `docs/armies.md` §5.3 says plainly that the offer
appears *on the raise-army screen*, **not on a screen of its own**.

Two names for one address, and the wrong one was the one an agent picking work would read.
`docs/plan.md` §2.2 diagnosed it before it was fixed: *"a game started from the fixture has no
army, no way to make one, and the door to making one is filed under a name that reads as
optional content"*. Mercenaries are optional content. Raising an army is the game.

This is the fifth correction of the same shape — C25 (bit `0x40` is the county town, not the
castle), C28, C29 and C41 — and the first where the cost was **not** a wrong belief about a
rule.
Nothing anybody wrote about `0x17` was false: the shell drew the right window, the right
`L2.eng` group and the right heading, and its `unfinished` line said exactly what was missing.
The cost was priority. A shell called *"the levy slider, the six weapon stocks and the
mercenary offer"* was a small piece of a subsystem nobody had started; the same shell called
*"you cannot raise an army"* is the last large gap between the engine and the goal, and it sat
in the table for weeks with the other thirteen.

So the class has an extra clause now. **A name is a claim, and a name is also an estimate.**
Correcting one of these has always meant re-reading the code; correcting this one meant
re-reading the *plan*. Where a name understates what a thing is for, nothing downstream is
wrong — it is simply never picked up.

Two things changed with it, both of which the name had been hiding:

* **`engagement::run_siege_phase` was turn phase 2 end to end and nothing called it.**
  `turn::settled` answered the phase-2 wait `true` with the comment *"sieges are out of scope"*
  — true when it was written, and stale from the moment the siege branch landed. A besieging
  army in a played turn built no engines and never assaulted. Same shape as C40: a thing
  everybody described and nobody executed, standing because no test had ever put a besieger in
  a *played turn* rather than in the phase's own harness.
* **`Army_Split` (`0x00437FD7`) charges both halves five movement points**, which nothing had
  recorded. The shipped `Readme.txt` states it in words — *"Splitting does not use all the
  movement for a turn, but cannot be done if the army has used any movement points that
  turn"* — and both halves of that sentence are in the code: the gate is `movesUsed < 1` in
  `Panel_SplitButton` and the *"does not use all"* is `movesUsed += 5` on the parent and the
  daughter. The Readme also states the two rules the code alone reads as arbitrary locals: a
  split *into* a castle has **no** fifty-man minimum and is capped by the garrison's remaining
  room, and a disband goes to the county of origin or, if that has changed hands, to whatever
  friendly county the army is standing in.

**C46 — The corner of every panel was called a tick by five documents and four source
files. It is a cursor arrow pointing into a black hole, and nobody had decoded the frame.**

The player again, looking at the real screen: *"The corner is a hotspot, it's a picture of a
pointer icon, not a mouse. Like it's an arrow pointing to a little black hole. It's a close
button… a weird one"* — and, a minute later, *"i mean it is an instruction"*.

Both. **It is a hotspot whose artwork depicts the action it performs**, and that is the
resolution rather than a contradiction.

`Ui_OkButton` (`0x0040D1BC`) draws `System.pl8` frame `0x33` for mode 0 and `0x10` for mode
1, both 24 × 24 — a fact this repository had recorded correctly since the button sheet was
first read. What it had never done is *look at the frames*. Decoded against `Base01.256`,
both hold the same drawing, mode 1 adding a raised bevel. There is no tick in `System.pl8`
at that index or near it.

The picture is a measurement rather than an impression, which is what makes the entry
**[V]** rather than a second opinion: those two frames are the **4th and 5th darkest of the
sheet's 84**, 15.3% and 11.5% of their area in near-black ink against a median frame's 1.2%,
while the widgets that really are thin strokes sit at 0.2% and 0.0%. A tick cannot come 4th
out of 84. The rank is asserted in `crates/l2-view/tests/install/main.rs` against the user's own
file, so the label cannot drift back.

It is not a decoration either. `Ui_OkButtonClicked` (`0x0040E7E4`) hit-tests a 24 × 24 box
at `(DAT_0055CE78, DAT_0057C8A0)` on a left release, and `Ui_OkButton` itself writes those
two globals — so the panel has two ways out and the game offers both. One consequence falls
out of the stash being a single pair of globals rather than a table: a screen that draws two
of these makes only the **last** one clickable.

**Both readings that preceded the artwork were half right, and that is the part worth
keeping.** The standing one had a *button* with the wrong *picture*. The reading that
replaced it went the other way: from `L2.eng` group 12 index 0, *"Click Right to Exit"*, and
from `Screen_FrameInput` closing these panels on the right button, it inferred that the
corner must be **signage** rather than a target — a clean story, arrived at from real
evidence, that the artwork does not support. Each was a confident account of one half built
entirely from evidence about the other half. **That is C3's shape inside a single 24 × 24
frame**, and it is the sixth of this species logged today; the fix in both directions was
the same and cost a minute, which was to decode the frame and look at it.

The picture is C43's own finding drawn rather than written. `Screen_FrameInput` closes these
panels on a right release; `L2.eng` group 12 index 0 is *"Click Right to Exit"*; and the
corner is the same sentence as a 24 × 24 icon. Three independent statements of one gesture,
and we had turned the third into a confirm button.

**Two more frames went the same way.** `g_confirmWidgets`' pair, 29 and 31, was written down
as *"a tick and a cross"* in two places. They are 32 × 32 pictures of **a mailed hand with
its thumb up and its thumb down** — which is a medieval game's yes and no, and reads
immediately once seen.

**What made it findable, and the rule it suggests.** A frame index is a *measurement* and
survives; the word beside it is a *guess* and does not. Every one of these labels was
written by someone who knew exactly which frame the function drew and then described it
from the function's name — `Ui_OkButton` draws the OK button, so the OK button is a tick.
That is C28's failure with a picture instead of a name, and it is cheap to avoid: the
frames are in a file we can decode, and looking at one costs a minute.

The symbol keeps its name. `Ui_OkButton` and `l2-view`'s `system::OK` are in half the
interface and renaming them would cost more than the word "OK" misleads; the comment beside
each now says what the frame holds. `docs/screens-county.md` §2.7.

**The player has now been right five times in one day** — the village being an inset (C22),
the county town, the sidebar icons, right-click, and this. Four of the five were things a
screenshot or a decoded frame would have settled at any point in the last year. It is worth
saying plainly: **on questions about the interface, somebody who has played the game is a
better oracle than the decompiler**, because the decompiler tells you what is drawn and he
tells you what it looks like.

**C47 — A new army was put on the county's lowest-numbered road tile. The original puts it
within three tiles of the county's centre, and never looks at the county at all.**

The player: *"I raised an army and nothing appeared on the map."* Two independent faults put
it out of shot and this is the first of them.

`crates/l2-kingdom/src/levy/mod.rs`'s `muster_tile` scanned all 4,096 tiles row-major for the
first free road tile **whose county id matched**, and called that `County_FindFreeRoadTile`.
The real one (`0x00428007`) is four lines:

```c
County_FindFreeRoadTile(county):
    for r in 1..=3: if Map_FindFreeRoadTileNear(county.anchorX, county.anchorY, r) return 1;
    return 0;
```

and `Map_FindFreeRoadTileNear` (`0x0046CFBD`) scans the `(2r+1)²` box around that point,
clipped to the map, row-major, accepting the first tile with `tile.unit == 0` and plane-0 bit
`0x01`. `County_FindFreeOpenTile` (`0x00428078`) is the same walk with `(flags & 0xFD) == 0`.
**[D]**, and the two functions are byte-for-byte the same shape.

Three facts follow, and all three were wrong here:

* **The search is bounded at radius 3.** A county is tens of tiles across and the near view
  is eight lattice columns wide, so our tile was routinely off the side of the screen. On the
  England fixture the player's county 8 has its anchor at (22, 36) and our muster tile was
  (30, 33) — fourteen lattice columns from the viewport's left edge. The original's is
  (23, 35), one tile from the anchor.
* **The county is never tested.** A county whose anchor sits near a border can raise its army
  onto a neighbour's tile, and the original allows it.
* **The fallback is not "passable".** `& 0xFD == 0` admits bare ground and the county-boundary
  bit and nothing else — not farmland, not rough ground, not a settlement, not a road. The
  road pass is the only way an army lands on a road, and a county boxed in by its own fields
  has nowhere to stand.

`Unit_Spawn`'s own precondition, `(tile.flags & 0xFC) == 0`, is stricter still than the road
finder's and is now reproduced: a road tile that also carries farmland or a settlement passes
the finder and fails the spawn, and `Army_Create` returns 0 — message `0xDD`, the same
refusal as nowhere to stand.

**The shape.** The name was right, the address was right, and the body was written from the
name. That is C28 again, and what exposed it was not a re-reading but a player looking at his
own screen.

**C48 — The campaign map opened at `Map_InitMode`'s scroll origin and stopped there. The
original centres it on the player's own town before the first frame.**

The second half of *"nothing appeared on the map"*, and it is why the player also could not
find his merchants or his county.

`docs/screens.md` §1.5 records `Map_InitMode`'s opening state — near zoom, row `0x4A`, column
`0x14` — and `crates/l2-game` reproduced it exactly. It is not the whole of the original's
bring-up. The last two statements of `Game_SetupRealmsAndCounties` (`0x0049BD99`), after every
realm has its county, its gold and its starting garrison, are

```c
FUN_00432746(g_playerStartTable[g_localPlayer * 2]);
FUN_0046dfd5(g_playerStartTable[g_localPlayer * 2]);
```

and `FUN_00432746` (`0x00432746`) is

```c
DAT_0053f0dc = g_counties[county].townTile;
if (DAT_0053f0dc != 0) { Map_CentreOnTile(DAT_0053f0dc); g_selectedCounty = county; }
```

So **a new game opens looking at the player's own town**, not at row `0x4A`. Ours opened on a
stretch of England the player owned nothing in: eight lattice columns, and county 8's town
fourteen columns outside them.

Two departures, both deliberate and both at the call site. The original does this at
`Game_NewGame` time; we do it the first time the campaign screen is built, because a screen is
constructed from a `ScreenId` with no game in hand. And it centres on the *start* county from
`g_playerStartTable`, which a loaded position does not carry, so we centre on the selected
county when it is the player's and otherwise on his lowest-numbered one — the same county on
turn one. The zero guard is the original's: a county with no town tile moves nothing, which is
every synthetic map in the test suite.

**One thing this cost, and it is the interesting half.** A lazily-applied default silently
overrode explicit positioning: two existing tests centre the map on a tile and then click it,
and the first `ensure` recentred underneath them. An explicit `centre_on_tile` or a scroll now
counts as "positioned", so the opening centre is a default for a screen nobody has placed
rather than something that happens to every campaign screen once. A default that outranks an
instruction is a bug wherever it appears, and here it took two red tests to say so.

**C49 — `FUN_004081A6` was called `Map_DrawCountyFlag` in four documents and `symbols.json`.
It is the gold path-preview ball. The county flag is in a different function, off a
different bit, in a different plane.**

The player: *"each county's town square would have a coloured flag waving on it, and castles
with armies in them have a flag."* Neither was drawn, and the entry point recorded for both
was the wrong function.

`0x004081A6` draws `Flags1a.pl8` frames `0x38 + cost` on tiles carrying **bank** bit `0x40`
— which `Path_MarkPreviewTiles` (`0x004A91BA`) sets on each step of the local player's
ordered path and `FUN_0046C6BA` clears grid-wide. `docs/armies.md` §2.3 had that right and
called it `Map_DrawPathMarker`; `docs/screens.md` §5, §1.3, `docs/formats/maps-layers.md`
§5.3 and `symbols.json` all carried "the county flag on a castle tile, frame
`castleLevel + 0x38`". Every clause of that is wrong, and the frame arithmetic it quotes is
the path ball's.

The flags are **`FUN_004071A0`**, gated on **bank bit `0x80`**, which
`County_FindTownTile` and `County_FindCastleTile` set on their anchor quadrants. Inside, the
branch is on **plane 0**, and the two `0x40`s are in different bytes: bank `0x40` is the
transient path mark, plane-0 `0x40` is the county town.

```c
if      (flags & 0x40)  /* the town   */ { part 0: shield = county.shieldIndex;   /* +0x07 */
                                           part 2: mercenaryOffer ? frame 0x81 : return; }
else if (flags & 0x80)  /* the castle */ { if (content == 0x14) return;           /* no castle */
                                           if (!county.garrisonUnit) return;      /* +0x1BC   */
                                           shield = units[county.garrisonUnit].shield; }
frame = shield * 8 - 8 + phase;
```

**The colour is the frame index.** `Flags1a.pl8`'s first forty frames are 32 × 24 and lie on
the artist's sheet as five rows of eight — **five shields × eight wave phases** — and
`shield = 5, phase = 7` lands on frame 39, the last of them, with frame 40 starting an
unrelated block. There is no palette remap. **[V]**, and the arithmetic closing on the frame
count is what makes it verified rather than plausible.

Three consequences worth keeping:

* **The castle's flag carries the *garrison's* shield, not the county's**, so a captured
  castle still holding somebody else's garrison flies their colours and a county's two flags
  can disagree.
* **`content == 0x14` returns.** `0x14` is the bare castle plot and `0x15 … 0x19` are castle
  types 1 … 5 (`FUN_0046826C` stamps `0x14 + castleType`), so an unbuilt castle flies nothing
  however large its garrison. Our `industry::map_toggle_for_graphic` already draws that line
  in the same place — 13 … 20 is nothing, 21 and up is the castle — which is an independent
  confirmation from a ladder read out of `Map_Click`.
* **The town's 2 × 2 carries two markers**, on plane-3 quadrants 0 and 2: the owner's flag
  and, when the county has a band standing, `Flags1a.pl8` frame `0x81` — the mercenary offer,
  advertised on the map.

**The wave is a global counter, not a per-tile phase.** `FUN_004CFB08` advances
`DAT_0057D378` once per **16 ms** of `GetTickCount` and then draws a frame; `Map_DrawFrame`
wraps it at `0x80` and sets `DAT_0057D390 = tick >> 4`. Eight frames, 256 ms apiece, a
2.05-second wave, and every flag on the map is in step. Our fixed tick is 16 ms already, so
the counter is stepped by `Screen::update` and the arithmetic is carried across unchanged —
and only a *change of phase* asks for a repaint, so a still map with flags on it costs eight
frames every two seconds rather than sixty a second.

**Why it went unnoticed for so long.** The name was in `symbols.json` with a `[verified]`
comment, and four documents cited the comment rather than the function. The bit was right
(`0x40`), the sheet was right (`Flags1a.pl8`), the clip rectangle quoted from it in §1.3 was
right — everything checkable at a glance agreed, and the one thing nobody checked was what
the frames were for. C46's rule again, one level up: **a frame index is a measurement and
the word beside it is a guess**, and here the guess had propagated into four documents
before anything looked at the artwork.

**C50 — "your merchant". There is no such thing: every merchant in the game is ownerless,
and the guard is whose *county* it is standing in.**

The player: *"I don't see the merchants on the map and of course I can't click them."* Both
halves were true, and both came from the same wrong idea.

`docs/screens.md` §6 and `symbols.json`'s `Map_Click` entry both say *"your merchant (unit
type 3) opens screen `0x08`"*. `Map_Click` (`0x0043CE1A`) reads a **unit's** owner byte
exactly once in its 1,263 bytes, on the `kind == 1` path, and never on the merchant path.
The merchant arm's guard is `g_counties[g_pickedTileCounty].owner == g_localPlayer`, and it
additionally does nothing at all — not even the refusal message — when that county has no
town tile.

That matters because **`Merchant_SpawnAll` (`0x00427ED0`) passes 6 to `Unit_Spawn`
unconditionally**, 6 being `Army_Create`'s ownerless marker, and nothing ever rewrites it:
all six merchants of the England turn-one fixture and all three of the siege fixtures carry
owner 6. A guard on the merchant's owner could never have fired. So the sentence was not
merely imprecise — it described a control path that does not exist, and our engine
implemented it faithfully: `click_unit` answered `NOT YOUR UNIT` for every merchant on the
map, for ever.

**A merchant belongs to nobody. It is county infrastructure**, and five independent things
say so: the spawn, the saves, the three functions that never read its owner,
`County_RecountMerchants` (`0x00451061`) filing merchants under a *county* with no realm
touched, and `L2.eng` 31/12 in the game's own words — *"Merchants allow a county to buy
needed supplies and raise revenue by selling goods."*

**The other half — not seeing them — was ours, and it was the same mistake wearing a
different hat.** Units were drawn as squares in `Ink::realm[owner]`, and `Ink::realm` has six
entries, `0 ..= 5`. Owner **6** fell off the end into `ink.dim`, so every merchant in the
game was a small beige square on beige-and-green terrain. The fix is not a brighter square:
`Map_DrawArmies` (`0x00408438`) draws merchants from **`Sprite1a.pl8`, the same sheet as the
armies** — only a transport uses sheet B — and its frames 0 … 47 are a 40 × 32 merchant, 8
facings × 6 walk frames. Those are placed now, and so are the armies' three size banks.

Two arithmetic corrections fall out, both against `docs/screens.md` §5:

* the rotation is **`(facing + 1) & 7`**, not `facing`, in all four tick handlers;
* the sheet is chosen by **`kind == 4` alone**, not "armies use `sprite1a`/`sprite1b`".

`0x08` is still a shell in this tree: the route is real, it centres the map on the town the
way the original does, and it lands on a screen that draws `Merchant.pl8` and does not trade.
That is deliberate. `DAT_00553C64`, which the original sets on this line, has exactly one
writer in the whole binary — this line — and two readers, both in the merchant screen's price
arithmetic, so when `0x08` grows a trade this is the call that has to carry the unit into it.

**C51 — The sound banks were read 0-based. They are 1-based, and every consequence of the
wrong reading was plausible.**

`Sound_LoadBank` (`0x00425E4B`) writes the loaded buffers to `&DAT_00522B00 + i * 4`,
counting `i` from 0. `Sound_PlaySlot` (`0x00426120`) and `Sound_RestartSlot`
(`0x00426216`) read from **`&DAT_00522AFC + slot * 4`** — a different base, four bytes
lower. So `slot n` is bank entry `n − 1`, and the two functions never appear in the same
screenful of decompiler output.

Read 0-based, everything still *worked*. The campaign bank's twelve names came straight
out of `.data`, `Unit_MoveInFacing` plays slot 12 for an army, and the resulting story was
"slot 12 is past the end of a twelve-entry bank" — an odd fact, not an impossible one, and
one that reads as a quirk of the original rather than an error in the reading. Every other
consequence went the same way: `Unit_MoveInFacing` gave a peasant mob `Fallow.wav` and a
merchant `Army.wav`; the village job table gave grain `Stonecut.wav`, cattle
`Rioters.wav` and fields `Wheat.wav`; and slot 0 was never passed by anything, so
`Click3.wav` looked like a sound with no trigger and was written into `docs/bugs.md` as
dead content. **Nine wrong facts, none of them absurd on its own.**

**What caught it was a second agent's independent finding**, arrived at from the campaign
map rather than from the sound tables: *"`Army.wav` for kind 1, `Merchant.wav` for kinds 3
and 4, `Rioters.wav` for kind 2"*. Two readings of the same three lines disagreed, which
is the only reason anyone went back to the base addresses.

**The rule this suggests is about the shape of the check, not about being careful.** The
disproof was sitting in the data the whole time and cost thirty seconds once looked for:
`g_jobSound` maps six village jobs to six slots, and 1-based they are wheat, cattle,
fallow, iron, stone and wood — **six for six**, which cannot happen by chance. 0-based
they are stonecut for grain and rioters for cattle, which is noise. **A table that maps
one named thing to another named thing is a self-checking oracle**, and this project has
one for nearly every index it reads. The check to reach for is not "is my arithmetic
right" but "does my arithmetic make the names line up" — and where it does not, the
arithmetic is wrong even when it looks fine.

That is C28's failure with an index instead of a name and C5's with a table instead of a
format: a confident account built from real evidence about the adjacent thing. It is the
seventh of the species logged, and the cheapest to have avoided.

`crates/l2-game/src/audio/names/mod.rs` now converts in exactly one place, `names::slot`, with
both proofs as tests; `docs/mechanics.md` carries the corrected tables.

**C52 — The blue outline is real, it is a *frame*, and it is on the county strip. The
player remembered it in two places and was right in both; this document has now been
wrong about which job it tests.**

Five interface defects reported in one message, four of them about assigning peasants:
*"The peasant slider of industry isn't draggable, should be. I can't double click idle
peasants in a task to remove them from the task, there's no 'blue outline' for idle peasants
(eg too many on dairy)… The text should be black not white over the happiness, the peasant
slider I think had a blue outline if there were idle peasants as well."* All five are in the
binary.

**The blue outline is `Misc_cty.pl8` frames `0x4B` … `0x55`, and it is measurable.** Eleven
frames, a contiguous run, and every one of them is drawn two pixels up and left of the plain
frame it replaces. Ten of the eleven are **exactly four pixels wider and four taller** than
that plain frame, which is what a two-pixel ring around an unchanged picture measures as,
and **every non-transparent pixel of that two-pixel border is one of three palette entries,
all of them blue**: `95` = `rgb(0,0,121)`, `65` = `rgb(157,202,234)`, `64` =
`rgb(194,230,255)`. That is asserted in `crates/l2-view/tests/install/main.rs` against the user's
own file, so "blue outline" is now a measurement rather than a recollection. The eleventh —
the castle, `0x40` → `0x4E` — is 23 × 26 against 32 × 34 and is a different, larger picture
that also carries the ring; it is written down as the exception rather than smoothed over.

**Two signals, and they are *not* the same test**, which is the part the player's memory
merged and the part this entry exists to separate:

| where | condition | frames |
|---|---|---|
| the farm/industry slider's thumb | `county.labour[8].workers != 0` — **anybody** idle | `0x3D` → `0x55` |
| a produce icon on the strip | `labour[slot].useful < labour[slot].workers` — too many on **that** job | five pairs |

`crates/l2-game`'s `county.rs` carried a comment saying the swap happened *"when the castle
job has workers"* and that *"which of the nine job slots that test reads is not settled"*.
It is slot **8**, idle townsfolk, and it is one line of `CountyStrip_Draw`. The guess had
been sitting beside the answer.

**The outline is the other end of a record we already had.** The labour record is three
`i32` per job — workers, a wanted floor, a useful ceiling — and `Panel_JobDetail` already
coloured the count red *below* the floor. The blue ring is *above* the ceiling. Same three
words, both ends, and neither was invented for the occasion.

**The double click is its own input arm, and the single click is deferred to make room for
it.** `Village_DoubleClick` (`0x00439DF0`) sits between `Village_BandStart` and
`Village_ClickJob` in `Screen_FrameInput`'s screen-`0x02` ladder and is the **only** reader
of `DAT_004EABC5` in the binary — a flag the window procedure sets from message `0x203`,
`WM_LBUTTONDBLCLK`. So Windows counts the clicks, not the game. `Village_ClickJob` is then
gated on `DAT_004EABF0`, which the frame poll sets only once a click has stood **300 ms**
without a second one: the job popup deliberately opens a fraction late, because until then
the click might be half of a double click. Ours does the same, counted in ticks rather than
milliseconds, because nothing below `main.rs` may read a clock.

What the gesture *does* is `FUN_00439F6A`: a job below its floor takes people from the idle
pool, a job above its ceiling puts its surplus back, and a double click on the idle cluster
runs both passes over every job — shedding first, filling second, because one pass would let
whichever job came first take people the later ones needed.

**The slider is press-and-track, not the village's three-screen gesture.** `FUN_00439122`
acts while `DAT_004E65CC` — the button's *level* — is set and `DAT_004EA4B0` says the
pointer moved, and returns without doing anything on the release. No dead zone, no second
click, and `g_screenId` is never touched. Reading the three flags out of the frame poll at
`0x004B2D5A` settled in one sitting a question that would otherwise have been a guess
between two plausible mechanisms.

**And the strip's text is `0x3F`, which is black.** Every `Ui_DrawText` call in
`CountyStrip_Draw` passes it — the county's name, the population, the happiness, the tax
rate, both captions — and `0x3F` in `Base01.256` is `rgb(0,0,0)`. Ours drew all of them in
`Ink::text`, which resolves to white, on the original's parchment plate. C42 had already
corrected the *anchoring* of the same two calls by reading their arguments; the colour
argument was the last one on the line and nobody read it either. **The argument was there
both times.**

**The player is now right ten times out of ten on the interface**, and five of those were in
a single message. The pattern from C46 holds exactly: every one of these was a *word* beside
a measurement — "castle job" beside a slot number, "tick" beside a frame index, `ink.text`
beside `0x3F` — and in every case the measurement was already in the file.

**C53 — Ale's five happiness are a *seasonal* allowance, not a lifetime one. Four documents
said "nothing in the binary resets it", and the reset is eleven lines away from a function
all four of them cite.**

`Ale_Apply` (`0x00428C42`) caps its gain at `5 - county[+0x219]`, the happiness ale has
already given this county. `docs/kingdom.md` §7.6, `docs/mechanics.md`,
`docs/symbols.json`'s `Ale_Apply` entry and `l2_kingdom::county::County`'s own doc comment
all drew the same conclusion from the same search: *nothing writes `+0x219` except
`Ale_Apply`, so the five points are for the life of the game and a county that has had them
will never gain from ale again.*

`Happiness_UpdateAll` (`0x0044BAEA`) writes it, every season, for every county:

```c
g_counties[i].shownArmy   = 0;
g_counties[i].shownEvents = 0;
g_counties[i].aleHappinessGiven = 0;      /* +0x219 */
g_counties[i].shownAle    = 0;
```

It sits **between two fields all four documents had already described**, in the middle of the
display-field reset every one of them quotes. The search that missed it was for writers of
`+0x219` in the *ale* code; the write is in the *happiness* code, one line above a field
(`shownAle`) that our own crate was already resetting correctly on that very line. The
crate reset the display and left the allowance, so our ale was strictly meaner than the
original's for the whole game.

**`Readme.txt` had said so, and it was read as being about something else.** Its *"Ale
Limitations"* section — *"Ale can only be purchased once per county per season. Its benefit
is also limited to +3 happiness per purchase"* — was on file and cited for the *purchase*
limit. Its plain claim that the benefit is **per season** is the correction, and it went
past because the sentence people quoted from it was the other one. The errata is a
first-class oracle (`CLAUDE.md`), and here it was right about the horizon and this binary
disagrees with it about the number: the ladder's cap is **5**, as `MOV` immediates in
`Ale_Apply` and again in `Ale_PreviewGain`, not 3. Both are recorded rather than reconciled,
because "the Royal Edition readme describes a +3 that this executable does not implement" is
a finding and averaging them would not be.

The shape is C42's and C52's for the third time: **the fact was inside a function the
document already cited, on a line beside one it already quoted.** What is different is that
here a *fifth* source — the game's own errata — had stated the conclusion in English, and
the search that would have found it was a search of the same file for a different phrase.

**C54 — The four merchant accumulators are not "this season" and "the total". Nothing
resets them and nothing reads them, and the hypothesis said so itself.**

`docs/hypotheses.json` named realm `+0x104`/`+0x108` `spentThisSeason`/`spentTotal` and
`+0x10C`/`+0x110` `receivedThisSeason`/`receivedTotal`, with the caveat *"nothing in the
corpus resets either, and if neither is ever reset the pair is something else entirely."*
The check the caveat asks for now runs: across the whole binary the only writers are
`Merchant_Trade`, which adds to both of a pair, and `Game_SetupRealmsAndCounties`, which
zeroes all four at new game. **There are no readers at all.**

So the subject half of each name is verified — two accumulate purchases, two accumulate
sales — and the role half is refuted. They are promoted to `docs/symbols.json` as
`trade_spent_a`/`_b` and `trade_received_a`/`_b`, deliberately unhelpful names, because a
name that says *when* would be a claim about a horizon this executable does not have. The
entries are deleted from `hypotheses.json` rather than softened, per that file's own rule.

The general point is worth keeping: **an unread accumulator is evidence about a feature that
was cut, not about one that exists.** `g_goodsStock` at `0x004D8950` is the same finding on
the other side of the same screen — fifteen entries that read exactly like a merchant's
stock, and no instruction anywhere reads them. Two cut mechanics, both visible only as data
nobody consumes, both on the merchant.

**C55 — A missile is not a hit that is animated. It is an object that traverses, and it
strikes whoever is standing in the cell it enters — not whoever it was aimed at.**

`docs/mechanics.md` carried *"missiles are computed and never fired — a hit resolves,
nothing flies"* for a long time, and the cost of it was measured the moment the
campaign–battle seam landed: sixty archers fought as sixty men carrying unused bows, and the
fought path disagreed with the fixture oracle while the autocalc reproduced it to the man.
The seam test therefore asserted that the books balanced and **deliberately not the winner**.

**The question that had to be settled before a line could be written** was whether the
original resolves a shot at launch and merely animates it, or whether the arrow genuinely
traverses and can be blocked. It changes the answer completely: the first is a distance
check and a damage roll, the second is a hundred-slot array of objects in the lockstep
state. It is the second, and the evidence is one line of `Missile_Step`:

```c
g_otherBattleMan = g_battlefield[missile.cellOffset].figure;
```

The victim is read out of the cell the missile has **just entered**, fresh, every sub-step.
**Nothing anywhere in the 0x4C-byte record remembers who the shot was aimed at** — `+0x06`
is the *shooter* — so an arrow cannot check whether it hit the right man, and does not. A
body in the flight path takes it; a miss coasts on past the target and can kill a second
rank; a target that dies or walks away is not tracked; and the friend/foe test is on the
**owner** byte rather than the side, so a friendly body neither takes the arrow nor stops it.

Three more facts that were not guessable and are now `[V]`. **The timing is one number
wearing two hats**: four sub-steps a tick at 1/32 of a cell each is exactly ⅛ of a cell a
tick, and the range in `g_missileStats` is stored in *eighths of a cell* — so the same
number is the distance and the tick budget, and `range >> 3` is the range in cells with no
conversion anywhere. **A missile is born a cell out**: `BattleMan_FireMissile` runs eight
`Missile_Step`s on the spot before the arrow is ever drawn, and a shot can already have hit
something before anybody sees it. And **one hit per missile is structural rather than a
rule**: every impact test is gated on `ttl == 0`, and a hit sets `ttl = 2`.

**The fixture is the check, and it moved.** The same saved position, the same seed, the same
eleven counts a side: the fought battle used to be **won by the player with 56 men of 178**
against a saved game in which he lost and both armies were destroyed. It is now lost by him,
the militia holding the field with 8 men of 182 where the autocalc's ladder walks 36 home.
`crates/l2-game/tests/seam/main.rs` asserts the verdict now, and the caveat is gone with the gap
it described.

**Two things the brief and this tree had wrong, found on the way.** `Missile_Step` does not
raise `g_siegeBreachScore`; it adds **one** to a wall cell's own counter, and only the
sixteenth hit collapses the cell — `FUN_0047DFE0`, which is what scores, one point per
orthogonal neighbour still standing. And missile **class 7 is boiling oil, not a falling
man**: `docs/battle.md` §0 and `docs/symbols.json` both said *"falling men"*, the only
spawner in the binary is the oil path, and there is no class 6 at all.

**C56 — The completeness check for the *battle* checksum did not exist, and writing one
found `Fighter::progress` outside it.**

C39 established the rule — *completeness must be derived, not remembered* — and derived a
check over `l2-kingdom`'s save. Nothing did the same for `l2-sim`, whose lockstep encoder is
a hand-written list in `crates/l2-sim/tests/lockstep.rs`, and a hand-written list cannot fail
for a field nobody put in it.

Adding the missile array was the occasion to write one. It reads the field names of `Missile`
and `Fighter` out of the source and requires each to appear in the encoder; its first run
failed on **`Fighter::progress`**, the sub-cell walk counter. Two peers that disagreed about
how far a figure was through its current cell would commit to the next cell on different
ticks — and every checksum they exchanged up to that point would have agreed. Exactly C39's
shape, one crate over, found the moment the check was derived rather than remembered.

The exemption table has C39's polarity: inclusion is the default, a line is a claim with a
reason attached, and a line naming a field that no longer exists fails too. The missile array
is hashed **slot by slot over all hundred**, live and free alike, which is C39's *second*
property — a whole record can go missing from a sweep and no amount of field checking sees
it.
**C57 — The county's four industry records were never imported, so every county claimed
every resource; the village drew none of the three buildings that depend on them; and half
of the mine on the map was not clickable because the building overhangs its own tile.**

A player reported *"a county that clearly has iron has no iron mine in the town center and I
can't click the iron mine on the world map to enable/disable that."* It reads as one defect
and it is three, on three different layers, and only the middle one had ever been looked at.

**1. `+0x295`, `+0x296` and `+0x297` were not read.** `l2-scenario` imported fifty-odd county
fields and skipped the four twenty-four-byte industry records entirely, so every county
arrived from `County::new()` with `has_resource: true` and `enabled: true` — all four
resources, all four switches on, in all fourteen counties. The file says otherwise, and it
**checks itself against the map**: `County_PlaceResourceSites` (`0x00468E61`) writes `+0x295`
at load from the county's `Town`-bank tiles, so the byte and the terrain are two recordings
of one fact. Over the England turn-one fixture they agree **56 times out of 56** — and it is
not a vacuous agreement, because 15 of the 56 are *false*: iron and stone come out
complementary in thirteen of the fourteen counties and county 5 has neither.

The switches are just as far from the default: **five of the fifty-six are on**, and they are
the wood cutting of exactly the five counties that start owned. So the map's toggles had all
been drawn — and, worse, *acted on* — in the opposite position to the one the player sees.

**2. `Village_Draw` blits three buildings and we drew none of them.** Read out of the
corpus, the three calls are consecutive and each is gated on a resource:

```c
if (county.industry[0].hasResource) Pl8_DrawFrame(villani2, 0x29, 0xac, top + 0xe5);  /* wood  */
if (county.industry[3].hasResource) Pl8_DrawFrame(villani2, 0x28, 0x4c, top + 0x0c);  /* stone */
if (county.industry[1].hasResource) Pl8_DrawFrame(villani2, 0x2b, 0x4c, top + 0x0c);  /* iron  */
```

Three things that were guessed and are now read. **The sheet is `villani2.pl8`, not
`Misc_cty.pl8`** — `l2-view`'s own doc comment named the right frames in the wrong file, and
`villani1.pl8` and `villani2.pl8` were not loaded by anything. **The lumber camp is a third
building**, at the bottom right; the documented pairing was only the two that share a spot.
And **the mine is drawn after the quarry at the same coordinates**, which is safe precisely
because of the complementarity the fixture shows: no county holds both, so the later blit
never covers the earlier one.

Note the distinction that was already right and stays right: a county with *neither* still
shows cluster 0's **slot** — `Village_DrawPeasants` loops 0 … 7 unconditionally. What was
missing was the *building*, not the slot.

**3. The mine overhangs its tile, and the hit test was the tile.** `Town1a.pl8` frame 30 is
**58 × 47** on a 58 × 30 tile — seventeen rows of headframe above the diamond, and more of
the building inside the diamond's bounding box but outside the rhombus. Swept pixel by pixel:
**1,314 pixels of the mine are painted and 857 of them were on the tile.** The whole upper
half of the building — the part anybody aims at — was dead, and because our map has a
fall-through the original does not have, a click there **opened the county panel** instead of
doing nothing. The forest is worse at 22 rows of overhang.

**This is the one deliberate departure from the binary on that path, and it is stated as
such.** `Map_PickTile` (`0x00429ba4`) is pure geometry: it divides by the pitch and resolves
the diamond with a parity and remainder test, and never looks at a pixel — so in the original
the top of the mine belongs to the tile behind it, where `Map_Click` finds no flags and does
nothing at all. Ours tries the diamond first and, only if that misses, tests the tile's own
frame **opacity mask**. It can add an answer where the original had none; it can never move
one. The alternative — reproducing the dead zone faithfully — reproduces a defect that this
project's own fall-through makes considerably worse than it is in the original.

**Two more readings fell out of `Map_Click` and are recorded rather than acted on.**
`Map_ResolvePick` (`0x0046D5FE`) **snaps a click on a multi-tile object to its north-west
anchor**: `part & 0xf` is divided and remaindered by the object's width to walk back to the
first tile, so all four quadrants of a town or a standing castle resolve to one. And the
whole dispatcher is wrapped in `if (g_mapZoom != 2)` — **at the far zoom the campaign map
does not respond to a left click at all.**

**What the pattern is, since this is the fifth visual defect a person has reported after the
code was merged.** C41's lesson was *a renderer verified against its input file is verified
against the wrong thing*. This one is narrower and sharper: **the village screen had eleven
tests and not one of them asked what the county's own record said.** Every test drove the
picture from the *labour* fields, which were imported, and none from the *industry* fields,
which were not — so a struct field that no importer ever wrote and every screen read as
`true` passed the whole suite. The three assertions added here are all of the same shape:
they compare two independent recordings of one fact (the record against the map, the drawn
region against the frame it should hold, every painted pixel against the toggle it should
reach), and each of them fails on the code as it stood.

**C58 — A unit is picked by its *tile*, not by the marker we drew on it. Ours asked a
nine-pixel box on a 58 × 30 diamond, so most clicks on a merchant missed it — and our own
"a second click opens the county" caught them.**

The player, in the same session as C57: *"there seems to be some weird thing where a certain
county is 'selected', and if I click a merchant while the map has a different county selected
it will open up the tax window."*

**The selection is innocent.** `Map_Click` consults `g_selectedCounty` for exactly one thing,
and it is not a hit test: the site and merchant arms compare it with the picked county in
order to decide whether to *re-centre* first. The pick itself is positional throughout.

**The hit test was the defect, and it is C57's defect again.** `Map_ResolvePick`
(`0x0046D5FE`) reads `g_pickedTileUnit = g_tiles[t].unit` — **the whole tile is the unit**.
Ours hit-tested the little square marker instead, `unit_marker_half + 1` around the tile
centre, which is nine pixels across at the near zoom; the merchant that is actually drawn is
a 40 × 32 figure from `Sprite1a.pl8`. So a click on the visible merchant usually resolved to
no unit at all, fell past the settlement, town and field arms, and landed on ours. Fixed the
same way and for the same reason: **the tile first, which is the original's entire answer**,
then the drawn figure's opacity mask, because `Map_DrawArmies` anchors a sprite on the tile's
*bottom vertex* and it therefore stands up over the tiles behind it. The tile wins whenever
it holds a unit, so the fallback can add an answer and can never move one.

**What a click on empty ground does in the original: nothing.** This was asked as a separate
question and it has a flat answer — `Map_Click` has **no county-selection arm**. Its only
writes to `g_selectedCounty` are inside the merchant, town and industry-site branches, beside
a `Map_CentreOnTile`. Selecting a county from the map is entirely ours, and so is the second
click that opens its panel.

**That is worth stating on its own, because it is the amplifier under both reports.** In the
original a hit test that misses costs nothing — the click falls off the end of the function
and the player clicks again two pixels lower. In ours a miss *does something*: it selects,
and a second miss opens a modal county panel. Every geometric shortfall anywhere on the map
is therefore converted into a visible wrong screen. The convenience is kept for now — the
county strip needs a selection and the original's routes to one are the strip and the minimap
— but it should be read as a standing multiplier on hit-test accuracy rather than as a free
extra.

**C59 — The flags and the minimap tint were not broken. The sidebar being dead under the
village was, and the reason a human found all three is that the suite never looked at the
canvas.**

A player reported two things missing from the campaign map: *"I noticed the minimap had
default colors, it didn't actually identify who owned a county, and I didn't see the colorful
waving flag over my county."* **Both render at `main`, on his own save as well as the
fixture**, and the way to know that is to render rather than to read the code.

| claim | measured at `main` |
|---|---|
| the town flag | `Flags1a.pl8` frame `(shield−1)×8+phase` matches **exactly** on the canvas: **285 opaque palette indices** of a 32 × 24 frame, all agreeing, at (236, 176) — on the England fixture *and* on the install's own `lastturn.sav` |
| the minimap tint | setting every county unowned moves **2,651 pixels** inside the 116 × 116 rectangle, and the ramp rows those pixels came from are **{1, 2, 3, 4, 5}** — exactly the five colours England's five owning realms fly |

**So what was he running?** The flags reached `main` in `098895e`, at **01:17 on 9 September**,
three commits before the report; the minimap's owner tint reached it in `c67d0e8` at **00:51 on
8 September** and has not changed a line since. There is no build in which both were absent
*and* the sidebar he had just filed five defects against existed. The flag half is simply a
binary built before 01:17; the minimap half does not correspond to any build, and the most
likely reading is that he saw the untinted **unowned** counties — row 0 is the raster's own
shading, deliberately, so on England nine of the fourteen counties really are "default
colours" — and generalised. Worth knowing: *"the tint is missing"* and *"most of the map is
unowned"* look identical to somebody who has not counted.

**The pattern is real even though these two were fine.** Three visual features have now been
reported missing after being merged. The flag and the merchant both *did* have a pixel test —
each diffs two canvases and checks the ink landed inside the right rectangle — and **the
minimap's tint had none at all**. A diff says *something* changed in a box, so it passes a
garbage sprite and it passes the wrong frame of the right sheet. The two tests added here
match the **artwork itself** and then move one field of the save and require the picture to
follow: change `shield_index` and the *same pixel* must fly the other shield's flag; change
who owns the counties and the set of ramp rows that move must be exactly the set of owning
colours. The minimap one has to be a **difference** rather than a census, because `MAPnn.PL8`'s
raster carries pixels the overlay never touches and one of them (`0x38`, the beige) is by
coincidence an entry of ramp row 3 — a census reports a realm nobody owns.

**And the failure mode is worth naming, because it is not blankness.** `chrome::realm_colour`
clamps a zero colour *up* to 1. A tint that has lost its input does not go grey; it goes
uniformly **red**, which is a plausible-looking picture. That is exactly the "a wrong offset
reads as zero and a clamp turns it into a plausible colour" trap `scenario.rs` already refuses
to walk into by storing the colour byte raw — the same trap, one layer up, and it is why the
new test asserts *one row is the shape of the failure* in its own message.

**And writing the test for the *other* flag found something the report had not.** C49 claims
two flags — the town's, in the county owner's colours, and the castle's, **in the garrison's**.
Trying to assert the second one against the five siege fixtures skipped: not one save in the
tree had a garrisoned castle. They all do. **The relation is stored from one end and read from
the other, and nothing joined them.** The original keeps both halves — county `+0x1BC` names
the unit, unit `+0x198` names the county, both **[V]** in `docs/armies.md` — and
`Castle_Garrison` writes them together; `l2-scenario` imported only the unit's half, and
`County::new` seeds `garrison_unit: 0`. So every loaded game arrived with **no castle
garrisoned anywhere**, and the castle flag was not merely unseen by the player, it was
**unreachable**. It is one loop, and the place it goes is not obvious: put it where the units
are installed and the county loop's `*c = County::new()` wipes it a hundred lines later, which
is where it went first.

The flag is what exposed it and the flag is the least of it. `conquest`'s ownership test,
`divide`'s garrison arm and `siege`'s still-inside check all read the same field and had all
been reading zero. `l2-scenario`'s
`a_castle_garrison_reaches_the_county_it_is_standing_in` runs over **every** save the machine
can offer rather than one fixture, because the failure was silent on all of them.

**The real defect was three feet to the right.** The same player: *"The slider on the right is
disabled when the town square window is open, I remember that being clickable I think, I'll
check."* He checked, in the original: *"everything is still clickable with the town square
open… The slider does indeed still work with town square open and causes no issues."* He is
right, and `Screen_FrameInput`'s `g_screenId == 0x02` arm says so outright — six guards before
a single village verb, and all six are the campaign map's:
`FUN_0043292d` is `Hotspot_Test(0x262, 0x20, &g_minimapModeButtons, 4)`, `FUN_00432967` is
`Hotspot_Test(0x1DE, 0x1AE, &g_sidebarButtons, 6)`, then `CountyStrip_Click`,
`Labour_SplitSliderDrag`, `CountyStrip_JobClick`, `FUN_00439079`. Every one hit-tests
`x >= 0x1DE` = 478, so the rule is *"the column at 478 keeps working, and nothing else does"* —
`Map_Click` is **not** in the ladder, so a click on the terrain round the inset still does
nothing.

**The `0x05` and `0x06` arms test none of them.** Banding and carrying run
`Village_BandRelease` / `Village_Drop` and stop. So the sidebar is dead for exactly as long as
a peasant is in the air, which reads as intermittent from the outside and is the kind of thing
that gets tidied into uniformity by somebody who never read the other two arms. It is
reproduced and asserted, `docs/bugs.md` B63a.

**`Transition::Pass` is what it cost, and it brought a second finding with it.** Our machine
offered input to the top screen and stopped, which is right for a modal popup and wrong for an
inset whose arm begins with somebody else's guards. A screen may now decline an event and let
the one underneath have it — and the moment a lower screen can *act*, the question is where
its `Push` lands. The original answers it: **`g_screenId` is one byte and there is no stack**.
Of the 100 writes to it inside `Screen_FrameInput`, **57 are the literal `0`**; only 15 restore
a remembered screen (11 `g_menuPrevScreen`, 2 `g_screenIdSaved`, 2 `g_sliderPrevScreen`), and
none of those is the village. So a screen opened from the sidebar over the village exits to the
**map**, and the village goes with it — which is precisely the third thing the player reported:
*"when you close that dialogue it will close town square and that dialogue, probably something
to fix so it only closes the dialog you opened, but list that in future bug fixes that diverge
from the game."*

`Machine::apply_at` truncates the stack to the depth that acted, which reproduces that
structurally rather than as a special case: our stack behaves like one byte exactly where the
original has one byte, and stays a stack everywhere else. **Not fixed, on the owner's explicit
instruction** — catalogued as `docs/bugs.md` B63, with the note that the switch belongs on
`Options`' `Quirks` and not on `Tables`, because `Tables` is hashed into the save header and a
quirk there would invalidate every existing save.

**The three minimap modes, in the same branch and off the same table.** *"Most of the minimap
options aren't working, those should be quite easy to implement, it's just the same minimap
with different colors based on food, happiness and population (or sickness, not sure)."* They
are implemented now, and three things came out of it that the documentation had wrong.

**The county fields are `+0x01`, `+0x02`, `+0x03`, not `+0x0B1`, `+0x0B2`, `+0x0B3`.** The
`+0xB` was `0x0053F9B3` read as an *offset* when it is an *address* into `g_counties`
(`0x0053F9B0`) — an off-by-a-base that had been sitting in `docs/screens.md` §3 unchallenged.
They are three of the five bytes `Sync_CompareState` skips, which is exactly what they are:
interface state. The writer is `Minimap_ComputeBands` (`0x00451BBA`), found by scanning the
binary for divide-by-20 sites — there are two — and `Minimap_DrawOverlay` calls it first on
every draw. Labour is `+0x03` and takes 0, 5 or 6; food is `+0x02` and takes 0 or 6; happiness
is `+0x01` and is `happiness / 20`. **Happiness, not population and not sickness** — the
player's own guess was the half he flagged as a guess.

**Two of the three modes routinely index off the end of their own ramp, and that is the
shipped behaviour.** The ramp has six entries and both the food and labour bands can be 6, so
those pixels colour nothing: the food overlay is a single red mark on counties that went short
and nothing else. `Minimap_ComputeBands` *has* a branch that spreads the ration over bands
1 … 5 — behind `DAT_00553E60`, which is zeroed at `0x00497500` and toggled only in the window
procedure. A debug flag. The shipped path is reproduced and the other one is not.

**And two tables that look like one are two.** `0x004D28F8` is six bytes and `0x004D2900` is
six rows of *eight*, with two unindexed bytes between them; the realm ramp's unused second half
of each row is the used half with `0x20` substituted — the selected-county colour, prepared in
the table and then computed by hand instead. The rating ramp's direction is confirmed
**from the artwork**, independently of the code: `Misc_cty.pl8` frame 91, the strip drawn while
an overlay is up, is a six-swatch colour bar whose pixels read the table reversed, tick at one
end and cross at the other. That is the C52 move again — a measurement in a shipped file
settling a question the disassembly could only imply.

**The four mode buttons are not radio buttons**, which `symbols.md` said they were. In mode 0
buttons 1–3 pick a mode and 4 toggles the zoom; in any other mode 4 turns the overlay off and
1–3 do nothing at all, so food to happiness is three clicks. The artwork agrees from the other
side: frame `0x5C` has four buttons and frame `0x5B` has the bar and one.

**The one that keeps recurring**: the player has now been right eleven times out of eleven on
the interface, and every one of those eleven was settled by a *measurement that was already in
the file* — a slot number, a frame index, a colour argument, and this time six function names
in a row in an arm nobody had read. C46's pattern, C52's pattern, and now C59's.

**C60 — A turn had no duration. Three of the player's four reports were that one fact, and
the fourth met C58 coming the other way.**

A player, in one sentence: *"can't seem to move my army, and the merchant seems to just
teleport on end turn and the screen doesn't go dark"*. Then, correcting himself with the
sequence from the original: *"the merchants move and then it fades out then in which hides
the season change visuals just abruptly changing."* And separately: *"mouse scroll needs to
be like…half that speed, not sure if it's a game default or some cycle thing."*

**The teleport, the missing fade and half of the immobile army are one defect**, and it is
structural. `end_turn` ran the phase machine to completion inside `Machine::handle`, so every
phase of a turn happened **between two frames**. A merchant walked its entire route in the
time it took a function to return, which on screen is a teleport; there was no interval
during which a screen could be dark; and an ordered army was never seen to take a step.

C35 established that `Units_Tick` has one call site and it is the frame loop, immediately
after `Turn_Tick`, never reading `g_turnPhase`. **The half that was not spent is that the
dispatch therefore happens *many times*.** The seven phases originate the game's own orders
and then wait for the units they started to stop moving; those waits are not bookkeeping,
they are the **pacing**, and they are the reason a march is something a player can watch.
C35's own note said the correction was about the dispatch and not necessarily the pacing.
It was about both.

`TurnStep::Running` is the fix: one `Turn_Tick` / `Units_Tick` pair per fixed tick, the map
drawn between every pair. On the England position a turn is **48 frames**, and the six
shipped merchants are each seen on several distinct tiles across them — asserted, along with
the property that matters more, which is that the turn spread over frames produces *exactly*
the state the all-at-once turn produced. Spreading a turn over frames is a display change and
must never be a simulation one.

**`Units_Tick` also runs on frames that are not part of a turn**, and that is the other half
of the immobile army. The original's loop calls it whenever the game is up, so an army the
player orders walks away while he watches. Ours reached the sweep only from inside a turn, so
an order was accepted, `moving` was set, a path was written *and drawn*, and nothing moved
until End Turn. It is bounded by `moveAllowance - movesUsed`, so a player who sits on the map
gets no extra movement — asserted over a thousand idle frames.

**The fade is real and it is entirely in the palette.** `FUN_004B0CB4(restoreScreen, rawFlag,
palPtr)` has exactly two call sites in the binary, both on the turn boundary: `Turn_Tick`
phase 7 with `rawFlag = 1` after `Season_Advance`, and `FUN_0049A3E6` with `0` after
reloading the seasonal art. The two branches differ by a factor of four — a fade to **one
quarter brightness and back** — and the stepper at `0x004B0E03` moves each channel by at most
12 per step over palette entries **10 … 245 only**, which is why the chrome stays lit while
the map dims. Sixteen steps each way. No dither table, no 50 % blit: `l2_view::fade` produces
a `Palette` and `Canvas::to_rgba` does the rest, so a fading screen draws exactly what it
always draws and answers `Screen::fade` instead.

**What the fade is *for* was inferred and is now confirmed.** It was recorded as cover for
the seasonal art reload and the autosave, from the call sites alone. The player, who has
never seen that reasoning, says it *"hides the season change visuals just abruptly
changing"*. Two unrelated sources meeting is what promotes an inference, so our base render
is now held back until the fade bottoms out — the art changes in the dark, which is the whole
job the effect is doing.

**The army he could not move was a second defect, and two agents found it from opposite
ends of the same afternoon.** This one started from *"can't seem to move my army"* and the
other from *"if I click a merchant… it will open up the tax window"*; both arrived at
`g_pickedTileUnit` being read out of the tile record, and both replaced a nine-pixel marker
box with a tile pick. **C58 is the entry for it** and its version is the one that stands,
because it adds the drawn sprite's opacity mask underneath the tile — a figure is anchored on
the tile's bottom vertex and stands up over the tiles behind it, so the mask can add an answer
where the tile has none. Nothing here re-argues that.

**What this half contributes is the measurement and why nothing caught it.** The near-zoom
army frame is **40 × 32** and the box was **9 × 9**; after the fix, **460 of the figure's 504
opaque pixels resolve to the tile it stands on**, asserted against the user's own
`Sprite1a.pl8`. And the reason no test saw it: every test runs on `Assets::placeholder`, where
there is no sprite sheet, `draw_unit` returns false, and the fallback marker is drawn *at the
tile centre* — **the one configuration in which the old hit test and the picture agree**. The
suite was not weak; it was run in the only world where the bug does not exist. So the
assertion had to be install-gated, and it compares the pixels the sprite paints against the
tile the pick resolves them to, rather than checking that a click at a chosen coordinate
works. **Two agents converging on one defect is cheap; a test that only passes because the art
is missing is the thing to keep noticing.**

**A third defect fell out of looking**: `pick_tile`'s diamond used `tile_w / 2` and
`tile_h / 2`. `Map_PickTile` divides by `g_mapTileHalfStep` and `g_mapRowStep` — the half
**pitch** and the row step. The near tile is 58 wide and the pitch is 60, so the diamonds were
two pixels narrow and **did not tile the plane**: 56 dead pixels around every tile centre.
A `None` from `pick_tile` is not a refusal — the click falls through to county selection — so
a march order aimed at one of them quietly reselected a county. The seams are sparse and are
*not* on the line between two tile centres, so the first assertion written for them passed
with the bug still in; the one that stands sweeps a tile's whole neighbourhood.

**The scroll was three times too fast, and the player was right that it is both a default and
a cycle.** `Map_EdgeScroll` is called unconditionally every frame from five `g_screenId` arms
of `Screen_FrameInput`, so the *detection* runs at frame rate; the *movement* is gated inside
`Map_ScrollStep` by `Map_ScrollThrottle` (`0x004BBBE3`), which is a wall-clock minimum
interval on `timeGetTime`:

```c
q = (100 - g_optScrollSpeed) / 10;
if (q >= 10) return 0;                 /* speed 0 never scrolls */
if (g_screenId == 0x10) q += 2;
if (q * 12 + 2 > elapsed) return 0;
```

`g_optScrollSpeed` (`0x0053F234`) is a 0 … 100 slider in steps of ten shown as 0 … 10, and
its **shipped default is 60** — written by the options-defaults routine at `0x004AE310`,
which is unnamed in `symbols.json` and also writes `g_optGameSpeed = 90` and the settings
magic `0x7EC`. Sixty is 50 ms, which is **20 tiles a second**. Ours scrolled one tile per
fixed tick: 62.5. He said half; it was a third. **[V]** — decoded from the binary, not
inferred.

**The move-order click guard is a bug we do not have, and that is worth writing down as
loudly as a bug we do.** `g_hoverDamper` was renamed `g_moveOrderClickGuard`: forty frames of
deadness so the press that *opens* move-order mode is not read again as the press that
*confirms* the destination. It exists because `Screen_FrameInput` polls the button's **level**
every frame. Our `Event::Click` is edge-triggered — one event per physical press — and
`Map_Click`'s army branch returns, so the selecting click cannot reach `Map_ConfirmMoveOrder`
in the same call. Porting forty frames would have been porting the shape of a defect in an
input model we do not use. What landed instead is an assertion of the property the guard
protects.

**And the path markers are the game's own art now**, which matters beyond appearance. A
player: *"there are colored dot images for the army walking dots."* `Map_DrawPathMarker`
(`0x004081A6`, C49) draws `Flags1a.pl8` frame `0x38 + n` where `n` is the accumulated cost.
`docs/armies.md` §2.3 marked the mechanism **[V]** and one clause **[I]**: *"that frame
`0x38` is specifically the grey one — nobody has looked at the sheet."* Somebody has now.
Frames `0x38 … 0x4E` are **23 frames of one 15 × 15 silhouette**, 177 opaque pixels each —
one picture recoloured, which is what "indexed by cost" predicts and which a set of different
pictures would have refuted — and **`0x38` is the only frame in the run with no colour in it
at all**. The count of coloured pixels then climbs from 13 to 39 across the ramp. `0x4E`, the
castle marker, is the opposite extreme: not one grey pixel, a different picture. The
inference is now a measurement. So **the cost selects the colour** — not the realm, not the
shield, not the unit's kind.

That last one is the reason to draw them at all. `Unit_OrderMove` writes nothing when no path
is found, and an unreachable destination is an *accepted* order with an empty path — so a
refused order, a hopeless one and a good one all looked identical. **If the player cannot see
whether his order was taken, he cannot tell our bug from his own mis-click**, which is
exactly the position this report started from.

**Four reports, four defects, and the tests were green throughout.** Two of them were
invisible because the test suite runs without the game's art, one because nothing in it
counts frames, and one because nothing measured a rate. The pattern under all four is the one
C46 named: *a measurement and a word beside it that nobody checked agreed* — 9 × 9 beside
40 × 32, `tile_w` beside `pitch`, "one tick" beside 50 ms, and a turn described as a loop
when the thing it models is a frame.

**C61 — We reproduce artwork and skip behaviour. A player found two missing input arms on one
screen in one evening, and counting the rest says we reproduce 43% of what the original does
with a mouse.**

Three things happened in an hour and they are one thing. Taken separately each is a small bug;
taken together they are the measurement this project had not made.

**The reports.** *"The original has the army steps on hover, ours just populate on click."* And a
minute later: *"you cannot deselect an army."*

Both are `Screen_FrameInput`'s screen-`0x10` arm, which is four clauses long and which nobody had
read:

```c
if (g_screenId == 0x10) {                       /* the map, in move-order mode */
    if (sync_latch || turn_not_yours) { g_screenId = 0; redraw; }
    if (Map_EdgeScroll()) return;
    if (g_mouseLeftPressed && g_moveOrderClickGuard < 1) {
        g_screenId = 0; DAT_0056D64C = 1; Map_ConfirmMoveOrder(); }
    if (g_mouseRightReleased) { g_screenId = 0; g_redrawRequest = 2; }
}
```

The last line is the deselect. The hover is the other half: `Screen_DrawWidgets`' `0x10` arm is
`Map_HoverUnitTarget()` and nothing else — **where every other screen draws a widget table, this
one recomputes the route under the cursor.** It decrements the click guard, marks the route
through `Path_MarkPreviewTiles` (`0x004A91BA`), and re-runs the descent only when the hovered tile
changed. `Map_DrawPathMarker` (`0x004081A6`) then draws a ball on every marked tile **and clears
the mark as it draws it**, which is why the trail does not accumulate as the cursor sweeps.

`Path_MarkPreviewTiles` is the **only writer of tile bank bit `0x40` in the whole binary**, and it
runs only from the hover, which runs only on `0x10`. So the gold balls exist in move-order mode,
they show the route you have *not yet committed to*, and they vanish the moment you commit.

**We drew the same artwork from the opposite end.** The agent that did the path markers
established the sheet thoroughly and correctly — `0x38 … 0x4E` are 23 recolourings of one 15 × 15
ball, `0x38` is the one with no colour in it, the cost selects the colour — and then wired it to
`unit.path`, the *ordered* path. A picture the original never shows, drawn from the right sprites
in the wrong direction at the wrong time. **The sprite sheet was read and the behaviour was not**,
and that sentence is the whole entry.

**The correction that was itself wrong.** This entry was drafted once already, and the draft was
wrong.

The instruction was to remove our county-selection convenience — a click on grass selected the
county, a second click opened its tax panel — because a player had reported it: *"there's some
weird thing where if you click anywhere on grass it opens up the tax window too."* Reading
`Map_Click` produced a "last arm" that selects and recentres and opens nothing, and a conclusion
that C58 had been wrong to say there was no such arm. Code was written, tests were rewritten to
assert it, and C58 was edited in place to apologise for a claim that was correct.

**There is no last arm.** `Map_Click` ends in its terrain ladder; the tail is
`else { DAT_0056D64C = 0; }`, a scroll latch. The code quoted as a free-standing arm is the
**prologue of the industry branch** —

```c
else if (g_counties[g_pickedTileCounty].owner == g_localPlayer) {   /* flags & 0x80 */
    if (g_pickedTileCounty != g_selectedCounty) {
        if (g_counties[g_pickedTileCounty].townTile == 0) return;
        g_selectedCounty = g_pickedTileCounty;
        Map_CentreOnTile(g_counties[g_pickedTileCounty].townTile);
    }
```

— guarded by tile flag `0x80` **and** by the county being yours. `Map_Click` writes
`g_selectedCounty` three times, in the village, industry and merchant branches, exactly as C58
said. C58 needed no correction and has been left alone.

**Selection from the map is a side effect of arriving somewhere. It is never a verb of its own.** A
click on plain ground, on sea, on a foreign county, or on your own county away from its town, its
fields and its buildings changes nothing at all.

What is worth carrying is not the fact but the shape: **the correction written to fix a misreading
was itself a misreading of the same function, in the same session, by someone who had been told to
be careful.** It was caught by re-reading the decompilation before committing, which is the only
thing that has ever caught one of these. Three greps that find nothing become a claim; one grep
that finds something overturns it; and a fourth reading overturns that. `docs/method.md` §4.

**What was ours, and is now gone.**

- **The county-selection arm and its tax panel.** A click on plain ground now does nothing, and
  `a_click_on_plain_ground_changes_nothing_at_all` asserts it over the whole kingdom.
- **"Click the selected army again to cancel."** Removed, and this one is instructive. It was a
  reasonable-looking convenience *and it was standing where the real deselect goes*. In the
  original that click is a destination, not a re-selection: move-order mode is `0x10`, so
  `Map_Click` is unreachable, and `Map_HoverUnitTarget` has already cleared `g_moveOrderAvailable`
  for the tile the army stands on. Same outcome, different mechanism — and the mechanism
  generalises to every tile the fill never reached, which the convenience did not.
- **Ordering an unreachable destination from the map.** `Unit_OrderMove` really does accept an
  order with an empty path — `docs/armies.md` §2.3 is right — but a human click cannot reach it,
  because the hover gate stands in front. The test that asserted otherwise now asserts the
  acceptance in `l2-kingdom`, where it happens, and the gate on the screen.

**What was missing, and is now there.**

- `Map_HoverUnitTarget` (`0x004A8E0B`) — the route under the cursor, recomputed on pointer motion,
  descending a flood fill run **once** when the army was picked (`Map_BeginMoveSelection`,
  `0x0043723A`), exactly as the original does it.
- The right button cancels a selection (`0x10`'s fourth clause) instead of opening the information
  panel, which is screen `0`'s arm and was firing in both modes.
- `Map_Click`'s village and industry branches select the county they belong to, which they did in
  the original and did not here.

**And note what is deliberately still absent.** A click on empty ground does **not** deselect. It
is the obvious fix, it is what a modern game does, and it is not what this one does — that click
is `Map_ConfirmMoveOrder` and it either places an order or returns. Putting it in would have been
the same invention as the tax-panel convenience, made in the opposite direction and for a
better-sounding reason.

`g_moveOrderClickGuard` (`0x00553ECC`, 40 frames) is also absent, and that one is a difference of
model rather than an omission: it exists because `Screen_FrameInput` polls the button's *level*
every frame, so one physical press reads as a click on every frame it is held. Our `Event::Click`
is edge-triggered. Recorded here rather than dropped silently.

**The number.** The user's inference was that if hover-versus-click was missed, the connection to
the original is weaker than our documents imply. It is. Three screen groups were enumerated arm by
arm out of the decompilation — every hotspot, hover, drag, double-click, right-click and key — and
compared against our source:

| screen group | arms the original has | we reproduce | |
|---|--:|--:|--:|
| village, the two drag screens, the job popup | 22 | 16 | 73% |
| the right column, the menu bar, the county panels, `0x04`, `0x11`–`0x13` | 114 | 64 | 56% |
| the battlefield (`0x28`, `0x29`, `0x2A`, `0x2B`) | 49 | 0 | 0% |
| **total** | **185** | **80** | **43%** |

The battlefield zero is honest rather than alarming — those screens are unbuilt, and
`screens/battle.rs` is the campaign-map *prompt*, not the battle. Excluding it, **80 of 136, 59%.**
That is the number to argue with, and it is the first time one has existed.

**The denominator is provisional and is being corrected downward.** An exhaustive scan of every
`mov byte ptr [g_screenId], imm8` — 212 sites, `0x00`…`0x45` — finds **no writer of `0x28` at
all**, and no decompiled function assigns it either. Its `Screen_FrameInput` and `Screen_Draw`
arms are dead code, so the battlefield is three live screens and the arms audited on `0x28` sit
in a denominator they do not belong in. Counting arms cannot detect that; counting *writers of
the screen id* can, which is a hole in the audit's own method and is recorded in
`docs/agents.md`. **Do not quote 43% until it is regenerated** — the corrected total goes into
`tools/figures/figures.js` so it cannot go stale the way 34 other figures did.

One of the three inventions below is also worse than described here. Screen `0x12`'s arm is
**entirely multiplayer** — a sync latch and a timeout that returns 0 unconditionally when
`g_multiplayer == 0` — so in single player it does nothing at all, and the prompt's only exits
are the tick and the cross in its widget table. Our right-click-to-Decline is not an untested
addition to an existing arm; it stands where the original has **no input path whatsoever**. It
is being removed, and recorded as *an invention removed* rather than as a bug fixed — which is
the first countable data point for the question the arms file exists to answer.

Three patterns fall out of it, and none of them is "we were sloppy":

1. **The gap is at the level of *behaviours within* a screen, not screens.** Every screen module is
   supposed to open with the painter's address; no behaviour has any such convention. Measured: 10
   of our 16 screen modules cite at least one address in their module docs, and `map.rs` — 74 lines
   of header, the screen both of today's misses live on — cited **none**.
2. **Right-click is the systematically missed gesture.** Village group: 2 of 4 missing, and one of
   the misses is *wrong* rather than absent — a right-click while carrying peasants leaves the
   village instead of cancelling the carry. Right column: 3 of 12 missing. Battle: 6 of 6. "Right
   click exits" was learned early and applied everywhere; the original uses that button for four
   different verbs.
3. **We implement the arms a feature needs and stop.** The armies work end to end and hover was
   missing. The ration slider steps, drags and double-clicks in the original; ours steps. The
   division screen has 18 of its 20 arms and moves ten men per click where the original moves one.

Three inventions were found too, which is the same failure pointing the other way: right-click to
Decline on screen `0x12` (that arm has no right-button test at all), our sidebar hover highlight,
and the two conveniences removed above.

**The rule that came out of it.** The user, and it is now rule 5 in `CLAUDE.md`: **if we implement
a feature we must find its equivalent in the old binary's functions.** It is rule 4's other half —
rule 4 governs what we may *claim*, this governs what we may *build* — and "we could not find it"
is a finding to report, not a licence to invent.

Stated rules do not hold on this project; checked ones do. The numbering protocol was written
after four collisions and did not prevent the fifth. `git add -A` is blocked by a hook because
guidance was not enough. Five of six tool failures returned clean, plausible, wrong answers and
every one was caught by something external contradicting it. A sixth rule in a list has the
enforcement of the ones that failed, so the proposal for what would check it is in
`docs/agents.md`, and the tables above are its first data.


**C62 — A person can pick Ireland and play Ireland. Building the second world constructor
found five things about the first, and the fifth is the one worth keeping.**

`Map_InitScenario` (`0x004676E0`) is written: `crates/l2-scenario/src/newgame/mod.rs`. Pressing
*Start* on the custom page now runs `Game_NewGame`'s own three steps in its own order — the
world, then the twelve options, then one immediate `Season_Advance` — so the slot the map
list highlights is the world the campaign screen opens on, from an empty `Game` and with no
save anywhere in the path. All 44 shipped maps start and take a turn
(`crates/l2-game/tests/newgame/main.rs`). The line the setup page drew about itself,
*"NOT IMPLEMENTED: STARTING ON A MAP OTHER THAN THE SAVE'S"*, is gone.

**The check is the two constructors held against each other.** England out of
`L2_maps.dat` and England out of `lastturn.sav` are two readings of one map from two files
authored separately, and they agree exactly on everything the map decides: **fourteen town
anchors, fourteen adjacency lists, 280 field tiles, 56 industry resource bytes, six merchant
routes, six merchant start counties and six merchants**. The county plane matches on all
4,096 tiles; the flags plane differs on exactly the 56 dwelling-plot bits, which is one
season of `County_UpdateDwellings`; and the terrain plane differs on **67 tiles in six
classes, every one of which names the pass that made it** — 42 field tiles the season grew
or the lord repainted, 5 wood sites stepped from idle to working (exactly the five owned
counties), and 20 castle tiles stamped from the bare plot `0x14` to a standing keep `0x17`
by `FUN_0046826C`, which is keyed on the castle's *level* and is deliberately not the world
builder's.

**Four corrections to what was written down.**

* **`FUN_00497E65` is `PlayerStart_Shuffle`, and it is why which realm you play changes
  every game.** `docs/environment.md` recorded the realm→county assignment as *rolled per
  game* — an observation, from two independently created England saves disagreeing — and
  deliberately excluded it from the fixture's fingerprint. This is the code: between
  `Mercenary_Init` and `PlayerStart_Compact`, it re-deals the live start-table entries into
  each other's slots with a random offset and a forward probe. The start *counties* never
  move; only who gets which. Reproduced on our own `Pcg32`, because the original's two
  31-bit LFSRs are not in any save — the shape is the original's and the stream cannot be.
* **`FUN_0046DA4B` is `County_CollectFieldTiles`, and twenty fields per county is a fact
  about the map rather than a cap on a counter.** It fills `g_countyFieldTiles` from the
  map and, when a county has a twenty-first farm tile, **razes it**: terrain 0, frame 6,
  flags zeroed, bank back to base. It stops being farmland before the first season runs. No
  shipped map reaches the branch, which is why nothing had ever noticed it; the branch is
  exercised on a synthetic slot.
* **`County_PlaceBlacksmith` does not give every county a blacksmith.** `symbols.json` said
  the weapons site *"is derived rather than authored, which is why every county has one"*.
  433 of 434 do. County 4 of slot 8 (Africa) has **no tile whose flags byte is zero at
  all** — its 57 tiles are every one of them road, boundary, rough, plot, farmland, town or
  site — and the candidate test is `flags == 0` exactly, so the original's own guard
  refuses. That county can never make a weapon. C21's shape again: a plausible generalisation
  written beside a correct mechanism, and nobody counted.
* **A new game opens at zero tax in every county.** `County_Reset` (`0x00451150`) sets the
  population, the ration, the split, the dryness, the shares and the stores, and writes **no
  tax rate**; the county record was zeroed wholesale by `FUN_0046EA28` in `Game_NewGame`'s
  preamble and nothing else puts one there. The England turn-one fixture's own bytes agree —
  `taxRate` is 0 in all fourteen counties. `symbols.json`'s `[inferred]` comment on
  `County_Reset` said *"tax 50"*, which is `dryness = 0x32` read one line off.

**And the fifth, which is a defect of ours and the reason this entry is worth reading.**
`County::farm_style` (`+0x1FE`) — the field `AI_ManageFields(0)` dispatches the *unowned*
counties on — **was never imported at all.** Every loaded game's fourteen counties arrived
at style 0 and every neutral county was farmed as a style-0 lord would farm it, whatever the
file said. It is imported now, and the map path seeds it the way `County_Reset` does,
`countyId & 1`; the two agree on 12 of England's 14, the two that differ being counties whose
lord had overwritten the seed by turn one. That agreement is also what says the offset is
right.

**The pattern, and it is the fifth instance.** After the four county fields missing from the
save encoder *and* the digest (C30), the four industry records `l2-scenario` skipped, and the
garrison relation stored on the unit and read off the county (C59), this one has a new face:
**a field can reach `CountyState` and stop there.** Deleting the single line of
`Scenario::skeleton` that carries `farm_style` into the county left the entire
two-constructor diff green — because a diff of two `CountyState`s cannot see the step *after*
`CountyState`. Two constructors agreeing is `CLAUDE.md`'s warning one level out: it proves
the seam is symmetric, not that the seam reaches the simulation. So the diff reports three
verdicts and not two — **agree**, **differ, because…**, and **both silent**, the last being a
finding — and it re-checks every field it calls *agreed* on the `Kingdom`, where the rules
read it. Both ablations now go red; six were run and all six do.
**C63 — The season, the fields and the village's clock; and a resource table that says a
filename is not evidence.**

Three pieces of the map were read and not drawn, and they went in together. Two of them
carried an explicit unmeasured assumption, and one of those assumptions was right and the
other quietly wrong in a way that would have been hard to see.

**The measurement that decided the whole first piece.** `docs/screens.md` §2.1 said the
seasonal swap is safe *"provided the four seasonal files of a bank really do share a frame
table. That is the one thing here nobody has measured."* It is a cheap measurement and it
decides whether the season is a lookup table or a real piece of work, because
`campaign::Overrides` stores a **frame index** — if frame 47 of `Town1c.pl8` were a different
cell than frame 47 of `Town1a.pl8`, every county town would revert to a quarry each autumn.
They share one: over 1,398 frame comparisons across five banks, the frame count, the canvas
anchor `(X, Y)`, the size and the shape agree in every season, and the **only** difference
anywhere is the overhang-row byte on nine `Roads1?.pl8` frames — 109, 111, 113 … 119 — by one
or two rows. Those nine are inside the crop blocks based at 108/112/116/120, so they are a
crop that grows needing a taller picture. Artwork varying, not an index moving. It was a
lookup table.

**The assumption in the same sentence that was wrong.** The same paragraph, and
`maps-layers.md` §1.1, say the `a`/`b`/`c`/`d` suffix *"**is** the season, four sets per zoom,
entries 0–31 and 32–63"*. It is the season for entries 0–31 and it is **not** for 32–63.
`g_resourceTable`'s zoom-2 half names `base2a`/`mtns2a`/`roads2a`/`town2a`/`castle2a` in all
four of its season blocks: the far view does not change with the year, and the twelve zoom-2
seasonal files on disk are never opened, exactly as `Flags1b/c/d.pl8` are not. The obvious
implementation — take the near zoom's names and swap the letter, take the far zoom's and do
the same — would have been wrong for three seasons in four, and **not visibly wrong**:
`Town2a.pl8` has 61 frames and `Town2b/c/d.pl8` have 94, so the far map would have drawn a
different sheet at every index without erroring anywhere.

The rule that comes out of it is worth more than the feature: **the resource table is the
authority on which file a bank loads, and the filename is not.** `Zoom::banks` is now that
table — a 4 × 5 array per zoom, transcribed from `0x004DA050` — rather than a suffix rule, and
`MapAssets` interns it by name, so the far zoom's repetition costs nothing and the
season-invariance is a fact in the data instead of a claim in a comment. Twenty-five names,
twenty distinct files.

**The artwork also settled which letter is which season**, independently of the loader
arithmetic: over the sixteen grass frames of each `Base1?.pl8`, `a` is 99.1 % green, `c` is
**0.3 %** green, and `d` is far the brightest. Autumn has no green in it and winter has snow.
Spring, summer, autumn, winter — which is what `(g_season - 1) * 8` already said, now with a
second source.

**The fields: a function that is its own documentation.** `FUN_0046D7F4` — named `Terrain_Set`
here, because four documents referred to it only by address — is the single writer of a tile's
`content` byte and picks the graphic in the same statement, so it *is* the terrain → frame map
and nothing had to be inferred from what the tiles look like. Two corrections to
`maps-layers.md` §5.5 came out of re-reading it: the `104` arm is a bare `else` and so catches
`0x1D` and up as well as `0x13 … 0x16`, and the third parameter is **dead** — all sixteen call
sites pass zero, including both callers of the one function that forwards it. The frame is
exactly `base + (storedFrame & 3)`.

The `& 3` deserves its own line because it is what makes the feature possible at all. Every
base is a multiple of four except 130 and 134, and `oldBase` exists for precisely those two —
so the low two bits of a farm tile's frame **never change for the life of the game**. That
turns the picture into a pure function of `(terrain, the byte the map file stored)`, and a
renderer can recompute it without tracking a tile's history. A stateful function with a
stateless answer, and the stateless answer is only visible once you notice which constants are
multiples of four.

**The village's clock, and a file that was not spare.** `Village_Animate` draws **six**
overlays and only three of them are the resource buildings' — the other three run in every
county, which nobody had noticed. The sixth is the single read of `villani1.pl8` anywhere in
the executable, a file this project had recorded as *"loaded by nothing"*: it is the iron
mine's loop, 21 frames of which the game plays 18.

`villani2.pl8`'s own frame table then confirmed the whole reading from a direction the
decompiler cannot reach. Its 44 frames fall into five blocks of equal-sized cells laid out in
rows on the artist's sheet — 26 × 29, 39 × 40, 15 × 12, 32 × 42, 19 × 18 — and the blocks are
**exactly** the five runs the counter bounds predict, start index and length, five times over,
with the three static buildings and one stub left over and nothing short. That is the strongest
evidence in the piece and it cost one frame-table dump. Counter bounds are a claim; block
boundaries in a file somebody else drew are a witness.

**The clock itself is `Tick_Pulses` (`0x004BBC80`)**, and it is not a frame counter: a 20 ms
gate on `timeGetTime` feeding a divider chain that sets eight one-frame booleans at 80, 160,
320, 640, 1040, 1280, 1920 and 2560 ms. The village takes two of them, and so does the
campaign flag. So *"once a frame and wrapped"*, which is what four documents said, was
describing the call site rather than the rate: the slow overlays run at 6.25 Hz.

**Where the clock lives, and the constraint that put it there.** `AnimationClock` is on
`VillageScreen` and is counted in fixed ticks handed to it, never in wall time.
`docs/netcode.md` D-12 forbids the simulation learning anything from a clock, and nothing in a
save or in the lockstep digest may depend on which frame of the smoke is showing — two clients
whose villages are on different frames are looking at the same county, not desynchronised.
The test asserts it directly: a hundred ticks of the clock leave `Kingdom` byte-identical.

**And a quirk switch that does not belong on `Options`.** A player asked for the county-name
emboss (B64) both reproduced *and* switchable. `docs/bugs.md` §6.3 recommends `Options` for a
quirk set and is right about every quirk it argues about — all of them change a rule, which is
where its three constraints come from. A text shadow changes no rule, so putting it in the
hashed options would be the *wrong* answer rather than the expensive one: D-12 says display
state must not reach the simulation. `Quirks` is on `Assets`, whose definition is already
*"everything the screens draw with, not part of the world"*, and §6.3a now says there are two
sets with a one-line test between them — **if flipping it can change a number in a saved game
it is behavioural; if it can only change which pixels are painted from the same numbers it is
presentation.**

**The tests, and the lesson from the two that were already on record.** This subsystem has
produced two sharp lessons about tests that ran in the wrong world, and both applied here.
Every seasonal claim is asserted against the user's own installed files, install-gated; the
emboss pair is read back off the canvas **as palette indices**, by reconstructing which of
`Ui_DrawText`'s three passes owns each pixel, so a colour that merely looked right could not
pass; and the season test **ends a real turn** and looks at the map rather than assigning to
`kingdom.season` and reading the lookup back — `docs/agents.md`'s rule that a field is only
tested if something a test reads was written by something the game runs.


**C64 — `castleBuilding` meant the opposite of its name, and four correct readers were
holding the wrong writer up.**

`County::castle_building` (`+0x1C1`) was documented here, in `docs/kingdom.md` and in three
Rust doc comments as *"the type under construction"*. `Castle_Order` (`0x00436D02`) has the
field's **only** write in the whole binary and it is one line:

```c
if (county.castleType != 0) county.castleBuilding = county.castleType;
county.castleType = newType;          /* immediately, not on completion */
```

It is the castle you **had**. `castleType` is the castle you are getting, from the moment
you order it. Nothing ever clears `castleBuilding`, which is safe because every reader is
gated on `castleDegraded`.

**What makes this C46's shape rather than a typo is that all four readers were already
right.** `Tax_CollectAll` charging *"the lower of standing and building"*,
`Siege_LaunchAssault` fighting `castleBuilding - 1`, `Army_BeginSiege` refusing on
`castleDegraded == 1 && castleBuilding == 0`, and the free-archer top-up firing on
`castleBuilding < castleType` — every one of those had been read out of the binary and
transcribed faithfully, and every one of them reads as arbitrary under the wrong name and as
obvious under the right one. Two of them were also *wrong in effect*: an assault fought the
scaffolding instead of the standing castle, and the *"this castle is under construction"*
refusal was unreachable, because our writer put a non-zero target in the field on every
order.

**Nobody noticed because nothing could order a castle.** `castle_degraded` had no writer a
player could reach — the chooser screen did not exist — so the whole block was dead code
with a green suite over it, which is C27 for the seventh time. Three further inventions came
out with it, each of which had a *"this is a choice, not a finding"* comment attached
admitting as much:

* the materials were debited **up front**; the original carts them in season by season and
  gates all castle labour on the delivery (`docs/kingdom.md` §7.5.1);
* `order_castle` **refused** when the realm could not pay; the original has no affordability
  guard at all, only *"you already have that one"* and *"that one is smaller"*;
* the work counted **up** against the workforce; the original counts `+0x1CC` down, and
  clamps the percentage to 99 whenever any work remains so that rounding can never finish a
  castle.

The comments were honest and they were still load-bearing for four other rules. **A field
that is read by four traced rules and written by one invented one is not half-verified; it
is a verified reading of an invented model.** The cheapest thing that would have caught it
is the thing that did: making the field reachable from the screen the original reaches it
from.

**C65 — A digest cannot audit the encoder it is made of. Every "is this field covered?"
answer this project has given was measured with the wrong instrument, including mine, tonight.**

`Canonical::hash_of` is three lines: `value.encode(&mut c); c.finish().hash`. `l2_kingdom::save::checksum`
is the same encoder. **The lockstep digest is not a check on the encoder — it is a projection
through it.** A field absent from `encode` is absent from every digest, on every peer,
identically, so two timelines that have both lost it agree perfectly.

**Measured, not reasoned.** `Industry::has_resource` was removed from `save.rs`'s encoder and the
whole workspace run. **Two tests go red, and both are round trips** —
`a_game_round_trips_field_for_field` and `a_season_report_round_trips_including_its_tagged_union`.
Not one digest assertion fails. `ten_seasons_from_a_reloaded_game_are_the_same_ten` is the
strongest one we have — it saves a played game, reloads it, and compares
`checksum(original)` against `checksum(resumed)` after each of ten further seasons — and it
**passes with the field dropped**, because both sides hash the same smaller thing.

That is worse than it first reads. With `has_resource` unencoded the reloaded kingdom is
genuinely a different world — a mine with no ore behaves differently from one with ore — and ten
seasons of divergence still did not raise the digest, because the difference has to *reach some
other encoded field* before the number can move. The digest catches a field it covers going
wrong. It cannot catch a field it does not cover, and it cannot tell you which case you are in.

**This retracts a claim of mine from earlier tonight.** I wrote that removing `has_resource` or
`garrison_unit` from the encoding *"fails eight tests each"*, and offered it as evidence that the
derived census had closed C30. The number is two, not eight, and the number was never the point:
**the question was whether the digest covered the field, and the experiment could not answer
that question no matter what it returned.** A correct experiment, a wrong inference — which is
the same shape as C61's first draft, twice in one session, and the reason both are recorded
rather than quietly fixed.

**So what is the real check?** `assert_eq!(back, game)`. It works for a reason worth naming: the
`PartialEq` it uses is **derived from the struct's field list**, and the encoder is **hand
written**. Two independently maintained lists that must agree — the same shape as
`symbols_md.js`, `figures.js` and the citation lockfile, and the only shape that has ever caught
anything here.

**And it has a hole, which is C30's own hole in a new place.** The round trip compares one
fixture. A field added to the struct and not to the encoder is caught **only if `a_game()` sets
it to something a defaulted decode would not produce.** Leave it at its `Default` and both sides
are equal and the test passes. The fixture is hand maintained, so the derived half of the pair is
only as wide as somebody remembered to make the other half.

That is exactly how `County::farm_style` (C62) and `Unit::mission` (`+0x1A`, found by the AI
agent an hour later) both survived: read by the rules, written by nothing on the import path, and
equal to zero on both sides of every comparison anybody ran.

**Proposed, not built** — a source-text check, in the family that already works here. Read each
`#[derive(…PartialEq…)]` struct that crosses the save boundary, read its `encode`/`decode` pair,
and assert **every field name in the struct appears in both**. It cannot prove a field is encoded
*correctly*; it can prove none was forgotten, which is the failure that has now happened six
times. It is cheap, it goes red on the commit that adds the field, and it needs no fixture to be
clever. The alternative — making the fixture derived — cannot be done in Rust without a macro,
and a macro that generates the thing under test would be the same mistake one level down.

**Built, and falsified before being believed.**
`crates/l2-testkit/tests/encoding/main.rs` reads the source text: every `impl Encode`/`impl Decode`
pair, the struct's field list, and the assertion that each field is named in both halves. **220
fields across 21 types.** Two experiments, both red, both with the field named in the message:
dropping `out.bool(self.has_resource)` from the encoder — *the exact case the digest passes* —
and adding a field to `County` that nothing encodes.

Writing it reproduced this project's commonest tool failure twice, which is worth recording
because both were clean, plausible and wrong. Resolving a codec's type by short name across the
workspace matched `l2_formats::save::Unit` for `l2_kingdom::unit::Unit`, reporting twelve fields
of the raw `.sav` record as missing from a codec that has never seen them; and it matched
`l2_kingdom::trade::Order` for a test fixture in `l2-net`, reporting six more. Both were caught
by *reading the failures* rather than by counting them — 24 findings looked like a productive
first run. Resolution is now required to be same-crate, and a name that will not resolve there is
reported as unverifiable rather than answered about the wrong type.

**Two limits, stated because an unstated limit gets trusted past.**

1. **It cannot say a field is encoded *correctly*.** `out.u8(self.a)` written twice and
   `self.b` never passes this check and is wrong. It proves nothing was *forgotten*.
2. **It does not reach the importer, which is where both live instances actually are.** This is
   the part that revises the proposal as approved. `County::farm_style` was not dropped by
   `l2-kingdom`'s encoder — it was dropped by `l2-scenario` building a `County` from a `.sav`,
   a path that never touches `encode`. **This check would not have caught it, and will not catch
   `Unit::mission` either** — a field that does not yet exist on `main`, so it could not be the
   proof it was asked to be.

**And the importer's fix is not a lint at all.** It builds its structs by assignment onto a
default — `c.farm_style = s.farm_style;`, forty-odd lines of them — so a forgotten field is
silently left at zero. **A struct literal with no `..` makes every one of those omissions a
compile error**, enforced by rustc, permanently, for free, and with no scanner to go wrong. That
is strictly better than anything in this entry and it is the work to schedule: the two fields we
know about, and every future one, in a construct the compiler already checks.

So the honest summary: the source-text check **narrows** the hole on the half of the boundary it
can see. It does not close it, and the half it cannot see is the half that has actually bitten us
twice.

Until the importer is converted, the rule to state plainly wherever coverage is claimed: **"the
digest covers it" is not a sentence anybody can support by running the digest.** Ablate the
encoder and read *which* tests go red, not how many.

**C66 — The raise-army screen was floating over the wrong picture, and the button that
raises an army was on the screen nobody had built.**

A player: *"The hire an army is pretty botched at the moment. Instead of the blacksmith with
a listing of their tools, it's just a weird popup with a lot of placeholder stuff."* Twelve
out of twelve, and both halves of the sentence were literal.

**The finding is one line of `Screen_Draw`.**

```c
else if (g_screenId == '\n')   { Screen_Armoury(firstFrame); }
else if (g_screenId == '\x17') { if (firstFrame == 1) Screen_Armoury(1); Screen_RaiseArmy(); }
```

**One painter, two screens.** `Screen_Armoury` loads `armoury.pl8`, paints the room, and ends
with `Palette_Set(armoury.256)`; `Screen_RaiseArmy` then draws a `Ui_DrawBox` on top of it and
never clears. So the levy window is a window *on the armoury*, in the armoury's palette — and
`screens/army.rs` answered `is_overlay() == true` with no palette, which put it over the
campaign map in the campaign colours. That is the *weird popup*, exactly: a box with nothing
round it. The *blacksmith with a listing of their tools* is the room it should have been
standing in, and the listing is `FUN_00418426` — six weapons at fixed positions on the walls,
**each drawn only when the realm owns one**, so the picture is an inventory.

**And the raise button was ours and in the wrong place.** `Army_RaiseConfirm` is not reachable
from screen `0x17` at all. Its callers are `FUN_00435AE8`, bound to hotspots 6, 7 and 8 of
`g_armouryHotspots` — the three words down the armoury's right-hand edge, `L2.eng` 69/6, 69/7
and 69/8: **Create, Change, Cancel**. Screen `0x17`'s entire widget table is three records: a
*Continue* button that goes to the armoury, and the tick and cross of the mercenary offer.
Filing `0x0A` as a shell therefore did not leave a screen unbuilt; it left **the door out of
the levy screen unbuilt**, and `screens/army.rs` grew four buttons of our own to stand in for
it — AUTO-EQUIP, UNEQUIP ALL, RAISE and CANCEL — every one of them now deleted and every one
of them with a real home.

**Three smaller corrections came with it, and the first is the shell table's own.**

* The armoury's `L2.eng` group is **69**, not 16. Group 16 is the twelve mercenary
  nationalities and the painter never touches it. The row also called `arm_grid.pl8` a *"buy
  grid"*; **nothing on either armoury screen is bought.** Weapons are made in a county and
  paid for in iron and wood, and the armoury is where men pick them up. The four functions
  `docs/hypotheses.json` had named `Armoury_Buy*` are `Levy_EquipOne`, `Levy_UnequipOne`,
  `Levy_UnequipAll` and `Levy_EquipAll`.
* **`tools/oracle/widgets.js` had the plus and the minus the wrong way round**, and the
  database inherited it. Its conventions note said *"68/66 minus and plus"*; the only other
  table in the binary that uses the pair is the diplomacy gift row (`0x004DD9D0`), whose
  frame-68 record carries hotspot id 1 and whose handler `FUN_00436372` adds ten crowns for
  id 1. **Frame 68 is the plus.** The tool is corrected as well as the database, because the
  tool is what would have said it again — the same shape as C3's warning about a hypothesis
  generator, one layer down.
* **The slider does not re-seed the basket.** `screens/army.rs` said `Levy_SliderClick` called
  `Levy_SetPercent` and then `FUN_004AA90A`, and that *"re-seeding the basket is what makes a
  slider move throw away the equipment"*. The tail of that function is two statements and
  neither is that call. Equipment *is* thrown away, by the **door into the armoury**, which
  re-seeds on every entry — so the visible behaviour survived the correction and the sentence
  explaining it did not. A conclusion that survives a wrong reason is the most expensive kind
  to leave standing.

**`Levy_AutoEquip` at `0x004AAD5F` named nothing.** The address is inside `Battle_AutoResolve`
(`0x004AAD07`, 1,443 bytes), the symbol is in neither database, and the only place in the tree
that cited it was the AUTO-EQUIP button's doc comment. The *rule* is real and the AI runs it;
no button in the game does, which is why the button that cited it was ours.

**What the test discipline caught, and what it could not.** `docs/agents.md`'s rule — *a field
is only tested if something a test reads was written by something the game runs* — predicted
this exactly. Deleting the importer's `realm.weapons = r.weapons` broke **nothing** in the
workspace: every weapon assertion in the tree was downstream of a fixture the test had written
itself. `every_imported_realm_holds_the_stocks_the_file_holds` closes it and goes red on that
deletion, naming the England fixture's `{0, 0, 50, 50, 50, 0}`.

The save side was already covered, and *how* is worth recording. Breaking the encoder's
weapons write turns six tests red — and **not one of them is the lockstep digest**, because
`Canonical::hash_of` is the same encoder: both timelines lose the field identically and hash
the same. The check that works is the plain `assert_eq!(back, game)`, a derived comparison that
does not route through the encoder at all. *A digest cannot audit the encoder it is made of*,
and any future "is this field covered?" question has to be asked of a struct comparison.



**C67 — Two rules written down in two documents, and nothing joined them: an army ordered
onto its own castle stood on the tile for ever.**

`docs/armies.md` §9's target table has the rule — *your county → `Army_Garrison`, anybody
else's → `Army_BeginSiege`* — and §2.2's tile table, which is what somebody implementing
movement reads, describes plane-0 `0x80` as *"the move ends; `Unit_TrampleTile` charges 7,
conditionally"* and does not mention that the tile might be a castle. So
`movement::step` trampled it and stopped, `Army_Garrison` was implemented nowhere, and
`conquest::attack_county` answered a friendly county with `Refusal::AlreadyYours`.

**Nothing in the game could produce that order**, so nothing was wrong. A person has to click
the castle and the campaign UI has no such click yet; no AI raised an army at all. The moment
AI step 7's garrison pass landed it produced the order several times a turn, and on the England
fixture the result was one army per AI realm frozen one tile from its own castle for **forty
turns**, with the castles still empty. It cost about an hour to find and four lines to fix.

Two things worth carrying:

* **The two tile bits are not what their names say.** `flags::CASTLE` (`0x40`) is *the county
  town* — C25 said so from `L2.eng` and this is the second time it has bitten — and `0x80`
  with terrain `0x15…0x19` is the castle building. Walking onto the first takes a county;
  walking onto the second garrisons or besieges. `Step::reached_castle` was named for the
  first and there was no field for the second.
* **This is C59's shape exactly, one level up.** C59 was a *relation* stored from one end and
  read from the other with nothing joining them. This is a *rule* stated in one section and
  absent from the section somebody implementing it would read. Both were invisible behind a
  green suite for the same reason: no code path in the shipped engine reached them.

The generalisation, which is worth more than the fix: **a rule that only one caller can reach
is untested until that caller exists**, and the AI is the caller for a large fraction of this
engine's rules. Fourteen turn handlers were named and four were run; the ten that were not
were holding shut every rule only they call. `docs/plan.md` §2.4 argued that from the outside;
this is the same argument with a number on it.

**C68 — Four of the AI's inputs are written by a module that does not exist, and two of its
handlers can therefore never fire.**

Asked directly — *for every field these handlers read, what writes it in a real game?* — the
answer for `crates/l2-kingdom/src/ai_army/mod.rs` is that four fields have exactly one writer and
that writer is `l2_kingdom::diplomacy`, which is not a module. `crates/l2-kingdom/src/realm/mod.rs`
links to seven of its functions in doc comments and every link is dangling.

| field | its only writer | what is unreachable without it |
|---|---|---|
| `Realm::pairs[].standing` | `Diplo_Init`, `Diplo_Offend`, the seven reply handlers | **AI step 10 entirely** — the raid wants a rival below −10 |
| `Realm::war_target` | `Diplo_Offend` | the same, and step 9's halved population floor |
| `Realm::ally` | `Diplo_FormAlliance` | mission 6 *assist ally*, and `Diplo_ActionAllowed`'s grudge |
| `Realm::target_county` | `Diplo_PayForHelp` | step 9's ally-request branch |

So the raiding party — step 10, the whole of `FUN_004A0015` and mission 7 — is implemented,
dispatched, unit-tested and **can never fire in a played game**. That is C27 restated for the
AI's war, and it is written down here rather than left to be discovered because the suite is
green either way.

`crates/l2-game/tests/ai_war/main.rs` holds both halves as one test: nothing moves a standing off
zero in forty turns, *and* the raid goes out the moment something does. The first assertion is
designed to **go red when diplomacy lands**, which is the only way a gap like this announces
that it has closed.

**C69 — The options screen is four screens, the group switch spans two homes, and the
toggle list is generated from `docs/bugs.md` rather than kept beside it.**

The brief was *"build the options screen, and give it a group switch for the original's
bugs"*. Three things came out of it that the brief could not have known, and one of them
changed the design after it was half built.

**There is no options screen.** The Options drop-down (`L2.eng` group 2) opens **three**
separate modal panels, a fourth hangs off the Help menu, and two more entries open the shared
value spinner — six controls behind one menu with three `g_screenId` values between them:
`0x39` Advanced (`Screen_AdvancedOptions` `0x00414F68`, group 50), `0x42` Sounds
(`0x0041515C`, group 51), `0x43` Display (`0x004152EA`, group 52), `0x31` Help
(`0x004154EA`, group 45), and `0x21` for both speed spinners (`Screen_SliderBox`
`0x0040CD58`). All four panels were already rows of `screens/shells.rs`, and **each row's
`unfinished` string said exactly what was missing** — *"the four Yes/No values from group 18
at x = 0x140"*, *"the two values, and the F5 note that only shows in windowed mode"*. Those
four sentences are what `screens/options.rs` answers; the shells are gone. That is the second
time the shell table has paid for itself as a to-do list written by the binary rather than by
us (C22 was the first).

**Group 50 has four rows and this document said three.** `docs/bugs.md` §6.4 named
*"three behaviour switches"* — Advanced Farming, Foraging, Exploration — as *"group 50 indices
1 … 3"*. The group holds **five** strings and `g_advancedOptWidgets` (`0x004DDC10`) holds
**four** widget records; the fourth is *"Fight humans only?"*, and it changes a rule
(`FUN_004A6A30` auto-resolves a battle the local player is not in when the byte is 0). **[V]**
both ways — the string count out of `L2.eng`, the record count out of `.data`. B55a had been
discussing that same option's *save* behaviour two sections earlier without either half
noticing the other. Nothing turned on the number; it was simply wrong.

**Where a quirk lives, and the two homes.** The rule going in was *`Options`' `Quirks`, never
`Tables`*, and the reason is exact: `save::ruleset_fingerprint(tables)` is hashed into the
save **header** and `decode` refuses a mismatch, so a quirk on `Tables` invalidates every
existing save the day it is added — and frames a quirk as a *rule*, which it is not.
`Options` is in the save **body**, and the save body *is* the per-tick lockstep digest
(`save::checksum` is `Canonical::hash_of(kingdom)`), which is exactly where something that
changes what the simulation computes belongs.

Half way through, another agent argued that a *presentation* defect fails every part of that
argument — a text shadow cannot change a turn, and `netcode.md` D-12 forbids display state
reaching the simulation at all, so the hashed options are the **wrong** home rather than the
expensive one. That is right, it is now §6.3a, and the test is one line: *if flipping it can
change a number in a saved game it is behavioural; if it can only change which pixels are
painted from the same numbers it is presentation.*

So there are two homes at very different prices — a behavioural quirk costs a `save::VERSION`
bump, a handshake field and a replay stamp; a presentation quirk costs one `bool` — and **the
asymmetry is the hazard the split creates**. A rule variation filed on `Assets` because it is
cheaper there would be invisible until a multiplayer desync.
`crates/l2-testkit/tests/quirks_catalogue/main.rs` therefore asserts the home, both ways, and fails
outright on a quirk implemented in both. That assertion is worth more than any of the switches
it guards.

**A set bit means *fixed*, so faithful is zero.** `l2_net::Quirks` is a `u64` bitfield and the
sense is inverted deliberately. It looks backwards for about ten seconds and then pays twice:
the default is byte-stable, so adding a quirk next month changes no byte a faithful game
writes and costs no version bump; and an unknown bit read by an older build is 0, which is the
original's behaviour — the answer that cannot be wrong, because it is the answer the original
gives. `docs/bugs.md` §6.3 asked that the bump be paid once rather than once per bug; that is
how it is paid once.

**Faithful by default**, on §6.5's argument rather than on taste: the original is the oracle,
the bugs are load-bearing on a balance nobody has measured, and the default becomes the value
the whole corpus of saves and replays is recorded under.

**The part that will still be true in a month is the generated list.** A hand-kept list of
toggles beside a catalogue of ninety entries drifts within a week, and the drift is invisible
because the code compiles either way — this project has watched thirty-four documented figures
go stale at once, and watched a comment in `ai.rs` state an expired constraint and set the
AI's priority for weeks. So `quirks_catalogue.rs` reads `docs/bugs.md` §2 and both switch
lists **as text** — not by linking them, because code that merely compiles is not evidence
that two documents agree — and asserts five things: every catalogue entry has a disposition;
`Switchable(home)` means a switch in that home and no other; a `Quirk` variant that no
simulation file calls `reproduces(` on fails as **inert**; nothing on `Tables` names a quirk;
and the presentation table and its struct are the same list. It prints the corrected inventory
on failure, which is `census.rs`'s habit and the one worth copying. All five were ablated —
broken deliberately, confirmed red, restored.

**The count, honestly.** Of the **68** behavioural entries in §2 (one retracted), **14 are
switchable and wired**, all behavioural; **38 are unwired** — reproduced, switchable at a
reasonable price, nobody has done it, and the row says which file to open; **15 are
unswitchable**, each with a written reason. Three of those reasons are worth reading: the
pathfinder group (B5, B36, B37, B38) cannot be exposed per-entry because B5 makes one search's
result depend on which searches ran before it; B56, the silenced sync-digest block, is settled
by `CLAUDE.md` — reproducing a defect in the mechanism that *detects* divergence buys nothing
a player can see; and B21, B22, B23 and B55 are invisible, and belong in the model rather than
in a settings page.

**A correction found by testing rather than by reading.** B16 says *"a county that dies out
records a negative death count"*. On the season a county **loses its last person** the
arithmetic lands on exactly 0, so the recorded figure is 0 — wrong, but not negative. The
negative number appears on the **next** season, when the pass runs again over a county that is
already empty and drives it to −1. Established by walking population 0…400 × five health bands
× five happiness values × four seasons × four event modifiers: every negative case has
`population == 0` going in. Both faces are switched by the same flag and both are asserted, and
the survey is in the test rather than in a sentence here, because *"we could not make it go
negative"* and *"it cannot go negative"* are different claims — the first draft of that test
made the first claim, from a search too narrow, and was wrong. *(**Retracted in part by
C170.** The survey was exhaustive and its answer was true — of our
`update_one`, which compared the unscaled birth rate where `Population_UpdateAll` compares the
scaled one. With the original's comparison a county of one at no happiness records −2 on the
season it dies, so B16's own sentence was right. The test and the `Quirk` doc now assert that.)*

**One thing the architecture would not allow, and what it cost.** A screen is handed
`Ctx { game: &mut Game, assets: &Assets }`, and that asymmetry is load-bearing: it is what
makes `draw` unable to change anything. So the quirks page **cannot write `Assets`**, which is
where §6.3a puts the presentation half. The setting therefore lives on
`Game::presentation_quirks`, where the page can write it, and `main.rs` pushes it into
`Assets::quirks` before each frame — one authority, one projection, with a test asserting the
projection line exists so it cannot become a field the drawing code never sees. The
alternative is `Ctx { assets: &mut Assets }`, which is 97 construction sites and would let
`draw` mutate; it is not obviously wrong and it is not this branch's to take.

**And a third category, named because two of them were already being confused.** A *rule* is
what the game was started with and is in the digest; a *quirk* is one of the original's
defects, switched; a *preference* — sound, animations, scroll speed — is what **this machine**
is like and reaches neither the save nor the digest. `l2_game::game::Prefs` is that third
category, and a debug overlay toggle belongs there: not on `Options::quirks`, not on `Tables`,
because it is not a rule variation at all.

**C70 — The battlefield had no input at all, and enumerating it found a screen that cannot
be entered, a battle that starts paused, and five inventions of ours on the screen before it.**

C61 measured us at 80 of 185 input arms and put the battlefield at **0 of 49** — the single
largest hole, and the only screen group where a battle could run to a conclusion without the
player being able to do one thing about it. This is that group built, and the enumeration it
had to start from.

`docs/battle.md` §15 is the enumeration; `docs/arms.json` is its machine-readable form and
`crates/l2-game/tests/arms.rs` holds it to the code in both directions. Below is what
changed a document rather than a feature.

**Screen `0x28` cannot be entered.** The audit named four battlefield screens. There are
three. Every immediate write of `g_screenId` in the binary was enumerated — 212 `mov byte
ptr [0x004EAC50], imm8` sites, covering `0x00` … `0x45` — and `0x28` is absent while `0x29`,
`0x2A` and `0x2B` are present; no decompiled function assigns it, and the five indirect
writes can only restore a value the byte already held. It has a live `Screen_FrameInput` arm
and a live `Screen_Draw` arm, and neither can run (`docs/bugs.md` D37).

**That is the shape of evidence this project is supposed to produce and mostly does not.**
An exhaustive scan of a machine-checkable property, rather than a search that came back
empty. C58's *"three greps that find nothing become a claim"* is the failure mode; the
difference here is that the scan enumerates the whole class and *counts* it, so "not found"
and "not there" are the same statement.

**A battle starts paused, and the pause sound is dead.** `Battle_Start` writes
`DAT_0053F238 = 0xFFFFFFFF` before it raises the screen. Battle button 0 toggles that word
with a bitwise NOT, so the very first thing a player does in every battle is press pause — to
unpause it. The same function then guards a sound on `if (DAT_0053F238 == 1)`, and a word
that only ever holds `0` or `-1` is never 1 (`docs/bugs.md` D38). We had no pause at all;
our battles ran the instant they were raised.

**`H` and `V` settle a field two documents called untraced.** `docs/battle.md` §1 listed unit
`+0x09` as "unnamed and untraced". `FUN_0043C77A` writes it, from a value only a keypress
can supply, and `Formation_ComputeRect` reads it in one line: `if (field_0x9 == 1)
g_formationCols = 2`. So the two keys are **line and column**, and the byte has exactly one
writer and one reader. That is what an unknown field looks like when it is approached from
the input side rather than from the struct.

**`BattleUnit_Order`'s fifth argument is not `fromPlayer`.** `docs/symbols.json` named it
that. Its only writer is `Battle_UpdateHover`, which sets it when the hovered cell's surface
byte is 15 and clears it otherwise, and all twenty-five AI call sites pass a literal 0. Its
effect is that a missile unit of side 0 ordered onto such a cell stops short. Renamed;
*why* surface 15 is **not established** and is recorded as open rather than narrated.

**Selection is simulation state, and this is not a modelling preference.** `FUN_00478987`
walks the selection and, when it is not exactly one whole unit, **allocates a new unit and
moves the picked figures into it**. A box drawn round half a unit *splits* that unit in the
original, which changes what every later order applies to and what the AI's own sweeps see.
So `Figure::selected` is in `l2-sim` and belongs in the lockstep digest, and the whole
select-and-order path is below the screen rather than in it.

**Five arms of ours, on the screen before the battlefield, and this is the part worth
carrying.** C61 found three inventions by enumeration and had no way to count them. Screen
`0x12`'s arm in `Screen_FrameInput` is:

```c
else if (g_screenId == '\x12') {
    if (DAT_00553fc8 != 0)        { Battle_Decline(); … }   /* the sync latch  */
    if (FUN_004bbea7() != 0)      { Battle_Decline(); … }   /* an answer timer */
}
```

and `FUN_004BBEA7` opens `if (g_multiplayer == 0) return 0;`. **In a single-player game the
arm does nothing at all.** The only two exits are the two widgets of `DAT_004DDBB0`, whose
count `Battle_ChooseSettlement` writes as 2 when the local player owns the choice and 0
otherwise — so a bystander's prompt has no widgets and no exit but the multiplayer timeout.
The table holds exactly two records; `g_sliderWidgets` begins 48 bytes on, which is what
rules out a third widget hiding behind the count.

Ours had **right-click to Decline, Escape to Decline, Enter to take the field, and
answer-on-any-click for a bystander**, plus **Escape and Enter on `0x13`**. All are gone and
all are in `docs/arms.json` as `invention` with `removed: true`, which is the first time this
project can *count* the direction C61 could only name. And `0x13` really does have the
right-button exit that `0x12` does not — two neighbouring screens differing on it is exactly
what made the invention look reasonable.

**The prompt waits for ever in single player and that has been left alone.** It is what
`docs/symbols.json` records of `Battle_Decline`; a hang that is the original's is content,
and the instinct to "fix" it while removing the right-click is the same instinct that put the
right-click there.

**The check, because a stated rule on this project does not hold.** `docs/arms.json`'s
`reproduced` records and the `// arm: 0x…` markers in the Rust are compared for **set
equality in both directions**, and the two differences are reported separately because they
mean different things: a record with no marker is a claim nobody kept, and a marker with no
record is an arm nobody wrote down — which is the exact failure C61 measured. Both directions
were ablated. It is a test rather than a convention for the reason C61 gives about its own
numbering protocol: the protocol was written after four collisions and did not prevent the
fifth.

**One fixture bug caught by ablation, and it is the fifth of its kind.** The first version of
`the_right_button_on_the_battlefield_clears_the_selection` boxed the opening viewport, which
`Battle_Start` puts at cell (0x20, 0x21) — nowhere near either army's deployment marker. It
selected nobody, then asserted that nothing was selected. Deleting the deselect arm left it
green. `docs/agents.md`'s rule caught it only because the ablation was actually run:
**a check that passes is not a check that would have caught the bug**, and the assertion that
fixed it is one line saying the fixture is non-empty.

**What is deliberately not built.** The menu bar's three titles during a battle — the same
arm is missing on the campaign map, and whether `Menu_SaveGame` works mid-battle is an open
question rather than a feature. The four debug keys, three of which are gated on a flag no
shipped game sets. And `0x28`, which cannot run.

**One number in the audit was reproduced exactly and it is the one that matters.** C61
records *"Battle: 6 of 6"* right-button arms missing. There are exactly six, and the
enumeration here reaches the same six by a different route. The totals differ — 38 against 49
— and that is a counting rule rather than a disagreement about the code; `docs/battle.md`
§15.11 states the rule and says where the difference most likely is. Two enumerations agreeing
on a sub-count they were not aligned on is worth more than either total.

**C71 — "Nobody dies" was three-quarters false, and the quarter that was true was
a rule with no writer.**

The brief this began from read: *"Retreat and autocalc discard the battle. Both confirms reach
`FUN_0043BE65` = `Battle_AutoResolve` + return; neither calls `Battle_WriteBackCasualties`.
**Every casualty so far is unkilled**"* — and concluded that the campaign–battle seam is
one-directional and *"every fought war on this project is meaningless, including the
forty-turn AI war test."*

**The premise is right about the binary and wrong about what follows from it**, and one probe
measures it:

* `Battle_WriteBackCasualties` (`0x0047F474`) has **five call sites**. `FUN_0043BE65` is not
  one of them, exactly as reported — but `Battle_CheckOutcome`'s post-banner arm and
  `FUN_004782C5` are, and those are how a battle **fought to its end** returns. That path was
  already implemented (`engagement::conclude_fight` → `write_back`) and is asserted by three
  tests; ablating the write-back turns all three red, which is the check that says so.
* An **AI-versus-AI battle never enters the simulation at all.** `Battle_ChooseSettlement`
  returns 0 when neither owner is human, and the autocalc's whole purpose is to write the
  survivors into the campaign records. So the forty-turn AI war was never affected: it fights
  **five battles and kills 1,951 men** over forty turns of the England fixture, and did
  before this branch as well as after it. Every row of both worlds is byte-identical before
  and after — which is the honest answer to *"what does the map look like with casualties
  applied"*, and it is *nothing changed, because nothing there was broken.*
* Only the **early exit** discards, and there it is the original's own behaviour — with an
  asymmetry nobody had noticed: `FUN_0043BDCD`'s multiplayer arm calls
  `Battle_WriteBackCasualties` first and its single-player arm does not. `docs/bugs.md`
  B76.

**What was genuinely missing is one function and one clause, and they were missing
together.**

`g_battleWithdrawal` has exactly one writer in the binary — `UnitOrder_SiegeAttKnight`
(`0x0048D9CE`), three statements at the top of the think:
`if (g_aiMenTotal <= g_aiMenKnight && g_siegeBreachScore == 0) { withdraw }`. **That clause
was absent from `l2-sim`'s handler.** With it absent, `End::Withdrawal` could not arise in a
played game, so:

* `Battle_ReturnToCampaign`'s withdrawal branch was unreachable, and
* **`Army_WithdrawCasualties` (`0x004AD8CC`) — which was in no document and no symbol file —
  could not be noticed as missing.** It halves every troop line, wipes any line under eleven,
  spares the mercenary band, and clears the path and the move state; and it runs **above** the
  whole loser branch, so `menTotal < 50` reads the *halved* total. `crates/l2-kingdom` tested
  the threshold against the unhalved one, so an 80-man army survived at 80 where the original
  halves it to 40 and destroys it. The shipped `Readme.txt` says it in English — *"any army
  that would have less than 50 men **after** retreating is eliminated instead"* — and this
  project had quoted that sentence twice while implementing the other order.
* The absence also produced a **stall**: with the clause removed, the fought siege that now
  ends in a withdrawal at a couple of hundred ticks instead runs to `MAX_TICKS` and returns
  `Resolution::Stalled { ticks: 12000 }` — an all-knight besieger with no way in and, until
  now, no way out.

**The shape of it is C27 again and worth naming.** Three artefacts said the rule existed —
`symbols.json`'s comment on `g_battleWithdrawal`, C31 and C38, and
`l2_kingdom::victory::recount_strength`'s own doc comment listing *"the two arms of the
post-battle resolution"* among its four callers — and in a played game **not one of them
could fire**, because the single thing upstream that raises the flag had never been written.
A rule documented, tested and unreachable looks exactly like a rule that works.
`Realm_RecountStrength` is called from `turn::record` now, and the withdrawal clause and
`withdraw_casualties` are ablation-checked in both directions.

**Two things about how this was reported, added when the entry was merged.**

The brief that started it said *"every casualty so far is unkilled"*, which is a claim about
the seam. What was true was *"the solo retreat arm discards casualties"*, which is a claim
about one branch. **A true statement about one branch, promoted to a statement about the**
**subsystem** — the fourth right-output/wrong-meaning instance of the week and the first that
travelled in prose between people rather than in a tool's output, where none of the checks in
`docs/agents.md` can reach it. The defence is cheap: **name the branch**, because a scope in
the sentence cannot be widened by accident.

And the ablation that settles it needs `--no-fail-fast`. Run plainly, `cargo test --workspace`
stops after the first failing crate and reports **one** red test where there are three — so an
ablation read without it understates its own result, which is a poor way to learn how much a
line is worth.

**C72 — The engine names its own functions in `status.txt`, and it graded five of
our guesses.**

`L2.eng` is the project's strongest naming lever and it has a hard limit: it only reaches code
that draws text. The engine layer — DirectDraw, the window, the transport, the video player —
draws no strings and has been the darkest part of the binary for that reason.

It has an equivalent, and `docs/symbols.md` had already pointed at it without anyone working
it through: `Lords2.exe` writes `status.txt` beside itself. The writer is **`Log_Write`
(`0x004AFAB9`)**, **85 functions call it with a literal message address**, and the messages
are the game describing what that function is doing. `OK :DD Set resolution.`
`ERR:DP open session - user cancel` `ERR:BATTLE Data load, couldn't find `.

**Eight of those messages contain the routine's own name**, in the C convention
`ERR:<function> bad data`:

| address | the game's word | what it is |
|---|---|---|
| `0x004071A0` | `top_it` | the tall-sprite overhang blitter |
| `0x0040946D` | `gen_frame` | `Sprite_GenFrame` |
| `0x004097C5` | `gen_blank` | `Sprite_GenBlank` |
| `0x0040A127` | `gen_sprite` | `Sprite_GenSprite` |
| `0x0040A3D0` | `write_c_sprite` | the clipped twin of `Pl8_DrawFrame` |
| `0x0040A682` | `w_gen_sprite` | |
| `0x0040A80E` | `w_gen_h_sprite` | |
| `0x0040A9B0` | `w_gen_f_sprite` | |

**And five more grade names we had already committed to.** `mos_frame`, `mos_blank`,
`mos_24blank`, `write_sprite` and `place_sprite` are `Ui_DrawBoxBorder`,
`Ui_DrawBoxInterior`, `Ui_DrawTileStrip`, `Pl8_DrawFrame` and `Pl8_DrawFrameHere`. Five
independent chances for a guessed name to be wrong; **none was**. That is the first time
anything on this project has been able to mark our own naming rather than merely be
consistent with it, and it is worth more than the eight new names.

Two cautions, because this lever has the shape the project keeps getting caught by.

* **The number argument is passed plus one.** `Log_Write(message, extra, n)` prints `n - 1`,
  and every call site writes `value + 1` so that `0` can mean *no number*. A reader taking the
  immediate at face value is off by one at 85 sites.
* **A message says what the caller was doing, not what the function is.** `Screen_DrawConquest`
  and six other art loaders share `"ERR:Data load, couldn't find  "` verbatim. The lever gives
  a *subject*, exactly as `anchor.js` does with `L2.eng` groups, and the role still needs its
  own check.

`tools/oracle/logstrings.js` is the lever as a tool — `--unnamed`, `--grep`, `--fn`/`--arg` for
any other function that takes a literal string address. It reads the PE section table out of the
exe rather than hardcoding it, and takes `--decomp`/`$LORDS2_DECOMP` because the corpus is
gitignored and every agent now works in a worktree that therefore has none — `anchor.js` and
`xref.js` assume `__dirname/decomp` and are unusable from a worktree for that reason.

**C73 — `g_netCmdWriters` is 100 entries, not 112, and the check that said 112
passed for an accidental reason.**

`g_netCmdWriters` (`0x004D57F0`) carried a confident comment: *"void(\*)(void)[112] … every one
of the 112 entries is a real function start in the decompiled corpus — a mechanical check that
could have failed"*. The check ran, it passed, and it was worthless.

`Net_ApplyPacket` (`0x0043EAC1`) — the receive half of `Net_SendCommand`, unnamed until now —
dispatches through a **second** table at `0x004D5980`. `0x004D5980 − 0x004D57F0` is exactly
400 bytes, so the writer table is **100** entries and the twelve that were counted past its end
are the first twelve *handlers*. They are real function starts, so the check saw what it was
looking for.

Three further constraints, and they all agree on 100:

* the handler table's own hundredth slot is `0x004D5B10`, which is `g_syncBlocks`;
* `g_netCmdLength` (`0x004D5B90`) is `0xFF` from index 98 onward, and the valid opcodes are
  `0x01`…`0x61`;
* every entry of both tables in `0x00441050`…`0x00446D4E` is inside the network-command block.

This is `docs/agents.md`'s *"a check that passes for an accidental reason is
indistinguishable from one that passes for the right reason"*, and it is the cleanest instance
on file: **the accident was that the array being over-read was followed by another array of the
same element type.** The general defence is the one that caught it — a bound stated by
something other than the thing being bounded. Here it was a neighbouring symbol's address.

`g_netCmdHandlers` is now in `symbols.json` and both counts are corrected.

**C74 — Nobody could type anything, and the reason the arms audit missed it is
that the keyboard is not on the screens at all.**

A player wrote one line: *"I can't type my name in the start menu?"* The answer was that
**this workspace had no keyboard text entry of any kind.** `Key::Backspace` was manufactured
by `main.rs` and read by one hand-rolled `String` on the save screen; `Key::Char` reached
hotkeys and nothing else. Every field the original lets a person type into was absent, and
nobody had counted them.

**The game has seven text fields.** That number is the deliverable, and it is exhaustive
rather than a survey, because there is a single flag that decides whether any keystroke lands:
`g_editActive` (`0x005AEB78`). `Screen_HandleInput` **clears it at the top of every frame** and
exactly **seven** of its arms set it again. Enumerate the writers of that one byte and you have
enumerated typing:

| # | screen | field | limits | destination |
|---:|---|---|---|---|
| 1 | `0x1F` page 4 | **the lord's name** | 16 chars, 192 px, kind 0 | `g_options` + 0, 31 bytes |
| 2 | `0x35` / `0x36` | the saved game's file name | 8 chars, 160 px, **kind 1** | `DAT_004EA130`, 64 |
| 3 | `0x1F` page 3 | the front end's load box, same field | 8, 160, kind 1 | `DAT_004EA130`, 64 |
| 4 | `0x1A` kinds 1–4 | **the letter you write to a lord** | 200 chars, *no* pixel limit | `g_diploLetterDraft + (kind−1)·200`, 199 |
| 5 | `0x1F` page 8 | the multiplayer game's name | 64, 192, kind 0, then lower-cased | `DAT_00553E80`, 64 |
| 6 | `0x1F` page 11 | the same on the skirmish page | as above | `DAT_00553E80`, 64 |
| 7 | *any* | **the multiplayer chat line** | 64 chars, 470 px, kind 0 | `DAT_00553E80`, 64 |

A **second enumeration from a different direction agrees**, which is the only reason to
believe the first. `Edit_Commit` (`0x0040210C`) is the *other* end — where the buffer is copied
out to wherever the field actually belongs — and it has **exactly seven call sites, which are
the same seven places**, each two lines below its own `g_editActive = 1`. Four distinct
destination buffers between them, because three of the seven share `DAT_00553E80`. Two of the
seven are built now (1 and 2); three of the remaining five are multiplayer, one is
diplomacy's, and one is a front-end screen still in the shell table.

**This paragraph said something weaker and wrong until it was re-read at the moment of
writing**, which is the practice `docs/agents.md` argues for and this is a small vindication of
it. The draft cited `Edit_Begin` (`0x00402009`) instead: *"23 call sites naming six distinct
destination buffers."* Both halves are wrong. `Edit_Begin`'s first argument is the **seed** —
the text a field opens *with* — not the destination, and its 23 sites name **fourteen** seeds,
most of which are string literals in `.rdata` rather than fields. Counting seeds would have
over-counted the fields and called it corroboration. The true second enumeration is the commit
side, and it is *stronger* than the claim it replaced: not "every one of them is one of the
seven" but **seven and seven, paired**.

**Why the arms audit found none of them, which is the part worth carrying.** C61 enumerated
`Screen_FrameInput` screen by screen and reported 80 of 185 arms — *and it counted mouse arms*,
because that is what `Screen_FrameInput` holds. **The keyboard is dispatched from the window
procedure** (`0x004B29BE`), which is not a screen ladder and was not in the audit's scope.
`WM_CHAR` (`0x102`) is one statement — `Edit_TypeChar(ch)` — with **no test of `g_screenId`
whatever, and the seven editing keys are equally ungated `WM_KEYDOWN` cases.** An audit that
reads per-screen ladders is structurally blind to input that is not per-screen, and this was a
whole class of it: *seven fields and eight keys, none of which any screen mentions.*

That generalises past this feature. **When an enumeration reports a percentage, ask what the
denominator's shape excludes**, not only whether it counted its own members correctly. C61's
denominator was "arms of `Screen_FrameInput`", which is a *place*, and every input that lives
somewhere else scored zero without ever appearing as a miss.

**What was found by reading the editor that would not have been guessed.** Sixteen functions
between `0x00401984` and `0x0040210C` are the whole of it, over one 2,000-byte buffer:

* **Overwrite is the default.** `g_editInsert` is BSS, zero is the overwrite branch, and
  `Edit_Begin` does not reset it — so typing `Ed` over the seeded `Player1` gives `Edayer1`.
  `docs/bugs.md` B79. Reproduced.
* **The character set is seven byte ranges and everything else is dropped in silence** —
  including the apostrophe, so `O'Neill` becomes `ONeill`. Kind 1 additionally refuses `,` `.`
  `?` `!` and lower-cases `A`–`Z`, which is a DOS 8.3 name.
* **The caret is the whole affordance.** There is no focus ring and no second plate frame; a
  field with no caret is indistinguishable from a label, which is exactly what ours were. It
  blinks eight ticks in seventeen and has two shapes, the opposite way round to the usual
  convention: underline for overwrite, I-beam for insert.
* **`VK_RETURN` is the save box's confirm button** (`Edit_Confirm`, `0x00401C5B`, sets the same
  latch the tick widget does). Ours had that as an unattributed convenience; it turns out to be
  an arm — the one guess in this area that was right.
* **`VK_END` cancels a confirmed save**, because it also calls `Chat_Close`, which clears that
  latch. `docs/bugs.md` B80.
* **The front end has no keyboard at all.** Not one of `Screen_HandleInput`'s thirteen
  `g_setupPage` arms tests a key, and the window procedure has no `0x1F` case. Our seven
  keyboard arms there are inventions; they are **kept** — a menu nobody can drive from the
  keyboard is worse, not more faithful — and recorded as `invention` with `removed: false`,
  which is the first use of that combination the schema was written for. *(The navigation arms were removed 2026-12-05, #96: nobody had decided to keep them, and Escape now quits as the original's does.)*

The inventory is `docs/arms.json`, groups `text` and `front-end-keys`, 29 new records; the
engine is `crates/l2-game/src/text/mod.rs`.

**C75 — The field-coverage check matched prose, so the better a field was
documented the less it checked.**

`crates/l2-testkit/tests/encoding/main.rs` is the guard against `docs/decisions.md` C30's family —
*a field the encoder never writes*. Adding `Game::player_names` and then **deleting the loop
that encodes it** left the check **green**. The comment above the deleted loop still said the
words `player_names`, and `mentions()` matches text.

This is `docs/agents.md`'s *"a check that passes for an accidental reason"* with an
uncomfortable twist: the accident was **good documentation**. A field with a bare
`out.raw(...)` was genuinely checked; a field with a paragraph above it explaining what it is
was not. The better this project writes, the less that check was worth — which is exactly
backwards, and no amount of re-reading the check's assertions would have shown it. Only the
ablation did.

Two more holes fell out of the same half-hour, and both are the same shape — *a thing the
scanner cannot see is a thing it silently makes no claim about*:

* **`Game` was outside the check entirely.** It is the type at the top of every saved file, and
  the scanner keys on `impl Encode for T`; `l2_game::save` uses free functions
  (`encode`/`encode_prefix`), so `Game` had never been checked at all. It is named explicitly
  now in `FREE_FUNCTION_CODECS`, which **asserts that its heads still resolve** — a check that
  silently stops checking is worse than no check. Bringing it in required six deliberate
  `not-encoded:` markers, which is six decisions that were previously implicit.
* **`pub(crate)` fields were skipped.** The scanner stripped `pub ` only, so `pub(crate) turn:`
  produced a "name" with a parenthesis in it and was dropped by the identifier guard. One field
  invisible for as long as nobody looked.

**The rule this argues for**, and it is cheap: **a source-scanning check must strip what it is
not reading.** Comments are not code. And when such a check is extended to a new type, run the
ablation *for that type* — the general "does the check work" was answered years of tests ago
and says nothing about whether it works here.

**C76 — the county sidebar, the menu bar, and three arms that were wrong rather than missing**

The input audit put the campaign-side chrome — the right column, the menu bar, the four
county panels and screens `0x04` … `0x13` — at **64 of 114** arms. This is the pass on it,
and the shape of what was found is the finding rather than the count.

**A one-line "not reproduced" in a table hid twenty-one arms.**
`crates/l2-game/src/screens/map/mod.rs`'s header carried three rows reading *"**not
reproduced:** the menu bar's three titles — `Menu_OpenDropdown`"*, *"…right release clears
the minimap mode"* and *"…the sidebar's job rows"*. The first of those three lines is
**sixteen menu items over three drop-downs plus four dispatch arms**, because
`g_menuBarItems` (`0x004DC428`) is three 16-byte records pointing at three item tables and
screen `0x32` has an arm of its own. A row of a table is a unit of *writing*, not a unit of
*work*, and nothing in the project could see the difference until `docs/arms.json` counted
one record per arm.

**Three arms were WRONG rather than absent, and that is the number nobody had.**

1. **A right click while carrying peasants left the village.** `0x06`'s arm is
   `g_screenId = 0x02; g_villageDragCluster = 0;` — *put them back and stay*. Ours popped
   the screen from every phase, so a player who changed his mind lost the village with the
   selection. It looked right because leaving on a right click is exactly what the *idle*
   village does.
2. **The farm/industry slider's up zone started one pixel late**, `x > 594` against the
   original's `x >= 594`, so one column of the track did the wrong thing; and it had **no
   ownership gate at all**, where `Labour_SplitSliderDrag`'s second line is
   `if (county.owner == g_localPlayer)`. Ours moved another lord's peasants.
3. **A left click anywhere closed a shell.** All twenty-six close tests in
   `Screen_FrameInput` are `Ui_OkButtonClicked`'s 24 × 24 corner box; there is no screen in
   the game where clicking the middle of a panel dismisses it. Screen `0x04` — the
   information panel a right click on the map opens — could not be *read*, because the
   click that opened it was followed by the click that closed it.

**And one control of ours was painted on top of one of the game's.** The county panels drew
a BACK TO MAP button at (478, 460), 162 × 20, and hit-tested it first. That rectangle is
`g_sidebarButtons` record 5 to the pixel — **End Turn**. It is the same defect a player
reported a fortnight ago about the five sidebar icons, made again, in the same column, by a
different screen. Removed.

**The county panels swallowed the whole right-hand column**, which is the largest single
gap. `Screen_FrameInput`'s arms for `0x14`, `0x15`, `0x16` and `0x19` open with the *same
six guards* the village's arm opens with, every one of them hit-testing `x >= 0x1DE`, and
every one of them **ahead of the panel's own two ways out**. The village had them
(`Transition::Pass`, C59) and the panels did not, so with a panel open the minimap, the five
sidebar buttons, the split slider, the produce rows and End Turn were all dead. One shared
predicate now answers for both.

**`Transition::Reveal`, and the arm that needed it.** `Screen_FrameInput` has an *epilogue*
that runs after every per-screen arm on every screen id but `0x12`:
`if ((leftPressed || rightPressed) && FUN_004323FE()) { if (g_screenId == 0x0F)
Sound_StopOneShot(); if (g_battlePhase == 0) g_screenId = 0; }`. So **the minimap is not the
campaign map's control, it is the game's**: a press on the raster from any management screen
re-centres the map and drops the whole surface. Our stack had no way to say *"I acted and
everything above me closes"* — `Push`, `Pop` and `Replace` all move the acting screen — so
that is a fifth transition, and it is `g_screenId = 0` with a stack underneath rather than a
convenience. `Minimap_Click` refusing screens `0x05` and `0x06` outright is its own guard and
is why a peasant drag cannot be lost to a stray click.

**Two visual defects fell out of making the column live.** Opening a county panel repainted
the seven `Misc_cty` column plates over the map's, which **blanked the minimap** — harmless
while the column was dead, a control you can click and cannot see now that it is not. And
the menu bar's three titles start at x = 10, where our TURN and COUNTIES lines were: two
lines of ours were sitting on the way into every menu in the game, invisible with the real
fonts loaded because `Ui_DrawMenuTitles` measures the captions and ours were drawn first.
Both are the same mistake as the BACK TO MAP button and all three were found by making the
original's control work, not by looking at the screen.

**Where the denominator is wrong, and it is not wrong in our favour.** C61 counted *"the
arms of `Screen_FrameInput`"*, which is a **place**. Every input the game dispatches from
somewhere else scored zero without ever appearing as a miss. Three such places are now known
and each was found by somebody looking outside the dispatcher: the **window procedure**,
where the whole keyboard lives ungated by `g_screenId`; **`Screen_HandleInput`**, whose
`0x0F` arm holds six hotspots that appear only when the job is the blacksmith and are *the
only control on any job popup* (`0x004BA9C8/blacksmith-weapon-choice`); and
**`Screen_DrawWidgets`**, the draw pass, where hover lives — and where
`Ui_DrawMenuTitles` writes the menu bar's own hit boxes back into its table, so the bar
cannot be hit-tested until it has been painted. `docs/arms.json`'s `_note` now says this
where the number is taken.

**A stray NUL byte in `crates/l2-game/src/screens/map/mod.rs`** — a `'\0'` pasted verbatim out
of the decompiler into a doc comment — made `grep` treat the file as binary and hide every
`// arm:` marker in it from a plain search. `rustc` accepted it and so did the arms test,
which reads the file with `read_to_string`; only the human-facing tool lied. Replaced with
the two characters it was meant to be.

**And the keyed merge driver guards the array and not the scalars beside it.** Rebasing this
work onto `main` merged `docs/arms.json`'s `arms` array by `id` exactly as intended — *"114
arms, no entry changed on both sides"*, and it was right — and then took the other side's
`groups` object and `_note` wholesale, **discarding five group declarations and twenty-one
lines of prose that existed on only one side**. Every test in `crates/l2-game/tests/arms.rs`
stayed green, because every one of them reads the `arms` array and nothing else. That is the
same shape as the `addr`-versus-`id` key defect the driver was hardened against an hour
earlier, one level up: the *entries* are keyed and the *object they sit in* is not. It was
caught only because the group count was read by hand afterwards.

**What `xref.js` settles, now that it runs from a worktree.** Two exhaustiveness questions
that an enumeration of one dispatcher cannot answer:

* **`g_mouseRightReleased` has exactly eight readers in the corpus**, and on the campaign-side
  chrome only three of them matter: `Screen_FrameInput`, `FUN_0047685D` (the message scroll)
  and `FUN_00439079` (the minimap overlay). `Battle_UnitPanelClicked` is the battlefield's;
  `FUN_004B191E` is the frame poll that *computes* the flag; and `FUN_0040E680`,
  `FUN_004B1F4A` and `FUN_004B1FEC` are all the same thing — **modal spin loops** that wait
  for any button to come up, used for splash pauses. So *"the right button lives in
  `Screen_FrameInput`"* is now checked rather than assumed for this group, which is the one
  claim the audit's second pattern rests on.
* **`Hotspot_Test` has nine callers and `Widget_Test` four.** Every one is accounted for
  except `FUN_00437107` (`0x00437107`, 199 bytes), which tests a two-record table at
  `0x004DC5F0` plus a rect at (16, 400, 240, 64) for the selected army — **and has no caller
  at all in the corpus.** It is not filed in `docs/arms.json`, because "xref found no caller"
  is a failure to find and not the exhaustive check `dead` requires; it is written down here
  as a lead, and it is the shape of a second unit panel.

None of the twenty-one `FUN_` addresses this pass rests on is named in `docs/symbols.json`
even after the 211-name refresh, so every one of them was read as a body rather than trusted
as a name. They are the obvious next batch for the naming campaign: `FUN_0040DD92`,
`FUN_0040DF62`, `FUN_0040E099`, `FUN_0040FEC1`, `FUN_00437002`, `FUN_00438990`,
`FUN_00438A91`, `FUN_00438B02`, `FUN_00439079`, `FUN_0043A950`, `FUN_0043A997`,
`FUN_0043B412`, `FUN_0043B4CB`, `FUN_004323FE`, `FUN_0043CAF4` and `FUN_0047685D`.

`every_group_an_arm_names_is_declared` closes the specific hole in both directions — an arm
filed under a group nobody declared, and a group nobody files under — and it was ablated by
deleting one declaration. The general hole is the driver's and is left for whoever owns it;
the file's own `_note` now tells the next person to check `groups` and `_note` by hand after
any merge. A `group` carries the owner and the `complete` flag, so an arm whose group has
quietly vanished is precisely the arm that stops being counted, in the file whose entire
purpose is counting.

**C77 — The picture on a pasture is the herd count, and we had reproduced the meter
and not the picture.**

A player with the build in front of him: *"why do the pastures not have cows in them?"*

Because `FUN_004071A0` — the overlay pass `Map_DrawFrame` runs between the terrain and the
army sprites, on runtime bank bit `0x80` — has four arms and we had built three. The town's
flag, the castle's garrison banner and the mercenary marker were drawn. The fourth is
farmland, and it is the animals.

The chain is short and every link of it was already in this repository, unjoined:

* `Terrain_Set` sets bank bit `0x80` when `0x0E < terrain < 0x17`. That range is *exactly*
  the pasture range, so **a pasture is the only field state that gets a second blit at all**
  — and `l2_view::campaign::field_graphic` already carried the bit, with a comment guessing
  *"on a pasture, presumably the animals"*. It is.
* The arm picks `Flags1a.pl8` frame `0x55 + (terrain − 0x14) * 6 + phase` for a stocked
  pasture, at tile origin `(+4, −4)`, and returns without drawing for `0x13`.
* `Herd_UpdateCrowding` (`0x0044D913`) is what writes that terrain, onto **every** pasture
  tile of the county, from `herd / fieldsCattle` banded at 11 and 21.

So it is a **rule wearing a graphic's clothes**, and the shape of the miss is the one C61
named: we had `land::herd_crowding`, the *meter*, reproduced and tested; we did not have
`Herd_UpdateCrowding`'s other half, which is the same function.

**The bands are not the same bands, and that is the trap.** The meter has four —
`< 11 → 10`, `< 21 → 20`, `< 31 → 30`, else 40 — and the picture has three, merging 30 and
40. A renderer that indexed three pictures by `herd_crowding / 10` would run off the end of
its table **on county 1 of the shipped England position**, which grazes 74 head on one field.
`land::herd_graphic` is therefore its own function beside `land::herd_crowding` rather than
a lookup on it, and `the_map_merges_the_top_two_crowding_bands_and_the_meter_does_not` is
that difference asserted.

**The evidence is the original's own save, on fourteen counties, and it is the strongest
shape this project has.** The England turn-one fixture stores `county.herd`, it stores
`fields_cattle`'s twenty tiles, and it stores the terrain byte the original wrote on each —
so reproducing the third from the first two is a check nothing in this tree can make come out
right by agreeing with itself. 107 pasture tiles, three of the four states, every one exact.
That also means the fixture *already carried* the right pictures: the only thing missing was
the drawing, which is why nobody noticed the rule was missing either.

**Two things about the artwork that a canvas diff could not have told us.** Frames
`0x55 … 0x66` are eighteen frames of **58 × 30** — exactly the near-zoom diamond, so the
sprite is a full-meadow overlay — and their opaque pixel counts run 344 / 706 / 930 across
the three bands, which is *more animals on a more crowded meadow* stated as something the
file could have contradicted. The second block the ladder can reach, `0x67 … 0x78`, is
eighteen **2 × 2 stubs**: art that was reserved and never drawn.

**And that second block is not sheep.** The natural reading of a second three-group ladder is
a second species. The tile-info table at `0x004D2EC8` refutes it: content `0x0F … 0x12` gets
`L2.eng` group 30 descriptions 40 … 43 and mode 20, which are *the same four strings* as
`0x19 … 0x1C`, the live reclamation ladder. It is a vestigial earlier encoding of field
reclamation whose art moved with it. Nothing writes those four values onto a farm tile in the
shipped game — every `Terrain_Set` call site was enumerated — so the arm is dead, and it is
reproduced rather than dropped because the ladder is what the function does.

There are **no sheep anywhere**: a pasture is a *"dairy meadow"* and its mode line is
*"- Cattle."*; no sheet holds a sheep; no `farm_style` branch picks a species.

**The clock is not the village's.** The natural guess — and the one the brief made — is that
the animals take a pulse from `Tick_Pulses` (`0x004BBC80`), the 20 ms `timeGetTime` divider
chain the village animates off. They do not. The campaign map has its own clock,
`FUN_004CFB08`, a **16 ms `GetTickCount`** gate stepping two counters: `DAT_0057D378`,
wrapped at `0x80`, whose `>> 4` is the flag's eight wave phases, and `DAT_0057D388`, wrapped
at **`0x60`** — not a power of two — whose `>> 4` is the herd's six. A herd holds each frame
for 256 ms and the loop takes 1.54 seconds.

**C78 — Emptying the shell table found four wrong claims, and the table's shape is
why they survived.**

Seven rows were left. All seven are gone. Six graduated into modules; the seventh was never a
shell at all.

| row | the claim | what it was |
|---|---|---|
| `0x0F` *"The job popup"* | name, painter and group all **correct** | **a live duplicate of `screens/job.rs`**, which had claimed the same id and painter since it graduated. Two index entries for one screen. |
| `0x04` *"The map information panel"* | *"`FUN_0041B032` draws no `Ui_DrawBox`"* | **both** its halves open with one. Somebody read the dispatcher's own 79 bytes — which contain no drawing at all — and concluded the callees did not either. |
| `0x09` *"The court"* | four lines in the `lines` field, *"the body lines, in the 14-pixel font"* | the painter draws all four in the **22-pixel heading font**, and the fifth entry is a **button caption**, not a line. |
| `0x2E` *"the seven rating rows per player"* | seven rows | **seven columns by three rows**, twice. The columns are troop types and the rows are Before / Killed / Kills. |

`0x0F` is the instructive one. **Nothing could have caught it**, because the only check —
`every_shell_has_a_distinct_screen_id_and_a_painter` — dedupped *within* the table, and
`find` was only ever asked about ids the table already held. The check that would have caught
it is the opposite one: *a shell id must not be a screen id we build*. That is now
`shells.rs`'s `find_answers_for_every_id_that_ever_sat_here`, and it is C61's shape again —
a rule that reads as complete while naming no artefact the failure could live in.

**The general lesson, and it is why `shells.rs` survives as a record with an empty array: a
row of five fields cannot say what a painter does.** Every graduation found something the row
had no place to hold — that `0x0A` is where an army is *created* and not a shop, that
`0x18`'s widget table carries a complete **sheep row** the game never passes, that `0x25`'s
apologetic *"nothing — this is the whole screen"* was a **measurement** of a 171-byte
function. A module header can hold a painter as a literal listing; a table cannot, and four
weeks of wrong priorities came out of the difference.


**C79 — `FUN_00496B9F` is the garrison lowering its drawbridge, and
the hand-off called it siege-engine placement.**

The brief this work was done from described `FUN_00496B9F` as *"siege-engine placement, and
it is the thing to implement"*, from a correct reading of what the function *writes*: a 7 × 4
patch over the first `flags & 0x40` cell, surface 3, frames from `DAT_004D9E18`, four on both
siege scores, pathfinding rebuilt. Every one of those is true. The verb was wrong, and four
independent sources say so:

* the button that calls it, `FUN_0043BBE7`, has three refusals and the game wrote all three —
  `L2.eng` group 110 *"Sieges only!"*, group **111 *"No drawbridge!"*** and group **157
  *"Drawbridge is down."***;
* its guard is `g_castleLevel < 3`, and the shipped `Readme.txt` says *"only the Stone and
  Royal castles have drawbridges"* — the same two castles;
* the Readme also says *"within a siege, drawbridges can not be closed once they have been
  opened"*, which is `DAT_0052AF9C`, the one-shot latch the routine sets;
* the routine sets `_DAT_00569588` and adds 4 to both scores, which are **exactly** the three
  writes `BattleMan_StateRamGate` makes on the twenty-thousandth gate hit. The garrison
  opening its own gate is indistinguishable, to the besieger's AI, from the besieger breaking
  it — which is what makes the Readme's sentence a rule rather than an interface quirk.

`crates/l2-sim/src/siege/mod.rs` already read `0x40` as the drawbridge and cited the Readme for
it; the hand-off and the code disagreed and nothing compared them. The lesson is not that a
decompiler reading was wrong — it was right about every byte — but that **naming a verb from
what a function writes, without asking what the game calls it, is a different act from
reading it**, and `L2.eng` is the cheapest check there is. `docs/formats/eng.md` §5 is
indexed by group for exactly this, and the answer was two lines of it.

**C81 — the moat-fill state had no writer, because the flag was read off
the wrong cell.**

`State::FillingMoat` was in `l2-sim` from the start, `crate::ai`'s `Order_ToBreachOrStaging`
ordered units at the ditch, and **not one figure ever entered the state**, in any battle, by
any route. `Formation_SendFigure` tested `cell.surface == 2` on the **slot it was sending the
figure to** — which reads like the same thing as the original's `DAT_00553FE4` and is not. A
slot is chosen either by the formation rectangle or by `Formation_SlotIsUsable`, and *both of
them reject an impassable empty cell*, which every moat cell is. The water branch was
unreachable by construction.

The original caches the flag in `Formation_RectIsClear`, off the **unit's ordered
destination**, and then rejects the rectangle for the same reason — so a unit sent at the
ditch has *every* figure enter state 9 while walking to a **dry** slot beside it, and
`BattleMan_Step`'s state-9 arm latches whatever impassable cell stops it.

Two more halves were missing with it, and each alone was enough to keep the state inert:

* **the handler's tail.** `FUN_004926FB` retargets a figure that has finished a cell at the
  nearest water within nineteen, and only when there is none left does it drop to state 5.
  Without it a man stood on the cell he had just filled for the rest of the battle.
* **the reform gate.** `BattleUnit_Order` sets `g_battleUnits[unit].field_0x13 = 1` on every
  order, and `Formation_SendFigure` refuses to re-issue to a state-9 figure *unless* it is
  set. Nothing here set it, so a man ordered to fill a ditch could never be ordered to do
  anything else again.

This is C27's shape three times over in one feature, and the reason none of the three showed
up is the same: **nothing had ever fought a siege to its end.** The `l2-sim` tests ran 600
frames to enumerate handlers; the seam tests asserted that a result came back. The first test
that watched one for sixty thousand frames found all three in an afternoon, plus
`C82` below.

**C82 — the third way a siege can end could not be reached, and the
elevation was ours.**

`crates/l2-sim/src/siege/mod.rs`'s `our_castle` put the `FLAG_KEEP` cell at elevation 3 in a
bailey of elevation 1. `Formation_RectIsClear` rejects a rectangle whose slots are not *at*
the destination's elevation and `Formation_SlotIsUsable` rejects a slot more than one below
it, so an order onto that cell was an order no figure was ever given: the besiegers walked
into the bailey, found nowhere to stand and stopped. `Battle_CheckOutcome`'s third arm —
*"getting one man to the keep's door ends the siege"* — was documented, implemented, and
unreachable.

The elevation was invented here rather than read, so it is corrected here rather than
catalogued in `docs/bugs.md`. Two neighbouring numbers were the same kind of thing and both
are cited now: a breach is left at `BREACH_ELEVATION` = 0 because `Wall_Collapse`
(`0x0047DFE0`) writes `elevation = 0`, and the gate-breach arm had been leaving it at the
wall's own height — a hole in a two-high wall that a man on the ground cannot step through,
because `can_step_elevation` allows one.

**C80 — a player besieged by an AI could not end his turn.**

`turn::question_for` computed `g_battleChoiceOwner` as a paraphrase of
`Battle_ChooseSettlement` (`0x004A6A30`), and the paraphrase tested the **defender's**
`ownerIsHuman` where the original tests the **attacker's**. The original is two `if`s and the
second overrides the first:

```c
if (units[armyA].owner == localPlayer) choiceOwner = 1;
if (units[armyB].owner == localPlayer) choiceOwner = units[armyA].ownerIsHuman ? 2 : 1;
```

— *a human defender attacked by an AI holds the choice himself*, and only two humans put it
in the other man's hands. Ours handed that defender a **2**, which is the *"your opponent has
the choice"* notice, and `Battle_ChooseSettlement` writes `DAT_00554408 = 2` — the widget
count — only under 1. So the prompt came up with **no buttons**. In the original a
bystander's prompt waits for the multiplayer answer timeout; single player has no such
timeout, and ours has no timeout at all. The turn was suspended, two armies stood on one
tile, and there was no input that would move the game on.

It was unreachable until phase 2 could raise a siege prompt, which landed the same week — the
defect and its route arrived from different directions and neither agent could see the
other's half. It is also the gate on every garrison verb there is: the drawbridge button
lives on the battlefield, and until this was right no besieged human could reach the
battlefield.

**C84 — Building the missing writer closed C68's gap and then a *second* one
opened underneath it, and the test written to catch the first could not see the second.**

C68 named four fields with one writer each and no writer, and predicted that the day
`l2_kingdom::diplomacy` landed, `tests/ai_war.rs`'s first assertion would go red and say so.
It did, exactly as designed. **And the raid still could not fire**, because forty turns of
England then produced *no standing below −10 anywhere on the map* — every AI-to-AI pair
saturated at **+30**, `AI_Diplomacy`'s heal of one a turn having nothing to work against.

The reason is that the module was only half of what was missing. `Diplo_Offend` is the single
hook every relationship-damaging act goes through, and its four call sites are **not in the
diplomacy code at all** — they are in the mover (`Unit_CrossField` `0x0046673C`,
`Unit_BurnDwelling` `0x00468AE2`), in the transport collision, and in
`Battle_ReturnToCampaign` (`0x004AB383`). Two of them already existed here as *reported
values* — `movement::Offence` and `battle::Aftermath::offence`, both with doc comments saying
*"for a caller that has a diplomacy layer to drive"* — and nothing was driving them. Wiring
those three lines is what turned the numbers from *20 standings, 0 below −10, 0 wars* into
*21 standings, 4 below −10, 1 war, 1 war target* on the same forty turns.

**The lesson is about the shape of the test, not about the wiring.** C68's test asked *"has
anything written a standing?"* — and the answer became yes the moment `Diplo_Init` ran, which
happens before turn one and proves nothing about play. The replacement asks two questions
that each name a mechanism: *is any standing above `Diplo_Init`'s opening 5* (only the heal
can do that) and *is any realm allied* (only the courtship can). Both were run as ablations:
deleting the step-2 dispatch turns them red, and — the point — **the original assertion stayed
green with step 2 deleted**, because the battle hook alone satisfied it. A gap-closed test
inherits the gap's own framing, and that framing is *"is the field non-zero"*, which is the
weakest question in the family.

The general form, which is worth more than the instance: **a test written to go red when a
gap closes should be replaced, not merely satisfied.** Its job ends the moment it fires, and
what it leaves behind is an assertion tuned to the absence rather than to the behaviour.

**C85 — An army was allowed to reinforce itself, and it took a use-after-free to
find out.**

`Army_GarrisonApply` reaches `Army_Combine(sitting, army)` with **no test that the two are
different slots**, and `Army_Combine` has none either: it would sum a garrison's men with its
own and then free the record it had just doubled. It is unreachable from the original's map,
because an army already sitting in a castle has no orders to give.

It became reachable here the moment diplomacy started aiming armies, and it arrived as a
panic in `unit::combine` — `units.remove(from)` followed by `get_mut(into)` on the slot just
emptied. **Refused rather than reproduced**, in `conquest::reach_castle_building` and
`conquest::garrison_apply` (`Kingdom::garrison_army`, a second port, deleted for #59): reproducing this one means reproducing a use-after-free, and the
behaviour it would produce in the original is not a rule anybody could have observed.

Worth recording for one reason beyond the fix: **it was found by a behaviour change three
subsystems away.** Nothing about diplomacy touches garrisons. What diplomacy changed was
which county an AI marches on, and one of those marches happened to end on a castle its own
army was already in. A latent guard is only latent until something upstream of it moves.

**C83 — Loading a mid-game save reset every alliance and every grudge, and the fixture that
could have caught it was the one fixture that cannot.**

`l2_formats::save::Realm` did not read `+0x84 … +0xE3` at all. Ninety-six bytes a save,
five hundred and seventy-six across the six realms: the whole diplomatic matrix, in the file,
dropped on the floor. `scenario::from_save` then ran `Diplo_Init` to fill the gap.

That is **exactly right for the England turn-one fixture** — `Game_NewGame` runs `Diplo_Init`
and nothing has moved by turn one — and wrong for every save after it. A player loading a
mid-game file got an AI that had forgotten the war it was fighting.

**The seventh instance of a field nothing writes, and the first found because somebody built
the consumer.** The other six were found by asking *"who writes this?"* and getting no answer.
Here the field had a reader all along — `l2_kingdom::realm::Pair` is documented, offset by
offset, and the diplomacy rules read it every turn — and the question nobody had asked was
*"who fills it on the way in?"* Building the diplomacy screen made the emptiness visible,
because an empty matrix is invisible until something draws it.

### The fixture could not have failed, and that is the part to carry

The obvious test is to load the England fixture and assert the standings survive. It passes
either way. `Diplo_Init` opens an in-play AI realm at **5**, and England turn one **is** 5
everywhere — so the correct import and the missing one produce identical output on the only
fixture the suite reaches for by default.

The saves the player made are the oracle, and they can tell the difference:

| save | realm 2's standing toward realm 3 |
|---|--:|
| `england-turn1.sav` | 5 — `Diplo_Init`'s opening value |
| `safeturn.sav` | 7 |
| `old_turn.sav` | 8 |
| `battle-after.sav` | 10 |
| `siege-lastturn.sav` | **18** |

Thirteen turns of the +1-a-turn heal above the opening 5, and `Diplo_Init` would put every one
of them back to 5. So `a_mid_game_save_keeps_the_standing_it_was_saved_with` asserts **18**, and
ablating the carry gives 0 rather than 18.

**This is the same shape as C61's denominator and §2.10's cattle**: a check that cannot
distinguish the two answers is not a weak check, it is not a check. *"We assert this against the
fixture"* is worth nothing until somebody asks what the fixture would look like if the claim
were false. Here the answer was *"identical"*, and the only reason it was noticed is that the
instruction to land this said **mark it `[I]` if no fixture can fail** — which forced the
question before the test was written rather than after.

### And the shape came from the file, not from our model

The pair is **nine fields over sixteen bytes**, and the first reading of it was five: standing,
allied, grudge, warnings and a byte at `+0x04` guessed as *"refused"*. `+0x04` is `at_war`, and
`+0x05`, `+0x08` and `+0x0C`–`+0x0D` carry the compliment count, the best gift ever received and
the mail flag with the help-price multiplier. Reading five and stopping would have carried the
standing — the visible thing, the thing the test asserts — and **silently dropped the gift
history**, which is exactly the failure being corrected, one level in.

The compiler caught it, because `l2_kingdom::realm::Pair` has all nine and a struct literal must
fill every one. That is the exhaustive-literal discipline paying for itself on the first field
added after it landed.

### What the exhaustive destructure did and did not do

`RealmState` is destructured with no `..` at the consumer, so adding `pairs` produced **three**
compile errors — both producers and the consumer — and none of them could be forgotten.

But it did not *find* the hole, and the reason belongs beside the destructure itself: **a
completeness check over a struct is only as complete as the struct.** `l2_formats::save::Realm`
had no `pairs` field to omit. The destructure protects the fields we know about and says nothing
about the ones we never modelled — which is the same sentence as C61's denominator being a
*place*, and as *a check on existence is not a check on meaning*.

**C86 — the original has a generic tooltip layer, and `docs/screens.md` said it
did not.**

`docs/screens.md` §7 ended a paragraph about the merchant's price plaque with *"**this
engine has no generic tooltip mechanism**, and `0x00553ECC`, the only candidate on file,
turned out to be a click guard."* It meant *our* engine. It reads as a claim about
`Lords2.exe`, and about `Lords2.exe` it is false: `FUN_00476E95` runs every frame from
`Battle_Frame`, gated on `g_optToolTips`, waits a second of `timeGetTime` with the pointer
still, resolves a hotspot id through the per-screen table `DAT_004D6FB8[g_screenId]` and
draws `L2.eng` group 220 index *id* beside the cursor. `docs/formats/eng.md` §5 has had it
right, `[V]`, the whole time — **two documents, one wrong, and nobody had reason to read
them together.**

**Twenty-four of the thirty-five strings are the campaign sidebar**, resolved by
`FUN_00477320` (1,082 bytes). They name the five sidebar buttons in order and every produce
row in order — an independent confirmation of `map.rs`'s `SIDEBAR_BUTTONS` table and of
`FUN_0040FEC1`'s two lists, arrived at from a completely different direction. That is the
argument for the enumeration: *the game had written a description of the screen we were
reverse-engineering by hand, in the file we already read for everything else.*
`docs/draws-map.md` §5.1.

**C87 — only the town arm guards a zero shield, and one document said both
did.**

`Sprite_TopIt`'s town arm returns on `county.field_0x7 == '\0'`. Its castle arm tests
`garrisonUnit == 0` and then computes `shield * 8 - 8 + phase` with **no clamp anywhere in
the function** — the `1 … 5` clamp `docs/screens.md` §5.1 credited it with is
`FUN_004171EE`'s, on the menu bar's banners, a different function on a different sheet. A
zero-shield garrison therefore asks for frame `−8 + phase`; the frame record fails the
`dataOffset < 1` check and the function writes `"ERR:top_it no data"` and sets
`g_quitRequest = 1`. **[D]** — no shipped save on this machine has one, so it is read and
not observed. The shape is C21's: a clamp seen in one place and attributed to another.

**C88 — every army and every mob carries a banner, and the section describing
the unit sprites did not mention it.**

`docs/screens.md` §5.2 gives `Map_DrawArmies`' sheet, frame arithmetic, anchor, per-kind
nudge and walk tables. Still inside the same loop and after `x -= w/2; y -= h`, an army
(kind 1) with a non-zero shield gets `Flags1a` frame `(shield−1)*8 + phase` at `(+0x12,
−0x15)` and a peasant mob (kind 2) gets `0x79 + phase` at `(+0x12, −0x12)`; merchants and
transports get none. So **`Flags1a.pl8` frames `0x79 … 0x80` are the mob's banner** — eight
`16 × 42` standards, measured against the player's own file, in the block
`maps-layers.md` §5.5a had left unnamed after the `2 × 2` stubs.

**And the first draft of that measurement was wrong in the way this project's measurements
usually are.** The test asserted `32 × 24`, the size of the realm flags at the head of the
same sheet — a size assumed from a neighbour rather than read. It went red on its first run.
That is the ablation rule paying out on a check whose subject cannot be ablated: *make it
fail once and read what it says.* `docs/draws-map.md` §5.3.

**C89 — the words in the far-zoom strip are the original's, and we
replaced them with our own.**

`docs/screens.md` §7 lists the far zoom's `Ui_DrawBox(0, 412, 30, 4)` among what we
reproduce and says *"the box is the original's; the words in it are ours."* The words are
the original's too: `Screen_DrawCampaign` puts four things in it — `L2.eng` group 101 at
`g_scenarioIndex` (the map's name), group 34/0 (*"Year"*), `Ui_DrawYear`, and group 34/1,
***"Click on the county you wish to view."*** So the far view is the game telling the player
in its own words what the far zoom is for, which is also why `Map_Click`'s whole dispatcher
sits inside `if (g_mapZoom != 2)`. Ours draws a status line of its own there instead.

Cheap to close, and worth closing first of the four: it is the only one of this audit's
findings that needs no fixture the project does not have. `docs/draws-map.md` §5.4.

**C90 — Twenty revolts in a hundred turns, and every one of them was a message and
nothing else.**

`docs/plan.md` §2.5 asked for the hundred-turn game because *"every rule that fires only
when a realm holds more than one county has no oracle at all"*. The first thing it found was
not a multi-county rule at all. It was that **`County_RaiseRevolt` (`0x004AC185`) is not
implemented**, and had never been: `crates/l2-kingdom/src/unrest.rs` reset the counter,
pushed a `Message::Revolt`, and returned — with a comment saying *"raising the mob is a unit
operation and therefore not this crate's"*, addressed to a caller that did not exist.

**What that cost, measured rather than argued.** A hundred turns of the England fixture, the
unplayed human realm left to starve as the control:

| | before | after |
|---|---|---|
| the person's realm | **in play on turn 100**, one county, population **0** since turn 22 | eliminated on turn 24 |
| `g_gameOutcome` | never left `InPlay` | `Lost` on turn 24 |
| peasant mobs ever on the map | 0 | 67 sightings |
| battles in a hundred turns | 0 | 17 |
| counties changing hands | 0 | 2 |
| the largest realm | 3 counties | **7** |

The last row is the one that matters for §2.5: **a realm holding four or more counties is
now reachable in an ordinary England game, without a hand-dealt board.** It never was
before, and that is why §2.5 could describe the multi-county rules as having no oracle
*and* no way in.

**Reading the function properly cost four more corrections**, all `[V]` from
`Unrest_UpdateAll` (`0x0044AA41`) and all written up in `docs/kingdom.md` §6. Two of them
were tests of ours asserting the opposite of the binary, both sourced from prose rather than
from the function — the C58 shape again:

1. **AI-owned counties revolt too.** The call sits at `LAB_0044ADF3` *inside* the AI branch;
   the human branch reaches it with a `goto`. `unrest.rs` had a test called
   `an_ai_county_never_raises_a_mob`, citing `docs/kingdom.md` §6.
2. **It fires only on a season the counter went up** — `if (before < after)` on both
   branches. So a county whose mob could not be placed sits at 4 for ever.
3. **The warning season and the ladder season are exclusive.** `Msg_Enqueue(0x92)` is the
   `if` and the whole ladder is its `else`, so a revolt lands on the **fifth** season below
   25, not the fourth. The manual says *"more than four seasons"* — read whole, it agrees,
   and `docs/kingdom.md` §6 had taken *"more than"* to mean *"at least"*. That is
   `docs/agents.md`'s *citing an oracle is not reading it*, on the same sentence a second
   time.
4. **A human county's unrest counter is cleared outright at happiness 25.** `unrest.rs`
   asserted it was sticky and called the stickiness *"real in the documented rules"*. No
   document said it.

Three and four together make revolt considerably rarer — five *consecutive* seasons, not
five seasons spread over a reign — which is visible in the numbers: the same hundred turns
raises 2 revolts under the corrected ladder where it raised 20 under the old one.

**What generalises.** The old code's comment is the artefact worth keeping: *"not this
crate's"* named a real architectural boundary, was true when it was written, and became a
missing feature the moment nobody owned the other side of it. `docs/plan.md` §2.4 records
the same failure in `ai.rs` — *"reproducing them here would mean inventing a unit model"*,
written the day before `l2-kingdom` acquired a unit model. **A comment that defers work to a
caller should name the caller**, because a deferral with no addressee is indistinguishable
from a decision not to do it.

**C91 — `WEATHER_JITTER_BOUND` had been settled twice and the log still
said it was invented.**

`docs/plan.md` §2.7 calls it *"the one constant in `l2-kingdom` with no evidence behind
it"*, and the Open questions list below said the same. Both were stale:
`crates/l2-kingdom/src/weather/mod.rs` has carried the derivation since the day it was traced —
`Rand_Advance` (`0x00404A46`) masks its LFSRs with `0x7F` and `Weather_UpdateAll` shifts by
3, so the draw is 0…127 and the jitter 0…15 — and `docs/audit-method.md` re-derived it
independently a second time and recorded that the decision log was stale. **The constant is
128 and it is right.** Re-read a third time here from the two functions, because a claim
believed on the strength of two agreeing summaries is C13's shape.

The interesting half is what the same paragraph *left* open and nobody chased:
**`localModifier` — `FUN_00449D6E` — returned zero in our code and was marked "never
traced".** It is a per-county term worth up to 12 a season on the dryness accumulator, and
weather drives sowing, growth, harvest and the herd every season for a hundred seasons,
which is §2.7's own argument for why it matters. It is traced now (`docs/kingdom.md` §7.3):
a climate band 0…4 cut out of the county's **index** by `County_Reset` (`0x00451150`), read
by nothing else, with a Summer ladder that skips band 3 and a dead `−24` arm
(`docs/bugs.md` B92).

**Two things to carry.** First: an open question is a claim about the present and goes stale
like any other — this one had been false for weeks in a list nobody re-reads, and the
mechanism that caught it was an agent being told to settle something already settled.
Second, and sharper: **the paragraph that was stale and the paragraph that was live were the
same paragraph.** A single entry closed the half that was easy to check and left the half
that was not, and the closed half is what everyone read. An open question that names two
things should be two entries.

**C92 — the third invented hotspot sitting on a live control, and the
test written to catch it named the wrong rectangle.**

`docs/decisions.md` already has two: a COUNTY PANEL button of ours over the five
`g_sidebarButtons` icons, which a player reported as *"the icons in the bottom right do
nothing and have text over them"*, and a BACK TO MAP button at (478, 460) 162 × 20 on the
four county panels, which is `g_sidebarButtons` **record 5 — End Turn** — to the pixel and
hit-tested first. The brief for this branch asked for a third. There is one.

`screens/divide.rs` drew three buttons of its own — SPLIT, DISBAND and CANCEL, 18 pixels
tall at y 446 — below the original's window. CANCEL is (264, 446) 100 × 18. `g_splitWidgets`
(`0x004DD388`) record 0 is **the confirm tick**, 32 × 32 at (288, 420). They overlap in a
32 × 6 strip, and ours was tested first: aiming at the bottom two rows of the game's *split*
got our *cancel*.

**The part worth carrying is not the overlap; it is the check.** That module had a test
named `our_own_buttons_do_not_sit_on_anything_the_painter_drew`, and its body is

```rust
assert!(r.x + r.w <= OK.x, "{r:?} runs into the original's tick");
```

`OK` is `Ui_OkButton(0x1AC, 0x1B4, 0)` — the **corner picture** at (428, 436). The tick is
somewhere else entirely, and nothing in the module knew it existed. So the check was
accurate about the rectangle it named, the name was wrong, and it passed. That is the
*"passes for an accidental reason"* family in `docs/agents.md` with a new member, and the
sharpest one yet, because unlike the build-stamp test it was written *specifically* to
prevent this and still did not.

The replacement names no rectangle. `crates/l2-game/tests/right_column/main.rs` and
`divide.rs`'s `no_two_hotspots_on_this_screen_overlap` enumerate every box the screen tests
and compare them pairwise, and the geometry is asserted against the **player's own
`Lords2.exe`** rather than against our reading of a painter. A check that has to name a
thing can name the wrong thing; a check that quantifies over everything cannot.

**C93 — every control on screen `0x11` was 88 pixels from where the game
tests it, and the whole screen's input was in a function nobody had read.**

`Screen_FrameInput`'s `0x11` arm is **three exits and no verb**: the turn-ended latch, a
right release, and `Ui_OkButtonClicked`, all three writing `g_screenId = 0x04`. Every button
on the army-division screen is `Screen_HandleInput`'s

```c
else if (g_screenId == '\x11') Widget_Test(0, 0, &DAT_004DD388, DAT_0055321C);
```

— which is the **second of the three places input hides** that `docs/arms.json`'s `_note`
names, and which nothing had decoded. So `divide.rs` derived its hit boxes from the painter
above it, `Screen_SplitArmyRows` (`0x00419354`), whose two `Pl8_DrawFrame(g_miscCtySheet,
t + 0x2F, 0xA8 | 0x158, …)` calls it read as *"the parent's button"* and *"the daughter's
button"*.

They are the troop-type **pictures**. The buttons are at x **256 and 288**, in the 32-pixel
gutter between the parent's number and the daughter's icon, and had nothing over them. The
`y` was right and always had been, which is what made it look correct: `row_y(row) - 8` is
the table's `row * 0x20 + 0x78` exactly, so eight rows lined up perfectly at the wrong `x`.

This is the **fifth** hit-box defect on this project and the first where the *y* agreeing is
what hid the *x* disagreeing. The general form has not changed since the 58 × 47 sprite on
the 58 × 30 tile: **a painter says where a picture goes and a table says where a click
lands, and on this game they are routinely different places.** `map.rs`'s header carries the
standing warning; the new sentence to add to it is that a *partial* agreement between the
two is more dangerous than none, because it reads as confirmation.

`node tools/oracle/widgets.js widgets 4dd388 18` is eighteen lines and would have said so at
any point in the last month.

**C94 — `FUN_00437107` is a cut control strip for move-order mode, and settling
it needed a scan of the image rather than of the corpus.**

It had been left unfiled on purpose: `xref.js` found no caller, and *"xref found no caller"*
is not the exhaustive check `docs/arms.json`'s `dead` status requires. It looked like a
second unit panel — a `Hotspot_Test` over a two-record table for the selected army, behind
the same *kind 1, owned by the local player* guards `FUN_00437002` uses.

It is not. The tell is one global: `FUN_00437002` tests `g_pickedTileUnit`, *"the unit index
on the tile `Map_ResolvePick` just resolved"*, and `FUN_00437107` tests **`g_selectedUnit`**,
*"the unit a move order is being given to"* — which is screen `0x10`'s state and nothing
else's. Decoding its table settles it: `0x004DC5F0` is two 32 × 32 boxes at (104, 408) and
(184, 408), whose handlers are `if (g_mapZoom != 2) { g_screenId = 4; FUN_0041B032(); }` —
*open the information panel* — and `g_screenId = 0` — *cancel*. `Rect_Contains(0x10, 400,
0xF0, 0x40)` is the 240 × 64 frame around both, returning 1 so the strip swallows clicks
that miss its buttons. **An on-screen strip with an INFO button and a CANCEL button, shown
while an army is picked**, which shipped as right-click-to-cancel instead.

**How it was settled, because the method is the transferable part.** `xref.js` reads the
decompiled corpus, so it can only see calls the decompiler recovered; `widgets.js ref` scans
the image for the address as a dword, which is how a handler reaches a table. Neither alone
is exhaustive. Three scans over the **whole 1.3 MB file** are:

* every `E8` whose `rel32` resolves to `0x00437107` — **zero**;
* every `E9` likewise — **zero**;
* every dword anywhere equal to `0x00437107` — **zero**.

Those three cover the ways x86 reaches a function: a direct relative call or jump, or an
absolute address stored somewhere. A byte scan **over-approximates** — it reports any offset
whose bytes would decode that way, whether or not it is an instruction boundary — and that
is the right direction, because it makes *zero* a proof rather than a hint.

And it was **controlled before it was believed**, which is the half that is usually skipped:
run against five functions known to be reached, it finds `FUN_00437002` at `0x430586`,
`FUN_00438A91` at `0x430574`, `FUN_0043B412` at `0x430D03`, `FUN_0043B4CB` at `0x4308E7` —
and `FUN_004374C4` with no call at all and **one dword, in the garrisoned hotspot table at
`0x4DC5B0`**, which is exactly the case a call scan alone would have called dead. A tool
whose first run returns "nothing found" is a tool nobody has seen working;
`docs/agents.md`'s *"read the first three findings of every new tool's first run"* has a
mirror image, and this is it. `tools/oracle/reaches.js`.

The cluster is dead as a whole: the table is named in one place in the corpus, inside this
function, and each of its two handlers is pointed at exactly once, from that table.

**C95 — `docs/arms.json` counts arms and had four filed twice, and one
of the pairs disagreed about whether we had built it.**

Two agents enumerated screens `0x04`, `0x17` and `0x18` from two directions — one from
`Screen_FrameInput`'s ladder, one from the widget and hotspot tables — and both filed
records. The ids differ, so **set equality against the markers is perfectly happy**: the
check the file is built around cannot see this at all.

The pair that shows what it costs:

| id | group | status |
|---|---|---|
| `0x0043B412/supplies-county-picker` | management-screens | `missing` |
| `0x0043B412/supplies-pick` | panels | `reproduced` |

Same address, same screen, same call, opposite verdicts — and the `missing` one was on the
worklist for this branch as an arm to build, which is how it was found. The other three
pairs were `unit-panel-buttons` against `info-move`/`info-disband`,
`tile-panel-widgets` against `info-garrison-widget`, and `info-panel-edge-scroll-leaves`
against `info-edge-scroll-closes`.

All four are folded, each survivor carrying a `merged` field with the other's text so the
second reading is not lost. The `_note` now says to grep the file for an `addr` before
adding a record. **A duplicate cannot be checked mechanically here**, because the file's
whole design is that one function holds many arms — `Screen_FrameInput` alone is 49 of them
— so *"two records share an address"* is the normal case and not the defect. What would
catch it is the thing that caught this one: somebody trying to build an arm and finding it
already built.

The counts moved 185 → 193 records: −4 folded, +12 new, and **13 records that said
`missing` now say `reproduced`, of which one was already implemented and only lacked a
marker.** That last is worth its own sentence, and it is the next entry.

**C96 — the raise-army screen's right release was reproduced, recorded
as missing, and described as doing something it does not do.**

`docs/arms.json` `0x0042FF10/levy-right-commits` read: *"a right release … sets
`g_screenId = 0x0A` — the armoury — and runs `FUN_004AA90A(g_selectedCounty, g_levyMen)`,
which **COMMITS the levy** … So the two ways out of the raise-army screen do OPPOSITE
things, and the one a player reaches by habit is the one that acts."*

Two errors, and they are different in kind.

**The function does not commit anything.** `FUN_004AA90A` has since been named `Levy_Seed`,
and its body zeroes the eight basket slots, fills their available counts from the realm's
weapon stocks and puts the levied headcount into slots 0 and 7. Its own comment names its
three callers as *"every door into the armoury"* — `Sidebar_Button`, `RaiseArmy_Continue`
and this arm. It **prepares the armoury** for the number the slider chose. No man is levied
and no gold spent until *Create*, which is a button on the armoury and is
`Army_RaiseConfirm`. The record was written from the call site and the name it had at the
time, and `FUN_004AA90A` supports any story you like.

**And we already did it.** `RaiseArmyScreen::handle`'s right-click arm calls
`Game::seed_levy_basket` and replaces itself with the armoury — the arm, its side effect and
its destination, all three. It had no `// arm:` marker, so it counted as a miss, in the file
whose purpose is counting misses.

That is the failure mode of the marker rule stated plainly: **set equality catches a record
with no code and code with no record, and is silent about a record whose status is simply
wrong.** Eleven of this branch's thirteen conversions were real work; one was a marker; one
was a duplicate. A `missing` record is a claim about our own tree and nothing checks it —
the cheapest available remedy is that anybody picking an arm off the worklist reads our
source for it first, which takes a minute and would have saved this one an afternoon.

**C97 — the sidebar strip is 29 pixels tall and we had 30, because a plate's
height is not a hotspot's.**

`SidebarButton::rect` computed its height as `PANEL_END_TURN_Y − PANEL_STATUS_Y` — the
distance between two `Misc_cty` plates, which is 30. `g_sidebarButtons` records 0…4 are
`(x, 0) … (x, 29)` at the table's `0x1AE` offset, and `Hotspot_Test` is half-open on **both**
axes:

```c
if (mx < x0 + ox || x1 + ox <= mx || my < y0 + oy || y1 + oy <= my) /* miss */
```

So the strip is y 430 … 458 and **y 459 belongs to nothing** — the same one-pixel gutter the
table leaves between each pair of icons, once, horizontally across the whole strip. End Turn
is record 5, `(0, 30) … (161, 49)`: **161 × 19**, not the plate's 162 × 20, so its last
column and its last row are dead too.

Nobody would ever notice, and that is the point of writing it down: it was found by a check
that reads the table out of the player's own `Lords2.exe` and compares it with our constants,
and the module's *own* unit test had asserted the opposite — `assert_eq!(r.y + r.h,
END_TURN_BUTTON.y, "does not meet the end-turn strip")`. Two of our constants agreeing is
what that test measured. `docs/agents.md`'s rule about two artefacts maintained by the same
person in the same commit, in a file that had already been corrected twice for exactly this
kind of thing.

**C98 — the arm was reproduced on four screens and absent on the
fifth, which is worse than absent on all five.**

`Screen_FrameInput`'s epilogue runs `Minimap_Click` on **every** screen id but `0x12` and
drops the management surface on a hit. It is recorded per screen — the court, the job popup,
send supplies and the ratings each have a record — and the information panel `0x04` had
none, so it swallowed the press. A control that works from everywhere else did not work from
there, which is precisely the shape a player reports as *"sometimes the minimap doesn't
work"* and nobody can reproduce.

The enumeration that produced the per-screen records was of *shells*, and `0x04` graduated
out of that table before it ran. So the miss is not an oversight in reading the binary; it
is an arm that was **lost at a graduation**, which is the same failure `docs/agents.md`
records for the shell wrapper that used to do this generically for all seven. There is now a
test over every overlay we can build rather than a record per screen —
`no_overlay_swallows_the_campaign_minimap` — because a list of screens is a thing that goes
stale and a quantifier is not.

**C99 — The castle's surface model was inverted, and a besieger could not win because of it.**

`crates/l2-sim/src/siege/mod.rs` carried `SURFACE_RAMPART = 5` and `SURFACE_BREACH = 4`, described as
*"the rampart"* and *"what a breached rampart patch becomes, and what `Siege_FindCellSurface4`
hunts for"*. An exhaustive search for **writers** of cell byte `+7` — 36 of them in the corpus —
settles all of it, and the second half of that sentence is false.

| surface | written by | what it is |
|---:|---|---|
| 1 | classifier `FUN_0047E7B2`, flooded from the two map corners | the open field |
| 2 | `Battlefield_BuildCastle`, terrain byte `0xEE` | the moat |
| 3 | classifier `FUN_0047E668`; `Siege_LowerDrawbridge`'s patch | ground-level ground outside |
| **4** | classifier `FUN_0047E52D` — raised ground beside a 5 | **the rampart walk** |
| **5** | classifier `FUN_0047E387`, flooded from the keep door and the bridge — **and `Wall_Smash`** | the bailey, and what an opened wall joins |
| 6 | build code 6, classifier `FUN_0047E263` | the keep and its `0x08` door |
| 7 | build code 7 | the bridge |
| **8** | build code 8, with flag `0x20` | **an intact, breakable wall** |
| **9** | `Wall_Collapse` (`FUN_0047DFE0`) | a wall cell a catapult brought down |
| 0x0B | build code 9, with flag `0x40` | the raised drawbridge |

Three of those are decisive on their own. `BattleMan_StateAttackWall` keeps swinging while
`Cell_NeighbourHasSurface(x, y-1, off, 8)` still finds a wall beside him (C335) — so **8** is the standing
wall. `Wall_Collapse` writes surface **9**, not 4. And **nothing anywhere writes surface 4 outside
the classifier**, so *"what a breach leaves behind"* cannot be 4.

What survives from the old reading is the one place it was load-bearing and right: the accumulator
test really is `standing_on == 5`. But 5 is not the rampart — it is *the inside*, and a smashed
wall joins it. Read that way the two thresholds stop looking arbitrary: **a besieger outside chews
the gate at 20,000, and one who is already through chews the next wall at 5,000**, which is what
makes a breach spread.

Two of our own numbers followed the correction. `our_castle`'s wall stood at **elevation 2** where
the builder's structure code 8 writes **1** — and the height rule allows exactly one, so an opened
wall two cells high is a hole nobody can walk through. And the rampart walk sat directly against
the wall's inner face, where `Wall_Collapse` bills only neighbours at surface 5 — so a catapult
could bring the whole curtain down for a breach score of **zero**. Both were ours; both are
corrected; ablating either turns the new siege tests red.

**C100 — A breach is nine cells wide, and ours was one.**

`FUN_0049694F` is called from three places — both wall-attack states at the 5,000 rampart threshold
and again at the 20,000 gate threshold — always as `FUN_0049694F(mapX, mapY, 4)`, centred on the
**attacker**. It sweeps the 9 × 9 square that radius describes and, for **every** cell in it
carrying flag `0x20` or `0x40`, clears the flag and writes surface 5. It does not touch the
elevation; that is `Wall_Collapse`'s job and a different routine.

Ours opened the single cell the attacker had walked into. A one-cell gap in a castle wall is a
funnel, and the whole of the reported *"848 men outside, two garrison figures alive, 400,000
frames"* is consistent with it. The name is now `siege::smash_walls`, with `SMASH_RADIUS = 4`
beside it, and `siege::collapse_wall` is the catapult's separate routine.

A detail worth keeping because it is not the kind of thing anyone would invent: the wall's graphic
bump lands **one row south** of the smashed cell (`frame[+0x280] += 0x10`) while the drawbridge's
lands on the cell itself (`frame += 0x28`).

**C101 — A fresh siege opens at approach score 500, and the moat is what puts it back to zero.**

`docs/battle.md` §16.1 said `Siege_RestoreCastleDamage` *"overwrites the fresh
`g_siegeApproachScore = 500` that `Battle_Start` wrote a moment earlier"*. All three halves of that
are wrong. The 500 is written by **`Battlefield_BuildCastle`**, not `Battle_Start`; the restore
fires **only when `castleDegraded == 2`**, that is on a *repeat* assault, and otherwise zeroes the
county's fields and leaves the globals alone; and what actually overwrites it is the **moat** —
the raster's second pass hands terrain byte `0xEE` to `FUN_0047DCCE`, whose first statement is
`g_siegeApproachScore = 0`.

So there are two opening positions, and read against `Order_ToBreachOrStaging`'s three arms — under
16 hunt the ditch, 16 to 400 fall back on staging, over 400 **do nothing at all** — they are one
design:

* **a moated castle opens at 0**, the besieger's whole approach ladder is spent shovelling, and
  `Moat_Fill`'s one-to-four points a cell is what carries it past the `approach_score < 3` gate
  that four attacker handlers open with;
* **a dry castle opens at 500**, the approach is already done, and the only thing holding the
  ladder shut is `breach_score == 0` — which the siege engines are there to answer.

We started every siege at 0. On a dry castle that is a besieger who never leaves the approach
ladder however long the battle runs.

**C102 — `_DAT_0055307C` counts gaps in the wall; it is not the moat flag.**

`crates/l2-sim`'s `AiField` carried it as `moat_flag`, `[I]`, on the strength of nothing. Six sites
in the binary and they agree:

* **initialised** by `Battlefield_BuildCastle` to `(castleLevel == 0 || castleLevel == 3) ? 1 : 0`,
  or on the skirmish path from a twenty-entry table at `0x004D4A98` holding
  `1 0 0 0 0 1 0 0 1 0 1 0 0 0 0 0 0 1 1 1` — one entry per castle raster, seven of twenty set;
* **incremented** by `BattleMan_StateAttackWall` and `BattleMan_StateRamGate`, in both cases at the
  5,000-hit rampart threshold, beside `Wall_Smash` and the counter reset. `Wall_Collapse` does
  **not** touch it, and ours did;
* **read** three times: `BattleMan_StateRamGate` sends a ram away at `1 < it`, and
  `Order_ToCastleObjective` and `UnitOrder_SiegeDefMissile` branch on `it < 1`.

The seed rules the old name out on its own: the moat appears from castle level 2 upward and this is
set at levels **0 and 3**. `[V]` on the writers and readers; `[I]` on reading it as *"a gap"*
rather than some other per-layout property that a rampart breach also creates. It lives on
`SiegeState` — the county carries it between assaults at `+0x1F0` — and is mirrored onto the AI
every frame.

**And we already knew.** Filing this name tripped `symbols_md.js`'s promotion check, because
`docs/hypotheses.json` had carried `0x0055307C` since the first battle pass as
**`g_rampartCellsBreached`** — *"how many rampart cells this siege has knocked through"* — with an
honest caveat saying the mechanism was read and the purpose was a guess. That is the right answer,
near enough, written down weeks before `crates/l2-sim` called the same address `moat_flag`.

Nothing could have brought them together. The hypothesis register is keyed by **address**; the
field on `AiField` is keyed by **name and offset**, and no check in the tree relates a struct
field to the global it mirrors. So the project simultaneously held a good reading and a bad one
about the same four bytes, in two files that are both maintained, both checked, and never checked
*against each other* — and the bad one was the one the code ran on. It surfaced only because
promotion happens to be a move rather than a copy, which is a rule written for an entirely
different reason.

> **A contradiction between two documents is invisible until someone needs both.** The register of
> guesses and the code that acts on them are exactly such a pair, and the thing that finally
> connected them was a check about bookkeeping. `docs/agents.md` carries this one.

**C103 — `Path_LineIsClear` is not a line, not a predicate, and not free of side effects — and that is where 848 men were stuck.**

`docs/battle.md` §8.3 describes it as an early out: *"if the target is adjacent or
`Path_LineIsClear` succeeds, no search happens at all"*. True, and it hides three properties that
together are the difference between an army that presses an assault and one that stands in a field:

1. it seeds `g_pathCost` from the blocked template **and calls `Path_BuildBlockedMap`**, which
   writes 998 under every *friendly* figure — so a comrade in the way is an obstacle here exactly
   as terrain is;
2. it is **two greedy walkers**, not a Bresenham line. Both set out from the start; each step takes
   the eight-way direction toward the target and, when that cell is taken, rotates — one clockwise,
   the other anticlockwise, up to eight tries — so the walk *slips around* whatever is in the way.
   Eighty rounds of the pair, then it gives up;
3. and **it leaves its cost field behind**. When `Path_Search` skips the flood fill because this
   succeeded, `BattleMan_Step` runs `Path_Extract` on that field anyway and the figure comes away
   with the walked route, detours and all.

Ours was a strict Bresenham returning a bare `bool`, ignoring friendly figures, and
`pathfind::search` answered `NoSearchNeeded` **with an empty cost field**. So a figure whose next
step was taken by a comrade asked for a path, was told none was needed, and got nothing — and then
tried the same blocked step again, every frame, for ever, with `barred` at 0. One figure does that
invisibly. An army packed in front of a breach does it as a permanent deadlock: measured at **45
besiegers frozen in a block eight cells wide for 200,000 frames**, every one of them `Walking`,
every path empty.

**Superseded by C351 (#435):** `pathfind::search` asks the walk for any cell not
beside the man.

`Grid::walk_line` is now that walk. It is applied at exactly one site — the `NoSearchNeeded` arm of
`BattleRunner::request_path`, which is only ever reached because a step was refused — and
deliberately **not** wired into `pathfind::search` as a general replacement for the line test.
Doing that was tried first and it is the more faithful change; it also moves every field battle,
and `battle-after.sav`'s fought verdict flips. The narrow form keeps that fixture exact and fixes
the deadlock, and the difference between the two is recorded here rather than lost.

**C104 — The mover never enforced the height rule, so the one constant the wall depends on could not be wrong.**

`docs/battle.md` §7 marks it `[V]`: *"a step is only allowed when the two cells' elevations differ
by at most 1, unless the destination's elevation is exactly 5."* `movement::can_step_elevation` has
said so since it was written and **nothing called it** — the pathfinder enforced the rule with its
own copy and `BattleRunner::enter` did not, so a figure walking straight at its target, which is
what a figure does whenever no search runs, climbed cliffs.

It is inert on a `.skr` field, where `Battlefield_BuildFromSkr` never writes byte `+4` and every
cell is at elevation 0, which is why no field-battle test could see it. It is not inert on a
castle, and it is the reason `WALL_ELEVATION` is load-bearing: with the mover enforcing height, a
wall built one cell too high is a wall nobody can walk through after it is opened, and the siege
tests go red. Without it, the constant is decoration.

**C105 — The garrison's twenty defence posts are the holes a catapult has made, and we invented twenty of them at deployment.**

`FUN_0048EE46` appends a cell to the twenty-entry table at `DAT_00553C80` that
`Siege_ClaimDefencePost` reserves from. It is the table's **only** appender in the whole binary,
and its only caller is `Wall_Collapse` — once per orthogonal neighbour left hanging by a catapult
shot. So a castle nobody has bombarded has **no defence posts at all**, `Siege_ClaimDefencePost`
returns 0 for every unit, and the garrison's handlers take their `cellOffset == 0` arm — the wall
slots — for the whole of that siege. `our_castle_ai_field` spread twenty posts along the gate wall
at deployment; it now leaves them empty and the collapse routine fills them.

**C106 — "The AI never orders siege engines" was a true statement about the wrong function.**

The hand-off that opened this branch reported that `siege::order_engine` has three callers and all
three are the player's, and concluded that *"an AI besieging a level-3 castle can never assault at
all."* The premise is exact and the conclusion is false. `order_engine` is the siege screen's `+`
and `−` buttons (`0x0043B681` / `0x0043B741`) — the original's AI does not press those either. The
AI's path is four calls above it:

```
Unit_ReachCastleBuilding  0x004686A0   an army walks onto a castle tile
  Army_BeginSiege         0x004A7CA2   four guards, no else
    Siege_Link            0x004A7E0A   the two back-pointers
      Siege_Prepare       0x004A7EB5   clear the records, and for an AI, order
```

All four are implemented and `l2_kingdom::siege::prepare` is faithful, doctrine byte included. What
was missing was **anything that travelled the road**: every siege test in the workspace staged its
besieger by hand and therefore had to order the engines by hand too, and one of them wrote the
conclusion above into its module header, from where it was briefed onward as a fact about the
engine. `crates/l2-kingdom/tests/ai_siege.rs` now walks an AI army onto a castle and asserts the
order that comes out — 4 towers, or 2 towers and a ram, or 3 catapults and 2 towers, by the lord's
`+0xA0` — and the l2-game header is corrected.

It is the same shape as C71: **a true statement about one branch, promoted to a statement about the
subsystem, in prose, between agents, where no check in the tree can reach it.** The defence is the
same and it is one word — name the function. *"No AI calls `order_engine`"* is the same finding and
cannot be promoted by accident.


**C107 — A comment promised "until the real font is decoded", the font was
decoded, and whole screens went on being written in our debug font for months.**

The draw-call audit (`docs/draws.md` §8) set out to count what each screen draws and found
something the count cannot see: **a screen can reproduce every draw call the original makes
and still be entirely placeholder.** Six screen modules — `castle.rs`, `diplomacy.rs`,
`siege.rs`, `job.rs`, `menu.rs`, `menubar.rs` — put **nothing at all** on the canvas through
the game's own fonts or artwork. Every mark on them is `l2_view::text`'s hand-authored 5 × 7
bitmap font and `widget::panel`/`frame`/`button`'s rectangles. `castle.rs` also draws nine
English captions written in our source — *"SELECT A CASTLE TO BUILD"*, *"1 SEASON TO
BUILD."*, *"BOOSTS TAX REVENUES BY %"* — where `Screen_CastleBuild` fetches `L2.eng` group
71, and `menu.rs` draws the game's own title as *"LORDS OF THE REALM II"* when `L2.eng`
group 11 index 0 says *"Lords of the Realm 2"* — a string `crates/l2-game/tests/shell/main.rs`
has asserted for weeks.

**Nobody did anything wrong.** `crates/l2-view/src/text.rs`'s header said, in as many words:

> *"the original's glyphs live in `Font_c2.pl8` … that file is an open question … so the
> interface draws its own letters **until the real font is decoded**."*

By then `crates/l2-game/src/shell/font/mod.rs` had decoded it: `Fntl2_14.pl8` and
`Fntl2_22.pl8`, through the 128-byte character-to-frame table at `0x004D71D0` that
`Glyph_Draw` (`0x00402A14`) indexes, with a mapping that checks itself on descenders. And
`Font_c2.pl8` was never the file the game draws from — `docs/audit.md` records that
`font_c2` does not appear among `Lords2.exe`'s strings at all and shares 103 of its 108
frame records with `Fntl2_9.pl8`.

**The chain is fully traceable and every link is a document.** `docs/audit.md` F21 had
already found this project's own *Open questions* list stale in **four of its six bullets**,
one of them the `Font_c2` RLE puzzle, marked *resolved* by `docs/formats/pl8-failures.md`
§5. Nobody removed the bullet. `text.rs`'s header cited it. Screens written afterwards read
that header and reached for the 5 × 7 font. An audit found the staleness, a comment
inherited it, and a third of the interface was drawn in the wrong font behind a green suite.

> **A document that promises *"until X"* keeps promising it long after X.** Nothing goes red
> when the named condition is met, because the condition is in prose. This is the sibling of
> *prefer a shape that cannot be wrong to a check that notices when it is*: the remedy is
> not to write better comments but to **make the consequence a number somebody prints**.
> `tools/draws/screendraws.js` prints the split per module and
> `tools/figures/figures.js` keeps it out of anyone's typing, so the day the real font
> landed the number would have moved on its own.

The stale bullet is struck from *Open questions* below in the same change, because leaving
it is the whole defect.

**C108 — We draw the word "OK" where the original draws a picture of an arrow going
into a hole.**

`Ui_OkButton` (`0x0040D1BC`) sets `DAT_005C9288 = 0x33` and blits `System.pl8` frame `0x33`
— decoded, and measured rather than described: of that sheet's 84 frames it is among the
darkest, 15.3 % near-black against a median frame's 1.2 %, because it is a cursor arrow
pointing into a small black hole. **It is not a tick, and it contains no letters at all.**
A dozen of our screens draw the literal characters `OK` in that corner, and several draw
`X`, `YES`, `NO`, `CLOSE`, `MAX`, `ALL`, `AUTO`, `SPLIT`, `DISBAND` and `CANCEL` on buttons
whose originals are `Widget_Draw` frames — the tick at 29, the cross at 31, plus at 68,
minus at 66.

This is a third kind of invention and it needed its own name, because the two we had do not
fit: it is not a *wrong string* (there is no string) and not a *missing draw* (something is
drawn). It is **text in a place that has none**, and it is invisible to every check that
compares what a screen shows against what a screen should show, because both agree there is
a button there.

`tools/draws/screens.json`'s `literals_ours` is where each of these now carries a verdict,
and `crates/l2-game/tests/draws.rs` asserts set equality between that list and the source in
both directions, so the category cannot grow quietly — `docs/agents.md`'s rule for naming a
thing that should not happen.

**And a quirk found in the same reading, already sitting in the symbol comment and acted on
nowhere.** `Ui_OkButton` stashes **only the last call's** position into `DAT_0055CE78` /
`DAT_0057C8A0`, which `FUN_0040E7E4` hit-tests on a left release. So **a screen that draws
two OK buttons makes only the second one clickable.** `Screen_BattleOutcome` draws three,
`Screen_DiploDialog` three, `Armoury_LoadScreen` and `Panel_JobDetail` two each. Whether
those are branches (one per frame, and the quirk is harmless) or successive calls in one
pass (and two corners are dead) is a per-screen question the audit records rather than
assumes.

**C109 — Two buttons on the merchant's stall, with their count zeroed
and their handler gutted to a `return`. The cut sheep row, in a second place and a shorter
story.**

The pilot found that `g_sendSuppliesWidgets` holds **eight** records and every caller passes
**six**, so two buttons exist in the data and are never drawn — findable only by reading the
table rather than the call. The audit was told to look for another and found one, and it is
the same shape reached from the other end.

`Screen_DrawWidgets`' `0x08` arm is
`Widget_Draw(0, 0, &DAT_004DD808, DAT_00569500)`. Three facts close it, each independently
readable:

* **`DAT_004DD808` is exactly two 24-byte records**, bounded by `DAT_004DD838` where the
  trade screen's table begins — two buttons at (256, 452) and (288, 452), frames 27 and 25,
  hotspot ids 0 and 1, on the stall's bottom bar left of the corner picture.
* **`DAT_00569500` is written `0` by `Screen_Merchant` and by nothing else in the image.**
  Its only other appearances are the two reads above — the draw and the hit test.
* **`FUN_0043527B`, the handler both records point at, is eleven bytes:**
  `void f(void) { return; }`. Nothing points at it but those two `.data` slots.

So the count is zero, the picture is never drawn, the hit test never fires, and the handler
does nothing if it did. **We draw neither, which is what the original does** — this is
recorded as a *finding about the game*, not a defect of ours, and it is here rather than in
`docs/bugs.md` for that reason.

Worth setting beside the supplies row, because the pair says something the single instance
does not: **cut content leaves different fossils depending on when it was cut.** There the
records survive at full length and the *count* was shortened; here the count was zeroed and
the *handler* was replaced with a stub. An audit that only checked "is the table longer than
the count?" would have found the first and walked past the second.

**C110 — Seven instances of one confusion in an afternoon, and it is the shape of the
API rather than anybody's carelessness.**

`Pen::body` returns `x + advance + TRAILING` — an **absolute** x, so that a caller can chain
runs. The original's equivalent is `g_penAdvance`, which is the **width the label
advanced** — a relative number — and every painter writes
`Eng_DrawString(g, i, g_penAdvance + 0x28, …)` with the label's own x added back.

So a faithful transcription of a painter produces `pen.body(canvas, X + w, …)`, and that is
wrong by exactly `X`. The draw-call audit found it seven times in one afternoon, by four
different agents, in four files none of them shared:

* **`Pen::count` itself**, which drew its noun `x` pixels right of its number on every
  screen that used it. Measured: `number(x = 100, 5)` returns 116 and `count(x = 100, 5)`
  put the noun at **216**.
* **`court.rs`** — the lord's name **80 pixels** right of where the game puts it.
* **`ratings.rs`** — *"Scored"* and the score walked off the block.
* **`info.rs`**, four times: the army's home county, its year formed, its wages and its
  moves left.

**Not one of these had a test, and none could have had a useful one**, because each draws a
label and a value and nothing after them: there is no second thing for the misplaced text to
collide with, and a canvas diff has nothing to compare against. It is
`docs/agents.md`'s *a test that drives the picture from the wrong field passes for ever*
with no test at all — the defect is visible only to somebody holding the original's
coordinate beside ours, which is precisely what a draw-call listing is.

**The fix applied is the seven call sites. The fix that would end it is a type.** `Pen`'s
methods should return a `PenX(i32)` that cannot be added to an `i32`, so `X + w` stops
compiling — `docs/agents.md`, *ask whether the mistake can be made unrepresentable before
asking what would notice it*. That was not done in this change because six agents held the
screen modules open at the time and a signature change across all of them was the wrong
thing to land mid-flight. It is the right next move and it is small.

**C111 — `screens/menu.rs` is a whole screen of ours that the shipped binary cannot
reach, and it was inflating the audit's placeholder count.**

`crates/l2-game/src/mod.rs` boots to `ScreenId::Setup(SetupPage::Title)` — the *real* front
end, which `setup.rs` reproduces with 41 draws through the game's own artwork and is the
healthiest module in the whole draw audit. Nothing outside `crates/l2-game/tests/machine.rs`
ever pushes `ScreenId::Menu`. So `menu.rs` — a two-item main menu of ours, drawn entirely in
the 5 × 7 font, carrying the misspelled title above — is an **invention that is also dead**.

That pairing is why the draw inventory carries `reachable` beside every record, and it is
the same hole `docs/agents.md` records for screen `0x28`: *counting arms cannot tell you
whether a screen is reachable*, and every arm audited on a screen nothing selects counted
toward a denominator it should not have been in. A draw audit has the identical hole and has
it in **both** directions — a painter in the binary that no `mov byte ptr [g_screenId],
imm8` can select, and a screen of ours no transition reaches.

`screens/index.rs` is the contrast worth keeping: it is also ours, also drawn in the 5 × 7
font, and it is **correct**, because it is titled as ours on its own face so that a
screenshot of it can never be mistaken for something the original drew. The difference
between an honest scaffold and an invention is whether it says which it is.

**C115 — Two features that are each right, and a seam between them that nobody
tested, because every test of it presses End Turn in the same breath as the order.**

A player: *"It was me attacking a town and it just immediately resolved."* He marched his
army onto an enemy county and the autocalc settled it — no *"Will you take the field?"*, no
battlefield, no report. Screen `0x12` had been working for days and every test of it was
green.

**The cause is an `and` nobody wrote down.** Two changes landed in the same week:

* **`turn::tick_units_only`** — `Units_Tick` on an ordinary frame, so an army the player has
  just ordered walks away while he watches instead of standing still until End Turn. Right,
  and it is the original's own shape: `Units_Tick` is called from the frame loop beside
  `Turn_Tick` and never reads `g_turnPhase` (C35).
* **A turn is paced over frames**, with `TurnStep::Running` and a `resume_turn` per frame.
  Also right.

Between them, the army now **arrives before End Turn is pressed**. `tick_units_only`'s battle
arm carried a note that read as a complete argument — *"this is not a turn, there is no
`TurnProgress` to suspend, and a screen `0x12` raised from an idle frame would have nothing
to carry on afterwards"* — and every clause of it was true. The conclusion was not.
`Battle_ChooseSettlement` (`0x004A6A30`) has no opinion about which frame an army arrived on:
`Unit_EnterOccupiedTile` and `Army_AttackCounty` call it from inside `Units_Tick`, and it
writes `g_screenId = 0x12` on the spot. What stops the campaign afterwards is `Units_Tick`'s
own latch abandoning the sweep, **not** a turn being in flight. There is no "idle frame" in
the original for a battle to be raised on; there is one frame loop, and the gate is in it.

So the whole of ours was the wrong half of the door: the player's battle met
`Game::field_policy`, which is `Answer::Decline`, which *is* the autocalc — and `record` then
dropped the report on the floor too, because there was no `TurnProgress` to hang it on. A
decline and a never-asked look identical from the campaign afterwards, which is exactly what
he saw.

**Why eight passing tests could not see it.** `military.rs`'s prompt fixture
(`a_battle_is_about_to_happen`) gives the march order and the very next event is `press 'e'`.
So does the siege one. So does every test in `siege_battle.rs`. The army is therefore *always*
inside the turn machine when it arrives, and the door that a player actually uses was never
opened by anything. `docs/agents.md`'s hand-staged-fixture entry is the same failure one step
out: there, every siege test staged its besieger instead of marching one; here, every prompt
test ends the turn instead of watching one. **The fixture was not wrong about the state — it
was wrong about the frame.**

That is the generalisable half, and it is not "write more tests":

> **When two features are landed a week apart and each is tested alone, the thing neither
> test covers is the *ordering* they made newly possible.** Ask what became reachable that
> was not reachable before, not what changed.

Nothing changed in the prompt, the gate, or the turn loop. What changed is that an army can
now arrive at an enemy on a frame where no turn exists — a state that was unrepresentable
the day the prompt was written, and therefore not something its tests could have omitted.

**The fix names the gate rather than the frame.** `tick_units_only` answers all three of
`Battle_ChooseSettlement`'s settlements exactly as a turn does — `Silently` autocalcs and
shows nothing, `Reported` autocalcs and shows `0x13`, `Prompt` raises `0x12` — and suspends
the campaign in a `TurnProgress` marked `idle`, which carries the question and the unseen
report and **may not enter the phase machine**. That last word is load-bearing: a player who
answers a battle he was watching must not have his season wound on behind him, and
`answering_a_watched_battle_settles_it_and_does_not_end_the_turn` is the assertion, ablated
by deleting the `idle` guard in `advance`.

**One thing the report of this was wrong about, recorded because the number is quoted.** The
brief pinned `battle-after.sav` at *"3,900 ticks, defender (182, 8)"*. It reproduces at
**3,100 ticks, defender (182, 22)** — on `main`, unchanged by any of this, verified by
running `tests/seam.rs` against `main`'s `turn.rs` in the same tree. The verdict, the
attacker's `(178, 0)` and the militia holding the field are all exactly as pinned; only the
two numbers that nothing asserts have drifted, which is what happens to a figure that lives
in prose. `tests/seam.rs` prints them and asserts the verdict, which is the right division.


**C116 — The music has never played, because the front end is pushed under the game rather than replaced by it.**

A player reported *"not hearing any sound."* The start-up line said `sound: on (771 wav files
found)`, so the device opened and the install was found. Nothing was wrong below `audio::scene`:

```rust
if let Some(ScreenId::Setup(_)) = machine.ids().first() {
    return Scene::FrontEnd;
}
```

`SetupScreen`'s Start button returns `Transition::Push(ScreenId::Campaign)`, not `Replace`. So the
title screen stays at the **bottom** of the stack for the whole session, `scene` answers `FrontEnd`
in every state a running game can be in, and `follow` calls `stop_music` sixty times a second.
**No music has played since the audio layer landed**, on any screen, in any game.

The predicate meant *"is the front end still up?"*. What it implemented was *"was the front end
ever up?"*. Those two agree on exactly one kind of machine — one built by hand with a single screen
on it — and that is what the test was:

```rust
// Through the real entry point, on a real machine, from the real save.
let machine = Machine::new(ScreenId::Campaign);
```

The comment is the finding. Every word of it is false about the *stack*, and the assertion it
guards is correct about everything else — the save loads, the share is 7 %, the ladder answers
`Scroll1`. It is `docs/agents.md`'s *a test that drives the picture from the wrong field*, with a
stack instead of a field, and it is C27's tenth instance: a rule with no way in, behind a green
suite.

**Three things this changes about how the audio layer is checked**, and the third is the one worth
carrying:

1. `scene` now asks the **whole** stack, in the original's own three phases: anything is
   `ScreenId::Battlefield` → `Music_StartBattle` (`0x00477B2F`), which `Battle_Start`
   (`0x004778A0`) opens with; every screen is a front-end screen → silence, because nothing before
   `Game_NewGame` reaches either picker; otherwise → `Music_StartCampaign` (`0x00499ACA`), which
   `Game_NewGame` ends with. `[V]` from the decompilation, read at the time of writing.
2. `before_the_campaign` is **exhaustive over `ScreenId` with no `_` arm**, so adding a screen does
   not compile until somebody has said whether music plays behind it. That is the only defence that
   would have caught this, because every check that *read* `scene` agreed with it. Verified by
   adding a variant: the compiler names `audio/mod.rs` first.
3. **`App::listen` moved out of the binary into `audio::Director`.** It had been six lines in
   `main.rs`, and an integration test cannot link a binary — so the only test available was one
   that *re-typed* those six lines beside its own assertions. That test passes with `main.rs`
   deleted. `docs/agents.md` warns about two artefacts maintained by the same person at the same
   time; re-typing a function into its own test is the purest form of it, and it is invisible
   because the copy is correct.

The link that still cannot be typechecked — that `main.rs` calls the director at all — is held by
a source-text check with a message that says so. Ablating the call turns exactly that test red and
leaves the other six green, which is the honest picture of what it is worth.

**And the count, which nobody had quoted — and which was wrong the first time it was.** Of the
install's 771 `.wav` files the engine could reach **0** before this and can reach **11** after it:
five campaign tracks, **four** battle tracks, `ff_msg.wav` and `ff_batl.wav`.

The draft of this paragraph said **12**, counting `battle1`…`battle5` out of the table. `Battle5`
ships, decodes, and is unreachable: the counter that selects it is `DAT_0057A0F0`, the third battle
mode `BattleKind` deliberately does not name because it is unidentified. Reading a table is not
driving it, which is the same lesson as everything above, arrived at from the other end — and it is
why `Audio` now records what it actually opened and
`audio_wiring.rs::eleven_of_the_installs_771_sounds_are_reachable` drives every scene the policy
can produce and asserts the *set*. A new call site moves the number by itself; a name that stops
being reachable goes red carrying its own name.

The loudest of what remains is `click3.wav` — `Widget_Test` (`0x0040DA1E`) plays it on every widget
press from one call site, because the original has one hit-tester and we have one per screen. It is
not an audio change.

**C117 — The campaign's *Start* button is a different button, and the world it was starting was the player's own autosave.**

A player reported it in one line: *"Original campaign no longer puts me in the first
starting map for some reason."*

**Where the map comes from.** The original campaign's first map is `L2_maps.dat` slot
**17, Quaintville** — four counties, two players. Three independent sources agree, which
is worth listing because each one alone would have been a claim:

1. `Campaign_LoadEntry` (`0x00499E5D`) reads column `+0x00` of row `g_campaignMap` of
   `g_campaignTableA` (`0x004D8E18`), and row 0 of that column is **17**. `L2.eng` group
   101 index 17 is *"Quaintville"* and `L2_maps.dat` slot 17 has four counties.
2. The shipped `Readme.txt` — the v1.03 errata, and `CLAUDE.md`'s first-class oracle —
   says it in words: *"Quaintville (pg128) … The new map is an 'N' shaped map for **2
   players only** and contains **4 counties**. **This is the first map of the campaign
   (Play Now!!).**"* Two players only matches `g_aiLordCount = 1` on that row exactly.
3. The install's `old_turn.sav`, written by `Lords2.exe` itself part-way through a
   campaign, carries `g_scenarioIndex = 17` and `g_countyCount = 4`.

**What we were doing instead.** `SetupScreen::start` built the world from the *map list's*
slot, and the campaign never touches the map list, so it started slot **0, England** —
the campaign's **fifth** map.

**Why the word "no longer" is the whole of the finding, and it is not the story the brief
had.** The brief supposed that before C62 every path gave England turn one and that the
campaign's first map coincided with it. It did not. Before C62, *Start* built no world at
all: it applied the settings to whatever `Game` already held, and what `Game` held was
`crate::scenario::load`'s read of the install's **`lastturn.sav`** at boot. The player had
spent the day playing the campaign in the original, so his `lastturn.sav` **was
Quaintville**. Our engine was not starting the campaign; it was resuming his own saved
game, and it happened to be exactly the right map. The startup line he quoted —
`4 counties, 1 owned by realm 1, Autumn 1269` — is `main.rs` printing that save, and the
year is the proof: no fresh start can be in 1269, because `Game_NewGame`'s single
`Season_Advance` lands in Winter 1268.

So this is `docs/environment.md`'s own warning arriving in a place nobody had put it:

> **`lastturn.sav` inside a game install is the rolling autosave.** … Nine tests treated
> one particular `lastturn.sav` as a fixed fixture, called it "the shipped save", and went
> red the first time somebody played for ten minutes.

Nine *tests* were fixed by naming fixtures. The **application** still boots from that
file, so the correct behaviour of a feature depended on what the person had last played in
a different program. That is a coincidence that cannot be tested for and does not survive
being noticed.

**The arm, and it is a branch rather than a button.** `FUN_00433155`'s hotspot-2 arm —
page 4's *Continue*:

```c
else if (g_uiHotspotId == 2 && (g_multiplayer == 0 || DAT_0057C940 != 0)) {
    if (DAT_0057D320 == 1) {        /* a campaign was chosen on page 5 */
        Campaign_LoadEntry();       /* 0x00499E5D — the row, not the map list */
        Setup_StartGame();          /* 0x004329EC */
    } else {                        /* a custom game or a skirmish */
        ...g_setupPage = 7 / 8 / 0xB / 0xC, picked by DAT_0055302C...
    }
}
```

Both limbs were wrong. The campaign limb did not exist, and the `else` limb **started a
game**, where the original walks on to the page that chooses one. `DAT_0057D320` is set by
`Setup_ChooseCampaign` (`0x00433461`) and cleared by `FUN_00432B05` and three arms of
`FUN_00432CC8`; it is now `SetupScreen::campaign`, and the counter and track it also
writes are `Campaign::new(track)`, which this project had already read out of that same
function months ago and never called.

**`Campaign_LoadEntry` is not `Setup_CommitOptions`.** The eight columns of a campaign row
*are* the committed globals, written straight over whatever the custom page last set, and
five more options are forced: `g_optTimeLimit = 0` and `g_optFightHumansOnly = 1` before
the row, `g_optAdvancedFarming`, `g_optExploration` and `g_optArmiesEat` zeroed after it.
`CampaignMap::settings` is that function. One column means something different on the two
paths — `g_startingGoldChosen` is a *value* in the table (5000) and an *index* on the
custom path — which is why this could not be written as "look the twelve up and commit
them".

**Why neither `tests/newgame.rs` nor `tests/setup.rs` caught it, which is the more useful
half.** Not because they passed for an accidental reason: because **there was nothing
there to pass**. Every test in both files begins `SetupScreen::new(SetupPage::Custom)` and
presses page 7's *Start*. **No test in the workspace had ever pressed page 4's
*Continue*.** `tests/text.rs` reaches page 4 and only types into it. The campaign side had
no coverage at all, and `crate::victory::Campaign::current()` — the accessor that turns
the counter into a map — had **no caller outside `victory.rs`'s own unit tests**. That is
`docs/agents.md`'s *"a field is only tested if something a test reads was written by
something the game runs"*, one level up: a whole *table*, correctly read out of the binary,
correctly unit-tested against itself, and wired to nothing.

The lesson generalises past this bug. A unit test of a data table proves the table was
transcribed; it says nothing about whether anything reads it. **When a table is added, the
thing to ask is not "is it right?" but "what calls it in a game?"** — and if the answer is
"the tests", that is the finding.

**Two documented claims falsified on the way.**

- `screens/setup.rs`'s `go` and `docs/arms.json`'s `0x00432B05/name-field-open` both said
  arriving at page 4 *from page 5 or 6* does not re-seed the name field, "because those
  arms set the page and nothing else". `Setup_ChooseCampaign`'s third statement is
  `Edit_Begin(&g_options, 0x10, 0xC0, 0)`. All four writers of `g_setupPage = 4` re-seed;
  the asymmetry does not exist. The code was already right — only the sentence about it was
  wrong, which is exactly why it survived: nothing behaved differently.
- `docs/symbols.json` calls `Setup_ChooseCampaign` *"Setup page 4"*. It is page **5**'s
  handler; page 4 is where it goes.

**Open, and not resolved by guessing.** `Readme.txt` line 147 says of the campaign: *"The
'custom' settings for each of these maps are preset, **except for the advanced settings of
Farming, Foraging and Exploration, which you can use or not at your pleasure.**"* Those
three are exactly the three `Campaign_LoadEntry` zeroes. Either they are changeable from
the in-game options screen after the map loads, or the errata is describing the intent
rather than the build. We reproduce the binary, which zeroes them; the sentence is recorded
here so the next person to open that screen can settle it.


**C118 — the test existed, was well named, passed, and the control was
broken the whole time.**

A player: *"Rations slider moves but is inoperable, no information about feeding peasants is
available."* Two sentences, one cause.

`crates/l2-game/tests/screens_county/main.rs` has had
`the_ration_split_slider_sets_the_field_the_original_sets` for weeks. It clicks the track,
asserts `ration_split == 37`, steps the caps, and passes. It is about the right screen, the
right gesture and the right field, and it is **useless**, because `Ration_SetSplit`
(`0x0043A5A9`) is not a setter and the whole defect was in the part after the write:

```c
rationSplit = split;
Ration_Apply(county, g_season);                    /* the food pass, on the spot */
...the search...
Labour_Allocate; County_RefreshEstimates;          /* twice */
Panel_Ration();                                    /* repaint */
```

Ours wrote the field and returned — and said so, in its own doc comment, under the heading
*"What this does not reproduce"*. So the thumb travelled and every number on the panel stayed
where it was, which to a player is indistinguishable from a control the game ignored.

**This is the thirteenth accidental pass this week and the first where the check was exactly
about the right field.** The others were proxies — a pixel count that measured the artwork, a
marker rule that agreed with the data by luck. This one names the field the gesture writes,
and the gesture *does* write it. The rule it breaks is subtler than *state the predicate you
mean*: it is that **the claim was the effect and we asserted the cause**, and for a control
the two are only the same thing if something downstream is listening.

The replacement asserts the effect and masks out the thumb: draw the panel, drag the slider,
draw again, and require pixels to differ **outside the slider's own rectangle**. The mask is
the point — a thumb that moves is what the player could already see.

**And the fixture could not demonstrate it, which is a rule rather than an inconvenience.**
England turn one, county 8: 435 people, 101 head. The standing herd feeds five people a head
*without being slaughtered*, so 505 mouths' worth of dairy covers 435 and the county eats
nothing — `herd_eaten` and `grain_eaten` are zero at **every** split. The slider there is inert
in the original too. So the test cuts the herd and says why; and `docs/rules.md` now has the
rule, because a player who moves that dial and sees nothing has found a fact about his county
and not a bug. Very possibly *this* player, on *this* county.

**C119 — a `[V]` symbol whose comment asserts the opposite of its body,
and twenty call sites inheriting it.**

`Ui_DrawNumberRight` (`0x004030C6`) is `Ui_NumberToBuffer` and then `FUN_004025D7`:

```c
FUN_004025D7(s, x, y, width, font, colour) {
    local_c = (width - TextWidth(s, font)) / 2;
    if (local_c < 0) local_c = 0;
    Ui_DrawText(s, local_c + x, y, font, colour);
}
```

That is **centring inside `width`**. `Ui_DrawCentred` (`0x00402C5E`) calls the same function
with the same arguments. The two are one alignment under two names, and only one of the names
is true.

`docs/symbols.json` carries it as `[V]` with the comment *"Ui_DrawNumber, right-aligned inside
width"* — so the error is not merely in the name, it is **inside the verification**. That is
the tenth instance of *a name is a claim* and the first where the claim was in the tier that
exists to stop claims. The lesson to carry: **`[V]` records that somebody read it, not that
somebody read it correctly**, and a wrong name with a wrong verified comment is the most
expensive object this project can produce — it is believed twice, once for the name and once
for the tier, and there is nothing left to contradict it.

It reached us the way it always does. `screens/county.rs` right-aligned the ration panel's
number columns because the symbol said *right*; the numbers sit in 64-pixel columns at
x `0xD0`, `0x10A` and `0x144` and belong centred in them. Two of the twenty call sites are on
that one panel. The rest are unaudited and the correction is the coordinator's to make in
`symbols.json`.

Found by reading the callee, prompted by a player who could not read a panel. Three
independent readings now agree; two of the three are on unmerged branches, and the claim that
`docs/draws.md` already carried it was checked and is false — the finding is real and its
stated location was not, which is worth recording because *checking the artefact rather than
taking the assertion* is the only reason this entry says what it says.

**C120 — the row that said `NOT SIMULATED` was three multiplications of fields
we already had.**

The ration panel's **Fed** row is three numbers, and `screens/county.rs` printed the words
*"NOT SIMULATED"* across it with a comment explaining that county `+0x16C`, `+0x170` and
`+0x174` are *"not in l2-kingdom at all, so there is nothing to put here"*.

They are not fields. They are products:

```c
county[+0x16C] = county.herd       * g_dairyPerHead;   /* fed by the standing herd */
county[+0x170] = county.grainEaten * g_foodPerSack;    /* fed by the grain eaten   */
county[+0x174] = county.herdEaten  * g_foodPerHead;    /* fed by the beasts killed */
```

Every input was already a `County` field and every constant already in `Tables` —
`ration::food_from_dairy` **is** the first line. They are derived here rather than stored,
because a fourth copy of a product is a fourth thing that can go stale.

The player's second sentence was *"no information about feeding peasants is available"*, and
that row is literally the information about feeding peasants. **The absence was recorded, in a
comment, next to the words on the screen — and read as a conclusion rather than as a
question.** That is the failure worth naming: an honest `NOT SIMULATED` is a better state than
a silent gap, and it is still a state nobody re-examined, because a comment saying *there is
nothing to put here* answers the question it also raises.

The third number is the one that matters, and it is why this entry is filed beside
C118 rather than as a cosmetic fix: *people fed by the standing herd* is
what tells a player his county eats nothing, which is what makes his slider inert. **The panel
had the answer to the complaint about the panel, and we were not drawing it.**

**C121 — dropping peasants on a switched-off industry turns it on, and
that is why our quarry looked full of idlers.**

A player: *"when I put peasants into a quarry they show as idle, which should be impossible."*

The drawing is faithful. `Village_RebuildIcons` (`0x0045161E`) draws every worker past a zero
useful ceiling in the **surplus** frame, and `g_peasantIcons[8]` — idle townsfolk — is the
*same frame*, out of the shipped table at `0x004D6808`. Surplus and idle are one picture, and
he was reading it correctly.

What we were missing is one line upstream. `Labour_Move` (`0x00439B52`) opens with
`FUN_00439CC2(county, from, to)`, which reads **only the destination**:

```c
if      (to == 6 && industry[0].hasResource) rec = 0;   /* wood  */
else if (to == 5 && industry[3].hasResource) rec = 3;   /* stone */
else if (to == 4 && industry[1].hasResource) rec = 1;   /* iron  */
else if (to == 7 && industry[2].hasResource) rec = 2;   /* smithy */
if (rec != 999) { county[+0x297 + rec*0x18] = 1; Industry_UpdateSiteTile(county, rec); }
if (to == 3) county.field_0x1B0 = 1;                    /* and the castle switch */
```

**The drop switches the industry on**, and `+0x1B0` — which `labour.rs` documented as *"a
switch the player throws by clicking the castle on the map"* — has a second writer nobody had
found. So the state we put the county in, off *and* staffed, is one the original cannot reach
by this route, and the surplus icons are the honest picture of a state that is ours.

**The evidence path is the entry.** The player's first account was *"it does let you drop
peasants off in a turned-off industry, IIRC"* — flagged as recollection. He then corrected
himself to *"it boots those people and reassigns them"*, which was **wrong in the other
direction**. Settled at the byte: the drop is accepted, nobody is booted, and the switch flips.
He then ran the experiment in his own copy — *"if I add people back in, it says it's
operational"* — and that agrees with the byte, from a direction the decompiler cannot reach.

Three things follow, and the third is the one to keep:

* **A memory that fits is not evidence.** This is the second time a remembered detail from him
  has reversed; the first was the tower and ram costs, where the arithmetic closed either way.
  He flagged both himself, which is why the process worked.
* **A correction is still a lead.** The corrected version was wronger than the original and was
  offered with more confidence, because a correction sounds like the end of a process.
* **A running copy of the game is a third kind of oracle and we barely use it.** We have the
  binary as a static oracle and `Readme.txt` as a documentary one; a person who can perform an
  experiment is the only one who can answer *what does it say on screen*. His observation cost
  him thirty seconds and settled what an hour of reading had left at `[D]`.
  `docs/oracle-requests.md` asks him for saves; it should ask him for **observations** too.

The tile panel's *"operational"* / *"not operational"* line is a read-out of this same byte and
is one of the ~150 draw calls that panel is missing. Handed to the map-draw agent rather than
built here.

**C112 — Three tables and two keys for one fact, and the player could see it because two of
them were on screen at the same time.**

A player, on a build with C63 in it: *"The sovereign land text has the wrong colours. When I
start, the counties seem to have the right colours — with Bishop being magenta, the Knight
being yellow, the Countess being blue, the Baron is black (at least, because I picked red) —
but the text doesn't match that."*

**The report's shape is what makes it strong.** He is not saying a colour looks wrong; he is
saying two things that name the same realm disagree, and one of them is right. That rules out
half the space before anything is read: the *data* reaching the screen is fine, because the
minimap is drawing it correctly, so the fault is in the second consumer.

**What the binary does.** `CountyStrip_Draw` passes `g_realms[owner].field_0x8` as the pen for
all three *Sovereign land of …* lines. `+0x08` is a palette index, filled at new game from
`g_realmColour` — ten bytes at `0x004DC1D0`, five `(pen, highlight)` pairs, indexed by the
realm's **shield**. Its five pens are red, yellow, near-black, magenta and blue, which is the
player's list exactly.

**What we did.** `Ink::realm` — a table of six colours we invented, whose own doc comment said
*"Presentation only — which lord flies which colour in the original is not established here"* —
indexed by the **realm id**. So the county strip had a different table *and* a different key
from everything else on the same screen. The minimap tint, the menu-bar banner and the
campaign flag all go through the shield; the strip was the one consumer that did not.

**The key is the interesting half.** A wrong table is a transcription error and a wrong key is
a model error, and this was both. `Realms_AssignLords` (`0x0049CAAA`) walks realms 1 … 5 and
gives each AI the *first unused* shield, the humans' picks having been marked first — so the
human's choice shifts every AI's colour, and no realm id has a colour of its own. The player
said this himself in five words, in the parenthesis: *"(at least, because I picked red)"*. He
was telling us the assignment was contingent on his own choice, which is precisely the
property a table keyed by realm id cannot have.

**How it was settled without a second playthrough.** The eleven `.sav` fixtures are two
different games. In `england-turn1.sav` realm *n* flies shield *n*, so it cannot distinguish
the two keys — and that is the save almost every test on this project runs against. The
battle triple and the turn pair have **realm 1 flying shield 5**, and there realm 1's stored
pen is `0x04`, blue, which is shield 5's. Over all eleven, `+0x08` equals
`g_realmColour[+0x0A]` for 25 of 25 realms, **ten of them with id ≠ shield**. The test asserts
that separating count rather than only the equality, because a check that passes for the wrong
reason on the only fixture anybody runs is exactly the failure this correction is about.

**A `[V]` on the thing I was asked to check, that came back the other way.** The suggestion
reaching me was that the lord's *name* line might take a different pen from the two lines
above it, which would have explained a uniform grey looking wrong. It does not:
`CountyStrip_Draw` computes `colour` once and passes the same local to all three calls. The
grey is the emboss and the realm's colour is the pen, on every line. The fix was one level up
from where it was expected to be, and saying so is cheaper than a change that makes the
symptom go away for the wrong reason.

**The clamp that would have hidden it, and the one place it belongs.**
`chrome::realm_colour` clamps a raw shield to 1 … 5 before using it as a *frame index*,
because there is no such thing as "no frame" — and a zero clamped up to 1 renders as a
plausible wrong colour that survives a canvas diff. A **pen** has an honest answer for "we do
not know this realm's colour", so `chrome::realm_pen` returns `Option` and the caller falls
back to something visibly ours. Same byte, two consumers, and only one of them can afford to
guess.

**The rule.** *A fact the game stores once should reach the screen through one table and one
key.* We had three tables — the minimap ramp, the pen pairs, and `Ink::realm` — for one thing,
and the third existed only because nobody had looked for the second. C5's lesson at the scale
of a palette: the table was already in the binary, already in `symbols.json` with its five
pairs written out, and had been there since somebody read `Realms_AssignLords`. Nothing
connected it to the screen that needed it.

**And the same player, a message later, on how the colours are handed out:** *"the game will
always try to give the Knight yellow, the Countess blue, the Bishop purple/pink — I can't
remember for Baron — and it'll move a noble's colour around if you pick it."* Every colour is
right and the Baron he could not remember is black. The framing is the interesting part,
because it is a **true description and a false rule**, and it took a third reading to see that
the arrow points the other way.

The suggestion reaching me was that this would be one of two things: pure first-unused walked
in *lord* order, or preference-then-fallback. It is neither. `Realms_AssignLords` assigns the
**shield first**, by position — the lowest colour no human has taken, walking realms 1 … 5 —
and then picks the **lord from the colour**, out of `g_lordChoice`, four candidates per shield.
No lord is consulted and none has a preference. A default England game looks like ownership
because group 0's lists lead slot 2 with the Knight, 3 with the Baron, 4 with the Bishop and 5
with the Countess.

The two readings part exactly where he said they would, and neither of the two guesses
survives: **take yellow and the Knight does not move to another colour of his own — he becomes
the black lord, and the Baron becomes the red one**, because red's list names the Baron first
and the walk reaches red before black. Over the five colours a person can take, "the Knight
gets yellow" holds in four and fails in the fifth. That is what makes it a good description and
a bad rule, and it is the shape `docs/rules.md` now carries in both halves.

**He was remembering a real table, and it exists.** `g_battleLordShield` (`0x004D4CA8`) is two
words per lord, `{preferred, alternate}` — Knight yellow else magenta, Baron red else blue,
Countess blue else red, Bishop magenta else yellow — and `FUN_0042BA40` reads it as *"if the
human has my colour, take my other one"*. Genuine preference-then-fallback, three of his four
colours in its first column, and it governs the **custom battle** and nothing else. A player
whose description matches a table that exists but belongs to a different screen is not
misremembering; he is reporting from the part of the game he last saw it in, and the useful
response is to find both tables rather than to pick one.

**What no fixture could settle.** All eleven `.sav` files here have the human on shield 1 or
shield 5 — never a middle colour — so not one of them exercises a collision the readings
disagree about. The eleven-save check that settled the *key* in the paragraphs above is
silent on the *walk*, and saying which of two questions a body of evidence answers is the
whole of not over-claiming from it. The walk is read from the walk; `docs/rules.md` §7a's
table is derived and marked so, and the row a fixture *can* confirm — the England default —
is asserted against `england-turn1.sav` as the one anchor the derivation has.

**One thing this leaves behind.** `l2_scenario::newgame::assign_lords` hard-codes
`shield = realm`, which is the default mistaken for the rule, in code, with a doc comment that
said so as a mechanism. The comment is corrected and the gap is recorded rather than closed:
`NewGame` has no shield field, so nothing can yet pick a colour to break it, and closing it is
the setup screen's work rather than this one's.


**C123 — the sidebar's four grain forecasts are the tail of a function we
ported only the loop of, and a player found it the same afternoon the audit counted it.**

> *"Sidebar doesn't show grain being planted as a negative number."*

He is right, and he is describing **Spring**. `Grain_LabourEstimate` (`0x0044D374`) is a
search loop followed by a tail, and `l2_kingdom::land::grain_labour_estimate` reproduces the
loop, returns `GrainEstimate { wanted, useful }` and stops. The tail writes four things
nothing in this workspace computes — `+0x230` (what sowing will cost), `crop[2]` (the harvest
forecast), `+0x2FC` (the growth forecast) and `+0x22C`, the **signed** number the sidebar's
grain row draws:

```c
if      (season == 1) county.field_0x22C = -county.field_0x230 - county.grainEaten;
else if (season == 4) county.field_0x22C =  county.crop[2]     - county.grainEaten;
else                  county.field_0x22C = -county.grainEaten;
```

In Spring that is `−sown − eaten` and cannot be positive. **So this is not a formatting bug.**
`Ui_DrawDelta` (`0x00402E0C`) is perfectly capable of a negative — it draws `-value` with a
`'-'` lead in `colourNeg`, a `'+'` lead when positive and a blank `'@'` at zero, all as one
`Ui_DrawText` with no separate minus mark — and the number simply never reaches it.

**Two things about this are worth more than the fix.**

**One: the reason for the doubled estimate round was already understood, and the values it
exists to produce were still dropped.** `crate::field`'s module docs say the
`Labour_Allocate` / `Herd_UpdateCrowding` / `County_RefreshEstimates` round runs twice "for …
the panel forecasts, which the estimates fill from whatever the allocator last decided."
These are those forecasts. Knowing *why* a pass exists is not the same as carrying what it
writes, and the port is faithful right up to the line where the interface starts — which is
exactly the seam C30 is about, seen from the drawing side. The forecast is not recoverable
from the estimate either: the loop calls `Grain_Sow(county, workers, grain − grainEaten)` and
the tail calls `Grain_Sow(county, staff, grain)`.

**Two: an instrument on this project got ahead of the player for the first time.**
`docs/draws-map.md` §5.5 counted the eight `Ui_DrawDelta` calls as missing hours before the
report arrived, and §5.10 could answer *which of three things is wrong* by reading rather than
by guessing. Every previous defect on this screen — C57, C58, C60, C61 — was explained after
he found it. `docs/plan.md` §0's row *"a screen showing the wrong thing — instrument: none"*
now has one, and this is the evidence that it works.

**And a second defect on the same row, which is the one that would have been mistaken for
it.** `Ui_DrawNumberRight` (`0x004030C6`) ends in `FUN_004025D7`, which computes
`x + (width − textWidth) / 2`: it **centres**. Its name and its `docs/symbols.json` comment
both say right-aligned. The grain row's *store* is therefore centred in 60 pixels from x 480
and `county::draw_produce_rows` right-anchors it. Found independently by the other draw audit;
recorded here because it lands on this row.

**C124 — a `[V]` claim in a format document produced a player-visible defect,
and the renderer was right to trust it.**

> *"The wheat fields don't show the wheat growing."*

`docs/formats/maps-layers.md` §5.5 said `Terrain_Set`'s third parameter — `variant`, which
shifts the frame by a whole four-frame block — is **dead**, on the grounds that all sixteen
call sites pass zero, *"including the two that forward a parameter (`FUN_00469D21`, whose only
callers are `Grain_SeasonTick` and `Herd_UpdateCrowding`, and both pass `'\0'`)."*
`l2_view::campaign::field_graphic` was written to that and computed
`base + (storedFrame & 3)`, with no variant term.

There are **twenty-four** call sites. Twenty-three pass a literal zero. `Herd_UpdateCrowding`
passes zero. **`Grain_SeasonTick` does not:**

```c
band    = FUN_0044CF6F(county.crop[2], county.fieldsGrain);   /* 2, 3, 7 or 11 */
variant = band < 3 ? 0 : (band - 3) / 4 + 1;                  /* 0, 1, 2 or 3  */
FUN_00469D21(county, band, variant, 2, 0xE);
```

> **The first line of that block is wrong, and it is why the fix below did not reach the
> player.** `Grain_SeasonTick` calls `FUN_0044CF6F` once in each of its three arms: `crop[1]`
> in Spring, Summer and Autumn, `crop[2]` only in Winter, and all three divide by the byte at
> `+0x206`, not `fieldsGrain`. Built as written, the wheat drew variant 0 until the harvest.
> The block is left as it was so this entry still reads as what was believed;
> `docs/decisions.md` C195 has the three calls.

**And the two halves of this bug are not independent, which is the part worth keeping.** All
four density bands fall in `2 … 0x12`, whose base is 88 — so the `content` byte carries *no*
information about the crop's stage and the variant carries all of it. Our season pass also had
no counterpart for that repaint at all, so `content` never moved either; **fixing either half
alone would have changed no pixel**, and a fix aimed at the obvious half would have looked
like a failure and sent the next person somewhere else.

The artwork closes it, and it is the kind of check this project trusts: `Roads1a.pl8` frames
88 … 103 are sixteen 58-wide diamonds, four variants of four variations, and the ripe-gold
pixel count rises strictly with the variant at every one of the four positions —
36/34/36/33, 45/43/46/43, 54/50/55/49, 71/70/72/69 — while the fallow block before (84 … 87)
and the pasture block after (104 … 107) carry two to eleven. Four blocks of four from 88 end
at 103, and 104 is exactly where `field_base`'s next base begins.

**Three things generalise.**

**One — the claim was checked on one of two branches and stated about both.** That is the
*name the branch* rule from `docs/agents.md`, and *"`Herd_UpdateCrowding` passes zero"* is a
finding that cannot be promoted by accident.

**Two — a wrong `[V]` in a format document is worse than a wrong correction, because nothing
warns you.** `docs/decisions.md` carries a standing note that the correction log can be wrong
and is believed harder than anything else. The format documents are believed exactly as hard,
are consulted by more code, and have no such note. This one did not merely fail to help: **it
produced the defect**, through a careful person who looked the reference up.

**Three — an existing test was written to the falsehood and defended it.**
`a_fields_picture_follows_its_crop_state` asserted `frame == base + variant` for terrain
`0x05`, a value the game never writes to a farm tile, and would have gone red on the fix. A
test whose subject is a documented claim inherits the claim's errors, and the tell here was
available: **the value it asserted on was one nothing in the game produces.** A ladder test
that walks unreachable rungs is testing the document, not the game.

**C125 — the correction that identifies a class must enumerate the
class. Naming a category and fixing one member of it is the most expensive kind of
half-finished work, because the name makes it look finished.**

An hour after *"rations slider moves but is inoperable"*, the same player: *"'People pay 0
crowns' on the tax thing always says 0 crowns. And the happiness bonus/minus on the tax screen
is also stuck and not adjusting."* Two symptoms, one missing call, and it is the one that had
just been added one door along.

**What the original does, arm by arm**, because the player also asked *"have we compared our
functionality to the binary?"* and the answer should be written where the next panel can use
it:

```c
Tax_Increase (0x0043AA32)          if (taxRate < 0x32) Tax_IncreaseCounty(sel);
Tax_IncreaseCounty (0x0043AA83)    taxRate++;  Tax_RecomputePreview(county);  Panel_Tax();
Tax_RecomputePreview (0x0044B80B)  taxShown     = Pct(Pct(population, castleMult), taxRate);
                                   dHapTaxLocal = 5 - taxRate;
                                   taxHapOther  = g_taxHappinessOther[taxRate];
                                   Tax_SumEmpireHappiness(owner);
                                   FUN_0044BA35();          /* the empire-wide sum of taxShown */
Panel_Tax (0x0041152F)             draws exactly those three, plus the realm's empire term
```

Ours wrote `tax_rate` and returned. `tax_shown` had **one writer in the whole tree**,
`tax::collect`, which runs in the season pass — so it is zero until the first collection and
afterwards describes last season's rate.

**And the other half is a new species of the documented-and-absent bug.** Both happiness terms
had `tax::recompute_preview`, whose own doc comment says it runs *"inside
`County_MakeIndependent`, `County_SetOwner` and every tax control"* — and **no tax control
called it.** `Unit::mission` and `County::farm_style` were the first two instances and both
were *fields nothing wrote*; this is the first on a **function nothing calls**, and the two are
not equally survivable:

> **A field nothing writes is invisible. A function nothing calls has a comment claiming
> otherwise** — and the comment is what carries it through review, because a reader who opens
> `recompute_preview` finds an accurate account of when it runs and no reason to check.

The remedy is the same one this project keeps arriving at from different directions: the claim
*"this runs from every tax control"* is a **second artefact**, and it agreed with nothing.
Grepping the callers of a function whose comment names its callers takes ten seconds and is
now the habit — it is the same act as reading a decompilation against a claim rather than for
it.

**The generalisation is the finding.** The ration correction identified a category — *a
control in this game recomputes and repaints; a setter that only sets is not the control* —
and then fixed one instance of it. The tax panel was three feet away, has the same two arrows
in the same widget table (`g_taxWidgets`, `0x004DD790`), and was broken in the same way. The
right move after C118 was to grep for the other setters, and the reason
it did not happen is that the correction read as *finished*.

So, the sweep that should have run then, run now — every `Game::set_*` against the original's
control for it:

| ours | the original | recomputes? | state |
|---|---|---|---|
| `set_ration_split` | `Ration_SetSplit` | food pass, search, allocate ×2, repaint | fixed |
| `set_tax_rate` | `Tax_IncreaseCounty` | `Tax_RecomputePreview`, repaint | fixed here |
| `set_ration` | `Ration_IncreaseCounty` (`0x0043A23F`) | `Ration_Apply`, `County_RefreshEstimates`, repaint — **once each, not twice** | fixed, and found by this table |
| `set_industry_share` | `FUN_00439122` | allocate ×2 — already done | correct |
| `toggle_industry` | `Industry_ToggleFromMap` | allocate ×2 — already done | correct |

**`set_ration` was the row that paid for the table.** It was filed *open* rather than
*believed fine* — an unread member of an enumerated class is a known unknown, and this project
has repeatedly been bitten by the other kind — and reading it the next morning took ten
minutes and found the same defect a third time. Nobody reported it; there is no player
sentence for this one, because the enumeration got there first. That is the whole argument for
enumerating: **the third instance was the cheapest to find and would have been the most
expensive to have shipped**, since by then the pattern would have looked like a fact about our
architecture rather than three copies of one omission.

Its one asymmetry is kept: the level change runs `Ration_Apply` and
`County_RefreshEstimates` **once each**, where `Ration_SetSplit` runs them twice. That is the
original's, and the reason is legible — the split's search can leave the county's labour
describing a split it walked away from, and a level change cannot.

**One half of the report is not a defect and is now asserted so.** `taxHapOther` is
`g_taxHappinessOther[rate]` and that table is **flat zero from 0 to 19**. Over the range a
player actually uses, the *Other counties* line does not move and the panel is right. C26
recorded the flatness; what it did not record is that this makes the line *look* identical to
the genuinely-stuck one beside it, which is why one sentence reported both.
`the_empire_tax_happiness_term_is_flat_until_the_rate_reaches_twenty` pins it so nobody
"fixes" it, and `docs/rules.md` tells a player why the two lines behave differently.

**And a question `docs/kingdom.md` §1.3 asked and gave up on, answered in passing.** It lists
`taxShown` and `taxCollected` together and says it does not know how the two ever differ.
`Tax_RecomputePreview` has **no suppression test**; `Tax_Collect` zeroes the base when the
county's tax is suppressed. That is the whole of it: a suppressed county goes on telling the
player what his people *would* pay while the treasury banks nothing. `[D]`.

**What was checked and is not wrong.** `Panel_Tax` draws with `Ui_DrawNumber` and
`Ui_DrawCount`, not `Ui_DrawNumberRight`, so the centring correction does not reach this
panel. Eighteen call sites elsewhere remain unaudited; that is a separate sweep and this is
not part of it.

**The trap that was watched for and is not present.** The ration path has `ration::preview`
and `ration::apply` — same name as the original's single `Ration_Apply`, opposite behaviour on
the store — and reaching for the wrong one would have had a drag eat the county's herd a
hundred times. The tax path has no such pair: `recompute_preview` computes and `collect`
banks, the names say which, and only `collect` credits a realm. Recorded because *looking and
finding nothing* is the half of a check that usually goes unwritten.

**C126 — The narrator is 84 % of the game's audio, and one trigger reaches all of him.**

A player, on being asked what he was missing: *"that guy's voice acting is half the
personality of the game."* Measured against his install, he understates it. **646 of the
771 shipped `.wav` files are somebody speaking** — 449 lord takes and 197 system clips —
against 10 music tracks and roughly 70 effects. The voice is not a feature of this game's
audio. It is the audio.

We now reach **543** of them, from 0. The change is small and the number is large for one
reason worth generalising: **the voice hangs off a single trigger, and the trigger is a
table lookup rather than a constant.** `Msg_PlayVoice` (`0x004B35C1`) maps `(group,
variant)` to a filename through four tables; every other sound primitive in the binary is
called with a literal or a slot number. So sixteen of the 134 trigger sites carry 543 of
the 771 files, and the other 118 carry 12.

**That is a criticism of every 1:1 count this project keeps.** Input arms, draw calls and
sound triggers all weight their rows equally, because equality inside a list is what makes
a denominator meaningful. A player weights them by what he notices, and the two orderings
are not close. `docs/audio-triggers.md` now carries a second column saying what each row
*carries*; it cost one column and it changed the work order. The count stays the
denominator — it is still the only thing that cannot be argued with — but it should not be
the only number quoted.

**The mechanism, which is the part that would have been guessed wrong.** `Msg_DrawWindow`
(`0x0047309E`) is 10,915 bytes and is not a painter: it dismisses, enqueues, sets its own
timer and plays its own sound from inside the draw. There is no call site to put a voice
beside. All sixteen `Msg_PlayVoice` calls are guarded by `g_messageTimer == <constant>`,
and the timer counts **down** from 2000 at one per tick, so the trigger is a *countdown
reaching a value*. Five constants, and they are one rule and a delay:

* `0x7C6` is 1990 against a start of 2000; `0x5A` is 90 against the tip's clamped 100.
  **Both are ten ticks after the window opened** — the tip needed a constant of its own
  because its timer starts differently, not because its rule differs.
* `0x776` (90 ticks), `0x76C` (100) and `0x708` (200) belong to exactly the categories that
  play a **fanfare** on the opening frame. The voice waits for the trumpet rather than
  talking over it, and the longest wait is the one that also plays a lord's sting at 90.

Equality rather than a threshold is what the port uses too, and it is the better shape
here: the timer decrements by one per tick, so each value occurs once per window, a `==`
fires exactly once, and there is no memo to keep and nothing to reset when a window is
dismissed early.

**Two artefacts said this was already recorded and neither was.**
`crates/l2-game/src/screens/message/mod.rs` lists the five constants and says they are
*"recorded in `crate::message`"*. They had never been written there — a citation that does
not resolve, which is a rule with no way in wearing a doc comment, and it survived because
the sentence reads like a hand-off. And **which category takes which constant** was not
recorded anywhere, which is the only half a caller actually needs. Both are fixed at
`audio::voice_tick`.

**Three corrections fell out of reading the function.**

* `names::system_voice` accepted `200 ..= 299` and `g_msgVoice200` is 85 entries,
  `200 ..= 284`. Fifteen invented groups. `docs/symbols.md` was right; the install settles
  it independently, since the highest `S2xx` file that ships is `S284_02.wav`.
* **The narrator reads a notice as a *chain*.** `FUN_004B3ACD(group)` walks a five-wide
  table at `0x004E1E40` and plays `S201_02.wav + (n − 1) × 0x10` one clip at a time as each
  finishes, gated on `Sound_OneShotBusy()` and a 1,000 ms gap. That is why `S010_13.wav`
  exists. We play `_01` and stop, and that is now written down as a gap rather than left to
  look like completeness.
* The first enumeration of sound trigger sites counted 121 and missed `FUN_004262cf`
  entirely — a 28-byte forwarder onto `Sound_PlaySlot` with 13 callers of its own, all
  battlefield sounds. A wrapper is what a single-pass grep loses.

**And one thing that worked.** `audio::before_the_campaign` is exhaustive over `ScreenId`
with no `_` arm, so that adding a screen cannot compile until somebody says whether music
plays behind it. The message window was the first screen added after it landed, and the
branch that added `ScreenId::Message` had to answer — and left a comment saying why a
message never changes the music. That is the *"make the mistake unrepresentable"* pattern
paying out on its first real encounter, in a place where the failure would otherwise have
been silent for weeks.

**C127 — every number in the game reserves a leading column, and dropping it put
three sidebar figures four pixels left.**

> *"Happiness # and population # in the sidebar are slightly left of where they should be —
> not sure if we've compared that to the draw in the original or what makes it off."*

`Ui_NumberToBuffer(value, 1, 0)` writes the digits from index **1**, leaving index 0 for a
sign, and `Ui_DrawNumber` fills it from its `lead` argument before drawing the whole buffer at
`x`. So the string at `0x1FC` is `" 435 "` and the **digits** start at `0x1FC + 4`. We drew the
bare digits at `0x1FC`.

**The column is deliberate and the binary says so 62 times.** Across `Ui_DrawNumber`'s 190 call
sites (191 as first written, which counted the definition line; C163) the lead is `' '` 115 times, **`'@'` 62 times**, and `'+'` and `'-'` once each; never
`'\0'`, which the function treats as *terminate immediately*. `'@'` is a glyph with no picture —
an invisible sign column that still holds its place — and asking for one 62 times is only
meaningful if numbers are meant to align on it. `crate::shell::font::SPACE_ADVANCE`'s doc
comment had already said exactly that; the call sites simply did not use it.

**Two things worth more than the four pixels.**

**One — the report contained its own discriminating test, and the obvious cause was wrong.**
`Ui_DrawNumberRight` had just been found to *centre* rather than right-align, which fitted the
symptom and was the first thing to check. It is not the cause: right-anchoring would displace a
two-digit happiness *further* than a three-digit population, and a lead displaces both by the
same four pixels whatever the value. These two calls are `Ui_DrawNumber`, which has no
anchoring argument at all. **When two causes fit a symptom, look for the one that predicts a
different *pattern* rather than the one that predicts the same sign of error.**

**Two — this is the draw-call inventory's `arms.json` moment.** All three figures sit inside a
row `docs/draws-map.md` scored **18 of 18 reproduced**, because `reproduced` means *we make a
corresponding draw* and never meant *where the original puts it*. That is precisely the gap the
input inventory has between *the arm exists* and *the arm is the right gesture*, and it wants
the same third verdict: `reproduced` / `placed` / `absent`. **Until that pass runs, 59 of 121 is
an upper bound on fidelity and a fair count of coverage, and the two must not be quoted as one
number.**

The measured sample, reported as one sample because extrapolating it would be the same sin:
**of the eighteen draws read back against their call sites, fifteen were placed and three were
displaced.** Not zero. And nothing but a person reading was ever going to find it — all three
passed every test in the tree, and **two of those tests asserted the wrong coordinate while
correctly quoting the call site it came from**, which is the sharpest form of the hazard:
*the call site's `x` is not the picture's `x`.*

**C128 — four causes fitted, the binary picked one, and a name in our own
records file had generated a second.**

> *"I right now have −11 cattle. If I move it so the people are eating cattle, it still says
> −11 cattle in the sidebar."*

Four candidates were separable and all four were put to the binary rather than to our code.

**1. Does the figure exclude slaughter? No — and the game's own labels settle it.**
`Herd_LabourEstimate`'s tail writes `herdOverallChange = (births − deaths) − herdEaten`.
`Panel_JobCattle` (`0x00413B30`) draws **three** lines out of `L2.eng` group 77:

| label | index | value |
|---|---:|---|
| *"Change due to farming"* | 7 | `birthsExpected − deathsExpected`, **computed inline and never stored** |
| *"Change due to eating"* | 27 | `−herdEaten` |
| *"Overall change"* | 28 | **this field** |

**`docs/records.json` named `+0x258` `herdChangeFromFarming` and cited index 7.** It is index
28. Renamed `herdOverallChange`, 303 record fields before and after.

That wrong name is not a footnote: **it is what made "the delta excludes slaughter" the leading
hypothesis**, in a brief written by someone who had read the file. Third time in two days that a
document acted as an *input to reasoning* rather than a record of it — after `maps-layers.md`'s
dead variant produced the static wheat and `symbols.json`'s "right-aligned" produced a
misplaced number. The pattern is worth stating once: **a wrong name in a data file is repeated
by everyone downstream and interrogated by no one**, because a name is not a claim anybody
thinks to check.

**2. Is it recomputed when the split changes? No, and that is the bug.** `Herd_LabourEstimate`
is one function — a search loop that fills the cattle ceiling, then the tail — and the original
calls it from **both** `Herd_SeasonTick`'s last line and `County_RefreshEstimates`. We had the
loop in `field::refresh_estimates` and the tail in `land::herd_season_tick` alone, so the
forecast moved once a season and no control could move it. `herd_preview` now runs in
`refresh_estimates` beside the estimate, exactly as `grain_preview` does.

**This is the same split, in the same file, for the third time in one evening** — grain's
forecast, the cattle forecast, and (harmlessly, so far) `Herd_UpdateCrowding` missing from the
middle of `Kingdom::refresh_estimates`'s doubled round, which `field.rs`'s own module docs
describe correctly two hundred lines above the code that omits it. **The loop is the part that
looks like the function and the tail is the part the interface reads.**

**3. Are our births wrong? No.** `herd_growth` matches `Herd_BirthsAndDeaths` constant for
constant: bands `(10, 1, 1400) (20, 3, 900) (30, 5, 500) (40, 7, 200)`, staffing
`PctOf(labour, herd*3)` capped at 200, understaffing `(100 − staffing) / 3` **added to the
death rate**, the small-herd bonus `+10000 / +5000 / +2000` below 5 / 10 / 25 head and gated on
full staffing, and the season multipliers.

**One correction to the numbers quoted at me, because it changes what is plausible:** at low
crowding deaths are **1 % of the herd, not 0.01 %** — the rate is per-ten-thousand and is
applied to `herd × 100`, not to `herd`. Births at low crowding and full staffing are 14 %.

**4. Is a −11 at low crowding representable? Yes, two ways, and neither is a bug.**

* **Slaughter.** At low crowding and full staffing the natural net is `+13 %`, so a herd of ~100
  with ~24 head eaten gives −11 exactly.
* **Understaffing, which is invisible to crowding.** Crowding is `herd / fieldsCattle`;
  staffing is `labour / (herd × 3)`. **A large pasture with few milkmaids reads *low crowding*
  and is *badly understaffed* at the same time** — the two axes are independent, and at zero
  staffing the death rate is `1 + 33 = 34`, i.e. **34 % of the herd**, with births at zero
  because the small-herd bonus needs full staffing. Double-digit losses in the best crowding
  band are the rules working.

**And one thing the reports do not agree about.** *"Only getting 1 cow"* with *"lots of
milkmaids"* is inconsistent with *low crowding*: at low crowding and full staffing births are
14 % and a herd small enough to yield 1 would collect the small-herd bonus and yield 3 or 4.
Births of exactly 1 fits **band 4** (rate 200, so 1 calf at 50 … 99 head), the worst band.
Two anecdotes from possibly different counties should not be fused into one model — so the
question to put back is *which county, and which crowding line did the panel show*, rather than
a fifth candidate.

**`docs/rules.md` owes a line either way**, because *"Cattle, and change next season"* invites
the whole-change reading and the whole change is what it is — while the panel behind it splits
that into three, and only the third matches the sidebar.

**C129 — the third unwritten tail in one evening, and the three of them were
one fix rather than three.**

> *"The figure is missing in the sidebar — it draws the serf reclaiming, but not the +1 I'm
> used to."*

`Field_ReclaimEstimate` (`0x0044C278`) is a work-outstanding loop that fills the reclamation
labour ceiling, **plus a tail** that simulates the coming season: it hands `labour[2].workers`
out from the nearest-to-finished field, wrapping the twenty slots, 200 units per field, and
counts each field that crosses 800 into `+0x20C`; then it divides the lead field's remaining
work by the **full** staffing, rounded up, into `+0x214`. `reclaim_labour_estimate` ported the
loop and stopped.

**So the "+1" is a count of fields that will be *finished* next season** — fields, not units of
work, which a small integer could equally have been. And it is a simulation rather than a
division for one specific reason: **a field that finishes hands its surplus to the next**, so a
big enough gang completes two in a season, which is the only way the figure ever exceeds 1.

**The generalisation is the valuable part, and it changes the shape of the remaining work.**
Cattle, grain and reclamation were **the same defect three times**: three estimate passes that
`County_RefreshEstimates` calls, each a search loop followed by a tail, each ported as far as
the loop. One fix repeated, not three investigations — and the fourth instance of the same
split, `Herd_UpdateCrowding` missing from the middle of `Kingdom::refresh_estimates`'s doubled
round, is sitting there harmlessly today.

> **When a function is a loop followed by a tail, the loop is the part that looks like the
> function and the tail is the part the interface reads.** A port that stops at the loop
> compiles, passes, and is invisible until somebody looks at the screen.

**The four industry rows are *not* the same fix**, and this is the thing to write down so
nobody batches them in. Each reads an `i32` at the head of an `Industry` record, and the rows
for stone, wood, iron and weapons read `industry[2]`, `industry[4]`, `industry[1]` and
`industry[3]` — **each the record above the commodity its own row draws, and the wood row's
`0x2F0` one whole record past the end of a four-record array.** Either the original is off by
one in all four or `docs/records.json`'s `Industry` base is wrong; nothing settles it. Four
confidently wrong numbers on screen would be worse than four blanks, so they stay blank and the
record layout is the prerequisite.

**C133 — we read these panels' numbers out of the binary and wrote their
words ourselves, and the words are where the game explains itself.**

A player: *"Also sorely missing: 'All your people are fed by dairy.'"*

**That string does not exist.** Every one of `L2.eng`'s 317 groups was searched for *dairy*,
*fed by* and *all your people*: the hits are group 8's *"Dairy maid"*, three event texts, one
tip, and **group 62** — *"No dairy produce"*, *"Dairy produce feeds"*, *"RATIONS MET."* —
which is the ration screen `docs/rules.md` already records as **cut**, with a food-priority
mechanic the shipped game does not have. So this is the third remembered detail from him
tonight that does not survive checking, and the third time checking was cheap. He is right
about the *behaviour* every time and the discipline holds: **a memory that fits is not
evidence.**

**But the report was still right about the panel**, which is why this entry exists rather than
a one-line reply. `Panel_Ration` (`0x00411B72`) is the **only consumer of group 87 in the whole
binary** — enumerated, not assumed — and it draws seven of that group's twelve strings. Our
panel drew **none of them**. Its whole vocabulary was hard-coded in our own words:

```rust
mod g87 { pub const TITLE: &str = "RATION"; pub const WANTED: &str = "WANTED:"; … }
```

and so is the tax panel's, the population panel's and the happiness panel's. **The numbers
were treated as the mechanism and the text as a skin over it**, and that is exactly backwards
for a game whose panels explain their own rules in words. It is a habit rather than an
oversight, and it is the honest answer to the player's standing question *"have we compared
our functionality to the binary?"*: for these panels, we compared the arithmetic and not the
sentences.

> **A screen's strings are part of its specification, not a skin over it.** A group with one
> consumer *is* that screen's vocabulary, and reading the painter without reading the group is
> reading half the function.

**The count, the way the draw audits give it.** `Panel_Ration` makes **26** content draws — 24
unconditional and 2 more when *Armies eat* is on. Before this branch we made **12** of them.
Now **18**, and the six added are the `Misc_cty` frames that say what each column is; without
them the Fed and Eaten rows are unlabelled numbers, which is most of what *"no information
about feeding peasants is available"* actually meant. **Still missing: the two *Armies eat*
draws** (`+0x19C + +0x198` and 87/8, *"men foraging in the county."*), which need a field pair
we do not carry.

**And five of group 87's twelve strings are drawn by nothing at all** — 6 and 7, both
*"Feeds"*, and 9, 10, 11: *"growing"*, *"harvested"*, *"planted"*. Same shape as
`docs/bugs.md` B82 and B83, established the same way, and filed there.

**What this does not change.** `docs/rules.md`'s caveat — that a player cannot tell his county
is fed entirely on dairy except by reading the Fed row — **stands**, because the panel says it
with a *number* and not a sentence. That number is the Fed row's third figure,
`herd × dairyPerHead`, which C120 added an hour earlier: when it equals the
population, all your people are fed by dairy. So the player was asking for a readout that does
exist, in the form the game actually uses, and which we had just started drawing. The two
findings are one condition with two readouts — and wiring them together is what makes the
panel able to answer the question that started this whole thread.

## Open questions

- **`County.purse` on an unowned county has never been non-zero in any game we can drive.**
  Not in a hundred turns of England, not in a hundred of a fourteen-county empire, not on
  any of the forty-four shipped maps. It needs the save `docs/oracle-requests.md` §6 asks
  for, and it is the longest-outstanding oracle request in the project.
- **Bankruptcy has never fired.** `Realm::bankrupt_stage` reached 0 — not 1 — in every run
  above. The AI lords are handed free gold every turn and never overspend it, and an
  unplayed human raises no army, so nothing we can drive ourselves ever misses a wage.
  Six of the ladder's messages are therefore unreachable code by construction rather than by
  defect. `docs/oracle-requests.md` §3.
- **The empire tax term is a human-only mechanic in practice.** The highest tax rate any AI
  lord set in a hundred turns of England is **12**, and `TAX_HAPPINESS_OTHER` is flat zero
  below 20. So the whole table above its first row can only be reached by a person, which
  makes `docs/oracle-requests.md` §1 the only route to evidence about it — a played game of
  ours cannot generate one however long it runs.
- **The difficulty curve 116/108/100/92/84 rests on the decompilation alone.** Making the
  shipped `TROOPS*.ENG` an oracle for it was tried and does not work: the non-Normal rows
  are hand-authored leftovers (402 of 3,080 populated in `TROOPS.ENG`, ratios running 1.20
  to 2.00 with 116 % nowhere among them) which the engine overwrites. `docs/formats/eng.md`
  §3.2 said those rows were "all zeros" and that is corrected there. The percentages are
  immediates in the caller of `FUN_00404D6B` and would need `initconsts.ps1`'s technique to
  recover.
- ~~**The labour allocator never reruns.**~~ **Closed.** It is
  `Pass::LabourAllocate` and `Pass::LabourAllocateAgain` now, behind the six estimate tail
  calls it needed; `sum(labour) == population` holds for all fourteen counties of the England
  position for ten seasons, and `ten_more_seasons_...` asserts that instead of the freeze.
  The castle ceiling's materials gate was the last piece still inferred and it is closed —
  see C63.
- ~~**The castle's materials are debited up front, and the original delivers them over
  time.**~~ **Closed, and it was a defect rather than a simplification.** The six words at
  county `+0x1CC … +0x1E0` are on `County` now, `Castle_DeliverMaterials` (`0x00450CCD`)
  carts them in season by season, and `Castle_BuildEstimate`'s gate shuts. C63.
- ~~`WEATHER_JITTER_BOUND` in `crates/l2-kingdom` is **invented**.~~ **Closed, and it was
  closed twice before anyone noticed** — see C91. `Rand_Advance`
  (`0x00404A46`) publishes `g_rand7B = g_randStateB & 0x7F` and `Weather_UpdateAll` divides
  it by 8, so the draw is 0…127 and the jitter 0…15. The constant is 128 and is right. What
  *was* still open in the same paragraph, and is now closed too, is `localModifier` —
  `FUN_00449D6E`, `docs/kingdom.md` §7.3.
- The four map planes whose meaning is inferred rather than proven (graphics bank,
  descriptor index, multi-tile object part), and the exact tile → lattice mapping,
  whose best affine fit reaches only 72%.
- 23 files that use supported encodings but fail the end-offset invariant, pinned in
  `KNOWN_FAILING`.
- ~~`Font_c2.pl8` declares RLE but its frames occupy exactly `width × height`.~~
  **Closed**, and it had been closed for a long time: `docs/formats/pl8-failures.md` §5
  settles it, `docs/audit.md` F21 flagged this very bullet as stale, and nobody struck it.
  Leaving it here is not harmless — `crates/l2-view/src/text.rs` cited it as the reason the
  interface drew its own letters, and a third of our screen modules were written in a 5 × 7
  debug font on the strength of that. C107.
- `Title.pl8` decodes with correct geometry but no shipped palette colours it.
- The type-4 apex pair, where the stored data and the shipped blitter disagree.
- PL8 header fields at 0x04, 0x06, 0x07.

**C122 — The message queue cannot be simulation state, and the binary is
what says so.**

`docs/netcode.md` asks every new piece of state which side of the lockstep line it is on, and
a message *queue* looks like the simulation's: the rules fill it, it is ordered, and it
outlives a frame. It is not, and the argument is one line of `Msg_Enqueue` (`0x00472BC5`):

```c
enqueue = (to == 0) || (to == g_localPlayer);
```

All three of that function's `isHuman` branches compute that same predicate before the record
is copied into the ring. **A letter addressed to realm 3 is never put in realm 1's ring at
all**, so two peers of one game hold different rings by construction — not by drift, not by
timing, but because the filter reads `g_localPlayer`. A ring inside
`Canonical::hash_of(kingdom)` would desync every network game on the first letter an AI wrote
to somebody.

So `l2_kingdom` keeps *producing* `diplomacy::Letter` values, which are identical on every
peer, and `Game::messages` — beside the levy and the live battle — is where one peer's copy
of them lands. It is in the **save** (`l2_game::save`, which is per-peer) and out of the
**digest** (`l2_kingdom`, which is not), and those are different files for exactly this
reason.

The general shape is worth keeping: **the question is not "is this state durable" but "would
two peers compute it identically"**, and a filter on `g_localPlayer` answers it before any
reasoning about what the data means.

**C113 — A field that was always empty stopped being always empty, and
the save format had a note saying so.**

`l2_game::save` version 2 wrote the ending messages as a list of their own, under the comment
*"The queue is empty at every point a person can save — `turn::end_turn` settles it — but it
is written anyway."* The comment was true and the reason it was true was that **nothing
displayed the messages**: `Campaign::settle` ran the whole queue instantly at the end of the
turn, with no window and no click.

Building `Msg_DrawWindow` made it false. Endings are now pulled off the ring one at a time and
settled by being dismissed, so a person really can save on the campaign map with three
obituaries queued behind the one on screen — and a save that dropped them is a save that can
never be won. Version 4 stores the whole ring and the record on screen with its timer.

Two things to carry:

* **A "this is always empty" note is a claim about the rest of the system**, and it goes stale
  when the rest of the system changes rather than when the file does. The note was correct, was
  written by someone careful, and named the exact reason it was correct — which is what made
  it possible to notice that the reason had gone.
* The field was written anyway *because* a silently dropped field is a field somebody loses a
  game to. That instinct was right and cost eleven bytes.

**C114 — An arm filed as `missing` cannot run, and two enumerations from
different directions are what found it.**

`docs/arms.json` carried `0x0042FF10/map-message-scroll-dismiss` as **missing**: guard 7 of
`Screen_FrameInput`'s screen-`0x00` arm, *"a right release with a message scroll up dismisses
it and swallows the click"*. It is unreachable. `Screen_FrameInput`'s ladder is

```c
iVar2 = Msg_HandleInput();                       /* 0x0047685D */
if ((iVar2 == 0) && (Screen_HandleInput() == 0)) { …the fifty arms, guard 7 among them… }
```

and `Msg_HandleInput` returns 1 for exactly `g_messageGroup != 0 && g_mouseRightReleased != 0`
— which is guard 7's own condition, tested earlier, with the same `Msg_Dismiss` behind it. So
reaching guard 7 requires the negation of its own predicate. Neither global can move in
between: `g_messageGroup` is written only by `Msg_Pump` (one caller, `Battle_Frame`) and
`Msg_Dismiss`, and `g_mouseRightReleased` only by the per-frame sampler `FUN_004B191E`.

Nothing is lost — it is a duplicate of an arm that already ran — and nothing should be built
for it. It is filed `dead` now.

**What generalises is how it was found**, and it is the same method as the `0x28` battlefield
screen: the arm inventory was built by reading each screen's handlers, and this one was
found by reading the *message* system's handlers instead and noticing that the two lists
overlapped. **One enumeration is a claim; two from different directions is evidence** — and
the direction that finds a dead arm is never the direction the arm is filed under.

**C130 — The picker worked, and every step after the click was
missing.**

A player: *"I picked a colour and it didn't get honoured once the game opened."*

Setup page 4 drew five shields, hit-tested them, highlighted the one you clicked and stored it
in `SetupScreen::shield`. **Nothing read that field.** `l2_scenario::newgame::assign_lords`
took the slot and the lord count and computed the colour as `let shield = realm`, and
`crate::scenario::new_game` then wrote `g_realm_colour` from the realm id it had just been
given back. So the choice reached a field, was painted, and stopped.

The line had a doc comment above it. It said:

> *"the colour slot is the realm id, because `Game_SetupRealms` seeds `shieldIndex = i` and
> only a custom game's colour picker permutes it."*

That sentence is **a default written up as a mechanism**, and it is the whole of why this
survived. The seed is real — `FUN_0049C995` does set `shieldIndex = i` for realms 1 … 5 — and
the conclusion drawn from it is false twice over: `Realms_AssignLords` overwrites the seed for
every AI on every run, and "only a custom game's colour picker permutes it, which this build
has no screen for" was describing a screen that was on the title menu two clicks away.

An earlier agent found the wrong reading and **corrected the comment without closing the
hole**, leaving `// the default arrangement only — see this function's note` above the line and
a paragraph explaining that the gap was *"latent rather than live: `NewGame` has no shield
field at all, so nothing can yet pick a colour to break it."* Read from the world builder that
is true. Read from the screen it is not, and the screen is where the player was. That paragraph
was propagated verbatim into `docs/rules.md` §7a and `docs/mechanics.md`, so three documents
agreed that nothing could ask for a colour while the thing asking was on screen.

> **A gap called *latent* is a claim about every caller, and it is usually made by reading
> only the callee.**

That is the sibling of *a correct explanation sitting directly above the omission it
describes* (`docs/agents.md`): both are prose that is accurate about the function in front of
you and wrong about the system. The difference worth noting is the direction of the error.
That entry is about knowing why a pass exists and not carrying what it writes — a producer
read from the producer's end. This one is about knowing exactly what a value does and not
asking **who supplies it**. Same asymmetry, other end.

**What actually closed it**, and none of it was hard:

* `NewGame::shield`, carried from the screen through `crate::scenario::new_game` beside the
  seed and the head count — *not* on `setup::Settings`, because `Campaign_LoadEntry` rewrites
  all twelve of those from the campaign row and would have silently wiped the colour on the
  one route into a game that does not press the custom page's *Start*. There is a test for
  exactly that route, and it is the only one that fails if the field is moved.
* `assign_lords` written as the real walk, returning shields **and** lords in one struct so a
  caller cannot take the lord without the colour it was chosen from.
* Four tests that click a shield. **Nothing had ever clicked one.** Page 4 was reachable —
  three campaign tests press its *Continue* — and the five hotspots beside that button had a
  painter, a hit test and no test at all, which is `docs/agents.md`'s *"a field is only tested
  if something a test reads was written by something the game runs"* with the writer present
  and the reader absent.

And one measurement worth keeping, because it is the strongest evidence the walk is right and
it is not one of the new tests: `crates/l2-scenario/tests/newgame/main.rs` builds England from
`L2_maps.dat` and from `england-turn1.sav` and now diffs the **shields and the lords** as well
as the land. That is `Realms_AssignLords` checked against a game the original program set up,
rather than against our own reading of the same two tables. It can only confirm the default
row — every `.sav` this project keeps has the human on shield 1 or 5 — and it is the only row
any file on this machine can confirm.

**C131 — We reproduce *which* gestures a screen answers and not *what kind*
each one is, and 151-of-211 could not see the difference.**

A player reported three things in one breath — the yes/no gauntlets fire instantly where
the game waited and depressed visibly, and holding a spinner does not accelerate — and
every arm he named was on file as `reproduced`. It was not three bugs. `docs/arms.json`
had 211 records whose entire vocabulary was *does this arm exist*, and no field for
press-versus-release, auto-repeat, or a pressed frame.

**The original has one answer and it is a byte.** Two hit-testers — `Widget_Test`
(`0x0040DA1E`) and `Hotspot_Test` (`0x0040E3EE`) — walk arrays of 24-byte records and read
a **kind** at `+0x0F`. Five kinds: hotspot 1 press, hotspot 2 press-then-every-320 ms,
hotspot 3 **release**, widget 4 press-with-accelerating-repeat, widget 5
**press-now-act-in-twenty-frames**. `docs/input.md` is the whole model. Three things fall
out of it:

* **One mechanism serves every spinner in the game.** Armoury, supplies, divide, gift,
  tax, rations, castle, siege, save/load scroll — all `Widget_Test` kind 4, one 30 ms
  clock and one hand-authored 48-byte ramp at `0x004D2748`. There is no second
  implementation to find.
* **The gauntlet is kind 5**, and its twenty-frame delay with the button visibly down is
  what reads as *"the game waited on mouse-up"*. It is not a release at all.
* **`Ui_OkButtonClicked` (`0x0040E7E4`) genuinely is a release**, on all twenty-six of
  `Screen_FrameInput`'s calls, and all four of ours answered on the press.

**The schema change, and why it is not a second taxonomy.** `gesture` already existed and
had drifted into three different things: a kind (`left-press`), a *position in a table*
(`button-0` … `button-5`, fourteen records), and not-a-gesture (`draw`, `timer`). It is
now a **closed vocabulary of the original's own kinds**, the marker in the code carries
it, and the check is set equality on **(id, gesture) pairs** — so an arm answered with the
wrong kind stops counting as reproduced.

**The half that matters is the third check.** The first two compare two artefacts one
person maintains in one sitting, which `docs/agents.md` names as the pattern that lies. The
third reads the **kind byte out of the player's own `Lords2.exe`** and classifies 39
records from it. It found three wrong the day it was written, and it is install-gated, so
it is silent — not green — where it cannot see. Its blind spot is arms dispatched from
`Screen_FrameInput`'s ladder rather than from a table, and **that is exactly where all four
wrong `Ui_OkButtonClicked` arms were.**

**C132 — A removal recorded in the input inventory left its other half in the
painter, and the inventory is keyed on input.**

The campaign map's county-selection arm was removed as an invention, correctly, and
recorded. Its **visual** half — the yellow outline round the selected county — stayed, and
a player reported it four merges later: *"still a weird yellow outline around the county
that is selected on the real map."*

Nobody was careless. `screens/map/mod.rs` carried the comment *"Ours: the selected county
outlined on the shape the player can see. The original has no such outline"*, accurately,
directly above the draw call, and the module header listed it under *"ours, and it should
look it."* This is the shape `docs/agents.md` records as *a correct explanation sitting
directly above the omission it describes*, and the specific mechanism is worth adding to
that list: **`docs/arms.json` is keyed on the input ladder, so an invention whose surviving
half is a *draw* is outside the set it is exhaustive over.** The removal was recorded in the
one instrument that could not see what was left.

There is now an `ours/map-selected-county-outline` record with gesture `draw` and
`removed: true`, and the assertion that could not exist while the outline did:
`the_selection_is_not_drawn_on_the_map` requires the whole 480 × 480 map area to be
**byte-identical** under two different selections — a stronger claim than *the outline is
gone*, because any future selection paint fails it. The two counties it compares are
derived rather than named, because the field markers under `brush` are drawn for the
selected county when the player owns it and are the visible half of a *different*
invention that is deliberately kept.

**C134 — Half of `Unit_StepOnce` was missing, and the tests that
noticed were read as fixtures.**

A player, on build `3F9C11E`: *"The merchants don't move right when you click End Turn, and
then… move insanely fast."* Both halves are one number. Measured through the real screen
machine on the England fixture, one `Machine::update` a frame: the turn was **47 frames**,
merchants stood still for 34 of them and then entered a tile on every one of frames 35…45.

**The driver was never at fault.** Exactly one `Turn_Tick` runs per frame at every point of
a turn; there is no accumulator, no deferral and no flush anywhere between `winit` and
`advance`, and `tests/pacing.rs`'s `a_frame_of_a_turn_is_exactly_one_turn_tick` passes both
before and after the fix. The deferred-then-flushed theory was ruled out by measurement
rather than by argument.

What was missing is the other arm of `Unit_StepOnce` (`0x0046634D`). It has two, picked by a
latch at `+0x14B` bit 0, and we had only the one that enters a tile:

```c
cVar1 = onRoad ? 0 : 3;
if (cVar1 < ++field_0x14a) {
    field_0x14a = 0;
    field_0x149 += (g_multiplayer == 0) ? 2 : 4;
    if (field_0x149 >= 0x10) { field_0x14b |= 1; field_0x149 = 0; return 2; }
}
return 1;                       /* still crossing: no tile is entered */
```

Sixteen in twos is eight admissions a tile; a road admits every tick and open ground one in
four. **8 ticks a road tile, 32 an open one**, single player. Ours entered one a tick — 6×
and 24× too fast. `[V]`

**The tick rate was never the problem, and it is worth writing down because the obvious fix
was to change it.** The frame loop at `0x004B99C0` runs `Turn_Tick(); Units_Tick();`
`local_c` times, and `local_c` comes from `FUN_004BB978`, `Map_ScrollThrottle`'s twin: one
tick when elapsed >= `((100 - g_optGameSpeed) / 10) * 10 + 2` ms against a `timeGetTime`
stamp, remainder discarded. The shipped default is `g_optGameSpeed = 90` (`0x004AE310`
writes `0x5A`), so **12 ms** against our 16. Ours sits just inside it. Only the
ticks-per-tile were wrong.

### The half of the fix that was missing, and the tests that said so

The branch that found all of the above left **22 tests red** and reported *"8 in
`military.rs`, and nothing else"*. Two separate things had gone wrong, and they are the
reason this entry is here rather than in a commit message.

**One: `cargo test --workspace` fail-fasts.** `long_game.rs` and `turn.rs` sort before
`military.rs` and never ran; the whole of `l2-kingdom` is a crate later and never ran
either. That is `docs/agents.md`'s *how to ablate wrongly*, item four — **read which tests
went red, not how many** — arriving in a handoff rather than in an ablation, where nothing
in the tree can catch it.

**Two, and the substantive one: `Unit_Spawn` (`0x0046E1B0`) ends `field_0x14b |= 1`.**
`Army_Split` (`0x00437FD7`) sets it again on the half it makes. **Every unit the original
creates starts at a tile edge**, so the first admitted tick of its life commits a tile
immediately and only the tiles after it cost the full crossing. `Unit::new` had
`at_tile_edge: false`, which parks every unit in the game for its first eight — or
thirty-two — ticks.

`Unit_Step` (`0x00465D28`) is where that is legible: its `while` loop does the budget test,
the waypoint advance and the tile entry **only** inside the latched arm, so a unit that
stopped for want of moves is standing on a tile edge by construction. That is also why
`l2-scenario`'s default for the three bytes it cannot yet import is the latch **set**.

**Fourteen of the twenty-two red tests were that one line.** All nine in `military.rs` — the
file the handoff said needed fixtures — and five of the driver's own unit tests, every one
of which ticks once and reads the result, which is exactly what the original does. The
`march()` helper the previous agent wrote, and reverted rather than half-apply, was the
right instinct applied to the wrong file: **`castles.rs` genuinely needed it and
`military.rs` never did.**

> **A fix that is half-implemented and a fixture that is staged wrong produce the same
> red.** The difference is visible only from the binary, and the handoff had already
> narrated it as the second.

### The three that were really about the tests, and the one asserting the defect

* **`a_unit_enters_one_tile_a_tick` asserted the defect** — in its name, its doc comment
  (*"fifteen points on a road is fifteen tiles, and it takes fifteen ticks"*) and its
  `assert_eq!`. It is now `a_unit_enters_one_tile_every_eight_ticks_on_a_road` and asserts
  the arrival **ticks** as well as the tiles: 1, 9, 17 … 113. The 8 is typed rather than
  computed from `SUBTILE_SPAN / SUBTILE_STEP_SOLO`, so ablating either constant cannot move
  the probe with it.
* **`the_wait_follows_the_units` was staged wrong** — `for _ in 0..10` against a three-tile
  march that now takes 17 ticks. A bigger fixed number would have been the same mistake
  again; it is a run-until with `assert_eq!(ticks, 17)`.
* **`an_army_ordered_through_the_game_actually_moves_when_the_turn_is_ended` was both**, and
  correcting it turned up a rule nobody had written down. `Units_ResetMoves` (`0x004651B9`)
  is phase 7 and its loop is unconditional — `moving = 0; movesUsed = 0` over all 150 slots
  — so **an unfinished march is dropped at the season boundary, not carried across it.**
  `[V]`. A fifteen-tile road march is 113 ticks and the phases are shorter than that, so
  the army stops part-way and the order is gone. That is not a defect: phase 4 has no clock
  but the turn timer, and the player watches his army walk and *then* presses End Turn.
  **It is the reason `march()`-before-`end_turn` is the correct fixture rather than a
  convenience** — a test that presses End Turn in the same breath as the order is a
  different scenario, not a shortcut.

### And a function that was implemented and never called

`tests/long_game.rs`'s twenty-turn invariant sweep went red on *"realm 5 is allied to 2,
which is out of play"* — on a trajectory the slower world produced and the faster one never
had. `Diplo_ReconcileAlliances` (`0x004A1847`) is what takes such a pairing down, it is
called from `Turn_Tick`'s phase 7 as the last work before `Turn_AdvancePhase`, and
`l2_kingdom::diplomacy::reconcile_alliances` **had no caller anywhere in the workspace.**
`Kingdom::reconcile_alliances` wrapped it and nothing called that either. It is now
`Pass::ReconcileAlliances`, appended to `SEASON_PIPELINE` — appended, so every existing pass
index is unmoved and `l2_game::save`, which writes a pass as its position in that array, is
unaffected.

That is *a producer that is complete and a consumer that is absent* with the missing
consumer being **the game itself**, and nothing in the tree could see it: the function has
unit tests, they pass, and they call it directly.

**The invariant was also stronger than the original.** `Diplo_ReconcileAlliances` `continue`s
on `strength == 0` before it looks at that realm's `ally` byte, so **a dead realm's `ally` is
stale by construction** — realm 2 dies pointing at realm 5, realm 5's own pairing is dropped
on the next pass, and realm 2 goes on naming 5 for ever. And the dead-partner test reads a
`handled` array the same ascending loop is filling, so it can only see indices *below* the
one being walked: an in-play realm allied to a **higher**-numbered dead realm keeps the
alliance. Both are the original's, both are reproduced, and the check now asserts what the
binary maintains rather than what an alliance ought to be.

### What is still open

* **`SUBTILE_STEP_NET`** — the multiplayer `+4` that makes a network game's units walk at
  twice the speed. Named in `tables.rs` rather than dropped. Nothing below `l2-game` knows
  whether the session is networked, and putting `g_multiplayer` into `Kingdom` would put a
  session property into the lockstep digest. Both peers take the same arm, so the value
  agrees where it matters; what is missing is a way to *select* it.
* **`l2-formats` does not read `+0x149 … +0x14B`** out of the original's save, so
  `l2-scenario` defaults them. Bounded and stated at the call site: the original writes its
  save from phase 7, after `Units_ResetMoves`, so nothing in a saved position is walking.
  `docs/agents.md` reserves that crate for the lead session.
* **The late-game evidence was gathered in a faster world than the game has.**
  `long_game.rs` now sees 30 battles instead of 65, no winner instead of a win on turn 212,
  and a first bankruptcy on turn 480 instead of 144 — the mechanism is interception, because
  an army sent at an enemy now spends most of a season walking and the enemy has moved.
  Mutiny and a tax rate >= 20 are reached at no horizon tried up to 1,200 turns; those two
  assertions were **removed, not stretched**, with the measurement written down where they
  were. They need a dealt board, not a longer run.
**C135 — `docs/draws-map.md` names three of the sidebar's industry painters in the wrong order, and the code that reads it would have drawn the wrong icons.**

The campaign-map audit's §2 listing has `FUN_00410502` as *strip row: stone*, `FUN_00410598`
as *wood* and `FUN_0041062E` as *iron*. All three are wrong, and the fourth and fifth
(`FUN_004106C4` weapons, `CountyStrip_DrawCastleIcon`) are right.

Two readings from different directions settle it, and neither is the listing's:

* **`CountyStrip_Draw`'s own dispatch.** `FUN_0040FEC1` fills the right-hand list with
  **labour slots** — 6 wood cutting, 4 iron mining, 5 stone quarrying, 7 blacksmith, 3 castle
  — and the walk is `if (slot == 4) FUN_00410502(); else if (slot == 5) FUN_00410598(); else
  if (slot == 6) FUN_0041062E();`. So `0x00410502` is **iron**, `0x00410598` is **stone** and
  `0x0041062E` is **wood**.
* **`Unit_TrampleTile` (`0x0046873F`).** Its four arms each touch three fields of one
  commodity, and the third is the forecast word the row draws: the iron arm zeroes
  `industry[1].disabledSeasons`, `industry[1].efficiency` and `*(int*)(industry + 2)` — and
  `*(int*)(industry + 2)` is what `FUN_00410502` passes to `Ui_DrawDelta`.

This is the shape `CLAUDE.md`'s table now warns about for `docs/formats/`, arriving in a
document that has no such warning on it: **a listing is an input to the code.** The three
rows were about to be drawn from it, and the visible result would have been an iron icon over
the stone row's number in a county that had all three — a defect no test in this workspace
could see, because nothing here knows what a quarry looks like.

The listing's *counts* are unaffected — 2, 2, 2, 3, 8, seventeen in all — so the audit's
headline number stands and only the three names move.

**C136 — the same tail, one function along: `Industry_LabourEstimate` writes four things and we carried none of them.**

C123 is `Grain_LabourEstimate` (`0x0044D374`): a search loop we ported faithfully and a tail
we stopped before, whose four writes are what the sidebar's grain row draws. **The industry
rows are the identical defect in the identical shape**, and it was found by asking what
`FUN_00410502`'s `Ui_DrawDelta` argument was rather than by looking for it.

`Industry_LabourEstimate` (`0x0044F318`) ends:

```c
iVar3 = Industry_EfficiencyRamp(county, industry, labour[slot].workers, base);
county.industry[industry].efficiency = (char)iVar3;                       /* still not ported */
made = Pct(labour[slot].workers / divisor, local_28);
if (made > limit) made = limit;
county[0x2A8 + industry*0x18] = made;                                     /* now ported */
if (industry == 2) { county.field_0x280 = weaponCost[type].wood * made;   /* not ported */
                     county.field_0x284 = weaponCost[type].iron * made; }
```

**The forecast's offset is the interesting part.** It is not `+0x2A0 + c*0x18`, the record's
own `total`; it is `+0x2A8 + c*0x18` — the **head word of record `c + 1`**, four bytes the
record layout leaves unnamed. So the four values are a second per-commodity array interleaved
with the production records and shifted one whole record along, and stone's lands at `+0x2F0`,
which is inside a 768-byte county and not an overrun. `Unit_TrampleTile` groups the two
offsets in one arm per commodity, which is what makes this `[V]` rather than arithmetic.

**And `+0x290`, wood's own record head, is the weapon type.** `FUN_004106C4` picks the
blacksmith's icon as `county[+0x290] + 0x30` and `Industry_LabourEstimate` indexes
`&g_weaponCost + county[+0x290] * 8` with the same byte. `County::weapon_type` has carried
the comment *"**Engine state.** Which weapon the blacksmith is making"* with no offset since
it was written; it has one.

**Two of the four writes are deliberately still missing, and the efficiency one is the
expensive one.** The estimate pass *mutates* `industry[c].efficiency`, on top of the ramp
`Industry_Produce` applies each season — and `County_RefreshEstimates` runs **four times**
inside `Industry_ToggleFromMap` alone. Porting it changes production numbers on every path in
the game. That is a simulation change needing its own validation and its own fixture, not a
side effect of drawing a sidebar, so it is named at the loop rather than left silent —
`docs/agents.md`: *"port a function's tail with its loop, or say at the loop that you did
not."*

**A third thing fell out of the same function and is not built either.**
`Industry_ProduceAll` writes `industry[c].capacity = labour[slot].workers` after every pass.
`County::industry[].capacity` is documented here as *"written by the industry driver from
county `+0x108`, whose meaning was not traced"* — it is the worker count, and it is the
divisor of the efficiency ramp's overstaffing term. Same class of change, same reason for not
making it now.
**C137 — The first behavioural comparison with the original, and the two
saves it could not have been built on.**

Everything this project checked was a set of **names** (`docs/arms.json` against the `//
arm:` markers) or a block of **static data** (`crates/l2-sim/tests/oracle.rs`, three battle
tables read out of `Lords2.exe`). **Nothing compared behaviour**: no test started the
original's state and ours from the same point, advanced both, and looked at the difference.
`crates/l2-game/tests/differential.rs` is that test — import the before save, run
`l2_game::turn::end_turn`, and compare the result against the after save's own bytes
through `l2_formats::save::{County, Realm, DiploPair, Globals}`.

**The pair it was briefed to use is not a pair.** `battle-before.sav`, `battle-during.sav`
and `battle-after.sav` all read `g_turnCount = 5`, `g_season = 4`, `g_year = 1269`: they are
one battle caught at three moments inside **one** turn, which is exactly what
`crates/l2-game/tests/seam/main.rs` uses them for. `siege-lastturn` / `siege-sieging` /
`siege-aftersie` are the same, all turn 14. A differential built on the filenames would have
run a season into a kingdom and compared it against *the same turn*, and every number it
produced would have been wrong in a direction nobody could have guessed from the output.

What *is* a turn apart is the autosave rotation — `Save_RotateAndWrite` does
`safeturn.sav <- old_turn.sav <- lastturn.sav` — so a fixture directory copied in one go
holds three consecutive turn openings. There are **four** one-End-Turn pairs on disk and
none of them is the pair the names advertise. `the_pairs_are_one_end_turn_apart` asserts the
gap from `g_turnCount` rather than believing a filename, which is the same lesson as
`l2_testkit::england_turn1`'s fingerprint: **a name is not an identity.**

**And the number the instrument would have flattered us with.** The raw agreement is 877 of
932 fields, 94 %. Ablating the `end_turn` call — comparing the imported before-state against
the after-save with **no turn run into it at all** — still scores **623 of 932, 66 %**,
because most of a county record is inert across a season and an inert field agrees for free.
So the report counts twice, and the second count is the one that means anything: of the 279
comparisons where **the original's own value moved**, we agree on 243 (87 %), and under
ablation that number is **0**. A differential that quoted only the first column would have
reported two thirds agreement for an engine that did nothing whatever.

Its first run found three things, reported rather than fixed: the human realm's `strength`,
`score` and `rank` are never recomputed, because `Realm::sync_score_inputs` is reachable only
through AI step 14 and `l2_kingdom::ai::begin_turn` marks a human realm done before step 0
[V]; neutral counties buy 50 sacks of grain a season that ours cannot, which is
`ai_farm::NoMarket`'s own documented gap finally measured [I]; and `g_optAiLords` is read by
the save reader and dropped by the importer [V].

**C138 — C132's replacement assertion compared two counties
that were both off the edge of the screen, and passed with the outline put back.**

C132 removed the yellow outline round the selected county and wrote the assertion that
could not exist while it was there: `the_selection_is_not_drawn_on_the_map` requires the
whole 480 × 480 map area to be **byte-identical** under two different selections. Its own
entry says why that is the right shape — *"a stronger claim than the outline is gone,
because any future selection paint fails it"* — and it is the right shape. The claim was
still false, for a reason that has nothing to do with the shape.

The test took the **first two** counties the player does not own. On the England fixture
those are 1 and 2. The viewport the map opens on shows counties **8 and 9** and nothing
else. So the two canvases were identical because neither county had a pixel on screen in
either of them, and the assertion was measuring an empty set.

**Measured, not argued: the outline was put back — nineteen lines walking the pick plane and
writing `ink.highlight` on every boundary pixel of `game.selected` — and the whole suite went
green.** 2,158 passing, nothing red, the defect a player had reported four merges earlier
back on the screen. The three defects this branch was sent to check were all genuinely
fixed; the one that was supposed to *keep* the third fixed was not holding anything.

This is `docs/agents.md`'s *"a check that passes for an accidental reason is
indistinguishable from one that passes for the right reason"*, and it is the fourth
instance. What makes it worth its own entry is **where the accident was**: not in the
comparison, which is exact, and not in the threshold, because there is no threshold — it is
in the **selection of what to compare**, one line above, chosen by an ordering that has no
relationship to what the painter can see. C132 deliberately *derived* the two counties
rather than naming them, for a good reason it states, and derived them by the wrong
property.

> **A byte-exact comparison over the wrong two inputs is as vacuous as a threshold chosen by
> observation, and it does not look like it, because nothing in it is approximate.**

The repair has the guard in it rather than beside it. The sweep is now every foreign county
the pick plane says is **on screen**, each against a baseline selection that is off screen,
and an `assert!` that the visible set is non-empty is what stops it going vacuous again.
Ablated: the outline back turns it red with *"county 9 fills 40,286 pixels of the viewport,
and selecting it instead of the off-screen county 1 changed 864 of them."*

**And the general form, which is the part to carry.** Every ablation this project has run
asks *"does deleting the line turn it red?"* The line here was already deleted; the question
that finds this class is the other one — **does the test still pass if you put the defect
back?** For an assertion whose subject is an *absence*, that is the only ablation there is,
and C132 did not have it available, because the outline had been deleted in the same commit
that wrote the test. A test written against a tree where the defect is already gone has
never been observed failing, exactly like a test written against a passing tree.

**C139 — three defects a player reported on the campaign map, and not one
of the arms they lived in was in the arms inventory.**

A player reported three things about selection on the campaign map: an army that could not be
deselected, a yellow outline round the selected county, and a click on grass opening the tax
window. All three were already fixed when this branch went to look — C61 for the first and
third, C132 for the second — and the fixes are real. They were verified by ablation rather
than by reading: removing the deselect turns
`the_right_button_deselects_an_army_and_does_not_open_the_information_panel` red, and putting
a county-selection arm back at the tail of `Map_Click` turns
`a_click_on_a_countys_open_ground_selects_nothing` red.

**What was not there is the bookkeeping.** `docs/arms.json` had **no record for `Map_Click`
(`0x0043CE1A`) at all**, and none for `Screen_FrameInput`'s `0x10` arm. That is 1,263 bytes
holding the whole of what a left click on the campaign map does — the only writer of
`g_screenId = 2` in the binary — plus the four-clause arm that *is* move-order mode, and both
were outside the set rule 5 is measured over. The right-column group covers `x >= 478` and
stops; nothing covered the 480 pixels to the left of it.

So the count CLAUDE.md quotes had been taken over a denominator that excluded the screen the
game opens on. Thirteen records now exist under a new `campaign-map` group — eleven
reproduced, with markers, and two missing — and the reproduced figure moves from 154 of 178
to 165 of 191. **The percentage went down**, which is the correct direction for a change that
only adds things we already do: it was measuring a smaller world.

This is the file's own warning about itself arriving in practice —
*"C61 counted the arms of `Screen_FrameInput`. That is a PLACE, not a category, so every
input the game dispatches from anywhere else scored zero WITHOUT EVER APPEARING AS A MISS"* —
and the new case is sharper than the three already listed there, because `Map_Click` **is**
dispatched from `Screen_FrameInput`. It was not missed for being in the wrong place. It was
missed because the group that owns the campaign map was scoped by a *coordinate* and the
arms are on the other side of it.

Two things fell out of reading the function that are worth having:

* **The gestures differ by one screen id.** `Map_Click` is reached on
  `g_mouseLeftReleased`, so every arm in it is a `left-release`; the confirm one screen away
  on `0x10` is `g_mouseLeftPressed`. Two edges of the same button, and until now neither was
  recorded.
* **`Msg_Enqueue(…, 0x70, …)` fires in exactly two places and not four.** A settlement or a
  merchant in a county that is not yours gets the message; that county's *town* and its
  *farmland* fall out silently, because their owner tests are inside the flag branch rather
  than beside it. We answer both with a status line of ours and enqueue nothing, which is
  filed as `0x0043CE1A/foreign-county-refusal`, missing.
**C140 — the eighteen unaudited call sites, counted: fourteen
of the twenty are drawn by us, five of those fourteen were wrong, and the thing
that was wrong was not the alignment.**

C119 found that `Ui_DrawNumberRight` (`0x004030C6`) **centres**, fixed two panels, and left
`docs/symbols.md` saying *"Twenty call sites in the image inherit it; two are on the county
ration panel and **eighteen are unaudited**."* This is that sweep. Three things came out of
it and only the third is the defect.

**One — the sidebar report that motivated the sweep was already fixed, by C127, and by a
different cause.** *"Happiness # and population # in the sidebar are slightly left of where
they should be"* is `Ui_DrawNumber`'s missing lead column, not this function's anchoring;
`CountyStrip_Draw` (`0x0040F7D3`) draws all three through `Ui_DrawNumber`, which has no
width argument. Re-checked against the binary rather than against C127: the three call sites
are `(pop, ' ', " ", 0x1FC, 0xBD)`, `(happiness, ' ', " ", 0x25A, 0xBD)` and
`(taxRate, ' ', "%", 0x1FA, 0xE2)` — `&DAT_004D3D34`, `…38` and `…3C` hold `" "`, `" "` and
`"%"` — and `screens/county.rs` now passes exactly those. **The sweep is still the job; the
sidebar was one instance of a different thing.**

**Two — the count was wrong in the direction that flatters, and the siblings are the reason
to have looked.** Not eighteen unaudited: `Panel_Ration` holds **five** of the twenty, not
two, and the produce rows, the court and the battle-master ratings had already been moved to
a centring helper. The live tally is **fourteen call sites drawn by us and six not drawn at
all** —

| painter | sites | `x`, `y`, `width` | ours |
|---|---|---|---|
| `FUN_004100AF` / `FUN_0041023A` | 2 | `0x1E0`, row, `0x3C` | `body_number_centred` — **placed** |
| `Panel_Ration` `0x00411B72` | 5 | `0xD0`/`0x10A`/`0x144`, `0x11E`/`0x134`, `0x40` | **two pixels left** — see below |
| `Court_Draw` `0x00416925` | 1 | `i*0x38 + 0x54`, `0x10A`, `0x38` | `Pen::number_centred` — **placed** |
| `Screen_BattleMasterRatings` `0x00421707` | 6 | `c*0x32 + 0xAD`, six rows, `0x3C` | `Pen::number_centred` — **placed** |
| `FUN_00407F82` `0x00407F82` | 1 | under `Flags1a` frame `0x82`, width = **that frame's own width** | **no draw** — the besieger's `unit +0x19C`, siege seasons left, over a besieged castle; `map.rs` draws a dot and says so |
| `FUN_0041A639` `0x0041A639` | 1 | `0x1A8`, `0x1BA`, `0x32` | **no draw** when this was counted — the turn timer. **Corrected by C158:** its guard is `0 < g_optTimeLimit` and `DAT_0055403C < 1 || aiStep == 999`, not `aiStep == 999`, and it is drawn now; `docs/draws-map.md` §5.11 |
| `FUN_0042130F` `0x0042130F` | 2 | `0xA6` and `0x37`, `i*0x1E + 0x6C`, `0x14` | **no draw** — the skirmish army panel; group 11, and we have no skirmish mode |
| `FUN_00423530` `0x00423530` | 2 | `0x1FA` and `0x24A`, `0x1A6`, `0x38` | **no draw** — `g_battleMenA` and `g_battleMenB` on the battle HUD, the two numbers `Battle_CheckOutcome` ends the battle on |

**And the siblings, because the brief was right that a misleading name usually has one.**
`FUN_004025D7` — the centring tail — has three wrappers and twenty direct call sites of its
own. Two of the three wrappers are `Ui_DrawCentred` and `Ui_DrawNumberRight`. The third is
**`FUN_00403190` (`0x00403190`): `Ui_DrawDelta` with a `width`, a signed forecast centred in
a box, `Ui_NumberToBuffer(v, 1, 1)` and the same tail. It has zero call sites.** The one
live sibling, `FUN_00403015` (`0x00403015`), is a **byte-identical duplicate of
`Ui_DrawNumber`** calling a duplicate `Ui_NumberToBuffer` (`FUN_00402447`), six call sites,
no width. So the alignment question closes here: `Ui_DrawNumber` (190 sites; this said 191, counting the definition line, C163), `Ui_DrawCount`
(81), `Ui_DrawDelta` (59), `Ui_DrawHappinessDelta` (2) and `FUN_00403015` (6) take **no
anchoring argument at all**, and the only routine in the image that can be got wrong this
way is the one C119 already named.

**Three — the defect, and it is the same mistake one argument to the left.** Our
`Pen::number_centred` built `" {value} "` for every caller. The suffix is *inside what gets
measured* (**corrected by C248:** it is not; no caller draws it): `FUN_004025D7` is `x + max(0, (width − FUN_004014F0(buffer)) / 2)` and
`FUN_004014F0` charges four pixels for a space wherever it sits and trims nothing. So an
invented trailing space widens the measure by four and moves the digits **two pixels left**.

Read out of the image, all twenty suffix pointers: **fifteen hold a single space and the
five on `Panel_Ration` hold a NUL** — `&DAT_004D3E04`, `…08`, `…0C`, `…10`, `…14`, five
addresses inside a run of zero bytes in `.data` ending where `"villani1.pl8"` begins. Every
lead is `' '`. Measured on the England fixture: county 8's dairy column draws 505 at x
**343**, and it was drawing it at **341**.

`Panel_Ration`'s *sixth* number has the same suffix and the same mistake in a different
shape. The `Armies Eat` tail is `g_penAdvance = 0; Ui_DrawNumber(men, ' ', "", 0x88, 0x150);
Eng_DrawString(87, 8, g_penAdvance + 0x88, 0x150)`, and `Ui_DrawText` ends with
`g_penAdvance += 4` — which is `shell::TRAILING`, which `Pen::body` already adds. The
`" {men} "` we built charged that gap twice and put *"are foraging"* four pixels right.
**The comment directly above that line transcribed the arguments correctly, `' ', ""`, and
the line below it did not use them** — `docs/agents.md`'s *a correct explanation sitting
directly above the omission it describes*, for the fourth time.

**What generalises.** C119 is *a name is a claim*; this is one level in. Having established
that the function centres, we then handed it a string the original never builds — so the
anchoring was right, the coordinates were right, the width was right, and the picture was
still wrong, because **the argument that decides where a centred string lands is not only
the box, it is also the string**. A sweep prompted by an alignment bug found no remaining
alignment bug and five string bugs. The check that would have caught it is the one this
sweep actually ran: *read every argument at every call site out of the image, including the
ones that look like punctuation.*

---

**C141 — a refactor moved the draw audit by four, and no pixel changed.**

`tools/draws/screendraws.js` counts **one call site, in the source text, of a leaf draw
primitive**, and *"a call inside a loop counts once"*. That rule is stated on both sides and
is the right one for comparing two pieces of source.

It has an asymmetry nobody had named. **The original's source cannot be refactored and ours
can.** C140's sweep replaced five `number_centred` call sites on the ration panel with one
closure called five times — the five draws still happen, at the same coordinates, with the
values now correct — and `draws-ours` fell 418 to 414 while `draws-real` fell 443 to 439.
The original's side did not move, so the ratio got worse because we tidied our code.

Neither direction of the error is small. A painter written as a loop scores below one
written as five lines; a painter written as five lines scores above the same work in a
helper. So **the audit rewards a particular source style on our side only**, and any trend
in the figure across commits mixes real coverage with that.

This is `docs/plan.md`'s own family, third member, and it is about the instrument rather
than the count: C126 says a count can be true and misleading by **weighting**, the
`battlefield.rs` hole says a **denominator can be incomplete**, and this says the **unit can
move on one side only**. All three say: quote the second column, not only the count.

Not fixed, and deliberately. Making the audit count runtime draws would need a harness that
executes both painters, which is a far larger instrument than the one C137 just built and
would answer a different question. Making it count "logical draws" on our side needs a
judgement per call site, which is the hand list the script's header refuses by construction.
What is done instead is this entry plus a line in the script's header, so the next person
who watches the figure fall knows to ask whether anything was lost before treating it as a
regression. **The figure is a coverage estimate with a known style term in it, not a
measurement.**


**C142 — the tax panel's two dead readouts were fixed at the
control and never at the load, and the importer is where a reader should have looked.**

A player, on a build that already carried C125: *"'People pay 0 crowns' on the tax thing
always says 0 crowns. and the happines bonus / minus on tax screen is also stuck and not
adjusting."*

**C125 was right and it was half the fix.** It found that `Tax_IncreaseCounty`
(`0x0043AA83`) is `taxRate++`, `Tax_RecomputePreview`, `Panel_Tax()` and that ours wrote
the rate and returned, and it wired the control up. Measured now: stepping the arrow does
move both numbers, on the bare screen and through the whole `Machine`. What it did not ask
is **what those fields hold on the frame the game is loaded**, and the answer was nothing.

`crates/l2-scenario` read county `+0x0E`, `+0x11`, `+0x12`…`+0x17` and `+0xBC` out of the
county record and **not `+0x0F`, `+0x10` or `+0xC0`** — which are, in order, the tax panel's
*This county* line, the ration panel's health delta, and the tax panel's *People pay*. All
three arrived as `County::new()`'s zero. So a freshly loaded game's tax panel said *"People
pay 0 crowns"* at any rate and drew `( 0 ☺ )` where the original draws `( +5 ☺ )`, until the
player touched a control and C125's recompute filled them in. **That is the player's sentence
exactly**, and it survived a correction written about the same two lines.

> **A control that recomputes is not the same claim as a field that is carried.** C125 asked
> *"who writes this when the player acts?"* and answered it. Nobody asked *"who writes this
> when the game is loaded?"*, and the two questions have different answers and different
> code.

It is the `County::farm_style` shape (C62) and the `Unit::mission` shape a third and fourth
time, and the reason it evaded the exhaustive-destructuring defence is worth stating: that
defence is on `CountyState`, and **a field that was never added to `CountyState` cannot be
caught by a check that enumerates `CountyState`.** The struct literal makes it impossible to
*drop* a field on the way through; it says nothing about a field the reader never read. The
producer is protected and the consumer is protected, and the gap is upstream of both.

**The save is a better oracle than we had recorded, and it settles two open questions.** `[V]`

* **`+0x0F` is `5 - taxRate` in every owned county of every save on this machine** — 5 at
  rate 0, 2 at rate 3, −1 at rate 6, −3 at rate 8 — which is `Tax_RecomputePreview`'s second
  statement and is what says the offset is the right one.
* **`+0xC0` is `Pct(Pct(population, castleBase), taxRate)` to the unit**, in eight of the
  nine counties that carry a rate above zero: `sieging.sav` county 1 stores **147** for 767
  people at rate 6 with no castle; `safeturn.sav` county 2 stores **283** for 738 at rate 8
  behind a wooden castle. This is the **first oracle this project has had for a non-zero tax
  rate**, and it promotes the preview arithmetic from *"our two implementations agree"* to
  *"the original wrote this number."*
* **The ninth is the argument for reading the byte rather than recomputing it on load.**
  `battle-during.sav` stores 245 where the current population gives 225, because the battle
  has already taken the people and the preview still holds the pre-battle answer;
  `battle-after.sav` stores 225. No recompute can produce 245. The original restores a memory
  image and `Tax_RecomputePreview` runs on a control or at the end of a season, never on a
  load.
* **`docs/kingdom.md` §1.3 lists `taxShown` beside `taxCollected` and says it does not know
  how the two differ.** C125 answered it from the code (`Tax_RecomputePreview` has no
  suppression test) and marked it `[D]`. The saves show a second, commoner cause and it is
  not suppression at all: `safeturn.sav` county 2 stores 283 shown against 249 collected,
  and 283 is this season's population while 249 is last season's. **They differ because they
  are computed at different moments**, and the preview is the fresher.

**`docs/plan.md` §2.5 is wrong about the evidence and it is worth correcting, not only
patching.** It says *"every county in every fixture is at rate 0"* and lists the tax
happiness terms among the rules that therefore *"have no oracle at all"*. True of the England
fixture; false of the turn pair and the six siege saves, which carry rates 2, 3, 6 and 8. The
part that is still true is the part that matters for `g_taxHappinessOther`, which is flat
zero below 20 — so the *preview* had an oracle nobody had looked for and the *empire term*
still has none. **An absence claimed about "every fixture" was measured on one of them**,
which is `docs/agents.md`'s *name the branch* on a corpus instead of a call site.

**What the existing test could not see, which is why a second one exists.**
`stepping_the_tax_rate_changes_the_panel_in_the_same_frame` asserts that some pixel outside
the arrows moved and that `tax_shown > 0`. Both survive this defect completely — the load-time
values are never drawn in the frame it compares — and both would survive a painter that drew
a literal `0` on the *People pay* row, because the happiness lines move on their own and the
field it reads is not the one the pixels came from. Confirmed by ablation: with the import
line deleted, that test stays green. The new one reads the number and the words off the
canvas at a real rate and names the call site in its failure message.

**And the words are now pinned as an equality rather than a promise.** C133's rule — a
screen's strings are its specification — reached the tax panel in the same branch that landed
it, but nothing asserted it. `Panel_Tax` fetches group 86 four times (indices 1…4; index 0,
*"Tax in"*, is drawn by nothing in the whole corpus), the install's strings are mixed case and
our fallbacks are upper case, so *"People pay"* present on the canvas and *"PEOPLE PAY"*
absent is the whole of rule 6 for this screen, in two assertions that go red if anyone
reverts it. **Four of group 86's five strings drawn by the original; four by us.**

**Left open, and named rather than quietly fixed.** County `+0x16` (*Other counties*) and
realm `+0x28` are also unimported — and they are **zero in every county of every save on this
machine**, because no save carries a rate of 20 or more and `g_taxHappinessOther` is flat
below that. Importing them would change no pixel and could not be tested, so they are recorded
here and in `docs/oracle-requests.md` instead of written blind. That is the one thing on this
panel a late-game save would still settle.

**C143 — An enumeration whose denominator says *"every X goes through
these N"* is a claim, and this one was one short.**

`docs/audio-triggers.md` opened by explaining why the sound audit was cheap and the input-arm
audit was not: *"the original funnels every sound in the game through **eight** leaf
functions, so the denominator is a grep."* True of eight of them. There are nine.
**`Music_Play` (`0x004263AD`) has nine call sites of its own**, and every one of them is the
front end — `App_WinMain` at start-up, `FUN_00497A34` on every return to the title,
`Screen_DrawConquest` over the interstitial, `Smk_OnFinished` when the intro films end, and
four more over the credits.

It was missed for a reason worth naming, because it is not carelessness and it will recur:
**`Music_Play` is called by two of the eight**, so from the inside it reads as an
implementation detail of `Music_StartCampaign` and `Music_StartBattle` — exactly the thing
the audit correctly excludes. The nine sites that call it *directly* are invisible from that
angle. The same shape had already cost this file once: its first pass counted 121 and missed
`FUN_004262CF`, a 28-byte forwarder with thirteen callers, and the lesson was written down as
*an absence is evidence only in proportion to how hard it was looked for*. Writing it down did
not prevent the second instance, which is `docs/agents.md`'s standing point about documented
process; `node tools/oracle/sounds.js --check` is the version a machine enforces.

**What the omission cost was a player's report going unanswered while the count said
nothing was wrong.** He said *"I don't hear music"*. C116 found the campaign half and fixed
it. The title screen stayed silent, and `audio::scene`'s front-end arm explained why in a
sentence that is entirely correct:

> *"The original plays no music here: `Music_StartCampaign` is reached from the campaign
> coming up, and the title screen's only sound is `setup.wav`."*

Every clause true; `setup.wav` **is** the music, played by `Music_Play(name, 0, 1)` — the same
looping call the campaign picker ends in. And because no row of the inventory covered
`Music_Play`, the count did not *understate* the gap. It could not see it. **A missing row is
worse than a wrong row**, because a wrong row is a lead and a missing one is a clean bill of
health.

**C144 — C133 searched the right condition in the wrong medium.**

A player: *"Also sorely missing: 'All your people are fed by dairy.'"* C133 searched every one
of `L2.eng`'s 317 groups for *dairy*, *fed by* and *all your people*, found only group 62's
**cut** ration screen, and concluded that *"that string does not exist"* — filing the report
under *a memory that fits is not evidence* alongside two genuine misremembering.

**The readout exists.** `Panel_OpenRation` (`0x0043A846`) is four statements and two of them
are sounds:

```c
g_screenId = 0x19; Panel_Ration();
if (rationAchieved == 0)                              Sound_PlayFile("S021_02.wav", 1, 0);
else if (herd && herdEaten == 0 && grainEaten == 0)   Sound_PlayFile("S021_01.wav", 1, 0);
```

`[V]`. The second condition **is** the sentence: a standing herd, and opening the larder took
neither a cow nor a sack. The game says it by **speaking**, on the frame the panel opens, and
`S021_01.wav` ships. Both arms are now fired; `docs/oracle-requests.md` §11 asks somebody to
listen and confirm the words, which is the only part still `[I]`.

**The conclusion C133 drew was right about strings and wrong about the game**, and the reason
it looked exhaustive is the reason it is worth recording: `L2.eng` really is where this game
keeps its words, and `docs/formats/eng.md` §5 makes 317 groups searchable in a minute. That is
a genuinely good instrument, and it made *"I searched all 317 groups"* feel like *"I searched
everywhere"*. **646 of the install's 771 `.wav` files are somebody speaking.** A game with a
narrator keeps part of its interface text in its audio, and a text search over the text files
is exhaustive only over the half that is text.

**It also revises the standing rule about this player's recollections**, which C133 stated as
*three reversed out of three*. It is two out of three. The pattern that survives is the useful
one and it is now unbroken: **he has never been wrong about the behaviour**, and the ration
panel really did have a readout for exactly the condition he named.

**C145 — the audio inventory was prose, and prose is what rots.**

`docs/arms.json` has had `crates/l2-game/tests/arms.rs` behind it since C61: set equality in
both directions between the inventory and the `// arm:` markers in `crates/`.
`docs/audio-triggers.md` had the same job, the same purpose and **no check at all** — a
hand-marked table saying *"we reproduce 24 of 134"*. Both numbers were wrong: the denominator
by the correction above, and the numerator because nobody had compared it with the code since
it was typed.

It now has the same treatment, in two halves that meet in the middle:

* `docs/audio.json` — one record per site, `id` / `addr` / `prim` / `class` / `arg` **generated**
  from the decompilation by `sounds.js --rebuild`, and `status` / `ours` / `note` ours.
* `node tools/oracle/sounds.js --check` — the file against the corpus, both directions, plus
  the four generated fields per row. Runs where the corpus does.
* `crates/l2-game/tests/sfx/main.rs` — the file against the `// sfx:` markers, both directions.
  Runs everywhere.

**One deliberate difference from `arms.rs`, and it is not a relaxation.** A `// sfx:` marker
may claim several ids. `Msg_PlayVoice` is asked for at sixteen places guarded by sixteen
values of one countdown, and `audio::voice_tick` is that whole ladder in one function;
fourteen markers on one line would be fourteen claims about one line, which is the kind of
tidiness that makes a census lie. What the check forbids is an id claimed **twice** — that is
the property that matters, and it is the one `arms.rs` is really enforcing too.

**And the status vocabulary is the finding, not the count.** Every one of the 143 sites is
`reproduced` (50), `blocked` (55) or `missing` (38), and a `blocked` record is **required by
the test to name the mechanic** in its `note`. That is what turns *"49 bank sites, ✗"* into
something actionable: 25 of them are the battlefield's per-man state machine, 8 are Smacker
playback, 4 are the shared hit-tester. A `blocked` with no note is indistinguishable from a
`missing`, so the assertion on the note is the whole difference between a verdict and a
shrug.

`dead` is asserted **empty**: nothing in the table is unreachable in the shipped game. The
unreachable audio is on the other side of the question — `Ff_win.wav` ships and no call site
names it, which is a file with no trigger rather than a trigger with no path.
**C146 — The differential's first finding, answered: the human's score
was missing a call site and a field, and the field had been documented for weeks.**

C137 reported that the human realm's `score` and `rank` never move — a flat **50**, which is
`score_gold_bracket` alone, against the original's 576, 590, 1333 and 1334 — and marked the
mechanism `[V]` in our tree but **`[I]` for what the original does instead**, because nobody
had found the function. Rule 5 says that is a finding to report, not a licence to invent.
This is the reading.

**There are two call sites, and both rank every realm.**

1. `Turn_BeginPlayersTurn` (`0x0049B6D3`) writes `aiStep = 0` into **every** realm — 999 only
   for a realm at zero strength — and `AI_RunTurnStep`'s (`0x0049A581`) `isHuman` test guards
   the fourteen handlers *and the counter's increment*, **not the initialisation above them**:

   ```c
   if (g_realms[r].strength != 0) {
       if (g_realms[r].aiStep == 0) {
           Realm_RecountStrength(r);      /* 0x0049B42B, Score_RankRealms inside it */
           Realm_UpdateTotals(r);         /* 0x0049D1E0 */
           g_realms[r].offerPending = 0;
           g_realms[r].aiStep = 1;
       }
       if ((g_realms[r].isHuman == 0) && (aiStep < 999)) { ...the fourteen... }
   }
   ```

2. `Turn_Tick` (`0x0049A010`) phase 7 calls `Score_RankRealms()` a second time, after
   `Season_Advance()`. We already had that one, as `finish_tick`'s `game.rank_realms()`.

So C137's diagnosis was **half right and pointed at the wrong line**. It named
`l2_kingdom::ai::begin_turn`'s `AI_STEP_DONE` for a human as the hole. It is not: the
prologue is not a *step*, and `l2_game::turn::begin_phase` already ran `Game::recount_realm`
for every realm including the human, counter or no counter. What it did **not** run is the
prologue's second line — and `Realm_UpdateTotals` is the only thing in `Lords2.exe` that fills
the six score inputs. One missing call, not a missing ladder. `l2_game::turn::step_zero` is
now the prologue in full, and it clears `offer_pending` too: `l2_kingdom::diplomacy` set that
flag and **nothing anywhere cleared it**, so a realm that once courted somebody was refused as
an ally candidate for the rest of the game.

**And then every realm came in exactly 50 short, once per castle.** `score_inputs[5]` is realm
`+0x4C`, which `l2_kingdom::tables::SCORE_INPUT_OFFSETS` identifies as *castles held* — with
the decompiled C for it sitting in the doc comment — and which **nothing in the workspace ever
wrote**. It carries `x50`, more than the other five inputs combined, so the heaviest term of
the score was structurally zero for every realm in every game. That is `docs/agents.md`'s *a
correct explanation sitting directly above the omission it describes*, and the reason it
survived is the shape that entry names: `Realm::sync_score_inputs` deliberately skips slot 5
and said why, and the skip read as *complete* rather than as *a write owed to somebody else*.
Its writer is `Castle_BuildTick` (`0x004508DE`), verified **exhaustively rather than by
reading**: every instruction in the binary whose operand mentions `g_realms + 0x4C` is one of
seven, and they are that function's clear and increment, `Game_SetupRealmsAndCounties`'
initial clear, `Score_RankRealms` three times, and one painter.

**What it moved.** `realm.rank` agrees on all four pairs now and `realm.score` on both battle
pairs exactly; 877 of 932 fields become **885**, and the number that means something — the
fields the original's own turn moved — goes 243 to **247 of 279**.

**What is left, and it is not a scoring defect.** The siege pairs still diverge on
`realm.strength` (9 against 10) and `realm.score` (âˆ’8). Both are one thing, measured: realm
1's 43-man army sits at (46,41) in all three siege saves, untouched across three turns, and
**our** turn has realm 2's 149-man army destroy it every time — `loser_owner: 1,
loser_destroyed: true`. 43 men is `43 / 5 = 8`, which is the whole of the score gap. It is an
AI army-movement or siege divergence and it is left diverging, because a differential that is
tuned is a differential that has stopped measuring.

**The netcode reading, since it changes nothing here.** Ranking *is* a deferred network action
in the original — `NetCmd_WriteRankRealms` (`0x004449A0`) schedules action `0x31`, whose body
`NetAct_RankRealms` (`0x00448422`) is `Score_RankRealms(); for (r = 1; r < 6; r++)
Realm_UpdateTotals(r);`. That is the **same pair of calls** as the step-0 prologue, broadcast
to every peer rather than hung off one realm's ladder, and it is also the ratings screen's
refresh path. It confirms the pairing rather than contradicting the turn ordering: the two
always travel together, and the one we were missing is the one that is never named on its own.



---

**C147 — a correction went missing because its em-dash was encoded twice, and no
check in the tree could see it.**

An agent wrote a correction heading and what landed in `docs/decisions.md` was
`c3 a2 e2 82 ac e2 80 9d` where the em-dash belonged: UTF-8 read as CP1252 and
encoded to UTF-8 a second time. Every other heading in the file carries the plain
`e2 80 94`. `corrections.js` could not parse the heading, so the correction did
not exist as far as the log was concerned and three citations pointed at nothing.

**The near miss is the finding.** It was caught only because those bytes happened
to sit in a line that a generator parses. One line lower, in the prose, it would
have shipped and stayed — double-encoded UTF-8 is *still valid UTF-8*, so nothing
rejects it, nothing fails to read it, and it is visible only where somebody
happens to look at that paragraph.

**And the check that sounds like the one for this is not.**
`crates/l2-testkit/tests/encoding/main.rs` asserts that every field of an encodable
struct survives a round trip through `Canonical` — the *simulation's* bytes, not
a document's. A reader who went looking for a text-encoding check would have
found that name and stopped. **A test whose name reads like the check you want is
worse than no test, because a reader stops looking.** That is C119's shape in a
different place: there, a function called `Ui_DrawNumberRight` centres, and the
wrong name was believed twice because a `[V]` comment agreed with it.

`crates/l2-testkit/tests/mojibake.rs` is the check, built as the sibling of
`conflict_markers.rs` and sharing its `TEXT` list deliberately — two
text-hygiene checks disagreeing about which files are text is a gap shaped
exactly like this one. It scans tracked files as bytes viewed as latin-1, so a
mangled run is matched as the byte run it is rather than as whatever it decodes
to.

**Its second test exists because of C138, four merges earlier.** A scanner that
silently visited nothing reports a clean tree, and a clean tree is what this
check reports when all is well — the same failure as the county-outline
assertion that compared two off-screen counties and therefore could not fail. So
the scan carries its file count out, and the test asserts both that it looked at
something and that the matcher matches, on bytes built the way a file's are.

**The first draft of that second test was wrong, and it caught its own author.**
It asserted the patterns were present in the file that defines them. They are
written as `\u{..}` escapes precisely so that the file *cannot* contain them as
bytes and cannot be corrupted into agreeing with the corruption — so the
assertion failed, correctly, on its first run.

Ablated: restoring the mangled heading fails with `docs/decisions.md:6781 em dash
should be '—'`, and removing it passes again.

**C148 — `docs/arms.json` marked nineteen arms `reproduced` under a kind
none of them had, and the thing that caught it was a field written for another purpose.**

C131 added a `gesture` field to `docs/arms.json` and a second word to the `// arm:` marker,
because an arm could be marked `reproduced`, be genuinely present, and be answered with the
wrong *kind* of gesture in every case. It also built the mechanism — `press::Press`, the
48-byte ramp, the twenty-frame countdown — and wired it on one screen.

**What it did not do was change any other screen's behaviour, and the check could not tell.**
`arms.rs` compares the marker's word with the record's word. Both are edited by one person in
one sitting, which is the shape `docs/agents.md` names as *"two artefacts that must agree and
are maintained by the same person, at the same time, for the same reason"* — the pattern that
lies. So nineteen arms acquired the word `left-press-repeat` or `left-press-delayed`, the code
under them went on firing once on the press, and every test in the tree passed. `supplies.rs`
said it out loud in a constant's doc comment — *"**Kind 5**, so the original fires them twenty
frames after the press; we fire at once and record the difference"* — which is the
*correct-explanation-above-the-omission* shape from three other places in `docs/agents.md`.

**Three defects a player reported are this one gap, and a fourth was already fixed.**

| the report | the kind | where it was |
|---|---|---|
| *"clicking yes/no is instant, whereas the game waited on mouse-up, and the gauntlet would go down slightly"* | `Widget_Test` **5** | `g_confirmWidgets`, and there was **no record and no marker for it at all** |
| *"holding on a button doesn't make it go up faster"* | `Widget_Test` **4** | `0x004BA9C8/tax-and-ration-arrows`, filed `left-press` |
| *"the original has the army steps on hover"* | `hover` | built by C61 and **in no inventory**, so this one did not still reproduce |

### The finding: the address that would have answered it was already in the record

`0x004BA9C8/tax-and-ration-arrows` has `addr` = `Screen_HandleInput`, a 3,832-byte dispatcher
that is nobody's handler — so the exe-gated kind-byte check skipped it. And its `what` reads:

> *"`g_taxWidgets` (`0x004DD790`) and `g_rationWidgets` (`0x004DD7C0`), two 24-byte records
> each, up then down"*

**Both of those are kind 4.** The record named the tables, in prose, months before the gesture
field existed, written by somebody not thinking about kinds — and the check that was supposed
to read the kind byte was looking at the wrong field of the same record. Extending it to scan
`what`/`note` for addresses that land on a **record base** inside the two table regions found
four wrong gestures, three of them marked `reproduced`, and ablating the fix makes it name the
player's bug in its own failure message.

That generalises past this file: **before adding a second artefact to check against, look for
one that is already there and was written for another purpose.** A cross-reference in prose is
independent of the field you are checking in exactly the way a freshly written duplicate is not.

**It also took three wrong versions to get right, and each wrong one was a false positive
rather than a miss** — which is the safe direction and worth recording as the reason to build
it this way round. Reading the `id`'s address said kind 5 about `supplies-sheep-row`, whose id
is a **table base** whose record 0 is a thumb. Reading every line said kind 5 about
`enter-confirms`, a keyboard arm, because the `groups` prose at the top of the file names
`g_splitWidgets`. Reading the line that opens a record attached the *next* record's id to the
*previous* record. Each was a wrong answer that argued for itself, and each was found by
opening the row rather than by reading the count — `docs/agents.md`, *read the first three
findings of every new tool's first run*.

### Three smaller things worth keeping

* **A family resemblance is not a kind.** The battle prompt's thumb-up and thumb-down are the
  *same two pictures* as the yes/no box's and a *different kind* — `Battle_PromptAnswered`'s
  records are 4, `Ui_ConfirmClicked`'s are 5. Ours had been filed `left-press`, moved to
  `left-release` by the branch that found `Ui_OkButtonClicked` waits for the release, and is
  neither.
* **A two-sided check has a blind spot exactly between its sides.** `arms.rs` asserts every
  record has a marker and every marker has a record. `Map_HoverUnitTarget` had **neither**, so
  the arm a player reported, which C61 then built, was invisible to both directions of the
  check written to count it.
* **`docs/input.md` said kind 2 was *"one pair, a setup-page scroll"*. It is 23 records over
  seven handlers** — a true statement about one table promoted to a statement about a kind,
  which is the `[V]` failure `CLAUDE.md` warns about, in the document that was itself the
  remedy for the last one. The cure is `tools/oracle/kinds.js`: the counts in that table are
  now generated from the exe, and the script refuses to print anything until two spot checks
  against handlers named from call sites pass.

**What this branch did not do**, said at the loop rather than left silent: our screens declare
a kind for about forty of the original's 332 input records. All five kinds are built and
`Kind::Held` reaches nothing, because all seven of its handlers are skirmish and multiplayer
setup pages this engine does not have.
**C149 — The seam's stated reason was false, and checking it cost fifty
sacks a county a season.**

C137's second finding, closed. `crates/l2-game/tests/differential.rs` measured that the
original's unowned counties 1 and 3 go 71 → 121 and 57 → 103 across `old_turn.sav →
battle-before.sav` where ours went 71 → 71 and 57 → 53 — **50 sacks short, each, every
season**. Phase 1 ran `Kingdom::run_neutral_farms` with `l2_kingdom::ai_farm::NoMarket`,
and `NoMarket` carried the reason at the type:

> *"there is no stall yet, so every style's opening shopping cascade is refused and the
> county farms what it already has."*

**The stall was there. The money was there. Nobody had opened the file.**

`Ai_BuyGood` (`0x004A4B12`) is three gates, and the fixtures answer all three:

```c
if (g_counties[county].merchantCount != '\0') {          /* +0x1A4 — the stall  */
    price = base + max(1, Pct(base, g_units[+0x1A5].morale));
    if (((realm != 0) || (price * qty <= g_counties[county].purse)) &&   /* +0x1F4 */
        ((realm == 0) || (price * qty <= g_realms[realm].gold)))
        Merchant_Trade(0, qty, good, price, base, realm, county);
}
```

`+0x1A4` is non-zero on every county holding a merchant, in all six one-turn-apart saves.
`+0x1F4` reads **186, 297, 260** on county 1 and **195, 316, 294** on county 3 across three
consecutive turns of the battle game, and 436 on siege county 3.

**Where the money comes from, and the sentence in `docs/symbols.md` that hid it.**
`Tax_CollectAll` (`0x0044B59B`) ends in a two-limb branch:

```c
if (realm == 0) g_counties[c].purse += g_counties[c].taxCollected;
else            { g_realms[realm].gold += take; realm.f0xF4 += take; realm.f0xF8 += take; }
```

`docs/symbols.md` describes that as *"credited to the owner realm's gold"* and stops, so the
`realm == 0` limb was missing from the file this project consults to decide what the binary
does. `Kingdom::tax_collect` dropped the take on the floor for months.

**And here is the uncomfortable part: `docs/symbols.md` was the only place it was missing.**
`docs/kingdom.md` §4.1 has carried `if (owner == 0) county.f1F4 += take;` **in its
pseudocode**, with a `[V]` paragraph underneath saying *"an unowned county banks its own tax
into `+0x1F4` rather than into any treasury, which is why the neutral tax ladder in §8.2
exists at all."* `l2_kingdom::ai`'s comment on that ladder says it too — *"nobody is
collecting it, though: `Tax_CollectAll` banks an unowned county's take into the county
itself"*. `County::purse`'s doc says it a third time. **Three documents were right and no
code did it.** That is `docs/agents.md`'s *a correct explanation sitting directly above the
omission it describes*, and it is the first instance where the explanation was in three
places at once — so *write it down* was not the missing step, and adding a fourth sentence
would not have helped. The same is true of `County_RecountMerchants`, which is in
`docs/kingdom.md`'s printed season-pass list and was in no pipeline.
**`+0xF4` and `+0xF8` are a third accumulator pair, not `Realm::trade_received_a`/`_b`,
which are `+0x10C`/`+0x110`; they are named and not ported.**

**The fifty is a computation, and the control is in the same fixture.** Grain's base price
is 2 (`g_goodsPrice`) and every merchant the shipped game creates has morale 100, so a sack
costs `2 + Pct(2, 100)` = **4 crowns**. The neutral grazing cascade offers 400, 200, 100 and
50 sacks in that order, whole lot or nothing, and takes the first the purse covers:

| save | county 1 purse | county 3 purse | 50-sack bill | bought |
|---|---:|---:|---:|---|
| `safeturn` → `old_turn` | 186 | 195 | 200 | **nothing** |
| `old_turn` → `battle-before` | 297 | 316 | 200 | **50 sacks each** |

Purse − 200 + that turn's tax lands on the after-save's purse **exactly**, both counties:
`297 − 200 + 163 = 260` and `316 − 200 + 178 = 294`. So the number is
`max(lot : 4 * lot <= purse)` over the cascade, and a constant of 50 would have been wrong
one turn earlier in the very same fixture. That is the difference between a fix that
generalises and one that fits.

**And it was checked somewhere else, because two fixtures agreeing about 50 would not have
settled it.** Sixty turns driven from `england-turn1.sav` — a different map, a different
game, counties this work never looked at — produce eight neutral purchases, and they are
**not all fifty**: county 3 takes the 50-sack lot out of 297 crowns, county 10 takes 100 out
of 497 (with the arable style's `+100` top-up in front of it), and county 7 takes the top
**400-sack** lot out of 2,003. Three different rungs of the same ladder, each the largest
its purse covers. A constant would have produced 50 in all three.

They are also *rare* — eight purchases in sixty turns, against 178 county-turns where a
neutral county had a stall at all — because the cascade needs `grain < 100` **and** a
merchant standing in the county on that turn. A neutral county's purse therefore climbs a
long way between visits; the sixty-turn run tops out at 22,535 crowns. That is the
original's behaviour and not a leak: nothing in the binary ever spends a county purse except
`Merchant_Trade`, and `County::purse`'s only other writer is the style-0 top-up.

**What it took to build, all of it in the binary's own order.**
`County_RecountMerchants` (`0x00451061`), season pass 22, which was not in the pipeline at
all — it writes the stall; `Tax_CollectAll`'s realm-0 limb; the four county bytes carried
through `l2-scenario` (a save's stall must be *imported*, because phase 1 runs before the
recount does); and `CountyStall`, which is `Ai_BuyGood`. The neutral arable style's
`purse += 100` was already written down in `neutral_purse_top_up` and **reported rather than
applied**, with a comment deferring it to a caller that did not exist — `lay_out` applies it
now.

**And the defect underneath, which is the part worth carrying.** Wiring the cascade made
county 3 end eight sacks *low*. `crate::trade`'s port of `Merchant_Trade`'s tail called
`ration::apply` twice, and ours debits the store — where `Ration_Apply` (`0x0044DF5F`) has
**no store subtraction anywhere in it**, on either of its two passes over the ladder. Every
trade at the merchant made the county eat two extra meals on the spot. It had survived
because its only caller was a person clicking a stall, which no test drives against a
fixture; the neutral cascade gave it a caller the differential watches and it showed up the
same hour, as two helpings of four sacks.

That defect had also written itself into the record. `docs/bugs.md` **B11a** explained that
the unowned county's negative store *"is then erased by the very next statement… the bug is
worth free crowns rather than a visible negative number, which is presumably why it has
never been reported"* — careful, mechanical, and **reasoning about a defect of ours as
though it were a rule of the game's**. A test asserted the erasure. Both are corrected; the
store really is left negative.

> **A stated reason that nothing checks is the same failure whether it appears on a screen
> or at a seam.** `NOT SIMULATED` (C120), the font comment (C107) and `INDUSTRY / NOT DRAWN`
> (C136) were all prose that read as a decision and was never a measurement. This one cost
> fifty sacks a county a season for as long as it stood, and the check was one `grep` of a
> save file at `+0x1F4`.

Result: `MOVED_AGREE_TOTAL` 243 → **247** of 279, `AGREE_TOTAL` 877 → **881** of 932, and
both `county.grain` and `county.grain_available` divergences gone on both counties. The
ablation is stated at each test and was run: reverting phase 1 to `NoMarket` puts the
baseline back to exactly its four old rows and 243.
---

**C150 — A list index and a plane-3 number that both read `2`
were two and one, and the mercenary was painted on the one tile of the town the
original's overlay pass never visits.**

A player: *"I haven't seen any mercenary icons on the town square yet."* The
feature was **not missing.** `crates/l2-view/src/campaign/mod.rs` had
`MERCENARY_MARKER_FRAME = 0x81` and `screens/map/mod.rs`'s `draw_flags` blitted it,
gated on `county.mercenary_offer`, with a comment that named the right quadrant:

```rust
// `county.mercenaryOffer != 0` puts frame 0x81 on the north-east
// quadrant — a standing band, advertised on the map.
if let Some(&ne) = town.get(1) {
```

**Everything in that comment is true and the line under it is wrong.** The
quadrant `Sprite_TopIt` (`0x004071A0`) tests is `tile.part & 0xf`, plane 3,
which `l2-formats` documents as `dx + W * dy` from the block's north-west corner
— `[V]`, 10,971/10,971. For a 2 × 2 town that makes quadrant **2** the tile at
`(x, y + 1)`, which is the **third** tile in index order. `town()` returns tiles
in index order. `town.get(1)` is quadrant **1**, `(x + 1, y)`.

The offset was wrong in the same line. The two town arms are the same shape and
set different offsets, and only one had been read:

```c
part == 0:  zoom 0 (+0x1A, -0x1C)   zoom 2 (+6, -0x15)   local_c = 2
part == 2:  zoom 0 (+0x10, -0x12)   zoom 2 (+6, -0x15)   local_c = 0
```

so the marker went through `Zoom::flag_at` and landed ten pixels right and ten
pixels up of where it belongs. `Zoom::mercenary_at` exists so that the two
cannot be confused again, and `campaign::draw_mercenary_marker` is its own entry
point for the same reason.

**The third source is the one that settles it, and it never reads `part` at
all.** `County_FindTownTile` (`0x00467FD1`) sweeps the grid in index order,
counts the county's `flags & 0x40` tiles, and sets **bank bit `0x80` on the 0th
and the 2nd**. `FUN_00405EB5` is `if (tile.bank & 0x80) Sprite_TopIt(...)`, so
bank `0x80` is the only gate on the pass running at all: the original does not
*visit* the tile we were painting. Two of the town's four quadrants are silent
and we had chosen one of them.

Three things worth carrying:

* **A number that indexes a list and a number that names a position are the same
  integer with different arithmetic behind them**, and nothing in the type system
  tells them apart. `MapScreen::town_quadrant(ctx, county, part)` now computes
  the tile from the `dx + W * dy` rule, so the *quadrant* is the argument and the
  list index never appears.
* **The comment was right.** This is the shape `docs/agents.md` records under
  *a correct explanation sitting directly above the omission it describes* — the
  prose named the north-east quadrant, a reviewer would nod at it, and the code
  under it did something else. What caught it was not reading the comment harder;
  it was sweeping all 44 shipped maps and asking the bytes.
* **Absence of a report is not absence of the feature.** The handoff on
  `armoury-walker-village-merc` had already established, by reading
  `Village_Draw` and `Village_Animate` in full, that **there is no mercenary in
  the village at all** — the "town square" the player means is the county town on
  the campaign map. A brief written from the player's words alone would have had
  somebody adding a figure to `screens/village.rs`, where the original has none.

**And the words, which were the other half.** `CLAUDE.md` rule 6: the map's
marker is a picture with no text on it, and the only place in `Lords2.exe` that
says what it *is* is `TileInfo_Draw`'s tail —

```c
if ((g_pickedTileFlags & 0x80) == 0) {
  if ((g_pickedTileFlags & 0x40) != 0 && county.mercenaryOffer != 0) {
    Pl8_DrawFrameClipped(g_flagsSheet, 0x81, 0x32, R * 0x10 + 0x9c);
    FUN_0040328e(0x1e, 0x3b, 0x68, R * 0x10 + 0xa0, 0x140, ...);
  }
}
```

`L2.eng` 30/59 is *"Mercenaries are available for hire in the county."* and
`TileInfo_Draw` is its **only** consumer. The tile half of `screens/info.rs` drew
none of the group-30 ladder; it now draws the county-town arm — 30/7 *"County
town."*, 30/27, `Icon_tmp.pl8` frame `0x1B` — and that tail. A player who has now
*seen* the figure has somewhere to go and read what it means.

Two smaller corrections fell out of reading the arm:

* **`BODY_WRAP` was one number where the binary has two.** `UnitPanel_Draw`'s
  five wrapped draws pass `0x120` and `TileInfo_Draw`'s three pass `0x130`. The
  constant had been read off a group-31 call site, documented with that call site,
  and used as though it belonged to both halves. `TILE_BODY_WRAP` is the tile
  half's.
* **The tile half's headings are `&g_fontHeading`.** The unit half's use
  `Pen::eng`, which is the *body* font, at the same slot. Not fixed here — five
  call sites in a half this change does not touch — but recorded, because it is
  the kind of thing that reads as a font choice rather than as a divergence.

---

**C151 — three sidebar reports, all three already fixed, and the two that
had no test between them.**

Three player reports were sent together because they are one shape — a `Ui_DrawDelta` on a
produce row, which is the signed forecast for the season about to begin:

> *"Sidebar doesn't show grain being planted as a negative number."*
> *"The figure is missing in the sidebar — it draws the serf reclaiming, but not the +1."*
> *"I right now have −11 cattle. If I move it so the people are eating cattle, it still says
> −11."*

All three were the **tail** of an estimate pass whose search loop had been ported without it,
and all three had been repaired — C123 (grain, `Grain_LabourEstimate` `0x0044D374`), C128
(cattle, `Herd_LabourEstimate` `0x0044DD4D`) and C129 (reclamation, `Field_ReclaimEstimate`
`0x0044C278`). Verified on `main`: painting four fields and reading the sidebar at the sowing
turn draws `-20 ` in `0xF9` on the produce plate, and the herd forecast moves when the ration
split moves.

**So the finding is not the fix. It is what the fix left behind, and there are three things.**

**One: the comments that said the work had not been done outlived the work by a day, in the
function that does it.** `county::draw_produce_rows` carried, ten lines above a `match` that
reads all three fields, *"Only the cattle row draws one … neither is computed anywhere in this
workspace, so neither row can draw one yet."* Its doc comment carried *"this workspace never
computes it"*, and `screens.rs`'s cattle test carried *"nothing in this workspace computes
it"*. Every one was true when written and every one is an instruction to the next reader not
to look. This is *a document that promises "until X" keeps promising it long after X* with the
tense removed — no *"until"*, no *"for now"*, just a statement of fact that expired — and it is
the third time on this project that prose survived the condition it described.

> **A comment that says a thing is not done is a claim with an expiry date, and the commit
> that does the thing is the only moment anybody will ever be in a position to strike it.**

**Two: the report that started it was the one with no test.** Cattle got
`the_cattle_forecast_follows_the_labour_it_depends_on`; reclamation got
`the_reclamation_forecast_counts_fields_finished_not_work_done`; **grain got none at all**, at
either layer. `land::grain_preview` had zero callers in any test in the workspace. Three
repairs in one evening, described in the branch as *"one fix repeated, not three
investigations"* — and the repetition is exactly what let the middle one ship untested, because
the two neighbours reading as covered is what covered reads like. The new tests are
`the_grain_forecast_is_the_sowing_loss_the_player_reported` (the four seasonal arms) and
`the_grain_row_draws_its_sowing_loss_from_the_brush_to_the_pixel` (the road, brush to glyph).

The second is worth the extra cost for a measurable reason: **its two ablations fail at
different assertions.** Delete `strip_delta` and it fails at the glyph search; delete
`grain_preview` and it fails one line earlier, at the simulation's own `shown < 0`. A test that
set the field by hand — which is what the cattle test does, correctly, for a test about
`Ui_DrawDelta` — cannot tell those two apart, and the defect being repaired was the second one.

**Three: the cattle question was never only about the sidebar, and the second half is
answered.** *"I had lots of milk maids with low herd crowding and we were only getting 1 cow,
and if I added more milk maids they were idle."* Both halves are `Herd_LabourEstimate`'s search
loop, which assigns the **fewest** workers that reach the best `births − deaths` — a strict `<`
on the running best. `land::herd_labour_estimate` documented the closed form as *"about
`6 * herd`"* and marked it `[I]`. Measured over every herd size 1 … 400 in all four seasons:

* **six a head is a true bound** and now a `[V]` assertion, because that is where
  `PctOf(labour, herd * 3)` hits its 200 % cap and births stop rising;
* **it is a bad estimate of where the answer lands.** `births = herd * birthRate / 10000`
  truncates, so on a small herd the integer stops moving long before 200 % and the first argmax
  wins: a herd of five tops out at **15** milkmaids — three a head, not six — and a herd of one
  at **1**. That is the player's county, and the blue idle ring is that ceiling being hit.

And *"only getting 1 cow"* is the same truncation from the other end: the rate is applied to
the **herd**, not to the pasture, so lowering crowding raises the percentage and not the count.

**A quirk fell out of measuring it, and it is the original's.** The small-herd birth bonus is a
step — `+10000` below 5 head, `+5000` below 10, `+2000` below 25 — and at every one of the three
boundaries the step down is worth more than the animal that crosses it. Fully staffed at low
crowding in spring: **4 cows → 7 calves, 5 → 4; 9 → 10, 10 → 6; 24 → 16, 25 → 10.** Reproduced
and pinned (`docs/bugs.md` B98); a taper would be ours.

**One repair that is not a comment.** `field::refresh_estimates` carried
`// 's tail — the third of the evening` and `//  C129.` — two backticked spans had been eaten
out of the comment before it was ever committed, leaving a sentence with no subject and a
citation with no document. The citation lint could not see it, because a `C129` with nothing in
front of it still resolves.

---

**C152 — The menu bar's shield row is a turn clock, and
we drew half its guard.**

A player: *"I think in the original game the shield icons at the top meant that
players hadn't ended their turn."* He was right, and his recollections of *what the
game did* remain unreversed.

`Screen_DrawMenuBar` (`0x00419C78`) draws one `Misc_cty` banner per realm under a
guard with **two** clauses:

```c
if ((g_realms[i].strength != 0) && (g_realms[i].aiStep < 999)) {
    Pl8_DrawFrame(g_miscCtySheet, g_realms[i].shieldIndex + 0x55, slot * 0x10 + 0x10e, 4);
    slot++;                          /* only when drawn: the row compacts left */
}
```

`draw_menu_bar` in `crates/l2-game/src/screens/map/mod.rs` tests `Realm::in_play`, which
*is* `strength != 0`, and nothing else. So no shield ever vanishes.

**`aiStep == 999` is "this realm's turn is over"**, from four sites: `Turn_End`
(`0x0043AC23`) writes it the instant the button is clicked; `Turn_BeginPlayersTurn`
(`0x0049B6D3`) clears every realm to 0 at the top of phase 4; `Turn_AllRealmsDone`
(`0x0049B762`) is phase 4's exit condition; and `FUN_004479E9` writes it for a
**remote** seat. The detail that settles intent rather than inferring it: `Turn_End`
also raises `DAT_0056D6A0`, and that flag is half of `Screen_DrawMenuBar`'s own
repaint guard — **the only reason the button touches it is to make the shield go.**

**What is worth carrying is that this gap was already written down, in the file, in
the right place, and it did not cause the work to happen.** `map.rs` carried, twenty
lines from the loop: *"Two other things read the same flag and we reproduce neither
… `Screen_DrawMenuBar`'s banner loop is `strength != 0 && aiStep < 999`, so each
realm's banner vanishes from the menu bar as that realm finishes its turn."* That is
a third instance of `docs/agents.md`'s *a correct explanation sitting directly above
the omission it describes* — and the first where the prose names the **guard clause**
it then does not write. The two siblings are `Screen_DrawEndTurn`'s missing caption
(which we do reproduce) and `FUN_0041A639`'s turn timer (which we do not).

> **Superseded by C247:** the machine now waits in phase 4 as the original
> does, and the menu bar's guard is the literal `aiStep < 999`.

**And the fix is not the literal clause**, which is the part a careful reader gets
wrong. Our turn model inverts the original's: its phase 4 *is* the interactive phase,
with the human parked at `aiStep == 1` while the AI steps behind him; ours parks the
player on the map with the machine at phase 1 and runs 1→7 inside one End Turn press,
so between turns **every** realm's counter is already ≥ 999. A literal `ai_step < 999`
draws no shields at all while the player is playing — the defect inverted. The exact
mapping is the one `map.rs` already found for the End Turn caption:
`turn::turn_in_flight` **is** the human's `aiStep >= 999`. `Realm::turn_done()` is the
wrong instrument here for a different reason — it short-circuits on `is_human`.

**What was built.** `l2_game::turn::realm_turn_ended` carries that mapping —
between turns nobody has ended; inside one the person has, and each AI realm has
when its own `ai_step` says so — and `draw_menu_bar` skips a realm on it. The slot
now advances on every banner the loop *draws*, as `local_c` does, rather than on
every frame that happened to load. The test that holds it
(`screens.rs::the_menu_bar_shields_are_the_realms_still_to_move`) opens on the
trap: every living realm's shield **must** be up during the person's own turn with
every counter at or past 999, so the literal port goes red on its first assertion.
Its expected pixels are built from `Screen_DrawMenuBar`'s own literals — frame
`0x55 + shield`, `x = 0x10E + 0x10 * slot` — and never through the function under
test. `FUN_0041A639`'s turn timer, the third reader of the flag, is
C158.

---

**C153 — the `Industry` record base is county `+0x294`, and four
bytes of Ghidra's guess invented an off-by-one that four places repeated.**

`docs/draws-map.md` §5.5 says the four sidebar industry forecasts each read
*"the record above the commodity its row is for"*, and that the wood row's
`0x2F0` is *"one whole record past the end of a four-record array"* — either an
off-by-one in the original or a wrong base in `docs/records.json`, unsettled, and
named there as a prerequisite that is *"its own job"*. It is the second, the row
in question is stone rather than wood, and there is no off-by-one anywhere.

**The base is `+0x294`, stride `0x18`, four records closing exactly on `+0x2F4`.**
`docs/records.json` says `+0x290` and is four bytes low. Its *absolute* offsets are
all correct, because its field offsets are compensatingly `+4` — which is why the
error never fired anywhere but here, where a fifth field exists that the short base
cannot hold.

Three readings settle it and none is a document's:

* **The span.** Every raw county address in the decompilation used with a `*0x18`
  stride is one of ten, `0x53fc44 … 0x53fc58`; against `g_counties = 0x0053F9B0`
  those are county `+0x294 … +0x2A8`, and the last is four bytes wide. `0x2AC −
  0x294 = 0x18` — **the observed field set spans exactly one stride, with no slack
  at either end.** A base of `0x290` cannot hold `+0x2A8 + c*0x18` at all. This is
  a self-verifying invariant in the instruction stream and needs no save to run.
* **The array's end.** `levySurcharge` is at `+0x2F4`. Base `0x294` ends the array
  exactly there; base `0x290` ends it at `0x2F0` and leaves a four-byte unnamed hole
  which is **precisely the word the stone row reads**. The hole was the evidence for
  the overrun, and the hole was the wrong base's own footprint.
* **`records.json`'s own comment refutes itself.** It reads *"The 0x18 stride is
  confirmed by the byte quad at `+0x04..+0x07` repeating at county `0x294`,
  `0x2AC`, `0x2C4` and `0x2DC`."* Those four addresses **are the four record
  bases.** The measurement was right and was written down against the wrong base.

The two ends agree with no residue. **Painter side:** the four `Ui_DrawDelta`
operands are county `0x2A8`, `0x2C0`, `0x2D8`, `0x2F0` — an exact arithmetic
progression of `0x18`, one per commodity, each `record[c] + 0x14`, drawn by
`FUN_0041062E` wood, `FUN_00410502` iron, `FUN_004106C4` weapons, `FUN_00410598`
stone. **Producer side:** `Industry_LabourEstimate`'s tail writes
`*(int *)(county * 0x300 + 0x53fc58 + industry * 0x18)` — the same expression — and
`County_RefreshEstimates` passes the commodity index. So every row reads **its own
commodity's own record**, and `Industry::next_season` is the record's last field at
`+0x14` rather than, as C136 put it, *"the head word of record `c + 1`"*. C136's
arithmetic was right; its sentence about the layout was not.

**County `+0x290` is not in the array.** It is the standalone `weapon_type` byte —
C136 established that from `&g_weaponCost + county[+0x290]*8` and `FUN_004106C4`'s
frame — and Ghidra swallowed it into `industry[0]`. That one absorbed byte is the
entire origin of the "record above" story, which then propagated into
`docs/records.json`, `docs/draws-map.md` §5.5,
`l2_kingdom::county::Industry::next_season`'s doc table and
`l2_game::screens::county`'s header, none of which had looked at it again.

This is `CLAUDE.md`'s `[V]`-is-a-claim warning arriving for the **third time this
week in `docs/draws-map.md`** — after C135 (three painters named in the wrong order)
and §5.13 (a row right and stale). C124's lesson was aimed at `docs/formats/`; the
campaign-map audit has now earned the same warning, and the pattern is that a
document assembled from decompiler output inherits the decompiler's struct guesses
without ever saying that is what they are. **A Ghidra field name is not evidence.
The instruction's operand is.**

**A fourth reading is the original's own saves, and it is the one that runs.**
`crates/l2-scenario/tests/import/main.rs` computes, for every county of every save on
this machine, the number `Industry_LabourEstimate` writes from **record `c`'s**
guards and workers, and requires county `+0x2A8 + c*0x18` to hold exactly it:
**1,152 forecasts, 81 non-zero, and 343 where record `c + 1` would have given a
different number** — siege-lastturn county 4 stores 74, which is 93 woodcutters at
80%, not iron's 92 at 80% = 73. Stone is switched off in every save, so its word is
only checked at zero; that is the corpus's limit, not the reading's. Putting the
importer's base back to `0x290` turns it and two older tests red.

**The rows were drawn from the right field and a loaded game drew none of
them.** `ebf8dd5` draws all four from `c.industry[commodity.index()].next_season`,
and because our `Industry` is a plain struct indexed by commodity, the bad base
could not reach the value — *that* part of the hand-off's worry was unfounded. But
nothing filled the field on load: the importer did not read the word, and the
estimate round that writes it runs at the end of a season. Measured on England
turn one before the fix: fourteen counties, fifty-six forecasts, **all zero**,
which `Ui_DrawDelta` with `mode == 0` draws as nothing. This is C142's defect
exactly — fixed at the producer, never at the load — and it is fixed the same way:
`l2-scenario` now reads `+0x2A8 + c*0x18` into `Industry::next_season`, for C142's
reason that the original restores a memory image and does not recompute on load.
`a_loaded_game_draws_each_industry_rows_own_forecast_on_its_first_frame` asserts
the file's own number in the wood row's own band, and four distinct numbers each in
its own row. No save-format change: `next_season` is already carried.

**Not fixed, and the same shape:** the three farm rows' forecasts —
`herd_change_expected`, `grain_change_expected`, `reclaim_fields_finishing`, county
`+0x258`, `+0x22C` and `+0x20C` — are also zero on England's first frame, measured
in the same probe. Each needs its own invariant against the saves before it is
imported, and none was written here.

**And the Ghidra database still carries the old layout.** `ApplyRecords.java` has
not been re-run, so `tools/oracle/decomp/` will go on printing `industry + 1` for
wood's forecast until somebody does; the decompilation is where this error started
and it is the one place the correction has not reached.

---

**C154 — Building while the game is open: the launcher had
never launched the game, and the free fix protected only builds that follow a commit.**

The player, twice: *"game is closed. You cant rebuild with it open?"* Then the
requirement, once it was put plainly: *"we should be able to build new versions while
I have it open, and that the desktop icon should always open the newest version."* Two
promises, and both of them say *always*.

**What Windows refuses is not the link [V].** rustc links into `deps/` without
complaint. Cargo's last step removes `target\debug\l2-game.exe` to put the new one in
its place, and a running image cannot be removed: *"error: failed to remove file
`…\target\debug\l2-game.exe`"*, then *"Access is denied. (os error 5)"*, exit 101. It **can**
be renamed, and a fresh exe then lands on the original path while the old process runs
on from the renamed image. Every lock below is a hidden `PING.EXE` copied onto the path
under test, which locks the file exactly as a running game does and opens no window.

**Three mechanisms, measured, and they are not substitutes for one another:**

| mechanism | which builds survive a running game | always the newest? | cost |
|---|---|---|---|
| **`tools/run/play.cmd`** — build, then run a *copy* | every one, because nothing it starts ever locks the build output | **yes**: it builds first, and a failed build launches nothing | one 19 MB copy per launch |
| `build.rs` moves a locked exe aside (the default) | only a build that follows a commit, checkout, rebase or `git add` | — | nothing |
| `L2_ALWAYS_UNLOCK=1` — that move before every link | every one, even with the exe run directly | — | **every** build recompiles `l2-game`: 2.6–3.2s against 0.17–0.21s for a no-op |

**The middle row is the trap.** `build.rs` watches only the git directory's `HEAD` and
`index`, and emitting any `rerun-if-changed` replaces cargo's default, so an ordinary
edit relinks the binary without rerunning the script. Measured on a clean fingerprint:
locked exe, one touched source file, plain `cargo build -p l2-game`, **exit 101**. The
same lock with the switch: moved aside, exit 0, and the stand-in still running from the
renamed file. So the default is a safety net rather than an answer, and the switch is
a tax paid by every agent and every `cargo test --workspace` for good, to cover the
minutes somebody has the game open. **The launcher is the primary mechanism** —
`docs/environment.md`, *Building while the game is open*.

**What was wrong in what had been written, every item of it stated confidently:**

1. `build.rs` said *"This is cheap and it is not a rebuild … Measured, not assumed"*,
   six lines below the paragraph that refuted it. It was deleted on `wip/build-unlock`,
   whose commit message records how the first deletion had silently failed.
2. *"5 to 7 seconds against 0.19"*, in two files. No repeated build reached 3.2s.
   **7.03s does reproduce — as the first build after an edit to `build.rs`, which
   recompiles the script too.** One early observation of a different event had been
   quoted as the price of every build.
3. *"every build sweeps every `l2-game.old-*.exe` … collected on the next build after
   the player quits."* A sweep runs when the script runs, which is the middle row of
   the table: not every build.
4. **The launcher could not pass an argument.** `play.ps1` declared `[CmdletBinding()]`
   and ended in `& $copy @args`, and an advanced script has no `$args`. Every argument
   was a binding error before the build even started: *"A positional parameter cannot
   be found that accepts argument '$LORDS2_DIR'"*. `l2-game`
   requires a game directory, so **the launcher had never launched the game** — and it
   was one message from being handed to the player as a desktop-shortcut line.
   `docs/plan.md` §3.1 already says it: *a development tool that is quietly broken is
   worse than one that is absent.* This one would have failed at the exact moment it
   was meant to prove itself.
5. And one of this branch's own, caught before it landed: *"the link fails"*, written
   into both files before the error had been read. The error names cargo's remove step.

**A measurement trap worth keeping [V].** A build with `L2_ALWAYS_UNLOCK=1` leaves its
non-existent `rerun-if-changed` path in the unit's stored output, and cargo goes on
rerunning the script until a build *without* the switch re-emits a clean set. The first
"default" measurement on this branch was taken straight after a switched build: it
reran the script, moved the exe aside, succeeded — and was a measurement of the switch.
**The fingerprint is whatever the last run of the script emitted.** Flush it with a
plain build before measuring the default.

**The whole loop, end to end, through `play.cmd` [V].** The game was only ever run
with `--help` (usage, exit 2, no window), pointed at a directory that does not exist
(which `Vfs::push_layer` rejects before any window), or replaced by the hidden stand-in.
Hashes are SHA-256 prefixes, from the code as committed.

| step | result |
|---|---|
| edit, then `play.cmd --help` | exit 2, *"playing l2-game-live.exe"*; the copy is the fresh build (`2DE219…`), not the one before it (`DB8C56…`) |
| the same in a hidden real console, no redirection — how a shortcut runs it | exit 2 |
| a game held open *by the launcher*: `play.cmd -NoBuild -t 127.0.0.1` over the stand-in | `l2-game-live.exe` locked; `target\debug\l2-game.exe` **not** locked |
| while it runs: edit, `cargo build -p l2-game`, `cargo test -p l2-game --test press` | both exit 0, and no `l2-game.old-*` appeared — the rename played no part |
| edit, `play.cmd --help` again, the first game still running | exit 2, *"playing l2-game-live-1.exe"*; that copy is the build the launcher just made (`89C434…`), not the previous output (`509F4B…`) |
| a compile error, then `play.cmd --help` | exit 101, *"build failed - not launching."*; no copy made and every file's hash unchanged |
| stop the first game, then `play.cmd --help` | the launcher exited with its game; the next launch swept both old copies and ran a fresh `l2-game-live.exe`, identical to the build output |
| a `.lnk` holding the shortcut line, run exactly as stored, with a game directory that does not exist and has spaces in it | built, launched the copy, and the game's own error named the whole path intact — run from the repository and from `C:\Windows\Temp` alike, so *Start in* carries nothing |

**Why the stale file is renamed rather than the new one versioned.** Linking
`l2-game-<hash>.exe` would work, and it would break every shortcut already aimed at
`target\debug\l2-game.exe`. Renaming the *stale* copy leaves that path — and every
shortcut on it — exactly as it was.

**No test for either sweep; a shape instead.** Each sweep was two literals that had to
agree: the name `make_room_for_the_link` gives an exe it moves and the prefix its sweep
deletes; the names `play.ps1` copies to and the filter its sweep removes. The way
either goes wrong is those two drifting apart, and **that failure is silent on both
sides** — `build.rs`'s warning counts files it *failed to delete*, and a drifted pattern
fails to *match*, so the count stays at zero while the copies pile up. Each side now
derives both from one constant, so the drift cannot be written (`docs/agents.md`,
*Prefer a shape that cannot be wrong to a check that notices when it is*). The
behaviour that is left was observed rather than tested: in `build.rs` a moved copy was
collected on the first rerun after its process exited; in the launcher a copy still in
use survived its sweep, the next launch took `-1`, and once the game had exited the
launch after that swept both. **[I]:** a test would have had
to fake a Windows image lock inside a build script under cargo, and could have caught
only the drift the constant removes — reasoned, not tried.

---

**C155 — The blank sign column is four pixels wide in `Ui_DrawText` and zero pixels wide
in the measure, and the tree documents the wrong function for both.** **[V]**

`crates/l2-game/src/shell/font/mod.rs`'s `SPACE_ADVANCE` doc says *"`FUN_004014F0`
special-cases `' '` before the table lookup and adds 4; `Glyph_Draw` adds nothing
at all for a zero entry, which is what makes `'@'` an invisible sign column that
still occupies its place in a column of numbers."* The conclusion is right and
the mechanism is not, and the two halves of that sentence contradict each other.

`Ui_DrawText` (`0x00402637`) **never calls `Glyph_Draw`** for a glyph-less
character:

```c
local_c = local_c - 0x20;
if ((&g_glyphWidths)[local_c] == '\0') { local_14 = 4; }   /* not Glyph_Draw */
...
g_drawX = g_drawX + local_14;  g_penAdvance = g_penAdvance + local_14;
```

So **every** zero entry — `' '`, `'@'`, `'` — advances four when drawn.
`Glyph_Draw` (`0x00402A14`) does return 0 for a zero entry; it is simply not on
the path. The **measure**, `FUN_004014F0` (`0x004014F0`), is the one that
distinguishes them: it adds 4 for `0x20` alone and **nothing** for any other zero
entry. A string containing `'@'` therefore draws four pixels wider than it
measures, which matters only where the original centres.

### `Ui_DrawCount` has no lead argument, and `Pen::count` had one

**`Ui_DrawCount` (`0x0041AB67`) hard-codes `'@'` and an empty suffix** —
`Ui_DrawNumber(value, '@', &DAT_004D41F4, x, y, font, colour)`, and `0x004D41F4`
is a NUL read out of the shipped `Lords2.exe` at file offset `0xD23F4` (the run
from `0x004D41F0` is `20 00 00 00 00 00 00 00`, so `Ui_DrawYear` style 3's suffix
is one space and `Ui_DrawCount`'s is empty). **[V]**

`Pen::count` took a `blank_lead: bool` and passed it to `Pen::number`, which maps
`true` to *no lead* and `false` to a space, and hard-codes a trailing `" "` either
way. Both answers were wrong, in opposite halves:

| our flag | sites | what it drew | where it was wrong |
|---|---:|---|---|
| `true` | 11 | `"1000 "` — no lead, invented space | **the digits four pixels left**; the noun right by coincidence |
| `false` | 6 | `" 1000 "` — lead, invented space | the digits right; **the noun four pixels right** |

The eleven include **the campaign menu bar's treasury**, which drew its digits at
`x = 500` where `Screen_DrawMenuBar` (`0x00419C78`) and `Ui_DrawCount` put them at
504 — C127's defect, unfixed at the one number a player looks at every turn. The
lost lead and the invented suffix cancel at the **noun**, which is why nothing
looked wrong.

**Fixed.** `Pen::count` no longer takes a lead: `shell::COUNT_LEAD` and
`shell::COUNT_SUFFIX` carry `Ui_DrawCount`'s own, and `Pen::count_with_noun`
takes a noun already chosen, for callers that keep an English fallback. All 17
`Pen::count` sites, and five more that had built `Ui_DrawCount`'s two draws by
hand, now go through it:

* `army.rs`'s treasury (`0x00417A80` area) and `job.rs`'s worker count — digits
  four left, as `true` was;
* `siege.rs`'s *N Seasons* (`Screen_SiegePrep`, `00420000.c:674`) — noun four
  right, as `false` was. The sentence's tail still lands at `0x50` plus the
  count's width, because the original saves `g_penAdvance = 0x30` across the call;
* `armoury.rs`'s troop count, `&g_fontHeading` — digits **and** noun four left,
  built as `"{held} {noun}"`;
* `battle.rs`'s two totals, `FUN_004224E7`'s `Ui_DrawCount(menTotal, 0x48, …)` —
  **upper-cased** the group 8 noun, so *"Total men"* was a line of `Fntl2_14.pl8`
  blackletter capitals, the illegibility a player reported of the title screen.

And one `Ui_DrawNumber` beside them: `UnitPanel_Draw`'s moves left,
`Ui_DrawNumber(left, '@', &DAT_004D4228, 0xF8, …)` with `DAT_004D4228` a NUL
**[V]**, now `Pen::number_in` with its own lead and suffix.

**The fallback font had to learn `'@'` first.** `crates/l2-view/src/text.rs` drew
a real at-sign for it, so a `Pen` passing the original's lead would have printed
`@1000 Crowns.` on an install with no `Fntl2_*.pl8`. It is now `BLANK` and still
advances its cell.

### The court was drawn in the wrong face

`Court_Draw` (`0x00416925`) passes **`&g_fontHeading`** to all four store values —
`Ui_DrawCount(gold, 0, 0xE0, 0x72, …)` and `Ui_DrawNumber(iron|stone|wood, ' ',
" ", 0xE0, y, …)` — beside labels that are also heading. We drew the values in
body, and the three materials with no lead. The suffixes are `&DAT_004D3F8C`,
`…90`, `…94`, each one space **[V]**. `shell::Face` exists so that a count can say
which face its call site names; `Pen::count_in(Face::Heading, …)` and
`Pen::number_in` carry it.

### Tests, each ablated

* `chrome_text::the_treasury_s_digits_start_one_sign_column_right_of_ui_drawcount_s_x`
  — the digits found **on row 6** in `Fntl2_14.pl8` at **504**, and *"Crowns."* at
  `504 + width + 4` = **547**. Every expected number is a literal from the three
  functions, not a constant of ours. Ablated: the old `"{value} "` string → digits
  found at **500**; `COUNT_SUFFIX` → `" "` → noun found at **551**.
* `chrome_text::the_court_s_stores_are_drawn_in_the_heading_face_at_court_draw_s_x`
  — gold and iron found in `Fntl2_22.pl8` on rows `0x72` and `0x90` at `0xE4`.
  Ablated: `Face::Body` → **not found**.
* `l2_view::text::tests::the_at_sign_holds_a_column_and_paints_nothing` — `"@1"`
  equals `"1"` drawn one cell right. Ablated: the bitmap restored → the first
  cell paints.

The row-pinned search is deliberate: a whole-canvas search returns the first
match in raster order, and a short number is usually a digit inside some other
number higher up.

### Measured and not fixed

**`Ui_DrawCount`: 80 call sites, not 81.** 80 `CALL 0x0041AB67` in the shipped exe
and 80 call lines in the decompilation. `docs/draws-map.md` §5.12 said 81 and a
brief quoted it. **Faces: 78 body, 2 heading** — 70 name `&g_fontBody` at the
call, 8 are inside `FUN_004224E7` whose three callers all pass `&g_fontBody`, and
the two heading ones are the court and the armoury above. Our 22 reproductions
account for about 26 of the 80 original calls; the other ~54 — the county job
and farm panels (`00410000.c:1092–1420`), the tile panel's rows (`4649–4982`), the
message scrolls (`00470000.c:2087–2300`) — were **not traced** to a draw of ours
in this pass. **[I]** that they share the defect wherever we draw them by hand.

**`Ui_DrawNumber`'s suffixes, which C127 swept the leads of and not these.**
Every suffix pointer resolved to its bytes in the exe:

| lead | suffix | calls |
|---|---|---:|
| `' '` | `" "` | 76 |
| `'@'` | `""` | **37** |
| `'@'` | `" "` | 20 |
| `' '` | `" %"` / `"%"` | 6 / 5 |
| `'@'` | `"%"` | 5 |
| `' '` | `"- "` | 5 |
| `'('` | `")"` | 3 |
| computed | computed | 4 |
| `' '` | debug captions — `" h1"`, `" Dchk"`, `" divergances"`, … | 29 |

190 parsed, against **211** `CALL 0x00402F64` in the exe — 21 the corpus parse did
not reach, unexplained. Faces: 117 `&g_fontBody`, **44 `&g_font8`**, 13
`&g_fontHeading`, 3 `&g_fontSmall`, 2 `&g_font10`, 11 passed through. **`g_font8`
is a fourth face at 44 sites and this workspace loads three**; which file it is,
and which screens, is not established.

**Our `Pen::number` is unchanged: 25 sites, 19 `true` and 6 `false`,** still
dropping `'@'` and still inventing `" "`. By the census, `'@'` is the lead at 62 of
190 and the empty string is the suffix at 38. Each needs its call site read,
because a caller that chains a sentence off the return moves when either changes.
`Pen::number_in` is the shape.

* **`Font::width` charges 4 for `'@'` where `FUN_004014F0` charges 0.** Only
  visible under centring; no centred draw of ours passes `'@'` — by search, not by
  test.
* **`UnitPanel_Draw`'s year formed is `Ui_DrawYear(…, style 0)`**, which appends
  `L2.eng` group 26's *"AD"*; `info.rs` draws the bare number. Rule 6.
* **`battle.rs`'s roster rows still upper-case their troop nouns** — the same
  blackletter capitals the totals had.

**The reports that started this were stale.** *"Still placeholder font in the top
right for gold and summer"*, the illegible build stamp and the illegible title
were all fixed by `c06b13b`; all four render correctly at `5338fe7` and were
looked at. `build_id.rs` exists to make that checkable from a screenshot — read
the stamp off the report before writing the brief.

**Superseded by C157, below:** *"Our `Pen::number` is unchanged"* was true when written.
The method is now deleted, and each of its 25 sites has been read against its original.

---

**C156 — The click is two sites, not four.**

**Written in two sittings with a restart between**, and the second sitting
compiled, wired and tested what the first could only record. The evidence below
was `[V]` from the start; the click it was written for now sounds, and
`tests/click.rs` asserts when it does not.

`docs/audio-triggers.md` closes with a correction it is proud of:

> *"The pointer click is not one call site behind one hit-tester. It is four,
> behind three … whoever builds the shared widget layer has **three** functions
> to reconcile, not one."*

**It is two, behind one.** `FUN_0040D6AD` and `FUN_0040D7B8` — the other two
sites — are the decrement and increment arrows of a **slider widget that the
shipped game never instantiates**. Their only caller is `FUN_0040D3F5`, the
slider's hit-tester, whose sibling `FUN_0040D271` is its painter
(`g_systemSheet` frames `0x4A`, `0x4B`, `0x4C` — two arrows and a thumb).
**Nothing in `Lords2.exe` calls either.** `[V]`, from the player's own
executable:

| scan over the image | `FUN_0040D3F5` | `FUN_0040D271` | control: `Widget_Test` |
|---|---:|---:|---:|
| `E8` rel32 CALL, all of `.text` | 0 | 0 | **36** |
| `E9`/`EB`/`0F 8x` jumps, all of `.text` | 0 | 0 | — |
| absolute dword, whole image | 0 | 0 | 0 |

**The control is the point.** `Widget_Test` has 36 callers and scores zero on the
absolute scan, because this binary calls with `E8` rel32 — so a bare
absolute-address scan finding nothing is not evidence of anything. Run the
control, every time.

Two lessons, and the second is the one worth carrying:

* **A correction is a claim and inherits every obligation a claim has.** This one
  replaced a true sentence — *"one call site, because the whole game shares one
  hit-tester"* — with a false one, and it was more confident than what it
  replaced. `CLAUDE.md` rule 4 does not exempt the correction log.
* **Counting call sites is not counting reachable call sites**, and
  `docs/audio.json` had no way to say so, because its `dead` column was asserted
  empty. That assertion is right to exist — a bucket that fills quietly stops
  being a finding — and these are the first two entries it should cost a decision
  to add.

A detail worth keeping even though the widget is dead: inside `FUN_0040D3F5` the
**two arrows click and the thumb drag does not** (`FUN_0040D5A0` is gated on
`g_mouseLeftDown` and plays nothing), which is the same rule `docs/input.md` §5
already records for drags.

**And what the click actually is**, which `docs/input.md` §5 had right all along
and `docs/audio-triggers.md` did not: `Sound_RestartSlot(1)` — `click3.wav`, slot
1 of *both* banks — from `Widget_Test`'s **kind-4** and **kind-5** arms, both
guarded by `g_mouseLeftPressed || g_mouseLeftDoubleClick`, **on the initial press
only**. The auto-repeat's later pulses are silent, kind 2's toggle is silent, and
`Hotspot_Test` and `Ui_OkButtonClicked` — the majority of the interface — are
silent. `[V]`, `0x0040DA1E`. Getting that wrong is audible in a way the trigger
count cannot see: a spinner that clicks thirty-three times a second is the same
"one reproduced trigger" as one that clicks once.

**The blocked 55, with the second column**, because it is the part that dies
otherwise. Weights are distinct install `.wav` files each group can reach:
battlefield 25 sites / ≤17 files (the 66 troop-cry files are filed `missing`, not
blocked); Smacker 8 / ≈0 new; sibling voice tables 6 / ≈32; the field brush 5 / 3;
**the hit-tester 4 / 1, of which 2 are dead**; the battle verdict 2 / 1; the two
delegated painters 2 / 0 new; **the chained takes 1 / 27**; the mercenary offer
1 / 12; the lord sting 1 / 4. The group to take next is the **chained takes** —
one site, 27 files, the largest files-per-site ratio in the inventory, and both
halves of what it needs already exist in shape (`Mixer::is_playing`, and a
`Director` that already keeps per-tick memory).

**That proposal was wrong about its blocker, and reading the call site showed
why.** `FUN_004B3ACD` has one caller — `Msg_DrawWindow`'s categories
`0x05`…`0x09` branch — and its cursor is reset in one place, `Tip_Show`. Those
categories are the **tip screens**, and `Tip_Show` is the only function in the
original that posts one. Our engine posts none. So the chain is not blocked on a
cursor; it is blocked on a screen, and **it took a reproduced claim down with it**:
`Msg_DrawWindow#24`, the same branch's first line, had been `reproduced` since the
narrator landed, and thirteen tip clips were in the *"543 reachable"* because a
name-driven loop resolved their names. Both are corrected — 51 of 143, 560 of 771.

The lesson is the one `docs/audio-triggers.md` already carried about the ninth
primitive, pointed the other way: **a count measured by resolving names measures
the names.** The test that produced 543 drove `message_voice` over every group
in the bands, which proves a file exists for each and says nothing about whether
the game can post the message. Only the tip band has been checked; the rest of
the 530 has not been re-audited against what actually posts.

Two smaller corrections from the same reading: the chain was said to be *"why
`S010_13.wav` exists"*, and that clip is `g_msgVoiceS010`'s; and the lord sting's
table at `0x004E2470` holds four clips and a sentinel, not five lords.

---

**C157 — The original preloads five faces, and the fourth draws nothing a player sees.**

**`g_font8` is `Fnt_8.pl8`, and every use of it in the binary is a developer
read-out.** So no draw of ours was switched to it. **[V]**, from the bytes.

* **The loader.** `Res_LoadStatic` (`0x00499859`) hands record `n` of
  `g_preloadTable` (`0x004D9F48`, twenty-byte `{name[16]; size}`) to
  `File_ReadChunk`. Record 3, at `0x004D9F84`, is `"fnt_8.pl8"` with a size of 5,200.
  The arm that selects `&g_font8` for `n == 3` is `C7 45 FC B0 BF 5C 00`,
  `mov [ebp-4], 0x005CBFB0`, at `0x004998ED`.
  `tests/shell.rs::the_preload_table_names_every_face_and_record_3_is_g_font8`
  asserts both.
* **The uses.** `.text` holds 86 four-byte references to `0x005CBFB0`. One is
  that loader line. The other 85 are all `push` operands, inside six functions:
  `Net_DrawDebugOverlay` (`0x00423BA4`), `BattleDebug_Panel` (`0x00424992`),
  `FUN_00425314`, `FUN_00425487`, `FUN_0042563C` and `FUN_00425799`. Their
  captions are `" divergances"`, `" Dchk"`, `"FIGURE"`, `"GROUP"` and
  `" p1 rank"`. The decompilation agrees: 85 lines in `00420000.c`, one in
  `00490000.c`. `symbols.json`'s *"the battle overlay"* is half of it; the
  network overlay is the other half.
* **Loaded anyway.** `ShellAssets::eight` and `shell::Face::Eight` exist, and
  `missing_fonts` names `Fnt_8.pl8`. The one-baseline test runs over it, and it
  holds (all 150 frames have `0x0D == 0`, so the test's overhang-split half does
  not apply).

### The brief said four faces. The preload table has five.

Records 3…7 are `fnt_8`, `fntl2_9`, `font_10`, `fntl2_14`, `fntl2_22`.
**`Font_10.pl8` (`g_font10`, `0x005AEBA0`) is still not loaded**, and unlike
`g_font8` a player sees it. Its nine `.text` references are
`FUN_004100AF`, `FUN_0041023A`, `FUN_004103C5` (two), `FUN_00410502`,
`FUN_00410598`, `FUN_0041062E`, `FUN_004106C4` and
`CountyStrip_DrawCastleIcon`: the county strip's produce rows and castle cell.
`screens::county::strip_delta` draws them in `Fntl2_9.pl8` and says so.

It was not loaded here for a measured reason. Pointing `font::EIGHT` at
`Font_10.pl8` made the baseline test panic: a lowercase letter drew nothing
through `GLYPH_MAP`. The file is 3,342 bytes, and `pl8.md` counts 7 of its
frames as declaring rows. **[I]** It is not an alphabet under the shared table,
so loading it starts with reading `Glyph_Draw` against that file.

`g_fontSmall`'s nine references include one outside the strip:
`Screen_DrawEndTurn`'s `Ui_DrawCentred(4, 0, 0x1DE, 0x1CE, 0xA2, &g_fontSmall,
0x16)`. So `symbols.json`'s *"the county strip, and nothing else"* is wrong by
one. It is not edited here, and `docs/screens-county.md` §4 now carries all three
rows with their reference counts.

### `Ui_DrawNumber`'s 21 unexplained call sites are unreachable code **[V]**

There are 211 `CALL 0x00402F64` in the shipped exe and 190 parsed calls in the
corpus. The 21 missing calls come in two groups.

* **10 are in `Diplo_DrawLordCard`, past where Ghidra ends it.** Ghidra's body
  stops at `0x004175F2`. The code at `0x004175ED…0x00417896` follows an
  unconditional `jmp 0x00417896` at `0x004175E8`, which is the function's own
  epilogue.
  * Every call has lead `' '`, `&g_fontBody` and colour `0x20`.
  * Suffixes: `"t"`, `"p"`, `"m"`, `"r"`, `"s"`, `"a"`, `"o"`, `" ranked"`,
    `" strength"`, `" ally"`.
* **11 are in `Screen_DrawMenuBar` (`0x00419C78`), in three blocks.** The
  entry path skips all three: `jmp 0x00419D88` → `jmp 0x00419E22` →
  `jmp 0x00419ED4`.
  * Every call has lead `' '`, `&g_fontBody` and colour `0x3F`, at y 1 to `0x22`.
  * Suffixes: `" b phys"`, `" free"`, `" b page"`, `" free"`, `" mb virt"`,
    `" mb free"`, `" time"`, `" crc"`, `"end"`, `"test"`, `"max players"`.

No `rel32`, `jcc32` or `rel8` branch anywhere in `.text` targets `0x004175ED`,
`0x00419C86`, `0x00419D8D` or `0x00419E27`. No absolute copy of any of those
four addresses exists anywhere in the file. So the corpus's 190 is the whole
live population, and the decompiler was right to leave the 21 out.

### `Pen::number`'s 25 sites, each read — and the method deleted **[V]**

Every suffix pointer was resolved to its bytes in the image.

| site | original | lead, suffix | what was wrong → what moved |
|---|---|---|---|
| `armoury.rs` rack count | `Armoury_DrawRacks` | `'@'`, `""` | no lead: digits +4 |
| `army.rs` population, levy | `Screen_RaiseArmy` | `'@'`, `""` ×2 | digits +4 |
| `army.rs` happiness | 〃 | `'@'`, `""` | digits +4; **face icon unchanged** |
| `army.rs` price, wages | 〃 | `'@'`, `""` ×2 | digits +4; **both nouns unchanged** |
| `army.rs` weapon total | 〃 | `'@'`, `""` | digits +4; **noun unchanged** |
| `castle.rs` stone, wood | `Screen_CastleBuildPanel` | `'@'`, `""` ×2 | digits +4 |
| `castle.rs` garrison | 〃 | `'@'`, `" "` | digits +4 **and** *"troops."* +4 |
| `divide.rs` rows, band, parent total | `Screen_SplitArmyRows` | `'@'`, `""` ×5 | digits +4 |
| `message.rs` room | `Msg_DrawWindow` | `'@'`, `" "` | digits +4 **and** noun +4 |
| `message.rs` men | 〃 | `'@'`, `" "` | digits +4 |
| `merchant.rs` stock | `Trade_DrawPanel` | `'@'`, `""` | digits +4; **icon unchanged** |
| `merchant.rs` quantity | 〃 | `'@'`, `""` | digits +4 |
| `army.rs` rack stock | `Screen_RaiseArmy` | `' '`, `" "` | already right |
| `map.rs` year | `Ui_DrawYear` style 3 | `' '`, `" "` | already right |
| `supplies.rs` ×2 | `FUN_0041AEA2` | `' '`, `" "` | already right |
| `ratings.rs` score | `Screen_BattleMasterRatings` | `' '`, `" "` | **face**: heading, not body |
| `info.rs` formed | `Ui_DrawYear` style **0** | `' '`, `" "` | **missing 26/1 *"AD"*** (rule 6) |

**Counts: 21 fixed, 4 already right, and none of the 25 unexplained.** The
fixes are 19 leads, 1 face and 1 era.

**The pattern that hid it:** wherever the suffix is empty and text follows, the
lost `'@'` and the invented `" "` cancel at the text. So the words sat right and
only the digits were four pixels off. The two sites whose suffix really is
`" "` moved their words too.

`Pen::year` reproduces `Ui_DrawYear`'s four styles; all eight of its suffixes are
one space. `Pen::number` is gone. A choice the original does not offer cannot be
made correctly.

**Found on the same screens while reading them, and fixed**, because they are
the same defect built by hand:

* `army.rs`'s band count was `"{men} "` in the heading face. It is `'@'`, `""`.
* `siege.rs`'s engine percentage was `"{p}%"`, and its comment said no `Pen`
  could carry the lead. It is `'@'`, `"%"`.
* `divide.rs`'s daughter total was **two identical `text::draw_right` calls in
  our 5 × 7 font**, in highlight ink. It is `'@'`, `""` in body.
* `battle.rs`'s roster:
  * The rows were `n.to_string()` with no lead. `FUN_004224E7` passes `' '`,
    `" "`, so both columns move +4.
  * The `"(was)"` column was drawn in `font::DISABLED`, where the original passes
    `0x3F`.
  * The nouns are no longer upper-cased.

**`Font::width` charges `'@'` nothing** now, as `FUN_004014F0` does.

The draw audit's `OURS` map loses `number` and gains `number_in`, `count_in`,
`count_with_noun`, `text_in` and `year`. The old `number` key had also been
counting `page.number()` in `setup.rs` and `index.rs`, which draw nothing.
`draws-ours` goes 418 → 411.

### Tests, each ablated

| test | ablation | red with |
|---|---|---|
| `chrome_text::the_castle_s_garrison_and_its_noun_both_start_one_sign_column_right` | old `"{cap} "` | digits at 12, expected 16 |
| 〃 | suffix `" "` → `""` | noun at 51, expected 55 |
| `chrome_text::the_mercenary_price_line_moves_its_numbers_and_not_its_nouns` | old `"{price} "` | price at 112, expected 116 |
| 〃 | suffix `""` → `" "` | *"crowns to hire."* at 164, expected 160 |
| `chrome_text::the_unit_panel_says_the_year_an_army_was_formed_in_ad` | style 0 → 3 | *"AD"* not found |
| `chrome_text::the_battle_master_score_is_in_the_heading_face` | `Face::Body` | not found in heading |
| `shell::the_measure_charges_the_blank_sign_column_nothing_and_the_draw_charges_four` | `None => SPACE_ADVANCE` | 43, expected 39 |
| `shell::the_preload_table_names_every_face_and_record_3_is_g_font8` | `EIGHT = "Font_10.pl8"` | record 3 is `fnt_8.pl8` |

**Not tested on a canvas, and changed by reading alone:** `message.rs`,
`divide.rs`, `merchant.rs`, `siege.rs`, `supplies.rs`, `armoury.rs` and
`battle.rs`'s roster. The roster needs a pending battle report, and none of the
fixture-gated suites builds one with fonts loaded.

**Stale prose deliberately not edited:**

* `docs/plan.md:135` still describes `Pen::number`.
* `symbols.json`'s `g_font8` and `g_fontSmall` comments are incomplete, as above.

---

**C158 — The turn timer is a limit on the person's own turn, in single
player too, and the guard two documents gave it was half of an `||`.**

Found beside the shield row, which reads the same flag, and listed in C140 as one of
`Ui_DrawNumberRight`'s undrawn sites. Nobody had reported it and nobody had asked what
it was for.

**What it is.** **[D]** unless marked. A time limit on the person's own turn. The
setting is the custom game's *Time limit* drop-down, and the **single-player** page
(`g_setupPage` 7, `FUN_0041F86D(999)`) draws it with the other eleven;
`Setup_CommitOptions` turns the index into seconds through `g_timeLimitSeconds`;
`Setup_DefaultOptions` picks *no limit* for one player and *4 mins* for a network game;
`Campaign_LoadEntry` forces 0. So it is **not multiplayer-only and not a display** — a
single-player custom game with a limit chosen has a countdown that ends turns — which is
why this was built rather than routed to `docs/netcode.md`. Its network half (a
2.5-second restart delay, a ten-second `Turn_End` resend) is not ported, and would be
that document's to design.

**What happens at zero.** `Turn_Tick`'s phase-4 arm (`0x0049A010`) recomputes
`DAT_005440C8 = g_optTimeLimit − (timeGetTime() − _DAT_00568D9C) / 1000` and below zero
writes −1 and calls `Turn_End` — the End Turn button's handler, which ends **the local
player's** turn and nobody else's. A 30-second limit therefore ends the turn when **31**
seconds have passed, and `0` is never drawn. `Turn_End` dismisses an open message; from
the next frame `Screen_FrameInput` closes every screen whose arm carries the turn-ended
guard. The count restarts on the first frame of the person's next turn, in the same arm.

**Where it is drawn.** Not by a painter: `Battle_Frame` calls `FUN_0041A639` near the
end of its tail. `Misc_cty` frame `0x60` at (404, 430), and
`Ui_DrawNumberRight(DAT_005440C8, ' ', &DAT_004D41D0, 0x1A8, 0x1BA, 0x32, &g_fontBody,
0x3F)`. `&DAT_004D41D0` is `" "` **[V]**, read from `.data`; the function centres
(C119) and measures the whole buffer (C140), so it is `" 30 "` centred in fifty pixels.
Which screens it is drawn over is `DAT_004D2E80[g_screenId] == 0`, seventy bytes read
out of `.data` **[V]** with **one reader in the whole binary** — the timer's own
vocabulary: the map and its insets yes, the pages no.

**The guard was written down backwards.** C140's table row and `docs/draws-map.md` §5.11
both gave it as `g_optTimeLimit > 0 && aiStep == 999`. The clause is
`(DAT_0055403C < 1 || g_realms[g_localPlayer].aiStep == 999)`. `DAT_0055403C` is what
`Turn_End` writes and the restart clears, so it is 0 through the person's own turn and
the first half is what puts the timer up while he plays; the second half keeps the
frozen number up after he ends it. A port of the documented guard draws a countdown only
once there is nothing left to count. It is `docs/agents.md`'s *a true statement about one
branch, promoted* — the branch this time being one operand of an `||`. §5.11 is
corrected; C140's row is left for the integrator.

**The trap is the one C152 found, and so is the mapping.** Our
turn is the original's rotated, so nothing here reads `ai_step`. The person's
`aiStep == 999` is `turn::players_turn_ended` — new, because `turn_in_flight` is also true
for a battle raised on an ordinary frame, and `Turn_Tick` counts on under that prompt.

**What was built.** `crate::turn_clock`: the countdown as a state machine over a `Frame`
that reads nothing else, the screen table, and the two draws. `Machine::run_turn_clock`
and `Machine::draw_turn_timer`, because the original's call sites are the frame loop;
`MapScreen::update` carries the `Turn_End` out through the button's own `end_turn`,
because only the map starts a turn here; the phase-2 pump clears the restart flag as
`Turn_Tick` does before every assault. Session state on `Game` — not in the save, which
is `Setup_StartGame`'s own behaviour on a load, and not in the digest. `docs/arms.json`
`0x0049A010/turn-time-limit`; `docs/draws-map.md` 61 of 121.

**A defect came with it, and it is reproduced.** The count runs *before* the restart in
the same frame and the start is not moved while a turn runs, so ending a turn early and
waiting on a slow one can end the next turn on its first frame. `docs/bugs.md`
B99, **[I]** on reachability, and `docs/oracle-requests.md` §12
is the thirty-second observation that settles it.

**And a count in the inventory was high.** `docs/arms.json`'s
`0x0042FF10/force-close-on-turn-end` said twenty-nine arms close; there are twenty-seven
sites of the guard, twenty-six of which close. The timer makes that arm reachable in
single player for the first time; the pop loop reproduces it for the interval between the
clock's `Turn_End` and the map starting the turn, and the record stays `missing` for the
turn itself.

**Not reproduced**, each said in the module header: the count running on through the rest
of phase 4 after the click, and the timer hiding during phases 1 … 3 — both artefacts of
the rotation; the turn running behind a screen the guard does not close (ours waits for
the map); `0x13` closed by the guard (ours would push it straight back);
`FUN_004976A1`'s `+10` on an in-game load.

**Tests.** Eight in the module, driven by `Frame` values alone; two through a whole
`Machine` on the England fixture; one reading the table and the suffix out of
`Lords2.exe`. Every expected literal is the decompilation's, not the module's. Seven
ablations, each observed red: the guard as documented; the suffix emptied; the request
deleted; the person's turn read off his `ai_step`; the pop loop deleted; `0x0B`'s byte
zeroed; the restart moved above the count — which turns only the defect's own test red.

---

**C159 — the numbering tool skipped what it could not read, and its
first run over `docs/bugs.md` found a duplicate on `main` that nothing had.**

Merging six branches, the integrator closed three gaps in
`tools/decisions/corrections.js` by judgement. Two branches had written their
correction as a bare Markdown heading over its placeholder, which the tool did not
recognise as an entry, and both were rewritten by hand. A branch had written a
dead-code entry in `docs/bugs.md` with a `D` placeholder; the tool scanned for `C`
and `B` placeholders only, so nothing reported it, and it became D39 by hand. And a
branch's bug row, written as a placeholder, was invisible to `quirks_catalogue.rs`,
whose parser accepted digits only: the branch was green, and two tests went red at
merge the moment the row had a number. Assignment itself was `git grep -l | perl
-pi`, while the tool's own failure message said it was *"one command per tag"*.
**[V]**, all four, by reading the tool and the catalogue as they stood at `9cbd3af`.

**The three are one mistake.** Each check matched the good shape and passed over
everything else in silence, so a wrong shape was not a failure — it was an absence,
and an absence passes. C146 vanished the same way (C147). And for a numbered log an
invisible entry is worse than a missing one: the next free number is computed
without it, so the next assignment collides with it.

**What changed.** `docs/agents.md`, *The tool as it is*, describes the result; in
short:

* **Six series, each a *(log, letter)* pair** — D and C in `decisions.md`; B, N, S
  and D in `bugs.md`. The D-series exists twice and the two are unrelated, so a `D`
  placeholder takes its number from the log its entry is in. Every series is
  duplicate-checked, and a placeholder of a letter neither log numbers is reported.
* **A line shaped like an entry and not in its log's form is an error naming the
  line**: a Markdown heading in `decisions.md`, the wrong heading level, a hyphen,
  en-dash or colon for the em-dash, the em-dash double-encoded, a cell closed tight.
  Prose that opens with a bold id — both logs have plenty — stays quiet.
* **`--assign <TAG>`** takes the next free number in the tag's own series, replaces
  it in the tree's bytes rather than its decoded text, and relocks. It refuses and
  writes nothing when the tag is absent or undefined, when the tree holds a drag the
  relock would accept, or when either log has a malformed entry line — so it never
  numbers from a log it cannot fully read.
* **`--check` reports placeholders last**, each with its defining line, its command
  and the number it would take. The old order exited on a placeholder before the
  lockfile rules ran, and before `--relock` could run at all, so a branch carrying
  its own placeholder could neither verify nor regenerate its lock. **[V]**, from
  the order of the old source.
* **`quirks_catalogue.rs` accepts a placeholder as an entry**, so an unwired row
  fails on its own branch, and `--assign` renames the `DISPOSITIONS` line in the
  same pass as the document.

**The duplicate.** Generalising rule 1 to every series failed on its first run:
`docs/bugs.md` had two `B69`s — a §2.5 table row, *"whether you can order an attack
depends on a figure index left over from another sweep"*, and the §2.10 heading on
the siege repair bill. The catalogue read both and held one disposition for the
pair, so it passed. **[V]** by `git log -S`: the heading arrived in `66d88a5`, the
row about an hour later in `dd1918c`. The later arrival is now **B100** (B99 was taken by the turn timer's row by the time this merged), with its two
citations, `battlefield.rs::update_hover` and the `Battle_UpdateHover` arm's note in
`docs/arms.json`, and its own `DISPOSITIONS` row. The other nine `B69` citations
name the repair bill and stay — eight by what they say, and `runner.rs`'s
wall-collapse comment **[I]** by its subject, the wall-damage count that entry bills.
`docs/agents.md` records the B-numbers as caught by the quirks catalogue; this one
was not, because a join on ids cannot see two entries sharing one.

**Ablated, every test**, by editing the tool or parser and running the file, and
every ablation went red where its test says it will. Two results were not what the
first draft of the tests' comments claimed, and the comments now say what happened:
keying duplicates by id without the log fails all eleven tool tests rather than one,
because every test tree carries D1 in both logs; and narrowing the placeholder scan
to `C` and `B` still lists defined `D`, `N` and `S` entries, which come from the log
parse, so only the stray-letter assertion and the dead-code assignment carry it. The
one that matters most for the catalogue: with a placeholder row added to the real
`docs/bugs.md` §2, the current parser fails, naming the probe's tag as a row
*"DISPOSITIONS does not"* have, and the old digits-only parser passes.

**What this does not do.** Citations are checked for C-numbers only; a `B69` that
points at the wrong bug is still found by reading. The entry-shape check covers the
two logs, so an entry written into some other document is caught only if it carries
a placeholder. `--assign` numbers one tag per call. And the catalogue reads §2
only, so a placeholder row in §3–§5 has no test to fail — there is no switch list
for those sections to join.

---

**C160 — The tip screens are built — `crates/l2-game/src/tip/mod.rs` — and four things on file
about them were wrong.** Each was a sentence a careful person would have built from.

**One: the twenty frames are not "after a screen is first opened".** `docs/symbols.md`
(`Tip_Update`) and `docs/formats/eng.md` §5.3 both said so. `DAT_004F0358` has exactly
two writers, `FUN_00476A5D` and `FUN_00476E21`, so the delay is a **re-arm** — after
start-up, after the toggle, and after every dismissal while `g_screenId` is `0x27` —
and a screen opened with the counter at zero gets its tip on that frame. `[V]`
`tests/tips.rs` counts the 21 ticks, typed.

**Two: "once per game" is once per run.** `FUN_00476A5D`'s only callers are
`App_WinMain` and `Opt_ToggleTipScreens`; `Game_NewGame` does not clear `g_tipShown`
and neither does a load. So `Game::tips` is carried across the two places this engine
replaces a whole `Game`. `[V]`

**Three: a tip is not a window, it is a screen.** `Tip_Show` writes `g_screenId =
0x27` and posts; the window follows only because `Msg_Pump` runs on `0x27`, and the
screen underneath stops answering because `Screen_FrameInput` dispatches on the byte.
`ScreenId::Tip` is that screen. The decompilation compares `g_screenId` with `0x27`
only in `Msg_Pump`, `Tip_Show` and `FUN_00476E21` `[V]`, so it has no arm and no
painter a comparison shows `[I]`.

**Four: the OK button has no widget record.** The brief for this work said its
gesture would come from one. `node tools/oracle/kinds.js` lists no record for
`Msg_HandleInput` or `Ui_OkButton`, because the message scroll's corner is
`Rect_Contains` round the last drawn `Ui_OkButton` on `g_mouseLeftPressed` — a
**left press**, already `0x0047685D/message-ok-dismiss`. What was missing was the
frame: `message::frame_of` has no row for categories `0x05`…`0x09`, so before this a
tip window could not have been closed with the left button at all. Its corner is
computed from the wrapped text — `message::paragraph_layout`, with
`FUN_0040328E`'s own line breaking, `message::break_lines`.

**The two arms the ladder could not see, resolved rather than approximated.**
*Army movement* is `g_screenId 0x10`, written only by `Map_BeginMoveSelection`; ours
is `MapScreen::move_order`, now askable as `Screen::mode_screen_id`. *Invasions* is
`DAT_00553210`, set by `Unit_EnterCounty` — whose only caller is `Army_Tick` — when
the county's owner is not the army's and the army's owner is `g_localPlayer`. The
world half is reported by `l2-kingdom` as `units_tick::Incursion` at the crossing;
the local-player half and the flag are `l2-game`'s. Nothing new is saved.

**Three of fourteen tips cannot be posted, in the original either `[I]`.** 212, 214
and 215 need `g_screenId == 0 && g_battlePhase == 2`; every `g_battlePhase = 2` write
found sets `0x29` beside it, and `Msg_Pump` dismisses any message in phase 2. Built as
written, and unreachable here too. Five shipped tip clips therefore stay silent.

**And one defect of the game's**, reproduced: the invasion arm clears its flag before
asking whether the tip was shown, so a crossing noticed on screen `0x27` loses the tip.
`docs/bugs.md` B101.

**Found and not this branch's to fix.** Every `Opt_Toggle*` row is a `Widget_Test`
**kind 5** record in `kinds.js` (`0x004DDC10`…`0x004DDD18`, left-press-delayed), our
options screen acts on the click, and none of the rows is in `docs/arms.json` — so
the gesture is wrong and nothing counts it. And `0x00472E46/battle-phase-swallows-messages`
is still `missing`.

**What it cost the suite**, which is the finding about the suite rather than the
tips: sixteen existing tests went red, in six files, because a new game now opens
with three tips that hold the campaign map's input — faithfully — and every one of
those tests ended a turn or ticked the map past frame 21. Each fixture now sets
*Tip screens: No* explicitly and says why, rather than the phase mapping being bent
to hide tips from a machine rooted on the campaign.

Counts: arms, two frame arms `reproduced` (`0x00476AA7/tip-screen-ladder`,
`0x00476E21/tip-restores-its-screen`); sound triggers **51 → 53 of 143**; files
**560 → 595 of 771** — forty by name, thirty-five that can sound.

---

**C161 — "a stored field our importer drops" is now a red test,
and the inventory that makes it one found 153 of 241 undecided.**

C142 and C153 were one defect found twice by a player, with the
farm-row forecasts measured as the third. Each field was stored by `Lords2.exe`,
modelled by `l2_kingdom`, carried by our own save format, drawn by our painter —
and never read out of a `.sav`. C142 named why the existing defence could not see
them: **the exhaustive destructure guards `CountyState`, and a field never added
to `CountyState` is not in the list it enumerates.** So the fix is not a fourth
field. It is a denominator that belongs to the original.

**The inventory.** `docs/stored-fields.json`, one row per field of the county and
realm records: `imported`, `derived`, or `excluded` with a one-line `why`, and no
fourth status. Its rows come from three places, and each is checked:

* **The original's side** — `node tools/oracle/fields.js`, new, reads every
  `g_counties[i].x`, `.field_0xNNN`, `i * 0x300 + 0x53fXXX` and absolute `DAT_`
  access in the decompilation, and the same four shapes for `g_realms`, and lists
  each offset with the functions that write and read it. **318 accessed offsets,
  221 county and 97 realm**, plus three member names typed over the wrong array
  that it reports and does not count. `--check` fails on an offset no row covers
  and on a row no instruction touches.
* **The layout** — every field `docs/records.json` names must have a row of that
  name, width and array shape (146 fields once the nested arrays expand).
* **The saves** — `crates/l2-scenario/tests/stored_fields/main.rs` holds every
  `imported` and `derived` row to the file's own value after `Scenario::kingdom`,
  in every county and realm of every save on the machine: **30,600 values over
  18 saves, and all agree.** That is the check that cannot be typed into
  agreement, and it is the one that would have caught all three instances.

**Before and after, in rows.** At `d2344f3`: **76 imported, 10 derived, 2 excluded
with a reason** (C142's county `+0x16` and realm `+0x28`, left open in prose), and
**153 decided by nothing**. After: **167 imported, 10 derived, 64 excluded, 0
undecided.** Two of the 153 were worse than dropped — the importer set
`happinessAvg` and `happinessSum` to this season's happiness, which is right on turn
one and wrong on every later turn (`siege-aftersie.sav` county 2 draws 95 where the
original draws 54).

**What a player could see, now carried.** The three farm rows' forecasts (county
`+0x258`/`+0x268`/`+0x26C`, `+0x22C`/`+0x230`/`+0x2FC`, `+0x20C`/`+0x214`); the
happiness panel's average, army, ale and other-counties terms; the population
panel's *Army* line and emigrant destination; the ration panel's troop counts
(`+0x198`, `+0x19C` — 178 and 360 on the battle saves, 0 on load); the weapon the
blacksmith row draws (`+0x290`); the industry ramp (`+0x294` — **80 in every owned
county of every save, and a loaded game ran its mines at `Industry::new()`'s 20 and
15**); the levy surcharge; the castle build record and siege scars; the standing
crop; and on the realm, the ally byte the diplomacy screen draws, the score
screen's totals and the AI's standing orders.

**Self-verifying invariants, all `[V]` across every save** and each asserted in
`crates/l2-scenario/tests/import/main.rs`:

* `+0x258 == +0x268 − +0x26C − herdEaten` — one relation pinning three offsets.
* `+0x22C` is `Grain_LabourEstimate`'s tail. **Corpus limit, stated:** `+0x230`
  and `crop[2]` are zero in every county of every save, so the sowing and harvest
  arms are checked only at zero, and whether the tail's `season` is this season or
  the next cannot be told here. Five counties carry a non-zero change.
* `happinessAvg == (i8)(happinessSum / g_turnCount)`.
* `+0x5B` is non-zero exactly where `+0x2C ≥ 6`.
* `+0x21` is set only below happiness 30 — which identifies it as
  `Unrest_UpdateAll`'s warning latch, the flag `County::unrest_warned` said had no
  known offset.

**And what a green run did not measure.** 58 of the 177 claimed rows are zero in
every save — no castle under construction, no crop in the ground, no random event,
no alliance anywhere in the corpus — so for those the value check compared an
offset only with zero, and a wrong offset landing on another zero passes. The test
prints them by name every run rather than letting *30,600 agree* imply more.

**Excluded, and a player can see it: features, not imports.** Nine rows are drawn by
a painter in the original and have no field in `l2_kingdom` to carry them into:
`Panel_Ration`'s three requirement figures (`+0x16C`), `Panel_JobGrain`'s `+0x24C`
and `+0x278`, `Panel_JobCattle`'s `+0x270` pair, `Panel_JobIndustry`'s four
(`+0x280`), `Castle_BuildEstimate`'s `+0x1A6`, `Court_Draw`'s realm `+0x15C`, and
`Army_PickName`'s counters at realm `+0x2D`. **`+0x1AD`, the mercenary offer, is
excluded for a different reason and it is a finding:** it is a cache of
`g_mercenaryBands`, which no importer reads at all, so carrying the byte alone would
mark a band nobody can hire. A loaded game has no mercenary bands.

**Three things the tool found about our own documents.** `docs/records.json` typed
the three event swing bytes `u8`; `Event_RollAll` writes `0xD8` and `0xE2`, −40 and
−30, and they are now `i8`. The decompiled corpus still prints the pre-C153
`Industry` layout, so `fields.js` detects which layout a corpus was decompiled under
(only the new one names `nextSeason`) — without that, the county's `weaponType` byte,
read as `*(byte *)g_counties[x].industry`, resolved onto `efficiency` and +0x290 looked
untouched. And the first `--check` reported all 320 offsets uncovered because the rows
carry a `type` and the scanner read a `width` — the tool's own first bug, caught by its
own implausible number.

**Not moved into `l2-formats`.** The brief allowed it; the check does not need it,
because it decodes raw offsets itself, so `l2_formats::save::{County, Realm}` are
unchanged and the new reads sit in `l2-scenario` beside the ones C142 and C149 added.

---

**C162 — a save test failed one run in ninety, and the shared directory
it raced over was also hiding a real defect and three assertions that could not fail.**

`crates/l2-game/tests/save/main.rs`'s `the_save_screen_writes_a_file_and_the_load_screen_reads_it_back`
failed at merge twice in one evening and passed every time it was run alone. It was recorded as a
pre-existing flake in the merge of C151 and left there. This entry is what measuring it found.

**The flake, measured.** It failed **23 times in 2,000 runs** of the unfixed test binary, with
8 parallel workers — about 1.15 % — and always on *"the loaded game is the saved one"*. It was
then forced deterministically before anything was fixed. Barriers held two real tests at the
interleaving:
1. `a_failed_write_cannot_destroy_the_save_it_was_replacing` writes its file;
2. the load screen opens;
3. the file is removed;
4. the test takes its second listing.

Under that interleaving it failed 5 of 5 unfixed and passed 5 of 5 fixed, and the fixed binary
failed 0 of 2,000. **[V]**

**Two causes, both fixed.**

* **The test derived the row it clicked from a second `saves::list()`**, not from the list the
  screen opened with. Anything written or removed between the two reads moved the click one row,
  onto a different game. It now clicks a literal row, pinned by the files its own directory is
  asserted to hold.
* **Every file test shared one `LORDS2_SAVES` directory.** Two took a listing lock and four wrote
  or deleted without it. `saves::scoped_dir()` now gives each test a directory of its own, ahead
  of `LORDS2_SAVES`, and **the lock is deleted**. The result is a shape that cannot race, rather
  than a lock that the next test must remember to take. Making the scope process-global again
  turns the isolation test red on its own, and 8 of the file's 18 tests red.

**The near miss.** Before this, **a test that forgot to set up its directory would have written
straight into the player's real `%APPDATA%` saves.** `LORDS2_SAVES` now points underneath a
regular file. A test with no directory of its own therefore fails on its first write, naming the
path, whatever order the tests run in. Removing the directory from the screen test and running it
alone does exactly that, and leaves `%APPDATA%` untouched.

**What the shared directory was hiding.** Each item below was ablated red.

* **A real defect.** The save screen drew its directory path uncut, so a path over 67 characters
  overflowed the box, 398 pixels outside it. That takes a deep `LORDS2_SAVES`, or a profile user
  name over 24 characters. The test that it paints inside its window had passed only because its
  temp path was short. The line is now cut from the left.
* **Three tests that could never fail**, each shown green with the behaviour it claimed deleted:
  * **The overwrite test** looked for a `.part` file through `saves::list()`, which only shows
    `.l2sav`, so it could never see `x.l2sav.part`. It stayed green with the rename swapped for a
    copy.
  * **The cancel test** typed with key-down events the name field ignores, and searched for
    `"CANCELLED"`, which the field lower-cases. It stayed green with the cross wired to confirm.
  * **The sort test's** three lower-case names were already in order as NTFS returns them. It
    stayed green with the sort deleted; one capital letter now makes the two orders disagree.

**Production does not race.** The load screen reads the directory once, and both its drawing and
its click resolution use that one read. That is now pinned by a test: a save arriving after the
screen opens does not move the clicked row. The test goes red when the click arm re-reads the
directory.

**That is C138's shape three times in one file:** an assertion that cannot fail looks exactly like
one that passes. A flaky test was the only thing that made anybody read this file closely enough
to find them. "It fails one run in ninety" was the visible symptom of a directory shared by tests
that were not all testing what they said.

---

**C163 — `Font_10.pl8` is loaded, it has no letters, and the nine numbers a player reads every turn are in it.**

C157 left `g_font10` unloaded because pointing a test at it made a lowercase
letter draw nothing, and read that as **[I]** *"not an alphabet under the shared
table"*. Half of that was right. **[V]** throughout, from the decompilation and
the user's own files.

### `Glyph_Draw` has one table and no gap handling of its own

* `Glyph_Draw` (`0x00402A14`) reads `g_glyphWidths[c - 0x20] - 1` and the record
  at `font + frame * 0x10 + 8` for **every** face. It has no per-face table and
  no check against the file's frame count. Its only per-face branch is a
  one-pixel raise for `&g_fontBody` on characters `0x81…0x8D`, `0x93…0x97` and
  `0xA0…0xA4`, which `shell::font` does **not** reproduce.
* A gap is a zero entry. `Ui_DrawText` (`0x00402637`) advances 4 and does not
  call `Glyph_Draw` at all. Nothing substitutes a character or falls back to
  another face.
* The blit, `0x004B41B7`, is a mask in the caller's colour.
* Every table entry lands inside all five shipped faces. The highest frame
  asked for is 104, and the faces hold 150, 108, 108, 108 and 106.

So `Font_10.pl8` is read exactly as the other four are: same base, same indices.

### What the file holds

108 frames, the same layout as `Fntl2_9.pl8` and `Fntl2_14.pl8`.

* Frames 52…61 are the digits and 62…78 the punctuation strip. These are real
  ten-row glyphs.
* **All 52 letters and the 29-frame accented tail are 2 × 2 stubs.** Of the 81,
  61 are wholly transparent and 20 carry one to four stray pixels (`'e'` is a
  solid block).
* A letter blits its stub and advances 3. *"Seasons"* paints four pixels and
  moves the pen 21. That is the "renders nothing" of C157's panic.
* **[I]** The atlas positions in the stubs' records match a full alphabet's, so
  the letters were cropped out of a sheet that had them.

**Every string the nine call sites build is a lead, digits and one space.** The
leads are `' '`, `'@'`, `'+'` and `'-'`. The prefix and suffix pointers
`0x004D3D40…0x004D3D84` are all `" "`, read out of the image. The original
never asks this face for a letter. The words beside its numbers are
`&g_fontSmall`.

### All nine are drawn under `g_dropShadow`

Each of the eight row painters sets `g_dropShadow = 1` on entry. By then
`CountyStrip_Draw` has already cleared `DAT_005AEA40`. So `Ui_DrawText` takes
its drop-shadow arm: `(x + 1, y + 1)` in `0x3F`, then the glyph.
`font::DROP_SHADOW_COLOUR` had recorded that arm as unimplemented.
`Font::draw_dropped` now draws it. The castle cell's two `&g_fontSmall` captions
are inside the same flag and are dropped too.

### What changed

| draw | was | is |
|---|---|---|
| 7 × `Ui_DrawDelta` forecasts (`strip_delta`) — three farm rows, four industry rows | `Fntl2_9.pl8`, flat | `Font_10.pl8`, dropped |
| reclamation figure, `FUN_004103C5` | `Fntl2_9.pl8`, flat | `Font_10.pl8`, dropped |
| castle seasons, `CountyStrip_DrawCastleIcon` | `"{n} "`, **no lead**, `Fntl2_9.pl8`, flat | `' '`, `" "`: **digits +4**, `Font_10.pl8`, dropped |
| castle *"Season(s)"* / *"Needed"* | `Fntl2_9.pl8`, flat | `Fntl2_9.pl8`, dropped; plural rule is `Ui_DrawUnitNoun`'s `value == 1` |

`ten_text` carries a `debug_assert!` against letters, so a word routed to the
numeral face panics in tests. That assertion has **not** been observed firing.
`ShellAssets::ten` is new, and `missing_fonts` names all five faces.

**The strip has seven `Ui_DrawDelta` calls, not eight.** The seven are
`00410000.c` lines 22, 52, 78, 98, 114, 130 and 154: three farm rows and four
industry rows. The castle painter has none, and 7 + 2 `Ui_DrawNumber` = the
nine `&g_font10` references. `strip_delta`'s doc, `DELTA_POS`,
`draw_produce_rows` and the cattle test said eight, and are corrected.
`docs/draws-map.md` §5.5 (*"the eight `Ui_DrawDelta` calls"*, *"all eight rows
pass `mode = 0`"*) is not edited here.

### Tests, each ablated

| test | ablation | red with |
|---|---|---|
| `shell::font_10_is_a_numeral_face_read_through_the_shared_table` | file → `font::SMALL` | `'a'` 8 rows, expected 2 |
| 〃 | file → `font::EIGHT` | 150 frames, expected 108 |
| `screens::the_castle_cell_puts_its_number_in_font_10_and_its_word_in_fntl2_9` | no `' '` lead | digits at (572, 320), expected (576, 320) |
| 〃 | `small_dropped` → `shell.ten` | *"Seasons" is not on the castle cell* |
| 〃, `screens::the_industry_forecast_is_a_dropped_font_10_number` | shadow blit deleted | both shadow claims |
| the two above, plus `the_cattle_row…`, `the_grain_row…`, `the_reclamation_row…` and `a_loaded_game_draws_each_industry_rows_own_forecast…` | `ten_text` → `shell.small` | all six, at their `Font_10.pl8` search |

**Not separately observed red:**

* the castle word's ink count, which its glyph search implies;
* the word's shadow claim, which sits behind the number's;
* the *"Seasons"* ink bound in the shell test.

### `Ui_DrawNumber` has 190 call sites, not 191

`docs/plan.md` said 191. That was a text count: 191 lines of the decompilation
match `Ui_DrawNumber(`, and one of them is the definition,
`void __cdecl Ui_DrawNumber(`. The `====` header does not match. So there are
190 calls, which agrees with C157's 190 live and 211 in the exe.

`docs/plan.md` is corrected. The same 191 is still quoted in:

* `docs/draws-map.md` §5a (twice, and in its 351 total);
* C127 and C140 above;
* `Ui_DrawNumberRight`'s `symbols.json` comment.

Those are not edited here. §5a's lead breakdown, 115 + 62 + 1 + 1 = 179, does
not sum to either figure, and that is not explained here.

**Corrected at merge.** All four quotes above now say 190 and cite this entry: `docs/draws-map.md`
§5a (where the four routines' total becomes 350), C127, C140 and `Ui_DrawNumberRight`'s
`symbols.json` comment.

---

**C164 — no loaded game and no new game had a single mercenary
band, and thirteen of C161' 64 exclusions are things a player can
see.**

C161 left county `+0x1AD` excluded as *"a cache of
`g_mercenaryBands`, which no importer reads"*. Following it went further than an
import gap: **`MercenaryBands::init` was called by nothing but tests**, so a new
campaign had no bands either. `Game_NewGame` runs `Mercenary_Init` between
`Merchant_SpawnAll` and `PlayerStart_Shuffle`; our new-game path had no line for
it. On every game, loaded or new, the raise-army screen never offered a band and
C150's marker on the town tile never had one to mark.

**The table, `[V]` three ways, none of them resemblance to the roster.**
`g_mercBands` (`0x00568DC0`) is saved as a block of exactly **260** bytes, 13 ×
`0x14`: slot 0 and twelve bands. The six constant fields `Mercenary_Init` copies
equal the roster in all **72 bands over 18 saves**, and every slot past
`g_mercBandsInPlay` (`0x00554030`, also saved) is zero. And the walk checks
itself on data the original wrote: county `+0x1AD` is `Mercenary_OfferInCounty`
over the table in every county of every save — `siege-old_turn.sav` stands bands 2
and 3 in county 1 and the byte is **2** — every offering band has just reloaded its
countdown and stepped one past its county, and **one season of
`Mercenary_AdvanceAll` over each of the four one-turn pairs lands on the next
save's table exactly.** `england-turn1.sav` is `Mercenary_Init(14)` band for band.
The hirer word is zero in every band of every save; its check is exercised only by
a test that writes one.

**A second defect behind the first.** `Kingdom::start_new_game` walks the whole
pipeline, which carries the phase-7 walk; `Game_NewGame` is `Mercenary_Init(); …
Season_Advance();` with no `Mercenary_AdvanceAll`. Harmless while no new game had
bands, it would have had the Saxon band offering itself on turn one. It skips that
pass now, and a test compares a map-built England after its opening season with
the save. `Units_ResetMoves` and `Diplo_ReconcileAlliances` also run there and are
not in `Game_NewGame` either `[D]`; both look like no-ops on a new game and were
left alone.

**The 64, classified against the decompilation rather than their reasons.**
33 ignorable as stated. 13 ignorable with a wrong or incomplete reason, each
rewritten — among them realm `+0x13C`, whose "armoury wall and levy" readers index
`+0x13C + t*4` from `t = 1` and so read `+0x140` onward, a scanner artefact of
`fields.js`; and `+0x18C`/`+0x190`, which are not copies of `+0x178`/`+0x17C` and
differ from them in twelve and eighteen counties. **Five are rule inputs a loaded
game loses, and each needs a mechanic we have not built:** `+0x15A`
(`County_EnsurePasture` when cattle are bought), `+0x15B` (the field drought and
flooding ruin), `+0x206` (`County_DestroyField`'s separate sown count), `+0x29C`
(a trample does not reset the efficiency ramp's memory), realm `+0x2A` (the
conquest letters). **Thirteen are player-visible.**

**What moved.** Imported: `+0x1AD`; realm `+0x2D`, `Army_PickName`'s counters,
modelled and encoded all along and never read, so a loaded game named its next
army from a clean slate; and four new county fields at our `VERSION` 20 — what
last season's weather and event did to the grain (`+0x24C`, `+0x278`) and the herd
(`+0x270`, `+0x274`). Derived, each a function the code already had or now has:
the ration panel's *Fed* row (`+0x16C`), the castle estimate (`+0x1A6`), the four
industry figures (`+0x280`, `industry::panel_figures` — whose module docs said
*"no draw call reads them"*, and `Panel_JobIndustry` draws all four) and the
court's expected tax (realm `+0x15C`, now `Kingdom::tax_expected`). **242 rows:
173 imported, 14 derived, 55 excluded.**

**What a green run does not measure here.** Of the new claims, `+0x1A6`, `+0x24C`,
`+0x270`, `+0x274` and `+0x278` are zero in every save — every county on this
machine stands in *Cloudy* with no event live and no castle mid-build — so 63 of
the 187 claimed rows are now compared only with zero, five of them these. The
blacksmith pair of `+0x280` (sixteen and seven non-zero), realm `+0x15C` (23) and
realm `+0x2D` are measured against real numbers.

**Carried and still not drawn.** The grain, cattle and industry job popups' bodies
are stubs; `Castle_DrawStatusBlock` has no painter; the eight county-event letters
print no count. The figures are now there for those painters to read. County
`+0x2F8`, the Plague and Wedding letters' figure, stays excluded for a stronger
reason than a missing painter: `Population_UpdateAll` computes the event swing as
`Pct(deaths or births, |p|) + 10`, capped at a fifth of the population, and
`l2_kingdom::population` computes `Pct(population, p)` — a rule that differs from
the original's `[D]`, and carrying the byte would print a number the rule did not
apply.

---

**C165 — The options panels acted on the click on all twelve rows, and three of
the rows change nothing.**

The tip-screens branch found it while wiring `Opt_ToggleTipScreens`: every `Opt_Toggle*`
record is `Widget_Test` **kind 5**, and our options screen toggled on the press. That is the
yes/no gauntlets' defect (C148) on a screen C148 could not reach, because `options.rs` was
one of the modules `docs/arms.json`'s own note named as carrying no marker — so `arms.rs`,
which checks markers against records, had nothing to check.

**Enumerated from both sides**, as the `army-division` group was: `Screen_HandleInput`'s four
`Widget_Test` calls (twelve records, kind 5, frame 25) and `Screen_FrameInput`'s four arms (a
right release and `Ui_OkButtonClicked` on each, and 0x39's sync latch). **Eighteen records**
in a new group `options-panels`: twelve rows (eleven `reproduced`, *Start game help*
`missing`), the OK corner and the right release (`reproduced`), the latch (`missing`), our
Escape and our quirks page (`invention`, kept), and the orphaned kind-4 table at
`0x004DDE08` (`dead`).

**What reading the twelve handlers against their readers found**, which is the part a kind
fix alone would have missed:

| row | what was wrong |
|---|---|
| all twelve | acted on the press; now kind 5 through `press::Press`, pressed frame `25 + 1` |
| the OK corner | closed on the press; `Ui_OkButtonClicked` is the release |
| widget picture | drew `Ui_OkButton` mode 1 (frame `0x10`), which is no record's frame; the records say 25 |
| Army foraging | flipped the flag and **re-ran nothing**; `Opt_ToggleArmyForaging` re-runs `Ration_Apply` and `County_RefreshEstimates` over every county |
| Full screen | did nothing, not even close; on any non-8bpp desktop the original closes the panel and posts message `0x104`, *"Cannot change display."* |
| Exploration, Animations, Tool tips | **flip a field nothing in this engine reads** — the fog, five animation readers in four functions, and the tooltip layer `FUN_00476E95` are all unbuilt |

**And one documented claim was false**: `docs/symbols.json` and `docs/screens-county.md`
§10.2 said the four advanced handlers *"show tip 0x32"* in a network game. It is
`Net_SendCommand(0x32, 0)` — net opcode `0x32`, whose writer sends the row number. Corrected
in `screens-county.md`; `symbols.json` is the lead's.

**A limit of the check, measured by ablation**: declaring every row `Kind::Press` leaves
`arms.rs` green. It compares the marker's word with the record's and the record's with the
exe, and never reads the `Kind` the code declares — the marker is text. What went red was
`tests/options.rs`. The exe-gated check also had to learn one thing: `Opt_ToggleSpeech` and
`Opt_ToggleAnimations` are each kind 5 in their panel and kind 4 in the orphaned table, so
their address alone is ambiguous; a record whose prose names one record base calling that
handler is now judged by that record. Coverage 37 → 54 by handler, 12 → 31 by prose.

---

**C166 — battles were nearly silent because the simulation kept no record of a
swing, a hit, a loose or a death, and "a limit of the design" did not follow from anything.**

The battlefield's per-man sound sites had been filed `blocked` on *"per-man events"*, and
`docs/audio-triggers.md` called that *"a limit of the design"*. **The gap was the event stream, not
the sounds.** `l2-sim` resolved figure and unit state and recorded nothing a listener could hear,
so there was nothing for a sound to answer. Nothing in the design required that; it was a record
nobody had written.

**The record.** `crates/l2-sim/src/cue.rs` holds monotone counts of the occasions the original's
per-man code sounds on:
* a man falling, by the striker's troop;
* a figure's last man, by side;
* a missile loosed, hitting, felling and killing, by weapon;
* a wall shot, and a wall smashed.

The battle writes these counters and **never reads them**, and they are **excluded from the
lockstep checksum on purpose**.

**Why counters are exact rather than an approximation.** Every battlefield sound site goes through
`Sound_PlaySlot`, its thunk `FUN_004262cf`, or `Sound_PlayFile`. All three **drop a request while
their buffer is still playing** `[V]`, and that drop is the original's only throttle. So *"did
this happen since the last tick"* is all the original could ever make audible, and a count answers
exactly that question. We add no throttle of our own.

**22 of the 31 battlefield sites are now wired**, including all six troop-cry sites. The nine left
are each blocked on a mechanic `l2-sim` lacks — fire, boiling oil, tower docking, state 17's
loose, the high-rampart catapult miss, a realm eliminated mid-battle — and `docs/audio.json` names
each one.

**Troop cries use no random number at all.** `Sound_PlayTroopCry` is a round robin per
(troop, order type) over `g_troopSounds` (`0x004DB0D0`), an 11 × 4 × 4 table transcribed and
asserted against the executable. The index is stepped before it is read and never reset between
battles, and the take is spent even when the cry is dropped by the busy buffer. With no RNG, there
is nothing to keep away from the battle's own `Pcg32`.

**Determinism, proven rather than argued** `[V]`:
* A battle with a sound `Director` listening and one without are **identical every tick for 4,000
  ticks**, and **byte-identical when saved**. That holds with silent audio and with real decoded
  audio.
* A battle whose cue record is **wiped every tick** equals the untouched one. Nothing reads the
  record back into the simulation.

Each of those tests was ablated and seen red.

**Counts** (from `docs/audio.json` on the branch's base): sound triggers reproduced went from 51 to
73 of 143, and reachable files from 560 to 639 of 771. `docs/bugs.md` D34 is corrected: nine
unreachable cry names ship in neither install, not seven.

**The lesson is C140's and C139's.** A blocker's stated reason was a claim, and nobody had checked
it. *"A limit of the design"* read as a finding and stopped the work for as long as it stood. The
design asked only for a record the simulation never reads, which is the cheapest kind of state
lockstep has.

**At merge, with the tip screens already on `main`:** 75 of 143 reproduced and 674 of 771 files
reachable, from the merged `docs/audio.json` and the tests. Both branches had added a record of
the one-shot buffer, `DAT_00522AEC`: the tips' `last_speech` for `Sound_OneShotBusy` and this
branch's `one_shot` for `Sound_PlayFile`'s drop. The original has one buffer and both ask it,
so they are one field, set by `play_speech` and `play_file` and read by both checks (since C176, `stop_and_play_file` in `play_speech`'s place). A troop
cry now keeps the tips' chained takes waiting, as it would in the original.

---

**C167 — the tool tips are built, and the sentence that found them
counted twenty-six as twenty-four and called a ladder's answer a hotspot id.**

The Help Options panel's *"Tool tips"* row flipped `g_optToolTips` and nothing here
read it. `FUN_00476E95` is now `crates/l2-game/src/tooltip/mod.rs`, and reading all seven
of its functions — not the one C86 summarised — corrected two things on file and
found three that were not.

**Corrected.** C86, `docs/screens.md` §7 and `docs/draws-map.md` §5.1 said *"twenty-four
of the thirty-five strings are the campaign sidebar"*. `FUN_00477320` returns 1…22 and
31…34: **twenty-six**, and the listing printed directly under the sentence in
`draws-map.md` has all twenty-six in it. And `docs/formats/eng.md` §5 said *"index =
hotspot id"*, which reads as `g_uiHotspotId`, the widget record's `+0x10`. Neither
resolver reads a widget record: the id is a pointer ladder's own answer, and the ladder
reads live state — the minimap mode, whether the selected county is the player's, and
`FUN_0040FEC1`'s two produce-row lists.

**Not on file.** `[V]`, each asserted in `crates/l2-game/tests/tooltips/main.rs`:

* **The lookup is a table of screens, not of controls.** `DAT_004D6FB8[g_screenId]`
  gives the sidebar's ladder to **thirty-five** screen ids and the battlefield's
  (`FUN_004777AA`, eight ids) to `0x29` alone. So the sidebar's tips go on showing over
  the county panels, the village, the job popup, the options pages and an open menu, and
  never over the merchant, the armoury, the other lords or a tip screen (`0x27`).
* **The rest is wall clock, not frames**: `999 < timeGetTime() - stamp`, which is 63 of
  our ticks. The briefs that asked for *"the frame count"* were reasonable — the tip
  screens and the options both turned on twenty-frame countdowns — and this one is not
  one.
* **The frame that hides a tip writes no stamp.** A tip up for a second and nudged for
  one frame is back on the next still frame; a nudge of a fresh tip waits a second from
  the tip's own resolve, not from the nudge. `Opt_ToggleToolTips` and `Map_InitMode`
  both zero the stamp, so turning the option on shows a tip with no rest at all.

---

**C168 — The AI farmed once a turn and shopped never, and the county that "began short of food" was fed on cheese.**

C149 named three pieces of the AI's farming it did not port. All three are ported now, each
read out of `Lords2.exe` at the moment of writing rather than out of the entry that named it.

**1. `Ai_ManageFarmsAll` (`0x0049A990`) is `Season_Advance`'s first call.** `0x00448440`
opens `Ai_ManageFarmsAll(); Rand_Advance();` and only then reads the clock, and the function
is `Ai_ManageCountyFarms` (`0x0049DD01`) for every realm with `strength != 0 && isHuman == 0`.
So an AI lord's counties are farmed **twice a turn** — his own step 5 in phase 4, and again
ahead of tax, rations and industry, on the season that is ending. `Pass::AiManageFarms` at
position 0 of `SEASON_PIPELINE`. `[V]`.

**The class is four callers of `Ai_ManageCountyFarms`, not two, and one is not ported.**
`FUN_0049DF48` is the same loop with its two tests swapped, and its only caller is the tail of
`Battle_ReturnToCampaign` (`0x004AB383`): `FUN_004AD426(); Panels_RefreshAll(); FUN_0049DF48();`.
`l2_kingdom::battle::return_to_campaign` carries none of that tail, so here an AI's farms are
**not** re-managed after a battle. Open.

**2. The stall's owned-county arm.** `Ai_BuyGood` (`0x004A4B12`) tests
`price * qty <= g_realms[owner].gold` for an owned county, and `Merchant_Trade` (`0x004284CE`)
then writes `gold -= bill; tradeSpentB += bill; tradeSpentA += bill`. `CountyStall` now carries
the realms and does both, and AI step 5 and the season head pass it instead of `NoMarket`. `[V]`.
**Not ported, and it is the nearest remaining gap:** each realm style opens with
`Ai_TradeForCounty` (`0x0049E39B`) — the surplus sale and the weapon purchase — before its
`Ai_BuyGood` lines.

**3. Realm `+0xF4`/`+0xF8`, and what they are for: nothing a rule reads.** Writers:
`Tax_CollectAll` (`0x0044B59B`) credits both with every owned county's take, beside the
treasury; `Game_SetupRealmsAndCounties` (`0x0049BD99`) clears them. Readers, by two checks that
share no step: the decompilation names `field_0xf4`/`field_0xf8` of `g_realms` in those two
functions only; and a scan of `Lords2.exe` for the absolute addresses `0x0057BFF4` and
`0x0057BFF8` finds four instructions — `0x0044B7BD`, `0x0044B7DE`, `0x0049C364`, `0x0049C37C` —
all inside those two. The same scan finds the trade pair's `+0x10C` only in `Merchant_Trade` and
the clear, and the score's `+0x50` fourteen times, so it sees readers where there are readers.
It cannot see an access through a record pointer plus a small displacement. The only
whole-record consumers are `Save_Write` and `Sync_CompareState`, so the pair is **stored,
desync-checked and unread** — carried exactly as the trade pair is: `Realm::tax_ledger`,
`l2_kingdom::save::VERSION` 20 (+48 bytes), imported from a `.sav`, and its
`docs/stored-fields.json` row moved from `excluded` to `imported`.

**The differential, before and after.** `AGREE_TOTAL` 900 → **906** of 932, `MOVED_AGREE_TOTAL`
258 → **264** of 279. Six divergences went, all on realm 2 and none arrived: battle 3->4's
`realm.wood` (+31), `realm.iron` (+5) and `realm.weapons.4` (−2), and siege 12->13's
`realm.iron` (+35), `realm.wood` (+35) and `realm.weapons.1` (−6) — all outputs of
`Industry_ProduceAll`, which reads the labour split and industry share the season-head pass
resets. **Attributed by ablation**: emptying the `Pass::AiManageFarms` arm alone, with the stall
arm and the ledger still in, restores exactly 900 and 258 and all six rows. So on these four
pairs the stall and the ledger moved nothing. **Not moved:** realm 2's `realm.gold` (+5, and
+2,005 on siege 13->14), `realm.wages` and `realm.score`. On siege 13->14 the original's realm 2
spends about 1,620 crowns and gains a hundred maces, which is the shape of `Ai_TradeForCounty`.
`[I]`; not chased.

**The trap, in the place the brief said to look.** Wiring the pass turned
`realm_fives_county_diverges_because_the_save_does_not_record_what_it_ate` red. That test,
`docs/kingdom.md` §4.3 and `reproduction.rs`'s own module documentation said realm 5's county
must have opened on **eight sacks** the save did not record, and that this settled
`Ration_Apply` debiting the store. **The save records it, and there were no sacks.**
`Grain_SeasonTick` (`0x0044C8AE`) and `Herd_SeasonTick` (`0x0044D60D`) each open by copying the
store into county `+0x228` / `+0x254` and only then take the season's food out;
`Game_SetupRealmsAndCounties` writes the new-game stores into the same two fields. On the
England fixture `+0x254` is **95** in every county: the county went into the ration pass with
95 head and fed 417 people on cheese. Starting all fourteen counties from `+0x228`/`+0x254`
reproduces twenty-five fields each, the ration split included, with no inversion anywhere — a
test now. The eight sacks were the unique answer of a model that was ours twice over: a ration
pass that debits the store (C149 read `Ration_Apply` and found no `-=`) and that saw the herd
the season *ended* on. **Uniqueness inside a wrong model is not a measurement.**

**What that new test does not show, measured:** it passes with the pass ablated too, so it is
evidence about the rewind and none about the pass. What pins the pass on that fixture is the
rewritten realm-5 test: from the rewound stores (no grain, 74 head) the lord's own
`Ai_SetRations(county, 0)` (`0x004A4782` — an upward sweep that keeps the first strict
improvement, read and matching our port) settles on split 100 and feeds Normal on slaughter, so
happiness, health, deaths and population land on the file by a different road; ablate the pass
and the old Half comes back. `l2_scenario::Scenario::starting_kingdom` still rewinds to the
post-season stores, and says so at the function; switching it changes what a rewound position
*is* and is left to the importer's owner.

---

**C169 — A plague took its percentage of the county; the original takes it of
the season's deaths, adds ten, and prints the result.**

Found by the stored-fields classification, not by a player: county `+0x2F8` was excluded
because *our rule could not have produced it*, which is a rule difference wearing a data
field's clothes. `Population_UpdateAll` (`0x00449EF3`), after the `+1` that goes to whichever
of births and deaths the rates favour:

```c
county.+0x2F8 = 0;
if ((char)eventPct < 0)      county.+0x2F8 = Pct(deaths, -eventPct) + 10;
else if ((char)eventPct > 0) county.+0x2F8 = Pct(births,  eventPct) + 10;
if (Pct(pop, 20) < county.+0x2F8) county.+0x2F8 = Pct(pop, 20);
if (eventPct < 0) deaths += county.+0x2F8; else if (eventPct > 0) births += county.+0x2F8;
```

Ours was `clamp(Pct(population, pct), -Pct(population, 20), Pct(population, 20))`. **[V]**, and
closed three ways:

* **Every event through that code.** The corpus writes `+0x1FB` ten times: two clears
  (`Event_RollAll`, `Event_ClearCountyModifiers`), four season-picked writes in `FUN_00448F6F`
  — *Plague*, Winter −40, Spring −30, Summer −20, Autumn −30 — and four in `FUN_004491F0` —
  *Wedding fever*, Winter +30, Spring +60, Summer +50, Autumn +40. `Population_UpdateAll` is
  its only reader — `node tools/oracle/fields.js` agrees on the reader, and its table prints
  only the first three writers. Those percentages match `EventKind::effect` already; only the
  application was wrong. No other event moves people.
* **Every reader of the result.** `+0x2F8` is touched by exactly two functions:
  `Population_UpdateAll`, and `Msg_DrawWindow`, which draws it with
  `Ui_DrawNumber(+0x2F8, '@', " ", …)` for event `0x8A` before `L2.eng` group 77 index 29,
  *"extra deaths."*, and for `0x8E` before index 30, *"extra births."* The game's own label says
  the figure is an addition to the season's deaths or births, which is what the formula makes
  it. (`FUN_0045337B`'s `+0x2F8` is a sprite blitter's offset, not a county's.)
* **The base is the adjusted figure** — deaths after the `+2` for Diseased and the `+1`, births
  after their `+1` — because the swing is computed below those lines.

**How big the difference was.** A Winter plague on 1,000 people in health band 2 at happiness
50: ours killed **200** extra, the original **74** (`Pct(161, 40) + 10`). A Summer plague on a
Perfect-health county, which was going to lose nobody: ours 200, the original **10**. The cap
still bites on a small county — a Spring wedding on 100 people asks 46 and gets 20.

**Where it came from, which is the part worth keeping.** `docs/kingdom.md` §5's `[V]`
pseudocode carried the line as a comment — `/* random-event modifier, capped at 20 % of the
population */` — and §8.1's handler table said *"pop % by season"*. Both are true sentences
about the byte; both read as a percentage of the population; and the code built from them took
one. The CLAUDE.md warning about `[V]` documents producing defects, a fourth time.

**Not the original's bug in this reading.** The percentage-of-births reading is what group 142
says (*"a jump in the number of children born"*), and a cap that only bites below a few hundred
people is odd rather than broken. `docs/bugs.md` §4.2, **[I]** on "intended".

**What the fixtures could and could not settle.** No save on this machine carries a live
figure: `+0x2F8` is **zero in every county of all 18 saves**. They are not silent about
events — county 3 holds Wedding fever's id `0x8E` in `siege-safeturn`, `siege-old_turn`,
`siege-lastturn` and `siege-sieging` — but that id is **stale**: `Event_RollAll` clears the three
swing bytes and `+0x1A8` every season and never `eventId` or `eventFired` (only a failed guard
and `FUN_00448D7E`'s enqueue clear those), and the saved births reproduce with no swing in them.
So the rule is pinned by hand-worked numbers, and the import by
`crates/l2-scenario/tests/import/main.rs`'s `the_plague_letters_figure_survives_a_load`, which
patches the figure into a real save's bytes — **ablated: deleting the importer's assignment
turns it red and leaves `tests/stored_fields.rs` green**, because a row that is zero in every
save is compared with zero.

**Changed.** `l2_kingdom::population::update_one` is the code above, writing
`County::event_population_swing`; `+0x2F8` is imported (`docs/stored-fields.json`, `excluded` →
`imported`, renamed `eventPopulationSwing`); our save format carries it at `VERSION` 20.
**`crates/l2-game/tests/differential.rs` did not move** — 932 compared, 900 agree, 279 moved,
258 of those agree. No pair's original season ran a population event — `+0x2F8` is zero in all
four after-saves — and **[I]** neither did ours: the old and new rules disagree on every county
an event reaches, so an event in our run would have moved a births or deaths row.

**Two leads, not fixed.** *Ours clears `event_fired` and `event_id` every season*
(`l2_kingdom::event::roll_all`), and the original does not, so an unshown letter survives a
season there and not here. *Our message screen draws no figure*: `screens/message.rs` sends
category `0x0F` to `draw_notice`, and `Msg_DrawWindow`'s event arms draw a number under the body
for eight of the twenty-four — `+0x278` for *Rats* and *Grain found*, `+0x274` for the four herd
events, `+0x2F8` for these two — each followed by its group 77 words. A rule-6 gap.

---

**C170 — The season's extra person follows the birth rate after happiness has
scaled it; we compared the rate before, and the differential's one-person gap was that.**

Found while porting C169, eight lines above it in the same function.
`Population_UpdateAll` (`0x00449EF3`):

```c
iVar2   = Table_Lookup(pop, &g_birthRateLadder, 20, 1);       /* base            */
iVar3   = g_deathRateByHealth[band] + g_deathRateBySeason[season];
local_c = Pct(iVar2, factor);                                 /* the SCALED rate */
births  = Pct(pop, local_c);
if (births == 0 && local_c != 0) births = 1;
if (local_c < iVar3) deaths += 1; else births += 1;
```

`l2_kingdom::population::update_one` tested `base` in both places. `docs/kingdom.md` §5's
`[V]` pseudocode wrote `birthRate` — a name it never defined, one line below `births = Pct(pop,
Pct(base, factor))` — and `base` was the nearest thing called a birth rate. **[V]**: the
decompiled body, and `crates/l2-game/tests/differential.rs`, which had been printing the
consequence since it was written.

**What it was, in the original's own saves.** *"The population arithmetic comes out within one or
two of the original's — births 79 against 80, deaths 96 against 95"* was the differential's good
news, and it was a rule. `siege-lastturn.sav` county 1: 799 people, factor 75, ladder rate 14, so
the scaled rate is 10; Spring in band 2 is a death rate of 12. `10 < 12` puts the person in the
deaths, **79 and 96, which is the file**; `14 ≥ 12` put it in the births, 80 and 95, which was
ours. `siege-old_turn.sav` county 3 is the same at 11%. Both are now a unit test with the file's
numbers typed in.

**Moved, and ablated.** `differential.rs`: **agree 900 → 907, moved-and-agree 258 → 264** of 279;
seven rows gone — `births`, `deaths` and `population` on both siege pairs and `pop_band` on
12->13 — and none arrived. Putting `base < death` back restores all seven, and turns four tests
red: the new unit test, both B16 tests and `realm_fives_county_diverges_…`.

**It retracts part of C69, and the retraction is the reason to read this.** C69 found by an
exhaustive survey that a county's death count cannot go negative on the season it dies, only on
the season after, and the B16 test and `Quirk::ExtinctCountyRecordsNegativeDeaths`'s doc said
the same. The survey was exhaustive and correct **about our function**. A county of one sits on
the ladder's 100% rung, which beats every death rate, so our comparison always gave it the extra
birth and it landed on zero. The original scales that 100% by happiness first — 25% at no
happiness, below a Diseased Winter's 43% — so the extra person dies and the county records −2.
`docs/bugs.md` B16's plain sentence had been right all along. **A survey over our own
implementation is a statement about our implementation**, and it overturned a correct catalogue
entry — the same shape as C61 overturning C58, with a test to make it look settled. C69's
paragraph carries a pointer; `crates/l2-kingdom/tests/quirks/main.rs` now asserts the survey turned
round (a living county does go negative, and the fixed path never does).

**Also changed.** `realm_fives_county_diverges_…` in `tests/reproduction.rs` pinned our divergent
chain at 66 deaths and 414 people; it is 67 and 412 now, and its *"births match either way"* line
was the same error — band 2's 16% sends the person to the deaths and the file's band 3 to the
births, 62 against 63.

---

**C171 — The game's films play, from a decoder of ours; and five things the inventories said about them were wrong.**

`crates/l2-smk` decodes all 45 `.smk` files and `crates/l2-game` plays each where one of
`Smk_Play`'s seven callers does. `docs/formats/smk.md` is the whole of it; this entry is the
part that corrects something already on file.

### The premise of D5a is overtaken, not settled

D5a asked which LGPL decoder to link, on the finding that no permissive one exists. None is
linked: the decoder is ours, MIT, written from the format description. **What makes that safe
to believe is the method, and it is worth reusing:** the LGPL `smk` crate was built in the
scratchpad and run as a **black box** — its API read off generated rustdoc, its source never
opened, nothing committed — and its per-film hashes of every frame's pixels, palette and
samples are pinned as literals in `crates/l2-smk/tests/corpus/main.rs`. A copyleft implementation
can be an oracle without being a source. D5a itself is left for the lead to close.

### `Msg_DrawWindow#16` and `#21` do not speak after the film

`docs/audio.json` and `docs/audio-triggers.md` both said the animated capture and ending
branches *"speak AFTERWARDS … the trigger is the film ending"*. `Smk_Play` returns as soon as
`Smk_Open` has decoded the first frame and run `Smk_PlayLoop` once, so the
`Msg_PlayVoice(DAT_004F0374, DAT_004F0354)` on the next line runs **with the film's opening**.
**[V]** from `Smk_Open`'s body. Built the other way it would have been a voice nobody hears
until a film is over.

### The capture film cannot be reached, and two sound sites stay `blocked` for it

`County_ChangeOwner` (`0x004A72FE`) posts the nine *"we have taken"* letters, groups
`0x75`…`0x7E`, with **category `0x0D`** — the animated capture branch's category. Nothing in
this workspace posts one: `l2_kingdom::conquest::change_owner` says the letters are left to a
caller, and there is none. So the capture film, its window and its voice are built and tested
with a hand-posted record, and `Msg_DrawWindow#15` / `#16` are **not** marked reproduced — the
same call `#24` got for the tip screens. The name of the gap is the letters, not the film.

### Setup page 1's ids were never contradictory

`crates/l2-game/src/screens/setup/mod.rs` recorded as unresolved that `FUN_00432B05`'s hotspot 4
plays `lom.smk` while the painter draws *"Lords of Magic?"* third. `node tools/oracle/widgets.js
widgets 4dcb48 4` answers it: the table's records are in drawing order and carry ids 1, 2, **4**,
3 — and the third is the page's only **kind 3** record, so the trailer fires on the release
while its neighbours fire on the press. The item had been wired to page 10.

### The outcome banner read four siege outcomes as two

`outcome_pair` mapped a siege to pair 2 when the player won and 3 when he lost.
`Battle_SelectOutcomeBanner` (`0x00478419`) has four: took the castle 2, **held it 4**, driven
off 3, **lost it 5** — so a player who held his castle was told he had taken one. `outcome_banner`
replaces it for both banner arms and picks the battle film's row. **[V]** from the body; the four
arms read as four different `L2.eng` group 82 sentences, which is the check on the mapping.

### Screen `0x44` has no writer

An image-wide scan for `C6 05 50 AC 4E 00 xx` — `mov byte ptr [g_screenId], imm8` — finds 52
distinct immediates and no `0x44`; the other 48 stores to `g_screenId` are `mov [g_screenId], al`
restoring a remembered screen. So the Smacker test page, `Smk_ReplayIntro` and the forty-name
table behind it are unreachable, and `docs/arms.json` files its two widget handlers `dead`.
**[D]**: exhaustive over immediates, and relies on the register stores only ever copying ids
that were written first.

---

**C172 — The Exploration option flipped a flag nothing read, and the fog is built now.**

`g_optExploration` (`0x0053F264`) has been in `Options`, the setup screen, the options page
and the save since save version 12, and **nothing in this engine read it**: the switch looked
like it worked and did not. In `Lords2.exe` it has eleven readers and every one but the
options page's Yes/No is a map painter. **[V]**, each read in the decompilation:
`Map_RenderIso` (`0x0040526E`, two surround arms), `Map_RenderAlignedRow` (`0x00405AE9`, one),
`Map_RenderOffsetRow` (`0x00405C2F`, three), `Map_DrawTile` (`0x004063C1`), `Map_DrawTileApex`
(`0x00406673`), `Sprite_TopIt` (`0x004071A0`), `Map_DrawArmies` (`0x00408438`) and the dead
`FUN_00406BBA`; `Screen_AdvancedOptions` (`0x00414F68`) draws it; `Opt_ToggleExploration`
(`0x00434693`) and `NetAct_SetGameOptions` (`0x00447E0B`) write it; `Setup_CommitOptions`
and two resets zero or commit it. **No input arm, no AI step, no simulation pass and not the
minimap reads the option or its bit** — the AI lords see everything.

The painters test it with tile record `+2` bit `0x20`, the seen bit. Its writers, all
**[V]**: `FUN_0046E067(x, y, r)` sets the `(2r+1)²` square; `Unit_Step` (at every tile
centre, army only) and `Army_Create` pass 6; `FUN_0046DFD5` passes 1 for every tile of a
county and is called by `County_ChangeOwner` and at the end of
`Game_SetupRealmsAndCounties`; `FUN_0046DF51` clears the plane from `Map_InitScenario` and is
the only thing that ever clears a bit. **Every writer tests `g_localPlayer` and none tests the
option.** `Save_Write` carries the plane, because `g_tiles` is block 0.

**Checked against data, not only code.** The England turn-one fixture was saved with the
option off, and its seen bits are *exactly* the local player's county and a one-tile border —
bit for bit, 4,096 tiles (`crates/l2-scenario/tests/explored.rs`). The battle and turn saves
hold at least the squares round their armies and the borders of their counties; what else
they hold is where those armies walked, which no save records, so that half is a lower bound
and is stated as one. **The radius of 6 is verified from below by data and exactly only by
the decompiled literal.**

**Three things this found that were wrong about our own documents.** `draws-map.md` §5.2
said *"six draw functions"* and listed seven, named the toggle as `FUN_00447E0B` (that is the
network action), and gave `FUN_0046E067` a width and height it does not take.
`docs/mechanics.md` said the work was *"setting it as units move and counties change hands"*,
and it is four writers, not two: the new game's start county and a raised army both reveal.
And a draw test's own first version asserted that the `base` bank's frame 0 — the picture of
the dark — was blank at both zooms. It is blank at the near zoom and a green diamond at the
far one; the test's option-off control caught the first half of that and a measurement
settled the second.

**The one divergence is representation.** The original's plane is the local player's, so a
network game's machines each hold a different one — which cannot be lockstep state. Ours
keeps a bit per realm (`l2_kingdom::explore::Explored`), every writer sets the bit of the
realm the original sets it for *when that realm is the local player*, and the viewer's plane
is exactly the original's. It is simulation-written, in the save (version 20) and in the
digest. **And one ordering, disclosed:** our walker marks an army stopped on the commit that
empties its path, where the original stops after crossing into the last tile, so the
destination's square is revealed on the commit — same tiles, one crossing earlier. *(Gone:
C184 stops the walker where the original does, and the reveal is at the edge again.)*

---

**C173 — A left click on a field opens the information panel, and the panel says what the field is.**

Three reports from one player, whose reports of the original have held without exception:
the left click on a field *"still brings up placeholder"*, the right click opens the right
screen with *"the text for that field … not filled in"*, and there are *"debug squares still
on the town square … and the fields"*. All three **[V]** against the decompilation.

**The click.** `Map_Click` (`0x0043CE1A`)'s farmland arm is `_DAT_005681CC = 3; g_screenId =
4; FUN_0041B032();`, and the right release's `FUN_0043CAF4` ends in the same two statements;
`FUN_0041B032` picks the tile half on `g_pickedTileUnit == 0`. So on your own field the two
buttons open one screen. `docs/arms.json` `0x0043CE1A/field-brush` said the mode byte *"is
what makes the information panel draw the crop table instead of the tile panel"* — nothing on
that path reads it, and both buttons write the same 3 — and the arm was answered with a popup
of ours on screen 0, `ours/brush-popup-on-the-map`, now removed. The paths still differ in
one respect, recorded and not built: `FUN_0043CAF4` also selects and recentres on another
county when no unit is picked.

**The words.** `TileInfo_Draw` (`0x0041C208`) draws a field from `DAT_004D2EC8`, sixteen
bytes a terrain value — heading, body, icon, mode — and **the table's own descriptions for
wheat (30/35 … 30/39) and cattle (30/44 … 30/47) are read and never drawn**: those two modes
run `TileInfo_DrawGrain` and `TileInfo_DrawHerd` instead, which draw groups 77 and 22. The
table is transcribed and asserted against the player's image. `FUN_0041BEFE` also draws an
inset well we did not, and gives a flooded or parched field of yours row `0x11`, not 5.

**What is still missing, measured.** Four county figures those reports draw are excluded in
`docs/stored-fields.json`: `+0x278` and `+0x274`, what an event did to the grain and the herd,
and `+0x24C` and `+0x270`, what the weather did. The *"no outside factors"* sentences are
drawn exactly when the original's figure is provably zero — `Event_RollAll` runs before the
grain tick and only *Rats*, *Grain found*, *Mad cows*, *Wolves*, *Bad cattle* and *Cow
bonanza* write the two percentage bytes — and the figure lines are not drawn otherwise.

**The squares, and every other thing of ours on the map and the screens**, are behind a
debug overlay, off by default, flipped by Ctrl+D (`Prefs::debug_overlay`,
`ours/debug-overlay-toggle`): `Sprite_TopIt` puts a banner on the town's quadrant 0 and a
herd on a pasture and nothing else, and `Sidebar_ButtonClicked` is a hit test that draws
nothing. Ctrl+D because the window procedure has no letter arm and `Edit_TypeChar` rejects the
`0x04` it sends.

---

**C174 — The information panel's body-face headings were in the unit half, not the tile half: three drawn in body and five not drawn.** **[V]**

C150 recorded that *"the tile half's headings are `&g_fontHeading`"* and *"the unit half's use
`Pen::eng`, which is the body font, at the same slot"*, and left *"five call sites in a half
this change does not touch"*. The brief that followed read that as five call sites in
`TileInfo_Draw`. Reading both painters' call sites:

| painter | `&g_fontHeading` calls | ours before |
|---|---:|---|
| `TileInfo_Draw` (`0x0041C208`) | 3 — heading 30/`local_20` at `(0x28, R*16+0x40)`, its farm-field suffix 30/`local_c` at `g_penAdvance + 0x28`, the county name `Ui_DrawCentred(100, …, 8, R*16+0x18, 0x1C0)` | the county-town heading and the county name, both already heading; the suffix belongs to the farmland arm, which is not built |
| `TileInfo_DrawGrain`, `…Herd`, `…Castle` | 0 | — |
| `UnitPanel_Draw` (`0x0041B19D`) | 8 | below |

`UnitPanel_Draw`'s eight, and what each draws now:

| call | was | is |
|---|---|---|
| 31/2 at `(0x18, R*16+0x30)`, transport | body, at `(0x28, R*16+0x40)` | heading, at `(0x18, R*16+0x30)` |
| 100/`unit[+0x167] + scen*20` at `g_penAdvance + 0x18`, transport | not drawn | heading — the cargo county |
| 31/`local_20` at `(0x28, R*16+0x40)`, merchant 0 and peasants 5 | body | heading |
| `(owner + 0x5D)`/`nameIndex` at `(0x28, R*16+0x30)`, every army | not drawn | heading |
| 16/0 at `(0x38, R*16+0x130)`, own army with no band | not drawn | heading |
| `Ui_DrawNumber(mercMen, '@', "", 0x38, …)`, 16/`mercBand`, `Ui_DrawUnitNoun(mercMen, mercTroop*2 + 0x34, …)` | not drawn | heading, chained on `g_penAdvance` |

`DAT_004D422C` is a NUL, read out of the image. `Ui_DrawUnitNoun` (`0x0041AC3E`) is
`value == 1 ? index : index + 1`, without `Ui_DrawCount`'s `-1` arm. C150's *"five"* is
`UnitPanel_Draw`'s `Eng_DrawString` heading calls outside the mercenary-band branch.

**And a claim in `docs/draws.md` is contradicted by the same function.** Its *And a second
dead thing* says `local_14` is *"read nowhere in the function"*;
`Sprite_WGenSprite(local_14, 0x28, R*16+0x60)` reads it, and `screens/info.rs` already draws
those five frames as the unit icons. Not edited here.

Test: `chrome_text::every_unit_panel_heading_is_in_the_heading_face_inside_its_box` — six
units, each line found in `Fntl2_22.pl8` at its call site's own position, inside
`Ui_DrawBox(8, R*0x10 + 0x20, 0x1C, 0x1B − R)`, and not found in `Fntl2_14.pl8`.

---

**C175 — `Glyph_Draw` raises 23 characters in the body face, `g_glyphWidths` is 224 bytes, and `L2.eng` dropped every string with a byte above `0x7F`.** **[V]**

**The raise, from the instruction bytes.** After `add [g_drawY], eax` (`y += record[0x0D]`,
`0x00402A91`), `Glyph_Draw` (`0x00402A14`) does `cmp dword [ebp+8], 0x005AF8F0` —
`g_fontBody` — and `jne 0x00402B0E` past everything below. Then three times:
`xor eax, eax ; mov al, [ebp+0xC]`, `cmp eax, lo ; jl`, `cmp eax, hi ; jg`,
`dec dword [g_drawY]`, with `(lo, hi)` = `(0x61, 0x6D)`, `(0x73, 0x77)`, `(0x80, 0x84)` and the
decrements at `0x00402AC0`, `0x00402AE2`, `0x00402B08`. The argument is the index `c - 0x20`
that `Ui_DrawText` passes, so the raised **characters** are `0x81…0x8D`, `0x93…0x97` and
`0xA0…0xA4` — 23 — in **`Fntl2_14.pl8` only**. `Glyph_Draw` has nine call sites, all in
`Ui_DrawText`, all passing the same font and index, so both shadow passes and the drop shadow
move with the glyph. The test is the code and not the picture: `0x86` is `'a'`'s frame and
raised, `0x87` is `0x80`'s frame and raised while `0x80` is not.

**The table was missing 96 bytes.** `Ui_DrawText` looks up every byte above `0x1F`, so
`g_glyphWidths` runs to index `0xDF`: 224 bytes, ending at `0x004D72CF`, where another table
begins; no absolute address in the file points into `0x004D71F1…0x004D72CF`. Eleven of the 96
are glyphs — `0xA0…0xA7` and `0xDF…0xE1` — and our 128-byte `GLYPH_MAP` drew them as blanks;
five of the raised characters are among them. `pl8.md`'s *"highest frame the table asks for"*
was 104 for that reason and is 105, which every face still holds.

**`Eng::get` returned `None` for any string with a byte above `0x7F`**, under a comment saying
the file is Latin-1 and that `from_utf8` would reject those bytes. It ran `from_utf8`. The
English file has nine such strings — 295/2…295/10, the bullets of *"What should I do each
turn?"*, each opening with `0xB7` — and `group(295)` read two strings of eleven. `Eng` now
returns each byte as the `char` of the same number, which is the number `Font` indexes with.

**What could not be done as asked.** The brief wanted the raise measured on a real `L2.eng`
string that contains a raised character. **There is none**: the English file's only bytes
above `0x7F` are those nine `0xB7`s, which have no glyph, and the DOS install's `L2.ENG` has
no raised byte either. The raise is reachable only through a translated `L2.eng`, and none is
on this machine. The test measures it on the two shared-frame pairs, and asserts the file's
high bytes so that a translated file turns it red.

Tests: `shell::glyph_draw_raises_three_index_ranges_and_only_for_g_font_body` (compares and
decrements read out of `Lords2.exe`; every character `0x20…0xFF` put to
`font::accent_raised`), `shell::an_accent_sits_one_row_above_its_own_frame_in_the_body_face_and_nowhere_else`
(ink of `0x86`/`0x87` one row above `'a'`/`0x80` in body, identical in heading, small and
eight), `shell::the_each_turn_help_page_keeps_its_nine_bullets`, and
`shell::the_glyph_map_is_the_table_in_the_users_own_executable`, now over 224 bytes.

---

**C176 — every play path now behaves as one of the original's two `Sound_PlayFile`
shapes, and the verb that never dropped a request is gone.**

`Sound_PlayFile` (`0x00427990`) returns at once while the one-shot buffer, `DAT_00522AEC`, is
still playing. Ours did that only for the troop cries and `Wall_Smash`. `Audio::play_speech` never
dropped a request, and the fanfares and `fire.wav` went through `Audio::play_effect`, which neither
dropped a request nor took the buffer.

**The statement in front of each reproduced call site splits them into two shapes.** `[V]`

* **Plain `Sound_PlayFile`: drops while the buffer plays.** Now [`Audio::play_file`]. This covers
  the speech lines (`Panel_OpenRation` ×2, `Sidebar_Button`, `Panel_SplitButton`, `Map_ZoomOut`),
  the tips' chained takes (`FUN_004B3ACD`), `Msg_DrawWindow`'s five message fanfares and
  `Battle_ChooseSettlement`'s `ff_batl.wav`, `Panel_JobDetail`'s `fire.wav`, the six troop-cry
  sites via `Sound_PlayTroopCry`, and `Wall_Smash`.
* **`Sound_StopOneShot()` then `Sound_PlayFile`: cuts off whatever is playing, and is never
  dropped.** Now [`Audio::stop_and_play_file`], with [`Audio::stop_one_shot`] for the stop. This
  covers `Msg_PlayVoice` in all three bands, and setup page 4's line (`FUN_00432CC8` ×2 and
  `Setup_ChooseCampaign`, each `S011_02.wav`).

**`play_speech` is removed, so no call site can regain the old non-dropping behaviour.** A request
that is dropped no longer becomes the buffer's occupant, so the clip that was there stays the one
`Sound_OneShotBusy` asks about.

**A behaviour change a player can hear.** The message fanfares pass `isSpeech = 1`, so the
**Speech** switch now silences `ff_msg.wav` and `ff_capt.wav`, and the Sound Effects switch no
longer does.

**The battlefield's H and V order now works while paused.** `Battle_FormationKey` (`0x0043C77A`)
checks `DAT_00553C6C == 0 && g_appPhase == 3`, and its `WM_CHAR` caller checks
`g_battlePhase == 2 && DAT_0057A0CC == 0`. Neither is the pause word `DAT_0053F238`, which
`Battle_OrderClicked` tests for click orders. So H and V change the formation while paused, as they
do in the original.

**Tests**, each ablated and observed red on its own assertion:
* in `audio_screens`, a zoom-out line and `ff_batl` requested over the ration line are dropped and
  do not take the buffer, and requested after the line ends both play;
* in `audio_wiring`, a letter's fanfare holds the buffer, the lord's voice cuts it off, and
  Speech: Off silences the fanfare;
* in `tips`, a troop cry holds a tip's next take back until 64 ticks after the cry's last sounding
  tick, as the narrator does;
* in `audio_battle`, V and H change unit `+0x09` while paused.

`a_screen_speaks_once` was rewritten. Its mid-line comparison had been measuring the rewind a second
trigger caused, and the drop hides that, so it now plays the line out and listens again.

**At merge.** The film merge (C171) had added one more caller of `play_speech`, which this branch
never saw: the ending film's narrator line, `Msg_DrawWindow#21`. Its own comment names it
`Msg_PlayVoice(DAT_004F0374, DAT_004F0354)`, so it is `stop_and_play_file(name, true)` by the same
rule as every other `Msg_PlayVoice` site. C166's sentence about the one buffer being "set by
`play_speech` and `play_file`" now says that `stop_and_play_file` took `play_speech`'s place, here.

---

**C177 — The job popup's five bodies drew nothing, the event letters drew no count, and a county with no castle has barracks for 2500.**

C164 carried the figures and recorded three painters missing. They are built,
each from its decompiled body, with every word out of the player's `L2.eng` and
our transcription only as the fallback. **[V]** on every address, coordinate,
lead and suffix below; each suffix pointer was read out of the shipped exe.

| body | painter | calls | groups |
|---|---|---:|---|
| grain | `Panel_JobGrain` `0x00413590` | 27 | 77, 22, 8 |
| cattle | `Panel_JobCattle` `0x00413B30` | 29 | 77, 8 |
| reclamation | `Panel_JobReclamation` `0x004140F3` | 6 | 77, 8 |
| castle | `Castle_DrawStatusBlock` `0x0041DEDB` via `FUN_00414220` | 13 | 71, 8 |
| iron, stone, wood | `Panel_JobIndustry` `0x00412E6B` | 12 | 76, 8 |
| event letters | `Msg_DrawWindow` category `0x0F`, `00470000.c:2067` | 3 + 8 | the event's own, 77, 8 |

Every call site is reproduced except the event arm's two `Ui_DrawNumber(+0x2F8)`
lines and the words chained after them (Plague, Wedding fever): `+0x2F8` stays
excluded for C164's reason, and a word placed from a number that is not drawn
cannot be placed. The blacksmith's full page (`Panel_JobBlacksmith`, 21 calls)
and the job's `iconvill.pl8` picture remain unbuilt, as before.

**Two things the reading turned up that are not the painters':**

* **The event letter is unreachable in our engine.** `FUN_00448D7E` posts it —
  `Msg_Enqueue(0, g_localPlayer, county.eventId, 0, 0x0F, county, 0, 0)`, once a
  frame from the loop at `0x004B99C0`, for `g_selectedCounty` when its
  `eventFired` is set and it is the local player's — and no function of ours
  does; no `Message::Event` reaches the ring. The painter is tested by posting
  the record directly. `frame_of`'s comment also states the arm's height rule
  (`eventId < 0x12E ? 0xC0 : 0xE0`, the county's id, not the record's) and the
  code ignores it; the eight events here are all below `0x12E`, so nothing drawn
  moves, and it is recorded rather than fixed.
* **`Castle_DrawStatusBlock` indexes two tables one word low.** `&DAT_004D8A0C +
  type*4` and `&DAT_004D8A24 + type*4` are right for types 1…5; at type 0 they
  read `CASTLE_WORKFORCE[4].1` and `g_castleGarrisonCap[5]` — bytes `c4 09 00 00`
  and `00 00 00 00`. So the castle builders' popup of a county with no castle
  says *"Boosts tax revenues by 0 %"* and *"Barracks for 2500 troops."*, and
  `siege-aftersie.sav` holds such a county of the player's. `[V]` on the bytes
  and the painter, `[I]` that a player sees it; reproduced, and not yet in
  `docs/bugs.md`.

**Measured and not chased:** an ordered castle with its materials delivered and
an industry split of 100 is staffed by nobody, because castle building's share
at `+0x130 + 3*4` is 0 after `order_castle` and wood cutting takes the county.
Whether `Castle_Order` leaves that share alone too was not read.

**Tests** — `crates/l2-game/tests/job_bodies/main.rs`, ten, each figure and word in its
own box at the painter's coordinates. Stored non-zero: the grain store, eating
and overall change; herd, births, deaths, slaughter, the overall change and all
four crowding bands; industry output, efficiency and both blacksmith figures;
castle types 1–5's bonus and barracks, and type 0's 2500. Made non-zero by the
rule's own road: the sowing, the yield, `+0x2FC`, `crop[0]`, `crop[2]` (fields
painted, seasons advanced), both materials owed and the hundred-season estimate
(`order_castle`), `+0x278` and `+0x274` (`event::fire` and the season ticks),
`+0x24C` and `+0x270` (a hand-set weather band and the tick). **Only ever zero:**
field reclamation (`+0x204`, `+0x214`), the castle builders and so any finite
estimate, stone's output, and the fertility band's input.

Sixteen ablations went red at the box they name. **Two stayed green and are
findings:** the iron popup reading the wood record passes, because every save
here produces equal wood and iron at the same 80%; and reclamation's `'@'` lead
as `' '` changes no pixel, both being glyph-less.

---

**C178 — A window over a page is in the page's colours, and we asked the
window.**

A player, twice: behind the first tip on the raise-army screen and on castle building, *"the
screen behind it is color reversed. Immediately fixes after dismissing the tutorial screen and
doesn't return"*; and on a battlefield, *"it's all reverse color ...or..something. It's blue
grainy madness."*

**The original has one display palette and only a painter writes it.** `Screen_Armoury` ends
with `Palette_Set(armoury.256)`; `Battle_LoadAssets` sets `T32_bat1.256`. Nothing drawn over a
page touches it: `Tip_Show` (`0x00476DA9`) saves `g_screenId`, writes `0x27` and posts a
message; `FUN_00476E21` puts the byte back; `Msg_DrawWindow` (`0x0047309E`) calls no
`Palette_Set` in its 10,915 bytes. There is no dim, shade or remap table on this path at all.
`[V]`

`Machine::palette_name` asked the **top** screen, and the tip host and the message scroll —
like the menu bar, the options pages and save/load — name no palette. So any overlay turned the
page beneath it to the campaign palette. The tip made it look like a first-open defect only
because a tip shows once a game. It now takes the nearest screen that names a palette, looking
down through overlays and stopping at the first page, which is where `Machine::draw` stops.

**The battle report is a different defect, found while testing this one and not fixed here.**
`BattlefieldScreen::palette` names `T32_bat1.256`, and that file is read into
`Assets::battle` (`l2_view::scene::BattleAssets::palette`) and never into the shell's palette
map, which is the only place the presenter looks. The name resolves to nothing and
`.unwrap_or(&assets.palette)` quietly presents **every battlefield frame** through the campaign
palette, window or no window — since `75f08b8`, which is in the player's build. Nothing on the
battlefield path remaps indices, so the fallback is not harmless. This correction's own fix is
only that a window over the battlefield now *asks* for the battlefield's palette, asserted by
name in `tests/overlay_palette.rs`. A silent fallback on a lookup by name is what hid it: the
next palette a screen names and nobody registers will be hidden the same way.

**The test could not have been a canvas test**, which is the reusable part: every index on the
canvas was right, and the defect lived entirely between the canvas and the glass. The presenter
was in `main.rs`, where nothing can call it; it is `Machine::present` now, and
`crates/l2-game/tests/overlay_palette/main.rs` asserts presented colour at fixed pixels.

**A lead, not taken:** `main.rs` draws on the tick and presents on `RedrawRequested`, and the
palette is read at present time. An event that changes the stack between the two would present
the old canvas through the new stack's palette for one frame. `[I]` — winit's ordering was not
driven.

---

**C179 — `Tick_Pulses` resets its stamp, and the armoury carried the remainder.**

Three reports about the raise-army and armoury screens, read against the binary.

**The walker ran 1.6 times the original's speed.** `Tick_Pulses` (`0x004BBC80`) fires when
`0x13 < timeGetTime() - stamp` and then sets `stamp = now`, not `stamp += 20`. On a 16 ms tick
the pulse is every second tick, 32 ms. `Anim::tick` subtracted twenty and kept the rest — the
one reading under which the walk is exactly 200 pixels a second on every machine, which the
original reaches only on a frame of exactly 20 ms. That is the same reading `crate::press` makes
of `FUN_004B20ED`, the 30 ms gate beside it. `[V]` for the gate; *our tick is the frame* is
`[I]`, as it is in `press.rs`. **Every other `Tick_Pulses` consumer in the tree was written the
other way** — `industry.rs`'s `EVERY is PULSE_MS in 16 ms ticks`, the village — and is not
changed here.

**The walk is started by picking a rack, never by the `+`.** `FUN_004AABD8` has one call site,
`Armoury_ClickRack`'s first statement, with the type being *left*. `Levy_Seed` (`0x004AA90A`)
zeroes that type and the walk flag on every door into the armoury, so the first pick after a
door never walks: *"he did… after I picked something else?"* is the original. Two divergences
were ours: re-picking the open rack was refused (the `0x0D` arm tests no selected type), and a
re-seed left a walk on the floor. No tip can swallow the pick — `Tip_Update` has no `0x0A` or
`0x0D` arm.

**The levy slider was a click.** `Levy_SliderClick` (`0x00435CEF`) reads the arrows on
`pressed || doubleClick` and the track on the **level** `g_mouseLeftDown`, every frame; and
`WM_LBUTTONDBLCLK` sets no down bit. It had no `docs/arms.json` record, which is why the
inventory said nothing was missing.

---

**C180 — Five player reports were one unported function, and the lead that would have explained them all was measured and was not it.**

The reports, from builds `a5b112c` and `73df349`: *"industry values don't seem to update, and
for some reason mining started as off"*; *"the labor slider seems to reset each turn so that I
have to reassign peasants to wheat each turn"*; *"wheat does not show the +value when it is about
to be harvested, I'm noticing generally the industry numbers in the sidebar are inaccurate."*

**The lead first, because it was plausible and it was refuted by measurement.** C168 put
`Ai_ManageFarmsAll` at the head of the season, and an AI pass re-planning the person's county
would have produced every one of these at once. The original's gate (`0x0049A990`) is
`strength != 0 && isHuman == 0`, and ours tests the same two things. On England turn one and on a
new England, realm 1 has `is_human` set, and running the pass leaves the person's county's
labour, shares, industry share and fields byte-identical. `[V]`, measured on both paths.

**What it was: `Labour_Move` (`0x00439B52`) was ported as its first two lines.** The village's
drag and its double click (`Village_BalanceJob` → `Labour_Move`) moved the workers and stopped.
The function goes on:

```c
FUN_00439CC2(county, from, to);             /* men on a site switch it on */
Ration_Apply; County_RefreshEstimates; FUN_00448648(owner);
Labour_RecomputeIndustryShare; Labour_RecomputeShares;
Ration_Apply; County_RefreshEstimates; FUN_00448648(owner);
```

Each missing line is one of the reports, measured on England turn one's county 8 before the fix:

* **No refresh:** moving 36 foresters out left the wood row at `+86`, where the original shows
  `+57`. *"Industry values don't update."*
* **No `FUN_00439CC2`:** 36 men dropped on the mine left it switched off, its ceiling 0, its site
  idle, no iron row on the sidebar, and the season sent them home. C121 read the function a
  month ago and nothing built it. *"Mining started as off"* — see below for why it starts off.
* **No `Labour_RecomputeShares`:** the season's `Labour_Allocate` deals a county out from its
  eight shares and never writes one, so it dealt the old split back every season. *"I have to
  reassign peasants to wheat each turn."*
* **The missing harvest `+`** is the same shape: the grain tail (`0x0044D374`) matches ours arm
  for arm, and it was forecasting from a staffing the season had already undone. With the fix, a
  sown county forecasts `+432` on the turn before harvest.

`Kingdom::move_labour` is the whole function now, and `Industry_ToggleFromMap` gains the
`Ration_Apply` and the `FUN_00448648` it lacked. That last is the Readme's *"turning a blacksmith
on will reduce the resources available to other blacksmiths"*: on `siege-lastturn.sav` the second
smithy's ceiling halves from 180 to 90 on the click, where ours kept 180 until the season.

**Mining starts off, and that is the original.** `Game_SetupRealmsAndCounties` (`0x0049BD99`)
switches on one industry per start county: `for (i = 0; i < 4; i++) if (i != 2 && hasResource[i])
{ enabled[i] = 1; break; }`. Wood is record 0, so a county with a forest never starts with its
mine. `england-turn1.sav` agrees: five switches on, all forests, all in owned counties. Both our
paths agree with it — the importer (C57, not regressed) and `Scenario::from_map`. What was ours
was that the one road the original gives a player to turn that mine on without the map, putting
men on it, did nothing.

**And a new game had a second defect behind the first.** A new England opened with **no foresters,
155 idle and all four forecasts zero** in every start county. Nothing had computed an industry
ceiling before the opening season's `Labour_AllocateAll`, for two reasons, both `[V]` by call order:

* `Industry_ProduceAll` (`0x0044E852`) calls `Industry_LabourEstimate` after every production
  pass, and ours did not. A loaded game hid this, because the importer carries the last season's
  ceilings.
* `Game_SetupRealmsAndCounties` runs `Labour_Allocate; Ration_Apply; County_RefreshEstimates` twice
  per start county *before* switching the forest on, and ours did not run them at all. Every AI
  county is allocated again at the season's head by `Ai_ManageFarmsAll`; the person's is not. So
  his herd went through the opening season unminded: 47 head and −10 forecast. The save shows why
  the switch has to be off during those rounds: `Industry_ProduceAll`'s `symbols.json` note gives
  the realms' opening wood as *(0, 66, 66, 132, 166)*, and the 0 is the person's.

With both, **a new England's four AI start counties match `england-turn1.sav` exactly** for the
same realm, and the person's county matches the save's person's county job for job, ceiling for
ceiling and forecast for forecast, on a different seat. The four tests in
`crates/l2-game/tests/labour_move/main.rs` drive all of this through the village, End Turn, the setup
page and the map. Six ablations were run and each was red at its own assertion.

**One order is not the original's, `[D]`:** our industry passes run iron and stone over every
county before wood runs over any, where the original goes county by county. So the weapons
estimate made in the wood pass sees the whole realm's iron. It moves a smithy's ceiling for that
season's two allocations only, and `Panels_RefreshAll` recomputes it before anything is drawn.
Folding the passes would move `l2_game::save`'s pass indices.

**Open, and the reason each is open:**

* **"Generally inaccurate" may have a second cause we cannot measure.** `Industry_LabourEstimate`
  writes `efficiency = ramp(workers)` on every call, and C136 left that unported. With *Advanced
  Farming* off the ramp is a flat 80 and the write changes nothing. **All eleven saves on this
  machine have it off.** If the player plays with it on, the original's efficiency climbs several
  times a season (two refreshes per drag, three per switch, two more per season) and ours climbs
  once, so ours would under-forecast and under-produce. What would settle it: **two autosaves one
  End Turn apart from a game with Advanced Farming on**, and whether his game has it on.
* **The person's herd on a new England is 109 against the save's 101**, on county 11 against
  county 8. Every other figure of that county agrees. Not explained.
* **`docs/bugs.md` B12 looks wrong, `[D]`, not acted on.** It reads `Industry_ToggleFromMap` as
  toggling the castle share with the stale switch value. The decompilation's castle arm does that
  (`0x0043D309`, the call inside the arm) and then **toggles it again** with the new value
  (the shared call after the first refresh), so the share should end following the switch. A quirk
  default rests on B12, and this correction does not change it.
* **`Industry_ProduceAll` repaints every county's site tile, with no owner test, `[D]`.** Ours
  skips unowned counties. So a county that secedes keeps a working mine or forest on the map after
  `County_MakeIndependent` has switched it off: the picture and the switch disagree.

---

**C181 — a siege had no fire, no oil and no docked tower because five routines had
never been read, and the three documents that described them were wrong in ways that would
have built them wrong.**

C166 filed nine battlefield sound sites as blocked on mechanics. Six of them were five routines
of a siege, and this entry is what reading them end to end found. `docs/battle.md` §17 is the
mechanism; this is what was believed before, and what was built.

**Three descriptions were half-right, and each half would have been built.**
* `docs/audio.json` said `FUN_0047A814` is `Melee_Tick`'s oil arm. **It has a second caller**,
  `BattleUnit_Order`'s oil loop: a pot ordered downhill pours where it stands. And the first
  caller is reached because `Melee_AdjacentEnemyDir` (`0x004972F9`) **does not skip siege
  engines** — a man steps at a pot and the 999 arm puts it in melee. Built from the note alone,
  a pot would pour only if something engaged it, and nothing in `l2-sim` could.
* `docs/audio.json` said the bridge fire *"sets that cell and its neighbours burning"*. **It walks
  five rings along the bridge**, lighting only bridge cells beside something already burning,
  each seven frames longer-lived than the last. And its second caller is `Cell_TryEnter`: a
  besieger stepping onto a bridge sets it alight.
* `docs/battle.md` §6.3 said surfaces 10 and 17 are written by `0x00485675` and `0x00485861`.
  **`0x00485861` writes 0x10, which burns nobody**; `FUN_004859E5` turns it into 0x11 a frame
  later and floods the wood one ring a frame. And §14.3b filed the Readme's *"towers can not be
  moved again"* as unlocated: it is `FUN_00491492`, **which destroys the tower** and writes a ramp.

**Built**, in `crates/l2-sim`, as lockstep state: `fire.rs` (a fire is a class-5 record in the
same hundred slots as the arrows, remembering the surface it burnt; the oil stream is class 7;
the bridge fire; the wood fire and the AI garrison's fire arrows; `BattleMan_BurnTick`), the
tower half of `siege.rs` (the leading-edge test from `g_engineEdgeOrtho`/`Diag`, the dock search
from the polar facing, the ramp), the elevation-4 arm of the catapult strike, and their places in
`runner.rs`. Every new field is in `tests/lockstep.rs`' encoder, and the field census walks the
two structs that gained one. Six sites move from `blocked` to `reproduced`: **75 → 81 of 143**,
and reachable files **674 → 678 of 771**.

**Determinism**, proven over a siege that uses all of it: `l2_sim::proving` is a constructed
field — ours, like `our_castle` — on which a pot pours, a tower docks, a knight climbs its ramp, a
bridge and the men on it burn, and catapult shots bounce off a wall four high, inside two thousand
frames. A copy whose cue record is wiped every frame equals the untouched one at every frame; a
game with a sound `Director` listening equals one without at every frame and saves byte-identical,
with silent audio and with the install's.

**Our own castle cannot show two of the five**, and that is a finding about our layout, not about
the rules: a tower docks only against ground exactly two high and an AI's oil will not pour from
below two, and every wall `our_castle` draws is one high. `proving.rs` exists because of it.

**Found and not built**, each named in §17.8: men attack siege engines in the original (the 999
arm does not ask what it engaged) and `melee::engage` refuses them; rams and catapults still step
as one cell; the player's fire arrow; the engine side-step. One defect of the original is
reproduced and filed: `FUN_00485675` does not test its slot, so a cell set alight with the array
full burns for good — `docs/bugs.md` `B102`.

**The lesson is C140's, and the brief's.** A blocked row's note is a description written to
explain why something could not be built, and it is read for that and nothing else. Two of these
three were one clause short, and the missing clause was the caller.

---

**C182 — The press timer is one per widget record, the marker is now the kind
itself, a double click never holds the button down, and four yes/no boxes answered raw
clicks.**

Three gaps C148 and C165 left in `crates/l2-game/src/press/mod.rs`, and two more a player
reported while they were being closed. All of it is `[V]` from `Widget_Test` (`0x0040DA1E`),
`App_WndProc` (`0x004B29BE`), the per-frame latch `FUN_004B191E`, `Screen_FrameInput`'s arms,
`Screen_DrawWidgets` and the exe's own kind bytes (`node tools/oracle/kinds.js`).

**One pending press was one too few.** `Press` held a single timer and a single pending
widget. `Widget_Test`'s countdown loop walks **every** record, decrements each one's `+0x0D`,
and calls each kind-5 handler that reaches zero without returning — so two gauntlets pressed
a few frames apart both act, each on its own twentieth frame, and the same record pressed
twice restarts its own count and acts once. Ours dropped the first of two, drew only one of
them down, and a spinner pressed while a thumb waited **cancelled the thumb**. `Press` now
keeps a timer per record; `tick()` returns every handler owed, countdown first; `pressed()`
is gone and `is_pressed(i)` is per record, so the compiler found every painter.

**`arms.rs` could not see the declared kind, and now there is nothing separate to see.** C165
measured it: every options row declared `Kind::Press` under a `left-press-delayed` comment,
and `arms.rs` green. A widget's kind is now written `crate::arm!("<id>", Delayed)` — which
expands to `Kind::Delayed` and nothing else — and `arms.rs` reads that token as the marker,
taking the gesture from the identifier through `Kind::gesture`. A comment marker may not claim
`left-press-repeat`, `left-press-delayed` or `left-press-held`, since only a `Kind` handed to
`Press` answers those. Both ablations run: the row declared `Press` in its `arm!` turns the set
check red; a bare `Kind::Press` under the old comment turns the new rule red, naming the line.
**What remains possible**: a record filed `left-press` over a widget declared bare
`Kind::Repeat` with its own comment marker; the exe-gated kind-byte check is what catches that
one.

**A double click does not hold the button down.** `App_WndProc` answers `0x203` with
`DAT_004EADA1 |= 1` and nothing else, so `g_mouseLeftDown` stays clear however long the second
press is held, and its `WM_LBUTTONUP` raises no release. A kind-4 widget fires once and never
repeats; ours started the auto-repeat. And `docs/input.md` counted six screens that dropped
`Event::DoubleClick`: five did — diplomacy and its compose dialog, divide, the information
panel, the message scroll, supplies — and the battle prompt never had. Each now answers where
the original's guards do and nowhere else; `docs/input.md` §5 has the table. The county panel's
C156 double click still sets `slider_held`, which by the same fact the original would not —
**not changed here, recorded**.

**A held arrow did not repaint.** *"The click and hold seems to increase the value but it is
not visually shown until release."* The original paints on the frame the handler runs —
`Tax_IncreaseCounty` ends `Panel_Tax()`; the gift stepper and `SaveLoad_Scroll` set
`g_redrawRequest = 2`; `Battle_Frame` runs `Screen_DrawWidgets` every frame for the divide
rows, the supplies numbers and the trade panel. Ours repaints when dirty and a repeat is not
an event. `Press::take_redraw`, handed up by every screen that owns a `Press`.

**Four yes/no boxes answered raw clicks** — found by enumerating every exe record drawn with
frames 29 and 31, after a player met two of them (*"no sound on clicking the yes/no on save,
and it is still on mousedown instead of mouseup"*):

| box | kind | what ours did |
|---|---|---|
| save/load, `g_saveLoadWidgets` | 4 | saved on the click, no click, no picture — and **no 150-frame wait**: `FUN_004342F3` only sets a latch, `SaveLoad_Tick` writes `0x96` frames later |
| castle build, `g_castleBuildWidgets` | 5 | acted on the click |
| raise army, `DAT_004DD340` | 5 | Continue, tick and cross acted on the click |
| trade panel, `DAT_004DD838` | 4 | no click, no picture, no repeat — and the arrows step **ten** from repeat step `0x2C` |

The player's *"mousedown instead of mouseup"* on the save box is the one report here that the
gesture does not answer: kind 4 **is** the press. What he remembered is the wait.

**And one crash nobody had reached.** `supplies.rs`' `THUMB_UP_INDEX` was the literal 6, from
three rows of spinners, over a `ROWS` of two: either thumb fell into the spinner arm and
indexed a third row, twenty ticks after the press. It is `ROWS.len() * 2` now. Nothing had
fired a thumb through the screen until a double-click test did.

Fourteen `docs/arms.json` records. The ablations are in four groups and every one went red
where its test says; the list is in each test's own doc comment.

**The slider and the widget table share one `handle`, in the original's order.** C179 gave the
recruitment slider its own `DoubleClick` and `Release` arms, and when this branch's table arrived
they matched in front of it and the compiler called the widgets unreachable. The order is not a
matter of taste: `Screen_FrameInput` (`0x0042FF10`) is
`if ((Msg_HandleInput() == 0) && (Screen_HandleInput() == 0)) { …the fifty arms… }`, and
`Screen_HandleInput` (`0x004BA9C8`) is the per-screen **widget** pass while `Levy_SliderClick`
(`0x00435CEF`) lives in the `0x17` **arm**. So `DAT_004DD340`'s three kind-5 records are asked
first and the slider gets only what they did not take — not the other way round.
`RaiseArmyScreen::widget_press` is that hit test and its `bool` is the original's
`Screen_HandleInput() == 0`. Three consequences fall out of the same reading and each is now
written where it happens: `left_down` is set by **every** press, because `WM_LBUTTONDOWN` sets
`g_mouseLeftDown` whatever the press landed on, so sliding off Continue onto the track still moves
the knob; the right release meets the slider with no widget pass in front of it, because
`Screen_HandleInput` is left-button only; and a release reaches both halves, ending the record's
hold and clearing the level in one event. The two never collide geometrically — the band is
x `0x80…0x176` by y `base+0x10…base+0x40` and the records sit at (480, 336), (352, 256) and
(400, 260) — which is why nothing caught the order being wrong.

**Found and not fixed: the castle chooser is stranded by its own film, and it predates this
branch.** `CastleBuild_Confirm` hands `Smk_Play` a return screen of `0`, so in the original the
end of the film *is* the map. Ours pushes the film over the chooser and leaves the chooser to pop
itself on its next `update` — and `Machine::update` runs `run_tips` and `pump_messages` **before**
that update. `tip::DELAY` is `0x14` frames, so on any film longer than twenty frames the castle
screen's own advisor tip (`Tip_Update`'s `0x1B` arm) is seated the instant the film goes, the
chooser never gets its `update`, and the player is left on the chooser under a tip. **Measured
without this branch's timing anywhere**: pushing `Film::Castle(0)` over the chooser directly, as
`main`'s `confirm` did, and letting the real `castle1.smk` play strands it at tick 523 of 521
frames of film. `movies.rs` asserted the clean end state only because placeholder assets fail to
open a film and the whole sequence fitted inside twenty frames; the two tests now assert the film
is off the stack and say in full why they stop there. The fix is `g_smkReturnScreen` as a
transition — *"go to screen X"*, unwinding the stack — which is the machine's vocabulary and not
the input model's, so it is reported rather than smuggled in here.

---

**C183 — the battlefield was "blue grainy", ghosted and snapping, all three had
separate causes, and the test that held the merge up for a day was the *films*, not the siege.**

A player reported three things on one battlefield: the colours were *"blue grainy madness"*, men
*"reset on their square once as they move"*, and they left *"ghosting"*.

**Colours.** `Res_LoadStatic` (`0x00499859`) preloads `t32_bat1.256` and `t32_stn1.256`, and
`Screen_DrawBattlefield` (`0x004233F7`) ends with `Palette_Set` (`0x004B0AB5`) for a field battle
or a siege. That is a plain copy with no remap or shade table. Ours named `T32_bat1.256`, but
`shell::PALETTES` never registered it, so the presenter silently fell back to `base01.256`: 209,925
of 215,040 field pixels were wrong. Grass index 77 came out `(0, 97, 190)` instead of
`(64, 85, 12)`. It is registered now, and a message or tip over the battlefield resolves to it
through the same overlay rule as every other page. **Not the same cause as the tip backdrop.** The
siege arm (`t32_stn1.256`) is not ported, because its tileset is not loaded either.

**Ghosting.** The original clips men and horses to x 0–480, y 24–472 (`FUN_004BC020`).
`BattleFigure_Draw` and `FUN_004BE4DF` clip every sprite to that rectangle. Ours drew them unclipped
into the menu bar, the right column and the bottom strip, which nothing on the battlefield repaints.
`scene::FIELD_CLIP` is that rectangle.

**Snapping.** `BattleMan_Step` (`0x0048F1DD`) enters the next cell first (`FUN_00491B1F` moves the
map position), then counts `walking` 1, 3 … 15, and `BattleFigure_Draw` draws the man trailing
behind the cell he is already in. Ours drew the offset from the old cell, so each man was drawn up to
28 px behind his own square and then jumped a cell. A walking man is now drawn from the cell his
facing points into. Jumps of 16 px or more fell from 1,317 to 504. **The remaining 504 come from our
simulation stepping before entering and re-choosing direction every tick**, which the original never
does. That is left alone, because it changes battle outcomes, and it is documented in
`docs/battle.md` §13.6.

**Drawing does not change the battle.** `LiveBattle` is equal every tick, and `save::encode` is
equal: on `main` at `8a1b094` the painted and the unpainted play both fingerprint
`fnv1a dbe6c8fd57b4994a` (63,308 bytes). The honest limit of that second half, stated because the
first reading of it was too generous: `l2_game::save` is `l2_kingdom::save` plus a ten-field prefix
and holds **no `LiveBattle`**, so those bytes say the campaign around the battle came through
untouched, and the battle itself is carried by the per-tick `LiveBattle` equality and nothing else.
`tests/battle_picture.rs` drives a real battle through the screen stack and asserts pixels: the
palette's colours against the install's own `.256`, the man found by exact frame match advancing
every tick, nothing outside the field written, and the square he left equal to a fresh terrain pass.
Registration ablated is red.

**The red test was C171's films, not C181's siege work, and the suspicion is refuted by
measurement.** `painting_the_battlefield_with_its_artwork_does_not_change_the_battle` panicked with
*"a live battle"*: it read its casualty count off `g.battle` after 1,500 painted ticks and the
battle had been handed back. Built against `3774de3^1` — `main` the commit before C181 — that
battle ends at the same tick 655 with the same `Conclusion { winner: SIDE_B, cause: Annihilation }`
and is handed back at the same tick 902. C181 cannot be the cause: with no woodland, bridge, wall,
pot or engine on the field, every arm it added is unreachable here. The films landed *after* this
branch's base (`522bd8d`). `Battle_CheckOutcome` (`0x00477DFC`) ends a field battle the frame a
side's man count reaches zero, then counts `DAT_00568470` to 5000 behind the banner;
`Smk_OnFinished` sets that to 5001 when the outcome film ends. No film on the base meant the banner
kept its 5000 frames and 1,500 ticks still had a battle to read; on `main` the film opens and
`turn::finish_battle` takes it at 902. **The expectation was wrong and the simulation was right**:
the test keeps its claim — the two copies equal every tick — and counts casualties while there is
still a battle to count them from. The placeholder run, whose film cannot open, holds its battle
for all 3,000 ticks, which is the same rule seen from the other side.

**Measured and left alone: the ordered army always dies.** Seven seeds of that scenario — three
swordsmen and three archers ordered onto three crossbowmen and three macemen over eight cells of
open ground — annihilate the human side every time, 24 men to 0, the AI losing three or five with
only two or ten of those deaths in melee. Unchanged before C181 and on this branch's base, so it is
neither's; no claim is made here about what the original would do with the same twelve figures.
Written down because the determinism test is built on that battle.

**At merge.** The branch reverted its own presenter change so as not to collide with the overlay
palette's `Machine::present` (C178); what remains is the registration, which composes with that
rule. **C178's sentence that `Battle_LoadAssets` sets `T32_bat1.256` is wrong by the same reading:**
`Battle_LoadAssets` (`0x004987B7`) hands the tile renderer its geometry, and the palette is
`Screen_DrawBattlefield`'s `Palette_Set`. The two comments that repeated it, beside
`Machine::palette_name` and at the head of `tests/overlay_palette.rs`, are corrected here.

**Found and not built: the black overview panel is a missing painter, not a palette fault.** A
player on `main` without this branch also reported *"a black minimap"*. Registering the palette
cannot touch it — `ink.background` is the index nearest black, so our `fill_rect` is black in every
palette. The original paints the panel in `FUN_004BC51A` (`0x004BC51A`), registered by
`Battle_LoadAssets`' `FUN_004bc107(…, 0x1E0, 0x18, 2)` and scheduled four rows a frame by
`FUN_004BC1D1` out of `Battle_Frame`: a terrain raster of 2 × 2 tiles from `t2_bat1.pl8` (252
frames, one per `T32_bat1.pl8` tile), a 2 × 2 man from `t2_spri.pl8` over each occupied cell in the
**owning realm's shield colour**, and no viewport rectangle. Neither `t2_` sheet is loaded in this
tree; ours fills flat, colours by side, and draws a frame the original does not. `[V]`, from the
decompilation; left for a row of its own.

---

**C184 — C134 gave every unit a sub-tile counter and nothing drew it; a march ended a
tile early; and the gold ball of action had never been built.**

Two player reports against the same screen. On `A5B112C2B`: *"The army marching animation is
jumping from square to square, I remember there being an animation and some interpolation
between walking squares."* On `73DF34969`: *"The balls of the army movement are missing the
gold ball of action, it's just a grey ball like I can't get there when I attack a town."*

**The walk.** `Map_DrawArmies` (`0x00408438`) adds `table[zoom][facing][+0x149]` to a
unit's anchor, out of six 8 × 16 `i8` tables at `0x004D8108` … `0x004D8388` — carried now,
generated from the file and asserted against the user's copy. The unit's tile is already the
destination (`Unit_MoveInFacing` runs at the commit), so the offset drags the figure back;
the commit writes `+0x149 = 1` and admissions add 2, so a crossing is drawn at the eight odd
indices; and index 1 is 28 against a pitch of 30, so the figure hops two pixels at each
commit. **[V]** on the bytes, twice (the file, and our projection agreeing with every
heading); **[D]** on which indices are drawn. **The frame is one tick behind**: all four tick
handlers write `+0x07` before `Unit_Step`, which we reproduce outside the kingdom
(`l2_game::game::UnitFrames`) because a frame index is not the world's. `+0x1B` is not
stored: `Unit_StepOnce` is its only writer and moves it with `+0x149`, so it is always
`+0x149 / 2`.

**What ours said, and why nobody looked.** `campaign::draw_unit`'s doc said the tables had
nothing to index with — true until C134 — and that *"a unit mid-step would sit at its
destination tile in the original for the same reason it does here"*, which was never true.
The second clause is what made the gap look like fidelity. **A correct explanation of why
something is absent keeps being read after its premise has gone** — the same shape as
C123's comment above an unported tail.

**A march ended one tile early, in the simulation.** `movement::step` wrote `moving = false`
on the commit that emptied the path. `Unit_Step` (`0x00465D28`) does not: the commit returns
1, `moving` stays 2, the unit crosses the last tile, and the latched arm stops it at that
tile's edge. Drawn, ours left every finished army parked at `+0x149 = 1`, a whole tile back,
and re-walked that tile on its next order. **Fixed in the simulation**, which moves the
digest: a march now ends 8 road ticks (32 open) later. Three tests went red, and two were
asserting the defect's numbers — `the_wait_follows_the_units` (17, now 25) and
`a_unit_loaded_with_no_allowance_still_walks` (49, now 57). The third was this correction's own
presentation field reaching `Game`'s equality, now excluded from it. **[D]**

**The ball.** `Map_DrawPathMarker` (`0x004081A6`) tests `local_14 = flags & 0x50`, or `0x80`
with terrain other than `0x14`, *before* the cost, and draws `0x4E` — no owner, no reach, no
unit. Ours had only the cost arm, and a town's cost (100) is always past the budget. Its
placement was ours too, centred where the function adds `(0x14, 6)` and never centres. **An
enemy army is not an action tile**; the report's *"attack"* is narrower in the binary than in
the word.

**Still not done:** `Map_DrawArmies(mode)`'s two-pixel shift on the first cell of an offset
row; `SUBTILE_STEP_NET`; and our painter still draws every unit in one pass after every tile,
where the original draws each in its tile's lattice slot, so a figure walking back over a
later-drawn tile's overlay is on top in ours.

**The moved trajectory took a test with it, and that assertion was asserting an accident.**
`long_game.rs`'s `four_hundred_turns_of_england_reaches_the_rules_nothing_else_can` claimed
`Realm_SecedeIsolatedCounties` (`0x0044AE3C`) is reached in 600 turns of England. On the new
trajectory the human realm falls on turn 28, one realm ends with 13 of the 14 counties, nobody
is ever cut in two, and `SECESSION` never fires. The pass takes a county only from a realm
holding two or more contiguity blocks, and contiguity is the county neighbour list at `+0x5C`
and nothing else (`docs/kingdom.md` §6.1). Measured off the fixture's own lists — fourteen
counties, 39 undirected edges — **county 2 is the only cut vertex on the map**: county 1's list
holds nothing but county 2, and removing any other county leaves the remaining thirteen
connected. **[V]** So the pass can fire here only when a realm holds county 1 and something past
a county 2 that is not its own — enemy or neutral alike, `Territory_ExtendBlock` joining through
`County_IsNeighbour` (`0x00467E2C`) on same-owner adjacency. That is a fact about where the
armies went, not about a rule: a reachability assertion resting on one articulation point of one
map is a trajectory assertion wearing C27's clothes, and it had already survived two trajectory
changes by luck.

So the claim moved rather than being stretched or deleted.
`a_realm_cut_in_two_loses_the_far_half_through_the_turn_machine` deals the split in one line and
plays it through `l2_game::turn::end_turn` — the part `crates/l2-kingdom/tests/secession.rs`
never covered, that file driving the pass over synthetic chains only. What stays in the long run
is the invariant the pass maintains: after every one of 600 turns no realm is left holding two
blocks, measured by a new `max_blocks` census column, which is also what tells *"nobody was
split"* from *"the pass is not running"*. Not asserted, only measured: the mutiny fires again at
turn 100 and a tax rate at or above 20 at turn 78, which C134's table in that test calls
unreachable.

---

**C185 — the drag selection box is `Village_DrawBand`, and *"we could not find it drawing"* was spent as *"the original does not draw it"*.**

A player on `ee0cb92`: *"the drag selection box has disappeared, it was probably a debug thing
that you removed with other debug boxes."* It was not a debug thing. C173 put every marker,
outline and line of ours that the original does not draw behind `Prefs::debug_overlay`, and the
village's rubber band went with them on this sentence, which was in the source beside it:

> `Village_BandStart`'s hit region is read out of the binary and is wider than the picture — x 0
> … 0x1FF, y top … top + 0x178 — but **nothing in the decompiled corpus was found *drawing* the
> band**, so the outline is ours and so is its colour.

**`Village_DrawBand` (`0x00412795`) is the corpus drawing the band**, forty lines below
`Village_DrawCluster` in the same region. It was missed because it is not reached from
`Village_Draw`: it is a per-frame painter that opens on a **screen-id guard** rather than on a
name that says *village*. The body, whole:

```c
/* admits 0x02, 0x05 and 0x06, then rejects 0x02 and — after FUN_004120E0
   restores the saved 480 x 320 band — 0x06. So only 0x05, the band, draws. */
if      (x0 < 0)                          { w += x0; x0 = 0; }
else if (0x1FF < x0 + w)                  { w = 0x200 - x0; }
if      (y0 < g_villageTopY)              { h -= g_villageTopY - y0; y0 = g_villageTopY; }
else if (g_villageTopY + 0x178 <= y0 + h) { h = (g_villageTopY + 0x178) - y0; }
FUN_00403cf4(x0, y0, w, h, 0x20);
```

`FUN_00403CF4` is now `Ui_DrawRectOutline` — four `FUN_00403A8F` lines in one colour, twenty-two
call sites — and `0x20` is `rgb(255, 255, 255)` in `Base01.256`, the palette
`Screen_DrawCampaign` sets and the village never replaces, because `Village_Draw` paints over the
campaign screen rather than clearing it. So the band is **white** and ours was amber; and the
clamp is the original's, both branches written as `else if`, so a band that starts left of zero
is never clamped on the right. All of it is reproduced, with the install's index used where the
install's chrome is loaded and our own ink where it is not — the rule `county::draw_strip`
already follows for `CountyStrip_Draw`'s black `0x3F`.

**Its twin was already right, by luck.** `0x0041298A` — now `Battlefield_DrawBand` — is the same
routine for `g_screenId == 0x2A`, and `battlefield.rs` draws that band ungated because that
screen was written after C173. One band gated and its identical twin not is the shape of the
error: the gate was applied per *call site*, from a search for the painter by name, and the
search missed one of the two.

**What stays gated, checked one at a time.** The other twenty-odd sites C173 gated are ours: the
county-anchor and field squares on the map (`Sprite_TopIt`'s farm arm is the pasture herd and
nothing else, and the crop is the tile's own artwork, which `MapScreen::field_graphics` now
paints — so those are the *"a lot of the little orange/brown squares around icons"* the same
player also noticed going, and they are the *"debug squares still on the town square on map and
the fields"* an earlier report asked for); the garrison marker, whose banner `draw_flags` flies
from `FUN_004071A0`; the selection ring, against which the original's answer is the flood fill;
the besieger dot, whose original is `Flags1a.pl8` frame `0x82` over the *castle* and is still a
missing draw; the sidebar focus outline, which a player asked for by name; the End Turn hover
colour, which `Screen_DrawEndTurn` passes as `0x16` whatever the pointer does; the county strip's
quadrant outline, over quadrants the original leaves invisible; and eighteen status lines and
*not built* stubs, in our own font, on screens whose originals carry no such words.

**One hole this opened and did not close.** `Screen_DrawCampaign`'s far-zoom arm is
`Ui_DrawBox(0, 0x19C, 0x1E, 4)` and then four draws into it — `Eng_DrawString(0x65,
g_scenarioIndex, …)`, `Eng_DrawString(0x22, 0, …)`, `Ui_DrawYear(g_year, …)` and
`Eng_DrawString(0x22, 1, …)`, in `&g_fontHeading` at colour `0x3F`. Our status line sat in that
box and is gated, so at the far zoom the box is now **empty**. Neither picture is the original's:
the box wants the map's name, the season and the year out of `L2.eng` groups 101 and 34. Filed
rather than invented.

> **Closed by C189**, which also corrects this paragraph: there is **no season** in
> that box. The painter makes three heading draws — the map's name, *"Year"* and `Ui_DrawYear` —
> and a fourth in the body face, and none of them is a season. A hole filed from prose rather
> than from the listing carries the prose's errors into whoever closes it.

**The lesson.** *"Nothing was found drawing it"* is a statement about a search, and C173 spent it
as a statement about the binary. The two differ by exactly the strength of the search, and this
search was by name in a corpus where the painter carries a screen id and not a name. Rule 5's
*"we could not find it"* is a finding to report — and a finding is a thing to hold at arm's
length, not a licence to switch a draw off.

---

**C186 — a stand-in for an absent player was installed on the path a present player
uses, and the player watched his own army charge without him.**

A player on `ee0cb92`: *"my men in battle started moving before I clicked"*, then *"I actually
didn't see the enemy's units moving hence me thinking enemy ai on my troops"*, then *"it might be
that enemy ai is getting applied to my units"*. The first hypothesis — our battle AI runs on the
wrong side — is **false, and was measured rather than argued**: `tests/military.rs`
`the_battle_ai_thinks_for_the_enemys_units_and_not_the_players` passes unchanged on the base
commit. `Battle_UpdateAllUnits`' guard is reproduced exactly, the attacker raises as army A on
side 4 and the defender as army B on side 0 (`Battle_InitArmies`, `0x0047EFEE`), and no handler
ever ran for a human unit.

**What actually moved them was ours, in `l2-game`, and it was documented as a deliberate
deviation.** `engagement::begin_fight` — *"`Battle_Start` minus the screen"* — ended with

```rust
for (side, human) in [(SIDE_B, a_human), (SIDE_A, d_human)] {
    if human { let enemy = runner.home(other_side(side)); runner.order_side(side, enemy.0, enemy.1); }
}
```

under the comment *"This is the click a player makes on the first frame."* It was written for the
**headless** battle, where there is no player to click, and `begin_fight` is shared with the
**watched** one, where there is.

**`Battle_Start` (`0x004778A0`) orders nobody.** `[V]`: it runs `Battlefield_Build*`,
`Battle_InitArmies`, `FUN_00480F8B`, `Battle_UpdateAllMen` and `Battle_UpdateStrengthAdvantage`
and returns; there is no `Order_*` call in its 655 bytes. `Battle_RaiseSide` (`0x0047FEA7`) →
`BattleUnit_Create` (`0x00480662`) gives every figure a `tg x`/`tg y` equal to the cell it stands
on. And it writes `DAT_0053F238 = 0xFFFFFFFF`, so a battle opens **paused** — which is why this
was visible at all: the player saw the first frames and could tell the movement was not his.

**An unordered unit is not inert, which is the half worth naming.** `BattleMan_FireMissile`'s
`Missile_FindTarget` arm carries no human guard, so a player's archer stands on its cell and
shoots whatever comes inside its range. *Standing* is the behaviour; helplessness is not. The
player's own testimony — *"units don't advance on their own"* — is the binary's arithmetic as
well.

**Fixed by moving the stand-in one level out**, into `engagement::fight`, the headless path, as
`charge_for_the_absent_player`, with the reason on the function rather than in a comment on the
line. `begin_fight` is now `Battle_Start` and nothing else. A headless battle is byte-for-byte
what it was — `tests/seam.rs`' fought battle is still 3,100 ticks, 178 → 0 against 182 → 22 — so
no lockstep digest moved.

**The second report was true and was not a defect.** The enemy really did stand still.
400 peasants against 200 puts `Battle_UpdateStrengthAdvantage` (`0x0047FC01`) near −50 against
`g_aiAggressionThreshold` of 5, so every field handler takes its cautious branch; with no attacker
in `hit_memory` and nothing inside a charge radius of 8 or 9 cells, the only movement left is
`Order_ToRallyWaypoint` — and **a rally waypoint is the side's own deployment marker**. `[V]`:
`Battlefield_BuildRandom` fills all three of a side's waypoints, both rally groups, from the tile
it just found the marker on. A cautious AI orders itself to stand where it is. The player must
come to it. `tests/military.rs` `an_outnumbered_ai_holds_its_ground_and_does_not_advance`.

**Two measurements in the tree were this, and one attribution in a held branch was wrong.**
The ledger's `ordered-army-always-dies` — seven seeds, the human side annihilated 24 to 0 while
the AI lost 3–5 — was the ordered side walking into a standing, shooting defence; only the human
side was ever ordered, so *"the ordered army"* and *"the player's army"* were the same set and
nothing distinguished them. And `worktree-agent-a55ac6f31e368d8c9` was held on *"defending AI
archers walk to 13 cells instead of standing and shooting"*. **That branch measured no AI unit.**
Its only measurement of 13 cells is a unit test whose walking archer is `human: true` and moved by
`order_unit`; its field evidence is a flipped verdict in `seam.rs`, which records no side, state
or position. Its own `send_figure` fix routes `order_side` — that is, the very order `begin_fight`
was injecting into the player's army — into `State::Shooting`, and its `close_to_attack_tick` has
no side test on the walking arm. The archers that walked were as likely the player's. The branch
is untouched and still held; what changes is that its premise now has to be re-measured against a
`begin_fight` that orders nobody.

**Re-measured 2026-09-17, against a save of a battle the player gave no order in.**
`noorders-start.sav` / `noorders-end.sav`: 52 men against a 129-man county levy, no order, the
defence held with 60 of its 129. Fought unordered, ours holds it eight times out of eight and
leaves the defence 47 — `tests/seam/no_orders.rs`. So the held branch's state 17 lands, and the
premise it was held on is answered from the *AI's* side: of 322 arrows in that battle 83 leave
state 17, none of them before the first melee casualty, because `Order_ShootAtUnit` sits on
`UnitOrder_FieldFoot`'s aggressive arm and the AI has to be hit first.

**And the stand-in had to point twice.** One order runs out: state 17 stops a closing archer at
bow range and `movStraff` holds it there, the unit re-forms on it, and a cautious remnant 40 cells
away never comes — `engagement::tests` and the seam's fought battle both stood off at 12,000
ticks. `point_again_for_the_absent_player` re-issues the charge each 100-tick window **at the
enemy's living centre** rather than at its home marker, which is what a player's clicks do; the
opening order is unchanged, so no fixture's first frame moved.

**The rule this is under is rule 5, and the failure mode is the one rule 5 exists for.** The
deviation was *declared* — the module header said `fight` issues *"the one order a player always
issues"* — and declaring it is what made it invisible. A stand-in for a missing input belongs on
the path that is missing the input, never on the one where the input arrives.

---

**C187 — Two cattle reports, one defect and one faithful quirk, and the
difference was only decidable because both saves were read.**

Two reports arrived together and looked like one bug:

> *"I don't know why 16 cows are being lost this season."*
> *"It shows idle and +8 cows, then I click the slider towards industry, then suddenly
> +12 cows, should be less since I moved toward industry instead of farming."*

**They are not one bug, and establishing that was most of the work.** Both saves were loaded
and diffed field by field. The first county holds 80 head on eight pastures with 114
milkmaids and 150 people; the second holds 99 head with 259 milkmaids, 48 idle and a cattle
ceiling of 303. Those are different diseases with the same presenting symptom — a cattle
forecast the player could not account for.

**The defect: `Herd_LabourEstimate` (`0x0044DD4D`) fills two words and we took one.** The
loop over `workers = 0 … population` writes the growth-maximising staffing to `+0xD8`, which
`Labour_Allocate` fills up to and which we had, *and* the **first staffing at which births
stop trailing deaths** to `+0xD4`, which we never wrote at all. `County::labour_wanted[1]`
held `County::new`'s zero in every county of every game this engine has ever played.

That word is the herd's only distress signal, and it has **four** readers, all interface:
`Panel_JobDetail`'s red worker count (`screens/info.rs`, `screens/job.rs`), the county
strip's *short* produce frame (`screens/county.rs`), `Village_RebuildIcons`' unselectable
shortfall icons (`screens/village.rs`) and the minimap's labour overlay band
(`County::minimap_bands`). All four were reading a zero, so all four said *nothing is wrong*.
His county wanted **149** milkmaids and had 114 — 47 % staffing, which
`land::herd_growth` turns into seventeen extra points of death rate, and there is no
arrangement of 150 people that would have tended 80 cows. The game had a way of telling him
that and we had disabled it.

**`[V]`, and not against one save.** Every original save stores `+0xD4` for every county, so
the search runs against the game's own answers with nothing inverted.
`crates/l2-kingdom/tests/cattle.rs` sweeps **every `.sav` this machine can open** — twelve
positions, both words, every county — and the fallback arm is live in three of them:
`lastturn.sav`'s county 1 stores 302 and 302 because its herd cannot break even at any
staffing its county could supply, and the least-bad count *is* the argmax, so floor and
ceiling coincide. Two other positions store 153/153 and 173/173. One arm was `[I]` and stays
so: no save holds a county with no people, so what the floor reads when the loop never runs
is unobserved; `LABOUR_NO_FLOOR` is used because that is what every other job writes for
*no requirement*.

**This moves the lockstep digest.** `labour_wanted` is inside `l2_kingdom::save`'s canonical
encoding (VERSION 5 put it there), so `counties[id].labour_wanted[1]` moves from 0 to the
break-even staffing on every county with `pop_band != 0`, at both of `Herd_LabourEstimate`'s
call sites. Nothing in the simulation reads it — `Labour_Allocate` reads `+0xCC + slot*0x0C`
and never `+0xC8 + slot*0x0C`, verified by exhaustion — so no rule changes; the digest moves
because the field is state and is hashed.

**And that is why one ablation had to be run a different way.** Deleting the write from
`Kingdom::herd_season_tick` and running a whole season is **green**: `Panels_RefreshAll`
rewrites the record afterwards and nothing downstream reads it in between, so the two call
sites are indistinguishable from the end of a season. The test that distinguishes them runs
`Pass::HerdSeasonTick` **alone**. Writing only half of a two-word record is the deviation
whether or not anything can see it, but *"the ablation is green"* is a fact about the test
and is written beside it rather than quietly not mentioned.

**The second report is the original's, and the branch left it alone.** The mechanism is
`[V]` off `Season_Advance`'s call list (`docs/kingdom.md` §3.4): `Population_UpdateAll`,
then `Labour_AllocateAll`, then `Panels_RefreshAll` — and `County_RefreshEstimates` lives
inside that last one. The cattle ceiling is bounded by the loop's `workers < population`, so
on a county that wants everybody on cattle it **rises with the population** — and it rises
one pass *after* the allocator has already dealt the newborns out. They land in Idle, and
the next `Labour_Allocate` to run for any reason hires them. Traced on his save: the ceiling
goes 305 → 344 across `RefreshEstimates` while the labour stays at 305, leaving 53 idle; the
slider click re-allocates and the forecast rises. Moving towards industry really does buy
him milkmaids. `docs/bugs.md` **B103**.

**One thing on that arm was ours.** `Kingdom::set_industry_share` named `FUN_00439122` — the
*drag* handler — and county `+0x2C`, and ran `Labour_Allocate; County_RefreshEstimates`
**twice** with no ration pass. `Labour_SetIndustryShare` (`0x0043933B`) writes `+0x08` and
runs `Labour_Allocate; Ration_Apply; County_RefreshEstimates`, once each. The omitted
`Ration_Apply` is the one that bites: `herd_eaten` sizes the herd the estimate that follows
searches over, and the forecast subtracts it twice. `Ration_Apply` is
`ration::preview` here for the reason `Kingdom::set_ration_wanted` gives — it records and
does not spend, and a slider dragged a hundred times in one gesture would otherwise eat the
county. Fixing it does not change his number and the correction says so.

**The finding under both of them.** The two spare words of the twelve-byte labour record were
imported as nothing at all, and C151 already recorded the *ceiling* half of that — three
sidebar forecasts that were the tail of an estimate pass ported without it. This is the same
omission one word to the left, found four hundred turns later, in the same function. **A
partially ported function does not announce the part that is missing**, and the part that
was missing here was the only one a player could see.

---

**C188 — the audio layer had no `stop`, and *"blocked on finding a caller"* was
blocked on nothing.**

Two player reports on `EE0CB9233`, and one root each.

**"VO doesn't seem to stop when the dialogue that produces it is closed, eg tutorial it
will finish the line."** `Msg_Dismiss` (`0x00476768`) is four statements of state and one
that is not: `if (g_messageGroup != 0xc2) Sound_StopOneShot();`. `Opt_ToggleMusic`
(`0x004349A4`) has the same call on the arm that turns music *off*, so the Music row
silences speech as well. `Audio::stop_one_shot` had been written, documented against its
address, and **called from nowhere in the workspace** — the verb existed and the two sites
did not. The inventory could not see it: `tools/oracle/sounds.js` scans for the nine
*play* primitives, so all sixteen `Sound_StopOneShot` sites are outside the census by
construction, and `docs/audio.json` was green with every voice line `reproduced`. **A
census of what the game asks for cannot tell you the answer goes on too long.**
`docs/audio-triggers.md` now says so in the section that excludes them.

Group `0xC2` — `L2.eng` 194, *"Foiled again."* — is the original's one exemption and is
reproduced with it; the ablation that drops the guard is red.

**"No VO for 'A band of scottish pikemen are available for hire, my lord' with a
mercenary."** `docs/audio.json` filed eight sibling voice thunks `blocked`, all eight
carrying one note: *each is one `Sound_PlayFile` behind one table index, so the work is
finding the caller rather than the sound*. **Seven of the eight callers were one grep of
`tools/oracle/decomp/` away**, and had been for as long as the corpus has existed. The
note was written once and copied to eight records, and the copy is what made it look
answered: nobody re-reads a sentence they have already read seven times.

Three of them are now built — `Sidebar_Button` hotspot 1's mercenary offer
(`FUN_004B3714`, `S016_01` … `S016_12`, and band 1 is the Scottish pikemen exactly),
`Panel_OpenPopulation`'s health line (`FUN_004B3768`), and the map information panel's
sentence about whatever it opened on (`FUN_004B37BC`, both openers of screen `0x04`).
`reproduced` 86 → **89** of 143; `blocked` 23 → **19**; the non-voice files this engine can
reach, 30 → **55** (56 since the front end's `S011_01` greeting, `FUN_00497A34`; `voice_and_audio_metrics.rs`), and the install total this engine can reach, 678 → **703** of 771.

**Three things the reading found that building would not have.**

* **`g_screenId = 0x17` has two writers and only one speaks.** `Armoury_Button`
  (`0x00435AE8`) id 2, *Change*, opens the same screen silently. Ours reaches it by
  `Transition::Replace`, so the previous tick's stack is what tells the two arrivals apart
  — without that gate a player toggling Change and Continue hears the band announced once
  a second. Asserted both ways.
* **The tables are not conventions.** `0x004E2058` reads `S020_01, _02, _03, _04, _04,
  _05, …` — entries 3 and 4 are the *same file*. `healthBand` is `0 ..= 4`, so a
  `format!("S020_{:02}", band + 1)` would have spoken `S020_05.wav` — a file that ships —
  for the healthiest county in the game, and nothing would have gone red. It follows that
  **`S020_05.wav` is named in the binary and unreachable in play**, `battle5.wav`'s
  situation. `S246`'s table is out of order too (`_02, _04, _03, _01`). Every table here is
  transcribed from `.data`.
* **The eighth thunk has no caller, and that is a finding about the original.**
  `FUN_004B39E8` plays the degraded castle's three lines, `S075_02`/`_03`/`_04`, all of
  which ship. Zero `E8` rel32 calls, zero `E9` jumps and zero dword references anywhere in
  the image reach it; its sibling `FUN_004B3714` scores exactly one (inside
  `Sidebar_Button`) under the same scan. `docs/bugs.md` **D40**, `docs/audio.json` `dead`,
  and the fourth entry in `tests/sfx.rs`'s pinned set. **"Blocked on finding a caller" and
  "there is no caller" are different answers to the same question, and only one of them is
  reachable by building.**

**What stays blocked, with the real reason rather than the copied one.** `FUN_004B36C0`
(`Ui_OpenConfirm`, `S010_*`) — the caller is known and we have one of its thirteen call
sites, the battlefield's autocalc, which is a field on `BattlefieldScreen` and not a
`ScreenId`; a confirm box that is a screen unlocks all thirteen at once. `FUN_004B3940`
(`CastleBuild_Select`, `S071_*`) — the only one of the eight whose trigger is a click
*inside* a screen, and the selection is that screen's own field. `FUN_004B3994` (`S035_*`)
— screen `0x20`, a front-end page not in `ScreenId` at all. `FUN_004B3B92`
(`Msg_DrawWindow` ×4, the lord sting) — needs `voice_tick` to return a list, unchanged.

---

**C189 — three screens each drew a comment instead of a field, and all three
comments had been true when they were written.**

Three unrelated player reports, one shape. Every one of them is a *stale premise* left in the
source as a sentence, still read as a fact after the thing it denied had been built.

**1. *"When I attacked and it asked me to decide it said I had 0 men, I think it's because it
was just mercenaries."*** `FUN_004224E7`, the roster painter screens `0x12` and `0x13` share,
ends both of its modes with `Ui_DrawCount(g_units[p].menTotal, 0x48, …)` — the unit record's
`+0x168` — and folds the band into its own row on every one of its seven rows,
`if (g_units[p].mercTroop == local_c) local_10 += g_units[p].mercMen`. It has to, because
`Mercenary_Hire` (`0x004AC7F3`) adds the band's men to `menTotal` and **never touches `+0x16C`**:

```c
g_units[unit].mercMen  = (&DAT_00568dc8)[band * 0x14];
g_units[unit].menTotal = g_units[unit].menTotal + *(int *)(&DAT_00568dc8 + band * 0x14);
```

So an army raised with nothing but a hired band carries seven zero counts and a real total, and
the two numbers are *not* interchangeable. Ours summed the seven counts for the total and passed
`Unit::troops` raw for the rows. The right number was already on the question —
`turn::Question::attacker_men`, read from `u.men` — and was **never drawn by anything**. Fixed by
passing the two totals into `draw_roster` and by folding the band in one named place,
`engagement::roster_of`, which both the question and the report now read.
`tests/military.rs` `a_mercenary_only_army_is_not_drawn_as_no_men_at_all` asserts the two ways of
holding two hundred pikemen paint the identical prompt.

**2. The box at the far zoom was empty, and C173 is the correction that emptied it.** C173's own
closing note filed this and did not close it. `Screen_DrawCampaign`'s (`0x0040F5FD`) zoom-2 arm:

```c
Ui_DrawBox(0, 0x19C, 0x1E, 4);
DAT_0058FE2C = 1;  g_penAdvance = 0;
Eng_DrawString(0x65, g_scenarioIndex, 0x40, 0x1A8, &g_fontHeading, 0x3F);
Eng_DrawString(0x22, 0,  g_penAdvance + 0x50, 0x1A8, &g_fontHeading, 0x3F);
Ui_DrawYear(g_year,      g_penAdvance + 0x60, 0x1A8, 1);
DAT_0058FE2C = 0;
Eng_DrawString(0x22, 1, 0x50, 0x1C6, &g_fontBody, 0x3F);
```

Drawn, from the player's own file, with our transcription only as the fallback. **Group 34 has
exactly one consumer in the whole binary and it is this arm**, which is rule 6's test, not a
naming lead: its two strings *are* this box's vocabulary, and the second of them — *"Click on
the county you wish to view."* — is the game saying what the far zoom is for.

**And the correction that filed it described it wrong.** C173's note and `docs/screens.md` §7
both say the box wants *"the map's name, the season and the year"*. **There is no season in this
box.** The painter makes three heading draws and a season is not one of them; the season is on
the menu bar, out of group 29. A hole filed from prose rather than from the listing carries the
prose's errors forward — this one would have had an agent hunting for a season draw that does
not exist.

**3. *"It says Court of LORD1 even though I wrote a name when I started the game."*** `LORD1` is
not in `L2.eng`. A scan of all 317 groups for a lord-plus-digit returns nothing, and group 7 —
the only default-name group there is — holds *"No player"*, *"The Knight"*, *"The Baron"*, *"The
Countess"*, *"The Bishop"*, indexed by the **lord** and not by the realm. So it was not a
fallback showing through: it was ours. **One defect, not two** — the typed name reaches
`Game::player_names` correctly (`Player_SetHuman`, `0x0049BAE9`, and `tests/text.rs`
`start_puts_the_typed_name_into_the_realm` has asserted it all along) and `court.rs` ignored it,
under this comment:

> The original draws `g_playerNames + realm * 0x2C` here; **nothing in this tree carries them
> yet** and `screens/battle.rs` has the same hole.

True when written. False from the moment hand-off 2 existed, and the comment is why nobody
looked again. `screens/battle.rs` had the same line for the same reason and is fixed with it;
both now go through `message::lord_name`, which is `g_playerNames` with group 7 behind it — the
original's own two sources, in the original's own order.

**What the three have in common is the thing worth keeping.** `tests/text.rs` enumerates four
hand-offs a typed name has to survive and tests each one; all four were green while the court
drew `LORD1`, because the fifth — *the array onto a screen that is about the player* — was not on
the list. A chain of hand-offs is only as long as somebody wrote down, and the end of the list is
not the end of the chain. The same is true of the battle prompt: `attacker_men` existed, was
correct, was covered by a test that read the field, and **no test read the pixels**.

---

**C190 — a screen id is a destination, and we had no way
to say one. Two player reports, one missing idea.**

Two defects arrived as separate reports and share a shape: in both, the original states
where to *go* and ours could only say where to *come back from*.

> *"There doesn't seem to be a last-turn autosave either so I can't easily repro that for
> you."*

`Save_RotateAndWrite` (`0x0049A453`) keeps **three** turns, not one, and its names are three
13-byte literals — `lastturn.sav`, `old_turn.sav`, `safeturn.sav`, `[V]` out of `.rdata` at
`0x004DC2F0`. The rotation is `remove(safeturn); rename(old_turn, safeturn);
rename(lastturn, old_turn);` and then `Save_Write(lastturn)`, every step's failure ignored —
which is the whole reason a game's first autosave works. `docs/environment.md` has recorded
the *file name* for weeks and nothing had read the function; three deep is the part that
matters to the report, because the turn a player wants is often the one before the one that
went wrong.

**Where it is written was the second finding.** Exactly two callers, `[V]`: `Game_NewGame`
(`0x00497E2B`) and `FUN_0049A3E6` (`0x0049A449`), now `Season_FinishFade`. The latter fires
on `g_screenId == 0x24` — the bottom of the end-of-turn fade — and its statements are
*reload the seasonal art, repaint, present, fade back up, autosave*. So the file holds the
**opening of the turn that just began**, not the end of the one that finished, and
`l2_view::fade::is_darkest` already named that frame for the art reload without anyone
noticing the line beside it.

> *"After a castle film the player is stranded on the chooser under a tip."*

`CastleBuild_Confirm` (`0x00436B59`) calls `Smk_Play(castle1.smk + level * 0x10, 0x9E, 0x14,
0, 0)`. **The fifth argument is a literal `0`: the campaign map.** Reading all eight
`Smk_Play` call sites is what makes that mean something — seven pass `g_screenId` itself or
the front end's `0x1F`, which in a stack is *come back where you were*, and exactly one names
a screen that is not the one it was raised over. Ours popped the film and left the chooser to
pop itself on its next `update`; `Machine::update` runs `run_tips` and `pump_messages` first
and `tip::DELAY` is `0x14` frames, so on any film longer than twenty the castle advisor tip
seated itself and the chooser never got that update. The ablation reproduces the report
exactly: `[Campaign, Castle(1), Tip, Message]`.

`Transition::Goto(ScreenId)` is the idea that was missing — *go to screen X, unwinding the
stack*. It is neither `Pop`, which only knows what it is leaving, nor `Replace`, which leaves
everything underneath standing. The original needed no such vocabulary because `g_screenId`
is one byte, and a codebase that models one byte as a stack has to say the difference out
loud or it cannot say it at all.

**The autosave is raised, not performed**, and that is the part worth keeping. Seventeen test
files end a turn through the map screen; if `tick_fade` wrote a file, every one of them would
rotate the developer's own autosaves out from under them on every run — which is the exact
defect being fixed, committed by the fix. So a screen reports it the way it already reports a
widget click (`Screen::take_autosave`), the machine drains it, and `saves::run_pending` is the
only thing in the workspace that turns it into a file. Nothing of it is on `Game`, so it is
in neither the save nor the lockstep digest.

**What was left alone.** `Film::Ending { game_over: true }` stays a `Replace(Conquest)`: its
return screen is `g_screenId` *read after `Msg_Dismiss` has already entered `0x1C`*, so there
is no screen on the stack to unwind to and "become this" is what the byte is saying. And
`DAT_00553260`, the guard that suppresses the rotation, is not built — it is raised only by
`FUN_0049B973`, the multiplayer com-link-error resync, and we have no network game. Correction (#449): we have one
now; the guard is still not built.

---

**C191 — the only control on any job popup, and the sentence that
says it is one. Both were filed as missing, and the *table* was filed without half of its
own call.**

A player: *"I can't choose what type of weapon my blacksmiths are making."*

**Everything the choice does to the simulation was already here.** `County::weapon_type`
(`+0x290`) has been a field since C153; `industry::weapon_shares` is `Industry_WeaponShares`
(`0x0044F15B`); `WEAPON_COST` is `g_weaponCost` (`0x004D8990`); the AI's rota writes the byte
every season. What did not exist was **a way for a person to write it**, and there is exactly
one in the original: six hotspots over the smithy picture, `Hotspot_Test(0, 0x18,
&DAT_004DCA10, 6)`, dispatched from `Screen_HandleInput` (`0x004BA9C8`) and not from
`Screen_FrameInput`. That placement is why C61's denominator note exists: an enumeration of
the dispatcher scores this zero without it ever appearing as a miss.

**The record in `docs/arms.json` named the table and not the call, and that is the finding.**
`Hotspot_Test`'s first two arguments are **offsets added to every record before the test**,
and the call passes `(0, 0x18)` — which is exactly where `Sprite_WGenSprite(0, 0, 0x18)` puts
`Smithy.pl8`. So the six rectangles are in the **picture's** coordinates. Read as screen
coordinates, as a careful person reading only the table would read them, every weapon sits
twenty-four pixels high: a click a player aims at the pike lands on the bow, and it lands
*silently*, because the county still changes what it forges. `crates/l2-game/tests/job_bodies/main.rs`
asserts both corners of all six against the player's own exe so that reading cannot recur.
It is the same shape as `docs/arms.json`'s gesture field (C148): the record carried the
address that would have answered the question and nobody read the rest of the line.

**`FUN_0043A997` (`0x0043A997`) is five statements and four of them are the recompute**, now
`l2_kingdom::Kingdom::set_weapon_type`:

```c
county[+0x290] = weaponType;
Industry_LabourEstimate(county, 2, 7, 0xF, 4);
Labour_Allocate(county);
County_RefreshEstimates(county, g_seasonNext);
FUN_00448648(owner);
```

The order of the middle three is load-bearing and is **the opposite way round from
`Industry_ToggleFromMap`**: the estimate writes `labour_useful[7]`, the ceiling, and the
allocator deals against it, so a cheaper weapon takes more smiths *on the click*. Deleting
the leading estimate leaves the ceiling right — the two refreshes below it put it back — and
the **headcount** wrong, which is why the test reads the headcount. And the closing
`FUN_00448648` is the realm-wide half: a blacksmith's ceiling is a share of the realm's
stockpile split across every staffed smithy it owns, so **what one county forges changes what
another one can**. That is the Readme's *"turning a blacksmith on will reduce the resources
available to other blacksmiths"* seen from the other side, and England turn one cannot test
it at all — every realm there owns exactly one county, so the fixture is `siege-lastturn.sav`,
whose realm 1 holds three.

**Rule 6 again, and this time the group is a group of one.** `Panel_JobBlacksmith`
(`0x00413155`) is `L2.eng` **group 75's only consumer in the whole binary**, and index 0 is
*"Click on a weapon to change production."* — the sentence that tells a player the picture is
a control. A page of six invisible hotspots with that line missing is not a page with a
cosmetic gap; it is a control nobody can find, which is what the report was. Indices 1 and 2,
*"wood needed."* and *"iron needed."*, are in the file and **on no screen**: the two cost
figures pass `&DAT_004D3E9C` and `&DAT_004D3EA0` as their suffixes and both are the empty
string, so the iron bar and the log carry the meaning instead. Transcribed anyway, because
the group is the page's specification.

**What moves in the lockstep digest.** `County::weapon_type` is already inside
`l2_kingdom::save`'s canonical encoding, so nothing new is hashed — but the setter now moves
it, and with it `labour[7]`, `labour_wanted[7]`, `labour_useful[7]` and
`industry[2].next_season` **on every county of the acting realm**. No season pass changed and
the End Turn differential does not move: this is a player command, and it is a command in the
lockstep sense too — the original's own multiplayer arm is `Net_SendCommand(0x21, 0)` with
`FUN_0043A997` run on every machine, which is this crate's model already.

**Two smaller things went in beside it and one was a five-line stub of ours.** The job icon —
`Sprite_WGenSprite(DAT_004D2974[job], 0x41, 0x69)` out of `Iconvill.pl8`, whose job-9 frame is
overridden to `0x10` by the painter itself — was the last of the nine panels' missing draws,
and the recess had been drawn empty since C177. And `text::draw("THE SMITHY IS A FULL PAGE")`
is gone: `tools/draws/screens.json` had it under `literals_ours` and the draw audit's caption
test is what noticed, which is the inventory doing the job it was built for rather than a
person remembering.

---

**C192 — The battle overview panel was black, and the schedule that fills it is not
the one a single function shows.**

The player, on build `EE0CB9233`: *"battle is still a blue mess where the grass should be, a
black minimap"*. The blue was C183's palette. The panel was a painter we did not have: ours was
`fill_rect(ink.background)` — `ink.background` is the index nearest black in **every** palette,
so no palette work could ever have touched it — with a dot a *side* on it and a rectangle round
the camera.

**What the original draws.** `Overview_DrawRows` (`0x004BC51A`), registered by
`Battle_LoadAssets`' `Overview_SetSheets(t2_bat1.pl8, t2_bat2.pl8, t2_spri.pl8, 0x1E0, 0x18, 2)`
— entries `0x0B`, `0x0C` and `0x11` of the asset table at `0x004DA550`. Two pixels a cell from
`(480, 24)`, so the 80 × 80 field is a 160 × 160 raster ending exactly where
`Screen_DrawBattlefield` puts `Misc_bat.pl8` frame 0, at `(0x1E0, 0xB8)`. Per cell: frame
`cell[+3]` of `t2_bat1.pl8` — **252 frames of 2 × 2, one for each of `T32_bat1.pl8`'s 252
32 × 32 tiles**, so the same `gfx` byte indexes both — or, over a cell holding a man, frame
`g_realms[owner].shieldIndex` of `t2_spri.pl8`, which is seven 2 × 2 frames: an erase tile and
six flat colours. **The men are coloured by realm, not by side**, and a `shieldIndex` of 0 draws
no man at all. **There is no viewport rectangle.** `[V]`, and the file headers agree: 252 and 7,
all 2 × 2. **C183's trace of this, written without building it, was right in every particular
it stated** — the sheets, the 2 × 2 tiles, the shield colour, the absent rectangle, the four
rows. Re-derived here from the decompilation because it was a trace and not a finding, and what
it did not state is the two paragraphs below: how often the *full* pass runs, and that
`t2_spri.pl8` frame 0 is an erase tile on the same sheet as the men.

**Two dead branches, named so nobody builds them.** `flags & 0x1C == 4` reaches the second tile
sheet, which for a field battle is `t2_bat2.pl8` — size `0` in the table, absent from the
install, and skipped outright by the loader's non-siege arm. And column 0 draws the erase tile
when `g_appPhase == 3`, which is a start-up phase; `App_Draw` has taken it past 8 long before a
battle.

**The schedule is the part that cannot be read off one function.** `Overview_Step`
(`0x004BC1D1`) advances a row cursor, wraps it at `0x50 − n`, and paints `n` rows.
`Screen_DrawBattlefield` enters the screen with `g_mapRedraw = 1` and `Overview_Step(0x50)`, and
`Battle_Frame` then runs, once a frame while `g_battlePhase == 2` and `0x27 < g_screenId < 0x2B`:

```c
if (g_mapRedraw == 0) { Overview_Step(4);    Gfx_MarkSpriteDirty(0x1E0, 0x18, 10, 10, 1); }
else                  { Overview_Step(0x50); Gfx_MarkAllDirty(); }
FUN_004BC142(cameraX, cameraY);
```

Read that far and the honest reading is *"the full pass runs whenever `g_mapRedraw` is set, and
who knows how often that is"*. **`FUN_004BC142` ends `if (g_mapRedraw != 0) g_mapRedraw--`** —
so the full pass happens on the frame after entry and never again, and the rest of the battle is
**four rows a frame: a twenty-frame sweep**. `[V]`, and it took the callee to settle it. **It is
visible.** Eighty rows at four a frame means a man's dot appears at his new cell up to twenty
frames after he is there and vanishes from his old one just as late, so the panel and the
viewport disagree about where he is for as long as he walks. **How long that is in wall-clock
time is not claimed** — nothing here measured the original's frame rate. It is reproduced, and
`the_overview_panel_is_repainted_four_cell_rows_a_frame` asserts
that exactly four cell rows and no more come back into agreement per frame, and that twenty
frames sweep the panel.

**Why ours keeps a raster of its own.** The original paints into the back buffer and the
seventy-six rows it did not visit keep the pixels they already had. Our canvas has a yes/no box
and an outcome film pushed over it and the original's screen has neither, so `BattlefieldScreen`
holds the 160 × 160 raster and blits it whole. The schedule — which rows, in which order, how
stale — is the original's.

**And a screen nobody has: `Overview_SetSheets` has a second caller.** `FUN_00498DCB` registers
the same painter at `(0x1D2, 0x0B)` over the `t2x*` sheets with `Misc_ske.PL8` beside it, and it
is called by `Skirmish_Setup` (`0x0042B7F7`) and `Screen_BattleMasterRatings` (`0x00421707`).
All seven of those files ship. Skirmish is `missing` in `docs/features.json` and this says what
its sidebar is made of when somebody builds it. Built for the skirmish pages: C348.

**Left alone: cell byte `+2`.** The original's per-cell dirty bits (`flags & 3`) and its sheet
selector (`flags & 0x1C`) live in a byte `l2_sim::terrain::Cell` does not carry — it keeps `+0`,
`+1`, `+3`, `+4` and `+7`, which is what a `.skr` field battle writes. Repainting every cell of
the four rows visited is what `g_mapRedraw` makes the original do anyway, and the erase tile is
one pass of a cell the next pass draws terrain on. Modelling `+2` would be a simulation change
for no picture.

---

**C193 — the film ran on a tick, and the tick was two percent slow.**

> *"The sound seems to be a bit desynced from the video"* — in ours, not the original.

**What paces a film in the original, `[V]` on both halves.** `App_WinMain`'s message pump
(`0x0040E9AB`) has **no throttle at all**: `PeekMessageA`, and when the queue is empty
`App_IdleFrame` (`0x0040E8BB`) → `App_Draw` → `Battle_Frame`, straight round again. Its only
`Sleep` is the 200 ms one taken when the window is inactive. So the original has no tick and
no frame rate; it draws as fast as the machine allows, and anything paced reads a clock for
itself. `Smk_PlayLoop` (`0x0042DBC7`) does exactly that — `if (SmackWait(g_smack) == 0) {
…decode, blit, SmackNextFrame… }`, a poll that does nothing until the frame is due — so
**the whole of the film's clock is inside `smackw32`**, and the question *"audio buffer,
header rate, or the game's tick?"* is answered for the game's side before the DLL is opened:
not the tick, because there is no tick.

**And inside the DLL.** `_SmackWait@4` is 320 bytes at RVA `0x3170` of `Smackw32.dll`, and
the only imported function it calls is `WINMM.dll!timeGetTime`, at `+0xB0` — `[V]`, by
matching every `FF 15 <imm32>` in `BEGTEXT` against the import table and attributing each to
the export it falls in. So the deadline is in real milliseconds. Whether the sound driver
slews that deadline — the DirectSound path installs a `timeSetEvent` callback,
`_TimerFunc@20`, which also reads `timeGetTime` — is not decidable from the call sites, and
**it does not need to be**: measured over the install's 45 films, every sound track runs
`frames × period` long to within **1 ms**, on films as long as 131 s. The audio buffer and
the header's rate are the same clock. `crates/l2-smk/tests/corpus/main.rs`,
`every_track_is_as_long_as_its_picture`.

**Ours was neither.** `movie::Player` counts ticks of `TICK_MS` and converts, which is right
if a tick is 16 ms. The event loop said:

```rust
let now = Instant::now();
if now < self.next_tick { … return; }
self.next_tick = now + TICK;        // measured from *after* the wait
```

`now` there is the deadline plus however far the wait overshot, and the next deadline is
measured from it, so **the overshoot is kept rather than repaid and compounds once per
tick**. It can only ever run slow: overshoot is never negative. Measured with winit 0.30's
own wait primitive — `CreateWaitableTimerExW` with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
and `WaitForSingleObject`, which is what `ControlFlow::WaitUntil` runs on Windows — a 16 ms
tick came out at **16.31–16.42 ms**, +1.9 % to +2.6 %, with no work in the loop at all.

**So the drift grows, and it is a rate rather than an amount.** 2.4 % of `intro.smk`'s
131.5 s is over three seconds of picture behind sound by the end; 2.4 % of `bat_win5.smk`'s
3.6 s is 71 ms, under one of its own frames. That is why the complaint is about the long
films and why nobody saw it on a battle result.

**The fix is `clock::Ticker`**: every deadline measured from the deadline before it, so an
overshoot is repaid on the next tick, with a `MAX_CATCH_UP` of eight ticks past which a
stall is written off rather than fast-forwarded. It is in the library and not in `main.rs`
for the reason `audio::Director::listen` and `saves::run_pending` are — a binary's code
cannot be called by a test — and it reads no clock itself: it is integer arithmetic over a
monotonic reading the caller supplies, so `docs/netcode.md` D-12 is untouched.

**This was never only about films.** Every animation, press timer and tip in the game is
counted in ticks and every one of them was running two percent slow; the film is simply the
only one with an independent clock beside it to disagree with.

**What was measured and left alone.** Two constant offsets remain, and both are under a
quarter of a frame: a frame is shown at the first tick *at or after* it is due, which at a
16 ms poll is a mean 8 ms late where `Smk_PlayLoop`'s poll is microseconds; and a film's
track starts on the tick its screen reaches the stack while frame 0 is decoded on the next,
one tick later. Neither compounds, and closing either means either showing frames early or
opening the film inside the transition that pushes it.

---

**C194 — the standings page's own inventory row said the marker was
the leader's, and it is the category's. A dead button, and the two documents that
described the screen both described it wrong.**

> *"I can't click the Greatest Nobles button in the treasury view."*

The button was not the defect. `court.rs` answered it with `Transition::Stay` and said so
in a comment — *"`0x20` is not built, so this is the arm and not the destination"* — which
is the honest form of a gap and is still a live-looking button with nothing behind it.
`docs/arms.json` had it on file as `missing` and `docs/features.json` had the screen on
file as `missing`, so nothing was hidden; what was missing was the screen.

**Two records described screen `0x20` before it was built, and both were wrong in the same
place.** `docs/draws.md`'s inventory row said `flags.pl8` frame 5 was *"for the leader"*.
`docs/symbols.json` said the painter *"walks the realms at stride 0x160 and labels each
from `g_playerNames`"*. The painter draws **one** name, not five, and frame 5 is indexed by
`g_nobleTabX[g_nobleCategory]` — the **tab you are looking at**, not the realm that is
ahead. The file settles it without reading a line of code: frames 0…4 of `Flags.pl8` are
51 × 92 and frame 5 is **23 × 60**. A sixth banner would be 51 × 92.

Neither sentence was careless. Both were written by someone reading the painter *for a
count* — how many draw calls, which sheet — and a draw-call audit has no column for *what
is this frame of*. `CLAUDE.md`'s note on `[V]` is about exactly this shape: a true
statement about one question, promoted to an answer to another. What makes it worth a
number is that the audit's own note called seven draw calls for a standings table
*"suspiciously few"* and resolved the surprise the wrong way — the denominator was right
and the **noun** was wrong. It is not a table. It is a bar chart of five flagpoles.

**What the page actually is.** `Screen_GreatestNoble` (`0x0041593B`) draws one banner per
in-play realm, at `(g_nobleColumnX[slot], (100 - pct) * 2 + 0x2D)`, on a four-pixel pole
running from the banner's bottom edge down to `y 0x158`. `g_nobleColumnRealm`
(`0x004D2B58`) is `5, 3, 1, 2, 4`: **the seating order is not the realm order** and realm 1
stands in the middle. The pole is four `FUN_00403A8F` line draws, which is not one of the
audit's 26 primitives, which is why a chart of up to twenty lines counted as zero.

**`FUN_00415E42`'s seven scoring rules were written down nowhere**, and two of them are
behaviour rather than plumbing. Category 1, *Most castles*, reads realm `+0x4C` **as a
byte**. Category 6, *Greatest noble* — the overall standing, the thing the screen is named
after — returns a **flat 2 for every realm while `g_year < 0x4F6`**, so it reads
*"Greatest noble, undecided."* until 1270 in every game ever played. Neither is
discoverable from the painter; both are one `if` in a function the draw audit never
opened, because it makes no draw calls.

**The bars are a percentage of the leader, and a tie is not a lead.** `FUN_00415BDC` writes
`PctOf(score, best)` clamped to 0…100, so the leader's pole is always full height; sets
`g_nobleAllLevel` when every in-play realm scores the same, and then overwrites every bar
with **50**, the one number the page draws that it did not compute; and otherwise sets
`g_nobleTiedAtTop` when anybody else matches the leader. The name is printed only when
neither flag is set. The leader itself is chosen by `if (best <= v)` — **`<=`, so a tie
goes to the highest realm index** — which never shows, because the same function then calls
the category undecided. It is reproduced anyway: it is what would be printed the day either
flag stops being set, and a leader chosen the other way would be a different lord.

**The sound was `blocked` for a reason that turned out to be a choice.**
`docs/audio.json` files the castle chooser's five spoken names as blocked because *"the
selection is `CastleScreen`'s own field rather than anything on the `Game`, so a click that
changes it is invisible to the Director"*, and it filed `S035` the same way. But
`DAT_0055CE7C` **is a global in the original** — `Game_NewGame` zeroes it and it outlives
the page being closed — so keeping it on `Game::nobles_category` is the faithful placement
and the one that unblocks the sound. The edge is a counter, not a diff: `FUN_004B3994` has
exactly two callers, `Court_OpenGreatestNoble` and `GreatestNoble_SelectCategory`, and
**both call it unconditionally**, so pressing the tab that is already showing speaks again
and a diff on the category would swallow that press.

Two entries of the voice table are past what either caller can reach, and they are
different mistakes: `S035_08.wav` — the line for *"undecided."* — ships and is played by
nothing, and `FUN_004B3994`'s guard admits **nine** where the table at `0x004E2168` holds
eight, so index 8 would read `S075_01.wav` out of the next table along.

**What was left alone.** `Ui_OkButtonClicked` on this page sets `g_screenId = 0` — the map,
not the court it was opened from — and ours pops onto the court. That is `C190`'s
`Transition::Goto` and it is deliberately not used here: the original throws the court away
because one byte has nowhere to keep it, and the court is where the button was.
`docs/arms.json` `0x0042FF10/standings-ok` carries the reasoning. The multiplayer arm,
`Net_SendCommand(0x3B, 0)`, is not built; there is no network game, and the single-player
arm is what `Game::multiplayer` being false already means everywhere else. Correction (#449): it is built since, as
`command::RankRealms`.

---

**C195 — C124 fixed the wheat by reading one of `Grain_SeasonTick`'s three
band calls, and wrote it down as all three.**

> *"wheat fields still not showing the different stages of wheat growth."*

**"Still."** C124 found `Terrain_Set`'s live variant and built both halves — the repaint and
the frame term — and a test at the pixel. The player's build carried all of it. What it
carried was this, in `maps-layers.md` §5.5, in C124 above, in `campaign::field_variant`'s
doc and in `land::grain_repaint_fields`:

```c
band = FUN_0044CF6F(county.crop[2], county.fieldsGrain);
```

`Grain_SeasonTick` (`0x0044C8AE`) calls `FUN_0044CF6F` **three times, once in each arm**, and
that line is neither argument of any of them. **[V]**, all three call sites:

| `g_season` | the arm | the band reads |
|---|---|---|
| 1, Spring | `Grain_Sow`, weather cut, `crop[1] = crop[0] * 12` | `FUN_0044CF6F(crop[1], (byte)+0x206)` |
| 2, 3, Summer and Autumn | `Grain_Grow`, weather | `FUN_0044CF6F(crop[1], (byte)+0x206)` |
| 4, Winter | `Grain_Harvest`, weather | `FUN_0044CF6F(crop[2], (byte)+0x206)` |

`crop[2]` is cleared at the top of every season and refilled only by the harvest arm. So the
transcribed line banded a **zero** for three seasons in four, `FUN_0044CF6F` returns `2` for a
zero crop, and every grain field on the map drew variant 0 — the sparsest of the four crops —
from sowing until the harvest. The C124 test could not see it: it wrote the terrain byte by
hand and asserted what the painter made of it, and nothing asked what a season writes there.

**And the divisor is a field this project had filed as a duplicate.** `+0x206` is written
beside `+0x202` by the sowing arm — `fieldsGrain`, or `1` on a shortfall — and
`docs/stored-fields.json` excluded it as *"a second copy of +0x202 that only the tile graphic
reads"*. **Three functions read it and two write it.** `County_DestroyField` (`0x00469E5B`)
and `FUN_0046965A` step it down whenever `fieldsGrain <= +0x206`, and nothing steps `+0x202`
down; `County_DestroyField` charges its crop share against it, with an `else 0` when more
grain is painted than was sown. It is not derivable from the other two counts — destroy a
field and then paint two, and the orders disagree — so it is a county field now,
`County::fields_grain_standing`, imported, and in the save at version 25. **That `why` was
the same shape as C124's `[V]`: a true statement about one reader, promoted to a statement
about the field.**

**What a wheat field passes through, all `[V]` against the decompilation.** Frames are
`Terrain_Set`'s, `+ (stored & 3)` for the tile's own variation; `Roads1a … d.pl8` by season at
the near zoom (§1.1c), `Roads2a.pl8` in every season at the far one (§1.1b):

| terrain | frame | written by, and when |
|---|---|---|
| `0` wild | 80 | `Map_PlaceStartingFields` at setup; the brush's *abandon*; `County_DestroyField` when an army tramples it; `FUN_0046942C` at the next weather pass after a flood or drought |
| `0x19 … 0x1C` reclaiming | 108, 112, 116, 120 | the brush starts it; `Field_ReclaimTick` (`0x0044C093`) at 200/400/600/800 progress, then `1` |
| `1` fallow | 84 | setup; the brush; the end of reclamation |
| `2` sown, variant 0 | 88 | the brush; every season's band for a crop under one sack a field, or zero |
| `3`, `7`, `0xB`, variants 1–3 | 92, 96, 100 | `Grain_SeasonTick` → `FUN_00469D21`, **every season**, at under 41, under 81, and 81 sacks or more a field |
| `0x17` flooded, `0x18` parched | 130, 134, *base* bank | `Weather_UpdateAll` (`0x00449889`) → `FUN_00469A9C`, one field a county in weather 5 or 1 |

**There is no harvested stage.** The harvest repaints the band like any other season, from
what was reaped; the field stays grain through Winter and the next Spring sows over it. And
**the four crops are densities, not a growth timeline**: a county that sows 60 sacks a field
and tends it fully draws variant 2 in all four seasons, in the original as in ours. What
changes the picture through a year is the *seasonal sheet* the whole roads bank is swapped to,
and the band moving when the labour cap, fertility, the weather, a trampled field or a thin
harvest moves the crop per field.

**Four more things, found on the way.**

* **`kingdom.rs` called the repaint twice**, the second under a copy of the first's comment
  with both of its names stripped out. The repaint is idempotent, so it changed no pixel.
* **`County_DestroyField`'s repaint is unconditional** and ours returned early from both arms
  when the guard failed, leaving the tile standing. Ported now, with the `+0x206` arm.
* **The flood and drought damage is not built.** `Weather_UpdateAll` repaints one field a
  county to `0x17`/`0x18` through a round-robin cursor at `+0x15B` bounded by `+0x205`, before
  its *Advanced Farming* override — and `FUN_0046942C` turns every such field to **wild** the
  next season, so a flood costs a field for good. `l2_kingdom::weather::update_all` does
  neither. It is a simulation rule with saved state of its own (the cursor), outside a picture
  fix; recorded rather than built.
* **The England turn-one county's granary is empty**, so on that position nothing can be sown
  until seed is bought, and a field painted *before* the seed arrives gets no farmers until
  the next estimate round — `Field_SetType`'s own `Labour_Allocate` sizes the grain ceiling
  from the store. Both are the original's.

**The test is a year, through the screens.** `crates/l2-game/tests/wheat/main.rs` sows with the
brush's handler, presses End Turn four times through the machine with the fog on, and after
each turn paints the campaign map and requires the inner diamond of a lit field to equal the
terrain pass drawn with the **literal** frame `0x58 + (stored & 3) + 4v` — `v` transcribed from
the three calls above, not asked of `l2_kingdom` — and to differ from the other three, at both
zooms. Our field markers are over the selected county's tiles and cover a far-zoom tile
entirely; the test looks with another county selected, and says why.

**Ablated line by line**, and three of the ablations left the screen test green. Banding
`crop[2]` outside Winter, dropping the repaint call, dropping the variant term and fogging
the field each turn it red. Dividing by `fieldsGrain`, reading `crop[1]` in Winter and
deleting the shortfall arm do not: in that year no field is lost after sowing, the harvest
equals the standing crop and the seed covers a sack a field, so the screen cannot tell those
lines from their ablations. Each is pinned by a unit test in `l2_kingdom::land` that goes red.
**One more green was the test's own fault**: it first read `+0x206` back from the county to
compute what to expect, so deleting the write moved the expectation with the picture. It
pins the divisor from what it sowed now, and that ablation is red.

**The band is not only a picture, and one test went red for it.** `Ai_FindStandingCropTile`
(`0x004A689D`), the tile an AI raiding party (mission 7) marches at, accepts a plane-0 `0x20`
tile only when `2 < content && content < 0x17` **[V]**, the literal, and `ai_army::Aim::StandingCrop`
matches it. Terrain `2` is excluded. Under C124's reading every sown field sat at `2` for three
seasons in four, so **the AI's raids could not see a crop for most of the year** and fell back
to the county anchor. With the band right they find the harvest, which is the binary's rule.

**And that is why the branch sat unmerged.**
`l2-game/tests/ai_war.rs::the_ai_realms_survive_forty_turns_of_a_world_built_by_hand` was red
on it: realm 4 ended forty turns on one county with 2 people at health 0. The branch measured
three ablations — C124's band back → green; the raid finder blinded → green, realm 4 at 183
people and health 57; the old `destroy_field` back → still red — and left the question open:
is *"every surviving AI realm is fed"* a rule, or one trajectory's luck?

**It is one trajectory's luck, and re-measuring on `main` is what shows it.** Battles, the
clock, labour and the herd's break-even floor landed between `fb5c0ef` and this merge, and on
the trajectory they produce the test is **green with the fix in**: realm 4 is *conquered* at
turn 21 while at health 71 with 375 people, not starved, so assertion 2 — which only applies
to a realm still holding counties — never looks at it. Traced turn by turn, the lowest health
any surviving AI realm reaches in the forty turns is 45 (realm 2, turn 29) and it recovers.
The green is not the raid going quiet: blinding the raid finder still moves that world (realm
2 ends on 4 counties at health 67 rather than 3 at 85; realm 5 keeps 10 grain fields rather
than 6), so the raids bite and the fix is live. On the England fixture the finder changes
nothing in forty turns — blinded and live give identical scoreboards.

So the assertion was never weakened and never had to be: it is not a rule — a realm raided
off its harvest starves, and `Ai_FindStandingCropTile` exists so that it can — but it is also
not in danger on this trajectory. What was wrong is that a long run was the **only** witness
of the rule, which is C184's finding in another costume: a claim you can only observe as a
shifted trajectory is a claim nobody can ablate. So it is dealt deliberately instead.
`crates/l2-kingdom/tests/ai_raid.rs` sows a county, ticks it through the four seasons and asks
`aim_tile` what the raid finder sees, then tramples one field and asks again. Three ablations,
each one line, each red: C124's crop word in Spring, Summer and Autumn; `Aim::StandingCrop`'s
`terrain > 2`; and the sowing's write of `+0x206`.

---

**C196 — a gated invention, a silence that is the original's, and two
copies of one sentence. Three small holes, and each was hidden by something that
had been written down truthfully.**

Three reports, three different ways of not being findable.

**1. A besieging army had no mark, and the marker we did draw was in the way of finding
the one that exists.** `FUN_00407F82` (`0x00407F82`) blits `Flags1a.pl8` frame `0x82` —
24 × 28, and the **last** frame in a sheet of 131 — at `(+8, −0x38)` from the *castle*
tile's origin, then prints the besieger's `+0x19C`, siege seasons left, ten pixels lower.
It is called from `Sprite_TopIt`'s castle arm, which reaches the besieger through the
garrison: `units[county.garrisonUnit].besiegedBy`.

Ours drew a red dot over the **army**. It carried an honest comment saying so — *"ours is a
dot over the unit, where the original draws nothing, so it is debug overlay only and
`FUN_00407F82` stays a missing draw"* — and C173 had gated it on that reading. **The gate
is what kept it.** A visible invention gets reported by a player; a gated one is correct by
construction and stops being looked at, and the missing draw was named two lines above the
code that stood in for it. `docs/draws-map.md` §7 now says this where the dot used to be
counted.

Four details of the draw are decisions rather than transcription, and three of them would
have been got wrong by reading the name:

* **`Ui_DrawNumberRight` centres.** `docs/symbols.md` `0x004030C6` has carried that
  correction since C119/C140 and the name is still the false one, deliberately. The count
  is centred in **frame `0x82`'s own width** — `g_spriteWidth = *(short *)(g_flagsSheet +
  0x828)`, which is `8 + 0x82 * 0x10`, the width field of that frame's record.
* **The suffix is one space and it is inside the measure.** `DAT_004D2094` is `20 00 00 00`
  at file offset `0xD0294`.
* **The count is flat.** `DAT_005AEA40 = 1` brackets the `Ui_DrawNumberRight` and is cleared
  after it, so it is not the map's ordinary shadowed body text.
* **`if (0x18 < y)` is the count's only clip.** The blit is clipped by `Clip_Horizontal` /
  `Clip_Vertical`; the number is not, and that test is all that keeps it off the menu bar.

**And the arm is not reachable at the far zoom**, which is the original's own defect and is
reproduced: `Sprite_TopIt` computes `(2, −0x28)` for `g_mapZoom == 2` and the whole body of
`FUN_00407F82` is inside `if (g_mapZoom == 0)`. `docs/bugs.md` `D41`,
verified from the shipped bytes rather than from the decompiler's C.

**The audit's own note about this arm was wrong in a way worth keeping.**
`docs/draws-map.md` §6 listed it as *"needs a live siege on the campaign map, which the
battle triple does not carry"* — read as *wait for a fixture*. What the arm wants is **two
bytes**, `+0x19A` on the garrison and `+0x19C` on the besieger, which is the same shape as
the mercenary marker's one byte and was staged in a test in four lines. A list of things
*"not observed"* that does not distinguish *needs a save we do not have* from *needs a
field written by hand* will keep the second kind unobserved indefinitely.

**2. Picking a merchant says nothing, and that is the original.** Nothing is built, and the
finding is the point — `CLAUDE.md` rule 5's *"we could not find it" is a finding to report*.
`FUN_004B37BC` (`0x004B37BC`) is the last statement of **both** functions that open screen
`0x04`, and its ladder is kinds 1, 4 and 2 plus the castle branch; kind 3, the merchant,
falls out of the bottom and returns.

**The silence was already built, already asserted and already ablated**, in
`tests/audio_wiring.rs` `the_information_panel_speaks_the_unit_it_opened_on` — *"that hole
is what this asserts hardest, because the easy mistake is to fill it"*. What was open was
the *question*, carried by a ledger row whose next step read *"find whether the original
speaks for a merchant at all"*. Same shape as the other two: a green test that answers a
question, and a written-down question that does not know about it.

Three readings, and the third is the one that closes it rather than merely failing to open
it:

* **the ladder** has no arm;
* **four `S031_*.wav` ship** and there is no fifth;
* **`L2.eng` group 31 holds five unit descriptions and four of them have voices.** Indices
  13 … 16 are *"These starving revolutionaries…"*, *"This transport is moving goods…"*,
  *"This is an enemy army."* and *"This is one of your armies."* — the four, in exactly the
  order `S031_01` … `04`. Index **12** is *"Merchants allow a county to buy needed supplies
  and raise revenue by selling goods."*: the one member of the run with prose and no
  recording.

That third reading is rule 6 used as an *absence* test. A group with one consumer is that
screen's vocabulary, so a word in the group with no voice beside it is evidence about the
recording session and not about our search. Without it the answer would have been *"we
looked and did not find one"*, which is a statement about the looking.

`Map_Click` (`0x0043CE1A`) corroborates it from the third side: a left click on your own
merchant sets `g_screenId = 8`, the stall, and on somebody else's enqueues group `0x70`. The
information panel never opens on a merchant from the left button at all. `docs/audio.json`
`FUN_004b37bc#1` carries the whole of this as its note; nothing about the inventory's
numbers moves, and `sounds.js --check` still agrees with the corpus on all 143 sites.

**3. Two screens still invented a lord's name, and C189 is why they were easy to miss.**
C189 fixed the court and the battle prompt and named the rule — `g_playerNames`, then
`L2.eng` group 7 indexed by the realm's **lord**, which is the pair `Game_NewGame` itself
seeds the array from (`Eng_Seek(7, realm[+0x07])`, then sixteen bytes copied). It did not
sweep for the other copies. There were three, in two files, and each had grown its own
`REALM n`:

| where | the original's draw |
|---|---|
| `county.rs`, the strip's third line | `CountyStrip_Draw` `0x0040F7D3` — `FUN_004025D7(&g_playerNames + owner * 0x2C, 0x1E0, 0x118, 0xA0, …)` |
| `diplomacy.rs`, the screen and its cards | `Diplo_DrawScreen` `0x00416CF3` — `Ui_DrawText(… + g_diploTarget * 0x2C, 0xD0, 0x3D, heading)`; `Diplo_DrawLordCard` `0x004171EE` — `Ui_DrawText(… + realm * 0x2C, 0x20, slot * 100 + 0x83, body)` |
| `diplomacy.rs`, the three compose dialogs | `Diplo_DrawGiftGold` `0x00417960`, `Diplo_DrawLetter` `0x00417AEF`, `Diplo_DrawCountyRequest` `0x00417CEF` — all `Ui_DrawText(… + g_diploTarget * 0x2C, g_penAdvance + …, body)` |

All five are one draw in the original and are now one function, `screens::message::lord_name`.
**Nothing changes for a game started through the front end** — the array is read first at
every site, which is what the compose screen's own comment was protecting — and on a `.sav`,
which carries no typed names into this tree, the county strip, the diplomacy screen, its
lord cards and its three compose dialogs stop saying `REALM n` and start saying what group 7
calls that realm's lord.

**Two of the three copies were each documented as correct**, with the other cited as
precedent: the compose screen's comment said *"`screens/county.rs` settled the same question
the same way"*, and `county.rs` explained at length why its fallback was *"not decoration"*.
Both sentences were true. Neither was the whole rule, and each made the other look reviewed.

**What was left alone, and it is the real fix.** `g_saveBlocks` entry 2 is
`{0x00553D50, 264}` — 6 × 0x2C, the player-name table — so **the names are in the `.sav`**
and `l2_formats::save` does not read them. Every fallback above exists because of that one
gap. It is not touched here: `crates/l2-formats/` is the lead's (`docs/agents.md`), and the
four-byte discrepancy between the block's base and `g_playerNames` at `0x00553D54` wants
settling against a real file before anything reads it.

---

**C197 — the turn was a screen's job and it is the frame's,
and the `else` branch nobody built gave away a county the original refuses.**

> **Amended 2026-09-23 (agent/turn-gate-setup):** the claim below that the turn winds on under an open letter and a menu is wrong. The gate is not in `Battle_Frame` but in `FUN_004BB978` 0x004BB978 (`004b0000.c:7641`), which counts due ticks: none while `DAT_004E31B0[g_screenId] != 0` (0x12, 0x13, 0x1C, 0x1F, 0x21-0x28, 0x31-0x45) or, in single player, while `g_messageGroup != 0`. [V] `screen/tick_gate.rs`.

Two defects the capture-letters branch found and left, and they are one entry because both
were read out of the same two functions.

### The turn stopped under an open letter, because we gave it to a screen

`Battle_Frame` (`0x004B99C0`) ends its inner loop with

```c
if ((g_battlePhase == 0) && (ticksDue != 0)) { FUN_0040490d(); Turn_Tick(); Units_Tick(); }
else if ((g_battlePhase == 2) && (ticksDue != 0)) { …the battle's passes… }
```

and **there is no `g_screenId` test on either arm** — `[V]`, read whole. Everything in the
loop's tail that does dispatch on the screen (`Screen_Draw`, `Screen_FrameInput`, the
cursor ladder) is drawing and input. So in the original the campaign winds on under a
county panel, a village, an open menu and the message scroll alike, and the only thing
that suspends it is a battle.

Ours wound the turn out of `MapScreen::update`, and `Machine::update` gives `update` to
the **top** screen only. The scroll is not a screen in the original at all — `g_screenId`
does not change when a letter opens, which is exactly why `Msg_Pump`'s own ladder goes on
treating the map as the screen — but it is one here, so the frame a letter arrived was the
frame the campaign stopped on, for good: single player clamps the message timer, so the
window waits for a click that the test never gives and a player might not either.

**The absence is the finding, and an absence is not visible from the half of the function
you already read.** The pump ladder, the turn clock and the tool tips were all lifted into
the frame driver *because they had no screen*; the turn was left where it was because the
map plainly owns it. It does not: `Screen::update` is `Screen_FrameInput`'s half of a
frame and the new `Screen::wind_turn` is the loop's, and the campaign map is the one screen
that has both. `Machine::wind_turn` calls it at whatever depth the map sits.

Two things it does **not** change. A battle still suspends the turn, which is
`g_battlePhase != 0` and here is `Game::battle` plus the battlefield screen. And a turn
waiting on screen `0x12` or `0x13` still waits: `resume_turn` asks for the prompt before it
ticks anything, so the phase machine is its own gate — the driver only refuses to put up a
screen already on the stack, which it never had to before because it never ran there.

### A county too far to govern goes independent, and ours handed it over

`County_ChangeOwner` (`0x004A72FE`) is one `if` with two branches and we had built one:

```c
if (realm[new].countyCount == 0 || County_BordersRealm(new, county)) { …the capture… }
else {
    if (newOwner == g_localPlayer) Msg_Enqueue(0, g_localPlayer, 0x81, 0, 0, county, 0, 0);
    County_MakeIndependent(county);
}
```

The `else` was marked NOT PORTED and `Capture::governable` carried the test out so the
letter layer could stay silent rather than post a letter the world contradicted. It is
built now, and read whole rather than summarised: the branch does **not** increment
`countyCount`, does not `Realm_RecountStrength` the loser, does not take the happiness
penalty, does not write the shield and does not raise the peak. Its one letter is inside
`if (newOwner == g_localPlayer)`, so **the loser is never told** — he finds out from the
map.

`County_MakeIndependent` (`0x004AC3C6`) already existed as a `Kingdom` method for
secession, revolt and elimination; it is now `conquest::make_independent` and the kingdom
delegates, because the fourth caller is inside `change_owner` where neither the tables nor
`g_seasonNext`, `g_optAdvancedFarming`, `g_optArmiesEat` and `g_countyCount` reach.
`conquest::Restore` carries those four and `Kingdom::restore()` builds it.

**What moved in the lockstep digest.** Only on an ungovernable capture, and there: section
`counties` — `owner` is 0 rather than the taker, all four `industry[].enabled` and
`castle_switch` are off, `garrison_unit` is cleared, `happiness` and `shown_events` are
*unchanged* because the penalty is in the other branch, and `Labour_Allocate`,
`Ration_Apply`, `County_RefreshEstimates` and `Tax_RecomputePreview` move the `job`,
`grain`, `herd`, `ration`, `food`, `field` and `tax` sub-sections; section `realms` —
`county_count` does not rise and neither does `peak_counties`. A governable capture is
byte-identical to before. The differential's four pairs did not move (932/913, 279/270)
and `long_game`'s hundred- and four-hundred-turn sweeps are unchanged. The frame-driver
half adds no state at all: it changes *which frame* a tick lands on, and it stops that
being a function of which screen a peer has open.

**And a trap the fix laid bare.** `County_BordersRealm` reads `county.neighbours`, so a
test world without an adjacency list now sends every capture down the `else` branch: six
tests in `conquest.rs` and one in `tests/campaign.rs` went red saying *"the county did not
change hands"* when what they were missing was two lines of neighbour data.
`tests/military.rs` had already recorded the same trap from the secession side. The
adjacency is in `world()` and in `campaign.rs`'s `kingdom()` now, with the reason beside
it, and county 3 is deliberately left with none — it is what the `else` branch is tested
with.

---

**C198 — the lords' names were in the `.sav` all along, and the four
bytes in front of them are a DirectPlay id.**

> *"a loaded game forgets what the lords are called."*

`g_saveBlocks` entry 2 is `{0x00553D50, 264}` and `264 = 6 × 0x2C`, so the names are saved.
`l2_formats::save` did not read them: `Game::player_names` came back empty from every load,
and every `"REALM n"` a player met was that. **The person's own name was the worst of it.**
`screens::message::lord_name` falls back to `L2.eng` group 7 indexed by the realm's lord, and
`Realms_AssignLords` (`0x0049CAAA`) writes `lord = 0` for a realm somebody is *playing* —
group 7 index 0 is **`"No player"`**, which is what the court page and the diplomacy heading
called the reader of them.

**The four bytes had to be settled first, and they were the whole shape of the record.**
`0x00553D50` is four lower than `g_playerNames` (`0x00553D54`), which reads as a block
misaligned by a dword with realm 5's record hanging four bytes past its end. It is not: the
block's base is the base of a **six-slot player table**, and the name is the slot's `+0x04`.
`Player_SetHuman` (`0x0049BAE9`) writes both halves from one argument list at one stride —
`FUN_00401136(name, &g_playerNames + realm * 0x2c, 0x1f)` and
`*(int *)(&DAT_00553d50 + realm * 0x2c) = dpId` — and Ghidra's own view agrees: `0x00553D50`
has **120 immediate references in the image and `0x00553D54` has none**, because every access
to the record goes through the table base. So the block covers slots 0 … 5 exactly and
nothing is truncated. **[V]**

`+0x00` is the **DirectPlay player id** of the person driving the realm, 0 for nobody:
`FUN_0043E9E2` clears realms 1 … 5 and writes `g_dpPlayerId` into the local player's;
`FUN_0043E98B(id)` maps an id back to a realm; `Net_ReadField(&DAT_00553d50 + realm * 0x2c, 4)`
puts it on the wire; `Player_SetHuman` writes it unless the caller passes the **999** sentinel;
and `Mp_DropDepartedPlayers` (`0x0049B2A3`) eliminates a realm marked human whose copy *has
gone to zero*. **That promotes a hypothesis rather than adding a name.** `g_playerSlots` was
already in `docs/hypotheses.json` at `role` confidence with the caveat *"what the table
actually holds — a network peer, a save slot, a controller — is not established"*. It is a
network peer. The entry is moved to `docs/symbols.json` as verified.

**Measured over eighteen saves** — eleven fixtures and every `.sav` in the two installs.
`+0x00` is zero in all of them, which is a single-player game having no connection, and it is
the assertion that will tell us when we finally have a multiplayer save. Two more fields agree
at the same stride and are the reason the base is not four bytes out: the local player's
`+0x25` equals `g_realms[p].shieldIndex` in every save (two fields written by different code,
at two different strides, 1 in six of them and 5 in the other twelve), and every realm in play
has a terminated name. **Ablated**: `PLAYER_BASE` moved up to `0x00553D54` and the id reads
`0x79616C50` — `"Play"`.

The names load in `l2_game::scenario::from_save`, raw and beside `realm_colour`, and the
fallback stays where it is. **Nothing moves in the lockstep digest**: the digest is
`Canonical::hash_of(kingdom)` and `player_names` is on `Game`, which is the reason it was put
there. `l2_game::save` already carried it, so our own `.l2sav` needed no version bump.

**Left alone, and named rather than fixed.** `screens/ratings.rs` still draws
`format!("PLAYER {}", b + 1)` where `Screen_BattleMasterRatings` (`0x00421707`) draws
`g_playerNames[g_localPlayer]` and `g_playerNames[DAT_0056D5CC]`: the block index it has is
not a realm id, so wiring it is a change to `Ratings`, not a call swap.
`screens/county.rs`'s `CountyStrip_Draw` arm keeps its own copy of the fallback — it now shows
the real name like everything else, but it drops straight to `"REALM n"` where `lord_name`
would try group 7 first.

**And a `[V]` that was four bytes wrong, in the place `CLAUDE.md` warns about.**
`l2_scenario::newgame` and `docs/rules.md` both said the human's shield is at
`g_playerNames + realm * 0x2C + 0x25`. `Realms_AssignLords` reads `(&DAT_00553d75)[realm * 0x2c]`,
which is the *table's* `+0x25` and the name's `+0x21`. Nothing was built on the wrong one —
the colour is passed into `NewGame` rather than read out of a save — so this cost nothing, and
it is exactly the sentence that would have cost the next person a day. `crates/l2-game/src/text/mod.rs`
had the record right the whole time and no reader used it.

---

**C199 — the tile panel's castle arm, four
figures a comment said we did not carry, and the selection the right button
also makes. Three gaps in one screen, and two of them were held open by a
sentence that had been true.**

**1. `TileInfo_DrawCastle` (`0x0041DA2F`) was not built.** Right-clicking a castle gave a
box with a heading in it. The arm is two halves that share almost nothing:

* **intact** (`castleDegraded == 0`, `+0x1C2` clear) — 71/16 and the tax bonus, 71/11 and
  the barracks cap with 71/12 after it, and, with a garrison, the men and 71/13 or 71/19
  for somebody else's, then 71/14 and the widget;
* **degraded** — the builders at `(0x68, R + 0x88)` and then
  `Castle_DrawStatusBlock(county, 8, 0x30, R)`, the same block `FUN_00414220` draws on the
  job page at `(-0x20, 0x40, 0)`. So the county *building* a castle is the one that shows
  the stone and wood owed and the seasons left, and the finished castle never does.

**A ruined county (`+0x1C2`) draws nothing at all** — the heading stands over an empty
box. That is the original's and is reproduced; `FUN_0041BEFE` gives it row `0x11` rather
than the `0x0E` an intact castle gets, so the box is short and the emptiness is smaller
than it would otherwise look.

`FUN_0041BEFE`'s `0x80` arm is the layout: `0x0A` for a degraded castle of your own,
`0x0E` for an intact unruined one, `0x11` for everything else including every resource
site. **`0x0A` is the tallest tile layout in the game** and `Layout::ALL` already carried
it, with the condition, and nothing produced it — the ladder had been read and only the
farmland and county-town arms built from it. A row in a table of eleven that no code path
can reach is not a gap anybody trips over.

The tax and barracks words are `Castle_DrawStatusBlock`'s own two table reads, one word
low, so `docs/bugs.md`'s *"Barracks for 2500 troops."* on a county with no castle is
reproduced on this screen too. It is one function, `screens::job::castle_word`, and both
screens call it.

**2. Four figures were drawn by the job page and not here, because a comment said they
were not carried.** `screens/info.rs`'s module doc read *"Two figures are not carried and
are not drawn … `docs/stored-fields.json` has all four as excluded"*, and the two report
painters each carried a `NOT PORTED` beside the line. **All four are `imported`** —
`grain_event_change` (`+0x278`), `herd_event_change` (`+0x274`),
`grain_weather_change` (`+0x24C`) and `herd_weather_change` (`+0x270`) — and
`Panel_JobGrain` and `Panel_JobCattle` have been drawing them since C164.

The comment was true when it was written. What made it expensive is that it was
**specific**: it named the four offsets, cited the file that would have contradicted it,
and explained why the *"no outside factors"* sentence was exact. A vague note gets
re-checked; a well-sourced one gets believed, which is `CLAUDE.md`'s warning about `[V]` in
`docs/formats/` arriving at a different document. The half that stayed right through all of
it is the conditional sentence: the painter draws 77/24 only when the figure is zero, and
ours drew it on the event id instead, which agreed on every save because the figure is zero
in all of them.

**3. `FUN_0043CAF4` also selects a county, and the guard nobody would guess is the third
one.** Between `Map_ResolvePick` and the panel:

```c
if ((g_pickedTileCounty != 0) && (g_pickedTileCounty != g_selectedCounty) &&
    (g_pickedTileUnit == 0)) {
  DAT_0053f0dc = g_counties[g_pickedTileCounty].townTile;
  if (DAT_0053f0dc != 0) { g_selectedCounty = …; Map_CentreOnTile(DAT_0053f0dc); }
}
```

Right-clicking bare ground of another county selects it and recentres on its **town**;
right-clicking a **unit** standing on that same ground selects nothing, because the panel
that comes up is about the army. A county with no town square shows its panel and leaves
the sidebar alone — the same shape `Map_Click`'s industry arm has, without that arm's
outright refusal.

**No new input arm.** This is a second effect of a gesture `docs/arms.json` already has
(`0x0042FF10/map-right-opens-info`), which is why the inventory could not have found it:
the arms count says *which* controls a screen answers, and a handler that does two things
is one arm either way. `CLAUDE.md` rule 5's two measurements do not cover a third thing,
and this is it.

---

**C200 — a man may not change his mind once he has stepped, and the siege
picks the other palette. Both were in one `if`, and one of them had been read
backwards for the whole life of the document.**

Two reports on one screen: men still *"reset on their square"* occasionally after C183, and
a siege runs in the field battle's colours.

**The crossing.** `BattleMan_Step` (`0x0048F1DD`) decompiled end to end settles what §7 and
`symbols.json` had both recorded the other way round. Bit 0 of `stepFlags` (`+0x34`) gates
the function: while it is clear the figure is mid-crossing and the body returns after
counting `moveTick` and `walking`, **above** `Melee_AdjacentEnemyDir`, above
`Dir_FromDelta` / `BattleMan_NextPathDir` and above `BattleMan_TryStepDir`. A step
`Cell_TryEnter` accepts runs `stepFlags &= ~1; dirc = dir; walking = 1;
FUN_00491b1f(man)` — and `FUN_00491b1f` is the move. So the commit is the **first** tick of
a crossing, not the last; `dirc` is fixed for it; and nothing can refuse the step half-way.

`BattleMan_StateMelee` (`0x004831D8`) is the same rule from the other side and is what the
last of the jumps needed: `Anim_Strike(); … Melee_Tick(); if ((stepFlags & 1) == 0 &&
BattleMan_Step(1)) Anim_Walk();`. A man engaged part-way across a cell **finishes the
crossing**, walking, and `noInterrupt = 1` makes his landing tick decide nothing. Ours
zeroed his progress and struck where he stood, which teleported him up to 30 pixels onto
the cell he was still entering. `dirc` is not rewritten there either — the 999 arm writes
`dirc2` (`+0x19`, the strike frame) and leaves `dirc` (`+0x18`, the sub-cell offset) alone.

Measured, one 42-figure battle, 1,200 ticks, `no_drawn_man_ever_jumps_half_a_cell_in_one_tick`:
drawn jumps of 16 px or more **324 → 0**. (C183's 1,317 → 504 was the same defect on a
different scenario; this branch's baseline on its own scenario is the 324.) The 324 were
mid-crossing turns and refusals after the walk; the last 15 before the melee clause were
figures engaged mid-crossing. **No `BattleMen_SwapPlaces` fires in that battle** — a swap
*is* a teleport in the original, and one would have shown as a 32-pixel jump.

**What moves in the lockstep digest.** `Progress` gains `free`, `stepFlags` bit 0, and it
is hashed: a figure that has just landed and one that has just been ordered both read
`substep == 0`, so `substep` does not cover it, and two peers that disagreed would have one
man finishing a crossing while the other re-chose his direction. **The census could not
have caught that** — it walked `Fighter`, `Missile` and `SiegeState`, and `progress` is one
field name there and three in the digest. `Progress` is in the walk now; C39's rule needed
applying one level down.

**And a speed correction nobody was looking for.** `walking` runs 1, 3 … 15 — **eight**
sub-steps — so a cell costs `8 * (moveDelay + 1)` ticks and not `9 * (…)`: 8 for a knight,
40 for a pikeman, 48 for an engine. §7's `9` came from reading the counter as starting at
zero, which it never does. Every relative speed the manual states is a ratio and is
unchanged, which is exactly why the error survived: `speeds_match_what_the_manual_says` was
green against both numbers. A test named
`nobody_moves_before_their_troops_move_delay_has_elapsed` asserted our order rather than the
original's and is now `a_committed_man_is_on_the_next_cell_at_once_and_holds_it_for_the_delay`.

**The palette, and the measurement is the point.** `Screen_DrawBattlefield` (`0x004233F7`)
ends every repaint with `if (g_battleIsSiege == 0) Palette_Set(0x568ee0); else
Palette_Set(0x5675a0);` — records 2 and 1 of `g_preloadTable` (`0x004D9F48`),
`t32_bat1.256` and `t32_stn1.256`, spelled in the table's own bytes and loaded by
`Res_LoadStatic`'s (`0x00499859`) index ladder. C183 registered only the first and wrote
the siege arm off as *"belongs with `t32_stn1.pl8`; one without the other would be wrong
both ways"*. It is registered now and `BattlefieldScreen` latches `g_battleIsSiege` in
`update` for `palette`, which is handed no context.

**It changes no pixel today.** The two files differ on **3 of 256 entries** — 0, 115 and
172; 172 is field green `(33, 49, 18)` against siege brown `(37, 13, 2)` — and **none of
those indices appears anywhere in a painted siege**, because we draw a siege from
`T32_bat1.pl8` and the three belong to `T32_stn1.pl8`, which is not ported: 898 of that
sheet's 215,079 opaque pixels would move. So the arm is faithful, cheap and worth nothing
on screen until the siege tileset lands. Recorded because the report described it as a
visible fault and it is not one; the counts are printed by
`a_siege_is_shown_in_t32_stn1_and_that_changes_the_picture` on every run rather than
asserted, since both come from the player's own files.

**Left alone.** `FUN_004904EC`, the mover's side-step, and `Path_DetourTooLong`'s
give-up — both still unreproduced, both still recorded in §8.3a rather than built. The
siege tileset. And `BattleMen_SwapPlaces`' teleport, which is the original's.

---

**C201 — a siege is two sheets, not one, and the byte that picks between
them was filed as "not established".**

Every battle here was painted from `T32_bat1.pl8` under `T32_bat1.256`, sieges
included. `Battle_LoadAssets` (`0x004987B7`) picks the sheets from slots 0 and 1 of the
asset table at `0x004DA550` on two flags — `g_battleIsSiege`, and
`DAT_0057C910 = (uint)(1 < g_castleLevel)` — giving `t32_bat1` alone, `t32_stn1` over
`t32_stn2`, or `t32_wod1` over `t32_wod2`; `Screen_DrawBattlefield` (`0x004233F7`) ends
the repaint on the matching `Palette_Set`. `docs/battle.md` §13.2a has the ladder and the
table's bytes.

**What made this two jobs instead of one is cell byte `+2`.** `records.json` had bits
`0x1C` as *"further flags … what they select is not established"* and `docs/battle.md`'s
field table had them as *"0 picks `t32_bat1`, 4 picks `t32_bat2`"* — a file whose size in
the asset table is **0** and which the install does not ship. Both readings are of the
same three lines of `Battlefield_Draw32` (`0x004BCBDC`), and what they select is the
**slot**, not the file: on a siege, slot 1 is `t32_stn2` and most of the map asks for it.
So a second sheet that looks dead on a field battlefield is half the picture on a castle,
and porting the first sheet without the selector would have painted a castle's grass,
moat and rubble out of its masonry.

**Which half is which is written by the builder, not inferred from the pictures.**
`Battlefield_BuildCastle` (`0x0047C4BA`) clears the selector on every byte it copies out
of the raster and sets it to 4 in exactly three escapes — `FUN_0047E1DC` (open ground,
`rand & 0x0F`), `FUN_0047DCCE` (the moat, the same 49-variant water auto-tiler a field
battle uses) and, later in the battle, `Wall_Collapse` (`FUN_0047DFE0`, rubble) and the
siege tower's dock. Slot 0 is therefore the castle and slot 1 the ground it stands on,
and decoding the two sheets agrees: `t32_stn1.pl8` is masonry, towers, gates, doors and
wall tops, `t32_stn2.pl8` is sixteen grass variants, a 49-tile water set, rubble and
debris.

**And the second blit was damage all along.** The renderer draws each cell twice: the
tile, then frame `cell[+0] + 0x8B` out of slot 1 whenever `cell[+0]` is non-zero and
`cell[+4]` is 1…3. Read as a terrain id that is a puzzle; read as a counter it is the
whole of the castle's wear. `Missile_Step` (`0x00492C8B`) increments `cell[+0]` on a catapult hit and
collapses the cell past 15, `BattleMan_StateFillMoat` (`0x00483FE1`) increments the same byte from the
11 a ditch is seeded with to 15, and frames `0x8C`…`0x9A` decode to one rubble pile
growing from a speck to a full tile. The elevation gate is the shot's own: `Missile_Step`
will not count a hit on a rampart 4 or more high, and the renderer will not draw damage on
one — the same `1 ..= 3`, from two functions that share nothing else. A field battle
reaches neither pass, because `Battlefield_BuildFromSkr` is the one builder that never
writes `elevation`.

**What is drawn now and what is not.** The sheets, the palette, the selector and the
damage pass are built and tested against the install. The **arrangement** is still
`l2_sim::siege::our_castle`'s and still ours: the two 6400-byte layers the original reads
per castle out of `stnfield.pl8` are located, documented and unread. What our stand-in
castle now takes from the binary is the *vocabulary* — the 256-entry structure tables at
`0x004D7B80` and `0x004D7D80` say which frames are wall, keep door and drawbridge, and
`frames_with_code` derives every tile laid rather than typing one. Where a code carries
four frames, cycling between them is ours and says so. `castle-battle-layout` is the row
that closes the rest.

One check the tables paid for immediately: the stone table files four frames under code 9,
the drawbridge, and the wooden table files none — `Readme.txt`'s *"only the Stone and
Royal castles have drawbridges"*, arrived at from inside the art. And one thing the damage
pass exposes that is ours: our runner keeps catapult hits in a side table
(`BattleRunner::wall_hits`) where the original keeps them in `cell[+0]`, so a **ditch**
being filled now animates and a **wall** being shot does not.

---

**C202 — the battlefield's last two invisible things: `A2_miss.pl8`
and `Engine.pl8`. Six painters, two of them nobody had looked for, and a frame map
that closes against the shipped art on all four files.**

`docs/battle.md` §13.9 listed *"missiles, siege engines and the panel"* as located and
undrawn. The panel landed with C192; these are the other two. Sixty men fought with
nothing in the air between them and four of the eleven troop types were not on the
screen at all.

**One sheet for every missile and one for every engine, and neither is a colour.**
`FUN_00480F8B` (`0x00480F8B`) writes `DAT_00566518` into all hundred missile records'
`+0x00` and hands troop types **7, 8, 9 and 10 the same `DAT_00553250` in both banks** —
slots 6 and 8 of the battle asset table at `0x004DA550`, `a2_miss.pl8` and `engine.pl8`.
A siege engine has no side colour; the eight branches that say so are one assignment
written eight times.

**The six painters.**

| function | draws | from |
|---|---|---|
| `FUN_004BEED4` (`0x004BEED4`) | every missile in flight | `A2_miss.pl8` |
| `FUN_004BDC31`'s engine arms | the carriage of a catapult, tower, ram or pot | `Engine.pl8` |
| `FUN_004BE7BE` (`0x004BE7BE`) | the catapult's **arm**, a second sprite over the carriage | `Catarm1/2.pl8` |
| `FUN_004BEAB9` (`0x004BEAB9`) | a ram's beam, two strips 0x66 pixels apart, only in state 14 | `Engine.pl8` |
| `FUN_004BD759` (`0x004BD759`) | a docked tower's stair, over the men | `Engine.pl8` |
| `FUN_004BD574` (`0x004BD574`) | an animated banner — **not built**, see below | `A2_miss.pl8` |

All six hang off `FUN_004BD355` (`0x004BD355`), the pass after the men: collect, sort,
draw the figures, then per cell the overlap sprite and then that cell's missile list.

**The frame map closes on all four files, and the physical frame sizes are a second
witness.** `Engine.pl8` holds 46 frames: 0 the ram (88 × 122), 1 … 4 the tower
(96 × 96), 5 … 12 the catapult (128 × 120), 13 … 21 and 22 … 30 the ram's two beam
strips (48 × 35 and 48 × 22), 31 … 34 the docked stair (96 × 96), 35 … 40 a pot idling
and 42 … 45 a pot pouring (32 × 32). The arithmetic's highest index is 45 and **41 is
the only frame nothing reaches**. `Catarm1.pl8` and `Catarm2.pl8` hold 20 each and four
facings of five arm poses is twenty. `A2_miss.pl8` holds 81: 0 … 7 arrows, 8 … 15 bolts,
16 the catapult shot, 17 … 24 debris, 25 … 40 fire, and `0x21 + shield × 8 + 0 … 7` the
banner, whose sixth shield ends on frame 80. Every block was derived from the code and
then found to be one sprite size in the file, which no wrong base reproduces.

**Two things the reading corrected in `docs/battle.md`.**

* §2.3's `missileSprite` (`+0x16E`) was `[D]`, *"added to the flight direction"*. It is
  `[V]` — `BattleMan_FireMissile` writes `(ushort)missile[+0x2E] + missile[+0x34]` — and
  it is **not always added**: `BattleMan_StateEngineFire` (`0x004843BC`) writes the base
  alone, so a catapult shot has one picture and not eight. Column 4 of `g_missileStats`
  (`0x004D97B0`) is 0, 8, 16.
* §13.7 said the pass after the figures redraws *"cells flagged `0x04` on byte `+1`"*.
  The test is byte **`+2`** bit **`0x80`**, and what it draws is not a terrain tile.

**A missile's position is already in pixels, and it is not centred.** `+0x0A`/`+0x0C` are
thirty-seconds of a cell, a battle tile is 32 pixels, so the sub-cell unit and the screen
pixel are one unit. `FUN_004BEED4` adds `DAT_004E5D44` — `tileSize / 2`, stored by
`FUN_004BC020` — and **no sprite-width term**, where every figure on the field has one.

**Class 7 is never drawn**, which is the function that makes §17.2's *"invisible to the
renderer"* true: what a player sees of a pour is the fire it leaves. And **ten to a cell**:
`Missile_LinkToCell` and the renderer both give up after ten.

**Three shapes of state our simulation does not have, and what each cost.**

* **The fire's shimmer.** `DAT_004E5B1C` is a render-side global, pre-incremented once
  per fire *drawn* and never reset, indexing sixteen `(i32, i32)` offsets at
  `0x004E4470`. A counter that survives between frames would make `l2-view` stateful, and
  the test that draws one state twice and demands an identical canvas is that rule
  enforced. The tick stands in for it: same offsets, same wrap, one advance a frame
  instead of one a drawn fire.
* **The catapult's arm swings for eighty ticks *after* the shot.**
  `BattleMan_StateEngineFire` counts `swingTimer` to 100, looses, and wraps at 179;
  `FUN_0048895E` steps `animPhase` only above 100 and reads `g_horseWalkCycle`
  (`0x004D9C08`) — the **horse's** curve, reused. `l2_sim`'s `reload_counter` resets *at*
  the loose and climbs to 100, so the zero point is the same and the window is shorter;
  ours is clamped at eighty rather than walking into the tail, which belongs to a horse.
* **The ram's two strips need state 14 and the pot's pour needs state 2.** Our nearest are
  `Motion::Attacking` on a ram — which `strike_castle` sets on exactly the step the
  original refuses into `BattleMan_StateRamGate` — and `Motion::Dying` on a pot, which
  `pour_oil` sets in the same statement that turns it to face the pour. Both marked `[I]`
  beside the code.

**`FUN_004BD759`'s gate is a cell byte we do not carry, and the gate is not optional.**
`FUN_00491492` stamps `DAT_004D9DD0[k + polarDirc × 9]` over a docked tower's 3 × 3 and
sets byte `+2` bit `0x80` on the **centre**; the four centre codes read out of that table
are `0x49`, `0x4C`, `0x61`, `0x64`, exactly the four `FUN_004BD759` answers. Our
`Battlefield` has no byte `+2`, so ours reads `flags & 1`, which `lay_tower_ramp` sets on
those nine cells and nothing else in `l2_sim` sets at all. Without *some* gate the tileset
sinks it: the field's hills occupy graphic indices 64 … 111, and 73, 76, 97 and 100 are
ordinary hillsides.

**Found and not built, each for a stated reason.** `FUN_004BD574`'s banner — eight frames
cycling on `g_pulse80`, `shield × 8 + 0x21`, on a `0x80` cell whose graphic index is 0 —
needs the same missing byte and nothing in our field produces the cell. The `a3` bank's
engine frames, which are unreachable code (§14.4). And the two the simulation owes rather
than the renderer: a corpse's eighty frames, so a spent pot stops pouring rather than
holding its last picture, and `Missile_UpdateAll`'s class-4 alternation of `+0x31`, which
is how fast debris falls and not what it looks like.

**Nothing added is hashed.** Every line of this is in `l2-view`, which reads
`BattleRunner` and writes a canvas; `crates/l2-game/tests/battle_picture/main.rs`'s
`painting_the_battlefield_with_its_artwork_does_not_change_the_battle` plays 1,500 ticks
with and without painting and compares the saved bytes. The one piece of renderer state
this could have introduced — the fire jitter counter — was kept out for that reason.

---

**C203 — the castle on the battlefield is the one the player built.
`stnfield.pl8`'s two layers are read, and two of our stand-in's premises were
wrong against the file.**

`docs/battle.md` §13.2a had the file located, the directory arithmetic written
down and the structure tables described, and ended *"the layers are not read"*.
Every siege was therefore fought on `l2_sim::siege::our_castle`, a ring whose
arrangement is ours, and the cost was not cosmetic: **boiling oil and siege-tower
docking could not happen at all.** `Oil_FindPourTarget` refuses a target below
elevation 2 and `DOCK_WALL_ELEVATION` is 2 exactly, and the stand-in has no cell
at elevation 2 anywhere, at any level. Both halves of that are asserted rather
than asserted-about.

**The directory is an ordinary PL8 directory**, which is what makes
`Battlefield_BuildCastle`'s (`0x0047C4BA`) `castle * 0x20` stride read: `0x20` is
two 16-byte frame records, so castle *c* is frames `2c` and `2c + 1` and the
builder's two 24-bit offsets at `+0x0C` and `+0x1C` are each record's own. The
shipped file is 64,168 bytes = 8 + 160 + 10 × 6,400: ten uncompressed 80 × 80
frames, five castles of two layers. `Battlefield_ReadStructureLayer`
(`0x0047CEC1`) walks the second as 2 × 2 markers rather than tiles, and it zeroes
each byte as it consumes it, so it has to be run on a copy.

**The decode checks itself, which is why this is `[V]` and not a story.**
`Deploy_SlotForUnitSiege` (`0x004816F9`) maps a troop type only to garrison slots
**0, 1, 4 and 8** of the twelve, and every one of the five shipped layouts fills
exactly those four and no others. Nothing in the decode arranges for that.

**What the file says that we had wrong.** The moat is at levels **1, 3 and 4** —
not "level 2 and up", which is what our ring built. And level 3 has **no** curtain
cell at all: its opening is the drawbridge, so `wall > 0`, which our siege code
took for a castle invariant, is false there. What does hold at every level is
weaker and is now the assertion: there is *something* `smash_walls` can open, a
curtain block or a drawbridge. `RAMPART_GAP_AT_BUILD = [1,0,0,1,0]` was unrelated
to either and was already right.

**Measured, five sieges on the real layouts** (`oil_pours_and_a_tower_docks_in_a_siege_of_a_real_castle`):

| castle level | oil pours | towers docked |
|---:|---:|---:|
| 0 | 2 | 1 |
| 1 | 3 | 0 |
| 2 | 3 | 1 |
| 3 | **0** | **0** |
| 4 | 4 | 0 |

against **zero and zero at every level** on the stand-in. Level 3 is left open and
reported rather than explained: it is the level with no curtain block, so the
besieger's route is the drawbridge, and whether the zero is the layout or our AI
has not been established. That is a finding, not a fix.

**The `OnceLock` is the original's shape, not a shortcut.** `l2_sim::castle` takes
bytes and never a path — `l2-sim` reads no files — and `l2_game::castle` publishes
the parsed sheets into a `OnceLock` that `begin_fight` reads. Threading the sheets
through instead was started and backed out: `begin_fight` is reached through
`resolve`, `resolve_fought`, `resolve_siege`, `run_siege_phase`, `fight` and
`take_the_field`, about thirty call sites all carrying `&mut Kingdom` or
`&mut Game`, and `Game` does not own `Assets`. The original does not thread it
either — `Battlefield_BuildCastle` opens the file itself from a process-global
working directory, with no parameter from its caller. With no install,
`siege::our_castle` is still the fallback and its own tests still describe it
truthfully, which they may, because it is still what a bare checkout fights on.

**And the census hid a stale total.** `GATED_TOTAL` was one low before this work
and nobody could see it: the census prints the correct `INVENTORY` when the *list*
disagrees, but asserts the total in a separate statement, so a total that is wrong
by a constant survives every run that does not change the list. It is measured at
merge now — 541 — against the census's own count rather than against the last
number anybody typed.

---

**C204 — the mine's description is a SIZE band, and the brief that
opened the arm called it fertility.**

`TileInfo_Draw`'s `flags & 0x80` arm below graphic `0x0D` — the mine, the quarry, the
blacksmith and the lumber mill — drew nothing at all in our tile panel, so a player who
clicked a mine got an empty well where a field gets five lines. The gap was inventoried
and handed on with its addresses; what the handoff got wrong is the one thing a careful
person would have transcribed straight into the code.

The body index is the site's base plus an offset, and the offset was described as *"a
fertility-band table"*. **Group 22 is never touched in this arm.** The painter's
arithmetic is

```c
iVar2 = industry[c].total - industry[c].totalSnapshot;
if (industry[c].disabledSeasons == 0) {
    if (9 < iVar2) { if (iVar2 < 0x19) local_1c += 1; else if (iVar2 < 0x32) local_1c += 2; else local_1c += 3; }
} else                                  local_1c += 4;
```

— last season's output, bucketed at 10 / 25 / 50, and `+4` when the record is knocked out.
`L2.eng` 30/53…57 read *"A small mine."*, *"A medium mine."*, *"A large mine."*, *"A very
large mine."*, *"A destroyed mine."*, and the other three sites the same, which is what
settles it: a fertility band on a mine would have been four wrong sentences a player could
read off the screen. `Sprite_TopIt` (`0x004071A0`) picks the tile's own picture off the
same difference with the same three thresholds, so the bucketing is `[V]` from two
painters that share no code.

**And the status line is a different byte from the band.** The working-or-idle tail is
`industry[c].enabled`, 30/77 and 30/78, while the band's `+4` is `disabledSeasons`. A site
an army has just trampled therefore reads **operational and destroyed at once** — two
fields, one screen, and it is the original's. Reproduced rather than tidied, and asserted:
the arm's test sets one and not the other and demands both sentences.

**Three things the specification did not say, found by building it.**

* **Not all four sites exist in one county.** Every county of the England position carries
  a blacksmith and a lumber mill and *either* a mine *or* a quarry, never both; county 5
  has neither. A test that picked four sites out of the player's own county failed on the
  quarry.
* **`TileInfo_Draw` and `FUN_0041BEFE` test different ladders.** The painter excludes
  `0x01` road and `0x08` rough before reaching `0x80`; the *layout* chooser does not. Our
  `castle_tile` had copied the layout chooser's shorter set, so the shared
  `settlement_tile` predicate this arm factored out is the painter's, and two bits wider
  than what stood. No tile in the England position distinguishes them and the test asserts
  that, so it is a correctness fix with no behaviour behind it yet.
* **The arm's four `Sound_RestartSlot` calls were already built.** `docs/audio.json`
  `TileInfo_Draw#1…#4` were `reproduced` before the panel could say a word, fired on the
  panel opening by `crate::audio`. A player has been hearing the mine ring on a panel that
  would not name it.

`tools/oracle/sounds.js` could not run from an agent worktree at all — `decomp/` is
gitignored, so it exists only in the main checkout — and `tools/draws/screendraws.js`
already carried the three-clause fallback that fixes it. The gate was green everywhere it
was run and unrunnable everywhere else, which is the shape of a check nobody notices
losing.

---

**C205 — the menu bar was never *drawn* on the battlefield, and the
thing it was reported as — greyed-out entries — does not exist anywhere in the
game. The only disabled-item widget `Lords2.exe` ships has no callers.**

Two reports from one player on build `52AD38A32`, and both turned into
measurements that went against the report.

**1. *"The menu buttons are deactivated in battle mode now."*** They were not
deactivated. They were **absent**, and an absent bar and a dead bar look the
same on a screen.

`Screen_DrawMenuBar` (`0x00419C78`) does not guard on "is this the campaign map".
It guards on a list of screen ids it **refuses** — `0x08 … 0x0D`, `0x17`,
`0x1B … 0x20`, `0x22`, `0x2C … 0x2F` — and `0x29`, `0x2A` and `0x2B`, the three
battle screens, are in **none of them**. So the original paints the bar through
the whole of a battle. Ours painted the field from `VIEW.y == 24` down and left
the 640 × 24 band above it empty.

And `Screen_FrameInput`'s `0x29` arm **opens** with
`Menu_OpenDropdown(&g_menuBarItems, 3)` — ahead of `Map_EdgeScroll`,
`Battle_ButtonClicked`, `Battle_DragSelect`, `Battle_OrderClicked` and
`Battle_UnitPanelClicked` — with nothing gating it: not `g_battlePhase`, not the
pause word, not `g_battleChoiceOwner`. `0x2A` and `0x2B` do not have the arm;
`0x29` alone does.

**There is no greyed state to copy.** The drop-down's painter, `FUN_0040C725`,
is a two-way branch per row — `0x18` on a plate for the row under the pointer,
`0x3F` for every other — with no third colour, no skip and no flag.
`FUN_0040E099` hit-tests every row and `FUN_0040DD92` dispatches whatever it
returns. Not one of the sixteen handlers reads `g_battlePhase`, and neither does
`Menu_OpenDropdown`. **So File > New Game, Load, Save and Quit are all live
mid-battle, as are all five Options rows and all seven Help rows.** [V]

The game *does* ship a greyed-item widget, which is why the instinct to look for
one is a reasonable instinct: `FUN_0040CB7C` paints a third colour, `1`, when
`FUN_0040CB4E(DAT_0058FCC0[id])` is set, over **20-byte** records with a
visibility short at `+0x0E` that lets a row be skipped entirely. It is **dead
code**. `FUN_0040E12E`, its only entry point, appears in the whole decompiled
corpus exactly twice, both times in its own definition; `DAT_0058FCC0`,
`DAT_005CD500` and `DAT_0059152C` appear only inside that six-function cluster.
The menu bar's records are **12** bytes and its painter is a different function.
An agent who found `FUN_0040CB7C` first would have built a disabled state the
game has never shown anybody.

**What a battle actually suppresses**, all of it chrome and none of it a menu:
`Screen_DrawMenuBar`'s own two `g_battlePhase == 0` guards take off the per-realm
shield banners and the year-with-season, leaving the three titles and the
treasury; `Screen_DrawEndTurn` (`0x0041A734`) takes off the End Turn button;
`FUN_0041A639` the turn timer; `FUN_00410F4B` the minimap; and
`CountyStrip_Draw` (`0x0040F7D3`) returns at once, which is why the county strip
is not on the battle screen. The last two matter because the frame loop paints
both every frame whatever the screen id is — a battle is the one thing that stops
them.

Three of `Screen_FrameInput`'s `g_battlePhase` tests go the **other** way and
*relax* during a battle: screens `0x35`/`0x36` are exempted from the multiplayer
force-close, `0x39` is not force-closed, and a stray click does not drop to the
campaign map. The save box is deliberately kept alive in a battle.

**2. *"The sidebar iirc was much smaller in combat? or something? I might be
misremembering."*** He was, by 158 of 160 pixels — and there is something real
underneath the memory.

Measured, from hit tests and blits rather than from any constant of ours:

| | battle (`0x29`) | campaign (`0x00`) |
|---|---|---|
| right column | x **480 … 640**, 160 wide | x **478 … 640**, 162 wide |
| the hit test it comes from | `Hotspot_Test(0x1E0, 0x1C0, &DAT_004DC710, 5)` | `Hotspot_Test(0x1DE, 0x1AE, &g_sidebarButtons, 6)` |
| the view beside it | (0, 24) 480 × 448, `FUN_004BC020(…, 0, 0x18, 0xF, 0xE, 0x20)` | (0, 24) 478 × 456, `Gfx_MarkDirty(0, 0x18, 0x1DE, 0x1DF)` |

**Two pixels.** Ours already had every one of those numbers right and nothing was
changed; `the_battle_column_is_two_pixels_narrower_than_the_campaign_one` pins
them so the next person does not have to re-derive them.

What *is* much smaller is the column's **contents**, and that is the memory worth
keeping: the campaign column holds a minimap, four mode buttons, the county
strip, the labour slider, the produce rows, five sidebar buttons and End Turn;
the battle column holds an 80 × 80 overview at two pixels a cell, a banner grid
and five buttons. Nothing was smaller — nearly everything was gone.

**A third thing, which the menu bar created.** The drop-down is screen `0x32`, a
push, and `Screen::update` is the top screen's alone — so opening *File* over a
battle froze the fight until the menu closed. `Battle_Frame` (`0x004B99C0`) is
one `if / else if` on `g_battlePhase` with **no `g_screenId` test on either
side**: `Machine::wind_turn` already built the first arm (C197, the turn winding
under an open letter) and left the second unbuilt because nothing had ever put a
screen over a battle. `Machine::wind_battle` is that `else if`, run at whatever
depth the battlefield sits and only while something is over it.

**And one refusal that is ours.** `Menu_SaveGame` (`0x00433F49`) does not test
`g_battlePhase` and the original's `.sav` is a memory dump, so the original saves
mid-battle and gets the battle back. `crate::save` does not encode a
`LiveBattle`, and `decode` writes `battle: None`, so ours would have written a
file that quietly lost the fight a player was in the middle of.
`crates/l2-game/src/save/mod.rs` carried the sentence *"The original saves from the
campaign map and nowhere else"*, which is false and is now corrected in place.
The save box refuses while a battle is live, through the `Status::Failed` path
whose first line is the game's own — `Eng_DrawString(40, ERROR_INDEX)` — so a
player is told rather than silently robbed. `docs/arms.json`
`ours/save-refuses-mid-battle`; the feature is `partial`, not `done`, and the gap
names the reason.

---

**C206 — the title screen's clock is OURS, and the interesting part is
the channel it came down, not the arithmetic.**

A player asked for the time in MST on the title screen. There is none in `Lords2.exe`:
`FUN_0041EA14` is 143 bytes — `FUN_00409346(Panels2, 0xA0, 10, 0x14, 0xF)`, two
`Ui_DrawCentred` calls, then `FUN_0041EAA3`'s four items — and the binary's **one**
calendar clock anywhere is `Log_Timestamp` (`0x004B049B`), `time` → `localtime` →
`asctime` into `g_logTimestamp`, whose only two readers are in `Log_Write`'s buffer and
file path. `[V]`, read whole, both. So the game's answer to *what time is it* is *write it
in a log file*, and a clock on the front page is a **deliberate divergence** — marked
`ours/title-mst-clock` in `tools/draws/screens.json`, and said in the code beside it so
that nobody later "fixes" it toward the binary or cites it as a reproduction.

**The rule that shaped the design is D-5, and the shape it forced is C193's.**
*No wall clock, no scheduler* binds everything under the renderer, so `crate::wallclock`
is pure arithmetic on a reading it is **handed** — `hhmm(unix_secs)`, `minute(unix_secs)`,
`draw(canvas, pen, unix_secs)` — exactly as `clock::Ticker` takes monotonic nanoseconds
from `main.rs` rather than reading them. `l2-game` the library contains no `SystemTime`
at all; `main.rs` samples one and projects it into `Assets::wall_clock`.

**`Assets` rather than `Ctx` or `Game`, and that is the whole trick.** `Ctx` is
constructed at something like eighty sites and `Game` is the simulation, but `main.rs`
already writes `self.assets.quirks = self.game.presentation_quirks` on the line before it
draws — an existing, one-directional channel from the shell into every painter, through a
struct that is in no save, no digest and no `Kingdom`. The clock rides it. The field is
`Option<i64>` and **every test and every headless driver leaves it `None`**, which is what
turns *nothing below the shell may read a clock* from an intention into something a test
can fail on: `a_page_with_no_reading_draws_no_clock` asserts the page is clockless without
one, and `the_clock_cannot_reach_the_simulation` steps two copies of one game under
readings six months apart and demands the same checksum.

**Two things the build turned up that the plan did not have.**

* **A reading sampled only at redraw can never go stale.** The first version sampled in
  `App::redraw`, beside the quirks projection, which is the obvious place — and `redraw`
  only runs when something is *already* dirty, so the clock would have frozen at the
  minute the page opened and nothing would have said so. The sample is now taken on the
  tick as well, and `SetupScreen::update` compares `wallclock::minute` against the minute
  already painted. That is also what keeps a still screen still: `take_redraw` fires once
  a minute, not sixty times a second for a picture that changes once in thirty-six hundred.
* **MST is a fixed offset, and the test for that is an ablation.** MST is UTC−7 all year;
  the zone that shifts is MDT, and the host's own zone is a third answer again. There is no
  daylight rule in the module, and `mst_does_not_shift_in_summer` pins two instants six
  months apart to the same clock face — which is the assertion that fails the moment
  somebody reaches for a local-time crate.

Bottom **right**, opposite the build stamp, in the page's own body face at `0x3F`, flat —
the face and colour the subtitle and all four menu captions use, taken from the page's own
pen rather than invented. Nothing the original's page-1 painter draws reaches below the
window's y 250. Deliberately **not** `build_id`'s plain `Fntl2_9.pl8`: that line is seven
hex characters compared one at a time, and this is four digits read as a shape, like every
other word on the screen.

---

**C207 — seven arms, and in five of them the rectangle was right and
the EDGE was wrong. A screen can answer the correct 24 × 24 box on the wrong
half of the click and every count in `docs/arms.json` stays green.**

This is rule 5's two measurements pulling apart, and `docs/input.md` §6 names the
split: the inventory counts *which* control a screen answers, the kind byte at
`+0x0F` counts *how*. Four of these arms were already `reproduced` — the box was
in the right place, the test drove a press, and the original wants a release.

**`Ui_OkButtonClicked` (`0x0040E7E4`) opens `if (g_mouseLeftReleased == 0)
return 0;`.** `[V]`. Four of `Screen_FrameInput`'s arms are that call, a right
release, and nothing else — the merchant stall `0x08`, the trade panel `0x0C`,
the castle chooser `0x1B` and the raise-army screen `0x17`. All four closed on
our press. `0x0042FF10/merchant-ok`, `/trade-ok`, `/raise-army-ok` are new
records; the castle chooser's was there and untested for its edge.

**The release a double click does not raise.** `App_WndProc` (`0x004B29BE`):
`0x201` sets `DAT_004EABC2` bit 0, `0x202` clears it, and `0x203` — the
double-click message — sets `DAT_004EADA1` and **not** the down bit. The frame
poll raises `g_mouseLeftReleased` only on a *change*, so the button-up that ends
a double click raises no release at all. `crate::input::LeftButton` is that bit,
moved into the library where a test can drive it; `main.rs` was synthesising the
release.

That is the same fact `Ration_SliderClick` (`0x0043A379`) turns on: its track
branch reads `g_mouseLeftDown`, which a double click leaves clear. Ours latched
`slider_held` on the double click and the thumb then followed the cursor with the
button up.

**Screen `0x27` has exactly one live control and nobody had read for it.** Every
arm of `Screen_FrameInput`'s ladder ends `goto LAB_00431F25`, jumping the
epilogue; `0x27` — a tip over the map — has **no arm**, so it falls out of the
nest into the epilogue and a minimap press drops `g_screenId` to 0 directly, with
no `Msg_Dismiss`, no `FUN_00476E21` restore and no re-arm of `DAT_004F0358`.
`Tips::unhost` is that assignment. The negative was read at the same time and is
worth as much: `Screen_HandleInput` (`0x004BA9C8`) is one ladder on `g_screenId`
with **no `0x27` arm** in its 3,832 bytes, so there is no widget pass on that
screen at all. `screens/tip.rs` said both were unknown.

**Reproduced is the byte drop, and the window is left standing with it** — the
epilogue writes the byte and nothing else, and `Msg_Pump` runs on `0x00` too. Not
reproduced: the epilogue's own guard, `FUN_004323FE` → `Minimap_Click`
(`0x0043253A`), which picks the county and recentres before the drop. That wants
`MapScreen`'s county raster, which screen `0x27`'s handler cannot reach; the same
behaviour is ours on the map's own ladder, through `Map_Click`. Two paths to one
thing and we have the other one, said in the record rather than counted as a
miss.

**The force-close guard was built as the timer's request and it is a LATCH.**
`DAT_0055403C` is what `Turn_End` (`0x0043AC23`) writes — 2 in single player,
through whichever door the turn was ended — and `Turn_Tick`'s restart clears it on
the first frame of the person's next live turn. So the guard stands for the
**whole turn that follows**, and `run_turn_clock` tested `end_turn_pending`, the
clock's own request, which the map takes the moment the map is on top: a panel
opened during that turn stayed open, and ending the turn by hand with one up
closed nothing. `TurnClock::force_close` is the field. The other two clauses are
named in the code rather than folded away — `DAT_00553FC8` is the multiplayer
sync-wait latch nothing in this engine sets, `DAT_00553018` the F12 override
whose one setter is `App_WndProc`'s `VK_F12` arm.

**Five ablations run**, each observed red against the pre-fix line; the two edge
tests in `input.rs` are the ones that matter, because a release with no press
behind it is not an edge and the button-up that ends a double click raises none.

---

**C208 — the intro has played at double height on every row since we
wrote it, and the timer bug we were going to ask a player about was already
answered in the DLL.**

**1. The films.** `Smackw32.dll` (base `0x400000`) settles what no `.smk` file
carries. `_SmackOpen@12` (`0x404EF0`) maps header flags `&6 == 2` to
`struct+0x392 |= 0x10` and `== 4` to `|= 0x20`, doubling the height either way.
With `0x10`, `_SmackToBuffer@28` (`0x403AF0`) sets the row step to `pitch * 2`
and keeps the **ordinary** block writers at `0x0040CCFC`, one row each — so the
odd display rows are never written and stay as the destination was cleared:
black. `0x20` uses the doubling writers at `0x0040B24C`, and **no shipped file
sets it**. All three doubled films — `Intro.smk`, `LOM.SMK`, `Credits.smk` —
carry `0x02`, so the original's intro plays on alternate lines and ours copied
the row into the gap. `l2_smk::YScale` and `Decoder::display` are that, and
`a_doubled_frame_has_black_odd_rows_and_a_written_one_has_none` pins both arms.
The clear was already there: `Screen::draw` clears to 0 for exactly the films
that are not over a screen, which are exactly the three doubled ones.
`crates/l2-game/tests/movies/main.rs` asserted the second copy and now asserts the
black. **The second source is the disagreement this settles**: libsmacker calls
`0x02` Y-double and `0x04` interlace, FFmpeg names them the other way round, and
the DLL agrees with FFmpeg — `0x02` is the interlace. `docs/formats/smk.md`,
*Verified*. [V]

**2. The turn timer.** `docs/oracle-requests.md` §12 asked a player with a
stopwatch whether ending a turn early can end the next one on its first frame.
The code is not ambiguous about it: `Turn_Tick`'s (`0x0049A010`) third clause is
the **only** per-turn reset of
`DAT_005440C8`, it runs after the count, and its `aiStep != 999` gate is set by
`Turn_End` (`0x0043AC23`) and cleared by `Turn_BeginPlayersTurn` (`0x0049B6D3`).
`TurnClock::tick` already ran the clauses in that order — C158 landed it — so
nothing moved; what was wrong was two documents still calling the mechanism
open. §12 is retired and B99's `[I]` is narrowed to **how often** it bites,
which is a property of the machine and not of the code.

**3. `docs/oracle-requests.md` §1, the tax half.** `Tax_RecomputePreview`
(`0x0044B80B`) is the only writer of county `+0x16` and reads
`g_taxHappinessOther[rate]` unconditionally; `tools/oracle/kingdom.ps1` already
reads all 51 `i32` at `0x004D63D8` out of the running binary. A save with
counties at 20/35/50 would re-confirm an array we have entry for entry. The
section keeps its **realm-wide averages** half, which a save is still the only
way to read.

---

**C209 — three things the battlefield did not draw, and two of them
were counting in the wrong place.**

*Placeholder. The lead assigns the number on merge.*

**The keep flew no flag.** `FUN_004BD355`'s overlap pass branches on cell byte
`+2` bit `0x80`: a frame byte of zero takes `BattleBanner_Draw` (`0x004BD574`),
anything else takes the docked tower's stair. Only one arm of
`Battlefield_BuildCastle` sets that bit — structure code 6, the keep — and frame
byte **0** is the only byte either structure table files under code 6, so the
gate closes on itself. The frame is
`g_units[g_battleArmyB]+0x02 × 8 + DAT_004E5B18 + 0x21` out of `A2_miss.pl8`:
the garrison's shield, eight phases on `g_pulse80`, ending on the sheet's last
frame. `l2_sim::siege::our_castle`'s keep did not carry the bit either, so the
stand-in castle was the one castle in the game that could not have flown one.

**A wall being shot did not visibly break up, and the arithmetic was right.**
`Missile_Step` writes `cell.terrain++` — byte `+0`, which on a castle is not a
terrain id but the damage counter — and the renderer's second pass draws slot-1
frame `cell[+0] + 0x8B` from that same byte. This crate kept the count in a
`wall_hits` vector beside the field: the wall came down on the right shot and
nothing between the first shot and the last changed on screen. A filling ditch
*did* animate, for the single reason that `fill_moat_tick` writes
`cell.terrain`. **Two writers of one byte, one of which had been given a private
copy** — and the copy is invisible to every test that asserts on the rule.
The threshold moves with it: `Battlefield_BuildCastle` seeds a non-moat cell at
1 and the collapse is `0xF < cell.terrain`, so a wall takes **fifteen** shots,
not sixteen.

**And a corpse had no lifetime.** State 2 counts `+0x173` to 80 before freeing
the slot (state 15, the siege engine's, to 120). Nothing here counted, so every
body stayed on the field — and for a pot of oil that is worse than untidy:
`FUN_0047A814` puts a spent pot into state 2, and the state-2 tick is what draws
the pour frames 42 … 45. A pot that had poured held its pouring picture for the
rest of the battle. Two smaller pieces of the same arm came with it: debris is
stepped one frame in two (`Missile_UpdateAll` alternates `+0x31`) and is nudged
half a cell up and left as the shot becomes it (`m[+0x0A] -= 0x10`).

---

**C210 — a whole mechanic was invisible because one latch was cleared a
season too early, and the function that reads it was never ported.**

Twenty turns of play and no event letter. Random events were graded `partial`
because the dice roll existed: `Event_RollAll` (`0x00448819`) drew, the twenty-four
handlers fired, `Msg_DrawWindow`'s category-`0x0F` painter was written and tested.
**Nothing posted the record.** The painter's own doc comment said so — *"nothing
posts this record yet … the painter is here so that the day something does, the
letter says what the original's says"* — which is an honest note that stood for
months next to a mechanic no player could meet.

**The path, end to end, all `[V]`:**

| | function | |
|---|---|---|
| roll, store, dispatch | `Event_RollAll` | `0x00448819`, once a season |
| the handlers | `FUN_00448E12` … `FUN_00449826` | a failing guard clears both flags |
| **post** | `FUN_00448D7E` | once a **frame**, for `g_selectedCounty` |
| draw | `Msg_DrawWindow` cat `0x0F` | `0x0047309E` |
| clear the latch | `FUN_00448D7E` | and **nothing clears `eventId`, ever** |

**The poster is nine lines and its only caller is the frame loop.**

```c
void FUN_00448d7e(int county) {
    if ((g_counties[county].eventFired != 0) && (g_mouseRightDown == '\0') &&
       (g_counties[county].eventFired = 0, g_counties[county].owner == g_localPlayer))
        Msg_Enqueue(0, g_localPlayer, (short)g_counties[county].eventId, 0, '\x0f',
                    (uchar)county, '\0', 0);
}
```

`Battle_Frame` calls it at `0x004BA187` as `FUN_00448d7e(g_selectedCounty)`, between
`Msg_Pump` and `Turn_Tick`, with no `g_screenId` test. `RefsTo` gives one caller, so
that is the whole of it.

**The rule half was wrong in a way that made the port impossible.** Our `roll_all`
cleared `event_fired` and `event_id` at the top of every county's loop iteration.
`Event_RollAll` clears **four fields and neither of those**:

```c
eventPopulationPct = 0; eventGrainPct = 0; eventHerdPct = 0; taxSuppressed = 0;
```

The three modifiers must go every season or they would be applied twice. The latch
must not, because the *only* thing that clears it is the letter being posted — and
that happens when the player looks at the county, which may be seasons later or
never. A latch cleared at the roll is a latch no frame can ever find set. So even
with the poster written, nothing would have reached a player.

**Four consequences a player meets, none of them guessable from the roll:**

* **the letter waits.** An event in a county you are not looking at arrives the
  frame you click it. The swing agent's *"county 3's Wedding-fever id in four siege
  saves is stale"* was this, seen from the save file: those are letters the
  original's own player never read.
* **`eventId` is never cleared.** It is overwritten by the next event that county
  draws and otherwise stands for the rest of the game, which is why the county
  panels keep showing an old event's line.
* **the figure can go stale under the letter.** `Population_UpdateAll` zeroes
  `+0x2F8` every season and rewrites it only when `+0x1FB` is non-zero — and
  `Event_RollAll` *does* clear `+0x1FB`. A Wedding-fever letter opened two seasons
  late reads **`0 extra births.`** The test
  `a_letter_left_waiting_for_seasons_prints_a_figure_its_season_has_zeroed` pins it
  on `siege-aftersie.sav`.
* **a county that changed hands swallows its letter.** The clear is one comma
  expression *before* the owner test, so the flag goes whoever holds the county.

**Two defects in the painter, found by finally having a caller.** The number line
for `0x8A` and `0x8E` was not drawn because `+0x2F8` *"is not carried"* — it is
carried now (`County+0x2F8`, imported), so all eight of `Msg_DrawWindow`'s number
lines are drawn rather than six. And the window's height is a rule the code had
written down and not applied: `DAT_00552ff8 = (short)eventId < 0x12E ? 0xC0 : 0xE0`,
so the sixteen high-numbered events were drawing in a box `0x20` too short with their
corner button, and its 48 × 48 hit box, `0x20` too high. The note beside the constant
had the rule backwards as well — it is the events with **no** number line that get
the taller box.

**What is not reproduced.** `g_mouseRightDown`. `crate::input::Event` has no right
*press*: `RightClick` is the release, deliberately, because the original's fifty-odd
right-button arms all read `DAT_004E6900` and never the held flag. There is no frame
in this engine during which the right button is down, so the guard would be false on
every one of them, and a flag invented to satisfy it would be a flag nothing sets.
Recorded in `docs/arms.json` rather than papered over.

**It moved a byte of the lockstep digest, and now it moves none.**
`County::event_fired` is `County+0x000` and sits in `Encode for County`, which is
both the save and `save::checksum` — `Canonical::hash_of(kingdom)`, the per-tick
desync digest. So the poster wrote a hashed byte from `Game::selected`, **a
per-peer cursor**: two peers looking at different counties hashed differently on
the next tick. `Event_Post` may do that because the original is one machine with
one `g_selectedCounty`; we may not, and `docs/netcode.md` §6 is the one place the
binary is not an authority to copy from.

**The clearing moved out of the kingdom, not out of the digest.** Two routes were
open. Excluding the field from the digest but not the save needs a second encoder
— `l2_net::Canonical` has one stream and `Encode` has one method, so that is a new
mechanism. Moving the mark to presentation state is the tree's existing precedent:
`Game::player_names` is off `Kingdom` for the same stated reason, that the digest
is over the kingdom and nothing one player's interface does may live there. So
`Game::event_posted` carries `Event_Post`'s `eventFired = 0`, in the same place in
the same order — before the owner test, so a rival's county still swallows its
letter — and `County::event_fired` is now written only by `Event_RollAll` and the
24 handlers, identically on every peer. `Event_RollAll`'s *raising* of the latch
has to be mirrored, since the kingdom's is never lowered: `message::rearm_events`
clears the mark for every county the season report names, which is exactly the set
whose `fire` succeeded. It is in the save (`l2_game::save::VERSION` 5) or a reload
would re-post a read letter.

In single player the two halves are the original's latch byte for byte. Checked:
`two_peers_with_different_selections_hash_the_same_kingdom` ticks two `Game`s over
one kingdom with different selections and asserts equal checksums — red before the
change, with the two digests differing after a single frame — and
`the_poster_touches_nothing_in_the_kingdom` hashes the kingdom either side of a
post. The branch's earlier test restored the latch in a test-local clone, which
proved the byte was the only one written and nothing about two peers.

---

**C211 — three of the campaign map's four reported draw defects were
one sentence each in the painter, and the fourth was already built.**

Four ledger rows, started from `Map_DrawArmies` (`0x00408438`) and the army pass
`FUN_00405487` (`0x00405487`) rather than from the screenshots.

**1. The two pixels.** `Map_DrawArmies` takes a `mode` and adds a different
constant to the figure's x for each: `mode == 1` adds `-2` where `mode == 0`
adds `g_mapTileHalfStep`. The only call site that passes 1 is the first
statement of `FUN_004059AF` (`0x004059AF`), the **offset** row walker, before it
advances `g_drawX` by the half-step — so the leftmost column of every other
lattice row puts its figure on `g_mapViewX - 2` where the row's own spacing puts
it on `g_mapViewX`. It is viewport-relative, not a property of the tile: scroll
one column and a different army is the one that shifts. `l2_view::campaign::unit_anchor`.
**`mode == 2` (`halfStep - 2`) is dead** — 0 and that single 1 are the only
literals reaching the function in the corpus — so it is recorded here and not built.

**2. The order.** The army pass does not walk `g_units` at all. It walks the
lattice, cell by cell, and `Map_DrawArmies`' whole body is a walk of *one tile's*
list (`g_tiles[cursor].unit`, then `+0x04`). So the painter is ordered by
lattice row, then column, then the tile's list, and ours was ordered by array
slot: which of two overlapping armies was on top was decided by which had the
lower id, and the answer flipped when a slot was reused. `map::units_in_paint_order`.
The within-tile tie-break is `[D]` — the original's is insertion order in a list
this crate does not keep, and ascending id stands in for it.

**3. The figures.** *Already built, and the ledger row was reading a stale
comment.* `Army_Tick` (`0x0046521F`) picks sprite bank `0x48`, `0x60` or `0x78`
on `CMP …, 300` / `CMP …, 600`; `l2_kingdom::unit::SPRITE_BANKS` and
`ARMY_SIZE_CLASS_MAX` are those, `Unit::sprite_frame` uses them, and
`draw_units` draws that frame. The square marker the comment describes is the
no-sheet fallback. Nothing was changed. **`[I]` remains on the banks being
literally one, two and three figures** — nobody has looked at `Sprite1a.pl8`.

**4. The seceded mine.** `Industry_ProduceAll` (`0x0044E852`) calls
`Industry_UpdateSiteTile` (`0x0044EDC2`) for `c = 1 … g_countyCount` with **no
owner test**; the owner test is one level down, inside `Industry_Produce`
(`0x0044EA92`), where `if (realm != 0)` guards production alone. Ours had put it
on the repaint. `County_MakeIndependent` (`0x004AC3C6`) clears the four `enabled`
flags and touches no tile, and those two functions hold every call site of
`Industry_UpdateSiteTile` there is — so a seceded county's terrain byte stayed on
`base + 1`, the *working* value `Sprite_TopIt` (`0x004071A0`) animates, and its
wheel turned for the rest of the game. Deleting the gate is the whole fix.
**Not a `docs/bugs.md` entry**: the original repaints it the next season.

---

**C212 — the battle prompt's spoken question, and the take that was "unread".**

`docs/audio.json` filed nine `S080` sites across `Battle_BeginFromCampaign`
(`0x004A7158`), `FUN_004A6C68` and `Siege_LaunchAssault` (`0x004A8AAB`) as
*"which of the three a given call plays is unread, and playing the first every
time would be a guess rather than a reproduction."* It is read. All three sites
carry the **same ladder on `g_battleChoiceOwner`**, immediately after
`g_screenId = 0x12`: 1 → `S080_03.wav`, 2 → `S080_01.wav`, else → `S080_02.wav`.
`[V]` at all three. That field is already ours as
`crate::turn::Question::choice_owner`, so the wiring is one arm on the edge that
was already firing `ff_batl.wav` — the battle prompt opening — and the three
call sites are three routes onto one screen.

**The mapping is not the group-80 one.** The prompt draws `L2.eng` group 80
indices 1, 2, 3 for the same three cases, in that order; the takes are 3, 1, 2.
A table generated from the string index would have been wrong in two cases of
three and would have looked right.

**The line is usually dropped, in the original and here.** `ff_batl.wav` is
`Battle_ChooseSettlement`'s (`0x004A6A30`), on the branch that returns 1 — which
is the branch every one of these three sites runs on — so the fanfare holds the
one-shot buffer and bare `Sound_PlayFile` drops what follows. We reproduce that
by making the two calls in the original's order through the same verb rather
than by writing the rule down; the test asserts both halves, the take with the
effects switch off and the drop with it on.

**The second half: the six lines a screen decides and cannot play.**

`SaveLoad_Tick` (`0x004AD9F0`) and the merchant's four quantity handlers
(`FUN_00435339`, `FUN_0043543D`, `FUN_00435541`, `FUN_004355DB`) are the sound
sites whose condition is **screen-local state that is gone by the next tick**:
which box is up when the thumb up's latch is taken, and what the quantity was
*before* the step. `Director` derives sound by diffing the world, and there is
nothing here to diff — so the screen reports the line it has already decided on,
through `Game::spoken`, a count and a file name. That is `Game::nobles_spoken`'s
mechanism, and the count rather than the name is the edge for its reason: two
presses of one button are two lines.

**The trade guard is a crossing, not a value.** All four handlers end in
`if (0 < qty && oldQty < 1) Sound_PlayFile(take, 1, 0)`, so holding the up arrow
says the line once — on the step that turns a sale or a standstill into a
purchase — and stays quiet while the number climbs. Up and the ceiling button
say `S068_01.wav`; down and the floor button say `S068_02.wav`. The down
arrow's copy is *very nearly* dead: a step down cannot raise the quantity, so it
can only fire when the clamp does it, with a floor above zero. Written as the
original writes it rather than pruned.

`SaveLoad_Tick`'s pair is two `if`s and not an `if`/`else`: `g_screenId == '6'`
(the save box) speaks `S040_02.wav`, anything else `S040_01.wav`. Ours collapses
the latch and the tick's take-up into `SaveLoadScreen::begin`, so the line is one
frame earlier than the original's and on the same occasion.

---

**C213 — the battle ratings sheet's two blocks are two realms, and the
merchant was already an army everywhere it mattered.**

`Screen_BattleMasterRatings` (`0x00421707`, screen `0x2E`, `score1.256` +
`score1.pl8`) draws its two blocks from **realm ids**, not from a side index.
Each block reads `g_playerNames[realm]` for the line of text and
`g_realms[realm].shieldIndex + 8` for the crest above it. `[V]`. The local
block's realm is `g_localPlayer`; the opponent's is `DAT_0056D5CC`, written by
`Skirmish_Setup` (`0x0042B7F7`) as `g_localPlayer == 1 ? 2 : 1` — so a skirmish
between realms 1 and 2 names both lords, and the sheet is the same code path
whichever one the human is.

Ours had drawn the local block as "PLAYER". **`L2.eng` group 37 has no word for
a player** — the group is the sheet's own vocabulary (CLAUDE.md rule 6) and its
317-group map in `docs/formats/eng.md` §5 gives it no such string — so there is
nothing to draw but the lord's name. `crates/l2-game/src/screens/ratings/mod.rs`
takes it from the realm, with `REALM {n}` as the fallback for a realm with no
name rather than a literal invented here.

Checked: `the_ratings_blocks_name_the_two_lords` in
`crates/l2-game/tests/screens_*.rs` sets two named realms and asserts both blocks.
Ablated by restoring the "PLAYER" literal, it fails on the first assert.

**The second half: nothing came off the merchant.** The ledger row asked whether
a merchant should be excluded from sub-tile interpolation. It should not.
`Merchant_Tick` (`0x00465622`) and `Transport_Tick` (`0x00465761`) are the same
319 bytes as each other and reach `Unit_StepOnce` (`0x0046634D`), which has **no
kind test at all**; `Map_DrawArmies` (`0x00408438`) reads the six 8×16 sprite
tables before its first kind comparison. `[V]`: the original interpolates a
merchant exactly as it interpolates an army. What differs is only the walk
cycle — `g_merchantWalkFrames` (`0x004D6AB8`) advances **six frames per facing**
against an army's three — and that is a sprite index, not motion. Recorded in
`cross_sub_tile`'s doc comment so the next reader does not re-open it.

---

**C214 — the field brush sounds the terrain it paints, and `setup3.wav` is the
skirmish bed rather than the credits.**

`FUN_00438B02` (`0x00438B02`) is the one handler every field-brush button
reaches (`crates/l2-kingdom/tests/oracle.rs` asserts that of all six records in
`g_infoFieldBrush` `0x004DC4D0` and the waste table `0x004DC530`). It picks a
one-shot **bank slot from the brush id**: `0x13` → slot 4 (`moo_2.wav`), `2` →
slot 7 (`wheat.wav`), `1`/`0`/`0x19` → slot 6 (`fallow.wav`). Five
`docs/audio.json` sites — `FUN_00438b02#1`..`#5` — go from unreproduced to
reproduced.

`audio::names::field_brush_slot` keys the slot off `County_RecountFields`'
terrain **ranges**, not off the raw byte, because `Field_SetType`'s call to
`Herd_UpdateCrowding` regrades a fresh pasture from `0x13` to `0x14..0x16`
before anything downstream sees it: a byte comparison would go quiet on the
second cow. `Director::hear_the_brush` fires off the info panel's tile terrain
changing, which is the diff the `Director` can see — the handler ends in
`g_screenId = 0`, so by the next tick the panel is gone and there is no
screen-local state left to read.

Checked: `the_field_brush_sounds_what_it_paints` in
`crates/l2-game/tests/audio_wiring/main.rs` paints all three terrains and the waste
arm; ablated, all four arms fail.

**The second half: which bed `setup3.wav` is.** `FUN_00433155` plays it on
`g_setupPage` `0xC` and `0xB`, `[V]`. `Screen_FrameInput`#1 and #2 leave screen
`0x2F` after `0x2E`, `[V]`, and `FUN_00497A34`#1 is the `DAT_0057A0F0 == 1` arm
of the return to the front end, `[V]` — `[I]` that the flag is the skirmish
flag. So the track is the **skirmish** bed. It is not the credits and not the
ending: both are films carrying their own audio, and **none of the 22
`Music_Play` sites is a credits bed**.

**Conquest music is left alone.** `Screen_DrawConquest` (`0x0041E1DD`) plays
`setup.wav` looped for map < 8 and `setup2.wav` **once** otherwise; ours cannot
express the second, because `Mixer::set_music` always loops, and the
`audio_wiring` assertion
`every_in_game_screen_over_the_front_end_is_campaign_music` would fail on the
screen besides. Two blockers, one site, recorded rather than forced.

---

**C215 — the conquest interstitial picks its own bed and its own loop flag, so
the mixer learned to play a track once.**

`Screen_DrawConquest` (`0x0041E1DD`) opens with
`Music_Play(g_campaignMap < 8 ? "setup.wav" : "setup2.wav", 0, g_campaignMap < 8)`
— **`[V]`**: the screen chooses the file and the loop flag from one comparison.
So `setup.wav` loops under the interstitial for the first eight maps, and past
them `setup2.wav` plays **once** and stops. Ours answered campaign music and
could only loop, which is two defects in one site — C214 recorded exactly that
pair as a blocker; this is that blocker cleared.

`Mixer::set_music_once` is split from `set_music` over a private `start_music`,
so the loop flag is a parameter in exactly the one place the game passes 0 and
`set_music`'s callers are untouched. `Music::Setup2` and `Music::loops` carry
the track and its flag; `Audio::play_music` picks the arm; `Scene::Conquest {
ended }` takes `ended` from `Campaign::is_complete`, the state the original
reads as `g_campaignMap < 8`. Marked `// sfx: Screen_DrawConquest#1,#2` at the
call. Both `docs/audio.json` sites go from unreproduced to reproduced and
`node tools/oracle/sounds.js --check` agrees with the corpus on all 143.

Checked: `the_conquest_interstitial_plays_its_own_bed` (`audio_wiring`) and
`a_one_shot_track_stops_at_its_end_instead_of_starting_again` (`mixer`).
`every_in_game_screen_over_the_front_end_is_campaign_music` now expects
`Scene::Conquest` for that one screen — it is still over a running game, which
was the half that test was ever about. Ablations: `loops()` always true fails
the first; `set_music_once` forwarding to `set_music` fails the second.

**Credits and ending music stay unwritten, and that is the answer.** The films
carry their own track and **none of the 22 `Music_Play` sites is a credits
bed** (C214). Nothing is left in the ledger row behind them.

**The second half: the merchant's walk is locked.**
`a_merchant_crosses_sub_tiles_at_the_road_keyed_rate_and_is_drawn_between_tiles`
in `crates/l2-game/tests/pacing/main.rs` builds its own map and **measures** 8 ticks
for a road tile and 32 for an open one, with a non-zero `campaign::walk_offset`
mid-crossing. Ablated by gating `cross_sub_tile` on `UnitKind::Army`, the road
gap is 1 against 8. `Unit_StepOnce` (`0x0046634D`) has no kind test (C213); the
behaviour was already right and nothing held it.

---

**C216 — an ordered castle gets its builders; the moat is why a level 3 castle neither pours nor docks; B105.**

`Castle_Order` (`0x00436D02`) calls `Labour_ToggleIndustryShare(county, 3, 1)`
between `Castle_EvictTile` and the take, and `Castle_BuildTick` (`0x004508DE`)
calls `(county, 3, 0)` at completion; ours never did, so an ordered castle's
labour share stayed 0 at any split. Test `industry::tests::ordering_a_castle_puts_builders_on_it`, ablation red. The fix falsifies half of B68: a palisade's
200 man-seasons finish in four seasons with every industry running;
`castles.rs` test `a_county_with_its_mines_running_never_gets_round_to_the_castle`
replaced by `the_orders_labour_share_is_what_gets_a_castle_built`. B68 carries a
correction paragraph; census 561 to 562.

Level 3 castle pours no oil and docks no tower because of the moat `[V]`:
`Battlefield_PlaceMoatCell` zeroes the approach score the builder set to 500,
`UnitOrder_SiegeAttTower` (`0x0048DDC7`) walks a tower only on
`(orders > 0x3C && approach > 6) || approach > 10`. C203's docks 1,0,1,0,0 are
the two dry castles; level 3 has 256 cells at elevation 2 against level 2's 134.
`Moat_Fill` scores a filled cell by neighbours of surface 3/5/4 and a filled cell
is surface 1, so 24 filled cells earned 1 point in 60,000 frames while levels 1 and
4 reached 5 and 8 and poured. Test `only_a_dry_castle_opens_the_approach_a_siege_tower_needs`;
`docs/battle.md` §17.6. B105: `Castle_DrawStatusBlock` indexes one word low,
castle type 0 shows "Barracks for 2500 troops." and a 0% tax bonus;
`docs/bugs.md` §2.10, quirks catalogue Unswitchable, reproduced in
`screens::job::castle_word`.

---

**C217 — the pulse chain drops its remainder at every rung; the maceman blow is 300 once per battle; a lopsided fight rolls and the threshold swallows it.**

`Tick_Pulses` (`0x004BBC80`) is a 20 ms gate that sets `elapsed = 0` (stamp = now);
`l2_view::village::AnimationClock` gated on 80 ms with a while loop carrying the
remainder, and `MapScreen::step_industry` took each rung as `period_ms / TICK_MS`
ticks; both now use `village::gates_per_rung` (4 gates at 80 ms, 32 at 640). At the
16 ms tick a gate is two ticks, so both ran 1.6x fast, the C179 factor. Tests
`the_pulse_chain_drops_its_remainder_at_every_rung`,
`every_rung_is_its_milliseconds_in_twenty_millisecond_gates` (l2-view);
`industry.rs` `EVERY = [64, 32, 16, 8]` over 384 ticks; ablation 48 fast pulses
against 30, 9 wheel turns against 6. `press.rs` and the map's flag and herd
counters are `FUN_004B20ED` and `FUN_004CFB08`, another chain, left alone.

`TroopTick_Maceman` (`0x00482789`) stores `0x12C` (300) at figure +0x198 at
`0x004827D5`, bytes `66 c7 80 18 46 55 00 2c 01`; swordsman `0x64` at
`0x004828B1`, knight `0xC8` at `0x00482B3C`; all eleven handlers are the same
217 bytes with four immediates changed. `blowUsed` +0x18C (`0x0055460C`) has three
references: `BattleUnit_Create` zeroes it at `0x00480D47`, `Melee_Tick`
(`0x00494908`) reads and sets at `0x00494BE7` and `0x00494C46`, so the blow lands
once per figure per battle `[V]`; `docs/battle.md`'s once-per-exchange reading,
its +0x198 row, and three code comments (`TroopStats::heavy_blow`,
`Figure::blow_used`, the `units.toml` header) corrected.

Seed invariance when outnumbered is the threshold, not a dead RNG:
`Battle_UpdateStrengthAdvantage` (`0x0047FC01`) fires every 101st frame and
`Ai::rng` advances; two to one is an advantage of +100 or -50 and the jitter
`(rand & 0x1F) - 10` spans 31, which cannot cross `AGGRESSION_THRESHOLD` 5, so
every unit takes the same arm of `unit_order_advance` (ai.rs:1273). Test
`a_lopsided_fight_draws_its_jitter_and_the_threshold_swallows_it`, ablation gives
both seeds 100 at 40 v 20.

---

**C221 — Save mid-battle is refused by decision; animations option answers five reads in four functions; a new game runs no phase-7 pass.**

Mid-battle save is refused: `Menu_SaveGame` (`0x00433F49`) does not test `g_battlePhase`, so the original saves the fight. Encoding `LiveBattle` requires `BattleRunner`, `Battle`, `Battlefield`, `Vec<Fighter>`, `Units`, `Ai`, `AiField`, `Missiles`, `SiegeState` — 196 fields over 16 structs, 21 private to l2-sim, against 242 stored fields for kingdom and 1975 lines of kingdom encoder, far past the ~150 lines allowed. The refusal stands by decision. Player message: `saveload::BATTLE_REFUSAL` under group 40 index 4, "THE BATTLE IS NOT SAVED. FINISH IT, THEN SAVE." Assertion `saving_is_refused_while_a_battle_is_live` ablates the old wording red (crates/l2-game/tests/battle_picture/main.rs).

Animations option: five reads in four functions, each now tested. `Screen_BattleOutcome` (`0x00423241`) chooses the tall box with film recess (ablation `the_outcome_box_is_the_tall_one_only_when_animations_are_on` red, y band 48-144). `CastleBuild_Confirm` (`0x00436B59`) plays Castle1..5.smk over chooser. `Msg_DrawWindow` (`0x0047309E`) twice: capture films and ending films, each dismissing its letter (ablation `a_capture_letter_would_play_the_capture_films_in_rotation` off half red). `Battle_CheckOutcome` (`0x00477DFC`) plays outcome film. `Map_ClampScroll` (`0x00429B1D`) does not read the flag; doc now names the four. `docs/arms.json` 0x00434AD5/opt-animations note corrected.

New game runs no phase-7 pass: `Game_NewGame` (`0x00497CED`) calls `Season_Advance` (`0x00448440`) and `Score_RankRealms`, not `Mercenary_AdvanceAll`, `Units_ResetMoves` (`0x004651B9`), or `Diplo_ReconcileAlliances` (`0x004A1847`). Those three are `Turn_Tick`'s phase-7 arm. Skipped in `start_new_game`, not removed from `SEASON_PIPELINE`, so no pass index or save version moves. End Turn still runs all three. Tests `a_new_game_runs_no_phase_seven_pass_and_a_season_end_runs_all_three` (ablation either name red) and `the_pipeline_reaches_the_files_clock` lands on england-turn1.sav's clock and stored fields with the two passes gone (crates/l2-kingdom/tests/reproduction/main.rs).

---

**C218 — the efficiency ramp writes back; C134's table says both states are the rules; the milkmaid's +1 is the birth floor.**

`Industry_LabourEstimate` (`0x0044F318`) ends
`(&DAT_0053fc44)[...] = (char)iVar3;` — county `+0x294` takes the ramp at real
staffing. C136 left it unported because `County_RefreshEstimates` runs four times
inside `Industry_ToggleFromMap` and a compounding ramp would climb four steps;
`Industry_EfficiencyRamp` (`0x0044F248`) ramps from county `+0x29C`, not `+0x294`,
and only `Industry_Produce` (`0x0044EA92`) copies the one into the other, so four
refreshes ramp from the same season-old number — `[V]` both offsets, both
functions. `County::Industry::last_efficiency` is `+0x29C`; save VERSION 26,
+272 bytes, refusal. The importer sets it from `+0x00` — `+0x08` is not in
`docs/stored-fields.json` and with *Advanced Farming* off both are the flat 80
every save stores. Tests `the_refresh_ramps_the_efficiency_and_four_refreshes_land_on_one_answer`
and `with_advanced_farming_off_the_write_back_is_the_flat_eighty`, ablation red
at 20 against 26.

C134's before/after read `not in 1200` for the mutiny and rate >= 20; the binary
says both are rules: `Wages_PayAll` (`0x004ACBD4`) sets bankruptcy stage 5 -> 0
rather than clamping, so a never-paying realm mutinies every six seasons `[V]`;
`FUN_0049F431`, AI step 7's abandon pass, sets 32/28/23/35 by personality
(`AI_PERSONALITY_ABANDON_TAX_RATE`) on a county it cannot hold `[V]`. Census:
mutiny x3 from turn 103, rate >= 20 x25 from turn 78. Table rows and assertions
in `four_hundred_turns_of_england_reaches_the_rules_nothing_else_can` corrected.

`Herd_BirthsAndDeaths` (`0x0044DA99`) is ours arm for arm. Summer, crowding 10:
herd 4 with 1/3/6 hands births 1,1,1; herd 40 births 0,1,1. `births = per_myriad(herd, Pct(bandRate, staffing))` truncates to 0 below full staffing; `if (births == 0 && rate != 0) births = 1` is the +1.
Staffing is `PctOf(labour, herd * 3)`, cliff is three hands a head: 12 on herd 4
(births 4), 120 on herd 40 (births 5). Hands past the ceiling `Herd_LabourEstimate`
picks are idle by C151. No code changed.

---

**C219 — the binary's SetCursor caller re-chooses every frame; ours added the table of five screen modes and read the English intro without subtitles.**

`Cursor_Set` (`0x004B1CF3`) is the binary's only `SetCursor` caller; its only caller `Battle_Frame` (`0x004B99C0`) re-chooses every frame. Battlefield ids `0x28..0x2B` follow the hover ladder; everything else reads `g_cursorByScreen` (`0x004E3098`, 64 dwords, five non-zero). Ours chose nothing until now: new `l2_game::cursor` (the table), `Machine::pointer`, `VillageScreen::mode_screen_id` yielding 0x02/0x05/0x06, `main.rs` `apply_pointer` the only `set_cursor`. The question mark belongs to the whole village screen: 0x02 idle only, 0x05 band is the plain arrow, 0x06 carrying is the peasant. Pictures are the system's (Help, Crosshair, Pointer, Grabbing, Move), labelled ours; the seven `RT_GROUP_CURSOR` resources in `Lords2.exe` remain unread. `docs/screens.md` §9.8 holds the table (0x02, 0x05, 0x06, 0x10 scythe, the battle ids, 0x07 and 0x0E dead). Tests `crates/l2-game/tests/cursor.rs`: `the_table_is_its_five_non_zero_rows`, `the_village_is_the_question_mark_and_the_map_is_not`, `the_band_is_the_plain_arrow`, `carrying_a_selection_is_the_peasant`; ablation `mode_screen_id None` turns the last two red.

Intro subtitles: `screens/movie.rs:141` gates cues on `!is_english(L2.eng 300/0)` (`Intro_DrawSubtitle` `0x0041A166`); new test `the_english_intro_carries_no_subtitles` drives 400 ticks, rows 400..432 black; ablation puts ink at (284, 400) on tick 152. `docs/formats/smk.md` cites the test.

Palette flash: `Machine::present` read the palette off the live stack, so a click delivered between `request_redraw` and `RedrawRequested` changed the page while the canvas held the old one, measured at the probes on the campaign map. Fix is three lines in `App::present` redrawing what went dirty before presenting; a recorded palette would freeze `Screen::fade` (`FUN_004B0CB4`) and a film's `live_palette`. Test `a_page_change_between_the_draw_and_the_present_would_flash` (`overlay_palette.rs`), ablation run.

---

**C220 — Unit_BurnDwelling cuts the population by one quarter; Director::hear_the_wreck diffs the plot and five sound callsites speak its name.**

`Unit_BurnDwelling` (`0x00468AE2`): the Entry::Plot arm had the +7 moves and +20 offence and stopped; the rest is content 0x10 to 0x13, frame 0x3c, `population -= (p + (p>>31 & 3)) >> 2`, C's truncating divide by 4, no float, no PRNG. Added `terrain::DWELLING_BURNT` and `Step::dwelling_burnt`. `Director::hear_the_wreck` diffs the 4,096-byte content plane and classifies by the value written: plot 0x13, settlement the ruin value, standing field 0; `l2_kingdom` has exactly those three writers. All six `Sound_RestartSlot(3)` sites reproduced: `Unit_BurnDwelling#1`, `Unit_TrampleTile#1..4`, `Unit_CrossField#1`; `sounds.js --check` and `tests/sfx.rs` green. Tests `burning_a_dwelling_burns_the_plot_and_takes_a_quarter_of_the_people`, `the_quarter_truncates_towards_zero_like_the_originals_shift`, `wrecking_a_dwelling_sounds_and_an_ordinary_tile_change_does_not`; ablation `nothing_is_burnt_by_a_merchant_by_its_owner_or_twice`.

Voice: `CastleBuild_Select` (`FUN_004b3940#1`, `0x00436B22` calls `FUN_004B3940(hotspot)`, file S071_02 + `hotspot*0x10`) built through `Game::spoken`, one assignment in the click arm; test `picking_a_castle_picture_speaks_that_castles_name`, five pictures. The other three blockers are in `docs/audio.json`; the row's "screen 0x20" was wrong, 0x20 is the standings page (`FUN_004b3994#1`, reproduced), the front-end site is `FUN_00497a34#3`. Census 564 to 566 then recounted after the merge (ef71d05).

---

**C222 — AI lords trade for the county when they sell first; every battle re-farms every AI realm.**

`Ai_TradeForCounty` (`0x0049E39B`) is `Market::trade_for_county` (default no-op, implemented by
`CountyStall`), called from `ai_farm::lay_out` for `FarmStyle::sells_first`. Helpers
`Ai_SellGood` (`0x004A4A3F`) and `Ai_BuyGoodDownTo` (`0x004A4C41`, halves the lot, gold read
once); realm wants +0x70/+0x74/+0x7C pick direction. Personality +0x78/+0x7C/+0x84/+0x88/+0x8C
read from `g_aiPersonality` (`0x004D8A58`, stride 0xF0): 1000/1500/2500/4000, 100/80/70/150,
reserves 250/300/500/1000 `[V]`. Now `Tables` fields and ruleset keys; `kingdom.toml`
regenerated, mods loader and fixtures updated. Differential 913–914 of 932, 270–271 of 279
moved; realm 2's siege: 100 maces at 10 + Pct(10,100) = 20 each = 2,000; gold +2,005 → +5
(wages -5), score +47 → -3; ablation restores 913/270. Tests `a_lord_sells_his_surplus_and_buys_the_countys_weapon`,
`the_weapon_order_halves_until_the_treasury_covers_it`, `a_lord_with_no_stall_or_no_credit_trades_nothing`;
`crates/l2-game/tests/differential.rs`.

`FUN_0049DF48` is `Ai_ManageCountyFarms` for every realm with `isHuman == 0 && strength != 0`,
`Ai_ManageFarmsAll`'s loop with the tests swapped. `Kingdom::ai_manage_farms_after_battle`
called from engagement's battle path after the return and before `Defence_Disband`, as in
`Battle_ReturnToCampaign` (`0x004AB383`). Every battle re-farms every AI realm, not the two
that fought. Test `a_battle_re_manages_every_ai_realms_farms_and_nobody_elses` (seam.rs,
battle-before.sav, probe county +0x1FE), ablation red; `crates/l2-game/tests/seam/main.rs`.

Lost-rule-inputs blocker: +0x15A is the round-robin cursor of `FUN_0046958F` and `FUN_0046965A`
under `County_EnsurePasture` (`0x0046921D`); +0x15B the same sweep in `FUN_00469A9C` twice from
`Weather_UpdateAll` (`0x00449889`, weather 1 → 0x18 parched, 5 → 0x17 flooded, messages
0x8F/0x90). The blocker is state; `County` carries neither field.

---

**C223 — Four gates on foraging, AI castle personalities, border greeting, battle message drain, and custom battle mode.**

`g_optArmiesEat` gates four things (docs/armies.md §3.1); ours read three. Fourth: `UnitPanel_Draw` 0x0041B19D kind==1 arm drew nothing, not army body line (±0x70, ±0x5E on screen, supply 31/23..26 at +0x72, starvation 31/27+ at +0x86 in 0xF9). Built in `screens/info.rs`; test `army_foraging_moves_the_unit_panels_body_line_and_adds_two` (chrome_text).

AI castle personalities exist exactly as ours: `AI_BuildCastles` 0x0049EDC7 reads `g_aiPersonality` 0x004D8A58 +0xCC..+0xDC. Knight 200/-/1000/-/10000, Baron -/500/-/4000/-, Countess -/300/-/2000/-, Bishop -/-/100/-/2000 (royal at 2,000; 0 means never). Tables::`AI_PERSONALITY_CASTLE_GOLD` and `ai::build_castles`. Tests `a_zero_gold_threshold_means_the_type_is_not_offered_rather_than_free` and `a_lord_builds_only_where_the_county_is_big_enough_and_has_no_castle`.

Border violation letter: `L2.eng` 134, message 0x86. `County_GreetArmy` 0x004ABF77 calls from `Unit_EnterCounty` 0x004ABB36 under 20% of population. Posted by `l2_kingdom::arrival::greeting` (GROUP_OUTRAGE). Tests `a_neutral_county_answers_by_its_mood_first_and_the_armys_size_second` and `marching_into_a_neutral_county_opens_its_greeting_in_the_countys_own_words`.

Message ring drain: `Msg_Pump` 0x00472E46 is `if (g_battlePhase==2 && g_messageGroup!=0) Msg_Dismiss(); else pull`. Guard on open window: battle drains ring one letter per two frames, does not hold it. Docs/arms.json corrected from opposite claim. Built in `Machine::pump_messages`; test `a_battle_drains_the_message_ring_one_frame_at_a_time`, arms test 7/7.

Custom battle: `Battle_CheckOutcome` 0x00477DFC picks between two 16-byte name tables indexed `(g_battleOutcome*4 + DAT_0057A0F0)*0x10`. `s_bat_win1_smk` 0x004D9278 when `DAT_0057A0F0 == 0`, `s_bat_win5_smk` 0x004D93F8 otherwise. `Skirmish_Setup` 0x0042B7F7 sets `DAT_0057A0F0`. `NetCmd_Write_56` 0x004463D9 carries definition. Front-end callers 0x00433155/0043338E/00433551. Docs/battle.md §4.4a.

---

**C224 — The long march finds a path; splitting and garrison movement are built.**

`Move_FloodFill` (`0x0046F700`): the frontier queue wraps at `0x3FF`, our `QUEUE_CAP`
1024, an open fill queues at most 250; step cost 3 open / 1 road (`Unit_StepOnce`
`0x0046634D`); cap 150 (`Path_CopyToUnit` `0x004707BE`); diagonals gated on the
current tile not being a road; all match. Measured at main three ways: `order_move`
for every straight march of 1 to 30 open tiles, `extract_path` over 17,533
start/dest pairs at distance 10 to 30, the map screen's two clicks over all 15,038
such pairs among the 225 tiles the campaign view opens on; no failure. Guard test
`movement::tests::a_march_of_ten_to_thirty_open_tiles_is_ordered_whole`; ablation
`QUEUE_CAP` 64 red.

Splitting into a castle was already whole: `Army_Split` (`0x00437FD7`) gives the
daughter the castle tile and a path; `Unit_ReachCastleBuilding` (`0x004686A0`)
calls `Army_GarrisonApply` (`0x004A79A3`), which writes county `+0x1BC` and unit
`+0x198`, teleports to `+0x74`/`+0x75`, charges 5; tests
`a_split_into_a_castle_becomes_the_garrison` (100 of 300 men leave, walk 12,
garrison at (20,20), moves_used 17) and `a_castle_split_may_be_under_fifty_men`
(`Army_SplitConfirm` `0x00437AFB`, no minimum); ablation drops the `SplitInto::Castle`
`order_move`, both red.

Marching a garrison out is built: `Army_LeaveCastle` (`0x004374C4`) and its body
`FUN_00437535` ported as `l2_kingdom::conquest::leave_castle`, wired to the info
panel's garrisoned first button via `Game::leave_castle`; free tile from
`Map_FindFreeTileNear` (`0x0046733C`) else `Army_Destroy`; both links cleared; no
moves charged; `besiegedBy` kept. Tests `a_garrison_marches_out_onto_a_free_tile_and_pays_nothing`,
`a_besieged_garrison_leaves_carrying_its_besieger`, `a_garrison_with_nowhere_to_stand_is_destroyed`;
ablation leaves `garrison_county` set, first red.
**C226 — A garrison marching onto its besieger raises the battle; marching onto your own army asks to combine.**

Army_LeaveCastle (`0x004374C4`) ends `FUN_00437535` with `if (unit.besiegedBy &&
Battle_BeginFromCampaign(unit, unit.besiegedBy)) g_battleCounty = county`;
Battle_BeginFromCampaign (`0x004A7158`) takes marcher as g_battleArmyA and besieger as
g_battleArmyB, caller overwrites g_battleCounty with the county left. Built as
turn::raise_sortie off raise_idle_battle gate (Battle_ChooseSettlement `0x004A6A30`,
called from Game::leave_castle); stale "not staged" notes in conquest.rs, game.rs,
screens/info.rs corrected. Test a_garrison_that_marches_out_onto_its_besieger_raises_the_battle_prompt, ablation red.

Map_ConfirmMoveOrder (`0x004A9252`, priority list off g_hoverMergeUnit `0x00553F44`)
raises Ui_OpenConfirm(5, ...) (`0x0040E6F2` = L2.eng 10/5); callback MoveOrder_ConfirmCombine
(`0x004A975D`) merges into standing army (Unit_OrderMove's fifth argument, Army_Combine
`0x004AA181`). The original asks at order time, never halts mid-route (tiles stack); ours
halts on Entry::Occupied, so words, direction, machinery are [V] and timing is [I], marked
in code. Built as turn::ask_combine off Contact::Blocked, Game::combine_ask; map screen
battlefield confirm box (g_confirmWidgets frames 29/31, CONFIRM_WIDGETS, kind-5 press)
held modally, yes merges, no leaves both halted. Refusals speak L2.eng 274 (1500 cap) and
167 (two mercenary bands). Tests a_march_onto_your_own_army_asks_to_combine_and_yes_merges_them
and a_march_onto_your_own_army_answered_no_leaves_both_armies_standing, ablation red.

---

**C225 — Bought cattle take a field for pasture; drought and flood ruin one.**

County::pasture_cursor (`+0x15A`) and blight_cursor (`+0x15B`) walked together by
`field::sweep` to find grain and fallow; field::fallow_to_pasture (`FUN_0046958F`)
and field::grain_to_pasture (`FUN_0046965A`) flip the bytes, called by
field::ensure_pasture (`County_EnsurePasture` `0x0046921D`). Blight walk uses
field::blight_one_field (`FUN_00469A9C`) and field::clear_blight (`FUN_0046942C`);
`FUN_0046942C` clears last season's 0x17/0x18 back to waste at the top of each
county's weather pass, so blight lasts one season. Advanced Farming override is a
second loop after blight; a flood still ruins a field with the option off, only the
byte reads Cloudy [V].

weather::update_all takes the map, an owner_is_human predicate and the message vec
(`Weather_UpdateAll` `0x00449889`, `Msg_Enqueue` 0x8F/0x90 as
`Message::Drought`/`Flooding`); trade::trade calls ensure_pasture on good == Cattle
&& qty >= 0 (`Merchant_Trade` `0x004284CE`). Save VERSION 27 (+34 bytes, body
63_338); docs/stored-fields.json rows 87/88 imported; scenario importer, newgame and
both newgame-diff tables carry them. County +0x234, the crop-loss ledger, has three
writers and no reader in the decompilation [V], so it is not carried. L2.eng 143/144
moved [D] to [V] in docs/formats/eng.md §5. reproduction.rs's "a happy kingdom raises
no messages" relaxed because a new game's weather pass posts weather letters.

Tests the_pasture_sweep_starts_after_the_cursor_and_leaves_it_on_what_it_took,
with_no_fallow_the_sweep_eats_a_grain_field_and_docks_the_crop,
the_blight_sweep_walks_its_own_cursor_over_every_kind_of_field,
buying_cattle_into_a_county_with_no_pasture_converts_a_field_in_cursor_order,
a_drought_parches_one_field_and_posts_group_143, a_flood_floods_one_field_and_posts_group_144,
basic_farming_flattens_the_byte_and_still_ruins_the_field, plus the cursors in the
save round-trip; ablation removes the three paint_tile calls, all seven red.

Tile panel ladder was mapped and not built: `TileInfo_Draw` `0x0041C208` branches on
the plane-1 flags with group 30 words; mountain against woodland needs
(tile.bank & 0x1c) == 4 and CampaignMap carries no bank plane.

---

**C227 — Bankruptcy runs six stages: deserve, desert, disband; supplies reach and unload; start options include the garrison.**

`Wages_PayAll` (`0x004ACBD4`) stages 0–5: Realm_ReleaseMercenaries `0x004AD230` (hire slots), Realm_DesertArmies `0x004AD0E8` (stages 1–4), Realm_DestroyArmies `0x004AD316` (stage 5). Ours ran desertions 0–2 and never destroyed because apply_bankruptcy keyed on realm.bankrupt_stage (next stage); pay wraps it to 0 after mutiny, so two rungs hit empty arms. Re-keyed on BankruptcyAction. A 400-man army over six unpaid seasons was 400/360/324/292/292/292, is now 400/360/324/292/263/gone. Test six_unpaid_seasons_desert_four_times_and_then_disband_every_army (crates/l2-kingdom/tests/campaign/main.rs); ablation re-measured 292/292.

Supply transport: Screen_SendSupplies `0x0041AD5D`, NetAct_SendSupplies `0x00447DB6`, Transport_Spawn `0x004292AF`, Transport_RetargetAll `0x00429418` (phase 3), Transport_Deliver `0x004296B5`. Ours had all but the last; supply::deliver had zero callers, so shipments deducted and stood for ever. `0x004296B5` guards cargo_county == county, troops[0] to grain, troops[2] to herd, Herd_UpdateCrowding, tail FUN_0046F0A9 frees the slot as Army_Destroy does. Wired into units_tick::step_one ahead of attack_county. Tests a_transport_reaching_its_cargo_countys_town_unloads_and_is_gone and a_transport_passing_a_town_that_is_not_its_destination_unloads_nothing (crates/l2-kingdom/src/units_tick/mod.rs); ablation red.

Start options: Game_NewGame `0x00497CED`, Setup_CommitOptions `0x00499DC3`, Game_SetupRealmsAndCounties `0x0049BD99`. Settings::apply_to reproduces 6 of 7 effects (gold 100/500/1000/2500/5000, iron/wood/stone 50 each, armour row plus difficulty×20 to slot 4 for AI, castle, county status, +100 grain to unowned) and 11 of 12 drop-downs; missing the starting garrison from g_startTroops[g_startArmySize] (row 3 = 300 men, row 0 = none), declared by Settings::unhonoured (option 5, L2.eng 102); not built.

---

**C228 — CampaignMap carries its bank plane to distinguish mountain from woodland.**

CampaignMap gained its bank plane in map.rs, imported by the scenario and newgame
paths. Save VERSION 28 (+round-trip test); is_mountain = (bank & 0x1c) == 4.
Body 63,338 to 67,434 bytes; gate census 574 to 579, INVENTORY screens.rs 97 to 102.

Tile information panel's ladder: TileInfo_Draw `0x0041C208` branches on plane-1
flags with L2.eng group 30; 0x01 road 1/23/0x18; 0x04 sea 3/24/0x1D; 0x10 plot
(village 48/49 else ruined 50/51, icon 0x1B); 0x08 rough (mountain 4/25/0x19 by
bank else woodland 5/26/0x1A); fall-through scrubland 0/22/0x17. Map_ResolvePick
`0x0046D5FE` blanks flags for town graphic 0x14 and empty plot. Built as picked_flags,
tile_kind, TILE_LADDER, draw_plain_tile in crates/l2-game/src/screens/info/mod.rs.

Tests a_road_tile_says_road, a_sea_tile_says_sea_and_gets_no_head_room,
a_dwelling_plot_says_village_ruined_village_or_nothing, a_rough_tile_says_mountain_or_woodland_by_its_bank,
an_unflagged_tile_and_a_bare_castle_plot_both_say_scrubland in
crates/l2-game/tests/screens.rs; ablation is_mountain forced false fails
rough-tile test on "Mountain." heading at (0x28, row*16 + 0x40).

Finding: docs/arms.json has no TileInfo_Draw; docs/draws.md and draws-map.md
track no 0x0041C208, so five draw arms tracked only in tests.

---

**C229 — The starting army option raises the starting garrison; all twelve start options honoured.**

`FUN_0049BD99` `0x0049BD99` stages the new game through `Game_SetupRealmsAndCounties` `0x0049BD99`. `g_startArmySize` arm at `0x0049BF9E` ported into `Settings::apply_to`: basket from `g_startTroops` row `0x004DC110`, county population pre-credited so `Levy_DebitPopulation` nets to zero, `Army_Create(realm, county, 0, 0)` through `l2_kingdom::levy::create_army` (levy screen's own path), surcharge undone, first wage refunded. `Levy_ConsumeWeapons` debits still-zero armoury in original because `g_startArmoury` written after `0x0049C15B`, so armoury row restored and garrison free [V]. `Settings::unhonoured` now returns empty, all twelve options honoured.

Test `army_size_raises_the_starting_garrison` (crates/l2-game/tests/newgame/main.rs): England, rows 0 and 3, 0 armies then 2 armies of 300 men {0,0,0,100,100,100,0} on bare road tiles in own counties, population and armoury intact, surcharge 0. Ablation red at 0 against 2. Census crates/l2-game/tests/newgame/main.rs 10 to 11, GATED_TOTAL 579 to 580.

Three remaining lost inputs already carried: County +0x206 stored-fields row County+0x206 imported, written by `Grain_Sow`, field::grain_to_pasture `FUN_0046965A` (field.rs:328) and `County_DestroyField` `0x00469E5B`, read by wheat divisor (land.rs:1003), save VERSION 25. County +0x29C `Industry::last_efficiency` (C218), VERSION 26. Realm +0x2A `peakCounties` imported, `Realm::peak_counties`, read by `County_ChangeOwner` nine-letter ladder, set to 1 at new game as `FUN_0049BD99` does. `Unit_TrampleTile` `0x0046873F` reads whole [V]: each arm writes tile content and frame, `industry[k].disabledSeasons = 3`, `industry[k].efficiency = 0`, four-byte zero at industryRecord + 0x18, `labour[j].wanted = -1 / useful = 0`. Record +0x0C (county +0x29C) never among them, so no ramp reset to carry; exclusion stands.

---

**C230 — The map never rotates, no castle designer exists, prisoners and ransom are not in the original.**

Map rotation: Map_BuildLattice `0x004298C1` builds all four orientations, but Map_RotateCW `0x00429F12`'s only caller is Map_RotateCCW `0x0042A01B`, which has 0 callers in the 2,452 decompiled functions and 0 widget-table references; g_mapRotation `0x00522F7C`'s only other writer is Map_LoadPlanes `0x00467770`, which zeroes it per map load, so its 4 readers always take the rotation-0 branch; Lords2.exe holds no "rotat" string and L2.eng's one is "crop rotation"; ours (tile_to_cell, crates/l2-view/src/campaign/mod.rs:415) builds rotation 0 only [V]; docs/screens.md §1.6 carries it.

Castle designer: Screen_CastleBuild `0x00419789`, Screen_CastleBuildPanel `0x004198AA`, CastleBuild_Select `0x00436B22` and CastleBuild_Confirm `0x00436B59` are a picture-and-stats browser over one integer 0..4; "design" occurs twice in L2.eng and never in Lords2.exe, both in help text; ours (crates/l2-game/src/screens/castle/mod.rs, 25 tests in crates/l2-game/tests/castles/main.rs) reproduces all five buttons, both refusal guards (messages 0x93 and 0x122), the net materials and the CastleN.smk.

Prisoners and ransom: "ransom", "captive", "hostage" have 0 hits in Lords2.exe and L2.eng; "prisoner" has 1, in the winner's ending speech at L2.eng offset 79178; Battle_CheckOutcome `0x00477DFC` names only g_battleLoser and g_battleWinnerOwner; a beaten lord is eliminated by Realm_RecountStrength `0x0049B42B` with group 224 "Defeat!" (194 for an AI); Msg_DrawWindow `0x0047309E`'s 0x0D capture letters, groups 114 to 126, are county capture; docs/battle.md §6.4.

Four docs/battle.md table rows got their closing pipe back after the prose hook cut it; prose-llm.js now keeps it (be4987c).

---

**C231 — Letters, film skips, fire arrows, realm 3 AI, and battle banners.**

Letters: Screen_HandleInput 0x004DDA30 at screen 0x1A tests Widget_Test first, only setting
g_editActive = 1 and Edit_Commit on decline; g_diploLetterDraft (200 bytes, 199 typable)
reseed on each Diplo_OpenCompliment 0x0043618B via Edit_Begin; four opening drafts from
L2.eng group 226 indices 0..3, copied by Options_SetDefaults 0x004AE310 cut at first
byte under 0x20; AI never reads text [V], all readers are drawers (Msg_DrawDiplomacy
0x00475E07, Msg_DrawBeyondLetter 0x00476488) or net fields; seven Diplo_Reply handlers
switch on kind and counters alone; ours per-screen and reseed on each open [I].
Tests a_letter_opens_on_its_default_and_the_first_key_types_over_it,
the_four_letter_kinds_open_on_four_different_drafts,
the_field_holds_two_hundred_characters_and_the_send_keeps_one_less,
the_gift_and_the_two_county_requests_have_no_draft,
a_letter_open_does_not_stop_the_cancel_button in crates/l2-game/tests/diplomacy/main.rs;
ablation 3 red.

Help: Opt_GameHelpContents 0x00434942 is WinHelpA(hwnd, "l2help.hlp", HELP_CONTENTS, 1),
the only WinHelp call; L2help.hlp ships at 2,980,023 bytes (Oct 1996), out of scope;
Menu_HelpHowDoI 0x0043480C and four siblings enqueue category 0x13 message ids 0x123..0x127;
ours now enqueue test the_five_help_topics_put_their_message_on_the_ring; g_helpWindowGeom
0x004D6EB8 unbuilt, row game-help.

Film skips: Smk_Skip 0x0042DF30 only early exit with three callers all reproduced
(0x0042FF10 any key via DAT_004EABB4, left and right releases); missing film-skip-sync-latch
DAT_00553FC8 and film-skip-leave-game Net_LeaveGame 0x004B743B need multiplayer,
film-skip-season-end FUN_0043AD25 unreachable since only top screen stepped; screen 0x44's
two arms dead; census 580 to 581.

Fire arrow: BattleUnit_Order 0x00479E90 clears unit +0x30 on every order, writes
(y*80+x)*8 to targetCell under fifth argument (DAT_0053E874, hovered woodland) for
side-0 unit with missile figure, no enemy under cursor, +0x08 < 5; BattleMan_StateCloseToAttack
0x00484BF9 copies that onto every arrow's +0x44; Missile_Step's first test lights that cell;
state 17 looses on BattleMan_FireMissile's cadence; Missile::fire_arrow became +0x44;
test an_ordered_volley_lights_the_cell_it_was_aimed_at_and_a_figure_in_it_burns; ablation inside.

Realm 3: Ai_ManageCountyFarms 0x0049DD01 dispatches on lord's style byte [1,1,0,9],
lords 1 and 2 go to Ai_FarmStyleGrazing 0x004A42E3 clearing grain every season, realm 3's
lord is 2; ours matched; test two_of_the_four_lords_graze_so_their_realms_never_sow;
differential 932/914, 271 of 279.

Banner: Screen_BattleOutcome 0x00423241 has three arms (g_battleChoiceOwner == 0 short box pair
12/13; g_optAnimations == 0 short box outcome pair; else dim tall box, Ui_DrawInsetRect(0x27,0x48,
0x192,0xC2)), all reproduced; nothing animates, recess is a well for Smacker film
Battle_CheckOutcome 0x00477DFC plays timed by Smk_OnFinished's 5001st frame; gap is ordering
(push film before banner paints), a fix reverted because gating push on draw flag lets picture
decide battle (painting_the_battlefield_with_its_artwork_does_not_change_the_battle red at 620).

---

**C232 — Help window, garrison hand-off, tips right press, Misc_bat blits, standings to the map, siege stop-short, wall damage as a count.**

Wall damage is a count, not a flag: Missile_Step 0x00492C8B gates its class-3 arm on
`elevation != 0 && surface == 4 && frame > 2` and adds the hit to the cell's byte +0;
ours gated on flag 0x20, which no surface-4 cell carries, while
UnitOrder_SiegeAttCatapult 0x0048DB84 aims at surface 4 (Siege_FindCellSurface4
0x00496566) - so every aimed shot counted nothing. Now siege::shot_damages_wall,
surface 4 or 8 above elevation 0; 8 accepted because structure code 8 gives us a
separate surface and no frames ([I]). FLAG_WALL kept: it is Cell_TryEnter 0x00490A44's
byte, read by the mover, orders and the painter, and smash_walls still clears it and
still leaves byte +0 alone, as Wall_Smash 0x0049694F does. Tests
a_shot_counts_on_masonry_by_elevation_and_not_on_the_wall_flag and
a_catapult_raises_the_cell_byte_of_the_wall_it_is_aimed_at; ablating the gate back to
the flag turns the second red (walk cells 0) and leaves the curtain's count standing.

Help window: Msg_DrawWindow's category-0x13 arm built (g_helpWindowGeom 0x004D6EB8, six {x,y,w,h} in 16-pixel cells, groups 291..296; paragraph counts DAT_004D6A8C + group*4; heading Ui_DrawCentred at y+0x16 in g_fontHeading); tests crates/l2-game/tests/messages/help_window.rs; L2help.hlp stays out of scope.

Garrison hand-off on capture: County_ChangeOwner 0x004A72FE has no garrison statement; County_MakeIndependent 0x004AC3C6 ends with FUN_00437535(garrisonUnit, county), the loser keeps the men out on Map_FindFreeTileNear's tile, Army_Destroy when nowhere to stand; ours hands the garrison to leave_castle on both branches, Capture::garrison carries the sortie; tests crates/l2-kingdom/tests/garrison_handoff.rs.

Tips: a right press under a tip drops g_screenId to 0 like the left (Screen_FrameInput's epilogue, g_mouseRightPressed 0x004EABE0); Event::RightPress added; arm 0x0042FF10/minimap-under-a-tip now both edges.

Misc_bat.pl8 on the battlefield: Screen_DrawBattlefield 0x004233F7 frames 0, 1, 2 and shield+6 plates, FUN_00423530 frames 5 and 6; Chrome::draw_misc_bat; the plate counts and banner plates (FUN_004238B8, FUN_004239D5) still undrawn; tests crates/l2-game/tests/battle_picture/column.rs.

Standings: Ui_OkButtonClicked 0x0040E7E4 and the right release write g_screenId = 0, so OK, right release and keyboard close are Transition::Goto(ScreenId::Campaign) (C190's road); arms 0x0042FF10/standings-ok and standings-right.

Siege orders: Order_StopShortOfTarget 0x00497437 keeps range-3 per axis from the unit's own cell (stop_short_of_target, both arms of order_full); Dest_FindReachableNear 0x0048A7D9 cannot move the destination and is ported as such; Formation_SendFigure 0x00489B8D enters state 17 on enemy || targetCell != 0 and leaves it to state 5; Formation_SlotIsUsable 0x0048A672's two siege branches are a ledger row; tests crates/l2-sim/tests/siege/order_pullback.rs. Two content guards (audio determinism, battle_picture) now count missile deaths because missile units halt at range.

Floods and droughts were already built (Weather_UpdateAll 0x00449889, FUN_00469A9C writes 0x17/0x18, FUN_0046942C clears last season's ruin, cursor +0x15B saved at VERSION 27); the ledger row was stale; tests crates/l2-kingdom/tests/fields/blight.rs.

The fought seam verdict (crates/l2-game/tests/seam/battle.rs) is held over eight seeds, the militia holding most (6 of 8 on main), after the side-step branch showed one seed is a coin flip. The side-step branch (FUN_004904EC, Path_DetourTooLong 0x00472227, BattleMen_SwapPlaces 0x0049005F, Fighter::delay) is held unmerged: with it the militia holds 2 of 8.
---

**C233 — Peasant mobs, battlefield plates, the new game's herd and labour, the side-step, adjacency in test worlds, the job panel's dirty marks, capture sound sites.**

Peasant mob crossing a border: FUN_004ABD0F; owned county by happiness, under 10 letter 154 and a County_RaiseRevolt attempt, under 30 letter 155 and unrest 1 from 0, else 156; all Msg_Enqueue category 3; toll on re-read happiness, under 10 floors it, else minus 10 on both; unowned county byte only. crates/l2-kingdom/src/mob.rs, tests mob/tests.rs and mob/tick_tests.rs.

Battlefield plates: FUN_00423530's two Ui_DrawNumberRight men counts at 0x1FA/0x24A, y 0x1A6, width 0x38; FUN_004238B8's banner plates (Misc_bat frame record.frame + troop type, bases 13/24/35 at DAT_004D31F0) and FUN_004239D5's per-banner men; the original draws no selection boxes (Ui_DrawRectOutline 0x00403CF4's only battle caller is Battlefield_DrawBand 0x0041298A, the drag band). Tests crates/l2-game/tests/battle_picture/plates.rs; docs/features.json battlefield-picture is done.

New game herd: Game_SetupRealmsAndCounties FUN_0049BD99 ends each county with County_RecountFields 0x00469B8D and Herd_UpdateCrowding 0x0044D913; ours skipped both, so crowding stayed at County_Reset's 10 and the herd bred 109 against the save's 101. Unowned counties: County_Reset 0x00451150 closes each county with RecountFields, UpdateCrowding, Herd_LabourEstimate, Field_ReclaimEstimate, Labour_Allocate, Ration_Apply at its opening numbers; ported as Kingdom::reset_county_for_new_game (herd 67 as the save). Test a_new_england_opens_staffed_and_forecasting_as_the_originals_turn_one claim 4. Open: milkmaids 342 against 323 (ledger row labour-allocate-again-stale-ceiling: Ration_ApplyAll 0x0044BF04 passes g_seasonPrev and shadows herdEaten into +0x190, which Herd_SeasonTick 0x0044D60D subtracts).

The side-step: FUN_004904EC (two walkers plus or minus 4 over five rounds, guarded by the live Chebyshev under 2), Path_DetourTooLong 0x00472227 (caps 0x14 field, 0x96 siege, times 5, only the human owner gives up), the same-unit wait, Fighter::delay from BattleMan_Step 0x0048F1DD's swap arm, onRoute cleared at the head of the blocked arm, BattleMan_NextPathDir 0x00491A34 one-cell steps. BattleMen_SwapPlaces 0x0049005F swaps in place and the original draws that jump, so the picture test excuses that pair. The fought seam verdict is held over eight seeds (the militia holds 4 of 8 with the branch). Open: the swap arm whole (ledger row swap-places-arm-whole).

Test worlds: l2-testkit worlds.rs chain_neighbours! and isolated_counties!; thirteen shared builders gained adjacency by default; no test flipped.

Job panel dirty marks: Gfx_MarkDirty 0x00452306 is a count plus a union rect, Gfx_Present 0x00452160 blits only when the count is positive; Panel_JobDetail 0x00412B33 marks all before drawing, Panel_JobBlacksmith 0x00413155 marks all last, FUN_00413526 marks the forge's 128 by 128 behind g_jobPanelJob == 8; the bottom clamp tests the width (a kept defect). crates/l2-game/src/screen/dirty.rs; JobScreen::update ticked the forge on every job, now only the blacksmith.

Capture sound sites: Msg_DrawWindow#15 and #16 regraded reproduced in docs/audio.json (the capture letter posts since 8b8227c; test the_narrator_reads_a_capture_over_its_film_and_the_bed_starts_over_after_it). The capture film end to end: tests/movies/triggers/capture.rs.

Mercenary offer voice: no mercenary letter exists; L2.eng group 16 is the raise-army screen's list; the S016 table's only caller is Sidebar_Button 0x0043AE30 hotspot 1, so the offer arriving is silent by design, and a message window up eats the sidebar click. Tests tests/audio_wiring/audio_controls_and_feedback/mercenary_offer_voice.rs.

**C234 — The oracle check, the exit box, the AI's turn, the battlefield's terrain, the pose machine, skirmish setup, faces and pointers.**

The oracle check (docs/agents.md *The oracle check*, .claude/agents/oracle-check.md): every behaviour delivery is read against the decompilation before it merges. Its first runs found 5, then 7, then 5, then 4 mismatches on the pose machine and 13, 6, 4 on the skirmish setup, every one with a green suite — a passing suite says our code agrees with our tests, not with the original. The prose hook is Markdown-only since 291c333f: it had been cutting clauses out of cited Rust comments.

The exit box (94a40793): App_WndProc 0x004B29BE's VK_ESCAPE arm calls Menu_Quit 0x004343F8 in game, which is Ui_OpenConfirm(0) 0x0040E6F2 — screen 0x1E, L2.eng group 10 prompt 0. crates/l2-game/src/screens/confirm.rs; Escape, File > Quit and File > New Game all raise it. Arms file-quit, file-new-game and escape-quits-outside-the-game (its in-game half).

The AI's turn (78cda6d6): Turn_Tick's phase-4 arm is `AI_RunTurnStep(); if (Turn_AllRealmsDone()) Turn_AdvancePhase();` every frame, so AI realms act alongside the human from the first frame of phase 4. Ours ran them inside End Turn from the first playable build (c026a579, 2026-09-07); now turn::tick_ai_frame on idle map frames. Seven message fixtures re-seated — landless realms posted obituaries once the AI moved earlier.

Field battle terrain (b2025ad4): Battlefield_BuildRandom 0x0047AAA3 reads one 80x80 frame of batfield.pl8 — 48 frames, a shuffled playlist at 0x0057CAE0 walked one per battle and net-synced; ours picks from the seed (ledger row battlefield-playlist) — through the translation table of docs/battle.md 3.0. It never writes elevation, and no shipped field carries a wood: two corrections to docs/battle.md 3 and 17.5. The painter already drew byte +3.

The pose machine (4f7d5be6 and its parents): Motion::Shooting with Anim_DrawBowA2 0x0048804A's two 0x50-byte curves g_drawBowArcher 0x004D9AC8 and g_drawBowCrossbow 0x004D9B18; Anim_WalkA2 0x00486D83; Anim_StrikeA2 0x00486249, the cycle for the attacker only, the defender standing 11/9/7/9; Anim_StandA2 0x004872AE, pose index & 7, the fidget the only writer of +0x0B; Anim_DyingA2 0x00487908 from dirc; FUN_00488793 and FUN_00488436 for siege engines. The walk and strike bands had been drawn swapped; the wraps at 0x17, 0x27 and 0x2F are clamps, not wraps; the melee drop is a [D].

Skirmish setup (4b0a34ff): page 12 out of the widget table 0x004DCF68 and page 13's file box with its scroll base DAT_004EA1A0; Skirmish_FillArmies 0x0042BF46 (g_troopStrengthWeight is eleven wide); Go FUN_0043D5B7 through FUN_0042B9C4's field by category; the castle level **is the row**, Battlefield_BuildCastle(DAT_0056D590), and DAT_004D4B18 is 1 at rows 5, 6 and 9 to 13; Back FUN_0043D649 to page 1. Ten arms in docs/arms.json, screen 0x1F, group front-end — and the exe cut them in half: the kind byte at +0x0F says the scroll arrows, the seesaw, the categories, the side swap and the file field are kind 2, left-press-held, and ours answer the down edge and not the 320 ms pulse, so five are reproduced and five are missing. Nothing in the engine answers Kind::Held yet.

Faces and pointers: the peasants' letter (03a0f25c) blits Faces.pl8 frame 0x11 under population 0xF0 and 0x10 above it (Msg_DrawWindow category 0x02); the ending letter (45ef1171) blits the sender's face, g_messageFrom 0x00553EE0, and Victory posts from realm 0. The seven RT_GROUP_CURSOR resources of Lords2.exe are read at run time and scaled with the canvas (App_InitWindow 0x004B2258).

**C235 — A besieging army imported with no engines ordered stormed the castle three seasons early.**

`l2_scenario`'s `read_unit` wrote `engines: Default::default(), siege_seasons_left: 0`, because `l2_formats::save::Unit` stopped short of `+0x182`. `Siege_BuildTick` (`0x004A8507`) skips any record with `ordered == 0`, so an army with no records has nothing remaining and reports ready on its first tick; phase 2 then ran `Siege_LaunchAssault`, whose gate is `level < 3 || engines > 0`, and county 4 is a palisade (`castleType` 1, level 0). Realm 1's 43 men stormed it bare-handed against a 149-man garrison the original leaves standing for three more turns. `l2_kingdom::siege::build_tick`'s own doc comment already said an army with no engines ordered returns true on its first tick; the two sentences were never put side by side.

Imported: the three build records at unit `+0x182 + e*6` (three `i16`: ordered, percent, work done) as `l2_formats::save::SiegeEngine`, and `+0x19C` `siegeSeasonsLeft`, which `l2-formats` already read and the importer dropped. `docs/armies.md` §4; the ladder is asserted against the four fixtures in `crates/l2-kingdom/tests/siege/main.rs`.

`crates/l2-game/tests/differential.rs`: 914 → 927 of 932 agree, 271 → 278 of the 279 fields the original's End Turn moved. Both siege pairs' `realm.strength`, `realm.score` and `realm.wages` rows went and none arrived; siege 12->13 is clean but for the unsimulated `global.ai_lords`. Ablated by measurement in both directions on one tree.

**C236 — C81 said a unit at the ditch walks to "a dry slot beside it". It walks onto the moat.**

`Formation_FindNearbySlot` (`0x0048A38E`, `00480000.c:4077-4081`) opens on
`if (surface == 2) { g_formationOriginX = targX; g_formationOriginY = targY; return 1; }` —
a short-circuit ahead of the catapult arm at `:4082` and ahead of the ring search, and the
one arm C81 never read. `Formation_RectIsClear` (`0x00489F9D`, `:3974`) does reject the
rectangle for `surface == 2`, which is the half C81 has right; what follows is not a search
for dry ground but the target cell handed straight back. `Formation_AssignSearchedSlots`
(`0x00489798`, `:3758`) calls it once per figure and the claim list at `:4118-4121` is only
written on the loop path, so **every figure of the unit is sent to the same moat cell**, and
`BattleMan_Step`'s state-9 arm latches the cell it is already standing at rather than one it
was stopped by.

C81's three findings stand — the flag is `DAT_00553FE4` off the *unit's* destination, the
handler's tail retargets, the reform gate exists. Only its account of where the figures walk
is corrected, in `crates/l2-sim/src/runner/orders.rs`.

---

**C237 — C221's mid-battle save refusal is reversed: the original's block table already carries the battle, and now so does ours.**

C221 refused the save because encoding `LiveBattle` was priced at 196 fields over 16 structs. The price stands; the reason to pay it is that `Save_Write` (`0x004ADE93`) does not serialise anything either — it walks `{u32 address, u32 length}` records at `0x004DE960` and writes live memory, and four of the 225 blocks **are** the battle: `g_battlefield` (`0x005440E0`, 51,200 = 80x80x8, block 1), `g_battleMen` (`0x00554480`, 34,992 = 81 x 0x1B0, block 7), the missiles (`0x0057A100`, 7,676 = 101 x 0x4C, block 8) and `g_battleUnits` (`0x00566520`, 4,212 = 81 x 0x34, block 9). **[V]** — all four are all-zero in `battle-before.sav`, saved on the map, and non-zero in `noorders-start.sav` and `fought-start.sav`, saved with the battle screen open; so are `g_battleArmyA` / `g_battleArmyB` (blocks 33 and 34, `0x00568210` / `0x00568218`). A refusal was our format's, not the game's.

Ours: `impl Encode`/`Decode` beside each record it belongs to — `l2-sim`'s `terrain/save.rs`, `unit/save.rs`, `ai/save.rs`, `missile/save.rs`, `siege/save.rs`, `runner/save.rs`, `save.rs` and `cue.rs`, and `l2-game`'s `save/battle.rs` — so `crates/l2-testkit/tests/encoding` checks every field of all of them; ablating `Fighter::polar` out of the encoder turns it red. Three fields are excused: `BattleRunner::positions` and `::blocked` are re-derived on load from `fighters` and `field.cells[c].impassable()`, which `sync_positions` and `rebuild_blocked` are the only writers of, and `Ai::last_action` is a trace nothing branches on. Save version 6 -> 7.

Landing: `Transition::Resume(ScreenId)` — go to the screen, and put it where the asking screen stood if the stack has not got it. `Transition::Goto` clears the stack, which would leave the campaign map nowhere to return to when the battle ends. The original restores `g_battlePhase` (`0x0057C8FC`) from block **14** and not `g_screenId` (`0x004EAC50`), which is in no block: it knows a battle is running, not which screen was open, so the stack rule is `[D]`. **Corrected on the oracle check:** this cited block 73, `0x00569584`, which is `g_turnPhase`.

**Amended by #453 and #456.** [D] Placing the battlefield by the asking screen left a load from the title menu, or from inside a skirmish, with no map, and a skirmish loaded from a campaign with the map under it. `Transition::Resume` takes a `Landing` (`Map`, `Battle`, `Skirmish`) read from the save. `Machine::land` leaves the save's screens in place of the old game's: the map, the battlefield over the map, or, for a skirmish, the battlefield alone.

Two more `[D]`, both outside the table, both found by the same check. `g_aiStrengthAdvantage` (`0x004EEA98`) and `g_aiAdvantageTimer` (`0x004D9C70`) are stored by us and by nothing in `Save_Write`: the original recomputes both within 101 frames (`Battle_UpdateStrengthAdvantage` `0x0047FC01`), and a load that waited would run up to 101 frames of handlers off a zeroed advantage — which the round-trip test catches as a split digest. `crates/l2-sim/src/ai/save.rs`'s header first put that global at `0x0053E984` block 63, which is the unit a player's orders go to (`Battle_FormationKey` `0x0043C77A`). The occupancy grid is the third: the original's cell record is eight bytes (`g_battlefield`) and carries no figure index, so `NO_OCCUPANT` and its length check are this format's.

**C238 — Full screen by default, a window by Alt+Enter; settings saved on change; the install found without an argument.**

`Display_Init` (`0x0042E5C0`) forces `g_optFullScreen` (`0x0053F228`) to 1 on any desktop that is not 8bpp, and `Opt_ToggleFullScreen` (`0x00434B10`) then refuses with message `0x104`: on every modern desktop the original is full screen and cannot leave it. Ours starts borderless full screen (`Prefs::full_screen`, `FullScreen=` in `prefs.ini`, default 1), the Display panel's row kept the original's refusal (until C283, which makes it switch), and **Alt+Enter toggling a window is ours `[D]`** (`docs/arms.json` `ours/windowed-toggle`), kept because a window is how a desktop player shares the screen with anything else. F5's snap acts only in the window.

`Options_Save` (`0x004AE15F`) runs once, after the message loop (`0x0040EBFE`), so a crash loses the session's settings. Ours writes `prefs.ini` whenever the block differs from what was last written `[D]`; the panic hook writes `crash-<UTC>.log` beside the saves and shows a box (`src/crash.rs`, `src/launch.rs`).

The original runs from its own folder and looks for nothing (`Ini_ReadConfig` `0x0040ECC4` reads sierra.ini for the CD drive and hardware keys, never an install path). Ours is a separate program, so it looks: the argument (an error if it is not an install), `LORDS2_DIR`, `InstallDir=` in `prefs.ini`, its own folder and the one above, GOG's registry key `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\1207663263` `path` `[V]` on the developer's machine, then common folders `[I]` (GOG, Galaxy, Steam, `C:\SIERRA\LORDS2`), then a folder picker. A folder counts if it holds `L2_maps.dat` and `Lords2.exe` or `L2.eng`. The one found is remembered.

**C239 — Save formats are frozen within a release; a save of another format says so.**
Both layers carry a format version (`l2_game::save::VERSION`, the world's `l2_kingdom::save::VERSION`) and refuse any other with `UnsupportedVersion { found, supported }`. The policy: within a release neither format changes. A release that changes one bumps its `VERSION`, and keeps a reader for the previous release's version only when the change is a pure addition with defaults; then `MIN_READABLE` (beside each `VERSION`) is lowered to that version and a fixture of it must load (`every_fixture_either_loads_or_is_refused_on_its_version`). Otherwise `MIN_READABLE` equals `VERSION`. Between releases, on `main`, versions move freely and old saves are refused.
> **Amended (#214):** on `main` too, a bump keeps the previous version readable, or says it
> cannot in its PR title and goes to the maintainer first (`docs/agents.md` *A save format bump*).
> **Amended (#326):** the default is reversed. Every build reads the last release's formats and
> upgrades them on load; `MIN_READABLE` is never above the `VERSION` in the last `v*` tag.
> Refusing the last release's format needs the maintainer's OK before the merge.

The refusal is `[D]` ours on screen: *"This save was made by an older (or newer) build of the game (save format N; this build reads M)."*, drawn in the save box's failure line under its latch (`SaveLoad_Tick` `0x004AD9F0` :5791-5794) on both the front-end and the in-game box, and held until the name is edited. No `L2.eng` string says this; 40/4 *"File error. Operation canceled."* stays for every other failure, and an in-game failure that is not a version still closes the box as the original's does (:5746). The original's `.sav` is an unversioned memory dump and has no equivalent to cite.

---

**C240 — a dropped network seat halts the session; the survivor's save goes on with the AI in that realm.**

A closed connection or sixty seconds of silence (`net::TIMEOUT`, `[I]` ours) halts lockstep for everyone. An in-session AI takeover was rejected: every survivor would have to agree on the tick the seat stopped, which needs a consensus round the protocol does not have. Instead `Live::report` (`net/live.rs` `hand_to_ai`) clears `is_human` on the absent seats' realms and units in the frozen world and names the leaver; `ai::steps` skips `is_human` realms, so a save of that world, which loads with `multiplayer` false, is played on by the AI. `net_game` `live_drop`. Netcode is ours, not the oracle's (`docs/netcode.md` section 8).
> **Superseded by C260:** a joiner that leaves is handed to the computer at one tick and the
> others play on; a dropped joiner is waited for; only a seat that loses its host still stops.

**C241 — *Start game help* opens our own help window, not Windows'.**

`Opt_GameHelpContents` (`0x00434942`, Help options row 3) is one call, `WinHelpA(hwnd, "l2help.hlp", HELP_CONTENTS, 1)`: the viewer is Windows', and `winhlp32` has not shipped since Vista. Ours reads `L2help.hlp` itself (`l2-formats/src/hlp.rs`: text, the 0xE2/0xE3 hotspots, `|CONTEXT`; `[V]` 168 of 168 context offsets land on a topic header) and shows a topic in the game's window, body font and the save box's scroll arrows (System.pl8 35/37), with OK and a Back labelled `L2.eng` 11/9. All of it is `[D]`: no function of the binary draws a help viewer. Scrolling is by the arrows only, as nothing in the original scrolls by wheel or key. A popup hotspot (0xE2) opens its topic like a jump; fonts and the 41 bitmaps are not drawn. The DOS release has no `L2help.hlp`, and the screen closes at once. `g_screenId` stays `0x31` under WinHelp, so tooltips and the tip view read `ScreenId::Help` as `0x31` `[I]`.

**C242 — The developer screen index opens on Ctrl+D, not I.**

The index (`screens/index.rs`) is ours, not the original's: `App_WndProc` (`0x004B29BE`) routes no key to it. On the front end it was on `I`, which took a letter from the page-4 name field (`Screen_HandleInput` raises `g_editActive` `0x005AEB78` there). Ctrl+D types no letter, so the name field loses none; that the original binds nothing to it on the front end is `[I]`, not read. `[D]`, a developer aid; arm `ours/setup-key-index`.

**C244 — a letter's text travels inside its command.**

`GameCommand::SendLetter` (tag 31) carries the addressee, kind, gold, county and the text; every peer stores the text in `MessageQueue.letters[from]` and only the addressee's ring takes the category-`0x0C` record. This is the original's net command `0x49` (`NetCmd_ReadDiploLetter` `0x00445960`) in our lockstep stream: `docs/netcode.md` §5 *A letter between seats*. The queue is per seat and outside the digest. `[D]` the length prefix: the original sends a fixed 0xCA bytes.

**C243 — in battle, a stalled network game says so.**

`FUN_0042476B` (`0x0042476B`, 00420000.c:1396) draws its wait glyph only when `g_battlePhase == 0`, and nothing in a battle. Ours draws a "WAITING FOR THE OTHER PLAYERS..." box there `[D]`: a battle frozen with no sign reads as a hang. `L2.eng` has no group for it (`net/status.rs`).

**C245 — in a network game, the world changes only through commands; Load is refused.**

Presentation code (screens, the frame driver, the letter ring, sound, the app shell) may not change hashed state (`net::sim::encode_state`, `encode_progress`) except by `GameCommand`. Three exceptions were one peer's alone: Load swapped the whole world (`screens/saveload/screen/methods.rs`), so in a network game it is refused with *"A network game cannot load a save. Saving is allowed; resuming one is not, yet."* `[D]`, no `L2.eng` string; saving stays per seat and resuming a network game is out of scope. Correction (#449): C257 made saving the host's alone, C263 resumes a network game from the lobby, and the refusal now says so (`NETWORK_LINES`). F4's `add_hits` (`App_WndProc` `0x004B29BE` `case 0x73`) is off under `net.lockstep`. A skirmish's `battle.take()` is local by construction (`setup/`) and `debug_assert`s so. `command/purity_tests.rs` scans for mutation patterns; each allowed hit names its file, pattern and the gate that must stand beside it. Single player is unchanged.

**C246 — our event trace lives in `l2-net` behind a `trace` feature that only tests turn on.**

The differ (row trace-harness) needs our game to emit what `native/l2-trace` records from the original: sound, screen, message, phase, ai, order, rand, draw, text, film, each under the original's address and `docs/symbols.md` name. `l2-kingdom` and `l2-sim` may not gain dependencies and `l2-net` is already a zero-dependency dependency of both, so the sink is `l2_net::trace` (a thread-local `Vec<Record>`) and the sites use `l2_net::trace!`, `trace_changed!` and `trace_do!`, which expand to nothing, arguments unevaluated, without the feature. A new `l2-trace` crate was the alternative: one more manifest line in every emitting crate for the same result. `l2-view` names `l2-net` directly for the draw events; it was already below it through `l2-sim`. Only `l2-game`'s `[dev-dependencies]` enables `l2-net/trace`, and resolver 2 keeps dev-dependency features out of `cargo build --release`: the release `l2-game.exe` built from this change and from its parent is the same size, every PE section is the same size, and neither holds any trace string (`Pl8_DrawFrame`, `Msg_Enqueue`, `"caller"`, …). The bytes are not identical: `L2_BUILD_ID` stamps the commit, and `[I]` the rest is layout moved by crate hashes (`l2-view`'s manifest and `Cargo.lock` changed). The record and scenario formats are `tools/oracle/scenarios/FORMAT.md`; the runner is `crates/l2-game/tests/trace`. `order` and `rand` carry no address: an order is a direct call in the original, and `Pcg32` is not `Rand_Advance` (`docs/netcode.md` D-3a).

**C248 — `Ui_DrawNumberRight` never draws its suffix; C140 part Three was wrong.**

`Ui_DrawNumberRight` (`0x004030C6`, 00400000.c:1500-1509) finds the string end with a `do … while (*p != 0)` that leaves its index one past the NUL, and writes the suffix there. `Ui_NumberToBuffer` (`0x004022BD`) zeroes the buffer first, so `FUN_004025D7` measures and draws `lead + digits` only [V]. The drop is inside the callee, so it holds for all twenty call sites C140 lists. Our `number_centred` and `body_number_centred` drop the suffix; herd, grain, siege seasons, turn timer, ratings and court numbers move two pixels right (pixel diff: side panel 515 → 0 px). C140's ration-panel measurement stands (its suffixes are NULs); its *Armies Eat* paragraph is about `Ui_DrawNumber` and is not judged here. Record: `docs/oracle-checks/pixel-fixes.json`.

**C247 — the turn runs in the original's order; phase 4 is where the game waits.**

`Turn_Tick` (`0x0049A010`) [V]: phase 7 runs `Season_Advance` (secession included) and wraps
to 1 with `Turn_BeginPlayersTurn` (`0x0049B6D3`, every realm's `aiStep = 0`, the human's too);
phases 1-3 (neutral taxes and fields, sieges, transports) then run on the map, and phase 4 waits
while `AI_RunTurnStep` (`0x0049A581`) steps one realm a tick. Supersedes the inversion note
under C-menu-bar-shields ("ours parks … at phase 1"). Consequences, each a test changed on purpose:
headless `turn::end_turn` goes phase 4 to phase 4 and its outcome keeps the phase 1-3 battles;
`end_turn_to_autosave` is the old stopping point and the like-for-like against frame-stepped
turns; a realm can hold two contiguity blocks during the person's turn (a phase-2 capture after
the season's secession pass), so the long-game census measures blocks at the autosave. The map
takes input in phases 1-3, and End Turn pressed then is kept until phase 4 [I: `Turn_End`'s 999
survives, the reset having run at the wrap]. Units_Tick contacts in phases 1-3 still ask to combine.

**C249 — `DAT_00553018` is not the F12 override; the input gate
never shuts in single player.** Corrects C207's reading ("`DAT_00553018` the F12 override
whose one setter is `App_WndProc`'s `VK_F12` arm") and `docs/screens-county.md`'s.

[V] from the decompilation: `App_WinMain` (`0x0040E9AB`, `00400000.c:8248`) writes
`DAT_00553018 = 1` on its "Game fully setup" path, before any game mode is chosen;
`Turn_Tick`'s phase-4 restart writes 1 again (`00490000.c:4806`); the only clear outside
F12-on-screen-9-at-far-zoom (`004b0000.c:2055`) is `Turn_AllRealmsDone`'s network arm
(`00490000.c:5337`), beside `DAT_00553FC8 = 1`. So `DAT_00553FC8 == 0 && (DAT_0055403C == 0 ||
DAT_00553018 != 0)` — `Screen_FrameInput` `0x0042FF10` (`00420000.c:6795`), `Map_Click` (:7669),
`Labour_SplitSliderDrag` and the twenty-seven force-close sites — is always open in single
player: End Turn closes no panel, and the map takes clicks while the turn runs.

Ours: `TurnClock::force_close(multiplayer)` and `turn::map_input_shut` hold in a network game
only, where the old latch stays [D] netcode (`docs/netcode.md`; not an oracle question).
Tests: `a_single_player_map_takes_orders_and_keeps_panels_while_the_turn_is_running`,
`a_single_player_release_after_end_turn_clears_the_latch`; the two old refusals now run
with `multiplayer` set.

**C252 — The host opens its own port: NAT-PMP, then UPnP, std-only, best effort.**
`docs/netcode.md` §7 requirement 5 ("two people on ordinary home connections") was blocked
on NAT with the honest status "unknown". The cheapest half that needs no server is the host
asking its router: `crates/l2-net/src/nat/` (RFC 6886 first, UPnP IGD 1.0 `WANIPConnection`
second), run off the loop by `Driver::host`, with the lobby naming the public address or
the router's refusal. [V] live once against this house's router: NAT-PMP mapped TCP 4712 in
0.2 s and closed it. Not done, and said so: relay and invite code stay in
`lobby-modern-ux-idea`; CGNAT and routers with both protocols off still need a hand-forwarded
port. Tests: `l2-net/tests/nat.rs` (fake gateways on loopback), `net_game`
`a_host_is_told_what_its_router_did_with_the_port`.

**C253 — `--host [port]` and `--join <addr>` open the lobby from the command line; `--players n`
plays the lobby's buttons.** Ours. A host with `--players 2` presses Start when two seats are
ready; a joiner with `--players` presses Ready at once. Two instances on one machine reached
Winter 1268 together from a shell, which is how a two-machine game gets rehearsed and how a
desktop shortcut can carry a friend straight to a host. Found on the way: the lobby page never
marked itself dirty when the roster or the router's answer changed, so a host launched this way
sat on the idle page while listening; `pump_net` now compares what the page shows before and
after `net::service`. Tests: `net_game` `players_n_readies_a_joiner_and_starts_the_host_at_n_seats`.

**C254 — A join code instead of an address: `l2-relay`, a std-only TCP relay, and the
lobby's `Join code: ABCDEF`.** Ours; the original had DirectPlay's lobby and it is dead
(`docs/netcode.md` Appendix A). C252 left the two cases a host cannot fix alone: CGNAT, and a
router with NAT-PMP and UPnP both off. The cheapest server that closes them is a relay that
knows nothing: `crates/l2-relay` (protocol v1 in `docs/netcode.md` §7 *Join codes and the
relay*) issues a six-symbol code to a host's control connection, tells the host when a joiner
names it, pairs the host's `ACCEPT` with the waiting joiner and copies bytes until either side
closes. Zero crates.io dependencies, every file under 300 lines, one binary, a Dockerfile and a
systemd unit under `tools/relay/`. On the game's side `TcpTransport::add` grows the host's
transport by an already-connected stream, numbered and reported like an accepted one, so the
lobby, the roster and the lockstep session never learn the peer came through a relay; a joiner
whose typed text is six symbols of the alphabet (`l2_relay::as_code`) goes `JOIN 1 <code>` and
then `TcpTransport::adopt` exactly as the address path does. The relay address is `--relay`,
then `LORDS2_RELAY`, then `l2_game::net::DEFAULT_RELAY`, which stays `""` until one is deployed;
with none configured nothing changes, and a code typed anyway is told to type an address.
Considered: iroh and libp2p give real hole punching and public relays, but each is a large
dependency tree in front of a transport that is five hundred lines of `std::net`
(`docs/netcode.md` §7 requirement 2); OpenTTD's Game Coordinator is the model (invite code,
STUN, relay) and the relay is its half we can run for nothing. A direct connection first,
using the C252 port mapping and falling back to the relay, is the follow-up. What the relay
sees is what §8 always said a stranger on the path sees: the game's bytes, unencrypted, and
it logs none of them. Tests: `l2-relay/tests/relay.rs` (ten, against an in-process relay on
127.0.0.1: code, wrong code, pairing both ways through a 64 KiB pipe, close propagation, the
10 s answer timeout, the dead code, the 64-byte line, PING/PONG and the silence drop, the
alphabet), `l2-net` `an_added_stream_is_a_peer_like_an_accepted_one`, `net_game` `relay`
(host gets a code, joiner by code reaches Start with it; no relay configured; a wrong code;
a relay that is down leaves the host hosting by address; the code line is the host's and
comes first).
*2026-12-01, #62:* the order is now `--relay`, `LORDS2_RELAY`, `relay=` in `network.ini`
beside the exe (the setup's opt-out, for SignPath's privacy rule), then `DEFAULT_RELAY`, which
is set. The first source present wins and empty means none; before, an empty value fell
through, so `--relay ""` reached the default.

**C255 — The lobby is three pages: an entry page, a join page with a six-symbol code box,
and a room.** Ours; no `L2.eng` group covers a lobby (`docs/formats/eng.md` §5: the original's
pages 8 and 11 ran DirectPlay's own dialogs, Appendix A of `docs/netcode.md`), so every word
on the three pages is ours except the entry page's heading, group 11 index 3 *"Multiple
players"*. The owner's words on the one-page lobby of C253/C254: *"This interface is not great.
It's very debug open source interface. Like you have to guess where to click. 'Start' is
nonsense for hosting / joining. I asked you to rebuild this with modern sensibilities."* The
flow is the one Jackbox, Among Us and Stardew co-op share. *Multiple players* now pushes
`ScreenId::Lobby` on its **entry page**: two large buttons, *Host a game* and *Join a game*,
and *Back*. *Host a game* replaces it with `SetupScreen::new(SetupPage::Shield)`, which is the
host path by construction (page 4, the map and options pages, their strings untouched; *Start*
on page 7 sends `Request::Host` and pushes the room); its Back and Escape return to the entry
page, not page 1. *Join a game* is one page, one thing: six recessed cells focused from the
start, `l2_relay::ALPHABET` only, upper-cased as typed (`JoinPage::type_event`), a *Join*
button that Enter also presses, a small *use an address instead* link that swaps the cells
for the C253 `host:port` plate, and under them one sentence: *Connecting...*, the
`Phase::Failed` text as the driver wrote it, or nothing. The joiner's name and shield sit on
the join page (*Playing as*, page 4's plate and shield frame, click to retype or cycle) because
`l2_net::Lobby` takes them only in `join`/`with_shield`; a rename after the join would need a
protocol message, not written. The **room** shows the code in the heading font under *Tell
your friends this code* when `Link::code` is `Some`, the C252/C254 sentences (`room::reach_text`,
unchanged wording) under it, a roster row per seat (the shield's own field colour from
`Panels2.pl8`, the name, *(you)*, *host*, a green tick or *not ready yet*), and two buttons:
the host's *Start game*, greyed with *Waiting for <name>* until every other seat is ready;
the joiner's *I'm ready* / *Not ready*; *Leave*. Enter presses the selected button (the main
one until Up/Down moves), Escape is Back or Leave, typing goes to the page's field without a
click. The hand pointer was not added: `Machine::pointer` is one lookup in `g_cursorByScreen`
by screen byte and has no per-rectangle hover outside a battle. Files:
`crates/l2-game/src/screens/lobby/{mod,item,entry,join,room,draw}.rs`, each under 300 lines.
Tests: `net_game` `lobby_room` (entry page's three items and Host's transition; the box
upper-cases and refuses `0 O 1 I !`; Enter sends `Request::Join` with the code and sets the
identity from `prefs.kept.player_name`; the address swap and Back's `Request::Leave`; *Start
game* greyed with *Waiting for John* until John is ready; the joiner's toggle; the code line;
a `--join` already on the link; the shield cycle), `lobby_ux` and `relay` kept on the C252/C254
sentences. Three `newgame` tests that used *Multiple players* as a shortcut to page 4 now go
through page 2's custom game.

**C256 — A checksum divergence resyncs from the host; it no longer ends the game.** The
owner's call, reversing `docs/netcode.md` §6's old *"Halt. Do not try to resynchronise"*:
ending a multiplayer game on a desync is unacceptable. Lockstep stays. On a mismatch every
seat that sees it writes its desync dump and replay first (the evidence, unchanged), the host
broadcasts `Message::ResyncAt(R)` with `R` the last tick it has sealed, every seat runs to `R`
and holds (`Advance::Resyncing`), and the host sends `Message::Resync` with its world after
`R` and that world's digest. The world is `net::resync::encode`: `save::encode` plus what a
save leaves out (`TurnProgress` through the new `turn::sync` codec, the whole `TurnClock`
but `gate_shut`, `ai_granted`, the seats, `battle_county`, `move_cost`, the malformed count).
A joiner takes the digest's fields (`resync::adopt`), keeps its C210 per-seat view (a live
battle's camera, selection, groups, outbox), and `Session::resynced` checks the digest it now
computes against the host's. Claims at or before `R` are ignored, so a seat's stale acks do
not reopen it. The player reads *"Resynced with the host."* (the host: *"Resynced the other
players."*) for three seconds, drawn without blocking. No cap: the barrier keeps one resync
in flight, and a world that keeps diverging costs a state message per round trip, not the
game. Leave and timeout (C240) and protocol errors still halt; `HaltReason::Desync` is gone
and `PROTOCOL_VERSION` is 3. The original's equivalent is `Sync_Rollback` (`0x0043F5C5`) and
`Sync_ResendState` (`0x0043F939`, 80,000 bytes from the master machine); it rolled back and
retried before resending, we resend at once and never roll back. Networking is the one area
where the original is not the authority.
**Found on the way, measured:** `Campaign::move_cost` (`g_moveCost`, B108) is neither saved
nor hashed (`[D]` in `l2-kingdom`), yet the units tick and the movers read it. A first resync
that carried only the save agreed on the digest at `R` and diverged again at tick 3,155. The
payload carries it now, and the map test runs 3,600 ticks past its resync to hold that (its
ablation fails the test). `battle_county`, the other unsaved, unhashed process value, is
carried too; its only reader is the skirmish set-up, and no test fails without it. Whether
`move_cost` belongs in the digest (C39's rule: a field a simulation read depends on is in) is
left open; it is rebuilt by `Move_BuildCostMap` from the map on every peer alike, so two seats
that never resynced cannot disagree about it [I].
**Weighed and rejected: host-authoritative state sync** (the host simulates, the others
draw what it sends). StarCraft II and Age of Empires are lockstep, and our scale (a kingdom
turn, a battle at 10 Hz) is theirs. The case for state sync is a digest that silently misses
fields; C39 and its `l2-sim` twin now derive the coverage from the struct definitions, so a
hole like C30 is a test failure, not a desync found in play. What would reopen it: dumps from
real games repeatedly naming nondeterminism we cannot stamp out.
Tests: `net_game` `an_rng_slip_on_the_map_is_dumped_then_resynced_from_the_host` and
`an_rng_slip_in_a_live_battle_is_resynced_and_the_battle_goes_on` (a draw from one seat's
world stream outside any tick; both seats dump, the dumps name `rng` alone, one resync, no
halt, every later tick agrees); `l2-net` `a_divergence_is_resynced_from_the_authority_and_play_goes_on`;
`turn` `a_turn_in_flight_round_trips_every_field`; `status`
`a_resync_notice_is_drawn_without_the_stopped_box`. The old halt tests now assert the
divergence is recorded and nothing halts.

**C257 — A network game's saves are the host's; the in-game menu fits a network game.**
Phase A of row `mp-host-saves` (the owner's spec, agreed 2026-10-12; narrowed the same day:
resuming in the lobby, seating by install, reassignment, rules in the room and the reconnect
pause are deferred). Networking is the one area where the original is not the authority
(`docs/netcode.md`, §6 *What the original did*).
**What the original did, verified from the decompilation:** every seat saved and loaded.
`Menu_SaveGame` (`0x00433F49`) and `Menu_LoadGame` (`0x00433E93`) glob `.sva` on the master and
`.svb` on a client; `SaveLoad_Tick` (`0x004AD9F0`) turns a save into net command `0x17`
(`NetCmd_WriteSaveGame` `0x00442D00`: deferred action 3, `Save_Write` on every peer at one tick)
and a load into `0x18`; the front end's resume is `0x1D` (`NetCmd_Read_1D` `0x00443143`), each
peer reading its own copy by name, then `Net_WaitForPreload` (`0x004ADCF6`).
`Save_RotateAndWrite` (`0x0049A453`) autosaves on every seat. Quit's yes is `Net_LeaveGameChecked`
then setup page 1 on the old Sierra service only (`DAT_00568464`); over DirectPlay it quits (`FUN_0043441C`).
**Ours.** (1) Save is in the host's File menu only, and the save box refuses a joiner (`[D]`).
(2) The host autosaves every season: `net::frame` encodes the world at the tick the season ends
when `net.hosting` (`Game::season_save`), and the app writes it between ticks
(`net::end_session` → `saves::write_season`, names `saves::NET_AUTOSAVES`, apart from single
player's as the original's `.sva` triple is). The map fade's autosave writes nothing under
lockstep. A host-local write is enough: every seat's world at a tick is the same world (the
digest checks it every tick), so one copy needs no agreement round, and the season's tick is a
clean boundary (no turn in flight). A joiner holds no copy. (3) The save records realm →
install (`Game::owners`, save `VERSION` 11); each install makes a 16-byte id once and keeps it
in `prefs.ini` (`net::InstallId`). Data only: the id is not on the wire, so a save names the
host's realm alone; a network save loaded by one player gives every other human realm to the
computer. (4) In game: no New Game, no Load; Quit is *Leave game* for a joiner and *End game for
all* for the host (the menu plate is the original's 192 px; the box says who it ends for), one
box on `ExitConfirm_Draw`'s geometry (`0x00414790`, whose group 48 no caller reaches; its layout is now C345); the
host's offers *Save, then end the game*. Its yes is `Live::leave`, the existing API, and the
title page: the other seat stops as C240 says. Escape in a network game opens the same box.
Advanced farming no longer changes in game under lockstep: the host chose it in setup.
**Not done, and what it needs:** a joiner's leave still halts the host (C240) rather than
playing on with the computer in that realm, and *End game for all* reaches the joiner as *"…left
the game … save the game to go on alone"*, though a joiner cannot save. Both are `net/live.rs`
(a goodbye message and an in-session handover, and the halt text), which phase A may not edit.
Tests: `net_game` `only_the_host_writes_the_seasons_autosave_and_it_records_the_hosts_install`,
`leave_game_closes_the_joiners_session_and_the_computer_takes_its_realm`,
`end_game_for_everyone_stops_the_joiner` (TCP); `menubar::net_tests`, `saves::tests`,
`saveload::tests`, `net::install::tests`, `prefs::tests`, `save::tests`.

**C345 — The network leave box is laid out as the diplomacy menu. Ours.** (#495) The original asks a yes/no question in
`Screen_ConfirmBox` (`0x0040CCFA`) with two gauntlets (`g_confirmWidgets` `0x004DD310`). `[V]` A list of choices in play is
`Diplo_DrawScreen` (`0x00416CF3`): a name in the heading face, and in one inset a label and an arrow (`System.pl8` frame 64)
every 50 pixels. `[V]` C257's box took the frame of `ExitConfirm_Draw` (`0x00414790`), which has no known caller, and its text
and three buttons did not fit. `[D]` The host has three answers, so the box is the diplomacy list, for the joiner too. Ours
besides: the line under the heading, a list wider than the diplomacy inset ("Save, then end the game" is 193 pixels), the chosen row in red for the
arrow keys, and a click anywhere on a row. The title page's menu was drawn first and dropped: it is the front end's look, not
the campaign's. The waiting box (C260) keeps the old frame. Tests: `net_game/leave_box.rs`, each ablated.

**C259 — Sharp text: a 3x canvas, body text in the heading face at 2x, spaced by its ink.**
Built 2026-10-12, off by default, F9 to swap (see the end). The owner, 2026-10-12, after mockups on `agent/mp-lobby-page8`
(`docs/handoff/lobby-c258-and-2x-text.md` there): *"we certainly should not restrict ourselves
to drawing at 640x480"*, and of the heading face *"I feel like heading is just the body text
but bigger"*. `Fntl2_14` and `Fntl2_22` are one blackletter at two sizes. Measured from the
glyph pixels: cap height 14 / 22, x-height 8 / 13, line step 16 / 24, baseline row 12 / 18,
descender 2 / 4. **At 3x the two agree:** body tripled has a line step of 48 and a baseline at
36; the heading face doubled has 48 and 36. Capitals are 44 against 42. Art is tripled, a whole
number, so the original's pixels stay crisp; layout coordinates stay logical 640 x 480, so the
draw audits and every oracle comparison are untouched. At 2x the heading face at 1:1 is 0.8 of
body (the owner: *"at 2x the header font is smaller than the other font"*), which is why 3x.
**Spacing:** `Fntl2_22`'s frames carry 1 to 3 blank columns (`m` 3 right; `i n u t` 1 left and
2 right; `a g r d` none), which the original's `Ui_DrawText` advance of frame width + 1 keeps,
and which read as *"gam e"* at body size. As body text the face is spaced by its ink: each glyph
placed flush, advancing ink width x 2 + 3 physical px (body's 1 px gap, tripled). The owner chose 3 px over 2 px: *"I think 3px gap matches
the closest"*. Measured against body tripled: 3 px gives 0.898 to 1.034 (mean 0.996), 2 px gives
0.878 to 0.997 (mean 0.963). So a string that would cross its box at 3 px is drawn at 2 px,
which no measured string exceeds: nothing the original fits in a box can overflow.
**Punctuation:** `Fntl2_22`'s marks hang below its baseline (row 18): `.` ends 2 rows under it, `!` 3,
`?` and `,` `;` 4, where `Fntl2_14` ends `. ! ?` one row above and `, ;` one below. As body text
they are lifted, in heading rows (1 row = 2 px at 3x), as the owner set them on live sliders:
`.` 3, `?` 2, `!` 1, `'` 1, `,` 0, `;` 0, `-` 0, `:` -1 (lowered), and every digit 1 (*"the numbers
1000 in that also need a slight lift"*). A word space is 10 physical px, not body's 12. `:` already sits right. Titles keep the
original's frame spacing and size. `Fntl2_9` (codes, status lines) is drawn tripled.
Presentation only: not in the digest, not on the wire. Owner's caution: *"I'm a little worried
about putting this in if it doesn't work out exactly, could mess up some game elements"*; so
it ships behind a setting, off until the screens have been checked. **Built** as a plane beside the 640 x 480 one, not a
tripled canvas: `l2_view::sharp` keeps a 3x `hi` plane and an `on` flag per logical pixel; the
body face draws its 1x text as before (so measures, layout, draw audits and every pixel test
are unchanged), then `shell::font::sharp` seeds, claims and draws the heading face into `hi`.
Any later canvas write turns its pixel's block off, so whatever covers text covers it. The
presenter fills a buffer at the window's whole scale `k`: art as `k` x `k` blocks, `on` blocks
from `hi`, area-averaged when `k` is not 3. Text drawn on an off-screen canvas first (the map's
cached base) stays 1x. **The owner's verdict on seeing it in play:** *"the nicer font is too busy
for the game itself"*, and of the toggle *"F9 is great, leave that in, default to the lower res"*.
So `Prefs::sharp_text` (`SharpText=`) is off by default and F9 (`ours/sharp-text-toggle`) swaps. **Retuned 2026-10-14** on the tuner's new size slider: the face at **1.85**, not 2 (*"a bit smaller"*), letter gap **4** px (3 when 4 would outrun the 1x run), word space **14** px, lifts unchanged. Non-integer sizes are nearest-neighbour by one rule, column `i` over `[round(i*s), round((i+1)*s))` and frame row `r` over `36 + [round((r-18)*s), round((r-17)*s))`, which the tuner draws identically.

**C260 — A joiner that leaves is handed to the computer and the game goes on; a dropped joiner is waited for and rejoins by install.**
Phase B1 of row `mp-host-saves` (the owner's spec, agreed 2026-10-12). Networking is the one
area where the original is not the authority (`docs/netcode.md` §8 *A seat that goes*); the
original eliminated a departing realm (`Net_OnSessionEvent` `0x0043E6A2`, event 2 in play,
`Realm_Eliminate`). Built from the parked prototype on `agent/mp-host-saves-deferred`, its
lobby half (resume, saved realms, reassignment) left for B2.
**Ours.** (1) *Leave game* sends `Message::Leaving`; the host retires the seat from the first
tick it holds no packet for (`Session::retire`, `first_missing`), sends `Retire { slot, from }`
and issues `GameCommand::ToComputer` (37), which on every seat at one tick clears `is_human`,
drops the seat from `game.seats`, and ends the season if every remaining seat had pressed End
Turn. (2) Joiners connect only to the host, which now forwards each joiner's tick packets to
the rest; so the retire tick is every seat's, and three or more seats play over TCP (the
prototype's two-seat limit). (3) A connection lost without a goodbye, or a joiner silent past
`TIMEOUT` at the host, is waited for: `Away(slot)` to the others, and every seat shows the
waiting box (`ScreenId::NetWait`), a real screen `Machine::keep_halt_on_top` holds over
anything opened under it and which takes Escape, never an overlay (the owner's first relay game
was trapped by one). The host's choices are *Let the computer play* (the handover of (1)) and
*Save, then end the game*; a joiner's is *Leave the game*. No countdown: the host is present,
the game is paused anyway, and a friend whose router hiccupped should not come back to find
the computer spent their treasury. A joiner times out only when its host's packet is the one
missing. (4) `Join` carries the install id (`l2_net::Join::install`, `PROTOCOL_VERSION` 4); the
host keeps its port and code after `Start` and seats each `Join` by it: a dropped install gets
`Message::Rejoin` (C256's payload for the tick it is held at, then every packet it holds from
there) and starts at that tick (`Session::rejoin`, no replay); one the computer took gets
`NoSeat::Retired`, *"That game went on without you: the computer plays your realm now."*;
anyone else *"That game has already started without you."* (5) The host's leave sends
`HaltReason::Ended` (*"Richard ended the game."*); a joiner that loses its host reads *"The
connection to Richard's game was lost. To play on together, leave and join it again with the
same code or address."* and every other seat's realm goes to the AI, as C240's survivor's did.
**Not done:** a rejoin by join code goes through the relay control connection `Live` now keeps
(`Live::keep_relay`), untested; a dropped peer whose first tick packet never arrived is not
known by slot and is not waited for; no host migration.
Tests: `net_game` `a_joiner_that_leaves_hands_its_realm_to_the_computer_and_the_host_plays_on`
(the host's replay verifies past the handover), `three_seats_one_leaves_and_the_other_two_play_on_in_step`,
`a_dropped_joiner_pauses_every_seat_then_rejoins_and_later_hashes_agree`,
`the_host_lets_the_computer_play_from_the_waiting_box_and_play_resumes`,
`a_rejoin_after_the_computer_took_the_realm_is_refused_in_plain_words`,
`a_joiner_silent_past_the_timeout_is_waited_for`, `a_host_silent_past_the_timeout_stops_the_joiner`,
`a_joiner_that_loses_its_host_stops_and_saves_with_the_ai_in_its_realm`, all over TCP;
`l2-net` `seat_tests`; `command::seat_tests`.

**C261 — Network games are tested as real processes, and a joiner keeps the tick packets that arrive with `Start`.**
`LORDS2_REMOTE=<dir>` (`crates/l2-game/src/remote.rs`, unset in play) lets a script click, press
keys, take screenshots through `Machine::present` and read a status file and a hash every 25
ticks; `tools/net/e2e/` runs three seats in a headless KWin and closes, kills, freezes (SIGSTOP
past `TIMEOUT`) and relaunches them, by address and by join code through a local and the live
relay. Its first run found `Driver::pump` feeding the lobby every frame of a read: tick packets
that landed with `Start` were dropped, the joiner waited at tick 0 and the host dropped it after
60 s (1 start in 6; 0 in 10 after the `break`, test `start_burst`). **Verified on 2026-10-12:** a
joiner's leave, close, crash, sleep and rejoin (relaunched, or from the join page in the
game), two joiners down at once, a crash at the start, *Let the computer play*, a joiner leaving
the waiting box, the host's *Save, then end* and crash with *Continue alone* and *Leave game*,
and the season save loaded single-player; every seat's hashes agreed after each.

**C262 — A silent seat is named after five seconds; the network game's leftovers from C261's runs.**
(1) A seat with an open connection that sends nothing for `net::QUIET` (five seconds of ticks) is
named in the waiting box on every seat (`Link::quiet`), *"Nothing has arrived from Matilda for a
few seconds."*, and the box goes when its packets come again; before, the host saw only the stall
glyph until `TIMEOUT` (60 s) moved it to `waiting`. Five seconds is past TCP's first retransmits
(1 s, then 3 s) and a Windows window drag, which stops a seat's loop for as long as the button is
held; shorter shows the box for hitches nobody need act on, longer leaves a player looking at a
glyph. `TIMEOUT` stays: past it the host drops the connection, so a frozen seat that wakes reads
the stopped box and rejoins. A joiner names a silent host alone (its forwarding stopped too), and
the host's *Let the computer play* takes a silent seat as it takes a dropped one. `[D]` ours; the
original has no equivalent screen (C243). (2) The host's *Save, then end* names its save
`"net Spr 1268"`: `"Richard, Spring 1268"` measured 175 px against the load list's 120 px columns
(`SaveLoad_DrawStatus` `0x004149EC`) and ran into the next name; `net-lastturn` and its two
siblings fit (87–101 px) and keep their names. (3) The Load page's backdrop in the campaign palette
after a network game, seen once on 2026-10-12, was not reproduced: seven `g_save_load.py` runs and
the `halt_box` test of the same path present `Gateway.256` on every frame; the one shot came
from an uncommitted build of `remote.rs` that is not on record, and its cause is unknown. That test found a real defect on the way: a tip up when
the game ended followed the player to the title, where its host took every click;
`leave::to_front_end` unhosts it, as `FUN_0043441C`'s `g_screenId = 0x1F` overwrites `0x27`.
(4) A rejoined seat's tips were a new run's, so the campaign map's opening tips (206, 200–202)
posted over the game it came back to; `Tips::resume` marks them shown on a world built from
`Rejoin`. Tests: `net_game` `a_joiner_silent_a_few_seconds_is_named_in_the_waiting_box_and_goes_when_it_answers`,
`a_joiner_names_its_silent_host`, `a_network_saves_name_fits_one_column_of_the_load_list`,
`the_front_end_after_the_hosts_end_presents_in_its_own_palette`,
`a_dropped_joiner_pauses_every_seat_then_rejoins_and_later_hashes_agree` (no tip after the rejoin);
`tools/net/e2e/h_sleep_rejoin_in_game.py` waits for the named box.

**C263 — A saved network game continues from the lobby; the host's save rides in `Start`.**
B2 of `mp-host-saves`, built on the current lobby screens (the owner, 2026-10-12: *"Interface
does not block features"*). The multiple-players page gains *Continue a saved game*, which
opens the save box; the room then shows the save's realms in play, each with the player
seated on it. A player whose install played a realm is seated there on joining (`Lobby::claim`;
`net::own_seat` now records every seat's install, from the `Join`s). The host clicks a realm to
hand it to the next player without one, or with nobody waiting to the computer; *Start game*
stays greyed, *"Choose a realm for Eleanor"*, until every player has one. `Start::save` carries
the file's bytes; every seat runs `net::resume::build` (`save::decode`, `save::resume`, seated
realms human, the rest the computer's, `rebuild_move_cost`), so a replay rebuilds a resumed
game from `Start` as it does a new one. `Player::realm`, `Roster::saved`, `Start::save`:
`PROTOCOL_VERSION` 5. **Not done:** advanced farming and the other rules are the save's, not
editable in the room; a resumed save taken mid-battle is untested.
Tests: `l2-net` `lobby_tests::resume` (claim by install, the host's assign, the unseated
refusal); `net_game` `a_saved_game_continues_with_its_players_seated_by_install_and_a_newcomer_placed`
(four seats saved, three resume over TCP, hashes agree a season on),
`the_host_clicks_a_saved_realm_to_pass_it_round_the_room_and_start_waits_for_seats`;
`tools/net/e2e/m_resume.py` as real processes.

**C266 — A lobby roster plaque is the shield's realm pen, not the shield art's commonest colour.**
C255 filled the plaque with `Panels2.pl8`'s commonest opaque index in the shield frame, on the
claim that no realm-colour table exists. One does: `g_realmColour` at `0x004DC1D0`
(`l2_view::chrome::REALM_PEN`, `[V]` against eleven saves), five `(pen, highlight)` pairs that
`Realms_AssignLords` (`0x0049CAAA`) copies to realm `+0x08`/`+0x09` from the shield. The shield
frames are heraldic pictures with no single field: under `Custom.256` the commonest index of
frames `0xCF` and `0xD1` (shields 2 and 3) is the black outline `0x3F`, so both drew as black
squares. The pens are red, yellow, (36,36,36), purple, blue; their indices read the same in
`Custom.256` as in the campaign palette, so the lobby shows the colour the realm flies on the
map. Shield 3's realm is the dark one, and its plaque stays dark by design. Test: `net_game`
`each_roster_plaque_is_filled_with_its_shields_realm_pen`.

**C269 — The campaign deals its lords from `g_lordChoice` group 0, whatever the map.**
`Realms_AssignLords` (`0x0049CAAA`) reads group 0 when `DAT_0055302C == 1` and
`g_scenarioIndex & 3` otherwise; `assign_lords` took the second for every game, marked `[D]`
because the flag was unread. `Setup_ChooseCampaign` (`0x00433461`, `00430000.c:891`) sets it
to 1. **[V] live**: six Quaintville starts in `Lords2.exe` under wine on 2026-10-30, realm 2's
`+0x07`, `+0x0A` and `g_playerNames` read from `/proc/<pid>/mem`, flag read as 1 and
`g_scenarioIndex` as 17. The player's shield → the rival: no click or red → yellow, the
Knight; yellow, black, magenta or blue → red, the Baron. Ours gave the Bishop for red and the
Knight otherwise. This is the player's withheld Quaintville bug (`holdout-quaintville-lord`);
his memory was Knight except on yellow, the measurement is the table above. Not changed:
`g_multiplayer != 0` also reads group 0 `[D]`, unmeasured; a lobby game still deals by map.
Test: `newgame` `quaintvilles_rival_is_the_knight_only_when_the_player_is_red`; ablating the
`if setup.campaign { 0 }` arm turns red into the Bishop.

**C272 — The battle gets a second control scheme, Modern, that the original does not govern.**
`BattleControls=Classic|Modern`, per seat; Classic is the default (Q270) and stays 1:1: it is
what `arms.rs`, the oracle checks and rule 5's arms count measure, and no classic arm changes.
Modern is ours, the second place after the netcode where the original is not the authority;
its arms are `ours/…` in `docs/arms.json`. The scheme owns input, the quirk menu owns rules:
B45–B50, B76 and B267 stay under `docs/bugs.md` §6 in both. Selection, control groups and the
camera are presentation, out of the digest; every modern order is one `BattleOp::Command`
naming its men (units until issue 201; an order to part of a unit splits it), so classic's regroup on selection (`FUN_00478987`) does not run. Each new
verb composes the original's primitives and names them (`Enemy_NearestUnit`,
`Order_ChargeNearest`, `Order_ShootAtUnit`, `Order_HoldPosition`, `BattleUnit_JoinMelee`); what
has no equivalent (shift-queue, group-move offsets, the stop-when-clear radius) is `[I]` ours
and cites this entry. Stances follow StarCraft II (Q271 `sc2`): Move and Hold are the
original's player behaviour; idle, Stop and attack-move engage on a touch, a hit (unit `+0x0A`)
or an enemy unit within 8 cells (foot) or 9 (melee). The battle AI is unchanged. Plan:
`docs/battle-controls.md`.

**C273 — `Table_Lookup` is strict, and a new game does not band its starting health.**
`Table_Lookup` (`0x00404E4B`) returns the first row whose threshold is above `x`, else the
caller's fallback (`404e8a cmp [ebp+8],eax / jge`). Our health band and birth-rate ports
compared `<=` and dropped the fallback, so meters 10, 35, 65, 90 banded one tier low and 100
one tier high, and a population of exactly 40, 80, 100, 250, 500, 700, 800 … 2000 got the next
row's higher rate. The `<=` was prior art's `[I]`, promoted to `[V]` by the shipped save's
65 → 67 (`kingdom.md` §9 item 7). That number has a second cause: `00450000.c:567` stores band
2 at a new game without banding the meter, so the first season adds band 2's +2 whatever the
comparison. Fixed: one `table_lookup` for both, fallbacks 3 and 1, `NEW_GAME_HEALTH_BAND` in
both new-game paths. Found beside it, same function: `Health_UpdateAll` resets an empty AI
county's meter to 50 (`00440000.c:8143`), which we never ported; and our event health effect
re-banded at once, where the three handlers store the meter only (`0x44BED1` and `0x4512B9`
are the binary's only stores to `+0x09`). Meter 100 → Good is the original's bug, B274, a quirk
always fixed online. The mod key `birth_rate.up_to` is now `below`; `up_to` still loads.
Reported by a player via issue #16. Process: `docs/agents.md` *A number that agrees is not a
reading*. Tests: `health.rs` `every_threshold_belongs_to_the_band_above_it`, the B274 pair,
`an_empty_ai_county_resets_to_fifty…`, `deck.rs` plague, `core.rs` up_to alias; each ablated.

**C282 — Widescreen: the frame grows wider, never taller; the campaign map widens leftwards.**
Issue #55, the maintainer's request (Q281: build as proposed). Prior art: skaldic/lords2-hd, a
`ddraw.dll` proxy on the GOG exe, PolyForm Noncommercial; facts only (rule 3, D5). Its design,
`[I]` from its README and NOTES.md: the frame stays 480 lines and widens to the monitor's shape,
640 to 2560; unwidened screens are shown centred; the county map's extra columns go left of the
original x 0, the panel staying at the right; yes/no boxes, opened at (160, 160) by every
`Ui_OpenConfirm` (`0x0040E6F2`) caller, are re-centred. Its widened paintings are AI art from the
game's own and are never shipped (rule 1): paintings stay 640 with dark sides.
**Ours.** The scale is the 640 x 480 whole-number scale (`input::window::scale`); the frame is as
wide as the window at that scale, clamped 640..2560 (3840 x 2160: 4x, 960; 2560 x 1440: 3x, 853).
`Canvas::origin` is where a screen's x 0 lands, so every screen draws in its own coordinates and
a 640-wide canvas with origin 0 is the old canvas: pixel tests and oracle comparisons unchanged.
`Screen::frame` places each screen: `Inherit` (a page centred; an overlay where the screen under
it is), `Centred`, `Covers`, `Wide`. The machine shifts pointer events into each screen's x and
holds them inside the shown columns, as the window border was held to the canvas edge; the
presenter darkens the rest. The map (`Frame::Wide`) widens its `Zoom` by whole tiles
(`Zoom::widened`), so the original 480 columns draw exactly what they did for a viewport
`Zoom::shift` columns further east; a zoom that would pass the map's 64 columns shows them all,
centred (the far zoom from 960 up). Presentation only: not in the digest or on the wire; two
seats may differ. `Wide=` in prefs.ini, on by default as lords2-hd. Battlefield next (#55).
Tests: `map/tests/wide.rs` (each ablated), `input` `a_wide_frame_keeps_the_four_by_three_scale…`.

**C283 — Every setting a player can change is in the interface; a file or a key is never the only way.**
Issue #61, the maintainer's rule. Five failed it: `Wide=` (C282) and `BattleControls=` (C272) were
prefs.ini only, sharp text (C259) was F9, full screen was Alt+Enter, and the quirks page (C62) was
reachable only from the developer index. Now: Options ▸ Display gains *Wide screen* (Yes/No) and
*Sharp text* (On/Off) under the original's two rows; Options ▸ Advanced gains *Battle controls*
(Classic/Modern) and *The original's bugs*, a button that opens the quirks page, as *Start game
help* opens the help on its panel. The original's rows keep their painter literals; ours go below
at its pitch, 0x20, and the box and OK button move down by them. Labels of ours are our words: no
`L2.eng` group names these. The original's five-item Options menu is left as it is.
*Full screen* now switches. `Opt_ToggleFullScreen` (`0x00434B10`) sets `g_screenId` first, so every
branch leaves the panel, then: refuse (0x104) when full screen on a desktop that is not 8bpp;
warn (299) once when windowed under 641 wide; else flip `g_optFullScreen` and `Gfx_Restart` `[V]`.
C238 kept the first because the original takes it on a modern desktop; ours can always switch,
so it takes the third, and the panel still closes. The F5 note is drawn only while windowed, as
the painter's `if (!fullScreen)`. Every display change, by key or by row, lands in
`App::apply_display` on the frame it is saved; a *Wide screen* click in a window reshapes it to
16:9 or 4:3 so the click shows. A battle latches its scheme when it opens
(`latch_controls`), so a *Battle controls* click during one applies from the next. Tests: `options/widget_tests/ours_rows_tests.rs`, each ablated.

**C284 — One `Tick_Pulses` clock on `Game`, a per-frame `Screen::animate`, and the tip's anchor latched at the click.**
A player switched a blacksmith off on the map: every map animation froze until the tip went, and
the tip followed the cursor. `[V]`, re-read in Ghidra: `Battle_Frame` (`0x004B99C0`) calls
`Tick_Pulses` (`0x004BBC80`, its one caller) and `FUN_00451F1A` first in every frame on every
screen, then `FUN_004050C0` (`004b0000.c:6718-6721`: the map's counter, `FUN_004CFB08`'s flags and
herds, `Map_DrawFrame`) on `g_screenId` 0 or `0x10`. A letter does not change `g_screenId`; only
`Turn_Tick`/`Units_Tick` wait for it (`FUN_004BB978`). `Industry_ToggleFromMap` (`0x0043D309`)
writes `DAT_0053F0A0 = g_mouseX; DAT_0053F09C = g_mouseY` before its `Msg_Enqueue(0, g_localPlayer,
0xE6 + …, 0, 4, …)`, and the other references to both are in `Msg_DrawWindow`'s category-4 arm.
**The defect.** We had copied `Tick_Pulses`' gate five times (`village::AnimationClock`,
`armoury::Anim`, the battlefield banner, the forge, the map's wheels), each stepped in
`Screen::update`, which the machine runs for the top screen only; the scroll is a screen, so it
froze the map, and the blacksmith page under a letter. The tip was drawn at the scroll's pointer.
**Now.** `l2_view::pulses::Pulses` on `Game::pulses` is `Tick_Pulses` and `FUN_00451F1A`:
`Machine::update_screens` steps it first, and the torch, weapon and damage counters are its.
`Screen::animate` is the per-frame presentation of the screen `g_screenId` names; the machine
runs it, after `update`, for the top screen that is not the scroll. `under_letter` is gone into
it. Screens keep only their own counters and read the pulses. `message::post_tip` writes
`MessageQueue::tip_at` (frame columns, C282) and posts the record; `draw_tip` reads it.
**Effects.** Flags, herds and wheels stop during the end-of-turn fade (`0x23`/`0x24`), as the
original. Under a letter the battlefield's banner, the village and the forge step too, as the map
does. The anchor is not saved: presentation, like
`Game::map_click_latch`, and a format change would refuse every save (C239). `Press`'s kind-2
repeat reads `Pulse::P320` (`DAT_0057D3C8`) from `Game::pulses`, and its press zeroes
`DAT_0058FEB0` through `Pulses::restart_p320`, as `Hotspot_Test` (`0x0040E3EE`) does [V]. The
kind-4 ramp keeps `FUN_004B20ED`'s 30 ms gate, which is not `Tick_Pulses`. A held setup arrow
now repeats every 32 of our ticks, not 20 (C179). `Village_Draw` (`0x00412143`) is a full
repaint that calls `FUN_004050C0` once, `if (param_1 != 0)`, and `Battle_Frame` calls it per frame
only on `g_screenId` 0 or `0x10`, so the map does not animate under the village (`0x02`) [V].
Ours matches.
**Follow-ups.** `Map_ScrollThrottle` (`0x004BBBE3`) had two copies, the map's and the battle's,
and neither added its `g_screenId == 0x10` term [V]. `screen::pace::scroll_interval_ticks` is the
one copy now, and the map's move order scrolls at the original's slower rate. `TICK_MS` has one
definition.
**Rejected.** Running the map's whole `update` under the scroll (its transitions at the map's
depth close the scroll); widening `under_letter` alone (five clocks stay, the forge stays
frozen); the anchor in `Record::payload` (`+0x14` is not that field). Tests:
`messages/painting_and_layout.rs` `the_map_keeps_animating_under_a_floating_tip`,
`a_floating_tip_does_not_follow_the_pointer`; `town_and_mine_tests.rs`
`a_mine_click_anchors_its_tip_at_the_click`; `l2_view::pulses`
`the_slow_rungs_divide_the_eighty_millisecond_pulse`; `press`
`a_kind_two_press_restarts_the_three_twenty_divider`,
`a_kind_two_press_fires_once_on_its_own_frame`; `screen::pace`
`the_move_order_screen_scrolls_two_rungs_slower`; each ablated.

**C285 — One `Map_EdgeScroll`: the machine reads the pointer against the shown frame, and the map, the battlefield and the information panel read `Game::scroll_dir`.**
A player on a wide frame opened a field's information panel from the new columns, and it closed
as the pointer moved toward it. `[V]`, Ghidra on the shipped `Lords2.exe`: `Map_EdgeScroll`
(`0x00432221`) has one caller, `Screen_FrameInput` (`0x0042FF10`), at five sites. It returns 0
when `g_messageGroup` (`0x0053E910`) is nonzero and when `g_battlePhase == 0 && g_mapZoom == 2`,
tests the cursor against `0`, `DAT_004E65A0 - 1`, `0`, `DAT_004EA838 - 1`, writes
`g_mapScrollDir` (`0x005533A4`, 0..7 from north clockwise, 8 none), calls `Map_ScrollStep`, and
returns 1 at any edge. `Map_ScrollStep` (`0x00431F59`) has no zoom test: it steps the map, or one
battle cell, by `g_battlePhase`, and reverts when `Map_ScrollThrottle` (`0x004BBBE3`) refuses.
**The defect.** Ours had four pieces of one function. The map's edge test moved to the frame edge
in C282. The panel's was `x <= 0` in its own columns, so every column left of the original x 0
was an edge. The battlefield's used 639 and 479. The far refusal lived in `Viewport::scrolled` and
in the panel, and two enums held `g_mapScrollDir`. The panel's note called the message refusal
vacuous.
**Now.** `edge_scroll::dir` is the test, with both refusals. `Machine::scroll_dir` feeds it the
pointer in frame columns, the shown columns of `Machine::placed` for `DAT_004E65A0`,
`g_messageGroup`, and the far zoom unless a battlefield is on the stack: `g_battlePhase == 0` read
as no battlefield `[I]`. `Machine::update_screens` clears `Game::scroll_dir` after the pulses and
writes it just before the top screen's `update`, so `wind_battle` under an overlay never scrolls.
The map and the battlefield step on it, and the panel pops on it. `l2_view::campaign::Dir` is the
one `g_mapScrollDir`, and `battlefield::cell_step` is the battle's step. The throttle stays C284's
`pace::scroll_interval_ticks`.
**Rejected.** `at_screen_edge` with `640 - frame_w` (three copies stay, and the battlefield breaks
when it widens); a `Ctx` field (483 constructions); a per-screen placement hook; a per-frame
`Event::Edge` (a resting pointer is state). Tests: `edge_scroll`
`the_ladder_names_every_edge_of_the_shown_columns`, `a_message_or_the_far_campaign_refuses_the_edge`;
`map/tests/wide.rs` `the_frames_edges_are_the_only_edges`; `screens_info/wide_frame.rs`
`the_info_panel_over_a_wide_map_closes_only_at_the_frames_edge`; each ablated.

**C286 — One required `Screen::frame`: four placements, one Wide origin, and the blacksmith page covers the map's view columns with its art centred in them.**
> **Superseded in part by C296:** the job page is `Centred`; `cover`, `art_x` and
> `the_blacksmith_art_is_centred_in_the_map_columns_beside_the_sidebar` are gone.
`[V]` as `screens/job/mod.rs` records it: `Panel_JobBlacksmith` (`0x00413155`) paints the shop at
(0, 24), a 480 x 56 strip at y 424, and the `Ui_DrawBox(0, 0x180, 0x1E, 6)` footer, 480 x 96. Its
extents stop at x 480, so the map's menu bar and sidebar show round it `[I]`.
**The defect.** On a wide frame the blacksmith page showed the campaign map in the new columns,
where every other 4:3 page shows black. `JobScreen` got the default `Frame::Inherit` for all nine
jobs. Placement was two optional methods with defaults, `is_overlay` and `frame`, and three of
their pairs meant nothing. C282 declared `Frame::Covers`, but no screen returned it, and its arm
re-centred the page away from the map's sidebar. The map and `Machine::placed` each computed the
Wide origin.
**Now.** `Screen::frame` is required and `is_overlay` is gone: `Frame` is `Page`, `Inherit`,
`Centred` or `Wide`, and `Frame::is_overlay` derives the old question. All 41 screens state one,
each the placement it had; `Covers` is gone. The blacksmith stays `Inherit` at the map's place, so
the menu bar spans the frame and the sidebar stays at the right edge. `blacksmith_part::cover`
paints the map's view columns black, the original's 480 and the ones C282 adds, and the page's art
and weapons sit `art_x` columns left, centred in them. `Frame::wide_origin` is the one Wide origin:
`Machine::placed`, `MapScreen::fit`, `left`, `set_zoom` and `art_x` call it.
**Rejected.** `Frame::Covers` as it was (it splits the page from the sidebar); the page's 640 at
the map's place with the frame round it dark (a player saw it against the right edge while other
4:3 pages are centred, and a centred letter over it lost its left columns); the page and the map
beneath it centred together (the sidebar would be the one piece of interface that moves); a
separate screen for the blacksmith (one `g_screenId 0x0F`, one `Panel_JobDetail`); a placement
hook (screen state would depend on call order); a pixel test of every overlay (it needs the
install's art and a coverage heuristic). Tests: `job/mod.rs`
`the_blacksmith_art_is_centred_in_the_map_columns_beside_the_sidebar`, ablated.

**C290 — A captioned rule sets the rows of ours apart on the Options panels.**
Issue #115. The maintainer: the original's options should not look the same as the ones we added. Display and
Advanced mixed the two from C283, alike. Now one row slot (`DIVIDER_H`, the originals' pitch 0x20)
under the original's part of the panel holds *"OpenLords2 Enhancements"*, the maintainer's words (every row of ours improves on
the original, each defaulting to its behaviour), centred between the label
column and OK's right edge, a one-pixel rule either side in the text colour (`draw_divider`). Rows of
ours, the box's foot and OK move down by it (`Page::ours_shift`). The original's heading, rows and
words keep their painter literals, and so does Display's F5 note, `(0x48, 0x108)` in
`Screen_DisplayOptions` (`0x004152EA`): C283 had moved it below our rows, where the caption would
claim it; the divider now starts a body line under it. A colour for our rows was rejected: it needs a
key and reads worse on the parchment. Sound and Help have no rows of ours and are unchanged. Test:
`ours_rows_tests.rs` `a_captioned_rule_separates_the_original_rows_from_ours`, ablated.

**C295 — The host is the network game's clock, and it sets one input delay for every seat (#26).**
Before this, `Live::pump` ran up to four session ticks whenever packets were in hand. The
network set the game's speed: 400 % on a LAN and 43 % at 100 ms one-way, measured over real
TCP (`docs/netcode.md` §4 *Pacing*).

Now:
- The host runs one tick per pump and owes its clock at most `DEBT` = 3. A stall is not
  replayed.
- Joiners have no clock. They follow the host's packets one tick per pump, keep one tick in
  hand, and catch up at 2× at most, so a catch-up shows as a brief speed-up, never a jump.
- The host adapts one delay, 2…24 ticks, from stalls and arrival margins it sees itself, and
  broadcasts it in `Message::Delay` (`PROTOCOL_VERSION` 7). It raises fast and lowers after
  5 s of calm, per AoE's *1500 Archers*. A delay it stepped down to that then stalls is
  held off for 60 s; without that, a 4-seat 50 ms star cycled through a stall every 15 s.

Why this design:
- The delay is local to each seat; packets carry their tick, so no tick of change is agreed.
- Joiner reports were dropped from the approved plan: the host sees every joiner's lateness as
  late packets, and nothing a joiner says can move the delay.

Rejected:
- A fixed larger delay: wrong for a LAN, or too small for five seats on the internet.
- Slowing the seat that is ahead (OpenRA #19752, GGPO): deferred. The measured steady-state
  stall frames are about 0.

A side effect fixed here: the host's `ResyncAt` now follows its acks (C256's joiner dump).

**C296 — Over a wide frame, boxes centre on the map area and the menu titles start at its left edge.**
Issue #81, found reading #56. An `Inherit` overlay kept its 640 place over the map's right-hand
640, and the original centres most boxes on its 480-wide map area (x 240), so on a wide map they
sat beside the panel. `Frame::Centred` puts a box's 640 at `(fw − 640)/2`; a box centred at x 240
then lands at `fw/2 − 80`, the centre of the widened area `0..fw − 160`, and at 640 nothing moves
`[D]`. Twenty map-area overlays are `Centred` (the options pages, save/load, help, about, leave,
the battle prompt and result, the films over a screen, net wait and halt, diplomacy and its
letter, info, job, divide, siege, supplies, court, slider, tip); the county panels and the village
stay `Inherit`, drawing into the panel's column, as do the dropdowns and the armoury rack. As a
side effect *Wide screen* no longer moves the Options box on the monitor. `menubar::bar_left` puts
*File · Options · Help* at the frame's left edge, the dropdowns following; the banners, year and
treasury stay by the panel. A battle keeps its 640 bar until the battlefield widens (#55); a
bystander seat, on its map through others' battle (`command::concerns`), keeps the wide bar.
The frame-wide marks no longer follow the box on top (`Machine::marks`): the turn countdown
draws on the base screen, by End turn; the net boxes centre on the frame; the wait glyph and
heartbeat keep its left edge, the glyph under *File*.
The pointer clamp into a page's columns stays: no page has a widget at x 0 or 639 but whole-page
"click to continue" targets, where a click in the dark side acting is wanted. Tests:
`menubar/wide_tests.rs`, each ablated; seen headless at 853.
A `Centred` box opened over the village sits on the village (`Machine::placed`), as the
original's job box (x 48..448) sits on it (64..427); centred on the map it hung off the village's
left edge beside its dead close button (UX review of the main merge).
**The blacksmith, against C286.** C286 kept the job page `Inherit`, painted the map's view columns
black (`blacksmith_part::cover`) and moved the art `art_x` columns left, centred in them. With the
job box `Centred` the art already sits on the original's map area, so the two together moved it
twice. The cover and `art_x` are dropped: the map shows either side of the blacksmith, as round
every other box over the map; the maintainer chose that. `[V]` as `screens/job/mod.rs` records it:
`Panel_JobBlacksmith` (`0x00413155`) stops at x 480.

**C333 — Nine duplicated facts read against the original and merged (#147).**
`PctOf` (`0x00404DC1`) multiplies in 32 bits, so our 64-bit `pct_of` was wrong past 21,474,836 `[V]`; `Pct` (`0x00404D6B`) and `FUN_00404D96` do too `[V]`, and ours still widens both.
`Ui_DrawHappinessDelta` (`0x0041AC95`): the digits start 8 px past the bracket for a zero, not 4, and the ale preview 4 px past it, not 0 `[V]`; the county panels and the trade screen draw one function.
`Map_LoadPlanes` (`0x00467770`) counts every castle tile with a marker, not each marker once `[V]`; the shipped maps give the same count `[V]`.
`Diplo_ActionAllowed` (`0x004A16F7`) for a mob's owner 6 answers `actor != target`: it reads `ally` at `0x0057C7C1`, past the six realm records; no instruction names that byte `[V]`, so it stays 0 `[I]`.
`g_unitWalkFrames` (`0x004D6A78`) has sixteen entries and `g_troopStrengthWeight` eleven, at `0x004D4B98`, not `0x004D6A18` `[V]`.
`Screen_BattleMasterRatings` (`0x00421707`) draws `g_playerNames` `[V]`; an unnamed lord there now reads `L2.eng` group 7, not `REALM n`, by our own fallback (C189) `[D]`. The offence amounts and the merchant walk-through guard were equal and now have one owner each.
The corner OK is three `Ui_OkButton` calls in three painters (`0x0041593B`, `0x00415FB7`, `0x00419789`), so three facts; each constant names its own.
Left: #147's l2-sim and l2-view rows; `Grain_Sow` and `County_FindFreeRoadTile`, since merged in C341.
Tests: `math::tests`, `maps::tests`, `diplomacy/tests/tests/allies.rs`, `screens_county/panels/rations.rs`, `screens_battle.rs`, each ablated.

**C341 — One free-tile search and one grain sowing (#147).**
`Map_FindFreeRoadTileNear` (`0x0046CFBD`) walks its box row by row from the north-west corner, y outside x (`00460000.c:7889`-`7901`) `[V]`; that settles the scan order the merchant's copy marked `[I]`.
Our three copies (the levy's, the merchant's, the split's) already walked it that way, so no tile chosen changes. `free_tile.rs` is the one copy.
`Grain_Sow` (`0x0044CFE1`): `sacks_per_field` was its first loop alone, and only tests called it. Its tests now read `sow_seed`, so a store of 5 sacks over 6 fields sows 5 with the shortfall flag set, not 0 `[V]`.
Left: `Unit_Spawn` (`0x0046E1B0`) refuses a tile with any of `flags & 0xFC` `[V]`, and of our spawns only `create_army` tests it (C47). No road tile on the 44 shipped maps (13,431 of them) carries such a bit when the map loads `[V]`, so only a custom map could show it `[I]`.
Tests: `free_tile::tests`, `land/tests/fertility_tests.rs`, each ablated.

**C299 — The three scaled films fill their dark rows; the original's scanlines are a row in Display options.**
#163. The maintainer, playing main: the original "clips" its videos in half with scanlines, and
the files look as if they hold the whole picture. They do not: `Intro.smk` (560 × 144),
`Credits.smk` (640 × 240) and `LOM.SMK` (500 × 144) carry header flags `0x02` and half the rows
they are shown over; the other 42 films carry `0` and no scanlines (`node tools/media/smkinfo.js`,
`[V]`). `Smackw32.dll`'s `_SmackToBuffer@28` (`0x403AF0`) doubles the pitch for `0x02` and keeps
the one-row block writers, so the odd rows stay the black the game cleared (`docs/formats/smk.md`
*Y-scaling*, `[V]`). Ours reproduced that. **Now each stored row is written twice by default**
(`screens::movie::rows`, `l2_smk::Decoder::display_as`), `[D]`: the maintainer asked for the full
picture by default. Repeat, not blend: it is what the DLL's own other scaling bit does (`0x20`,
the writers at `0x0040B24C`), and a film is palette-indexed, so a row between two rows has no
index to be without building a nearest-colour table per palette change. *Video scanlines*
(`Prefs::video_scanlines`, `VideoScanlines=`, `ours/opt-video-scanlines`) is the third row of ours
on Display, Off by default; On is the original's picture, for the Classic preset (#133) to set.
Timing and sound are untouched: `Player::tick` and the track never see the row mode. Tests:
`movies/playback/input_and_drawing.rs`, `options/widget_tests/ours_rows_tests.rs`,
`l2-smk/src/tests/decoding.rs`.
Display's box now ends near y 446 of 480 (UX review): one more row of ours fits, a sixth does not;
the next display enhancement goes behind a fold or into the presets (#133).

**C300 — The battlefield widens either side of the original window; its panel keeps the right edge.**
Issue #85, split from #55 (C282). The battlefield is `Frame::Wide`, as the map: its 640 at the
frame's right edge, so the panel, overview and buttons stay at x 480. The field runs from the
frame's left edge to x 480. Unlike the map, which adds its columns on the left, the field keeps
`cam` as the original 15 x 14 window and puts it in the field's middle (`scene::Wide`; the
window's column `shift` is whole tiles from the edge, so the first column is whole and the
window within half a tile of centre) `[D]`. So the start camera (0x20, 0x21), `look_at`'s
`cell − 7`, group recall, the overview click and battle saves keep their meaning and come out
centred, and a width change keeps the cells under the screen's centre. `FUN_0047ED34`'s clamp
takes the width: every column drawn whole is on the field, so cells 0 and 79 can each be seen
whole; at 2560 the field shows 75 of 80 columns. `Map_EdgeScroll`'s west edge is the frame's
left pixel, as C285 reads the pointer against the shown frame; a pointer outside the shown
columns, left when the frame narrows under it, is no edge `[D]` (the original's 640 has no outside). Hit tests (`cell_at`, `box_corners`, `view`) use the width fitted in `handle` and
`update`; drawing uses the canvas's width, because a battle under a box is neither updated nor
handed events. `LiveBattle::wide` is presentation, out of the digest and the save. The banner,
PAUSED and the outcome window draw at the `Centred` origin, where the battle film (`Centred`,
#81) lands in the window's recess. The menu bar runs the full width in battle too, so
`menubar::bar_left` no longer reads the battle (C296's interim arm and its bystander case go).
At 640 every width term is 0. Tests: `scene/wide.rs`, `battlefield/wide_tests.rs`,
`battle_picture/wide.rs` (each ablated); seen headless at 853 (skirmish: field, overview jump,
west edge scroll to the field's edge, Options over the field, Wide screen off mid-battle).

**C291 — Zoomed out, the battlefield is the 32-pixel picture at half size, in a plane at twice the frame's pixels.**
Issue #114; the maintainer asked for "an option for 2x on battlefields", like the campaign map's two zooms.
**The original has the renderer and not the art.** `FUN_004BC142` draws the ground with `FUN_004BC8FC`
at tile size 16 and `FUN_004BCBDC` at 32; `BattleFigure_Draw`, the horse and the catapult arm have a
16 case, placing men by the table at `0x004E3BF0`, which is `0x004E4030` halved in 260 of 272 entries
(the other 12 are `walking` 16, which `BattleMan_Step`'s 1, 3 … 15, 0 never reaches) `[V]`. The size
is written only by `FUN_004BC020`, and its two callers pass 32 `[V]`; `FUN_004BD233`'s marker walk and
`FUN_004BE33F`'s order mark step by a literal 0x20 `[V]`, so the 16 path was never finished.
`T16_bat1.pl8` is 360 frames of 16 x 16, 281 of them empty outline squares, numbered unlike
`T32_bat1`, its name absent from `Lords2.exe` `[V]`; the `A3*` sheets are full-size men with fewer
poses (§14.4), not small ones `[V]`. **So ours halves the 32-pixel art and keeps every pixel of it**:
the maintainer, 2026-12-06, on dropping pixels into the 640 frame instead: *"Of course we are drawing
at higher resolution"*. `scene::Wide::far` is the field in a plane at `fine::FINE` (2) x the frame,
32-pixel cells there being 16 on the frame: 28 rows and twice the columns, the camera's 15 x 14
window in their middle, so `cam`, `look_at`, group recall and the overview click keep their meaning
`[D]`. Everything drawn on cells (ground, men, missiles, banner, selection markers, the order mark)
goes into the plane through the unchanged renderer; `Canvas::fine_claim` marks the field's frame
pixels to present from it, and anything drawn over them later (the drag band) turns them off, as
C259's sharp text. The presenter fills the buffer at the window's whole scale while the plane shows
(exact at 2x and 4x, area-averaged at 1x and 3x). Hit tests multiply the frame pixel by the scale and
divide by 32, which is the original's `(px − origin) / 16` and its quarter-tile box rounding at 16
`[V]` by test. Past a 1440 frame the zoomed-out view is wider than the 80 cells, and the clamp
centres them. **The switch**: `Prefs::battle_zoomed_out` (`BattleZoomedOut=`, off), Z on the
battlefield in either scheme (`App_WndProc` has no Z arm and its battle `WM_CHAR` reads only H and V
`[V]`), and Options ▸ Display *Battle zoom-out (Z)*. A zoom keeps the cell under the pointer under it; with the pointer off the field it keeps the view's middle cell and any field edge the view showed; keeps the pointer and drops a drag box; zoomed out, `Map_ScrollStep`'s one-cell step is two cells, the same 32 frame pixels `[D]`.
Presentation only: out of the digest and the save, as C300's `wide`. At 32 pixels nothing changes.
Tests: `scene/wide.rs`, `fine.rs`, `battlefield/zoom_tests.rs`, `battle_picture/zoom.rs`.
Left out: the wheel (Modern's plan has it, `docs/battle-controls.md` §6), and a key hint on the
battle screen itself.
*Battle zoom-out (Z)* is Display's fourth row of ours, under C299's *Video scanlines*: the box now
reaches y 480 and OK sits at y 432 (UX review of the main merge). Display is full; the next display
setting goes into the presets (#133) or behind a fold, never a fifth row of ours.

**C332 — A save made in a skirmish keeps the player's side and both starting armies (#457).**
`Save_Write` (`0x004ADE93`) stores what the ratings sheet reads `[V]`: `g_units` (block 5), whose records 3 and 4 are the *Before* copies of `FUN_0042C5AD` (`0x0042C5AD`), and `DAT_00553EFC`, `DAT_00553F34` and `DAT_0056D5CC` (blocks 213-215), which name the two records and the opponent (`node tools/kingdom/savedump.js layout`).
Ours left them out, so a loaded skirmish counted from empty armies: "Killed" was negative and both scores were wrong. `save/skirmish.rs` writes the side and both armies while a skirmish runs (`l2_game::save::VERSION` 14); the opponent follows from the player (`skirmish_opponent`).
`[D]` ours: a version 12 or 13 save never held the starting armies, so its sheet counts from the men standing in the save.
`Score_Defaults` (`0x0042D179`) fills the score table once, in `App_WinMain` (`00400000.c:8249`), and no save block holds it `[V]`; our load builds a fresh `Game`, so `BattlefieldScreen::settle` fills it before the score goes in.
Left alone: an original `.sav` made in a skirmish still loads as a campaign battle (`saved_battle::resume` does not read `DAT_0057A0F0`, block 201); no such save was at hand.
Tests: `tests/save/skirmish.rs`, each ablated.

**C301 — *Tips once* is a switch of ours, on by default against the original; and only the game's `main` opens the player's folder.**
Issue #187: a player reopened the game and met the tip screens again. Nothing was lost. `[V]`
`FUN_00476A5D` clears `g_tipShown` from `App_WinMain` (`00400000.c:8251`) and from
`Opt_ToggleTipScreens`, and the table (`0x004F0298`) is outside the `g_options` block
`Options_Save` writes, so the original shows every tip again on each launch. Off is that.
**On is the default, a deliberate departure from the original by the maintainer's choice** (2026-12-08:
"Disable showing tips on launch after the first time, even in classic mode"), so #133's Classic
preset does not turn it off; a `prefs.ini` from before the key reads as on. Each tip shows the
first time its screen is met, on whichever launch that is, and never again.
On (Options ▸ Help, under the divider; `TipsOnce=`) keeps `g_tipShown[200..220]` as bits in
the file `tips.read` beside `prefs.ini` (`tip::kept`): `tip::dismissed` sets the bit when `Msg_Dismiss` (`0x00476768`) closes the tip's
window, not where `Tip_Show` sets the byte, so a tip posted and never closed shows again;
`App::persist_prefs` writes it that tick by rename (#67), and `tip::recall` gives it back at start-up. Flipping *Tip screens*
clears the bits with the table, so off and on shows them all again; turning the switch on keeps
the tips of the run, turning it off keeps none. lords2-hd shows each scroll once.
**Amended 2026-12-12 (#187, fix not confirmed).** The bits were first a `TipsRead=` key in `prefs.ini`.
Two things brought the tips back to the maintainer. `[V]` an install played before the key
started with no bit set and met every tip once more. `[I]` a build from before the key rewrites
`prefs.ini` without it, and a branch behind `main` still had the test that writes the player's
real file. So the bits have a file no older build writes, written before `prefs.ini` on every
save; and a `prefs.ini` with no `tips.read` beside it is an install already played, whose tips
are all read. Only an install with neither file meets the tips. `TipsRead=` is still written,
for a build between the two changes that reads it, and never read.
**The folder.** `saves::dir()` answered the player's profile to any test that had scoped none;
`prefs.ini`, saves, `score.dat`, replays, kept maps and desync dumps hang off it. Now it answers
a scoped folder, `LORDS2_SAVES`, or `None` until `saves::use_profile()`, which `main.rs` alone
calls (`tests/player_folder.rs` counts the call sites). One test wrote the real `prefs.ini`:
`net_game/live_drop.rs` runs the binary with `--verify-replay`, and `launch::install_dir`
remembered the install it was handed. The child now gets `LORDS2_SAVES`, and `--verify-replay`
remembers nothing. The save after the event loop (`0x0040EBFE`) writes only a block that changed,
so a copy of the game that exits late no longer reverts what another changed.

**C305 — On a wide frame the map runs to the frame's last line, and the battlefield's part-column sits at the frame's left edge.**
The maintainer, playing on a wide screen: the side panel was taller than the map, with about 10 px of
black under the map beside it (#165). The original's near view ends at 474: `Map_DrawPathMarker`
(`0x004081A6`) calls `Clip_Vertical(0x18, 0x1DA)`, and `DAT_00553254` and `FUN_00429BA4` agree
(`docs/screens.md` §1.3) `[D]`; at 640 the panel's last six lines stand beside that. **On a frame wider
than 640** `Zoom::widened` adds one near row, so the view, its clip and its hit test reach line 480,
a part-row clipped `[D]`; at 640 the original's 474 stays. The south limit keeps the original's
30 rows (`Map_ClampScroll` `0x00429B1D`, `0x80 - g_mapViewRows`), so row 127 stays whole and the
part-row under it is the map's edge. FAR already shows all 128 map rows, so its
band ends at 408 at any width.
The UX review of #95 found a black band up to 21 px wide beside the panel with the battlefield
scrolled fully east (#177): C300 lined the whole columns up from the frame's left edge, so a
part-column fell at the panel, and at the east limit it was cell 80, which does not exist. Now
`scene::Wide` lines them up from the panel, and a part-column falls at the frame's left edge, where
the clamp's west limit shows it as a margin beside cell 0 `[D]`. Where the field is whole columns, the
placement is C300's. Cells 0 and 79 can each still be seen whole (`first_whole`, `last_whole`).
**Amended for #270 and #213.** The west margin (up to 31 px, 21 at 853) was the cost of that placement,
and a margin is no art we may draw. At the west limit `Wide::placed` now moves the part-column's width
to the panel, so cell 0 meets the frame's left edge and a part of cell 21 runs under the panel's edge; one
cell east the panel-aligned layout is back (that one step is short by the margin). Input reads the same
layout (`LiveBattle::placed`). #213: on a frame wider than 640 the field's clip, hit test and terrain run to
line 480 (`Wide::foot`, 8 lines, 16 in the fine plane), a part-row `[D]`; the south limit keeps row 79
whole, so there the 8 lines under it are the field's edge and answer no click. At 640 the original's 472 stays.
Not fixed: zoomed out on a frame of about 1440 to 1455 exactly 80 cells fit, the west and east limits are one
spot and the strip stays; a zoom that lands exactly on the west limit may move the pointed cell by the strip's
width (`zoom_to` reads the unshifted layout). The original's multiplayer heartbeat box (`FUN_0041A844`, (1, 475)
to (10, 479)) sat in those 8 lines, black but for it; ours redraws the frame each time and the field now fills them.
Tests: `scene::wide` `scrolled_fully_west_cell_0_meets_the_frames_left_edge`,
`a_wide_field_runs_to_the_frames_last_line_and_640_keeps_472`; `wide_tests`
`input_follows_the_west_end_and_the_last_line`, `the_lines_under_the_last_row_are_not_the_field`; install `a_wide_battlefield_has_no_hole_at_the_frames_west_edge_or_last_line`; each ablated.
Also #130: a map built again at NEAR kept a far flag a far map left, and `Map_EdgeScroll` refused
the edge. `Map_InitMode` (`0x00498270`) zeroes `g_mapZoom` at the map's bring-up; ours copies the
map's zoom (`Screen::map_zoom_far`) to `Game::map_zoom_far` before `Machine::scroll_dir` each frame.
Rejected: painting the band as a border (invented art beside the panel). Tests:
`campaign` `a_wide_near_view_runs_to_the_frames_last_line`; `scene::wide`
`a_wide_field_keeps_the_original_window_in_its_middle`; map `a_map_built_again_at_near_scrolls_on_its_first_frame`;
each ablated.

**C351 — A blocked man's route: the walk first, the flood fill when it fails, both reading the castle's step costs (#435).**
`Path_Search` (`0x0047095E`, `00470000.c:281-283`) runs its flood fill only when `Path_LineIsClear` (`0x004710F2`) fails, and that is the walk of C103, comrades' 998 included `[V]`. Ours asked a Bresenham line over terrain alone, and took the walk only when that line was clear. When comrades then caught both walkers, no flood fill followed and the man got no route. `search_with` now asks the walk; the Bresenham line is gone.
C103 kept the walk out of `pathfind::search` because `battle-after.sav`'s fought verdict flipped. It no longer does: every l2-sim and l2-game test but the castle flag tests below passed with the walk in place. A narrower fix was tried and dropped: keep the Bresenham line as the gate, flood when the walk behind it fails, no step costs. It turns two `no_orders_field` tests red.
The walk steps only where `g_pathStepCost` is 0 (`00470000.c:507`), and nothing of ours filled that array. `Grid::build_step_cost` is `Path_BuildStepCost` (`0x00471DA6`): 100 on a `0x20` or `0x40` cell, 12, 8, 4, 4 on the rows south of it, 4 on some bailey cells of a stone castle `[V]`. A field battle has none of these cells. `[D]` ours is built for each request; the original builds it with the field, at a battle's start or load (`FUN_00477C89`) and in `Wall_Smash` (`0x0049694F`). So a lowered bridge, a docked tower's ramp, a collapsed wall and a castle damaged earlier keep their old costs there until the next of those, and take new ones here at once. What that changes in play is not measured. Holding the array would put it in the save.
`[D]` the flood fill counts its visits afresh, where the original carries those of rows 51 to 79 from search to search (`docs/bugs.md` B5). With no costs it made no difference; now it can: routed from every open cell of rows 60 to 78 to the keep on an empty field, the carried counters gave another route from 76 of 1,444 cells at level 0, 56 of 1,418 at level 1, 38 of 1,444 at level 2 and none at 3 and 4.
With the costs in, `Path_DetourTooLong` (`0x00472227`) reads them: a player's man whose way leads through a shut inner gate finds a route over 150 and over five times the straight line, and stands down `[V]`. `[D]` a besieger under Modern controls keeps his order instead: with the rule on him, no Modern order at the flag of the level 2 castle was carried out.
Measured on `main` after #482 to #489, 60 army sizes for each castle and engine, 60,000 frames, the AI attacking, castles taken before and after: level 1 with catapults 60, 57; level 2 with catapults 59, 60; level 3 with catapults 54, 54; level 3 with a tower 54, 55; level 4 with catapults 52, 56; level 4 with a tower 39, 42. Sieges with no end: 41 of 360 before, 36 after. A player's army sent at the flag, 30 army sizes for each of levels 0 to 2 and each control scheme: all 180 took the keep before, 176 after; the four are Classic at level 2.
The four stand down at a shut gate, and all 30 get in with `detour_too_long` ablated. Classic keeps the rule, since its controls stay the original's (C315); the original was not run on such a siege `[I]`.
One Modern order at the level 0 flag, 40 armies of 90 to 168 swordsmen, with archers on both sides varied too: the flag falls in all 40 before and after, at a median of frame 2324 before and 3143 after without a ram, 2459 and 3168 with one. The mean of defenders left over C335's ten armies went from 99 to 105 without a ram and from 120 to 76 with one. With the ram the mean of ten is too near its ablation (67), so both flag tests now take twenty armies: 102 and 73 left, 63 and 61 ablated.
Tests: `pathfind/tests_walk.rs`, `runner/movement/tests_detour.rs`, `castle_layout/flag_tests.rs`, each ablated.

**C338 — Every troop recount the original makes reruns each county's ration and farm-labour estimates (#461).**
`Army_RecountCountyTroops` (`0x004AD6C0`) goes on from the count to `Ration_Apply`, `Grain_LabourEstimate` and `Herd_LabourEstimate` on every county. Ours now does the same (`labour::recount_troops`) where an army or a mob crosses a border (`Army_Tick`, `00460000.c:4087`; `PeasantMob_Tick`, `:4132`), at `Army_GarrisonApply` (`0x004A79A3`) and `Garrison_Eject` (`0x00437535`), and at `Unit_Free` (`0x0046F0A9`), which `Army_Destroy` (`0x004AA039`) ends in `[V]`. `unit::destroy` runs it, so a merge, a starved, bankrupt or beaten army and a disbanded defence do too. A transport delivered (`0x004296B5`) or taken (`0x004658C1`) is freed by the same function; ours removed it without counting.
The recount prices the food for `g_seasonNext`. After a battle and after a disbanded defence the original puts `g_season`'s price back with `Panels_RefreshAll` (`0x00448545`; `004a0000.c:4814`, `:4843`) `[V]`. Ours ran only its tax line there (#5); `Kingdom::refresh_panels_all` is the whole of it.
Correction to C331's count of seven and to #461: a split is not one of the calls. `Army_Split` (`0x00437FD7`), `Unit_Spawn` (`0x0046E1B0`) and `Army_SplitConfirm` (`0x00437AFB`) never call the count `[V]`, so the one in `divide::split` is gone. It shows only when a garrison is split: the men who come out are not counted until the next recount, as in the original.
Left alone: the two repairs of a loaded save (`station::mend`, `Kingdom::land_stranded_armies`), which the original does not have, still only count. `PeasantMob_Tick` frees a mob under 30 men (`00460000.c:4122`); ours had no such rule until C347. The job deal in `Transport_Deliver` is C350.
Tests: `units_tick/tests/tests/recount.rs`, `seam/battle.rs` and `defence_sweep.rs`, each ablated.

**C353 — A man notices an enemy beside him only at his own height, and not while he stands on the field's edge (#498).**
`Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959-2966`) looks at the eight cells round a man in facing order. It wants an enemy by owner on a cell of the man's own height, answers nobody for a man on the outermost row or column, and tests no troop type `[V]`. Ours tested neither height nor edge, passed over siege engines, and looked in the order of `Melee_FindAdjacentEnemy` (`0x00494E3F`), whose caller is a state nothing is seen to set `[I]` (`docs/bugs.md` D44). `enemies_beside` is now the one scan, for men, engines and pots.
A duel still starts one level up or down, when the man's own way leads onto the enemy's cell (`Cell_TryEnter`, `0x00490A44`) `[V]`.
A man rarely gets beside an engine `[I]`: its eight cells carry `0x80`, which no man may enter (`00490000.c:286`) `[V]`. In 72 of our sieges, swordsmen sent at one to three rams came within two cells of a ram every time and never beside one, both before and after this change.
`[D]`: an idle man and an archer in range of his target who was not just ordered (#527) still meet an enemy man beside them, and an enemy already fighting has his duel started over, where the original leaves him to it (`00480000.c:6489`, #527); a dying man is passed over; a pot has its own check, after the men; an engine looks for nobody, and an archer still closing on his target, or whose target is gone, looks for no engine. The idle man, the man just ordered (who meets nobody, #492) and the archer in range leave an engine alone, as in the original `[V]`.
Under Modern controls `keep_men_on_the_flag` leaves a man to his duel when his live opponent is beside him at any height `[I]` ours: with the height test in, a duel across one level would have read as one whose opponent had gone.
Castles taken, before and after. The AI attacking, 60 army sizes a row: levels 1 and 2 with catapults, all 60 each time; level 3 with catapults 57 and 57, with a tower 59 and 59; level 4 with catapults 53 and 53, with a tower 50 and 50. A player's army sent at the flag, levels 0 to 2, each control scheme, 30 sizes each: all taken before and after, except Classic at level 2, 26 and 27. One Modern order at the level 0 flag, 40 armies without a ram and 40 with one: 80 fell before, 79 after.
Tests: `runner/movement/tests_notice.rs`, `runner/modern_castle_tests.rs`, each ablated.

**C350 — A delivered cart lays a pasture and deals the county's jobs at once (#507).**
`Transport_Deliver` (`0x004296B5`, `00420000.c:3546-3557`) adds the cargo, calls `County_EnsurePasture` (`0x0046921D`) when the county now has any cattle, then runs `Herd_UpdateCrowding`, `Ration_Apply`, `County_RefreshEstimates`, `Labour_Allocate`, `Ration_Apply` and `County_RefreshEstimates`, and frees the cart `[V]`. Ours stopped at the crowding. The test before the pasture reads the county's herd, not the cargo, so a cart of grain also lays one for a herd with no pasture `[V]`.
`labour::settle` is the run from the crowding to the last estimate. `Merchant_Trade` (`0x004284CE`, `:3171-3176`) ends in the same six calls `[V]`; our `trade::settle_county` runs `land::herd_preview` in place of `County_RefreshEstimates`, so it does not write how many people each job can use: #521.
Tests: `units_tick/tests/tests/delivery.rs`, each ablated.

**C347 — A peasant mob under 30 men leaves the map (#499).**
`PeasantMob_Tick` (`0x00465486`) opens with `if (menTotal < 0x1E)` and frees the mob with `Unit_Free` (`0x0046F0A9`), standing or walking; `Army_Tick` (`0x0046521F`) has no such test `[V]`. Ours carried the 30 in `mob_destroyed_below_men` and never read it. `Kingdom::tick_units` now tests it before the unit moves, and recounts the county troops as `0x0046F0A9` does. A revolt takes 30% of the county (`County_RaiseRevolt`, `0x004AC185`), so one in a county of fewer than 100 people leaves no mob.
The one revolt in the hundred-turn England game is in a county that small, so `long_game/england.rs` now expects no mob on the map.
Tests: `mob/tick_tests.rs` and `units_tick/tests/tests/recount.rs`, each ablated.

**C306 — An Options page with rows of ours centres its box on the map area's height.**
The maintainer, playing the nightly full screen at 3840 × 2160 with Wide screen on: "The menus are
not vertically centered" (#115). The original places each Options box at a fixed `Ui_DrawBoxStyle1` (`0x004093E0`) y:
0x90 in `Screen_DisplayOptions` (`0x004152EA`), 0x60 in `Screen_AdvancedOptions` (`0x00414F68`)
`[D]`. Its boxes are short, and these sit near the map area's middle. C283 and C290 grow Display
and Advanced downward by the divider and the rows of ours, so with C291's zoom row Display ran from
y 144 to the frame's last line, and Advanced to 460. **Now** `Page::lift` centres a page carrying rows
of ours (and our bugs page) on the map area's height, y 24..474 (`NEAR`) `[D]`: Display, Advanced,
and Help since C301's *Tips once* row. Sound, the original's own (`0x0041515C`), keeps its literal. The machine owns the placement: `Screen::origin_y` moves the
page down, `Canvas::origin_y` draws it there, and `Event::map_y` maps the pointer back, as
`Placement` does across (C286). The frame is 480 lines at every size, so the box sits at the same
place in a 640 window and at 4K; at 4K the frame's bars do not move it. Test: `ours_rows_tests.rs`
`a_page_with_rows_of_ours_sits_centred_on_the_map_area_and_its_rows_answer_there`, ablated.

**C307 — The battle overview shows the view as an outline, and a held press on it moves the view. Ours, behind one switch.**
Issue #169; the maintainer, in a battle with Modern controls on a wide screen: *"I cannot 'click and
drag' the battle minimap as I would expect in an rts, I want the 'white window' that shows me what I
am currently seeing"*. **The original has neither.** `Overview_DrawRows` (`0x004BC51A`) draws 2 × 2
cell frames and no line (C192) `[V]`. `BattleMap_Click` (`0x00432443`) runs from
`Screen_FrameInput`'s epilogue on `g_mouseLeftPressed || g_mouseRightPressed` (`00420000.c:7702`):
a left press with men held (`DAT_00553078`), no oil-only selection (`DAT_0053E8BC`) and the battle
running (`DAT_0053F238 == 0`) is `Battle_OrderSelection(x, y)`; any other press is
`cam = (x − 7, y − 7)` and `FUN_0047ED34`'s clamp `[V]`. It reads no held button, so one press is
one jump. On the campaign map `Minimap_Click` (`0x0043253A`) answers the left press only: off
screens 5 and 6, a pixel of `g_minimapCounty` whose county has a town tile selects the county and
runs `Map_CentreOnTile` on that tile, and any hit in the raster returns 1, which drops the screen
to 0 `[V]`.
**The outline**: `battlefield::view_box`, the overview's pixels over the cells the camera draws,
`cam + Wide::first() ..= cam + Wide::last()` across and `first_row() ..= last_row()` down, a
part-column counted, cut to the 80 cells, two pixels a cell. It reads the same `Camera` the field is
drawn from, so it follows the scroll, C300's width and C291's zoom; past a 1440 frame zoomed out it
is the whole panel across. One pixel in index `0x20`, the drag band's own (`Battlefield_DrawBand`
`0x0041298A`), which is white in `t32_bat1.256` and `t32_stn1.256` `[V]` by reading both. No art.
**The drag**: a left press on the overview that *looks* sets `LiveBattle::pan`, and while it is set
each pointer move runs `look_at` on the pointer's cell (off the panel, the nearest cell), which is
the press's own `− 7`: at 640 the outline's middle is the pointer's cell, wider or zoomed out it is
within a cell of it. The release ends it. A press that *orders* holds nothing: Classic's ordering
press above, and Modern's armed attack-move (C272). So:

| | press on the overview | held and moved | release |
|---|---|---|---|
| Classic, men held, running | the original's order | nothing | nothing |
| Classic, otherwise | the original's look | the view follows | ends the pan |
| Modern, `A` armed | attack-move, as C272 | nothing | nothing |
| Modern, otherwise | look, as C272 | the view follows | ends the pan |

Modern's right click on the overview is still its move order. While a pan is held the right click
does nothing, the release is not Classic's `Battle_OrderClicked` (`0x0043C57D`) order, and the
pointer at a frame edge does not scroll (`Map_ScrollStep`): a drag sends no command. `pan` and
`cam` are per seat, out of the digest and the save (`docs/netcode.md`).
**The switch**: `Prefs::minimap_view`, `MinimapView=` in `prefs.ini`. Unset, it is on with Modern
battle controls and off with Classic, so a Classic seat's panel is the original's; a press on the
row makes it the player's own choice from then on. Display was full (C291), so its fourth row of
ours is now the button *Battlefield view*, which opens a page of ours over Display's own box: *Zoom out (Z)*
(C291's row, moved) and *Minimap box, drag*. The presets (#133) own it: Enhanced on, Classic off.
**Left out: the campaign minimap.** Its raster is a drawn picture and no projection of the tile
plane was found that places a view on it `[I]`: the original needs none, since `Minimap_Click` goes
through the county's town tile. A drag there would also fight that press, which selects a county
and centres on its town, not on the pointer. Both are in #229.
Tests: `screens/battlefield/pan_tests.rs`, `tests/options/widget_tests/battlefield_page_tests.rs`.

**C337 — A skirmish siege is fought at the castle its list row names (#460).**
`Battlefield_BuildCastle` (`0x0047C4BA`, `00470000.c:5130-5137`) reads row `DAT_0056D590` of `stnfiel2.pl8` under `DAT_0057A0F0`, and `Battlefield_ReadStructureLayer` (`0x0047CEC1`, `:5371-5389`) its markers from the same file `[V]`. Ours read rows 0 to 4 from the campaign's `stnfield.pl8` and raised our stand-in castle for rows 5 to 14.
The row was also taken for a castle level. `DAT_0057C910`, wood or stone, is `DAT_004D4B58[row]` in a skirmish (`FUN_0043D929`, `00430000.c:8053`) `[V]`. It picks the structure table (`00470000.c:5221`) and the castle's sheets (`Battle_LoadAssets`, `00490000.c:3828`). Rows 2 and 3 were stone in ours and are wooden.
The file and the two tables check each other: built wooden or stone by `DAT_004D4B58`, the rows with a cell flagged `0x40` are exactly the seven where `DAT_004D4B18` is 1 `[V]`.
`Siege_LowerDrawbridge` (`0x00496B9F`, `00490000.c:2702`) asks `DAT_004D4B18[row]` and returns without a message. The button (`Battle_GateButton` `0x0043BBE7`, `00430000.c:6824`) says *No drawbridge!* only for rows 0 to 2, so rows 3, 4, 7, 8 and 14 refuse in silence `[V]`. Ours answers the same; the battle screen does not show the button's messages at all, which this leaves alone.
`Order_ToCastleObjective` (`0x0048BFF9`, `00480000.c:4897`) tests `DAT_0056D590 == 13`. A skirmish castle now carries its row there. The campaign's castles hold 13 in ours. The original's campaign holds the last skirmish row picked, or 0 (`00490000.c:3273` clears it on the way back to the title) `[V]`. At levels 1, 2 and 4, which start with no gap in the wall, mode 0 of that order (the attackers and the garrison's archers) goes to the keep in ours and, unless that row was 13, to `DAT_00553EE4` in the original, beside the first wall block of the raster `[V]`. Ours is `[D]`: it is older than this entry and is kept, since what changing it does to campaign sieges was not measured.
The save format is unchanged. `castle_index` was 13 in every skirmish before this, so a 13 there at any other row marks a siege saved on the old castle, or a new one on our stand-in, and either keeps the campaign's sheets and bridge `[D]`; row 13 is stone with a bridge either way.
One AI siege of each row (400 men, two catapults and a ram against 60 archers, one seed, 60,000 frames): the castle fell at rows 0 to 4 and 10 and held at 5, 7, 9, 11, 12 and 14. Rows 6, 8 and 13 had no end. C330 describes sieges with no end at the campaign's castles; whether these three stop the same way was not looked at.
Tests: `l2-sim/tests/castle_layout/skirmish_tests.rs`, `l2-game/tests/setup/skirmish_castle_tests.rs`, `l2-game/tests/siege_picture/tables_and_sheets.rs`, each ablated.

**C348 — The skirmish page draws the battlefield that Go opens (#500).**
`FUN_0042051C` (`0x0042051C`, `00420000.c:119`) and `FUN_0042150B` (`0x0042150B`, `:510`), pages 12 and 13, call `Overview_Step(0x50)`: the battle's overview of all eighty rows, at (0x1D2, 0x0B), from the `t2x*` sheets `FUN_00498DCB` (`0x00498DCB`, `00490000.c:4031-4046`) loads `[V]`. Ours left the space empty.
`FUN_0042B9C4` (`0x0042B9C4`) builds the field when the page opens and on each new category, row or file. Go builds it again (`Battle_Start` `0x004778A0`, `00470000.c:3148-3157`), from the next random numbers: the same map with other grass `[V]`. Ours builds both through `SetupScreen::raise_field` from one seed, so the picture and the battle match to the cell `[D]`.
The swap (`FUN_0043DD83`) and the handicap (`FUN_0043DAF3`) do not build it `[V]`. Our field's seed is the category and the row alone `[D]`.
`FUN_00434174` (`0x00434174`, `00430000.c:1391-1398`) builds a picked file's field and neither loads its sheets nor clears `g_battleIsSiege`. After the castles the original's picture keeps the castle's sheets, and Go opens the castle of that row and not the file `[V]`. Ours shows and fights the file, since that is what was picked `[D]`; `docs/bugs.md` N500.
`Battlefield_BuildCastle` ends in `Siege_RestoreCastleDamage` (`00470000.c:5344`). When the last campaign battle's county has a damaged castle, `FUN_004AEA70` (`0x004AEA70`) lays that county's cells from `castles.dat` over the field `[V]`, so a skirmish castle can show and be fought in another castle's ruins. Ours restores the scores at Go and not the cells, there or in the picture `[D]`.
The multiplayer page 11 draws the picture too (`FUN_00420630`, `0x00420630`, `:160`) `[V]`. Ours has the lobby in that page's place and draws none `[D]`.
Tests: `l2-game/tests/setup/skirmish_field_tests.rs`, each ablated.

**C308 — The picture is painted when it changes, on any wake of the loop, and the frame is made RGBA by rows on several threads (#223).**
A player at 3840 x 2160, 240 Hz, wide, zoomed-out battlefield: the troop selection box trailed the
pointer. Two causes, both measured (`LORDS2_REMOTE`'s `timing <name>`, `frame_log.rs`; the numbers
are in the pull request, not here). `Canvas::to_rgba_at` wrote the 3840 x 1920 buffer one logical
pixel at a time on one core, longer than a tick, so the battle was presented at well under the
tick rate. And `about_to_wait` redrew only when a 16 ms tick was owed, so a pointer move waited for
the next tick whatever the display's rate. `App_WinMain` (`0x0040E9AB`) draws on every idle pass
with no wait `[V]` (`clock.rs`), so a tick-bound picture was ours, not the original's.
**Now.** `screen::repaint::Repaint::wake` is the loop's one rule: a dirty picture asks the window
for a redraw on any wake, tick or not, and `App::present` draws it when the redraw comes, from the
state of that moment, so each display frame shows the latest pointer. A window that is sent no
redraw for `HIDDEN_TICKS` is drawn on the tick as before `[I]`. `l2_view::rgba` builds each logical
row once and copies it down, a fine block as `k / FINE` copies of its plane pixels, across up to
four threads; `rgba_tests.rs` keeps the per-pixel rule and holds the two equal at every scale.
The buffer is fitted on every redraw: before, a tick's redraw skipped `fit_buffer`, and a
zoomed-out field stayed at the frame's 480 lines until a pointer event fell between a tick and its
present. Ticks, commands and the digest are untouched: no tick runs in a paint, and
`screens/battlefield/frame_tests.rs` holds a drag's selection, outbox and runner hash equal
however often it is painted.
**Left alone.** The pointer reaches a screen in frame pixels (`input::window::to_canvas`), so at
2160 lines the box corner moves in 4-pixel steps of the screen (#157 draws the interface finer).
Edge scroll and W/A/S/D pan step on `Map_ScrollThrottle`'s interval (`0x004BBBE3`) `[V]`, on the
tick, as the original. A battle frame at 3840 x 1920 still costs more than a 240 Hz frame: the
field is repainted whole each time; a cached field layer is #237.

**C334 — A route never climbs to level 5 from below 4, and a man's step asks for the pot, then his route, then his target (#438).**
Five leftovers of the #399 and #400 reviews, each read off the decompilation:
`Path_Search` (`0x0047095E`), `Path_LineIsClear` (`0x004710F2`) and `Path_Extract` (`0x00472392`) compare two levels and allow a difference of 1 `[V]`. Only the step has the exception for level 5 (`Cell_TryEnter`, `0x00490A44`) `[V]`. `Grid::step_allowed` had it too, so a route could be planned up a cliff.
`Path_Extract` answers 0 for a cell the search did not reach and 150 for a route of 150 waypoints, and only the 0 adds to `barred` (`00480000.c:6544-6558`) `[V]`. C330 fixed this; the 150 has its own test.
It also answers 150 for a cell beside the man (`00470000.c:1052-1054`) `[V]`. Any man gets no route and waits 100 frames; C330 covered diggers alone.
`BattleMan_Step` (`0x0048F1DD`) asks `Melee_AdjacentEnemyDir` before it sees that a man has arrived (`00480000.c:6416-6430`, `:6601`) `[V]`, so a man who arrives beside a pot of oil strikes it. A man already idle does not: `BattleMan_StateIdle` (`0x004832EA`) never calls the step `[V]`. We carry no walking state, so idle is read as on his target, no crossing just ended and no route `[I]`.
`BattleMan_StateCloseToAttack` (`0x00484BF9`, `00480000.c:1999-2010`) gives an archer with nothing left to shoot his own cell as target and runs the step, which follows a route before it looks at the target `[V]`. He walks his route to its end, spends it, and is idle on the next frame. Ours stood him at once with the route still held.
In that state the step returns on the frame a crossing ends, before it decides (`noInterrupt`, `00480000.c:6404`) `[V]`; ours decided on that frame.
The first step after an order sees no neighbour: `Formation_SendFigure` sets figure `+0x18D` (`:3920`), `Melee_AdjacentEnemyDir` answers 8 while it is set (`00490000.c:2959`) and the step clears it (`00480000.c:6420`) `[V]`. `Fighter::just_ordered` holds it, in bit 7 of the `polar` byte, so an older save reads 0.
AI sieges of the shipped castles, 60 seeds of 60,000 frames for each of levels 0 to 4 with catapults and with towers, 400 men, two rams and two engines against an AI's 150 men and 3 pots (not C330's armies, so not its counts). Levels 0 to 2: all 360 taken, before and after. Castles taken at level 3 and 4, before and after: catapults 50 and 33, now 52 and 44; towers 48 and 30, now 48 and 45. Sieges with no end: 52 before, 34 now. Measured on `main` with #482 and #489 in. The counts do not show which change did what.
Left alone, each outside #438: ours clears `barred` when a route is found, the original when a step begins (`00480000.c:6582`) `[V]`. A siege engine in state 12 decides on its landing frame `[D]`; the original's step returns on that frame (`00480000.c:1880`).
Tests: `runner/movement/tests_step_order.rs`, `pathfind/tests_part.rs`, `pathfind/tests_extract.rs`, each ablated.
Followed up (#492): a man ordered away from an enemy man beside him takes his first step, as one leaving a pot does. Ours looked for enemy men with `+0x18D` set. And the man left behind caught him in the same frame when the man left behind had the earlier record: `BattleMan_StateMelee` (`0x004831D8`, `00480000.c:1399-1401`) writes state 8 and returns `[V]`, ours went on to look for an enemy. An enemy still beside him after that step catches him, and a new order to a man in melee gives him that first step again: `Formation_SendFigure` (`0x00489B8D`) has no test for state 4 `[V]`.
Measured before and after, on `main` at `5eea5c9b`. Field battles on a blank field, a player's 24 men against 24 of the AI's, 200 armies: ordered back and forth out of the fight the player wins 121 and loses 9, now 132 and 2; ordered once, 89 and 24, now 104 and 18; the rest had no end by frame 40,000. AI sieges of the shipped castles, the garrison of 600 to 942 men given no orders, 20 armies without knights and 20 with 100 to 176 knights. Taken, without and with knights: level 0, 0 and 12, now 0 and 11; level 1, 0 and 19, now 12 and 17; level 2, 9 and 20, now 8 and 20. No siege at level 3 or 4 ends by frame 30,000, before or after. Sieges of a small garrison (360, C351's armies): 339 taken, now 335. The original was not run on these `[I]`.
Modern controls `[I]`, ours: every 16 frames a unit ordered at the keep's flag sends it a man (#239). A man chasing is now passed over while an enemy is beside him, as a man in melee already was, or the order would walk him out of the fight. One Modern order at the flag of a palisade, 160 armies without a ram and 160 with one: the mean of the defenders left is 90 without and 96 with, now 88 and 89; the attack fails in 3 of the 320, now in 7, which may be chance in this sample. The two tests in `castle_layout/flag_tests.rs` took twenty armies that differed only in swordsmen. Neighbouring sizes fight much the same battle: of 240 such armies none scored 0 before (the flag never fell, or no defender was left) and 35 do now, 16 of them failed attacks. Both tests failed on this change, 77 left where they want 85 and 65 where they want 67. They now vary peasants and garrison too.
Tests: `runner/orders/tests_leave.rs`, `runner/modern_order_tests.rs`, each ablated. `tests/siege/outcomes.rs` fields no knights where it wants a wall brought down: a knight ordered out of a fight reaches the keep first.

**C313 — Escape over an open yes/no box answers it No. Ours; the original locks.** Superseded by C316: this is now the fixed setting.
Issue #284; the maintainer: *"if I hit escape multiple times it will "stack" exit the game dialogs
instead of just closing the one open (or doing nothing after the first escape)"*. **The original
does neither.** `App_WndProc` (`0x004B29BE`) `case 0x1b` (`004b0000.c:1914-1916`) calls `Menu_Quit`
on every Escape in a game, and `Ui_OpenConfirm` (`0x0040E6F2`, `00400000.c:8019`) saves `g_screenId`
with no check for a box already open, so the box becomes its own return screen and No never leaves
it `[D]`: N14 in `bugs.md`. Ours pushed a second `Confirm(Quit)` per key, which is not the original
either. Now `Machine::handle_event` opens no exit box while a `Confirm(_)` is on the stack and
`ConfirmScreen::handle` takes the key as the thumb down, on every yes/no box. The lock is not
reproduced; its switch waits for the bug-fix menu (`bugs.md` §6). Tests: `confirm_box.rs`
`a_second_escape_closes_the_exit_box_and_opens_no_other`,
`escape_over_another_yes_no_box_answers_it_no`, ablated.

**C335 — A man at a castle wall is in a state of his own, the original's 6 (#442).**
#442 supposed that our man hit the wall at his step rate. Measured, he hit it on every frame: a man whose step is refused stays free to step, so he tried again each frame `[V]`. The missing state made five other differences, each `[V]`:
`BattleMan_Step` (`0x0048F1DD`, `00480000.c:6436-6440`) only writes state 6, and `BattleMan_StateAttackWall` (`0x00483A88`) hits from the next frame. Ours hit on the frame he met the wall.
The handler leaves state 6 when none of the man's own four neighbours is standing wall. Its three `Cell_NeighbourHasSurface` calls look like north, north-east and north-west, but all pass his own cell offset (`0x00483BB6`, `0x00483C0F`, `0x00483C69`). So a man who meets a wall corner to corner hits every other frame. Ours hit every frame.
State 6 looks for no enemy and picks no new target. A man at a wall is drawn off by an enemy who attacks him, by an order, or by his unit joining a fight (`BattleUnit_JoinMelee`, `0x0048F079`). Ours turned on any enemy who came beside him.
`BattleMan_NextPathDir` (`0x00491A34`, `00490000.c:814`) uses up a waypoint when it is chosen, also when a wall is what he meets. Ours used it up only on a step, so a man at a corner went for the same waypoint again after each hit.
`BattleMen_SwapPlaces` (`0x0049005F`, `00490000.c:50`) never swaps a man in state 6. Ours let a friend pull him off the wall.
The state he came from (`delayState`) is kept with state 6, as save tags 8 to 11; older saves load. An older build cannot load a battle saved with a man at a wall.
Castles taken by the AI in 16 seeds of 40,000 frames, the same before and now in all ten rows (levels 0 to 4, each with a ram and either two catapults or a tower): 16 of 16, except 15 at level 3 with a tower and 12 at level 4 with a tower. Many seeds replay the same siege. The median length moved by at most 7%.
The result of a Modern army sent once at the flag of a palisade varies widely with its size. Over ten sizes, 80 to 170 swordsmen, the mean number of the 160 defenders left when the flag falls (0 when it never does) went from 121 to 99 with a tower, and from 125 to 120 with a tower and a ram; in one of the ten the tower's army never takes it, before and now. Single armies range from 10 to 151 where the flag falls, so the change may be chance `[I]`. The two tests of it in `castle_layout/flag_tests.rs` set a minimum for one army size and now set it for the mean of the ten (of twenty since C351, of 160 since #492).
Save `VERSION` is not raised: a new state tag was added the same way for the ram's state 14. Two builds with one package version but either side of this change cannot share a network battle, as with any change to a battle rule.
For men the original cannot tell an attack on the castle from a move: a click makes one order (`Battle_OrderSelection` `0x0043C634`, `BattleUnit_Order` `0x00479E90`) and a man hits a wall because his next step runs into it (`Cell_TryEnter` `0x00490A44`) `[V]`. Only a catapult differs: sent at a cell of elevation 1 to 3 it stands and fires (`00480000.c:3910-3917`) `[V]`. Classic keeps that. Modern tells them apart by where the order points, at the maintainer's request `[I]` ours: a man sent at a wall, a rampart, a raised drawbridge or the keep keeps hitting; a man sent anywhere else turns to an enemy beside him (`runner/modern_flag.rs`, `docs/battle-controls.md` §3).
Tests: `runner/modern_castle_tests.rs`, `runner/combat/tests_wall.rs`, `a_bow_unit_held_up_at_a_wall_keeps_its_target`, each ablated.

**C346 — Closing the letter that ended the game always ends the game (#496).**
In a network game a new season closed the "Defeat!" film early and put the loser back on the map. The next lord's fall then wrote the outcome again, and the loss became "still playing".
In the original no season turns under that film: `DAT_004E31B0[0x22]` stops the ticks in both modes, as `DAT_004E3240[0x0E]` does under the letter, and `Smk_OnFinished` (`0x0042E060`) leaves the session when the film ends `[V]`. A network world of ours cannot wait for one seat, so neither a season nor another lord's battle prompt closes or covers the film or screen `0x1C`, and the prompt does not cover an open letter that ended the game `[D]` (`tick_gate::ends_the_game`, `Machine::wind_turn`).
`Msg_Dismiss` (`0x00476768`, `00470000.c:2467`) sets `g_screenId = 0x1C` whoever calls it `[V]`. Three callers of ours dropped that: `Msg_Pump` (`0x00472E46`) under another screen, the turn clock, and End turn. All three now go to `0x1C`.
End turn and the clock depart from the original `[D]`: `Turn_End` (`0x0043AC23`) dismisses the letter and then, unless this seat's turn has already ended (`aiStep` 999), runs `FUN_0043AD25` (`0x0043AD25`), whose `g_screenId = 0` puts the map back `[V]`. The outcome stays set there until a letter closes, and another lord's letter clears it (`00470000.c:2032`), so the loser plays on. Ours ends the game.
The end of the season no longer tests the outcome; the original has no such test `[V]`. It had ended the game under a "Defeat!" letter nobody had closed.
The thumbs on a question and the capture film still drop the end screen. `[I]` No question opens with the outcome decided, except in a game loaded from a save written while the ending was up.
Tests: `messages/letter_ends_the_game.rs`, `net_game/game_over.rs`, `screen/machine/ending_tests.rs`, `tick_gate.rs`, each ablated.

**C311 — One owner for the castle link; a garrison is never picked, ordered or half-linked.**
A player's report: units inside a fort's garrison could be selected on the map and shown a march
path that never moved; the original never selects a garrison from the map. The cause was that
nothing owned the link. Unit `+0x198` and county `+0x1BC` were written by hand at about ten
production sites and sixty test sites, and the gap showed in five places. **Pick:** `MapScreen::unit_at`
scanned every unit and gave the Ctrl+D garrison marker a hit box, and sent a transport into a march;
`Map_Click` (`0x0043CE1A`) acts on kind 1 and 3 only, and `Map_ResolvePick` (`0x0046D5FE`) reads
`g_tiles[corner].unit`, which `Unit_LinkToTile` (`0x0046EDDF`) never sets for a garrison. **March:**
`Game::order_unit_move` accepted a garrison and cited `0x004A7EEC`, inside `Siege_Prepare`; the order
is `Unit_OrderMove` (`0x004A98FE`), which also calls `Siege_Break` (`0x0043B917`) and writes `+0x152`.
**Exit:** `Kingdom::evict_garrison` was a second `FUN_00437535` with its own tile search, a `+0x19A`
clear, no recount and a sortie report nothing read. **Death:** `unit::destroy` never cleared `+0x1BC`
(a mutiny left a castle naming a freed slot) and cleared every besieger's `+0x199`, where
`Army_Destroy` (`0x004AA039`) clears none. **Load:** the #59 repair existed because a save could hold
a half-link.
*The station.* `l2_kingdom::station` owns `+0x198` (`Posting`) and `+0x1BC` (`Keep`): private
fields, `pub(crate)` on `Unit` and `County`, and `station/tests.rs` fails on a write anywhere else.
The invariant: a keep names a kind-1 army whose posting names that county, and the reverse; a
garrison has no path (`+0x14C` is not tested: `Army_Split` `0x00437FD7` writes 2 on a garrisoned
parent, so a save taken after a garrison split loads). `Garrison` and `FieldArmy` handles come only from
`station::garrison`/`garrison_of`/`field_army` and are used in the statement that takes them. The
transitions are the original's: `enter` (`0x004A79A3`), `leave` (`0x00437535`), `step_out`,
`vacate` (`Battle_ReturnToCampaign` `0x004AB383`), `detach` (`0x004AA039`'s link half), and
`restore`, the one door for loaded and built state. The siege bytes `+0x199`/`+0x19A` stay plain
fields: the original lets them go stale and `Siege_StartPhase` clears them a phase later.
`Units::at` and `link_to_tile` share one rule, `Unit::is_linked`. `Kingdom::march` is all of
`Unit_OrderMove` but `+0x156`..`+0x158`, written and read by nothing. `Pick::resolve` ports
`Map_ResolvePick` with its quadrant snap ([I]: the corner is the county's first castle or town tile;
we carry no part nibble), and `MapScreen::pick_at` adds C57 and C58 for both buttons.
*Fidelity.* Closed: C226's combine timing (asked at order time as 10/5, merged on arrival by
`Unit_EnterOccupiedTile` `0x004658C1`, and the 0x11E town refusal no longer skipped); the 10/13
*"Lift the siege?"* prompt (`Panel_MoveButton` `0x004371CE`); a march that never lifted a siege; the
AI's own exit search and its unraised sortie (`FUN_004A60B9` now sorties through
`MoveReport::sorties`); `destroy`'s besieger clear; transports answering a march click; the quadrant
snap; the info panel's private flag blanking. Closed by the oracle re-read of the branch
(`docs/oracle-checks/garrison-lifecycle.json`): `Army_Combine` (`0x004AA181`) is ported whole, so a
merge adds the three engine records, points the besieged garrison's `+0x19A` at the survivor
(L2.eng 275's *"join with the existing siegers"*; ours used to drop the siege) and ends
`Army_Destroy(from)`, giving back the name and the wage; a second band at the castle gate is
`CastleArrival::TwoMercenaryBands` (sync tag 5), posting group 167 and recounting as `0x004A79A3`
does, where ours refused in silence; `Army_Starve` (`0x004ACE5E`)'s fifth season is
`Army_Destroy`, not a bare slot free; `Map_Click`'s merchant arm tests the clicked tile's county;
`Army_GarrisonApply` no longer writes `+0x10` (check-59's mismatch); and the no-dialog
`MoveOrder_Confirm` record is written before its 0x11E test, as the original's is.
`unit::destroy` now ends with `Unit_Free` (`0x0046F0A9`)'s two calls, `Mercenary_Release`
(`0x004AC6FE`) and `Army_RecountCountyTroops` (`0x004AD6C0`), so the band of an army that dies in
battle, a mutiny, starvation, a merge or with nowhere to stand is free for hire again, where ours
kept it out of play for the rest of the game; the band table is passed wherever `ArmyNames` is.
That exposes the original's B309, reproduced behind `Quirk::MergeFreesMercenaryBand`.
Correction (#295): `auto_resolve` still dropped the loser's band without freeing it; it now
releases a band that has men, as `Battle_AutoResolve` (`0x004AAD07`) does `[V]`.
Added:
`step_out` skips `FUN_004A60B9`'s repeat `+0x1BC = 0` (docs/bugs.md N310); a computer lord's
`FUN_004A60B9` sortie that asks ends the frame before the unit sweep, where `0x004B99C0` runs
`Turn_Tick` and the sweep (`0x004650B0`) in one tick and the sweep stops only on `DAT_0050a49e`,
which it zeroes first, because ours holds one question at a time and a battle the sweep met behind
it was settled unseen; an original save is refused when two armies claim one castle, a `+0x198`
names a unit that is not an army or a county off the map, or a garrison carries a path;
`Army_GarrisonApply` writes none of these, and the importer derives the keep from the armies;
`vacate` clears `+0x198` beside `+0x1BC` in a call that destroys the army anyway; #160's claim for
`MoveUnit` names its merge target; the sound director takes a move of more than one tile as
`FUN_00437535`'s silent jump, so `step_out`'s repeat exit stays silent.
*Deleted:* `ownership::hand_off`, `conquest::{leave_castle, garrison_apply, repair_garrison_missions}`,
`Kingdom::evict_garrison` and `Eviction`, `CombineArmies` (command tag 1 retired), `Contact::Blocked`
(sync tag 4 retired), `Game::combine_ask`. Kingdom save `VERSION` 39 appends `+0x152` by slot in a
last section, `merge_targets`, and checks the pair on load. A 37 or 38 save still loads (C239 as
amended by #214): `station::mend` gives a garrison on its castle tile mission 5 and no path, turns
out one off it as #59's repair did, and derives every keep from the postings, the castle's own
named army first. `saves::write` and the autosave ask `save::link_check` first and refuse with
`Error::Unsaveable`, so a broken link never overwrites a good save; `Ai_RunMission` (`0x004A57AC`)
has no garrison test, so an imported garrison whose `+0x1A` is not 5 is marched like a field army
[V]. `PROTOCOL_VERSION` 11. Every army now leaves
the slot array through `unit::destroy`; only a transport's delivery and capture free a slot
directly, as `FUN_0046F0A9` does in the original.
*Oracle.* New `call` emits at the single owners: `Army_GarrisonApply` (`0x004A79A3`),
`Army_LeaveCastle` (`0x004374C4`), `Army_Destroy` (`0x004AA039`), `Army_Combine` (`0x004AA181`),
`MoveOrder_ConfirmGarrison` (`0x004A9372`), `MoveOrder_ConfirmSiege` (`0x004A960F`),
`MoveOrder_ConfirmCombine` (`0x004A975D`), and `MoveOrder_Confirm` (`0x004A983B`) on the dialog
answers, so `tools/oracle/trace-diff.js` now compares those calls.
Tests, each ablated: `station::tests` (the source scan; `restore_derives_the_keep_from_the_posting`,
`restore_refuses_two_garrisons_of_one_castle`, `restore_refuses_a_garrison_with_a_path`,
`a_garrison_is_not_on_its_tile`, `a_save_whose_castle_names_nobody_is_refused`,
`a_garrison_split_this_turn_still_saves_and_loads`);
`destroying_a_garrison_empties_its_castle`; `tests/garrison_ai.rs` (the AI sortie, the step-out);
`a_human_army_walks_over_its_own_unless_ordered_to_merge`, `an_army_ordered_onto_its_own_merges_on_arrival`,
`a_march_lifts_the_siege_of_the_army_it_moves`; `marching/garrison_prompt.rs`
(`a_garrison_is_refused_a_march_order`, `only_a_garrison_can_leave_a_castle`,
`clicking_a_garrisoned_castle_throws_its_switch_and_picks_no_army`,
`right_clicking_a_garrisoned_castle_opens_the_tile_panel`);
`the_move_button_asks_to_lift_the_siege_and_the_march_lifts_it`; `marching/merging.rs` (three);
`map/tests/picking.rs` (`every_quadrant_of_a_castle_resolves_to_its_corner`,
`clicking_your_transport_starts_no_march`, `a_merchant_is_traded_with_by_the_county_of_the_tile_it_stands_on`);
`unit/tests_part/tests/combine.rs` (`the_absorbed_army_is_destroyed_and_its_name_given_back`,
`a_besieger_merged_into_another_army_keeps_the_siege`, `a_merge_adds_the_siege_engine_records`);
`an_army_with_a_band_is_turned_away_from_a_garrison_with_one_and_told_why`;
`a_besieger_that_starves_to_death_frees_the_garrison_it_held`;
`a_garrison_keeps_the_county_byte_it_arrived_with`; `an_ai_sortie_that_asks_stops_the_frames_sweep`;
`a_march_that_names_a_rivals_army_to_merge_is_refused`; `a_jump_of_more_than_one_tile_is_silent`; `a_destroyed_army_frees_its_band_for_hire`,
`a_destroyed_army_leaves_its_countys_troop_count`; `tests/quirks/counties/b309_merge_band.rs`;
`station/mend_tests.rs` (six); `tests/save/garrison_link.rs`;
`an_ai_garrison_with_another_mission_is_dispatched_like_a_field_army`.

**C315 — Classic or Enhanced: one choice sets our view settings, battle controls and bug fixes. Ours.**
Issue #133. The original asks nothing like it: `App_WinMain` goes from `Options_Load`
(`0x004AE1B8`) to the intro, and `g_options` (`0x0053F1E0`) holds none of these fields `[I]`.
**What a choice sets** (`game::Experience`), and nothing else:

| row | Classic | Enhanced |
|---|---|---|
| Wide screen (C282) | No | Yes |
| Battlefield view, Zoom out (C291) | No | Yes |
| Battlefield view, Minimap box, drag (C307) | Off | On |
| Video scanlines (C299) | On | Off |
| Battle controls (C272) | Classic | Modern |
| The original's bugs (`bugs.md` §6) | all kept | fixed, bar the entries named below |

**The fixes are the maintainer's list** (#133, 2026-12-13): Enhanced fixes every entry of the
bugs page but B1, B17 and B280 (B280 is `even_game_speed`), which it keeps; `game::experience::FIXED`
and `SCREEN_FIXED` are the list, and an entry added to the page later is kept by both choices
until it is put there. Classic keeps every bug and Classic controls `[D]`: the maintainer named
only Enhanced's side.
**The bugs page (Options ▸ Advanced) is kept between runs.** `Prefs::fixes` and `Prefs::screen_fixes`, written
as `Fixes=` in `prefs.ini`, a list of `docs/bugs.md` entry ids. Before this a fix lasted until the program
closed, so a choice asked once could not have held it. A new game and a hosted game take the
prefs' rules; a loaded save keeps its own. The screen fixes go with the prefs into every new
`Game` (`Game::keep_prefs`). The bugs page writes the prefs only while the game plays the
player's own set (`options::set_quirk`): a change made in a loaded save is that save's.
"In use" is read off the prefs, so over a loaded save it names the player's choice, not that
save's rules.
**A fix joining Enhanced does not strand the player who chose it** (#404, #437). `prefs.ini` also writes
`Experience=` (the card the rows read as when saved, or `Custom`) and `FixesFrom=` (`Enhanced` when the fix list
alone was Enhanced's when saved, or `Custom`). `game::carry_forward` runs at load: a list saved as Enhanced's and
within today's gets today's, whatever the view rows and the controls say, and only the fixes are written.
`FixesFrom=Custom` is left alone. In a file from before `FixesFrom=`, `Experience=Enhanced` is taken as Enhanced's list.
With `Experience=Custom` or no `Experience=`, the list is taken as Enhanced's only when it is exactly one of the three
in `PAST_ENHANCED` (2026-12-22 to 2026-12-24), and under `Custom` only when a view row or the controls differ from Enhanced's too.
`[D]` Two guesses remain where the file cannot tell. A list taken as Enhanced's may have had a fix switched off by hand, which is
switched back on. A `Custom` file whose other rows are all Enhanced's is taken as changed by hand; one whose list
was skipped for a changed view row before `FixesFrom=` existed, and whose row was then changed back, reads the same and misses the fix.
A later fix added to `SCREEN_FIXED` or `FIXED` needs nothing more.
**A skirmish takes the prefs' rules too** (`own_quirks()` written into the world's rules at `SetupScreen`'s skirmish start) [D]. Its battle, the bugs page and a save all hold that set, so a load plays it as any save does (#369). A skirmish saved before #369 loads with the world's rules it stored, not the player's.
**A pick in a game** sets the running game's rules too, by `SetQuirk` (`options::quirks_follow_prefs`).
In a network game it does not: the rules there are the host's (#300, `docs/netcode.md`), so
only the view rows, the controls and the screen fixes change, and the rule fixes wait for the
next game. The player's own set is `Prefs::fixes` (`Game::own_quirks`); `Link::own_fixes`
holds the same set while a host's is played, and a pick writes both.
**Left out, each for a reason.** Sharp text: the maintainer called it a failed test. WASD panning and tips once: on for everyone by the maintainer's
word (#155, C301). Keep mouse in game: it is about the desktop, not the game. Full screen: set
by neither.
**Where.** A new install is asked once, ahead of the intro, on a page of its own with Enhanced
lit; Enter, Escape or a right click takes the lit card, a click takes either. In a game it
is the sixth item of the Options drop-down, after the original's five, and a pick there leaves
the box open with "In use" moved. The ticks wait under the box as under every panel the
drop-down opens: `Sim_StepsThisFrame` (`0x004BB978`, `004b0000.c:7646`) `[V]`;
`turn_clock::screen_byte` gives it Display's 0x43 `[D]`.
**First start is a key, not the file.** `launch::install_dir` writes `prefs.ini` before the
question can be answered, so `ExperienceAsked=` records the answer; a file without the key is
an install from before the question and is not asked (`prefs::decode`). `tools/run/agent.sh start`
sets `LORDS2_FIRST_START=skip` unless given `--first-start`, so a scripted run in a new sandbox
still opens on the intro.
**Left alone.** The cards' pictures are two grey diagrams of the frame, not views of the
player's own map as the issue sketched. Under Xvfb a full-screen window keeps its opening
shape, so the frame does not widen there until Full screen is No; on a desktop it does `[I]`.
Tests: `game/experience.rs`, `game/fixes.rs`, `screens/experience_tests.rs`, `prefs_tests.rs`
`only_an_install_with_no_file_is_still_to_be_asked`, each with its ablation.

**C314 — A wide map picks its county from the original's 8 by 30 window. Ours (#343).**
`Map_DrawFrame` (`0x004050F6`) reselects the county with the most tiles in the lattice it draws,
8 columns by 30 rows `[V]` (`00400000.c:2828-2845`). C282 widened what we draw and the tally with
it: 14 columns at a 960 frame, so the selected county's head start of 30 counted for less and a
click on a village could open a neighbour's. `[V]` in play, a new Scotland game in a window that
gives an 853-wide frame with *Wide screen* on: a click on Fife's village opens `Village(7)`,
Angus's; with it off (640 wide) it opens `Village(5)`, Fife's.
**Ours `[D]`.** The map keeps the column the original's view would have, `MapScreen::orig_col`,
beside the widened view's own column, and `reselect_busiest` tallies `NEAR` there. It is set where
the original sets `g_mapStartCol`: `Map_CentreOnTile` (`0x0043278B`, `col - 4`, then
`Map_ClampScroll`, `0x00429B1D`, to 0..=56 `[V]`), a scroll, which steps it as it steps a 640 view, also where the widened view is at the map's
edge and stays `[D]`,
and a load (`FUN_004976A1`; that it passes the clamp is `[I]`). A widened view clamps at
`64 - cols`, so at the map's edge its columns cannot say where the original's were.
Left alone: which 8 of the drawn columns are the original's: the middle after a click, the left
after a load, the right after a change of width. The tally is the original's in each.
Tests: `map/tests/reselect.rs`, the three that name C314, each ablated.

**C323 — The panel's edge close steps the map first; a wide frame's tip stays beside its click (#128, #122).**
`Screen_FrameInput` (`0x0042FF10`)'s 0x04 arm is `if (Map_EdgeScroll()) { g_screenId = 0; … }`, and `Map_EdgeScroll`
(`0x00432221`) runs `Map_ScrollStep` (`0x00431F59`) before it returns 1; the step's throttle, `Map_ScrollThrottle`
(`0x004BBBE3`), may refuse it, and the panel closes either way `[V]`. `Machine::update_screens` calls
`Screen::edge_step` on the screen the pop uncovers, so the map takes that step the same frame. `[D]` ours: the
map's wait counts only frames it is on top, so it is frozen while the panel is open; the original's is `timeGetTime` against `g_lastScrollTick` and runs on `[V]`.
`Msg_DrawWindow` (`0x0047309E`)'s tip box is held to x `0x50..=0xF0` of a 640 frame `[V]`; on a wide frame the
limit and the flip move with the widened map area (`tip_corner`), `[D]` ours, so the box stays beside the click.
Tests: `screens/info/edge_tests.rs`, `screens/message/mod.rs` `a_tip_stays_beside_the_click_on_a_wide_frame`,
`tests/messages/painting_and_layout.rs`, each ablated.

**C340 — The relay limits what one address may hold, and learns the address from fly.io's proxy.** (#14) One script could open 256 control connections and take every code. An address now holds at most 4 live codes, 36 open connections (4 full games behind one router, 9 connections each) and one new connection a second after a burst of 36; an IPv6 address counts as its /48, since one customer may hold 65,536 /64s. `crates/l2-relay/src/limits.rs`.
fly.io's raw TCP service hands the app its proxy's address, `172.16.x.x` `[I]`: without the PROXY line all players would share 4 codes. `fly.toml` now asks for the `proxy_proto` handler and starts the relay with `--proxy-protocol`, which reads the player's address from a PROXY protocol v1 line. fly.io's side is read from its documentation and forum, not run `[I]`.
The global cap stays 256 codes but is derived: 768 connections, a third of them codes, since the smallest game is 3 connections. Each connection is a thread, and Linux gives one user about one thread per 256 KiB of memory, about 900 on the 256 MB machine `[I]`. `--connections` raises it on a larger machine. `tools/relay/load.py` measured 9,000 connections at 179 MB resident and a 74 µs median round trip, on loopback on a 16 GB x86-64 machine.
`accept` failing for want of a file handle ended the process and every game with it, `thread::spawn` panics when the machine has no thread to give, and the 10 s handshake limit restarted with every byte. #14 fixes all three, and closes a pair silent both ways for an hour, which would otherwise hold its address's places when both ends vanish; a lobby nobody touches for an hour is closed too, since the game sends no ping. Handshake writes time out after 10 s, untested. The first two have no test: they were run once each under `ulimit -n 100` and `ulimit -u 60`, and the relay kept its games and issued codes again afterwards.
Not done, still open in #14: draining before a redeploy, a second region, a health check and alert, encryption. One address may still use the machine's bandwidth without limit. Tests: `l2-relay/tests/limits.rs`, `l2-relay/src/limits.rs`, each ablated.

**C342 — After a network game the players go back to the room. Ours.** (#360) The maintainer asked for it.
**What the original does `[V]`:** the end of a win or loss film runs `Smk_OnFinished` (`0x0042E060`), which calls `Net_LeaveGame` (`0x004B743B`, `00420000.c:5688-5689`), so the session closes and the player is on the title page. Only with no film does `App_IdleFrame` (`0x0040E8BB`) take `FUN_00497A34(1)`, setup page 4 with the session open.
**Ours `[D]`, in Classic and Enhanced alike:** networking is not the original's to decide (`docs/netcode.md`), so there is no switch. A finished game, and the host's *End game for all*, turn the session into the room on the same connections, port and join code. Each player keeps slot, name and shield; joiners are not ready, so *Start game* waits for them. The next game has the last one's map and options and a new seed; after a continued save, the save's map and the host's kept options.
A joiner whose own game ends first sends `Message::Finished` (protocol 14). The host gives what is left of its realm to the computer, as for a leave (C260), and keeps the connection; the joiner waits on the room page, asking again every 20 s, so a relayed connection is never silent for `l2_relay`'s hour. A joiner stopped by the host's end chooses *Continue alone* or *To the lobby*. *Leave game* and a lost host still go to the title page.
Not done: the room cannot change the map or options, or remove a player who does not answer; the host leaves and hosts again. A host whose realm falls still ends the game for everyone (C260).
Code: `net/end.rs`, `net/live/again.rs`, `net/driver/again.rs`, `l2-net/src/lobby/again.rs`. Tests: `net_game` `room_again`, `game_over`, `halt_box`; `l2-net` `lobby/readiness.rs`; each ablated.

**C316 — Escape reproduces the original's lock by default; a switch closes menus and boxes. Ours.**
Reverses C313's "the lock is not reproduced": the bug-fix switches now exist and Enhanced sets this one (C315). Issues #20, #269.
Watched in Lords2.exe under Wine, headless (`docs/environment.md`): over an open drop-down the exit
box comes up on top and No gives the menu back; Escape twice leaves a box that No does not close
and the menu bar stops answering. `Ui_OpenConfirm` (`0x0040E6F2`) writes prompt and callback over
a box already open `[V]` read, not watched. B300, N14 in `bugs.md`. Default: `ConfirmScreen::handle`
makes the box the exit box and locks it. Switch `escape_closes_what_is_open` (Enhanced sets it):
Escape closes an open menu, answers an open box No and opens no exit box (C313's behaviour).
In a network game the box becomes ours, `ScreenId::Leave` (C257). Tests: `confirm_box.rs`, ablated.

**C336 — The AI's rams drive back to where they were raised once the gate is open (#458).**
Closes the `[D]` in C329, which says ours stores no such point.
`BattleUnit_Create` (`0x00480662`, `00480000.c:282-284`) copies a unit's place into `dest2X`/`dest2Y` (`+0x26`/`+0x28`) as it is raised, and nothing writes them again `[V]`. A unit split off another keeps the zeros of `BattleUnit_Alloc` (`0x0046E97A`) `[V]`.
`UnitOrder_SiegeAttRam` (`0x0048DFBB`) orders the rams there with `Order_ToSecondTarget` (`0x0048B546`) once the gate is open, and while the castle layout flag (`0x00542CD4`) is clear and the approach score is under 8 `[V]`. The waiting rams were given no order before; the repeated order reforms them where they were raised, and they shift by a cell or two.
`Save_Write` keeps the point in the unit block (block 9) `[V]`. Ours writes it behind bit 5 of the runner's size byte. Every battle has the block, so `l2_game::save::VERSION` is 15, and `MIN_READABLE` stays 12. `[D]` a save without the block gives each unit its current destination as its start: rams already at the gate stay there, as they did before.
Castles taken by the AI in 160 sieges of 60,000 frames, each with its own two armies, before → after: level 3 with catapults 142 → 146; level 3 with a tower 140 → 141; level 4 with catapults 142 → 143; level 4 with a tower 129 → 131. The besieger lost 4, the same number before and after; the rest had no end by then. One changed order moves a whole siege, so 34 sieges ended only with the change and 26 only without it: the totals show no harm, not a gain. In all 26 the gate never opened with the change; in 11 of them it had opened without it.
Not every ram gets back. An engine follows no route: refused a step, it takes the first free one of three to each side (`FUN_004912EC` `0x004912EC`) `[V]`, so men crowding the gate behind it turn it into the castle. In 191 sieges by one ram that opened the gate, it was back within 2,500 frames in 89 of 98 at level 3 and 76 of 93 at level 4 (the castle fell inside that time in 7 of the 9 misses and 10 of the 17); without the order, in none. How often the original's get back was not measured `[I]`.
Tests: `tests/castle_layout/ram_home_tests.rs`, `runner/save.rs`, each ablated.

**C320 — A load restores the map's view and zoom; a wide map keeps the original's 8 columns in the middle. Ours (#268, #345, #346).**
`Save_Read` (`0x004ADFE6`) reads `g_mapZoom` (`0x0057CB18`, block 15), `g_mapStartCol` and
`g_mapStartRow` (blocks 16, 17) with the rest, then `FUN_004976A1` runs
`Map_SetZoom(g_mapZoom)` and re-centres nothing `[V]` (`node tools/kingdom/savedump.js layout`,
`00490000.c:3094-3150`). So a load shows the view and zoom the save was made with, from the title
screen or from inside a game.
**Ours `[D]`.** The map publishes its near view (start column and row, as `g_mapStartCol` and `g_mapStartRow` hold them) each frame; our
save keeps it and the zoom (`save::VERSION` 13; a version-12 save has neither and the map stays
where it is). A loaded game that carries a view reopens the map there, at the saved zoom; the
original does not save the near view of a far save (`DAT_00543fbc`, `DAT_00543fc8` are in no
block `[V]`), ours does `[D]`. The original's own saves at the far zoom load far at their own far view `[V]`, and
open near on the player's county `[D]`. The map screen consumes the loaded view, so a resync never
moves it; a rejoin and a resumed game drop the host's view and each seat opens on its own county `[D]`.
**Where the original's 8 columns sit.** A load, a change of width and a village click put them in
the middle of the drawn columns (`MapScreen::centred_view`; `Viewport::centred_on_cell` already
did for a click), so the selected county is the one in the middle (#345). C282's
rule that the original's 480 pixel columns draw what they did now holds for the far zoom only: on a
change of width the near view re-centres. At the map's edge the middle moves off-centre (clamp, C314).
Amends C314's "Left alone" line (the original's columns sit in the middle after a load and a change of width).
Tests: `map/tests/view_load.rs`, `tests/save/view.rs`, `map/tests/wide.rs`, each ablated except three lines no test reaches:
the far branch for an original save (`scenario.rs`), the `forget_map_view` calls on rejoin and resume, and the
director reset in `world.rs`. `[I]` open: a far save loaded with a battle in progress plays the zoom-out
sound when the battle ends, because the map has not applied the load yet; the original plays none.
Oracle check: `docs/oracle-checks/view-load.json`.

**C324 — A firing catapult is not re-aimed; the rest of state 12 is filed (#19, #378).**
`UnitOrder_SiegeAttCatapult` (`0x0048DB84`, `00480000.c:5670-5671`) skips a man in state 12 (`BattleMan_StateEngineFire`, `0x004843BC`) when it
re-aims `[V]`. `State::EngineFire` is that byte; `send_figure` writes it, as `Formation_SendFigure` does (`:3910-3917`). Our skip is the original's, so no
Bugs-page switch. `[D]` ours reads the slot's elevation and fires at men, not at an aim cell (issue #378). Correction (#449): #410 (#378) gave state 12 its aim point (`BattleUnit::aim`, `BattleRunner::engine_fire_tick`); the elevation read is now the unit's destination's (`runner/orders/movement.rs`). `[I]` The catapult's stall is one think, not for good (B35 note).
Effect: the besieger's catapults now bring walls down in `the_same_besieger_breaks_into_an_idle_garrison…`, and its outcome changed from the garrison holding to a break-in. Correction (#395): #410 renamed that test `the_same_besieger_brings_a_wall_down_against_a_castle_held_in_strength`. It asserts a wall brought down and the besieger bled, not who wins (C327).
Tests: `ai/tests/tests/siege.rs`, `runner/orders/tests_chase.rs`, each ablated.

**C325 — The minimap press under each screen, and where the edge ends a frame's input (#124, #125, #132, #394).**
`Screen_FrameInput` (`0x0042FF10`) reaches its epilogue's `Minimap_Click` (`0x0043253A`) only from an arm that falls through; every other arm ends `goto LAB_00431f25` (`00420000.c:6830-7700`) `[V]`.
`turn_clock::PASSES_THE_MINIMAP_PRESS` lists the twelve screen ids that fall through and is the default of `Screen::on_minimap`. The court, supplies, standings and the four county panels leave a raster press dead. Only a left press hits (`00430000.c:268`).
`Map_EdgeScroll` (`0x00432221`) returns 1 for any pointer edge: on the map (`0x00`, `0x10`) and on `0x29` after the menu bar, the machine drops the button event (`Machine::edge_ends_input`),
and the frame after a message took input does not scroll (`msg_took_input`). `[I]` `DAT_0052afa8` (`:6789`) has no non-zero writer in the decompilation (`:7715` writes 0), so that gate is not built.
`[V]` The menu titles (y 6..17) and the sidebar's last button (to x 638) are not on an edge row, so the menu-bar and sidebar edge cases of #132 cannot occur here. `[D]` The tip (`0x27`) drops the minimap press but does not select or recentre the county (`Minimap_Click` does); left alone. `[D]` A mouse-up at an edge still reaches the screen, because our held slider and overview pan end on it; the original polls the button and its release handlers (`Map_Click`, `Battle_DragSelect`, `Battle_OrderClicked`) do not run on an edge frame.
`[D]` (#448) `Machine::minimap_press` asks the raster before the screen's own `handle`; `[V]` the original runs `Screen_HandleInput`'s tables (`0x004BA9C8`) and the arm first (`:6788`, `:7702`). `[V]` No record of the twelve screens' tables, and no control of ours, added ones included, is over x 480..607, y 25..152 at any frame width
(a wider frame moves the raster right of a `Centred` box), `0x2E`'s excepted: it takes a press anywhere (`:7500`) and the epilogue then returns to the map (`:7709`). The order cannot be seen and is left.
`tests/right_column/press_order.rs` reads the original's tables, and presses every such screen of ours but `0x2E`: it fails if one leaves, clicks or changes the kingdom there. A control that changes only other state, or shows only on another tile's `0x04` panel, would pass it.
Tests: `tests/right_column/overlays_part.rs`, `tests/screens_map/structures_tests/minimap_and_seasons.rs`, `tests/edge_input/main.rs`, `screens/battlefield/drag_scroll_tests.rs`, each ablated.

**C327 — A man or engine with no route turns by the sign of each axis, not a snap to a straight line past 2:1 (#379).**
`BattleMan_Step` (`0x0048F1DD`, `00480000.c:6423`), `BattleMan_NextPathDir` (`0x00491A34`) and `BattleMan_PickStepDir` (`FUN_004904EC`, `00490000.c:107`) all take their direction from `Dir_FromDelta`
(`0x0046F434`), the sign of each axis `[V]`. `dir_from_delta` is that; `next_step` and the men's side-step use it. `Path_LineIsClear` (`0x004710F2`, `00470000.c:467-500`) seeds its walk the same way, so `Grid::walk_line` uses it too `[V]`. `facing_from_delta` snaps to a straight line past 2:1 and stays for missiles
(`Missile_Spawn` takes `Dir_FromDelta`, `00460000.c:8682`, then `Missile_SetupLine` snaps it, B324), the oil stream and the melee turn; `[I]` none of those is read further.
Effect: a man ten cells east and one south goes south-east first. The 848-man siege ends three ways by seed (85-110): a break-in, the besieger annihilated, or a stall (#395). Correction: the stall ended with C328 (#436), and seed 96 now ends in annihilation, not a break-in.
`the_same_besieger_brings_a_wall_down_against_a_castle_held_in_strength` (named `…breaks_into_an_idle_garrison…` when this was written) pinned seed 96, a break-in, and now asserts a wall brought down and the besieger bled, not who wins; its old seed 99 broke in under the snap and ends in annihilation now. Traced at seeds 90 and 97: a man's route starts inside a
parked ram's 3 x 3 and is refused every 64 frames, `[V]` in our run; the other five stalls are not traced, and the original is `[I]`, though `Path_BuildTerrainTemplate` (`0x00471C1F`) keeping `0x80` out of the path
map is `[V]`. The "bleeds the besieger" assertion went with the seed: seed 96 leaves most of the groups alive. Followed up: a spent route gives the man a standing frame `[I]` (`Fighter::route_spent`: `onRoute` still set when `BattleMan_NextPathDir` answers 8, `00480000.c:6422-6430`, `:6604`; #399), and
`Path_Extract` walks the neighbours in facing order and on a tie takes the one `Dir_FromDelta` names toward the start (`00470000.c:1068-1083`, `[V]`; #400). `route_spent` rides bit 6 of the `polar` byte, so an older save reads 0.
Tests: `facing::tests`, `runner/movement/tests_march.rs`, `pathfind/tests_part.rs`, `engine_step_tests.rs`, `tests_route_end.rs`, `pathfind/tests_extract.rs`, each ablated.

**C328 — A route is planned round an engine's eight neighbours, as `Path_BuildBlockedMap` does (#395).**
`Path_BuildBlockedMap` (`0x00471F45`, `00470000.c:909-954`) writes 998 on the eight cells around every engine with an owner, whoever owns it,
and the write lands over terrain's 999 `[V]`. `Grid::occupy_around_engine` is that; `request_path_with` calls it, and `search_with` and `walk_line` let a 998 stand over a 999. State 13 spares two of the four orthogonal cells by `polarDirc`; no write of it turns up in the decompilation `[I]`.
Before, ours marked only an engine's own cell, so a man's route began inside a parked ram's 3 x 3, `Cell_TryEnter` (`0x00490A44`) refused it, and he asked again every 64 frames: 12 of the 26 seeds 85-110 ran past 200,000 frames. None does now (7 break in, 19 end with the besieger annihilated).
The original does not stall there `[I]`: it was not run on this siege. The eight-cell marking is `[V]`, read off the decompilation; a stall of the original's own is not excluded. Followed up as #434 (the ram and tower fight; on `main` after #439 the flag test with a ram falls at frame 1726 with 135 of 160 left, so its symptom no longer shows; `one_modern_order_with_a_ram_takes_the_flag_with_the_garrison_standing` pins that army again (until C351 the ram test failed on no one line: dropping the engines' marks still passed it), and the tower-only test stays because a ram hides the ablation: 146 left ablated, 135 not) and #435 (`line_is_clear` ignored friendly marks; fixed in C351). `[D]` a man's cell is marked here for the same side where the original marks the same owner (`00470000.c:899-907`), and its same-unit test (`frameScratch == 0`) is not reproduced: ours keeps no owner per cell, and the difference only adds blocked centre cells a mover refuses anyway `[I]`.
Effect on a pinned test: `one_modern_order_takes_the_flag_with_the_garrison_standing` loses its ram. With the ram the flag falls at frame 4673 with 12 of 160 defenders left, not 104 at 4277; the ram wanders and up to 21 men have no route `[V]` in our run. Whether that is faithful is unread `[I]`. With the tower alone the flag falls with 129 defenders left, and with 0 when `keep_men_on_the_flag` is ablated. Correction: the ram is back in a second test, and on `main` after #439 the numbers are 140 left at frame 1738 with the tower alone (112 at 2332 ablated, so the test's `>= 80` no longer caught the ablation; it became `>= 120`, and the mean of several armies in C335 and C351) and 135 at frame 1726 with the ram too. The sweep of seeds 85-110 holds: 7 break in, 19 annihilated.
Tests: `tests_engine_route.rs`, `pathfind::tests_marks`, each ablated; `outcomes.rs::a_parked_ram_does_not_stall_the_siege` (the seeds end without the marks too since C351).

**C329 — Nobody walks onto a raised drawbridge, attacker or garrison (#452).**
`Cell_TryEnter` (`0x00490A44`, `00490000.c:285-309`) tests an empty cell's flags in the order `0x90`, `0x40`, `0x20`, `0x08`, and answers 0 for `0x40` before it reads the side `[V]`.
`BattleMan_Step` (`0x0048F1DD`) sends a 0 with nobody on the cell to `local_10 = 3` (`00480000.c:6442-6463`), the arm of a refused step: side-step, else a new route, else a wait of 100.
Its test for a friend to swap with, ahead of that arm, reads man record 0 when the cell is empty. Record 0's unit is 0 and units count from 1 (`BattleUnit_Alloc` `0x0046E97A`), so it never passes `[V]`.
`Path_BuildTerrainTemplate` (`0x00471C1F`) writes 999 for `0x40`, so no route of `Path_Search` crosses the bridge either `[V]`. A moat digger (state 9) is routed by `Path_SearchSiege` (`0x00471718`), which reads no template (C330); his step onto the bridge is refused like any man's.
Before, `Cell::path_blocked` knew `0x10` alone and men crossed the bridge as open ground. It holds both now, and the step, the side-step and the route all read it. A man may still be placed on a raised bridge: `FUN_00496155` (`00490000.c:2349`) tests `0x90` only `[V]`.
`Siege_LowerDrawbridge` (`0x00496B9F`) and `Wall_Smash` (`0x0049694F`) clear the flag and rebuild the map. An AI garrison's sortie set only a flag and the scores and left the bridge up. `Siege_LowerDrawbridge` lowers it, and scores nothing at a castle without one `[V]`; ours now does the same, after the pass over the units where the original does it inside `[D]`.
The AI's rams knew the gate was open only after a sortie. `UnitOrder_SiegeAttRam` reads the gate-open flag `_DAT_00569588`, which the rams, a man, the bridge and the restored damage all set `[V]`; ours now reads the same fact. With the gate open the original orders them back to where they were raised (`Order_ToSecondTarget` `0x0048B546`; `00480000.c:283-284` writes the point); ours stores no such point, so they keep the destination they have `[D]`. The lowered patch is put on the first tile sheet (`00490000.c:2723-2724` `[V]`).
In a skirmish the original asks `DAT_004D4B18[row]` whether the bridge can be lowered (`00490000.c:2702` `[V]`). Its rows are `stnfiel2.pl8`'s, where 5 and 6 have the tiles of the campaign's castles 3 and 4 `[V]`. Ours builds a skirmish castle from the campaign's layouts, so it asks the field for a bridge instead `[D]`. Amended by C337: ours builds them from `stnfiel2.pl8` and asks the table.
The player who held a castle in a skirmish could not lower its bridge: the button asked the campaign's units who owns it, and a skirmish has none there. It asks the men on the garrison's side now, the owner `FUN_0042BA40` (`00420000.c:4673-4691`) gives the defender's unit, `g_units[g_battleArmyB]` `[V]`.
The change alone took the AI's level 4 sieges with a tower from 53 castles in 60 to 42. Men walking over the raised bridge had been finishing sieges whose rams never reached the gate. Reading the digging and tower-order code against the decompilation found further differences; C330 has them and the counts.
Our stand-in castle, used when `stnfield.pl8` is missing, sent its rams to stand outside. At levels 3 and 4 they now walk at the gate, as marker `0x43` has them do in the shipped layouts (`Battlefield_ReadStructureLayer` `0x0047CEC1`, `00470000.c:5468-5476` `[V]`). The stand-in has no marker layer, so where the point stands is ours, and its rams go at once where the original's wait for an approach score of 8 (`UnitOrder_SiegeAttRam` `0x0048DFBB`) `[D]`.
Tests: `runner_fire_tests/raised_bridge_tests.rs`, `tests/castle_layout/raised_bridge_tests.rs`, `tests/drawbridge/drawbridge.rs`, `tests/siege/outcomes.rs`, `l2-game/tests/setup/skirmish_bridge_tests.rs`, each ablated.

**C330 — The AI's diggers and siege tower find their targets as the original's do (#452).**
Once nobody could walk over the raised drawbridge (C329), 18 of 60 level 4 sieges with a tower never ended. In all 18 the gate was shut and unhit and the men stood at the staging point. In 11 the tower had parked at (41,57) beside the gate and the lead ram could not get past it; in the other 7 the ditch before the gate was never filled. Reading the code those sieges ran against the decompilation found five differences, each `[V]`:
`BattleUnit_Reform` (`0x0048970E`) sends a siege tower at the unit's own target cell once the approach score passes 6 (`Formation_AssignAllToTarget`, `0x00489981`). Ours searched for a free slot near the wall every time.
`Siege_FindCellSurface2` (`0x00496768`) measures by the smaller axis and keeps the last of equally near ditch cells; ours added the axes and kept the first. A digger given a new cell keeps his route and his `barred` count (`FUN_004926FB`); ours cleared both.
`BattleMan_StateFillMoat` (`0x00483FE1`) looks for the nearest ditch cell again when a digger's step is refused, or his route runs out, within 5 cells of his target (`FUN_004927FA`). Ours left him with the cell he had.
`Path_SearchSiege` (`0x00471718`, `00470000.c:586-746`) routes a digger with the two walkers of `Path_LineIsClear` over a map that marks figures alone, so ditch, wall and height do not turn the search. Ours sent him round them with `Path_Search`.
`Path_Extract` (`0x00472392`) will not read a route back over a rise or a drop of more than one level, and answers 150: no route, and `barred` stays, for any man. Ours counted that as a failed search, and after four a man stops asking for a route. Ours also let the read-back step onto a cell of elevation 5 from any height.
A digger who meets an enemy under 5 cells from his target looks for the nearest ditch cell again (`00480000.c:6476-6498`, `:1738-1741`) `[V]`. In the original that does not send him back to the ditch: after the fight he is in state 8, which aims him at an enemy (`:1672-1673`) or puts him in state 5, which does not walk, and a new order writes his target (`:3928-3929`) `[V]`. A man in state 5 still uses it: `BattleMen_SwapPlaces` (`0x0049005F`) compares his target with that of a friend who steps at him (`00490000.c:53-54`) `[V]`. Our `Idle` is both state 3, which walks to the target, and state 5, which does not, so a man left with nobody to chase walks to the target he holds `[D]`. In 480 of our sieges, run with and without the change, 360 targets changed, all in 60 sieges where a player's garrison went out at a player's diggers, and no man's cell, strength or state differed on any frame.
A man who is not digging was still given a one-cell route to the cell beside him, where `Path_Extract` gives none; C334 fixed that.
The men now walk straight at one cell, so several dig it at once, and each adds his own loads to its counter, as in `BattleMan_StateFillMoat` `[V]`.
Castles taken by the AI in 60 seeds of 60,000 frames against 150 men, before C329, with C329 alone, and now: level 3 with catapults 57, 57, 57; level 3 with a tower 57, 57, 53; level 4 with catapults 59, 59, 56; level 4 with a tower 53, 42, 56.
The counts do not show which change did what. Many seeds replay the same siege (seeds 1016, 1020 and 1050 end cell for cell alike). Before the last fixes, reverting any one of four of the changes moved a row by up to 14 castles, up or down; the fifth, the `barred` rule, was not reverted alone. The counts above are from the final code; the one-by-one reverts were not repeated on it. Neither the 42 nor the 56 can be put down to one change. All five were ported because the original has them, not for the count.
The 18 sieges with no end, over all four rows, stop one way: the approach score reaches 16 or more and the ditch before the gate is still not cleared. From 16, `Order_ToBreachOrStaging` (`0x0048CE81`) and `Order_ToSiegeStaging` (`0x0048D013`) send the men on foot to a staging point and give no more digging orders, and water refuses an engine's step (`Cell_TryEnterEngineOrtho`, `0x00490FA2`) `[V]`. From reading that code, the original would stand still in the same position too; it was not run, and whether its sieges reach that position, or how often, is not known `[I]`.
Tests: `runner/movement/tests_digger.rs`, `pathfind/tests_marks.rs`, `tests/drawbridge/moat.rs`, each ablated.

**C331 — Raising or disbanding an army deals the county's jobs again at once (#451).**
`Army_Create` (`0x004A9A9A`, `004a0000.c:4121-4149`) takes the men out of the county, hires the band and recounts the troops, then runs `Labour_Allocate` (`0x0044F6E7`), `Ration_Apply` (`0x0044DF5F`) and `County_RefreshEstimates` (`0x004485A5`) twice, and charges the happiness after them `[V]`.
`Army_Disband` (`0x00438681`) adds the men to the population and to the idle, runs `County_RefreshEstimates` once, destroys the army, which recounts the troops, then runs the same three twice `[V]`. `Army_Create` and `Army_Disband` run these on every path, so the AI's levies, a county's defence and the starting garrison go through it too.
Ours did none of it, so the jobs still added up to the people before the levy until the season turned. `labour::redeal` is the three calls; `County_MakeIndependent` (`0x004AC3C6`) and the start counties use it as well. For a county going independent ours had run `ration::apply`, which also writes the season's eaten food (`+0x18C`, `+0x190`); that is `Ration_ApplyAll` (`0x0044BF04`), not `Ration_Apply`, so it calls `ration::preview` now `[V]`.
`Army_RecountCountyTroops` (`0x004AD6C0`, `004a0000.c:5649-5653`) ends with `Ration_Apply`, `Grain_LabourEstimate` and `Herd_LabourEstimate` on every county, handed `g_seasonNext` `[V]`. `labour::recount_troops` is that, for the levy, the disband and the season's own pass, which had handed the ration the current season. Both estimates also write the grain and cattle forecasts, so a neighbour's change with the levy: `land::grain_estimate` and `land::herd_estimate` hold the limits and the forecasts together, for the recount, `County_RefreshEstimates`, `County_Reset` and the season ticks `[V]`. Left out is the sowing flag (`+0x1A7`) that `Grain_LabourEstimate` also moves: #472. Seven other calls of the count still skip that tail `[D]`, not yet ported: the follow-up issue #461.
`Castle_BuildTick` (`0x004508DE`, `00450000.c:349-364`) raises a new castle's free garrison before it clears `castleDegraded` and the builders' share `[V]`; ours cleared them first, which mattered once the garrison dealt jobs.
`Game_SetupRealmsAndCounties` (`0x0049BD99`) raises each realm's garrison with its county's industries still off, settles that county before the next realm's garrison, and gives the unowned counties their hundred sacks last `[V]`. Compared over 32 new games (two maps, four garrison sizes, Army foraging on and off, advanced farming on and off), the one change from before is in the unowned counties of a game with a starting garrison: their food in store, labour limits and cattle forecast are now worked out on the opening herd, where before they kept the figures for the 40 head `County_Reset` (`0x00451150`) starts from.
Tests: `labour/redeal_tests.rs`, `castle_tests.rs`, `newgame/army_size.rs`, each ablated. No test sees the estimate before `Army_Destroy`, or the second round of a disband.
