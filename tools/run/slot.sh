# Sourced by agent.sh (#412). docs/environment.md "One session's game runs at a time".
# Reads `base`, `state`, `marked`, `end`, `sweep`, `born`, `owner` and `die` from agent.sh.

game_wait=${L2_GAME_WAIT:-100}
game_max=${L2_GAME_MAX:-1800}
slot_poll=${L2_SLOT_POLL:-3}
slot_ttl=${L2_SLOT_TTL:-60}
claim_ttl=30
slot_lock=$base/slot.lock
slot_claims=$base/claims
slot_queue=$base/queue

# "<pid> <sandbox> <name>" for each game and `run` display the sandbox's run folder lists, whose
# process carries that sandbox's marker and did not begin over 5 s after the pid file was written
# (a reused pid did). A process with no pid file (the maintainer's game, a test's replay check) is not listed.
# Pid 0 is a claim under $claim_ttl seconds old, from a start that has not yet written its pid file.
slot_scan() {
  local f s p t n e
  for f in "$base"/*/run/*.pid; do
    [ -e "$f" ] || continue
    n=$(basename "$f" .pid)
    [ "$n" != xvfb ] || continue
    s=${f%/run/*}; p=$(cat "$f" 2>/dev/null) || continue
    marked "${p:-0}" "$s" || continue
    e=$(ps -o etimes= -p "$p" 2>/dev/null | tr -d ' ') || continue
    t=$(stat -c %Y "$f" 2>/dev/null) || continue
    [ $(($(date +%s) - ${e:-0})) -gt $((t + 5)) ] || echo "$p $s $n"
  done
  for f in "$slot_claims"/*; do
    [ -e "$f" ] || continue
    t=$(stat -c %Y "$f" 2>/dev/null || echo 0)
    if [ $(($(date +%s) - t)) -ge "$claim_ttl" ]; then rm -f "$f"; else echo "0 $(cat "$f" 2>/dev/null) claim"; fi
  done
  return 0
}

slot_holder() { slot_scan | awk -v me="$state" '$2 != me { print $2; exit }'; }
slot_mine() { slot_scan | awk -v me="$state" '$2 == me { f = 1 } END { exit !f }'; }
slot_name() { cat "$1/worktree" 2>/dev/null || basename "$1"; }

# Seconds since the sandbox's newest game or run display started.
slot_age() {
  local p
  slot_scan | awk -v s="$1" '$2 == s && $1 > 0 { print $1 }' | while read -r p; do
    ps -o etimes= -p "$p" 2>/dev/null || true
  done | tr -d ' ' | sort -n | head -n1
}

# Tickets in order of asking: "<asked at> <sandbox>". One per sandbox; the waiting call
# touches it, and one untouched for over $slot_ttl seconds is dropped.
slot_tickets() {
  local f now t
  now=$(date +%s)
  for f in "$slot_queue"/*; do
    [ -e "$f" ] || continue
    t=$(stat -c %Y "$f" 2>/dev/null || echo 0)
    if [ $((now - t)) -gt "$slot_ttl" ]; then rm -f "$f"; else echo "$(head -n1 "$f") $(basename "$f")"; fi
  done | sort -n
}

# Ends a sandbox's games and `run` commands, not its builds or tests.
slot_reclaim() {
  local sb=$1 age=$2 p s n
  while read -r p s n; do
    [ "$s" = "$sb" ] && [ "$p" != 0 ] || continue
    case "$n" in
      run-*) sweep "$n" "$sb" ;;
      *) echo "agent.sh: ended at $(date +%T) by the game queue: it had run $((age / 60)) min with a session waiting (L2_GAME_MAX=$game_max)" >> "$sb/run/$n.log"
         end "$p" "$sb" ;;
    esac
  done < <(slot_scan)
}

# Under slot.lock. 0: this sandbox has the slot (its claim stands for $claim_ttl s). 1: not yet,
# and one line on stdout says why. errexit is off here: the caller tests the status.
slot_step() {
  local mine holder ahead age
  [ ! -e "$base/slot.off" ] || return 0
  mine=$(basename "$state")
  if slot_mine; then rm -f "$slot_queue/$mine"; return 0; fi
  mkdir -p "$slot_queue"
  [ -e "$slot_queue/$mine" ] || date +%s%N > "$slot_queue/$mine"
  touch "$slot_queue/$mine"
  ahead=$(slot_tickets | awk -v m="$mine" '$2 == m { print n + 0; exit } { n++ }')
  holder=$(slot_holder)
  if [ -z "$holder" ] && [ "${ahead:-0}" = 0 ]; then
    rm -f "$slot_queue/$mine"; mkdir -p "$slot_claims"; printf '%s\n' "$state" > "$slot_claims/$$"; return 0
  fi
  if [ -n "$holder" ]; then
    age=$(slot_age "$holder")
    if [ "$game_max" != 0 ] && [ "${ahead:-0}" = 0 ] && [ "${age:-0}" -gt "$game_max" ]; then
      slot_reclaim "$holder" "$age"
    fi
    echo "$(slot_name "$holder") has the game ($(( ${age:-0} / 60 )) min); ${ahead:-0} ahead of you"
  else
    echo "the game is free; ${ahead:-0} ahead of you"
  fi
  return 1
}

# Waits for the slot, then returns with a claim of this process on it; slot_release drops the claim
# once the game or display is listed. Gives up with status 75 after $game_wait seconds (0: never).
slot_take() {
  local began=$SECONDS next=0 out me born_at
  me=$(owner); born_at=$(born "$me")
  while :; do
    out=$( (flock 7; slot_step) 7>"$slot_lock") && return 0
    if [ -n "$me" ] && [ "$(born "$me")" != "$born_at" ]; then
      rm -f "$slot_queue/$(basename "$state")"; die "the session that asked for a game has ended; not waiting"
    fi
    if [ "$game_wait" != 0 ] && [ $((SECONDS - began)) -ge "$game_wait" ]; then
      echo "agent.sh: no game slot after ${game_wait}s: $out. Run it again within ${slot_ttl}s to keep your place, or set L2_GAME_WAIT=0 and run it in the background to wait as long as it takes." >&2
      exit 75
    fi
    if [ "$SECONDS" -ge "$next" ]; then
      [ "$next" != 0 ] || echo "agent.sh: one session's game at a time here; a call waits at most ${game_wait}s." >&2
      echo "agent.sh: waiting for a game: $out" >&2
      next=$((SECONDS + 60))
    fi
    sleep "$slot_poll"
  done
}

slot_release() { rm -f "$slot_claims/$$"; }

slot_info() {
  local holder q
  if slot_mine; then echo "slot:     this sandbox has the game"
  elif holder=$(slot_holder) && [ -n "$holder" ]; then echo "slot:     $(slot_name "$holder") has the game"
  else echo "slot:     free"; fi
  q=$(slot_tickets | while read -r _ q; do slot_name "$base/$q"; done | tr '\n' ' ')
  [ -z "$q" ] || echo "waiting:  $q"
}
