#!/usr/bin/env node
// Measures the test suite: build time per unit, run time per binary and per test,
// what skips without the install, what sleeps or binds, and CI's durations (#231).
//
//   node tools/tests/measure.js build [--cold] [--jobs N]
//   node tools/tests/measure.js run [--install] [--repeat N] [--shuffle] [--threads N] [--only <substr>]
//   node tools/tests/measure.js scan
//   node tools/tests/measure.js ci [--limit N]
//
// Needs CARGO_TARGET_DIR set to a folder of this worktree's own. Results go to
// $CARGO_TARGET_DIR/measure/*.json; every command prints a table.
'use strict';
const { spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.resolve(__dirname, '..', '..');
const HALF = Math.max(1, Math.floor(os.cpus().length / 2));
const args = process.argv.slice(2);
const cmd = args[0];
const flag = (name) => args.includes(name);
const opt = (name, dflt) => (args.includes(name) ? args[args.indexOf(name) + 1] : dflt);

function targetDir() {
  const t = process.env.CARGO_TARGET_DIR;
  if (!t) {
    console.error('measure: set CARGO_TARGET_DIR to a folder of this worktree\'s own');
    process.exit(2);
  }
  return path.resolve(ROOT, t);
}
function outFile(name) {
  const dir = path.join(targetDir(), 'measure');
  fs.mkdirSync(dir, { recursive: true });
  return path.join(dir, name);
}
function save(name, data) {
  fs.writeFileSync(outFile(name), JSON.stringify(data, null, 1));
  console.log(`\nwrote ${outFile(name)}`);
}
function table(rows, cols) {
  const w = cols.map((c) => Math.max(c.length, ...rows.map((r) => String(r[c] ?? '').length)));
  const line = (cells) => cells.map((c, i) => String(c ?? '').padEnd(w[i])).join('  ');
  console.log(line(cols));
  for (const r of rows) console.log(line(cols.map((c) => r[c])));
}
const secs = (ms) => (ms / 1000).toFixed(1);

function niced(bin, argv, o = {}) {
  const t0 = Date.now();
  const r = spawnSync('nice', ['-n', '19', bin, ...argv], {
    cwd: o.cwd || ROOT, env: o.env || process.env, encoding: 'utf8', maxBuffer: 1 << 30,
  });
  return { ms: Date.now() - t0, status: r.status, stdout: r.stdout || '', stderr: r.stderr || '' };
}

function binaries(extra = [], env = process.env) {
  const r = niced('cargo', ['test', '--workspace', '--no-run', '--message-format=json', ...extra], { env });
  if (r.status !== 0) {
    console.error(r.stderr.slice(-4000));
    process.exit(1);
  }
  const bins = [];
  for (const line of r.stdout.split('\n')) {
    if (!line.startsWith('{')) continue;
    const m = JSON.parse(line);
    if (m.reason !== 'compiler-artifact' || !m.executable || !m.profile.test) continue;
    const crate = m.package_id.replace(/^.*[/#]([\w-]+)[@#].*$/, '$1');
    bins.push({
      crate, target: m.target.name, kind: m.target.kind[0], exe: m.executable,
      manifestDir: path.dirname(m.manifest_path), bytes: fs.statSync(m.executable).size,
    });
  }
  return { ms: r.ms, bins };
}

function build() {
  const jobs = opt('--jobs', String(HALF));
  const env = { ...process.env, CARGO_TARGET_DIR: targetDir() };
  if (flag('--cold')) {
    env.RUSTC_WRAPPER = '';
    for (const d of ['debug', 'cargo-timings']) fs.rmSync(path.join(targetDir(), d), { recursive: true, force: true });
  }
  const { ms, bins } = binaries(['--timings', '-j', jobs], env);
  const html = path.join(targetDir(), 'cargo-timings', 'cargo-timing.html');
  let units = [];
  if (fs.existsSync(html)) {
    const m = fs.readFileSync(html, 'utf8').match(/const UNIT_DATA = (\[[\s\S]*?\]);\n/);
    if (m) units = JSON.parse(m[1]);
  }
  const ours = units.filter((u) => u.name.startsWith('l2-'));
  const byCrate = {};
  for (const u of ours) byCrate[u.name] = (byCrate[u.name] || 0) + u.duration;
  const deps = units.filter((u) => !u.name.startsWith('l2-')).reduce((a, u) => a + u.duration, 0);
  console.log(`build wall ${secs(ms)} s, ${jobs} jobs, ${flag('--cold') ? 'cold, no sccache' : 'as found'}; ${bins.length} test binaries`);
  console.log(`unit seconds (sum over units, not wall): dependencies ${deps.toFixed(0)}`);
  table(Object.entries(byCrate).sort((a, b) => b[1] - a[1])
    .map(([crate, s]) => ({ crate, 'unit s': s.toFixed(1), units: ours.filter((u) => u.name === crate).length })),
  ['crate', 'unit s', 'units']);
  console.log('\nslowest units');
  table(ours.sort((a, b) => b.duration - a.duration).slice(0, 15)
    .map((u) => ({ unit: `${u.name} ${u.target}`.trim(), s: u.duration.toFixed(1) })), ['unit', 's']);
  save(`build${flag('--cold') ? '-cold' : ''}.json`, { wallMs: ms, jobs, units, bins });
}

function testEnv(install, sandbox) {
  const env = { ...process.env, RUSTC_BOOTSTRAP: '1' };
  for (const k of ['LORDS2_DIR', 'LORDS2_DOS_DIR', 'LORDS2_FIXTURES']) if (!install) env[k] = path.join(sandbox, 'absent');
  for (const d of ['home', 'tmp']) fs.mkdirSync(path.join(sandbox, d), { recursive: true });
  env.HOME = path.join(sandbox, 'home');
  env.XDG_DATA_HOME = path.join(sandbox, 'home', '.local', 'share');
  env.XDG_CONFIG_HOME = path.join(sandbox, 'home', '.config');
  env.TMPDIR = path.join(sandbox, 'tmp');
  return env;
}
function listing(dir) {
  const out = [];
  const walk = (d) => {
    for (const e of fs.existsSync(d) ? fs.readdirSync(d, { withFileTypes: true }) : []) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p); else out.push(p);
    }
  };
  walk(dir);
  return out;
}

function runOne(bin, env, threads, shuffle) {
  const argv = ['--format', 'json', '-Z', 'unstable-options', '--report-time', '--show-output', '--test-threads', threads];
  if (shuffle) argv.push('--shuffle');
  const r = niced(bin.exe, argv, { cwd: bin.manifestDir, env: { ...env, CARGO_MANIFEST_DIR: bin.manifestDir } });
  const tests = {};
  for (const line of r.stdout.split('\n')) {
    if (!line.startsWith('{')) continue;
    let e;
    try { e = JSON.parse(line); } catch { continue; }
    if (e.type !== 'test') continue;
    if (e.event === 'started') { tests[e.name] = { event: 'crashed', s: 0, skip: false }; continue; }
    tests[e.name] = {
      event: e.event, s: e.exec_time || 0,
      skip: /^\s*SKIP |\bskip(ping|ped)\b/mi.test(e.stdout || ''), out: e.event === 'failed' ? (e.stdout || '').slice(-600) : undefined,
    };
  }
  return { ms: r.ms, status: r.status, tests, crashed: r.status !== 0 && !Object.values(tests).some((t) => t.event === 'failed') };
}

function run() {
  const install = flag('--install');
  if (install && !process.env.LORDS2_DIR) {
    console.error('measure: --install needs LORDS2_DIR, LORDS2_DOS_DIR and LORDS2_FIXTURES in the environment');
    process.exit(2);
  }
  const repeat = Math.max(1, Number(opt('--repeat', '1')) || 1);
  const threads = opt('--threads', String(HALF));
  const only = opt('--only', '');
  const sandbox = path.join(targetDir(), 'measure', 'sandbox');
  fs.rmSync(sandbox, { recursive: true, force: true });
  const env = testEnv(install, sandbox);
  const bins = binaries().bins.filter((b) => `${b.crate}/${b.target}`.includes(only));
  const dirty0 = niced('git', ['status', '--porcelain']).stdout;
  const rows = [];
  for (const bin of bins) {
    const runs = [];
    for (let i = 0; i < repeat; i++) runs.push(runOne(bin, env, threads, flag('--shuffle')));
    const names = Object.keys(runs[0].tests);
    const count = (f) => names.filter((n) => f(runs[0].tests[n])).length;
    const unstable = names.filter((n) => new Set(runs.map((r) => (r.tests[n] || {}).event)).size > 1);
    rows.push({
      crate: bin.crate, target: bin.target, kind: bin.kind,
      tests: names.length, skipped: count((t) => t.skip), ignored: count((t) => t.event === 'ignored'),
      failed: [...new Set(runs.flatMap((r) => Object.keys(r.tests).filter((n) => r.tests[n].event === 'failed')))],
      unstable, wallMs: runs.map((r) => r.ms), status: runs.map((r) => r.status), crashed: runs.some((r) => r.crashed),
      perTest: names.map((n) => ({ name: n, s: runs.map((r) => (r.tests[n] || {}).s || 0), skip: runs[0].tests[n].skip, out: runs.map((r) => (r.tests[n] || {}).out).find(Boolean) })),
    });
    process.stderr.write(`${bin.crate}/${bin.target} ${names.length} tests ${runs.map((r) => secs(r.ms)).join(' ')} s\n`);
  }
  const med = (a) => [...a].sort((x, y) => x - y)[Math.ceil(a.length / 2) - 1];
  const sum = (f) => rows.reduce((a, r) => a + f(r), 0);
  console.log(`\n${install ? 'with the install' : 'no install (what CI sees)'}; ${threads} threads; ${repeat} run(s); binaries one at a time`);
  const crates = [...new Set(rows.map((r) => r.crate))];
  table(crates.map((c) => {
    const rs = rows.filter((r) => r.crate === c);
    const s = (f) => rs.reduce((a, r) => a + f(r), 0);
    return { crate: c, binaries: rs.length, tests: s((r) => r.tests), skipped: s((r) => r.skipped), ignored: s((r) => r.ignored), failed: s((r) => r.failed.length), 'run s': secs(s((r) => med(r.wallMs))) };
  }).concat([{ crate: 'TOTAL', binaries: rows.length, tests: sum((r) => r.tests), skipped: sum((r) => r.skipped), ignored: sum((r) => r.ignored), failed: sum((r) => r.failed.length), 'run s': secs(sum((r) => med(r.wallMs))) }]),
  ['crate', 'binaries', 'tests', 'skipped', 'ignored', 'failed', 'run s']);
  console.log('\nslowest binaries');
  table([...rows].sort((a, b) => med(b.wallMs) - med(a.wallMs)).slice(0, 15)
    .map((r) => ({ binary: `${r.crate}/${r.target}`, tests: r.tests, s: secs(med(r.wallMs)) })), ['binary', 'tests', 's']);
  console.log('\nslowest tests');
  table(rows.flatMap((r) => r.perTest.map((t) => ({ test: `${r.crate}/${r.target} ${t.name}`, s: med(t.s) })))
    .sort((a, b) => b.s - a.s).slice(0, 25).map((t) => ({ test: t.test, s: t.s.toFixed(2) })), ['test', 's']);
  for (const r of rows) {
    if (r.crashed) console.log(`CRASHED ${r.crate}/${r.target} exit ${r.status.join(' ')}`);
    for (const n of r.failed) console.log(`FAILED ${r.crate}/${r.target} ${n}`);
    for (const n of r.unstable) console.log(`UNSTABLE ${r.crate}/${r.target} ${n}`);
  }
  const wrote = listing(path.join(sandbox, 'home'));
  const dirty1 = niced('git', ['status', '--porcelain']).stdout;
  console.log(`\nfiles left in the sandbox home: ${wrote.length}`);
  for (const f of wrote.slice(0, 20)) console.log(`  ${path.relative(sandbox, f)}`);
  console.log(`files left in the sandbox tmp: ${listing(path.join(sandbox, 'tmp')).length}`);
  if (dirty0 !== dirty1) console.log(`the working tree changed during the run:\n${dirty1}`);
  const tag = `${install ? 'install' : 'noinstall'}${flag('--shuffle') ? '-shuffle' : ''}${threads === '1' ? '-serial' : ''}${only ? '-only' : ''}`;
  save(`run-${tag}.json`, { install, threads, repeat, rows, wroteHome: wrote.map((f) => path.relative(sandbox, f)), treeChanged: dirty0 !== dirty1 });
}

const NEEDLES = {
  sleep: /thread::sleep|tokio::time::sleep/,
  socket: /(TcpListener|UdpSocket|TcpStream)::(bind|connect)/,
  spawn: /Command::new/,
  clock: /Instant::now|SystemTime::now/,
  timeout: /recv_timeout|set_read_timeout|wait_timeout/,
};
function scan() {
  const rows = [];
  for (const f of listing(path.join(ROOT, 'crates')).filter((p) => p.endsWith('.rs'))) {
    const rel = path.relative(ROOT, f);
    const isTest = /\/tests\/|tests?\.rs$|_tests\//.test(rel);
    const lines = fs.readFileSync(f, 'utf8').split('\n');
    const row = { file: rel, test: isTest ? 'test' : 'src' };
    let any = false;
    for (const [k, re] of Object.entries(NEEDLES)) {
      row[k] = lines.filter((l) => re.test(l) && !/^\s*\/\//.test(l)).length || '';
      any = any || row[k] !== '';
    }
    if (any) rows.push(row);
  }
  rows.sort((a, b) => a.test.localeCompare(b.test) || a.file.localeCompare(b.file));
  table(rows, ['file', 'test', ...Object.keys(NEEDLES)]);
  save('scan.json', rows);
}

function ci() {
  const limit = opt('--limit', '40');
  const gh = (a) => JSON.parse(spawnSync('gh', a, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 }).stdout || 'null');
  const runs = gh(['run', 'list', '--workflow', 'CI', '--limit', limit, '--json', 'databaseId,conclusion,event,headBranch,createdAt']) || [];
  const jobs = [];
  for (const r of runs) {
    const v = gh(['run', 'view', String(r.databaseId), '--json', 'jobs']);
    for (const j of (v && v.jobs) || []) {
      if (j.status !== 'completed' || !j.startedAt || !j.completedAt || j.conclusion === 'skipped' || j.conclusion === 'cancelled') continue;
      const dur = (a, b) => (new Date(b) - new Date(a)) / 1000;
      jobs.push({
        run: r.databaseId, event: r.event, job: j.name, conclusion: j.conclusion, s: dur(j.startedAt, j.completedAt),
        steps: (j.steps || []).filter((s) => s.status === 'completed' && s.startedAt && s.completedAt && s.conclusion !== 'skipped').map((s) => ({ name: s.name, s: dur(s.startedAt, s.completedAt) })),
      });
    }
  }
  const q = (a, p) => [...a].sort((x, y) => x - y)[Math.max(0, Math.ceil(a.length * p) - 1)];
  const names = [...new Set(jobs.map((j) => j.job))];
  table(names.map((n) => {
    const js = jobs.filter((j) => j.job === n);
    const d = js.map((j) => j.s);
    return { job: n, runs: js.length, failed: js.filter((j) => j.conclusion === 'failure').length, 'median s': q(d, 0.5).toFixed(0), 'p90 s': q(d, 0.9).toFixed(0), 'max s': Math.max(...d).toFixed(0) };
  }), ['job', 'runs', 'failed', 'median s', 'p90 s', 'max s']);
  for (const n of names.filter((x) => x.startsWith('test'))) {
    console.log(`\n${n}: median seconds per step`);
    const steps = {};
    for (const j of jobs.filter((x) => x.job === n)) for (const s of j.steps) (steps[s.name] = steps[s.name] || []).push(s.s);
    table(Object.entries(steps).map(([name, d]) => ({ step: name, n: d.length, 'median s': q(d, 0.5).toFixed(0), 'p90 s': q(d, 0.9).toFixed(0) })).filter((s) => Number(s['p90 s']) >= 2), ['step', 'n', 'median s', 'p90 s']);
  }
  save('ci.json', { runs, jobs });
}

const commands = { build, run, scan, ci };
if (!commands[cmd]) {
  console.error('usage: node tools/tests/measure.js build|run|scan|ci   (see the head of this file)');
  process.exit(2);
}
commands[cmd]();
