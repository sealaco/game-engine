//! Spot the Difference against La Promo's Python (`spot_difference_play.json`) and on its own.

use super::{assert_within, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn spot_difference_plays_match_python() {
    let (mut quick, mut ends) = (0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "spot_difference",
        &fixture("spot_difference_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "spot_difference.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for key in ["found", "wrong", "end", "end_ms", "at_ms"] {
                let want = &case["result"][key];
                if key == "found" {
                    assert_eq!(
                        facts[key].as_u64(),
                        want.as_array().map(|a| a.len() as u64),
                        "{key}"
                    );
                } else {
                    assert_eq!(facts[key], *want, "{key}");
                }
            }
            let timing = ok(
                "spot_difference.timing",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(timing, case["timing"]);
            quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
            ends.insert(state["end"].to_string());
        },
    );
    assert!(
        steps > 180 && quick >= 2,
        "{steps} steps, {quick} too quick"
    );
    assert!(ends.len() >= 2, "{ends:?}");
    println!(
        "spot_difference: {steps} moves agree with Python ({quick} plays flagged as too quick)"
    );
}

#[test]
fn grids_made_from_the_seed_keep_what_the_settings_ask() {
    let fx = fixture("spot_difference_play");
    for case in fx["plays"].as_array().unwrap() {
        let made = ok(
            "spot_difference.make",
            json!({"seed": 1, "settings": case["settings"], "content": {
            "size": case["puzzle"]["size"], "top": case["puzzle"]["top"], "bottom": case["puzzle"]["bottom"], "diffs": case["puzzle"]["diffs"]}}),
        );
        assert_within(&made, &case["puzzle"]);
    }
    for (seed, settings) in (1u64..).zip([
        json!({}),
        json!({"size": 4, "diffs": 12}),
        json!({"size": 8, "diffs": 12, "hard": true}),
        json!({"size": 5, "diffs": 4, "missing": false, "rotated": false, "recoloured": false}),
        json!({"size": 6, "diffs": 7, "missing": true, "rotated": false, "recoloured": true, "time_limit_s": 30}),
        json!({"size": 7, "diffs": 7, "hard": true, "rotated": true}),
    ]) {
        let make = |seed: u64| ok("spot_difference.make", json!({"seed": seed, "settings": settings}));
        let p = make(seed);
        assert_eq!(p, make(seed), "the same seed");
        assert_ne!(p["top"], make(seed + 100)["top"]);
        let size = settings["size"].as_u64().unwrap_or(6) as usize;
        let want = settings["diffs"].as_u64().unwrap_or(5).min((size * size / 2) as u64) as usize;
        let (top, bottom) = (p["top"].as_array().unwrap(), p["bottom"].as_array().unwrap());
        assert_eq!((top.len(), bottom.len(), p["diffs"].as_array().unwrap().len()), (size * size, size * size, want));
        let differing: Vec<usize> = (0..top.len()).filter(|&i| top[i] != bottom[i]).collect();
        let mut at: Vec<usize> = p["diffs"].as_array().unwrap().iter().map(|d| d["at"].as_u64().unwrap() as usize).collect();
        at.sort();
        assert_eq!(differing, at, "exactly the changes differ");
        let on = |k: &str, default: bool| settings[k].as_bool().unwrap_or(default);
        for d in p["diffs"].as_array().unwrap() {
            let kind = d["kind"].as_str().unwrap();
            assert!(match kind {
                "swap" => true,
                "missing" => on("missing", true),
                "rotate" => on("rotated", true),
                _ => on("recoloured", true),
            }, "{kind}");
        }
        assert!(ok("spot_difference.issues", json!({"puzzle": p})).as_array().unwrap().is_empty());
    }
    for settings in [
        json!({"size": 3}),
        json!({"size": 9}),
        json!({"diffs": 0}),
        json!({"time_limit_s": 5}),
    ] {
        assert!(
            fails(
                "spot_difference.make",
                json!({"seed": 1, "settings": settings})
            ),
            "{settings}"
        );
    }
}

#[test]
fn a_tap_on_a_change_found_changes_nothing_and_the_clock_ends_the_game() {
    let p = fixture("spot_difference_play")["plays"][0]["puzzle"].clone();
    let state = ok("spot_difference.start", json!({"puzzle": p}));
    let go = |state: &Value, tap: Value, ms: i64| {
        moved(
            "spot_difference.move",
            json!({"puzzle": p, "state": state, "move": {"tap": tap}, "elapsed_ms": ms}),
        )
    };
    let at = p["diffs"][0]["at"].clone();
    let (s, said, ..) = go(&state, at.clone(), 1_000).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["kind"].clone(),
            said["found"].clone()
        ),
        (json!("hit"), p["diffs"][0]["kind"].clone(), json!(1))
    );
    let (s2, said, ..) = go(&s, at, 2_000).unwrap();
    assert_eq!(
        (said["result"].clone(), s2["wrong"].clone()),
        (json!("again"), json!(0))
    );
    let limit = p["time_limit_s"].as_i64().unwrap() * 1000;
    let (over, said, finished, _) = go(&s, json!(0), limit + 1_501).unwrap();
    assert_eq!(
        (said["time_up"].clone(), finished, over["end"].clone()),
        (json!(true), true, json!("time"))
    );
    let (_, said, finished, _) = go(&s, json!(0), limit).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    assert_eq!(go(&s, json!(-1), 2_000).unwrap_err(), "invalid_move");
    assert_eq!(go(&over, json!(0), 2_000).unwrap_err(), "game_finished");
}
