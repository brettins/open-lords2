'use strict';
// .claude/hooks/run-guard.js over the shell forms seen on 2026-12-08 (#164).

const test = require('node:test');
const assert = require('node:assert');
const { check } = require('../../.claude/hooks/run-guard.js');

const blocked = (cmd) => assert.ok(check(cmd), `allowed: ${cmd}`);
const allowed = (cmd) => assert.strictEqual(check(cmd), null, `blocked: ${cmd}`);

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
  blocked('tools/run/play-latest.sh "$LORDS2_DIR"');
  blocked('watch -n1 xdotool key a');
  blocked('echo a | xargs -I{} xdotool key {}');
  blocked('function f { xdotool key a; }; f');
});

test('the wrapper, and text that only mentions the tools, pass', () => {
  allowed('bash tools/run/agent.sh x xdotool key Escape');
  allowed("bash tools/run/agent.sh x sh -c 'xdotool key a; sleep 1; xdotool key b'");
  allowed('tools/run/agent.sh run cargo run -p l2-game --example font_card');
  allowed("bash tools/run/agent.sh run bash -c 'cargo run -p l2-game'");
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
  blocked('CARGO_TARGET_DIR=/big/own cargo test');
  blocked('cargo --config k=v test');
  blocked('cargo --manifest-path crates/l2-sim/Cargo.toml test');
});

test('a cargo build, and a built binary, outside the wrapper are refused', () => {
  blocked('cargo build -p l2-sim');
  blocked('CARGO_TARGET_DIR=/big/lords2-target-linux cargo build -p l2-mods');
  blocked('export CARGO_TARGET_DIR=/big/x; cargo check --workspace');
  blocked('cargo build --target-dir target/x');
  blocked('nice -n 19 cargo clippy -p l2-sim');
  blocked('cargo clean');
  blocked('bash -c "cargo build"');
  blocked('/big/target/debug/deps/long_game-0123456789abcdef --nocapture');
  blocked('target/release/l2-view map.pl8');
  blocked('timeout 600 ./target/debug/examples/font_card');
  blocked('/big/lords2-target-play/release/l2-view map.pl8');
  blocked('taskset -c 0-3 cargo build');
  blocked('strace -f target/debug/l2-view a');
  blocked('cargo llvm-cov');
});

test('the wrapper, and cargo commands that compile nothing, pass', () => {
  allowed('bash tools/run/agent.sh cargo build -p l2-game');
  allowed('bash tools/run/agent.sh exec target/debug/l2-view map.pl8');
  allowed('CARGO_TARGET_DIR=/big/other node tools/figures/figures.js');
  allowed('cargo --version');
  allowed('cargo fmt --check');
  allowed('cargo metadata --format-version 1');
  allowed('command -v cargo');
  allowed('ls target/debug/deps');
  allowed('./tools/release/build.sh');
  allowed('target/debug/l2-view --help');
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

test('a busy loop or load generator outside the wrapper is refused (#418)', () => {
  blocked("timeout 150 sh -c 'while :; do :; done'");
  blocked('while :; do :; done');
  blocked('while true; do :; done &');
  blocked('while true\ndo\n  x=1\ndone');
  blocked('until false; do true; done');
  blocked('while [ 1 ]; do :; done');
  blocked('for i in 1 2 3; do bash -c "while :; do :; done" & done');
  blocked('stress-ng --cpu 64');
  blocked('yes > /dev/null');
  blocked('yes >/dev/null &');
  blocked('dd if=/dev/zero of=/dev/null');
  blocked('cat /dev/zero > /dev/null');
  blocked('sha256sum /dev/zero');
  blocked('openssl speed');
  blocked('python3 -c "while True: pass"');
  blocked("node -e 'while(1){}'");
  blocked("perl -e '1 while 1'");
  blocked("node -e 'for(;;){}'");
  blocked("ruby -e 'loop do end'");
  blocked('while true; do i=$((i+1)); done');
  blocked('while :; do x=$(:); done');
  blocked('while :; do ((i++)); done');
  blocked('while true; do continue; done');
  blocked('echo "$(while :; do :; done)"');
  blocked('{ while :; do :; done; } &');
  blocked("perl -ne 'while(1){}'");
  blocked("node --eval='while(1){}'");
  blocked('while (( 1 )); do :; done');
  blocked('while [[ 1 ]]; do :; done');
});

test('a loop that waits, the same under the wrapper, and text that only names one, pass (#418)', () => {
  allowed('bash tools/run/agent.sh exec timeout 150 sh -c "while :; do :; done"');
  allowed('bash tools/run/agent.sh exec stress-ng --cpu 4');
  allowed('while :; do sleep 1; done');
  allowed('while true; do pgrep -f x || break; sleep 2; done');
  allowed('while read l; do :; done < file');
  allowed('until [ -f ready ]; do sleep 1; done');
  allowed('yes | head -3');
  allowed('cat /dev/zero | head -c 10 > out');
  allowed('dd if=/dev/zero of=/tmp/x bs=1M count=1');
  allowed('git commit -m "no more while :; do :; done loops"');
  allowed('grep -rn "stress-ng" docs');
  allowed('python3 -c "print(1)"');
  allowed('node tools/review/mark.js code --findings 0 --summary "run-guard refuses while true loops"');
  allowed('node tools/pm/hub.js --note "wait awhile 1 minute"');
  allowed('python3 tools/foo.py --pattern "while True"');
  allowed('python3 -c "import sys\nwhile True:\n    l = sys.stdin.readline()\n    if not l: break"');
  allowed("node -e 'const s = \"while(1)\"; console.log(s.length)'");
  allowed('yes 2>/dev/null | head -3');
  allowed('cat /dev/urandom 2>/dev/null | head -c 16 | xxd');
  allowed('dd if=/dev/zero of=/dev/null bs=1M count=10');
  allowed('i=0; while (( i < 10 )); do ((i++)); sleep 1; done');
  allowed('while true; do x=$(date); sleep 1; done');
});
