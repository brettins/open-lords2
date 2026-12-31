'use strict';
// tools/run/candidate.sh over a scratch repository. Ablation: each `skip` line, the crate
// version line, `sort -n`, the branch name line, and both checks under `final`.

const { it } = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const script = path.join(__dirname, 'candidate.sh');

function fixture(t, { version = '0.4.2', notes = true } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'candidate-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const env = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' };
  const run = (cmd, ...args) => spawnSync(cmd, args, { cwd: dir, env, encoding: 'utf8' });
  const git = (...a) => { const r = run('git', ...a); assert.strictEqual(r.status, 0, r.stderr); };
  const write = (f, s) => { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.writeFileSync(path.join(dir, f), s); };
  write('crates/l2-game/Cargo.toml', `[package]\nname = "l2-game"\nversion = "${version}"\n`);
  if (notes) write('docs/releases/v0.4.2.md', 'notes\n');
  git('init', '-q'); git('add', '.'); git('commit', '-qm', 'one');
  return {
    tag: (...names) => names.forEach((n) => git('tag', n)),
    commit: () => git('commit', '-q', '--allow-empty', '-m', 'fix'),
    due: (branch = 'release/v0.4.2', ...final) => { const r = run('bash', script, branch, ...final); return [r.status, r.stdout.trim()]; },
  };
}

it('the first candidate is rc.1, whatever other versions have', (t) => {
  const f = fixture(t);
  f.tag('v0.4.1', 'v0.4.1-rc.7', 'nightly');
  assert.deepStrictEqual(f.due(), [0, 'v0.4.2-rc.1']);
});

it('a fix gets the next number, counted past nine', (t) => {
  const f = fixture(t);
  f.tag('v0.4.2-rc.9', 'v0.4.2-rc.10');
  assert.deepStrictEqual(f.due(), [0, ''], 'the same commit twice');
  f.commit();
  assert.deepStrictEqual(f.due(), [0, 'v0.4.2-rc.11']);
});

it('no candidate before the notes or after the release', (t) => {
  assert.deepStrictEqual(fixture(t, { notes: false }).due(), [0, '']);
  const f = fixture(t);
  f.tag('v0.4.2');
  f.commit();
  assert.deepStrictEqual(f.due(), [0, '']);
});

it('a wrong crate version or branch name fails', (t) => {
  assert.deepStrictEqual(fixture(t, { version: '0.4.1' }).due(), [1, '']);
  assert.deepStrictEqual(fixture(t).due('release/0.4.2'), [1, '']);
  assert.deepStrictEqual(fixture(t).due('main'), [1, '']);
});

it('the release is the last candidate, once', (t) => {
  const f = fixture(t);
  const final = () => f.due('release/v0.4.2', 'final');
  assert.deepStrictEqual(final(), [1, ''], 'no candidate');
  f.tag('v0.4.2-rc.1');
  assert.deepStrictEqual(final(), [0, 'v0.4.2']);
  f.commit();
  assert.deepStrictEqual(final(), [1, ''], 'a fix after the candidate');
  f.tag('v0.4.2-rc.2');
  assert.deepStrictEqual(final(), [0, 'v0.4.2']);
  f.tag('v0.4.2');
  assert.deepStrictEqual(final(), [1, ''], 'already released');
});
