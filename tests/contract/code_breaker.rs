//! Code Breaker's contract calls against La Promo's Python (`code_breaker_play.json`) and on their
//! own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn code_breaker_plays_match_python() {
    let steps = replay_plays(
        "code_breaker",
        &fixture("code_breaker_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "code_breaker.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            let hints = ok(
                "code_breaker.hints",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(hints["try"], case["try"]);
            assert_eq!(hints["hints"], json!([]));
            let start = ok("code_breaker.start", json!({"puzzle": puzzle}));
            let first = ok(
                "code_breaker.hints",
                json!({"puzzle": puzzle, "state": start}),
            );
            assert_eq!(first["try"], case["try_start"]);
        },
    );
    assert!(steps > 120, "{steps} guesses");
    println!("code_breaker: {steps} moves agree with Python");
}

#[test]
fn codes_made_from_a_seed_are_cracked_by_the_secret() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"length": 6, "symbols": 10, "repeats": true, "max_guesses": 15}),
        ),
        (3, json!({"length": 3, "symbols": 6, "max_guesses": 6})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("code_breaker.make", ask.clone());
        assert_eq!(puzzle, ok("code_breaker.make", ask));
        let state = ok("code_breaker.start", json!({"puzzle": puzzle}));
        let (_, answer, finished, _) = moved(
            "code_breaker.move",
            json!({"puzzle": puzzle, "state": state, "move": {"guess": puzzle["secret"]}, "elapsed_ms": 5000}),
        )
        .unwrap();
        assert_eq!((answer["won"].as_bool(), finished), (Some(true), true));
    }
    assert!(fails(
        "code_breaker.make",
        json!({"seed": 1, "settings": {"length": 7}})
    ));
}
