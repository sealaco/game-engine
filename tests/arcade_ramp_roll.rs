//! Ramp Roll (src/ramp_roll.rs): the road laid from the seed, the car's slide, the holes, the ramp and
//! the gap, and the computer's drive. What every arcade game shares (the replay, the clock, the live
//! calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// The road's width, the car's half width, a ramp's length and how far past a gap the car lands (units).
const W: i64 = 1_000;
const CAR: i64 = 65;
const RAMP_LEN: i64 = 220;
const LAND: i64 = 120;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok(
        "ramp_roll.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("ramp_roll.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

/// The widest free stretch of road (units) between the car's reach, across a row's holes `(x, x + w)`.
fn widest_free(mut holes: Vec<(i64, i64)>) -> i64 {
    holes.sort();
    let (mut widest, mut from) = (0, CAR);
    for (a, b) in holes.into_iter().chain([(W - CAR, W - CAR)]) {
        widest = widest.max(a - from);
        from = from.max(b);
    }
    widest
}

#[test]
fn the_road_leaves_a_free_way_through_each_row_and_room_to_cross_between_stretches() {
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        let holes = puzzle["holes"].as_array().unwrap();
        let mut stretches: Vec<(i64, i64)> = Vec::new();
        let mut rows: Vec<i64> = holes.iter().map(|h| int(h, "at")).collect();
        rows.dedup();
        for &at in &rows {
            let row: Vec<&Value> = holes.iter().filter(|h| int(h, "at") == at).collect();
            let free = widest_free(
                row.iter()
                    .map(|h| (int(h, "x"), int(h, "x") + int(h, "w")))
                    .collect(),
            );
            assert!(free >= 230, "seed {seed}: the row at {at} leaves {free}");
            stretches.push((at, at + int(row[0], "len")));
        }
        for g in puzzle["gaps"].as_array().unwrap() {
            let at = int(g, "at");
            assert!(
                int(g, "x") >= 0 && int(g, "x") + int(g, "w") <= W,
                "seed {seed}: a ramp off the road"
            );
            stretches.push((at - RAMP_LEN, at + int(g, "len") + LAND));
        }
        stretches.sort();
        assert_eq!(stretches[0].0, 1_500, "the first stretch");
        for pair in stretches.windows(2) {
            // the whole road across at 1,200 units a second, at the fastest 900: 750, and a margin
            assert!(pair[1].0 - pair[0].1 >= 850, "seed {seed}: {pair:?}");
        }
        assert!(
            stretches.last().unwrap().0 >= 900 * 60,
            "the road lasts the whole play"
        );
        assert!(!puzzle["gaps"].as_array().unwrap().is_empty() && !holes.is_empty());
    }
}

#[test]
fn a_car_nobody_steers_ends_in_a_hole_or_a_gap() {
    for seed in 1..=8 {
        let r = played(&make(seed, json!({})), &[], 70_000);
        assert!(
            matches!(r["ended"].as_str(), Some("hole" | "gap")),
            "seed {seed}: {r}"
        );
        assert!(int(&r, "metres") < 900, "seed {seed}: {r}");
    }
}

#[test]
fn the_car_slides_to_where_it_is_sent_at_its_own_pace_and_what_is_off_the_road_is_held() {
    let puzzle = make(2, json!({}));
    // sent at the play's 5 ms: 6 units a tick (1,200 a second), 50 ticks by 255 ms
    let state = checked(&puzzle, &[(1_005, 900)], 1_255)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "to")), (800, 900));
    let state = checked(&puzzle, &[(1_005, 900)], 2_000)["state"]["game"].clone();
    assert_eq!(int(&state, "x"), 900);
    // held to the road, a negative number left out
    let state = checked(&puzzle, &[(1_005, 5_000)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), W - CAR);
    let state = checked(&puzzle, &[(1_005, 0)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), CAR);
    let state = checked(&puzzle, &[(1_005, -7)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), 500);
}

#[test]
fn a_hole_ends_it_where_the_car_is_in_it_and_a_free_way_goes_through() {
    // every stretch a row of holes; the first is at 1,500 units
    let settings = json!({"gap_share": 0});
    let (seed, puzzle) = (1..60)
        .map(|s| (s, make(s, settings.clone())))
        .find(|(_, p)| {
            let at = |h: &Value| {
                int(h, "at") == 1_500 && (int(h, "x")..int(h, "x") + int(h, "w")).contains(&500)
            };
            p["holes"].as_array().unwrap().iter().any(at)
        })
        .expect("a seed whose first row has a hole at the car's start");
    let r = played(&puzzle, &[], 20_000);
    assert_eq!(
        (r["ended"].as_str(), int(&r, "metres"), int(&r, "jumps")),
        (Some("hole"), 30, 0),
        "seed {seed}"
    );
    // sent to the first free place, the car is through that row and stopped before the next
    let first: Vec<&Value> = puzzle["holes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| int(h, "at") == 1_500)
        .collect();
    let free = (CAR..=W - CAR)
        .step_by(5)
        .find(|&x| {
            !first
                .iter()
                .any(|h| (int(h, "x")..int(h, "x") + int(h, "w")).contains(&x))
        })
        .unwrap();
    let r = played(&puzzle, &[(1_005, free)], 4_000);
    assert_eq!(r["ended"], "stopped", "seed {seed}: {r}");
    assert!(int(&r, "metres") >= 36, "{r}");
}

#[test]
fn the_ramp_flies_the_car_over_its_gap_and_a_car_off_it_drops() {
    // every stretch a gap with its ramp; the first lip is at 1,500 + 220 units
    let settings = json!({"gap_share": 100});
    let (seed, puzzle) = (1..60)
        .map(|s| (s, make(s, settings.clone())))
        .find(|(_, p)| int(&p["gaps"][0], "x") > 500 || int(&p["gaps"][0], "x") < 200)
        .expect("a seed whose first ramp is off the car's start");
    let g = &puzzle["gaps"][0];
    assert_eq!(int(g, "at"), 1_720);
    let missed = played(&puzzle, &[], 20_000);
    assert_eq!(
        (
            missed["ended"].as_str(),
            int(&missed, "metres"),
            int(&missed, "jumps")
        ),
        (Some("gap"), 34, 0),
        "seed {seed}"
    );
    // on the ramp's middle at its lip the car flies, and lands: by 4.5 s it is over, before the next ramp
    let middle = int(g, "x") + int(g, "w") / 2;
    let over = played(&puzzle, &[(1_100, middle)], 5_500);
    assert_eq!(
        (over["ended"].as_str(), int(&over, "jumps")),
        (Some("stopped"), 1),
        "seed {seed}: {over}"
    );
    assert!((54..=56).contains(&int(&over, "metres")), "{over}");
}

#[test]
fn nothing_steers_the_car_in_the_air() {
    let puzzle = make(3, json!({"gap_share": 100}));
    let g = &puzzle["gaps"][0];
    let middle = int(g, "x") + int(g, "w") / 2;
    // sent at 3 s of play (1,827 units: past the lip at 1,720, before the landing at 2,100 at the least)
    let state = checked(
        &puzzle,
        &[
            (1_100, middle),
            (4_000, if middle > 500 { 70 } else { 900 }),
        ],
        4_300,
    )["state"]["game"]
        .clone();
    assert_eq!(
        (int(&state, "x"), int(&state, "to"), int(&state, "jumps")),
        (middle, middle, 1)
    );
}

#[test]
fn the_computer_drives_the_whole_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=20 {
        let puzzle = make(seed, json!({}));
        let solved = ok("ramp_roll.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("ramp_roll.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(
            int(r, "metres") >= 900 && int(r, "jumps") >= 3,
            "seed {seed}: {r}"
        );
        assert!(taps.len() < 200, "seed {seed}: {} inputs", taps.len());
    }
}

#[test]
fn the_computer_makes_it_on_a_slower_steer_and_a_faster_road_too() {
    let settings = json!({"steer": 600, "speed": 900, "max_speed": 1_500, "gap_share": 50});
    for seed in 1..=5 {
        let puzzle = make(seed, settings.clone());
        let r = ok("ramp_roll.solve", json!({"puzzle": puzzle}))["result"].clone();
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
    }
    // settings out of range are held to what plays
    let held = make(1, json!({"steer": 1, "speed": 1, "max_speed": 1}));
    assert_eq!(
        (
            int(&held, "steer"),
            int(&held, "speed"),
            int(&held, "max_speed")
        ),
        (400, 200, 200)
    );
}

#[test]
fn a_phones_frames_of_the_computers_drive_and_the_servers_replay_end_the_same() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let solved = ok("ramp_roll.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        // a frame every 16 or 17 ms: each input of the drive goes in at the first frame after its time
        let mut state = ok("ramp_roll.start", json!({"puzzle": puzzle}));
        let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
        loop {
            t += 16 + t / 16 % 2;
            let mv = taps
                .get(next)
                .filter(|tap| int(tap, "t_ms") <= t)
                .map(|tap| int(tap, "value"));
            next += usize::from(mv.is_some());
            let out = ok(
                "ramp_roll.move",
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
        let back = ok("ramp_roll.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(back["state"], state, "seed {seed}");
        assert_eq!(back["bad_log"], Value::Null);
        assert_eq!(state["ended"], "time");
    }
}
