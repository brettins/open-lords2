#!/bin/sh
# package-mac.sh - the macOS download: one .app in a .dmg (#313). Sibling of
# package.ps1 (Windows) and package.sh (Linux).
#
#   tools/run/package-mac.sh [--no-build]    # -> dist/open-lords2-<tag or commit>-macos.dmg
#
# Runs on a Mac with Xcode's command line tools (lipo, codesign, hdiutil) and
# both Rust targets below. The app runs on Apple Silicon and Intel. It is signed
# ad hoc, not by a developer identity, and not notarised: README.md says how a
# player opens it. The disk image holds the files listed between `files:begin`
# and `files:end`, plus an Applications link and the app's code signature. The
# list is in package.sh's `"src" = "name"` form so that
# crates/l2-testkit/tests/package_contents.rs checks all three lists
# (CLAUDE.md rule 1: no game asset ever goes in it).
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
target=${CARGO_TARGET_DIR:-$root/target}
# 11.0 is the oldest macOS the aarch64 target runs on, so the floor for the
# joined binary; Info.plist gets the same value.
export MACOSX_DEPLOYMENT_TARGET=11.0
targets="aarch64-apple-darwin x86_64-apple-darwin"
if [ "$1" != "--no-build" ]; then
  for t in $targets; do cargo build --release -p l2-game --target "$t"; done
fi
mkdir -p "$root/dist"
exe="$root/dist/l2-game-universal"
plist="$root/dist/Info.plist"
lipo -create -output "$exe" "$target/aarch64-apple-darwin/release/l2-game" "$target/x86_64-apple-darwin/release/l2-game"
lipo "$exe" -verify_arch arm64 x86_64
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/l2-game/Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "no version in crates/l2-game/Cargo.toml" >&2; exit 1; }
sed -e "s/@VERSION@/$version/g" -e "s/@MINIMUM@/$MACOSX_DEPLOYMENT_TARGET/g" tools/run/Info.plist > "$plist"

# Source path -> name in the disk image.
files='
  # files:begin
  "$exe" = "open-lords2.app/Contents/MacOS/l2-game"
  "$plist" = "open-lords2.app/Contents/Info.plist"
  "tools/run/icon/open-lords2.icns" = "open-lords2.app/Contents/Resources/open-lords2.icns"
  "LICENSE" = "open-lords2.app/Contents/Resources/LICENSE.txt"
  "NOTICE" = "open-lords2.app/Contents/Resources/NOTICE.txt"
  "LICENSE" = "LICENSE.txt"
  "NOTICE" = "NOTICE.txt"
  "tools/run/README-player.txt" = "README.txt"
  "tools/run/privacy.txt" = "PRIVACY.txt"
  # files:end
'

# #88: a v* tag names the files; nightlies and local builds keep the commit.
if [ "$GITHUB_REF_TYPE" = tag ] && case "$GITHUB_REF_NAME" in v*) true;; *) false;; esac; then
  build=$GITHUB_REF_NAME
else
  build=$(git tag --points-at HEAD --list 'v*' | head -n 1)
  [ -n "$build" ] || build=$(git rev-parse --short HEAD)
fi
stage="$root/dist/open-lords2-macos"
out="$root/dist/open-lords2-$build-macos.dmg"
rm -rf "$stage"; mkdir -p "$stage"
printf '%s\n' "$files" | sed -n 's/^ *"\([^"]*\)" = "\([^"]*\)".*/\1 \2/p' | while read -r src name; do
  [ "$src" = '$exe' ] && src=$exe
  [ "$src" = '$plist' ] && src=$plist
  [ -f "$src" ] || { echo "missing: $src" >&2; exit 1; }
  mkdir -p "$(dirname "$stage/$name")"
  cp "$src" "$stage/$name"
done
chmod +x "$stage/open-lords2.app/Contents/MacOS/l2-game"
codesign --force --deep --sign - "$stage/open-lords2.app"
codesign --verify --deep --strict "$stage/open-lords2.app"
ln -s /Applications "$stage/Applications"
rm -f "$out"
# [I] hdiutil create can fail with "Resource busy" on a CI runner; three tries.
n=0
until hdiutil create -volname open-lords2 -srcfolder "$stage" -ov -format UDZO "$out"; do
  n=$((n + 1)); [ "$n" -lt 3 ] || exit 1; sleep 5
done
rm -rf "$stage" "$exe" "$plist"
echo "wrote $out"
