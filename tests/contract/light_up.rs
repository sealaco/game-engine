//! Light Up's contract calls against La Promo's Python (`light_up_play.json`) and on their own.

use super::{beyond, check_rows, fails, fixture, ok};
use serde_json::json;

#[test]
fn light_up_answers_match_python() {
    let mut rows = 0;
    for case in fixture("light_up_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("light_up", case);
        rows += check_rows("light_up", case);
        for row in case["marked"].as_array().unwrap() {
            let facts = ok(
                "light_up.result",
                json!({"puzzle": puzzle, "state": {"answers": row["answers"]}}),
            );
            for (key, want) in row["expect"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "result {key} of {row}");
            }
        }
        if let Some(found) = case["solve"].as_array() {
            let solved = ok("light_up.solve", json!({"puzzle": puzzle}));
            assert_eq!(solved["solution"], found[2]);
            assert_eq!(solved["unique"], json!(found[1] == true && found[0] == 1));
        }
    }
    assert!(rows > 400, "{rows} answers");
    println!("light_up: {rows} answers agree with Python");
}

#[test]
fn boards_made_from_a_seed_have_one_solution_that_solves() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 5, "numbered_pct": 100})),
        (
            3,
            json!({"size": 10, "density_pct": 30, "numbered_pct": 0, "symmetric": false}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("light_up.make", ask.clone());
        assert_eq!(puzzle, ok("light_up.make", ask));
        let marks = ok(
            "light_up.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(marks["solved"], true);
        assert_eq!(marks["right"], marks["need"]);
        if puzzle["fallback"] == false {
            let solved = ok("light_up.solve", json!({"puzzle": puzzle}));
            assert_eq!(solved["unique"], true);
        }
    }
    assert!(fails(
        "light_up.make",
        json!({"seed": 1, "settings": {"size": 4}})
    ));
}

#[test]
fn mossgrids_own_check_is_still_there() {
    let level = ok("light_up.level", json!({"level": 3}));
    let marks = ok(
        "light_up.check",
        json!({"size": level["size"], "cells": level["cells"], "bulbs": []}),
    );
    assert_eq!(marks["solved"], false);
}
