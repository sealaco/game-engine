# To do

Agreed to handle later. Read this before the engine goes into La Promo's app.

## ⚠ When La Promo's app starts using the engine
- **The engine's size on the web.** The JavaScript build (`js/engine.js`, made by wasm2js so phones'
  Hermes can run it) grows fast with every game: 22.9 MB (2.1 MB gzipped) after the word games,
  31.7 MB (2.9 MB gzipped) after the speed games, 37.5 MB (3.5 MB gzipped) after the quiz and content
  games, 50.9 MB (4.3 MB gzipped) after the twenty La Promo games that were in Mossgrid's shape
  (17 Dec 2026; `build-js.sh` took 24 minutes on the shared server), and 51.2 MB (4.3 MB gzipped) after
  the calls beyond play for fourteen of the first nineteen games (17 Dec 2026, 26 minutes; +0.3 MB). The
  same engine as WebAssembly was about 4.3 MB (0.88 MB gzipped) after the speed games, 6.0 MB (1.2 MB
  gzipped) after the quiz and content games, 7.3 MB (1.4 MB gzipped) after the twenty (+1.3 MB: Brick
  Jam's search, Half & Half's logic and the two new random generators weigh most) and is 7.3 MB
  (1.4 MB gzipped; +52 KB) now.
  La Promo's students play in the web app, and
  browsers run WebAssembly: load the `.wasm` there and keep the JavaScript build for native apps
  only (Mossgrid). Also look at loading a game's part only when it is played.
- **The JavaScript build leans on two workarounds** (`build-js.sh`, `Cargo.toml`): the bulk memory
  operations are lowered before wasm2js (binaryen 132 on npm stops on a small constant `memory.copy`;
  fixed in binaryen's main, #9406: drop the pre-step when npm has it) and serde_json reads numbers
  with `float_roundtrip`. A byte loop copies memory in the JavaScript build now where `copyWithin`
  did: not measured on a phone.
- **The same seed makes a different board than La Promo's Python.** Switch a game over at night,
  under maintenance, so no game in progress changes board. Another way, shown by 2048 in batch 5a:
  `src/pyrandom.rs` draws numbers exactly as Python's `random` does, so a game whose `make` follows
  Python's steps with it makes the very same board. Worth it only for games where a day's board must
  survive the switch.
- **Light Toggle, Mirrors, Shape Fit, Arrow Escape** were built separately in La Promo and
  Mossgrid. The contract's calls follow La Promo's Python exactly (batch 5a: `arrow_escape::contract`,
  `light_toggle::contract`, `mirrors::contract`, `shape_fit::contract`); Mossgrid's calls keep their
  own rules, which differ in boards, tie-breaks, shapes' encoding and what a result counts
  (`STATUS.md`, "The four built twice"). To decide with the user: Mossgrid moves to La Promo's rules
  (then its levels change, which `tests/mossgrid_snapshot.rs` would catch: record it again on
  purpose) or stays as it is. Brick Jam's rules already agree.

## ⚠ When Mossgrid moves to a newer engine
- **Mossgrid's download grows with every La Promo game.** It runs the JavaScript build, which was
  about 11 MB at v0.3.0 and is 51.2 MB on `main` (17 Dec 2026), most of it La Promo's games and
  contract calls Mossgrid never makes. Before Mossgrid takes a new release: build only what Mossgrid
  uses (its 32 games' calls, behind cargo features), or give Mossgrid the engine as native code (a
  new APK) instead of JavaScript. Time the phone's first start and a level's making either way.

## Not in the contract yet
- **Checks of a day that need the days around it.** `issues` reads a day against the bank it is sent
  (`content`), not the other days: a chain or equation pinned to the day (`pinned_chain`, `bad_pin`,
  `pin_changed`, `pin_skipped`, `starter_pin_changed`) and a chain played again within a week
  (`again_this_week`) stay with the caller, as the quiz games' no-repeat windows do. Worth porting only if
  the app wants them without La Promo's server.
- **Live 1v1 duels** (La Promo's games-lab `apps/api/app/games/duels/`: Buzzer Trivia, Connect
  Four, Tarneeb, Tug of War) and Mossgrid's same-Wi-Fi race: two players, one state.
