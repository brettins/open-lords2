# Netcode

**Status: implemented in `crates/l2-net` — its own suite, zero dependencies, including a
TCP transport whose tests open real sockets.** The battle simulation now runs through it:
`crates/l2-sim/tests/lockstep.rs` drives two peers over a real socket and asserts identical
state on every tick.

## The lobby, and an honest account of what "beyond loopback" is worth

`crates/l2-net/src/lobby/mod.rs` handles everything before tick 0: host, join, roster, readiness,
start. The host is authoritative — clients never invent a slot, choose the seed, or decide
who else is present.

**The roster is sorted by slot, always, and that is a correctness requirement
tidiness.** `Session::new` takes the slot list, and `order_commands` breaks ties by slot, so
the list's order reaches the simulation. A lobby that returned players in arrival order would
look perfectly correct on screen and desync on the first tick where two players acted at
once. `tests/lobby.rs` pins it by joining in the order 4, 3, 1 and asserting the resulting
list, and closes the loop end to end: a lobby over a real socket produces a `Start`, the
`Start` produces two `Session`s, and the sessions agree on every tick. The decoder also
*refuses* an out-of-order or duplicate-slot roster, so a hostile peer cannot hand one machine
a different slot list.

One design correction came out of building it. `Hello::check` reports `Mismatch::SameSlot`,
which is right for a direct two-peer handshake where nobody may reassign anyone. In a lobby
it is wrong: the host has that authority. The first version forwarded it through, so a client
whose remembered slot happened to be the host's was told it was "incompatible" with a game it
could play — while two clients colliding on any other slot were reseated silently. Same
situation, opposite answer, decided by who happened to open the game. The lobby now filters
`SameSlot` and reseats.

The seed went the same way when the lobby got a screen: a joiner types an address, not a
seed, and `Start` carries the host's (`new_game_seed` reads only that). The lobby filters
`Mismatch::Seed` too; a reseated client finds its slot by its name, which the roster keeps
unique. `Start::setup` carries the host's map slot and twelve options (`l2_game::net::Setup`),
so a joiner's own setup page never reaches the world. On a custom map (#48) the whole
`.l2map` follows the options; each peer loads it (`net::start::adopt_map`) and plays it at
its own slot, and the AI lords' group comes from the file's hash, not the slot. `l2_game::net::Driver` owns the
`TcpTransport` and the lobby and is pumped by the app loop between ticks (D-5). The screen
over it is `crates/l2-game/src/screens/lobby/`: an entry page (*Host a game*, *Join a game*),
a join page whose one field is the six-symbol code box, and the room with the code, the
roster and *Start game* / *I'm ready* (C255).

### What "real loss, NAT, MTU, head-of-line blocking" amounts to

That list sat on the status page as untested. Taken one at a time, it deserves a reckoning

| claim | status |
|---|---|
| **Head-of-line blocking** | **Tested.** One peer stalls for hundreds of iterations while its packets are held; the other reports `Waiting` naming the absent slot, does not advance a single tick, and both reach identical checksums once it resumes. This is the one that could corrupt a game. |
| **MTU / fragmentation** | **Tested**, in the only form this layer can see: framing must not care where the stream was cut. A frame is delivered **one byte at a time**, 64 frames arrive glued into a single read, and a message at `MAX_FRAME` crosses a real socket intact. |
| **Loss and reordering** | **Not testable here, because TCP has already handled them.** A byte stream does not lose or reorder; it delivers in order or it fails. A test that "drops packets" through `TcpTransport` would be theatre — the code under test never sees it. The failure that replaces them, the connection breaking, is covered in `tests/tcp.rs`; reordering at the *session* layer, where packets from different peers arrive in any order, is covered in `tests/lockstep.rs`. |
| **NAT** | **Half answered (C252).** Two peers on loopback traverse nothing, so nothing in `tests/resilience.rs` covers it. What a host can do alone is open its own port: `nat::open_port` asks the router by NAT-PMP (RFC 6886) and then UPnP IGD, and the lobby shows the public address it got back. Exercised against fake gateways on loopback in `tests/nat.rs`, and once live against the home router (`LORDS2_NAT_LIVE=1`: NAT-PMP, 0.2 s). A joiner behind its own NAT needs nothing; two hosts behind CGNAT, or a router with both protocols off, still need a hand-forwarded port or a join code through the relay (C254, below). The two-machine game remains untested. |

> **Fidelity is this project's method everywhere except here.** Everywhere else, where our
> engine and `Lords2.exe` disagree the binary is right; in this document it is not an
> authority at all, because the original's multiplayer sync is the defect being replaced.
> Every argument below has to stand on its own reasoning. The full statement, with the
> reading of the original's sync that it governs, is
> [*What the original did — and where we deliberately differ*](#what-the-original-actually-did--and-where-we-deliberately-differ),
> and `CLAUDE.md` points at it too. Read it before citing `Lords2.exe` anywhere here.

## The original's multiplayer: Internet play is absent, LAN play runs again

> **Corrected 2026-11-28.** This section used to say none of the original's networking can
> be observed. That holds for Internet play only. Matthew Wolfe's LotR2 Fix (multiplayer
> source 0.03, used with his approval, facts only: CLAUDE.md rule 3) ships a `dplayx.dll`
> that replaces DirectPlay with TCP in a star through the host, on port 47700. With it two
> stock GOG `Lords2.exe` processes play LAN multiplayer; he reports 212 of 212 of his
> per-turn sync checks matching across two PCs, and a battle played. So the original's
> LAN path is now **a potential oracle** for any question about what its multiplayer does,
> run under his DLL with his exe patches off (`mpfix=0` in `lotr2net.ini`; his `ui`,
> `lobby`, `continue` and `pace` patches are always on and change the menus and the pace,
> not the commands). It is still not a model: the defects below are why we rewrote it.

**The original's defects, from Wolfe's notes, each checked against our decompilation.**

* **Late commands.** [D] A command is due at `NetJournal_DueTick` (`0x00446E21`): the
  highest `g_netPeerTick` (`0x0053E8D0`) among live humans plus the lead `DAT_00544094`,
  which `FUN_00446F84` sets to 50 and each late report (`NetCmd_ReadLateReport`
  `0x00446935`) raises by 1 or 2. `NetCmd_WriteSendSupplies` (`0x00444060`, command `0x2F`)
  is the one writer that passes a literal 25 instead (`push 0x19` at `0x00444066`).
  `NetJournal_RunDue` (`0x004472CE`) runs every
  armed record whose tick is `<=` the current one, so a record that lands after its tick
  runs at the receiver's next pass, a different tick than on the sender. Nothing prevents
  it: `Net_Pacing` (`0x0043DE70`) lets a peer run 400 ticks past the slowest before its
  hard stop (`g_paceDutyTable`'s empty row). Wolfe's rig counted 42 to 203 late commands
  with his fixes off and 0 to 12 with them on (stop at 30 ticks, command `0x2F` at 50).
* **Same-tick order is arrival order.** [D] `NetJournal_RunDue` collects due records in
  journal slot order, and a record's slot is the first free one when its packet arrived
  (`NetJournal_FreeSlot` `0x004476E4`), so two commands due on one tick run in a different
  order on peers that received them in a different order. The only reordering is the
  battle-selection one above (§*The original's command layer*). Wolfe's fix sorts the
  due list by tick, action id and arguments. [V] on a second defect in the same loop: the due
  list is 100 entries (`0x00515990`) and the collection loop over 400 records has no bound.
* **The acting lord comes from the payload.** [V] for the two read: `NetCmd_Read_0A`
  (`0x00442361`) writes `g_netPeerTick` at the realm in payload byte 3, and `NetCmd_Read_24`
  (`0x00443587`) zeroes the strength of the realm in its payload. `Net_ApplyPacket`
  (`0x0043EAC1`) stores the sender in `DAT_00515B28` before the handler call, and the
  only readers address replies with it (`00440000.c:903`, `:909`, `:5124`). Wolfe's survey
  of every handler finds none that checks the payload's realm against the sender. Ours
  binds each joiner to the seat the lobby gave it (#28).
* **Pace.** [D] A level peer steps twice per wall-clock gate (`Net_Pacing` returns −2,
  `Sim_StepsThisFrame` `0x004BB978` turns any negative into 2 steps), where single player
  steps once. Wolfe measured 162 ticks/s against 83 at speed 9.
* `bugs.md` B296 (`NetAct_EndTurn` tests an uninitialised local) and B297 (no victory when
  the last opponent is removed remotely), with B295 (the AI rally request outlives its
  battle) which Wolfe found as a multiplayer desync and which bites single player too.

The GOG build cannot start Internet play at all. `Lords2.exe` loads its network stack
dynamically, and the strings sit together in the data section at file offset 919,340:

```
Failure has occured with Internet play.
XXX.XXX.XXX.XXX
SNWValid.dll     SNWValidate
Initialization Error / File load error
SierraNW.dll     InitializeDLL / CloseDLL
```

**Neither DLL ships with the game, and neither is present in Windows.** Verified: no
`SNWValid.*` or `SierraNW.*` anywhere on the install drive, nor in `System32`, nor in
`SysWOW64`. Choosing Internet play therefore reaches the "not found in Windows system
folder" dialog and stops.

That dialog is **not** a symptom of our hard-link sandbox, which was the obvious suspicion
when it first appeared. The sandbox is a faithful link of the install; these files were
never there to link.

Two consequences. The original's Internet path cannot serve as an oracle even in principle,
so there is nothing to compare a protocol against and no reason to want one — the design
below owes the original nothing. And the DirectPlay call sites found earlier
(`0x004B826E`, `0x004B7FCE`) belong to the *other* multiplayer path, LAN, which is the only
one that could ever have run on this build.

**The transport layer is now named, and it confirms the paragraph above from the inside.**
`docs/symbols.md` §*Networking transport* has the whole of it; three things from it bear on
this section.

* **There are exactly two transports and they are never both live.** `g_dplay`
  (`0x004E2A2C`) is an `IDirectPlay2`; `g_sigs` (`0x004E2A30`) is a `0x74`-byte
  `ASIGSSession`. `Net_SendPacket`, `Net_PumpReceive`, `Net_Shutdown` and `Net_LeaveGame`
  each branch on which is non-null and do the equivalent thing twice.
* **`Sigs_LoadDlls` (`0x004B64D8`) is the dialog.** It loads `SNWValid.dll` first, calls its
  single export `SNWValidate`, and frees it again *before* it will even try `SierraNW.dll`.
  So the licence check is what the GOG build fails, and it fails ahead of any networking at
all — so nothing about the protocol can be observed on this build.
* **`Sigs_BindExports` (`0x004B6754`) is the entire transport surface**, nineteen
  `GetProcAddress` calls with literal names: `SendTCPMessage`, `SendTCPPointMessage`,
  `RecvTCPMessage`, `PeekForTCPMessage`, `CheckForAnyTCPMessage`, `GetNumberOfPlayers`,
  `PingTime` and the rest. That is a *description* of what Sierra's matchmaking DLL offered,
  recovered without the DLL —, it tells
  us what the original expected, not what we should build.

One detail is worth carrying into our own design as a thing **not** to copy.
`g_netPlayerJoined` (`0x004E5A90`) is an `int[5]` written by the SierraNW callback thread —
`Net_MarkPlayerJoined` sets a slot to 1 — and drained by `Net_PumpReceive` on the game
thread, which turns each 1 into a session event and then a 2.
kind. `Sigs_MonitorThread` (`0x004B7052`) goes further and calls `ShowWindow`,
`SetForegroundWindow` and `SetFocus` on the game window from that background thread.

> ## Corrected by the implementation — read this before the design below
>
> Building this design found **ten places where it is wrong**. Where the document and the
> crate disagree, **the crate is right**: it is tested and the document is not. The
> sections below are left as written; this is the errata.
>
> 1. **§4's per-tick hash silently skips ticks.** A peer does not simulate exactly one tick
>    per packet — it runs `input_delay + 1` at session start and after every stall, and
>    every packet in that burst repeats the same ack. Measured on a live two-peer session,
>    acks ran **2, 5, 8, 11, 14: ticks 12 and 13 were never compared by anyone.** §6
>    promises a hash every tick and §4 cannot deliver one. Fixed with a bounded list of
>    unreported acks — one entry in steady state, the whole run during a burst.
> 2. **§4's packet has no sender field.** Fine for a two-peer battle where the connection
>    identifies the sender, but §5's kingdom layer relays through a host. Most packets are
>    empty, so "player 3 sent nothing" and "player 4 sent nothing" are the same bytes.
> 3. **§4 cannot express "I have not simulated anything yet."** Tick 0 is real and hash 0
>    is real, so the first packet of every session has to lie.
> 4. **§6's "hash subsystems separately in debug builds" is backwards.** Desyncs are
>    reported by players, and players run release builds. Sections are now computed in
>    every build; only *exchanging* them stays conditional.
> 5. **§6's dump asks for state at both the last agreed and the diverged tick.** A rolling
>    full-state snapshot is the per-tick whole-world cost §2 chose lockstep to avoid, and
>    it is unnecessary — the dump carries seed, initial state and commands, so the agreed
>    state is a replay away. Only the diverged state is unrecoverable.
> 6. **§5 is the same session as §4, not a second one.** The game runs one session for the
>    whole game with `Config::battle()` (`net/live.rs:91`, `net/live/seats.rs:30`); End Turn
>    is an ordinary command and every overworld order ticks like a battle order (§5 now says
>    so). `Config::kingdom()` (`input_delay = 0`) is in `l2-net` and nothing in the game uses
>    it. Host relaying is transport topology, invisible
>    above the trait. Verified with five players through the identical code path.
> 7. **§7's `Transport` trait needs `peers()`.** Otherwise the caller keeps its own
>    connection list, it drifts from the transport's, and one player silently stops
>    receiving turns.
> 8. **D-2 misses an overflow hazard.** Rust's `+` panics in debug and wraps in release, so
>    a debug peer and a release peer compute different numbers from identical inputs, and
>    no single-profile test can see it. Fixed-point arithmetic saturates in both.
> 9. **§7's "reliable, ordered delivery" is load-bearing, not a preference.** A test that
>    drops packets shows the session never recovers and waits forever — correct behaviour,
> and the clearest argument that the transport cannot be a bare UDP socket.
> 10. **A pacing hazard the design omits.** `advance()` stops when it runs out of
> *commands*, not time, so a caller looping until `Waiting` runs the battle as fast as
>     the CPU allows — right for replay and catch-up, wrong for live play.
>
> 11. **The crate contradicted itself about where framing lives**, and this document took
>     the wrong side. §7 and `transport.rs`'s module doc said framing belongs *above* the
>     trait; the trait's own doc said below. **The trait is right**: framing above the seam
>     means every caller has to know it is talking to a stream, which is the one thing §7
>     says nothing above the seam may know.
> 12. **`Transport::broadcast`'s default silently skipped peers** — errata 7 arriving
>     through a different door. It used `?`, so the first failing peer aborted the loop and
>     everyone after it was skipped: a host whose player 2 has just dropped never sends the
> turn to players 3, 4 and 5, and the game stops with no error near the cause.
>     `Loopback` cannot produce that failure at all, since a partitioned peer still returns
>     `Ok`, so **181 tests** passed over it and one real socket plus one ordinary disconnect
>     found it *(181 is frozen: it is the size of the crate's suite on the day this was
> found, and the point is that all of them passed — updating it to today's number would
>     erase the measurement)*. **Now fixed in the core**: every peer is attempted, the first
>     error reported afterwards.
> 13. **`peers()` is necessary but not sufficient.** The trait cannot say *why* a peer went,
>     or guarantee that everything it sent was handed over first — and a caller that halts
>     on disconnect without that ordering discards its peer's final tick packets.
> 14. **Windows sends RST, not FIN, when a peer closes with unread data** — the ordinary
>     alt-F4-mid-tick. Classifying `Ok(0)` as goodbye and everything else as an error
>     reports the most common way a session ends as an unexplained I/O fault.
> 15. **The checksum had a hole in it, and it was in the state, not the protocol.**
> Everything above is about hashing the right ticks. This is about hashing the right
>     *fields*. Four county fields — `labour_wanted`, `labour_useful`, `labour_share` and
>     `industry_share` — were missing from `l2_kingdom::save`'s `Encode` impl, and because
>     §6's checksum runs through **that same impl**, they were missing from the per-tick
>     hash as well. Two of them are what the labour allocator allocates *from*. So two peers
>     could diverge on real simulation state and every checksum they exchanged would report
>     agreement — the exact failure this whole document exists to make impossible, live in
>     the tree, for as long as the encoding was hand-written.
>
>     It was found by a **save round trip**, not by anything in this layer: a decoded
>     kingdom compared equal on its checksum and unequal on `PartialEq`, which can only
>     mean fields outside the encoding. Two consequences worth keeping. **Sharing one
> encoder between the save and the digest is what made the save able to find it** —
> that is D10's payoff and the argument for not giving the digest its own serialiser.
>     And **`#[derive(PartialEq)]` is the only exhaustive reader of a struct we have**;
>     everything else is a hand-written list that stops at what somebody remembered.
>
>     The four lines are restored (save `VERSION` 5) and **the mechanism is not fixed**.
>     `every_part_of_the_state_reaches_the_bytes` is still a hand-written enumeration, so
>     it still cannot fail for a field nobody listed. `docs/decisions.md` C30 records that;
>     deriving the enumeration instead is outstanding work.
>
>     **Done, and it found the rest of the hole — `docs/decisions.md` C39.** The
>     enumeration is deleted. What replaces it is two halves, neither of them a list:
>     a fixture with **every field holding something other than its default**, compared
>     after a round trip with `#[derive(PartialEq)]`; and a census that reads the struct
>     definitions out of `crates/l2-kingdom/src`, walks the types from `Kingdom`, and
>     requires every field it finds to be furnished. Over a saturated fixture the single
>     `assert_eq!` *is* the completeness check, because a field the encoder drops comes
> back holding the default and the default is the one value the fixture never holds.
>
>     Its first run found **twelve more fields in neither the save nor the digest**:
>     eleven on `Realm` — including `pairs`, the entire diplomatic matrix, so two peers
> could have diverged on every alliance, grudge and standing in the game with every
>     checksum agreeing — and `Unit::defence_mark`. Save `VERSION` 10.
>
> Two properties, not one, and the second is easy to miss: a *field* can go missing
>     from a record, and a whole *record* can go missing from the walk over an array.
>     `no_record_slot_is_silenced` covers the second by looping over the array lengths.
>     The original game has exactly that bug in its own sync checksum:
>     `Sync_BuildDigest` (`0x00440231`) fills eight per-block digest bytes and, as its
>     **last statement before computing the total**, overwrites byte 7 — the battle-unit
>     block — with the constant 1, so that block's divergences are silenced in the shipped
>     build. `[V]`, and recorded on that function in `docs/symbols.json`. **This class of
>     defect is what happens whenever a completeness
>     check is written by hand.** The lesson to carry is structural: *completeness must be
>     derived, not remembered.*
>
> **Now verified:** the default port is Unassigned in the IANA registry for both TCP and
> UDP, and sockets have been opened — 20 tests drive two real peers on loopback, including
> one asserting that the same command schedule produces identical per-tick checksums over
> a socket and over `Loopback`. The network decides *when*, never *what*.
>
> **Still unverified:** anything past loopback — real loss, NAT, MTU, cross-machine. TCP's
> head-of-line blocking under genuine packet loss is §7's central argument for TCP and
> remains reasoned. Hashing cost at one hash per 16 ms tick is still unmeasured.

This document is written *before* the network layer exists, and deliberately so.
Almost everything in it is a constraint on the **simulation**, not on the network
code — and the simulation is being written now. Determinism costs very little if
it is designed in and a great deal if it is retrofitted, because retrofitting it
means auditing every arithmetic expression and every iteration order in the
engine at once.

**If you are writing simulation code today and read nothing else, read
[§3, the determinism contract](#3-the-determinism-contract).** In one line: no
floats, no `HashMap` iteration, no clocks, no ambient randomness, and `step()` is
a pure function of `(state, commands)`. Those five cost nothing to honour now.

The original game's networking was investigated first and is **not** the basis
for any of this. We will never play against the 1996 binary, so its wire format
is something we would learn and then discard. What was found is kept as
[Appendix A](#appendix-a--what-the-original-did) because it explains why we are
replacing the transport.

---

## 1. Two layers, two very different problems

Lords of the Realm II is two games stacked on each other, and they have almost
nothing in common as networking problems.

| | Kingdom layer | Battle layer |
|---|---|---|
| Model | Turn-based, phase machine | Continuous, real-time |
| Participants | up to 5 | 2 |
| Input delay | 32 ms (2 ticks) | 32 ms (2 ticks) |
| Sync frequency | every 16 ms tick | every 16 ms tick |
| State size | whole world | one 80×80 field |
| Entity count | ~150 units, 1–17 counties | up to thousands of soldiers |

Where those numbers come from:

- **5 players** — *verified.* `g_playerStartCount` is 5, 4 or 2 across the
  shipped maps (`docs/symbols.md`), and the original opens its DirectPlay
  session with `dwMaxPlayers = 5` (observed live; Appendix A).
- **2 sides per battle** — *verified.* A `.skr` battle map carries exactly two
  army records, `base + mapIndex * 0x58` with armies at `+0x00` and `+0x2C`
  (`docs/formats/skr.md`).
- **80×80 battlefield, ~150 units, 1–17 counties** — *verified*, from
  `docs/formats/skr.md` and `docs/symbols.md` (`g_units` is 150 records,
  `g_countyCount` caps at 17).
- Tick rate and latency budget are **ours to choose**. We have not measured the
  original's battle tick rate and do not need to.

The two layers get the *same mechanism* (deterministic lockstep), and in the code the
same parameters too: one session runs the whole game, overworld and battles alike, on
`Config::battle()` (`net/live.rs:91`). One mechanism is worth a lot: one determinism
contract, one desync detector, one replay format, one test harness.

---

## 2. Decision: deterministic lockstep, not state synchronisation

**Lockstep**: every peer runs the identical simulation, and the only thing that
crosses the wire is the *player commands*. **State sync**: one authority runs the
simulation and ships the resulting world state to everyone else.

We choose lockstep, for four reasons.

**It is the only one whose cost does not scale with the world.** A battle can
have thousands of individual soldiers on an 80×80 field. State-syncing that many
entities several times a second is the expensive design; shipping "player 2
ordered unit 7 to move to (34, 12)" is a handful of bytes regardless of how many
soldiers are on the field. The kingdom layer is even more lopsided: an entire
turn is a few dozen commands against a world state of hundreds of kilobytes.

**We control the simulation, so determinism is available to us.**
This is the reason lockstep is usually rejected and the reason it is right here.
A team wrapping someone else's physics engine cannot guarantee bit-identical
results; we are writing every line of the simulation, in Rust, against a design
(`docs/decisions.md` D4) that already insists on owning a plain `Vec<u8>`
framebuffer. The same instinct applies to
the simulation.

**Replays come free, and this project needs replays more than most.** A lockstep
session is fully described by `(initial state, seed, ordered command stream)`.
That is a complete, tiny, replayable recording — and `docs/decisions.md` D7 is
already emphatic that two implementations agreeing proves little, while a
property of the data itself is a real check. A recorded battle that must replay
to a bit-identical final state hash is exactly that kind of check, and it runs in
CI on one machine with no network at all.

**The turn layer is lockstep whether we call it that or not.** A turn *is* a
batch of commands applied in an agreed order. Building the kingdom layer as
state sync would mean inventing a second mechanism to do something the first one
already does.

### What lockstep costs, stated plainly

- **Every peer simulates everything.** No thin clients, no spectators-on-a-phone.
  Fine here: the simulation is a 1996 game's worth of work.
- **The slowest peer sets the pace.** If one player's packet is late, everybody
  waits. This is the "Waiting for player…" banner every 90s RTS had. It is a real
  user-visible cost and the honest alternative is not "no wait" but "rollback",
  which is far more complexity than this genre earns.
- **One divergence anywhere breaks the whole game**, and the symptom appears
  arbitrarily far from the cause. This is the genuine risk of the design, and
  §6 exists entirely to manage it.
- **Late join needs a full state snapshot**, not a command stream. A seat that
  rejoins takes the host's world in one message and checks its digest
  (`Live::rejoin`, `net/live/seats.rs:21`, C260).
- **Every peer knows everything**, so a modified client can see through fog of
  war. See §8.

---

## 3. The determinism contract

These are requirements on simulation code. They are listed as numbered rules so
that a code review or a CI lint can cite one.

A "simulation crate" means any crate whose code runs inside `step()`. The intent
is that these live in one crate (`l2-sim`, not yet created) whose dependency list
makes most of the rules structurally impossible to break.

### D-1 — No floating point in the simulation

No `f32`, no `f64`, anywhere a simulation result depends on it.

Rationale: floats are *mostly* deterministic across machines under IEEE-754, and
"mostly" is what makes them dangerous. `x87` versus SSE, fused multiply-add,
compiler reassociation under optimisation, and library functions (`sin`, `sqrt`,
`powf`) that carry no cross-platform bit-exactness guarantee all reintroduce
divergence — and they do it silently, on one player's machine, an hour into a
game.

The original is a 1996 32-bit integer game; its
map is a 64×64 byte grid, its units are 150 fixed records, its blitters copy
bytes.
reimplementing.

### D-2 — Fixed-point where fractions are needed

Provide a single `Fixed` type — Q16.16 in an `i32` is the obvious default, with
`i64` intermediates for multiply and divide — in a leaf crate, and use it for
positions, velocities, and combat fractions. All operations must be explicit
about rounding; no "whatever the hardware does".

### D-3 — One seeded PRNG, owned by the simulation state, algorithm frozen in-tree

The generator must be a field of the simulation state, advanced only by
simulation code, and serialised with the state.

**Write the generator ourselves.** Thirty lines of PCG32 or xoshiro256++ in our
own crate. This is not not-invented-here: the value stream must be frozen
*forever*, because a change to it is a silent desync between a player who
updated and one who did not, and between a replay and its recording.

The obvious alternative is `rand_pcg` or `rand_xoshiro`, and it was checked
. The rust-random project's own reproducibility policy
says, verbatim:

> A change is considered **value-breaking** if it is not API-breaking yet would
> result in changed output values of a deterministic stochastic process using
> only unchanged parts of the `rust-random` API. Value-breaking changes are
> permitted in minor versions.

That is a well-run project being honest about a promise it declines to make —
and it is exactly the promise we need. The practical risk is small: PCG and
xoshiro are externally specified algorithms whose streams have not moved, and
both crates test against published reference vectors. But it is not our risk to
accept, because the failure lands in someone else's game months later, as a
desync. (`rand_xoshiro` additionally carries no reproducibility statement in its
own crate docs at all — only the project-wide policy above applies.) If we ever
do depend on one, pin an exact `=x.y.z`, never a caret range.

A frozen algorithm with test vectors in the repo is strictly safer, and it
matches how `l2-formats` and `l2-mods` are already built (both deliberately
dependency-free — see their `Cargo.toml`).

Corollary: **no ambient randomness.** No `rand::thread_rng()`, no
`getrandom`, no time-seeded anything inside `step()`.

#### D-3a — Where the original's stream is unrecoverable, reproduce the *shape* and seed it from the command

**The case that forced this, and the first one in the tree.** `PlayerStart_Shuffle`
(`0x00497E65`) is what makes which realm you play differ from game to game: `Game_NewGame`
runs it between `Mercenary_Init` and `PlayerStart_Compact`, and it re-deals the live entries of
`g_playerStartTable` into each other's slots — for each source entry `i` it draws a random
offset, `pos = (rand & 3) + 1 + i` wrapping at the live count, then probes forward for a free
destination. `docs/environment.md` had already recorded the realm-to-county assignment as
*"rolled per game"*, from two independently created England turn-one saves disagreeing about
it. This is the code that rolls it.

**We cannot reproduce its numbers and should stop trying.** The original's generator is an LFSR
whose state at that call depends on every draw since process start — the splash timing, the
menu, the map load.. So `l2_scenario::newgame::shuffle_starts`
reproduces the *algorithm* on our own `Pcg32`: the same `(rand & 3) + 1 + i`, the same wrap, the
same forward probe, the same order of entries. Identical structure, a different stream.

**And therefore the seed is a parameter, not ambient.** This is the whole determinism content
of the decision, and it is why the entry exists:

- A new game is **state that every peer must agree on**, exactly like a tick. If one peer
  shuffled from `thread_rng` and another from its own clock, the two would be playing different
  maps before the first command was ever sent — a desync at frame zero, which is the one place
  the digest cadence in §6 would not localise,
  back to.
- So `shuffle_starts` takes its seed as an argument, the lobby settles it the way it settles the
  ruleset hash (D-12), and it travels in the game-start command. **No call to it may pass a seed
  the caller invented locally.** That is D-3's *"no ambient randomness"* applied to world
  construction, which is a place people do not think of as simulation and which is squarely
  inside `step`'s preconditions.

**The general rule, since this will happen again.** Wherever the original's stream is
unrecoverable — and it will be, everywhere the LFSR's history matters — the reproduction is
*structural*: the same draws in the same order, consuming the same number of values, so that the
shape of the outcome distribution and the number of PRNG advances both match. Say so at the call
site, label the claim `inferred`, and never let the impossibility of
matching the stream become an excuse for a different *algorithm*. A different algorithm is a
different game; a different stream is a different roll of the same dice.

`docs/decisions.md` C62.

#### D-3b — The chosen shield is world-building input, and it goes in `Start`, not `Hello`

The second thing world construction reads that the map cannot answer for itself, and it looks
like presentation until you follow it: **which colour each person picks on setup page 4.**
`Realms_AssignLords` (`0x0049CAAA`) marks every human's shield taken, then hands each AI the
lowest shield nobody holds *in realm order*, and then picks that realm's **lord** out of
`g_lordChoice` keyed by the shield it just got. So the choice moves which realm flies which
colour **and which of the four lords sits behind it** — a value in `RealmState`, in the save
body, inside `Canonical::hash_of(kingdom)`. Two peers who disagree about it are playing
different games from tick 0. `docs/rules.md` §7a.

It therefore belongs **in `lobby::Start`, beside the seed and the roster** — concretely as a
field on `lobby::Player`, next to the name, which is the other per-seat thing the host
collects and broadcasts. `l2_game::scenario::new_game` already takes it as a parameter rather
than reading it off a screen, for the same reason `shuffle_starts` takes its seed as one.

**And it does *not* belong in the `Hello` handshake**, which is the mistake worth naming
because the quirk set was once put there (#300). `Hello` carries things that must **match** and
that a joiner cannot be handed — protocol, engine build, ruleset hash — and refuses the
session when they differ.
A shield is the opposite shape: it is *per player* and every player's is deliberately
different, so there is nothing to compare and refusing on a difference would refuse every
game. What it needs instead is **arbitration**, which the original already does: `FUN_00432FAB`
keeps a claim table (`DAT_0057CB40`) and ignores a click on a colour somebody else
holds. The host owns that table for the same reason it owns the roster and the seed.

The general form, since the two keep being confused: **agreement is not the same as
identity.** A value every peer must hold *the same* goes in the handshake and refuses on
mismatch; a value every peer must *know* — and which is legitimately different per seat —
goes in the start command and is arbitrated by the host. Putting the second kind in the first
makes peers who compute identical states refuse to play, which is D-12's own failure mode
inverted, and it is the same argument that keeps presentation quirks out of `Hello`.

### D-4 — No hash-ordered iteration

Never iterate a `HashMap` or `HashSet` in simulation code. Rust's default hasher
is randomly seeded per process specifically so that iteration order differs
between runs — which is exactly the bug we cannot afford.

Use `Vec`, `BTreeMap`/`BTreeSet`, or an index-ordered arena. The original's own
data layout is already the right shape: `g_units` is a flat 150-entry array
indexed 1..149, and code walks it in index order.

### D-5 — No wall clock, no scheduler

No `SystemTime`, no `Instant`, no frame delta time, no `thread::sleep`-derived
values, no work whose result depends on how many threads finished first. **Time
inside the simulation is the tick counter and nothing else.** Render-side
interpolation may use real time; it must not feed back into `step()`.

### D-6 — No addresses, no allocation order

Nothing derived from a pointer value, an allocation address, a `HashMap`
capacity, or the order the allocator happened to hand out memory may reach the
simulation.

This is not hypothetical. The original game demonstrates the bug: the
`guidApplication` it puts in its DirectPlay session description was **different
on every run** (observed: `{A09FFA29-DF90-71AC-…}`, `{7192BCDB-DF90-71AC-…}`,
`{2BC84424-DF90-70C8-…}`), with a byte pattern that looks like a module address
repeated into the field. Whatever the exact cause, a value that is supposed to
identify "this game" and instead identifies "this process" is the
class of defect this rule forbids. *(The observation is verified; the
address-derivation explanation is inferred.)*

### D-7 — Total orderings, with an id as the final tiebreak

Any sort inside the simulation must use a comparator that is a total order, with
a unique stable id as the last key. `sort_unstable_by` on a key with ties is a
desync waiting for a different allocation pattern.

### D-8 — Deterministic entity allocation

Ids are assigned by a deterministic rule, not by whatever slot the allocator
returns. First-free-slot scanning — which is exactly what the original's
`Unit_Spawn` does over `g_units` (`docs/symbols.md`, verified) — is a good rule:
it is total, it is reproducible, and it survives serialisation.

### D-9 — No parallelism inside a tick

No `rayon`, no work-stealing, no "spawn a thread per county". If a tick ever
becomes slow enough to need parallelism, the parallel section must have an
order-independent reduction and must be justified in `docs/decisions.md`. Until
then the rule is: don't.

### D-10 — Canonical command encoding

Commands are serialised by hand-written code with fixed widths and fixed
endianness (little-endian, to match the file formats we already read). No
derive-based format whose layout could shift with a dependency version. A
command must round-trip byte-identically.

### D-11 — `step` is a pure function of state and commands

```
fn step(state: &mut State, commands: &[Command])
```

No file I/O, no logging that reads back into the simulation, no globals, no
`static mut`. Everything the tick may read is reachable from `state` and
`commands`. This rule is what makes the replay harness in §6 possible, and it is
the one worth defending hardest in review.

### D-12 — The ruleset is part of the version

Two peers must agree on: protocol version, engine version, **and the mod set and
load order**. `l2-mods` exists to let mods change the simulation, so a mod
mismatch is a guaranteed desync with a confusing symptom. The session handshake
must exchange a hash over the resolved ruleset — `l2-mods` already tracks which
mod and line set each value, so the material for that hash exists.

**And the quirk set, which is agreed by being given, not by being compared.**
`l2_kingdom::kingdom::Options::quirks` says which of the original's
defects this game reproduces (`docs/bugs.md` §6, `decisions.md` C62). It changes
what the simulation computes, so it is the same argument with a different noun:
two peers who disagree about one compute different games from identical
commands. The set must be identical on every peer before the first tick.

The handshake used to get that by comparing: `Hello::quirks`, and a refusal that
sent the joiner to tick boxes until its list matched the host's. A mismatch is
the right refusal only when the joiner **cannot** take the host's value: another
build, another protocol, other mod tables. A quirk set is
one `u64` that every copy of one build reads alike, and the build is already
checked. So the host's set travels in `Roster::fixes`, in every roster and in
`Start`, and each peer builds from it (`l2_game::net::fixes`). One source makes
the peers identical by construction, which a comparison could only test for. It
is the shape this section gives the seed and the setup options.

A joiner's own set never reaches the session. `Link::own_fixes` keeps it while
the session runs and `net::restore_own` writes it back to the world when the
player leaves. A game carried on alone (`continue_alone`) takes the
player's own set back (C464). A save still carries the set its game played, but
a save one player loads takes the player's own instead. A network game's set does not change while it runs: `SetQuirk` is
refused under lockstep, on every seat, so no player changes the rules under the
others.

Three things about the quirk set's placement are worth stating, because each is a
decision somebody could reasonably make the other way:

* **It is its own field, not folded into `ruleset_hash`.** A quirk set is the
  host's choice on a settings page; a ruleset is a mod list. Hashing them together
  would refuse a joiner whose mods match perfectly over a setting the host hands it
  anyway.
* **The per-tick digest covers the**
  same value: `Options` is in the save body and the save body is what
  `Canonical::hash_of(kingdom)` hashes, so a mismatch does eventually show as a
divergence (dumped, then resynced: C256). But only at the first tick a quirk *touches* — for the
  harvest rule, the end of the first Winter. `Start` settles it before the first
  tick; the digest is the check that it did.
* **A *presentation* quirk is not here and must not be** (`docs/bugs.md` §6.3a).
  It cannot change a turn, so putting it in the agreed configuration would make
  two peers who compute identical states refuse to play — which is D-12's own
  failure mode inverted. Presentation quirks live on `Assets`, above every crate
  that computes anything, and `crates/l2-testkit/tests/quirks_catalogue/main.rs`
  fails if one is filed in the other home.

**The battlefield zoom (C291) travels the same way, for another reason.** It
cannot change a turn, so nothing would desync. But a seat zoomed out sees more
of the field than one that is not, and nothing in the room lets the players
agree to it. The host's `Prefs::battle_zoomed_out` goes out as
`Roster::far_battles`; under lockstep `Game::battle_zoomed_out` reads it and the
Z key and the Options row are held. A preference, not a quirk: it is given, not
compared, so nothing refuses. Each player's own preference is untouched in
`prefs.ini`. At an odd window scale of 3 or more the zoomed-out
picture is drawn at the even scale below, with black borders (C424). A seat at scale 1 is
not zoomed out. The frame's width differs from seat to seat.

### Enforcing this

Rust cannot `#![forbid(float)]`, so enforcement is structural plus mechanical:

1. **Dependency structure.** The simulation crate does not depend on `rand`,
   `rayon`, or anything needing `std::time`. Most of D-3, D-5 and D-9 then
   cannot be broken without an obvious `Cargo.toml` change that shows up in
   review.
2. **A CI grep** over the simulation crate for `f32`, `f64`, `HashMap`,
   `HashSet`, `Instant`, `SystemTime`, `thread_rng`, `sort_unstable_by`, with an
   explicit allow-list of reviewed exceptions. Crude, and crude is fine — it
   catches the accidental cases, which are the ones that happen.
3. **The replay test** (§6). It is the only check that catches a violation
   nobody thought to grep for.

---

## 4. Battle layer

### Tick model

The session tick is the game's own tick, **16 ms** (`TICK_MS`, C193), not a separate
network clock. Each due game tick calls `Live::pump` once. One session tick is one
`step_game` (`net/sim.rs`): that tick's commands, then `frame`, which advances the turn
clock and either the battle in progress or turn resolution. The same session carries the
overworld and every battle (§5), so whatever paces the session paces both.

### Pacing: the host is the clock (#26, C295)

Before #26 nothing held the session to the clock. Every pump ran up to four ticks whenever
the packets were in hand, and a seat seals only `input_delay` ticks past its own. So the
network set the game's speed: 4× on a LAN, and about (D+1) ticks per round trip on a slow
link. Measured 2026-11-28 over real TCP, with joiners behind a delay proxy
(`net_game` `speed`, the same delay each way, every seat pumped at the same instant):

| one-way | 2 seats before | 2 seats after | 4 seats before | 4 seats after |
|---|---|---|---|---|
| 0 ms | 400 % | 100 % | 300 % | 100 % |
| 8 ms | 300 % | 100 % | 150 % | 100 % |
| 16 ms | 150 % | 100 % | 75 % | 100 % |
| 32 ms | 100 % | 100 % | 50 % | 100 % |
| 50 ms | 75 % | 100 % | 38 % | 100 % |
| 100 ms | 43 % | 100 % | 22 % | 100 % |
| 150 ms | 30 % | 100 % | — | 100 % |

The old speed depends on frame phase, which nobody controls. It moves in steps of
3 ticks per k frames. `crates/l2-net/tests/latency.rs` replays `Live::pump` over a model
network, with each seat 5.3 ms out of phase. At phase 0 it matches the rows above exactly,
except at 16 and 32 ms, where it is one frame faster. [I] There the proxy's thread wake
pushes a delay of exactly n × 16 ms past a frame boundary. With the 5.3 ms phase, the
model's 2-seat column reads 400, 300, 200, 120, 86, 46, 30 %. Its after column is 100 %
(at most 101 %) for 2 and 5 seats, from 0 to 150 ms, with or without 10 ms of jitter:
`cargo test -p l2-net --test latency -- --ignored --nocapture`.

**The rules, in `Live::pump` and `l2_net::Pace`:**

1. **The host runs one tick per pump**, plus a debt of at most `DEBT` = 3 ticks it owes
   its clock. After a stall of any length, the game carries on: it makes up at most 3
   ticks (48 ms), never the stall's wall time. A burst of fast battle after every hiccup
   would be the old defect in small.
2. **A joiner has no clock of its own.** It runs one tick per pump as the host's packets
   allow. It runs more, up to `CATCH_UP` = 2 a pump, only while more than `KEEP` = 1 tick
   stands ready. That is how a seat left behind catches up to the others, and the one
   tick in hand keeps a frame of jitter from stepping it 0 and then 2. Steady state is one
   tick per frame; a pump that catches up runs at most 2×. [D] The cap bounds how fast
   a joiner visibly catches up: a brief speed-up, never a jump.
3. **The host sets one input delay for every seat** from what it sees: `Pace::pumped`,
   `arrived`, and `judge` every `PERIOD` = 16 pumps (256 ms).
   - A stall that ends within `HITCH` = 32 pumps was latency the delay did not cover. It
     raises the delay by half the stall's length, at most 4 a period.
   - A longer stall is a hitch or a drop, and raises nothing.
   - The delay comes down by one only after `CALM` = 20 periods (5 s) in which every
     joiner's packet arrived at least `LOWER_AT` = 5 ticks early.
   - A delay it stepped down to that then stalled is not tried again for `FORGET`
     (60 s). The early margin did not predict it: a 4-seat 50 ms star went 9, 8, 7, 6,
     stalled, 8, every 15 s (measured). With `FORGET`, it stalled once at 6, then held 8
     with no stall (32 s run). That is at most one stall a minute.
   - A single stall of 8 pumps or more, such as one TCP retransmit, raises the delay by
     `MAX_RAISE` = 4. Coming back down takes about 20 s. [D] raise fast; accepted.
   - It is clamped to 2…24 ticks (32–384 ms). Raise fast, lower slowly, as AoE did
     (*1500 Archers*, GDC 2001).
   - The host sends `Message::Delay` when the delay changes. A rejoining seat starts on it
     (`Rejoin::delay`), and a resync leaves it alone.

Why the host alone can judge:
- [I] A joiner's lateness, from a slow link, two hops, or a slow machine, shows up as its
  packets arriving late at the host. So joiners report nothing.
- In steady state a joiner leads the host by about D − L ticks (L being one-way latency in
  ticks). A host-to-joiner link needs D ≥ L, plus a frame of pump phase.
- A joiner-to-joiner path crosses the host, so it needs about twice that.
- The delays it settled on, at 0 / 8 / 16 / 32 / 50 / 100 / 150 ms one-way, after 190
  frames: 2, 5, 5, 4, 5, 10, 13 for 2 seats; 2, 5, 5, 6, 8, 17, 22 for 4 seats. Over 32 s,
  the 4-seat 16 ms star stepped down to 3. Five seats much past 150 ms reach the 24-tick
  clamp, and are slow again.
- "After" is the speed over 250 frames, once 190 frames have settled. Every seat matches the
  host, with at most 2 frames that did not step exactly once.
  - The exception is 4 seats at 150 ms. After 190 frames its delay was still rising, and
    joiners ran 106–107 % while they caught up at 2× to each new delay. After 600 frames it
    was 100 %.

### Input delay, not rollback

A command issued during tick `N` executes on tick `N + D`. D is the host's delay above:
2 on a LAN, `Config::battle()`'s value. Every peer therefore has every seat's commands for
tick `N + D` before it needs to run it, and no peer ever has to un-run anything.

The delay is each seat's own. It is read only where a seat seals (`Session::next_packet`),
names its execution tick, and bounds what it accepts (`receive`). It is in no hash, replay,
`Hello` or `Start`. A packet carries the tick it is for, so seats on different delays agree
on every world.
- A seat whose delay rises seals the ticks in between at once, empty.
- One whose delay falls seals nothing until its tick catches up.
- `lockstep` `delay_tests` changes it on three seats at different ticks, both ways.

The cost is D ticks between click and response: 32 ms on a LAN, more on a slow link, where
the old code ran slow instead. The alternative is rollback with speculative execution and
re-simulation. It buys responsiveness at the price of making every piece of simulation
state rewindable, which is a large tax on every future feature. For a game whose battle
units are formations of soldiers, input delay is the right trade. **We do not build
rollback.**

### The tick packet

Every peer sends one packet per tick, **including when it has no commands**. An
empty packet is what tells the other side it may advance; without it "no input"
and "player disconnected" are indistinguishable.

```
TickPacket {                // l2-net/src/packet.rs
  tick: Tick                // the tick these commands execute on
  from: PlayerSlot          // the sending seat; the host relays (§8)
  commands: Vec<Command>    // canonical encoding, D-10; each carries slot and seq
  acks: Vec<Ack>            // (tick, state_hash) for each tick simulated since the
}                           //   last packet, up to MAX_ACKS (§6)
```

### Ordering within a tick

Commands from both peers are concatenated in a fixed order — by player slot,
then by the per-player sequence number — before `step()` sees them. Never in
arrival order. Arrival order is the network's opinion and it differs per peer.

### Stalling

If tick `N`'s packet from the other peer has not arrived when it is needed, the
simulation blocks, and the UI says so after a short grace period. When the packets resume, the
game carries on from where it stopped (*Pacing*, rule 1). The delay changes without a word
on screen. It does not
extrapolate, and it does not proceed with a guess: proceeding is a desync, and a
desync is worse than a pause. A seat silent for `QUIET` (5 s) is named on screen; one
silent for `TIMEOUT` (60 s, `net/live.rs:24`) is §8's *A seat that goes* (C260).

---

## 5. Kingdom layer

The overworld has no session of its own: it runs on §4's ticks. (This section once
planned a turn-at-a-time exchange, one command list per End Turn; the code does not
do that, and `Config::kingdom()` in `l2-net` is unused.)

1. Every overworld order — a tax rate, a ration, a levy, an army's move — is a
   `GameCommand`. `Game::issue` (`command/mod.rs`) puts it in the outbox, and it
   runs on every peer on tick `N + 2`, in slot order, through `Game::apply` with the
   issuer's realm as `player`. The screen shows the result at once by running the
   same order on a scratch copy of the world; the world itself changes only on the tick.
2. End Turn is a command too (`EndTurn`, `command/turn.rs:9`). In a seated game it
   marks the seat done (`ai_step = AI_STEP_DONE`), and the turn ends only when
   `every_seat_ready`, or when the turn clock runs out for every seat at once
   (`time_up`, from `Turn_End`'s `0x0049A010` expiry).
3. Turn resolution then winds forward inside `frame` (`net/sim.rs:30`), a step per
   tick, on every peer alike; a battle it starts runs in the same session.

So the overworld is checksummed every tick like a battle (§6), and an order is on
the wire within a tick or two of the click, not at End Turn.

### A letter between seats (C244)

A letter to a human lord is `GameCommand::SendLetter`, its text in the command.
Every peer applies it and stores the text in its `MessageQueue.letters[from]`;
only the addressee's ring takes the `0x0C` record, since `enqueue` refuses a
record whose `to` is not the local seat. The original does the same with net
command `0x49`: `NetCmd_WriteDiploLetter` (`0x004458E5`) sends the 0xCA-byte slot,
`NetCmd_ReadDiploLetter` (`0x00445960`) writes it on every peer, and `Msg_Enqueue`
(`0x00472BC5`) rings `g_localPlayer == to` only. The text is presentation: the
queue is per seat and outside the digest, so a text a peer never shows cannot
diverge a world. Carrying it in the command rather than a side channel keeps one
ordered stream and makes a recorded game replay the letters.

What a letter *does* is a second command, issued by the addressee's seat when it
applies the first, as the original's `0x49` reader sends `0x4A`/`0x4B` only where
`g_localPlayer == to`: a gift is `GiftReply` (`NetAct_DiploReply` `0x00448339`;
the gold moves only if the sender still holds it), an end of alliance
`EndAllianceReply` (`Diplo_BreakAlliance`). A letter to an AI lord is `PostLetter`
(opcode `0x48`, `Net_DiploPost` → `Diplo_Post`), applied by every peer. The
answers to a plea for help or attack are `SendLetter` kinds 7..=10 and change
nothing but the asker's ring.

### What a seat has open (C431)

A menu or panel, a letter and a battle's report are their seat's own and stop no tick. A fight being played
holds everyone. `advance`
(`turn/engine/control.rs`) hands the report to `Link::reports` on every seat at the tick the battle is
settled; closing it is no command. A battle's question does stop the world, on every seat at one tick,
because the armies stand on one tile until it is answered. The seat with the choice sends the answer, and
sends *no* itself after 20 seconds, as `Battle_PromptTimedOut` (`0x004BBEA7`) does `[V]`; the frame count behind
that is presentation, and only the command it sends reaches the world.

### The phase machine is part of the contract

Turn resolution must be an explicit, ordered sequence of phases, not "whatever
order the systems happen to run in". The original works this way already —
`g_turnPhase` is switched on by a state machine, and `Merchant_AdvanceAll` is
documented as *phase 6, step 1* (`docs/symbols.md`, verified). Ours should be at
least as explicit, because the phase list *is* the definition of the simulation's
order of operations, and D-7 depends on it being fixed.

### Snapshots

There is no per-turn snapshot exchange. What the code keeps instead:

- **The host's autosave** at the end of each turn's resolution (`keep_season_save` in `net/sim.rs`,
  `Save_RotateAndWrite` `0x0049A453`, C257): crash recovery.
- **The resync message** (§6, C256): the host's world sent on demand, the same
  encoding a rejoining seat loads (`Live::rejoin`, C260): late join.
- **The desync dump** (§6): what a divergence is diagnosed from.

---

## 6. Desync detection

In a lockstep design, this is the part that decides whether the whole approach
was a good idea. A desync detector that is added later will be added after the
first unexplained multi-hour debugging session.

### What we hash

A **canonical serialisation** of the simulation state — the same byte stream the
snapshot uses — never the in-memory image. A memory image includes struct
padding, `Vec` spare capacity and allocator-dependent layout, all of which differ
legitimately between peers and would produce false divergence reports. False
alarms are how a desync detector gets switched off.

**A field is in the digest when a simulation read depends on it** — not when it
is written by the simulation, and not when it merely looks like state. The test
is one grep: find the readers, and ask whether any of them decides a turn.

* `Fighter::anim` is **in**. `l2-sim/src/runner/simulation.rs:438` reads
  `anim == Motion::Dying` to decide a corpse is gone, and `:518` reads
  `anim != Motion::Dying` to clear `occupant[cell]` — a cell another man may
  then walk into, so two peers that disagreed would disagree about the field.
* `Fighter::phase` is **out**. Its every reader draws —
  `l2-view/src/figures.rs:129,235,257,282` and `scene/render.rs:147,162,221` —
  and the blow it looks like it should time is timed elsewhere:
  `l2-sim/src/melee.rs:44` `if me.recovery_counter <= 0`, which is
  `Melee_Tick` (`0x00494908`, `docs/battle.md` §6.1) reading `recoveryCounter`
  at `+0x17B`, a function in which `animPhase` does not appear.
* `Fighter::facing_drawn` is **out**: written at the tail of every `Anim_*`
  handler and read at `l2-view/src/scene/render.rs:183`, never by a decision.
* `Fighter::fidget` and `fidget_period` are **out**: `runner/anim.rs:45-52` is
  their only reader, and it turns `facing_drawn`, which is itself out.

The polarity is C39's — inclusion is the default and an exemption is a claim
with its reason and its line attached, in `NOT_HASHED` in
`crates/l2-sim/tests/lockstep.rs`.

### Which hash

**xxHash64**, either vendored into our own crate with the reference test vectors
or taken from `twox-hash` — which is MIT, has no build script, no mandatory
dependencies, and is the one crate in this space that *explicitly documents* the
property we need:

> The xxHash algorithms produce consistent output given consistent input. […]
> The output does not depend on the platform; 32- and 64-bit systems produce the
> same output, as do little- and big-endian systems. The Rust implementation is
> verified against the reference C implementation.

(That paragraph is new — it was added in `twox-hash` 2.1.4, whose changelog entry
is literally "Documentation added about the stability of the hashing
algorithms". Check it is still there before depending on it.)

FNV-1a is tempting because it is ten lines, and it was the first choice here, but
its avalanche behaviour is poor on exactly the kind of input we would feed it —
long runs of structured, mostly-zero records — and its own crate's README warns
it "performs badly on larger inputs". For a checksum whose whole job is that any
one-bit difference changes the output, that is the wrong trade for a few saved
lines.

**Three things to avoid, for three different reasons:**

- `std::collections::hash_map::DefaultHasher`. Its documentation says: *"The
  internal algorithm is not specified, and so it and its hashes should not be
  relied upon over releases."* Note the trap this is *not*:
  `DefaultHasher::new()` is deterministic within and across runs of the same
  binary — it is only unstable across **Rust versions**. That is what makes it
  dangerous, because it will pass every test you write and then diverge between
  two players on different toolchains.
- `ahash`. Its own README could not be plainer: *"aHash is not intended for
  network use or in applications which persist hashed values."* It is randomly
  seeded and deliberately free to improve its output over time.
- **Routing state through `#[derive(Hash)]` at all**, whichever hasher is
  underneath. `core`'s `Hash` documentation states that *"data fed by `Hash` to a
  `Hasher` should not be considered portable across platforms"* and *"the data
  passed by most standard library types should not be considered stable between
  compiler versions"* — `Vec` and `BTreeMap` hash their lengths in a
  platform-dependent way. So: hash **our canonical byte stream** with a oneshot
  API, and never let the `Hash` trait near a checksum.

None of this is a defect in those tools. They are built for hash tables, where
instability is a feature; for state checksums it is inverted.

### Cadence

One cadence for the whole game, overworld and battle alike: a hash after every 16 ms
tick, sent as an `Ack` in the next packet (`exchange_every: 1`), the last `HISTORY` =
256 kept on each peer (`desync.rs:6`). Every seat compares every other seat's claim
(`Session::check_claims`), so a divergence is seen a tick or two after it happens, plus
the latency, wherever it happens.

Hashing full state every tick is unmeasured. If profiling ever says it costs too much,
the fallback is to keep hashing every tick but raise `exchange_every` — the ring buffer
still localises the divergence to a window.

### When it diverges (C256)

**Resync from the host and keep playing.** The owner's call, reversing the halt this
section used to argue for: a game that ends on a desync is not acceptable. On a checksum
mismatch:

1. Every seat that sees it writes its **desync dump** at once, before anything is
   replaced, and its replay beside it. The dump is a diagnostic now, not a game-ender.
2. The host names a barrier `R`, the last tick it has sealed, in `Message::ResyncAt`,
   ahead of any further tick packet. TCP keeps the order, so no seat can have run past `R`.
3. Every seat runs to `R` and holds (`Advance::Resyncing`). The host sends
   `Message::Resync`: its world after `R` and that world's digest. The world is
   `net::resync::encode`, the save codec plus what a save leaves out (the turn in flight,
   the whole turn clock, `battle_county`, `move_cost`). A joiner replaces the digest's
   fields with it, keeps its own per-seat view (C210), and checks the digest it now
   computes against the host's.
4. Claims at or before `R` describe a replaced world and are ignored; lockstep resumes.
   The player sees *"Resynced with the host."* for three seconds; nothing blocks.

A later divergence is resynced the same way. There is no cap: the barrier keeps one
resync in flight, so a world that will not hold still costs a state message per round
trip, not the game. A `Resync` that does not decode is a protocol error and halts, as any
malformed message does; a seat that leaves or drops is §8's *A seat that goes* (C260).

The dump holds:

- initial state and seed,
- the full command stream from the start of the session,
- the last 256 state hashes,
- the canonical state at the moment of divergence,
- per-subsystem hashes for the diverged tick (see below).

Two dumps plus the command stream are enough to reproduce the divergence offline,
on one machine, with no network. The dump carries the replay up to the divergence: a seat
that took a resync writes a replay on exit that does not verify past it.

### Localising it

In debug builds, hash subsystems separately — units, terrain, counties, PRNG
state, command queue — and include the vector. The first
tick where exactly one subsystem hash differs names the subsystem, which converts
"the game desynced" into "the unit array diverged at tick 4,112" before anyone
opens a debugger. The PRNG state deserves its own slot: if it is the *only* thing
that differs, someone drew a random number outside the simulation, and if it
differs *along with* everything else, it is a consequence.

### What the original did — and where we deliberately differ

> **Read this section differently from the rest of `docs/`.** Everywhere else in this
> project the original is the authority: where our engine and `Lords2.exe` disagree, the
> binary is right and we are wrong. **Networking is the exception**, and it is the only
> one. The owner's reason for the rewrite is the original's multiplayer:
>
> > *"we can probably pause on replicating multiplayer, that's the main reason we're doing
> > this rewrite is because the multiplayer sync is terrible."*
>
> So the original's sync is **the defect being replaced, not a model**. Nothing below is an
> argument for adopting a behaviour because the original had it; every claim here has to
> stand on its own reasoning, and where it does not, the original's choice is evidence of
> nothing but what shipped. Fidelity is the method everywhere except here.

Found by reading `L2.eng` group 14, whose label is *"Divergence error. Current count of"*
and whose indices 2–9 are `COUNTY PLAYER PIECE "CTY MAP" FIGURE ARROW "AI GROUP" "BAT MAP"`.
The full derivation, with the eight-for-eight check that could have failed, is in
[`docs/formats/eng.md`](formats/eng.md) §5.2. The parts that bear on decisions here:

**The original's checksum is a whole-record byte sum, not a field list.**
`Sync_RecordDigest` (`0x0044015A`) sums every byte of a record from a fixed offset to its
end, truncating to 8 bits; `Sync_BuildDigest` (`0x00440231`) runs it over counties
(`0x300`, skipping 5), realms (`0x160`, skipping 6), units (`0x1A4`, skipping 0), battle
men (`0x1B0`, skipping `0x12`), missiles (`0x4C`, skipping 4) and battle units (`0x34`,
skipping 0), and stores one byte per block plus a total in a 10-byte record per realm at
`g_syncDigest` (`0x00569530`).

**That is the direct answer to correction C30.** Our `Canonical` digest is a hand-written
field list, four `County` fields fell out of it, and the digest still reported agreement.
The original cannot lose a field, because it never enumerates them — it hashes the record
and skips a documented head. C30's own conclusion was *"what would close it is
deriving the field list from the struct"*; the original is the
existence proof that the derived form is what a shipping build used. Note the constraint
that buys: it works only because a record is a flat POD block with the non-deterministic
parts pushed into a prefix. That is a design property, not an implementation trick, and
it is worth deciding whether our records can hold it before copying the scheme.

**Per-subsystem hashes are not a debug-build luxury; the original shipped them.** The
eight named slots above are exactly the "hash subsystems separately" advice in
*Localising it*, done in 1996, in the release build, with the block names in the
localisable string file. `Sync_BlockAgrees` (`0x00440DD2`) sets a per-block flag in a
ten-entry array so the report can say *which* array diverged. We should keep ours in
release too.

**Its frame tag is worth stealing.** Byte 9 of the record is `(tick & 0x7F) + 1`, and
`Sync_BlockAgrees` refuses to compare at all until every live peer carries the same
non-zero tag — returning "not everybody is here yet". Without
that, the first slow peer looks exactly like a desync. Ours needs the same guard.

**Where we differ, on purpose.** The original **rolls back and retries**: on a mismatch
`Sync_Rollback` (`0x0043F5C5`) restores the last agreed snapshot — including both PRNG
states — and carries on; after three consecutive failures it re-sends two peers' state,
and only on the fourth does it reload the turn autosave and post *"Com-link error."*
(`L2.eng` group 259). `Sync_ResendState` (`0x0043F939`) pushes 80,000 bytes of raw
snapshot to do it, which is what group 14's *"The master machine will resync the game."*
describes.

**We resync, and do not roll back** (C256). The argument this section used to make for
halting was that a resynchronised session hides the bug that caused the divergence. Writing
the dump before the resync answers that without ending the game. The original's shipped
`status.txt` counts `Net play divergance count` and `Net play wipe outs` as routine
telemetry, which says it diverged often enough to need a policy. Ours aims to make a
divergence rare (§3, and C39's coverage derived from the struct definitions), and makes the
one that happens a recorded event the players can play through. Rollback and turn reload
are still not on the roadmap.

The two things above that *are* worth taking — a digest whose completeness is structural,
and a frame tag that distinguishes "not everybody is here yet" from "divergence" — are
worth taking because the reasoning holds. The first is C30's
own conclusion arrived at independently; the second removes a false positive that would
otherwise make every slow peer look like a desync.

**One last thing the original teaches by its own bug.** The statement immediately before
it totals the record is `g_syncDigest[me][7] = 1` — the battle-unit block's sum is
computed and then overwritten with a constant, so that block's divergences were invisible
in the shipped game. A checksum with a silenced field is exactly C30 again, in someone
else's code. Whatever we build, make the *coverage* of the digest a thing a test asserts,
not a thing a reader has to notice.

### The original's command layer, in full — verified

The section above is about the original's *digest*. This one is about the thing the digest
was checking, and it was dark until now: **`Lords2.exe` already implements input-delay
lockstep**, and the whole of it fits in three tables and one 400-slot journal.

```
g_netCmdWriters   0x004D57F0   void(*)(void)[100]   serialise opcode i's payload
g_netCmdHandlers  0x004D5980   void(*)(void)[100]   read it back on the receiving peer
g_netCmdLength    0x004D5B90   u8[100]              payload bytes, 0xFF = not an opcode
g_netActionTable  0x004D5C98   void(*)(void)[50]    the deferred actions, NEW
g_netCmdJournal   0x0050D7C0   400 x 0x38 records   what is scheduled and for when
```

**The three extents close on each other, which is what makes them verified.**
`0x004D57F0 + 100*4` is exactly `g_netCmdHandlers`; `0x004D5980 + 100*4` is exactly
`g_syncBlocks`; and the run of consecutive dwords that are real function entry points is
exactly 200 long, starting and stopping on those boundaries. That is the fix for the
`g_netCmdWriters` reading recorded in `docs/agents.md` — *"all 112 entries are real
function starts"*, where entries 100–111 were the first twelve of the handler table.
`g_netActionTable` closes the same way from the other end: the run is 50 pointers long,
and the highest action id any of the 62 `NetJournal_Schedule` call sites passes is `0x31`.

**The shape of one command.** `Net_SendCommand(op, dest)` calls `g_netCmdWriters[op]`,
which computes a **due tick** with `NetJournal_DueTick(delay)` — the largest game clock
among the live human realms, plus a per-command delay — writes it and the payload into the
send ring, and schedules the action locally through `NetJournal_Schedule`. The packet goes
out; each peer's `Net_ApplyPacket` calls `g_netCmdHandlers[op]`, which reads the same
fields in the same order and widths and schedules **the same action id for the same tick**.
`NetJournal_RunDue(tick)` then executes every armed journal record whose tick has arrived.
That is input delay, not rollback, and it is the same choice §4 makes independently.

Two details worth carrying:

* **The delay is per command, from a global.** Every write half but command `0x2F`'s passes `DAT_00544094`.
  A single knob, not a per-packet estimate.
* **Battle selection is reordered, not delayed further.** Inside a battle,
  `NetJournal_RunDue` moves every record whose action id is `0x21`…`0x23` — the three
  battle-selection actions — and whose first argument is not the battle's own realm to the
  *end* of the run order. A remote peer's selection change can therefore never reorder the
  local player's within one tick. It is a deterministic tiebreak of exactly the kind D-7
  asks for, arrived at for a different reason.

**And the part that is a warning.** Of the 50 deferred actions, only
**30 are ever scheduled**. All 62 call sites pass a literal id, so this is a count and not
an estimate. The twenty that are never reached are the *economy* verbs —
`Ration_IncreaseCounty`, `Tax_IncreaseCounty`, `Labour_Move`, `Merchant_Trade`,
`Village_BalanceAll`, `Ration_SetSplit`, `Labour_SetIndustryShare`,
`SiegePrep_AdjustOrder`, `Industry_ToggleFromMap` — and each of them **also** has an
immediate path: opcode `0x23`'s read half writes `g_counties[i].taxRate` and calls
`Tax_RecomputePreview` on the spot. So the shipped build applies
economy commands the instant the packet lands and campaign and battle commands on a shared
future tick. **Two arrival disciplines in one command set is a desync generator**, because
only one of them is ordered, and it is the more plausible explanation of the original's
routine `Net play divergance count` than anything in the digest. Recorded here as a thing
to *not* do: our `Command` enum takes one path.

The names are in [`symbols.md`](symbols.md) §Networking; `tools/oracle/netcmds.js` prints
the joined table — opcode, payload length, both halves, the action they schedule, and every
function that sends that opcode.

### The replay harness — the part that pays for itself

Because `step()` is pure (D-11), a session is fully described by
`(initial state, seed, command stream)`. So:

- Every session records that triple. It is small.
- A CI test replays a corpus of recorded sessions and asserts the final state
  hash matches the recorded one.
- Any refactor that introduces nondeterminism fails that test **on a single
machine, with no second player**, which is the only reason it will be
  run often enough to help.

This is the same argument `docs/decisions.md` D7 makes about the retired
differential harness: the check that is a property of the data,
two implementations by the same author, is the one worth keeping. A replay is
that kind of check.

---

## 7. Transport

### Requirements

1. MIT-compatible licence (`docs/decisions.md` D5).
2. **No native build dependencies.** `cargo build` on
   `x86_64-pc-windows-msvc` must not need a C compiler, cmake, an assembler or
   perl. This is a standing property of the project — `l2-formats` and `l2-mods`
   are dependency-free by policy, with the reasoning recorded in their
   `Cargo.toml` and in `docs/modding.md`.
3. Reliable, ordered delivery of small messages. Lockstep has no use for an
   unreliable channel: a dropped command packet cannot be skipped, it must be
   waited for.
4. Up to 5 peers on the kingdom layer, 2 on the battle layer.
5. Reachable by two people on ordinary home connections.

### Recommendation: `std::net::TcpStream`, behind a `Transport` trait

For v1, plain TCP from the standard library. Not a placeholder — a considered
choice.

**Head-of-line blocking, TCP's usual disqualifier for games, costs us nothing
here.** The standard argument against TCP is that a lost packet stalls later
packets that the game could otherwise have used. In lockstep there *are* no later
packets it could have used: tick `N + 1` cannot be simulated before tick `N`
anyway. The stall TCP imposes is the stall the design already has. A UDP layer
would spend its effort delivering something out of order that we would then have
to put back in order and wait on.

**The volume is trivial.** A few commands per 16 ms tick, most packets empty, among up to five peers.
Any transport built in the last thirty years handles this.

**Zero dependencies, zero build friction**, which is requirement 2 satisfied by
construction, and consistent with how the rest of this
project is built.

**What it costs, honestly:**

- **No NAT traversal.** The host must be reachable — port forwarding, or a LAN,
or a VPN overlay. This is what the original required too, and it is
  the single biggest usability gap in the design. No transport crate makes this
  problem disappear; UDP-based libraries make hole punching *possible*, but hole
  punching still needs a rendezvous server that somebody has to run and pay for.
  An MIT hobby project has no Steam Datagram Relay to fall back on.
- **Star topology.** With 5 players the host holds 4 connections and relays. That
  is more work for the host and one extra hop of latency for peer-to-peer
  traffic — irrelevant on the turn layer, and the battle layer is 2 players, so
  it never applies where it would matter.
- **Connection setup is manual**: an address and a port typed by a human.

**Design for replacement.** All of it sits behind one narrow trait:

```
trait Transport {
    fn send(&mut self, peer: PeerId, bytes: &[u8]) -> Result<()>;
    fn poll(&mut self) -> Option<(PeerId, Vec<u8>)>;
}
```

Message framing (a length prefix) belongs above the trait so that a datagram
implementation and a stream implementation present the same interface. Nothing
in §4–§6 may know which one it is talking to.

Two implementation details that are easy to get wrong and expensive to diagnose:

- **`set_nodelay(true)` on every socket.** Nagle's algorithm buffers small writes
waiting for an ACK, which is the wrong behaviour for one small
  packet every 16 ms — it can add most of a round trip to every tick and
  present as "the network is slow" when it is the local stack holding the data.
- **Sockets are read on their own thread**, handing complete messages to the
  simulation through a queue. The simulation must drain that queue at a fixed
  point in the tick and never ask "has anything arrived yet?" mid-tick: how much
  has arrived by any given instant is exactly the sort of scheduler-dependent
  value D-5 forbids from reaching `step()`.

### Reaching the host through a home router (C252)

Requirement 5 is mostly a NAT problem: the joiner's connection is outbound and every router
allows it; the host's port is inbound and no router does. `crates/l2-net/src/nat/` opens it
from the host's side, best effort and off the app loop (`Driver::host` spawns the thread,
`pump` collects the answer): NAT-PMP first, because it is one UDP exchange and answers in a
quarter of a second, then UPnP IGD (SSDP discovery, the description XML, `AddPortMapping`
by SOAP over a sixty-line HTTP client). Both are `std::net` only, which is requirement 2.
The lease is two hours (`nat::LEASE`), which is enough because the host takes no one new
after `Start`; leaving the lobby deletes the mapping, ending a game lets it lapse.

What it does not do, on purpose: no IPv6, no NAT-PMP renewal, no retry on a port conflict.
The lobby line names the outcome in the router's words, so a host whose router said no is told
to forward the port by hand rather than left to wonder. The relay and the invite code it left
to `lobby-modern-ux-idea` are the next subsection.

### Join codes and the relay (C254)

The two cases C252 cannot reach, CGNAT and a router with both protocols off, need a third
machine both sides can connect *out* to. `crates/l2-relay` is that machine and nothing more:
a std-only TCP relay that issues codes and copies bytes. It keeps no accounts and writes
nothing to disk; a code lives as long as the host's control connection, and a code somebody has
joined by for 2 minutes more, so that the next host can take it (C403).

**Protocol v1.** TCP, ASCII lines ending in `\n` for the handshake (at most 64 bytes a line),
then raw bytes piped. The alphabet is `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`, 32 symbols with no
`0`/`O` and no `1`/`I`; a code is 6 of them, a token 8, both random
(`/dev/urandom`, else the OS-seeded `RandomState` over the clock and a counter).

| Who | Sends | Relay answers |
|---|---|---|
| Host, *control* connection | `HOST 1` | `CODE ABCDEF`, then `KEY <key>` (16 symbols); later `JOIN <token>` once per joiner; `PING` after 20 s idle |
| Either side of a control connection | `PING` | `PONG` (the relay drops a control connection silent for 90 s) |
| The next host, a new control connection (C403) | `TAKE 1 ABCDEF <key>` | `CODE ABCDEF` and a new `KEY`; the old control connection is closed; `NO unknown code` for a wrong key |
| Host, on its control connection (C403) | `KEY` | a new `KEY`; the old key is dead |
| Joiner | `JOIN 1 ABCDEF` | `OK` once paired, then bytes; `NO unknown code`; `NO host did not answer` after 10 s; `NO too many waiting` past 4 |
| Host, a *new* connection per joiner | `ACCEPT 1 <token>` | `OK`, then bytes; `NO unknown token` |
| Anyone | `STATUS 1` | `STATUS <codes> <joined> <connections> open`, `finishing` or `done`, then a close |
| A program on the relay's own machine | `STATUS 1`, `FINISH 1`, `RESUME 1` | the same line, then `GAME <code> <joined> <minutes>` per code |

**Finishing (C409).** After `FINISH 1` or SIGTERM the relay gives out no new codes
(`NO restarting soon`), except to an address that is in a pair or was within 2 minutes. Codes
already given out and running pairs go on. It is done when no pair is left and 2 minutes have
passed since `FINISH` and since the last new code, `JOIN`, or pair's start or end; at once when
no code is left and nobody was in a pair within 2 minutes. After SIGTERM it then exits.

Behind a proxy (`--proxy-protocol`) a PROXY v1 line of at most 107 bytes comes first (#14).
Anything else, an over-long line or an unknown version is closed without an answer. Limits:
4 joiners waiting on one code (the game seats 5), 64 KiB buffered per
direction (one buffer, `write_all` before the next read), and per address 4 live codes, 36 open
connections and one new connection a second after a burst of 36; 768 connections and 256 codes
in all (C340; `tools/relay/README.md` *Limits per address*). A code waiting for its next host is not counted, and
`TAKE` is not refused by the code limits or by `FINISH`, so takeovers can put an address or the relay past them;
the connection limits hold. The code then counts for the new host's address. A host past a code
limit is told `NO too many games from your address` or `NO too many games`; a connection past
its address's limit `NO too many connections from your address`; past 768 it is closed without an
answer. A pair with no bytes either way for an hour is closed. The pair closes when either side
does. The binary logs one line per event, `code issued`, `join`, `pair`, `close`, with the
code and the host's IP; never a token, never a game byte.

**The game's side** (`l2-game/src/net/relay.rs`, `Driver`). The relay address is `--relay
host:port`, else `LORDS2_RELAY`, else `relay=` in `network.ini` beside the exe (the setup's
opt-out, #62), else `l2_game::net::DEFAULT_RELAY`. The first one present wins; empty is "no
code service", and nothing below runs. `Driver::host` listens as
before and, on a thread, opens the control connection and sends `HOST 1`; the lobby shows
`Join code: ABCDEF` above the address lines once `CODE` comes back. `pump` reads the control
connection without blocking (D-5): `PING` is answered, `JOIN <token>` starts a thread that
connects, sends `ACCEPT 1 <token>`, waits for `OK` and hands the stream to
`TcpTransport::add`, which numbers it and reports it through `take_joined` like a peer the
listener accepted. Nothing above the transport learns the peer came through a relay. A relay
that is unreachable or closes costs the host its code and nothing else; the lobby says
*"The join-code service at X did not answer. Others can still join by address."*
`Driver::join` treats six symbols of the alphabet, trimmed and upper-cased, as a code:
`JOIN 1 <code>` at the relay, `OK` within 12 s, then `TcpTransport::adopt` as the address
path does. `--join ABCDEF` goes the same way. Refusals are in the player's words: *"No game
has the code ABCDEF. Check it with the host."*; with no relay configured, *"No join-code
service is configured. Type the host's address instead."*

**What it does not do.** No hole punching and no direct connection: every byte of a code
game crosses the relay, one hop of added latency on every tick, which §4's 32 ms input delay does feel (unmeasured). The
follow-up is to try the C252 public address first and fall back to the relay. No listing of
open games, no chat, no persistence: a relay restart drops every code and the lobby shows
none, and drops every game still on it (*Finishing* above waits for them). The relay sees the game's bytes, unencrypted, which §8 states for anyone on the path;
`tools/relay/README.md` says so to whoever runs one, and how (VPS with the systemd unit,
fly.io or Docker with the two-stage Dockerfile, or locally for a LAN).

### The alternatives, and why none of them wins today

The obvious crates were checked against requirements 1 and 2
at. Findings as of this writing — re-check before adopting anything, because
`docs/decisions.md` C8 is exactly about prior art being a lead
authority.

**`renet` — clean on the constraint, wrong on the topology.** MIT OR Apache-2.0,
actively maintained, and free of native build steps: no build script,
and its resolved dependency closure (26 crates) contains no `cc`, `cmake`,
`bindgen` or `nasm-rs` — its crypto is RustCrypto's pure-Rust
`chacha20poly1305`. Its channels (`Unreliable`, `ReliableOrdered`,
`ReliableUnordered`) map neatly onto what §4 needs.

The problem is its security model, not its code: `renet` inherits netcode 1.02's
assumptions, so a server declares `public_addresses` and clients present a
`ConnectToken` minted by **a separate trusted backend sharing a private key with
the game server**. That is a design for a publicly routable dedicated server plus
a token service — the two things §8 says we are not running. Adopting
it would mean either standing up that infrastructure or bypassing the part that
justifies the dependency. It remains the best candidate *if* the project ever
grows hosting, and it is worth revisiting then. (Minor: it pulls `octets`, which
is BSD-2-Clause — permissive, but a third licence to attribute. And avoid
`renet_steam`, which links the native Steamworks SDK.)

**`laminar` — dead.** Last release May 2021, last commit 2023, built for the
now-archived Amethyst engine. Its published licence field is also the legacy
`MIT/Apache-2.0` slash form, which trips
licence tooling. Closed off.

**`message-io` — Apache-2.0 only**, with no MIT option, and semi-dormant. Not
disqualifying for an MIT project, but it drags Apache's attribution terms into
distribution for no compensating benefit.

**QUIC (`quinn`) — blocked, and more firmly than expected.** Multiplexed,
encrypted, handles connection migration; actively maintained; MIT OR Apache-2.0.
The QUIC crates themselves are clean — their build scripts do nothing but
`cfg_aliases!`. The blocker is the crypto provider:

- The default feature set pulls `ring`, which **requires a C compiler on Windows
  MSVC** (`cc` is a build-dependency and it compiles 17 shipped `.c` files).
  Worth correcting a widely repeated claim: it does *not* need NASM or perl any
  more — the crate ships pregenerated Windows objects.
- `aws-lc-rs` also requires a C compiler; NASM is avoidable via its
  `prebuilt-nasm` feature, which `quinn-proto` already enables.
- **No pure-Rust provider can drive QUIC at all right now.** Both
  `rustls-rustcrypto` (still 0.0.2-alpha, and its README opens with "DO NOT USE
  THIS IN PRODUCTION") and `rustls-graviola` declare `quic: None` on every TLS
  1.3 suite, and quinn requires that field.

So choosing QUIC means accepting a C compiler on every build machine — a direct
collision with requirement 2 — and the alternative is implementing
`quinn_proto::crypto::Session` against a pure-Rust stack ourselves, which is a
security-sensitive project. `rustls-graviola` is the
one to watch: it is native-build-free, using Rust inline assembly
, so if it ever grows QUIC support this paragraph should be
rewritten.

**Evidence basis for the above:** published `Cargo.toml`s, `build.rs` sources,
the fully resolved `Cargo.lock` shipped inside each `.crate` tarball, and the
maintainers' own requirement documents. A crate needing a C toolchain cannot
hide it — `cc` would appear in that lock. What was *not* done is an actual
`cargo build` on `x86_64-pc-windows-msvc`, so these are strong static findings
. Verify by building before committing to any of
them.

**Port:** pick our own and document it. Do not reuse DirectPlay's 2300–2400 or
47624; nothing good comes of colliding with a service some players may still
have enabled.

---

## 8. What we deliberately do not do

- **No compatibility with the original's DirectPlay protocol.** We will never
  play against the 1996 binary. Every hour spent matching its wire format buys
  nothing. (This is the reason Appendix A is an appendix.)
- **No DirectPlay.** It is deprecated, it is an optional Windows feature that
  must be turned on by hand (`dism /online /Enable-Feature /FeatureName:DirectPlay
  /All`), and it does not exist off Windows at all. On this machine it still
  works once enabled — Appendix A gets a live session out of it — so the reason
  to drop it is obsolescence and portability, not breakage.
- **No rollback netcode.** §4.
- **No defence of the input delay** (#26). The host alone sets it, from its own
  observations. A modified joiner can push it to the clamp, 24 ticks (384 ms), by holding
  back its packets, which also stalls everyone. A modified host can set any value up to
  the clamp, which joiners enforce on receipt. Both are bounded, and both are the
  players-you-chose case below.
- **No client-side prediction.** Input delay is the mechanism; prediction would
  require the rewindable state that rollback needs.
- **No dedicated server.** Peer-hosted, like the original. A dedicated server
  implies someone running it.
- **No interest management / area-of-interest culling.** The world is a 64×64
  grid and battles are 80×80. Everyone can afford to know everything.
- **No anti-cheat, and no attempt at hidden information integrity.** Lockstep
  puts full state on every peer, so a modified client can see through fog of war.
  This is a game played with people you chose to play with. Saying so plainly is
  better than implying a protection that does not exist.
  What a command *does* is checked (#160): `Game::apply` refuses a command that names a
  county or unit its seat does not own, an index past the end, or a negative amount
  (`command/admit.rs`). In a battle, only the choosing seat answers the question, autocalcs or
  retreats (the other side reads `g_battleChoiceOwner` 2, as in the original); only the
  garrison sallies, and the battle is settled only once it is over. A refusal is a no-op on every peer, because the verdict reads only the
  digested world, the seat table and the payload, and it is logged on each seat.
  A new command does not compile without its claims, and fails `admit_tests.rs` until it has
  a row there.
  Consent is recorded in the world, as #29 records a gift: `FormAlliance` takes up only an
  alliance `Pair::alliance_offered` holds, set by an AI's prompt or a letter of kind 3.
- **No encryption or authentication in v1.** Sessions are between people who
  exchanged an address out of band. If this ever ships to strangers, it becomes
  a `Transport` concern and is solved there, not by sprinkling it through the
  simulation.
- **No matchmaking or lobby service, but a code service (C254).** The original had a
  lobby service; it is dead (Appendix A), which is a reasonably strong argument about the
  lifespan of such things. What we run instead is the smallest thing that turns an address
  into a six-letter code: `l2-relay` issues codes, pairs connections and copies bytes. It
  lists no games, matches nobody with anybody, keeps no accounts and nothing on disk, and
  when it dies the game plays by address exactly as before (`DEFAULT_RELAY` is `""` until
  one is deployed). It sees the game's unencrypted bytes, as the bullet below says anyone on
  the path does.
- **A game stops only when nobody can host it.** A joiner that leaves or drops is handed to the computer
  or waited for (*A seat that goes*, below); a host that leaves or is lost is followed by the next
  player (*The next host*, below, C403). With no next host known or none found the joiner's game stops. Each joiner's frozen world gives
  every other seat's realm to the AI (`is_human = false`, which `ai::steps` skips), and the
  stopped box offers *Play on against the computer* and *Leave game*; when the host ended the game, *To the lobby*
  takes *Leave game*'s place (C342). C240's halt on any seat's drop is gone.
- **No loading in a network game** (C245). Replacing the world is one
  peer's act, so the save box's Load refuses under `net.lockstep`, and the File menu no
  longer offers Load or New Game (C257). F4's debug `add_hits` is off in a network game; a
  skirmish is local (`setup/`), never deferred, and `debug_assert`s it.
  `command/purity_tests.rs` holds presentation code to commands, with each gated exception
  named.

### Saves (C257, C403)

**Any player may save (C403); only the host autosaves,**
every season: `net/sim.rs` encodes the world at the tick the season ends, and the app writes it
between ticks (`saves::NET_AUTOSAVES`). One local write is a consistent snapshot because under
lockstep every seat's world at a tick is the same world, which the digest checks every tick;
the season's tick is a clean boundary, with no turn in flight. The host also saves after every battle
with a person in it (`saves::NET_BATTLE_SAVE`, C447). A joiner's file names
only its own install. The
original had every seat write its own at one tick instead (net command `0x17`,
`NetCmd_WriteSaveGame` `0x00442D00`) and resume by every seat reading its own copy (`0x1D`).
The save records which install played each realm (`Game::owners`, an id each install keeps
in `prefs.ini`; the host knows every seat's from its `Join`). In game, Quit is *Leave game* for everyone (C403). A joiner's
goodbye closes its session through `Live::leave` and hands its realm over (C260, below); a host's,
`Halt(Left)`, hands over the game too (*The next host*, below). A game over for good sends `Halt(Ended)`,
and the host's session becomes the room (C342, below).

### A seat that goes (C260)

**A joiner that leaves outside a battle is handed to the computer, and everyone else plays on.** *Leave game*
sends `Message::Leaving` after the packets the seat sealed. The host runs
`Session::retire(slot, from)` with `from` the first tick it has no packet for (TCP keeps one
seat's packets in order, so it has the rest), tells every joiner `Retire { slot, from }`,
and issues `GameCommand::ToComputer`, which clears `is_human` at one tick on every seat. Joiners
connect only to the host, and the host forwards each joiner's tick packets to the others,
so every seat holds what the host held when it retired the seat, and three or more seats
play. The original eliminated a departing realm (`Net_OnSessionEvent` `0x0043E6A2`).

**A joiner that drops is waited for.** A connection closed without a goodbye, or silent past
`TIMEOUT` at the host, pauses the game: the host sends `Away(slot)`, and every seat shows the
waiting box, *"Waiting for a player"* over the player's name (`ScreenId::NetWait`, held on top
of the stack like the stopped box). Any seat's way on is *Let the computer play*, the same handover as a leave (`[D]` #359: a joiner's
answer is `Message::ComputerPlays(slot)`, and the host acts on it only for a seat it
awaits). There is no countdown: the host is there, and a friend whose router
hiccupped should not come back to find the computer spent their treasury. A seat that goes
silent on an open connection (a laptop asleep, a frozen process) is named in the same box
after five seconds (`net::QUIET`, C262), and the box goes when it answers; past `TIMEOUT` the host drops the connection
and waits for a rejoin as above. A joiner whose host is the silent one names the host alone, and
looks for the next host after `TIMEOUT` (C403), whoever's packet is missing: a stalled host sends its input delay every second
(`net::live::BEAT`) as a sign of life (C389).

**In a battle a leaver is waited for too** (C388). While a battle is on the field or asked, whoever fights it
(`turn::mid_battle`), `Leaving` and a refused tick are a lost connection: every seat freezes under the waiting box, the
player may come back, and only *Let the computer play* gives the realm away. A realm that has fallen is not waited for.

**A battle in hand goes with the realm** (C388). `turn::settle_unseated` gives the men of a realm the
computer has taken to the battle AI, on every seat at one tick, and settles a battle or a battle question
that no player is left in.

**Rejoin by install.** The lobby's `Join` carries the install id from `prefs.ini`. After `Start`
the host keeps its port and code; a `Join` from a dropped seat's install gets
`Message::Rejoin`, C256's resync payload for the tick the host is held at, then every packet
the host holds for later ticks; the seat starts its session there (`Session::rejoin`, no
replay) and the others hear `Back(slot)`. A seat the computer already took gets
`NoSeat::Retired` (*"That game went on without you"*), any other install `NoSeat::Started`. #123: a
known install on another build or mods gets `Refused` with the lobby's mismatches, so the
joiner reads whose copy to update, or that the mods differ; the host's map says who was turned away. A held name and a
full room get `NoSeat::Name` and `NoSeat::Full` (protocol 12); a build on protocol 11 meets
the protocol refusal first. `[D]` #365: a held default name ("Player1") is
seated as the lowest free number with its padding kept, and the joiner is told its seat by
`Message::Seated(slot)` ahead of the roster (protocol 13), since it can no longer find itself by
the name it typed; any other held name, digits or not, is still `NoSeat::Name`. `[D]` #241: the end-of-game words are ours (`L2.eng` 224 and 258 carry
only the letters). A joiner reads "<host> ended the game." when the host
sends `Halt(Ended)` (a finished game), and "<host> left." when it sends
`Halt(Left)` and no next host is known (C403). When a realm goes to the computer, by a leave, a removal (#172) or
*Let the computer play*, every seat reads one line, "<lord> now plays <name>'s realm." (#728), as the order runs. The host
reads "<name> left." only when no lord takes the realm: it has fallen, or a battle waits. A removed joiner's stopped box says "That
game went on without you: the computer plays your realm now." (`NoSeat::Retired`).
The id is not authentication (v1 has none, above). `[D]` #172: the id is not sent either. The
room's roster, `Start` and `Rejoin` carry `SavedRealm::owner` as zeros, and the saves in `Start`,
`Resync` and `Rejoin` have their `owners` cleared (`save::encode_anonymous`); only the host holds
the ids it seats by, so a peer has no rival's id to copy. The next host gets a mark of each instead (C403). One connection holds one seat
(`LobbyError::AlreadySeated`). A joiner whose tick the session refuses (`SessionError`, now also
more than `MAX_ACKS` acks, an ack for a tick at or after the packet's own, or a repeated command
sequence number) loses its seat to the computer (`Live::remove_seat`), as a leave does, or in a battle is waited for; the others
play on. A joiner's own protocol `Halt` is a lost connection: the host waits, as for a lost connection, and
the joiner may rejoin. A tick claiming the host's own seat is refused like one claiming another
peer's (#28). `[I]` an ack carrying a wrong state hash still forces a resync, as a real divergence
does: the host cannot tell them apart.

### Back to the room (C342)

**A game that is over becomes the room it came from.** `net::end_session` builds a `Driver` from the
session's `TcpTransport` and `relay::Host` (`Live::into_room`), so the port, the join code and every
connection stay. The host's `Lobby::seat_again` seats each player still connected on its old slot,
name and shield, not ready, and the roster goes out. A joiner sends `Message::Finished` until it reads
its `Seated`: a host still playing answers `Finished` and gives the realm to the computer, a host in
the room answers with the seat and the roster. Packets of the ended session still in flight are not
lobby messages, and the lobby ignores them. The next `Start` carries a seed drawn from the last one.
A connection that is open but was never seated stays a stranger in the next game too (#28).
`[V]` After an ending film the original closes this machine's connection (`Net_LeaveGame` `0x004B743B`).

### The host falls (C402)

**A defeated host's session runs on behind its room.** `net::end_session` hands `Live` and a copy of the
world to `Driver::behind`, and `net::play_on` pumps it once a tick, since the host is the clock (#26).
The host sees the room page with only *Leave*. When the last joiner's connection has finished, left or
dropped, `Live::into_room` reopens the room as C342 does. Leaving the page early sends `Halt(Left)`, and the
next host takes over (below). The host's seat keeps its slot, since `Claim::Host` reads
its realm (`Link::host`); the realm is out of play, so no turn waits for it.

### The next host (C403)

**Named beforehand.** During the game the host sends the lowest connected slot `Heir`: a mark of every
seat's install id (`l2_net::mark`, SHA-256 of it with the game's own random salt, cut to 16 bytes) and, with a join
code, the relay's key. The marks let it recognise a player who comes back and not pose as one. That seat, if it plays by address, opens a port on the
interface it plays through and answers `Open(address)`; one that plays by code opens none, since Windows
may ask the player to allow it. Everyone hears `Ways`: that address, the code, or both. When the seat,
its connection or the code changes the host does it again, withdraws the old naming with an empty `Heir`, and asks the relay for a new key (`KEY`), so the one that seat holds is dead.
A world built without the lobby has no installs and no next host.

**The host is gone.** On `Halt(Left)` the next host takes over at once, and gives the leaver's realm to the
computer, or in a battle waits for them as for a lost connection (`turn::battle_waits_for`). On a closed connection, or `TIMEOUT`
of silence, every seat closes its side and asks (`Join`) at the old host's address and by the code in turn; the next host
takes over after two rounds with no host there (`ROUNDS`). A round in which nothing could be asked,
because the relay or this computer's own network is down, counts for nothing. The rest try the next host's address too, and stop after `TIMEOUT`,
or twice that once a host has answered that the game runs: it may not have missed the seat yet.

**Taking over.** The host changes at one tick on every seat, the new host's next. The world stands there until each other seat has rejoined or been given up. `Session::take_over` drops every packet not yet run but its own: the lost
host's may never come, and a seat is taken back only once its own have run. The world is not
advanced, so nobody has to agree on what was in flight: each seat comes back by C260's `Rejoin` into the new host's world.
The host answers `Held` at once and every `BEAT`, so a seat waiting its turn does not try elsewhere; `TIMEOUT` without one and it does. `Claim::Host` follows `Link::host`. The Advanced options are that seat's to change too (#719).
A change of host is not shown: for the first 5 s no box names the players who are moving to the new one (`is_moving`). For 15 s, while anyone but the old host is awaited, no box has *Let the computer play*, and the new host refuses it for them (`SETTLE`).

**Two hosts.** A host with no player connected asks at the other's: the next host's after 15 s, or, for one that took
over, the old host's after 5 s. Whoever is answered plays there. So a player cut off alone returns to the game, and
a host that was only silent returns as a player. The room after such a game seats the new host in slot 0, and whoever had slot 0 in the slot the new host played.

### Continuing a saved game (C263)

**The host's save rides in `Start`, and every seat builds from those bytes.** The lobby's
*Continue a saved game* opens the file box; the save chosen goes to the room, which lists its
realms in play (`Roster::saved`) instead of the players. Each player is seated on the realm
its install played (`Lobby::claim`, from the `Join`); the host clicks a realm to hand it to
the next player still without one, or, with nobody waiting, to the computer. *Start game*
waits until everyone is seated (`LobbyError::Unseated`). On `Start` every seat runs
`net::resume::build`: `save::decode` and `save::resume` as a single-player load, then every
seated realm is a person's and every other the computer's, and the cost map the save leaves
out is rebuilt (B108). The original's resume was net command `0x1D`, each seat reading its own
copy (`NetCmd_Read_1D` `0x00443143`); here every seat gets the host's. A save of about 70 KB fits
one frame (`MAX_FRAME` is 1 MiB). `PROTOCOL_VERSION` 5.

### Chat (C386)

`Message::Chat` (protocol 15) carries one line: the sender's seat and 1 to 64 characters. A joiner
sends its line to the host; the host puts the connection's own seat on it, whatever the message
says, and passes it to the others, in the room and in a game alike. A blank line, a longer one or
one with a control character is refused on decode. A line is
presentation: it is in no tick packet, no digest, no save and no recorded game, and it waits for
nobody, so it arrives while the game is held for a silent player. In the original it is network
command 6, beside the game commands (`NetCmd_WriteChatLine` `0x00441D2A`) `[V]`.

### Recorded games (net-replay-hardening)

Every network game the app plays is written to `<data dir>/replays/net-<seed>-slot<n>.l2nr`
on halt, at a divergence (C256), when its seat takes over as host (C403; nothing after that is recorded) and on exit: `Start`, the lobby's quirks, the seat, the tables hash and the
session's `Replay`. `l2-game <install> --verify-replay <file>` rebuilds the world from
`Start` in a fresh process and checks every tick's hash; exit 0 is bit-exact
(`net_game` `a_recorded_network_game_replays_bit_exact_in_a_fresh_process`).

---

## Appendix A — what the original did

Kept because it explains the decision to replace, and so nobody
re-investigates it. Everything here was measured on the GOG Windows build
(1,031,680 bytes, `ImageBase = 0x400000`, no ASLR) using the proxy in
`native/dplay-proxy/` and the scripts in `tools/net/`.

### The entry surface — verified

`Lords2.exe` imports exactly two functions from `DPLAYX.dll`, **by ordinal**,
with one call site each:

| IAT slot | Ordinal | Function | Call site |
|---|---|---|---|
| `0x005CF364` | 1 | `DirectPlayCreate` | `0x004B826E` (via thunk `0x004BF614`) |
| `0x005CF368` | 2 | `DirectPlayEnumerateA` | `0x004B7FCE` (via thunk `0x004BF60E`) |

Reproduce with `node tools/net/dpimports.js "<install>/Lords2.exe"`.

### The interface it asks for — verified

`0x004B8243` calls `DirectPlayCreate`, then `QueryInterface` for the IID stored
at `0x004D0058`, then releases the version-1 interface. That IID is
`{2B74F7C0-9154-11CF-A9CD-00AA006886E3}` = **`IID_IDirectPlay2`** — the *wide*
variant, despite the game being an ANSI application that calls
`DirectPlayEnumerateA`. It is the only DirectPlay IID referenced anywhere in
`.text`; `IID_IDirectPlay2A` and `IID_IDirectPlay` are present in `.rdata` but
dead. The resulting interface is stored at `0x004E2A2C`.

That combination looks like a bug in the original. `IDirectPlay2` and
`IDirectPlay2A` have identical vtables and differ *only* in whether the strings
in `DPSESSIONDESC2` and `DPNAME` are `WCHAR` or `char`. The game asks for the
wide interface and then passes ANSI bytes through it: the session name it handed
to `Open` read back correctly as the ANSI string `"l2probe"` (verified — the
proxy dumps it), which is not what a `WCHAR*` would contain. What DirectPlay
then makes of that name — and whether it is part of why session discovery is
unreliable — is **inferred, not established**; we never got two peers into one
session to find out.

`IDirectPlay2` has exactly 32 vtable slots. That is not taken from a header: it
was measured on this machine by walking `dplayx.dll`'s vtables and checking that
they abut (`tools/net/dptest.cpp`), giving 25 / 32 / 47 / 53 slots for
`IDirectPlay` / `2` / `3` / `4` — which then matched the headers exactly.

### The setup path — verified

The entire multiplayer setup UI is **standard Win32 dialogs**, not the game's
DirectDraw UI. `Net_MultiplayerSetup` at `0x004B7585` runs them in sequence
(`node tools/net/dlgdump.js` recovers the templates):

| Dialog | Caption | Controls |
|---|---|---|
| 129 | Connection method | listbox 1001, OK 1, Cancel 2 |
| 108 | Connect or Create a game? | Connect 1002, Create 1004, Cancel 2 |
| 116 | Enter a name for this session… | edit 1000, OK 1 |
| 130 | Select Session | listbox 1024, OK 1, Cancel 2 |

That is why a capture was possible at all: `docs/decisions.md` D8 records that a
fullscreen DirectDraw game cannot be seen or clicked from outside, but ordinary
dialogs accept posted messages.

### The observed call sequence — verified

Captured live from inside the process. Host side, TCP/IP provider:

```
DirectPlayEnumerateA(cb=0x004B82BF)          -> 3 providers
DirectPlayCreate(DPSPGUID_TCPIP)             -> hr=0, IDirectPlay
  QueryInterface(IID_IDirectPlay2)           -> hr=0
  Release  (the v1 interface)
IDirectPlay2::GetCaps(DPGETCAPS_GUARANTEED)
    -> dwFlags=0x00010060, maxBufferSize=1048547, maxPlayers=64,
       latency=500ms, headerLength=20, timeout=5000ms
IDirectPlay2::Open(DPOPEN_CREATE)
    -> dwFlags=0x00000044 (MIGRATEHOST|KEEPALIVE), dwMaxPlayers=5
IDirectPlay2::CreatePlayer(short="Nobleman", event=NULL, flags=0)
```

Joining peer: `GetCaps`, then `EnumSessions(DPENUMSESSIONS_AVAILABLE)`, then
`Open(DPOPEN_JOIN)`.

Three things in that are worth carrying forward:

- **`CreatePlayer` passes a NULL event handle**, so the original *polls*
`Receive`. Our design polls too, but on a tick clock
we chose.
- **It asks for guaranteed-delivery caps**, which is consistent with a turn-based
  game that cannot tolerate a lost move — the same conclusion §7 reaches from
  first principles.
- `dwMaxPlayers = 5` corroborates the player count from the map data.

### What was *not* captured

**No `Send` or `Receive` traffic.** Reaching the point where the game exchanges
gameplay messages needs two peers in one session *and* the game driven through
its own DirectDraw new-game screens, which D8 blocks. A joining peer got as far
as `Open(DPOPEN_JOIN)` returning `DPERR_NOSESSIONS`. So the original's actual
**wire content is unknown**, and nothing in §1–§8 depends on knowing it.

### The `SNWValid.dll` gate — verified, and narrower than it first appeared

The GOG release ships neither `SNWValid.dll` nor `SierraNW.dll`, and neither is
in the import table. `0x004B64D8` `LoadLibraryA("SNWValid.dll")` then
`GetProcAddress("SNWValidate")`, and on failure raises the modal:

> **File load error** — SNWValid.dll not found in Windows system folder.

It is reached **only** when dialog 129 returns `1003`, which happens only when
the selected row's `LB_ITEMDATA` is `0` — and the only such row is the
`"Sierra Internet Gaming System"` entry the game appends after enumeration.

**Correction worth stating clearly: this does not gate DirectPlay.** Selecting
any of the three real service providers reaches `DirectPlayCreate` and a working
session, with `SNWValid.dll` never loaded — verified by capture above. What makes
it look like a hard gate is that the dialog's `WM_INITDIALOG` *pre-selects* the
Sierra row, so a player who opens the connection dialog and presses OK without
first clicking a provider lands on the dead matchmaking path every time.

Two consequences:

- For anyone trying to play the GOG release today: pick a connection method
  explicitly. The default is broken and always will be.
- For us: the original's DirectPlay path is deprecated,
  fragile, and dependent on an optional Windows component. That is still an
  ample reason to replace it — but the reason is obsolescence, not breakage.

### Tools left behind

| Path | What it does |
|---|---|
| `native/dplay-proxy/` | proxy `dplayx.dll`; forwards both ordinals and wraps the returned interface to log every vtable call |
| `tools/net/dpimports.js` | dumps a PE's `DPLAYX` imports and their call sites |
| `tools/net/enclosing.js` | finds the function containing an address, without Ghidra |
| `tools/net/dlgdump.js` | dumps `RT_DIALOG` resources and control IDs |
| `tools/net/dptest.cpp/.ps1` | exercises DirectPlay directly; measures vtable lengths |
| `tools/net/session.ps1` | launches the game and drives the setup dialogs by posted messages |

None of it is needed for the design above. It is kept because it builds cleanly
and because re-deriving it would cost a day.

> One caveat on the whole appendix: the captures were obtained by calling
> `Net_MultiplayerSetup` directly from an injected thread
> the game's menus. Anything the menu path would have initialised first was not
> initialised. The call sequence and the arguments are what the function does;
> whether a menu-driven run would differ is **not established**.
