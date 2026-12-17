//! Nerdle against La Promo's Python (`nerdle_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use game_engine::nerdle::{Tok, canonical, evaluate, tokens, why_not};
use serde_json::{Value, json};

/// What an equation made for `length` and `ops` promises: true, whole steps, no negative result,
/// no ×1, ÷1, a−a or a÷a.
fn assert_sound(eq: &str, length: usize, ops: &str) {
    assert_eq!(eq.len(), length, "{eq}");
    assert_eq!(why_not(eq), None, "{eq}");
    let (left, _) = eq.split_once('=').unwrap();
    assert!(
        left.chars()
            .filter(|c| "+-*/".contains(*c))
            .all(|c| ops.contains(c)),
        "{eq} uses only {ops}"
    );
    let tk = tokens(left).unwrap();
    let value = evaluate(&tk, true).unwrap_or_else(|| panic!("{eq}: a step isn't whole"));
    assert!(value.d == 1 && value.n >= 0, "{eq}");
    for w in tk.windows(3).step_by(2) {
        if let [Tok::Num(a), Tok::Op(op), Tok::Num(b)] = w {
            assert!(
                !("*/".contains(*op) && (*a == 1 || *b == 1)),
                "{eq}: ×1 or ÷1"
            );
            assert!(!("-/".contains(*op) && a == b), "{eq}: a−a or a÷a");
        }
    }
}

#[test]
fn which_texts_are_equations_and_their_canonical_form_match_python() {
    let fixture = fixture("nerdle_play");
    for row in fixture["checks"].as_array().unwrap() {
        let text = row["text"].as_str().unwrap();
        assert_eq!(
            why_not(text).map(Value::from).unwrap_or(Value::Null),
            row["why"],
            "{text:?}"
        );
        if row["why"].is_null() {
            assert_eq!(json!(canonical(text)), row["canonical"], "{text}");
        }
    }
    for row in fixture["made"].as_array().unwrap() {
        if row["fallback"] == false {
            assert_sound(
                row["equation"].as_str().unwrap(),
                row["length"].as_u64().unwrap() as usize,
                row["ops"].as_str().unwrap(),
            );
        }
    }
}

#[test]
fn nerdle_plays_match_python() {
    let fixture = fixture("nerdle_play");
    let mut steps = 0;
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("nerdle", puzzle, case, &[], |_| false);
        steps += n;
        assert_eq!(state["guesses"], case["guesses"]);
        assert_eq!(state["marks"], case["marks"]);
        let facts = ok("nerdle.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["solved"], case["solved"]);
        assert_eq!(facts["tries"], case["guesses"].as_array().unwrap().len());
        let greens = case["marks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                row.as_array()
                    .unwrap()
                    .iter()
                    .filter(|m| *m == "right")
                    .count()
            })
            .max()
            .unwrap_or(0);
        assert_eq!(facts["greens"], greens);
        assert_eq!(
            ok("nerdle.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        // a plain equation the day plays when no random one came out
        assert_eq!(
            ok("nerdle.issues", json!({"puzzle": puzzle})),
            case["issues"]
        );
        let plain = super::with(puzzle, "fallback", json!(true));
        assert_eq!(
            ok("nerdle.issues", json!({"puzzle": plain})),
            case["issues_fallback"]
        );
        assert_eq!(case["issues_fallback"][0]["code"], "fallback");
    }
    println!("nerdle: {steps} steps agree with Python");
}

fn made(seed: u64, settings: Value) -> Value {
    ok("nerdle.make", json!({"seed": seed, "settings": settings}))
}

#[test]
fn a_seed_makes_the_same_true_equation() {
    for (length, ops) in (5..=10).flat_map(|l| ["+-", "+-*", "+-*/"].map(|o| (l, o))) {
        let settings = json!({"length": length, "ops": ops});
        let mut with_times = 0;
        for seed in 0..12 {
            let puzzle = made(seed, settings.clone());
            assert_eq!(puzzle, made(seed, settings.clone()));
            let eq = puzzle["equation"].as_str().unwrap();
            if puzzle["fallback"] == false {
                assert_sound(eq, length, ops);
            } else {
                assert_eq!(why_not(eq), None);
            }
            with_times += usize::from(eq.contains(['*', '/']));
        }
        if ops.contains('*') && length >= 7 {
            assert!(with_times > 0, "{length} {ops}: some use × or ÷");
        }
        assert_eq!(made(1, settings.clone())["fallback"], false);
    }
    assert_ne!(made(1, json!({})), made(2, json!({})));
}

#[test]
fn nerdle_marks_refuses_and_takes_a_rearranged_answer() {
    let puzzle = json!({"equation": "12+35=47", "length": 8, "max_tries": 3, "fallback": false, "hard_mode": false,
                        "commutative": true, "time_limit_s": 100});
    let state = ok("nerdle.start", json!({"puzzle": puzzle}));
    let guess = |state: &Value, text: &str, ms: i64| {
        moved(
            "nerdle.move",
            json!({"puzzle": puzzle, "state": state, "move": {"guess": text}, "elapsed_ms": ms}),
        )
    };
    for (text, code) in [
        ("12+35=4", "invalid_guess"),
        ("12+35=470", "invalid_guess"),
        ("12+35=4a", "invalid_guess"),
        ("12+35=48", "not_an_equation"),
        ("12+3=047", "not_an_equation"),
        ("1/0+9=11", "not_an_equation"),
        ("12 35=47", "invalid_guess"),
    ] {
        assert_eq!(guess(&state, text, 0).unwrap_err(), code, "{text}");
    }
    assert_eq!(
        moved(
            "nerdle.move",
            json!({"puzzle": puzzle, "state": state, "move": {}})
        )
        .unwrap_err(),
        "invalid_guess"
    );
    // a refused guess uses no try; a wrong one is marked; a rearranged answer wins
    let (one, answer, finished, _) = guess(&state, "13+34=47", 1_000).unwrap();
    assert!(!finished);
    assert_eq!(
        answer["marks"],
        json!([
            "right", "absent", "right", "right", "absent", "right", "right", "right"
        ])
    );
    assert_eq!(answer["tries_left"], 2);
    let (two, answer, finished, _) = guess(&one, "35+12=47", 2_000).unwrap();
    assert!(finished && answer["solved"] == true && answer["rearranged"] == true);
    assert_eq!(answer["marks"], json!(vec!["right"; 8]));
    assert_eq!(guess(&two, "12+35=47", 3_000).unwrap_err(), "game_finished");
    let facts = ok("nerdle.result", json!({"puzzle": puzzle, "state": two}));
    assert_eq!(
        (&facts["solved"], &facts["tries"], &facts["greens"]),
        (&json!(true), &json!(2), &json!(8))
    );
    // without rearranging it is only a guess
    let strict = json!({"equation": "12+35=47", "length": 8, "max_tries": 3, "fallback": false, "hard_mode": false, "commutative": false, "time_limit_s": 100});
    let (_, answer, finished, _) = moved(
        "nerdle.move",
        json!({"puzzle": strict, "state": state, "move": {"guess": "35+12=47"}}),
    )
    .unwrap();
    assert!(!finished && answer["solved"] == false);
    // out of tries ends it, and so does the clock
    let (a, ..) = guess(&state, "13+34=47", 0).unwrap();
    let (b, ..) = guess(&a, "13+34=47", 0).unwrap();
    let (c, _, finished, _) = guess(&b, "13+34=47", 0).unwrap();
    assert!(finished && c["solved"] == false);
    let (_, _, finished, _) = guess(&state, "13+34=47", 100_000).unwrap();
    assert!(finished, "a guess at the clock's end is the last");
}

#[test]
fn hard_mode_keeps_the_greens_in_place() {
    let puzzle = json!({"equation": "12+35=47", "length": 8, "max_tries": 6, "fallback": false, "hard_mode": true,
                        "commutative": true, "time_limit_s": 100});
    let state = ok("nerdle.start", json!({"puzzle": puzzle}));
    assert!(
        ok("nerdle.view", json!({"puzzle": puzzle, "state": state}))["locks"]
            .as_array()
            .unwrap()
            .iter()
            .all(Value::is_null)
    );
    let (one, ..) = moved(
        "nerdle.move",
        json!({"puzzle": puzzle, "state": state, "move": {"guess": "13+34=47"}}),
    )
    .unwrap();
    let view = ok("nerdle.view", json!({"puzzle": puzzle, "state": one}));
    assert_eq!(
        view["locks"],
        json!(["1", null, "+", "3", null, "=", "4", "7"])
    );
    assert_eq!(
        moved(
            "nerdle.move",
            json!({"puzzle": puzzle, "state": one, "move": {"guess": "21+34=55"}})
        )
        .unwrap_err(),
        "not_an_equation"
    );
    assert!(
        moved(
            "nerdle.move",
            json!({"puzzle": puzzle, "state": one, "move": {"guess": "14+33=47"}})
        )
        .is_ok()
    );
}

#[test]
fn nerdle_turns_down_what_is_not_a_game() {
    assert!(fails(
        "nerdle.make",
        json!({"seed": 1, "settings": {"length": 4}})
    ));
    assert!(fails(
        "nerdle.make",
        json!({"seed": 1, "settings": {"guesses": 2}})
    ));
    assert!(fails(
        "nerdle.make",
        json!({"seed": 1, "settings": {"ops": "+"}})
    ));
    assert!(fails(
        "nerdle.make",
        json!({"seed": 1, "settings": {"time_limit_s": 1}})
    ));
    assert!(fails("nerdle.make", json!({"settings": {}})));
    let puzzle = made(1, json!({}));
    assert!(fails(
        "nerdle.view",
        json!({"puzzle": puzzle, "state": {"guesses": ["12+35=47"], "marks": [], "solved": false, "finished": false}})
    ));
    assert!(fails("nerdle.nothing", json!({})));
}
