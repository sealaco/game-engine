//! Waterworks' contract calls against La Promo's Python (`waterworks_play.json`) and on their own.

use super::{beyond, check_rows, fails, fixture, hint_runs, ok};
use serde_json::json;

#[test]
fn waterworks_logs_and_hints_match_python() {
    let (mut rows, mut hints, mut bad) = (0, 0, 0);
    for case in fixture("waterworks_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        beyond("waterworks", case);
        rows += check_rows("waterworks", case);
        bad += case["marked"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| !r["expect"]["bad_log"].is_null())
            .count();
        hints += hint_runs("waterworks", puzzle, &case["hint_runs"]);
        let solved = ok("waterworks.solve", json!({"puzzle": puzzle}));
        let turns: Vec<_> = case["solve"].as_array().unwrap().to_vec();
        assert_eq!(solved["turns"], json!(turns));
    }
    assert!(
        rows > 300 && hints > 15 && bad > 50,
        "{rows} logs, {hints} hints, {bad} refused"
    );
    println!("waterworks: {rows} logs and {hints} hints agree with Python ({bad} no proof)");
}

#[test]
fn boards_made_from_a_seed_are_solved_by_their_turns() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 8, "fast_s": 60})),
        (3, json!({"size": 6, "fast_s": 5})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("waterworks.make", ask.clone());
        assert_eq!(puzzle, ok("waterworks.make", ask));
        let solved = ok("waterworks.solve", json!({"puzzle": puzzle}));
        let turns = solved["turns"].as_array().unwrap();
        let mut taps = vec![];
        for (cell, t) in turns.iter().enumerate() {
            for _ in 0..t.as_u64().unwrap() {
                taps.push(json!({"t_ms": 100 * (taps.len() + 1), "cell": cell, "value": 1}));
            }
        }
        let marks = ok(
            "waterworks.check",
            json!({"puzzle": puzzle, "answers": solved["turns"], "taps": taps, "since_ms": 100 * (taps.len() + 5)}),
        );
        assert_eq!(marks["solved"], true);
        assert_eq!(marks["bad_log"], json!(null));
        // the same board, handed in with no log: no proof
        let none = ok(
            "waterworks.check",
            json!({"puzzle": puzzle, "answers": solved["turns"]}),
        );
        assert_eq!(
            (none["solved"].as_bool(), none["bad_log"].as_str()),
            (Some(false), Some("no_log"))
        );
    }
    assert!(fails(
        "waterworks.make",
        json!({"seed": 1, "settings": {"size": 4}})
    ));
}

#[test]
fn mossgrids_own_check_and_hint_are_still_there() {
    let level = ok("waterworks.level", json!({"level": 3}));
    let marks = ok(
        "waterworks.check",
        json!({"size": level["size"], "tiles": level["tiles"], "turns": vec![0; level["tiles"].as_array().unwrap().len()]}),
    );
    assert!(marks["wet"].is_array());
}
