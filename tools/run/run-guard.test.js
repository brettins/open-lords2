'use strict';
// .claude/hooks/run-guard.js over the shell forms seen on 2026-12-08 (#164).

const test = require('node:test');
const assert = require('node:assert');
const { check } = require('../../.claude/hooks/run-guard.js');

const TOP = '/wt/mine';
const OWN = '/big/agents/mine-1234/target';
const SHARED = { CARGO_TARGET_DIR: '/big/lords2-target-linux' };
const ctx = (env = {}) => ({ env: { HOME: '/home/u', ...env }, cwd: TOP, top: () => TOP, own: () => OWN });
const blocked = (cmd, env) => assert.ok(check(cmd, ctx(env)), `allowed: ${cmd}`);
const allowed = (cmd, env) => assert.strictEqual(check(cmd, ctx(env)), null, `blocked: ${cmd}`);

test('a kill by name is refused', () => {
  blocked('pkill -f "[d]ebug/l2-game"');
  blocked('pkill -f "[d]ebug/l2-game /mnt/bigfast"');
  blocked('cd /x && pkill -9 l2-game; echo done');
  blocked('killall l2-game');
  blocked('killall Xvfb');
  blocked('sudo pkill cargo');
  blocked('pkill -f target/debug/l2');
  blocked('pkill -f "$BIN"');
  blocked('kill $(pgrep -f l2-game)');
  blocked('pgrep -f debug/l2-game | xargs kill -9');
  blocked("ps aux | grep l2-game | awk '{print $2}' | xargs kill -9");
  blocked('bash -c "pkill -f l2-game"');
  blocked('bash -lc "pkill -f l2-game"');
  blocked('eval "pkill -f l2-game"');
  blocked('fish -c "pkill -f l2-game"');
  blocked('sudo -n pkill -f l2-game');
  blocked('trap "pkill -f l2-game" EXIT');
  blocked('cat <<EOF | bash\npkill -f l2-game\nEOF');
});

test('a kill by name is refused inside the shell forms that hid it', () => {
  blocked('echo "started $(date)"; pkill -f l2-game');
  blocked('if pgrep -x l2-game >/dev/null; then pkill -f l2-game; fi');
  blocked('{ pkill -f l2-game; }');
  blocked('! pkill -f l2-game');
  blocked('true || false; else pkill l2-game');
  blocked('cat <<< foo\npkill -f l2-game');
  blocked('bash <<EOF\npkill -f l2-game\nEOF');
  blocked("# don't stop here\npkill -f l2-game");
});

test('a kill by pid, and a name that is not ours, pass', () => {
  allowed('kill 12345');
  allowed('pkill -f some-other-server');
  allowed('pgrep -f l2-game');
  allowed('pgrep -af l2-game; kill %1');
  allowed('kill -0 123; pidof l2-game');
  allowed('pgrep -f cargo || true; kill -0 $$');
  allowed('pkill -P $$');
  allowed('pkill -u "$USER" -f some-server');
  allowed('bash tools/run/agent.sh stop');
  allowed('git commit -m "docs: never pkill l2-game" -- docs/agents.md');
  allowed('git commit -m "$(cat <<\'EOF\'\nnever pkill l2-game\nEOF\n)"');
  allowed('grep -rn "pkill -f l2-game" docs');
  allowed('echo "$(git log -1 --format=%s) ; xdotool"');
});

test('a display, synthetic input or a bare game outside the wrapper is refused', () => {
  blocked('xvfb-run -a target/debug/l2-game');
  blocked('env -u WAYLAND_DISPLAY xvfb-run -a -s "-screen 0 1706x960x24" /t/debug/l2-game "$LORDS2_DIR"');
  blocked('cd "$(git rev-parse --show-toplevel)" && xvfb-run -a target/debug/l2-game');
  blocked('if ! xvfb-run -a foo; then echo no; fi');
  blocked('timeout -k 5 120 xvfb-run -a foo');
  blocked('timeout -s KILL 60 xvfb-run -a foo');
  blocked('nice -n 10 xvfb-run -a foo');
  blocked('stdbuf -oL xvfb-run -a foo');
  blocked('Xvfb :99 &');
  blocked('DISPLAY=:99 xdotool key Escape');
  blocked('sleep 2 && xdotool mousemove 10 10 click 1');
  blocked('timeout 5 xdotool key a');
  blocked('for i in 1 2 3; do xdotool key Return; sleep 1; done');
  blocked('while true; do xdotool key a; done');
  blocked('command xdotool key a');
  blocked('DISPLAY=:99 target/debug/l2-game "$LORDS2_DIR"');
  blocked('tools/run/play.sh --release "$LORDS2_DIR"');
  blocked('bash tools/run/play.sh --release "$LORDS2_DIR"');
  blocked('watch -n1 xdotool key a');
  blocked('echo a | xargs -I{} xdotool key {}');
  blocked('function f { xdotool key a; }; f');
});

test('the wrapper, and text that only mentions the tools, pass', () => {
  allowed('bash tools/run/agent.sh x xdotool key Escape');
  allowed("bash tools/run/agent.sh x sh -c 'xdotool key a; sleep 1; xdotool key b'");
  allowed('tools/run/agent.sh run cargo run -p l2-game --example font_card');
  allowed("bash tools/run/agent.sh run bash -c 'cargo run -p l2-game'", SHARED);
  allowed('which xvfb-run xdotool');
  allowed('command -v xdotool');
  allowed('command -v Xvfb xauth mcookie');
  allowed('xdotool --version');
  allowed('target/debug/l2-game --help');
  allowed('ls -la "$(bash tools/run/agent.sh target)/debug/l2-game"');
  allowed('ls $(bash tools/run/agent.sh target)/debug/l2-game');
  allowed('cat "$(git rev-parse --show-toplevel)/tools/run/play.sh"');
  allowed('file `pwd`/target/debug/l2-game');
  allowed('echo $(date) cargo test done');
  allowed('FILES=(tools/run/play.sh tools/run/agent.sh); wc -l "${FILES[@]}"');
  allowed('cat <<EOF > notes.md\nxvfb-run -a game\npkill l2-game\nEOF');
});

test('cargo test and cargo run outside the wrapper are refused', () => {
  blocked('cargo test -p l2-sim --no-fail-fast');
  blocked('cargo test --workspace 2>&1 | tail');
  blocked('cargo run -p l2-game');
  blocked('cargo +nightly bench');
  blocked(`CARGO_TARGET_DIR=${OWN} cargo test`);
  blocked('cargo --config k=v test');
  blocked('cargo --manifest-path crates/l2-sim/Cargo.toml test');
});

test('a cargo build into a target dir that is not this worktree\'s is refused', () => {
  blocked('CARGO_TARGET_DIR=/big/lords2-target-linux cargo build -p l2-mods');
  blocked('export CARGO_TARGET_DIR=/big/lords2-target-march; cargo build -p l2-game');
  blocked('export CARGO_TARGET_DIR="$HOME/.cache/lords2-target"\ncargo check --workspace');
  blocked('T="$(mktemp -d)"; CARGO_TARGET_DIR=/big/shared cargo build');
  blocked('cargo build --target-dir /big/other');
  blocked('cargo build --target-dir=/big/other');
  blocked('nice cargo build --target-dir /big/other');
  blocked('cargo clippy -p l2-sim', SHARED);
  blocked('cargo clean', SHARED);
  blocked('CARGO_TARGET_DIR=$T cargo build');
  blocked('bash -c "CARGO_TARGET_DIR=/big/x cargo build"');
});

test('a cargo build with no target dir, this worktree\'s own, or one inside it, passes', () => {
  allowed('cargo build -p l2-sim');
  allowed(`CARGO_TARGET_DIR=${OWN} cargo build`);
  allowed('cargo build --target-dir target/x');
  allowed(`CARGO_TARGET_DIR=${TOP}/target cargo build`);
  allowed('CARGO_TARGET_DIR=$PWD/target cargo build');
  allowed('env -u CARGO_TARGET_DIR cargo build', SHARED);
  allowed('unset CARGO_TARGET_DIR; cargo build', SHARED);
  allowed('CARGO_TARGET_DIR= cargo build', SHARED);
  allowed('bash tools/run/agent.sh cargo build -p l2-game', SHARED);
  allowed('CARGO_TARGET_DIR=/big/other node tools/figures/figures.js');
  allowed('cargo --version', SHARED);
  allowed('cargo fmt --check', SHARED);
  allowed('command -v cargo', SHARED);
});

test('a change to the audio graph is refused', () => {
  blocked('pactl list short sinks | grep -q l2null || pactl load-module module-null-sink sink_name=l2null');
  blocked('pactl unload-module module-null-sink');
  blocked('pactl unload-module 536870916 && pactl load-module module-null-sink sink_name=l2null');
  blocked('pactl set-default-sink l2null');
  blocked('pactl move-sink-input 42 l2null');
  blocked('pw-cli destroy 91');
  blocked('wpctl set-default 55');
  blocked('systemctl --user restart pipewire pipewire-pulse wireplumber');
  blocked('systemctl --user stop wireplumber.service');
  blocked('pkill pipewire');
  blocked('killall -9 wireplumber');
  blocked('pulseaudio -k');
  blocked('pactl set-sink-mute @DEFAULT_SINK@ 1');
  blocked('wpctl set-volume @DEFAULT_AUDIO_SINK@ 0');
  blocked('amixer set Master mute');
  blocked('pw-link -d 40 41');
  blocked('kill $(pidof wireplumber)');
});

test('reading the audio graph, and other services, pass', () => {
  allowed('pactl list short sinks');
  allowed('pactl info');
  allowed('pw-cli info 91');
  allowed('pw-dump');
  allowed('wpctl status');
  allowed('systemctl --user status pipewire');
  allowed('systemctl --user restart some-other.service');
  allowed('PULSE_SINK=l2null bash tools/run/agent.sh start');
});
