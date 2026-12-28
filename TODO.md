# To do

Agreed to handle later. Read this before the engine goes into La Promo's app.

## ⚠ When the Games Lab moves past 0.6.12
- **Piano's state changed in 0.6.13** (endless mode for Mossgrid): `hit` (every row) is gone; `ahead` holds the
  rows from `low` on (`ahead[0]` is row `low`'s), every row below `low` is all tapped. La Promo's scene
  (`scenes/piano.ts`) reads `s.hit[n]`: read `n < s.low ? p.rows[n] : s.ahead[n - s.low] ?? 0` instead. TypeScript
  flags it at the bump.
- **Piano is Piano Tiles from 0.6.15:** a tile can be long (`lens`, its rows) and has a note (`pitch`); `last` is the
  row tapped last (the note to play). From 0.6.16 row 0 starts on the bottom row (`h - row_h - n * row_h + pos`) and
  the board stays still until it is tapped. Mossgrid's `piano.ts` scene and its sound (`arcadeSounds/rules.ts`) show
  how.
- **Ninja Chop's cut fruit keeps the blade's line from 0.6.15** (`blade`: its way and where it passed the middle):
  Mossgrid's `ninja.ts` cuts the fruit along it.

## ⚠ When La Promo's app starts using the engine
- **The engine's size on the web.** The package holds Mossgrid's calls (`js/engine-wasm.ts`) and the arcade games
  (`js/arcade-wasm.ts`), as WebAssembly. La Promo's own calls (`promo`) are in neither: `build-js.sh` needs a third
  build for them then (about 7 MB of WebAssembly, 1.4 MB gzipped, at v0.4.0).
- **The same seed makes a different board than La Promo's Python.** Switch a game over at night,
  under maintenance, so no game in progress changes board. Another way, shown by 2048 in batch 5a:
  `src/pyrandom.rs` draws numbers exactly as Python's `random` does, so a game whose `make` follows
  Python's steps with it makes the very same board. Worth it only for games where a day's board must
  survive the switch.
- **Light Toggle, Mirrors, Shape Fit, Arrow Escape** were built separately in La Promo and
  Mossgrid; the user decided on 17 Dec 2026 that Mossgrid plays La Promo's rules, and engine 0.4.0 has
  only those (the contract's calls, `STATUS.md` "The four built twice, now once"). Mossgrid's levels for
  them are other boards now (a player's finished level numbers stay). Brick Jam's rules already agree.

## When Mossgrid moves to a newer engine
- **No JavaScript build since 28 Dec 2026.** Phones run the native library; the plain-JavaScript engine (wasm2js,
  23.7 MB) was left for the web and Mossgrid's scripts only, and Metro needed 3.6 GB to read it. WebAssembly took its
  place (3 MB in base64), with the same answers.
- **Dailies are made on the phone; node's timings of v0.5.0** (Mossgrid JavaScript build, a shared server under load
  of about 8, 60 days at each level, milliseconds, median / 95th / worst of the runs): Slitherlink level 1: 1 / 5 / 13,
  25: 4 / 34 / 111, 50: 33 / 75 / 137; Nurikabe 1: 3 / 34 / 191, 25: 10 / 45 / 102, 50: 17 / 64 / 132; Fillomino
  1: 1 / 8 / 10, 25: 1 / 13 / 19, 50: 21 / 44 / 178. The first call of a fresh instance costs 130 to 400 ms on any
  game (the JavaScript warming up; Nurikabe and Fillomino level 50 sometimes 700 to 1000 ms under load). Of the six
  La Promo games, the slowest are Trace (level 50: 22 / 81 / 121) and Equation (level 50: 29 / 74 / 132). A phone's
  Hermes is slower than node: **time dailies on a phone**, and if they are too slow cap the sizes (Slitherlink 8 × 8,
  Nurikabe 8 × 8, Fillomino 9 × 9 and Trace's 12 paths are the caps now) or make a day's board ahead. Making all 50
  levels of the nine games takes 6.5 s in node (`update-engine.sh`'s `make-levels`).
- **Mossgrid's three logic puzzles are not shaped by hand.** Their boards are random and checked for one solution
  (`tests/new_logic.rs`); the hardest ones ask for little guessing by the solvers. Real hardness (techniques a person
  needs) isn't measured; look at the first levels on a phone and tune `level_row` in `src/slitherlink.rs`,
  `src/nurikabe.rs` and `src/fillomino.rs`.
- **La Promo's CRM would warn `best_score` on the gentle levels** of Lone Tile and Missing Piece (3 to 5 rounds can't
  reach 1,000 points): points are La Promo's and Mossgrid has none. Every other check of La Promo's own settings
  classes passes for all 50 levels of the six games.

## Not in the contract yet
- **Checks of a day that need the days around it.** `issues` reads a day against the bank it is sent
  (`content`), not the other days: a chain or equation pinned to the day (`pinned_chain`, `bad_pin`,
  `pin_changed`, `pin_skipped`, `starter_pin_changed`) and a chain played again within a week
  (`again_this_week`) stay with the caller, as the quiz games' no-repeat windows do. Worth porting only if
  the app wants them without La Promo's server.
- **Live 1v1 duels** (La Promo's games-lab `apps/api/app/games/duels/`: Buzzer Trivia, Connect
  Four, Tarneeb, Tug of War) and Mossgrid's same-Wi-Fi race: two players, one state.

## Next arcade games (after Play Us)

Play Us (the "Playus" group-challenge app) has about 30 one-minute games. Nineteen are built (`src/arcade.rs`:
Tower Stack, Knife Throw, Time's Up, Snake, Brick Breaker, Zig Zag, Lane Rush, Rope Jump, Ramp Roll, Magnet Mess,
Piano, Ninja Chop, Keep Up, Tilt Lab, Rhythm, Sword Balance, Trampbox, Slot Sprint, Jumpy). Eight are close to games La
Promo already has (Quick Maths, Telephone, Swipe Fast, Speedgolf and Hole Rush, Memory, Grid Recall, Reaction Grid,
Trace): La Promo won't add them, nor Pí (its digits can be copied). The rest are left, to pick from. There is no
official list: the names come from an unofficial fan practice site (github.com/byalexjaime2-debug/Play-us), the App
Store page and reviews.
A \* marks a game whose rules that site guessed from its name: check Play Us itself before building it. A still sketch of each, on the app's own background: `design/next-arcade-games.html`.

- **Timing**
  - **Rope Jump** (built, `src/rope_jump.rs`): tap to jump a turning rope, faster and faster.
  - **Park It\*:** a car rolls in; brake so it stops inside the spot.
  - **Dice Roll\*:** stop a rolling die on the target face.
  - **Rhythm** (built, `src/rhythm.rs`): tap each circle as its ring closes in, on the beat, faster and faster.
- **Arcade**
  - **Lane Rush** (built, `src/lane_rush.rs`): tap a side to change lane and dodge the cars.
  - **Jumpy** (built, `src/jumpy.rs`): bounce from platform to platform, steering left and right (it speeds up and coasts); some slide, some crumble, some carry a spring; coins float between them.
  - **Slot Sprint** (built, `src/slot_sprint.rs`): hold to accelerate, let go to brake, two laps of a slot-car track without flying off a bend.
  - **Keep Up** (built, `src/keep_up.rs`): tap the falling ball to kick it up, steering it by where on it you tap; it gets heavier.
  - **Trampbox** (built, `src/trampbox.rs`): slide a bouncing ball onto each yellow block, faster and narrower.
  - **Ballracer\*:** steer a ball down a track.
  - **Anchors\*:** swing from anchor to anchor, letting go to fly to the next.
  - **Ramp Roll** (built, `src/ramp_roll.rs`): roll on, dodge the holes and jump the ramp (new in Play Us).
  - **Magnet Mess** (built, `src/magnet_mess.rs`): dodge the magnets for 30 seconds (new in Play Us).
- **Skill**
  - **Sword Balance** (built, `src/sword_balance.rs`): keep a sword balanced on a fingertip, in gusts of wind.
  - **Tilt Lab** (built, `src/tilt_lab.rs`): tilt the phone to roll a ball to the goal around the holes (a drag where there is no motion sensor).
- **Reflex**
  - **Piano** (built, `src/piano.rs`): tap only the black tiles as they come down.
  - **Ninja Chop** (built, `src/ninja_chop.rs`): slice the fruit, never a bomb.
  - **Arrow Wall\*:** tap the arrows that point the asked way.
- **Brain**
  - **Pí:** type as many digits of π as you can.
- **Named but unknown** (seen only by name in TikTok videos): React!, Kenney's Race, SpeedGolf 2.

Each new one is a game in `src/arcade.rs`'s pattern (a 5 ms tick, whole numbers, `check` replaying the input log,
`solve` a computer player), then each app's scene (its own drawing), La Promo's game package and
Mossgrid's level (README: "The arcade games").
