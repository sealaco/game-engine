//! Math Sprint against La Promo's Python (`math_sprint_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn math_sprint_plays_match_python() {
    let (mut steps, mut split, mut quick) = (0, 0, 0);
    for case in fixture("math_sprint_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        split += usize::from(puzzle.get("tracks").is_some());
        let (state, n) = replay("math_sprint", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "math_sprint.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["answers"], case["answers"]);
        assert_eq!(facts["end_ms"], case["end_ms"]);
        assert_eq!(facts["seconds_left"], case["seconds_left"]);
        assert_eq!(state["track"], case["track"]);
        assert_eq!(
            ok(
                "math_sprint.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        let timing = ok(
            "math_sprint.timing",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(timing, case["timing"]);
        quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(split >= 3, "days with the tracks split");
    assert!(quick >= 3, "plays quicker than a person: {quick}");
    println!("math_sprint: {steps} moves agree with Python ({quick} plays flagged as too quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "math_sprint.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn step(to: u64, ops: &[&str], lo: i64, hi: i64, mul: i64, fast: f64) -> Value {
    json!({"to": to, "ops": ops, "lo": lo, "hi": hi, "mul": mul, "fast_window_s": fast})
}

/// A question's answer, worked out again.
fn worked(q: &Value) -> i64 {
    let (a, b) = (q["a"].as_i64().unwrap(), q["b"].as_i64().unwrap());
    match q["op"].as_str().unwrap() {
        "+" => a + b,
        "−" => a - b,
        "×" => a * b,
        _ => {
            assert_eq!(a % b, 0, "a division with no remainder");
            a / b
        }
    }
}

#[test]
fn questions_come_from_each_questions_step_with_whole_answers_and_no_repeat_it_can_avoid() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"question_count": 100, "steps": [step(50, &["+", "−"], 0, 1000, 2, 1.0), step(100, &["×", "÷"], 0, 1, 20, 30.0)]}),
        ),
        (
            3,
            json!({"question_count": 20, "steps": [step(5, &["+"], 3, 3, 2, 1.0), step(20, &["−", "+", "+"], 10, 2, 5, 2.5)]}),
        ),
        (
            4,
            json!({"question_count": 8, "steps": [step(3, &[], 1, 9, 2, 3.0), step(8, &["÷"], 1, 9, 3, 3.0)]}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let count = settings["question_count"].as_u64().unwrap_or(40) as usize;
        let steps = puzzle["steps"].as_array().unwrap();
        assert_eq!(
            steps.len(),
            settings["steps"].as_array().map_or(3, Vec::len)
        );
        let questions = puzzle["questions"].as_array().unwrap();
        assert_eq!(questions.len(), count);
        assert!(puzzle.get("tracks").is_none());
        let mut seen: Vec<(i64, String, i64)> = vec![];
        for (i, q) in questions.iter().enumerate() {
            // the first step that reaches the question; the last past the steps' end
            let at = steps
                .iter()
                .position(|s| s["to"].as_u64().unwrap() as usize > i)
                .unwrap_or(steps.len() - 1);
            assert_eq!(q["step"], json!(at), "question {i}");
            let s = &steps[at];
            let (lo, hi) = (
                s["lo"].as_i64().unwrap().min(s["hi"].as_i64().unwrap()),
                s["lo"].as_i64().unwrap().max(s["hi"].as_i64().unwrap()),
            );
            let op = q["op"].as_str().unwrap();
            let ops: Vec<&str> = s["ops"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o.as_str().unwrap())
                .collect();
            assert!(
                ops.contains(&op) || (ops.is_empty() && op == "+"),
                "{op} in {ops:?}"
            );
            assert_eq!(q["answer"], json!(worked(q)), "{q}");
            assert!(q["answer"].as_i64().unwrap() >= 0);
            let (a, b) = (q["a"].as_i64().unwrap(), q["b"].as_i64().unwrap());
            match op {
                "+" | "−" => assert!((lo..=hi).contains(&a) && (lo..=hi).contains(&b)),
                "×" => assert!(
                    (2..=s["mul"].as_i64().unwrap()).contains(&a)
                        && (2..=s["mul"].as_i64().unwrap()).contains(&b)
                ),
                _ => assert!(
                    b >= 2 && b <= s["mul"].as_i64().unwrap() && q["answer"].as_i64().unwrap() >= 2
                ),
            }
            seen.push((a, op.to_string(), b));
        }
        if seed == 1 {
            let mut distinct = seen.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(
                distinct.len(),
                seen.len(),
                "no repeat while the step can make another"
            );
        }
    }
    for bad in [
        json!({"question_count": 4}),
        json!({"after_wrong": "stop"}),
        json!({"steps": []}),
        json!({"steps": [step(10, &["%"], 1, 9, 5, 3.0)]}),
        json!({"steps": [step(10, &["+"], 1, 9, 1, 3.0)]}),
        json!({"time_limit_s": 10}),
    ] {
        assert!(
            fails("math_sprint.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

#[test]
fn a_day_with_the_tracks_split_has_a_round_for_each_and_a_player_has_one() {
    let puzzle = made(7, json!({"tracks_split": true, "question_count": 12}));
    assert!(puzzle.get("questions").is_none());
    let tracks = puzzle["tracks"].as_object().unwrap();
    assert_eq!(
        tracks.keys().cloned().collect::<Vec<_>>(),
        ["ES", "GS", "LH", "LS"]
    );
    let rounds: Vec<&Value> = tracks.values().collect();
    for (i, a) in rounds.iter().enumerate() {
        assert_eq!(a.as_array().unwrap().len(), 12);
        assert!(
            rounds[i + 1..].iter().all(|b| a != b),
            "their own questions"
        );
    }
    let state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    assert_eq!(state["track"], json!("GS"));
    let view = |state: &Value| {
        ok(
            "math_sprint.view",
            json!({"puzzle": puzzle, "state": state}),
        )
    };
    let first = |track: &str| tracks[track][0].clone();
    for track in ["GS", "LS", "ES", "LH"] {
        let mut mine = state.clone();
        mine["track"] = json!(track);
        let v = view(&mine);
        assert_eq!(
            (
                v["track"].clone(),
                v["question"]["a"].clone(),
                v["question"]["op"].clone()
            ),
            (
                json!(track),
                first(track)["a"].clone(),
                first(track)["op"].clone()
            )
        );
        // the answer is judged against their own round's
        let got = moved(
            "math_sprint.move",
            json!({"puzzle": puzzle, "state": mine, "move": {"index": 0, "answer": first(track)["answer"]}, "elapsed_ms": 4_000}),
        );
        assert_eq!(got.unwrap().1["result"], json!("right"));
    }
    let mut stranger = state.clone();
    stranger["track"] = json!("XX");
    assert!(
        ok(
            "math_sprint.view",
            json!({"puzzle": puzzle, "state": stranger})
        )["question"]["a"]
            == first("GS")["a"],
        "an unknown track plays GS's"
    );
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "math_sprint.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

/// Three questions: 2 + 3 = 5, 9 − 4 = 5, 3 × 3 = 9 (the last step's window is 4 s).
fn small(after_wrong: &str, skip: bool) -> Value {
    let q = |a: i64, op: &str, b: i64, answer: i64, step: u64| json!({"a": a, "op": op, "b": b, "answer": answer, "step": step});
    json!({"steps": [step(2, &["+", "−"], 1, 9, 5, 2.0), step(3, &["×"], 2, 9, 5, 4.0)],
           "questions": [q(2, "+", 3, 5, 0), q(9, "−", 4, 5, 0), q(3, "×", 3, 9, 1)],
           "time_limit_s": 60, "after_wrong": after_wrong, "allow_skip": skip})
}

#[test]
fn an_answer_is_read_as_a_whole_number_and_an_empty_one_changes_nothing() {
    let puzzle = small("next", true);
    let state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    let view = ok(
        "math_sprint.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(
        (
            view["question"]["fast_s"].clone(),
            view["count"].clone(),
            view["done"].clone()
        ),
        (json!(2.0), json!(3), json!(0))
    );
    for typed in [
        json!(5),
        json!("5"),
        json!(" 5 "),
        json!(5.0),
        json!("05"),
        json!("+5").clone(),
    ] {
        let got = play(&puzzle, &state, json!({"index": 0, "answer": typed}), 2_000);
        match typed.as_str() {
            Some("+5") => assert_eq!(got.unwrap_err(), "invalid_answer"),
            _ => assert_eq!(got.unwrap().1["result"], json!("right"), "{typed}"),
        }
    }
    for typed in [
        json!("abc"),
        json!("1.5"),
        json!("1234567890123"),
        json!(1e12),
        json!(10_u64.pow(15)),
        json!(true),
        json!([5]),
        json!({}),
        json!(2.5),
        json!("--5"),
        json!("-"),
        json!("٥"),
    ] {
        assert_eq!(
            play(&puzzle, &state, json!({"index": 0, "answer": typed}), 2_000).unwrap_err(),
            "invalid_answer",
            "{typed}"
        );
    }
    for typed in [json!(""), json!("   "), json!(null)] {
        let (same, said, finished, _) =
            play(&puzzle, &state, json!({"index": 0, "answer": typed}), 2_000).unwrap();
        assert_eq!(
            (said, finished, same),
            (json!({"index": 0, "ignored": true}), false, state.clone())
        );
    }
    assert_eq!(
        play(&puzzle, &state, json!({"index": 0}), 2_000).unwrap().1["ignored"],
        json!(true)
    );
    assert_eq!(
        play(&puzzle, &state, json!({"index": 1, "answer": 5}), 2_000).unwrap_err(),
        "wrong_question"
    );
    assert_eq!(
        play(
            &puzzle,
            &state,
            json!({"index": 0, "answer": 5, "skip": "yes"}),
            2_000
        )
        .unwrap()
        .1["result"],
        json!("right")
    );
    let (_, said, ..) = play(&puzzle, &state, json!({"index": 0, "answer": -12}), 2_000).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["given"].clone(),
            said["answer"].clone()
        ),
        (json!("wrong"), json!(-12), json!(5))
    );
}

#[test]
fn a_wrong_answer_goes_on_or_tries_again_and_a_skip_may_be_off() {
    let puzzle = small("retry", true);
    let state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    let (s1, said, ..) = play(&puzzle, &state, json!({"index": 0, "answer": 6}), 1_000).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["tries"].clone(),
            said.get("answer").is_none(),
            said.get("question").is_none()
        ),
        (json!("wrong"), json!(1), true, true)
    );
    // the same question, its clock still running from when it was served
    let (s2, said, ..) = play(&puzzle, &s1, json!({"index": 0, "answer": 5}), 4_000).unwrap();
    assert_eq!(
        (
            said["ms"].clone(),
            said["answer"].clone(),
            said["question"]["index"].clone(),
            said["question"]["shown_ms"].clone()
        ),
        (json!(4_000), json!(5), json!(1), json!(4_000))
    );
    assert_eq!(
        ok("math_sprint.view", json!({"puzzle": puzzle, "state": s2}))["tries"],
        json!(0)
    );
    // twenty wrong tries and it moves on
    let mut tried = s2.clone();
    for k in 0..20 {
        let (next, said, ..) =
            play(&puzzle, &tried, json!({"index": 1, "answer": 4}), 5_000 + k).unwrap();
        assert_eq!(said.get("answer").is_some(), k == 19, "try {k}");
        tried = next;
    }
    assert_eq!(
        ok(
            "math_sprint.view",
            json!({"puzzle": puzzle, "state": tried})
        )["question"]["index"],
        json!(2)
    );
    // skipping
    let (s3, said, ..) = play(&puzzle, &tried, json!({"index": 2, "skip": true}), 9_000).unwrap();
    assert_eq!(
        (said["result"].clone(), said["given"].clone()),
        (json!("skipped"), json!(null))
    );
    let facts = ok("math_sprint.result", json!({"puzzle": puzzle, "state": s3}));
    assert_eq!(
        (
            facts["right"].clone(),
            facts["wrong"].clone(),
            facts["skipped"].clone(),
            facts["done"].clone()
        ),
        (json!(1), json!(21), json!(1), json!(3))
    );
    let no_skips = small("next", false);
    let state = ok("math_sprint.start", json!({"puzzle": no_skips}));
    assert_eq!(
        play(&no_skips, &state, json!({"index": 0, "skip": true}), 1_000).unwrap_err(),
        "no_skips"
    );
}

#[test]
fn a_round_finished_before_the_clock_says_the_whole_seconds_left_at_least_800_ms_a_question() {
    let puzzle = small("next", true);
    let mut state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    for (at, answer, ms) in [(0, 5, 3_000), (1, 5, 6_000)] {
        state = play(&puzzle, &state, json!({"index": at, "answer": answer}), ms)
            .unwrap()
            .0;
    }
    assert_eq!(
        ok(
            "math_sprint.result",
            json!({"puzzle": puzzle, "state": state})
        )["seconds_left"],
        json!(null)
    );
    // 60 s on the clock: 8.2 s used leaves 51 whole seconds
    let (done, said, finished, _) =
        play(&puzzle, &state, json!({"index": 2, "answer": 9}), 8_200).unwrap();
    assert!(finished && said.get("question").is_none() && said["answer"] == json!(9));
    let facts = ok(
        "math_sprint.result",
        json!({"puzzle": puzzle, "state": done}),
    );
    assert_eq!(
        (
            facts["seconds_left"].clone(),
            facts["end_ms"].clone(),
            facts["done"].clone()
        ),
        (json!(51), json!(8_200), json!(3))
    );
    // a round answered quicker than 800 ms a question counts as taking 2,400 ms
    let mut quick = ok("math_sprint.start", json!({"puzzle": puzzle}));
    for (at, answer, ms) in [(0, 5, 100), (1, 5, 200), (2, 9, 300)] {
        quick = play(&puzzle, &quick, json!({"index": at, "answer": answer}), ms)
            .unwrap()
            .0;
    }
    assert_eq!(
        ok(
            "math_sprint.result",
            json!({"puzzle": puzzle, "state": quick})
        )["seconds_left"],
        json!(57)
    );
    // answered after the clock (in its grace): nothing left
    let mut late = ok("math_sprint.start", json!({"puzzle": puzzle}));
    for (at, answer, ms) in [(0, 5, 100), (1, 5, 200), (2, 9, 61_500)] {
        late = play(&puzzle, &late, json!({"index": at, "answer": answer}), ms)
            .unwrap()
            .0;
    }
    assert_eq!(
        ok(
            "math_sprint.result",
            json!({"puzzle": puzzle, "state": late})
        )["seconds_left"],
        json!(0)
    );
    // the round is over a little after the clock
    let state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    let (over, said, finished, _) =
        play(&puzzle, &state, json!({"index": 0, "answer": 5}), 61_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    assert_eq!(
        play(&puzzle, &over, json!({"index": 0, "answer": 5}), 62_000).unwrap_err(),
        "game_finished"
    );
    let (over, _, finished, _) =
        play(&puzzle, &state, json!({"index": 0, "answer": 5}), 60_000).unwrap();
    assert!(finished, "an answer at the clock's end is the last");
    assert_eq!(
        ok(
            "math_sprint.result",
            json!({"puzzle": puzzle, "state": over})
        )["seconds_left"],
        json!(null)
    );
}

#[test]
fn a_round_is_checked_for_questions_that_come_twice() {
    let cases = fixture("math_sprint_play")["issues"].clone();
    let (mut warned, mut clean) = (0, 0);
    for case in cases.as_array().unwrap() {
        assert_eq!(
            ok("math_sprint.issues", json!({"puzzle": case["puzzle"]})),
            case["issues"],
            "{}",
            case["puzzle"]
        );
        if case["issues"].as_array().unwrap().is_empty() {
            clean += 1;
        } else {
            warned += 1;
        }
    }
    assert!(
        warned >= 3 && clean >= 1,
        "{warned} rounds warned, {clean} clean"
    );
    // the day's rounds made with the engine: a step too small repeats, a roomy one doesn't
    let tight = made(
        3,
        json!({"question_count": 20, "steps": [step(20, &["+"], 1, 1, 2, 3.0)]}),
    );
    assert_eq!(
        ok("math_sprint.issues", json!({"puzzle": tight}))[0]["code"],
        json!("repeats")
    );
    let roomy = made(3, json!({}));
    assert_eq!(
        ok("math_sprint.issues", json!({"puzzle": roomy})),
        json!([])
    );
    let split = made(
        3,
        json!({"tracks_split": true, "question_count": 20, "steps": [step(20, &["+"], 1, 1, 2, 3.0)]}),
    );
    assert_eq!(
        ok("math_sprint.issues", json!({"puzzle": split}))[0]["level"],
        json!("warn")
    );
}

#[test]
fn answers_quicker_than_300_ms_are_flagged_but_not_skips() {
    let puzzle = small("next", true);
    let timing = |state: &Value| {
        ok(
            "math_sprint.timing",
            json!({"puzzle": puzzle, "state": state}),
        )
    };
    let state = ok("math_sprint.start", json!({"puzzle": puzzle}));
    assert_eq!(timing(&state), json!({"min_time_ms": 0, "fast_play": {}}));
    let (s1, ..) = play(&puzzle, &state, json!({"index": 0, "skip": true}), 100).unwrap();
    assert_eq!(timing(&s1)["fast_play"], json!({}), "a skip is no answer");
    let (s2, ..) = play(&puzzle, &s1, json!({"index": 1, "answer": 1}), 100 + 299).unwrap();
    assert_eq!(
        timing(&s2)["fast_play"],
        json!({"quick_answers": "1 in under 300 ms (fastest 299 ms)"})
    );
    let (s3, ..) = play(&puzzle, &s2, json!({"index": 2, "answer": 9}), 399 + 300).unwrap();
    assert_eq!(
        timing(&s3)["fast_play"],
        json!({"quick_answers": "1 in under 300 ms (fastest 299 ms)"})
    );
    for call in ["math_sprint.hints", "math_sprint.copy", "math_sprint.waits"] {
        assert!(
            fails(
                call,
                json!({"puzzle": puzzle, "state": state, "seed": 1, "elapsed_ms": 0})
            ),
            "{call}"
        );
    }
}
