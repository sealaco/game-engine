//! What Comes Next against La Promo's Python (`what_comes_next_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use game_engine::what_comes_next::{Matrix, fig_consistent, fix_text, fixers, row_rule_holds};
use serde_json::{Value, json};

const ATTRS: [&str; 6] = ["count", "size", "shape", "colour", "fill", "rot"];

fn grid_of(value: &Value) -> [[i64; 3]; 3] {
    let rows = value.as_array().unwrap();
    std::array::from_fn(|r| std::array::from_fn(|c| rows[r][c].as_i64().unwrap()))
}

fn attr_grid(m: &Matrix, attr: &str) -> [[i64; 3]; 3] {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            serde_json::to_value(m.grid[r][c]).unwrap()[attr]
                .as_i64()
                .unwrap()
        })
    })
}

/// What a matrix promises: a complete one has one option that makes every feature follow a row
/// rule (the answer, and the grid's last figure); an intruder breaks one feature's rule at one
/// cell, and only a change of that cell could mend it.
fn assert_sound(m: &Matrix) {
    if m.kind == "complete" {
        let options = m.options.as_ref().unwrap();
        let answer = m.answer.unwrap();
        assert!((2..=8).contains(&options.len()));
        let right: Vec<usize> = (0..options.len())
            .filter(|&k| fig_consistent(&m.grid, &options[k]))
            .collect();
        assert_eq!(right, vec![answer], "exactly one option follows the rules");
        assert_eq!(options[answer], m.grid[2][2]);
        for (i, a) in options.iter().enumerate() {
            assert!(!options[i + 1..].contains(a), "options differ");
        }
    } else {
        let (cell, fix) = (m.cell.unwrap(), m.fix.as_ref().unwrap());
        let a = ATTRS.iter().position(|x| *x == fix.attr).unwrap();
        let mut g = attr_grid(m, &fix.attr);
        assert!(!row_rule_holds(&g, a == 5), "the intruder breaks the rule");
        assert_eq!(
            fixers(&g, a),
            1 << cell,
            "only the intruder's cell could mend it"
        );
        assert_eq!(g[cell / 3][cell % 3], fix.now);
        g[cell / 3][cell % 3] = fix.was;
        assert!(row_rule_holds(&g, a == 5), "its right value mends it");
        assert_ne!(fix.was, fix.now);
    }
    assert!(!m.rules.is_empty());
}

#[test]
fn the_row_rules_and_the_cells_a_swap_mends_match_python() {
    let fixture = fixture("what_comes_next_play");
    for case in fixture["grids"].as_array().unwrap() {
        let g = grid_of(&case["grid"]);
        assert_eq!(row_rule_holds(&g, false), case["plain"], "{g:?}");
        assert_eq!(row_rule_holds(&g, true), case["cyclic"], "{g:?} cyclic");
        let a = ATTRS.iter().position(|x| *x == case["attr"]).unwrap();
        let bits = fixers(&g, a);
        let cells: Vec<u64> = (0..9).filter(|k| bits & (1 << k) != 0).collect();
        assert_eq!(json!(cells), case["fixers"], "{g:?} {}", case["attr"]);
    }
    let mut kinds = (0, 0);
    for case in fixture["matrices"].as_array().unwrap() {
        let m: Matrix = serde_json::from_value(case["matrix"].clone()).unwrap();
        assert_sound(&m); // what Python makes passes the same checks
        if m.kind == "complete" {
            kinds.0 += 1;
            let got: Vec<bool> = m
                .options
                .as_ref()
                .unwrap()
                .iter()
                .map(|f| fig_consistent(&m.grid, f))
                .collect();
            assert_eq!(json!(got), case["consistent"]);
        } else {
            kinds.1 += 1;
            assert_eq!(json!(fix_text(m.fix.as_ref().unwrap())), case["fix_text"]);
        }
    }
    assert!(kinds.0 > 100 && kinds.1 > 40, "{kinds:?}");
}

#[test]
fn what_comes_next_plays_match_python() {
    let fixture = fixture("what_comes_next_play");
    let (mut steps, mut quick) = (0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        for m in puzzle["puzzles"].as_array().unwrap() {
            assert_sound(&serde_json::from_value(m.clone()).unwrap());
        }
        let (state, n) = replay("what_comes_next", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "what_comes_next.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok(
                "what_comes_next.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        // an answer under 800 ms is quicker than a person reads a matrix
        quick += usize::from(super::timing_matches(
            "what_comes_next",
            puzzle,
            &state,
            &case["timing"],
        ));
    }
    let games = fixture["plays"].as_array().unwrap().len();
    assert!(
        quick >= 5 && quick < games,
        "quick play flagged: {quick} of {games}"
    );
    println!("what_comes_next: {steps} steps agree with Python ({quick} games flagged as quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "what_comes_next.make",
        json!({"seed": seed, "settings": settings}),
    )
}

#[test]
fn a_seed_makes_the_same_sound_matrices() {
    let mut intruders = 0;
    for seed in 0..60u64 {
        let pct = [0, 25, 50, 100][(seed % 4) as usize];
        let settings = json!({"rounds": 3 + seed % 10, "rules": 1 + seed % 3, "options": 3 + seed % 6, "intruder_pct": pct});
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()));
        let all = puzzle["puzzles"].as_array().unwrap();
        assert_eq!(all.len() as u64, 3 + seed % 10);
        assert_eq!(all[0]["kind"], "complete", "the first is never an intruder");
        for m in all {
            let m: Matrix = serde_json::from_value(m.clone()).unwrap();
            assert_sound(&m);
            if m.kind == "complete" {
                let want = (3 + seed % 6).clamp(3, 8) as usize;
                assert!(
                    m.options.as_ref().unwrap().len() == want
                        || m.options.as_ref().unwrap().len() <= 4
                );
            }
            intruders += usize::from(m.kind == "intruder");
        }
        // the intruders: round_half_up(rounds × pct), the first never one
        let rounds = all.len();
        let pct = pct as usize;
        let want = (rounds - 1).min((rounds * pct * 2 + 100) / 200);
        assert_eq!(all.iter().filter(|m| m["kind"] == "intruder").count(), want);
    }
    assert!(intruders > 20);
    assert_ne!(made(1, json!({})), made(2, json!({})));
}

#[test]
fn what_comes_next_is_played_answer_by_answer_with_the_rule_after() {
    let puzzle = made(
        4,
        json!({"rounds": 3, "round_s": 20, "intruder_pct": 100, "time_limit_s": 600}),
    );
    let mut state = ok("what_comes_next.start", json!({"puzzle": puzzle}));
    let view = ok(
        "what_comes_next.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert!(
        view["puzzle"]["grid"][8].is_null(),
        "the missing figure is empty"
    );
    assert!(view["verdict"].is_null());
    let mut clock = 0;
    for (at, m) in puzzle["puzzles"].as_array().unwrap().iter().enumerate() {
        let (field, right) = if m["kind"] == "complete" {
            ("choice", &m["answer"])
        } else {
            ("cell", &m["cell"])
        };
        clock += 5_000;
        let (next, answer, finished, _) = moved(
            "what_comes_next.move",
            json!({"puzzle": puzzle, "state": state, "move": {"index": at, field: right}, "elapsed_ms": clock}),
        )
        .unwrap();
        assert_eq!(answer["outcome"], "right");
        assert!(
            answer["rules"].is_array(),
            "the rule shows after the answer"
        );
        assert_eq!(finished, at == 2);
        state = next;
        if !finished {
            // answering again is refused until `next`, and `next` takes the wait off the clock
            let again = moved(
                "what_comes_next.move",
                json!({"puzzle": puzzle, "state": state, "move": {"index": at, field: right}, "elapsed_ms": clock + 10}),
            );
            assert_eq!(again.unwrap_err(), "answered");
            let (served, answer, _, pause) = moved(
                "what_comes_next.move",
                json!({"puzzle": puzzle, "state": state, "move": {"type": "next"}, "elapsed_ms": clock + 4_000}),
            )
            .unwrap();
            assert_eq!(pause, 4_000);
            assert_eq!(answer["puzzle"]["index"], at + 1);
            assert_eq!(served["shown_ms"], clock);
            state = served;
        }
    }
    let facts = ok(
        "what_comes_next.result",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(
        (&facts["right"], &facts["end"]),
        (&json!(3), &json!("done"))
    );
    assert_eq!(
        moved(
            "what_comes_next.move",
            json!({"puzzle": puzzle, "state": state, "move": {"type": "next"}})
        )
        .unwrap_err(),
        "game_finished"
    );
}

#[test]
fn what_comes_next_refuses_what_is_not_an_answer_and_ends_with_the_clock() {
    let puzzle = made(
        6,
        json!({"rounds": 4, "round_s": 10, "time_limit_s": 30, "intruder_pct": 0, "options": 5}),
    );
    let state = ok("what_comes_next.start", json!({"puzzle": puzzle}));
    let play = |state: &Value, mv: Value, ms: i64| {
        moved(
            "what_comes_next.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    for (mv, code) in [
        (json!({"type": "next"}), "puzzle_on_screen"),
        (json!({"index": 1, "choice": 0}), "wrong_puzzle"),
        (json!({"index": 0}), "invalid_move"),
        (json!({"index": 0, "cell": 0}), "invalid_move"),
        (json!({"choice": 0}), "invalid_move"),
        (json!({"index": 0, "choice": 5}), "invalid_answer"),
        (json!({"index": 0, "choice": -1}), "invalid_answer"),
        (json!({"index": 0, "choice": "0"}), "invalid_answer"),
        (json!({"index": 0, "choice": null}), "time_left"),
        (json!({"index": 1001, "choice": 0}), "invalid_move"),
        (json!(null), "invalid_move"),
    ] {
        assert_eq!(play(&state, mv.clone(), 2_000).unwrap_err(), code, "{mv}");
    }
    // a time out only once the puzzle's time is (nearly) up; an answer long after counts as one
    let (timed, answer, _, _) = play(&state, json!({"index": 0, "choice": null}), 9_000).unwrap();
    assert_eq!(answer["outcome"], "timeout");
    let (late, answer, _, _) = play(&state, json!({"index": 0, "choice": 0}), 11_501).unwrap();
    assert_eq!(
        (&answer["outcome"], &late["log"][0]["ms"]),
        (&json!("timeout"), &json!(10_000))
    );
    // the game's clock: the answer in the grace counts then ends it; a `next` past it ends it too
    let (ended, answer, finished, _) =
        play(&state, json!({"index": 0, "choice": null}), 30_500).unwrap();
    assert!(finished && answer["end"] == "time");
    assert!(ended["finished"] == true);
    let (_, answer, finished, pause) = play(&timed, json!({"type": "next"}), 45_000).unwrap();
    assert!(finished && answer["end"] == "time" && pause == 15_000);
    let (_, answer, finished, _) = play(&timed, json!({"type": "next"}), 20_000).unwrap();
    assert!(!finished && answer["puzzle"]["index"] == 1);
    assert!(fails(
        "what_comes_next.make",
        json!({"seed": 1, "settings": {"rounds": 2}})
    ));
    assert!(fails(
        "what_comes_next.make",
        json!({"seed": 1, "settings": {"rules": 4}})
    ));
    assert!(fails(
        "what_comes_next.make",
        json!({"seed": 1, "settings": {"options": 9}})
    ));
    assert!(fails(
        "what_comes_next.make",
        json!({"seed": 1, "settings": {"intruder_pct": 101}})
    ));
}
