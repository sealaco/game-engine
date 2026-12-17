# To do

Agreed to handle later. Read this before the engine goes into La Promo's app.

## ⚠ When La Promo's app starts using the engine
- **The engine's size on the web.** The JavaScript build (`js/engine.js`, made by wasm2js so phones'
  Hermes can run it) grows fast with every game: 22.9 MB (2.1 MB gzipped) after the word games,
  31.7 MB (2.9 MB gzipped) after the speed games, 37.5 MB (3.5 MB gzipped) after the quiz and content
  games, 17 Dec 2026. The same engine as WebAssembly was about 4.3 MB (0.88 MB gzipped) after the speed
  games and is 6.0 MB (1.2 MB gzipped) now (+1.7 MB for the seventeen quiz and content games).
  La Promo's students play in the web app, and
  browsers run WebAssembly: load the `.wasm` there and keep the JavaScript build for native apps
  only (Mossgrid). Also look at loading a game's part only when it is played.
- **The JavaScript build leans on two workarounds** (`build-js.sh`, `Cargo.toml`): the bulk memory
  operations are lowered before wasm2js (binaryen 132 on npm stops on a small constant `memory.copy`;
  fixed in binaryen's main, #9406: drop the pre-step when npm has it) and serde_json reads numbers
  with `float_roundtrip`. A byte loop copies memory in the JavaScript build now where `copyWithin`
  did: not measured on a phone.
- **The same seed makes a different board than La Promo's Python.** Switch a game over at night,
  under maintenance, so no game in progress changes board.
- **Light Toggle, Mirrors, Shape Fit, Arrow Escape** were built separately in La Promo and
  Mossgrid: La Promo's rules are the reference, as for Brick Jam (to confirm with the user).

## Not in the contract yet
- **Live 1v1 duels** (La Promo's games-lab `apps/api/app/games/duels/`: Buzzer Trivia, Connect
  Four, Tarneeb, Tug of War) and Mossgrid's same-Wi-Fi race: two players, one state.
