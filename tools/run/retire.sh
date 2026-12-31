#!/usr/bin/env bash
# Removes this worktree, its sandbox and its local branch once pull request <PR> is merged.
#   bash tools/run/retire.sh <PR>      run from the worktree; git-ignored files go with it
# Merges are squashes, so `git branch --merged` lists none: HEAD is compared with refs/pull/<PR>/head.
# Cases: node --test tools/run/retire.test.js
set -euo pipefail

die() { echo "retire.sh: nothing removed: $*" >&2; exit 2; }

main() {
  local pr=${1:-} root common home= ref at tip head stashes trees state=
  case "$pr" in ""|*[!0-9]*) die "usage: bash tools/run/retire.sh <PR number>" ;; esac
  root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)
  # .gitignore hides .claude/worktrees/ from the status check below, and `git worktree remove` takes ignored files.
  [ "$(git rev-parse --show-toplevel)" = "$root" ] || die "run it from inside $root, the worktree it removes"
  cd "$root"
  common=$(cd "$(git rev-parse --git-common-dir)" && pwd -P)
  [ "$(cd "$(git rev-parse --git-dir)" && pwd -P)" != "$common" ] || home=1
  trees=$(git worktree list --porcelain)
  if [ -n "$home" ]; then
    ! grep -qx 'branch refs/heads/main' <<<"$trees" || [ "$(git branch --show-current)" = main ] ||
      die "main is checked out in another worktree, so this checkout cannot go back to it"
  else
    ! grep -qF "worktree $root/" <<<"$trees" || die "another worktree lies inside this one:
$(grep -F "worktree $root/" <<<"$trees")"
    [ ! -e "$(git rev-parse --git-dir)/locked" ] || die "the worktree is locked: $(cat "$(git rev-parse --git-dir)/locked")"
  fi

  ref=$(gh api "repos/brettins/open-lords2/pulls/$pr" \
    --jq 'select(.merged and .head.repo.full_name == .base.repo.full_name) | .head.ref') || die "GitHub did not answer for #$pr"
  [ -n "$ref" ] || die "#$pr is not merged, or its branch is not in this repository"
  at=$(git symbolic-ref -q --short HEAD || true)
  if [ "$at" != "$ref" ]; then
    [ -z "$at" ] || die "this worktree is on $at, and #$pr was $ref"
    [ -z "$home" ] || die "the main checkout is not on $ref; run it from that branch's worktree"
  fi

  git fetch -q origin main || die "could not fetch main"
  tip=$(git rev-parse FETCH_HEAD)
  git fetch -q origin "refs/pull/$pr/head" || die "could not fetch #$pr"
  head=$(git rev-parse FETCH_HEAD)
  merged() { git merge-base --is-ancestor "$1" "$head" || git merge-base --is-ancestor "$1" "$tip"; }

  [ -z "$(git status --porcelain -unormal)" ] || die "uncommitted files:
$(git status --short -unormal)"
  merged HEAD || die "commits that are not in #$pr or main:
$(git log --oneline HEAD --not "$head" "$tip")"
  stashes=$(git stash list --format='%gd %gs' | grep -F -e "WIP on ${at:-(no branch)}:" -e "On ${at:-(no branch)}:" || true)
  [ -z "$stashes" ] || die "stashed work:
$stashes"

  state=$(bash tools/run/agent.sh target 2>/dev/null || true); state=${state%/target}
  if [ -n "$state" ] && [ -d "$state" ]; then bash tools/run/agent.sh stop
  else state=; echo "no sandbox found for $root"; fi
  if [ -n "$home" ]; then
    git switch -q main
  else
    cd "$(dirname "$common")"
    git worktree remove "$root"
    echo "removed $root"
  fi
  if [ -n "$state" ]; then rm -rf -- "$state"; echo "removed $state"; fi
  if git show-ref -q --verify "refs/heads/$ref"; then
    if ! merged "refs/heads/$ref"; then echo "retire.sh: branch $ref is left: it has commits that are not merged" >&2; exit 1
    elif git worktree list --porcelain | grep -qxF "branch refs/heads/$ref"; then echo "branch $ref is left: another worktree has it"
    else git branch -q -D "$ref"; echo "removed branch $ref"; fi
  fi
}
main "$@"; exit
