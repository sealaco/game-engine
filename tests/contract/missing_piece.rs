//! Missing Piece against La Promo's Python (`missing_piece_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

/// Which of an attribute's three values the cell at row `r`, column `c` takes, by rule.
fn rule(name: &str, r: usize, c: usize) -> usize {
    match name {
        "row" => r,
        "col" => c,
        "diag" => (r + c) % 3,
        "anti" => (r + 2 * c) % 3,
        _ => 0,
    }
}

/// What a puzzle promises: the eight tiles and the answer option follow each attribute's rule,
/// the options are different, and the rules by the puzzle's place in the day.
fn assert_sound(piece: &Value, n: usize, options: Option<usize>) {
    let mut cells: Vec<Value> = piece["grid"].as_array().unwrap().clone();
    assert_eq!(cells.len(), 8);
    let opts = piece["options"].as_array().unwrap();
    let answer = piece["answer"].as_u64().unwrap() as usize;
    cells.push(opts[answer].clone());
    if let Some(count) = options {
        assert_eq!(opts.len(), count);
    }
    for (i, a) in opts.iter().enumerate() {
        for b in &opts[i + 1..] {
            assert_ne!(a, b, "options differ");
        }
    }
    let names = ["same", "row", "col", "diag", "anti"];
    let mut same = 0;
    for attr in ["shape", "color", "count"] {
        let name = piece["rules"][attr].as_str().unwrap();
        assert!(names.contains(&name));
        same += usize::from(name == "same");
        let allowed: &[&str] = if n < 2 {
            &["same", "row", "col"]
        } else if n < 5 {
            &["same", "row", "col", "diag"]
        } else {
            &names
        };
        assert!(allowed.contains(&name), "puzzle {n} uses {name}");
        for k in 0..9 {
            for l in 0..9 {
                let (a, b) = (rule(name, k / 3, k % 3), rule(name, l / 3, l % 3));
                assert_eq!(
                    cells[k][attr] == cells[l][attr],
                    a == b,
                    "{attr} follows {name} at {k} and {l}"
                );
            }
        }
    }
    if n < 3 {
        assert_eq!(
            same, 1,
            "the first three puzzles keep one attribute the same"
        );
    }
}

#[test]
fn missing_piece_plays_match_python() {
    let cases = fixture("missing_piece_play");
    let mut steps = 0;
    for case in cases.as_array().unwrap() {
        let puzzle = &case["puzzle"];
        for (n, piece) in puzzle["puzzles"].as_array().unwrap().iter().enumerate() {
            assert_sound(piece, n, None); // the validator accepts what Python makes
        }
        let (state, n) = replay("missing_piece", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "missing_piece.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["answers"], case["answers"]);
        assert_eq!(
            ok(
                "missing_piece.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!("missing_piece: {steps} steps agree with Python");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "missing_piece.make",
        json!({"seed": seed, "settings": settings}),
    )
}

#[test]
fn a_seed_makes_the_same_sound_puzzles() {
    for (seed, count, options) in [(1, 8, 5), (2, 3, 3), (3, 12, 6), (4, 6, 4), (5, 10, 3)] {
        let settings = json!({"puzzles": count, "options": options});
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings));
        assert_ne!(
            puzzle,
            made(seed + 100, json!({"puzzles": count, "options": options}))
        );
        let all = puzzle["puzzles"].as_array().unwrap();
        assert_eq!(all.len(), count);
        for (n, piece) in all.iter().enumerate() {
            assert_sound(piece, n, Some(options));
        }
    }
    for seed in 0..60 {
        let puzzle = made(seed, json!({}));
        for (n, piece) in puzzle["puzzles"].as_array().unwrap().iter().enumerate() {
            assert_sound(piece, n, Some(5));
        }
    }
}

#[test]
fn missing_piece_is_won_pick_by_pick_and_refuses_what_is_not_a_pick() {
    let puzzle = made(9, json!({"puzzles": 4, "options": 4}));
    let mut state = ok("missing_piece.start", json!({"puzzle": puzzle}));
    let view = ok(
        "missing_piece.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(view["count"], 4);
    assert!(view["puzzle"]["options"].as_array().unwrap().len() == 4);
    assert!(
        view["puzzle"].get("answer").is_none(),
        "no answer in the view"
    );
    // not the puzzle on screen, not a tile, not even a pick
    for mv in [
        json!({"index": 1, "choice": 0}),
        json!({"index": -1, "choice": 0}),
        json!({"index": 0, "choice": 4}),
        json!({"index": 0, "choice": -1}),
        json!({"index": 0, "choice": "0"}),
        json!({"index": 0}),
        json!({"index": true, "choice": 0}),
        json!({}),
        json!(null),
    ] {
        let args = json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": 100});
        assert_eq!(
            moved("missing_piece.move", args).unwrap_err(),
            "invalid_move",
            "{mv}"
        );
    }
    let mut clock = 0;
    for (at, piece) in puzzle["puzzles"].as_array().unwrap().iter().enumerate() {
        clock += 3_000;
        let right = at % 2 == 0;
        let choice = if right {
            piece["answer"].as_u64().unwrap()
        } else {
            (piece["answer"].as_u64().unwrap() + 1) % 4
        };
        let (next, answer, finished, pause) = moved(
            "missing_piece.move",
            json!({"puzzle": puzzle, "state": state, "move": {"index": at, "choice": choice}, "elapsed_ms": clock}),
        )
        .unwrap();
        assert_eq!(answer["correct"], right);
        assert_eq!(
            answer["ms"], 3_000,
            "each puzzle is timed from when it was served"
        );
        assert_eq!(finished, at == 3);
        assert_eq!(
            pause,
            if finished {
                0
            } else if right {
                500
            } else {
                1_200
            }
        );
        assert_eq!(answer["reveal_ms"], pause);
        state = next;
    }
    let facts = ok(
        "missing_piece.result",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!((&facts["puzzles"], &facts["right"]), (&json!(4), &json!(2)));
    let after = moved(
        "missing_piece.move",
        json!({"puzzle": puzzle, "state": state, "move": {"index": 3, "choice": 0}}),
    );
    assert_eq!(after.unwrap_err(), "game_finished");
    // calls the engine turns down
    assert!(fails(
        "missing_piece.make",
        json!({"seed": 1, "settings": {"puzzles": 2}})
    ));
    assert!(fails(
        "missing_piece.make",
        json!({"seed": 1, "settings": {"options": 7}})
    ));
    assert!(fails("missing_piece.make", json!({"settings": {}})));
    assert!(fails(
        "missing_piece.view",
        json!({"puzzle": puzzle, "state": {"at": 9, "shown_ms": 0, "answers": [], "finished": false}})
    ));
    assert!(fails("missing_piece.nothing", json!({})));
}
