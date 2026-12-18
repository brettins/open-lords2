#!/usr/bin/env bash
# Records the game's sound through a private PipeWire for at most SECONDS, into the sandbox,
# and ends everything this worktree's sandbox started when it returns, even on failure (#329).
#
#   record.sh SECONDS NAME -- DRIVER [ARGS]
#
# DRIVER starts the game with `agent.sh run` and drives it; it finds the private server's
# environment in $L2_AUDIO_ENV and the file's path in $L2_RECORDING. It is stopped at
# SECONDS + 60. The closing `agent.sh stop` ends everything in this worktree's sandbox.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
agent() { bash "$root/tools/run/agent.sh" "$@"; }
die() { echo "record.sh: $*" >&2; exit 2; }

[ $# -ge 4 ] && [ "$3" = -- ] || die "record.sh SECONDS NAME -- DRIVER [ARGS]"
secs=$1 name=$2; shift 3
[[ "$secs" =~ ^[0-9]+$ ]] && [ "$secs" -ge 1 ] && [ "$secs" -le 1800 ] || die "SECONDS is 1 to 1800"
[[ "$name" =~ ^[A-Za-z0-9_-]+$ ]] || die "a NAME is letters, digits, - and _"

box=$(agent status | sed -n 's/^sandbox: *//p')
[ -d "$box" ] || die "no sandbox; is LORDS2_AGENT_DIR set?"
case "$(stat -f -c %T "$box")" in tmpfs|ramfs) die "$box is in memory; a recording would fill it" ;; esac
out=$box/recordings/$name.wav pw=$box/pw
[ ! -e "$out" ] || die "$out exists; pick another name"
mkdir -p "$box/recordings" "$pw/conf/pipewire/pipewire.conf.d" "$pw/conf/wireplumber/wireplumber.conf.d"
rm -rf "$pw/run"; mkdir -m 700 "$pw/run"

# A null sink, l2rec, that every stream plays into; WirePlumber opens no real device.
cat > "$pw/conf/pipewire/pipewire.conf.d/l2rec.conf" <<'CONF'
context.objects = [
  { factory = adapter
    args = { factory.name = support.null-audio-sink node.name = l2rec media.class = Audio/Sink
             object.linger = true audio.position = [ FL FR ] audio.rate = 44100 priority.session = 9999 } }
]
CONF
cat > "$pw/conf/wireplumber/wireplumber.conf.d/l2rec.conf" <<'CONF'
wireplumber.profiles = {
  main = {
    monitor.alsa = disabled
    monitor.alsa-midi = disabled
    monitor.bluez = disabled
    monitor.bluez.seat-monitoring = disabled
    monitor.libcamera = disabled
    monitor.v4l2 = disabled
    support.dbus = disabled
    support.reserve-device = disabled
    support.portal-permissionstore = disabled
  }
}
CONF

export L2_AUDIO_ENV="XDG_RUNTIME_DIR=$pw/run PIPEWIRE_REMOTE=$pw/run/pipewire-0 XDG_CONFIG_HOME=$pw/conf"
export L2_RECORDING=$out
quiet=(env -u PULSE_SERVER -u PULSE_SINK -u PIPEWIRE_NODE -u DBUS_SESSION_BUS_ADDRESS $L2_AUDIO_ENV)

# agent.sh stop ends the server, the recorder and the game: all carry the sandbox's marker.
trap 'agent stop >/dev/null 2>&1 || true' EXIT
agent exec "${quiet[@]}" pipewire >"$pw/pipewire.log" 2>&1 &
for _ in $(seq 50); do [ -S "$pw/run/pipewire-0" ] && break; sleep 0.1; done
[ -S "$pw/run/pipewire-0" ] || die "the private pipewire did not start: $(tail -3 "$pw/pipewire.log")"
agent exec "${quiet[@]}" wireplumber >"$pw/wireplumber.log" 2>&1 &
sleep 1.5
# SIGINT lets pw-record close the WAV header; timeout stops it even if DRIVER dies.
agent exec "${quiet[@]}" timeout -s INT -k 5 "$secs" pw-record --target l2rec \
  -P '{ stream.capture.sink=true }' --rate 44100 --channels 2 "$out" >"$pw/record.log" 2>&1 &
rec=$!
echo "recording for at most ${secs}s to $out"
# The driver is bounded too: a game that never closes would hold the trap off.
timeout -k 10 $((secs + 60)) "$@" || echo "record.sh: the driver failed or ran over ($?); stopping" >&2
# $! is the subshell running agent.sh, which execs into timeout; SIGINT reaches pw-record through it.
pkill -INT -P "$rec" -x timeout 2>/dev/null || kill -INT "$rec" 2>/dev/null || true
wait "$rec" 2>/dev/null || true
echo "$out ($(du -h "$out" | cut -f1))"
