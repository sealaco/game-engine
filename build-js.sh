#!/bin/sh
# Builds the engine for JavaScript as WebAssembly, base64 in a file each (so a bundle holds it, with nothing to fetch).
# A phone runs neither for its puzzles: it has the native library (scripts/build-android.sh). Needs Rust with the
# wasm32 target.
#
#   ./build-js.sh            both
#   ./build-js.sh mossgrid   js/engine-wasm.ts: Mossgrid's calls (`--features mossgrid,arcade`), for Mossgrid on the
#                            web and its scripts (`js/call.ts`)
#   ./build-js.sh arcade     js/arcade-wasm.ts: the arcade games alone, for the web and the games' web view on a phone
#                            (`js/arcade-call.web.ts`, `js/play/`)
#   DRAFT=1 ./build-js.sh …  quick and larger, to try a change; a release builds it whole
set -e
[ -z "$DRAFT" ] || export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_INCREMENTAL=true
cd "$(dirname "$0")"
V="$(node -p 'require("./package.json").version')"
BUILT=target/wasm32-unknown-unknown/release/game_engine.wasm

# build <features> <file> <what it is>
build() {
  cargo build --release --target wasm32-unknown-unknown --no-default-features --features "$1"
  if [ -n "$DRAFT" ]; then cp "$BUILT" "$BUILT.small"; else npx -y -p binaryen@latest wasm-opt "$BUILT" -Oz -o "$BUILT.small"; fi
  {
    echo "// $3 as WebAssembly (game-engine $V, \`./build-js.sh\`), base64. Generated."
    printf "export const WASM =\n  '"
    base64 -w0 "$BUILT.small"
    printf "'\n"
  } > "$2"
  rm "$BUILT.small"
}
mossgrid() { build mossgrid,arcade js/engine-wasm.ts "Mossgrid's calls"; }
arcade() { build arcade js/arcade-wasm.ts "The arcade games"; }
case "${1:-both}" in
  both) mossgrid; arcade ;;
  mossgrid) mossgrid ;;
  arcade) arcade ;;
  *) echo "usage: ./build-js.sh [mossgrid|arcade]" >&2; exit 1 ;;
esac
