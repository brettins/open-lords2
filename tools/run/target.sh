# Sourced by play.sh and play-latest.sh (#280): where a person's builds go, and the file
# beside a binary that names the commit it was built from.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/lords2-target}"
stamp_of() { echo "$CARGO_TARGET_DIR/$1/l2-game.commit"; }
