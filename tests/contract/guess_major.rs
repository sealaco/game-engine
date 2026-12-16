//! Guess the Major against La Promo's Python (`guess_major_play.json`) and on its own.

use super::{codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn guess_major_plays_match_python() {
    let (mut hints, mut found, mut marks) = (0, 0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "guess_major",
        &fixture("guess_major_play")["plays"],
        |case| made("guess_major", case),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "guess_major.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            let want = &case["result"];
            for key in ["found", "tries", "found_ms", "rows", "hints"] {
                assert_eq!(facts[key], want[key], "{key}");
            }
            hints += state["hints"].as_array().unwrap().len();
            found += usize::from(facts["found"] == true);
            for rec in case["steps"].as_array().unwrap() {
                for b in rec["response"]["row"]["boxes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    marks.insert(format!("{}{}", b["mark"], b["arrow"]));
                }
            }
        },
    );
    assert!(
        steps > 120 && hints >= 8 && found >= 2,
        "{steps} steps, {hints} hints, {found} found"
    );
    assert!(marks.len() >= 6, "{marks:?}");
    println!("guess_major: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn a_guess_is_found_by_name_or_slug_and_a_hint_is_hidden_where_the_major_has_no_text() {
    let case = &fixture("guess_major_play")["plays"][0];
    let p = made("guess_major", case);
    let state = ok("guess_major.start", json!({"puzzle": p}));
    let go = |state: &Value, guess: Value| {
        moved(
            "guess_major.move",
            json!({"puzzle": p, "state": state, "move": {"guess": guess}, "elapsed_ms": 4_000}),
        )
    };
    let name = p["majors"][3]["name"].clone();
    let (s, said, ..) = go(
        &state,
        json!(format!(" {} ", name.as_str().unwrap().to_uppercase())),
    )
    .unwrap();
    assert_eq!(said["row"]["try"], 1);
    assert_eq!(
        go(&s, p["majors"][3]["slug"].clone()).unwrap_err(),
        "already_guessed"
    );
    for bad in [
        json!("Nothing"),
        json!(""),
        json!(5),
        json!("x".repeat(201)),
        Value::Null,
    ] {
        assert_eq!(go(&state, bad).unwrap_err(), "not_a_major");
    }
    let (found, said, finished, _) = go(&s, p["mystery"]["slug"].clone()).unwrap();
    assert_eq!(
        (said["found"].clone(), finished, found["found_ms"].clone()),
        (json!(true), true, json!(4_000))
    );
    for (hint, text) in [("day", "typical_day"), ("famous", "famous_graduate")] {
        let got = ok(
            "guess_major.hint",
            json!({"puzzle": p, "state": state, "key": hint}),
        );
        if p["mystery"][text]
            .as_str()
            .is_some_and(|t| !t.trim().is_empty())
        {
            assert_eq!(got["hint"][hint], p["mystery"][text]);
        } else {
            assert!(got["error"].is_object());
        }
    }
    let letter = ok(
        "guess_major.hint",
        json!({"puzzle": p, "state": state, "key": "letter"}),
    );
    assert_eq!(
        letter["hint"]["letter"],
        json!(p["mystery"]["name"].as_str().unwrap()[..1].to_uppercase())
    );
    assert!(fails(
        "guess_major.make",
        json!({"seed": 1, "settings": {"tries": 1}, "content": case["content"]})
    ));
    assert!(fails(
        "guess_major.make",
        json!({"seed": 1, "content": {"mystery": {"x": 1}, "majors": []}})
    ));
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("guess_major_play")["issues"].as_array().unwrap() {
        let p = made("guess_major", case);
        let got = ok(
            "guess_major.issues",
            json!({"puzzle": p, "content": case["bank"]}),
        );
        assert_eq!(
            got, case["issues"],
            "{}",
            case["content"]["mystery"]["name"]
        );
        seen.extend(codes(&got));
    }
    for code in ["major_gone", "major_changed", "bank_changed"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
    assert!(seen.len() >= 5, "{seen:?}");
}
