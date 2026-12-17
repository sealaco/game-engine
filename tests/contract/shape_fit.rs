//! Shape Fit's contract calls (La Promo's rules) against La Promo's Python (`shape_fit_play.json`)
//! and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn shape_fit_plays_match_python() {
    let steps = replay_plays(
        "shape_fit",
        &fixture("shape_fit_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "shape_fit.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            let start = ok("shape_fit.start", json!({"puzzle": puzzle}));
            assert_eq!(
                ok(
                    "shape_fit.timing",
                    json!({"puzzle": puzzle, "state": start})
                ),
                case["timing"]
            );
        },
    );
    assert!(steps > 250, "{steps} steps");
    println!("shape_fit: {steps} moves agree with Python");
}

#[test]
fn shapes_made_from_a_seed_are_filled_by_their_cut() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"pieces": 2})),
        (3, json!({"pieces": 10})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("shape_fit.make", ask.clone());
        assert_eq!(puzzle, ok("shape_fit.make", ask));
        let cut = puzzle["solution"].as_array().unwrap();
        let area: u64 = puzzle["shape"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .sum();
        let squares: u64 = puzzle["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_array().unwrap().len() as u64)
            .sum();
        assert_eq!(area, squares);
        let mut state = ok("shape_fit.start", json!({"puzzle": puzzle}));
        for (i, put) in cut.iter().enumerate() {
            let got = moved(
                "shape_fit.move",
                json!({"puzzle": puzzle, "state": state,
                       "move": {"place": i, "turns": put["turns"], "at": put["at"]}, "elapsed_ms": 1000 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(got.2, i + 1 == cut.len());
            state = got.0;
        }
        let facts = ok(
            "shape_fit.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (facts["solved"].as_bool(), facts["covered"].as_u64()),
            (Some(true), Some(area))
        );
    }
    assert!(fails(
        "shape_fit.make",
        json!({"seed": 1, "settings": {"pieces": 1}})
    ));
}

#[test]
fn mossgrids_levels_are_the_contracts_puzzles() {
    let level = ok("shape_fit.level", json!({"level": 3}));
    let puzzle = &level["puzzle"];
    let turned = ok(
        "shape_fit.turned",
        json!({"piece": puzzle["pieces"][0], "turns": 1}),
    );
    assert!(turned.is_array());
    // the contract takes it as it is: a state starts, and its `view` holds the shape's mask
    let state = ok("shape_fit.start", json!({"puzzle": puzzle}));
    let view = ok("shape_fit.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(view["shape"], puzzle["shape"]);
}
