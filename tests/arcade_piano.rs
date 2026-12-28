//! Piano (src/piano.rs): the tiles are a song's notes in time (long tiles for long notes, rests after
//! short ones), the song plays again faster each time; the computer taps every tile in time and its log
//! replays the same; the board waits for the first tile's tap, then a tile slipping past the bottom
//! ends it; taps count in order only, a tapped tile or a later one is let be, the empty board ends it; a phone's frame-by-frame
//! play and the server's replay of its log end in the same state. Endless: the tempo climbs past the
//! minute's and the play goes on until a miss, the state as small.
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

fn endless(seed: u64) -> Value {
    ok(
        "piano.make",
        json!({"seed": seed, "settings": {"endless": true}}),
    )
}

/// A list of numbers of the puzzle.
fn list(puzzle: &Value, key: &str) -> Vec<i64> {
    puzzle[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_i64().unwrap())
        .collect()
}

/// The lane of a tile's bit (0 the left).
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

/// Row `n`'s top (units) `ms` after the first tap, while the song plays the first time.
fn top_at(puzzle: &Value, n: i64, ms: i64) -> i64 {
    let speed = list(puzzle, "speeds")[0];
    1_600 - 400 - n * 400 + speed * ms / 1_000
}

#[test]
fn the_tiles_are_the_songs_notes_in_time_and_it_plays_again_faster() {
    let mut songs = std::collections::BTreeSet::new();
    for seed in 1..=12 {
        let p = make(seed);
        songs.insert(p["song"].as_i64().unwrap());
        let (rows, lens, pitch) = (list(&p, "rows"), list(&p, "lens"), list(&p, "pitch"));
        assert!(rows.len() == lens.len() && rows.len() == pitch.len());
        let mut last_lane = -1;
        let mut i = 0;
        while i < rows.len() {
            let (row, len) = (rows[i], lens[i]);
            // a tile in one lane, its note and its rows; the rows it takes, and a rest's, hold none
            assert!(
                row.count_ones() == 1 && (1..=6).contains(&len) && pitch[i] > 0,
                "{seed} {i}"
            );
            assert_ne!(lane_of(row), last_lane, "{seed} {i}: the same lane twice");
            last_lane = lane_of(row);
            i += 1;
            while i < rows.len() && rows[i] == 0 {
                assert!(lens[i] == 0 && pitch[i] == 0);
                i += 1;
            }
        }
        // the melody again each time the song plays (its lanes are new)
        let n = p["loop_rows"].as_i64().unwrap() as usize;
        assert_eq!(pitch[..n], pitch[n..2 * n], "seed {seed}");
        // each time 12% faster, held at twice the song's tempo
        let speeds = list(&p, "speeds");
        assert!(speeds.len() >= 2, "seed {seed}: {speeds:?}");
        for w in speeds.windows(2) {
            assert!(
                w[1] >= w[0] && w[1] <= w[0] * 113 / 100 + 1,
                "seed {seed}: {speeds:?}"
            );
        }
        assert!(
            speeds.iter().all(|&s| s <= speeds[0] * 2),
            "seed {seed}: {speeds:?}"
        );
    }
    assert!(songs.len() >= 4, "{songs:?}");
    // settings are held to what plays
    let wild = ok(
        "piano.make",
        json!({"seed": 5, "settings": {"tempo": 5, "max_tempo": 99_999}}),
    );
    let tame = ok("piano.make", json!({"seed": 5, "settings": {"tempo": 50}}));
    assert_eq!(list(&wild, "speeds")[0], list(&tame, "speeds")[0]);
}

#[test]
fn the_computer_taps_every_tile_in_time_and_its_log_replays_the_same() {
    for seed in 1..=6 {
        let puzzle = make(seed);
        let solved = ok("piano.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let checked = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(checked["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "{r}");
        // every input found a tile, and the log is well within La Promo's 1,500
        assert_eq!(r["tiles"].as_i64().unwrap(), taps.len() as i64, "{r}");
        assert!((60..=1_500).contains(&taps.len()), "{r}");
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
fn the_board_waits_for_the_first_tap_then_a_tile_slipping_past_the_bottom_ends_it() {
    let puzzle = make(3);
    // no tap: the first tile waits on the bottom row the whole minute
    let r = played(&puzzle, &[], 70_000);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(0), Some("time"))
    );
    // tapped 5 s in, and nothing more: the next tile, `next` rows up, slips past the bottom (its top
    // there) once the board has moved `next + 1` rows at the song's speed
    let rows = list(&puzzle, "rows");
    let next = (1..rows.len()).find(|&i| rows[i] != 0).unwrap() as i64;
    let r = played(&puzzle, &[(5_000, tap(lane_of(rows[0]), 1_400))], 60_000);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("slip"))
    );
    let speed = list(&puzzle, "speeds")[0];
    let ms = r["ms"].as_i64().unwrap();
    let due = 5_000 - 1_000 + (next + 1) * 400 * 1_000 / speed;
    assert!((due - 10..=due + 10).contains(&ms), "{r}, due {due}");
}

#[test]
fn taps_count_in_order_and_the_empty_board_ends_it() {
    let puzzle = make(3);
    let rows = list(&puzzle, "rows");
    let first = lane_of(rows[0]);
    let second_row = (1..rows.len()).find(|&i| rows[i] != 0).unwrap() as i64;
    let second = lane_of(rows[second_row as usize]);
    let empty = (0..4).find(|&lane| lane != first).unwrap();
    // the first tile's middle; the second's before the first tap, and 10 ms after it
    let at = 1_100;
    let y1 = top_at(&puzzle, 0, 0) + 200;
    let y2 = top_at(&puzzle, second_row, 10) + 200;
    let y2_still = top_at(&puzzle, second_row, 0) + 200;
    assert!(y2_still > 0, "the second tile is on the board");
    let r = played(&puzzle, &[(at, tap(first, y1))], at + 50);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("stopped"))
    );
    // the same tile again, or the second before the first: let be
    let r = played(
        &puzzle,
        &[(at, tap(first, y1)), (at + 10, tap(first, y1))],
        at + 50,
    );
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("stopped"))
    );
    let r = played(
        &puzzle,
        &[(at, tap(second, y2_still)), (at + 10, tap(first, y1))],
        at + 50,
    );
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("stopped"))
    );
    let r = played(
        &puzzle,
        &[(at, tap(first, y1)), (at + 10, tap(second, y2))],
        at + 50,
    );
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(2), Some("stopped"))
    );
    // a lane with no tile, or the board below the first row: wrong
    for inputs in [
        vec![(at, tap(empty, y1))],
        vec![(at, tap(first, (y1 + 300).min(1_600)))],
    ] {
        let r = played(&puzzle, &inputs, at + 50);
        assert_eq!(
            (r["tiles"].as_i64(), r["ended"].as_str()),
            (Some(0), Some("wrong")),
            "{inputs:?}"
        );
    }
    // a tap off the field, or a number that is no place, changes nothing
    let off = 1_500 + 1_000 * 10_000;
    let r = played(&puzzle, &[(at, off), (at + 5, -7)], at + 50);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(0), Some("stopped"))
    );
}

#[test]
fn a_long_tile_counts_once_wherever_it_is_tapped() {
    // a play whose song has long tiles
    let (puzzle, long) = (1..40)
        .find_map(|seed| {
            let p = make(seed);
            let at = list(&p, "lens").iter().position(|&l| l >= 3)?;
            Some((p, at))
        })
        .expect("a song with long tiles");
    let rows = list(&puzzle, "rows");
    let before = rows[..long].iter().filter(|&&r| r != 0).count();
    let solved = ok("piano.solve", json!({"puzzle": puzzle}));
    let whole = solved["result"].clone();
    let taps = solved["taps"].as_array().unwrap().clone();
    // the computer taps the long tile in its first row: a tap a row higher, on the tile, the same
    let t = taps[before]["t_ms"].as_i64().unwrap();
    let higher = taps[before]["value"].as_i64().unwrap() - 400 * 10_000;
    let mut again = taps.clone();
    again.insert(
        before + 1,
        json!({"t_ms": t + 5, "cell": 0, "value": higher}),
    );
    let r = ok("piano.check", json!({"puzzle": puzzle, "taps": again}))["result"].clone();
    assert_eq!(r, whole);
    let mut up = taps.clone();
    up[before] = json!({"t_ms": t, "cell": 0, "value": higher});
    let r = ok("piano.check", json!({"puzzle": puzzle, "taps": up}))["result"].clone();
    assert_eq!(r, whole);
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

#[test]
fn endless_climbs_past_the_minutes_tempo_and_goes_on() {
    let puzzle = endless(7);
    assert_eq!(
        (puzzle["endless"].as_bool(), puzzle["play_s"].as_i64()),
        (Some(true), Some(600))
    );
    let speeds = list(&puzzle, "speeds");
    let top = *speeds.last().unwrap();
    assert!(
        top > speeds[0] * 2 && top <= speeds[0] * 260 / 100 + 1,
        "{speeds:?}"
    );
    // the minute's tiles are the endless play's first
    let minute = list(&make(7), "rows");
    assert_eq!(&list(&puzzle, "rows")[..minute.len()], &minute[..]);
    let solved = ok("piano.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    let r = &solved["result"];
    // the computer taps every tile until a log is full (1,500 inputs, the most a replay reads: a
    // phone's live play has no such end), well past the minute
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1_500), Some("slip")),
        "{r}"
    );
    assert!(r["ms"].as_i64().unwrap() > 120_000, "{r}");
    let checked = ok("piano.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked["result"], solved["result"]);
    // the state holds the rows still in play only
    assert!(checked["state"]["game"]["ahead"].as_array().unwrap().len() <= 6);
}

#[test]
fn endless_ends_at_the_first_miss() {
    let puzzle = endless(3);
    let first = lane_of(list(&puzzle, "rows")[0]);
    let r = played(&puzzle, &[(1_100, tap(first, 1_400))], 600_000);
    assert_eq!(
        (r["tiles"].as_i64(), r["ended"].as_str()),
        (Some(1), Some("slip"))
    );
    let r = played(&puzzle, &[(1_100, tap((first + 1) % 4, 1_400))], 600_000);
    assert_eq!(r["ended"], "wrong", "{r}");
}

#[test]
fn a_given_song_plays_its_notes_with_two_tiles_where_asked() {
    let notes = json!([[60, 1, 1], [64, 2, 2], [67, 4, 1], [72, 1, 2]]);
    let song = json!({"rows_a_minute": 240, "notes": notes});
    let puzzle = ok(
        "piano.make",
        json!({"seed": 5, "settings": {"endless": true, "song": song}}),
    );
    assert_eq!(puzzle["loop_rows"], 8);
    assert_eq!(puzzle["song"], 255);
    let (rows, pitch) = (list(&puzzle, "rows"), list(&puzzle, "pitch"));
    assert_eq!(&pitch[..9], &[60, 64, 0, 67, 0, 0, 0, 72, 60]);
    let count: Vec<u32> = rows[..9].iter().map(|r| r.count_ones()).collect();
    assert_eq!(count, [1, 2, 0, 1, 0, 0, 0, 2, 1]);

    // both tiles of a pair are to be tapped: the computer's play goes on, one tap on the pair does not
    let short = ok(
        "piano.make",
        json!({"seed": 5, "settings": {"play_s": 20, "song": song}}),
    );
    let solved = ok("piano.solve", json!({"puzzle": short}));
    assert_eq!(solved["result"]["ended"], "time", "{}", solved["result"]);
    let taps = solved["taps"].as_array().unwrap();
    let missed: Vec<Value> = taps.iter().enumerate().filter(|(i, _)| *i != 2).map(|(_, t)| t.clone()).collect();
    let checked = ok("piano.check", json!({"puzzle": short, "taps": missed}));
    assert_eq!(checked["result"]["ended"], "slip");
}
