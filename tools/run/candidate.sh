#!/usr/bin/env bash
# Prints the release candidate HEAD is due on a release branch: v0.4.2-rc.1, then -rc.2.
#   bash tools/run/candidate.sh release/v0.4.2
# With `final`, prints v0.4.2, and fails unless HEAD is the last candidate.
#   bash tools/run/candidate.sh release/v0.4.2 final
# Prints nothing when none is due. release.yml calls it with every tag fetched.
# Cases: node --test tools/run/candidate.test.js
set -euo pipefail

branch=${1:-}
v=${branch#release/}
[[ $branch == release/* && $v =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "candidate.sh: a release branch is named release/v<x.y.z>, not '$branch'" >&2; exit 1; }

last=$(git tag --list "$v-rc.*" | sed -n 's/.*-rc\.\([0-9][0-9]*\)$/\1/p' | sort -n | tail -n 1)
if [ "${2:-}" = final ]; then
  [ -z "$(git tag --list "$v")" ] || { echo "candidate.sh: $v is already released" >&2; exit 1; }
  [ -n "$last" ] && [ -n "$(git tag --points-at HEAD --list "$v-rc.$last")" ] || { echo "candidate.sh: the last commit of $branch has no candidate yet" >&2; exit 1; }
  echo "$v"
  exit 0
fi

skip() { echo "no candidate: $*" >&2; exit 0; }
[ -f "docs/releases/$v.md" ] || skip "docs/releases/$v.md is not written yet"
[ -z "$(git tag --list "$v")" ] || skip "$v is already released"
[ -z "$(git tag --points-at HEAD --list "$v-rc.*")" ] || skip "this commit already has one"

crate=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/l2-game/Cargo.toml | head -n 1)
[ "v$crate" = "$v" ] || { echo "candidate.sh: crates/l2-game/Cargo.toml says $crate on $branch" >&2; exit 1; }

echo "$v-rc.$((${last:-0} + 1))"
