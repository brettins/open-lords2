# open-lords2

An open reimplementation of **Lords of the Realm II** (Sierra/Impressions, 1996), in the
spirit of OpenXcom: our own engine, reading the original game's data files. Windows,
Linux and macOS.

[![Join codes](https://github.com/brettins/open-lords2/actions/workflows/relay-check.yml/badge.svg)](tools/relay/README.md#is-it-up)

**You must own a copy of the game.** No assets are distributed here and none ever will be —
see [NOTICE](NOTICE). The engine reads an installation you supply and never writes to it.

## Download and play

1. Install Lords of the Realm II (the GOG and Steam editions both work). On a Mac, see
   [On a Mac](#on-a-mac): the original needs a Windows computer.
2. Download open-lords2 from [Releases](https://github.com/brettins/open-lords2/releases): a numbered release, or
   **Nightly**, rebuilt each night from the newest code that passed its tests.
3. **Windows:** run `open-lords2-…-setup.exe`; it adds open-lords2 to the Start menu
   (the `-windows-portable.zip` runs from any folder instead). **Linux:** mark
   `Open-Lords2-…-x86_64.AppImage` executable and double-click it. It finds most installs
   by itself and asks for the folder otherwise. **Mac:** see below.

`README.txt` in the download says where saves, settings and crash logs go, and lists the
keys. Saves live in `%APPDATA%\open-lords2\saves` on Windows,
`~/.local/share/open-lords2/saves` on Linux and
`~/Library/Application Support/open-lords2/saves` on a Mac.

### On a Mac

The original is sold for Windows only, so its files come from a Windows computer:

1. Install Lords of the Realm II on a Windows computer and copy its whole folder to the
   Mac, into your home folder (a USB stick or a shared folder will carry it). GOG puts it
   in `C:\GOG Games\Lords of the Realm II`; in Steam, right-click the game → Manage →
   Browse local files.
2. Open `open-lords2-…-macos.dmg` and drag **open-lords2** onto **Applications**. It runs
   on Apple Silicon and Intel Macs, macOS 11 or newer.
3. Open open-lords2 from Applications. macOS refuses it, because no Apple developer signed
   the app. Press **Done** (not Move to Trash), open **System Settings → Privacy & Security** (**System
   Preferences → Security & Privacy** on macOS 12 and older), scroll to the line saying
   open-lords2 was blocked and press **Open Anyway**. macOS asks once more, and for your
   Mac password. (Or, in Terminal:
   `xattr -dr com.apple.quarantine /Applications/open-lords2.app`.)
4. open-lords2 asks once for the Lords of the Realm II folder you copied, and remembers it.
   If macOS asks whether open-lords2 may access a folder, press Allow.

Multiplayer on a Mac is untested (#318).

## What works

A single-player game plays from the front end to victory or defeat:

- **Kingdom** — the whole end-of-season economy: taxes, rations, grain, cattle, weather,
  industry, wages, ale, health, happiness, births, migration, events, revolts.
- **Armies** — raising, the armoury, mercenaries, marching, splitting, garrisons, foraging,
  taking counties, fog of war.
- **Battles and sieges** — field battles with the battle AI, auto-calculated results,
  castle building, laying siege, storming, moats and burning oil.
- **AI lords** — farming, war, sieges, diplomacy and alliances, trade.
- **Merchants** — routes, trading and the neutral market.
- **Screens, sound and films** — the campaign map, county panels, village, messages,
  options, tips, music, narration and the original's films.
- **Saving** — save, load and autosave.

[`docs/status.html`](docs/status.html) grades every feature against the original, with the
evidence for each.

## Community maps

In a single-player custom game, choose **Import → Community maps** to browse
[Lord Editor](https://lord-editor.200.work/maps/). Pick a map to see its preview,
then choose **Download** to save it beside your other custom maps and select it.
Use Up and Down for the list, Left and Right for pages, Enter to confirm and
Escape or a right click to close. **Import → From a file** works offline.

Opening the catalogue contacts `lord-editor.200.work` over HTTPS. Only Download
requests a map file. No account is needed and the game sends no local maps.

## Network play (new)

The original's multiplayer is what this project set out to fix: our games run in
deterministic lockstep instead. It is new and still being tested, so expect rough edges
and please report them.

*Multiple players* opens the lobby. The host presses *Host a game* and the lobby shows the
address others type (its LAN address and port 4712). Windows asks once whether to let the
game through its firewall: allow it on private networks, or open TCP port 4712. A peer who
leaves or goes silent stops the game with their name; save it to go on alone against the
computer.

## What does not, yet

A few gaps are named in the status page: closing archers in battle, one AI attack, some
narration and cursor pictures.

## Building from source

With stable Rust ([rustup](https://rustup.rs)):

```
cargo run --release -p l2-game -- "<your Lords of the Realm II folder>"
```

On Linux, install the audio and windowing headers first (Debian/Ubuntu names):
`libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev pkg-config`. On a Mac, install
Xcode's command line tools (`xcode-select --install`); nothing else is needed.
[CONTRIBUTING.md](CONTRIBUTING.md) covers the tests.

## How it is built

`Lords2.exe` is an oracle, not a target: we read the original binary to answer what the game
does, and where it disagrees with us it is right. `node tools/figures/figures.js` prints how
many of its functions we have named.

## Contributing

The most valuable thing anyone can offer is **memory of playing the game**:
[`docs/mechanics.md`](docs/mechanics.md) exists to be read by a player and contradicted.
If you remember a mechanic it does not list, or something plays differently from the game
you remember, please open an issue. For code, start at [CONTRIBUTING.md](CONTRIBUTING.md).

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org). (Not granted yet, #62; until it is, the
Windows downloads are unsigned.)

Only numbered releases are signed, each one after a manual approval. Nightlies are not
signed. No Mac download is signed by an Apple developer; [On a Mac](#on-a-mac) says how
to open it. Signed files will be built by [`release.yml`](.github/workflows/release.yml) on
GitHub's runners from this repository's source; its signing steps follow approval.

- Committers: [brettins](https://github.com/brettins), the maintainer, and
  [brettins-ai](https://github.com/brettins-ai), the maintainer's account for AI-assisted
  work. It merges a pull request only after brettins approves it.
- Reviewers: [brettins](https://github.com/brettins). Changes from anyone else arrive as pull
  requests the maintainer reviews.
- Approvers: [brettins](https://github.com/brettins).

## Privacy

open-lords2 has no telemetry, and crash reports stay on your computer. When it starts, it asks
GitHub for the newest version, and downloads that only when you press *Update*. GitHub then
sees your IP address. To stop it asking, untick the box in the setup or put `LookForUpdates=0` in `prefs.ini`. Hosting, or joining by code, connects to the project's
join-code service, which sees your IP address and the unencrypted game traffic and logs the
code and the host's IP address; hosting also asks your router to open the game's port. The
setup can turn join codes off. [`tools/run/privacy.txt`](tools/run/privacy.txt), shipped as
`PRIVACY.txt`, is the full statement.

## Licence

MIT — see [LICENSE](LICENSE) and [NOTICE](NOTICE).

This is an independent reimplementation containing no code, art, sound or data from the
original. Lords of the Realm II is copyright Sierra On-Line / Impressions Games and its
present rights holders, who are not affiliated with this project and do not endorse it.
