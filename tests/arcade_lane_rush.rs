//! Lane Rush (src/lane_rush.rs): the road, the car's moves and crashes, and the computer's drive. What
//! every arcade game shares (the replay, the clock, the live calls) is in `arcade.rs`.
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
        "lane_rush.make",
        json!({"seed": seed, "settings": settings}),
    )
}

/// The road: each wave's place and what is in its lanes.
fn waves_of(puzzle: &Value) -> Vec<(i64, Vec<i64>)> {
    puzzle["waves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            let lanes = w["lanes"].as_array().unwrap();
            (
                w["at"].as_i64().unwrap(),
                lanes.iter().map(|k| k.as_i64().unwrap()).collect(),
            )
        })
        .collect()
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: its facts.
fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("lane_rush.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

/// The game run on to `t` (the clock's ms) with the input `mv`, as a phone's frame does.
fn go(puzzle: &Value, state: &Value, mv: Value, t: i64) -> Value {
    let out = ok(
        "lane_rush.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
    );
    out["state"].clone()
}

/// A puzzle with only these waves (`(at, lanes)`): the rules' own hit boxes, with nothing else on the road.
fn with_waves(waves: &[(i64, [u8; 3])]) -> Value {
    let mut puzzle = make(1, json!({}));
    let waves: Vec<Value> = waves
        .iter()
        .map(|&(at, lanes)| json!({"at": at, "lanes": lanes}))
        .collect();
    puzzle["waves"] = json!(waves);
    puzzle
}

#[test]
fn the_road_starts_the_same_and_every_wave_leaves_a_lane_and_room() {
    let mut pairs = 0;
    for seed in 1..=6 {
        let puzzle = make(seed, json!({}));
        let road = waves_of(&puzzle);
        assert_eq!(road[0], (67_000, vec![0, 1, 0]));
        assert_eq!(road[1], (98_000, vec![0, 0, 2]));
        for pair in road.windows(2) {
            // room to change two lanes between two waves, at the fastest
            assert!(pair[1].0 - pair[0].0 >= 14_900, "seed {seed}: {pair:?}");
        }
        for (at, lanes) in &road {
            let cars = lanes.iter().filter(|&&k| k != 0).count();
            assert!(
                (1..=2).contains(&cars),
                "seed {seed}, wave at {at}: {lanes:?}"
            );
            assert!(*at >= 228_000 || cars == 1, "a pair before 228 m: {at}");
            pairs += usize::from(cars == 2);
        }
        // a wave every 30 m or so at first, closer and closer to the least
        let first = road[2].0 - road[1].0;
        assert!((25_000..=32_000).contains(&first), "seed {seed}: {first}");
        let late: Vec<i64> = road
            .windows(2)
            .filter(|w| w[0].0 > 1_000_000)
            .map(|w| w[1].0 - w[0].0)
            .collect();
        assert!(
            late.len() > 10 && late.iter().all(|&g| g == late[0]),
            "seed {seed}: {late:?}"
        );
        assert!(late[0] < first - 10_000);
        // road enough for the whole play at the fastest
        assert!(road.last().unwrap().0 >= 40_000 * 60);
    }
    assert!(pairs > 0, "no pair of cars on any road");
}

#[test]
fn the_cars_speed_follows_the_measured_curve() {
    // an empty road: nothing to hit
    let puzzle = with_waves(&[]);
    let start = ok("lane_rush.start", json!({"puzzle": puzzle}));
    let speed = |ms: i64| {
        go(&puzzle, &start, Value::Null, 1_000 + ms)["game"]["speed"]
            .as_i64()
            .unwrap()
    };
    // 14.1 + 0.70 t + 0.0117 t² m/s: 31.5 m/s at 19 s; and no faster than the fastest allowed
    assert_eq!(speed(5), 14_103);
    assert!(
        (31_000..=32_100).contains(&speed(19_000)),
        "{}",
        speed(19_000)
    );
    assert_eq!(speed(40_000), 40_000);
}

#[test]
fn a_car_left_in_its_lane_hits_the_first_car_at_63_metres() {
    let puzzle = make(3, json!({}));
    let r = played(&puzzle, &[], 60_000);
    assert_eq!(r["ended"], "crash");
    assert_eq!(r["metres"], 63);
}

#[test]
fn a_van_is_longer_than_a_car_and_a_car_in_another_lane_is_no_hit() {
    let ahead = |lanes: [u8; 3]| played(&with_waves(&[(50_000, lanes)]), &[], 20_000);
    let van = ahead([0, 2, 0]);
    assert_eq!(
        (van["ended"].as_str(), van["metres"].as_i64()),
        (Some("crash"), Some(45))
    );
    let car = ahead([0, 1, 0]);
    assert_eq!(
        (car["ended"].as_str(), car["metres"].as_i64()),
        (Some("crash"), Some(46))
    );
    for lanes in [[1, 0, 0], [0, 0, 1], [2, 0, 2]] {
        let past = ahead(lanes);
        assert_eq!(past["ended"], "stopped", "{lanes:?}");
        assert!(past["metres"].as_i64().unwrap() > 100);
    }
}

#[test]
fn a_tap_moves_a_lane_in_60_ms_and_a_second_goes_on_from_where_the_first_was_headed() {
    let puzzle = make(5, json!({}));
    let start = ok("lane_rush.start", json!({"puzzle": puzzle}));
    assert_eq!(start["game"]["lane"], 1);
    // left: the lane at once, the car there 12 ticks later
    let s = go(&puzzle, &start, json!(0), 1_100);
    assert_eq!(s["game"]["lane"], 0);
    assert_eq!(s["game"]["x"], 4_500);
    assert_eq!(go(&puzzle, &s, Value::Null, 1_155)["game"]["x"], 1_750);
    let s = go(&puzzle, &s, Value::Null, 1_160);
    assert_eq!(s["game"]["x"], 1_500);
    // the edge and a number the game doesn't know change nothing
    assert_eq!(go(&puzzle, &s, json!(0), 1_170)["game"]["lane"], 0);
    assert_eq!(go(&puzzle, &s, json!(7), 1_170)["game"]["lane"], 0);
    // right, and right again 5 ms later: two lanes in one go, 120 ms from the first
    let s = go(&puzzle, &s, json!(1), 1_200);
    let s = go(&puzzle, &s, json!(1), 1_205);
    assert_eq!(
        (s["game"]["lane"].as_i64(), s["game"]["x"].as_i64()),
        (Some(2), Some(1_750))
    );
    assert_eq!(go(&puzzle, &s, Value::Null, 1_315)["game"]["x"], 7_250);
    assert_eq!(go(&puzzle, &s, Value::Null, 1_320)["game"]["x"], 7_500);
    // a tap back, 19 ticks on and 6,500 across, turns the car round at once
    let s = go(&puzzle, &s, json!(0), 1_300);
    assert_eq!(
        (s["game"]["lane"].as_i64(), s["game"]["x"].as_i64()),
        (Some(1), Some(6_500))
    );
    assert_eq!(go(&puzzle, &s, Value::Null, 1_305)["game"]["x"], 6_250);
    assert_eq!(go(&puzzle, &s, Value::Null, 1_400)["game"]["x"], 4_500);
}

#[test]
fn a_known_log_ends_at_the_first_car_in_the_lane_it_took() {
    for seed in [1, 2, 3] {
        let puzzle = make(seed, json!({}));
        let road = waves_of(&puzzle);
        // left at 100 ms: the first wave after the two fixed ones with something in the left lane
        let (at, lanes) = road[2..].iter().find(|(_, lanes)| lanes[0] != 0).unwrap();
        let reach = 1_900 + if lanes[0] == 1 { 2_100 } else { 2_900 };
        let r = played(&puzzle, &[(1_100, 0)], 60_000);
        assert_eq!(r["ended"], "crash", "seed {seed}");
        let first = (at - reach) / 1_000;
        let metres = r["metres"].as_i64().unwrap();
        assert!(
            metres == first || metres == first + 1,
            "seed {seed}: {metres} for {first}"
        );
    }
}

/// A phone's play of `log` (the computer's inputs): a frame every 16 or 17 ms, each input at its own time.
fn by_frames(puzzle: &Value, log: &[Value]) -> Value {
    let mut state = ok("lane_rush.start", json!({"puzzle": puzzle}));
    let (mut t, mut next) = (0, 0);
    loop {
        t += 16 + next as i64 % 2;
        while next < log.len() && log[next]["t_ms"].as_i64().unwrap() <= t {
            let at = log[next]["t_ms"].as_i64().unwrap();
            state = go(puzzle, &state, log[next]["value"].clone(), at);
            next += 1;
        }
        let out = ok(
            "lane_rush.move",
            json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
        );
        state = out["state"].clone();
        if out["finished"] == true {
            return state;
        }
    }
}

#[test]
fn the_computer_drives_the_whole_play_and_a_phone_playing_its_log_ends_in_the_same_state() {
    let cases = [
        (1, json!({})),
        (2, json!({})),
        (3, json!({"max_speed": 60_000, "speed_up": 3_000})),
        (
            4,
            json!({"speed": 30_000, "speed_up": 0, "max_speed": 30_000}),
        ),
        (5, json!({"play_s": 120})),
    ];
    for (seed, settings) in cases {
        let puzzle = make(seed, settings.clone());
        let solved = ok("lane_rush.solve", json!({"puzzle": puzzle}));
        let log = solved["taps"].as_array().unwrap();
        assert!(log.len() <= 1_500, "{} inputs", log.len());
        assert_eq!(
            solved["result"]["ended"], "time",
            "seed {seed} {settings}: {}",
            solved["result"]
        );
        let checked = ok("lane_rush.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(checked["result"], solved["result"]);
        assert_eq!(checked["bad_log"], Value::Null);
        assert_eq!(
            by_frames(&puzzle, log),
            checked["state"],
            "seed {seed} {settings}"
        );
        println!(
            "seed {seed} {settings}: {} ({} inputs)",
            solved["result"],
            log.len()
        );
    }
}
