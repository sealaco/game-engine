//! 2048 Sprint's contract calls against La Promo's Python (`sprint_2048_play.json`) and on their
//! own: the new tiles are drawn as Python draws them, so a whole game is replayed tile for tile.

use super::{fails, fixture, ok, replay_plays};
use serde_json::json;

#[test]
fn sprint_2048_plays_match_python() {
    let steps = replay_plays(
        "sprint_2048",
        &fixture("sprint_2048_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "sprint_2048.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
        },
    );
    assert!(steps > 250, "{steps} steps");
    println!("sprint_2048: {steps} moves agree with Python");
}

#[test]
fn a_day_made_from_a_seed_is_the_one_python_makes() {
    for case in fixture("sprint_2048_play")["plays"].as_array().unwrap() {
        let seed: u64 = case["seed"].as_str().unwrap().parse().unwrap();
        let made = ok(
            "sprint_2048.make",
            json!({"seed": seed, "settings": case["settings"]}),
        );
        assert_eq!(made, case["puzzle"], "seed {seed}");
    }
    assert!(fails(
        "sprint_2048.make",
        json!({"seed": 1, "settings": {"size": 2}})
    ));
    assert!(fails(
        "sprint_2048.make",
        json!({"seed": 1, "settings": {"target": 100}})
    ));
}

#[test]
fn mossgrids_own_game_is_still_there() {
    let level = ok("sprint_2048.level", json!({"level": 1}));
    let state = ok(
        "sprint_2048.new_game",
        json!({"size": level["size"], "seed": level["seed"], "four_pct": level["four_pct"]}),
    );
    assert_eq!(state["board"], level["board"]);
}
