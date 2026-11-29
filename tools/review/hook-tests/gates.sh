#!/usr/bin/env bash
# Cases for .claude/hooks/push-gate.js and copy-gate.js, in a throwaway repo with its
# own origin. Run from anywhere: bash tools/review/hook-tests/gates.sh
# Each case prints ok or FAIL with the exit code it wanted; the script exits non-zero on a FAIL.
R=$(cd "$(dirname "$0")/../../.." && pwd); T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd $T
git init -q --bare origin.git; git clone -q origin.git w 2>/dev/null; cd w
git config user.email t@t; git config user.name t
mkdir -p crates/k/src crates/k/tests docs/oracle-checks
echo a > crates/k/src/lib.rs; git add -A; git commit -qm base; git push -q origin HEAD:main 2>/dev/null; git branch -q -u origin/main
git switch -q -c t/1-work; git push -q -u origin t/1-work 2>/dev/null
fails=0
run() {
  printf '{"tool_input":{"command":%s}}' "$(node -e 'console.log(JSON.stringify(process.argv[1]))' "$1")" | node $R/.claude/hooks/$2 >/dev/null 2>&1
  got=$?; [ "$got" = "$3" ] && m=ok || { m=FAIL; fails=$((fails+1)); }
  echo "$m exit=$got want=$3 :: $4"
}
P="cd $T/w"
run "$P && git push" push-gate.js 0 "nothing to push"
echo b > crates/k/src/lib.rs; git commit -qam "rule change"
run "$P && git push" push-gate.js 2 "behaviour, no reviews"
node $R/tools/review/mark.js code --findings 0 --summary "read it, nothing found" >/dev/null
run "$P && git push" push-gate.js 2 "code marked, no oracle record"
H=$(git rev-parse HEAD); echo "{\"reviewed\":\"$H\",\"date\":\"x\",\"behaviours\":[]}" > docs/oracle-checks/t.json
run "$P && git push" push-gate.js 2 "record written but not committed"
git add docs; git commit -qm record
run "$P && git push" push-gate.js 0 "record committed"
run "cd /tmp && true && cd $T/w && git push" push-gate.js 0 "last cd before the push is used"
# rebase: someone else pushes, we rebase, reviews follow the patch
git clone -q $T/origin.git $T/other 2>/dev/null; (cd $T/other && git switch -q t/1-work && git config user.email o@o && git config user.name o && echo z > other.txt && git add other.txt && git commit -qm other && git push -q 2>/dev/null)
git pull -q --rebase 2>/dev/null
run "$P && git push" push-gate.js 0 "after a rebase the patch-id carries the reviews"
echo c > crates/k/src/lib.rs; git commit -qam "rule after rebase"
run "$P && git push" push-gate.js 2 "a new unreviewed change after the rebase"
run "cd /tmp && cd $T/w; git status; git push" push-gate.js 2 "cd ending in ; then another command still finds the repo"
# Issue #39. Ablation: the no-repo block in push-gate.js.
HOME=$T/w run "cd ~/lords2; git push" push-gate.js 2 "cd ~/lords2 with no repo there"
run 'cd "$WT"; git push' push-gate.js 2 "cd to an unexpanded variable"
run "cd /nonexistent; git push" push-gate.js 2 "cd to a missing directory"
run 'git -C "$WT" push' push-gate.js 2 "git -C to an unexpanded variable"
run "$P && git push origin HEAD:main" push-gate.js 2 "explicit refspec to main"
run "$P && git push --all" push-gate.js 2 "--all"
run "$P && git push --dry-run" push-gate.js 0 "dry run"
run "$P && git commit -m 'mention git push here'" push-gate.js 0 "push only quoted"
run "git -C $T/w push" push-gate.js 2 "git -C"
git commit -q --amend -m "rule after rebase

Oracle-check: skip test of the trailer
Code-review: skip test of the trailer"
run "$P && git push" push-gate.js 0 "skip trailers"
# Issue #39. Ablation: the `home` call on each path in push-gate.js.
HOME=$T/w run "cd ~ && git push" push-gate.js 0 "cd ~ expands to HOME, reviewed"
HOME=$T/w run "git -C ~ push" push-gate.js 0 "git -C ~ expands to HOME, reviewed"
git push -q 2>/dev/null
run "$P && git push origin HEAD:main" push-gate.js 2 "reviewed t/1-work, but onto main"
run "$P && git push origin t/1-work:refs/heads/main" push-gate.js 2 "full ref to main"
git switch -q main; git merge -q --ff-only t/1-work
run "$P && git push" push-gate.js 2 "bare push on main"
run "$P && git push origin HEAD" push-gate.js 2 "HEAD on main"
run "$P && git push origin t/1-work main" push-gate.js 2 "second refspec is main"
run "$P && git push -o ci.skip origin HEAD:main" push-gate.js 2 "-o value not taken for the remote"
git reset -q --keep origin/main
run "$P && git push" push-gate.js 0 "main with nothing to send"
run "$P && git push origin :main" push-gate.js 2 "colon deletion of main"
run "$P && git push --delete origin main" push-gate.js 2 "--delete main"
run "$P && git push --delete origin old-topic" push-gate.js 0 "--delete a topic branch"
git switch -q main; git merge -q --ff-only t/1-work
run "$P && git push --tags origin main" push-gate.js 2 "--tags with main"
run "$P && git push --tags" push-gate.js 0 "--tags alone"
git reset -q --keep origin/main
git switch -q t/1-work
git checkout -q --orphan fresh; echo r > crates/k/src/root.rs; git add crates; git commit -qm root
run "$P && git push origin fresh" push-gate.js 2 "root commit of an orphan branch"
git switch -q t/1-work
echo "hello body" > body.md
run "$P && gh issue create --title t --body-file body.md" copy-gate.js 2 "unmarked body file"
run "$P && gh issue create --title t --body 'inline'" copy-gate.js 2 "inline body"
run "$P && gh issue close 5 -c 'done'" copy-gate.js 2 "inline close comment"
run "$P && gh pr create --fill" copy-gate.js 2 "--fill"
run "$P && gh issue edit 5 --add-label bug" copy-gate.js 0 "label only"
run "$P && gh api repos/x/y/issues/5/comments -f body=hi" copy-gate.js 2 "gh api body"
run "$P && echo 'gh issue create --body x'" copy-gate.js 0 "quoted mention"
node $R/tools/review/mark.js copy body.md --summary "read cold, cut one claim" >/dev/null
run "cd $T/w; gh issue create --title t --body-file $T/w/body.md" copy-gate.js 0 "cd ending in ; finds the marks"
run "cd $T/w&&gh issue create --title t --body-file $T/w/body.md" copy-gate.js 0 "cd with no space before && finds the marks"
echo "unmarked" > u.md
run "cd /tmp && cd $T/w && gh issue create --title t --body-file u.md" copy-gate.js 2 "the last cd before the post is used"
run "(cd $T/w && gh issue create --title t --body-file body.md)" copy-gate.js 0 "a subshell's ) is not part of the file name"
run "cd ~ && cd $T/w && gh issue create --title t --body-file body.md" copy-gate.js 0 "a cd to ~ before the last cd is fine"
HOME=$T/w run "cd ~ && gh issue create --title t --body-file body.md" copy-gate.js 0 "a cd to ~ is expanded to HOME"
run 'cd "$WT" && gh issue create --title t --body-file body.md' copy-gate.js 2 "a cd to a variable is refused, not guessed"
run "cd $T/nowhere; gh issue create --title t --body-file body.md" copy-gate.js 2 "a body file that cannot be found is refused"
run "$P && gh issue create --title t --body-file body.md" copy-gate.js 0 "marked body file"
run "$P && gh issue comment 5 -F body.md" copy-gate.js 0 "marked, -F"
echo "edited" >> body.md
run "$P && gh pr create --title t --body-file body.md" copy-gate.js 2 "edited after the mark"
run "$P && gh pr review 3 --approve" copy-gate.js 0 "approve, no body"
# issue gate
git switch -q -c t/noissue; echo q > docs/q.md; git add docs; git commit -qm "doc with no issue"
run "$P && git push -u origin t/noissue" push-gate.js 2 "branch and commit cite no issue"
git commit -q --amend -m "doc, refs #12"
run "$P && git push -u origin t/noissue" push-gate.js 0 "a commit cites #12"
git commit -q --amend -m "doc

Issue: none typo in a comment"
run "$P && git push -u origin t/noissue" push-gate.js 0 "Issue: none with a reason"
git commit -q --amend -m "doc a&#39;s entity"
run "$P && git push -u origin t/noissue" push-gate.js 2 "an HTML entity is not an issue"
git switch -q t/1-work
# issue gate: the citation may sit in any commit since origin/main, pushed earlier or now
git switch -q -c t/topic; echo s > docs/s.md; git add docs; git commit -qm "start (#7)"
git push -q -u origin t/topic 2>/dev/null
echo s2 > docs/s.md; git commit -qam "address review findings"
run "$P && git push" push-gate.js 0 "a citation pushed earlier still counts"
git switch -q -c t/reasonless t/1-work; echo u > docs/u.md; git add docs; git commit -qm "doc

Issue: none
Co-Authored-By: x <x@x>"
run "$P && git push -u origin t/reasonless" push-gate.js 2 "Issue: none with no reason, then a trailer"
git commit -q --amend -m "the #1 cause of desyncs"
run "$P && git push -u origin t/reasonless" push-gate.js 2 "#1 in prose is not a citation"
git commit -q --amend -m "doc for #12"
run "$P && git push -u origin t/reasonless" push-gate.js 0 "for #12 is a citation"
git commit -q --amend -m "the #1 cause of desyncs"
git switch -q -c t/2026-fix; run "$P && git push -u origin t/2026-fix" push-gate.js 0 "issue 2026 in a branch name"
git switch -q t/reasonless
git switch -q -c t/2026-11-28-typo; run "$P && git push -u origin t/2026-11-28-typo" push-gate.js 2 "a date is not an issue number"
git switch -q -c t/GH-34-x; run "$P && git push -u origin t/GH-34-x" push-gate.js 0 "GH-34 in the branch name"
git switch -q t/reasonless
run "$P && git push origin t/1-work t/reasonless" push-gate.js 2 "two refspecs, one cites nothing"
echo v > crates/k/src/lib.rs; git commit -qam "rule (#9)

Code-review: skip
Co-Authored-By: x <x@x>"
H=$(git rev-parse HEAD); echo "{\"reviewed\":\"$H\"}" > docs/oracle-checks/v.json; git add docs; git commit -qm "record (#9)"
run "$P && git push -u origin t/reasonless" push-gate.js 2 "Code-review: skip with no reason, then a trailer"
git switch -q t/1-work
echo "failures: $fails"
[ "$fails" = 0 ]
