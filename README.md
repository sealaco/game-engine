# Games engine

Every game's rules, written once in Rust, for LaPromo and Mossgrid: puzzle makers, solvers and checks, each matched against the server's Python version. Built to plain JavaScript for the apps (`./build-js.sh` → `js/engine.js`, typed in `js/index.ts`); one JSON call per action (`{"fn": "seeds.check", "args": {…}}`).

- **Test:** `cargo test --release` (parity with Python from `tests/fixtures/`; refresh them with `tests/make_fixtures.py`, run from `apps/api`)
- **Games ported, games still to port, and the porting steps:** `design/pocket-puzzles/STATUS.md`
- Needs Rust with the `wasm32-unknown-unknown` target; on this server the C linker is Zig (`~/.cargo/config.toml`).
