#!/usr/bin/env bash
# Removes the timer, the two unit files and the environment file (#337). The folder
# $LORDS2_AGENT_DIR/nightly-windows (the copied scripts, windows.log, shots) and the VM stay.
set -u
systemctl --user disable --now lords2-windows.timer 2>/dev/null
systemctl --user stop lords2-windows.service 2>/dev/null
rm -f "$HOME/.config/systemd/user/lords2-windows.service" "$HOME/.config/systemd/user/lords2-windows.timer" \
  "$HOME/.config/lords2-nightly/windows-env"
systemctl --user daemon-reload
echo "removed."
