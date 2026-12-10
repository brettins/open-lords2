#!/usr/bin/env bash
# Removes everything tools/nightly/install.sh wrote (#231). The work folder
# ($LORDS2_AGENT_DIR/nightly, with nightly.log) stays; --purge removes it too.
set -u
env_file=$HOME/.config/lords2-nightly/env
work=$(sed -n 's/^NIGHTLY_DIR=//p' "$env_file" 2>/dev/null)
repo=$(sed -n 's/^NIGHTLY_REPO=//p' "$env_file" 2>/dev/null)
systemctl --user disable --now lords2-nightly.timer 2>/dev/null
systemctl --user stop lords2-nightly.service 2>/dev/null
rm -f "$HOME/.config/systemd/user/lords2-nightly.service" "$HOME/.config/systemd/user/lords2-nightly.timer"
rm -rf "$HOME/.config/lords2-nightly"
systemctl --user daemon-reload
if [ "${1:-}" = --purge ] && [ -n "$work" ] && [ "$(basename "$work")" = nightly ]; then
  [ -n "$repo" ] && git -C "$repo" worktree remove --force "$work/worktree" 2>/dev/null
  rm -rf "$work"
fi
echo "removed."
