//! Mirrors' contract calls (La Promo's rules) against La Promo's Python (`mirrors_play.json`) and on
//! their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn mirrors_plays_match_python() {
    let steps = replay_plays(
        "mirrors",
        &fixture("mirrors_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok("mirrors.result", json!({"puzzle": puzzle, "state": state}));
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            assert_eq!(
                ok("mirrors.issues", json!({"puzzle": puzzle})),
                case["issues"]
            );
            let start = ok("mirrors.start", json!({"puzzle": puzzle}));
            assert_eq!(
                ok("mirrors.timing", json!({"puzzle": puzzle, "state": start})),
                case["timing"]
            );
        },
    );
    assert!(steps > 150, "{steps} steps");
    println!("mirrors: {steps} moves agree with Python");
}

#[test]
fn boards_made_from_a_seed_are_solved_by_their_solution() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"size": 5, "targets": 1, "turns": 2, "decoys": 0, "walls": 0}),
        ),
        (
            3,
            json!({"size": 9, "targets": 3, "turns": 8, "decoys": 8, "walls": 6}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("mirrors.make", ask.clone());
        assert_eq!(puzzle, ok("mirrors.make", ask));
        let mut state = ok("mirrors.start", json!({"puzzle": puzzle}));
        let mirrors = puzzle["mirrors"].as_array().unwrap();
        let mut finished = false;
        for (k, cell) in mirrors.iter().enumerate() {
            if state["tilts"][k] == puzzle["solution"][k] {
                continue;
            }
            let got = moved(
                "mirrors.move",
                json!({"puzzle": puzzle, "state": state, "move": {"turn": cell}, "elapsed_ms": 500 * (k + 1)}),
            )
            .unwrap();
            state = got.0;
            finished = got.2;
        }
        assert!(finished, "the solution's tilts light every target");
        let facts = ok("mirrors.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["solved"], true);
        assert_eq!(facts["lit"], facts["targets"]);
    }
    assert!(fails(
        "mirrors.make",
        json!({"seed": 1, "settings": {"size": 4}})
    ));
}

#[test]
fn mossgrids_levels_are_the_contracts_puzzles() {
    let level = ok("mirrors.level", json!({"level": 3}));
    let puzzle = &level["puzzle"];
    let beam = ok(
        "mirrors.beam",
        json!({"puzzle": puzzle, "tilts": puzzle["solution"]}),
    );
    assert_eq!(beam["hit"], puzzle["targets"]);
    let state = ok("mirrors.start", json!({"puzzle": puzzle}));
    assert_eq!(state["tilts"], puzzle["start"]);
}
