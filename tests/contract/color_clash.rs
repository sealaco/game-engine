//! Color Clash against La Promo's Python (`color_clash_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn color_clash_plays_match_python() {
    let (mut steps, mut quick) = (0, 0);
    for case in fixture("color_clash_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("color_clash", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "color_clash.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(facts["timeouts"], case["timeouts"]);
        assert_eq!(facts["best_streak"], case["best_streak"]);
        assert_eq!(facts["penalty_ms"], case["penalty_ms"]);
        assert_eq!(
            ok(
                "color_clash.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        let timing = ok(
            "color_clash.timing",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(timing, case["timing"]);
        quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(quick >= 2, "plays quicker than a person: {quick}");
    println!("color_clash: {steps} moves agree with Python ({quick} plays flagged as too quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "color_clash.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn n(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

#[test]
fn cards_are_four_a_second_never_twice_the_same_in_a_row_and_each_button_has_a_clashing_label() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"colors": 3, "congruent": 80, "rule": "word", "time_limit_s": 30}),
        ),
        (
            3,
            json!({"colors": 6, "congruent": 0, "rule": "switch", "shuffle_buttons": true, "buttons": "tricky"}),
        ),
        (
            4,
            json!({"colors": 5, "speed_up": "steep", "penalty": "both", "time_limit_s": 120}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let limit = settings["time_limit_s"].as_u64().unwrap_or(60);
        let colors = settings["colors"].as_u64().unwrap_or(4) as usize;
        let cards = puzzle["cards"].as_array().unwrap();
        assert_eq!(cards.len() as u64, limit * 4);
        let (mut congruent, mut kinds) = (0, std::collections::BTreeSet::new());
        for (i, card) in cards.iter().enumerate() {
            let (word, ink) = (n(&card["word"]), n(&card["ink"]));
            assert!(word < colors && ink < colors);
            congruent += usize::from(word == ink);
            kinds.insert(card["rule"].as_str().unwrap());
            if i > 0 {
                assert_ne!(
                    (&card["word"], &card["ink"]),
                    (&cards[i - 1]["word"], &cards[i - 1]["ink"]),
                    "card {i}"
                );
            }
            let order: Vec<usize> = card["order"].as_array().unwrap().iter().map(n).collect();
            let mut sorted = order.clone();
            sorted.sort_unstable();
            assert_eq!(
                sorted,
                (0..colors).collect::<Vec<_>>(),
                "a button for each colour"
            );
            if settings["shuffle_buttons"] != true {
                assert_eq!(order, (0..colors).collect::<Vec<_>>());
            }
            for (b, ink) in card["label_ink"].as_array().unwrap().iter().enumerate() {
                assert!(
                    n(ink) < colors && n(ink) != order[b],
                    "a label never in its own colour"
                );
            }
        }
        let share = congruent * 100 / cards.len();
        let want = settings["congruent"].as_u64().unwrap_or(25) as usize;
        assert!(share.abs_diff(want) <= 12, "{share}% agree, wanted {want}%");
        let rule = settings["rule"].as_str().unwrap_or("ink");
        assert_eq!(kinds.len(), if rule == "switch" { 2 } else { 1 });
        assert!(kinds.contains(if rule == "switch" { "word" } else { rule }));
    }
    for bad in [
        json!({"colors": 2}),
        json!({"rule": "mix"}),
        json!({"congruent": 90}),
        json!({"time_limit_s": 29}),
        json!({"penalty": "lots"}),
    ] {
        assert!(
            fails("color_clash.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

fn card(puzzle: &Value, index: usize) -> Value {
    puzzle["cards"][index].clone()
}

fn right(puzzle: &Value, index: usize) -> u64 {
    let c = card(puzzle, index);
    c[if c["rule"] == "ink" { "ink" } else { "word" }]
        .as_u64()
        .unwrap()
}

#[test]
fn a_cards_own_time_shrinks_with_the_speed_up() {
    let times = |speed_up: &str| -> Vec<i64> {
        let puzzle = made(1, json!({"speed_up": speed_up}));
        let mut state = ok("color_clash.start", json!({"puzzle": puzzle}));
        let mut out = vec![];
        for at in 0..60 {
            let view = ok(
                "color_clash.view",
                json!({"puzzle": puzzle, "state": state}),
            );
            out.push(view["cards"][0]["limit_ms"].as_i64().unwrap_or(-1));
            state["at"] = json!(at + 1);
        }
        out
    };
    assert!(times("off").iter().all(|&t| t == -1));
    let (gentle, steep) = (times("gentle"), times("steep"));
    assert_eq!(
        (
            gentle[0], gentle[1], gentle[2], gentle[10], gentle[35], gentle[36], gentle[59]
        ),
        (3200, 3120, 3042, 2484, 1319, 1300, 1300)
    );
    assert_eq!(
        (
            steep[0], steep[1], steep[2], steep[10], steep[20], steep[21], steep[59]
        ),
        (2600, 2470, 2346, 1557, 932, 900, 900)
    );
}

#[test]
fn a_right_answer_scores_a_wrong_one_takes_time_off_and_a_late_card_is_slow() {
    let puzzle = made(
        5,
        json!({"speed_up": "steep", "penalty": "time", "time_limit_s": 30}),
    );
    let state = ok("color_clash.start", json!({"puzzle": puzzle}));
    let call = |state: &Value, mv: Value, ms: i64| {
        moved(
            "color_clash.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    let view = ok(
        "color_clash.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(
        (
            view["cards"].as_array().unwrap().len(),
            view["cost_ms"].clone()
        ),
        (4, json!(2000))
    );
    assert_eq!(
        call(&state, json!({"index": 1, "answer": 0}), 500).unwrap_err(),
        "wrong_card"
    );
    assert_eq!(
        call(&state, json!({"index": 0, "answer": 4}), 500).unwrap_err(),
        "invalid_move"
    );
    let (s1, said, finished, pause) = call(
        &state,
        json!({"index": 0, "answer": right(&puzzle, 0)}),
        800,
    )
    .unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["next"]["index"].clone(),
            finished,
            pause
        ),
        (json!("right"), json!(4), false, 0)
    );
    // a wrong colour: 2 s off the clock
    let other = (right(&puzzle, 1) + 1) % 4;
    let (s2, said, ..) = call(&s1, json!({"index": 1, "answer": other}), 1_300).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["penalty_ms"].clone(),
            said["answer"].clone()
        ),
        (json!("wrong"), json!(2000), json!(right(&puzzle, 1)))
    );
    // card 2's own time (steep, two cards answered: 2,346 ms) and its 1.5 s of grace count from when it was served
    let limit =
        ok("color_clash.view", json!({"puzzle": puzzle, "state": s2}))["cards"][0]["limit_ms"]
            .as_i64()
            .unwrap();
    assert_eq!(limit, 2_346);
    let (_, said, ..) = call(
        &s2,
        json!({"index": 2, "answer": right(&puzzle, 2)}),
        1_300 + limit + 1_500,
    )
    .unwrap();
    assert_eq!(said["result"], json!("right"));
    let (s3, said, ..) = call(
        &s2,
        json!({"index": 2, "answer": right(&puzzle, 2)}),
        1_300 + limit + 1_501,
    )
    .unwrap();
    assert_eq!(said["result"], json!("slow"));
    // a null answer is the card's time running out; `ready` starts the card's time again
    let (_, said, ..) = call(&s2, json!({"index": 2, "answer": null}), 1_400).unwrap();
    assert_eq!(said["result"], json!("slow"));
    let (s4, said, ..) = call(&s2, json!({"index": 2, "action": "ready"}), 9_000).unwrap();
    assert_eq!(said["ready"], json!(true));
    let (_, said, ..) = call(&s4, json!({"index": 2, "answer": right(&puzzle, 2)}), 9_500).unwrap();
    assert_eq!(said["result"], json!("right"));
    let facts = ok("color_clash.result", json!({"puzzle": puzzle, "state": s3}));
    assert_eq!(
        (
            facts["right"].clone(),
            facts["wrong"].clone(),
            facts["timeouts"].clone(),
            facts["penalty_ms"].clone()
        ),
        (json!(1), json!(2), json!(1), json!(4000))
    );
    // the game's clock is the limit less the penalty, and 1.5 s of grace
    let end = 30_000 - 2_000;
    assert_eq!(
        call(
            &s2,
            json!({"index": 2, "answer": right(&puzzle, 2)}),
            end + 1_500
        )
        .unwrap()
        .1["result"],
        json!("slow")
    );
    let (over, said, finished, _) = call(
        &s2,
        json!({"index": 2, "answer": right(&puzzle, 2)}),
        end + 1_501,
    )
    .unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    assert_eq!(
        call(&over, json!({"index": 2, "answer": 0}), end + 2_000).unwrap_err(),
        "game_finished"
    );
}

#[test]
fn thirty_answers_at_under_250_ms_apart_are_flagged() {
    let puzzle = made(5, json!({"time_limit_s": 60}));
    let timing = |state: &Value| {
        ok(
            "color_clash.timing",
            json!({"puzzle": puzzle, "state": state}),
        )
    };
    let mut state = ok("color_clash.start", json!({"puzzle": puzzle}));
    let go = |state: &Value, at: usize, ms: i64| {
        moved("color_clash.move", json!({"puzzle": puzzle, "state": state, "move": {"index": at, "answer": right(&puzzle, at)}, "elapsed_ms": ms})).unwrap().0
    };
    assert_eq!(timing(&state), json!({"min_time_ms": 0, "fast_play": {}}));
    // 30 answers 249.5 ms apart on average (a 7,235 ms span over 29 gaps → 249.48): too quick; the 31st slows it
    for at in 0..30 {
        state = go(&state, at, 100 + 7_235 * at as i64 / 29);
    }
    assert_eq!(
        timing(&state)["fast_play"],
        json!({"quick_answers": "30 answers 249 ms apart on average"})
    );
    // 29 answers: not enough to tell
    let mut few = ok("color_clash.start", json!({"puzzle": puzzle}));
    for at in 0..29 {
        few = go(&few, at, 100 + at as i64 * 10);
    }
    assert_eq!(timing(&few)["fast_play"], json!({}));
    // 30 answers at exactly 250 ms apart: not quicker than that
    let mut even = ok("color_clash.start", json!({"puzzle": puzzle}));
    for at in 0..30 {
        even = go(&even, at, 250 * at as i64);
    }
    assert_eq!(timing(&even)["fast_play"], json!({}));
    for call in [
        "color_clash.hints",
        "color_clash.copy",
        "color_clash.issues",
    ] {
        assert!(
            fails(call, json!({"puzzle": puzzle, "state": state, "seed": 1})),
            "{call}"
        );
    }
}
