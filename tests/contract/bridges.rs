//! Bridges' contract calls against La Promo's Python (`bridges_play.json`) and on their own.

use super::{fails, fixture, moved, ok, with};
use serde_json::{Value, json};

fn sum(list: &Value) -> i64 {
    list.as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_i64().unwrap())
        .sum()
}

#[test]
fn bridges_view_reveal_and_answers_match_python() {
    let cases = fixture("bridges_play");
    let (mut answers, mut taps) = (0, 0);
    for case in cases.as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let state = ok("bridges.start", json!({"puzzle": puzzle}));
        let view = ok("bridges.view", json!({"puzzle": puzzle, "state": state}));
        for key in ["size", "islands", "edges", "crosses"] {
            assert_eq!(view[key], case["view"][key], "view {key}");
        }
        let links = puzzle["edges"].as_array().unwrap().len();
        assert_eq!(view["answers"], json!(vec![0; links]));
        let reveal = ok("bridges.reveal", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(reveal, case["reveal"]);

        for row in case["marked"].as_array().unwrap() {
            answers += 1;
            let marks = ok(
                "bridges.check",
                json!({"puzzle": puzzle, "answers": row["answers"]}),
            );
            assert_eq!(marks["valid"], row["valid"], "valid {}", row["answers"]);
            if row["valid"] == true {
                assert_eq!(marks["legal"], row["legal"]);
                assert_eq!(marks["solved"], row["solved"]);
                assert_eq!(
                    marks["done"].as_array().unwrap().len(),
                    row["done"].as_u64().unwrap() as usize
                );
                let state = json!({"answers": row["answers"], "moves": 0});
                let facts = ok("bridges.result", json!({"puzzle": puzzle, "state": state}));
                assert_eq!(facts["valid"], true);
                assert_eq!(facts["legal"], row["legal"]);
                assert_eq!(facts["solved"], row["solved"]);
                assert_eq!(facts["islands_done"], row["done"]);
                assert_eq!(
                    facts["islands"],
                    puzzle["islands"].as_array().unwrap().len()
                );
                assert_eq!(facts["built"], sum(&row["answers"]));
            } else {
                assert_eq!(marks["solved"], false);
            }
        }

        // taps: the same bridges, the same marks after each, the same end
        let mut state = ok("bridges.start", json!({"puzzle": puzzle}));
        let mut before = vec![0; links];
        for (tap, after) in case["taps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["after"].as_array().unwrap())
        {
            taps += 1;
            let args = json!({"puzzle": puzzle, "state": state, "move": {"link": tap}});
            let want: Vec<i64> = after["answers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|k| k.as_i64().unwrap())
                .collect();
            if want == before {
                assert_eq!(moved("bridges.move", args).unwrap_err(), "blocked");
                continue;
            }
            let (next, answer, finished, pause) = moved("bridges.move", args).unwrap();
            assert_eq!(next["answers"], after["answers"]);
            assert_eq!(answer["legal"], after["legal"]);
            assert_eq!(answer["solved"], after["solved"]);
            assert_eq!(
                answer["done"].as_array().unwrap().len(),
                after["done"].as_u64().unwrap() as usize
            );
            assert_eq!((finished, pause), (after["solved"] == true, 0));
            (state, before) = (next, want);
        }

        // the solver: Python's first solution, and whether it is the only one
        let found = ok("bridges.solve", json!({"puzzle": puzzle}));
        let want = &case["solve"];
        assert_eq!(found["solution"], want[2]);
        assert_eq!(found["unique"], want[1] == true && want[0] == 1);
    }
    println!("bridges: {answers} answers and {taps} taps agree with Python");
}

fn made(seed: u64, settings: Value) -> Value {
    ok("bridges.make", json!({"seed": seed, "settings": settings}))
}

#[test]
fn a_seed_makes_the_same_puzzle_and_it_is_solvable() {
    for (seed, settings) in [
        (1, json!({})),
        (2, json!({"size": 6, "islands": 8})),
        (3, json!({"size": 10, "islands": 24, "max_bridges": 1})),
        (4, json!({"size": 11, "islands": 35})),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings));
        assert_ne!(puzzle, made(seed + 100, json!({"size": 8})));
        let found = ok("bridges.solve", json!({"puzzle": puzzle}));
        assert_eq!(
            found["solution"], puzzle["solution"],
            "the built solution is the one found"
        );
        assert_eq!(found["moves"], sum(&puzzle["solution"]));
        assert_eq!(found["unique"], puzzle["unique"]);

        // play it tap by tap: the solution's bridges, link by link
        let mut state = ok("bridges.start", json!({"puzzle": puzzle}));
        let (mut last, mut taps) = (false, 0);
        for (link, k) in puzzle["solution"].as_array().unwrap().iter().enumerate() {
            for _ in 0..k.as_u64().unwrap() {
                let (next, _, finished, _) = moved(
                    "bridges.move",
                    json!({"puzzle": puzzle, "state": state, "move": {"link": link}}),
                )
                .unwrap();
                (state, last, taps) = (next, finished, taps + 1);
            }
        }
        assert!(last, "the last tap solves it");
        assert_eq!(taps, found["moves"]);
        let facts = ok("bridges.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(
            (&facts["solved"], &facts["legal"], &facts["moves"]),
            (&json!(true), &json!(true), &json!(taps))
        );
        assert_eq!(facts["islands_done"], facts["islands"]);
        // and then nothing more
        let after = moved(
            "bridges.move",
            json!({"puzzle": puzzle, "state": state, "move": {"link": 0}}),
        );
        assert_eq!(after.unwrap_err(), "game_finished");
    }
}

#[test]
fn bridges_refuses_what_is_not_a_move_or_a_call() {
    let puzzle = made(5, json!({"size": 7, "islands": 10}));
    let state = ok("bridges.start", json!({"puzzle": puzzle}));
    let links = puzzle["edges"].as_array().unwrap().len();
    for mv in [
        json!({"link": links}),
        json!({"link": -1}),
        json!({}),
        json!(null),
        json!({"link": "0"}),
    ] {
        let args = json!({"puzzle": puzzle, "state": state, "move": mv});
        assert_eq!(
            moved("bridges.move", args).unwrap_err(),
            "invalid_move",
            "{mv}"
        );
    }
    // a crossing link stays closed while the one it crosses is built
    let [x, y] = puzzle["crosses"][0]
        .as_array()
        .map(|p| [p[0].as_u64().unwrap(), p[1].as_u64().unwrap()])
        .unwrap_or([0, 0]);
    if x != y {
        let args = |state: &Value, link: u64| json!({"puzzle": puzzle, "state": state, "move": {"link": link}});
        let (built, ..) = moved("bridges.move", args(&state, x)).unwrap();
        assert_eq!(
            moved("bridges.move", args(&built, y)).unwrap_err(),
            "blocked"
        );
    }
    // calls the engine turns down
    assert!(fails(
        "bridges.make",
        json!({"seed": 1, "settings": {"size": 99}})
    ));
    assert!(fails(
        "bridges.make",
        json!({"seed": 1, "settings": {"max_bridges": 3}})
    ));
    assert!(fails("bridges.make", json!({"settings": {}})));
    assert!(fails(
        "bridges.view",
        json!({"puzzle": puzzle, "state": {"answers": [0], "moves": 0}})
    ));
    assert!(fails("bridges.nothing", json!({})));
    // answers that aren't a board of the puzzle's links aren't read as one
    let marks = ok(
        "bridges.check",
        json!({"puzzle": puzzle, "answers": vec![3; links]}),
    );
    assert_eq!(
        (&marks["valid"], &marks["solved"]),
        (&json!(false), &json!(false))
    );
    // the flat forms Mossgrid uses still work
    let flat = ok(
        "bridges.make",
        json!({"seed": 5, "size": 7, "islands": 10, "max_bridges": 2}),
    );
    assert_eq!(flat, puzzle);
    let marks = ok(
        "bridges.check",
        json!({"islands": puzzle["islands"], "edges": puzzle["edges"], "crosses": puzzle["crosses"], "bridges": puzzle["solution"]}),
    );
    assert_eq!(marks["solved"], true);
}

#[test]
fn bridges_timing_and_issues_match_python() {
    let mut warned = 0;
    for case in fixture("bridges_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let state = ok("bridges.start", json!({"puzzle": puzzle}));
        let timing = ok("bridges.timing", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(timing, case["timing"]);
        assert_eq!(
            timing["min_time_ms"],
            600 * puzzle["islands"].as_array().unwrap().len()
        );
        for (what, unique) in [("unique", true), ("not_unique", false)] {
            let issues = ok(
                "bridges.issues",
                json!({"puzzle": with(puzzle, "unique", json!(unique))}),
            );
            assert_eq!(issues, case["issues"][what], "{what}");
            warned += issues.as_array().unwrap().len();
        }
    }
    assert!(
        warned > 0,
        "a board that may have more than one solution is warned"
    );
}
