//! Two Truths and a Lie against La Promo's Python (`two_truths_play.json`) and on its own.

use super::{assert_within, check_copy, codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

/// The lie's text and the true statement the hint marks, whatever their places.
fn pointed(item: &Value) -> Value {
    let text = |k: &Value| item["statements"][k.as_u64().unwrap() as usize].clone();
    json!([text(&item["lie"]), text(&item["truth_hint"])])
}

#[test]
fn two_truths_plays_match_python() {
    let (mut hints, mut results) = (0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "two_truths",
        &fixture("two_truths_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |_, _, state| {
            hints += state["hints"].as_array().unwrap().len();
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 300 && hints >= 8, "{steps} steps, {hints} hints");
    assert_eq!(results.len(), 3, "{results:?}");
    println!("two_truths: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn the_puzzle_made_from_content_is_the_day_with_its_clock() {
    for case in fixture("two_truths_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let made = ok(
            "two_truths.make",
            json!({"seed": 3, "settings": {"clock_s": puzzle["clock_s"]},
                   "content": {"rounds": puzzle["rounds"], "relaxed": puzzle["relaxed"]}}),
        );
        assert_within(&made, puzzle);
    }
    for content in [
        json!({"rounds": []}),
        Value::Null,
        json!({"rounds": [{"id": "x", "category": "c", "difficulty": "easy", "statements": ["a", "b", "c"],
                            "lie": 3, "truth_hint": 0, "why": "w"}]}),
    ] {
        assert!(
            fails("two_truths.make", json!({"seed": 1, "content": content})),
            "{content}"
        );
    }
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("two_truths_play")["issues"].as_array().unwrap() {
        let got = ok(
            "two_truths.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"], "{}", case["content"]);
        assert_eq!(
            ok("two_truths.issues", json!({"puzzle": case["puzzle"]})),
            case["relaxed_only"]
        );
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("rounds_off") && seen.contains("rounds_changed"),
        "{seen:?}"
    );
}

#[test]
fn a_player_has_their_own_copy_and_the_hint_marks_a_true_statement() {
    let day = fixture("two_truths_play")["plays"][0]["puzzle"].clone();
    for case in fixture("two_truths_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
    {
        check_copy("two_truths", &case["puzzle"], "rounds", "id", pointed);
    }
    let state = ok("two_truths.start", json!({"puzzle": day}));
    let given = ok(
        "two_truths.hint",
        json!({"puzzle": day, "state": state, "key": "one_truth", "elapsed_ms": 500}),
    );
    let truth = given["hint"]["truth"].as_u64().unwrap();
    assert_ne!(json!(truth), day["rounds"][0]["lie"]);
    assert_eq!(
        moved(
            "two_truths.move",
            json!({"puzzle": day, "state": given["state"], "move": {"choice": truth}, "elapsed_ms": 900}),
        )
        .unwrap_err(),
        "invalid_move"
    );
    let lie = day["rounds"][0]["lie"].clone();
    let (_, said, ..) = moved(
        "two_truths.move",
        json!({"puzzle": day, "state": given["state"], "move": {"choice": lie}, "elapsed_ms": 900}),
    )
    .unwrap();
    assert_eq!(
        (said["result"].clone(), said["correct"].clone()),
        (json!("right"), json!(true))
    );
}
