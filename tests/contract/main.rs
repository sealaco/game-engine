//! The contract's calls (CONTRACT.md) on the games that offer them: fixtures recorded from La
//! Promo's Python by tests/make_fixtures.py replayed through the JSON call, and each game's own
//! checks (the same seed makes the same puzzle; what a game promises of its puzzles holds).

mod a_day_as;
mod anagram_rush;
mod arrow_escape;
mod bac_sprint;
mod ballpark;
mod beirut_traffic;
mod brick_jam;
mod bridges;
mod cage_maths;
mod chimp_test;
mod code_breaker;
mod color_clash;
mod crowns;
mod daily_quiz;
mod emoji_says;
mod equation;
mod flip_arrows;
mod globle;
mod go_no_go;
mod groups;
mod guess_major;
mod guess_place;
mod guess_the_year;
mod higher_lower;
mod honeycomb;
mod hooks;
mod in_order;
mod keep_track;
mod lebanon_guessr;
mod letter_cross;
mod liftoff;
mod light_toggle;
mod light_up;
mod link_chain;
mod lone_tile;
mod make_24;
mod math_sprint;
mod mini_golf;
mod mirrors;
mod missing_piece;
mod n_back;
mod nerdle;
mod number_chain;
mod number_recall;
mod odd_one_out;
mod one_to_25;
mod pin_it;
mod pipe_pairs;
mod pixel_art;
mod safe_sweep;
mod shape_fit;
mod signal;
mod sound_guess;
mod spot_difference;
mod sprint_2048;
mod sun_moon;
mod this_or_that;
mod trace;
mod trail;
mod triples;
mod tube_sort;
mod two_truths;
mod waffle;
mod waterworks;
mod what_comes_next;
mod word_of_the_day;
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
            // the try being played and the game's own lock, where the case records them
            for key in ["try", "lock"] {
                if let Some(want) = now.get(key) {
                    assert_eq!(got[key], *want, "{game}: step {n} hints {key}");
                }
            }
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
            assert_eq!(
                got["hint"], rec["given"],
                "{game}: step {n} hint: {got} for {rec}"
            );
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
            if let Some(kept) = got["error"].get("state") {
                state = kept.clone(); // a refusal that keeps a state (Make 24 counts a wrong answer)
            }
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

/// A game's puzzle as `make` gives it from a recorded case's `content` and `settings`.
pub fn made(game: &str, case: &Value) -> Value {
    ok(
        &format!("{game}.make"),
        json!({"seed": 7, "settings": case.get("settings").cloned().unwrap_or(json!({})),
               "content": case["content"]}),
    )
}

/// Every key of `part` is in `whole` with the same value (the puzzle `make` gives, against the
/// content and clocks La Promo's Python recorded with it).
pub fn assert_within(part: &Value, whole: &Value) {
    for (key, value) in part.as_object().unwrap() {
        assert_eq!(value, &whole[key], "{key}");
    }
}

/// `value` with `key` set.
pub fn with(value: &Value, key: &str, to: Value) -> Value {
    let mut out = value.clone();
    out[key] = to;
    out
}

/// Every play of `plays` replayed through `game` (the puzzle `puzzle_of` gives for a case): the
/// steps, the log of answers (`result`'s `log`) and the reveal against Python's. `each(case, puzzle,
/// state)` adds a game's own checks. Returns the steps compared.
pub fn replay_plays(
    game: &str,
    plays: &Value,
    puzzle_of: impl Fn(&Value) -> Value,
    drop_view: &[&str],
    mut each: impl FnMut(&Value, &Value, &Value),
) -> usize {
    let mut steps = 0;
    for case in plays.as_array().unwrap() {
        let puzzle = puzzle_of(case);
        let (state, n) = replay(game, &puzzle, case, drop_view, |_| false);
        steps += n;
        let args = json!({"puzzle": puzzle, "state": state});
        if let Some(log) = case.get("log") {
            let facts = ok(&format!("{game}.result"), args.clone());
            assert_eq!(facts["log"], *log, "{game}: the log of answers");
        }
        assert_eq!(
            ok(&format!("{game}.reveal"), args),
            case["reveal"],
            "{game}: the reveal"
        );
        each(case, &puzzle, &state);
    }
    steps
}

/// A game's `timing` for a puzzle and a finished state against Python's `{min_time_ms, fast_play}`;
/// whether it flagged quick play.
pub fn timing_matches(game: &str, puzzle: &Value, state: &Value, want: &Value) -> bool {
    let got = ok(
        &format!("{game}.timing"),
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(got, *want, "{game}: timing");
    !got["fast_play"].as_object().unwrap().is_empty()
}

/// A player's own copy of a day (`copy`): the same seed makes the same copy, its items are the
/// day's in another order (some seed moves them), what `pointed` reads of an item (its right
/// answer's text, the options a hint takes away) is the item's own, and the rest of the puzzle is
/// as it was. `id` names the key that tells the items apart.
pub fn check_copy(
    game: &str,
    puzzle: &Value,
    key: &str,
    id: &str,
    pointed: impl Fn(&Value) -> Value,
) {
    let items = puzzle[key].as_array().unwrap();
    let mut moved = false;
    for seed in 0..6u64 {
        let args = json!({"puzzle": puzzle, "seed": seed});
        let copy = ok(&format!("{game}.copy"), args.clone());
        assert_eq!(
            copy,
            ok(&format!("{game}.copy"), args),
            "{game}: the same seed"
        );
        let got = copy[key].as_array().unwrap();
        assert_eq!(got.len(), items.len(), "{game}: every item");
        for g in got {
            let item = items
                .iter()
                .find(|i| i[id] == g[id])
                .unwrap_or_else(|| panic!("{game}: an item of the day: {g}"));
            assert_eq!(
                pointed(g),
                pointed(item),
                "{game}: the right answer keeps its text"
            );
        }
        moved |= got != items;
        assert_within(&without(&copy, &[key]), puzzle);
    }
    assert!(moved, "{game}: some seed moves the items");
}

/// The codes of a list of issues.
pub fn codes(issues: &Value) -> Vec<String> {
    issues
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap().to_string())
        .collect()
}

/// A submit game's marked answers (`marked` rows: the `answers`, anything else the call takes beside
/// them such as `taps`, `since_ms` or `state`, and what Python read of them as `expect`): each
/// row's `check` must say the same of every key `expect` has. Returns the rows compared.
pub fn check_rows(game: &str, case: &Value) -> usize {
    let puzzle = &case["puzzle"];
    let rows = case["marked"].as_array().unwrap();
    for row in rows {
        let mut args = json!({"puzzle": puzzle, "answers": row["answers"]});
        for (key, value) in row.as_object().unwrap() {
            if key != "answers" && key != "expect" {
                args[key] = value.clone();
            }
        }
        let got = ok(&format!("{game}.check"), args);
        for (key, want) in row["expect"].as_object().unwrap() {
            assert_eq!(got[key], *want, "{game}: {key} of {row}");
        }
    }
    rows.len()
}

/// The view, the reveal, `timing` and `issues` of a puzzle at its start, against Python's (a key
/// the case doesn't record is not compared).
pub fn beyond(game: &str, case: &Value) {
    let puzzle = &case["puzzle"];
    let state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
    let args = json!({"puzzle": puzzle, "state": state});
    if let Some(view) = case.get("view") {
        assert_eq!(
            ok(&format!("{game}.view"), args.clone()),
            *view,
            "{game}: the view"
        );
    }
    if let Some(reveal) = case.get("reveal") {
        assert_eq!(
            ok(&format!("{game}.reveal"), args.clone()),
            *reveal,
            "{game}: the reveal"
        );
    }
    if let Some(timing) = case.get("timing") {
        assert_eq!(
            ok(&format!("{game}.timing"), args),
            *timing,
            "{game}: timing"
        );
    }
    if let Some(issues) = case.get("issues") {
        let got = ok(&format!("{game}.issues"), json!({"puzzle": puzzle}));
        assert_eq!(got, *issues, "{game}: issues");
    }
}

/// Hints asked in turn (`hint_runs`, recorded by `_hint_runs` in make_fixtures.py): before each,
/// `hints` must say what Python's `hints.kinds` does, and the hint must be the one Python gave
/// (or a refusal where Python refused). Returns the hints compared.
pub fn hint_runs(game: &str, puzzle: &Value, runs: &Value) -> usize {
    let mut state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
    let mut compared = 0;
    for (n, run) in runs.as_array().unwrap().iter().enumerate() {
        let now = &run["hints_now"];
        let got = ok(
            &format!("{game}.hints"),
            json!({"puzzle": puzzle, "state": state, "elapsed_ms": run["ms"], "max": now["max"]}),
        );
        let listed: Vec<Value> = got["hints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| json!({"key": h["key"], "state": h["state"], "why": h["why"]}))
            .collect();
        assert_eq!(json!(listed), now["kinds"], "{game}: run {n} hints now");
        let mut args =
            json!({"puzzle": puzzle, "state": state, "key": run["key"], "elapsed_ms": run["ms"]});
        for (field, value) in run["request"].as_object().into_iter().flatten() {
            args[field] = value.clone();
        }
        let asked = ok(&format!("{game}.hint"), args);
        if run.get("error").is_some() {
            assert!(
                asked.get("error").is_some(),
                "{game}: run {n} gave a hint La Promo refused: {asked}"
            );
            continue;
        }
        assert_eq!(asked["hint"], run["given"], "{game}: run {n} hint");
        state = asked["state"].clone();
        compared += 1;
    }
    compared
}
