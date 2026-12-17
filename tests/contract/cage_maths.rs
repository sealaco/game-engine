//! Cage Maths' contract calls against La Promo's Python (`cage_maths_play.json`) and on their own.

use super::{beyond, check_rows, fails, fixture, hint_runs, ok};
use serde_json::json;

#[test]
fn cage_maths_answers_and_hints_match_python() {
    let (mut rows, mut hints) = (0, 0);
    for case in fixture("cage_maths_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("cage_maths", case);
        rows += check_rows("cage_maths", case);
        hints += hint_runs("cage_maths", puzzle, &case["hint_runs"]);
        let solved = ok("cage_maths.solve", json!({"puzzle": puzzle}));
        assert_eq!(solved["solution"], case["solve"]["solution"]);
        assert_eq!(solved["unique"], case["solve"]["unique"]);
    }
    assert!(rows > 600 && hints > 40, "{rows} answers, {hints} hints");
    println!("cage_maths: {rows} answers and {hints} hints agree with Python");
}

#[test]
fn grids_made_from_a_seed_solve_with_their_solution() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 3, "ops": "add", "max_cage": 2})),
        (3, json!({"size": 7, "ops": "addsub", "max_cage": 5})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("cage_maths.make", ask.clone());
        assert_eq!(puzzle, ok("cage_maths.make", ask));
        let marks = ok(
            "cage_maths.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(
            (marks["solved"].as_bool(), marks["valid"].as_bool()),
            (Some(true), Some(true))
        );
        let solved = ok("cage_maths.solve", json!({"puzzle": puzzle}));
        if puzzle["unique"] == true {
            assert_eq!(solved["solution"], puzzle["solution"]);
        }
    }
    assert!(fails(
        "cage_maths.make",
        json!({"seed": 1, "settings": {"ops": "x"}})
    ));
}

#[test]
fn mossgrids_own_check_is_still_there() {
    let level = ok("cage_maths.level", json!({"level": 3}));
    let marks = ok(
        "cage_maths.check",
        json!({"size": level["size"], "cages": level["cages"], "grid": level["solution"]}),
    );
    assert_eq!(marks["solved"], true);
}
