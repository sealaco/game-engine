//! Rope Jump (src/rope_jump.rs): the rope's speeds, the jump and the catch, and the computer's jumps.
//! What every arcade game shares (the replay, the clock, the live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok(
        "rope_jump.make",
        json!({"seed": seed, "settings": settings}),
    )
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: its facts.
fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("rope_jump.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

/// The game run on to `t` (the clock's ms) with the input `mv`, as a phone's frame does.
fn go(puzzle: &Value, state: &Value, mv: Value, t: i64) -> Value {
    let out = ok(
        "rope_jump.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
    );
    out["state"].clone()
}

/// With the default speeds the rope is steady for the first 2 s: it starts 60° on and turns 200° a
/// second, so it first reaches the feet 1,500 ms into the play (the clock's 2,500).
const FIRST_CROSSING: i64 = 2_500;

/// When a jump has to begin (the clock's ms) to have been `air` ticks in the air as the rope first
/// reaches the feet (a jump's first tick is the tick it begins on).
fn jump_for(air: i64) -> i64 {
    FIRST_CROSSING - (air - 1) * 5
}

#[test]
fn the_rope_speeds_up_and_slows_down_and_is_faster_on_the_whole() {
    for seed in 1..=5 {
        let puzzle = make(seed, json!({}));
        let legs = puzzle["legs"].as_array().unwrap();
        let speeds: Vec<i64> = legs.iter().map(|l| l["speed"].as_i64().unwrap()).collect();
        let ticks: i64 = legs.iter().map(|l| l["ticks"].as_i64().unwrap()).sum();
        // steady at 200 degrees a second for 2 s, then each leg between 200 and 600 (thousandths of a degree a tick)
        assert_eq!((legs[0]["ticks"].as_i64(), speeds[0]), (Some(400), 1_000));
        assert!(
            speeds.iter().all(|s| (1_000..=3_000).contains(s)),
            "seed {seed}: {speeds:?}"
        );
        assert!(ticks * 5 >= 60_000, "legs for the whole play");
        assert!(
            speeds.windows(2).any(|w| w[1] < w[0]),
            "seed {seed}: never slows down"
        );
        assert!(
            speeds.windows(2).any(|w| w[1] > w[0]),
            "seed {seed}: never speeds up"
        );
        let mean = |part: &[i64]| part.iter().sum::<i64>() / part.len() as i64;
        let n = speeds.len();
        assert!(
            mean(&speeds[n - 5..]) > mean(&speeds[1..6]) + 500,
            "seed {seed}: {speeds:?}"
        );
    }
}

#[test]
fn a_rope_not_jumped_catches_at_its_first_pass() {
    let puzzle = make(3, json!({}));
    let r = played(&puzzle, &[], 20_000);
    assert_eq!(
        (r["ended"].as_str(), r["jumps"].as_i64(), r["ms"].as_i64()),
        (Some("caught"), Some(0), Some(1_500))
    );
}

#[test]
fn a_jump_clears_the_rope_when_it_passes_while_the_jump_is_above_the_clear_height() {
    let puzzle = make(3, json!({}));
    // 400 ms is 80 ticks; the height is 4,000 × a × (80 − a) / 6,400 for `a` ticks in the air: 437 at 10, 399 at 9
    let clears = |air: i64| {
        let r = played(&puzzle, &[(jump_for(air), 0)], 3_200);
        match r["ended"].as_str().unwrap() {
            "stopped" => {
                assert_eq!(r["jumps"], 1);
                true
            }
            why => {
                assert_eq!(
                    (why, r["jumps"].as_i64(), r["ms"].as_i64()),
                    ("caught", Some(0), Some(1_500))
                );
                false
            }
        }
    };
    assert!(clears(40), "at the top");
    assert!(clears(10) && !clears(9), "the low end of the jump");
    assert!(clears(70) && !clears(71), "the high end of the jump");
    assert!(!clears(5), "too late: just off the ground");
    // far too early: down again long before the rope
    let early = played(&puzzle, &[(1_300, 0)], 20_000);
    assert_eq!(
        (early["ended"].as_str(), early["jumps"].as_i64()),
        (Some("caught"), Some(0))
    );
}

#[test]
fn a_jump_begins_on_the_ground_only_and_ends_after_its_length() {
    let puzzle = make(2, json!({}));
    let start = ok("rope_jump.start", json!({"puzzle": puzzle}));
    assert_eq!(
        (start["game"]["air"].as_i64(), start["game"]["h"].as_i64()),
        (Some(0), Some(0))
    );
    let s = go(&puzzle, &start, json!(0), 1_205);
    assert_eq!(s["game"]["air"], 1);
    // a tap 100 ms later, in the air, changes nothing: the jump goes on
    let s = go(&puzzle, &s, json!(0), 1_305);
    assert_eq!(s["game"]["air"], 21);
    assert!(s["game"]["h"].as_i64().unwrap() > 0);
    // 78 ticks on it is a tick from down; the next is the ground, and a tap there begins another
    assert_eq!(
        go(&puzzle, &s, Value::Null, 1_205 + 78 * 5)["game"]["air"],
        79
    );
    let down = go(&puzzle, &s, Value::Null, 1_205 + 79 * 5);
    assert_eq!(
        (down["game"]["air"].as_i64(), down["game"]["h"].as_i64()),
        (Some(0), Some(0))
    );
    assert_eq!(
        go(&puzzle, &down, json!(0), 1_205 + 79 * 5)["game"]["air"],
        1
    );
}

/// A phone's play of `log` (the computer's inputs): a frame every 16 or 17 ms, each input at its own time.
fn by_frames(puzzle: &Value, log: &[Value]) -> Value {
    let mut state = ok("rope_jump.start", json!({"puzzle": puzzle}));
    let (mut t, mut next) = (0, 0);
    loop {
        t += 16 + next as i64 % 2;
        while next < log.len() && log[next]["t_ms"].as_i64().unwrap() <= t {
            let at = log[next]["t_ms"].as_i64().unwrap();
            state = go(puzzle, &state, log[next]["value"].clone(), at);
            next += 1;
        }
        let out = ok(
            "rope_jump.move",
            json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
        );
        state = out["state"].clone();
        if out["finished"] == true {
            return state;
        }
    }
}

#[test]
fn the_computer_jumps_every_pass_and_a_phone_playing_its_log_ends_in_the_same_state() {
    let cases = [
        (1, json!({})),
        (2, json!({})),
        (3, json!({"air_ms": 300})),
        (4, json!({"air_ms": 500, "max_speed": 500})),
        (
            5,
            json!({"speed": 300, "speed_up": 0, "max_speed": 300, "swing": 0}),
        ),
        (6, json!({"play_s": 120})),
    ];
    for (seed, settings) in cases {
        let puzzle = make(seed, settings.clone());
        let solved = ok("rope_jump.solve", json!({"puzzle": puzzle}));
        let log = solved["taps"].as_array().unwrap();
        let (r, jumps) = (
            &solved["result"],
            solved["result"]["jumps"].as_i64().unwrap(),
        );
        assert_eq!(r["ended"], "time", "seed {seed} {settings}: {r}");
        // one jump a pass of the rope, the last maybe not yet passed when the play ended
        assert!(
            (jumps..=jumps + 1).contains(&(log.len() as i64)),
            "seed {seed}: {} inputs, {jumps} jumps",
            log.len()
        );
        let checked = ok("rope_jump.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(checked["result"], *r);
        assert_eq!(checked["bad_log"], Value::Null);
        assert_eq!(
            by_frames(&puzzle, log),
            checked["state"],
            "seed {seed} {settings}"
        );
        println!("seed {seed} {settings}: {r} ({} inputs)", log.len());
    }
    // even the slowest ropes of the seeds turn about 70 times in the play
    let default = ok("rope_jump.solve", json!({"puzzle": make(1, json!({}))}));
    assert!(
        default["result"]["jumps"].as_i64().unwrap() >= 65,
        "{}",
        default["result"]
    );
}
