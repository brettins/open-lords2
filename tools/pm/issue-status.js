// Sets an issue's status labels from pull request events (docs/agents.md *Issue status*).
//   node tools/pm/issue-status.js     run by .github/workflows/issue-status.yml; reads $GITHUB_EVENT_PATH
// It runs from the default branch under pull_request_target: a PR body is only ever parsed.
'use strict';

const { execFileSync } = require('child_process');

const WORKING = 'in progress';
const PLAY = 'needs play check';

// GitHub's closing keywords, plus Refs. A list after one keyword ("Refs #1, #2") counts for
// each number in it; GitHub itself closes only the first of a "Fixes" list.
const KEY = /\b(close[sd]?|fix(?:e[sd])?|resolve[sd]?|refs?|references?)\b:?[ \t]*((?:(?:[\w.-]+\/[\w.-]+)?#\d+(?:[ \t]*(?:,|\band\b)[ \t]*)?)+)/gi;
const NUM = /(?:([\w.-]+\/[\w.-]+))?#(\d+)/g;

function parse(body, repo) {
  const text = String(body || '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/```[\s\S]*?```/g, '')
    .replace(/`[^`\n]*`/g, '');
  const fixes = new Set();
  const refs = new Set();
  for (const [, word, list] of text.matchAll(KEY)) {
    const into = /^ref/i.test(word) ? refs : fixes;
    for (const [, other, n] of list.matchAll(NUM)) {
      if (!other || other.toLowerCase() === String(repo).toLowerCase()) into.add(Number(n));
    }
  }
  for (const n of fixes) refs.delete(n);
  return { fixes, refs };
}

// One pull_request_target event to label steps. `others`: issue numbers that open PRs other
// than this one reference.
function plan(action, merged, { fixes, refs }, others) {
  const all = [...fixes, ...refs].sort((a, b) => a - b);
  if (['opened', 'reopened', 'edited'].includes(action)) {
    return all.map((issue) => ({ issue, op: 'add', label: WORKING }));
  }
  if (action !== 'closed') return [];
  // Unmerged, a label a session set by hand stays: only the workflow's own is taken back.
  const steps = all.filter((n) => !others.has(n)).map((issue) => ({ issue, op: 'remove', label: WORKING, ...(merged ? {} : { bot: true }) }));
  if (merged) for (const issue of [...refs].sort((a, b) => a - b)) steps.push({ issue, op: 'play' });
  return steps;
}

const gh = (args, input) => execFileSync('gh', args, { encoding: 'utf8', input });

function issue(repo, n) {
  try {
    return JSON.parse(gh(['api', `repos/${repo}/issues/${n}`]));
  } catch {
    return null;
  }
}

// null when a person closed it; a commit or a PR otherwise.
function closer(repo, n) {
  const [owner, name] = repo.split('/');
  const q = 'query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){issue(number:$n){timelineItems(itemTypes:CLOSED_EVENT,last:1){nodes{...on ClosedEvent{closer{__typename}}}}}}}';
  const out = JSON.parse(gh(['api', 'graphql', '-f', `query=${q}`, '-f', `o=${owner}`, '-f', `r=${name}`, '-F', `n=${n}`]));
  const node = out.data.repository.issue.timelineItems.nodes[0];
  return node && node.closer ? node.closer.__typename : null;
}

// Who last added `label`: 'Bot' for this workflow, 'User' for a session or the maintainer.
function adder(repo, n, label) {
  const jq = `[.[] | select(.event == "labeled" and .label.name == ${JSON.stringify(label)}) | .actor.type] | last // empty`;
  const pages = gh(['api', '--paginate', `repos/${repo}/issues/${n}/events`, '--jq', jq]).trim().split('\n').filter(Boolean);
  return pages[pages.length - 1] || null;
}

const add = (repo, n, label) => gh(['api', '-X', 'POST', `repos/${repo}/issues/${n}/labels`, '-f', `labels[]=${label}`]);
const reopen = (repo, n) => gh(['api', '-X', 'PATCH', `repos/${repo}/issues/${n}`, '-f', 'state=open']);
function remove(repo, n, label) {
  try {
    gh(['api', '-X', 'DELETE', `repos/${repo}/issues/${n}/labels/${encodeURIComponent(label)}`]);
  } catch {
    // 404: the label was not on it.
  }
}

function apply(repo, step) {
  const it = issue(repo, step.issue);
  if (!it || it.pull_request) return `#${step.issue}: not an issue here, skipped`;
  if (step.op === 'add') {
    if (it.state !== 'open') return `#${step.issue}: closed, not marked ${step.label}`;
    add(repo, step.issue, step.label);
    return `#${step.issue}: + ${step.label}`;
  }
  if (step.op === 'remove') {
    if (step.bot && adder(repo, step.issue, step.label) !== 'Bot') return `#${step.issue}: ${step.label} set by hand, kept`;
    remove(repo, step.issue, step.label);
    return `#${step.issue}: - ${step.label}`;
  }
  // Label first, then the state: a commit's "Closes" that lands after this read is caught by
  // the issues:closed run, which then sees the label.
  const had = it.labels.some((l) => l.name === PLAY);
  add(repo, step.issue, PLAY);
  if (issue(repo, step.issue).state === 'open') return `#${step.issue}: + ${PLAY}`;
  const by = closer(repo, step.issue);
  if (!by) {
    if (!had) remove(repo, step.issue, PLAY);
    return `#${step.issue}: closed by a person, left closed`;
  }
  reopen(repo, step.issue);
  return `#${step.issue}: reopened (closed by a ${by}), + ${PLAY}`;
}

function openRefs(repo, except) {
  const prs = JSON.parse(gh(['pr', 'list', '--repo', repo, '--state', 'open', '--limit', '500', '--json', 'number,body']));
  const out = new Set();
  for (const pr of prs) {
    if (pr.number === except) continue;
    const { fixes, refs } = parse(pr.body, repo);
    for (const n of [...fixes, ...refs]) out.add(n);
  }
  return out;
}

function main() {
  const event = JSON.parse(require('fs').readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8'));
  const repo = process.env.GITHUB_REPOSITORY;
  if (event.issue && !event.pull_request) {
    // issues: closed. Only the maintainer closes a play-check issue; a commit or PR does not.
    const n = event.issue.number;
    if (!event.issue.labels.some((l) => l.name === PLAY)) return;
    const by = closer(repo, n);
    if (by) {
      reopen(repo, n);
      console.log(`#${n}: reopened (closed by a ${by}; it waits for a play check)`);
    }
    return;
  }
  const pr = event.pull_request;
  if (event.action === 'edited' && pr.state !== 'open') return;
  // A stacked PR merged into another branch has not landed: it closes as unmerged.
  const landed = pr.merged && pr.base.ref === event.repository.default_branch;
  const parsed = parse(pr.body, repo);
  const others = event.action === 'closed' ? openRefs(repo, pr.number) : new Set();
  for (const step of plan(event.action, landed, parsed, others)) console.log(apply(repo, step));
}

if (require.main === module) main();

module.exports = { parse, plan, WORKING, PLAY };
