//! Safe Sweep's contract calls against La Promo's Python (`safe_sweep_play.json`) and on their own.

use super::{fails, fixture, ok, replay_plays};
use serde_json::json;

#[test]
fn safe_sweep_plays_match_python() {
    let steps = replay_plays(
        "safe_sweep",
        &fixture("safe_sweep_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "safe_sweep.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            let issues = ok("safe_sweep.issues", json!({"puzzle": puzzle}));
            assert_eq!(issues, case["issues"]);
        },
    );
    assert!(steps > 250, "{steps} steps");
    println!("safe_sweep: {steps} moves agree with Python");
}

#[test]
fn boards_made_from_a_seed_clear_by_opening_every_safe_cell() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"rows": 8, "cols": 6, "mines": 5, "lives": 0})),
        (
            3,
            json!({"rows": 20, "cols": 10, "mines": 60, "lives": 3, "chording": false}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("safe_sweep.make", ask.clone());
        assert_eq!(puzzle, ok("safe_sweep.make", ask));
        let (rows, cols) = (
            puzzle["rows"].as_u64().unwrap() as usize,
            puzzle["cols"].as_u64().unwrap() as usize,
        );
        let mines: Vec<u64> = puzzle["mines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_u64().unwrap())
            .collect();
        let mut state = ok("safe_sweep.start", json!({"puzzle": puzzle}));
        let mut won = false;
        for cell in (0..rows * cols).filter(|&k| !mines.contains(&(k as u64))) {
            let got = ok(
                "safe_sweep.move",
                json!({"puzzle": puzzle, "state": state, "move": {"open": cell}, "elapsed_ms": 1000}),
            );
            if got.get("error").is_some() {
                continue; // opened by a flood already
            }
            state = got["state"].clone();
            won = got["answer"]["won"] == true;
            if won {
                break;
            }
        }
        assert!(won, "every safe cell opened wins");
        let facts = ok(
            "safe_sweep.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (facts["won"].as_bool(), facts["booms"].as_u64()),
            (Some(true), Some(0))
        );
    }
    assert!(fails(
        "safe_sweep.make",
        json!({"seed": 1, "settings": {"rows": 4}})
    ));
}
