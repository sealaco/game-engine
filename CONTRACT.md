# What every game in the engine offers

The engine holds a game's **rules** and nothing else, so La Promo's server, La Promo's app and
Mossgrid run the same code. Screens, animations, the clock, points, saving and anything on the
network stay with the caller.

## In the engine, per game
Each call is `{"fn": "<game>.<call>", "args": {…}}` → `{"ok": …}`; a malformed call (a missing or
wrong argument, a puzzle that doesn't hold together) is `{"error": "…"}`.

| Call | What it does | La Promo's Python today |
| --- | --- | --- |
| `<game>.make {seed, settings, content?}` | The puzzle, secrets included, from a seed and the game's settings (La Promo's field names; a field left out takes La Promo's default). `content` is whatever the caller supplies: words, a bank of sets, a day's prompts, **a day as La Promo's `generate` builds it** (the quiz games: its questions, photos or pairs, in the day's order). | `generate` |
| `<game>.start {puzzle}` | A new play's state. | `new_state` |
| `<game>.view {puzzle, state}` | What the player may see: no secrets. | `public_view` |
| `<game>.move {puzzle, state, move, elapsed_ms?}` | A step game's move: `{state, answer, finished, pause_ms}`, or `{error: {code, message}}` when the rules refuse it (the call itself worked). Time comes in as a number; the engine never reads a clock. `pause_ms` is time the caller takes off the game's clock (an answer showing off the clock; negative: time put on it, a skip's penalty). | `move` |
| `<game>.check {puzzle, answers, taps?}` | A submit game's answers, item by item; `valid` says the answers have the shape the puzzle asks for (anything else counts as nothing, as in La Promo). | `score`'s checking part |
| `<game>.result {puzzle, state}` | Raw facts for scoring: solved, found, mistakes, rounds right, the times of each answer. **Points are the caller's.** | `score`'s inputs |
| `<game>.reveal {puzzle, state}` | The end card's data (a solution, the answers). | `reveal` |
| `<game>.solve {puzzle}` | Where a game has one: a solution and its fewest moves (the par). | the game's solver |
| `<game>.hint {puzzle, state, key, …}` | Where a game has hints: `{state, hint}` with the hint recorded in the state, or `{error}`. What a hint costs, when it unlocks and how many are allowed stay the caller's. | `give_hint` |

A game offers the calls its La Promo version has (a call a game doesn't offer is "no function").
Mossgrid's conveniences stay beside them: `level`, `daily`, `stars`. **The call names are La Promo's game keys**
(`pixel_art.make`, `crowns.move`, `sun_moon.view`, `beirut_traffic.check`); the four games Mossgrid names otherwise
(`nonogram`, `seeds`, `half_half`, `unjam`) keep their own names for Mossgrid's calls. Where a game keeps Mossgrid's own
call under a name the contract uses too (`mini_golf.make {seed, many}`, `light_up.check {size, cells, bulbs}`,
`tube_sort.solve {tubes, budget}`, `waterworks.hint {…}`, `make_24.check {answer, numbers…}`…), the contract's form is told
apart by what it carries: `make` has `settings`, the others have `puzzle`; Mossgrid's answers never change
(`tests/mossgrid_snapshot.rs` holds their snapshot). A game may add a call of its own
where its La Promo version needs one the table doesn't name (`liftoff.ask`, the question for the
AI judge; `link_chain.problems`, why a chain can't play): `STATUS.md` says which. The hooks every game may
have beside play (`timing`, `hints`, `waits`, `copy`, `issues`) are under "Beyond play" below.

### Builds
Cargo features pick what a build holds (`Cargo.toml`, `README.md`): `mossgrid` is Mossgrid's own calls, `promo` the contract's calls for every game; the default is both. Ten games are in every build, because Mossgrid plays them by the contract's rules: Arrow Escape, Light Toggle, Mirrors and Shape Fit (since 0.4.0) and Lone Tile, Triples, Missing Piece, What Comes Next, Equation and Trace (since 0.5.0). Safe Sweep's contract calls are in every build too (since 0.5.1): Mossgrid's `safe_sweep.level` board is La Promo's day once it has a clock, lives and `chording`, and Mossgrid plays it with `start`, `move` and `result`. Mossgrid's `level {level}` and `daily {day, like}` for them return `{puzzle, …}`, the contract's puzzle made from the level's seed and settings (`STATUS.md`, "The four built twice, now once" and "The six more La Promo games Mossgrid plays"), with what clears the level (`goal`, `need`) and the game's clock (`time_limit_s`) beside it where the game has them; it plays on with `start`, `move` and `result`. A call a build doesn't hold is "no function".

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
- **Refusals** carry La Promo's codes (`game_finished`, `invalid_move`, `too_early`, …). A refusal after which La Promo
  still keeps a state (Make 24 counts a wrong answer) carries it as `error.state`: the caller keeps it.
- **Points never.** The answer and the facts carry what points are computed from (the times of
  answers, rights and wrongs, streaks), not points. Where La Promo ends a game by its points (Flip
  Arrows at 1,000), the engine's `finished` doesn't know: the caller ends it.
- **Time comes in, never out.** `elapsed_ms` is the clock less what the moves before took off (their
  `pause_ms`); a game's windows (the time itself and La Promo's grace after it, a guess too early or
  too late) are judged on it, so the same moves at the same clock end the same way in the engine and in
  Python.
- **Randomness is the seed's.** The same seed and settings make the same puzzle. The engine has its
  own random numbers: a board from a seed differs from La Promo's, the rules on the same board
  don't. (One game draws as Python draws: 2048 Sprint's new tiles, made while it is played from the
  day's seed, so a recorded game replays tile for tile and `make` gives the very day Python makes:
  `src/pyrandom.rs`.)

## Beyond play
La Promo's `DailyGame` has hooks beyond playing a game, which La Promo's server and app and Mossgrid read
from the same code. Each is an optional call, written once here; **a game offers a call only where its La
Promo version overrides the hook** (the rest is "no function"). The answers are facts: what to do about
them (refuse, flag, charge, show) stays the caller's.

| Call | What it does | La Promo's hook |
| --- | --- | --- |
| `<game>.timing {puzzle, state?}` | `{min_time_ms, fast_play}`: the least a person takes at the puzzle (0: no floor; a quicker solve scores as if it took this long) and, read from a finished game's `state`, what was quicker than a person plays: `{kind: what was seen}`, `{}` when nothing was or no `state` was sent. | `min_time_ms`, `fast_play` |
| `<game>.hints {puzzle, state, elapsed_ms?, used?, max?}` | Which of the game's hints can be taken now and why not: `{try, lock, given, hints: [{key, state, why}]}`. `state` is `available`, `used` or `locked`; `why` is `{code, …}` (the game's own: `used`, `no_word`, `no_level`, `tiles_showing`…; `max` when `max`, the caller's most, are `used`: the hints the state holds if `used` is left out; or the game's `lock`). `try` is the try being played (1 where a game has none: the caller's "hints from try n" reads it), `lock` the game's own reason no hint can be given yet (a game whose hints come in order, Mystery Word's, locks a hint while one before it is still to be taken: `{code: "in_order"}`), `given` the hints the state holds. What a hint costs, how many are allowed and the settings' own unlock (`hints_from_try`, `hints_after_s`) stay the caller's. Beside the `hint` call, which gives one. | `hint_lock`, `hint_unavailable`, `current_try` |
| `<game>.waits {puzzle, state, elapsed_ms}` | `{waiting_ms, played_ms}`: for a game with waits on screen that are off the clock before their move comes (a round's look, motion, rule card), how much of the wait on screen has gone by at `elapsed_ms` and the time played since (`elapsed_ms` less it). The move's `pause_ms` is the same wait. | `waiting_ms`, `played_ms` |
| `<game>.copy {puzzle, seed}` | One player's own copy of the day's puzzle: its items in an order of their own, every index that points into them moved with it (the same seed, the same copy). The copy plays like the day. (Quick-Fire's copy also draws a player's own questions when the day is `own`, and keeps each question's `orig` and `perm` to write a pick back in the day's order.) | `play_copy` |
| `<game>.issues {puzzle, …}` | What is wrong with a day's puzzle now: a list of `{code, level, message, field}`, `level` `bad` (build the day again), `warn` or `info`. A game that compares the day with something that changes (a bank) takes it beside the puzzle (`content`): its row in `STATUS.md` says what. | `content_issues` |

A game with no hints that tells the try being played (`current_try`: Code Breaker, Nerdle) still has `hints`, with the try and
no hint listed; a game with no hints at all has none, though La Promo's `RevealSteps` gives it a `hint_lock` (nothing reads it).
`tests/contract/hooks.rs` lists every one of La Promo's 66 games' hooks against the calls the engine offers (`STATUS.md`).

`check {puzzle, answers, taps?, since_ms?, state?}` of a submit game with a tap log (a logic puzzle's `{t_ms, cell, value}`
taps, sent with its saves and submit: Waterworks, Cedars `crowns`, Half & Half `sun_moon`) reads it as La Promo's `take_moves` and
`check_moves` do: `taps` is that log (a list, or left out: no log, `bad_log: "no_log"`), `since_ms` the time since the start on the
server's clock (left out: the clock isn't known and no tap is past it) and `state` the hints given and the logs read before
(`{hints: [{key, hint, at_ms}], clashes, …}`, as the answer's `state` gave it last time); the answer carries what the score reads
from it (the clashes or breaks, `auto_used`, and `bad_log`: `no_log`, `clock` (a time past `since_ms` or going back) or `board`
(the log leaves out a cell the answers fill in): a log that is no proof is charged at the most, never refused) and the `state`
after the log, for `result` and the next save. Waterworks' board is the log's: its `answers` are not read. Beirut Traffic has no tap
log: its answers are a log of slides (a list of strings), and the `state` `{log, carried}` keeps the moves of a log that was
started over. A hint call records the clock it came at (`elapsed_ms`) with the hint (`at_ms`): a cell it fills or plants counts
in a log from then. None of the speed and memory games has a tap log.

Not in the engine, on purpose: points and the CRM's tools for them (`preview`, `fit_points`, `best`, the
settings' `issues`), what a game shows of itself (`day_summary`, `public_settings`, `day_rules`), a
photo's address for a student (`addressed`), and picking a day's content from a bank (`lock_content`, the
days' building). Not covered yet: live 1v1 duels (`apps/api/app/games/duels/` in La Promo's games lab).

## The arcade games
Tower Stack, Knife Throw, Time's Up, Snake, Brick Breaker and Zig Zag have no La Promo Python original: their rules
start here. They are played live, so their calls are their own (`src/arcade.rs`): `make {seed, settings}`, `start`,
`move {puzzle, state, move, elapsed_ms}` (the game run on to the clock, then the input: a whole number, or null for
none), `check {puzzle, taps, since_ms?}` (La Promo's tap log replayed from the start: the server's score), `result`,
`reveal`, `view` and `solve` (a computer's play). The state is `{tick, ended, game}`. A screen plays quickest with
`open {puzzle}` → `{live, state}`, then `arcade.step {live, move, elapsed_ms}` → `{state, finished}` each frame and
`arcade.close {live}`: the puzzle and state stay in the engine, only the clock and the input cross. A fixed tick and whole numbers
only: the same log ends the same way on a phone and on the server.
Garden Golf also has levels: `make {seed, settings: {level: n}}`, n from 1 to 50 (0, the default, is the endless course), is one
hand-drawn hole, the same everywhere (the seed is not read): `strokes` are all it allows and `stars` the most strokes used (`used` in the
result, water counted) for three and for two stars. Sinking the hole ends the run `sunk`; no strokes left with the ball at rest ends it `out`.
Gem Mine has 50 levels the same way: one drawn mine each, ended `clear` or `lives`, and `stars` are the most lives lost (`used` in the result) for three
stars and for two. Its inputs are a swipe's four ways (0 to 3) and a tap (4): the touch `turn` of `js/play`.
Soft Landing has 50 levels the same way: one drawn world each, ended `clear`, `crash` or `out` (no fuel), and `stars` are the most fuel spent (`used`, tenths of a second of engine; a rough landing and a crash cost more). Its endless world is made from the seed as the ship flies on.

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
