// Sets an issue's native Status from pull request events (docs/agents.md *Issue status*).
//   node tools/pm/issue-status.js     run by .github/workflows/issue-status.yml; reads $GITHUB_EVENT_PATH
// The script is checked out from the default branch: a PR body is only ever parsed.
'use strict';

const { execFileSync } = require('child_process');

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

// One pull_request event to steps. `landed`: merged into the default branch or a release branch. `others`:
// issue numbers that open PRs other than this one name. A Fixes issue that lands is closed by
// GitHub, which sets Done; a Refs issue stays open and In progress until close-out sets In review
// (docs/agents.md *Closing out*, step 5).
function plan(action, landed, { fixes, refs }, others) {
  const all = [...fixes, ...refs].sort((a, b) => a - b);
  if (['opened', 'reopened', 'edited'].includes(action)) return all.map((issue) => ({ issue, op: 'progress' }));
  if (action !== 'closed') return [];
  if (landed) return [...refs].sort((a, b) => a - b).map((issue) => ({ issue, op: 'land' }));
  return all.filter((n) => !others.has(n)).map((issue) => ({ issue, op: 'revert' }));
}

const TRUSTED = ['OWNER', 'MEMBER', 'COLLABORATOR'];

const gh = (args) => execFileSync('gh', args, { encoding: 'utf8' });

// Agents act as this account (docs/agents.md *Before a push*); its closes are not the maintainer's.
const AGENT = 'brettins-ai';

// null when the close stands: the maintainer's, or an agent's Duplicate or Not planned.
// A commit, a PR, or the agents' account closing it as completed, otherwise.
function byWhom(node) {
  if (!node) return null;
  if (node.closer) return node.closer.__typename;
  const agent = node.actor && node.actor.login === AGENT;
  return agent && !['DUPLICATE', 'NOT_PLANNED'].includes(node.stateReason) ? AGENT : null;
}

function closer(repo, n) {
  const [owner, name] = repo.split('/');
  const q = 'query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){issue(number:$n){timelineItems(itemTypes:CLOSED_EVENT,last:1){nodes{...on ClosedEvent{closer{__typename} actor{login} stateReason}}}}}}}';
  const out = JSON.parse(gh(['api', 'graphql', '-f', `query=${q}`, '-f', `o=${owner}`, '-f', `r=${name}`, '-F', `n=${n}`]));
  return byWhom(out.data.repository.issue.timelineItems.nodes[0]);
}

function apply(repo, step) {
  const st = require('./status.js');
  const label = (add, name) => gh(['issue', 'edit', String(step.issue), '-R', repo, add ? '--add-label' : '--remove-label', name]);
  const it = st.info(step.issue);
  const n = `#${step.issue}`;
  if (!it || it.pr) return `${n}: not an issue here, skipped`;
  if (step.op === 'progress') {
    if (it.state !== 'OPEN') return `${n}: closed, left alone`;
    if (it.status === 'In progress') return `${n}: already In progress`;
    st.setStatus(it, 'In progress');
    return `${n}: ${it.status} -> In progress`;
  }
  if (step.op === 'revert') {
    if (it.state !== 'OPEN' || it.status !== 'In progress') return `${n}: ${it.status}, left alone`;
    const back = !it.labels.includes(st.DECIDE) && /^[123] /.test(it.milestone || '') ? 'Todo' : 'Backlog';
    st.setStatus(it, back);
    return `${n}: In progress -> ${back}`;
  }
  if (step.op === 'land') {
    if (it.state === 'OPEN') return `${n}: open, ${it.status}; close-out sets In review`;
    const by = closer(repo, step.issue);
    if (!by) return `${n}: closed by the maintainer, or as duplicate or not planned; left closed`;
    gh(['issue', 'reopen', String(step.issue), '-R', repo]);
    st.setStatus(it, 'In progress');
    return `${n}: reopened (closed by a ${by}), In progress until close-out`;
  }
  // review (issues:closed only). Label first, then read the state: a commit's "Closes" that lands after this read
  // is caught by the issues:closed run, which then sees the label.
  const had = it.labels.includes(st.PLAY);
  label(true, st.PLAY);
  const now = st.info(step.issue);
  if (now.state !== 'OPEN') {
    const by = closer(repo, step.issue);
    if (!by) {
      if (!had) label(false, st.PLAY);
      return `${n}: closed by the maintainer, or as duplicate or not planned; left closed`;
    }
    gh(['issue', 'reopen', String(step.issue), '-R', repo]);
  }
  st.setStatus(now, 'In review');
  return `${n}: ${now.status} -> In review${now.state !== 'OPEN' ? ' (reopened)' : ''}`;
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
    // issues: closed. Only the maintainer closes an issue waiting for a play check.
    if (!event.issue.labels.some((l) => l.name === 'needs play check')) return;
    if (!closer(repo, event.issue.number)) return;
    console.log(apply(repo, { issue: event.issue.number, op: 'review' }));
    return;
  }
  const pr = event.pull_request;
  if (event.action === 'edited' && pr.state !== 'open') return;
  // C419: a fix merged to a release branch has landed; the PR that brings the branch to main names none of its issues.
  const landed = pr.merged && (pr.base.ref === event.repository.default_branch || pr.base.ref.startsWith('release/v'));
  // A PR from an author without write access counts only once merged.
  if (!landed && !TRUSTED.includes(pr.author_association)) return;
  const parsed = parse(pr.body, repo);
  const others = event.action === 'closed' ? openRefs(repo, pr.number) : new Set();
  for (const step of plan(event.action, landed, parsed, others)) console.log(apply(repo, step));
}

if (require.main === module) main();

module.exports = { parse, plan, byWhom };
