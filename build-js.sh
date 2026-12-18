#!/bin/sh
# Builds the engine for the apps: Rust → WebAssembly → plain JS (js/engine.js), which runs on
# phones (Hermes has no WebAssembly) and on the web. Needs Rust with the wasm32 target.
#
#   ./build-js.sh            the full engine (the default cargo features: every game's calls)
#   ./build-js.sh full       the same
#   ./build-js.sh mossgrid   only what Mossgrid calls (`--no-default-features --features mossgrid,arcade`):
#                            its own calls for its games, La Promo's rules for the ten games it plays
#                            by them and the arcade games; about a third of the size, and what
#                            `scripts/release.sh` packs
#   ./build-js.sh arcade     the arcade games alone (`--no-default-features --features arcade`), with
#                            `js/arcade.ts` their typed calls: what La Promo's Games Lab plays them with
#
# OUT=path ./build-js.sh …   writes the JS there instead of js/engine.js (to keep both builds)
set -e
cd "$(dirname "$0")"
case "${1:-full}" in
  full) FEATURES="" ;;
  mossgrid) FEATURES="--no-default-features --features mossgrid,arcade" ;;
  arcade) FEATURES="--no-default-features --features arcade" ;;
  *) echo "usage: ./build-js.sh [full|mossgrid|arcade]" >&2; exit 1 ;;
esac
OUT="${OUT:-js/engine.js}"
# shellcheck disable=SC2086
cargo build --release --target wasm32-unknown-unknown $FEATURES
WASM=target/wasm32-unknown-unknown/release/game_engine.wasm
# wasm2js (binaryen 132) stops on an assertion when its own optimizer turns a `memory.copy` of a
# few constant bytes (a `String` from an 8-byte literal) into an unaligned load and store; the
# fix (binaryen #9406) isn't on npm yet. So the bulk memory operations are lowered to plain wasm
# first (a call that copies and fills in a loop).
npx -y -p binaryen@latest wasm-opt "$WASM" --llvm-memory-copy-fill-lowering -o target/wasm32-unknown-unknown/release/game_engine_js.wasm
npx -y -p binaryen@latest wasm2js target/wasm32-unknown-unknown/release/game_engine_js.wasm -Oz -o "$OUT"
