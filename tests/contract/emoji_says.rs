//! Emoji Says against La Promo's Python (`emoji_says_play.json`) and on its own.

use super::{assert_within, check_copy, codes, fails, fixture, moved, ok, replay_plays, with};
use serde_json::{Value, json};

fn pointed(item: &Value) -> Value {
    let choices = item["choices"].as_array().unwrap();
    let text = |k: &Value| choices[k.as_u64().unwrap() as usize].clone();
    let mut fifty: Vec<String> = item["fifty"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| text(k).to_string())
        .collect();
    fifty.sort();
    json!([text(&item["answer"]), fifty])
}

#[test]
fn emoji_says_plays_match_python() {
    let (mut hints, mut results) = (0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "emoji_says",
        &fixture("emoji_says_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, _, state| {
            hints += state["hints"].as_array().unwrap().len();
            assert_eq!(
                state["hints"].as_array().unwrap().len() as u64,
                case["hints"]
            );
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 300 && hints >= 10, "{steps} steps, {hints} hints");
    assert_eq!(results.len(), 3, "right, wrong and timeout: {results:?}");
    println!("emoji_says: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn the_puzzle_made_from_content_is_the_day_with_its_clock() {
    for case in fixture("emoji_says_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let content = json!({"puzzles": puzzle["puzzles"], "relaxed": puzzle["relaxed"]});
        let made = ok(
            "emoji_says.make",
            json!({"seed": 3, "settings": {"clock_s": puzzle["clock_s"]}, "content": content}),
        );
        assert_within(&made, puzzle);
        assert_eq!(made["puzzles"], puzzle["puzzles"]);
    }
    let day = &fixture("emoji_says_play")["plays"][0]["puzzle"];
    let content = json!({"puzzles": day["puzzles"]});
    for (settings, content) in [
        (json!({"clock_s": 0}), content.clone()),
        (json!({"clock_s": 901}), content.clone()),
        (json!({}), json!({"puzzles": []})),
        (json!({}), Value::Null),
        (json!({}), json!({"puzzles": [{"id": "x"}]})),
        (
            json!({}),
            json!({"puzzles": [{"id": "x", "emoji": "a", "category": "c", "difficulty": "easy",
                                 "choices": ["a", "b"], "answer": 2, "fifty": []}]}),
        ),
    ] {
        assert!(
            fails(
                "emoji_says.make",
                json!({"seed": 1, "settings": settings, "content": content})
            ),
            "{settings} {content}"
        );
    }
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let fx = fixture("emoji_says_play")["issues"].clone();
    let mut seen = std::collections::BTreeSet::new();
    for case in fx.as_array().unwrap() {
        let got = ok(
            "emoji_says.issues",
            json!({"puzzle": case["puzzle"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"], "{}", case["content"]);
        assert_eq!(
            ok("emoji_says.issues", json!({"puzzle": case["puzzle"]})),
            case["relaxed_only"]
        );
        seen.extend(codes(&got));
    }
    for code in ["puzzles_off", "puzzles_changed"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
    assert!(seen.iter().any(|c| c.starts_with("relaxed_")), "{seen:?}");
}

#[test]
fn a_player_has_their_own_copy_of_the_day() {
    for case in fixture("emoji_says_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
    {
        check_copy("emoji_says", &case["puzzle"], "puzzles", "id", pointed);
        // the copy plays like the day: the right answer is still the right pick
        let copy = ok(
            "emoji_says.copy",
            json!({"puzzle": case["puzzle"], "seed": 5}),
        );
        let state = ok("emoji_says.start", json!({"puzzle": copy}));
        let right = copy["puzzles"][0]["answer"].clone();
        let (_, said, ..) = moved(
            "emoji_says.move",
            json!({"puzzle": copy, "state": state, "move": {"choice": right}, "elapsed_ms": 900}),
        )
        .unwrap();
        assert_eq!(said["result"], "right");
    }
}

#[test]
fn a_hint_is_for_the_puzzle_on_screen_and_taken_once() {
    let puzzle = fixture("emoji_says_play")["plays"][0]["puzzle"].clone();
    let state = ok("emoji_says.start", json!({"puzzle": puzzle}));
    let hint = |state: &Value, key: &str, ms: i64| {
        ok(
            "emoji_says.hint",
            json!({"puzzle": puzzle, "state": state, "key": key, "elapsed_ms": ms}),
        )
    };
    let given = hint(&state, "fifty", 1_000);
    let removed = given["hint"]["removed"].as_array().unwrap().clone();
    assert!(!removed.is_empty() && removed.len() <= 2);
    assert!(!removed.contains(&puzzle["puzzles"][0]["answer"]));
    // once a puzzle, never a hint that doesn't exist, none once its time is up
    assert!(hint(&given["state"], "fifty", 1_000)["error"].is_object());
    assert!(hint(&state, "peek", 1_000)["error"].is_object());
    let late = puzzle["clock_s"].as_i64().unwrap() * 1000 + 1_501;
    assert_eq!(hint(&state, "fifty", late)["error"]["code"], "hint_locked");
    // the answer a hint took away is refused
    let (code, _) = (
        moved(
            "emoji_says.move",
            json!({"puzzle": puzzle, "state": given["state"], "move": {"choice": removed[0]}, "elapsed_ms": 2_000}),
        )
        .unwrap_err(),
        (),
    );
    assert_eq!(code, "invalid_move");
    // `hints` says which hints can be taken, why not, and the caller's most
    let kinds = ok(
        "emoji_says.hints",
        json!({"puzzle": puzzle, "state": given["state"], "elapsed_ms": 1_000, "max": 1}),
    );
    assert_eq!(kinds["given"], 1);
    assert_eq!(
        kinds["hints"][0],
        json!({"key": "fifty", "state": "used", "why": {"code": "used"}})
    );
    let _ = with(&puzzle, "x", json!(1));
}

#[test]
fn a_state_that_does_not_fit_the_puzzle_is_a_malformed_call() {
    let puzzle = fixture("emoji_says_play")["plays"][0]["puzzle"].clone();
    let n = puzzle["puzzles"].as_array().unwrap().len();
    let start = ok("emoji_says.start", json!({"puzzle": puzzle}));
    for change in [
        json!({"at": n}),
        json!({"at": n + 1, "finished": true}),
        json!({"revealing": true, "at": n - 1}),
        json!({"answers": [{"index": n, "result": "right", "choice": 0, "ms": 1}]}),
        json!({"answers": [{"index": 0, "result": "right", "choice": 9, "ms": 1}]}),
    ] {
        let mut state = start.clone();
        for (k, v) in change.as_object().unwrap() {
            state[k] = v.clone();
        }
        for call in ["view", "result", "reveal", "hints"] {
            assert!(
                fails(
                    &format!("emoji_says.{call}"),
                    json!({"puzzle": puzzle, "state": state})
                ),
                "{call} {change}"
            );
        }
        assert!(fails(
            "emoji_says.move",
            json!({"puzzle": puzzle, "state": state, "move": {"type": "next"}, "elapsed_ms": 1})
        ));
    }
}
