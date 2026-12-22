#!/usr/bin/env bash
# Removes everything tools/nightly/install.sh wrote (#231): the timer, the two unit
# files, the environment file, run.sh, issue.sh and the worktree. nightly.log and the build
# folder stay in $LORDS2_AGENT_DIR/nightly; --purge removes that folder too.
set -u
env_file=$HOME/.config/lords2-nightly/env
work=$(sed -n 's/^NIGHTLY_DIR=//p' "$env_file" 2>/dev/null)
repo=$(sed -n 's/^NIGHTLY_REPO=//p' "$env_file" 2>/dev/null)
systemctl --user disable --now lords2-nightly.timer 2>/dev/null
systemctl --user stop lords2-nightly.service 2>/dev/null
rm -f "$HOME/.config/systemd/user/lords2-nightly.service" "$HOME/.config/systemd/user/lords2-nightly.timer"
rm -rf "$HOME/.config/lords2-nightly"
systemctl --user daemon-reload
here=$(cd "$(dirname "$0")" && pwd)
if [ -z "$repo" ]; then repo=$(git -C "$here" rev-parse --path-format=absolute --git-common-dir); repo=${repo%/.git}; fi
if [ -z "$work" ]; then work=$(node "$repo/tools/paths.js" LORDS2_AGENT_DIR 2>/dev/null)/nightly; fi
if [ "$(basename "$work")" = nightly ] && [ -d "$work" ]; then
  rm -f "$work/run.sh" "$work/issue.sh"
  git -C "$repo" worktree remove --force "$work/worktree" 2>/dev/null
  [ "${1:-}" = --purge ] && rm -rf "$work"
fi
echo "removed."
