# Game engine

Every game's rules, written once in Rust, for La Promo and Mossgrid: puzzle makers, solvers and checks, each matched against the server's Python version. Built to plain JavaScript for the apps (`./build-js.sh` → `js/engine.js`, typed in `js/index.ts`); one JSON call per action (`{"fn": "seeds.check", "args": {…}}`).

- **Python:** `maturin build --profile python` builds the wheel for La Promo's server (`target/wheels/`, PyO3 module `game_engine` with `call(request: str) -> str`, the same JSON call, behind the `python` feature: the wasm build is unchanged)
- **Test:** `cargo test --release` (parity with Python from `tests/fixtures/`; the games on `CONTRACT.md`'s calls are in `tests/contract/`; `tests/mossgrid_snapshot.rs` wants Mossgrid's answers byte for byte what they were: record it again only on purpose)
- **Refresh the fixtures:** `tests/make_fixtures.py` needs a La Promo checkout: run it from La Promo's `apps/api` with its venv (`PYTHONPATH=. uv run python /path/to/game-engine/tests/make_fixtures.py [game …]`, the games named are the only ones written)
- **Games with no Python original** (Sudoku, Nut Sort, Block Fill, Kakuro, Dominoes, Futoshiki, Skyscrapers, Hitori, Rectangles, Tents, Mosaic; and Mossgrid's own Arrow Escape, Light Toggle, Mirrors, Shape Fit and Brick Jam rules: La Promo's versions are in `tests/contract/` against its Python): self-checked in `tests/new_games.rs` (every level solvable, one solution where claimed, the par the true fewest moves where there is one; each test prints how long boards take to make)
- **What every game offers and where each one stands:** `CONTRACT.md` and `STATUS.md` (bridges is the example to copy)
- **Games ported, games still to port, and the porting steps:** `design/STATUS.md` in the Mossgrid repo (sealaco/mossgrid)
- **Release:** `scripts/release.sh 0.2.0` tests, builds, packs, tags `v0.2.0` and makes a GitHub release with `game-engine-0.2.0.tgz` (the package Mossgrid installs). `js/engine.js` is a build output, not in git: it is only inside the package.
- Needs Rust with the `wasm32-unknown-unknown` target; on this server the C linker is Zig (`~/.cargo/config.toml`).
