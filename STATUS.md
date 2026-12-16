# Games in the engine

What each game has, against `CONTRACT.md`. **Rules**: the game is in `src/`. **Server calls**:
`make`, `start`, `view`, `move`/`check`, `result`, `reveal` as La Promo's server needs them.
**Matches La Promo**: fixtures recorded from La Promo's Python replayed by a Rust test.

| Game | Kind | La Promo | Mossgrid | Rules | Server calls | Matches La Promo |
| --- | --- | --- | --- | --- | --- | --- |
| a_day_as | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| anagram_rush | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| arrow_escape | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| bac_sprint | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| ballpark | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| beirut_traffic (`unjam.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| block_fill | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| brick_jam | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| bridges | puzzle/word | ✓ | ✓ | ✓ | ✓ | ✓ |
| cage_maths | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| chimp_test | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| code_breaker | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| color_clash | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| crowns (`seeds.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| daily_quiz | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| dominoes | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| emoji_says | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| equation | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| flip_arrows | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| futoshiki | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| globle | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| go_no_go | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| groups | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_major | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_place | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| guess_the_year | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| higher_lower | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| hitori | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| honeycomb | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| in_order | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| kakuro | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| keep_track | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| lebanon_guessr | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| letter_cross | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| liftoff | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| light_toggle | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| light_up | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| link_chain | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| lone_tile | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| make_24 | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| math_sprint | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| mini_golf | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| mirrors | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| missing_piece | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| mosaic | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| n_back | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| nerdle | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| number_chain | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| number_recall | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| nut_sort | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| odd_one_out | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| one_to_25 | puzzle/word | ✓ | – | ✓ | ✓ | ✓ |
| pin_it | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| pipe_pairs | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| pixel_art (`nonogram.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| rectangles | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| safe_sweep | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| shape_fit | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| signal | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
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
| waffle | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| waterworks | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| what_comes_next | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| word_of_the_day | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| word_search | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |

## The games on the contract

How each of the ten games offers `CONTRACT.md`'s calls. **Kind**: step (`move`) or submit (`check`). **Content**: what the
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

Not ported, on purpose: anything that needs a database, a date or the days around it, and points. Liftoff folds accents the way
NFKD does for Latin letters (Latin-1, Extended-A/B/Additional, ligatures, full-width forms); other compatibility characters
(superscript letters, phonetic extensions) are dropped, not folded.
