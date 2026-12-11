#!/usr/bin/env bash
# Cases for .claude/hooks/review-reuse.js against two throwaway repos.
# Run from anywhere: bash tools/review/hook-tests/review-reuse.sh
R=$(cd "$(dirname "$0")/../../.." && pwd); H=$R/.claude/hooks/review-reuse.js; T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir -p $T/a $T/b; for d in a b; do (cd $T/$d && git init -q && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m x); done
export CLAUDE_PROJECT_DIR=$T/a
fails=0
SID=s1
ev() { node -e 'const [s,e,t,ty,p,resp,to]=process.argv.slice(1);console.log(JSON.stringify({hook_event_name:e,tool_name:t,session_id:s,tool_input:{subagent_type:ty,prompt:p,to},tool_response:resp}))' "$SID" "$@" | node $H; }
check() { out=$(ev "${@:3}"); case "$out" in *deny*) got=deny;; *) got=allow;; esac; [ "$got" = "$1" ] && m=ok || { m=FAIL; fails=$((fails+1)); }; echo "$m $got (want $1) :: $2"; }
check allow "first spawn" PreToolUse Agent standards-reviewer "review $T/a/src"
ev PostToolUse Agent standards-reviewer "review $T/a/src" "agentId: rev123" >/dev/null
check deny "second spawn, same worktree" PreToolUse Agent standards-reviewer "again $T/a"
check allow "[fresh review]" PreToolUse Agent standards-reviewer "[fresh review] $T/a"
check allow "other worktree" PreToolUse Agent standards-reviewer "review $T/b"
check allow "other reviewer type" PreToolUse Agent copy-reviewer "review $T/a"
check allow "not a reviewer" PreToolUse Agent general-purpose "review $T/a"
(cd $T/a && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m y)
ev PostToolUse SendMessage "" "" "" rev123 >/dev/null
new=$(git -C $T/a rev-parse HEAD); saved=$(node -e 'const s=require(process.argv[1]);console.log(Object.values(s)[0].sha)' $T/a/.git/l2-reviews/agents.json)
[ "$new" = "$saved" ] && echo "ok SendMessage moves the reviewed HEAD" || { echo "FAIL SendMessage did not move the HEAD"; fails=$((fails+1)); }
out=$(ev PreToolUse Agent standards-reviewer "again $T/a"); echo "$out" | grep -q "${new:0:9}" && echo "ok refusal names the new HEAD" || { echo "FAIL refusal: $out"; fails=$((fails+1)); }
out=$(echo 'not json' | node $H); echo "$out" | grep -q "review-reuse hook error" && echo "ok bad input reports, does not throw" || { echo "FAIL bad input: $out"; fails=$((fails+1)); }
check allow "a prompt naming no repo is not tracked" PreToolUse Agent oracle-check "review branch fix/41-x"
ev PostToolUse Agent oracle-check "review branch fix/41-x" "agentId: orc1" >/dev/null
check allow "so the next untracked prompt is allowed" PreToolUse Agent oracle-check "review branch feat/52-y"
check allow "two repos, no Worktree line: not tracked" PreToolUse Agent copy-reviewer "read $T/a/x and $T/b/y"
ev PostToolUse Agent copy-reviewer "read $T/a/x and $T/b/y" "agentId: cp1" >/dev/null
check allow "…so a later copy review of b is allowed" PreToolUse Agent copy-reviewer "read $T/b/y"
ev PostToolUse Agent copy-reviewer "Worktree: $T/b
base lives at $T/a" "agentId: cp2" >/dev/null
check deny "Worktree: line picks b over a" PreToolUse Agent copy-reviewer "read $T/b/z"
check allow "…and a stays free" PreToolUse Agent copy-reviewer "read $T/a/z"
SID=s2; check allow "another session" PreToolUse Agent standards-reviewer "again $T/a"; SID=s1
out=$(ev PostToolUse Agent standards-reviewer "review $T/b" "no id here"); echo "$out" | grep -q "will not be refused" && echo "ok no agent id: says so" || { echo "FAIL no agent id: $out"; fails=$((fails+1)); }
before=$(cat $T/a/.git/l2-reviews/agents.json); ev PostToolUse SendMessage "" "" "" nobody >/dev/null
[ "$before" = "$(cat $T/a/.git/l2-reviews/agents.json)" ] && echo "ok SendMessage to an unknown id changes nothing" || { echo "FAIL unknown id changed the state"; fails=$((fails+1)); }
ev PostToolUse Agent copy-reviewer 'Worktree: `'"$T/a"'`'"
and $T/b" "agentId: bt1" >/dev/null
check deny "a backticked Worktree: path is read" PreToolUse Agent copy-reviewer "read $T/a/q"
echo "failures: $fails"
[ "$fails" = 0 ]
