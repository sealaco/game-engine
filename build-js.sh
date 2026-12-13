#!/bin/sh
# Builds the engine for the apps: Rust → WebAssembly → plain JS (js/engine.js), which runs on
# phones (Hermes has no WebAssembly) and on the web. Needs Rust with the wasm32 target.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
npx -y -p binaryen@latest wasm2js target/wasm32-unknown-unknown/release/games_engine.wasm -Oz -o js/engine.js
