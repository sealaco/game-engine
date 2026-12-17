//! Odd One Out against La Promo's Python (`odd_one_out_play.json`) and on its own. The rounds' draws
//! are the engine's own, so a recorded game is replayed tapping the engine's odd tile where Python
//! tapped its own (`_as`); everything the rules decide (the grid's size by level, the refusals, the
//! clock, the counts) must agree.

use super::{fails, fixture, moved, ok, timing_matches};
use serde_json::{Value, json};

/// A round's odd tile: the one cell that differs from the others.
fn odd_cell(cells: &[Value]) -> usize {
    let same = |k: usize| cells.iter().filter(|c| **c == cells[k]).count();
    (0..cells.len())
        .find(|&k| same(k) == 1)
        .expect("one tile differs")
}

fn round_of(puzzle: &Value, serial: u64, level: u64) -> Value {
    let state = json!({"serial": serial, "level": level, "base": level, "shown_ms": 0, "found": 0, "wrong": 0,
                       "max_level": level, "max_grid": 3, "took_ms": [], "finished": false, "end": null});
    ok(
        "odd_one_out.view",
        json!({"puzzle": puzzle, "state": state}),
    )["round"]
        .clone()
}

fn round1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap()
}

fn light(hsl: &str) -> f64 {
    hsl.split(", ")
        .nth(2)
        .unwrap()
        .trim_end_matches(")")
        .trim_end_matches('%')
        .parse()
        .unwrap()
}

#[test]
fn rounds_have_python_s_size_and_difference_by_level() {
    let fixture = fixture("odd_one_out_play");
    let mut checked = 0;
    for row in fixture["rounds"].as_array().unwrap() {
        let (curve, kind, level) = (&row["curve"], &row["kind"], row["level"].as_u64().unwrap());
        let puzzle = ok(
            "odd_one_out.make",
            json!({"seed": 5, "settings": {"kind": kind, "curve": curve, "start_grid": 3, "max_grid": 9}}),
        );
        for serial in 0..40 {
            let round = round_of(&puzzle, serial, level);
            assert_eq!(round["n"], row["ns"][0], "{row}");
            assert_eq!(&round["kind"], kind);
            let cells = round["cells"].as_array().unwrap();
            assert_eq!(cells.len(), round["n"].as_u64().unwrap().pow(2) as usize);
            let (odd, other) = (odd_cell(cells), usize::from(odd_cell(cells) == 0));
            match kind.as_str().unwrap() {
                "colour" | "rotation" => {
                    let (a, b) = if kind == "colour" {
                        (
                            light(cells[other].as_str().unwrap()),
                            light(cells[odd].as_str().unwrap()),
                        )
                    } else {
                        (cells[other].as_f64().unwrap(), cells[odd].as_f64().unwrap())
                    };
                    let gap = round1((b - a).abs());
                    assert!(
                        row["gaps"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|g| (g.as_f64().unwrap() - gap).abs() < 1e-9),
                        "{kind} gap {gap} at level {level} not in {}",
                        row["gaps"]
                    );
                }
                _ => {
                    let pair = json!([cells[other], cells[odd]]);
                    assert!(
                        row["pairs"].as_array().unwrap().contains(&pair),
                        "{pair} not in {}",
                        row["pairs"]
                    );
                }
            }
            checked += 1;
        }
    }
    println!("odd_one_out: {checked} rounds have Python's size and difference");
}

#[test]
fn odd_one_out_plays_agree_with_python() {
    let fixture = fixture("odd_one_out_play");
    let (mut steps, mut quick) = (0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let mut state = ok("odd_one_out.start", json!({"puzzle": puzzle}));
        let kinds = ["colour", "glyph", "emoji", "rotation"];
        // what the screen sees: the level and counts, and the round's number and size
        let same = |got: &Value, want: &Value, what: &str| {
            for key in ["level", "found", "wrong", "finished"] {
                assert_eq!(got[key], want[key], "{what}: {key}");
            }
            assert_eq!(
                got["round"].is_null(),
                want["round"].is_null(),
                "{what}: round"
            );
            if !want["round"].is_null() {
                assert_eq!(
                    got["round"]["serial"], want["round"]["serial"],
                    "{what}: serial"
                );
                assert_eq!(got["round"]["n"], want["round"]["n"], "{what}: n");
                assert!(kinds.contains(&got["round"]["kind"].as_str().unwrap()));
                if puzzle["kind"] != "mixed" {
                    assert_eq!(got["round"]["kind"], puzzle["kind"]);
                }
            }
        };
        let view = |state: &Value| {
            ok(
                "odd_one_out.view",
                json!({"puzzle": puzzle, "state": state}),
            )
        };
        same(&view(&state), &case["view"], "first view");
        for (k, rec) in case["steps"].as_array().unwrap().iter().enumerate() {
            steps += 1;
            let mut mv = rec["move"].clone();
            if matches!(mv["_as"].as_str(), Some("odd" | "wrong")) {
                // (once the game is over there is no round: any tile, and the move is refused)
                let cells = view(&state)["round"]["cells"]
                    .as_array()
                    .cloned()
                    .unwrap_or_else(|| vec![json!(0), json!(1), json!(1), json!(1)]);
                let odd = odd_cell(&cells);
                mv["tap"] = json!(if mv["_as"] == "odd" {
                    odd
                } else {
                    (odd + 1) % cells.len()
                });
            }
            let args =
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": rec["ms"]});
            let got = ok("odd_one_out.move", args);
            if let Some(code) = rec.get("error") {
                assert_eq!(got["error"]["code"], *code, "step {k}: {rec}");
                continue;
            }
            assert!(got.get("error").is_none(), "step {k}: {got}; wanted {rec}");
            let (want, answer) = (&rec["response"], &got["answer"]);
            for key in ["result", "took_ms", "found", "wrong", "time_up"] {
                assert_eq!(answer.get(key), want.get(key), "step {k}: {key} of {want}");
            }
            assert_eq!(
                answer["round"].is_null(),
                want["round"].is_null(),
                "step {k}: next round"
            );
            if !want["round"].is_null() {
                assert_eq!(answer["round"]["n"], want["round"]["n"]);
                assert_eq!(answer["round"]["serial"], want["round"]["serial"]);
            }
            assert_eq!(
                (&got["finished"], &got["pause_ms"]),
                (&rec["finished"], &json!(rec["pause"]))
            );
            state = got["state"].clone();
            same(&view(&state), &rec["view"], &format!("step {k}"));
        }
        let facts = ok(
            "odd_one_out.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        for (key, want) in [
            ("found", "found"),
            ("wrong", "wrong"),
            ("took_ms", "took_ms"),
            ("level", "level"),
            ("max_grid", "max_grid"),
            ("end", "end"),
        ] {
            assert_eq!(facts[key], case[want], "{key}");
        }
        assert_eq!(
            ok(
                "odd_one_out.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        // three finds or more under 250 ms are quicker than a person finds them
        quick += usize::from(timing_matches(
            "odd_one_out",
            puzzle,
            &state,
            &case["timing"],
        ));
    }
    assert!(quick >= 3, "quick play flagged: {quick}");
    println!("odd_one_out: {steps} taps agree with Python ({quick} flagged as quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "odd_one_out.make",
        json!({"seed": seed, "settings": settings}),
    )
}

#[test]
fn a_seed_makes_the_same_rounds_and_the_grid_grows_with_the_finds() {
    let puzzle = made(
        11,
        json!({"kind": "mixed", "curve": "steep", "start_grid": 2, "max_grid": 5}),
    );
    assert_eq!(
        puzzle,
        made(
            11,
            json!({"kind": "mixed", "curve": "steep", "start_grid": 2, "max_grid": 5})
        )
    );
    assert_ne!(puzzle["seed"], made(12, json!({}))["seed"]);
    assert_eq!(puzzle["seed"], "11", "the seed travels as text");
    let mut state = ok("odd_one_out.start", json!({"puzzle": puzzle}));
    let mut sizes = vec![];
    for found in 0..14 {
        let view = ok(
            "odd_one_out.view",
            json!({"puzzle": puzzle, "state": state}),
        );
        let round = &view["round"];
        sizes.push(round["n"].as_u64().unwrap());
        let odd = odd_cell(round["cells"].as_array().unwrap());
        // the same state shows the same round
        assert_eq!(
            view,
            ok(
                "odd_one_out.view",
                json!({"puzzle": puzzle, "state": state})
            )
        );
        let (next, answer, finished, _) = moved(
            "odd_one_out.move",
            json!({"puzzle": puzzle, "state": state, "move": {"serial": found, "tap": odd}, "elapsed_ms": 1_000 * (found + 1)}),
        )
        .unwrap();
        assert!(!finished);
        assert_eq!(answer["found"], found + 1);
        state = next;
    }
    // steep: a grid a side more every 2 finds, from 2 to 5
    assert_eq!(sizes, vec![2, 2, 3, 3, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5]);
    // a wrong tap costs a tap; step_back makes the next grid a level easier
    let back = made(
        3,
        json!({"curve": "steep", "start_grid": 2, "max_grid": 9, "step_back": true, "kind": "colour"}),
    );
    let mut state = ok("odd_one_out.start", json!({"puzzle": back}));
    for found in 0..4 {
        let view = ok("odd_one_out.view", json!({"puzzle": back, "state": state}));
        let odd = odd_cell(view["round"]["cells"].as_array().unwrap());
        state = moved("odd_one_out.move", json!({"puzzle": back, "state": state, "move": {"serial": found, "tap": odd}, "elapsed_ms": 500}))
            .unwrap().0;
    }
    assert_eq!(state["level"], 4);
    let view = ok("odd_one_out.view", json!({"puzzle": back, "state": state}));
    let odd = odd_cell(view["round"]["cells"].as_array().unwrap());
    let (after, answer, _, _) = moved(
        "odd_one_out.move",
        json!({"puzzle": back, "state": state, "move": {"serial": 4, "tap": (odd + 1) % 16}, "elapsed_ms": 900}),
    )
    .unwrap();
    assert_eq!(
        (
            &answer["result"],
            &after["base"],
            &after["level"],
            &after["wrong"]
        ),
        (&json!("wrong"), &json!(3), &json!(4), &json!(1))
    );
}

#[test]
fn odd_one_out_ends_with_the_clock_and_refuses_what_is_not_a_tap() {
    let puzzle = made(5, json!({"time_limit_s": 20}));
    let state = ok("odd_one_out.start", json!({"puzzle": puzzle}));
    let tap = |state: &Value, mv: Value, ms: i64| {
        moved(
            "odd_one_out.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    for mv in [
        json!({"serial": 0}),
        json!({"tap": 0}),
        json!({"serial": "0", "tap": 0}),
        json!({"serial": 0, "tap": true}),
        json!({"serial": 0, "tap": 81}),
        json!({"serial": 100_001, "tap": 0}),
        json!({}),
        json!(null),
    ] {
        assert_eq!(
            tap(&state, mv.clone(), 100).unwrap_err(),
            "invalid_move",
            "{mv}"
        );
    }
    assert_eq!(
        tap(&state, json!({"serial": 3, "tap": 0}), 100).unwrap_err(),
        "wrong_round"
    );
    assert_eq!(
        tap(&state, json!({"serial": 0, "tap": 40}), 100).unwrap_err(),
        "invalid_move"
    ); // 3 × 3 tiles
    // the clock: a tap in the grace counts and ends the game; a later one is not counted
    let (ended, answer, finished, _) = tap(&state, json!({"serial": 0, "tap": 0}), 20_000).unwrap();
    assert!(finished && answer.get("result").is_some());
    assert_eq!(ended["end"], "time");
    let (late, answer, finished, _) = tap(&state, json!({"serial": 0, "tap": 0}), 21_501).unwrap();
    assert!(finished && answer["time_up"] == true);
    assert_eq!(
        (late["found"].clone(), late["wrong"].clone()),
        (json!(0), json!(0))
    );
    assert_eq!(
        tap(&ended, json!({"serial": 0, "tap": 0}), 21_000).unwrap_err(),
        "game_finished"
    );
    let view = ok(
        "odd_one_out.view",
        json!({"puzzle": puzzle, "state": ended}),
    );
    assert!(view["round"].is_null() && view["finished"] == true);
    assert!(fails(
        "odd_one_out.make",
        json!({"seed": 1, "settings": {"kind": "sound"}})
    ));
    assert!(fails(
        "odd_one_out.make",
        json!({"seed": 1, "settings": {"curve": "wild"}})
    ));
    assert!(fails(
        "odd_one_out.make",
        json!({"seed": 1, "settings": {"max_grid": 10}})
    ));
    assert!(fails(
        "odd_one_out.make",
        json!({"seed": 1, "settings": {"start_grid": 1}})
    ));
    assert!(fails(
        "odd_one_out.make",
        json!({"seed": 1, "settings": {"time_limit_s": 5}})
    ));
    let mut broken = puzzle.clone();
    broken["seed"] = json!("x");
    assert!(fails(
        "odd_one_out.view",
        json!({"puzzle": broken, "state": state})
    ));
}
