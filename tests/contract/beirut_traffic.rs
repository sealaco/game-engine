//! Beirut Traffic's contract calls against La Promo's Python (`beirut_traffic_play.json`) and on
//! their own.

use super::{beyond, check_rows, fails, fixture, ok};
use serde_json::json;

#[test]
fn beirut_traffic_logs_match_python() {
    let mut rows = 0;
    let mut solved = 0;
    for case in fixture("beirut_traffic_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("beirut_traffic", case);
        rows += check_rows("beirut_traffic", case);
        solved += case["marked"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["expect"]["solved"] == true)
            .count();
        let found = ok("beirut_traffic.solve", json!({"puzzle": puzzle}));
        assert_eq!(found["moves"], puzzle["optimal"], "the fewest slides");
    }
    assert!(rows > 300 && solved > 30, "{rows} logs, {solved} solved");
    println!("beirut_traffic: {rows} logs agree with Python ({solved} solved)");
}

#[test]
fn boards_made_from_a_seed_are_cleared_by_their_solution() {
    for (seed, settings) in [
        (1u64, json!({"difficulty": "easy"})),
        (
            2,
            json!({"difficulty": "easy", "size": 5, "vehicles": 8, "roadblocks": 1, "undo": false}),
        ),
        (3, json!({"difficulty": "medium", "trucks_pct": 40})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("beirut_traffic.make", ask.clone());
        assert_eq!(puzzle, ok("beirut_traffic.make", ask));
        let marks = ok(
            "beirut_traffic.check",
            json!({"puzzle": puzzle, "answers": puzzle["solution"]}),
        );
        assert_eq!(marks["solved"], true);
        assert_eq!(marks["moves"], puzzle["optimal"]);
        // a log that starts over keeps the moves of the one before it
        let again = ok(
            "beirut_traffic.check",
            json!({"puzzle": puzzle, "answers": ["zz"], "state": marks["state"]}),
        );
        assert_eq!(again["state"]["log"], "zz");
        assert!(again["carried"].as_u64().unwrap() > 0);
    }
    assert!(fails(
        "beirut_traffic.make",
        json!({"seed": 1, "settings": {"difficulty": "x"}})
    ));
}
