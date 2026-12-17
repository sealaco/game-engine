//! Trail's contract calls against La Promo's Python (`trail_play.json`) and on their own.

use super::{beyond, check_rows, fails, fixture, hint_runs, ok};
use serde_json::json;

#[test]
fn trail_answers_and_hints_match_python() {
    let (mut rows, mut hints) = (0, 0);
    for case in fixture("trail_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("trail", case);
        rows += check_rows("trail", case);
        for row in case["marked"].as_array().unwrap() {
            let facts = ok(
                "trail.result",
                json!({"puzzle": puzzle, "state": {"answers": row["answers"]}}),
            );
            for (key, want) in row["expect"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "result {key} of {row}");
            }
        }
        hints += hint_runs("trail", puzzle, &case["hint_runs"]);
        for found in case["solve"].as_array().unwrap() {
            let solved = ok("trail.solve", json!({"puzzle": puzzle}));
            match found.as_array() {
                Some(lines) => {
                    assert_eq!(solved["solution"], lines[0]);
                    assert_eq!(solved["unique"], lines.len() == 1);
                }
                None => assert_eq!(solved["solution"], json!(null)),
            }
        }
    }
    assert!(rows > 300 && hints > 40, "{rows} answers, {hints} hints");
    println!("trail: {rows} answers and {hints} hints agree with Python");
}

#[test]
fn puzzles_made_from_a_seed_have_a_line_that_solves_them() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 5, "nums": 9, "walls": 1, "fast_s": 25})),
        (3, json!({"size": 7, "nums": 10, "walls": 4, "fast_s": 26})),
        (4, json!({"size": 8, "nums": 9, "walls": 6, "fast_s": 45})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("trail.make", ask.clone());
        assert_eq!(puzzle, ok("trail.make", ask));
        let marks = ok(
            "trail.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(
            (&marks["solved"], &marks["valid"]),
            (&json!(true), &json!(true))
        );
        let solved = ok("trail.solve", json!({"puzzle": puzzle}));
        assert_eq!(solved["unique"], true);
        assert_eq!(solved["solution"], puzzle["solution"]);
    }
    assert!(fails(
        "trail.make",
        json!({"seed": 1, "settings": {"size": 3}})
    ));
    assert!(fails(
        "trail.make",
        json!({"seed": 1, "settings": {"size": 4, "nums": 20}})
    ));
}
