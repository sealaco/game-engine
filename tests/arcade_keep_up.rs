//! Keep Up (src/keep_up.rs): the fall, the kick and where on the ball it lands, the walls, the weight the
//! ball gains and the computer's play. What every arcade game shares (the replay, the clock, the live
//! calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// The field's width (units) and the wall: the ball's radius.
const W: i64 = 1_000;
const R: i64 = 85;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("keep_up.make", json!({"seed": seed, "settings": settings}))
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// A puzzle to work out by hand: gravity stays 1,500 units a second squared (37 thousandths a tick
/// squared), the kicks drift nowhere of their own, and the ball starts in the middle, standing still
/// across.
fn plain() -> Value {
    let mut puzzle = make(1, json!({"gravity_up": 0, "drift": 0}));
    puzzle["x0"] = json!(500);
    puzzle["vx0"] = json!(0);
    puzzle
}

/// A tap at (`x`, `y`) units, as the input.
fn tap(x: i64, y: i64) -> i64 {
    x + y * 10_000
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("keep_up.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

fn state_at(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["state"]["game"].clone()
}

#[test]
fn the_ball_starts_somewhere_across_the_field_drifting_a_little() {
    let mut starts = Vec::new();
    for seed in 1..=20 {
        let p = make(seed, json!({}));
        assert_eq!((int(&p, "w"), int(&p, "h"), int(&p, "r")), (W, 1_600, R));
        let (x0, vx0) = (int(&p, "x0"), int(&p, "vx0"));
        assert!(
            (300..=700).contains(&x0) && vx0.abs() <= 150,
            "seed {seed}: {x0} {vx0}"
        );
        starts.push((x0, vx0));
    }
    starts.dedup();
    assert!(starts.len() > 10, "{starts:?}");
}

#[test]
fn a_ball_nobody_taps_falls_to_the_ground() {
    // from 300 units up at 37 a tick squared: the ball's bottom meets the ground at the 256th tick
    let r = played(&plain(), &[], 20_000);
    assert_eq!(
        (r["ended"].as_str(), int(&r, "ms"), int(&r, "kicks")),
        (Some("ground"), 1_280, 0)
    );
    for seed in 1..=5 {
        let r = played(&make(seed, json!({})), &[], 20_000);
        assert_eq!(r["ended"], "ground", "seed {seed}");
        assert!((1_100..1_500).contains(&int(&r, "ms")), "seed {seed}: {r}");
    }
}

#[test]
fn a_tap_on_the_falling_ball_kicks_it_up_at_the_kicks_speed() {
    // tapped on its middle at the play's 100th tick (the clock's 1,500 ms): the ball is 486.85 units down,
    // falling at 3.7 a tick, and goes up at 5.5 a tick; 200 ticks on, gravity has taken 7.4 back
    let state = state_at(&plain(), &[(1_500, tap(500, 486))], 2_500);
    assert_eq!(
        (
            int(&state, "x"),
            int(&state, "y"),
            int(&state, "vx"),
            int(&state, "vy")
        ),
        (500_000, 130_550, 0, 1_900)
    );
    assert_eq!((int(&state, "kicks"), int(&state, "g")), (1, 37));
}

#[test]
fn a_tap_on_its_left_side_sends_it_right_and_on_its_right_side_left() {
    let puzzle = plain();
    // 60 units off the middle, half the reach: 1 unit a tick (200 a second) the other way, 200 ticks on
    let left = state_at(&puzzle, &[(1_500, tap(440, 486))], 2_500);
    assert_eq!((int(&left, "x"), int(&left, "vx")), (700_000, 1_000));
    let right = state_at(&puzzle, &[(1_500, tap(560, 486))], 2_500);
    assert_eq!((int(&right, "x"), int(&right, "vx")), (300_000, -1_000));
}

#[test]
fn a_wall_bounces_it_back() {
    // 119 units off the middle, nearly the reach: 1.983 a tick right, to the right wall (915 units) at the
    // 210th tick, which turns it back; 40 ticks on it is 79.32 units in
    let state = state_at(&plain(), &[(1_500, tap(381, 486))], 2_750);
    assert_eq!((int(&state, "x"), int(&state, "vx")), (834_250, -1_983));
    assert_eq!(state["kicks"], 1);
}

#[test]
fn a_tap_out_of_reach_a_negative_number_or_on_a_rising_ball_kicks_nothing() {
    let puzzle = plain();
    // 121 units off the middle (the reach is 120), a negative number: the ball falls as if left alone
    for value in [tap(621, 486), tap(379, 486), tap(500, 700), -5] {
        let r = played(&puzzle, &[(1_500, value)], 20_000);
        assert_eq!(
            (r["ended"].as_str(), int(&r, "ms"), int(&r, "kicks")),
            (Some("ground"), 1_280, 0),
            "{value}"
        );
    }
    // a second tap a tick after the first finds the ball going up: the same as the first alone
    let twice = state_at(
        &puzzle,
        &[(1_500, tap(500, 486)), (1_505, tap(500, 486))],
        2_500,
    );
    let once = state_at(&puzzle, &[(1_500, tap(500, 486))], 2_500);
    assert_eq!(twice, once);
    assert_eq!(twice["kicks"], 1);
}

#[test]
fn each_kick_drifts_a_little_of_its_own_by_the_seed() {
    // on its middle the ball goes straight up with no drift; with it, sideways by at most 100 units a second
    // (0.5 a tick), a different way for each kick and each seed
    let mut drifts = Vec::new();
    for seed in 1..=10 {
        let mut puzzle = make(seed, json!({"gravity_up": 0}));
        puzzle["x0"] = json!(500);
        puzzle["vx0"] = json!(0);
        let state = state_at(&puzzle, &[(1_500, tap(500, 486))], 1_505);
        let vx = int(&state, "vx");
        assert!(vx.abs() <= 500, "seed {seed}: {vx}");
        drifts.push(vx);
    }
    drifts.dedup();
    assert!(drifts.len() > 3, "{drifts:?}");
}

/// Gravity (thousandths of a unit a tick squared) when the computer's play of `puzzle` is stopped at `end_ms`.
fn g_at(puzzle: &Value, end_ms: i64) -> i64 {
    let solved = ok("keep_up.solve", json!({"puzzle": puzzle}));
    let before: Vec<(i64, i64)> = solved["taps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (int(t, "t_ms"), int(t, "value")))
        .filter(|&(t, _)| t < end_ms)
        .collect();
    int(&state_at(puzzle, &before, end_ms), "g")
}

#[test]
fn the_ball_gets_heavier_as_the_play_goes_on_to_a_most() {
    // 1,500 units a second squared at the start, 60 more each second: 39, 82 and 126 thousandths a tick
    // squared at 1, 30 and 59 seconds of play
    let puzzle = make(1, json!({}));
    for (end_ms, g) in [(2_000, 39), (31_000, 82), (60_000, 126)] {
        assert_eq!(g_at(&puzzle, end_ms), g, "at {end_ms} ms");
    }
    // 1,000 and 500 more each second, held at 2,000 (50): reached at 2 s of play
    let capped = make(
        1,
        json!({"gravity": 1_000, "gravity_up": 500, "max_gravity": 2_000}),
    );
    assert_eq!(g_at(&capped, 2_000), 37);
    assert_eq!(g_at(&capped, 4_000), 50);
}

#[test]
fn the_computer_keeps_it_up_the_whole_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=8 {
        let puzzle = make(seed, json!({}));
        let solved = ok("keep_up.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("keep_up.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "kicks") >= 78, "seed {seed}: {r}");
        // every tap of its was a kick, none on a rising ball or off the ball
        assert_eq!(taps.len() as i64, int(r, "kicks"), "seed {seed}");
        // and it kept the ball in the field
        let state = &back["state"]["game"];
        assert!(
            (R * 1_000..=(W - R) * 1_000).contains(&int(state, "x")),
            "seed {seed}: {state}"
        );
    }
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("keep_up.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    // a frame every 16 or 17 ms: each input of the play goes in at the first frame after its time
    let mut state = ok("keep_up.start", json!({"puzzle": puzzle}));
    let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
    loop {
        t += 16 + t / 16 % 2;
        let mv = taps
            .get(next)
            .filter(|tap| int(tap, "t_ms") <= t)
            .map(|tap| int(tap, "value"));
        next += usize::from(mv.is_some());
        let out = ok(
            "keep_up.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
        );
        state = out["state"].clone();
        if let Some(value) = mv {
            log.push(json!({"t_ms": t, "cell": 0, "value": value}));
        }
        if out["finished"] == true {
            break;
        }
    }
    let back = ok("keep_up.check", json!({"puzzle": puzzle, "taps": log}));
    assert_eq!(back["state"], state);
    assert_eq!(back["bad_log"], Value::Null);
}

#[test]
fn settings_out_of_range_are_held_to_what_plays_and_a_state_that_does_not_fit_is_refused() {
    let held = make(
        1,
        json!({"gravity": 1, "kick": 1, "max_gravity": 1, "play_s": 1}),
    );
    assert_eq!(
        (
            int(&held, "gravity"),
            int(&held, "kick"),
            int(&held, "max_gravity"),
            int(&held, "play_s")
        ),
        (300, 300, 300, 10)
    );
    let puzzle = make(1, json!({}));
    let mut state = ok("keep_up.start", json!({"puzzle": puzzle}));
    state["game"]["y"] = json!(1_000_000_000_000_i64);
    let answer = call(&json!({"fn": "keep_up.move", "args": {"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000}}).to_string());
    assert!(answer.contains("\"error\""), "{answer}");
}
