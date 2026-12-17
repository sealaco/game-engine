//! In Order against La Promo's Python (`in_order.json`) and on its own.

use super::{check_copy, fails, fixture, moved, ok, replay, with};
use serde_json::{Value, json};

fn keys(round: &Value) -> Vec<f64> {
    round["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["key"].as_f64().unwrap())
        .collect()
}

#[test]
fn in_order_picks_the_items_with_the_widest_gaps_like_python() {
    let fixture = fixture("in_order");
    for case in fixture["spreads"].as_array().unwrap() {
        let set = &case["set"];
        let n = case["items"].as_u64().unwrap();
        let puzzle = ok(
            "in_order.make",
            json!({"seed": 7, "settings": {"rounds": 1, "items": n}, "content": {"sets": [set]}}),
        );
        let round = &puzzle["rounds"][0];
        let got = keys(round);
        let mut sorted = got.clone();
        sorted.sort_by(f64::total_cmp);
        let gap = sorted
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(f64::INFINITY, f64::min);
        assert_eq!(
            (gap, sorted[sorted.len() - 1] - sorted[0]),
            (
                case["gap"].as_f64().unwrap(),
                case["span"].as_f64().unwrap()
            ),
            "{set}"
        );
        // the right order: the set's way (highest first when it is descending)
        let ascending = got.windows(2).all(|w| w[0] < w[1]);
        assert_eq!(ascending, set["descending"] == false);
        assert_eq!(got.len() as u64, n);
        let order: Vec<u64> = round["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_u64().unwrap())
            .collect();
        assert_ne!(
            order,
            (0..n).collect::<Vec<_>>(),
            "never shown already in order"
        );
        assert!(round["hint_slot"].as_u64().unwrap() < n);
        let again = ok(
            "in_order.make",
            json!({"seed": 7, "settings": {"rounds": 1, "items": n}, "content": {"sets": [set]}}),
        );
        assert_eq!(puzzle, again);
    }
}

#[test]
fn in_order_plays_match_python() {
    let fixture = fixture("in_order");
    let (mut steps, mut kinds, mut locks) = (0, 0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("in_order", puzzle, case, &[], |_| false);
        steps += n;
        // `replay` checked `hints` at every step against La Promo's `hints.kinds` (the round's hint
        // used, taken, none left, between rounds, the round's time up)
        for rec in case["steps"].as_array().unwrap() {
            kinds += 1;
            locks += usize::from(!rec["hints_now"]["lock"].is_null());
        }
        let facts = ok("in_order.result", json!({"puzzle": puzzle, "state": state}));
        let answers: Vec<Value> = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| json!({"index": a["index"], "result": a["result"], "right": a["right"], "ms": a["ms"]}))
            .collect();
        assert_eq!(facts["answers"], json!(answers));
        let right: u64 = answers.iter().map(|a| a["right"].as_u64().unwrap()).sum();
        assert_eq!(facts["right"], right);
        assert_eq!(
            ok("in_order.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
    }
    assert!(locks > 20, "steps taken while hints are locked: {locks}");
    println!(
        "in_order: {} spreads and {steps} moves agree with Python (the hints' state at {kinds}, {locks} of them locked)",
        fixture["spreads"].as_array().unwrap().len()
    );
}

#[test]
fn in_order_checks_the_day_against_the_bank_like_python() {
    let (mut cases, mut flagged) = (0, 0);
    for play in fixture("in_order")["plays"].as_array().unwrap() {
        let puzzle = &play["puzzle"];
        for case in play["issues"].as_array().unwrap() {
            let day = with(puzzle, "relaxed", case["relaxed"].clone());
            let got = ok(
                "in_order.issues",
                json!({"puzzle": day, "content": {"sets": case["bank"]}}),
            );
            assert_eq!(got, case["issues"], "{}", case["what"]);
            // without a bank only what the build gave up is told
            let alone = ok("in_order.issues", json!({"puzzle": day}));
            let relaxed: Vec<Value> = case["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["level"] == "warn")
                .cloned()
                .collect();
            assert_eq!(alone, json!(relaxed));
            cases += 1;
            flagged += got.as_array().unwrap().len();
        }
    }
    assert!(
        cases > 100 && flagged > 100,
        "{cases} days, {flagged} issues"
    );
    println!("in_order: {cases} days against the bank agree with Python ({flagged} issues)");
}

#[test]
fn a_player_has_their_own_in_order_copy_that_plays_like_the_day() {
    for play in fixture("in_order")["plays"].as_array().unwrap() {
        let puzzle = &play["puzzle"];
        // (a number may come back as 928.0 for 928: the items are compared by what they say)
        check_copy("in_order", puzzle, "rounds", "set_id", |r| {
            let said: Vec<Value> = r["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| json!([i["label"], i["shown"], i["key"].as_f64()]))
                .collect();
            json!([said, r["hint_slot"], r["prompt"]])
        });
        for seed in 0..4u64 {
            let copy = ok("in_order.copy", json!({"puzzle": puzzle, "seed": seed}));
            for rnd in copy["rounds"].as_array().unwrap() {
                let n = rnd["items"].as_array().unwrap().len();
                let order: Vec<u64> = rnd["order"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| k.as_u64().unwrap())
                    .collect();
                let mut sorted = order.clone();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..n as u64).collect::<Vec<_>>(), "the items");
                assert_ne!(order, sorted, "never shown already in order");
            }
            // the copy plays like the day: the right arrangement of its first round is right
            let state = ok("in_order.start", json!({"puzzle": copy}));
            let first = &copy["rounds"][0];
            let right: Vec<usize> = (0..first["order"].as_array().unwrap().len())
                .map(|slot| {
                    first["order"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .position(|k| k == &json!(slot))
                        .unwrap()
                })
                .collect();
            let (_, answer, _, _) = moved(
                "in_order.move",
                json!({"puzzle": copy, "state": state, "move": {"order": right}, "elapsed_ms": 1000}),
            )
            .unwrap();
            assert_eq!(answer["result"], "right");
        }
    }
    assert!(
        fails(
            "in_order.copy",
            json!({"puzzle": fixture("in_order")["plays"][0]["puzzle"]})
        ),
        "a copy needs its seed"
    );
}

fn sets(count: usize, items: usize) -> Value {
    let sets: Vec<Value> = (0..count)
        .map(|s| {
            let items: Vec<Value> = (0..items)
                .map(|i| json!({"label": format!("Thing {s}.{i}"), "shown": format!("{}", i * 10), "key": i * 10 + s}))
                .collect();
            json!({"id": format!("s{s}"), "prompt": "Smallest to biggest", "category": "maths", "difficulty": "easy", "items": items})
        })
        .collect();
    json!({"sets": sets})
}

#[test]
fn in_order_is_won_by_placing_every_item_and_asking_for_the_next_round() {
    let puzzle = ok(
        "in_order.make",
        json!({"seed": 3, "settings": {"rounds": 3, "items": 5, "clock_s": 30}, "content": sets(4, 8)}),
    );
    assert_eq!(puzzle["rounds"].as_array().unwrap().len(), 3);
    let mut state = ok("in_order.start", json!({"puzzle": puzzle}));
    let mut clock = 0;
    for (r, round) in puzzle["rounds"].as_array().unwrap().iter().enumerate() {
        let n = 5;
        let right: Vec<u64> = (0..n)
            .map(|slot| {
                round["order"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|k| k == &json!(slot))
                    .unwrap() as u64
            })
            .collect();
        clock += 4_000;
        // a hint fills one slot; moving that item elsewhere is refused
        let hint = ok(
            "in_order.hint",
            json!({"puzzle": puzzle, "state": state, "key": "place_one"}),
        );
        assert_eq!(hint["hint"]["round"], r);
        state = hint["state"].clone();
        let view = ok("in_order.view", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(view["round"]["locked"]["slot"], hint["hint"]["slot"]);
        let nothing = ok(
            "in_order.hint",
            json!({"puzzle": puzzle, "state": state, "key": "nothing"}),
        );
        assert_eq!(nothing["error"]["code"], "no_hint");
        let again = ok(
            "in_order.hint",
            json!({"puzzle": puzzle, "state": state, "key": "place_one"}),
        );
        assert_eq!(again["error"]["code"], "no_hint", "a hint a round");
        let mut swapped = right.clone();
        swapped.swap(0, 1);
        let turned = moved(
            "in_order.move",
            json!({"puzzle": puzzle, "state": state, "move": {"order": swapped}, "elapsed_ms": clock}),
        );
        let slot = hint["hint"]["slot"].as_u64().unwrap();
        assert_eq!(
            turned.is_err(),
            slot < 2,
            "swapping slots 0 and 1 moves the hinted item only if it is in them"
        );
        let (next, answer, finished, pause) = moved("in_order.move", json!({"puzzle": puzzle, "state": state, "move": {"order": right}, "elapsed_ms": clock})).unwrap();
        assert_eq!(
            (answer["result"].clone(), answer["right"].clone(), pause),
            (json!("right"), json!(5), 0)
        );
        assert_eq!(finished, r == 2);
        state = next;
        if !finished {
            assert_eq!(moved("in_order.move", json!({"puzzle": puzzle, "state": state, "move": {"order": right}, "elapsed_ms": clock})).unwrap_err(), "invalid_move");
            clock += 2_000;
            let (next, answer, _, pause) = moved("in_order.move", json!({"puzzle": puzzle, "state": state, "move": {"type": "next"}, "elapsed_ms": clock})).unwrap();
            assert_eq!(pause, 2_000);
            assert_eq!(answer["round"]["index"], r + 1);
            state = next;
            clock -= pause; // the wait comes off the clock
        }
    }
    let facts = ok("in_order.result", json!({"puzzle": puzzle, "state": state}));
    assert_eq!((&facts["right"], &facts["items"]), (&json!(15), &json!(15)));
    assert!(
        fails(
            "in_order.make",
            json!({"seed": 3, "settings": {"rounds": 3}, "content": sets(2, 8)})
        ),
        "too few sets"
    );
    assert!(
        fails(
            "in_order.make",
            json!({"seed": 3, "settings": {"items": 6}, "content": sets(2, 5)})
        ),
        "too few items"
    );
    assert!(fails("in_order.make", json!({"seed": 3})), "no content");
}
