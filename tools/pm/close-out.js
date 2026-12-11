// Lists merged PRs that have not been closed out (docs/agents.md "Closing out").
//   node tools/pm/close-out.js [--since YYYY-MM-DD] [--all]
// --since defaults to 14 days back; --all prints the settled rows too. Exits 1 while any is pending.
const { execFileSync } = require('child_process');

const REPO = 'brettins/open-lords2';
const NOTE = /^\**Ready for QA\b/;
const SKIP = /^\**No QA needed(:| for [^:\n]+:)/i;

const gh = (...args) => JSON.parse(execFileSync('gh', [...args, '--repo', REPO], { encoding: 'utf8', maxBuffer: 1 << 26 }));

// The issues a PR names: GitHub's closing references plus every `Refs #N` in its description.
function issuesOf(pr) {
  const n = new Set(pr.closingIssuesReferences.map((i) => i.number));
  for (const m of (pr.body || '').matchAll(/\bRefs:?\s+((?:#\d+(?:,\s*|\s+and\s+)?)+)/gi)) {
    for (const d of m[1].matchAll(/#(\d+)/g)) n.add(Number(d[1]));
  }
  return [...n].sort((a, b) => a - b);
}

// The PRs a comment says fixed it: `Fixed by PR #95`, `Fixed by PRs #95 and #98`.
function fixers(body) {
  const n = new Set();
  for (const m of (body || '').matchAll(/Fixed by PRs?\s+((?:#\d+(?:,\s*|\s+and\s+)?)+)/g)) {
    for (const d of m[1].matchAll(/#(\d+)/g)) n.add(Number(d[1]));
  }
  return n;
}

// A note, or a `No QA needed` line on an issue, names its PR, since several PRs can name one issue.
// The first notes, before the QA shape, start `Close-out of #N`.
const noted = (comments, pr) => comments.some((c) => {
  const t = c.body.trim();
  return ((NOTE.test(t) || SKIP.test(t)) && fixers(c.body).has(pr)) || new RegExp(`^\\**Close-out of #${pr}\\b`).test(t);
});

function row(pr) {
  const base = { pr: pr.number, merge: pr.mergeCommit.oid.slice(0, 8), title: pr.title };
  if (!pr.files.some((f) => /^crates\/[^/]+\/src\//.test(f.path))) return { ...base, state: 'not needed', why: 'nothing under crates/*/src/' };
  const skip = pr.comments.find((c) => SKIP.test(c.body.trim()));
  if (skip) return { ...base, state: 'skipped', why: skip.body.trim().split('\n')[0] };
  const issues = issuesOf(pr);
  if (issues.length === 0) {
    return noted(pr.comments, pr.number) ? { ...base, state: 'closed out', why: 'note on the PR' } : { ...base, state: 'pending', why: 'names no issue: QA note or `No QA needed` line on the PR' };
  }
  const missing = issues.filter((n) => !noted(gh('issue', 'view', String(n), '--json', 'comments').comments, pr.number));
  return missing.length
    ? { ...base, state: 'pending', why: `no note on ${missing.map((n) => '#' + n).join(', ')}` }
    : { ...base, state: 'closed out', why: issues.map((n) => '#' + n).join(', ') };
}

function main(argv) {
  const at = argv.indexOf('--since');
  const since = at >= 0 ? argv[at + 1] : new Date(Date.now() - 14 * 864e5).toISOString().slice(0, 10);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(since || '')) {
    console.error('usage: node tools/pm/close-out.js [--since YYYY-MM-DD] [--all]');
    process.exit(2);
  }
  const prs = gh('pr', 'list', '--state', 'merged', '--limit', '200', '--search', `merged:>=${since}`,
    '--json', 'number,title,body,mergedAt,mergeCommit,closingIssuesReferences,comments,files');
  prs.sort((a, b) => (a.mergedAt < b.mergedAt ? 1 : -1));
  const rows = prs.map(row);
  const pending = rows.filter((r) => r.state === 'pending');
  for (const r of argv.includes('--all') ? rows : pending) {
    console.log(`#${r.pr}\t${r.merge}\t${r.state}\t${r.why}\t${r.title}`);
  }
  console.log(`${pending.length} pending of ${rows.length} merged since ${since}`);
  process.exit(pending.length ? 1 : 0);
}

if (require.main === module) main(process.argv.slice(2));
module.exports = { issuesOf, noted, NOTE, SKIP };
