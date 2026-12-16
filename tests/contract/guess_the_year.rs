//! Guess the Year against La Promo's Python (`guess_the_year_play.json`) and on its own.

use super::{assert_within, codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn guess_the_year_plays_match_python() {
    let (mut full, mut timeouts) = (0, 0);
    let steps = replay_plays(
        "guess_the_year",
        &fixture("guess_the_year_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |_, puzzle, state| {
            let facts = ok(
                "guess_the_year.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            full += facts["full"].as_u64().unwrap();
            timeouts += facts["timeouts"].as_u64().unwrap();
        },
    );
    assert!(
        steps > 250 && full > 5 && timeouts > 2,
        "{steps} steps, {full} full, {timeouts} timeouts"
    );
    println!("guess_the_year: {steps} moves agree with Python");
}

#[test]
fn the_puzzle_made_from_content_is_the_day_with_its_clock_and_full_years() {
    for case in fixture("guess_the_year_play")["plays"].as_array().unwrap() {
        let p = &case["puzzle"];
        let made = ok(
            "guess_the_year.make",
            json!({"seed": 3, "settings": {"clock_s": p["clock_s"], "full_years": p["full_years"]},
                   "content": {"lo": p["lo"], "hi": p["hi"], "events": p["events"], "relaxed": p["relaxed"]}}),
        );
        assert_within(&made, p);
    }
    let p = &fixture("guess_the_year_play")["plays"][0]["puzzle"];
    for content in [
        Value::Null,
        json!({"lo": 2000, "hi": 1990, "events": p["events"]}),
        json!({"lo": 1, "hi": 2, "events": []}),
    ] {
        assert!(
            fails(
                "guess_the_year.make",
                json!({"seed": 1, "content": content})
            ),
            "{content}"
        );
    }
    // a year off from the right one, and whether it is within `full_years`
    let day = ok(
        "guess_the_year.make",
        json!({"seed": 1, "settings": {"clock_s": 0, "full_years": 2},
               "content": {"lo": 1900, "hi": 2000, "events": [{"id": "e", "category": "c", "year": 1950, "text": "t", "fun": "f"}]}}),
    );
    let state = ok("guess_the_year.start", json!({"puzzle": day}));
    for (year, off, full) in [
        (1950, 0, true),
        (1952, 2, true),
        (1953, 3, false),
        (1900, 50, false),
    ] {
        let (_, said, ..) = moved(
            "guess_the_year.move",
            json!({"puzzle": day, "state": state, "move": {"index": 0, "year": year}, "elapsed_ms": 999_999}),
        )
        .unwrap();
        // no clock per event: never a time out, however late
        assert_eq!(
            (
                said["off"].clone(),
                said["full"].clone(),
                said["result"].clone()
            ),
            (json!(off), json!(full), json!("answered"))
        );
    }
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("guess_the_year_play")["issues"].as_array().unwrap() {
        let got = ok(
            "guess_the_year.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"]);
        assert_eq!(
            ok("guess_the_year.issues", json!({"puzzle": case["puzzle"]})),
            case["relaxed_only"]
        );
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("events_off")
            && seen.contains("events_changed")
            && seen.contains("relaxed_repeat"),
        "{seen:?}"
    );
}
