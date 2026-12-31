'use strict';
// tools/run/retire.sh over a scratch repository, a stand-in `gh` and a stand-in process.

const { describe, it } = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { once } = require('events');
const { spawn, spawnSync } = require('child_process');

const root = path.resolve(__dirname, '../..');

function fixture(t, { merged = true } = {}) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'retire-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const at = (...p) => path.join(dir, ...p);
  const env = { ...process.env, PATH: `${at('bin')}:${process.env.PATH}`, LORDS2_AGENT_DIR: at('agents'), L2_NO_LIMIT: '1',
    GIT_CONFIG_GLOBAL: at('gitconfig'), GIT_CONFIG_NOSYSTEM: '1' };
  delete env.L2_SANDBOX;
  const sh = (cwd, cmd) => spawnSync('bash', ['-c', cmd], { cwd, env, encoding: 'utf8' });
  const ok = (cwd, cmd) => { const r = sh(cwd, cmd); assert.strictEqual(r.status, 0, `${cmd}\n${r.stderr}`); return r.stdout.trim(); };
  for (const d of ['bin', 'agents', 'home/tools/run']) fs.mkdirSync(at(d), { recursive: true });
  fs.writeFileSync(at('gitconfig'), '[user]\nname = t\nemail = t@example.com\n[init]\ndefaultBranch = main\n');
  fs.writeFileSync(at('bin/gh'), `#!/bin/sh\n${merged ? 'echo topic' : 'true'}\n`, { mode: 0o755 });
  for (const f of ['agent.sh', 'limits.sh', 'watch.sh', 'slot.sh', 'retire.sh']) fs.copyFileSync(path.join(root, 'tools/run', f), at('home/tools/run', f));
  fs.copyFileSync(path.join(root, 'tools/paths.js'), at('home/tools/paths.js'));
  ok(dir, 'git init -q --bare origin.git');
  ok(at('home'), 'git init -q; echo build > .gitignore; git add .; git commit -qm base; git remote add origin ../origin.git; git push -q origin main');
  ok(at('home'), 'git worktree add -q -b topic ../wt; git worktree add -q -b other ../other');
  ok(at('wt'), 'echo 1 > a; git add a; git commit -qm one; echo 2 > a; git commit -qam two; git push -q origin HEAD:refs/pull/7/head; touch build');
  ok(at('home'), 'git merge -q --squash topic; git commit -qm squashed; git push -q origin main');
  const sandbox = (wt) => {
    const s = path.dirname(ok(at(wt), 'bash tools/run/agent.sh target'));
    fs.mkdirSync(path.join(s, 'target'), { recursive: true });
    return s;
  };
  return { at, env, sh, ok, sandbox, retire: (wt) => sh(at(wt), 'bash tools/run/retire.sh 7'),
    branches: () => ok(at('home'), "git for-each-ref --format='%(refname:short)' refs/heads").split('\n') };
}

const suite = process.platform === 'linux' ? describe : describe.skip;

suite('retire.sh', () => {
  it('removes a squash-merged worktree, its sandbox, its branch and its processes, and no other', async (t) => {
    const f = fixture(t);
    const mine = f.sandbox('wt'), theirs = f.sandbox('other');
    const run = (s) => { const c = spawn('sleep', ['60'], { env: { ...f.env, L2_SANDBOX: s }, stdio: 'ignore' }); t.after(() => c.kill()); return c; };
    const game = run(mine), kept = run(theirs);
    await Promise.all([once(game, 'spawn'), once(kept, 'spawn')]);
    const gone = once(game, 'exit');
    const r = f.retire('wt');
    assert.strictEqual(r.status, 0, r.stderr);
    await gone;
    assert.strictEqual(kept.exitCode ?? kept.signalCode, null);
    assert.deepStrictEqual([f.at('wt'), mine, f.at('other'), theirs].map((p) => fs.existsSync(p)), [false, false, true, true]);
    assert.deepStrictEqual(f.branches(), ['main', 'other']);
  });

  // Ablation: each case names the refusal in retire.sh whose line it needs, by its message.
  const refuses = (name, setup, why, opts) => it(`refuses ${name}`, (t) => {
    const f = fixture(t, opts);
    const s = f.sandbox('wt');
    if (setup) f.ok(f.at('wt'), setup);
    const r = f.retire('wt');
    assert.strictEqual(r.status, 2, r.stdout);
    assert.match(r.stderr, why);
    assert.ok(fs.existsSync(f.at('wt')) && fs.existsSync(s) && f.branches().includes('topic'));
  });
  refuses('a pull request that is not merged', '', /not merged/, { merged: false });
  refuses('an edited file', 'echo 3 > a', /uncommitted/);
  refuses('an untracked file', 'touch new', /uncommitted/);
  refuses('a commit made after the last push', 'echo 3 > a; git commit -qam three', /three/);
  refuses('a stash of this branch', 'echo 3 > a; git stash -q', /stashed work/);
  refuses('a named stash of this branch', 'echo 3 > a; git stash push -q -m later', /stashed work/);
  refuses('a worktree on another branch', 'git switch -q -c topic-2', /on topic-2/);

  refuses('a locked worktree', 'git worktree lock ../wt', /locked/);
  refuses('a worktree with another inside it', 'git worktree add -q -b inner build2/inner; echo build2 >> $(git rev-parse --git-common-dir)/info/exclude', /inside this one/);

  // Ablation: the --show-toplevel line.
  it('refuses to run from a worktree other than its own', (t) => {
    const f = fixture(t);
    const r = f.sh(f.at('other'), 'bash ../wt/tools/run/retire.sh 7');
    assert.strictEqual(r.status, 2);
    assert.match(r.stderr, /run it from inside/);
    assert.ok(fs.existsSync(f.at('wt')));
  });

  // Ablation: the `merged "refs/heads/$ref"` guard before `git branch -D`.
  it('leaves a branch that has an unmerged commit and no worktree', (t) => {
    const f = fixture(t);
    f.ok(f.at('wt'), 'echo 3 > a; git commit -qam three; git checkout -q --detach HEAD~1');
    const r = f.retire('wt');
    assert.strictEqual(r.status, 1);
    assert.match(r.stderr, /not merged/);
    assert.ok(f.branches().includes('topic'));
  });

  it("ignores another branch's stash", (t) => {
    const f = fixture(t);
    f.ok(f.at('other'), 'echo 3 > .gitignore; git stash -q');
    assert.strictEqual(f.retire('wt').status, 0);
  });

  it('removes a detached close-out worktree, and leaves the branch its own worktree holds', (t) => {
    const f = fixture(t);
    f.ok(f.at('home'), 'git worktree add -q --detach ../check main');
    const r = f.retire('check');
    assert.strictEqual(r.status, 0, r.stderr);
    assert.match(r.stdout, /branch topic is left/);
    assert.deepStrictEqual([fs.existsSync(f.at('check')), fs.existsSync(f.at('wt'))], [false, true]);
    assert.strictEqual(f.retire('wt').status, 0);
  });

  it('keeps the main checkout: on the branch it goes back to main, off it nothing is touched', (t) => {
    const f = fixture(t);
    const s = f.sandbox('home');
    assert.strictEqual(f.retire('home').status, 2);
    assert.ok(fs.existsSync(s));
    f.ok(f.at('home'), 'git worktree remove ../wt; git switch -q topic; git worktree add -q ../onmain main');
    assert.match(f.retire('home').stderr, /main is checked out/);
    f.ok(f.at('home'), 'git worktree remove ../onmain');
    assert.strictEqual(f.retire('home').status, 0);
    assert.strictEqual(f.ok(f.at('home'), 'git branch --show-current'), 'main');
    assert.deepStrictEqual([fs.existsSync(s), f.branches()], [false, ['main', 'other']]);
  });
});
