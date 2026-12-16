//! Number Recall against La Promo's Python (`number_recall_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn number_recall_plays_match_python() {
    let (mut steps, mut quick) = (0, 0);
    for case in fixture("number_recall_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("number_recall", puzzle, case, &["points_per_card"], |_| {
            false
        });
        steps += n;
        let facts = ok(
            "number_recall.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["answers"], case["answers"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok(
                "number_recall.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        let timing = ok(
            "number_recall.timing",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(timing, case["timing"]);
        quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(
        quick >= 3,
        "plays that typed while the card showed: {quick}"
    );
    println!("number_recall: {steps} moves agree with Python ({quick} plays flagged)");
}

fn made(seed: u64, settings: Value, content: Value) -> Value {
    ok(
        "number_recall.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

#[test]
fn cards_have_a_number_of_their_digits_never_starting_with_0_and_a_look_by_digits() {
    for (seed, settings, content) in [
        (1u64, json!({}), json!(null)),
        (
            2,
            json!({"cards": [3, 12, 3, 12], "show_s_base": 0, "show_s_per_digit": 0}),
            json!(null),
        ),
        (
            3,
            json!({"cards": vec![4; 20], "show_s_base": 2.5, "show_s_per_digit": 0.65}),
            json!({"first": ["Zed"], "last": ["Quill", "Vane"], "roles": ["Baker"]}),
        ),
    ] {
        let puzzle = made(seed, settings.clone(), content.clone());
        assert_eq!(
            puzzle,
            made(seed, settings.clone(), content.clone()),
            "the same seed"
        );
        let cards = puzzle["cards"].as_array().unwrap();
        let wanted: Vec<u64> = settings["cards"]
            .as_array()
            .map_or(vec![5, 6, 6, 7, 7, 8, 8, 9], |c| {
                c.iter().map(|d| d.as_u64().unwrap()).collect()
            });
        assert_eq!(cards.len(), wanted.len());
        let (base, per) = (
            settings["show_s_base"].as_f64().unwrap_or(1.2),
            settings["show_s_per_digit"].as_f64().unwrap_or(0.45),
        );
        let mut names = vec![];
        for (card, digits) in cards.iter().zip(&wanted) {
            let number = card["number"].as_str().unwrap();
            assert_eq!(number.len() as u64, *digits);
            assert!(number.bytes().all(|b| b.is_ascii_digit()) && !number.starts_with('0'));
            assert_eq!(
                card["show_ms"],
                json!(((base + *digits as f64 * per) * 1000.0 + 0.5).floor() as i64),
                "{digits} digits"
            );
            if content["first"].is_null() {
                assert!(card["name"].as_str().unwrap().contains(' '));
            } else {
                assert!(card["name"].as_str().unwrap().starts_with("Zed "));
                assert_eq!(card["role"], json!("Baker"));
            }
            names.push(card["name"].as_str().unwrap().to_string());
        }
        if content["first"].is_null() {
            names.sort();
            names.dedup();
            assert_eq!(
                names.len(),
                cards.len(),
                "no name twice while the lists can make another"
            );
        }
    }
    assert_eq!(
        made(1, json!({}), json!(null))["cards"][0]["show_ms"],
        json!(3_450),
        "5 digits: 1.2 s and 0.45 s a digit"
    );
    for bad in [
        json!({"cards": []}),
        json!({"cards": [2]}),
        json!({"cards": [13]}),
        json!({"show_s_base": 11}),
        json!({"time_limit_s": 29}),
    ] {
        assert!(
            fails("number_recall.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

fn small() -> Value {
    json!({"cards": [{"name": "Maya Haddad", "role": "Bakery", "number": "5821", "show_ms": 2000},
                     {"name": "Omar Saad", "role": "Taxi", "number": "90417", "show_ms": 3000}],
           "time_limit_s": 60})
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "number_recall.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

#[test]
fn a_card_is_served_with_its_number_then_typed_back_and_the_answers_wait_is_off_the_clock() {
    let puzzle = small();
    let state = ok("number_recall.start", json!({"puzzle": puzzle}));
    assert_eq!(
        play(&puzzle, &state, json!({"card": 0, "typed": "5821"}), 1_000).unwrap_err(),
        "no_card"
    );
    let (shown, said, finished, pause) =
        play(&puzzle, &state, json!({"type": "next"}), 1_000).unwrap();
    assert_eq!(
        (
            said["card"]["number"].clone(),
            said["card"]["digits"].clone(),
            said["card"]["show_ms"].clone(),
            said["card"]["shown_ms"].clone(),
            finished,
            pause
        ),
        (
            json!("5821"),
            json!(4),
            json!(2_000),
            json!(1_000),
            false,
            0
        )
    );
    // the view of a card on screen has no number
    let view = ok(
        "number_recall.view",
        json!({"puzzle": puzzle, "state": shown}),
    );
    assert_eq!(
        (
            view["card"]["name"].clone(),
            view["card"].get("number").is_none(),
            view["cards"].clone()
        ),
        (json!("Maya Haddad"), true, json!([4, 5]))
    );
    assert_eq!(
        play(&puzzle, &shown, json!({"type": "next"}), 2_000).unwrap_err(),
        "card_on_screen"
    );
    assert_eq!(
        play(&puzzle, &shown, json!({"card": 1, "typed": "5821"}), 6_000).unwrap_err(),
        "wrong_card"
    );
    for bad in [
        json!("58210"),
        json!("58a1"),
        json!(5821),
        json!(null),
        json!("٥٨٢١"),
    ] {
        assert_eq!(
            play(&puzzle, &shown, json!({"card": 0, "typed": bad}), 6_000).unwrap_err(),
            "invalid_answer",
            "{bad}"
        );
    }
    // digits right in their place; fewer are fine, the rest count wrong
    for (typed, right) in [
        ("5821", 4),
        ("5921", 3),
        ("582", 3),
        ("", 0),
        ("1285", 0),
        ("0821", 3),
    ] {
        let (_, said, ..) =
            play(&puzzle, &shown, json!({"card": 0, "typed": typed}), 6_000).unwrap();
        assert_eq!(
            (
                said["right"].clone(),
                said["number"].clone(),
                said["digits"].clone()
            ),
            (json!(right), json!("5821"), json!(4)),
            "{typed}"
        );
    }
    let (typed, said, finished, pause) =
        play(&puzzle, &shown, json!({"card": 0, "typed": "5821"}), 6_000).unwrap();
    assert_eq!(
        (said["end"].clone(), finished, pause),
        (json!(null), false, 0)
    );
    // the answer shows off the clock until `next`, up to 10 s
    for (ms, pause) in [
        (6_000, 0),
        (9_000, 3_000),
        (16_000, 10_000),
        (50_000, 10_000),
    ] {
        let (second, said, _, got) = play(&puzzle, &typed, json!({"type": "next"}), ms).unwrap();
        assert_eq!(
            (
                got,
                said["card"]["shown_ms"].clone(),
                said["card"]["number"].clone()
            ),
            (pause, json!(ms - pause), json!("90417"))
        );
        let (done, said, finished, _) = play(
            &puzzle,
            &second,
            json!({"card": 1, "typed": "90417"}),
            ms + 4_000,
        )
        .unwrap();
        assert_eq!((said["end"].clone(), finished), (json!("done"), true));
        let facts = ok(
            "number_recall.result",
            json!({"puzzle": puzzle, "state": done}),
        );
        assert_eq!(
            (
                facts["whole"].clone(),
                facts["right_digits"].clone(),
                facts["typed"].clone()
            ),
            (json!(2), json!(9), json!(2))
        );
        assert_eq!(
            facts["answers"][1]["ms"],
            json!(4_000 + pause),
            "from its serving, which came off the clock after the pause"
        );
    }
    let reveal = ok(
        "number_recall.reveal",
        json!({"puzzle": puzzle, "state": typed}),
    );
    assert_eq!(
        reveal["cards"],
        json!([{"name": "Maya Haddad", "role": "Bakery", "number": "5821", "typed": "5821", "right": 4},
                                       {"name": "Omar Saad", "role": "Taxi", "number": "90417", "typed": null, "right": 0}])
    );
}

#[test]
fn the_clock_ends_the_game_at_a_card_its_grace_and_the_next() {
    let puzzle = small();
    let state = ok("number_recall.start", json!({"puzzle": puzzle}));
    let (shown, ..) = play(&puzzle, &state, json!({"type": "next"}), 0).unwrap();
    // an answer at or after the clock counts and is the last
    let (done, said, finished, _) =
        play(&puzzle, &shown, json!({"card": 0, "typed": "5821"}), 60_000).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    assert_eq!(
        play(&puzzle, &done, json!({"type": "next"}), 61_000).unwrap_err(),
        "game_finished"
    );
    let (before, ..) = play(&puzzle, &shown, json!({"card": 0, "typed": "5821"}), 59_999).unwrap();
    // `next` once the clock (less the answer's wait, 10 s at most) is over serves nothing
    let (_, said, finished, pause) =
        play(&puzzle, &before, json!({"type": "next"}), 69_999).unwrap();
    assert_eq!(
        (said.get("end").is_some(), finished, pause),
        (false, false, 10_000)
    );
    let (over, said, finished, pause) =
        play(&puzzle, &before, json!({"type": "next"}), 70_000).unwrap();
    assert_eq!(
        (said["end"].clone(), finished, pause, over["end"].clone()),
        (json!("time"), true, 10_000, json!("time"))
    );
}

#[test]
fn an_answer_before_the_cards_look_is_over_is_flagged() {
    let puzzle = small();
    let timing = |state: &Value| {
        ok(
            "number_recall.timing",
            json!({"puzzle": puzzle, "state": state}),
        )
    };
    let state = ok("number_recall.start", json!({"puzzle": puzzle}));
    assert_eq!(timing(&state), json!({"min_time_ms": 0, "fast_play": {}}));
    let (shown, ..) = play(&puzzle, &state, json!({"type": "next"}), 0).unwrap();
    // the first card shows 2,000 ms: typed at 1,999 ms, in its look
    let (s1, ..) = play(&puzzle, &shown, json!({"card": 0, "typed": "5821"}), 1_999).unwrap();
    assert_eq!(
        timing(&s1)["fast_play"],
        json!({"typed_while_shown": "1 card(s) answered before their look ended"})
    );
    let (s2, ..) = play(&puzzle, &shown, json!({"card": 0, "typed": "5821"}), 2_000).unwrap();
    assert_eq!(
        timing(&s2)["fast_play"],
        json!({}),
        "its look is over at 2,000 ms"
    );
    for call in [
        "number_recall.hints",
        "number_recall.waits",
        "number_recall.copy",
        "number_recall.issues",
    ] {
        assert!(
            fails(
                call,
                json!({"puzzle": puzzle, "state": state, "seed": 1, "elapsed_ms": 0})
            ),
            "{call}"
        );
    }
}
