# l2-relay: the join-code relay

`docs/netcode.md` §7 *Join codes and the relay*, C254. A host asks the relay for a
six-letter code; a joiner types the code instead of an address; the relay pairs the two
connections and copies bytes until one side closes. One binary, standard library only,
no accounts, no persistence, nothing on disk.

## What it is, and is not

- It holds a table of live codes in memory. A code lives as long as the host's control connection,
  and one somebody has joined by for 2 minutes more, so that the next host can take it
  with its key (`TAKE`, C403). The code limits below do not refuse a takeover, the connection limits do. Restart the relay and every code is gone, which is fine, the lobby
  just shows none.
- `STATUS 1` tells anyone how many codes, joined players and connections there are. The codes themselves are for
  a program on the relay's own machine only: a code is all a stranger needs to join.
- It sees what the game sends: the lobby's `Hello`, the roster, every tick's commands and
  hashes, unencrypted (`docs/netcode.md` §8, *No encryption or authentication in v1*). It
  logs none of it; stdout gets one line per event: `code issued`, `join`, `pair`, `close`,
  with the code and the host's IP, never a token or a game byte.
- No matchmaking, no listing of open games, no chat. A code is given out of band, like an
  address was.
- Limits: 4 joiners waiting on one code, a 64-byte handshake line, 64 KiB buffered per
  direction, and those of *Limits per address* below. Idle hosts are pinged every 20 s and dropped after 90 s of
  silence; a joiner whose host does not answer within 10 s is told so.

## Limits per address

So that one script cannot take every code (#14, `crates/l2-relay/src/limits.rs`):

| Limit | Value | Past it |
|---|---|---|
| Live codes, one address | 4 | `NO too many games from your address` |
| Open connections, one address | 36: 4 full games behind one router | `NO too many connections from your address` |
| New connections, one address | a burst of 36, then one a second | the same |
| Open connections, everyone | 768 (`--connections`) | closed without an answer |
| Live codes, everyone | a third of those, 256 | `NO too many games` |
| A new code while the relay finishes | none, except to an address in a game or in one within 2 minutes | `NO restarting soon` |
| Time to say the handshake line | 10 s for the whole line | closed without an answer |
| A pair with no bytes either way | 1 hour, a quiet lobby included | closed |

An IPv6 address counts as its /48. Players who share an IPv4 or a /48 with others of their
carrier share its limits. A `NO` for too many connections usually arrives, but the close can overtake it.
Many addresses together can still fill the relay.

**Behind a proxy the relay sees the proxy's address, not the player's**, and every player
would share one address's limits. fly.io is such a proxy. `--proxy-protocol` makes the relay
read the player's address from a [PROXY protocol v1](https://www.haproxy.org/download/1.8/doc/proxy-protocol.txt)
line, which `handlers = ["proxy_proto"]` in `fly.toml` has fly.io send. Set both or neither: with
one alone no game connects. Never set the flag where players can reach the relay directly, since
a client could then name any address.

### What one machine carries

Each open connection holds one thread. A five-seat game is 9 connections, a two-player game 3.
Measured 2026-12-25 with `load.py` on a 16 GB x86-64 Linux machine, over loopback:

| Connections | Threads | Resident memory | 1 KiB there and back |
|---|---|---|---|
| 768 (85 five-seat games) | 769 | 21 MB | 72 µs median |
| 9,000 (1,000 five-seat games) | 9,001 | 179 MB | 74 µs median |

The kernel's memory for threads and sockets is not in those figures. Each connection also
takes two file handles, and a host's control connection a third (C403), so 768 with 256 codes need
`ulimit -n` at 1800 or more; the systemd unit sets
4096, and fly.io's own limit is unread. With enough handles, threads run out first: Linux allows
one user about one per 256 KiB of memory, so about 900 on the 256 MB machine (worked out
from the kernel's rule, not measured on fly.io). 768 stays under that. For more games,
give the machine more memory and raise `--connections` with it: 512 MB takes 1536, which
is 512 codes. When either runs out the relay
keeps the games it has: a new connection waits for a free handle, or is closed for want of
a thread.

## The game's side

`l2-game --relay host:4714`, or `LORDS2_RELAY=host:4714`, or the build's
`l2_game::net::DEFAULT_RELAY`. A host's lobby then shows `Join code: ABCDEF`; a joiner
types the code in the address field, or starts with `--join ABCDEF`. With no relay
configured hosting shows no code and the game plays by address exactly as before.

## Running it

### Locally, for a LAN or a rehearsal

```
cargo run --release -p l2-relay -- --listen 127.0.0.1:4714
l2-game <install> --relay 127.0.0.1:4714 --host
l2-game <install> --relay 127.0.0.1:4714 --join ABCDEF
```

### On a VPS (any Linux with systemd)

```
cargo build --release -p l2-relay
scp target/release/l2-relay you@vps:/usr/local/bin/l2-relay
scp tools/relay/l2-relay.service you@vps:/etc/systemd/system/
ssh you@vps 'systemctl daemon-reload && systemctl enable --now l2-relay'
journalctl -u l2-relay -f
```

Open TCP 4714 inbound on the VPS firewall. The unit runs it as a dynamic user with no
home, no writable system and no devices beyond the pseudo ones; it needs none of them.

### On fly.io

The app is `open-lords2-relay` in `yyz` (Toronto), personal org; `tools/relay/fly.toml`
describes it: one raw TCP service on 4714 (handler `proxy_proto`), one `shared-cpu-1x` 256 MB machine
that stops when idle and starts on the first connection (allow a few seconds), built from
`tools/relay/Dockerfile` with the repo root as context. Deploy and redeploy from the repo root:

```
flyctl deploy --config tools/relay/fly.toml --ha=false --yes
flyctl logs --app open-lords2-relay
flyctl status --app open-lords2-relay
```

A deploy restarts the machine, and a restart drops every game on it. *Restarting without
dropping a game* below comes first.

After a deploy, host a game and read the log: `code issued ABCDEF to` must be followed by your
own public address. An address starting `172.16.` is fly.io's proxy, and the limits are then
shared by everyone.

Raw TCP needs a dedicated IPv4 (`flyctl ips allocate-v4 --app open-lords2-relay --yes`,
$2/month; a v6 is free with `ips allocate-v6`). Players use the IPv4 literally,
`<v4>:4714`: the `open-lords2-relay.fly.dev` name resolves to the shared address, which
serves HTTP only. Deployed 2026-10-11: machine `897359a2724048`, IPv4 `37.16.14.84`, IPv6
`2a09:8280:1::1b2:214:0`; `l2_game::net::DEFAULT_RELAY` is `37.16.14.84:4714`. Smoke test
that day over the public address: `HOST 1` answered in 0.3 s, a joiner's code paired,
bytes crossed both ways, `JOIN 1 ZZZZZZ` got `NO unknown code`. One machine is more than enough: a five-seat game is a few kilobytes a
second through 9 threads.

### Docker, anywhere

```
docker build -f tools/relay/Dockerfile -t l2-relay .
docker run -d --restart unless-stopped --stop-timeout 300 -p 4714:4714 l2-relay
```

## Is it up?

```
bash tools/relay/check.sh                          # asks the game's own relay for a code
l2-relay --status 37.16.14.84:4714                 # from anywhere: the totals
flyctl ssh console --app open-lords2-relay -C "l2-relay --status"   # on the machine: each code too
```

```
up, taking new games. Codes: 2, joined: 3, connections: 9
  ABCDEF  3 joined, 47 min
  GHJKLM  0 joined, 2 min
```

*Joined* counts players connected by code, not the host; the asking connection is one of the
connections. Without the binary, `printf 'STATUS 1\n' | nc 37.16.14.84 4714` answers
`STATUS <codes> <joined> <connections> open`; the last word is `finishing` before a restart and
`done` when nothing is left to wait for. A relay from before C409 closes without an answer.

`.github/workflows/relay-check.yml` runs `check.sh` every hour. When three tries a minute
apart fail it opens the issue *The join-code service is down*, and closes it when a check passes.
A relay that is finishing passes; one that has finished and was not restarted fails.
The *Join codes* badge in the main README is the last run. Each check wakes the machine if it
was stopped.

## Restarting without dropping a game

```
flyctl ssh console --app open-lords2-relay -C "l2-relay --finish"
flyctl deploy --config tools/relay/fly.toml --ha=false --yes
```

`--finish` stops new codes and waits until no game is left; it prints *finished, safe to
restart* and ends. Deploy straight after. If the console says no machine is running, there is no
game: deploy. Elsewhere the first line is `l2-relay --finish` on the machine itself.

While it finishes:

- Games go on, and their codes still work, so a dropped player can come back.
- A new host is told *restarting soon* and can still be joined by address. An address that is
  in a game, or was in the last 2 minutes, does get a code.
- With nobody joined it waits 2 minutes after `--finish`, the last join, new code or end of a
  game, then counts the codes left as no game. A lobby waiting then loses its code at the restart.
- It takes as long as the games do, and a player in one can start another. If the console drops, run `--finish` again: the
  relay goes on finishing. `l2-relay --resume` gives out codes again.

A restart without `--finish` sends SIGTERM, which does the same for at most 5 minutes:
the longest fly.io waits (`kill_timeout`) `[I]`, and what the systemd unit and the Docker line above are
set to. Games still running then are dropped.

**The first deploy of this version cannot use `--finish`**: the relay it replaces does not know it.
In `flyctl logs`, a game in progress is a `pair` line whose `close pair` has not come.

Every program on the relay's machine counts as its operator. Do not run a tunnel or a port
forwarder there that passes players on from 127.0.0.1; some rootless container setups may `[I]`.
To test: `STATUS 1` from another machine must answer one line.

## Checking it

```
printf 'HOST 1\n' | nc host 4714        # CODE ABCDEF, then PING every 20 s
cargo test -p l2-relay                   # the protocol and the limits, in-process
python3 tools/relay/load.py              # what a machine carries; its header says how
```
