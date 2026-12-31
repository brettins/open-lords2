#!/usr/bin/env bash
# Is the join-code service up? Asks it for a code, as a host does (#14, C409).
#   bash tools/relay/check.sh [host:port]     default: the game's own DEFAULT_RELAY
# TRIES (3) and PAUSE (60 s between them) keep one lost connection from raising the alarm.
set -u
at=${1:-$(sed -n 's/^pub const DEFAULT_RELAY: &str = "\(.*\)";$/\1/p' "$(dirname "$0")/../../crates/l2-game/src/net/relay.rs")}
[[ $at == *:* ]] || { echo "no address: '$at'"; exit 2; }
# The 10 s cover the machine's cold start (about 1 s, #14).
ask() {
  timeout 10 bash -c 'exec 3<>"/dev/tcp/$0/$1" && printf "%s\n" "$2" >&3 && head -n 1 <&3' "${at%:*}" "${at##*:}" "$1" 2>/dev/null
}
for ((try = 1; ; try++)); do
  said=$(ask "HOST 1")
  # `done` is a restart that was prepared and never came: nobody new gets a code (C409).
  [ "$said" = "NO restarting soon" ] && said=$(ask "STATUS 1")
  case $said in
    "CODE "??????) echo "$at is up and gives out codes"; exit 0 ;;
    "STATUS "*" finishing") echo "$at is up, finishing its games before a restart"; exit 0 ;;
  esac
  echo "try $try: $at answered '${said:-nothing}'"
  [ "$try" -ge "${TRIES:-3}" ] && exit 1
  sleep "${PAUSE:-60}"
done
