#!/bin/sh
# Builds the engine for the apps: Rust → WebAssembly → plain JS (js/engine.js), which runs on
# phones (Hermes has no WebAssembly) and on the web. Needs Rust with the wasm32 target.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
WASM=target/wasm32-unknown-unknown/release/game_engine.wasm
# wasm2js (binaryen 132) stops on an assertion when its own optimizer turns a `memory.copy` of a
# few constant bytes (a `String` from an 8-byte literal) into an unaligned load and store; the
# fix (binaryen #9406) isn't on npm yet. So the bulk memory operations are lowered to plain wasm
# first (a call that copies and fills in a loop).
npx -y -p binaryen@latest wasm-opt "$WASM" --llvm-memory-copy-fill-lowering -o target/wasm32-unknown-unknown/release/game_engine_js.wasm
npx -y -p binaryen@latest wasm2js target/wasm32-unknown-unknown/release/game_engine_js.wasm -Oz -o js/engine.js
