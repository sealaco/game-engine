# To do

Agreed to handle later. Read this before the engine goes into La Promo's app.

## ⚠ When La Promo's app starts using the engine
- **The engine's size on the web.** The JavaScript build (`js/engine.js`, made by wasm2js so phones'
  Hermes can run it) was 22.9 MB (2.1 MB gzipped) on 16 Dec 2026, and grows with every game. The same
  engine as WebAssembly was 4.2 MB (0.86 MB gzipped). La Promo's students play in the web app, and
  browsers run WebAssembly: load the `.wasm` there and keep the JavaScript build for native apps
  only (Mossgrid). Also look at loading a game's part only when it is played.
- **The same seed makes a different board than La Promo's Python.** Switch a game over at night,
  under maintenance, so no game in progress changes board.
- **Light Toggle, Mirrors, Shape Fit, Arrow Escape** were built separately in La Promo and
  Mossgrid: La Promo's rules are the reference, as for Brick Jam (to confirm with the user).

## Not in the contract yet
- **Live 1v1 duels** (La Promo's games-lab `apps/api/app/games/duels/`: Buzzer Trivia, Connect
  Four, Tarneeb, Tug of War) and Mossgrid's same-Wi-Fi race: two players, one state.
