# Games in the engine

What each game has, against `CONTRACT.md`. **Rules**: the game is in `src/`. **Server calls**:
`make`, `start`, `view`, `move`/`check`, `result`, `reveal` as La Promo's server needs them.
**Matches La Promo**: fixtures recorded from La Promo's Python replayed by a Rust test.

| Game | Kind | La Promo | Mossgrid | Rules | Server calls | Matches La Promo |
| --- | --- | --- | --- | --- | --- | --- |
| a_day_as | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| anagram_rush | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| arrow_escape | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| bac_sprint | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| ballpark | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| beirut_traffic (`unjam.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| block_fill | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| brick_jam | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| bridges | puzzle/word | ✓ | ✓ | ✓ | ✓ | ✓ |
| cage_maths | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| chimp_test | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| code_breaker | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| color_clash | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| crowns (`seeds.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| daily_quiz | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| dominoes | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| emoji_says | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| equation | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| flip_arrows | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| futoshiki | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| globle | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| go_no_go | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| groups | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| guess_major | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| guess_place | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| guess_the_year | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| higher_lower | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| hitori | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| honeycomb | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| in_order | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| kakuro | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| keep_track | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| lebanon_guessr | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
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
| pin_it | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| pipe_pairs | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| pixel_art (`nonogram.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| rectangles | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| safe_sweep | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| shape_fit | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| signal | speed/memory | ✓ | – | ✓ | ✓ | ✓ |
| skyscrapers | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| sound_guess | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| spot_difference | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| sprint_2048 | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| sudoku | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| sun_moon (`half_half.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| tents | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| this_or_that | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| trace | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| trail | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| triples | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| tube_sort | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| two_truths | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
| waffle | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| waterworks | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| what_comes_next | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| word_of_the_day | quiz/content | ✓ | – | ✓ | ✓ | ✓ |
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
| emoji_says | step, `hint` (`fifty`), `hints`, `copy`, `issues` | the day: `{puzzles: [{id, emoji, category, difficulty, choices, answer, fifty}], relaxed}` | `clock_s` | which puzzles play on which day (weekday row, no-repeat window, pins, the choices' and the hint's seeded order), points (a right pick's and its speed bonus, a wrong one's cost), the hints' cost and most | `emoji_says_play`: 24 days, 392 moves, 37 hints, `hints` at every step, 30 days checked by `issues` |
| two_truths | step, `hint` (`one_truth`), `hints`, `copy`, `issues` | the day: `{rounds: [{id, category, difficulty, statements, lie, truth_hint, why, source}], relaxed}` | `clock_s` | as Emoji Says | `two_truths_play`: 24 days, 336 moves, 22 hints, `hints` at every step, 30 days checked by `issues` |
| ballpark | step, `copy`, `issues` | the day: `{numbers: [{id, question, answer, unit, fact, category, difficulty}], relaxed}` (answers as text, 2 decimals at most) | `clock_s`, `zero_at` | which numbers play on which day, points (closeness's and the speed bonus); the share of the points a guess earns (`share`, percent, La Promo's `zero_at` curve) and how many times off (`times`) are the engine's | `ballpark_play`: 24 days, 363 moves, 647 guesses against answers for `times`, `share` and the rounding, 30 days checked by `issues` |
| guess_the_year | step, `issues` | the day: `{lo, hi, events: [{id, category, year, text, fun, difficulty}], relaxed}` | `clock_s` (0: no clock an event), `full_years` | which events play on which day, points (the curve by the years off, flat or by the event's age: `off` and `full` are the facts) | `guess_the_year_play`: 24 days, 421 moves, 30 days checked by `issues` |
| sound_guess | step (`play`, `next`), `copy`, `issues` | the day `{sounds: [{key, clip, url, choices, answer}]}`, or the game's sounds `{bank: [{key, answer, clip, url}]}` (the engine picks `settings.sounds` by the seed) | `listens` | a sound's address (`url`), points (+ the first-listen bonus), the game's clock | `sound_guess_play`: 24 days, 752 moves, the sounds to make days from, 8 days checked by `issues` |
| a_day_as | step (`begin`, `next`), `hint` (`colleague`, `tip`), `hints`, `issues` | the day: `{story, situations, tomorrow, rule, source, linked, ready, picked}` | `seconds`, `show_real_life`, `intro_screen`, `end_numbers`, `end_majors`, `end_teaser`; `situations`, `options`, `ready_explanations`, `link_major` for `issues` | which story plays on which day, points (the tiers', the speed bonus, the perfect day's), the hints' cost; `result.perfect` | `a_day_as_play`: 16 days, 264 moves, 35 hints, `hints` at every step, 30 days checked by `issues` against a stories bank |
| guess_place | step (`shown`, `next`), `hint` (`region`, `fifty`, `reveal`), `hints`, `copy`, `issues` | the day: `{answer: choice or map, photos: [{photo_id, place, path, host, lat, lng, choices, answer, fifty, …}], relaxed}` | `clock` (per photo or the whole game's), `clock_s`, `show_fact`, `reveal`, `photos`; `points_right`, `speed_bonus_max`, `speed_full_s`, `map_full_km`, `map_zero_km` (read only to tell a `close` tap from a `far` one) | a photo's address (`addressed`), which photos play on which day, points | `guess_place_play`: 30 days (choice and map days), 500 moves, 39 hints, `hints` at every step, 30 days checked by `issues` |
| lebanon_guessr | step (`shown`, `next`), `copy`, `issues` | the day: `{photos: [{photo_id, place, path, host, lat, lng, …}], relaxed}` | `clock_s`, `points_photo`, `full_km`, `zero_km` (the last two and the points: a pin that earns nothing is `far`) | a photo's address, which photos play on which day, points | `lebanon_guessr_play`: 24 days, 395 moves, 24 days checked by `issues` |
| pin_it | step (`next`), `hint` (`region`), `hints`, `issues` | the day: `{places: [{place_id, place, governorate, lat, lng, fact, checked}], relaxed}` | `clock_s`, `full_km`, `zero_km`, `distance_points`, `speed_bonus_max`, `speed_full_s` (read to tell `close` from `far`) | which places play on which day, points | `pin_it_play`: 24 days, 349 moves, 28 hints, `hints` at every step, 24 days checked by `issues` |
| daily_quiz (Quick-Fire) | step, `copy`, `timing`, `issues` | the day: `{assignment, count, questions: [{id, category, prompt, choices, correct_index, difficulty, keep_order}], relaxed}`; a player plays their `copy` (`orig`, `perm` in each question) | `clock_mode`, `time_s`, `question_count`, `difficulty_mix`, `max_per_category` | which questions play on which day, points, `profile_id`-seeded order (the caller passes a seed to `copy`) | `daily_quiz_play`: 30 days played as a student's copy (their order and choices as Python's state gave them), 356 moves, 6 flagged by `timing`, 30 days checked by `issues` |
| this_or_that | step (`pick`, `answer`, `next`), `issues` | the day: `{theme, theme_name, question, types, pairs: [{left, right}], …}`, each card `{id, emoji, activity, type, major, themes, fact, answer, explanation}` | `choose_s`, `quiz_on`, `quiz_s`, `show_explanation`, `no_same_type` | which cards pair on which day, the pairs within the no-repeat window (`issues` doesn't read them), points | `this_or_that_play`: 20 days, 346 moves, 40 days checked by `issues` against a cards bank |
| higher_lower | step | the themes and things `{categories, items}` (the engine makes the pairs), or the day `{categories, pairs}` | `category`, `rounds`, `lives`, `time_per`, `show_numbers`, `closeness` | the theme of distances from Beirut (the caller works the numbers out), points | `higher_lower_play`: 26 games, 232 moves, 411 numbers as `shown` writes them, the themes' things to make pairs from |
| globle | step, `waits`, `issues` (always none) | the world's countries `{countries: [{name, capital, lat, lon, continent, mena, familiar, aka}]}` (the engine picks the mystery ones), or the day `{region, targets, countries}` | `region`, `familiar_only`, `rounds`, `max_guesses`, `arrow`, `distance`, `hint_after`, `hint_type`, `time_limit_s` | points (a country's share less each guess) | `globle_play`: 30 games, 326 moves with `waits` before each, the countries |
| spot_difference | step, `timing`, `issues` | none (the engine makes the grids from the seed), or the day's grids | `time_limit_s`, `size`, `diffs`, `missing`, `rotated`, `recoloured`, `hard` | points (700 by the share found, 300 by speed, wrong taps) | `spot_difference_play`: 20 games, 204 moves, 4 flagged by `timing`, 12 grids checked by `issues` |
| groups (Study Groups) | step, `hint` (`topic`, `word`, `herring`), `hints`, `issues` | the day: `{puzzle_id, groups: [{name, level, words, tiles, fact, kind}], tiles, red_herrings, theme, theme2, wanted_theme}` (without `tiles` the engine shuffles the words by the seed) | `mistakes_allowed`, `one_away`, `repeat_free`, `level_colours`, `show_facts` | which puzzle plays on which day (tags, themes by track, pins, the edition), when hints unlock (`hints_after_s`), points | `groups_play`: 30 games, 353 moves, 60 hints, `hints` at every step, 40 days checked by `issues` |
| guess_major | step, `hint` (`day`, `famous`, `job`, `letter`), `hints`, `issues` | the day: `{mystery, majors: [{slug, name, faculty, years, math, main_place, other_places, creativity, people}], rule, theme, ready, fits, picked}` | `tries`, `clue_*` (which boxes show and how close is orange), `disc_subjects`, `disc_jobs`, `hints` (the keys on, for `issues`) | which major plays on which day, from which try hints unlock (`try` says which), points (`result.rows` has each row's greens and oranges) | `guess_major_play`: 20 games, 136 moves, 18 hints, `hints` at every step, 40 days checked by `issues` |
| word_of_the_day (Mystery Word) | step, `hint` (`topic`, `emoji`, `riddle`, `place_letter`, `clear_keyboard`, in order), `hints`, `issues` | the day `{word, length, max_tries, topic, emoji, riddle, ready, picked}` plus `valid` (the dictionary of that length) and `extra` (the bank's words), both kept in the puzzle | `keep_green`, `show_yellow` | which word plays on which day, from which try hints unlock, points | `word_of_the_day_play`: 40 games, 279 moves, 61 hints, `hints` at every step (in order), 40 days checked by `issues`, the dictionaries |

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

Notes on the seventeen quiz and content games:
- **`content` is the day as La Promo's `generate` builds it** (`{puzzles}`, `{photos}`, `{questions}`…, the choices already in the day's order, the right one's place, the hint's order), not a bank: picking a day's content (the weekday's rows, the no-repeat windows, pins and the CRM's picks, the least recently played, the decoys) stays with the caller, as `lock_content` and the days' building do. Four games make their day from a list and a seed instead, with the engine's own random numbers (the rules on a day, not the day, are Python's): Sound Guess (the game's sounds), Globle (the world's countries: `settings.region`, `familiar_only`, `rounds`), Higher or Lower (the themes and their things: the distances from Beirut are the caller's to work out) and Spot the Difference (no content: the emoji are the game's); Study Groups shuffles a day's words by the seed when `tiles` is left out.
- **Points never.** Views, answers and `reveal` have no `points`, `bonus`, `score` or `parts`; `result` has the facts the points are made of (each answer's result and `ms`, the guesses, the finds, the lives left). Facts that look like points but aren't: Ballpark's `times` off (two decimals) and `share` (percent, from `zero_at`: `limit_denominator` and the rounding are Python's), Guess the Year's `off` and `full` (within `full_years`), a tap's `km` (to a tenth) and `result`. Dropped with the points: Sound Guess's `first` (heard once and the bonus on), Guess the Major's best guess (`result.rows` has every row's greens and oranges: the caller picks by its points).
- **Maps.** A tap is `{lat, lng}` (numbers in range; anything else is `invalid_tap`). Its distance is Guess the Place's haversine in km (Earth 6371.0088) read to a tenth *exactly* (`quiz::tenths` reads the float's bits: no float arithmetic on the rounding). A tap within the full distance is `right`; **`close` and `far` are Python's "earns points or not"**: Guess the Place, Lebanon Guessr and Pin It read `points_right` / `points_photo` / `distance_points`, `speed_bonus_max`, `speed_full_s` and the zero distance to tell them (`far` is also a tap near the place that earns 0 because the points are 0).
- **Time.** The same windows as the speed games: an item's time plus 1.5 s is still counted, a time out (`null`) is refused (`time_left`) until 1 s before its time is up, a late answer's wait (up to 30 s) is `pause_ms`, `next` takes the reveal's wait off the clock. Guess the Place's and Lebanon Guessr's `shown` takes the load (5 s at most) off the clock. Higher or Lower's next pair is served at the clock of the answer (Python: `shown_ms` is `elapsed_ms`, the reveal's 1.1 s or 1.9 s is `pause_ms`). Globle's `waits` is the answer's reading (30 s at most).
- **Hints** are recorded as `{key, hint}` in the state (their cost and `hints_after_s` / `hints_from_try` stay the caller's; `hints.try` is the try being played). A hint La Promo hides (`hidden`: a tip a situation doesn't have, a herring none is left of, `fifty` on a map day) isn't listed by `hints`. Mystery Word's come in order: `hints` locks the later ones (`in_order`) while one before is still to be taken (`HintKinds.in_order`, `game.rs`). Python's Study Groups gives a *herring* hint for a key that isn't a hint; the engine refuses it (`no_hint`).
- **A player's copy** (`copy {puzzle, seed}`) is the engine's own shuffle (the same seed, the same copy; Python's `random.shuffle` order is not reproduced): the items in an order of their own and each item's options, the right answer and the hints' targets moved with them (Ballpark's, Sound Guess's, Guess the Place's, Lebanon Guessr's, Emoji Says' and Two Truths' `play_copy`). **Quick-Fire** has its order made in `new_state` in Python (by `seed_for(salt, day, profile)`); here `copy` makes it, and `assignment: own` draws the player's `count` questions by the game's mix and the most of one category, as `draw` does; each question carries `orig` and `perm` so a pick can be written back in the day's order. The fixtures play Python's own student orders as the puzzle.
- **`issues`** takes the bank as it is now beside the puzzle (`content`, the row says what) and answers what Python's `content_issues` finds in it: the day's things removed or edited (`bad`), what the build gave up (`relaxed`, `warn`). **Not read:** anything that needs the days around the day (the no-repeat window's repeats, a pair played lately, a story or word played on another day: Mystery Word takes the words other days play as `content.used`), a weekday's tag or pins (Study Groups' `pinned_puzzle`, `not_lebanese`, the tag warnings), and the CRM's settings checks.
- **Mystery Word keeps the dictionary in its puzzle** (`valid`, about 8,500 words of 5 letters or 15,000 of 6, and `extra`, the bank's words), since a guess is judged on it and `clear_keyboard` reads its letters. A call sends it each time (about 55 KB): the caller may prefer to keep its own `make` result.
- **`timing`** is `fast_play` only (no `min_time_ms` floor in these games): Quick-Fire's right answers under 500 ms, Spot the Difference's three finds under 150 ms after the last.
- **Not offered:** `addressed` (a photo's or a sound's address is the caller's; the views carry `path`, `host` and `url` as the content has them), `day_summary`, `public_settings`, `day_rules`, `preview`.
- **The JavaScript build** (`build-js.sh`, wasm2js) needed two things for these games, both in the repo now: a pre-step that lowers the bulk memory operations (`wasm-opt --llvm-memory-copy-fill-lowering`), because wasm2js of binaryen 132 stops on an assertion when its optimizer turns a `memory.copy` of a few constant bytes (here a `String` made from the 8-byte literal `"question"`) into an unaligned load and store (fixed in binaryen's main, #9406, not yet on npm); and serde_json's `float_roundtrip`, because without it a number of 16 digits or more is read one step off in about 1 in 20 cases in wasm2js (taps, coordinates and `zero_at` are such numbers; Python reads them to the nearest double). The wasm has no `i64.trunc*` or `f64.nearest`: floats become whole numbers with `as i32` or by reading their bits (`quiz::tenths`, Ballpark's share), the rest of the rounding is exact integer arithmetic (`i128`).
