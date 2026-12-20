//! Rhythm (src/rhythm.rs): the computer taps every circle at its perfect moment and its log replays the same;
//! a game with no input ends on the third circle left alone; known inputs give known results (the windows, the
//! circle's edge, the order, the lives); the beat comes quicker and quicker; and a phone's frame-by-frame play and
//! the server's replay of its log end in the same state.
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
    ok("rhythm.make", json!({"seed": seed, "settings": settings}))
}

/// A puzzle's number.
fn num(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// Circle `n`: the play's ms of its beat and its place.
fn circle(puzzle: &Value, n: usize) -> (i64, i64, i64) {
    let c = &puzzle["circles"][n];
    (num(c, "at"), num(c, "x"), num(c, "y"))
}

/// The clock's ms (the first 1,000 are "get ready") when circle `n`'s ring touches its edge.
fn hit(puzzle: &Value, n: usize) -> i64 {
    1_000 + circle(puzzle, n).0 + num(puzzle, "ring_ms")
}

/// A tap at a place: the input.
fn tap(x: i64, y: i64) -> i64 {
    x + y * 10_000
}

/// A tap in the middle of circle `n`.
fn on(puzzle: &Value, n: usize) -> i64 {
    let (_, x, y) = circle(puzzle, n);
    tap(x, y)
}

/// A play of `inputs` (`(clock ms, value)`), the phone stopping at `end_ms`: its facts.
fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("rhythm.check", json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

/// A play's points, perfects, goods and misses.
fn counts(r: &Value) -> (i64, i64, i64, i64) {
    (
        num(r, "points"),
        num(r, "perfects"),
        num(r, "goods"),
        num(r, "misses"),
    )
}

#[test]
fn the_computer_taps_every_circle_at_its_perfect_moment_and_its_log_replays_the_same() {
    for seed in 1..=4 {
        let puzzle = make(seed, json!({}));
        let circles = puzzle["circles"].as_array().unwrap().len();
        assert!(
            (85..=110).contains(&circles),
            "seed {seed}: {circles} circles"
        );
        let solved = ok("rhythm.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let checked = ok("rhythm.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(checked["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "{r}");
        assert_eq!(counts(r), (3 * circles as i64, circles as i64, 0, 0), "{r}");
        // one tap for each circle, in its middle, at the moment of its ring
        assert_eq!(taps.len(), circles);
        for (n, t) in taps.iter().enumerate() {
            assert_eq!(num(t, "t_ms"), hit(&puzzle, n), "seed {seed} circle {n}");
            assert_eq!(num(t, "value"), on(&puzzle, n));
        }
    }
}

#[test]
fn the_beat_comes_quicker_and_quicker_and_the_places_keep_apart() {
    for seed in 1..=5 {
        let puzzle = make(seed, json!({}));
        let n = puzzle["circles"].as_array().unwrap().len();
        let at: Vec<i64> = (0..n).map(|i| circle(&puzzle, i).0).collect();
        // the first beat is a beat in; each beat is a whole number of ticks, and the tempo 800 ms a beat at
        // the start, 6 ms shorter each second, 450 at the quickest
        assert_eq!(at[0], 800);
        let gaps: Vec<i64> = at.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!((gaps[0], gaps[n - 2]), (795, 450), "seed {seed}");
        assert!(gaps.iter().all(|g| g % 5 == 0 && *g >= 450));
        assert!(
            gaps.windows(2).all(|w| w[1] <= w[0]),
            "seed {seed}: {gaps:?}"
        );
        // the last circle can still be settled before the play ends
        assert!(at[n - 1] + 800 + 160 < 60_000);
        // whole discs in the field, a jump from one to the next of 280 to 700 units, clear of the four before
        let d2 = |a: usize, b: usize| {
            let ((_, ax, ay), (_, bx, by)) = (circle(&puzzle, a), circle(&puzzle, b));
            (ax - bx).pow(2) + (ay - by).pow(2)
        };
        for i in 0..n {
            let (_, x, y) = circle(&puzzle, i);
            assert!(
                (140..=860).contains(&x) && (140..=1_460).contains(&y),
                "seed {seed}: {x}, {y}"
            );
            if i > 0 {
                assert!(
                    (280 * 280..=700 * 700).contains(&d2(i, i - 1)),
                    "seed {seed} circle {i}"
                );
            }
            for j in i.saturating_sub(4)..i {
                assert!(d2(i, j) >= 280 * 280, "seed {seed}: circles {j} and {i}");
            }
        }
    }
    // settings are held to what plays, and a steady tempo has one beat
    let wild = make(
        5,
        json!({"beat_ms": 5, "min_beat_ms": 9_999, "ring_ms": 1, "perfect_ms": 0, "good_ms": 9_999, "lives": 0}),
    );
    let got = ["ring_ms", "perfect_ms", "good_ms", "lives"].map(|k| num(&wild, k));
    assert_eq!(got, [300, 5, 500, 1]);
    assert_eq!(circle(&wild, 1).0 - circle(&wild, 0).0, 300);
}

#[test]
fn a_game_with_no_input_ends_on_the_third_circle_left_alone() {
    let puzzle = make(3, json!({}));
    let r = played(&puzzle, &[], 60_000);
    assert_eq!(r["ended"], "out");
    assert_eq!(counts(&r), (0, 0, 0, 3));
    // the third circle is missed on the first tick past its Good window
    assert_eq!(num(&r, "ms"), circle(&puzzle, 2).0 + 800 + 160 + 5);
}

#[test]
fn a_tap_is_judged_by_how_far_it_is_from_the_perfect_moment() {
    let puzzle = make(3, json!({}));
    let at = hit(&puzzle, 0);
    let first = on(&puzzle, 0);
    // (the tap's offset from the perfect moment, the points, perfects, goods and misses it leaves)
    for (off, want) in [
        (0, (3, 1, 0, 0)),
        (-70, (3, 1, 0, 0)),
        (70, (3, 1, 0, 0)),
        (-75, (1, 0, 1, 0)),
        (75, (1, 0, 1, 0)),
        (-160, (1, 0, 1, 0)),
        (160, (1, 0, 1, 0)),
        // too early: the circle is missed; too late: it was missed a tick before, and the tap is on the next
        (-165, (0, 0, 0, 1)),
        (165, (0, 0, 0, 2)),
    ] {
        let r = played(&puzzle, &[(at + off, first)], at + off + 50);
        assert_eq!(counts(&r), want, "offset {off}: {r}");
        assert_eq!(r["ended"], "stopped");
    }
    // a circle too early is settled: the next one is the one tapped on its own moment
    let r = played(
        &puzzle,
        &[(at - 165, first), (hit(&puzzle, 1), on(&puzzle, 1))],
        hit(&puzzle, 1) + 50,
    );
    assert_eq!(counts(&r), (3, 1, 0, 1));
}

#[test]
fn a_tap_counts_inside_the_circles_edge_only() {
    let puzzle = make(3, json!({}));
    let at = hit(&puzzle, 0);
    let (_, x, y) = circle(&puzzle, 0);
    assert_eq!(num(&puzzle, "r"), 120);
    for (dx, dy, want) in [
        (-119, 0, (3, 1, 0, 0)),
        (0, 120, (3, 1, 0, 0)),
        (-121, 0, (0, 0, 0, 1)),
        (85, 85, (0, 0, 0, 1)),
        (84, 84, (3, 1, 0, 0)),
    ] {
        let r = played(&puzzle, &[(at, tap(x + dx, y + dy))], at + 50);
        assert_eq!(counts(&r), want, "({dx}, {dy}): {r}");
    }
    // a tap off the field, or a number that is no place, changes nothing
    let r = played(
        &puzzle,
        &[
            (at, 1_500 + 100 * 10_000),
            (at + 5, 100 + 1_600 * 10_000),
            (at + 10, -7),
        ],
        at + 50,
    );
    assert_eq!(counts(&r), (0, 0, 0, 0));
    assert_eq!(r["ended"], "stopped");
}

#[test]
fn the_circles_are_settled_in_order_and_a_tap_with_none_to_take_it_is_a_miss() {
    let puzzle = make(3, json!({}));
    // the second circle is there before the first one's moment, but the first is the one that takes a tap
    let early = 1_000 + circle(&puzzle, 1).0;
    assert!(early < hit(&puzzle, 0));
    let r = played(
        &puzzle,
        &[(early, on(&puzzle, 1)), (hit(&puzzle, 0), on(&puzzle, 0))],
        hit(&puzzle, 0) + 50,
    );
    assert_eq!(counts(&r), (3, 1, 0, 1));
    // before the first beat there is no circle: a tap there is a miss too
    let r = played(&puzzle, &[(1_100, on(&puzzle, 0))], 1_200);
    assert_eq!(counts(&r), (0, 0, 0, 1));
}

#[test]
fn the_lives_are_the_puzzles_and_the_last_miss_ends_it() {
    let puzzle = make(3, json!({}));
    assert_eq!(num(&puzzle, "lives"), 3);
    let stray = tap(500, 800);
    let r = played(&puzzle, &[(1_100, stray), (1_200, stray)], 1_300);
    assert_eq!(
        (num(&r, "misses"), r["ended"].as_str()),
        (2, Some("stopped"))
    );
    let r = played(
        &puzzle,
        &[(1_100, stray), (1_200, stray), (1_300, stray)],
        1_400,
    );
    assert_eq!((num(&r, "misses"), r["ended"].as_str()), (3, Some("out")));
    assert_eq!(num(&r, "ms"), 300);
    let one = make(3, json!({"lives": 1}));
    let r = played(&one, &[(1_100, stray)], 1_400);
    assert_eq!((num(&r, "misses"), r["ended"].as_str()), (1, Some("out")));
}

#[test]
fn a_settled_circle_leaves_a_mark_that_fades() {
    let puzzle = make(3, json!({}));
    let (_, x, y) = circle(&puzzle, 0);
    let at = hit(&puzzle, 0);
    let go = |state: &Value, mv: Value, t: i64| {
        let out = ok(
            "rhythm.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
        );
        out["state"].clone()
    };
    let start = ok("rhythm.start", json!({"puzzle": puzzle}));
    let shown = go(&start, Value::Null, at - 100);
    assert_eq!(shown["game"]["shown"], 1);
    assert_eq!(shown["game"]["marks"], json!([]));
    let tapped = go(&shown, json!(on(&puzzle, 0)), at);
    assert_eq!(tapped["game"]["shown"], 2);
    // a Perfect is 2
    assert_eq!(
        tapped["game"]["marks"],
        json!([{"x": x, "y": y, "res": 2, "ms": at - 1_000}])
    );
    assert_eq!(tapped["game"]["low"], 1);
    let later = go(&tapped, Value::Null, at + 395);
    assert_eq!(later["game"]["marks"].as_array().unwrap().len(), 1);
    let gone = go(&later, Value::Null, at + 400);
    assert_eq!(gone["game"]["marks"], json!([]));
    // a circle left alone is a miss (3) at its own place
    let (_, x1, y1) = circle(&puzzle, 1);
    let missed = go(&gone, Value::Null, hit(&puzzle, 1) + 165);
    assert_eq!(
        missed["game"]["marks"],
        json!([{"x": x1, "y": y1, "res": 3, "ms": hit(&puzzle, 1) + 165 - 1_000}])
    );
}

#[test]
fn a_phones_frames_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("rhythm.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    let mut state = ok("rhythm.start", json!({"puzzle": puzzle}));
    let (mut next, mut t) = (0, 0);
    loop {
        t += 16;
        // the inputs made since the last frame, each at its own clock
        while next < taps.len() && taps[next]["t_ms"].as_i64().unwrap() <= t {
            let moved = ok(
                "rhythm.move",
                json!({"puzzle": puzzle, "state": state, "move": taps[next]["value"], "elapsed_ms": taps[next]["t_ms"]}),
            );
            state = moved["state"].clone();
            next += 1;
        }
        let frame = ok(
            "rhythm.move",
            json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
        );
        state = frame["state"].clone();
        if frame["finished"] == true {
            break;
        }
    }
    let checked = ok("rhythm.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked["state"], state);
    assert_eq!(checked["bad_log"], Value::Null);
    assert_eq!(
        checked["result"],
        ok("rhythm.result", json!({"puzzle": puzzle, "state": state}))
    );
}
