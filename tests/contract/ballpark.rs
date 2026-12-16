//! Ballpark against La Promo's Python (`ballpark_play.json`) and on its own.

use super::{assert_within, check_copy, codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn ballpark_plays_match_python() {
    let mut results = std::collections::BTreeSet::new();
    let steps = replay_plays(
        "ballpark",
        &fixture("ballpark_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |_, _, state| {
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 250, "{steps} steps");
    assert_eq!(
        results.len(),
        4,
        "spot, close, far and timeout: {results:?}"
    );
    println!("ballpark: {steps} moves agree with Python");
}

/// One number, `answer`, played with the guess `guess` after 1 s: the answer's view.
fn guessed(answer: &str, guess: &str, zero_at: f64) -> Value {
    let puzzle = ok(
        "ballpark.make",
        json!({"seed": 1, "settings": {"clock_s": 20, "zero_at": zero_at},
               "content": {"numbers": [{"id": "n", "question": "q", "answer": answer, "unit": "u",
                                         "fact": "f", "category": "c", "difficulty": "easy"}]}}),
    );
    let state = ok("ballpark.start", json!({"puzzle": puzzle}));
    let (_, said, ..) = moved(
        "ballpark.move",
        json!({"puzzle": puzzle, "state": state, "move": {"guess": guess}, "elapsed_ms": 1_000}),
    )
    .unwrap();
    said
}

#[test]
fn how_close_a_guess_is_matches_pythons_exactly_and_to_the_rounding() {
    let rows = fixture("ballpark_play")["shares"].clone();
    for row in rows.as_array().unwrap() {
        let said = guessed(
            row["answer"].as_str().unwrap(),
            row["guess"].as_str().unwrap(),
            row["zero_at"].as_f64().unwrap(),
        );
        assert_eq!(said["times"], row["times"], "{row}");
        assert_eq!(said["share"], row["share"], "{row}");
        let want = if row["spot"] == true {
            "spot"
        } else if row["close"] == true {
            "close"
        } else {
            "far"
        };
        assert_eq!(said["result"], want, "{row}");
    }
    assert!(rows.as_array().unwrap().len() > 500);
    // the exact number, a half-point tie (2× off with the share falling to 0 at 256×: 87.5 → 88)
    assert_eq!(guessed("10", "10", 3.0)["result"], "spot");
    assert_eq!(guessed("10", "20", 256.0)["share"], 88);
    assert_eq!(guessed("10", "30", 3.0)["result"], "far");
    assert_eq!(guessed("10", "1", 3.0)["direction"], "low");
}

#[test]
fn guesses_are_read_as_la_promos_server_reads_them() {
    for (guess, ok_) in [
        (json!("12"), true),
        (json!(" 12.5 "), true),
        (json!(12), true),
        (json!("12.50"), true),
        (json!("99999999999999.99"), true),
        (json!("100000000000000"), false),
        (json!("0"), false),
        (json!("1e3"), false),
        (json!("-5"), false),
        (json!("5."), false),
        (json!(".5"), false),
        (json!("1.234"), false),
        (json!("1,000"), false),
        (json!("٣"), false),
        (json!(1.5), false),
        (json!(true), false),
    ] {
        let puzzle = ok(
            "ballpark.make",
            json!({"seed": 1, "content": {"numbers": [{"id": "n", "question": "q", "answer": "12", "unit": "",
                    "fact": "f", "category": "c", "difficulty": "easy"}]}}),
        );
        let state = ok("ballpark.start", json!({"puzzle": puzzle}));
        let got = moved(
            "ballpark.move",
            json!({"puzzle": puzzle, "state": state, "move": {"guess": guess}, "elapsed_ms": 1_000}),
        );
        assert_eq!(got.is_ok(), ok_, "{guess}");
        if let Err(code) = got {
            assert_eq!(code, "invalid_guess");
        }
    }
    // the guess is kept without trailing zeros
    assert_eq!(guessed("12", "12.50", 3.0)["guess"], "12.5");
    assert_eq!(guessed("12", "0012.00", 3.0)["guess"], "12");
}

#[test]
fn days_are_made_from_content_and_checked_against_the_bank() {
    for case in fixture("ballpark_play")["plays"].as_array().unwrap() {
        let p = &case["puzzle"];
        let made = ok(
            "ballpark.make",
            json!({"seed": 3, "settings": {"clock_s": p["clock_s"], "zero_at": p["zero_at"]},
                   "content": {"numbers": p["numbers"], "relaxed": p["relaxed"]}}),
        );
        assert_within(&made, p);
    }
    for (settings, content) in [
        (json!({"zero_at": 1.0}), json!({"numbers": []})),
        (
            json!({}),
            json!({"numbers": [{"id": "n", "question": "q", "answer": "0", "unit": "", "fact": "", "category": "", "difficulty": ""}]}),
        ),
        (json!({}), Value::Null),
    ] {
        assert!(fails(
            "ballpark.make",
            json!({"seed": 1, "settings": settings, "content": content})
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("ballpark_play")["issues"].as_array().unwrap() {
        let got = ok(
            "ballpark.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"]);
        assert_eq!(
            ok("ballpark.issues", json!({"puzzle": case["puzzle"]})),
            case["relaxed_only"]
        );
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("number_gone") && seen.contains("number_changed"),
        "{seen:?}"
    );
    let day = &fixture("ballpark_play")["plays"][0]["puzzle"];
    check_copy("ballpark", day, "numbers", "id", |i| i["answer"].clone());
}
