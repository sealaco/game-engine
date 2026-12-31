#!/bin/sh
# Makes a release: scripts/release.sh 0.2.0
# Checks the tree is clean, sets the version (Cargo.toml, package.json and pyproject.toml: the Python wheel's), tests (the `fast-test` profile), builds the
# WebAssembly (`build-js.sh`: Mossgrid's calls, and the arcade games alone), the Android native
# library (scripts/build-android.sh) and the Python wheel (maturin), packs game-engine-<version>.tgz, commits
# "Release v<version>", tags it, pushes main and the tag, and makes the GitHub release with the tgz and the wheel
# attached: the apps install them from the release's address (README: "Using it"). When no Rust changed since the
# last release (src/, tests/, the build script, Cargo's and the wheel's settings), it neither tests nor builds again:
# the WebAssembly, the Android library and the wheel are the last release's (the Android library is built
# if that release has none or scripts/build-android.sh changed; FULL=1 builds everything anyway).
# Needs gh with a token that can write to sealaco/game-engine:
# GH_TOKEN, or the file in SEALA_TOKEN_FILE (default: /home/dev/workspaces/charbel_d/seala_token).
# TESTED=<commit> (optional) skips the tests when src/ and tests/ are as they were at that commit, where they passed.
# RELEASE_TRAILER (optional) is added to the release commit's message (a Co-Authored-By line).
set -e
cd "$(dirname "$0")/.."

V="$1"
case "$V" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "usage: scripts/release.sh <version>   e.g. 0.2.0" >&2; exit 1 ;;
esac
REPO=sealaco/game-engine
TGZ="game-engine-$V.tgz"

[ "$(git branch --show-current)" = main ] || { echo "not on main" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "the tree is not clean: commit or stash first" >&2; exit 1; }
git rev-parse -q --verify "refs/tags/v$V" >/dev/null && { echo "tag v$V already exists" >&2; exit 1; }

if [ -z "$GH_TOKEN" ]; then
  GH_TOKEN="$(cat "${SEALA_TOKEN_FILE:-/home/dev/workspaces/charbel_d/seala_token}")"
  export GH_TOKEN
fi
PREV="$(git describe --tags --abbrev=0 2>/dev/null || true)"

# the version, in both files (cargo test below updates Cargo.lock)
sed -i '0,/^version = ".*"/s//version = "'"$V"'"/' Cargo.toml
npm pkg set version="$V" >/dev/null
sed -i '0,/^version = ".*"/s//version = "'"$V"'"/' pyproject.toml

# Whether the Rust changed since the last release: its sources, tests and build script, and Cargo's and the wheel's
# settings beyond their version.
rust_changed() {
  [ -n "$FULL" ] || [ -z "$PREV" ] && return 0
  git diff --quiet "$PREV" HEAD -- src tests build-js.sh || return 0
  git diff -U0 "$PREV" HEAD -- Cargo.toml Cargo.lock pyproject.toml | grep -E '^[+-][^+-]' | grep -qvE '^[+-]version = "' && return 0
  return 1
}

rm -f target/wheels/game_engine-*.whl
if rust_changed; then
  # TESTED=<commit>: its tests all passed, and nothing they cover changed since
  if [ -n "$TESTED" ] && git diff --quiet "$TESTED" HEAD -- src tests; then
    echo "tested at $TESTED"
  else
    cargo test --profile fast-test
  fi
  ./build-js.sh
  scripts/build-android.sh
  CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" nice -n 19 maturin build --profile python
  WHEEL="$(ls target/wheels/game_engine-"$V"-*.whl)"
  BUILT="Built from this release's Rust."
else
  # the last release's built files, unchanged (the same Rust)
  LAST="$(mktemp -d)"
  gh release download "$PREV" --repo "$REPO" -p "game-engine-*.tgz" -p "game_engine-*.whl" -D "$LAST"
  tar -xzf "$LAST"/game-engine-*.tgz -C "$LAST"
  cp "$LAST/package/js/engine-wasm.ts" "$LAST/package/js/arcade-wasm.ts" js/
  # the Android library too, unless the last release has none or its build script changed: then it alone is built
  if [ -d "$LAST/package/android/src/main/jniLibs" ] && git diff --quiet "$PREV" HEAD -- scripts/build-android.sh; then
    rm -rf android/src/main/jniLibs
    cp -r "$LAST/package/android/src/main/jniLibs" android/src/main/
  else
    scripts/build-android.sh
  fi
  mkdir -p target/wheels
  cp "$LAST"/game_engine-*.whl target/wheels/
  WHEEL="$(ls target/wheels/game_engine-*.whl)"
  rm -rf "$LAST"
  BUILT="No Rust changed since $PREV: the WebAssembly, the Android library and the Python wheel ($(basename "$WHEEL")) are its own."
fi
rm -f game-engine-*.tgz
npm pack --silent >/dev/null
for f in js/engine-wasm.ts js/wasm.ts js/index.ts js/arcade.ts js/arcade-call.ts js/arcade-call.web.ts js/arcade-wasm.ts js/call.ts js/call.native.ts js/arcade-call.native.ts js/play/index.ts expo-module.config.json android/build.gradle android/src/main/jniLibs/arm64-v8a/libgame_engine.so android/src/main/jniLibs/armeabi-v7a/libgame_engine.so; do
  tar -tzf "$TGZ" | grep -qx "package/$f" || { echo "$TGZ lacks $f" >&2; exit 1; }
done

git add Cargo.toml Cargo.lock package.json pyproject.toml
git diff --cached --quiet || git commit -q -m "Release v$V"${RELEASE_TRAILER:+ -m "$RELEASE_TRAILER"}
git tag "v$V"
git push origin main "v$V"

NOTES="game-engine $V. JavaScript (and Android, by autolinking): \`npm install https://github.com/$REPO/releases/download/v$V/$TGZ\`. Python: \`uv add https://github.com/$REPO/releases/download/v$V/$(basename "$WHEEL")\`

$BUILT"
if [ -n "$PREV" ]; then
  NOTES="$NOTES

Changes since $PREV:
$(git log --format='- %s' "$PREV..HEAD")"
else
  NOTES="$NOTES

First release."
fi
gh release create "v$V" "$TGZ" "$WHEEL" --repo "$REPO" --title "v$V" --notes "$NOTES"
echo "released v$V: https://github.com/$REPO/releases/tag/v$V"
