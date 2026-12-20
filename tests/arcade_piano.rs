//! Piano (src/piano.rs): the computer taps every tile in time and its log replays the same; a game
//! with no input ends when the first tile slips past the bottom; known inputs give known results; and a
//! phone's frame-by-frame play and the server's replay of its log end in the same state. Endless: the
//! rows speed up past the minute's top speed and the play goes on until a miss, the state as small.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64) -> Value {
    ok("piano.make", json!({"seed": seed, "settings": {}}))
}

/// The rows of a puzzle: a bit for each lane that holds a tile.
fn masks(puzzle: &Value) -> Vec<i64> {
    puzzle["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_i64().unwrap())
        .collect()
}

/// The lane of a one-tile row (0 the left).
fn lane_of(mask: i64) -> i64 {
    i64::from(mask.trailing_zeros())
}

/// A tap in the middle of `lane`, `y` units down the field: the input.
fn tap(lane: i64, y: i64) -> i64 {
    lane * 250 + 125 + y * 10_000
}

/// A play of `inputs` (`(clock ms, value)`), the phone stopping at `end_ms`: its facts.
fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("piano.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

#[test]
fn the_computer_taps_every_tile_in_time_and_its_log_replays_the_same() {
    for seed in 1..=4 {
        let puzzle = make(seed);
        let solved = ok("piano.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let checked = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(checked["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "{r}");
        // every input found a tile, and the log is well within La Promo's 1,500
        assert_eq!(r["tiles"].as_i64().unwrap(), taps.len() as i64, "{r}");
        assert!((150..=1_500).contains(&taps.len()), "{r}");
        // faster over time: more tiles in the play's second half than in its first
        let late = taps
            .iter()
            .filter(|t| t["t_ms"].as_i64().unwrap() >= 31_000)
            .count();
        assert!(
            late > taps.len() - late,
            "seed {seed}: {late} of {}",
            taps.len()
        );
    }
}

#[test]
fn rows_hold_one_tile_or_two_and_the_first_rows_one() {
    let rows = masks(&make(5));
    assert!(rows.len() > 250);
    assert!(rows[..3].iter().all(|r| r.count_ones() == 1));
    assert!(
        rows.iter()
            .all(|r| (1..16).contains(r) && r.count_ones() <= 2)
    );
    let doubles = rows.iter().filter(|r| r.count_ones() == 2).count();
    assert!(
        doubles > 10 && doubles < rows.len() / 3,
        "{doubles} of {}",
        rows.len()
    );
    // never four tiles in two rows
    assert!(
        rows.windows(2)
            .all(|w| w[0].count_ones() + w[1].count_ones() < 4)
    );
    let none = ok("piano.make", json!({"seed": 5, "settings": {"double": 0}}));
    assert!(masks(&none).iter().all(|r| r.count_ones() == 1));
    // settings are held to what plays
    let wild = ok(
        "piano.make",
        json!({"seed": 5, "settings": {"speed": 5, "max_speed": 99_999}}),
    );
    assert_eq!(
        (wild["speed"].as_i64(), wild["max_speed"].as_i64()),
        (Some(100), Some(3_000))
    );
}

#[test]
fn a_game_with_no_input_ends_when_the_first_row_slips_past_the_bottom() {
    let r = played(&make(3), &[], 60_000);
    assert_eq!(r["ended"], "slip");
    assert_eq!(r["tiles"], 0);
    // the first row starts 800 units above the bottom: about 1.3 s at 600 units a second and more
    let ms = r["ms"].as_i64().unwrap();
    assert!((1_200..=1_400).contains(&ms), "{r}");
}

#[test]
fn a_tap_is_judged_where_the_tiles_are_at_its_clock() {
    let puzzle = make(3);
    let rows = masks(&puzzle);
    let (first, second) = (lane_of(rows[0]), lane_of(rows[1]));
    let empty = (0..4).find(|lane| rows[0] >> lane & 1 == 0).unwrap();
    // 100 ms into the play the rows have scrolled 60 units: row 0 spans y 860 to 1,260, row 1 460 to 860
    let at = 1_100;
    let r = played(&puzzle, &[(at, tap(first, 1_000))], at + 50);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("stopped"))
    );
    // the same tile again, a lane with no tile, and the board below the first row: each a wrong tap
    for (inputs, tiles) in [
        (
            vec![(at, tap(first, 1_000)), (at + 10, tap(first, 1_000))],
            1,
        ),
        (vec![(at, tap(empty, 1_000))], 0),
        (vec![(at, tap(first, 1_500))], 0),
    ] {
        let r = played(&puzzle, &inputs, at + 50);
        assert_eq!(
            (r["tiles"].as_i64(), r["ended"].as_str()),
            (Some(tiles), Some("wrong"))
        );
    }
    // a tile of the second row may go first
    let r = played(
        &puzzle,
        &[(at, tap(second, 700)), (at + 5, tap(first, 1_000))],
        at + 50,
    );
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(2), Some("stopped"))
    );
    // a tap off the field, or a number that is no place, changes nothing
    let off = 1_500 + 1_000 * 10_000;
    let r = played(&puzzle, &[(at, off), (at + 5, -7)], at + 50);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(0), Some("stopped"))
    );
}

#[test]
fn a_tile_left_alone_slips_past_the_bottom() {
    let puzzle = make(3);
    let first = lane_of(masks(&puzzle)[0]);
    let r = played(&puzzle, &[(1_100, tap(first, 1_000))], 60_000);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("slip"))
    );
    // the second row is gone at about 1.9 s
    let ms = r["ms"].as_i64().unwrap();
    assert!((1_800..=2_100).contains(&ms), "{r}");
}

#[test]
fn both_tiles_of_a_double_row_are_to_be_tapped() {
    let puzzle = make(2);
    let rows = masks(&puzzle);
    let solved = ok("piano.solve", json!({"puzzle": puzzle}));
    let whole = solved["result"]["tiles"].as_i64().unwrap();
    // the computer taps the rows in order, a row's lanes left to right: the first double row's second
    // tile comes right after the single rows before it and its own first
    let before = rows.iter().take_while(|r| r.count_ones() < 2).count();
    let mut taps = solved["taps"].as_array().unwrap().clone();
    taps.remove(before + 1);
    let r = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone();
    assert_eq!(r["ended"], "slip", "{r}");
    assert!(r["tiles"].as_i64().unwrap() < whole, "{r}");
}

#[test]
fn a_phones_frames_and_the_servers_replay_end_the_same() {
    let puzzle = make(2);
    let solved = ok("piano.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    let mut state = ok("piano.start", json!({"puzzle": puzzle}));
    let (mut next, mut t) = (0, 0);
    loop {
        t += 16;
        // the inputs made since the last frame, each at its own clock
        while next < taps.len() && taps[next]["t_ms"].as_i64().unwrap() <= t {
            let moved = ok(
                "piano.move",
                json!({"puzzle": puzzle, "state": state, "move": taps[next]["value"], "elapsed_ms": taps[next]["t_ms"]}),
            );
            state = moved["state"].clone();
            next += 1;
        }
        let frame = ok(
            "piano.move",
            json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
        );
        state = frame["state"].clone();
        if frame["finished"] == true {
            break;
        }
    }
    let checked = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked["state"], state);
    assert_eq!(checked["bad_log"], Value::Null);
    assert_eq!(
        checked["result"],
        ok("piano.result", json!({"puzzle": puzzle, "state": state}))
    );
}

fn endless(seed: u64) -> Value {
    ok(
        "piano.make",
        json!({"seed": seed, "settings": {"endless": true}}),
    )
}

#[test]
fn endless_speeds_up_past_the_minutes_top_speed_and_goes_on() {
    let puzzle = endless(7);
    assert_eq!(
        (
            puzzle["endless"].as_bool(),
            puzzle["play_s"].as_i64(),
            puzzle["max_speed"].as_i64()
        ),
        (Some(true), Some(600), Some(4_000))
    );
    // the minute's rows are the endless play's first rows
    let minute = masks(&make(7));
    assert_eq!(&masks(&puzzle)[..minute.len()], &minute[..]);
    let solved = ok("piano.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    let r = &solved["result"];
    // the computer taps every tile until a log is full (1,500 inputs, the most a replay reads: a
    // phone's live play has no such end), well past the minute and its top speed
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1_500), Some("slip")),
        "{r}"
    );
    assert!(r["ms"].as_i64().unwrap() > 180_000, "{r}");
    // its last taps come about ten rows a second: the rows near the top speed
    let last: Vec<i64> = taps
        .iter()
        .rev()
        .take(40)
        .map(|t| t["t_ms"].as_i64().unwrap())
        .collect();
    let span = last[0] - last[last.len() - 1];
    assert!(span < 4_000, "40 taps in {span} ms");
    let checked = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked["result"], solved["result"]);
    // the state holds the rows still in play only
    assert!(checked["state"]["game"]["ahead"].as_array().unwrap().len() <= 6);
}

#[test]
fn endless_ends_at_the_first_miss() {
    let puzzle = endless(3);
    let r = played(&puzzle, &[], 600_000);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(0), Some("slip"))
    );
    let first = lane_of(masks(&puzzle)[0]);
    let wrong = (first + 1) % 4;
    let r = played(&puzzle, &[(1_100, tap(wrong, 1_000))], 600_000);
    assert_eq!(r["ended"], "wrong", "{r}");
}

#[test]
fn a_tap_on_a_row_already_tapped_is_wrong() {
    let puzzle = make(2);
    let rows = masks(&puzzle);
    let first = lane_of(rows[0]);
    // the first row tapped, then tapped again: no tile left there
    let r = played(
        &puzzle,
        &[(1_100, tap(first, 1_000)), (1_150, tap(first, 1_000))],
        60_000,
    );
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("wrong")),
        "{r}"
    );
}
