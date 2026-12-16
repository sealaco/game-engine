//! Memory Lane (La Promo's Chimp Test) against La Promo's Python (`chimp_test_play.json`) and on
//! its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn memory_lane_plays_match_python() {
    let (mut steps, mut hints, mut kinds, mut fast) = (0, 0, 0, 0);
    for case in fixture("chimp_test_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("chimp_test", puzzle, case, &[], |_| false);
        steps += n;
        let recorded = case["steps"].as_array().unwrap();
        hints += recorded.iter().filter(|s| s.get("hint").is_some()).count();
        kinds += recorded
            .iter()
            .filter(|s| s.get("hints_now").is_some())
            .count();
        let facts = ok(
            "chimp_test.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(facts["cleared"], case["cleared"]);
        assert_eq!(facts["lives_lost"], case["lives_lost"]);
        assert_eq!(facts["wrong_taps"], case["wrong_taps"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(facts["hints"], case["hints"]);
        assert_eq!(
            ok(
                "chimp_test.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        let timing = ok(
            "chimp_test.timing",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(timing, case["timing"]);
        fast += timing["fast_play"].as_object().unwrap().len();
    }
    assert!(fast >= 4, "taps quicker than a person's: {fast}");
    println!(
        "chimp_test: {steps} steps ({hints} hints, the hints' state at {kinds}) agree with Python; {fast} kinds of quick play flagged"
    );
}

fn made(seed: u64, settings: Value, content: Value) -> Value {
    ok(
        "chimp_test.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

fn words() -> Value {
    json!({"mode": "word", "end": {"kind": "word"},
           "words": [{"word": "LEAP", "meaning": "to jump"}, {"word": "LEAPS", "meaning": ""}, {"word": "ABCDEF"}, {"word": "ABCDEFG", "meaning": "seven"}]})
}

#[test]
fn levels_have_a_layout_a_life_and_a_word_of_their_length_on_word_days() {
    for (seed, settings, content) in [
        (1u64, json!({}), json!(null)),
        (
            2,
            json!({"start_tiles": 3, "max_tiles": 8, "lives": 5, "grid_cols": 4, "grid_rows": 4}),
            json!({"mode": "down"}),
        ),
        (
            3,
            json!({"start_tiles": 4, "max_tiles": 7, "hide_mode": "timer", "look_s_per_tile": 0.65}),
            words(),
        ),
        (
            4,
            json!({"start_tiles": 10, "max_tiles": 10, "lives": 1, "grid_cols": 8, "grid_rows": 10}),
            words(),
        ),
    ] {
        let puzzle = made(seed, settings.clone(), content.clone());
        assert_eq!(
            puzzle,
            made(seed, settings.clone(), content.clone()),
            "the same seed"
        );
        let (cols, rows) = (
            settings["grid_cols"].as_u64().unwrap_or(5),
            settings["grid_rows"].as_u64().unwrap_or(7),
        );
        let (lives, lo) = (
            settings["lives"].as_u64().unwrap_or(3),
            settings["start_tiles"].as_u64().unwrap_or(4),
        );
        let hi = settings["max_tiles"].as_u64().unwrap_or(15);
        assert_eq!(
            (puzzle["cols"].clone(), puzzle["rows"].clone()),
            (json!(cols), json!(rows))
        );
        assert_eq!(
            puzzle["mode"],
            content["mode"]
                .clone()
                .as_str()
                .map_or(json!("num"), |m| json!(m))
        );
        let levels = puzzle["levels"].as_array().unwrap();
        assert_eq!(levels.len() as u64, hi - lo + 1);
        for (i, level) in levels.iter().enumerate() {
            let tiles = lo + i as u64;
            assert_eq!(level["tiles"], json!(tiles));
            let layouts = level["layouts"].as_array().unwrap();
            assert_eq!(layouts.len() as u64, lives);
            for cells in layouts {
                let mut cells: Vec<u64> = cells
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c.as_u64().unwrap())
                    .collect();
                assert_eq!(cells.len() as u64, tiles);
                cells.sort_unstable();
                cells.dedup();
                assert_eq!(cells.len() as u64, tiles, "distinct cells");
                assert!(cells.iter().all(|&c| c < cols * rows));
            }
            let word = level["word"].as_str();
            assert_eq!(
                word.map(|w| w.chars().count() as u64),
                (content["mode"] == "word" && (4..=7).contains(&tiles)).then_some(tiles),
                "level {tiles}"
            );
            assert_eq!(level["look_ms"].is_i64(), settings["hide_mode"] == "timer");
            if word == Some("LEAP") {
                assert_eq!(level["meaning"], json!("to jump"));
            }
            if word == Some("LEAPS") || word == Some("ABCDEF") {
                assert_eq!(level["meaning"], json!(null), "no meaning");
            }
        }
        if settings["look_s_per_tile"] == 0.65 {
            assert_eq!(levels[0]["look_ms"], json!(2_600), "4 tiles at 0.65 s");
            assert_eq!(levels[3]["look_ms"], json!(4_550));
        }
        assert_eq!(puzzle["end"], content["end"].clone());
    }
    for bad in [
        json!({"start_tiles": 8, "max_tiles": 7}),
        json!({"max_tiles": 30, "grid_cols": 4, "grid_rows": 4}),
        json!({"lives": 0}),
        json!({"after_wrong": "forward"}),
        json!({"hide_mode": "never"}),
        json!({"look_s_per_tile": 0.1}),
    ] {
        assert!(
            fails("chimp_test.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
    assert!(fails(
        "chimp_test.make",
        json!({"seed": 1, "settings": {}, "content": {"mode": "sideways"}})
    ));
}

/// Two levels (3 and 4 tiles) on a 4 × 4 grid, two lives: layouts the tests know.
fn small(after_wrong: &str, hide_mode: &str) -> Value {
    json!({"cols": 4, "rows": 4, "mode": "num", "time_limit_s": 100, "lives": 2, "after_wrong": after_wrong,
           "hide_mode": hide_mode, "end": null,
           "levels": [
             {"tiles": 3, "word": null, "meaning": null, "layouts": [[5, 1, 9], [2, 3, 4]], "look_ms": 1800},
             {"tiles": 4, "word": null, "meaning": null, "layouts": [[0, 6, 7, 8], [10, 11, 12, 13]], "look_ms": 2400}]})
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "chimp_test.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

fn taps(level: u64, layout: u64, cells: &[u64]) -> Value {
    json!({"type": "taps", "level": level, "layout": layout, "taps": cells})
}

#[test]
fn taps_in_order_clear_a_level_and_next_serves_the_following_one_off_the_clock() {
    let puzzle = small("same", "tap");
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let view = ok("chimp_test.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        (
            view["cells"].clone(),
            view["labels"].clone(),
            view["hidden"].clone()
        ),
        (json!([5, 1, 9]), json!(["1", "2", "3"]), json!(false))
    );
    // an empty cell before the first right tap and a tile tapped twice are ignored; the rest left out
    let (s1, said, finished, pause) =
        play(&puzzle, &state, taps(0, 0, &[0, 5, 5, 1]), 3_000).unwrap();
    assert_eq!(
        (
            said["results"].clone(),
            said["result"].clone(),
            finished,
            pause
        ),
        (
            json!(["ignored", "right", "ignored", "right"]),
            json!("playing"),
            false,
            0
        )
    );
    let view = ok("chimp_test.view", json!({"puzzle": puzzle, "state": s1}));
    assert_eq!(
        (view["hidden"].clone(), view["taken"].clone()),
        (json!(true), json!([0, 1]))
    );
    let (s2, said, ..) = play(&puzzle, &s1, taps(0, 0, &[9, 3]), 4_000).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["cleared"].clone(),
            said["next_level"].clone(),
            said["tapped"].clone()
        ),
        (json!("cleared"), json!(1), json!(1), json!(3))
    );
    // while the level's end shows, no taps
    assert_eq!(
        play(&puzzle, &s2, taps(0, 0, &[1]), 4_100).unwrap_err(),
        "level_over"
    );
    // next: the wait is off the clock, up to 10 s
    for (ms, pause) in [
        (4_000, 0),
        (6_500, 2_500),
        (14_000, 10_000),
        (60_000, 10_000),
    ] {
        let (s3, said, finished, got) = play(&puzzle, &s2, json!({"type": "next"}), ms).unwrap();
        assert_eq!(
            (
                got,
                finished,
                said["level"].clone(),
                said["shown_ms"].clone()
            ),
            (pause, false, json!(1), json!(ms - pause))
        );
        assert_eq!(said["cells"], json!([0, 6, 7, 8]));
        assert_eq!(
            play(&puzzle, &s3, json!({"type": "next"}), ms + 1).unwrap_err(),
            "invalid_move"
        );
    }
    // a batch for a level that isn't on screen is refused
    assert_eq!(
        play(&puzzle, &state, taps(1, 0, &[0]), 3_000).unwrap_err(),
        "wrong_level"
    );
    assert_eq!(
        play(&puzzle, &state, taps(0, 1, &[0]), 3_000).unwrap_err(),
        "wrong_level"
    );
    for bad in [
        json!({"type": "taps", "level": 0, "layout": 0}),
        json!({"type": "taps", "level": 0, "layout": 0, "taps": [16]}),
        json!({"type": "taps", "level": "0", "layout": 0, "taps": []}),
        json!({"type": "jump"}),
    ] {
        assert_eq!(
            play(&puzzle, &state, bad, 3_000).unwrap_err(),
            "invalid_move"
        );
    }
}

#[test]
fn a_wrong_tap_costs_a_life_and_brings_back_a_new_layout_of_the_same_or_the_previous_level() {
    for (after, again) in [("same", 1), ("back", 0)] {
        let puzzle = small(after, "tap");
        let mut state = ok("chimp_test.start", json!({"puzzle": puzzle}));
        // clear level 1, then tap wrong on level 2
        state = play(&puzzle, &state, taps(0, 0, &[5, 1, 9]), 3_000)
            .unwrap()
            .0;
        state = play(&puzzle, &state, json!({"type": "next"}), 4_000)
            .unwrap()
            .0;
        let (wrong, said, finished, _) = play(&puzzle, &state, taps(1, 0, &[0, 7]), 6_000).unwrap();
        assert_eq!(
            (
                said["result"].clone(),
                said["cell"].clone(),
                said["lives_left"].clone(),
                said["next_level"].clone(),
                finished
            ),
            (json!("wrong"), json!(7), json!(1), json!(again), false)
        );
        let (next, said, ..) = play(&puzzle, &wrong, json!({"type": "next"}), 7_000).unwrap();
        // the level's second layout, or level 1's own (served once: its second is next)
        assert_eq!(
            (said["level"].clone(), said["layout"].clone()),
            (json!(again), json!(1)),
            "{after}"
        );
        // a wrong tap on a tile of the level (not the next one) is wrong too; the last life is the end
        let level_cells: Vec<u64> = said["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap())
            .collect();
        let (over, said, finished, _) = play(
            &puzzle,
            &next,
            taps(again as u64, 1, &[level_cells[0], level_cells[2]]),
            9_000,
        )
        .unwrap();
        assert_eq!(
            (said["result"].clone(), said["end"].clone(), finished),
            (json!("wrong"), json!("lives"), true)
        );
        let facts = ok(
            "chimp_test.result",
            json!({"puzzle": puzzle, "state": over}),
        );
        assert_eq!(
            (
                facts["cleared"].clone(),
                facts["lives_lost"].clone(),
                facts["wrong_taps"].clone(),
                facts["tiles"].clone()
            ),
            (json!(1), json!(2), json!(2), json!(3))
        );
        assert_eq!(
            play(&puzzle, &over, json!({"type": "next"}), 9_500).unwrap_err(),
            "game_finished"
        );
    }
}

#[test]
fn the_last_level_cleared_and_the_clock_end_the_game() {
    let puzzle = small("same", "tap");
    let mut state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    state = play(&puzzle, &state, taps(0, 0, &[5, 1, 9]), 3_000)
        .unwrap()
        .0;
    state = play(&puzzle, &state, json!({"type": "next"}), 4_000)
        .unwrap()
        .0;
    let (done, said, finished, _) =
        play(&puzzle, &state, taps(1, 0, &[0, 6, 7, 8]), 8_000).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("cleared"), true));
    let facts = ok(
        "chimp_test.result",
        json!({"puzzle": puzzle, "state": done}),
    );
    assert_eq!(
        (facts["all_cleared"].clone(), facts["tiles"].clone()),
        (json!(true), json!(7))
    );
    let reveal = ok(
        "chimp_test.reveal",
        json!({"puzzle": puzzle, "state": done}),
    );
    assert_eq!(
        (reveal["reached"].clone(), reveal["cleared"].clone()),
        (json!(4), json!(2))
    );
    // a batch at the clock's end counts, then it is over; `next` after the clock is the end too
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let (late, said, finished, _) = play(&puzzle, &state, taps(0, 0, &[5, 1, 9]), 100_000).unwrap();
    assert_eq!(
        (said["result"].clone(), said["end"].clone(), finished),
        (json!("cleared"), json!("time"), true)
    );
    assert_eq!(
        ok(
            "chimp_test.result",
            json!({"puzzle": puzzle, "state": late})
        )["cleared"],
        json!(1)
    );
    let (cleared, ..) = play(&puzzle, &state, taps(0, 0, &[5, 1, 9]), 99_999).unwrap();
    for (ms, over) in [(109_999, false), (110_000, true)] {
        let (_, said, finished, pause) =
            play(&puzzle, &cleared, json!({"type": "next"}), ms).unwrap();
        // 10 s of the wait come off the clock
        assert_eq!(
            (finished, said.get("end").is_some(), pause),
            (over, over, if over { 0 } else { 10_000 }),
            "{ms}"
        );
    }
}

#[test]
fn hints_come_once_the_tiles_are_hidden_and_may_be_taken_again() {
    let puzzle = small("same", "timer");
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let hint = |state: &Value, key: &str, ms: i64, extra: Value| {
        let mut args = json!({"puzzle": puzzle, "state": state, "key": key, "elapsed_ms": ms});
        for (k, v) in extra.as_object().unwrap() {
            args[k] = v.clone();
        }
        ok("chimp_test.hint", args)
    };
    // the tiles show for 1,800 ms from when they were served (0)
    assert!(hint(&state, "peek", 1_799, json!({}))["error"].is_object());
    let peek = hint(&state, "peek", 1_800, json!({}));
    assert_eq!(
        peek["hint"],
        json!({"level": 0, "layout": 0, "cells": [5, 1, 9], "ms": 1_000})
    );
    assert!(
        hint(&state, "peek", 1_800, json!({"level": 1, "layout": 0}))["error"].is_object(),
        "not the layout on screen"
    );
    assert!(hint(&state, "bribe", 5_000, json!({}))["error"].is_object());
    // once tapped the tiles are hidden whatever the clock; the next tile, then again
    let (tapped, ..) = play(&puzzle, &state, taps(0, 0, &[5]), 500).unwrap();
    let next = hint(&tapped, "next_tile", 600, json!({}));
    assert_eq!(
        next["hint"],
        json!({"level": 0, "layout": 0, "cell": 1, "label": "2"})
    );
    let again = hint(
        &next["state"],
        "peek",
        700,
        json!({"level": 0, "layout": 0}),
    );
    assert_eq!(again["hint"]["cells"], json!([1, 9]));
    assert_eq!(again["state"]["hints"].as_array().unwrap().len(), 2);
    // none between two levels
    let (cleared, ..) = play(&puzzle, &tapped, taps(0, 0, &[1, 9]), 900).unwrap();
    assert!(hint(&cleared, "peek", 5_000, json!({}))["error"].is_object());
    // tap mode: hidden only from the first tap
    let puzzle = small("same", "tap");
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    assert!(
        ok(
            "chimp_test.hint",
            json!({"puzzle": puzzle, "state": state, "key": "peek", "elapsed_ms": 60_000})
        )["error"]
            .is_object()
    );
}

#[test]
fn word_days_take_any_tile_with_the_next_letter() {
    let mut puzzle = small("same", "tap");
    puzzle["mode"] = json!("word");
    puzzle["levels"][0]["word"] = json!("ABA");
    // tiles 0 and 2 are both A: the first A may be either
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let (s1, said, ..) = play(&puzzle, &state, taps(0, 0, &[9]), 1_000).unwrap();
    assert_eq!(said["results"], json!(["right"]));
    let (_, said, finished, _) = play(&puzzle, &s1, taps(0, 0, &[1, 5]), 2_000).unwrap();
    assert_eq!(
        (said["result"].clone(), finished, said["end"].clone()),
        (json!("cleared"), false, json!(null))
    );
}

#[test]
fn a_day_is_checked_against_the_words_as_they_are_now() {
    let cases = fixture("chimp_test_play")["issues"].clone();
    let mut codes = std::collections::BTreeSet::new();
    for case in cases.as_array().unwrap() {
        let got = ok(
            "chimp_test.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"], "{}", case["content"]);
        for issue in case["issues"].as_array().unwrap() {
            codes.insert(issue["code"].as_str().unwrap().to_string());
        }
    }
    assert!(codes.len() >= 4, "{codes:?}");
    // the same words and end: nothing wrong; without `end` the end message isn't compared
    let case = &cases[0];
    let words = &case["content"]["words"];
    let none = ok(
        "chimp_test.issues",
        json!({"puzzle": case["puzzle"], "content": {"words": words}}),
    );
    assert!(
        none.as_array()
            .unwrap()
            .iter()
            .all(|i| i["code"] != "end_changed")
    );
}

#[test]
fn the_hints_call_has_the_levels_lock_and_each_hint_again_and_again() {
    let puzzle = small("same", "timer");
    let state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let kinds = |state: &Value, ms: i64, extra: Value| {
        let mut args = json!({"puzzle": puzzle, "state": state, "elapsed_ms": ms});
        for (k, v) in extra.as_object().unwrap() {
            args[k] = v.clone();
        }
        ok("chimp_test.hints", args)
    };
    // the tiles show for 1,800 ms
    let showing = kinds(&state, 1_799, json!({}));
    assert_eq!(showing["lock"], json!({"code": "tiles_showing"}));
    assert_eq!(
        showing["hints"],
        json!([{"key": "peek", "state": "locked", "why": {"code": "tiles_showing"}}, {"key": "next_tile", "state": "locked", "why": {"code": "tiles_showing"}}])
    );
    let hidden = kinds(&state, 1_800, json!({}));
    assert_eq!(
        (
            hidden["lock"].clone(),
            hidden["hints"][0]["state"].clone(),
            hidden["try"].clone()
        ),
        (json!(null), json!("available"), json!(1))
    );
    // the caller's most (here 2) and the hints taken
    let (tapped, ..) = play(&puzzle, &state, taps(0, 0, &[5]), 500).unwrap();
    let one = ok(
        "chimp_test.hint",
        json!({"puzzle": puzzle, "state": tapped, "key": "peek", "elapsed_ms": 600}),
    );
    let two = ok(
        "chimp_test.hint",
        json!({"puzzle": puzzle, "state": one["state"], "key": "peek", "elapsed_ms": 700}),
    );
    assert_eq!(
        kinds(&one["state"], 800, json!({"max": 2}))["hints"][0]["state"],
        json!("available")
    );
    let full = kinds(&two["state"], 800, json!({"max": 2}));
    assert_eq!(
        (full["given"].clone(), full["hints"][1].clone()),
        (
            json!(2),
            json!({"key": "next_tile", "state": "locked", "why": {"code": "max", "max": 2}})
        )
    );
    // taken twice and still not "used": they may be taken again
    assert_eq!(
        kinds(&two["state"], 800, json!({}))["hints"][0]["state"],
        json!("available")
    );
    // between two levels, and over
    let (cleared, ..) = play(&puzzle, &tapped, taps(0, 0, &[1, 9]), 900).unwrap();
    assert_eq!(
        kinds(&cleared, 5_000, json!({}))["lock"],
        json!({"code": "no_level"})
    );
    assert_eq!(
        kinds(&cleared, 5_000, json!({}))["hints"][0]["why"],
        json!({"code": "no_level"})
    );
    // no other game's calls: a clock on screen needs `waits`
    assert!(fails(
        "chimp_test.waits",
        json!({"puzzle": puzzle, "state": state, "elapsed_ms": 0})
    ));
    assert!(fails(
        "chimp_test.copy",
        json!({"puzzle": puzzle, "seed": 1})
    ));
}

#[test]
fn taps_quicker_than_a_person_plays_are_flagged() {
    let mut puzzle = small("same", "tap");
    // five levels of 5 to 9 tiles on a 5 × 7 grid, a tile on every other cell
    puzzle["cols"] = json!(5);
    puzzle["rows"] = json!(7);
    let layout = |n: u64| (0..n).map(|k| k * 2).collect::<Vec<_>>();
    puzzle["levels"] = json!((5..=9).map(|n| json!({"tiles": n, "word": null, "meaning": null, "layouts": [layout(n), layout(n)], "look_ms": null})).collect::<Vec<_>>());
    puzzle["lives"] = json!(3);
    let timing = |state: &Value| {
        ok(
            "chimp_test.timing",
            json!({"puzzle": puzzle, "state": state}),
        )
    };
    assert_eq!(
        timing(&json!(null)),
        json!({"min_time_ms": 0, "fast_play": {}}),
        "without a game: none"
    );
    let mut state = ok("chimp_test.start", json!({"puzzle": puzzle}));
    let mut quick = vec![];
    for (level, n) in (5..=9u64).enumerate() {
        let cells = layout(n);
        // the first tap 100 ms after the layout was served, the other n - 1 taps 300 ms later
        let mut clock = state["shown_ms"].as_i64().unwrap() + 100;
        state = play(&puzzle, &state, taps(level as u64, 0, &cells[..1]), clock)
            .unwrap()
            .0;
        clock += 300;
        state = play(&puzzle, &state, taps(level as u64, 0, &cells[1..]), clock)
            .unwrap()
            .0;
        quick.push(timing(&state)["fast_play"].clone());
        if level < 4 {
            state = play(&puzzle, &state, json!({"type": "next"}), clock + 50)
                .unwrap()
                .0;
        }
    }
    // a layout counts for taps once it has 5 taps after the first (6 tiles or more), at a mean gap under 100 ms
    assert_eq!((quick[0].clone(), quick[1].clone()), (json!({}), json!({})));
    assert_eq!(
        quick[2],
        json!({"fast_taps": "2 layouts with taps under 100 ms apart on average (fastest 50 ms)",
                                "no_look": "3 layouts of 5+ tiles tapped within 300 ms of being served (quickest 100 ms)"})
    );
    assert_eq!(
        quick[3]["fast_taps"],
        json!("3 layouts with taps under 100 ms apart on average (fastest 43 ms)")
    );
    assert_eq!(
        quick[3]["no_look"],
        json!("4 layouts of 5+ tiles tapped within 300 ms of being served (quickest 100 ms)")
    );
}
