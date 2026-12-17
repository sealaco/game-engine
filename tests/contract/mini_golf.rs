//! Mini Golf's contract calls against La Promo's Python (`mini_golf_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn mini_golf_plays_match_python() {
    let steps = replay_plays(
        "mini_golf",
        &fixture("mini_golf_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "mini_golf.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(facts["sunk"], case["result"]["sunk"]);
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            assert_eq!(
                ok("mini_golf.solve", json!({"puzzle": puzzle}))["ace"],
                case["ace"],
                "the ace found from the hole alone"
            );
        },
    );
    assert!(steps > 50, "{steps} shots");
    println!("mini_golf: {steps} shots agree with Python");
}

#[test]
fn holes_made_from_a_seed_have_an_ace_that_sinks() {
    for (seed, settings) in [
        (3u64, json!({})),
        (4, json!({"obstacles": "many", "par": 5, "max_shots": 12})),
        (5, json!({"par": 2, "max_shots": 5})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("mini_golf.make", ask.clone());
        assert_eq!(puzzle, ok("mini_golf.make", ask));
        let state = ok("mini_golf.start", json!({"puzzle": puzzle}));
        let (_, answer, finished, pause) = moved(
            "mini_golf.move",
            json!({"puzzle": puzzle, "state": state, "move": puzzle["ace"], "elapsed_ms": 4000}),
        )
        .unwrap();
        assert_eq!(
            (
                answer["sunk"].as_bool(),
                answer["outcome"].as_str(),
                finished
            ),
            (Some(true), Some("ace"), true)
        );
        assert_eq!(pause, answer["ms"].as_i64().unwrap());
    }
    assert!(fails(
        "mini_golf.make",
        json!({"seed": 1, "settings": {"par": 9}})
    ));
}

#[test]
fn mossgrids_flat_make_is_still_there() {
    let made = ok("mini_golf.make", json!({"seed": 3, "many": false}));
    assert!(made["hole"].is_object() && made["ace"].is_object());
}
