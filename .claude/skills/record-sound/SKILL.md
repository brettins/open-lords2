---
name: record-sound
description: Make a sound recording of the real game (music, sound effects, speech) for a close-out note or a sound issue, with a recorder that stops by itself, the file on the sandbox's disk, and every process ended afterwards. Use whenever a check needs to hear the game.
---

# Record the game's sound

A recording is evidence only when it comes from the game itself, launched and driven through
its own inputs (docs/agents.md *Closing out*). This skill is how to make one without leaving
anything behind. On 2026-12-12 a recording nobody stopped wrote 29 GB into `/tmp` and ran on
with its game and a private pipewire for two days; on 12-14 it started again (#329). Its driving
script stopped at a failed step without ending what it had started.

## The rules

- Record only with `record.sh` beside this file. It stops the recorder after at most
  `SECONDS` (1800 at most) and the driving script at `SECONDS` + 60, even if it fails or hangs.
- The file goes to `<sandbox>/recordings/<name>.wav`, on `LORDS2_AGENT_DIR` (`/mnt/bigfast`).
  Never `/tmp` or the scratchpad: `/tmp` is memory, and a WAV grows 176 KB a second.
- Every process goes through `bash tools/run/agent.sh`, so `agent.sh stop` ends all of them.
  `record.sh` runs it when it returns, failed or not. That ends everything in this worktree's
  sandbox, so run nothing else there while recording: build both binaries first.
- The person's own audio is left alone (docs/environment.md *On Linux: agent.sh*). The
  private server opens no device. It has one null sink, `l2rec`, and every stream plays into it.

## 1. Write the driver

The driver is a script that starts the game and drives it. `record.sh` gives it two variables:
`$L2_AUDIO_ENV`, the private server's environment, and `$L2_RECORDING`, the file's path. The
game must be started inside that environment. `agent.sh start` points the game at `l2null` or
at no sound, so use `run`:

```bash
#!/bin/sh
# drive.sh BINARY: the real game through its menus. Steps from the issue's Where.
BIN=$1 R=<scratch>/remote
bash tools/run/agent.sh run sh -c "env -u PULSE_SERVER -u PULSE_SINK -u PIPEWIRE_NODE \
  $L2_AUDIO_ENV LORDS2_REMOTE=$R LORDS2_SAVES=<scratch>/saves \
  $BIN \"\$LORDS2_DIR\"" &
# wait for $R/status to name a screen, then append to $R/in: click x y, key escape, …
echo close >> $R/in
wait
```

Close-out §3 has the rest: a `prefs.ini` with `Magic=2028`, `Music=1` and
`PlayerName=Player`, in `<scratch>/saves` (the game reads it from `LORDS2_SAVES`), and the
remote's commands. Put `<scratch>` in the sandbox too, for example
`<sandbox>/rec-run`, not in `/tmp`.

## 2. Record

From the worktree:

```bash
bash .claude/skills/record-sound/record.sh 90 before -- sh drive.sh <before binary>
bash .claude/skills/record-sound/record.sh 90 after  -- sh drive.sh <after binary>
```

Run it in the background when it takes a while, and wait for it to finish; never start a
second one on top. `bash tools/run/agent.sh status` prints `<sandbox>`. Keep both commands as
run: they go on the note's **Run:** line.

## 3. Check the file

```bash
ffmpeg -hide_banner -i <sandbox>/recordings/before.wav -af volumedetect -f null - 2>&1 | grep _volume
```

A `max_volume` near -91 dB is silence: the game did not reach `l2rec`. Listen to the parts the
note relies on, or compare their levels. A recording that does not capture the reported sound
gives the result `Could not test`, never `Fix confirmed`. Everything runs at the lowest CPU
priority, so a gap can be the machine, not the game: record again before calling it a fault.

## 4. After

Run `bash tools/run/agent.sh stop`, then check that no process carries the sandbox's marker:
`grep -lzxF "L2_SANDBOX=<sandbox>" /proc/[0-9]*/environ` prints nothing. Recordings stay in
`<sandbox>/recordings` until the note is posted; then delete them.
