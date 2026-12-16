//! This or That against La Promo's Python (`this_or_that_play.json`) and on its own.

use super::{assert_within, codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn this_or_that_plays_match_python() {
    let mut results = std::collections::BTreeSet::new();
    let steps = replay_plays(
        "this_or_that",
        &fixture("this_or_that_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "this_or_that.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            let tally = &case["tally"];
            for key in ["right_ms", "wrong", "skipped", "unplayed", "chosen"] {
                assert_eq!(facts[key], tally[key], "{key}");
            }
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 300, "{steps} steps");
    for r in ["skipped", "right", "wrong", "timeout"] {
        assert!(results.contains(r), "{r} in {results:?}");
    }
    println!("this_or_that: {steps} moves agree with Python");
}

#[test]
fn the_puzzle_made_from_content_is_the_day_with_its_clocks() {
    for case in fixture("this_or_that_play")["plays"].as_array().unwrap() {
        let p = &case["puzzle"];
        let content = json!({"theme": p["theme"], "theme_name": p["theme_name"], "question": p["question"], "types": p["types"],
                              "per_type": p["per_type"], "short": p["short"], "swaps": p["swaps"], "pairs": p["pairs"]});
        let settings = json!({"choose_s": p["choose_s"], "quiz_on": p["quiz_on"], "quiz_s": p["quiz_s"],
                               "show_explanation": p["show_explanation"], "no_same_type": p["no_same_type"]});
        assert_within(
            &ok(
                "this_or_that.make",
                json!({"seed": 1, "settings": settings, "content": content}),
            ),
            p,
        );
    }
    let p = &fixture("this_or_that_play")["plays"][0]["puzzle"];
    for (settings, content) in [
        (
            json!({"choose_s": 0}),
            json!({"types": p["types"], "pairs": p["pairs"]}),
        ),
        (json!({}), json!({"types": [], "pairs": []})),
        (json!({}), Value::Null),
    ] {
        assert!(fails(
            "this_or_that.make",
            json!({"seed": 1, "settings": settings, "content": content})
        ));
    }
}

#[test]
fn the_beats_and_banners_are_off_the_clock_and_a_move_out_of_turn_is_refused() {
    let p = fixture("this_or_that_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["puzzle"]["quiz_on"] == true)
        .unwrap()["puzzle"]
        .clone();
    let state = ok("this_or_that.start", json!({"puzzle": p}));
    let go = |state: &Value, mv: Value, ms: i64| {
        moved(
            "this_or_that.move",
            json!({"puzzle": p, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    for mv in [
        json!({"type": "answer", "answer": true}),
        json!({"type": "next"}),
        json!({}),
        json!({"type": "pick", "side": 2}),
        json!({"type": "pick"}),
    ] {
        assert_eq!(go(&state, mv, 500).unwrap_err(), "invalid_move");
    }
    let (s, said, _, beat) = go(&state, json!({"type": "pick", "side": 0}), 2_000).unwrap();
    assert_eq!((beat, s["phase"].clone()), (650, json!("quiz")));
    assert!(said["picked"]["key"].is_string() && said["fact"]["fact"].is_string());
    assert!(
        said["fact"].get("answer").is_none(),
        "the fact's answer isn't sent before it is answered"
    );
    // a time out on the pair: the banner is off the clock
    let window = p["choose_s"].as_i64().unwrap() * 1000;
    let (s2, said, _, banner) = go(&state, json!({"type": "pick", "side": null}), window).unwrap();
    assert_eq!(
        (said["result"].clone(), banner, s2["at"].clone()),
        (json!("skipped"), 900, json!(1))
    );
    assert_eq!(
        go(&state, json!({"type": "pick", "side": null}), 100).unwrap_err(),
        "time_left"
    );
    let late = go(&state, json!({"type": "pick", "side": 1}), window + 3_000).unwrap();
    assert_eq!(
        (late.1["result"].clone(), late.3),
        (json!("skipped"), 3_000 + 900)
    );
}

#[test]
fn days_are_checked_against_the_cards_as_they_are_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("this_or_that_play")["issues"].as_array().unwrap() {
        let got = ok(
            "this_or_that.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(
            got,
            case["issues"],
            "{}",
            case["content"]["cards"].as_array().unwrap().len()
        );
        assert_eq!(
            ok("this_or_that.issues", json!({"puzzle": case["puzzle"]})),
            case["no_bank"]
        );
        seen.extend(codes(&got));
    }
    for code in ["card_gone", "card_changed", "types_changed"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
    assert!(
        seen.iter()
            .any(|c| c == "card_twice" || c == "same_type" || c == "type_short"),
        "{seen:?}"
    );
}

#[test]
fn a_state_that_does_not_fit_the_puzzle_is_a_malformed_call() {
    let p = fixture("this_or_that_play")["plays"][0]["puzzle"].clone();
    let n = p["pairs"].as_array().unwrap().len();
    let start = ok("this_or_that.start", json!({"puzzle": p}));
    for change in [
        json!({"at": n}),
        json!({"phase": "reveal"}),
        json!({"phase": "quiz"}),
        json!({"phase": "later"}),
        json!({"phase": "reveal", "at": n - 1, "answers": [{"pos": n - 1, "left": "a", "right": "b", "side": 0, "card": "a", "type": "R",
                "choose_ms": 1, "result": "right", "answer": true, "quiz_ms": 1}]}),
    ] {
        let mut state = start.clone();
        for (k, v) in change.as_object().unwrap() {
            state[k] = v.clone();
        }
        assert!(
            fails("this_or_that.view", json!({"puzzle": p, "state": state})),
            "{change}"
        );
    }
}
