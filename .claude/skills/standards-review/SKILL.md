---
name: standards-review
description: Review a lords2 change for logic errors and for conformance to the repo's written standards (CLAUDE.md, docs/agents.md, docs/bugs.md, docs/netcode.md). Read-only. Use before every push of code, and when asked to review a branch, PR or diff. The standards-reviewer agent runs it in a fresh context; CI runs it on every PR.
---

# Standards review

Three passes over the same diff, reported under separate headings: the oracle citations,
logic, then the written standards. A correctness bug and a broken convention are not the same
finding and are not weighed the same.

## Before you start

1. Read `CLAUDE.md`. For each area the diff touches, read the document its *Where to look*
   table names (the section you need, not the whole file).
2. Get the diff against the base: `git diff origin/main...HEAD`, or the base you were given.
   Include uncommitted changes (`git diff HEAD`) when the review runs before a commit.
3. Review only what the diff touches. A defect in unchanged lines is in scope only if the
   change reaches it or makes it worse; report it under *Pre-existing*.
4. Read [hazards.md](hazards.md). Pass 1 walks it item by item.

## Pass 0: oracle citations

The `oracle-check` agent compares changed game behaviour (non-test `crates/*/src`) with the
original. This pass checks only that:

- every changed behaviour cites its original function and address beside it (CLAUDE.md
  rule 5); a behaviour with no citation is a finding;
- a record in `docs/oracle-checks/*.json` has a `reviewed` commit at or after the last commit
  that changes behaviour. Say whether one does.

## Pass 1: logic and correctness

This pass matters more. For each suspected defect give a **concrete failure scenario**:
specific inputs or state, and the wrong output, desync or crash that results. When you cannot
make it concrete, mark it `[I]` and say what would settle it; drop it only when you cannot say.

Walk every item in `hazards.md`. Then the ordinary classes: off-by-one and empty input,
integer overflow and signedness, a `Result` or `Option` dropped, ordering between passes,
state written by one path and read stale by another, a hook or tool that fails open in
silence.

**Reproducing the original is not a bug.** Code that matches the original's defect, and cites
its `docs/bugs.md` entry or a `[D]` mark, is correct. Report it only when the citation is
missing or the reproduction disagrees with the cited function.

## Pass 2: written standards

Check what the repo's documents say, not your preferences. A rule that is not written down is
not a finding: say "not documented" and move on. A `[D]` departure with its reason or
C-number is a decision, not a finding.

Check each of these:

- **CLAUDE.md rules 1 to 7:** no game assets committed; nothing written to the installs; no
  GPL code copied or translated; claims about the original marked `[V]`/`[I]`/`[D]`;
  behaviour cites its original function; a screen's words drawn from `L2.eng`; comments
  carry evidence; files under their size limits.
- **Original bugs** are fixed only behind a `Quirk` or a presentation switch, so a player can keep them
  (`docs/bugs.md` §6, C444): a plain bug is fixed by default, a rule change is not. A fix made in place is a finding.
- **Determinism** as `docs/netcode.md` states it.
- **Tests** name the line their ablation deletes (`docs/agents.md` *Ablate the line*).
- **Process and public text** as `docs/agents.md` *Before a push* states them: a branch and a
  PR, never `main`; an issue cited; reviews recorded; no person named.

## Verification

Say what ran. Never call a change verified when nothing automated ran.

| Change | Baseline |
|---|---|
| Rust | `cargo test --workspace --no-fail-fast`, with `CARGO_TARGET_DIR` as `docs/environment.md` gives it |
| `push-gate.js`, `copy-gate.js` | `bash tools/review/hook-tests/gates.sh` |
| `review-reuse.js` | `bash tools/review/hook-tests/review-reuse.sh` |
| other hooks, `tools/` | the tool's own check, if it has one; otherwise say there is none |
| docs only | none; say so |

Tests that need the install, the executable or the fixtures skip without them
(`docs/environment.md`). Say how many skipped: `crates/l2-testkit/tests/census/gated.txt`
counts gated tests per file and gate (`install`, `executable`, `england`, `saves`,
`fixture`); sum the rows for the inputs this machine lacks.

## Report

Headings in this order: *Pass 0*, *Pass 1*, *Pass 2*, *Pre-existing*, then one line on what
ran and what you could not check. Most severe first under each. For each finding: file and line, one
sentence stating the defect, and the failure scenario (Pass 1) or the rule quoted with its
source (Pass 2). Give each finding a finding mark: `[V]` if you read or ran what proves it,
`[I]` if you did not.

Do not edit, commit or push. When the developer has fixed the findings, they record the
review with `node tools/review/mark.js code --findings <n> --summary "..."`.

## A second pass

Asked to re-review, read only `git diff <the commit you last reviewed>..HEAD` and
`git diff HEAD`, and say for each earlier finding whether it is fixed.
