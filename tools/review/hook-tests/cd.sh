#!/usr/bin/env bash
# Issue #38: how push-gate.js and copy-gate.js find the repo from a `cd`, in a throwaway repo.
# Run from anywhere: bash tools/review/hook-tests/cd.sh   (exits non-zero on a FAIL)
R=$(cd "$(dirname "$0")/../../.." && pwd); T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd $T
git init -q --bare origin.git; git clone -q origin.git w 2>/dev/null; cd w
git config user.email t@t; git config user.name t
mkdir -p crates/k/src
echo a > crates/k/src/lib.rs; git add -A; git commit -qm base; git push -q origin HEAD:main 2>/dev/null; git branch -q -u origin/main
git switch -q -c t/1-work; git push -q -u origin t/1-work 2>/dev/null
fails=0
run() {
  printf '{"tool_input":{"command":%s}}' "$(node -e 'console.log(JSON.stringify(process.argv[1]))' "$1")" | node $R/.claude/hooks/$2 >/dev/null 2>&1
  got=$?; [ "$got" = "$3" ] && m=ok || { m=FAIL; fails=$((fails+1)); }
  echo "$m exit=$got want=$3 :: $4"
}
echo b > crates/k/src/lib.rs; git commit -qam "rule change"
run "cd /tmp && cd $T/w; git status; git push" push-gate.js 2 "cd ending in ; then another command still finds the repo"
echo "hello body" > body.md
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
echo "fails: $fails"
[ "$fails" = 0 ]
