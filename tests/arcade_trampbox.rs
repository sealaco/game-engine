//! Trampbox (src/trampbox.rs): the tiles laid from the seed, the hops, the ball's slide, the landing
//! and its Perfects, and the computer's play. What every arcade game shares (the replay, the clock, the live
//! calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// The field's width (units).
const W: i64 = 1_000;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn fails(fn_name: &str, args: Value) -> bool {
    call(&json!({"fn": fn_name, "args": args}).to_string()).contains("\"error\"")
}

fn make(seed: u64, settings: Value) -> Value {
    ok("trampbox.make", json!({"seed": seed, "settings": settings}))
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
    ok("trampbox.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

/// A block `n` of the puzzle: its middle and width.
fn block(puzzle: &Value, n: usize) -> (i64, i64) {
    (
        int(&puzzle["blocks"][n], "x"),
        int(&puzzle["blocks"][n], "w"),
    )
}

#[test]
fn the_blocks_are_laid_from_the_seed_narrower_and_each_across_within_the_balls_reach() {
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        let blocks = puzzle["blocks"].as_array().unwrap();
        // flights at the shortest (120), a few more and the one the ball starts on
        assert_eq!(blocks.len(), 124, "seed {seed}");
        // the first three tiles straight ahead of the one the ball starts on
        for n in 0..=3 {
            assert_eq!(
                block(&puzzle, n),
                (W / 2, 340 - 4 * n as i64),
                "seed {seed}"
            );
        }
        for n in 1..blocks.len() {
            let (x, w) = block(&puzzle, n);
            assert_eq!(w, (340 - 4 * n as i64).max(150), "seed {seed}: block {n}");
            assert!(
                x - w / 2 >= 0 && x + w / 2 <= W,
                "seed {seed}: block {n} off the field"
            );
            if n <= 3 {
                continue;
            }
            // across by 90 to 560 units; the ball slides 20 units a tick, 7/10 of the hop (the hops
            // are 200 ticks, 10 ms or 2 ticks shorter each, to 100) at most
            let across = (x - block(&puzzle, n - 1).0).abs();
            let flight = (1_000 - 10 * (n as i64 - 1)).max(500) / 5;
            assert!(
                (90..=560).contains(&across) && across <= 20 * flight * 7 / 10,
                "seed {seed}: block {n} is {across} across"
            );
        }
    }
}

#[test]
fn a_ball_nobody_steers_lands_the_straight_tiles_then_misses() {
    for seed in 1..=8 {
        let r = played(&make(seed, json!({})), &[], 70_000);
        // straight in the middle, a Perfect each, until a tile is too far across
        assert_eq!(r["ended"], "missed", "seed {seed}: {r}");
        assert!(int(&r, "best") >= 3, "seed {seed}: {r}");
    }
}

#[test]
fn the_ball_slides_to_where_it_is_sent_at_its_own_pace_and_what_is_off_the_field_is_held() {
    let puzzle = make(2, json!({}));
    // sent at the play's 5 ms: 20 units a tick (4,000 a second), 10 ticks by 55 ms
    let state = checked(&puzzle, &[(1_005, 800)], 1_055)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "to")), (700, 800));
    let state = checked(&puzzle, &[(1_005, 800)], 2_000)["state"]["game"].clone();
    assert_eq!(int(&state, "x"), 800);
    // held to the field, a negative number left out
    let state = checked(&puzzle, &[(1_005, 5_000)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), W - 1);
    let state = checked(&puzzle, &[(1_005, 0)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), 0);
    let state = checked(&puzzle, &[(1_005, -7)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), W / 2);
}

#[test]
fn the_ball_lands_when_its_middle_is_over_the_tile_and_near_its_middle_is_a_perfect() {
    let puzzle = make(3, json!({}));
    let (x, w) = block(&puzzle, 1);
    let landing = |at: i64| played(&puzzle, &[(1_005, at)], 2_100);
    let of = |r: &Value| {
        (
            r["ended"].as_str().map(String::from),
            int(r, "bounces"),
            int(r, "perfects"),
        )
    };
    // a sixth of the tile's width each side of its middle is a Perfect; to its edge, a landing
    let perfect = w / 6;
    assert_eq!(of(&landing(x + perfect)), (Some("stopped".into()), 1, 1));
    assert_eq!(
        of(&landing(x - perfect - 1)),
        (Some("stopped".into()), 1, 0)
    );
    assert_eq!(of(&landing(x + w / 2)), (Some("stopped".into()), 1, 0));
    assert_eq!(of(&landing(x + w / 2 + 1)), (Some("missed".into()), 0, 0));
    // what the last landing was, for the screen
    let state = checked(&puzzle, &[(1_005, x)], 2_100)["state"]["game"].clone();
    assert_eq!((int(&state, "landed"), int(&state, "combo")), (2, 1));
    let state = checked(&puzzle, &[(1_005, x + w / 2)], 2_100)["state"]["game"].clone();
    assert_eq!((int(&state, "landed"), int(&state, "combo")), (1, 0));
}

#[test]
fn a_hop_rises_over_an_arc_to_the_next_tile_and_the_next_is_quicker() {
    let puzzle = make(4, json!({}));
    let at = |end: i64| checked(&puzzle, &[], end)["state"]["game"].clone();
    // 0.5 s into the 1 s hop: the arc's top, 300 units over the tiles
    let half = at(1_500);
    assert_eq!((int(&half, "air"), int(&half, "flight")), (100, 200));
    assert_eq!(int(&half, "y"), 300);
    // at the landing the ball is on the tile, a hop counted, its next one 10 ms shorter
    let landed = at(2_000);
    assert_eq!(
        (
            int(&landed, "bounces"),
            int(&landed, "air"),
            int(&landed, "y")
        ),
        (1, 0, 0)
    );
    assert_eq!(int(&landed, "flight"), 198);
}

#[test]
fn the_computer_steers_the_whole_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=20 {
        let puzzle = make(seed, json!({}));
        let solved = ok("trampbox.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("trampbox.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        // bounces 1 s, 0.99 s... 0.51 s long (50 of them: 37.75 s), then 44 of 0.5 s by 59.75 s
        assert_eq!(
            (r["ended"].as_str(), int(r, "bounces")),
            (Some("time"), 94),
            "seed {seed}: {r}"
        );
        // dead on each tile's middle: a Perfect every hop
        assert_eq!(
            (int(r, "perfects"), int(r, "best")),
            (94, 94),
            "seed {seed}: {r}"
        );
        // one input a bounce, and the first
        assert!(taps.len() <= 96, "seed {seed}: {} inputs", taps.len());
        // the flights end at 0.5 s and the blocks at 150 wide
        let game = &back["state"]["game"];
        assert_eq!(int(game, "flight"), 100);
        assert_eq!(block(&puzzle, 94).1, 150);
    }
}

#[test]
fn the_computer_makes_it_on_a_slower_slide_and_quicker_bounces_too() {
    let settings = json!({
        "steer": 1_000, "bounce_ms": 800, "min_bounce_ms": 400, "quicker_ms": 20,
        "block_w": 300, "min_block_w": 100, "shrink": 6
    });
    for seed in 1..=6 {
        let puzzle = make(seed, settings.clone());
        let r = ok("trampbox.solve", json!({"puzzle": puzzle}))["result"].clone();
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        // 800, 780... 420 ms: 20 bounces to 12.2 s, then 400 ms ones
        assert_eq!(
            int(&r, "bounces"),
            20 + (60_000 - 12_200) / 400,
            "seed {seed}: {r}"
        );
    }
    // settings out of range are held to what plays
    let held = make(
        1,
        json!({"steer": 1, "min_bounce_ms": 1, "block_w": 9_999, "play_s": 1}),
    );
    assert_eq!(
        (
            int(&held, "steer"),
            int(&held, "min_bounce_ms"),
            int(&held, "play_s")
        ),
        (1_000, 400, 10)
    );
    assert_eq!(block(&held, 0).1, 400);
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let solved = ok("trampbox.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        // a frame every 16 or 17 ms: each input of the play goes in at the first frame after its time
        let mut state = ok("trampbox.start", json!({"puzzle": puzzle}));
        let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
        loop {
            t += 16 + t / 16 % 2;
            let mv = taps
                .get(next)
                .filter(|tap| int(tap, "t_ms") <= t)
                .map(|tap| int(tap, "value"));
            next += usize::from(mv.is_some());
            let out = ok(
                "trampbox.move",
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
        let back = ok("trampbox.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(back["state"], state, "seed {seed}");
        assert_eq!(back["bad_log"], Value::Null);
        assert_eq!(state["ended"], "time", "seed {seed}");
    }
}

#[test]
fn a_state_that_doesnt_fit_the_puzzle_is_refused() {
    let puzzle = make(1, json!({}));
    let start = ok("trampbox.start", json!({"puzzle": puzzle}));
    for (key, value) in [
        ("x", 5_000),
        ("air", 201),
        ("flight", 7),
        ("bounces", 9_999),
        ("combo", 1),
        ("landed", 3),
    ] {
        let mut state = start.clone();
        state["game"][key] = json!(value);
        assert!(
            fails(
                "trampbox.move",
                json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000})
            ),
            "{key}"
        );
    }
}
