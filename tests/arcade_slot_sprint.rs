//! Slot Sprint (src/slot_sprint.rs): the track laid from the seed, the throttle and the brake, the
//! bends' speed limits and braking points, the clean bends, the crash and the car put back, and the
//! computer's laps. What every arcade
//! game shares (the replay, the clock, the live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok(
        "slot_sprint.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// The bends of a lap.
fn bends(puzzle: &Value) -> i64 {
    puzzle["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|part| int(part, "turn") != 0)
        .count() as i64
}

/// The fastest the smallest bend lets the car go (units a second).
fn slowest(puzzle: &Value) -> i64 {
    puzzle["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|part| int(part, "turn") != 0)
        .map(|part| int(part, "limit"))
        .min()
        .unwrap()
}

/// The car held at about `target` units a second (the throttle on below it, off above) from the start
/// to the end of the laps, a frame of 5 ms at a time: its final state.
fn held_at(puzzle: &Value, target: i64) -> Value {
    let mut state = ok("slot_sprint.start", json!({"puzzle": puzzle}));
    let (mut t, mut gas) = (1_000, 0);
    while state["ended"].is_null() && t < 62_000 {
        t += 5;
        let want = i64::from(int(&state["game"], "v") < target);
        let mv = if want != gas {
            json!(want)
        } else {
            Value::Null
        };
        gas = want;
        state = go(puzzle, &state, mv, t);
    }
    state
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("slot_sprint.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

/// The game run on to `t` (the clock's ms) with the input `mv`, as a phone's frame does.
fn go(puzzle: &Value, state: &Value, mv: Value, t: i64) -> Value {
    let out = ok(
        "slot_sprint.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
    );
    out["state"].clone()
}

#[test]
fn the_track_is_a_loop_of_straights_and_bends_that_closes_inside_the_field() {
    let mut lengths = BTreeSet::new();
    for seed in 1..=60 {
        let puzzle = make(seed, json!({}));
        assert_eq!((int(&puzzle, "w"), int(&puzzle, "h")), (1_000, 1_300));
        let start = (int(&puzzle, "x"), int(&puzzle, "y"), int(&puzzle, "dir"));
        let (mut x, mut y, mut dir) = start;
        let (mut at, mut rights, mut lefts) = (0, 0, 0);
        for part in puzzle["parts"].as_array().unwrap() {
            // the parts follow each other
            assert_eq!(int(part, "at"), at, "seed {seed}: a gap in the lap");
            let len = int(part, "len");
            assert!(len > 0, "seed {seed}: {part}");
            at += len;
            let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][dir as usize];
            match int(part, "turn") {
                0 => {
                    assert_eq!(
                        (int(part, "r"), int(part, "limit"), int(part, "brake")),
                        (0, 0, 0)
                    );
                    x += dx * len;
                    y += dy * len;
                }
                turn => {
                    // a quarter circle: on a right turn (clockwise) the way goes from (dx, dy) to
                    // (-dy, dx), on a left one to (dy, -dx); it moves a radius along each
                    let r = int(part, "r");
                    assert!((60..=200).contains(&r), "seed {seed}: radius {r}");
                    assert_eq!(len, r * 1_571 / 1_000);
                    // the limit is the whole square root of grip (1,800) × radius
                    let limit = int(part, "limit");
                    assert!(limit * limit <= 1_800 * r && (limit + 1) * (limit + 1) > 1_800 * r);
                    // the braking point: how far a car at the top speed (600) takes to brake down to
                    // the limit, 6 off a tick, a tick (5 ms) moving it its speed
                    let (mut v, mut d) = (600, 0);
                    while v > limit {
                        v -= 6;
                        d += v * 5;
                    }
                    assert_eq!(int(part, "brake"), d / 1_000, "seed {seed}: {part}");
                    // none where the limit is no less than the top speed
                    assert_eq!(int(part, "brake") == 0, limit >= 600, "seed {seed}: {part}");
                    let (nx, ny) = if turn == 1 { (-dy, dx) } else { (dy, -dx) };
                    x += r * (dx + nx);
                    y += r * (dy + ny);
                    if turn == 1 {
                        rights += 1;
                        dir = (dir + 1) % 4;
                    } else {
                        lefts += 1;
                        dir = (dir + 3) % 4;
                    }
                }
            }
            assert!(
                (50..=950).contains(&x) && (50..=1_250).contains(&y),
                "seed {seed}: off the field at {x}, {y}"
            );
        }
        assert_eq!(at, int(&puzzle, "length"));
        assert_eq!((x, y, dir), start, "seed {seed}: the loop doesn't close");
        // a clockwise loop turns right four times more than left
        assert_eq!(rights - lefts, 4, "seed {seed}");
        assert!((4..=12).contains(&(rights + lefts)), "seed {seed}");
        assert!((2_000..=5_500).contains(&at), "seed {seed}: a lap of {at}");
        lengths.insert(at);
    }
    assert!(lengths.len() >= 20, "{} tracks in 60 seeds", lengths.len());
}

#[test]
fn a_car_nobody_drives_stands_on_the_line_to_the_end() {
    for seed in 1..=3 {
        let r = played(&make(seed, json!({})), &[], 70_000);
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert_eq!(
            (int(&r, "laps"), int(&r, "metres"), int(&r, "crashes")),
            (0, 0, 0)
        );
        assert!(r["finish_ms"].is_null());
    }
}

#[test]
fn the_throttle_gains_three_a_tick_and_the_brake_loses_six() {
    let puzzle = make(2, json!({}));
    // down at the play's 5 ms (clock 1,005): 100 ticks of throttle to 1,505 take it to 3 a tick: 300,
    // having driven Σ 3k × 5 = 75,750 thousandths of a unit
    let state = checked(&puzzle, &[(1_005, 1)], 1_505)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "v"), int(&state, "dist"), int(&state, "gas")),
        (300, 75_750, 1)
    );
    // let go at 1,505: 20 ticks of brake, 6 off each: 180, having driven 5 × (294 + … + 180) = 23,700 more
    let state = checked(&puzzle, &[(1_005, 1), (1_505, 0)], 1_605)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "v"), int(&state, "dist"), int(&state, "gas")),
        (180, 99_450, 0)
    );
    // an input the game doesn't know changes nothing
    let state =
        checked(&puzzle, &[(1_005, 1), (1_100, 2), (1_200, -1)], 1_505)["state"]["game"].clone();
    assert_eq!((int(&state, "v"), int(&state, "gas")), (300, 1));
}

#[test]
fn the_top_speed_comes_in_a_second_and_a_full_stop_in_half_of_one() {
    // a grip no bend can beat: nothing flies off
    let puzzle = make(2, json!({"grip": 10_000}));
    let at_top = checked(&puzzle, &[(1_005, 1)], 2_005)["state"]["game"].clone();
    assert_eq!((int(&at_top, "v"), int(&at_top, "crashes")), (600, 0));
    // held on, it stays at the top
    let held = checked(&puzzle, &[(1_005, 1)], 2_500)["state"]["game"].clone();
    assert_eq!(int(&held, "v"), 600);
    // let go at the top: stopped in 100 ticks
    let stopping = checked(&puzzle, &[(1_005, 1), (2_005, 0)], 2_505)["state"]["game"].clone();
    assert_eq!(int(&stopping, "v"), 0);
    let braking = checked(&puzzle, &[(1_005, 1), (2_005, 0)], 2_255)["state"]["game"].clone();
    assert_eq!(int(&braking, "v"), 300);
}

#[test]
fn too_fast_in_a_bend_flies_off_and_the_car_is_put_back_at_the_bends_start() {
    // the least grip: every bend's limit is under the top speed, so a car held flat out must crash
    let puzzle = make(3, json!({"grip": 1_300}));
    let mut state = ok("slot_sprint.start", json!({"puzzle": puzzle}));
    let mut t = 1_005;
    state = go(&puzzle, &state, json!(1), t);
    while int(&state["game"], "crashes") == 0 {
        assert!(t < 20_000, "no crash with the throttle held");
        t += 5;
        state = go(&puzzle, &state, Value::Null, t);
    }
    let game = &state["game"];
    assert_eq!(
        (int(game, "out"), int(game, "v"), state["ended"].is_null()),
        (200, 0, true)
    );
    // a crash is no clean bend
    assert_eq!(int(game, "clean"), 0);
    // it left the track in a bend: it comes back at that bend's start, in the same lap
    let (lap, dist) = (int(&puzzle, "length") * 1_000, int(game, "dist"));
    let pos = dist % lap / 1_000;
    let bend = puzzle["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| int(p, "turn") != 0 && int(p, "at") <= pos && pos < int(p, "at") + int(p, "len"))
        .expect("the car was in a bend");
    let back = go(&puzzle, &state, Value::Null, t + 1_000);
    let game = &back["game"];
    assert_eq!(
        (
            int(game, "dist"),
            int(game, "out"),
            int(game, "v"),
            int(game, "crashes")
        ),
        (dist - dist % lap + int(bend, "at") * 1_000, 0, 0, 1)
    );
    // one tick short of that it is still out
    let short = go(&puzzle, &state, Value::Null, t + 995);
    assert_eq!(
        (int(&short["game"], "out"), int(&short["game"], "dist")),
        (1, dist)
    );
}

#[test]
fn a_bend_is_clean_when_the_car_is_near_its_limit_in_it_and_does_not_crash() {
    let puzzle = make(5, json!({}));
    let limit = slowest(&puzzle);
    // well under every limit (60 %): the laps are done, no bend is near enough
    let slow = held_at(&puzzle, limit * 6 / 10);
    let game = &slow["game"];
    assert_eq!(slow["ended"], "done");
    assert_eq!((int(game, "crashes"), int(game, "clean")), (0, 0));
    // just under the smallest bend's limit: that one at least is clean, each lap
    let near = held_at(&puzzle, limit - 4);
    let game = &near["game"];
    assert_eq!(
        (near["ended"].as_str(), int(game, "crashes")),
        (Some("done"), 0)
    );
    assert!(
        (2..=2 * bends(&puzzle)).contains(&int(game, "clean")),
        "{}",
        int(game, "clean")
    );
    // and none is counted where the car has just crashed, even if it then goes through slowly
    let mut state = ok("slot_sprint.start", json!({"puzzle": puzzle}));
    let mut t = 1_005;
    state = go(&puzzle, &state, json!(1), t);
    while int(&state["game"], "crashes") == 0 {
        assert!(t < 30_000, "no crash with the throttle held");
        t += 5;
        state = go(&puzzle, &state, Value::Null, t);
    }
    let before = int(&state["game"], "clean");
    // the crashed bend: let go, and after the car is put back drive through it at 95 % of its limit
    let (lap, dist) = (int(&puzzle, "length") * 1_000, int(&state["game"], "dist"));
    let pos = dist % lap / 1_000;
    let bend = puzzle["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| int(p, "turn") != 0 && int(p, "at") <= pos && pos < int(p, "at") + int(p, "len"))
        .expect("the car was in a bend")
        .clone();
    let end = (dist - dist % lap) + (int(&bend, "at") + int(&bend, "len")) * 1_000;
    let target = int(&bend, "limit") * 95 / 100;
    let mut gas = 1;
    while int(&state["game"], "dist") < end || int(&state["game"], "out") > 0 {
        assert!(t < 40_000, "the car never got through the bend");
        t += 5;
        let want = i64::from(int(&state["game"], "v") < target);
        let mv = if want != gas {
            json!(want)
        } else {
            Value::Null
        };
        gas = want;
        state = go(&puzzle, &state, mv, t);
    }
    // it went through that bend at nearly its limit... and it still did not count
    let game = &state["game"];
    assert_eq!((int(game, "crashes"), int(game, "clean")), (1, before));
}

#[test]
fn the_computer_drives_the_laps_without_a_crash_and_its_log_replays_to_the_same_end() {
    for seed in 1..=60 {
        let puzzle = make(seed, json!({}));
        let solved = ok("slot_sprint.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("slot_sprint.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "done", "seed {seed}: {r}");
        assert_eq!(
            (int(r, "laps"), int(r, "crashes")),
            (2, 0),
            "seed {seed}: {r}"
        );
        // every bend of both laps is taken clean: the computer rides the limits
        assert_eq!(int(r, "clean"), 2 * bends(&puzzle), "seed {seed}: {r}");
        // the whole distance, and the finish is the clock's ms
        assert_eq!(
            int(r, "metres"),
            2 * int(&puzzle, "length") / 50,
            "seed {seed}: {r}"
        );
        assert_eq!(r["finish_ms"], r["ms"], "seed {seed}: {r}");
        let finish = int(r, "finish_ms");
        println!(
            "seed {seed}: two laps of {} units in {finish} ms, {} clean bends ({} inputs)",
            int(&puzzle, "length"),
            int(r, "clean"),
            taps.len()
        );
        assert!((10_000..=22_000).contains(&finish), "seed {seed}: {r}");
        assert!(taps.len() < 800, "seed {seed}: {} inputs", taps.len());
    }
}

#[test]
fn more_laps_and_a_faster_car_take_the_computer_its_own_time() {
    let one = ok(
        "slot_sprint.solve",
        json!({"puzzle": make(4, json!({"laps": 1}))}),
    )["result"]
        .clone();
    let two = ok(
        "slot_sprint.solve",
        json!({"puzzle": make(4, json!({"laps": 2}))}),
    )["result"]
        .clone();
    assert_eq!((int(&one, "laps"), int(&two, "laps")), (1, 2));
    assert!(
        int(&one, "finish_ms") < int(&two, "finish_ms"),
        "{one} {two}"
    );
    // a better grip lets it take the bends faster
    let grippy = ok(
        "slot_sprint.solve",
        json!({"puzzle": make(4, json!({"grip": 4_000}))}),
    )["result"]
        .clone();
    assert_eq!(grippy["crashes"], 0);
    assert!(
        int(&grippy, "finish_ms") < int(&two, "finish_ms"),
        "{grippy} {two}"
    );
}

#[test]
fn a_phones_frames_of_the_computers_laps_and_the_servers_replay_end_the_same() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let solved = ok("slot_sprint.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        // a frame every 16 or 17 ms: each input of the drive goes in at the first frame after its time
        // (late, the car may leave a bend: the replay must say the same either way)
        let mut state = ok("slot_sprint.start", json!({"puzzle": puzzle}));
        let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
        loop {
            t += 16 + t / 16 % 2;
            let mv = taps
                .get(next)
                .filter(|tap| int(tap, "t_ms") <= t)
                .map(|tap| int(tap, "value"));
            next += usize::from(mv.is_some());
            let out = ok(
                "slot_sprint.move",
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
        let back = ok("slot_sprint.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(back["state"], state, "seed {seed}");
        assert_eq!(back["bad_log"], Value::Null);
    }
}

#[test]
fn settings_out_of_range_are_held_to_what_plays() {
    let held = make(1, json!({"grip": 1, "top": 1, "laps": 99, "play_s": 1}));
    assert_eq!(
        (int(&held, "top"), int(&held, "laps"), int(&held, "play_s")),
        (200, 5, 10)
    );
    // grip 1,300 at the least: a bend's limit is √(1,300 × radius)
    for part in held["parts"].as_array().unwrap() {
        let (r, limit) = (int(part, "r"), int(part, "limit"));
        assert!(limit * limit <= 1_300 * r && (limit + 1) * (limit + 1) > 1_300 * r);
    }
    let wide = make(1, json!({"laps": 0, "top": 5_000}));
    assert_eq!((int(&wide, "laps"), int(&wide, "top")), (1, 1_200));
}

#[test]
fn a_state_that_does_not_fit_the_track_is_refused() {
    let puzzle = make(1, json!({}));
    let state = ok("slot_sprint.start", json!({"puzzle": puzzle}));
    for (key, value) in [("bend", 99), ("peak", 5_000), ("clean", 99), ("out", 201)] {
        let mut bad = state.clone();
        bad["game"][key] = json!(value);
        let answer: Value = serde_json::from_str(&call(
            &json!({"fn": "slot_sprint.move", "args": {
                "puzzle": puzzle, "state": bad, "move": null, "elapsed_ms": 2_000}})
            .to_string(),
        ))
        .unwrap();
        assert!(answer.get("error").is_some(), "{key}: {answer}");
    }
}
