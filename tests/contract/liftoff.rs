//! Liftoff against La Promo's Python (`liftoff.json`) and on its own.

use super::{fixture, moved, ok, replay};
use game_engine::liftoff::{self, Prompt};
use serde_json::{Value, json};

fn prompts_of(list: &Value) -> Vec<Prompt> {
    serde_json::from_value(list.clone()).unwrap()
}

#[test]
fn liftoff_names_are_keyed_like_python() {
    let fixture = fixture("liftoff");
    for case in fixture["norms"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(
            liftoff::norm(text),
            case["norm"].as_str().unwrap(),
            "norm of {text:?}"
        );
    }
    println!(
        "liftoff: {} names keyed like Python",
        fixture["norms"].as_array().unwrap().len()
    );
}

#[test]
fn liftoff_finds_the_same_answer_as_python_for_what_is_typed() {
    let fixture = fixture("liftoff");
    let prompts = prompts_of(&fixture["prompts"]);
    let finds = fixture["finds"].as_array().unwrap();
    for case in finds {
        let id = case["prompt"].as_str().unwrap();
        let prompt = prompts.iter().find(|p| p.id == id).unwrap();
        let typed = case["typed"].as_str().unwrap();
        let want = case["index"].as_u64().map(|i| i as usize);
        assert_eq!(liftoff::find(prompt, typed), want, "{id}: {typed:?}");
    }
    println!(
        "liftoff: {} typed answers found (or not) as in Python",
        finds.len()
    );
}

#[test]
fn liftoff_days_match_python_with_and_without_the_judge() {
    let fixture = fixture("liftoff");
    let (mut steps, mut asked) = (0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("liftoff", puzzle, case, &[], |_| false);
        steps += n;
        asked += case["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["ask"].is_object())
            .count();
        let facts = ok("liftoff.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["answers"], case["answers"]);
        assert_eq!(
            ok("liftoff.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
    }
    println!("liftoff: {steps} moves agree with Python ({asked} questions to the judge)");
}

#[test]
fn liftoff_tells_which_prompts_of_the_day_are_no_longer_on_the_list() {
    let fixture = fixture("liftoff");
    let list: Vec<Value> = fixture["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| json!({"id": p["id"]}))
        .collect();
    let mut told = 0;
    for case in fixture["gone"].as_array().unwrap() {
        let ids = case["ids"].as_array().unwrap();
        if ids.is_empty() {
            continue; // a day with no prompts can't be a puzzle
        }
        // a prompt of the day: the list's own, or (for an id Python's list doesn't have) one made
        // up from the first with that id
        let prompts: Vec<Value> = ids
            .iter()
            .map(|id| {
                let mut p = fixture["prompts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["id"] == *id)
                    .unwrap_or(&fixture["prompts"][0])
                    .clone();
                p["id"] = id.clone();
                p
            })
            .collect();
        let puzzle = json!({"prompts": prompts, "clock_s": 20});
        let got = ok(
            "liftoff.issues",
            json!({"puzzle": puzzle, "content": {"prompts": list}}),
        );
        assert_eq!(got, case["issues"], "{ids:?}");
        told += got.as_array().unwrap().len();
        assert_eq!(
            ok("liftoff.issues", json!({"puzzle": puzzle})),
            json!([]),
            "not compared with a list"
        );
    }
    assert_eq!(told, 3);
}

fn day() -> (Value, Value) {
    let fixture = fixture("liftoff");
    let content = json!({"prompts": fixture["prompts"]});
    (
        ok(
            "liftoff.make",
            json!({"seed": 0, "settings": {"rounds": 3, "clock_s": 20}, "content": content}),
        ),
        content,
    )
}

#[test]
fn liftoff_takes_the_first_prompts_of_the_content_and_refuses_what_it_cannot_play() {
    let (puzzle, content) = day();
    assert_eq!(puzzle["prompts"].as_array().unwrap().len(), 3);
    assert_eq!(puzzle["prompts"][0], content["prompts"][0]);
    assert_eq!(
        puzzle,
        ok(
            "liftoff.make",
            json!({"seed": 99, "settings": {"rounds": 3}, "content": content})
        )
    );
    assert!(super::fails(
        "liftoff.make",
        json!({"seed": 0, "settings": {"rounds": 99}, "content": content})
    ));
    assert!(super::fails(
        "liftoff.make",
        json!({"seed": 0, "settings": {"rounds": 3}, "content": {"prompts": []}})
    ));
    assert!(super::fails("liftoff.make", json!({"seed": 0})));
    let mut no_gem = content.clone();
    for p in no_gem["prompts"].as_array_mut().unwrap() {
        for a in p["answers"].as_array_mut().unwrap() {
            a["tier"] = json!("jet");
        }
    }
    assert!(super::fails(
        "liftoff.make",
        json!({"seed": 0, "settings": {"rounds": 3}, "content": no_gem})
    ));
}

#[test]
fn liftoff_a_listed_answer_is_its_tier_an_unlisted_one_goes_to_the_judge_and_never_gets_the_gem() {
    let (puzzle, _) = day();
    let state = ok("liftoff.start", json!({"puzzle": puzzle}));
    let prompt = &puzzle["prompts"][0];
    let first = &prompt["answers"][0];
    let at = |ms: i64, mv: Value, verdict: Value, state: &Value| {
        moved(
            "liftoff.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms, "verdict": verdict}),
        )
    };
    // on the list: its tier, no question to the judge
    let mv = json!({"index": 0, "answer": first["en"].as_str().unwrap().to_uppercase()});
    assert_eq!(
        ok(
            "liftoff.ask",
            json!({"puzzle": puzzle, "state": state, "move": mv})
        ),
        Value::Null
    );
    let (done, answer, finished, pause) = at(3_000, mv, Value::Null, &state).unwrap();
    assert_eq!(
        (
            answer["result"].clone(),
            answer["tier"].clone(),
            finished,
            pause
        ),
        (json!("listed"), first["tier"].clone(), false, 0)
    );
    assert_eq!(answer["answer"], first["en"]);
    // off the list: the judge is asked, and says
    let off = json!({"index": 0, "answer": "  Planet   Zorblax "});
    let question = ok(
        "liftoff.ask",
        json!({"puzzle": puzzle, "state": state, "move": off}),
    );
    assert_eq!(
        (
            question["item"].clone(),
            question["typed"].clone(),
            question["answer"].clone()
        ),
        (
            prompt["id"].clone(),
            json!("Planet Zorblax"),
            json!("planetzorblax")
        )
    );
    assert_eq!(
        question["tiers"],
        json!(["balloon", "paper_plane", "jet", "stratosphere", "satellite"])
    );
    assert_eq!(
        question["known"].as_array().unwrap().len(),
        prompt["answers"].as_array().unwrap().len()
    );
    for (verdict, result, tier) in [
        (Value::Null, "unchecked", Value::Null),
        (json!({"valid": false}), "wrong", Value::Null),
        (
            json!({"valid": true, "tier": "satellite"}),
            "judged",
            json!("satellite"),
        ),
        (
            json!({"valid": true, "tier": "space"}),
            "judged",
            json!("jet"),
        ),
        (json!({"valid": true}), "judged", json!("jet")),
    ] {
        let (_, answer, ..) = at(3_000, off.clone(), verdict.clone(), &state).unwrap();
        assert_eq!(
            (answer["result"].clone(), answer["tier"].clone()),
            (json!(result), tier),
            "verdict {verdict}"
        );
    }
    // the judge says it is a listed answer: that answer, with its tier, the gem's capped
    let gem = prompt["answers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["tier"] == "space")
        .unwrap();
    let (_, answer, ..) = at(
        3_000,
        off.clone(),
        json!({"valid": true, "tier": "jet", "matched": gem["en"]}),
        &state,
    )
    .unwrap();
    assert_eq!(
        (answer["answer"].clone(), answer["tier"].clone()),
        (gem["en"].clone(), json!("satellite"))
    );
    // a time out: not before the time is up, nothing after it
    assert_eq!(
        at(
            10_000,
            json!({"index": 0, "timeout": true}),
            Value::Null,
            &state
        )
        .unwrap_err(),
        "time_left"
    );
    let (_, answer, _, pause) = at(
        19_000,
        json!({"index": 0, "timeout": true}),
        Value::Null,
        &state,
    )
    .unwrap();
    assert_eq!((answer["result"].clone(), pause), (json!("timeout"), 0));
    let (_, answer, _, pause) = at(
        40_000,
        json!({"index": 0, "answer": first["en"]}),
        Value::Null,
        &state,
    )
    .unwrap();
    assert_eq!(
        (answer["result"].clone(), answer["tier"].clone(), pause),
        (json!("timeout"), Value::Null, 20_000)
    );
    // the reveal waits for next, then the next prompt comes, its wait off the clock
    assert_eq!(
        at(
            4_000,
            json!({"index": 0, "answer": "x"}),
            Value::Null,
            &done
        )
        .unwrap_err(),
        "invalid_move"
    );
    let (shown, answer, ..) = at(9_000, json!({"type": "next"}), Value::Null, &done).unwrap();
    assert_eq!(answer["prompt"]["index"], 1);
    assert_eq!(
        shown["shown_ms"], 3_000,
        "the 6 s the answer showed are taken off the clock"
    );
    assert_eq!(
        at(
            10_000,
            json!({"index": 0, "answer": "x"}),
            Value::Null,
            &shown
        )
        .unwrap_err(),
        "wrong_prompt"
    );
}
