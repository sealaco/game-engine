# Games in the engine

What each game has, against `CONTRACT.md`. **Rules**: the game is in `src/`. **Server calls**:
`make`, `start`, `view`, `move`/`check`, `result`, `reveal` as La Promo's server needs them.
**Matches La Promo**: fixtures recorded from La Promo's Python replayed by a Rust test.

| Game | Kind | La Promo | Mossgrid | Rules | Server calls | Matches La Promo |
| --- | --- | --- | --- | --- | --- | --- |
| a_day_as | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| anagram_rush | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| arrow_escape | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| bac_sprint | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| ballpark | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| beirut_traffic (`unjam.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| block_fill | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| brick_jam | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| bridges | puzzle/word | ✓ | ✓ | ✓ | ✓ | ✓ |
| cage_maths | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| chimp_test | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| code_breaker | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| color_clash | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| crowns (`seeds.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| daily_quiz | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| dominoes | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| emoji_says | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| equation | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| flip_arrows | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| futoshiki | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| globle | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| go_no_go | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| groups | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_major | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_place | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_the_year | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| higher_lower | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| hitori | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| honeycomb | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| in_order | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| kakuro | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| keep_track | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| lebanon_guessr | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| letter_cross | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| liftoff | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| light_toggle | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| light_up | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| link_chain | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| lone_tile | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| make_24 | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| math_sprint | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| mini_golf | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| mirrors | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| missing_piece | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| mosaic | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| n_back | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| nerdle | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| number_chain | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| number_recall | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| nut_sort | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| odd_one_out | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| one_to_25 | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| pin_it | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| pipe_pairs | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| pixel_art (`nonogram.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| rectangles | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| safe_sweep | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| shape_fit | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| signal | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| skyscrapers | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| sound_guess | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| spot_difference | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| sprint_2048 | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| sudoku | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| sun_moon (`half_half.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| tents | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| this_or_that | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| trace | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| trail | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| triples | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| tube_sort | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| two_truths | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| waffle | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| waterworks | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| what_comes_next | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| word_of_the_day | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| word_search | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |

## The games on the contract

How each of the games on the contract offers `CONTRACT.md`'s calls. **Kind**: step (`move`) or submit (`check`). **Content**: what the
caller gives `make` (`content`). **Puzzle adds**: keys the engine's puzzle holds beside La Promo's content (the rules'
numbers). **Stays with the caller**: what La Promo's Python does that is not the game's rules. **Fixtures**: what
`tests/fixtures/*.json` (from `tests/make_fixtures.py`) replays, in `tests/contract/<game>.rs`.

| Game | Kind | Content | Puzzle adds | Stays with the caller | Fixtures |
| --- | --- | --- | --- | --- | --- |
| bridges | submit (and `move` for Mossgrid's taps) | – | `max_bridges` | points, the par time; `level`, `daily`, `toggle` and flat `make`/`check` stay for Mossgrid | `bridges_play`: 30 puzzles, 893 answers, 1759 taps, the solver |
| one_to_25 | submit | – | – (La Promo's content as it is) | points, the clock, a mistake's seconds; `reveal` is null: nothing is secret | `one_to_25_play`: 30 grids, 570 answers |
| flip_arrows | step | – | `time_limit_s` | points, streak bonus, **the end at 1,000** (the engine's `finished` knows only the last arrow and the clock), `fast_play` | `flip_arrows_play`: 24 games, 1656 moves |
| lone_tile | step | – | – | points (`result.taps` has each tap's `ms`) | `lone_tile_play`: 20 games, 294 moves |
| number_chain | step | – | `time_limit_s` | points by the chains' steps (`result.lengths`) | `number_chain_play`: 24 games, 477 moves |
| triples | step | – | `hint_button`, `show_count`, `time_limit_s` | points, hint cost, `fast_play`; the deck's order after a reshuffle is the engine's own | `triples_play`: 24 games, 1213 moves (73 after a reshuffle) |
| in_order | step, `hint` (`place_one`) | `{sets}`: the day's bank sets, one a round | `clock_s` | which sets play on which day (levels by weekday, no-repeat window), `play_copy`'s per-student shuffle, the share and speed bonus, hint cost | `in_order`: 60 set spreads, 24 games, 158 steps |
| trace | step | – | `direction`, `lives`, `coal_ends_run` | the score; the state says `traced` where La Promo's says `points` | `trace_play`: 24 runs, 197 strokes, 1150 paths' difficulty and times |
| liftoff | step, `ask` (the judge's question) and `verdict` (its answer, into `move`) | `{prompts}`: the day's prompts | `clock_s`; the prompts themselves (answers and all), not their ids | which block plays on which day, tier points, the kite's height and band, the judge itself | `liftoff`: 222 names, 4565 typed answers, 20 days with 256 moves |
| link_chain | step, `hint` (`first_letter`, `remove_decoys`, `clue`), `problems` | `{id, words, clues, compounds, row}`: the chain, the compound word list and the day's weekday row | `order`, `show_compound`, `passes`, `wrong_per_link` | which chain plays on which day (pins, no-repeat, least recently used), the bank's checks, points, hint cost | `link_chain`: 788 chains judged, 60 chains' tiles, 30 games with 427 moves |
| missing_piece | step | – | – (La Promo's content as it is) | points (a right pick's, the speed bonus by each answer's `ms`); the state keeps no `points` or `bonus` | `missing_piece_play`: 24 games, 252 moves |
| odd_one_out | step | – | `seed` (as text), `time_limit_s`, `start_grid`, `max_grid`, `kind`, `curve`, `step_back` | points, `fast_play`; **the rounds' draws are the engine's own**: a round's size, kind and difference follow the level as in Python, which tile is odd does not | `odd_one_out_play`: 180 round shapes (7,200 rounds), 24 games, 478 taps (replayed tapping the engine's odd tile where Python tapped its own) |
| what_comes_next | step (`next` takes the answer's wait off the clock) | – | `round_s`, `show_rule`, `time_limit_s` (no `speed_pct`, `penalty_pct`) | points (a right answer's share by the time left, a wrong one's cost), `fast_play` | `what_comes_next_play`: 300 row-rule grids, 180 matrices, 24 games, 229 moves |
| nerdle | step | – | `hard_mode`, `commutative`, `time_limit_s` | points (by the tries left, or the best row's greens) | `nerdle_play`: 2794 texts judged, 180 equations, 24 games, 115 guesses |
| equation | step, `hint` (`eq_spot`, `operation`, `result`, `place_char`) | optional `{row, equation, starter, avoid, promo, message}`: the weekday's row (`{length, starter, show_eq}`), the day's equation and first guess when the caller picks them, equations to avoid, the promo year, a message | `accept_swapped`, `keep_green`, `show_yellow`, `starter`, `message` | which equation plays on which day (the weekday table, pins, the team's own equations, the 60-day no-repeat: `avoid` takes the window), points, the time bonus, hint cost, when hints unlock, how many | `equation_play`: 28 shape lists (count and hash), 2432 texts, 88 promo cases, 28 games, 192 moves |
| honeycomb | step | `{common, valid}`: the word lists, lower case a-z, the words a school wouldn't show left out | `others` (words of `valid` the letters spell that aren't answers), `time_limit_s`, `show_count`, `reveal` | points (1 a word to 4 letters, then 1 a letter, a pangram +7: `max_points` and `pangrams` are in the puzzle), the share that earns 1,000 | `honeycomb_play`: 18 hives from La Promo's lists (the words their letters spell come along as content), 18 games, 471 moves |
| letter_cross | step | `{words}`: the common words of 3 to 6 letters (the 6-letter ones are the bases) | `time_limit_s` | points, the bonus's most (`points_bonus` and `bonus_max` only decide how many bonus words a puzzle keeps) | `letter_cross_play`: 68 layouts, 40 bases' words, 20 games, 189 moves |
| waffle | step, `solve` | `{words}`: the list's words (only the size's length is used) | `extra_swaps`, `show_yellow`, `lock_greens` | points, the par time, the tiles put right when not solved (`result` has the wrong tiles at the start and now, and `ended_ms`) | `waffle_play`: 126 scrambles (fewest swaps and plan), 168 marks, 16 games, 275 moves |
| word_search | step | `{themes}`: `[{name, words}]`, the words upper case A-Z | `time_limit_s` | points, the par time, `fast_play` (`result.words` has each word's time) | `word_search_play`: 300 lines, 20 games, 218 moves |
| anagram_rush | step, `hint` (`first_letter`), `hints` | `{answers, valid}`: the everyday words and every word a guess may be, lower case a-z, by length (`{"5": [...]}`) | `anagrams` with each deck word (the words of `valid` that spell with its letters: the only guesses that can be right, so the lists stay out of the puzzle), `time_limit_s`, `min_len`, `max_len`, `increasing`, `skip_s` | points (the letters against the pace, less the hints), the hints' cost and number; a skip's `pause_ms` is negative (its seconds go on the clock) | `anagram_rush_play`: 20 runs, 601 moves, 89 hints, `hints` at all 690 steps, and a small word bank to make decks from |
| bac_sprint | step, `timing`, `copy` | the banks of the subjects that are on (maths needs none): `{elements, units, easy_capitals, vocab, false_friends, countries}`; or `{questions}`: a day's questions made elsewhere, played as they are | `time_limit_s` | points (right answers less a penalty a wrong one, against the pace), `fast_play`, a student's own order of options (`play_copy`) | `bac_sprint_play`: 22 sprints, 829 answers, 4 flagged by `timing`, 8 copies, and La Promo's banks to make questions from |
| chimp_test (Memory Lane) | step (a batch of `taps`; `next` off the clock), `hint` (`peek`, `next_tile`), `hints`, `timing`, `issues` (`content`: `{words, end}`, the words as they are now and the end message built now) | optional `{mode, words, end}`: what the tiles show (`num`, `down`, `word`), the words a word day picks from (`[{word, meaning}]`) and the day's end message | `time_limit_s`, `lives`, `after_wrong`, `hide_mode`, `look_ms` with each level | points (a tile each, the no-life-lost bonus, wrong taps, hints), which mode a weekday plays, which word was used least lately, the end message's countdown, `fast_play` | `chimp_test_play`: 25 games, 544 moves, 36 hints, `hints` at 580 steps, 5 games flagged by `timing`, 30 days checked by `issues` |
| color_clash | step, `timing` | – | `time_limit_s`, `colors`, `rule`, `buttons`, `speed_up`, `penalty` | points, `fast_play`; a wrong answer's 2 s are `state.penalty_ms` (the game's clock is the limit less it), not a `pause_ms` | `color_clash_play`: 13 games, 576 moves, 2 flagged by `timing` |
| go_no_go | step, `timing` | – | `time_limit_s`, `display_ms`, `decoys`, `random_pos` | points (right answers, speed, streaks, less the false and early taps: `result` has `hit_rts` and the streaks' `runs`), `fast_play`; a puzzle from before pairs (one `look` at `x`, `y`) isn't read | `go_no_go_play`: 24 games, 1010 moves, 3 flagged by `timing` |
| keep_track | step, `waits` | – | `time_limit_s` | points (a round's, shared by its lit balls); the balls' paths are the engine's own | `keep_track_play`: 24 games, 128 moves, `waits` before each |
| math_sprint | step, `timing`, `issues` | – (`settings.tracks_split` makes a round for each class track) | `time_limit_s`, `after_wrong`, `allow_skip` | points (a right answer's by its time against its step's `fast_s`, a wrong one's cost), the time-left bonus (`result.seconds_left`), `fast_play`, which class track a student has (`state.track`; `start` gives `GS`) | `math_sprint_play`: 20 rounds, 350 moves, 4 flagged by `timing`, 14 rounds checked by `issues`, 4 days with the tracks split |
| n_back | step | – | `n`, `trials`, `interval`, `show_ms` (how long a stimulus stays: La Promo's `shown_ms()`), `stimuli`, `feedback`, `time_limit_s` | points (per channel the share of matches caught less the share of false alarms), `fast_play` | `n_back_play`: 18 games, 704 moves (La Promo's N-Back has none of the beyond-play hooks) |
| number_recall | step, `timing` | optional `{first, last, roles}`: the names and trades the contacts are made of | `show_ms` with each card, `time_limit_s` | points (a card's, shared by its digits), `fast_play` | `number_recall_play`: 20 games, 300 moves, 10 flagged by `timing` |
| signal | step, `waits`, `timing` | – (`settings.level`: the level the day plays) | `time_limit_s` | which level each weekday plays, points (a round's, shared by its digits), `fast_play` | `signal_play`: 18 games, 201 moves, `waits` before each, 6 flagged by `timing` |

Not ported, on purpose: anything that needs a database, a date or the days around it, and points. Liftoff folds accents the way
NFKD does for Latin letters (Latin-1, Extended-A/B/Additional, ligatures, full-width forms); other compatibility characters
(superscript letters, phonetic extensions) are dropped, not folded.

Notes on the nine word and pattern games:
- Python's `random` draws are never ported: `make` uses the engine's own random numbers, the rules on a given puzzle follow Python's exactly (the tests replay Python's puzzles). Odd One Out is the one whose puzzle is not a list of rounds: a round is made from `seed` and the round's number, so a recorded game is replayed by tapping the engine's odd tile.
- The views and answers carry no `score`, `points` or `bonus`; Honeycomb's `max_points` stays in the puzzle (La Promo's content has it) for the caller's score.
- Word lists, themes and the like are the caller's `content`; the fixtures hold only the part of La Promo's lists the recorded puzzles need. A caller that sends Honeycomb's lists (about 80,000 words) sends them on each `make`; the puzzle that comes back is small.
- Nerdle's `why_not` reads ASCII digits (Python's regular expression also reads other scripts' digits; a guess only reaches it after the ASCII-only character check). Equation's `is_equation` is the same as Python's.
- `fast_play` (Word Search, Odd One Out, What Comes Next), `min_time_ms`, the CRM's `preview`, `day_summary`, `content_issues` and the days' building (pins, the no-repeat windows, which day plays what) stay with the caller.
- `time_limit_s` is in the puzzle where Python's move reads it (a move at or past the clock is the game's last, a move long after is not counted).

Notes on the ten speed and memory games:
- **Time is the caller's number.** `move` takes `elapsed_ms`, the clock less what the moves before took off (`pause_ms`, as La Promo's `app/games/clock.py`); the engine never reads one. A game's end is judged on it as in Python: a move at or past the time is the game's last, one more than 1.5 s past it (`LATE_MS`) isn't counted (`time_up`); the other windows (a press or hold `too_soon`, a tap `early` (less than 100 ms after the shape could show), a card's own time) are La Promo's numbers, tested on both sides of each.
- **Pauses.** `pause_ms` is time off the clock: Memory Lane's and Number Recall's `next` (the level's or answer's wait on screen, up to 10 s), Keep Track's and Signal's round wait. Anagram Rush's skip puts its seconds on the clock: its `pause_ms` is negative.
- **Waits on screen (Keep Track, Signal).** The look and motion (Keep Track), the result, rule card and screens (Signal) are off the clock while they play and taken off when the round's answer comes. `<game>.waits {puzzle, state, elapsed_ms}` → `{waiting_ms, played_ms}` (`CONTRACT.md`, "Beyond play") says how much of the round on screen's wait has gone by and the time played since; `move` returns the same wait as its `pause_ms`. A round's whole wait is in its `view` (`look_ms`, `move_ms`, `reveal_ms`; `rule_ms`, each screen's `cue_lead_ms` + `screen_ms` + `gap_ms`). A wait is the clock's only from the round's serving: the caller passes `elapsed_ms` less the earlier `pause_ms`.
- **Content.** The engine bundles no bank: Anagram Rush's word lists, Bac Sprint's banks (its maths questions are made by the engine, the others read the banks), Memory Lane's words and Number Recall's names come in as `content`. A puzzle made by the engine differs from Python's (its own random numbers, its own balls' paths); the rules on a puzzle from Python are tested on Python's puzzles. Keep Track's paths are checked for what they promise (a point every 100 ms, balls apart at the start, inside the board).
- **Beyond play** (`CONTRACT.md`): `timing` carries La Promo's `fast_play` (and `min_time_ms`, 0 for all ten: none has a floor), read from a finished game's state with La Promo's own wording; `hints` (Anagram Rush, Memory Lane) lists each hint's `available`/`used`/`locked` and why, with the caller's most as `max`; `copy` is Bac Sprint's per-player order of options; `issues` is Memory Lane's check of a day against the words now and Math Sprint's repeated questions. Where La Promo's game has no such hook the call isn't offered (N-Back has none).
- **What La Promo's weekdays decide stays with the caller:** Memory Lane's mode (`content.mode`) and Signal's level (`settings.level`); the settings La Promo keeps for points (pace, penalties, hint costs, points a card) are not read (an unknown setting is ignored).
- **Differences from La Promo's Python.** The state keeps no points, so `log` entries and views have none; the answers say the same without `points`/`score`/`bonus` (Math Sprint's `bonus` is `result.seconds_left`). Go / No-Go's streak points are the caller's from `runs` and its own "pays from the nth". Bac Sprint's `index` must be a whole number (Python's `True` or `1.0` would pass as 1). `make` refuses the numbers La Promo's settings page refuses (a range, a Signal round of more than 12 digits).
