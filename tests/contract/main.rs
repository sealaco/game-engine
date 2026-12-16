//! The contract's calls (CONTRACT.md) on the games that offer them: fixtures recorded from La
//! Promo's Python by tests/make_fixtures.py replayed through the JSON call, and each game's own
//! checks (the same seed makes the same puzzle; what a game promises of its puzzles holds).

mod anagram_rush;
mod bac_sprint;
mod bridges;
mod chimp_test;
mod color_clash;
mod equation;
mod flip_arrows;
mod go_no_go;
mod honeycomb;
mod in_order;
mod keep_track;
mod letter_cross;
mod liftoff;
mod link_chain;
mod lone_tile;
mod math_sprint;
mod missing_piece;
mod n_back;
mod nerdle;
mod number_chain;
mod number_recall;
mod odd_one_out;
mod one_to_25;
mod signal;
mod trace;
mod triples;
mod waffle;
mod what_comes_next;
mod word_search;

use game_engine::call;
use serde_json::{Value, json};

/// A call that works: its `ok`.
pub fn ok(name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

/// A call the engine turns down as malformed.
pub fn fails(name: &str, args: Value) -> bool {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    answer.get("error").is_some_and(Value::is_string)
}

/// A move: `Ok((state, answer, finished, pause_ms))`, or the refusal's code.
pub fn moved(name: &str, args: Value) -> Result<(Value, Value, bool, i64), String> {
    let got = ok(name, args);
    if let Some(error) = got.get("error") {
        return Err(error["code"].as_str().unwrap().to_string());
    }
    Ok((
        got["state"].clone(),
        got["answer"].clone(),
        got["finished"].as_bool().unwrap(),
        got["pause_ms"].as_i64().unwrap(),
    ))
}

/// A list of texts.
pub fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `value` without the keys in `drop`.
pub fn without(value: &Value, drop: &[&str]) -> Value {
    let mut out = value.clone();
    for key in drop {
        out.as_object_mut().unwrap().remove(*key);
    }
    out
}

/// A recorded play of a step game (`_drive` in tests/make_fixtures.py) replayed through the
/// engine: the first view, then every move at its clock must be refused with the same code or
/// accepted with the same answer, finish flag and pause, and leave the same view (La Promo's,
/// less `drop_view` keys the engine leaves out or the test doesn't compare). `stop_before` ends the
/// replay at a step the engine can't follow. A step that records `waits` or `hints_now` (what the
/// game says of its wait on screen or its hints at that clock) is checked against `<game>.waits` and
/// `<game>.hints` before its move. Returns the engine's last state and the steps compared.
pub fn replay(
    game: &str,
    puzzle: &Value,
    case: &Value,
    drop_view: &[&str],
    stop_before: impl Fn(&Value) -> bool,
) -> (Value, usize) {
    let mut state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
    let view = |state: &Value| {
        let seen = ok(
            &format!("{game}.view"),
            json!({"puzzle": puzzle, "state": state}),
        );
        without(&seen, drop_view)
    };
    assert_eq!(
        view(&state),
        without(&case["view"], drop_view),
        "{game}: the first view"
    );
    let mut compared = 0;
    for (n, rec) in case["steps"].as_array().unwrap().iter().enumerate() {
        if stop_before(rec) {
            break;
        }
        compared += 1;
        if let Some(waits) = rec.get("waits") {
            // a game whose waits on screen come off the clock: how much of the round's had gone by
            let got = ok(
                &format!("{game}.waits"),
                json!({"puzzle": puzzle, "state": state, "elapsed_ms": rec["ms"]}),
            );
            assert_eq!(got["waiting_ms"], *waits, "{game}: step {n} waits");
        }
        if let Some(now) = rec.get("hints_now") {
            // which hints can be taken now and why not (La Promo's `hints.kinds`)
            let got = ok(
                &format!("{game}.hints"),
                json!({"puzzle": puzzle, "state": state, "elapsed_ms": rec["ms"], "max": now["max"]}),
            );
            let listed: Vec<Value> = got["hints"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| json!({"key": h["key"], "state": h["state"], "why": h["why"]}))
                .collect();
            assert_eq!(json!(listed), now["kinds"], "{game}: step {n} hints now");
        }
        if let Some(key) = rec.get("hint") {
            // a hint: refused where La Promo's rules lock it, else the same hint, recorded
            let mut args =
                json!({"puzzle": puzzle, "state": state, "key": key, "elapsed_ms": rec["ms"]});
            for (field, value) in rec["request"].as_object().into_iter().flatten() {
                args[field] = value.clone();
            }
            let got = ok(&format!("{game}.hint"), args);
            if rec.get("error").is_some() {
                assert!(
                    got.get("error").is_some(),
                    "{game}: step {n} gave a hint La Promo refused"
                );
                continue;
            }
            assert_eq!(got["hint"], rec["given"], "{game}: step {n} hint");
            state = got["state"].clone();
            assert_eq!(
                view(&state),
                without(&rec["view"], drop_view),
                "{game}: step {n} view"
            );
            continue;
        }
        let mut args =
            json!({"puzzle": puzzle, "state": state, "move": rec["move"], "elapsed_ms": rec["ms"]});
        if let Some(ask) = rec.get("ask") {
            // a game with a judge: the question it asks before the move, and its verdict with it
            let asked = ok(&format!("{game}.ask"), args.clone());
            assert_eq!(asked, *ask, "{game}: step {n} question for the judge");
            args["verdict"] = rec["verdict"].clone();
        }
        let got = ok(&format!("{game}.move"), args);
        if let Some(code) = rec.get("error") {
            assert_eq!(got["error"]["code"], *code, "{game}: step {n} {rec}");
            continue;
        }
        assert!(
            got.get("error").is_none(),
            "{game}: step {n} refused: {got}; wanted {rec}"
        );
        assert_eq!(
            got["answer"], rec["response"],
            "{game}: step {n} answer to {}",
            rec["move"]
        );
        assert_eq!(
            got["finished"], rec["finished"],
            "{game}: step {n} finished"
        );
        assert_eq!(got["pause_ms"], rec["pause"], "{game}: step {n} pause");
        state = got["state"].clone();
        assert_eq!(
            view(&state),
            without(&rec["view"], drop_view),
            "{game}: step {n} view"
        );
    }
    (state, compared)
}
