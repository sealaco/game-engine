//! Tilt Lab (src/tilt_lab.rs): the boards the seed lays, the tilt's push and the friction, the walls, a hole,
//! the goal and the computer's play. What every arcade game shares (the replay, the clock, the live
//! calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// A cell of the board and the grid's size, and the ball's radius (units).
const CELL: i64 = 200;
const COLS: i64 = 5;
const ROWS: i64 = 7;
const BALL_R: i64 = 35;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("tilt_lab.make", json!({"seed": seed, "settings": settings}))
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// The tilt as the input: `(tx + 100) + (ty + 100) * 1,000`.
fn tilt(tx: i64, ty: i64) -> i64 {
    (tx + 100) + (ty + 100) * 1_000
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn state_at(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["state"]["game"].clone()
}

/// A list of places `[x, y]` as pairs.
fn places(v: &Value) -> Vec<(i64, i64)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
        .collect()
}

/// The state at the clock's 0.
fn first_state(puzzle: &Value) -> Value {
    ok("tilt_lab.start", json!({"puzzle": puzzle}))
}

/// The game part of `state` (made by hand) run on to the play's first tick.
fn one_tick(puzzle: &Value, state: &Value) -> Value {
    let out = ok(
        "tilt_lab.move",
        json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 1_005}),
    );
    out["state"]["game"].clone()
}

#[test]
fn each_board_has_a_way_of_cells_from_the_bottom_row_to_the_top_and_no_hole_on_it() {
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        assert_eq!(
            (int(&puzzle, "w"), int(&puzzle, "h")),
            (COLS * CELL, ROWS * CELL)
        );
        let start = first_state(&puzzle);
        let game = &start["game"];
        let path = places(&game["board"]["path"]);
        let holes = places(&game["board"]["holes"]);
        // from the bottom row to the top, each step to the next cell over or up
        assert_eq!(path[0].1, (ROWS - 1) * CELL + CELL / 2, "seed {seed}");
        assert_eq!(path[path.len() - 1].1, CELL / 2, "seed {seed}");
        for pair in path.windows(2) {
            let step = (pair[1].0 - pair[0].0).abs() + (pair[1].1 - pair[0].1).abs();
            assert!(
                step == CELL && pair[1].1 <= pair[0].1,
                "seed {seed}: {pair:?}"
            );
        }
        let mut cells = path.clone();
        cells.sort();
        cells.dedup();
        assert_eq!(
            cells.len(),
            path.len(),
            "seed {seed}: the way crosses itself"
        );
        // the ball starts on the way's first cell, at rest
        assert_eq!(
            (
                int(game, "x"),
                int(game, "y"),
                int(game, "vx"),
                int(game, "vy")
            ),
            (path[0].0 * 1_000, path[0].1 * 1_000, 0, 0)
        );
        // two holes on the first board, in the field and well clear of the way (a hole is 35 off its cell's
        // middle at most, and the cell next to the way's is 200 from it)
        assert_eq!(holes.len(), 2, "seed {seed}");
        for h in &holes {
            assert!((0..=COLS * CELL).contains(&h.0) && (0..=ROWS * CELL).contains(&h.1));
            for c in &path {
                let d2 = (h.0 - c.0).pow(2) + (h.1 - c.1).pow(2);
                assert!(
                    d2 >= 150 * 150,
                    "seed {seed}: hole {h:?} near the way's {c:?}"
                );
            }
        }
    }
}

#[test]
fn the_tilt_pushes_the_ball_and_the_friction_slows_it() {
    let puzzle = make(3, json!({}));
    let start = first_state(&puzzle)["game"].clone();
    let (x0, y0) = (int(&start, "x"), int(&start, "y"));
    // a full tilt right pushes 150 a tick squared; each tick the ball keeps 24/25 of its speed: 144, 282 and
    // 414 after three ticks (the first input is at the clock's 1,005, after the play's first tick)
    let state = state_at(&puzzle, &[(1_005, tilt(100, 0))], 1_020);
    assert_eq!(
        (
            int(&state, "x"),
            int(&state, "y"),
            int(&state, "vx"),
            int(&state, "vy")
        ),
        (x0 + 144 + 282 + 414, y0, 414, 0)
    );
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (100, 0));
    // level again: it only slows
    let state = state_at(
        &puzzle,
        &[(1_005, tilt(100, 0)), (1_020, tilt(0, 0))],
        1_025,
    );
    assert_eq!(
        (int(&state, "x"), int(&state, "vx")),
        (x0 + 144 + 282 + 414 + 397, 397)
    );
    // down is +y, up -y
    let state = state_at(&puzzle, &[(1_005, tilt(0, 100))], 1_020);
    assert_eq!((int(&state, "y"), int(&state, "vy")), (y0 + 840, 414));
    let state = state_at(&puzzle, &[(1_005, tilt(0, -100))], 1_020);
    assert_eq!((int(&state, "y"), int(&state, "vy")), (y0 - 840, -414));
    // a smaller tilt pushes less
    let state = state_at(&puzzle, &[(1_005, tilt(50, 0))], 1_010);
    assert_eq!(int(&state, "vx"), 72);
}

#[test]
fn the_tilt_is_held_to_100_either_way_and_a_negative_number_leaves_it_as_it_was() {
    let puzzle = make(1, json!({}));
    let state = state_at(&puzzle, &[(1_005, 999 + 999 * 1_000)], 1_010);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (100, 100));
    let state = state_at(&puzzle, &[(1_005, 0)], 1_010);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (-100, -100));
    let state = state_at(&puzzle, &[(1_005, tilt(20, -30)), (1_010, -1)], 1_015);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (20, -30));
}

#[test]
fn a_wall_sends_the_ball_back_at_half_its_speed_and_it_stays_in_the_board() {
    // a board with no hole to fall in. In thousandths of a unit: at 964,000 going 3,000 a tick, 2,880 after
    // friction, the ball is at 966,880, past the wall at 965,000, which sends it to 963,120 the other way at 1,440
    let puzzle = make(2, json!({"holes": 0, "more": 0}));
    let mut state = first_state(&puzzle);
    state["game"]["x"] = json!(964_000);
    state["game"]["vx"] = json!(3_000);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "x"), int(&after, "vx")), (963_120, -1_440));
    // held at a full tilt into a corner for a few seconds, it never leaves the board
    let state = state_at(&puzzle, &[(1_005, tilt(100, 100))], 6_000);
    let (x, y) = (int(&state, "x"), int(&state, "y"));
    assert!(
        (BALL_R * 1_000..=(COLS * CELL - BALL_R) * 1_000).contains(&x),
        "{x}"
    );
    assert!(
        (BALL_R * 1_000..=(ROWS * CELL - BALL_R) * 1_000).contains(&y),
        "{y}"
    );
}

#[test]
fn a_ball_over_a_hole_falls_and_goes_back_to_the_start_at_rest() {
    let puzzle = make(5, json!({}));
    let start = first_state(&puzzle);
    let board = &start["game"]["board"];
    let path = places(&board["path"]);
    let holes = places(&board["holes"]);
    let (hx, hy) = holes[0];
    // moving, 10 units off a hole's middle: in it
    let mut state = start.clone();
    state["game"]["x"] = json!(hx * 1_000 + 10_000);
    state["game"]["y"] = json!(hy * 1_000);
    state["game"]["vx"] = json!(500);
    state["game"]["vy"] = json!(-300);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "falls"), int(&after, "goals")), (1, 0));
    assert_eq!(
        (
            int(&after, "x"),
            int(&after, "y"),
            int(&after, "vx"),
            int(&after, "vy")
        ),
        (path[0].0 * 1_000, path[0].1 * 1_000, 0, 0)
    );
    // 60 units off it (its radius is 50), toward the board's middle: not in it
    let mut state = start.clone();
    let off = if hx < 500 { 60_000 } else { -60_000 };
    state["game"]["x"] = json!(hx * 1_000 + off);
    state["game"]["y"] = json!(hy * 1_000);
    let after = one_tick(&puzzle, &state);
    assert_eq!(int(&after, "falls"), 0);
    assert_eq!(int(&after, "x"), hx * 1_000 + off);
}

#[test]
fn the_goal_scores_and_brings_a_new_board_with_two_more_holes() {
    let puzzle = make(7, json!({}));
    let start = first_state(&puzzle);
    let first = start["game"]["board"].clone();
    let path = places(&first["path"]);
    let (gx, gy) = path[path.len() - 1];
    let mut state = start.clone();
    state["game"]["x"] = json!(gx * 1_000);
    state["game"]["y"] = json!(gy * 1_000);
    state["game"]["vx"] = json!(800);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "goals"), int(&after, "falls")), (1, 0));
    let board = &after["board"];
    assert_ne!(*board, first);
    let next = places(&board["path"]);
    assert_eq!(next[0].1, (ROWS - 1) * CELL + CELL / 2);
    assert_eq!(places(&board["holes"]).len(), 4);
    // the ball is on the new board's start, at rest
    assert_eq!(
        (
            int(&after, "x"),
            int(&after, "y"),
            int(&after, "vx"),
            int(&after, "vy")
        ),
        (next[0].0 * 1_000, next[0].1 * 1_000, 0, 0)
    );
    // more holes on ask, and none
    let bare = make(7, json!({"holes": 0, "more": 0}));
    assert!(places(&first_state(&bare)["game"]["board"]["holes"]).is_empty());
}

#[test]
fn a_ball_nobody_tilts_stays_on_the_start_for_the_whole_play() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let r = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": []}));
        assert_eq!(r["result"]["ended"], "time", "seed {seed}");
        assert_eq!(
            (int(&r["result"], "goals"), int(&r["result"], "falls")),
            (0, 0)
        );
        assert_eq!(r["state"]["game"]["x"], first_state(&puzzle)["game"]["x"]);
    }
}

#[test]
fn the_computer_rolls_through_board_after_board_and_its_log_replays_to_the_same_end() {
    for seed in 1..=8 {
        let puzzle = make(seed, json!({}));
        let solved = ok("tilt_lab.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "goals") >= 8, "seed {seed}: {r}");
        // it keeps to the way: no hole
        assert_eq!(int(r, "falls"), 0, "seed {seed}: {r}");
        // a log of one input at most every 50 ms
        assert!(taps.len() <= 1_200, "seed {seed}: {} inputs", taps.len());
        // each board has two holes more than the one before, to as many as cells off the way
        let board = &back["state"]["game"]["board"];
        let (goals, free) = (int(r, "goals"), 35 - places(&board["path"]).len() as i64);
        assert_eq!(
            places(&board["holes"]).len() as i64,
            (2 + 2 * goals).min(free),
            "seed {seed}"
        );
    }
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("tilt_lab.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    // a frame every 16 or 17 ms: each input of the play goes in at the first frame after its time
    let mut state = first_state(&puzzle);
    let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
    loop {
        t += 16 + t / 16 % 2;
        let mv = taps
            .get(next)
            .filter(|tap| int(tap, "t_ms") <= t)
            .map(|tap| int(tap, "value"));
        next += usize::from(mv.is_some());
        let out = ok(
            "tilt_lab.move",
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
    let back = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": log}));
    assert_eq!(back["state"], state);
    assert_eq!(back["bad_log"], Value::Null);
}

#[test]
fn settings_out_of_range_are_held_to_what_plays_and_a_state_that_does_not_fit_is_refused() {
    let held = make(1, json!({"accel": 1, "holes": 99, "more": 99, "play_s": 1}));
    assert_eq!(
        (
            int(&held, "accel"),
            int(&held, "holes"),
            int(&held, "more"),
            int(&held, "play_s")
        ),
        (40, 20, 10, 10)
    );
    let puzzle = make(1, json!({}));
    let mut state = first_state(&puzzle);
    state["game"]["board"]["path"] = json!([[100, 100]]);
    let answer = call(&json!({"fn": "tilt_lab.move", "args": {"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000}}).to_string());
    assert!(answer.contains("\"error\""), "{answer}");
}
