//! Half & Half's contract calls (La Promo's `sun_moon`) against La Promo's Python
//! (`sun_moon_play.json`) and on their own.

use super::{beyond, check_rows, fails, fixture, hint_runs, ok};
use serde_json::json;

#[test]
fn sun_moon_logs_and_hints_match_python() {
    let (mut rows, mut hints, mut bad) = (0, 0, 0);
    for case in fixture("sun_moon_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("sun_moon", case);
        rows += check_rows("sun_moon", case);
        bad += case["marked"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| !r["expect"]["bad_log"].is_null())
            .count();
        hints += hint_runs("sun_moon", puzzle, &case["hint_runs"]);
        for issue in case["issue_cases"].as_array().unwrap() {
            let got = ok(
                "sun_moon.issues",
                json!({"puzzle": issue["puzzle"], "content": issue["content"]}),
            );
            assert_eq!(got, issue["expect"]);
        }
    }
    assert!(
        rows > 300 && hints > 15 && bad > 60,
        "{rows} answers, {hints} hints, {bad} no proof"
    );
    println!("sun_moon: {rows} answers and {hints} hints agree with Python ({bad} no proof)");
}

#[test]
fn puzzles_made_from_a_seed_are_solved_by_logic_and_their_solution() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"size": 4, "given": 2, "eq": 1, "x": 1, "fast_s": 20}),
        ),
        (
            3,
            json!({"size": 8, "given": 11, "eq": 3, "x": 4, "fast_s": 130}),
        ),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("sun_moon.make", ask.clone());
        assert_eq!(puzzle, ok("sun_moon.make", ask));
        let marks = ok(
            "sun_moon.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(marks["solved"], true);
        let found = ok("sun_moon.solve", json!({"puzzle": puzzle}));
        assert_eq!(found["solved"], true);
        assert_eq!(found["solution"], puzzle["solution"]);
        assert_eq!(puzzle["theme"]["name"], "Sun & Moon");
    }
    let themed = ok(
        "sun_moon.make",
        json!({"seed": 1, "settings": {}, "content": {"theme": {"key": "x", "name": "X", "icon_a": "a", "icon_b": "b",
               "name_a": "a", "name_b": "b", "grid_colour": "#16171b", "source": "default", "why": null}}}),
    );
    assert_eq!(themed["theme"]["key"], "x");
    assert!(fails(
        "sun_moon.make",
        json!({"seed": 1, "settings": {"size": 5}})
    ));
}
