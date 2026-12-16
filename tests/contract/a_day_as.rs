//! A Day As… against La Promo's Python (`a_day_as_play.json`) and on its own.

use super::{codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn a_day_as_plays_match_python() {
    let (mut hints, mut results, mut perfect) = (0, std::collections::BTreeSet::new(), 0);
    let steps = replay_plays(
        "a_day_as",
        &fixture("a_day_as_play")["plays"],
        |case| made("a_day_as", case),
        &[],
        |case, puzzle, state| {
            hints += state["hints"].as_array().unwrap().len();
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
            let facts = ok("a_day_as.result", json!({"puzzle": puzzle, "state": state}));
            assert_eq!(facts["perfect"], case["perfect"]);
            perfect += usize::from(facts["perfect"] == true);
        },
    );
    assert!(steps > 200 && hints >= 4, "{steps} steps, {hints} hints");
    assert!(results.len() >= 4, "{results:?}");
    println!("a_day_as: {steps} moves agree with Python ({hints} hints, {perfect} perfect days)");
}

#[test]
fn the_intro_is_off_the_clock_and_a_day_is_refused_what_it_cannot_play() {
    let case = &fixture("a_day_as_play")["plays"][0];
    let content = case["content"].clone();
    let puzzle = ok(
        "a_day_as.make",
        json!({"seed": 1, "settings": {"intro_screen": true, "seconds": 20}, "content": content}),
    );
    let state = ok("a_day_as.start", json!({"puzzle": puzzle}));
    assert_eq!(
        ok("a_day_as.view", json!({"puzzle": puzzle, "state": state}))["intro"],
        true
    );
    let go = |state: &Value, mv: Value, ms: i64| {
        moved(
            "a_day_as.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    assert_eq!(
        go(&state, json!({"choice": 0}), 500).unwrap_err(),
        "invalid_move"
    );
    let (begun, said, _, pause) = go(&state, json!({"type": "begin"}), 7_000).unwrap();
    assert_eq!(
        (pause, said["situation"]["index"].clone()),
        (7_000, json!(0))
    );
    assert_eq!(begun["shown_ms"], 0);
    assert_eq!(
        go(&begun, json!({"type": "begin"}), 7_100).unwrap_err(),
        "invalid_move"
    );
    // a time out is only the time running out
    assert_eq!(
        go(&begun, json!({"choice": null}), 5_000).unwrap_err(),
        "time_left"
    );
    let (_, said, ..) = go(&begun, json!({"choice": null}), 19_500).unwrap();
    assert_eq!(said["result"], "timeout");
    for bad in [
        json!({"choice": 3}),
        json!({"choice": -1}),
        json!({"choice": true}),
        json!({}),
    ] {
        assert_eq!(go(&begun, bad, 5_000).unwrap_err(), "invalid_move");
    }
    for (settings, content) in [
        (json!({"seconds": 0}), content.clone()),
        (
            json!({}),
            json!({"story": content["story"], "situations": []}),
        ),
        (json!({}), Value::Null),
    ] {
        assert!(fails(
            "a_day_as.make",
            json!({"seed": 1, "settings": settings, "content": content})
        ));
    }
}

#[test]
fn days_are_checked_against_the_stories_bank_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("a_day_as_play")["issues"].as_array().unwrap() {
        let puzzle = made("a_day_as", case);
        let got = ok(
            "a_day_as.issues",
            json!({"puzzle": puzzle, "content": case["bank"]}),
        );
        assert_eq!(
            got,
            case["issues"],
            "{}",
            case["bank"]["stories"].as_array().map_or(0, Vec::len)
        );
        seen.extend(codes(&got));
        assert_eq!(ok("a_day_as.issues", json!({"puzzle": puzzle})), json!([]));
    }
    for code in ["story_gone", "story_changed", "not_ready"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
}
