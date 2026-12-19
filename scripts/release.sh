#!/bin/sh
# Makes a release: scripts/release.sh 0.2.0
# Checks the tree is clean, sets the version (Cargo.toml, package.json and pyproject.toml: the Python wheel's), tests (the `fast-test` profile), builds the JS (the
# Mossgrid build: `build-js.sh mossgrid`, and the arcade games' WebAssembly: `build-js.sh wasm`; the full one, for La Promo, is built by hand), packs
# game-engine-<version>.tgz, commits "Release v<version>", tags it, pushes main and the tag,
# and makes the GitHub release with the tgz attached (Mossgrid installs it with its
# scripts/update-engine.sh). Needs gh with a token that can write to sealaco/game-engine:
# GH_TOKEN, or the file in SEALA_TOKEN_FILE (default: /home/dev/workspaces/charbel_d/seala_token).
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

cargo test --profile fast-test
./build-js.sh mossgrid
./build-js.sh wasm
rm -f game-engine-*.tgz
npm pack --silent >/dev/null
for f in js/engine.js js/engine.d.ts js/index.ts js/arcade.ts js/arcade-call.ts js/arcade-call.native.ts js/arcade-call.web.ts js/arcade-wasm.ts js/call.ts js/call.native.ts js/play/index.ts js/play/scenes/stage.ts; do
  tar -tzf "$TGZ" | grep -qx "package/$f" || { echo "$TGZ lacks $f" >&2; exit 1; }
done

git add Cargo.toml Cargo.lock package.json pyproject.toml
git diff --cached --quiet || git commit -q -m "Release v$V"${RELEASE_TRAILER:+ -m "$RELEASE_TRAILER"}
git tag "v$V"
git push origin main "v$V"

NOTES="game-engine $V. In Mossgrid: scripts/update-engine.sh $V"
if [ -n "$PREV" ]; then
  NOTES="$NOTES

Changes since $PREV:
$(git log --format='- %s' "$PREV..HEAD")"
else
  NOTES="$NOTES

First release."
fi
gh release create "v$V" "$TGZ" --repo "$REPO" --title "v$V" --notes "$NOTES"
echo "released v$V: https://github.com/$REPO/releases/tag/v$V"
