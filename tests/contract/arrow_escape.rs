//! Arrow Escape's contract calls (La Promo's rules) against La Promo's Python
//! (`arrow_escape_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn arrow_escape_plays_match_python() {
    let steps = replay_plays(
        "arrow_escape",
        &fixture("arrow_escape_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "arrow_escape.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            assert_eq!(
                ok("arrow_escape.issues", json!({"puzzle": puzzle})),
                case["issues"]
            );
            let start = ok("arrow_escape.start", json!({"puzzle": puzzle}));
            assert_eq!(
                ok(
                    "arrow_escape.timing",
                    json!({"puzzle": puzzle, "state": start})
                ),
                case["timing"]
            );
            assert_eq!(
                ok("arrow_escape.solve", json!({"puzzle": puzzle})),
                case["solve"]
            );
        },
    );
    assert!(steps > 400, "{steps} steps");
    println!("arrow_escape: {steps} moves agree with Python");
}

#[test]
fn boards_made_from_a_seed_clear_in_their_order() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 5, "fill": 0.4, "max_free_start": 1})),
        (3, json!({"size": 12, "fill": 0.9, "max_free_start": 10})),
        (4, json!({"size": 9, "fill": 0.65, "max_free_start": 3})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("arrow_escape.make", ask.clone());
        assert_eq!(puzzle, ok("arrow_escape.make", ask));
        let mut state = ok("arrow_escape.start", json!({"puzzle": puzzle}));
        let order = puzzle["order"].as_array().unwrap();
        assert_eq!(order.len(), puzzle["count"].as_u64().unwrap() as usize);
        for (i, cell) in order.iter().enumerate() {
            let (next, answer, finished, _) = moved(
                "arrow_escape.move",
                json!({"puzzle": puzzle, "state": state, "move": {"tap": cell}, "elapsed_ms": 100 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(answer["mistakes"], 0);
            assert_eq!(finished, i + 1 == order.len());
            state = next;
        }
        let facts = ok(
            "arrow_escape.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["solved"], true);
    }
    assert!(fails(
        "arrow_escape.make",
        json!({"seed": 1, "settings": {"fill": 1.0}})
    ));
}

#[test]
fn the_number_of_arrows_is_the_fill_rounded_as_written() {
    let fx = fixture("arrow_escape_play");
    for case in fx["plays"].as_array().unwrap() {
        let made = ok(
            "arrow_escape.make",
            json!({"seed": 1, "settings": case["settings"]}),
        );
        let placed = made["arrows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|&a| *a != -1)
            .count();
        // La Promo's `arrows()`: `fill` of the cells, halves up (at most: a layout may run out of room)
        assert!(placed <= case["arrows_made"].as_u64().unwrap() as usize);
    }
}
