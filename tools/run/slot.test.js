'use strict';
// #412: the game queue in tools/run/slot.sh and agent.sh, over stand-in processes.

const { describe, it } = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { once } = require('events');
const { spawn, spawnSync } = require('child_process');

const root = path.resolve(__dirname, '../..');
const where = (c) => spawnSync('sh', ['-c', `command -v ${c}`], { encoding: 'utf8' }).stdout.trim();
const tools = ['bash', 'flock', 'sleep'].every(where);
const gap = (ms) => new Promise((r) => setTimeout(r, ms));
const alive = (c) => c.exitCode === null && c.signalCode === null;
const aged = (file, secs) => { const t = Date.now() / 1000 - secs; fs.utimesSync(file, t, t); };

function fixture(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'slot-'));
  const base = path.join(dir, 'base');
  fs.mkdirSync(base);
  const live = [];
  t.after(() => { live.forEach((c) => c.kill()); fs.rmSync(dir, { recursive: true, force: true }); });
  const env = { ...process.env, LORDS2_AGENT_DIR: base, LORDS2_DIR: dir, L2_NO_LIMIT: '1', L2_SLOT_POLL: '0.1',
    L2_GAME_WAIT: '1', L2_GAME_MAX: '0', L2_SLOT_TTL: '60' };
  delete env.L2_SANDBOX;
  const sandbox = (name) => {
    const s = path.join(base, name);
    fs.mkdirSync(path.join(s, 'run'), { recursive: true });
    fs.writeFileSync(path.join(s, 'worktree'), `/wt/${name}\n`);
    return s;
  };
  const exec = (cmd, args, extra = {}) => new Promise((resolve) => {
    const c = spawn(cmd, args, { cwd: root, env: { ...env, ...extra } });
    let stdout = '', stderr = '';
    c.stdout.on('data', (d) => { stdout += d; });
    c.stderr.on('data', (d) => { stderr += d; });
    c.on('close', (status) => resolve({ status, stdout, stderr }));
  });
  return {
    dir, base, env, sandbox, exec, live,
    as: (name, code, extra) => exec('bash', ['-c', `source tools/run/agent.sh; state=${sandbox(name)}; ${code}`], extra),
    // A stand-in game of sandbox `owner` (null: one with no marker, as the maintainer's); `kind` is its pid file's name (null: no pid file).
    game: async (owner, { cmd = 'sleep', kind = 'game' } = {}) => {
      const e = { ...env };
      if (owner) e.L2_SANDBOX = sandbox(owner);
      const c = spawn(cmd, ['600'], { env: e, stdio: 'ignore' });
      await once(c, 'spawn');
      live.push(c);
      if (owner && kind) fs.writeFileSync(path.join(base, owner, 'run', `${kind}.pid`), `${c.pid}\n`);
      return c;
    },
    ended: (c) => alive(c) ? Promise.race([once(c, 'exit'),
      new Promise((_, no) => setTimeout(() => no(new Error('still running after 5 s')), 5000).unref())]) : Promise.resolve(),
  };
}

const suite = tools && process.platform === 'linux' ? describe : describe.skip;

suite('game queue', { concurrency: true }, () => {
  // [I] red without the claim file written in slot_step, or with slot_release not removing it.
  it('a claim holds the slot against others until its start releases it', async (t) => {
    const fx = fixture(t);
    assert.strictEqual((await fx.as('a', 'slot_take')).status, 0);
    const b = await fx.as('b', 'slot_take');
    assert.strictEqual(b.status, 75);
    assert.match(b.stderr, /\/wt\/a has the game/);
    const other = fixture(t);
    assert.strictEqual((await other.as('a', 'slot_take; slot_release')).status, 0);
    assert.strictEqual((await other.as('b', 'slot_take')).status, 0);
  });

  // [I] red without the `[ ... -ge "$claim_ttl" ]` expiry in slot_scan.
  it('a claim from a start that died lapses after 30 seconds', async (t) => {
    const fx = fixture(t);
    await fx.as('a', 'slot_take');
    aged(path.join(fx.base, 'claims', fs.readdirSync(path.join(fx.base, 'claims'))[0]), 31);
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  it("another session's game makes a call wait, and its end lets the next in", async (t) => {
    const fx = fixture(t);
    const g = await fx.game('a');
    const b = await fx.as('b', 'slot_take');
    assert.strictEqual(b.status, 75);
    assert.match(b.stderr, /\/wt\/a has the game.*0 ahead/);
    g.kill();
    await fx.ended(g);
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  // [I] red without the `slot_mine` pass at the top of slot_step.
  it("a session's second game does not wait while another session is queued", async (t) => {
    const fx = fixture(t);
    await fx.game('a');
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 75);
    assert.strictEqual((await fx.as('a', 'slot_take')).status, 0);
  });

  it('a process with no pid file, one without that sandbox\'s marker, and a pid file older than its process (a reused pid), hold nothing', async (t) => {
    const fx = fixture(t);
    await fx.game(null);
    await fx.game('a', { kind: null });
    const other = await fx.game(null);
    fs.writeFileSync(path.join(fx.sandbox('c'), 'run', 'game.pid'), `${other.pid}\n`);
    await fx.game('d');
    aged(path.join(fx.base, 'd', 'run', 'game.pid'), 3600);
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  // [I] red without the xvfb.pid exception in slot_scan.
  it("a sandbox's shared display is not a game", async (t) => {
    const fx = fixture(t);
    await fx.game('a', { kind: 'xvfb' });
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  // [V] red without the `ahead` clause of slot_step's grant (ablated in review, #412).
  it('an earlier ask goes first, a repeat call keeps its ask, and a ticket nobody renews is dropped', async (t) => {
    const fx = fixture(t);
    const ticket = path.join(fx.base, 'queue', 'x-1');
    fs.mkdirSync(path.dirname(ticket));
    fs.writeFileSync(ticket, '1\n');
    const b = await fx.as('b', 'slot_take');
    assert.strictEqual(b.status, 75);
    assert.match(b.stderr, /free; 1 ahead of you/);
    const asked = fs.readFileSync(path.join(fx.base, 'queue', 'b'), 'utf8');
    await fx.as('b', 'slot_take');
    assert.strictEqual(fs.readFileSync(path.join(fx.base, 'queue', 'b'), 'utf8'), asked, 'a second call keeps the first ask');
    aged(ticket, 120);
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  // [I] red without the age test or the `ahead = 0` test in slot_step, or the `end` in slot_reclaim.
  it('the head of the queue ends only the holder\'s games, once they are over the limit', async (t) => {
    const fx = fixture(t);
    const a = await fx.game('a');
    const maintainer = await fx.game(null);
    const wait = (extra) => fx.as('b', 'slot_take', { L2_GAME_WAIT: '1', L2_GAME_MAX: '1', ...extra });
    assert.strictEqual((await wait({ L2_GAME_MAX: '1000' })).status, 75);
    await gap(1100);
    const ticket = path.join(fx.base, 'queue', 'x-1');
    fs.writeFileSync(ticket, '1\n');
    assert.strictEqual((await wait()).status, 75);
    assert.ok(alive(a), 'a ticket ahead of b: b is not the head');
    fs.rmSync(ticket);
    const c = await fx.game('c');
    assert.strictEqual((await wait()).status, 75);
    await fx.ended(a);
    assert.ok(alive(c) && alive(maintainer), 'c is young, the maintainer has no pid file');
    assert.match(fs.readFileSync(path.join(fx.sandbox('a'), 'run', 'game.log'), 'utf8'), /ended .* by the game queue/);
  });

  // [I] red without the `run-*` branch of slot_reclaim, which sweeps the display and its command.
  it("a session's `run` display holds the slot like a game, and is ended the same way", async (t) => {
    const fx = fixture(t);
    const display = await fx.game('a', { kind: 'run-123' });
    const command = spawn('sleep', ['600'], { env: { ...fx.env, L2_SANDBOX: fx.sandbox('a'), L2_RUN: 'run-123' }, stdio: 'ignore' });
    await once(command, 'spawn');
    fx.live.push(command);
    const b = await fx.as('b', 'slot_take');
    assert.strictEqual(b.status, 75);
    assert.match(b.stderr, /\/wt\/a has the game/);
    await gap(1100);
    assert.strictEqual((await fx.as('b', 'slot_take', { L2_GAME_MAX: '1', L2_GAME_WAIT: '5' })).status, 0);
    await Promise.all([fx.ended(display), fx.ended(command)]);
    assert.ok(!fs.existsSync(path.join(fx.base, 'a', 'run', 'run-123.pid')));
  });

  it('the maintainer\'s switch file lifts the queue', async (t) => {
    const fx = fixture(t);
    await fx.game('a');
    fs.writeFileSync(path.join(fx.base, 'slot.off'), '');
    assert.strictEqual((await fx.as('b', 'slot_take')).status, 0);
  });

  // [I] red without the `born` comparison in slot_take: an orphaned waiter would go on to start a game.
  it('a waiting call ends, and leaves the queue, when the session that made it has', async (t) => {
    const fx = fixture(t);
    await fx.game('a');
    const claude = path.join(fx.dir, 'claude');
    fs.copyFileSync(where('bash'), claude);
    const out = path.join(fx.dir, 'waiter.out');
    const code = `( source tools/run/agent.sh; state=${fx.sandbox('b')}; slot_take ) >${out} 2>&1 & wait`;
    const session = spawn(claude, ['-c', code], { cwd: root, env: { ...fx.env, L2_GAME_WAIT: '30' }, stdio: 'ignore' });
    await once(session, 'spawn');
    await gap(1000);
    assert.ok(fs.existsSync(path.join(fx.base, 'queue', 'b')));
    session.kill('SIGKILL');
    await gap(1500);
    assert.match(fs.readFileSync(out, 'utf8'), /session that asked for a game has ended/);
    assert.ok(!fs.existsSync(path.join(fx.base, 'queue', 'b')));
  });

  it('start and run wait for their turn through agent.sh itself, and status names the holder', async (t) => {
    const fx = fixture(t);
    await fx.game('a');
    const agent = (...args) => fx.exec('bash', ['tools/run/agent.sh', ...args]);
    const [start, run, status] = await Promise.all([agent('start', '--no-build'), agent('run', 'true'), agent('status')]);
    for (const r of [start, run]) {
      assert.strictEqual(r.status, 75);
      assert.match(r.stderr, /\/wt\/a has the game/);
    }
    assert.match(status.stdout, /slot: +\/wt\/a has the game/);
    assert.strictEqual(spawnSync('find', [fx.base, '-name', 'xvfb.*']).stdout.length, 0);
  });
});
