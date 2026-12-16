# What every game in the engine offers

The engine holds a game's **rules** and nothing else, so La Promo's server, La Promo's app and
Mossgrid run the same code. Screens, animations, the clock, points, saving and anything on the
network stay with the caller.

## In the engine, per game
| Call | What it does | La Promo's Python today |
| --- | --- | --- |
| `<game>.make {seed, settings, content?}` | The puzzle, secrets included, from a seed and the game's settings (La Promo's field names). `content` is whatever the caller supplies: words, questions, photos' answers. | `generate` |
| `<game>.start {puzzle}` | A new play's state. | `new_state` |
| `<game>.view {puzzle, state}` | What the player may see: no secrets. | `public_view` |
| `<game>.move {puzzle, state, move, elapsed_ms?}` | A step game's move: `{state, answer, finished}` or `{error: {code, message}}`. Time comes in as a number; the engine never reads a clock. | `move` |
| `<game>.check {puzzle, answers, taps?}` | A submit game's answers, item by item. | `score`'s checking part |
| `<game>.result {puzzle, state}` | Raw facts for scoring: solved, moves, mistakes, items right, share cleared. **Points are the caller's.** | `score`'s inputs |
| `<game>.reveal {puzzle, state}` | The end card's data (a solution, the answers). | `reveal` |
| `<game>.solve {puzzle}` | Where a game has one: a solution and its fewest moves (the par). | the game's solver |

Mossgrid's conveniences stay beside them: `level`, `daily`, `stars`.

## Never in the engine
A clock, randomness without the seed, network, files, screens, points formulas, saving.

## Proving it matches La Promo
For every game La Promo has, `tests/make_fixtures.py` (run from La Promo's `apps/api`) records the
Python's answers on many puzzles and moves into `tests/fixtures/<game>.json`; a Rust test replays
them and must agree exactly. Boards made from the same seed differ (the engine has its own random
numbers): the rules on the same puzzle must not.

The table of games and what each one has is `STATUS.md`.
