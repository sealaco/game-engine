//! Magnet Mess (src/magnet_mess.rs): the rivals' way in, the magnet and its chain, the rips, and the
//! computer's play. What every arcade game shares (the replay, the clock, the live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// The field and a link of the chain (units).
const W: i64 = 10_000;
const H: i64 = 12_000;
const LINK: i64 = 220;
const NUTS: usize = 20;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok(
        "magnet_mess.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: the replay's state, the game's own part.
fn state_at(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("magnet_mess.check", json!({"puzzle": puzzle, "taps": taps}))["state"].clone()
}

/// The chain's nuts of a state, `[x, y]` each.
fn nuts_of(state: &Value) -> Vec<(i64, i64)> {
    state["game"]["nuts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n[0].as_i64().unwrap(), n[1].as_i64().unwrap()))
        .collect()
}

/// `puzzle` with these rivals only: `(at_ms, x, y)`, standing still when they come in.
fn with_rivals(puzzle: &Value, rivals: &[(i64, i64, i64)]) -> Value {
    let mut puzzle = puzzle.clone();
    puzzle["rivals"] = rivals
        .iter()
        .map(|&(at_ms, x, y)| json!({"at_ms": at_ms, "x": x, "y": y, "vx": 0, "vy": 0}))
        .collect();
    puzzle
}

#[test]
fn the_rivals_come_in_from_the_edge_two_first_and_one_more_every_ten_seconds() {
    for seed in 1..=10 {
        let puzzle = make(seed, json!({}));
        assert_eq!(
            (int(&puzzle, "w"), int(&puzzle, "h"), int(&puzzle, "nuts")),
            (W, H, 20)
        );
        let rivals = puzzle["rivals"].as_array().unwrap();
        let times: Vec<i64> = rivals.iter().map(|r| int(r, "at_ms")).collect();
        assert_eq!(times, [0, 0, 10_000, 20_000], "seed {seed}");
        for r in rivals {
            let (x, y) = (int(r, "x"), int(r, "y"));
            assert!(
                x == 400 || x == W - 400 || y == 400 || y == H - 400,
                "seed {seed}: ({x}, {y})"
            );
            assert!((400..=W - 400).contains(&x) && (400..=H - 400).contains(&y));
            // it sets off at its pace (6 a tick at the start, 12 by the last), toward the inside
            let (vx, vy) = (int(r, "vx"), int(r, "vy"));
            assert!(
                vx.abs() <= 12 && vy.abs() <= 12 && (vx, vy) != (0, 0),
                "seed {seed}: ({vx}, {vy})"
            );
        }
    }
    // more of them on ask, to the most there are
    let many = make(1, json!({"rivals": 3, "more_s": 5}));
    let times: Vec<i64> = many["rivals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| int(r, "at_ms"))
        .collect();
    assert_eq!(times, [0, 0, 0, 5_000, 10_000, 15_000, 20_000, 25_000]);
    let held = make(
        1,
        json!({"nuts": 100, "speed": 1, "max_speed": 1, "play_s": 1}),
    );
    assert_eq!(
        (
            int(&held, "nuts"),
            int(&held, "speed"),
            int(&held, "max_speed"),
            int(&held, "play_s")
        ),
        (25, 200, 200, 10)
    );
}

#[test]
fn a_rival_comes_in_at_its_time() {
    let puzzle = with_rivals(
        &make(1, json!({})),
        &[
            (0, 400, 400),
            (2_000, W - 400, H - 400),
            (4_000, 400, H - 400),
        ],
    );
    let count = |end_ms: i64| {
        state_at(&puzzle, &[], end_ms)["game"]["rivals"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(
        (
            count(1_000),
            count(2_990),
            count(3_000),
            count(4_990),
            count(5_000)
        ),
        (1, 1, 2, 2, 3)
    );
}

#[test]
fn the_magnet_goes_where_it_is_sent_and_the_chain_follows_a_link_behind() {
    let puzzle = make(4, json!({}));
    // up and to the left, at 50 units a tick: 37 ticks for the 1,803 units
    let value = 4_000 + 6_500 * 10_000;
    let state = state_at(&puzzle, &[(1_005, value)], 2_000);
    let game = &state["game"];
    assert_eq!((int(game, "x"), int(game, "y")), (4_000, 6_500));
    assert_eq!((int(game, "to_x"), int(game, "to_y")), (4_000, 6_500));
    let nuts = nuts_of(&state);
    assert_eq!(
        (nuts.len(), int(game, "lost")),
        (NUTS, 0),
        "a second's grace"
    );
    // a link, give or take the whole-number follow's rounding (the square root is rounded down, so a nut
    // may rest up to a unit past it)
    let mut lead = (4_000, 6_500);
    for (i, &(x, y)) in nuts.iter().enumerate() {
        let gap2 = (x - lead.0).pow(2) + (y - lead.1).pow(2);
        assert!(
            gap2 <= (LINK + 1).pow(2),
            "nut {i} is {gap2} (squared) from the one before"
        );
        lead = (x, y);
    }
    // it is held to the field, and a negative number is left out
    let state = state_at(&puzzle, &[(1_005, 0)], 1_100);
    assert_eq!(
        (int(&state["game"], "to_x"), int(&state["game"], "to_y")),
        (300, 300)
    );
    let state = state_at(&puzzle, &[(1_005, 9_999 + 99_999 * 10_000)], 1_100);
    assert_eq!(
        (int(&state["game"], "to_x"), int(&state["game"], "to_y")),
        (W - 300, H - 300)
    );
    let state = state_at(&puzzle, &[(1_005, -5)], 1_100);
    assert_eq!(
        (int(&state["game"], "to_x"), int(&state["game"], "to_y")),
        (5_000, 5_000)
    );
}

#[test]
fn a_rival_on_the_magnet_is_harmless_for_a_second_then_rips_a_nut_a_second() {
    // it stands on the magnet from the start; the first rip is on the play's 201st tick (the clock's 2,005 ms), and
    // the next ones 201 ticks (1,005 ms) after each
    let puzzle = with_rivals(&make(1, json!({})), &[(0, 5_000, 5_000)]);
    let lost_at = |end_ms: i64| int(&state_at(&puzzle, &[], end_ms)["game"], "lost");
    assert_eq!(
        (
            lost_at(2_000),
            lost_at(2_005),
            lost_at(3_005),
            lost_at(3_010),
            lost_at(5_000)
        ),
        (0, 1, 1, 2, 3)
    );
    // one nut at a time, the last one
    let first = nuts_of(&ok("magnet_mess.start", json!({"puzzle": puzzle})));
    let state = state_at(&puzzle, &[], 5_000);
    assert_eq!(nuts_of(&state), first[..NUTS - 3]);
}

#[test]
fn a_rival_touching_the_chain_rips_off_everything_from_that_nut_on() {
    // it starts just below the chain's end and bears up the chain toward the magnet
    let puzzle = with_rivals(&make(1, json!({})), &[(0, 5_000, 10_700)]);
    let first = nuts_of(&ok("magnet_mess.start", json!({"puzzle": puzzle})));
    let state = state_at(&puzzle, &[], 5_000);
    let (nuts, lost) = (nuts_of(&state), int(&state["game"], "lost"));
    assert!(lost >= 1, "{lost}");
    assert_eq!(nuts.len() as i64 + lost, NUTS as i64);
    // the magnet stood still: the nuts left are the first ones, where they were
    assert_eq!(nuts, first[..nuts.len()]);
    // it was harmless until its second was up
    assert_eq!(int(&state_at(&puzzle, &[], 1_900)["game"], "lost"), 0);
}

#[test]
fn a_magnet_nobody_moves_loses_nuts_and_the_nuts_left_and_lost_add_up() {
    for seed in 1..=5 {
        let puzzle = make(seed, json!({}));
        let result =
            ok("magnet_mess.check", json!({"puzzle": puzzle, "taps": []}))["result"].clone();
        let (nuts, lost) = (int(&result, "nuts"), int(&result, "lost"));
        assert!(
            lost >= 1 && nuts + lost == NUTS as i64,
            "seed {seed}: {result}"
        );
        assert!(
            matches!(result["ended"].as_str(), Some("time" | "bare")),
            "seed {seed}: {result}"
        );
    }
}

#[test]
fn the_computer_keeps_its_nuts_through_the_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=4 {
        let puzzle = make(seed, json!({}));
        let solved = ok("magnet_mess.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("magnet_mess.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "nuts") >= 17, "seed {seed}: {r}");
        assert!(taps.len() <= 301, "seed {seed}: {} inputs", taps.len());
    }
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("magnet_mess.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    // a frame every 16 or 17 ms: each input of the play goes in at the first frame after its time
    let mut state = ok("magnet_mess.start", json!({"puzzle": puzzle}));
    let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
    loop {
        t += 16 + t / 16 % 2;
        let mv = taps
            .get(next)
            .filter(|tap| int(tap, "t_ms") <= t)
            .map(|tap| int(tap, "value"));
        next += usize::from(mv.is_some());
        let out = ok(
            "magnet_mess.move",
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
    let back = ok("magnet_mess.check", json!({"puzzle": puzzle, "taps": log}));
    assert_eq!(back["state"], state);
    assert_eq!(back["bad_log"], Value::Null);
}

#[test]
fn a_state_that_does_not_fit_the_puzzle_is_refused() {
    let puzzle = make(1, json!({}));
    let mut state = ok("magnet_mess.start", json!({"puzzle": puzzle}));
    state["game"]["rivals"] = json!([
        {"x": 0, "y": 0, "vx": 0, "vy": 0, "cool": 0},
        {"x": 0, "y": 0, "vx": 0, "vy": 0, "cool": 0},
        {"x": 0, "y": 0, "vx": 0, "vy": 0, "cool": 0},
        {"x": 0, "y": 0, "vx": 0, "vy": 0, "cool": 0},
        {"x": 0, "y": 0, "vx": 0, "vy": 0, "cool": 0},
    ]);
    let answer = call(&json!({"fn": "magnet_mess.move", "args": {"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000}}).to_string());
    assert!(answer.contains("\"error\""), "{answer}");
}
