//! Triples against La Promo's Python (`triples_play.json`) and on its own.

use super::{fixture, moved, ok, timing_matches};
use serde_json::{Value, json};

/// Cards `a`, `b`, `c` of a table of `nf` features make a triple.
fn is_triple(cards: [u64; 3], nf: u32) -> bool {
    (0..nf).all(|f| cards.iter().map(|c| c / 3u64.pow(f) % 3).sum::<u64>() % 3 == 0)
}

fn triples_on(table: &Value, nf: u32) -> usize {
    let t: Vec<u64> = table
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_u64().unwrap())
        .collect();
    let mut n = 0;
    for i in 0..t.len() {
        for j in i + 1..t.len() {
            for k in j + 1..t.len() {
                n += usize::from(is_triple([t[i], t[j], t[k]], nf));
            }
        }
    }
    n
}

#[test]
fn triples_plays_match_python() {
    let (mut steps, mut synced, mut quick) = (0, 0, 0);
    for case in fixture("triples_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let mut state = ok("triples.start", json!({"puzzle": puzzle}));
        let view = |state: &Value| ok("triples.view", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(view(&state), case["view"], "the first view");
        let mut last_reshuffles = 0;
        for (n, rec) in case["steps"].as_array().unwrap().iter().enumerate() {
            let args = json!({"puzzle": puzzle, "state": state, "move": rec["move"], "elapsed_ms": rec["ms"]});
            let got = ok("triples.move", args);
            steps += 1;
            if let Some(code) = rec.get("error") {
                assert_eq!(got["error"]["code"], *code, "step {n} {rec}");
                continue;
            }
            assert!(
                got.get("error").is_none(),
                "step {n} refused: {got}; wanted {rec}"
            );
            assert_eq!(
                (&got["finished"], &got["pause_ms"]),
                (&rec["finished"], &json!(0))
            );
            state = got["state"].clone();
            let reshuffled = rec["reshuffles"].as_u64().unwrap() > last_reshuffles;
            if reshuffled {
                // the deck came round again: its new order is each side's own, so what the
                // engine drew from it can't match. The rest of the answer must, then both sides
                // go on from La Promo's table and deck
                last_reshuffles = rec["reshuffles"].as_u64().unwrap();
                for key in ["result", "found", "wrong", "hints", "slots", "feature"] {
                    assert_eq!(
                        got["answer"].get(key),
                        rec["response"].get(key),
                        "step {n} {key}"
                    );
                }
                state["table"] = rec["table"].clone();
                state["deck"] = rec["deck"].clone();
                state["reshuffles"] = rec["reshuffles"].clone();
                synced += 1;
            } else {
                assert_eq!(
                    got["answer"], rec["response"],
                    "step {n} answer to {}",
                    rec["move"]
                );
                assert_eq!(state["deck"], rec["deck"], "step {n} deck");
                assert_eq!(state["table"], rec["table"], "step {n} table");
                assert_eq!(view(&state), rec["view"], "step {n} view");
            }
        }
        let facts = ok("triples.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(
            (
                &facts["found"],
                &facts["wrong"],
                &facts["hints"],
                &facts["at_ms"],
                &facts["end"]
            ),
            (
                &case["found"],
                &case["wrong"],
                &case["hints"],
                &case["at_ms"],
                &case["end"]
            )
        );
        assert_eq!(
            ok("triples.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        // three triples or more under 500 ms after the last are quicker than a person finds them
        quick += usize::from(timing_matches("triples", puzzle, &state, &case["timing"]));
    }
    assert!(quick >= 4, "quick play flagged: {quick}");
    println!(
        "triples: {steps} moves agree with Python ({synced} after a reshuffle, {quick} flagged as quick)"
    );
}

#[test]
fn triples_tables_always_hold_a_triple_and_the_deck_is_whole() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"features": 4, "table": 12})),
        (
            3,
            json!({"features": 3, "table": 15, "hint_button": false, "show_count": true}),
        ),
        (4, json!({"features": 4, "table": 9, "time_limit_s": 900})),
    ] {
        let made = || ok("triples.make", json!({"seed": seed, "settings": settings}));
        let puzzle = made();
        assert_eq!(puzzle, made());
        let nf = puzzle["features"].as_u64().unwrap() as u32;
        let mut deck: Vec<u64> = puzzle["deck"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap())
            .collect();
        deck.sort();
        assert_eq!(
            deck,
            (0..3u64.pow(nf)).collect::<Vec<_>>(),
            "every card once"
        );
        // play it out finding the first triple on the table, past a reshuffle or two
        let mut state = ok("triples.start", json!({"puzzle": puzzle}));
        let mut found = 0;
        for n in 0..60 {
            assert!(
                triples_on(&state["table"], nf) > 0,
                "a triple on the table at move {n}"
            );
            let table: Vec<u64> = state["table"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_u64().unwrap())
                .collect();
            let n = table.len();
            let slots = (0..n)
                .flat_map(|i| (i + 1..n).flat_map(move |j| (j + 1..n).map(move |k| [i, j, k])))
                .find(|s| is_triple(s.map(|i| table[i]), nf))
                .unwrap();
            let (next, answer, finished, _) = moved(
                "triples.move",
                json!({"puzzle": puzzle, "state": state, "move": {"type": "pick", "slots": slots}, "elapsed_ms": 1000 * n}),
            )
            .unwrap();
            assert_eq!(answer["result"], "found");
            assert!(!finished);
            let on: Vec<u64> = next["table"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_u64().unwrap())
                .collect();
            let mut each = on.clone();
            each.sort();
            each.dedup();
            assert_eq!(each.len(), on.len(), "no card twice on the table");
            state = next;
            found += 1;
        }
        assert!(
            state["reshuffles"].as_u64().unwrap() >= 1 || nf == 4,
            "27 cards run out in 60 finds"
        );
        assert_eq!(found, 60);
    }
}

#[test]
fn triples_refuses_bad_picks_and_hints_and_a_move_after_the_clock() {
    let puzzle = ok(
        "triples.make",
        json!({"seed": 5, "settings": {"time_limit_s": 30}}),
    );
    let state = ok("triples.start", json!({"puzzle": puzzle}));
    let call = |mv: Value, ms: i64| {
        moved(
            "triples.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    for bad in [
        json!({"type": "pick", "slots": [0, 0, 1]}),
        json!({"type": "pick", "slots": [0, 1]}),
        json!({"type": "pick", "slots": [0, 1, 99]}),
        json!({"type": "pick"}),
    ] {
        assert_eq!(call(bad.clone(), 0).unwrap_err(), "invalid_move", "{bad}");
    }
    assert_eq!(
        call(json!({"type": "deal"}), 0).unwrap_err(),
        "invalid_move"
    );
    // two hints, the third refused; each lights one more card of the first triple
    let (one, answer, ..) = moved(
        "triples.move",
        json!({"puzzle": puzzle, "state": state, "move": {"type": "hint"}}),
    )
    .unwrap();
    assert_eq!(answer["lit"].as_array().unwrap().len(), 1);
    let (two, answer, ..) = moved(
        "triples.move",
        json!({"puzzle": puzzle, "state": one, "move": {"type": "hint"}}),
    )
    .unwrap();
    assert_eq!(answer["lit"].as_array().unwrap().len(), 2);
    let third = moved(
        "triples.move",
        json!({"puzzle": puzzle, "state": two, "move": {"type": "hint"}}),
    );
    assert_eq!(third.unwrap_err(), "no_hint");
    // a move 1.5 s past the clock is the end of the game; just inside it still counts
    let (over, answer, finished, _) = call(json!({"type": "hint"}), 31_501).unwrap();
    assert_eq!(
        (answer["time_up"].clone(), finished, over["end"].clone()),
        (json!(true), true, json!("time"))
    );
    let (over, _, finished, _) = call(json!({"type": "hint"}), 30_000).unwrap();
    assert_eq!((finished, over["end"].clone()), (true, json!("time")));
    let (live, _, finished, _) = call(json!({"type": "hint"}), 29_999).unwrap();
    assert!(!finished && live["end"].is_null());
}
