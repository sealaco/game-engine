//! Light Toggle's contract calls (La Promo's rules) against La Promo's Python
//! (`light_toggle_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn light_toggle_plays_match_python() {
    let steps = replay_plays(
        "light_toggle",
        &fixture("light_toggle_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "light_toggle.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            assert_eq!(
                ok("light_toggle.issues", json!({"puzzle": puzzle})),
                case["issues"]
            );
            let solved = ok("light_toggle.solve", json!({"puzzle": puzzle}));
            assert_eq!(solved["solution"], case["solve"]["solution"]);
            assert_eq!(solved["par"], case["solve"]["par"]);
        },
    );
    assert!(steps > 350, "{steps} steps");
    println!("light_toggle: {steps} moves agree with Python");
}

#[test]
fn boards_made_from_a_seed_go_dark_in_their_par() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 3, "taps": 3})),
        (3, json!({"size": 7, "taps": 20})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("light_toggle.make", ask.clone());
        assert_eq!(puzzle, ok("light_toggle.make", ask));
        let mut state = ok("light_toggle.start", json!({"puzzle": puzzle}));
        let solution = puzzle["solution"].as_array().unwrap();
        assert_eq!(solution.len(), puzzle["par"].as_u64().unwrap() as usize);
        for (i, cell) in solution.iter().enumerate() {
            let (next, _, finished, _) = moved(
                "light_toggle.move",
                json!({"puzzle": puzzle, "state": state, "move": {"tap": cell}, "elapsed_ms": 100 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(finished, i + 1 == solution.len());
            state = next;
        }
        let facts = ok(
            "light_toggle.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (facts["solved"].as_bool(), facts["taps"].as_u64()),
            (Some(true), Some(solution.len() as u64))
        );
    }
    assert!(fails(
        "light_toggle.make",
        json!({"seed": 1, "settings": {"size": 8}})
    ));
}

#[test]
fn undo_and_restart_do_not_take_a_tap_off_the_count() {
    let puzzle = ok("light_toggle.make", json!({"seed": 5, "settings": {}}));
    let start = ok("light_toggle.start", json!({"puzzle": puzzle}));
    let tapped = moved(
        "light_toggle.move",
        json!({"puzzle": puzzle, "state": start, "move": {"tap": 0}, "elapsed_ms": 10}),
    )
    .unwrap();
    let undone = moved(
        "light_toggle.move",
        json!({"puzzle": puzzle, "state": tapped.0, "move": {"type": "undo"}, "elapsed_ms": 20}),
    )
    .unwrap();
    assert_eq!(undone.1["taps"], 1);
    assert_eq!(undone.1["lights"], puzzle["lights"]);
    assert_eq!(
        moved(
            "light_toggle.move",
            json!({"puzzle": puzzle, "state": undone.0, "move": {"type": "undo"}, "elapsed_ms": 30}),
        )
        .unwrap_err(),
        "no_undo"
    );
}

#[test]
fn mossgrids_levels_are_the_contracts_puzzles() {
    let level = ok("light_toggle.level", json!({"level": 3}));
    let puzzle = &level["puzzle"];
    let solved = ok("light_toggle.solve", json!({"puzzle": puzzle}));
    assert_eq!(solved["solution"], puzzle["solution"]);
}
