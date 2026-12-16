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
| bridges | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| cage_maths | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| chimp_test | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| code_breaker | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| color_clash | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| crowns (`seeds.rs`) | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| daily_quiz | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| dominoes | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| emoji_says | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| equation | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| flip_arrows | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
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
| in_order | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| kakuro | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| keep_track | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| lebanon_guessr | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| letter_cross | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| liftoff | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| light_toggle | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| light_up | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| link_chain | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| lone_tile | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| make_24 | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| math_sprint | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| mini_golf | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| mirrors | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✗ |
| missing_piece | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| mosaic | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| n_back | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| nerdle | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| number_chain | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| number_recall | speed/memory | ✓ | – | ✗ | ✗ | ✗ |
| nut_sort | puzzle/word | – | ✓ | ✓ | ✗ | n/a |
| odd_one_out | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| one_to_25 | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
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
| trace | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| trail | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| triples | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| tube_sort | puzzle/word | ✓ | ✓ | ✓ | part | ✓ |
| two_truths | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| waffle | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| waterworks | puzzle/word | ✓ | ✓ | ✓ | ✗ | ✓ |
| what_comes_next | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
| word_of_the_day | quiz/content | ✓ | – | ✗ | ✗ | ✗ |
| word_search | puzzle/word | ✓ | – | ✗ | ✗ | ✗ |
