# What every game in the engine offers

The engine holds a game's **rules** and nothing else, so La Promo's server, La Promo's app and
Mossgrid run the same code. Screens, animations, the clock, points, saving and anything on the
network stay with the caller.

## In the engine, per game
Each call is `{"fn": "<game>.<call>", "args": {…}}` → `{"ok": …}`; a malformed call (a missing or
wrong argument, a puzzle that doesn't hold together) is `{"error": "…"}`.

| Call | What it does | La Promo's Python today |
| --- | --- | --- |
| `<game>.make {seed, settings, content?}` | The puzzle, secrets included, from a seed and the game's settings (La Promo's field names; a field left out takes La Promo's default). `content` is whatever the caller supplies: words, a bank of sets, a day's prompts. | `generate` |
| `<game>.start {puzzle}` | A new play's state. | `new_state` |
| `<game>.view {puzzle, state}` | What the player may see: no secrets. | `public_view` |
| `<game>.move {puzzle, state, move, elapsed_ms?}` | A step game's move: `{state, answer, finished, pause_ms}`, or `{error: {code, message}}` when the rules refuse it (the call itself worked). Time comes in as a number; the engine never reads a clock. `pause_ms` is time the caller takes off the game's clock (an answer showing off the clock). | `move` |
| `<game>.check {puzzle, answers, taps?}` | A submit game's answers, item by item; `valid` says the answers have the shape the puzzle asks for (anything else counts as nothing, as in La Promo). | `score`'s checking part |
| `<game>.result {puzzle, state}` | Raw facts for scoring: solved, found, mistakes, rounds right, the times of each answer. **Points are the caller's.** | `score`'s inputs |
| `<game>.reveal {puzzle, state}` | The end card's data (a solution, the answers). | `reveal` |
| `<game>.solve {puzzle}` | Where a game has one: a solution and its fewest moves (the par). | the game's solver |
| `<game>.hint {puzzle, state, key, …}` | Where a game has hints: `{state, hint}` with the hint recorded in the state, or `{error}`. What a hint costs, when it unlocks and how many are allowed stay the caller's. | `give_hint` |

A game offers the calls its La Promo version has (a call a game doesn't offer is "no function").
Mossgrid's conveniences stay beside them: `level`, `daily`, `stars`. A game may add a call of its own
where its La Promo version needs one the table doesn't name (`liftoff.ask`, the question for the
AI judge; `link_chain.problems`, why a chain can't play): `STATUS.md` says which.

### Step games and submit games
- **Step** (La Promo `Mode.steps`): the state grows through `move`; `result` reads it.
- **Submit** (La Promo `Mode.submit`: the app plays alone and sends its answers at the end): the
  state is `{answers}`, what the player has handed in; `check` marks them item by item and `result`
  counts them (both read the answers as La Promo's `score` does, so a malformed list is no taps).
  A submit game may also offer `move` when an app plays it tap by tap (Bridges for Mossgrid): the
  state is the same.

### Rules every call follows
- **The puzzle is self-contained.** `make` puts into it every number the later calls need (a
  clock, the lives, the table size), so `view`, `move`… take only `{puzzle, state}`. Where La
  Promo's content already has a key, the puzzle has it with the same name and shape; the keys the
  engine adds are listed in `STATUS.md`'s notes and in the game's `Puzzle` struct.
- **The caller's own keys.** The state is the engine's; a caller that keeps points or hints beside
  it merges the answer's `state` over its own keys. A state or puzzle that doesn't fit (a number
  out of range, a list of the wrong length) is a malformed call.
- **Refusals** carry La Promo's codes (`game_finished`, `invalid_move`, `too_early`, …).
- **Points never.** The answer and the facts carry what points are computed from (the times of
  answers, rights and wrongs, streaks), not points. Where La Promo ends a game by its points (Flip
  Arrows at 1,000), the engine's `finished` doesn't know: the caller ends it.
- **Randomness is the seed's.** The same seed and settings make the same puzzle. The engine has its
  own random numbers: a board from a seed differs from La Promo's, the rules on the same board
  don't.

## Never in the engine
A clock, randomness without the seed, network, files, screens, points formulas, saving.

## Proving it matches La Promo
For every game La Promo has, `tests/make_fixtures.py` (run from La Promo's `apps/api`) records the
Python's answers on many puzzles and moves into `tests/fixtures/<game>.json`; a Rust test replays
them and must agree exactly. Boards made from the same seed differ (the engine has its own random
numbers): the rules on the same puzzle must not.

## Example: bridges
`src/bridges.rs` is the pattern: its `Settings`, `Board` (the puzzle), `State` and `impl Game for
Bridges` (the trait and the JSON plumbing are `src/game.rs`; the game's `call` is registered in
`contract_call` in `src/lib.rs`). `tests/contract/bridges.rs` replays `tests/fixtures/bridges_play.json`
(recorded by `bridges_play()` in `tests/make_fixtures.py`) and checks what the game promises of its
puzzles; `js/index.ts` has the typed calls. Adding a game: write its `impl Game`, one line in
`contract_call`, a `<game>_play()` in `make_fixtures.py`, a `tests/contract/<game>.rs`, its types in
`js/index.ts` and its row in `STATUS.md`.

The table of games and what each one has is `STATUS.md`.
