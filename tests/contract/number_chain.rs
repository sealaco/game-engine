//! Number Chain against La Promo's Python (`number_chain_play.json`) and on its own.

use super::{fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn number_chain_plays_match_python() {
    let mut steps = 0;
    for case in fixture("number_chain_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("number_chain", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "number_chain.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["answers"], case["log"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok(
                "number_chain.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!("number_chain: {steps} moves agree with Python");
}

fn ops(settings: &Value) -> &str {
    settings["ops"].as_str().unwrap_or("+-*")
}

#[test]
fn number_chain_chains_stay_whole_and_within_the_top() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"ops": "+-", "max_number": 20, "steps": 2, "rounds": 10}),
        ),
        (
            3,
            json!({"ops": "+-*/", "max_number": 500, "steps": 12, "grow": false}),
        ),
        (
            4,
            json!({"ops": "+-*/", "max_number": 35, "steps": 5, "rounds": 7}),
        ),
    ] {
        let made = || {
            ok(
                "number_chain.make",
                json!({"seed": seed, "settings": settings}),
            )
        };
        let puzzle = made();
        assert_eq!(puzzle, made());
        let top = settings["max_number"].as_i64().unwrap_or(60);
        let chains = puzzle["chains"].as_array().unwrap();
        assert_eq!(
            chains.len(),
            settings["rounds"].as_u64().unwrap_or(5) as usize
        );
        for (r, chain) in chains.iter().enumerate() {
            let grow = settings["grow"] != false;
            let want = settings["steps"].as_u64().unwrap_or(3) as usize + if grow { r } else { 0 };
            let steps = chain["steps"].as_array().unwrap();
            assert_eq!(steps.len(), want);
            let mut cur = chain["start"].as_i64().unwrap();
            assert!((2..=top).contains(&cur));
            for step in steps {
                let (op, k) = (step["op"].as_str().unwrap(), step["k"].as_i64().unwrap());
                let allowed = match op {
                    "+" => "+",
                    "−" => "-",
                    "×" => "*",
                    _ => "/",
                };
                assert!(
                    ops(&settings).contains(allowed),
                    "{op} in {}",
                    ops(&settings)
                );
                cur = match op {
                    "+" => cur + k,
                    "−" => cur - k,
                    "×" => cur * k,
                    _ => {
                        assert_eq!(cur % k, 0, "a division with no remainder");
                        cur / k
                    }
                };
                assert!((1..=top).contains(&cur), "{cur} within 1 to {top}");
                assert_eq!(step["value"], cur);
            }
            assert_eq!(chain["answer"], cur);
        }
    }
}

#[test]
fn number_chain_takes_a_chain_then_its_answer_after_the_flash() {
    let puzzle = ok(
        "number_chain.make",
        json!({"seed": 9, "settings": {"rounds": 2, "steps": 2}}),
    );
    let state = ok("number_chain.start", json!({"puzzle": puzzle}));
    let call = |state: &Value, mv: Value, ms: i64| {
        moved(
            "number_chain.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    assert_eq!(
        call(&state, json!({"chain": 0, "answer": "5"}), 0).unwrap_err(),
        "no_chain"
    );
    let (shown, answer, _, pause) = call(&state, json!({"type": "next"}), 1_000).unwrap();
    assert_eq!(pause, 0);
    let flash = answer["chain"]["flash_ms"].as_i64().unwrap();
    assert_eq!(flash, 700 + 2200 + 2 * (150 + 2200));
    assert_eq!(
        call(&shown, json!({"type": "next"}), 2_000).unwrap_err(),
        "chain_on_screen"
    );
    assert_eq!(
        call(
            &shown,
            json!({"chain": 0, "answer": "5"}),
            1_000 + flash - 1_001
        )
        .unwrap_err(),
        "too_early"
    );
    assert_eq!(
        call(&shown, json!({"chain": 1, "answer": "5"}), 1_000 + flash).unwrap_err(),
        "wrong_chain"
    );
    for bad in [
        json!("abc"),
        json!("1234567"),
        json!(-1),
        json!(5.5),
        json!(true),
        json!(null),
        json!(""),
    ] {
        assert_eq!(
            call(&shown, json!({"chain": 0, "answer": bad}), 1_000 + flash).unwrap_err(),
            "invalid_answer",
            "{bad}"
        );
    }
    let right = puzzle["chains"][0]["answer"].clone();
    let (answered, said, finished, _) = call(
        &shown,
        json!({"chain": 0, "answer": format!(" {right} ")}),
        1_000 + flash,
    )
    .unwrap();
    assert_eq!((said["right"].clone(), finished), (json!(true), false));
    // the answer showed off the clock: the next chain's pause is the wait, up to 15 s
    let (_, _, _, pause) =
        call(&answered, json!({"type": "next"}), 1_000 + flash + 40_000).unwrap();
    assert_eq!(pause, 15_000);
}
