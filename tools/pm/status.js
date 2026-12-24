// Sets an issue's native Status (docs/agents.md *Issue status*).
//   node tools/pm/status.js <issue> <status> [--of <kept issue>] [--needs-decision | --decided] [--no-play-check]
//   node tools/pm/status.js <issue> --needs-decision      the label alone
// status: backlog todo progress review done not-planned duplicate. review also adds the label
// `needs play check`; --no-play-check (a `Could not test` fact fix, #420) leaves it off and takes
// it off an issue that has it. duplicate needs --of. GraphQL setIssueStatus, ids read from the repository.
'use strict';

const { execFileSync } = require('child_process');

const REPO = process.env.GITHUB_REPOSITORY || 'brettins/open-lords2';
const PLAY = 'needs play check';
const DECIDE = 'needs decision';
const NAMES = {
  backlog: 'Backlog', todo: 'Todo', progress: 'In progress', review: 'In review',
  done: 'Done', 'not-planned': 'Not planned', duplicate: 'Duplicate',
};

const gh = (args) => execFileSync('gh', args, { encoding: 'utf8' });
const [OWNER, NAME] = REPO.split('/');

function graphql(query, vars = {}) {
  const args = ['api', 'graphql', '-f', `query=${query}`];
  for (const [k, v] of Object.entries(vars)) args.push(typeof v === 'number' ? '-F' : '-f', `${k}=${v}`);
  return JSON.parse(gh(args)).data;
}

let ids = null;
function statusId(name) {
  if (!ids) {
    const q = 'query($o:String!,$r:String!){repository(owner:$o,name:$r){planningStatuses(first:20){nodes{id name}}}}';
    ids = Object.fromEntries(graphql(q, { o: OWNER, r: NAME }).repository.planningStatuses.nodes.map((s) => [s.name, s.id]));
  }
  if (!ids[name]) throw new Error(`no status "${name}" on ${REPO}`);
  return ids[name];
}

function info(n) {
  const q = 'query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){issueOrPullRequest(number:$n){__typename ...on Issue{id number state status{name} milestone{title} labels(first:50){nodes{name}}}}}}';
  const it = graphql(q, { o: OWNER, r: NAME, n: Number(n) }).repository.issueOrPullRequest;
  if (!it) return null;
  if (it.__typename !== 'Issue') return { pr: true };
  return { id: it.id, number: it.number, state: it.state, status: it.status && it.status.name, milestone: it.milestone && it.milestone.title, labels: it.labels.nodes.map((l) => l.name) };
}

function setStatus(it, name, of) {
  const vars = { i: it.id, s: statusId(name) };
  if (of) vars.d = of.id;
  const m = of
    ? 'mutation($i:ID!,$s:ID!,$d:ID!){setIssueStatus(input:{issueId:$i,statusId:$s,duplicateIssueId:$d}){issue{status{name}}}}'
    : 'mutation($i:ID!,$s:ID!){setIssueStatus(input:{issueId:$i,statusId:$s}){issue{status{name}}}}';
  return graphql(m, vars);
}

const label = (n, add, name) => gh(['issue', 'edit', String(n), '-R', REPO, add ? '--add-label' : '--remove-label', name]);

function parseArgs(argv) {
  const out = { issue: null, status: null, of: null, decide: null, noPlay: false, extra: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--of') out.of = argv[++i];
    else if (a === '--needs-decision') out.decide = true;
    else if (a === '--decided') out.decide = false;
    else if (a === '--no-play-check') out.noPlay = true;
    else if (out.issue === null) out.issue = a;
    else if (out.status === null) out.status = a;
    else out.extra = a;
  }
  const bad = (m) => { throw new Error(`${m}\nusage: node tools/pm/status.js <issue> <${Object.keys(NAMES).join('|')}> [--of <N>] [--needs-decision|--decided] [--no-play-check]`); };
  if (!/^\d+$/.test(out.issue || '')) bad('an issue number comes first');
  if (out.extra !== null) bad(`one status only, not also "${out.extra}"`);
  if (out.status !== null && !NAMES[out.status]) bad(`unknown status "${out.status}"`);
  if (out.status === null && out.decide === null) bad('give a status, a decision flag, or both');
  if ((out.status === 'duplicate') !== (out.of !== null)) bad('duplicate goes with --of <kept issue>, and only it');
  if (out.of !== null && !/^\d+$/.test(out.of)) bad('--of takes an issue number');
  if (out.status === 'todo' && out.decide === true) bad('an issue waiting on a decision is never Todo');
  if (out.noPlay && out.status !== 'review') bad('--no-play-check goes with review, and only it');
  delete out.extra;
  return out;
}

function reviewLabel(labels, noPlay) {
  if (!noPlay) return 'add';
  return labels.includes(PLAY) ? 'remove' : null;
}

function run(argv) {
  const a = parseArgs(argv);
  const it = info(a.issue);
  if (!it || it.pr) throw new Error(`#${a.issue} is not an issue on ${REPO}`);
  const waiting = a.decide === null ? it.labels.includes(DECIDE) : a.decide;
  if (a.status === 'todo' && waiting) throw new Error(`#${a.issue} carries "${DECIDE}": an issue waiting on a decision is never Todo`);
  const of = a.of ? info(a.of) : null;
  if (a.of && (!of || of.pr)) throw new Error(`#${a.of} is not an issue on ${REPO}`);
  const done = [];
  if (a.decide === true) { label(a.issue, true, DECIDE); done.push(`+ ${DECIDE}`); }
  if (a.decide === false && it.labels.includes(DECIDE)) { label(a.issue, false, DECIDE); done.push(`- ${DECIDE}`); }
  if (a.status) {
    if (a.status === 'review') {
      const op = reviewLabel(it.labels, a.noPlay);
      if (op) { label(a.issue, op === 'add', PLAY); done.push(`${op === 'add' ? '+' : '-'} ${PLAY}`); }
      if (it.state !== 'OPEN') { gh(['issue', 'reopen', String(a.issue), '-R', REPO]); done.push('reopened'); }
    }
    setStatus(it, NAMES[a.status], of);
    done.push(`${it.status || 'no status'} -> ${NAMES[a.status]}`);
  }
  return `#${a.issue}: ${done.join(', ')}`;
}

if (require.main === module) {
  try {
    console.log(run(process.argv.slice(2)));
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}

module.exports = { parseArgs, reviewLabel, info, setStatus, NAMES, PLAY, DECIDE, REPO };
