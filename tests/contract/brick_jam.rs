//! Brick Jam's contract calls against La Promo's Python (`brick_jam_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

/// The moves of a `[brick, place, leaves]` list, as the call takes them.
fn as_move(m: &Value) -> Value {
    if m[2] == 1 {
        json!({"brick": m[0], "out": m[1]})
    } else {
        json!({"brick": m[0], "to": m[1]})
    }
}

#[test]
fn brick_jam_plays_match_python() {
    let steps = replay_plays(
        "brick_jam",
        &fixture("brick_jam_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "brick_jam.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            assert_eq!(
                ok("brick_jam.issues", json!({"puzzle": puzzle})),
                case["issues"]
            );
            let start = ok("brick_jam.start", json!({"puzzle": puzzle}));
            let timing = ok(
                "brick_jam.timing",
                json!({"puzzle": puzzle, "state": start}),
            );
            assert_eq!(timing, case["timing"]);
            // the fewest moves found from the board alone are no more than La Promo's
            let found = ok("brick_jam.solve", json!({"puzzle": puzzle}));
            let fewest = found["moves"].as_u64().expect("a solution");
            assert!(fewest <= case["fewest"].as_u64().unwrap(), "{fewest}");
        },
    );
    assert!(steps > 400, "{steps} steps");
    println!("brick_jam: {steps} moves agree with Python");
}

#[test]
fn boards_made_from_a_seed_are_cleared_by_their_solution() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"rows": 5, "cols": 5, "bricks": 4, "colours": 3, "arrows": 0, "frozen_gates": 0, "extra_moves": 0}),
        ),
        (
            3,
            json!({"rows": 7, "cols": 6, "bricks": 10, "stacks": 2, "ice_blocks": 1}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("brick_jam.make", ask.clone());
        assert_eq!(puzzle, ok("brick_jam.make", ask));
        let mut state = ok("brick_jam.start", json!({"puzzle": puzzle}));
        let solution = puzzle["solution"].as_array().unwrap();
        for (i, m) in solution.iter().enumerate() {
            let (next, _, finished, _) = moved(
                "brick_jam.move",
                json!({"puzzle": puzzle, "state": state, "move": as_move(m), "elapsed_ms": 500 * (i + 1)}),
            )
            .unwrap_or_else(|code| panic!("move {i} of {solution:?}: {code}"));
            assert_eq!(finished, i + 1 == solution.len());
            state = next;
        }
        let facts = ok(
            "brick_jam.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (facts["solved"].as_bool(), facts["moves"].as_u64()),
            (Some(true), Some(solution.len() as u64))
        );
    }
    assert!(fails(
        "brick_jam.make",
        json!({"seed": 1, "settings": {"colours": 9}})
    ));
}
