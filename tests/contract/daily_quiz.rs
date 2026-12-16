//! Quick-Fire against La Promo's Python (`daily_quiz_play.json`) and on its own.

use super::{assert_within, check_copy, codes, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn daily_quiz_plays_match_python() {
    let (mut quick, mut results) = (0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "daily_quiz",
        &fixture("daily_quiz_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let timing = ok(
                "daily_quiz.timing",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(timing, case["timing"]);
            quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
            assert_eq!(
                ok("daily_quiz.timing", json!({"puzzle": puzzle}))["fast_play"],
                json!({})
            );
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(
        steps > 300 && quick >= 2,
        "{steps} steps, {quick} too quick"
    );
    assert_eq!(results.len(), 3, "{results:?}");
    println!("daily_quiz: {steps} moves agree with Python ({quick} plays flagged as too quick)");
}

#[test]
fn the_day_made_from_content_is_python_and_a_players_copy_is_their_own() {
    let fx = fixture("daily_quiz_play");
    let (mut own, mut same) = (0, 0);
    for case in fx["plays"].as_array().unwrap() {
        let day = &case["day"];
        let made = ok(
            "daily_quiz.make",
            json!({"seed": 5, "settings": case["settings"], "content": case["content"]}),
        );
        assert_within(&made, day);
        assert_eq!(made["questions"], case["content"]["questions"]);
        let questions = day["questions"].as_array().unwrap();
        for seed in 0..4u64 {
            let copy = ok("daily_quiz.copy", json!({"puzzle": day, "seed": seed}));
            assert_eq!(
                copy,
                ok("daily_quiz.copy", json!({"puzzle": day, "seed": seed}))
            );
            let mine = copy["questions"].as_array().unwrap();
            let want = if day["assignment"] == "own" {
                own += 1;
                day["count"].as_u64().unwrap().min(questions.len() as u64) as usize
            } else {
                same += 1;
                questions.len()
            };
            assert_eq!(mine.len(), want);
            let mut origs = std::collections::BTreeSet::new();
            for q in mine {
                let orig = q["orig"].as_u64().unwrap() as usize;
                let perm: Vec<usize> = q["perm"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p.as_u64().unwrap() as usize)
                    .collect();
                assert!(origs.insert(orig), "a question once");
                let was = &questions[orig];
                // each choice is the day's, in the order `perm` says; the right one keeps its text
                for (i, p) in perm.iter().enumerate() {
                    assert_eq!(q["choices"][i], was["choices"][*p]);
                }
                assert_eq!(
                    q["choices"][q["correct_index"].as_u64().unwrap() as usize],
                    was["choices"][was["correct_index"].as_u64().unwrap() as usize]
                );
                if was["keep_order"] == true {
                    assert_eq!(perm, vec![0, 1, 2, 3], "a question that keeps its order");
                }
            }
            // a copy plays: the first question's right choice is right
            let state = ok("daily_quiz.start", json!({"puzzle": copy}));
            let (_, said, ..) = moved(
                "daily_quiz.move",
                json!({"puzzle": copy, "state": state, "move": {"choice": mine[0]["correct_index"]}, "elapsed_ms": 900}),
            )
            .unwrap();
            assert_eq!(said["result"], "right");
        }
    }
    assert!(own >= 4 && same >= 10, "{own} own, {same} same");
    let day = &fx["plays"][0]["day"];
    check_copy("daily_quiz", day, "questions", "id", |q| {
        q["choices"][q["correct_index"].as_u64().unwrap() as usize].clone()
    });
}

#[test]
fn the_own_assignment_keeps_the_mix_and_the_most_of_one_category() {
    let case = fixture("daily_quiz_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["day"]["assignment"] == "own")
        .unwrap()
        .clone();
    let day = &case["day"];
    let mix = &day["difficulty_mix"];
    let want: u64 = ["easy", "medium", "hard"]
        .iter()
        .map(|d| mix[d].as_u64().unwrap())
        .sum();
    assert_eq!(want, day["count"].as_u64().unwrap());
    for seed in 0..8u64 {
        let copy = ok("daily_quiz.copy", json!({"puzzle": day, "seed": seed}));
        let mine = copy["questions"].as_array().unwrap();
        for d in ["easy", "medium", "hard"] {
            let n = mine.iter().filter(|q| q["difficulty"] == d).count() as u64;
            assert!(n <= mix[d].as_u64().unwrap() + 1, "{d}: {n}");
        }
    }
    assert!(fails(
        "daily_quiz.make",
        json!({"seed": 1, "settings": {"clock_mode": "never"}, "content": case["content"]})
    ));
    assert!(fails(
        "daily_quiz.make",
        json!({"seed": 1, "content": {"questions": [{"id": "x", "category": "c", "prompt": "p",
        "choices": ["a", "b"], "correct_index": 0, "difficulty": "easy"}]}})
    ));
}

#[test]
fn a_whole_game_clock_refuses_a_time_out_and_ends_the_game() {
    let case = fixture("daily_quiz_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["day"]["clock_mode"] == "total")
        .unwrap()
        .clone();
    let puzzle = case["puzzle"].clone();
    let state = ok("daily_quiz.start", json!({"puzzle": puzzle}));
    let go = |mv: Value, ms: i64| {
        moved(
            "daily_quiz.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    assert_eq!(
        go(json!({"choice": null}), 10_000).unwrap_err(),
        "invalid_move"
    );
    let limit = puzzle["time_s"].as_i64().unwrap() * 1000;
    let (_, said, finished, _) = go(json!({"choice": 0}), limit + 1_501).unwrap();
    assert_eq!((said["result"].clone(), finished), (json!("timeout"), true));
    let (_, said, finished, _) = go(json!({"choice": 0}), limit + 1_500).unwrap();
    assert_ne!(said["result"], "timeout");
    assert!(!finished || puzzle["questions"].as_array().unwrap().len() == 1);
}

#[test]
fn days_are_checked_against_the_bank_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("daily_quiz_play")["issues"].as_array().unwrap() {
        let got = ok(
            "daily_quiz.issues",
            json!({"puzzle": case["day"], "content": case["content"]}),
        );
        assert_eq!(got, case["issues"]);
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("questions_off") && seen.contains("questions_changed"),
        "{seen:?}"
    );
}
