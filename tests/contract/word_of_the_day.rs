//! Mystery Word (La Promo's `word_of_the_day`) against La Promo's Python (`word_of_the_day_play.json`)
//! and on its own.

use super::{codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

/// The day's puzzle: its content, its dictionary and its settings.
fn puzzle_of(case: &Value, dictionary: &Value) -> Value {
    let mut content = case["content"].clone();
    let key = content["length_key"].as_str().unwrap().to_string();
    content["valid"] = dictionary[key.as_str()].clone();
    ok(
        "word_of_the_day.make",
        json!({"seed": 1, "settings": case["settings"], "content": content}),
    )
}

#[test]
fn word_of_the_day_plays_match_python() {
    let fx = fixture("word_of_the_day_play");
    let dictionary = fx["dictionary"].clone();
    let (mut hints, mut solved, mut kinds) = (0, 0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "word_of_the_day",
        &fx["plays"],
        |case| puzzle_of(case, &dictionary),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "word_of_the_day.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            let want = &case["result"];
            for key in ["solved", "tries", "found_ms", "greens", "yellows", "hints"] {
                assert_eq!(facts[key], want[key], "{key}");
            }
            hints += state["hints"].as_array().unwrap().len();
            solved += usize::from(facts["solved"] == true);
            for h in state["hints"].as_array().unwrap() {
                kinds.insert(h["key"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(
        steps > 180 && hints >= 15 && solved >= 3,
        "{steps} steps, {hints} hints, {solved} solved"
    );
    assert_eq!(kinds.len(), 5, "{kinds:?}");
    println!("word_of_the_day: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn a_guess_is_a_word_of_the_dictionary_or_the_bank_and_hints_come_in_order() {
    let fx = fixture("word_of_the_day_play");
    let case = &fx["plays"][0];
    let p = puzzle_of(case, &fx["dictionary"]);
    let word = p["word"].as_str().unwrap().to_string();
    let state = ok("word_of_the_day.start", json!({"puzzle": p}));
    let go = |state: &Value, guess: Value| {
        moved(
            "word_of_the_day.move",
            json!({"puzzle": p, "state": state, "move": {"guess": guess}, "elapsed_ms": 3_000}),
        )
    };
    for (guess, code) in [
        (json!("abc"), "invalid_guess"),
        (json!(" x "), "invalid_guess"),
        (json!(12345), "invalid_guess"),
        (Value::Null, "invalid_guess"),
        (json!("zzzzz"), "not_in_word_list"),
    ] {
        let got = go(&state, guess.clone());
        // a made-up word is refused in the dictionary's length, whatever the length
        if !(guess == json!("zzzzz") && word.len() != 5) {
            assert_eq!(got.unwrap_err(), code, "{guess}");
        }
    }
    assert!(
        ok(
            "word_of_the_day.hint",
            json!({"puzzle": p, "state": state, "key": "x"})
        )["error"]
            .is_object()
    );
    let kinds = ok(
        "word_of_the_day.hints",
        json!({"puzzle": p, "state": state, "max": 5}),
    );
    let list = kinds["hints"].as_array().unwrap();
    let mut open = false;
    for h in list {
        // in order: once a hint can be taken, the ones after it are locked
        if open {
            assert_eq!(h["state"], "locked");
            assert_eq!(h["why"]["code"], "in_order");
        }
        open |= h["state"] == "available";
    }
    let (s, said, ..) = go(&state, json!(word.to_uppercase())).unwrap();
    assert_eq!(
        (said["solved"].clone(), s["found_ms"].clone()),
        (json!(true), json!(3_000))
    );
    assert!(fails(
        "word_of_the_day.make",
        json!({"seed": 1, "content": {"word": "ab", "length": 2, "max_tries": 6, "valid": []}})
    ));
    assert!(fails(
        "word_of_the_day.make",
        json!({"seed": 1, "content": {"word": "hello", "length": 5, "max_tries": 2, "valid": ["hello"]}})
    ));
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let fx = fixture("word_of_the_day_play");
    let mut seen = std::collections::BTreeSet::new();
    for case in fx["issues"].as_array().unwrap() {
        let p = puzzle_of(case, &fx["dictionary"]);
        let got = ok(
            "word_of_the_day.issues",
            json!({"puzzle": p, "content": case["bank"]}),
        );
        assert_eq!(got, case["issues"], "{}", case["content"]["word"]);
        seen.extend(codes(&got));
    }
    for code in ["word_gone", "hints_changed", "word_repeats"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
    assert!(seen.len() >= 5, "{seen:?}");
}
