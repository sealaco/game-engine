//! Bac Sprint against La Promo's Python (`bac_sprint_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay, strings};
use serde_json::{Value, json};

#[test]
fn bac_sprint_plays_match_python() {
    let (mut steps, mut quick) = (0, 0);
    for case in fixture("bac_sprint_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("bac_sprint", puzzle, case, &["score"], |_| false);
        steps += n;
        let facts = ok(
            "bac_sprint.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(
            ok(
                "bac_sprint.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        let timing = ok(
            "bac_sprint.timing",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(timing, case["timing"]);
        quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(quick >= 3, "plays quicker than a person: {quick}");
    println!("bac_sprint: {steps} moves agree with Python ({quick} plays flagged as too quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "bac_sprint.make",
        json!({"seed": seed, "settings": settings, "content": fixture("bac_sprint_play")["banks"]}),
    )
}

/// `text` with the minus sign as a hyphen, read as a whole number.
fn int(text: &str) -> i64 {
    text.replace('−', "-")
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("a number: {text:?}"))
}

/// "−3" or "5" or "x = 4" as the number.
fn answer_num(text: &str) -> i64 {
    int(text.trim_start_matches("x = "))
}

/// A discriminant question's polynomial "2x² − 3x + 5", read as (a, b, c).
fn poly(text: &str) -> (i64, i64, i64) {
    let body = text.trim_start_matches("Discriminant Δ of ");
    let (head, rest) = body.split_once("x²").unwrap();
    let a = if head.is_empty() { 1 } else { int(head) };
    let (mut b, mut c) = (0, 0);
    let terms: Vec<&str> = rest.split_whitespace().collect();
    for pair in terms.chunks(2) {
        let sign = if pair[0] == "−" { -1 } else { 1 };
        match pair[1].strip_suffix('x') {
            Some("") => b = sign,
            Some(k) => b = sign * int(k),
            None => c = sign * int(pair[1]),
        }
    }
    (a, b, c)
}

#[test]
fn the_engine_makes_a_sprint_of_questions_with_the_banks() {
    let mut linear = 0;
    let mut discriminants = 0;
    let mut subjects = std::collections::BTreeSet::new();
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"level": "easy", "choices": 2, "time_limit_s": 30}),
        ),
        (
            3,
            json!({"level": "hard", "choices": 5, "time_limit_s": 180, "vocab": true}),
        ),
        (
            4,
            json!({"math": false, "science": false, "geo": true, "level": "hard", "choices": 5}),
        ),
        (
            5,
            json!({"math": false, "science": true, "geo": false, "level": "hard", "choices": 4}),
        ),
        (
            6,
            json!({"math": false, "science": false, "geo": false, "vocab": true, "level": "hard"}),
        ),
        (
            7,
            json!({"math": true, "science": false, "geo": false, "level": "hard", "choices": 5}),
        ),
        (
            8,
            json!({"math": true, "science": false, "geo": false, "level": "medium"}),
        ),
        (
            9,
            json!({"math": false, "science": false, "geo": false, "vocab": false}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let limit = settings["time_limit_s"].as_i64().unwrap_or(60);
        let choices = settings["choices"].as_u64().unwrap_or(4) as usize;
        let questions = puzzle["questions"].as_array().unwrap();
        assert_eq!(questions.len() as i64, (limit * 1000 + 699) / 700);
        assert_eq!(puzzle["time_limit_s"], json!(limit));
        let mut keys: Vec<&str> = vec![];
        let mut repeats = 0;
        for q in questions {
            let options = strings(&q["options"]);
            assert_eq!(options.len(), choices, "{q}");
            let right = &options[q["answer"].as_u64().unwrap() as usize];
            assert_eq!(options.iter().filter(|o| *o == right).count(), 1, "{q}");
            let mut once = options.clone();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), options.len(), "{q}");
            let key = q["key"].as_str().unwrap();
            repeats += usize::from(keys.iter().rev().take(15).any(|k| *k == key));
            keys.push(key);
            subjects.insert(q["subject"].as_str().unwrap().to_string());
            let prompt = q["prompt"].as_str().unwrap();
            if let Some(rest) = prompt
                .strip_prefix("Solve ")
                .filter(|r| r.contains("x ") && !r.starts_with('e'))
            {
                // "3x + 4 = 19": x = 5
                let t: Vec<&str> = rest.split_whitespace().collect();
                let (a, b, c) = (
                    int(t[0].trim_end_matches('x')),
                    int(&format!("{}{}", if t[1] == "−" { "-" } else { "" }, t[2])),
                    int(t[4]),
                );
                assert_eq!(a * answer_num(right) + b, c, "{prompt}");
                linear += 1;
            }
            if prompt.starts_with("Discriminant") {
                let (a, b, c) = poly(prompt);
                assert_eq!(int(right), b * b - 4 * a * c, "{prompt}");
                discriminants += 1;
            }
        }
        assert!(
            repeats * 20 <= questions.len(),
            "{repeats} repeats in {} questions",
            questions.len()
        );
    }
    assert!(
        linear > 20 && discriminants > 20,
        "{linear} equations, {discriminants} discriminants checked"
    );
    assert_eq!(
        subjects.into_iter().collect::<Vec<_>>(),
        ["geo", "math", "science", "vocab"]
    );
}

#[test]
fn a_subject_needs_its_bank_and_a_days_questions_play_as_they_are() {
    let none = |settings: Value, content: Value| {
        fails(
            "bac_sprint.make",
            json!({"seed": 1, "settings": settings, "content": content}),
        )
    };
    assert!(
        none(json!({}), json!(null)),
        "science and geo have no banks"
    );
    assert!(none(json!({"geo": false}), json!({"elements": []})));
    assert!(none(
        json!({"level": "expert"}),
        fixture("bac_sprint_play")["banks"].clone()
    ));
    assert!(none(
        json!({"choices": 6}),
        fixture("bac_sprint_play")["banks"].clone()
    ));
    // maths needs no bank
    let maths = ok(
        "bac_sprint.make",
        json!({"seed": 1, "settings": {"science": false, "geo": false}}),
    );
    assert_eq!(maths["questions"].as_array().unwrap().len(), 86);
    let questions = json!([{"subject": "math", "key": "k", "prompt": "1 + 1", "options": ["1", "2"], "answer": 1}]);
    let day = ok(
        "bac_sprint.make",
        json!({"seed": 1, "settings": {}, "content": {"questions": questions}}),
    );
    assert_eq!(day, json!({"questions": questions, "time_limit_s": 60}));
    assert!(none(
        json!({}),
        json!({"questions": [{"subject": "math", "key": "k", "prompt": "p", "options": ["1"], "answer": 3}]})
    ));
}

#[test]
fn an_answer_goes_to_the_next_question_and_the_clock_ends_the_sprint() {
    let questions = json!([
        {"subject": "math", "key": "a", "prompt": "1 + 1", "options": ["3", "2"], "answer": 1},
        {"subject": "math", "key": "b", "prompt": "2 + 2", "options": ["4", "5"], "answer": 0}]);
    let puzzle = json!({"questions": questions, "time_limit_s": 30});
    let state = ok("bac_sprint.start", json!({"puzzle": puzzle}));
    let call = |state: &Value, mv: Value, ms: i64| {
        moved(
            "bac_sprint.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    assert_eq!(
        call(&state, json!({"index": 1, "choice": 0}), 900).unwrap_err(),
        "wrong_question"
    );
    assert_eq!(
        call(&state, json!({"index": 0, "choice": 2}), 900).unwrap_err(),
        "invalid_move"
    );
    let (next, said, finished, pause) =
        call(&state, json!({"index": 0, "choice": 0}), 1_200).unwrap();
    assert_eq!(
        (said["answered"].clone(), finished, pause),
        (
            json!({"index": 0, "right": false, "correct_choice": 1}),
            false,
            0
        )
    );
    assert_eq!(said["question"]["index"], json!(1));
    assert_eq!(said["question"]["shown_ms"], json!(1_200));
    // the answer after the clock and its 1.5 s still counts; after that the sprint is over
    let (done, said, finished, _) = call(&next, json!({"index": 1, "choice": 0}), 31_500).unwrap();
    assert_eq!(
        (said["right"].clone(), said["wrong"].clone(), finished),
        (json!(1), json!(1), true)
    );
    let (_, said, finished, _) = call(&next, json!({"index": 1, "choice": 0}), 31_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    let facts = ok(
        "bac_sprint.result",
        json!({"puzzle": puzzle, "state": done}),
    );
    assert_eq!(
        facts["log"],
        json!([{"index": 0, "choice": 0, "right": false, "ms": 1_200}, {"index": 1, "choice": 0, "right": true, "ms": 30_300}])
    );
    assert_eq!(
        call(&done, json!({"index": 2, "choice": 0}), 31_600).unwrap_err(),
        "game_finished"
    );
}

/// What a player's copy keeps: the questions in the day's order, each with the same options (in any
/// order) and the right one among them.
fn is_a_copy_of(day: &Value, copy: &Value) -> bool {
    let (day, copy) = (
        day["questions"].as_array().unwrap(),
        copy["questions"].as_array().unwrap(),
    );
    day.len() == copy.len()
        && day.iter().zip(copy).all(|(a, b)| {
            let (mut x, mut y) = (strings(&a["options"]), strings(&b["options"]));
            let right =
                |q: &Value| strings(&q["options"])[q["answer"].as_u64().unwrap() as usize].clone();
            x.sort();
            y.sort();
            (&a["prompt"], &a["key"], &a["subject"]) == (&b["prompt"], &b["key"], &b["subject"])
                && x == y
                && right(a) == right(b)
        })
}

#[test]
fn a_player_gets_their_own_order_of_options_with_the_right_one_following() {
    let copies = fixture("bac_sprint_play")["copies"].clone();
    let mut moved_any = 0;
    for pair in copies.as_array().unwrap() {
        // what Python promises of its copy, and what the engine's copy of the same day promises
        assert!(is_a_copy_of(&pair["puzzle"], &pair["copy"]));
        for seed in [1u64, 2, 99] {
            let mine = ok(
                "bac_sprint.copy",
                json!({"puzzle": pair["puzzle"], "seed": seed}),
            );
            assert!(is_a_copy_of(&pair["puzzle"], &mine), "seed {seed}");
            assert_eq!(
                mine,
                ok(
                    "bac_sprint.copy",
                    json!({"puzzle": pair["puzzle"], "seed": seed})
                ),
                "the same seed"
            );
            assert_eq!(mine["time_limit_s"], pair["puzzle"]["time_limit_s"]);
            moved_any += usize::from(mine != pair["puzzle"]);
        }
    }
    assert!(moved_any > 10, "the options do move");
    let a = ok(
        "bac_sprint.copy",
        json!({"puzzle": copies[0]["puzzle"], "seed": 1}),
    );
    let b = ok(
        "bac_sprint.copy",
        json!({"puzzle": copies[0]["puzzle"], "seed": 2}),
    );
    assert_ne!(a, b, "each player their own");
    // a copy plays like the day: the right option wherever it sits
    let state = ok("bac_sprint.start", json!({"puzzle": a}));
    let right = a["questions"][0]["answer"].clone();
    let (_, said, ..) = moved("bac_sprint.move", json!({"puzzle": a, "state": state, "move": {"index": 0, "choice": right}, "elapsed_ms": 900})).unwrap();
    assert_eq!(said["answered"]["right"], json!(true));
}

#[test]
fn quick_answers_are_flagged_in_timing_and_a_game_with_no_floor_says_so() {
    let puzzle = json!({"questions": [
        {"subject": "math", "key": "a", "prompt": "1 + 1", "options": ["3", "2"], "answer": 1},
        {"subject": "math", "key": "b", "prompt": "2 + 2", "options": ["4", "5"], "answer": 0},
        {"subject": "math", "key": "c", "prompt": "3 + 3", "options": ["6", "7"], "answer": 0}], "time_limit_s": 30});
    let state = ok("bac_sprint.start", json!({"puzzle": puzzle}));
    assert_eq!(
        ok("bac_sprint.timing", json!({"puzzle": puzzle})),
        json!({"min_time_ms": 0, "fast_play": {}})
    );
    let go = |state: &Value, index: u64, choice: u64, ms: i64| {
        moved("bac_sprint.move", json!({"puzzle": puzzle, "state": state, "move": {"index": index, "choice": choice}, "elapsed_ms": ms})).unwrap().0
    };
    let s1 = go(&state, 0, 1, 299);
    let s2 = go(&s1, 1, 0, 599);
    let s3 = go(&s2, 2, 0, 900);
    let got = |state: &Value| {
        ok(
            "bac_sprint.timing",
            json!({"puzzle": puzzle, "state": state}),
        )["fast_play"]
            .clone()
    };
    assert_eq!(
        got(&s1),
        json!({"quick_answers": "1 in under 300 ms (fastest 299 ms)"})
    );
    assert_eq!(
        got(&s2),
        json!({"quick_answers": "1 in under 300 ms (fastest 299 ms)"}),
        "300 ms isn't quicker"
    );
    assert_eq!(
        got(&s3),
        json!({"quick_answers": "1 in under 300 ms (fastest 299 ms)"})
    );
    assert!(
        fails(
            "bac_sprint.hints",
            json!({"puzzle": puzzle, "state": state})
        ),
        "it has no hints"
    );
    assert!(
        fails(
            "bac_sprint.waits",
            json!({"puzzle": puzzle, "state": state, "elapsed_ms": 0})
        ),
        "no waits"
    );
    assert!(
        fails("bac_sprint.issues", json!({"puzzle": puzzle})),
        "no checks of a day"
    );
}
