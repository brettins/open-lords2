#!/usr/bin/env bash
# Installs the nightly run for the current user (#231). Writes five files and
# enables one timer; tools/nightly/uninstall.sh removes all of it.
#   ~/.config/systemd/user/lords2-nightly.service
#   ~/.config/systemd/user/lords2-nightly.timer
#   ~/.config/lords2-nightly/env
#   $LORDS2_AGENT_DIR/nightly/{run.sh,issue.sh}
# The run keeps its worktree, target, scratch home and nightly.log beside run.sh.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)
repo=${repo%/.git}
path() { node "$repo/tools/paths.js" "$1"; }
agent=$(path LORDS2_AGENT_DIR)
install=$(path LORDS2_DIR)
dos=$(path LORDS2_DOS_DIR)
fixtures=$(path LORDS2_FIXTURES)
work=$agent/nightly
mkdir -p "$work" "$HOME/.config/systemd/user" "$HOME/.config/lords2-nightly"
cp "$here/run.sh" "$here/issue.sh" "$work/"
chmod +x "$work/run.sh"
cat > "$HOME/.config/lords2-nightly/env" <<ENV
NIGHTLY_SCRIPT=$work/run.sh
NIGHTLY_DIR=$work
NIGHTLY_REPO=$repo
LORDS2_DIR=$install
LORDS2_DOS_DIR=$dos
LORDS2_FIXTURES=$fixtures
ENV
cp "$here/lords2-nightly.service" "$here/lords2-nightly.timer" "$HOME/.config/systemd/user/"
systemctl --user daemon-reload
systemctl --user enable --now lords2-nightly.timer
echo "installed. Next run: $(systemctl --user show lords2-nightly.timer -p NextElapseUSecRealtime --value)"
echo "log: $work/nightly.log"
echo "turn off: bash $here/uninstall.sh"
