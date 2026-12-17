//! Make 24's contract calls against La Promo's Python (`make_24_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn make_24_plays_match_python() {
    let fx = fixture("make_24_play");
    let steps = replay_plays(
        "make_24",
        &fx["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok("make_24.result", json!({"puzzle": puzzle, "state": state}));
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            let solved = ok("make_24.solve", json!({"puzzle": puzzle}));
            for (got, want) in solved["puzzles"]
                .as_array()
                .unwrap()
                .iter()
                .zip(case["solved"].as_array().unwrap())
            {
                assert_eq!(got["solved"], *want);
            }
            let found = ok(
                "make_24.issues",
                json!({"puzzle": puzzle, "content": case["issues"][1]}),
            );
            assert_eq!(found, case["issues"][0]);
            assert_eq!(
                ok("make_24.reveal", json!({"puzzle": puzzle, "state": state})),
                json!(null)
            );
        },
    );
    assert!(steps > 400, "{steps} steps");
    println!("make_24: {steps} moves agree with Python");
}

#[test]
fn sets_made_from_a_seed_are_solved_by_their_answers() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"target": 27, "set_size": 5, "num_min": 1, "num_max": 9, "skips_max": 0}),
        ),
        (
            3,
            json!({"set_size": 8, "allow_fractions": true, "ops_allowed": ["+", "-", "*"]}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("make_24.make", ask.clone());
        assert_eq!(puzzle, ok("make_24.make", ask));
        let mut state = ok("make_24.start", json!({"puzzle": puzzle}));
        let all = puzzle["puzzles"].as_array().unwrap();
        for (i, p) in all.iter().enumerate() {
            let (next, answer, finished, _) = moved(
                "make_24.move",
                json!({"puzzle": puzzle, "state": state,
                       "move": {"type": "answer", "expression": p["answer"]}, "elapsed_ms": 2000 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(answer["result"], "solved");
            assert_eq!(finished, i + 1 == all.len());
            state = next;
        }
        let facts = ok("make_24.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["solved"], all.len());
    }
    assert!(fails(
        "make_24.make",
        json!({"seed": 1, "settings": {"set_size": 2}})
    ));
    assert!(fails(
        "make_24.make",
        json!({"seed": 1, "settings": {"ops_allowed": ["^"]}})
    ));
}

#[test]
fn a_wrong_answer_is_refused_and_counted() {
    let puzzle = ok("make_24.make", json!({"seed": 1, "settings": {}}));
    let state = ok("make_24.start", json!({"puzzle": puzzle}));
    let got = ok(
        "make_24.move",
        json!({"puzzle": puzzle, "state": state, "move": {"type": "answer", "expression": "1+1"}}),
    );
    assert_eq!(got["error"]["code"], "invalid_answer");
    assert_eq!(got["error"]["state"]["wrong"], 1);
}

#[test]
fn mossgrids_own_solve_and_check_are_still_there() {
    let found = ok(
        "make_24.solve",
        json!({"numbers": [1, 2, 3, 4], "target": 24, "ops": ["+", "-", "*", "/"], "fractions": false}),
    );
    assert!(found["answer"].is_string());
}
