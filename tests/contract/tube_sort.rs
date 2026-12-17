//! Tube Sort's contract calls against La Promo's Python (`tube_sort_play.json`) and on their own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::json;

#[test]
fn tube_sort_plays_match_python() {
    let steps = replay_plays(
        "tube_sort",
        &fixture("tube_sort_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "tube_sort.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(facts["done"], case["done"]);
            assert_eq!(facts["levels"], puzzle["levels"].as_array().unwrap().len());
            let solved = ok("tube_sort.solve", json!({"puzzle": puzzle}));
            for (got, want) in solved["levels"]
                .as_array()
                .unwrap()
                .iter()
                .zip(case["solved"].as_array().unwrap())
            {
                assert_eq!(got["solution"], want["solution"]);
                assert_eq!(got["positions"], want["positions"]);
            }
        },
    );
    assert!(steps > 100, "{steps} steps");
    println!("tube_sort: {steps} moves agree with Python");
}

#[test]
fn days_made_from_a_seed_are_the_same_and_their_levels_sort() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"levels": [{"colors": 2, "fast_s": 5}]})),
        (
            3,
            json!({"levels": [{"colors": 7, "fast_s": 40}, {"colors": 3, "fast_s": 9}]}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("tube_sort.make", ask.clone());
        assert_eq!(puzzle, ok("tube_sort.make", ask));
        let levels = puzzle["levels"].as_array().unwrap();
        let mut state = ok("tube_sort.start", json!({"puzzle": puzzle}));
        for (i, level) in levels.iter().enumerate() {
            let mv = json!({"level": i, "pours": level["solution"]});
            let (next, answer, finished, pause) = moved(
                "tube_sort.move",
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": 1000 * (i + 1)}),
            )
            .unwrap();
            assert_eq!((answer["result"].as_str(), pause), (Some("sorted"), 0));
            assert_eq!(finished, i + 1 == levels.len());
            assert_eq!(answer["next"].is_null(), finished);
            state = next;
        }
        let facts = ok(
            "tube_sort.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["sorted"], levels.len());
        assert_eq!(
            moved(
                "tube_sort.move",
                json!({"puzzle": puzzle, "state": state, "move": {"level": 0, "pours": []}}),
            )
            .unwrap_err(),
            "game_finished"
        );
    }
    assert!(fails(
        "tube_sort.make",
        json!({"seed": 1, "settings": {"levels": []}})
    ));
    assert!(fails(
        "tube_sort.make",
        json!({"seed": 1, "settings": {"levels": [{"colors": 9, "fast_s": 5}]}})
    ));
}

#[test]
fn mossgrids_own_solve_is_still_there() {
    let level = ok("tube_sort.level", json!({"level": 5}));
    let solved = ok(
        "tube_sort.solve",
        json!({"tubes": level["tubes"], "budget": 100000}),
    );
    assert!(solved["solution"].is_array());
}
