#!/bin/sh
# package.sh - the Linux half of package.ps1: build a release as one AppImage (#53).
#
#   tools/run/package.sh [--no-build]        # -> dist/open-lords2-<tag or commit>-x86_64.AppImage
#
# The AppImage holds exactly the files listed between `files:begin` and
# `files:end`, in package.ps1's own `'src' = 'name'` form so that
# crates/l2-testkit/tests/package_contents.rs checks both lists (CLAUDE.md
# rule 1: no game asset ever goes in it). Target dir: $CARGO_TARGET_DIR, else
# target/ (docs/environment.md "On Linux" says why a Linux build sets it).
# Needs appimagetool on PATH or in $APPIMAGETOOL; release.yml fetches it.
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
target=${CARGO_TARGET_DIR:-$root/target}
if [ "$1" != "--no-build" ]; then
  cargo build --release -p l2-game
fi
exe="$target/release/l2-game"
tool=${APPIMAGETOOL:-$(command -v appimagetool || true)}
[ -n "$tool" ] || { echo "appimagetool not found: put it on PATH or set APPIMAGETOOL" >&2; exit 1; }

# Source path -> name in the AppImage.
files='
  # files:begin
  "$exe" = "l2-game"
  "LICENSE" = "LICENSE.txt"
  "NOTICE" = "NOTICE.txt"
  "tools/run/README-player.txt" = "README.txt"
  "tools/run/privacy.txt" = "PRIVACY.txt"
  "tools/run/open-lords2.desktop" = "open-lords2.desktop"
  "tools/run/icon/open-lords2.svg" = "open-lords2.svg"
  # files:end
'

# #88: a v* tag names the files; nightlies and local builds keep the commit.
if [ "$GITHUB_REF_TYPE" = tag ] && case "$GITHUB_REF_NAME" in v*) true;; *) false;; esac; then
  build=$GITHUB_REF_NAME
else
  build=$(git tag --points-at HEAD --list 'v*' | head -n 1)
  [ -n "$build" ] || build=$(git rev-parse --short HEAD)
fi
stage="$root/dist/open-lords2.AppDir"
out="$root/dist/open-lords2-$build-x86_64.AppImage"
rm -rf "$stage"; mkdir -p "$stage"
printf '%s\n' "$files" | sed -n 's/^ *"\([^"]*\)" = "\([^"]*\)".*/\1 \2/p' | while read -r src name; do
  [ "$src" = '$exe' ] && src=$exe
  [ -f "$src" ] || { echo "missing: $src" >&2; exit 1; }
  cp "$src" "$stage/$name"
done
chmod +x "$stage/l2-game"
ln -s l2-game "$stage/AppRun"
ln -s open-lords2.svg "$stage/.DirIcon"
rm -f "$out"
ARCH=x86_64 "$tool" --no-appstream "$stage" "$out"
rm -rf "$stage"
echo "wrote $out"
