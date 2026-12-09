'use strict';
// .claude/hooks/run-guard.js over the shell forms seen on 2026-12-08 (#164).

const test = require('node:test');
const assert = require('node:assert');
const { check } = require('../../.claude/hooks/run-guard.js');

const TOP = '/wt/mine';
const OWN = '/big/agents/mine-1234/target';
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
  blocked('kill $(pgrep -f l2-game)');
  blocked('pgrep -f debug/l2-game | xargs kill -9');
  blocked('bash -c "pkill -f l2-game"');
});

test('a kill by pid, and a name that is not ours, pass', () => {
  allowed('kill 12345');
  allowed('pkill -f some-other-server');
  allowed('pgrep -f l2-game');
  allowed('bash tools/run/agent.sh stop');
  allowed('git commit -m "docs: never pkill l2-game" -- docs/agents.md');
  allowed('grep -rn "pkill -f l2-game" docs');
});

test('a display or synthetic input outside the wrapper is refused', () => {
  blocked('xvfb-run -a target/debug/l2-game');
  blocked('env -u WAYLAND_DISPLAY xvfb-run -a -s "-screen 0 1706x960x24" /t/debug/l2-game "$LORDS2_DIR"');
  blocked('Xvfb :99 &');
  blocked('DISPLAY=:99 xdotool key Escape');
  blocked('sleep 2 && xdotool mousemove 10 10 click 1');
  blocked('timeout 5 xdotool key a');
});

test('the wrapper, and text that only mentions the tools, pass', () => {
  allowed('bash tools/run/agent.sh x xdotool key Escape');
  allowed('tools/run/agent.sh run cargo run -p l2-game --example font_card');
  allowed('which xvfb-run xdotool');
  allowed('cat <<EOF > notes.md\nxvfb-run -a game\npkill l2-game\nEOF');
});

test('cargo into a target dir that is not this worktree\'s is refused', () => {
  blocked('CARGO_TARGET_DIR=/big/lords2-target-linux cargo test -p l2-mods');
  blocked('export CARGO_TARGET_DIR=/big/lords2-target-march; cargo build -p l2-game');
  blocked('export CARGO_TARGET_DIR="$HOME/.cache/lords2-target"\ncargo test --workspace');
  blocked('cargo build --target-dir /big/other');
  blocked('cargo build --target-dir=/big/other');
  blocked('cargo test -p l2-sim', { CARGO_TARGET_DIR: '/big/lords2-target-linux' });
  blocked('CARGO_TARGET_DIR=$T cargo build');
  blocked('bash -c "CARGO_TARGET_DIR=/big/x cargo build"');
});

test('cargo with no target dir, this worktree\'s own, or one inside it, passes', () => {
  allowed('cargo test -p l2-sim --no-fail-fast');
  allowed(`CARGO_TARGET_DIR=${OWN} cargo build`);
  allowed('cargo build --target-dir target/x');
  allowed(`CARGO_TARGET_DIR=${TOP}/target cargo build`);
  allowed('bash tools/run/agent.sh cargo build -p l2-game', { CARGO_TARGET_DIR: '/big/lords2-target-linux' });
  allowed('CARGO_TARGET_DIR=/big/other node tools/figures/figures.js');
});
