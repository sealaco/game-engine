//! 1 to 25 against La Promo's Python (`one_to_25_play.json`) and on its own.

use super::{fixture, ok};
use serde_json::{Value, json};

#[test]
fn one_to_25_answers_match_python() {
    let mut rows = 0;
    for case in fixture("one_to_25_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let state = ok("one_to_25.start", json!({"puzzle": puzzle}));
        let view = ok("one_to_25.view", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(view, case["view"]);
        assert_eq!(
            ok(
                "one_to_25.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            Value::Null
        );
        assert_eq!(
            ok(
                "one_to_25.timing",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["timing"]
        );
        let solved = ok("one_to_25.solve", json!({"puzzle": puzzle}));
        assert_eq!(solved["solution"], case["solution"]);
        for row in case["marked"].as_array().unwrap() {
            rows += 1;
            let marks = ok(
                "one_to_25.check",
                json!({"puzzle": puzzle, "answers": row["answers"]}),
            );
            assert_eq!(marks["found"], row["found"], "found in {}", row["answers"]);
            assert_eq!(marks["mistakes"], row["mistakes"]);
            assert_eq!(marks["taps"], row["marks"]);
            assert_eq!(marks["valid"], row["valid"]);
            assert_eq!(marks["solved"], row["found"] == marks["numbers"]);
            let facts = ok(
                "one_to_25.result",
                json!({"puzzle": puzzle, "state": {"answers": row["answers"]}}),
            );
            assert_eq!(
                (
                    &facts["found"],
                    &facts["mistakes"],
                    &facts["solved"],
                    &facts["numbers"]
                ),
                (
                    &marks["found"],
                    &marks["mistakes"],
                    &marks["solved"],
                    &marks["numbers"]
                )
            );
        }
    }
    println!("one_to_25: {rows} answers agree with Python");
}

#[test]
fn one_to_25_grids_hold_every_number_once_and_the_solution_solves() {
    for (seed, settings) in [
        (1, json!({})),
        (2, json!({"size": 3, "colors": true})),
        (3, json!({"size": 6, "shuffle_on_tap": true})),
        (
            4,
            json!({"size": 7, "shuffle_on_tap": true, "colors": true}),
        ),
    ] {
        let made = |seed: u64| {
            ok(
                "one_to_25.make",
                json!({"seed": seed, "settings": settings}),
            )
        };
        let puzzle = made(seed);
        assert_eq!(puzzle, made(seed), "the same seed");
        assert_ne!(puzzle, made(seed + 50), "another seed");
        let size = puzzle["size"].as_u64().unwrap() as usize;
        let layouts = puzzle["layouts"].as_array().unwrap();
        assert_eq!(
            layouts.len(),
            if settings["shuffle_on_tap"] == true {
                size * size
            } else {
                1
            }
        );
        for layout in layouts {
            let mut numbers: Vec<u64> = layout
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap())
                .collect();
            numbers.sort();
            assert_eq!(numbers, (1..=(size * size) as u64).collect::<Vec<_>>());
        }
        assert_eq!(puzzle["tints"].is_array(), settings["colors"] == true);
        let found = ok("one_to_25.solve", json!({"puzzle": puzzle}));
        let marks = ok(
            "one_to_25.check",
            json!({"puzzle": puzzle, "answers": found["solution"]}),
        );
        assert_eq!(
            (&marks["solved"], &marks["mistakes"]),
            (&json!(true), &json!(0))
        );
        assert_eq!(found["moves"], size * size);
    }
}
