#!/usr/bin/env bash
# Installs the nightly Windows run for the current user (#337):
# `L2WIN_VM=<domain> L2WIN_KEY=<ssh key> bash windows-install.sh`. Writes these and enables
# one timer; tools/nightly/windows-uninstall.sh removes the first three.
#   ~/.config/systemd/user/lords2-windows.service
#   ~/.config/systemd/user/lords2-windows.timer
#   ~/.config/lords2-nightly/windows-env
#   $LORDS2_AGENT_DIR/nightly-windows/{windows.sh,windows-run.cmd,run.sh,issue.sh}
# The VM it drives: docs/environment.md "The nightly Windows run".
set -eu
: "${L2WIN_VM:?}" "${L2WIN_KEY:?}"
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)
repo=${repo%/.git}
path() { node "$repo/tools/paths.js" "$1"; }
work=$(path LORDS2_AGENT_DIR)/nightly-windows
mkdir -p "$work" "$HOME/.config/systemd/user" "$HOME/.config/lords2-nightly"
cp "$here/windows.sh" "$here/windows-run.cmd" "$here/run.sh" "$here/issue.sh" "$work/"
cat > "$HOME/.config/lords2-nightly/windows-env" <<ENV
L2WIN_SCRIPT=$work/windows.sh
L2WIN_DIR=$work
L2WIN_VM=$L2WIN_VM
L2WIN_KEY=$L2WIN_KEY
LORDS2_DIR=$(path LORDS2_DIR)
ENV
cp "$here/lords2-windows.service" "$here/lords2-windows.timer" "$HOME/.config/systemd/user/"
systemctl --user daemon-reload
systemctl --user enable --now lords2-windows.timer
echo "installed. Next run: $(systemctl --user show lords2-windows.timer -p NextElapseUSecRealtime --value)"
echo "log: $work/windows.log"
echo "turn off: bash $here/windows-uninstall.sh"
