//! Cedars' contract calls (La Promo's `crowns`) against La Promo's Python (`crowns_play.json`) and
//! on their own.

use super::{beyond, check_rows, fails, fixture, hint_runs, ok};
use serde_json::json;

#[test]
fn crowns_logs_and_hints_match_python() {
    let (mut rows, mut hints, mut bad) = (0, 0, 0);
    for case in fixture("crowns_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("crowns", case);
        rows += check_rows("crowns", case);
        bad += case["marked"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| !r["expect"]["bad_log"].is_null())
            .count();
        hints += hint_runs("crowns", puzzle, &case["hint_runs"]);
        let solved = ok("crowns.solve", json!({"puzzle": puzzle}));
        let found = case["solve"]["solution"].as_array().unwrap();
        assert_eq!(solved["solution"], found[0]);
        assert_eq!(solved["unique"], found.len() == 1);
    }
    assert!(
        rows > 400 && hints > 15 && bad > 100,
        "{rows} answers, {hints} hints, {bad} no proof"
    );
    println!("crowns: {rows} answers and {hints} hints agree with Python ({bad} no proof)");
}

#[test]
fn maps_made_from_a_seed_have_a_solution_that_solves() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"size": 5, "shape": "tricky", "given": 3, "auto_mark": "off"}),
        ),
        (
            3,
            json!({"size": 8, "shape": "mixed", "given": 0, "clash_cost": 0}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("crowns.make", ask.clone());
        assert_eq!(puzzle, ok("crowns.make", ask));
        let size = puzzle["size"].as_u64().unwrap() as usize;
        assert_eq!(puzzle["solution"].as_array().unwrap().len(), size);
        let marks = ok(
            "crowns.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(marks["solved"], true);
        let cap = puzzle["clash_cap"].as_u64().unwrap();
        if settings.get("clash_cost") == Some(&json!(0)) {
            assert_eq!(cap, 0);
        }
    }
    assert!(fails(
        "crowns.make",
        json!({"seed": 1, "settings": {"shape": "round"}})
    ));
}
