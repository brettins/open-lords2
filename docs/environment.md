# Environment and commands

Everything here has cost real time at least once.

## Paths

No path to anyone's disk is written in this repository. Every tool asks for a
**name**, and each machine says where that name lives in `paths.local` at the repo root
(gitignored; copy `paths.local.example`). An environment variable of the same name
beats the file. A key may repeat and the first existing folder wins, so one checkout
shared by Windows and Linux lists both spellings.

| name | what | read by |
|---|---|---|
| `LORDS2_DIR` | the Windows (GOG/Steam) install — **read only** | tests, every tool |
| `LORDS2_DOS_DIR` | the older DOS install — **read only**, useful for diffing | a few tests and audits |
| `LORDS2_FIXTURES` | preserved saves, **outside every install** | fixture tests |
| `GHIDRA_HEADLESS` | `analyzeHeadless.bat` | `ghraw.ps1`, `decompile-all.ps1` |
| `GHIDRA_PROJECTS` | the folder holding the `lords2` Ghidra project | the same |
| `LORDS2_SCRATCH` | where writable copies of the game go (proxies, net sessions, video) | `native/`, `tools/net`, `tools/media` |
| `LORDS2_ORACLE_DIR` | a writable copy of the install the oracle tools may run | `tools/oracle/chain.ps1`, `trace-install.ps1` |
| `LORDS2_TRACE_DIR` | the traced copy `trace-install.ps1` builds | `tools/oracle/trace*.ps1` |
| `LORDS2_AGENT_DIR` | Linux: one build-and-run sandbox per worktree | `tools/run/agent.sh` |

Readers: `crates/l2-testkit` (Rust), `tools/paths.js` (Node), `tools/paths.ps1`
(PowerShell). Docs write these names as `$LORDS2_DIR` and so on.

Our own saved games live in `%APPDATA%\open-lords2\saves` — §"Where our saves go" below.
Rust lives in `~/.cargo/bin` (not on PATH by default).

## The test suite's three inputs

| name | holds |
|---|---|
| `LORDS2_DIR` | the install: `Lords2.exe`, the art, `USER.SKR`, `L2_maps.dat` |
| `LORDS2_FIXTURES` | preserved `.sav` files that nothing rewrites |
| `LORDS2_DOS_DIR` | the older DOS install, for the two tests that diff against it |

All three are resolved in **one place**, `crates/l2-testkit`, and a test in that
crate fails if a game directory is spelled out anywhere else. Thirteen files used
to carry their own copy of the install path.

### Fixtures are named, not found

**`lastturn.sav` inside a game install is the rolling autosave.** The game
rewrites it every turn a human plays, and a clean GOG install ships **no saves at
all** — verified by diffing a pristine copy of the install against a played one,
where exactly six files differ and five of them are saves. Nine tests treated one
particular `lastturn.sav` as a fixed fixture, called it "the shipped save", and
went red the first time somebody played for ten minutes.

So a fixture is a **file name plus a fingerprint**
install:

| fixture | file | what it is |
|---|---|---|
| England turn one | `england-turn1.sav` | the England map, turn 1, Winter 1268. Fourteen counties; five owned at indices 1, 4, 8, 11, 13, one realm each; `g_localPlayer` 1 |
| the battle triple | `battle-before.sav`, `battle-during.sav`, `battle-after.sav` | one battle caught at three moments: 178 men at (33, 17); a defender in slot 6; both armies gone |
| the turn pair | `old_turn.sav`, `safeturn.sav` | earlier turns of the same game — a multi-turn economy |

`l2_testkit::england_turn1()` returns one of three states and they are kept
distinct on purpose, because conflating the last two is what hid the breakage:

* **ready** — the file is there and the fingerprint matches;
* **absent** — nothing is configured; the test *skips*, printing `SKIP <name>: <why>`;
* **wrong game** — something is there and it is a different saved game; the test
  **fails**, naming the fixture and saying which clause failed.

There is deliberately **no fall back to the install's `lastturn.sav`.** Three
directories on this machine hold a file of that name and they are three
different games.

**What the fingerprint deliberately excludes.** The realm→county assignment,
`g_weatherCounty`, which lord sits behind which realm, and which county the
person ends up on are all **rolled per game**. Comparing two independently
created England turn-one saves is what established that; asserting any of them
is what turned a regenerable fixture into an irreproducible one.

**Regenerating the England fixture.** Start a new England campaign in the
original game, let turn one begin, quit, and copy that install's `lastturn.sav`
to `%LORDS2_FIXTURES%\england-turn1.sav`. Never copy it *into* the repository:
`.gitignore` refuses `*.sav` and a test in `l2-testkit` fails if one appears in
the working tree.

## Where our saves go

**`%APPDATA%\open-lords2\saves`**, and `%LORDS2_SAVES%` overrides it. On a
non-Windows machine it is `$XDG_DATA_HOME/open-lords2/saves`, falling back to
`$HOME/.local/share/open-lords2/saves`. The directory is created on the first
*write* and never on a read or a listing, so opening the load screen on a
machine that has never saved touches nothing.

| variable | default | holds |
|---|---|---|
| `LORDS2_SAVES` | `%APPDATA%\open-lords2\saves` | **our** saved games, `.l2sav` |

It is resolved in one place, `l2_game::saves::dir`, and nothing else in the
workspace names a save directory.

**Why not the three obvious places.**

* **Not inside the game install.** `CLAUDE.md` rule 2 — read only — and it is
  also where the original keeps `lastturn.sav`, whose fixture identity this
  document has already watched a program destroy once.
* **Not inside the repository.** `.gitignore` refuses `*.sav` and `*.l2sav`, and
  `crates/l2-testkit/tests/census/main.rs` fails if either appears in the tree. A
  save that lands beside the source is a save somebody commits.
* **Not beside the executable.** That works for a portable build and fails for
  an installed one: `%PROGRAMFILES%` is not writable by the user who runs the
  game

**The extension is `.l2sav`, not `.sav`.** The original's `.sav` is an
unversioned memory dump we read as an *oracle* (`l2_formats::save`, whose schema
comes out of the user's own `Lords2.exe`). Ours is a versioned format of our own
(`l2_game::save`, `l2_kingdom::save`) that we write and read. A directory
listing that cannot tell them apart is one somebody eventually confuses, and
`docs/decisions.md` D11 records the whole decision.

**We do not write the original's format.** The load list reads it, from the
folder the game's data is in (C416); saving such a game writes a `.l2sav`. A save
the original could open is not on any plan yet.

## Commands

```bash
export PATH="$HOME/.cargo/bin:$PATH"

# What CI runs: no install, no fixtures. The install-gated tests skip and say
# so; crates/l2-testkit/tests/census/main.rs names every one of them and prints how
# many the current environment satisfies.
cargo test --workspace

# Everything: the same command with paths.local filled in
cargo test --workspace

# What this run asserted
cargo test -p l2-testkit --test census -- --nocapture
```

**Both of the first two must pass, and they are different suites.** `cargo test --workspace`
prints the same `passed; 0 failed` line either way while asserting different amounts. The
census counts the gated tests from the tree on every run, and CI's *Install-gated tests
against the base* step prints the entries a pull request adds or removes (#231).

### Building while the game is open

**Launch the game with `tools\run\play.cmd`, not with `target\debug\l2-game.exe`.**
Windows will not let a build replace a running executable
build output turns every build in the workspace red — `cargo test --workspace` included,
because it builds the same binary. It is cargo's last step that fails, not the linker:

```
error: failed to remove file `…\target\debug\l2-game.exe`
  Access is denied. (os error 5)
```

```powershell
tools\run\play.cmd "$LORDS2_DIR"              # debug build, then play
tools\run\play.cmd -Release "$LORDS2_DIR"     # release build, then play
tools\run\play.cmd -NoBuild "$LORDS2_DIR"     # play what is there, no build
tools\run\play.cmd "$LORDS2_DIR" --no-sound   # any l2-game flag passes through
```

It makes two promises
(`docs/decisions.md` C154):

* **A build succeeds while the game is open.** It runs a *copy* — `l2-game-live.exe`, or
  `l2-game-live-1.exe` and so on for a second instance — so the build output is never
  locked. With a game held open by it, `cargo build -p l2-game` and
  `cargo test -p l2-game` both went through.
* **It always runs the newest build.** It builds first, and **a failed build launches
  nothing**: it prints `build failed - not launching.` and exits with cargo's code, rather
  than falling back to the last binary that compiled. `-NoBuild` is the only way to run
  something older, and you have to ask for it.

A copy still in use survives the sweep; the rest are deleted on the next launch. One
PowerShell trap: a single-dash game flag that is a prefix of `-Release` or `-NoBuild` is
taken by the launcher (`-n` becomes `-NoBuild`). None of `l2-game`'s own flags is.

**Pointing a desktop shortcut at it.** Change two fields in the shortcut's Properties:

| field | value |
|---|---|
| Target | `<repo>\tools\run\play.cmd "<LORDS2_DIR>"` |
| Start in | `<repo>` |

A console window shows the build, then the game opens. `Start in` is not load-bearing —
the script finds the repository from its own location
`C:\Windows\Temp` did the same thing — but it costs nothing. Verified by building a
`.lnk` outside the desktop and running exactly the Target, arguments and Start in it
stored, with a game directory containing spaces; the game's own error named the whole
path intact. **Not verified:** a double-click, because that opens a window.

**A shortcut already aimed at `target\debug\l2-game.exe` is unaffected.** The binary is
still built at that path, under that name, by the same command — which is the reason
`build.rs` renames the *stale* file. It keeps working;
it just locks the build output again, so builds collide with a game started from it as
they always did.

**The two fallbacks, for somebody who runs the exe directly.**

* `crates/l2-game/build.rs` moves a locked `l2-game.exe` aside to
  `l2-game.old-<ms>.exe` and lets the build through — **but only on a build that follows a
  commit, checkout, rebase or `git add`**, because the script watches only git's `HEAD`
  and `index`. An ordinary edit does not rerun it, and that build still fails. Measured,
  on a clean fingerprint. Moved copies are deleted on a later rerun, once nothing is
  running them.
* `L2_ALWAYS_UNLOCK=1` makes that move happen before every build, **and every build then
  recompiles `l2-game`: 2.6–3.2s against 0.17–0.21s for a no-op**, measured. That is
  paid by every build in the workspace while the variable is set
  opt-in.

```bash
L2_ALWAYS_UNLOCK=1 cargo build -p l2-game
```

**Measuring the default straight after using the switch measures the switch.** A
switched build leaves cargo rerunning the script until one plain build re-emits a clean
fingerprint.

Ghidra headless. The `lords2` project is **already imported and analysed** — reuse it,
don't re-import:

```powershell
. tools\paths.ps1
& (Get-L2Path GHIDRA_HEADLESS) `
    (Get-L2Path GHIDRA_PROJECTS) lords2 -process Lords2.exe -noanalysis `
    -scriptPath "$PWD\ghidra_scripts" `
    -postScript DecompileFunc.java 0040a21a
```

`DecompileFunc.java` takes any number of hex addresses as script arguments.

### On Windows: the C runtime is linked in

`.cargo/config.toml` sets `+crt-static` for Windows MSVC targets (#338): `l2-game.exe` then
imports no `VCRUNTIME140.dll` `[I]`. Cargo takes rustc flags from the first of `RUSTFLAGS`, the
`target` tables and `[build] rustflags`, and uses that one only `[V]`. `RUSTFLAGS` in the
environment therefore drops `+crt-static`, and `+crt-static` drops a `[build] rustflags` in any
other config file. `tools/run/package.ps1` refuses a staged `l2-game.exe` that names
`VCRUNTIME140.dll`.

### On Linux

`paths.local` takes Linux paths as well; list both spellings if the checkout is shared
with a Windows boot.

Rust comes from rustup into `~/.cargo/bin`; `rust-toolchain.toml` names `rustfmt` and `clippy`.
Lint with `bash tools/run/agent.sh cargo clippy --workspace --all-targets`; `cargo fmt --all --check`
likewise. Neither is clean on `main` (issue 424), so read only the findings in files you changed.

`l2-game` builds and runs as is
(winit on Wayland, cpal on ALSA; `os.rs` has the non-Windows shim, so no message
box, no folder picker, no registry: pass the game dir on the command line or in
`LORDS2_DIR`). A person playing uses `tools/run/play.sh --release "$LORDS2_DIR"`, which
builds into `$CARGO_TARGET_DIR`, else `~/.cache/lords2-target`; the 22 GB `target/` is the
Windows build and sharing it forces a full rebuild on every switch.

A desktop launcher runs `play-latest.sh "$LORDS2_DIR"` instead of `play.sh`, from a worktree
of its own that each build moves to `origin/main`: `$LORDS2_PLAY_SRC`, else `lords2-play-src` beside the target
dir (`git worktree add --detach <that folder> origin/main`, once; the script adds it when run
from another checkout). Its `Exec` line names `<that folder>/tools/run/play-latest.sh`, so the
branch the working checkout is on never changes what the launcher runs or builds. The script
fetches `origin/main` (five seconds at most) and starts the release build at once when
`$CARGO_TARGET_DIR/release/l2-game.commit` names that commit and is newer than the binary.
Otherwise a `kdialog` box says how many changes behind the build is, or that it was not made
from the latest version, and offers to build first in that worktree; a failed build offers
the old one. `play.sh --release` writes the same file after a build from a clean tree and
removes it after a build with uncommitted changes.

### On Linux: the original under Wine, headless

`Lords2.exe` runs under Wine 11 on a display of its own, silent, so a behaviour can be watched
(B300, #20, #269) without the Windows oracle tooling. `[V]` run once. Copy the install to a scratch
folder (the game writes saves and prefs beside the exe) and run the script with `bash tools/run/agent.sh run <script>`:

```bash
export WINEPREFIX=<scratch>/pfx WINEDLLOVERRIDES="winepulse.drv=d;winealsa.drv=d;mscoree=d;winemenubuilder.exe=d"
cd <scratch>/copy && wine explorer /desktop=l2,640x480 'Z:\path\to\copy\Lords2.exe' &
```

* The virtual desktop is what lets it change mode; a bare `wine Lords2.exe` fails with display
  settings `-2`, and a relative path to `explorer` starts nothing.
* Films: `xdotool key space` until the menu. Never Escape outside a game: it is the quit request.
* A click needs the button held: `mousedown 1`, `sleep .2`, `mouseup 1`.
* Shots: `import -window root -crop 640x480+0+0 +repage x.png`. Menu: Single player (320,106),
  Load a game (320,140), a save's name, the load button, then the gauntlet icon at (415,87). The first message in a game is *Non 256
  colour display*, as the display is a 24-bit Xvfb; each message closes with its gauntlet icon.
* Run the script in the background: a foreground tool call times out at two minutes.

### On a Mac

`cargo run --release -p l2-game -- "<folder>"` needs Xcode's command line tools and nothing
else (winit on AppKit, cpal on CoreAudio, wgpu on Metal); the `test (macos)` job in
`.github/workflows/ci.yml` is the check, nightly and by hand.
`crates/l2-game/src/os_mac.rs` is the message box and the folder and file pickers, through
`osascript`. `tools/run/package-mac.sh` makes the release's disk image and needs both Rust
targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`).

### On Linux: agent.sh

**A session builds, tests and runs the game through `tools/run/agent.sh`, never bare.**
Sessions run side by side, one worktree each. With one shared `CARGO_TARGET_DIR`, cargo
links a library built from another worktree into this one's tests: two worktrees, one
function returning 1 here and 2 there, and the untouched worktree's test read 2 with
nothing recompiled (#164, `[V]`). `xvfb-run -a` handed two sessions one display number,
and `pkill -f l2-game` killed every session's game.

```bash
bash tools/run/agent.sh test -p l2-kingdom     # cargo test --no-fail-fast, then the skip count
bash tools/run/agent.sh cargo build -p l2-game # any cargo command
bash tools/run/agent.sh start                  # build, wait for the game's turn, then a headless game; prints LORDS2_REMOTE
bash tools/run/agent.sh start --as join --no-build   # a second game, same display
bash tools/run/agent.sh start --first-start    # show the Classic or Enhanced question (C315)
bash tools/run/agent.sh exec <command>         # a command in the sandbox, no display: a built tool, a script
bash tools/run/agent.sh x xdotool key Escape   # a command on the display the started games share
bash tools/run/agent.sh run <command>          # wait for the game's turn, then a command on a display of its own, gone when it ends
bash tools/run/agent.sh stop [name]            # ends what this worktree started, nothing else
bash tools/run/agent.sh status
bash tools/run/agent.sh prune [--delete]       # sandboxes whose worktree is gone
bash tools/run/agent.sh reap [--stop]          # leftovers no session owns, any worktree's
bash tools/run/retire.sh <PR>                  # after the merge: removes this worktree, its sandbox and its branch
```

Each worktree gets one sandbox, `$LORDS2_AGENT_DIR/<worktree name>-<hash of its path>`,
kept between runs so builds stay incremental. `LORDS2_AGENT_DIR` is a `paths.local` name
and the script stops without it; a debug build is several GB per worktree, so it goes on
a large disk. What the sandbox fixes for everything run through it:

| | |
|---|---|
| `CARGO_TARGET_DIR` | `<sandbox>/target` |
| `HOME`, `XDG_*_HOME`, `TMPDIR`, `LORDS2_SAVES` | under `<sandbox>`: `prefs.ini` and saves never land in the player's folder (#166) |
| `LORDS2_DIR`, `LORDS2_DOS_DIR`, `LORDS2_FIXTURES` | from the environment, else `paths.local` here, else the main checkout's. A linked worktree has no `paths.local`, and every install-gated test used to skip there in silence (#166) |
| display | an `Xvfb` that picks its own free number (`-displayfd`) and takes a cookie only the sandbox holds; `DISPLAY`, `WAYLAND_DISPLAY` and `XDG_SESSION_TYPE` are unset for cargo and Qt and GTK are pinned to X11, so a test's error dialog has no desktop to open on. `--size` applies to the first `start`; a later one that asks for another size is refused |
| sound | `PULSE_SINK=l2null` when that sink exists. When it does not, the audio servers are made unreachable and the game gets `--no-sound`. The script only reads the sink list: `pactl load-module module-null-sink sink_name=l2null`, once per login, is the maintainer's |
| `LORDS2_REMOTE` | `<sandbox>/remote/<name>`, one folder per started game |
| `LORDS2_FIRST_START` | `skip` for `start`, so a new sandbox opens on the intro and not on the Classic or Enhanced question (C315); `start --first-start` leaves it unset |

`test` ends with `install-gated tests skipped: <n>` and the reasons; it adds
`--show-output`, because libtest swallows a passing test's `SKIP` line. `stop` checks a
marker in each process's environment before it kills, so a reused pid is never taken; with
no name it also ends a cargo run still going in this worktree.

A display never outlives its use. A started game ends when the session process (`claude`)
that started it does, the shared display ten seconds after its last game, and `run`'s
display with `run`, also when the script is killed with SIGKILL or by `timeout`: a
detached watcher does it, since neither reaches an EXIT trap. Bare `xvfb-run` had left 118
`Xvfb` behind in five days, 2.8 GB of them (#164).

**Everything run through the script shares one CPU allowance.** The script moves itself
into a systemd user slice, `l2agents.slice`, before it starts anything: `CPUWeight=10` and
`IOWeight=10` against the desktop's 100, idle IO class, and a `CPUQuota` for all sandboxes
together of half the cores. While a game is on the desktop (`tools/nightly/run.sh --playing`: a Steam, Lutris or
Heroic game, or an `l2-game` on a `wayland-N` display), the quota is a sixteenth of the cores; a
governor (`agent.sh _govern`, one per machine) re-reads that every five seconds.
`CARGO_BUILD_JOBS` and `RUST_TEST_THREADS` default to a quarter of the cores plus one, and
`RUSTC_WRAPPER` is emptied, because sccache's server compiles outside the slice.
Measured on 32 cores: 64 busy loops under four `agent.sh exec` used 1599% of a core, and
200% within eight seconds of a stand-in game starting. The script also sets nice 19, but
`ananicy-cpp` on this machine re-nices by process name within seconds (a wrapped `bash`
went from 19 to -4), so the slice is what holds. Before this, 2026-12-10: load 98 on 32
cores, agents at nice -8, the game at -4 (#164).

**One session's game runs at a time.** `start` and `run` wait for their turn (the slot,
in `tools/run/slot.sh`) before they launch (#412): on 2026-12-23 eight or more games at once
nearly stopped the machine under a player.

- A sandbox holds the turn while its run folder lists a live game (`start`'s pid file) or a
  `run` display, and the process began no later than the file was written (a reused pid did not). A process
  with no pid file is not counted and nothing here ends it: the maintainer's game and the
  replay check a `cargo test` starts.
- A holder's own later games go straight through: `start --as join` beside a host, or a `run`.
- The others wait in the order they asked: one ticket per sandbox in `$LORDS2_AGENT_DIR/queue`,
  touched by the waiting call and dropped once untouched for `L2_SLOT_TTL` seconds (60). The
  call prints who has the game and how many are ahead, again each minute, and gives up after
  `L2_GAME_WAIT` seconds (100, under the two-minute default timeout of an agent's Bash call)
  with status 75. Run it again within `L2_SLOT_TTL` seconds and it keeps its place; with
  `L2_GAME_WAIT=0`, in the background, it waits as long as it takes.
  `agent.sh status` names the holder and the queue. A call whose session has ended stops waiting.
- The build comes first, outside the turn; `test`, `cargo`, `exec` and `x` never wait. A `run`
  holds the turn for its whole command, a `cargo run` example included.
- A game ends with its session, and a session can sit idle with a game running. The call at the
  head of the queue ends the holder's games and `run` commands once the newest is older than
  `L2_GAME_MAX` seconds (1800); its builds and tests are left. The game's log says so.
  `L2_GAME_MAX=0` turns it off.
- The turn is taken under `$LORDS2_AGENT_DIR/slot.lock`, held only while the queue is checked.
  Each call leaves a file in `$LORDS2_AGENT_DIR/claims` until its game or display is listed; a
  claim nobody released lapses after 30 seconds. `touch $LORDS2_AGENT_DIR/slot.off` lifts the
  queue for every session at once; removing it brings it back.
- The queue never opens the `flock` file some sessions wrapped round `start` as a stopgap, so it
  cannot deadlock against it. A session still wrapped in that flock waits for every game on the
  machine, its own earlier game included. A branch that predates the queue does not wait, and
  its games count for branches that have it.
  A wall clock set forward by over 5 seconds while a game runs hides that game from the queue
  until it ends.

Cases: `node --test tools/run/slot.test.js`, over stand-in processes; `L2_SLOT_POLL` (seconds
between checks) and `L2_NO_LIMIT` (no cgroup) are for the tests.

`reap` lists what no session owns: an `Xvfb` whose launcher is gone and which has no
client, a game, `ffmpeg`, `xdotool` or `xvfb-run` whose display has no server, an X lock
whose server is dead. `reap --stop` sends them SIGTERM, never SIGKILL, and removes the
locks. It leaves a sandbox's processes, a display with a client, a server that is not
`Xvfb`, a systemd service, a game or tool with `WAYLAND_DISPLAY` and anything under ten
minutes old, and prints the
reason for each.

`.claude/hooks/run-guard.js` refuses the bare forms on every Bash call:

- `pkill` or `killall` naming the game, Xvfb, xdotool, cargo or a build path, and `kill`
  fed by a search for those;
- `xvfb-run`, `Xvfb`, `xdotool`, `l2-game`, `play.sh` and `play-latest.sh` outside the script;
- `cargo test`, `run`, `bench`, `build`, `check`, `clippy`, `doc` and `clean` outside the
  script, and a built binary run by its path (`…/debug/…`, `…/release/…`): `agent.sh exec
  <command>` runs one in the sandbox;
- a busy loop or load generator outside the script (#418): `while :; do :; done`, `until
  false`, `yes >/dev/null`, `stress-ng`, `dd if=/dev/zero of=/dev/null`, `openssl speed`,
  an empty endless loop given to `python`, `node`, `perl`, `ruby`, `bun`, `deno`, `php` or
  `lua` with an eval flag (`-c`, `-e`, `--eval`).
  `[V]` Run bare they land in `app.slice`, not `l2agents.slice`: 64 loops in `app.slice` froze the
  maintainer's desktop on 2026-12-23 (`ps` and `systemctl --user show l2agents.slice`, #418);
  `agent.sh exec <command>` is allowed;
- any change to the audio graph: `pactl load-module`, `unload-module`, `set-default-*`,
  `move-*`; `pw-cli destroy`; `wpctl set-default`; a restart or kill of pipewire or
  wireplumber. A person may be playing on the same machine.

Cases: `node --test tools/run/run-guard.test.js`. Limits: it reads the command as text,
so a script file that runs these is not seen, nor a loop whose body does anything but
assign, `:`, `true` or `continue`, a `for ((;;))` loop, or a renamed or compiled load
generator; it allows the call when it cannot parse the tool call or faults; it does
nothing on Windows; and a session whose branch predates it has no guard.

What stays on Windows: everything that runs or reads the original *live* -
`tools/oracle/trace*.ps1`, `runtime.ps1`, `probe.ps1`, `native/` (the DirectDraw
and DirectPlay proxies), Ghidra headless. Those want the Windows boot or a VM;
decompilation already on disk under `tools/oracle/decomp` reads fine from here.

### The nightly Windows run

`tools/nightly/windows.sh` (#337) runs the `nightly` release's portable zip on a libvirt Windows
VM on the machine that runs the timer, and checks that the build starts, the title screen
shows, a new game starts from the menus, File, Load on a saved game ends on the campaign map,
and the process is still alive afterwards. A failure names the step, prints the exit code and
the last 20 lines of the game's stderr, and opens or comments on the issue `Nightly Windows run`;
the next night that passes closes it. A night that cannot start (no zip, the VM does not boot, ssh fails, no one signs in)
writes a line to `windows.log` and opens no issue. A night the machine is off is skipped. A run
started while another is going writes a line to `windows.log` and does not start.

`L2WIN_VM=<domain> L2WIN_KEY=<ssh key file> bash tools/nightly/windows-install.sh` installs the
timer and writes both names to its environment file. By hand, with `L2WIN_DIR`, `LORDS2_DIR`,
`L2WIN_VM` and `L2WIN_KEY` set: `bash tools/nightly/windows.sh <zip>` runs any build;
`NIGHTLY_NO_ISSUE=1` keeps a failure off GitHub, and `L2WIN_NOW=1` runs while a game is on
the desktop.

The VM is the script's own: one it finds running is powered off at once (`virsh destroy`), with
or without a backing file. What the VM needs:

- a fresh Windows with nothing else installed, so a missing DLL shows (`VCRUNTIME140.dll`, #338);
- an account `l2` in Administrators that signs in by itself: a window needs the signed-in desktop;
- OpenSSH Server with `cmd.exe` as its shell, and the public half of `L2WIN_KEY` in
  `administrators_authorized_keys`;
- a disk that is a qcow2 overlay of the image that holds the installed Windows (its backing
  file). The script deletes the overlay and makes it again before each run, so a run cut short
  changes nothing for the next night. Without a backing file the VM is shut down and keeps its
  changes.

The original's install (`$LORDS2_DIR`) is copied to `C:\l2\game` when it is not there; to have
it in the backing image, run `windows.sh` once on a VM whose disk is the bare image (the first
run copies the install and keeps it), then put the overlay in front. Otherwise it is copied
every night.

## Keys of ours

**Ctrl+D — the debug overlay, off by default.** It shows everything we draw that
`Lords2.exe` does not: the squares on town squares and fields, the ring round a picked
army, the outline and name over the sidebar icon under the pointer, `TURN n` and
`COUNTIES n/m`, and every status line and *NOT SIMULATED* stub on every screen. Press it
again to hide them. It works on every screen, is never saved, and changes nothing about
the game — only which pixels are painted. Chosen because the original answers Ctrl+D with
nothing (`docs/arms.json` `ours/debug-overlay-toggle`).

It does **not** hide the title page's build stamp — quote that in a report — or a
warning that a file of the install is missing, which a complete install never shows.

**Ctrl+F — the frame times, off at every start.** A box at the top left gives the last second:
frames drawn, the mean and longest time of drawing, colours, display and a game step, and the processor time of
the whole game (Linux only). `DRAWING` paints the 8-bit picture, `COLOURS` turns it into colours,
`DISPLAY` hands it to the screen and waits for it, `GAME` is one 16 ms step of the rules.
`LORDS2_PERF=<file>` writes the same and more, a line a second (#232).

**F5** snaps the window to a whole multiple of 640 × 480; that key is the original's.

**Z** on the battlefield zooms out to 16-pixel cells and back (C291); Options ▸ Display
▸ *Battle zoom-out (Z)* is the same switch, kept in `prefs.ini` as `BattleZoomedOut=`.
On the county map Z and the mouse wheel zoom out and back (C422); Options ▸ Display *Map zoom-out (Z)*
is the same switch, `MapZoomedOut=`. In a window under 1280 wide or 960 high the map does not zoom out.

**Options ▸ Enhanced** has *Menus* and *Side panel*, Small or Normal (C469), kept as `SmallMenus=` (-1 follows the
window) and `SmallPanel=`; the same smallest window applies.

## Gotchas

- **Backslashes are eaten** by the shell layer inside `sed`, `awk` and inline `node -e`.
  A Windows path written as `C:\games\...` arrives as `C:games...`. Use forward slashes,
  or a placeholder character piped through `tr`.
- **Node needs forward slashes** on Windows: `C:/games/...`. It does not understand Git
  Bash's `/f/...` mapping and silently resolves it to `C:\f\...`.
- **Ghidra 12 has no Python here** — PyGhidra isn't installed and there's no Python 3 on
  the machine. Write Ghidra scripts in **Java**; the class name must match the filename.
- **One process per Ghidra project.** Parallel agents need separate project directories.
- **`strings` is not installed.** Use `grep -a`.
- **PowerShell is 5.1**: no `&&`, no ternary, no null-coalescing, and avoid `2>&1` on
  native executables.
- Heredocs with lots of quoting break easily; prefer writing files with the editor tools.

## Screen capture and input

`tools/screen.ps1` captures a window via `PrintWindow`, which works even when the window
is occluded — plain screen capture grabs whatever is physically on top instead.
`tools/input.ps1` sends clicks in client-relative coordinates. `tools/probe.ps1` reads
memory from a live process.

Note: taking a screenshot by spawning a process can steal focus
it is deactivated during startup. Don't capture during the first few seconds of a launch.

### Synthetic input needs window focus (verified)

`input.ps1 -Action key` uses `SendKeys`, which goes to whatever window is focused, so it
needs the target in front. `SetForegroundWindow` also **fails silently** from a background
process

`-Action postkey` posts `WM_KEYDOWN`/`WM_KEYUP` straight to the window handle with a
correctly formed `lParam` (repeat count, scan code in bits 16-23, extended flag in bit 24 -
`lParam = 0` is silently dropped). In principle that bypasses focus. **In practice it does
not work on our `winit` viewer**: minimising the window so it cannot be focused, then
posting keys, produced no key events at all, while the identical sequence worked the moment
the window had focus.

Measured
before it was checked properly. If a test needs the window unfocused, minimise it and read
the title with `GetWindowTextW` on the handle; `Process.MainWindowTitle` returns empty for
a minimised window and will look like a failure that isn't one.

The `postkey` path is kept because the original game is a plain Win32/DirectDraw app rather
than a `winit` one and may well accept posted messages. That is untested.
