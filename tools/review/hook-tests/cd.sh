#!/usr/bin/env bash
# Issues #38, #39: the directory push-gate.js and copy-gate.js read from a command's `cd`s, in throwaway repos.
# The hooks run from / with no CLAUDE_PROJECT_DIR, so a case passes only if the parsing finds the repo.
# Run from anywhere: bash tools/review/hook-tests/cd.sh   (exits non-zero on a FAIL)
R=$(cd "$(dirname "$0")/../../.." && pwd); T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd $T
git init -q --bare origin.git; git clone -q origin.git w 2>/dev/null; cd w
git config user.email t@t; git config user.name t
mkdir -p crates/k/src
echo a > crates/k/src/lib.rs; git add -A; git commit -qm base; git push -q origin HEAD:main 2>/dev/null; git branch -q -u origin/main
git clone -q $T/origin.git $T/m 2>/dev/null
git switch -q -c t/1-work; git push -q -u origin t/1-work 2>/dev/null
fails=0
# run <command> <hook> <want exit> <label> [stderr pattern]; CWD= sets the input's cwd.
run() {
  out=$(node -e 'const [c, w] = process.argv.slice(1); console.log(JSON.stringify({ tool_input: { command: c }, ...(w ? { cwd: w } : {}) }))' "$1" "${CWD-}" |
    (cd / && env -u CLAUDE_PROJECT_DIR timeout 10 node $R/.claude/hooks/$2 2>&1 >/dev/null)); got=$?
  if [ "$got" = "$3" ] && { [ -z "${5-}" ] || grep -q "$5" <<<"$out"; }; then m=ok; else m=FAIL; fails=$((fails+1)); fi
  echo "$m exit=$got want=$3 :: $4"
}
echo b > crates/k/src/lib.rs; git commit -qam "rule change"
U="nobody has reviewed"
run "cd $T/m && git push" push-gate.js 0 "control: the other repo has nothing to push"
run "cd $T/w; git status; git push" push-gate.js 2 "cd ending in ; then another command" "$U"
run "cd $T/m && cd $T/w && git push" push-gate.js 2 "the last cd before the push" "$U"
run "cd $T/w && (cd $T/m && git fetch) && git push" push-gate.js 2 "a closed subshell's cd does not carry" "$U"
run "cd $T/w && x=\$(cd $T/m && pwd) && git push" push-gate.js 2 "a \$( )'s cd does not carry" "$U"
run "(cd $T/w && git push)" push-gate.js 2 "an open subshell's cd does" "$U"
run "(cd $T/w && echo 'a)' && git push)" push-gate.js 2 "a quoted ) in an open subshell" "$U"
mkdir -p "$T/p (x)"; git clone -q -b main $T/origin.git "$T/p (x)/w" 2>/dev/null
(cd "$T/p (x)/w" && git config user.email t@t && git config user.name t && git switch -q -c t/2-x && echo c > crates/k/src/lib.rs && git commit -qam c)
run "cd \"$T/p (x)/w\" && git push -u origin t/2-x" push-gate.js 2 "a quoted path with ( )" "$U"
run "cd $T/w && (git push origin t/1-work)" push-gate.js 2 "a ) is not read into the refspec" "$U"
run "cd $T && cd w && git push" push-gate.js 2 "a relative cd follows the one before" "$U"
run "cd $T && git -C w push" push-gate.js 2 "a relative -C follows the cd" "$U"
CWD=$T/w run "git push" push-gate.js 2 "no cd: the input's cwd" "$U"
echo "hello body" > body.md
node $R/tools/review/mark.js copy body.md --summary "read cold, cut one claim" >/dev/null
P="gh issue create --title t --body-file"
run "cd $T/m && $P body.md" copy-gate.js 2 "control: the other repo has no body.md" "does not exist"
run "cd $T/w; $P $T/w/body.md" copy-gate.js 0 "cd ending in ; finds the marks"
run "cd $T/w&&$P $T/w/body.md" copy-gate.js 0 "cd with no space before && finds the marks"
run "cd $T/m && cd $T/w && $P body.md" copy-gate.js 0 "the last cd before the post"
run "(cd $T/w && $P body.md)" copy-gate.js 0 "a subshell's ) is not part of the file name"
run "cd $T/w && (cd $T/m && ls) && $P body.md" copy-gate.js 0 "a closed subshell's cd does not carry"
run "cd $T && cd w && $P body.md" copy-gate.js 0 "a relative cd follows the one before"
CWD=$T/w run "$P body.md" copy-gate.js 0 "no cd: the input's cwd"
run "cd ~ && cd $T/w && $P body.md" copy-gate.js 0 "a cd to ~ before the last cd"
HOME=$T/w run "cd ~ && $P body.md" copy-gate.js 0 "a cd to ~ is expanded to HOME"
HOME=$T/w run "cd $T/w && $P ~/body.md" copy-gate.js 0 "a body file under ~ is expanded"
HOME=$T/w run "cd $T/w && $P \"~/body.md\"" copy-gate.js 2 "a quoted ~ is not expanded" "does not exist"
run "(cd $T/w && echo 'a)' && $P body.md)" copy-gate.js 0 "a quoted ) in an open subshell"
run 'cd "$WT" && '"$P body.md" copy-gate.js 2 "a cd to a variable is refused, not guessed" "cannot resolve"
run "cd $T/nowhere; $P body.md" copy-gate.js 2 "a body file that cannot be found is refused" "does not exist"
# Issue #39. Ablation: the no-repo block in push-gate.js.
N="no git repository"
HOME=$T/w run "cd ~/lords2; git push" push-gate.js 2 "cd ~/lords2 with no repo there" "$N"
run 'cd "$WT"; git push' push-gate.js 2 "cd to an unexpanded variable" "$N"
run "cd /nonexistent; git push" push-gate.js 2 "cd to a missing directory" "$N"
run 'git -C "$WT" push' push-gate.js 2 "git -C to an unexpanded variable" "$N"
# Issue #141. Ablation: the push loop in main(); the second-push cases want 2.
run "cd $T/w && git push --dry-run && git push" push-gate.js 2 "a second push after a dry run" "$U"
run "git -C $T/m push -n; git -C $T/w push" push-gate.js 2 "a second push after -n" "$U"
run "git -C $T/m push && git -C $T/w push" push-gate.js 2 "a second push after a clean one" "$U"
# Issue #141. Ablation: the keyword and option allowances before `git` and `push` in PUSH.
run "if true; then git -C $T/w push; fi" push-gate.js 2 "a push after then" "$U"
run "{ git -C $T/w push; }" push-gate.js 2 "a push in braces" "$U"
run "for i in 1; do git -C $T/w push; done" push-gate.js 2 "a push after do" "$U"
run "if git -C $T/w push; then echo ok; fi" push-gate.js 2 "a push after if" "$U"
run "if false; then :; else git -C $T/w push; fi" push-gate.js 2 "a push after else" "$U"
run "cd $T/w && git -c k=v push" push-gate.js 2 "git -c k=v before push" "$U"
run "cd $T/w && git --no-pager push" push-gate.js 2 "git --no-pager before push" "$U"
run "cd $T/w && git --git-dir $T/w/.git push" push-gate.js 2 "git --git-dir before push" "$U"
run "cd $T/w && command git push" push-gate.js 2 "a leading command" "$U"
run "cd $T/w && nice -n 19 git push" push-gate.js 2 "a leading nice" "$U"
# Issue #141. Ablation: `{`, then, do, else and pushd in shell-dir.js CD.
run "{ cd $T/w && git push; }" push-gate.js 2 "a cd in braces" "$U"
run "if true; then cd $T/w; fi; git push" push-gate.js 2 "a cd after then" "$U"
run "for i in 1; do cd $T/w; done; git push" push-gate.js 2 "a cd after do" "$U"
run "pushd $T/w && git push" push-gate.js 2 "pushd" "$U"
run "pushd $T/w >/dev/null && git push" push-gate.js 2 "pushd with a redirect" "$U"
# Issue #141. Ablation: SHELL_C in main().
run "bash -c 'cd $T/w && git push'" push-gate.js 2 "git push inside bash -c is refused" "cannot read"
run "sh -c \"git -C $T/w push\"" push-gate.js 2 "git push inside sh -c is refused" "cannot read"
run "bash -c 'echo hi'" push-gate.js 0 "bash -c without a push"
run "bash -c 'true' && git -C $T/m push" push-gate.js 0 "a push after bash -c is read as itself"
# Issue #141. Ablation: the quote strip in targets().
run "cd $T/w && git push origin 'HEAD:t/1-work'" push-gate.js 2 "a single-quoted refspec" "$U"
run "cd $T/w && git push origin \"HEAD:t/1-work\"" push-gate.js 2 "a double-quoted refspec" "$U"
run "cd $T/w && git push origin HEAD:'t/1-work'" push-gate.js 2 "a quoted destination" "$U"
run "cd $T/w && git push origin 'HEAD:main'" push-gate.js 2 "a quoted push to main" "not go to main"
run "cd $T/w && git push --delete origin 'main'" push-gate.js 2 "a quoted delete of main" "not go to main"
run "cd $T/w && git push origin ':main'" push-gate.js 2 "a quoted delete refspec of main" "not go to main"
run "cd $T/w && git push 'origin' HEAD:t/1-work" push-gate.js 2 "a quoted remote" "$U"
# Issue #259. Ablation: the DYNAMIC block in pushCheck(); the $ cases want the message.
D="Write the branch name out"
run "cd $T/w && git push origin \"\$b\"" push-gate.js 2 "a refspec from a variable" "$D"
run "cd $T/w && git push origin \${B:-HEAD}:t/1-x" push-gate.js 2 "a refspec with a default expansion" "$D"
run "cd $T/w && b=main; git push origin HEAD:\$b" push-gate.js 2 "a destination from a variable" "$D"
run "cd $T/w && git push origin \`git branch --show-current\`" push-gate.js 2 "a refspec from a command substitution" "$D"
run "cd $T/w && git push \$R HEAD:t/1-x" push-gate.js 2 "a variable remote is refused" "$D"
run "cd $T/w && git push \$ARGS" push-gate.js 2 "a lone variable may hold a refspec" "$D"
run "cd $T/w && git push \"\$@\"" push-gate.js 2 "a pushed \$@" "$D"
run "cd $T/w && git push \$FLAGS origin" push-gate.js 2 "a variable before the remote" "$D"
run "cd $T/w && for b in x; do git push origin t/1-work; done" push-gate.js 2 "a push in a loop with the name written out" "$U"
# Issue #141, review F1-F6. Ablation: the START keywords, GIT_PUSH, WRAP, `\` joins and pushWords in push-gate.js.
run "cd $T/w && while true; do git push; done" push-gate.js 2 "a push after while" "$U"
run "cd $T/w && until false; do git push; done" push-gate.js 2 "a push after until" "$U"
run "cd $T/w && ! git push" push-gate.js 2 "a push after !" "$U"
run "if false; then :; elif git -C $T/w push; then :; fi" push-gate.js 2 "a push after elif" "$U"
run "cd $T/w && git commit --allow-empty -m 'retry if git push fails'" push-gate.js 0 "keyword text inside a quoted message is not a push"
run "bash -c 'git stash push'" push-gate.js 0 "bash -c with git stash push"
run "bash -c 'git status && echo push done'" push-gate.js 0 "bash -c with the word push after git"
run "bash -c 'git -C $T/w push'" push-gate.js 2 "bash -c with git -C then push" "cannot read"
run "cd $T/w && timeout 60 git push" push-gate.js 2 "a leading timeout" "$U"
run "cd $T/w && nice -10 git push" push-gate.js 2 "nice -10" "$U"
run "cd $T/w && /usr/bin/git push" push-gate.js 2 "a git by path" "$U"
run "cd $T/w && git push \\
  origin HEAD:main" push-gate.js 2 "a backslash-newline before the refspec" "not go to main"
run "cd $T/w && git push --repo=origin HEAD:main" push-gate.js 2 "--repo=origin keeps HEAD:main a refspec" "not go to main"
run "cd $T/w && git push origin HEAD:ma\\in" push-gate.js 2 "a backslash in the branch name" "not go to main"
run "cd $T/w && GIT_SSH_COMMAND='ssh -i k' git push" push-gate.js 2 "a quoted assignment before git" "$U"
run "$(for i in $(seq 30); do printf "A='x' "; done) true; $(for i in $(seq 30); do printf "a=\"x\" "; done) true" push-gate.js 0 "thirty quoted assignments do not stall the hook"
run "cd $T/w && env X=1 git push" push-gate.js 2 "env with an assignment" "$U"
run "cd $T/w && git push origin t/1-work >/dev/null" push-gate.js 2 "a redirect is not a refspec" "$U"
run "cd $T/w && git push origin t/1-work 2>&1" push-gate.js 2 "a 2>&1 is not a refspec" "$U"
# Issue #39. Ablation: `word` on -C in push-gate.js.
git commit -q --amend -m "rule change

Oracle-check: skip test of the trailer
Code-review: skip test of the trailer"
HOME=$T/w run "git -C ~ push" push-gate.js 0 "git -C ~ expands to HOME, reviewed"
HOME=$T/w run "git -C ~/crates push" push-gate.js 0 "git -C ~/crates expands to HOME, reviewed"
echo "fails: $fails"
[ "$fails" = 0 ]
