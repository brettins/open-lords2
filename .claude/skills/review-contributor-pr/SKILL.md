---
name: review-contributor-pr
description: Review a pull request someone outside the project opened on brettins/open-lords2, and report what to do with it. Use when the maintainer links a contributor's PR or asks to review one. Not for our own branches; those follow docs/agents.md "Before a push".
---

# Review a contributor's PR

The review ends in a report to the maintainer. Never comment on, approve or merge the PR:
the maintainer decides both. A question like "we can merge this?" is a question, not a
go-ahead.

## 1. Fetch it

```bash
git fetch origin main pull/<N>/head:pr-<N>
gh pr view <N> --json title,body,author,commits,files,statusCheckRollup
```

Diff against the merge-base: `git diff origin/main...pr-<N>`.

## 2. Don't trust the "review" check

On a fork the Claude review job has no token and skips itself, so its green tick means
nothing. Read its log if unsure (`gh run view <id> --log`, look for "skipping the review").
CI's test jobs do run and count.

## 3. Oracle-check, reuse check and code review

If the PR changes behaviour, run the `oracle-check` agent over it. Point
`refs/heads/check/pr-<N>` at `pr-<N>` and give it that branch and `origin/main` as the base
(docs/agents.md "Before a push", step 2). Run the `standards-reviewer` agent (step 4) over the
same range.

If it touches non-test `crates/*/src`, check it against our own code. In a worktree of
`pr-<N>`, run our copy of the script, never the PR's:
`node <our checkout>/tools/review/reuse.js origin/main --open`. Then run the `reuse-check`
agent in that worktree, naming that command as its step 1 (docs/agents.md "Before a push",
step 3). Its duplicates go in the report.

## 4. Check split files are unchanged code

When the PR splits a big file into smaller ones, the code should be cut and pasted unchanged.
Compare what was deleted with what was added, ignoring indentation:

```bash
git diff origin/main...pr-<N> -- <old file> <new files> | grep -E '^-[^-]' | sed 's/^-//;s/^ *//' | sort > del.txt
git diff origin/main...pr-<N> -- <old file> <new files> | grep -E '^\+[^+]' | sed 's/^+//;s/^ *//' | sort > add.txt
comm -3 del.txt add.txt
```

Whatever is printed was edited, not moved. Read each line.

## 5. Check the project's own records

- A new C-number in `docs/decisions.md` is not already used on `main` or any branch
  (`git grep -n "C<n>\b" <ref> -- docs/decisions.md`).
- A new field on `Game` or another saved struct carries `not-encoded:` with a reason, or is
  in the codec.
- When code moved, the line references in `docs/oracle-checks/*.json` and
  `crates/l2-testkit/tests/census/gated.txt` moved with it.

## 6. Report

To the maintainer, in plain words:

- what the PR fixes or adds, and whether the approach is sound
- what each check above found
- behaviour changes the PR description does not mention, with the before and after
- what is left to do, and whether any of it should go back to the contributor
- its bucket (docs/agents.md *Closed means checked*). A player-visible PR with no issue needs one
  filed, so the play check has somewhere to stay open. For a player-visible PR, take the before and
  after screenshots that section describes and show them in the report

Then stop.
