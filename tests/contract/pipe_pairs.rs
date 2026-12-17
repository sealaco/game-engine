//! Pipe Pairs' contract calls against La Promo's Python (`pipe_pairs_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn pipe_pairs_plays_match_python() {
    let steps = replay_plays(
        "pipe_pairs",
        &fixture("pipe_pairs_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "pipe_pairs.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(facts["done"], case["done"]);
        },
    );
    assert!(steps > 80, "{steps} steps");
    println!("pipe_pairs: {steps} moves agree with Python");
}

#[test]
fn days_made_from_a_seed_fill_with_their_solutions() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"boards": [{"size": 4, "fast_s": 5}]})),
        (
            3,
            json!({"boards": [{"size": 9, "fast_s": 80}, {"size": 6, "fast_s": 9}]}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("pipe_pairs.make", ask.clone());
        assert_eq!(puzzle, ok("pipe_pairs.make", ask));
        let boards = puzzle["boards"].as_array().unwrap();
        let mut state = ok("pipe_pairs.start", json!({"puzzle": puzzle}));
        for (i, board) in boards.iter().enumerate() {
            let mv = json!({"board": i, "paths": board["solution"]});
            let (next, answer, finished, _) = moved(
                "pipe_pairs.move",
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": 1000 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(answer["result"], "filled");
            assert_eq!(finished, i + 1 == boards.len());
            state = next;
        }
    }
    assert!(fails(
        "pipe_pairs.make",
        json!({"seed": 1, "settings": {"boards": []}})
    ));
}
