#!/usr/bin/env bash
# The nightly run with the game files (#231): the whole workspace, the differential
# harness included, on a detached worktree of origin/main. Started by
# lords2-nightly.service; `run.sh --playing` only answers whether a game is running.
#
# Needs NIGHTLY_DIR, NIGHTLY_REPO, LORDS2_DIR, LORDS2_DOS_DIR and LORDS2_FIXTURES,
# which install.sh writes to the unit's environment file. NIGHTLY_NO_ISSUE=1 writes the
# log line and leaves GitHub alone.
set -u

# A game on the real desktop: a Steam, Lutris or Heroic game, or an l2-game on the
# session's own Wayland display. Headless checks (xvfb, gamescope --backend headless)
# have no wayland-N display and do not count.
playing() {
  local pid env
  for pid in /proc/[0-9]*; do
    [ -r "$pid/environ" ] || continue
    env=$(tr '\0' '\n' 2>/dev/null < "$pid/environ") || continue
    if grep -qE '^(SteamGameId|LUTRIS_GAME_UUID|HEROIC_APP_NAME)=' <<<"$env"; then
      echo "${pid#/proc/} $(cat "$pid/comm" 2>/dev/null)"; return 0
    fi
    if [ "$(cat "$pid/comm" 2>/dev/null)" = l2-game ] && grep -q '^WAYLAND_DISPLAY=wayland-' <<<"$env"; then
      echo "${pid#/proc/} l2-game"; return 0
    fi
  done
  return 1
}
if [ "${1:-}" = --playing ]; then playing; exit $?; fi

: "${NIGHTLY_DIR:?}" "${NIGHTLY_REPO:?}" "${LORDS2_DIR:?}" "${LORDS2_DOS_DIR:?}" "${LORDS2_FIXTURES:?}"
export PATH="$HOME/.cargo/bin:$PATH"
REAL_HOME=$HOME
WT=$NIGHTLY_DIR/worktree
LOG=$NIGHTLY_DIR/nightly.log
OUT=$NIGHTLY_DIR/last-run.txt
JOBS=$(( $(nproc) / 2 )); [ "$JOBS" -ge 1 ] || JOBS=1
mkdir -p "$NIGHTLY_DIR/home" "$NIGHTLY_DIR/tmp"
stamp() { date '+%Y-%m-%d %H:%M'; }
line() { echo "$(stamp) $*" >> "$LOG"; }

if who=$(playing); then line "not started: a game is running ($who)"; exit 0; fi

git -C "$NIGHTLY_REPO" fetch -q origin main || { line "not run: git fetch failed"; exit 0; }
if [ ! -e "$WT/.git" ]; then
  git -C "$NIGHTLY_REPO" worktree add -q --detach "$WT" origin/main || { line "not run: no worktree"; exit 0; }
fi
git -C "$WT" checkout -q --detach origin/main && git -C "$WT" reset -q --hard origin/main \
  || { line "not run: checkout failed"; exit 0; }
SHA=$(git -C "$WT" rev-parse --short=9 HEAD)

# Stops the run within five seconds of a game appearing.
rm -f "$NIGHTLY_DIR/stopped"
( while sleep 5; do
    if playing >/dev/null; then touch "$NIGHTLY_DIR/stopped"; pkill -TERM -f "$NIGHTLY_DIR/target/"; pkill -TERM -P $$ ; exit; fi
  done ) &
WATCH=$!
START=$(date +%s)
# The unit's 45 minute limit arrives as SIGTERM.
trap 'line "$SHA stopped after $(( $(date +%s) - START ))s: time limit"; kill "$WATCH" 2>/dev/null; exit 0' TERM
( cd "$WT" && exec env -u DISPLAY -u WAYLAND_DISPLAY \
    HOME="$NIGHTLY_DIR/home" XDG_DATA_HOME="$NIGHTLY_DIR/home/.local/share" XDG_CONFIG_HOME="$NIGHTLY_DIR/home/.config" \
    TMPDIR="$NIGHTLY_DIR/tmp" CARGO_HOME="$REAL_HOME/.cargo" RUSTUP_HOME="$REAL_HOME/.rustup" \
    CARGO_TARGET_DIR="$NIGHTLY_DIR/target" RUSTC_WRAPPER= PULSE_SERVER=none ALSA_CONFIG_PATH=/dev/null \
    cargo test --workspace --no-fail-fast -j "$JOBS" -- --test-threads "$JOBS" --nocapture ) > "$OUT" 2>&1
CODE=$?
kill "$WATCH" 2>/dev/null
SECS=$(( $(date +%s) - START ))
rm -rf "$NIGHTLY_DIR/tmp"

if [ -e "$NIGHTLY_DIR/stopped" ]; then line "$SHA stopped after ${SECS}s: a game started"; exit 0; fi

count() { awk -v k="$1" '/^test result:/{for(i=2;i<=NF;i++)if($i==k)n+=$(i-1)}END{print n+0}' "$OUT"; }
PASSED=$(count 'passed;')
FAILED=$(count 'failed;')
SKIPPED=$(grep -acE '^\s*SKIP |^skipping: ' "$OUT")
PREV=$(grep -aoE 'skipped [0-9]+' "$LOG" 2>/dev/null | tail -1 | grep -oE '[0-9]+')
VERDICT=green; [ "$CODE" -eq 0 ] || VERDICT=RED
line "$SHA $VERDICT passed $PASSED failed $FAILED skipped $SKIPPED (was ${PREV:-none}) in ${SECS}s"

# One rolling issue: opened or commented when red, closed on the next green night.
TITLE='Nightly run with the game files'
[ -z "${NIGHTLY_NO_ISSUE:-}" ] || exit 0
command -v gh >/dev/null || exit 0
cd "$WT" || exit 0
NUM=$(gh issue list --state open --search "\"$TITLE\" in:title" --json number,title \
  -q "[.[]|select(.title==\"$TITLE\")][0].number" 2>/dev/null)
BODY=$NIGHTLY_DIR/issue.md
if [ "$VERDICT" = green ]; then
  [ -n "$NUM" ] || exit 0
  echo "Green again at \`$SHA\`: $PASSED passed, $SKIPPED skipped, ${SECS} s." > "$BODY"
  gh issue close "$NUM" --comment "$(cat "$BODY")" >/dev/null 2>&1
  exit 0
fi
{
  echo "The nightly run of the whole workspace with the game files failed at \`$SHA\` ($(stamp), ${SECS} s)."
  echo
  echo "Passed $PASSED, failed $FAILED, skipped $SKIPPED (the night before: ${PREV:-no record})."
  echo
  echo '```'
  grep -aE '^test .* \.\.\. FAILED$|^error(\[|:)' "$OUT" | sort -u | head -60
  [ "$FAILED" -gt 0 ] || tail -15 "$OUT"
  echo '```'
  echo
  echo "Written by \`tools/nightly/run.sh\`, which closes this issue on the next green night."
} > "$BODY"
if [ -n "$NUM" ]; then
  gh issue comment "$NUM" --body-file "$BODY" >/dev/null 2>&1
else
  URL=$(gh issue create --title "$TITLE" --milestone "Tooling and later" --body-file "$BODY" 2>/dev/null)
  NUM=${URL##*/}
fi
[ -n "$NUM" ] || exit 0
IDS=$(gh api graphql -F owner='{owner}' -F name='{repo}' -F number="$NUM" \
  -f query='query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){id} planningStatuses(first:20){nodes{id name}}}}' \
  -q '.data.repository|[.issue.id,(.planningStatuses.nodes[]|select(.name=="Todo")|.id)]|join(" ")' 2>/dev/null)
set -- $IDS
[ $# -eq 2 ] && gh api graphql -f query="mutation{setIssueStatus(input:{issueId:\"$1\",statusId:\"$2\"}){issue{id}}}" >/dev/null 2>&1
exit 0
