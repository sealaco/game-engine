//! Ninja Chop (src/ninja_chop.rs): the computer slashes every fruit and never a bomb, and its log
//! replays the same; a game with no input ends on three fruits dropped; a stroke slices what its
//! segments cross, a bomb ends it, several fruits in one stroke give a bonus; fruit flies in an arc;
//! and a phone's frame-by-frame play and the server's replay of its log end in the same state.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// A bomb's look.
const BOMB: i64 = 5;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok(
        "ninja_chop.make",
        json!({"seed": seed, "settings": settings}),
    )
}

/// A point of a stroke: `x + y * 10_000` in units, the first of a stroke negative.
fn point(x: i64, y: i64, start: bool) -> i64 {
    let at = x + y * 10_000;
    if start { -at - 1 } else { at }
}

/// The game at the clock `t` (ms), after the input `value` if there is one: its state and whether it is over.
fn step(puzzle: &Value, state: &Value, value: Option<i64>, t: i64) -> (Value, bool) {
    let out = ok(
        "ninja_chop.move",
        json!({"puzzle": puzzle, "state": state, "move": value, "elapsed_ms": t}),
    );
    (out["state"].clone(), out["finished"] == true)
}

/// A state's fruits and bombs in the air.
fn flying(state: &Value) -> Vec<Value> {
    state["game"]["fruits"].as_array().unwrap().clone()
}

/// The whole fruits (or bombs) well inside the field: `(id, x, y)` in units.
fn whole(state: &Value, bombs: bool) -> Vec<(i64, i64, i64)> {
    flying(state)
        .iter()
        .filter(|f| f["cut"] == 0 && (f["kind"] == BOMB) == bombs)
        .map(|f| {
            let at = |key: &str| f[key].as_i64().unwrap() / 1_000;
            (f["id"].as_i64().unwrap(), at("x"), at("y"))
        })
        .filter(|&(_, x, y)| (60..=940).contains(&x) && (150..=1_450).contains(&y))
        .collect()
}

/// A play of `inputs` (`(clock ms, value)`), the phone stopping at `end_ms`: its facts.
fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("ninja_chop.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

#[test]
fn the_computer_slashes_every_fruit_and_its_log_replays_the_same() {
    for seed in 1..=4 {
        let puzzle = make(seed, json!({}));
        let solved = ok("ninja_chop.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let checked = ok("ninja_chop.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(checked["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "{r}");
        assert!(r["fruits"].as_i64().unwrap() >= 90, "{r}");
        assert_eq!(r["misses"], 0, "{r}");
        // two inputs a slash, well within La Promo's 1,500
        assert!(taps.len() <= 1_500, "{} inputs", taps.len());
        assert!(
            (taps.len() as i64) <= 2 * r["fruits"].as_i64().unwrap() + 2,
            "{r}"
        );
    }
}

#[test]
fn the_computer_never_slices_a_bomb_even_among_many() {
    for seed in 1..=4 {
        let puzzle = make(seed, json!({"bomb": 30}));
        let solved = ok("ninja_chop.solve", json!({"puzzle": puzzle}));
        let r = &solved["result"];
        assert_ne!(r["ended"], "bomb", "seed {seed}: {r}");
        assert!(r["fruits"].as_i64().unwrap() >= 30, "seed {seed}: {r}");
    }
}

#[test]
fn a_game_with_no_input_ends_on_three_fruits_dropped() {
    let r = played(&make(1, json!({})), &[], 60_000);
    assert_eq!(r["ended"], "dropped");
    assert_eq!(r["fruits"], 0);
    // two fruits may fall in the same tick
    assert!((3..=4).contains(&r["misses"].as_i64().unwrap()), "{r}");
    assert!(r["ms"].as_i64().unwrap() < 12_000, "{r}");
    // the number of misses is a setting
    let r = played(&make(1, json!({"misses": 1})), &[], 60_000);
    assert_eq!(r["ended"], "dropped");
    assert!(r["misses"].as_i64().unwrap() >= 1, "{r}");
    // settings are held to what plays
    let wild = make(1, json!({"misses": 0, "most": 99, "bomb": 500}));
    assert_eq!(
        (
            wild["misses"].as_i64(),
            wild["most"].as_i64(),
            wild["bomb"].as_i64()
        ),
        (Some(1), Some(6), Some(100))
    );
}

#[test]
fn a_fruit_goes_up_in_an_arc_and_falls_back_below_the_field() {
    let puzzle = make(4, json!({"misses": 9}));
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let (mut t, mut highest, mut seen) = (1_000, i64::MAX, false);
    while t < 9_000 {
        t += 10;
        state = step(&puzzle, &state, None, t).0;
        match flying(&state).into_iter().find(|f| f["id"] == 0) {
            Some(f) => {
                seen = true;
                highest = highest.min(f["y"].as_i64().unwrap());
                let x = f["x"].as_i64().unwrap();
                assert!(x > 0 && x < 1_000_000, "{f}");
            }
            None if seen => break,
            None => {}
        }
    }
    assert!(seen && t < 9_000, "the first fruit never came down: {t} ms");
    // it rose 1,000 to 1,400 units above the field's bottom edge (1,600 units, and its radius 75 more)
    assert!((275_000..=700_000).contains(&highest), "{highest}");
}

#[test]
fn a_stroke_slices_what_its_segments_cross_and_a_tap_in_place_slices_nothing() {
    // one fruit to a toss, so the first one up in the field is alone
    let puzzle = make(2, json!({"bomb": 0, "misses": 9, "most": 1}));
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let mut t = 1_000;
    // on to the first moment a fruit is up in the field
    let (x, y) = loop {
        t += 50;
        state = step(&puzzle, &state, None, t).0;
        if let Some(&(_, x, y)) = whole(&state, false).first() {
            break (x, y);
        }
        assert!(t < 5_000, "no fruit came up");
    };
    // a stroke's first point alone is no slice
    let (touched, _) = step(&puzzle, &state, Some(point(x, y, true)), t);
    assert_eq!(touched["game"]["sliced"], 0);
    // neither of its points is on the fruit, but the segment between them is
    let (left, right) = ((x - 100).max(0), (x + 100).min(999));
    let (a, b) = (point(left, y, true), point(right, y, false));
    let (started, _) = step(&puzzle, &state, Some(a), t);
    let (across, over) = step(&puzzle, &started, Some(b), t);
    assert!(!over);
    assert_eq!(
        (
            across["game"]["sliced"].as_i64(),
            across["game"]["bonus"].as_i64()
        ),
        (Some(1), Some(0))
    );
    assert!(
        flying(&across).iter().any(|f| f["cut"] == t - 1_000),
        "the cut fruit flies on"
    );
    // the log of it replays to the same
    let r = played(&puzzle, &[(t, a), (t, b)], t + 100);
    assert_eq!(
        (
            r["fruits"].as_i64(),
            r["bonus"].as_i64(),
            r["misses"].as_i64()
        ),
        (Some(1), Some(0), Some(0))
    );
    // a point with no stroke begun has no segment to slice along
    let (lone, _) = step(&puzzle, &state, Some(point(right, y, false)), t);
    assert_eq!(lone["game"]["sliced"], 0);
}

#[test]
fn a_cut_fruit_keeps_the_blades_line_for_its_pieces() {
    let puzzle = make(2, json!({"bomb": 0, "misses": 9, "most": 1}));
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let mut t = 1_000;
    let (x, y) = loop {
        t += 50;
        state = step(&puzzle, &state, None, t).0;
        if let Some(&(_, x, y)) = whole(&state, false).first() {
            break (x, y);
        }
        assert!(t < 5_000, "no fruit came up");
    };
    // left to right through its middle, then 40 units lower: the line's way, and where it passed
    // from the middle along the way turned a quarter (down the field, here)
    for (below, passed) in [(0, 0), (40, 40)] {
        let (left, right) = ((x - 100).max(0), (x + 100).min(999));
        let (started, _) = step(&puzzle, &state, Some(point(left, y + below, true)), t);
        let (across, _) = step(&puzzle, &started, Some(point(right, y + below, false)), t);
        let cut = flying(&across)
            .into_iter()
            .find(|f| f["cut"] != 0)
            .expect("a cut fruit");
        let blade: Vec<i64> = cut["blade"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!((blade[0], blade[1]), (right - left, 0), "{blade:?}");
        assert!((blade[2] - passed).abs() <= 2, "{below}: {blade:?}");
    }
}

#[test]
fn slicing_a_bomb_ends_the_game() {
    let puzzle = make(3, json!({"bomb": 100, "misses": 9}));
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let mut t = 5_500;
    state = step(&puzzle, &state, None, t).0;
    // bombs come after 5 s; on to the first one up in the field
    let (x, y) = loop {
        t += 50;
        state = step(&puzzle, &state, None, t).0;
        if let Some(&(_, x, y)) = whole(&state, true).first() {
            break (x, y);
        }
        assert!(t < 15_000, "no bomb came up");
    };
    let (started, over) = step(&puzzle, &state, Some(point((x - 100).max(0), y, true)), t);
    assert!(!over);
    let (after, over) = step(
        &puzzle,
        &started,
        Some(point((x + 100).min(999), y, false)),
        t,
    );
    assert!(over);
    assert_eq!(after["ended"], "bomb");
    let r = played(
        &puzzle,
        &[
            (t, point((x - 100).max(0), y, true)),
            (t, point((x + 100).min(999), y, false)),
        ],
        t + 100,
    );
    assert_eq!(r["ended"], "bomb");
}

#[test]
fn several_fruits_in_one_stroke_give_a_bonus() {
    // a toss every half second, no bombs: three fruits are up together early
    let puzzle = make(
        6,
        json!({"bomb": 0, "misses": 9, "gap_ms": 500, "min_gap_ms": 500}),
    );
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let mut t = 1_000;
    let up = loop {
        t += 20;
        state = step(&puzzle, &state, None, t).0;
        let up = whole(&state, false);
        if up.len() >= 3 {
            break up;
        }
        assert!(t < 6_000, "never three fruits up together");
    };
    // one stroke through the centres of all of them, one point each
    let mut log = Vec::new();
    for (i, &(_, x, y)) in up.iter().enumerate() {
        let value = point(x, y, i == 0);
        log.push((t, value));
        state = step(&puzzle, &state, Some(value), t).0;
    }
    let cut = flying(&state).iter().filter(|f| f["cut"] != 0).count() as i64;
    assert!(cut >= 3, "{cut} cut");
    // each fruit sliced, and as many again for the bonus
    assert_eq!(state["game"]["sliced"], cut);
    assert_eq!(state["game"]["bonus"], cut);
    let r = played(&puzzle, &log, t + 100);
    assert_eq!(
        (r["fruits"].as_i64(), r["bonus"].as_i64()),
        (Some(cut), Some(cut))
    );
}

#[test]
fn a_phones_frames_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("ninja_chop.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    let mut state = ok("ninja_chop.start", json!({"puzzle": puzzle}));
    let (mut next, mut t) = (0, 0);
    loop {
        t += 16;
        // the inputs made since the last frame, each at its own clock
        while next < taps.len() && taps[next]["t_ms"].as_i64().unwrap() <= t {
            let moved = ok(
                "ninja_chop.move",
                json!({"puzzle": puzzle, "state": state, "move": taps[next]["value"], "elapsed_ms": taps[next]["t_ms"]}),
            );
            state = moved["state"].clone();
            next += 1;
        }
        let frame = ok(
            "ninja_chop.move",
            json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
        );
        state = frame["state"].clone();
        if frame["finished"] == true {
            break;
        }
    }
    let checked = ok("ninja_chop.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked["state"], state);
    assert_eq!(checked["bad_log"], Value::Null);
    assert_eq!(
        checked["result"],
        ok(
            "ninja_chop.result",
            json!({"puzzle": puzzle, "state": state})
        )
    );
}
