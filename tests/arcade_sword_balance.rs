//! Sword Balance (src/sword_balance.rs): the day's gusts from the seed, the sword's fall, the
//! fingertip's slide and the computer's hold. What every arcade game shares (the replay, the clock, the
//! live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::arcade::Arcade;
use game_engine::call;
use game_engine::sword_balance::{Puzzle, State, SwordBalance};
use serde_json::{Value, json};

/// The field's width and the fingertip's start (units).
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
    ok(
        "sword_balance.make",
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
    ok(
        "sword_balance.check",
        json!({"puzzle": puzzle, "taps": taps}),
    )
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

/// The computer's inputs as `(t_ms, value)`.
fn drive(puzzle: &Value) -> Vec<(i64, i64)> {
    let solved = ok("sword_balance.solve", json!({"puzzle": puzzle}));
    solved["taps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (int(t, "t_ms"), int(t, "value")))
        .collect()
}

#[test]
fn the_gusts_are_laid_from_the_seed_one_after_the_other_and_come_more_and_stronger() {
    // the gusts in the first and in the last 20 s: how many, and the sum of their forces
    let (mut first, mut last) = ((0i64, 0i64), (0i64, 0i64));
    for seed in 1..=20 {
        let puzzle = make(seed, json!({}));
        assert!(
            (10..=25).contains(&int(&puzzle, "lean").abs()),
            "seed {seed}"
        );
        let gusts = puzzle["gusts"].as_array().unwrap();
        assert_eq!(
            int(&gusts[0], "at_ms"),
            5_000,
            "the first gust: the play starts calm"
        );
        for g in gusts {
            let (at, len, force) = (int(g, "at_ms"), int(g, "len_ms"), int(g, "force").abs());
            assert!((800..=1_600).contains(&len), "seed {seed}: {g}");
            // from 6/10 of the strength so far to all of it: 150 and 7 more a second, 480 at most
            let peak = (150 + 7 * at / 1_000).min(480);
            assert!(peak * 6 / 10 <= force && force <= peak, "seed {seed}: {g}");
            if at < 20_000 {
                first = (first.0 + 1, first.1 + force);
            } else if at >= 40_000 {
                last = (last.0 + 1, last.1 + force);
            }
        }
        for pair in gusts.windows(2) {
            assert!(
                int(&pair[0], "at_ms") + int(&pair[0], "len_ms") < int(&pair[1], "at_ms"),
                "seed {seed}: gusts overlap"
            );
        }
        assert!(int(gusts.last().unwrap(), "at_ms") < 60_000);
    }
    assert!(
        last.0 * 3 > first.0 * 4,
        "more gusts later: {first:?} {last:?}"
    );
    assert!(
        last.1 * first.0 > first.1 * last.0,
        "stronger gusts later: {first:?} {last:?}"
    );
}

#[test]
fn a_sword_nobody_holds_falls_in_a_couple_of_seconds_and_banks_next_to_no_steady_second() {
    for seed in 1..=8 {
        let r = played(&make(seed, json!({})), &[], 70_000);
        assert_eq!(r["ended"], "fell", "seed {seed}: {r}");
        println!("seed {seed}: {r}");
        // the gentle pull at the start: the lean doubles about every third of a second, so 10 to 25
        // units to 460 takes 1.8 to 2.3 s (a calmer fall than the 1.3 to 1.6 s of the pull of 8)
        assert!((17..=25).contains(&int(&r, "tenths")), "seed {seed}: {r}");
        assert!(int(&r, "steady") <= 1, "seed {seed}: {r}");
    }
}

#[test]
fn the_fingertip_slides_to_where_it_is_sent_at_its_own_pace_and_what_is_off_the_field_is_held() {
    let puzzle = make(2, json!({}));
    // sent at the play's 5 ms: 40 units a tick (8,000 a second), 5 ticks by 30 ms, and there by 55 ms:
    // as good as the finger's own pace
    let state = checked(&puzzle, &[(1_005, 900)], 1_030)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "to")), (700, 900));
    let state = checked(&puzzle, &[(1_005, 900)], 1_105)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "to")), (900, 900));
    // held to the field, a negative number left out
    let state = checked(&puzzle, &[(1_005, 5_000)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), W - 1);
    let state = checked(&puzzle, &[(1_005, 0)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), 0);
    let state = checked(&puzzle, &[(1_005, -7)], 1_100)["state"]["game"].clone();
    assert_eq!(int(&state, "to"), W / 2);
}

#[test]
fn the_lean_goes_the_way_the_sword_starts_and_a_fingertip_under_it_stops_it() {
    // the lean (the top less the fingertip, in units, rounded) at the end of a play of `inputs`
    let lean_at = |puzzle: &Value, inputs: &[(i64, i64)], end: i64| {
        let g = checked(puzzle, inputs, end)["state"]["game"].clone();
        (int(&g, "top") + 500_000).div_euclid(1_000_000) - int(&g, "x")
    };
    for seed in 1..=6 {
        let puzzle = make(seed, json!({}));
        let lean = int(&puzzle, "lean");
        // one tick in, the lean is what it started as; 0.4 s on with no input, it has grown that way
        assert_eq!(lean_at(&puzzle, &[], 1_005), lean, "seed {seed}");
        let later = lean_at(&puzzle, &[], 1_400);
        assert!(
            later.abs() > lean.abs() && later * lean > 0,
            "seed {seed}: {later}"
        );
        // the fingertip sent past the top, by 4 leans, turns the lean the other way
        let over = (W / 2 + lean * 4).clamp(0, W - 1);
        let turned = lean_at(&puzzle, &[(1_005, over)], 1_400);
        assert!(turned * lean < 0, "seed {seed}: {turned}");
    }
}

#[test]
fn a_gust_blows_the_wind_the_state_shows() {
    let puzzle = make(3, json!({}));
    let inputs = drive(&puzzle);
    for g in puzzle["gusts"].as_array().unwrap().iter().take(4) {
        // the middle of a gust: at its full strength, where the computer still holds the sword
        let mid = 1_000 + int(g, "at_ms") + int(g, "len_ms") / 2;
        let held: Vec<(i64, i64)> = inputs.iter().copied().filter(|&(t, _)| t < mid).collect();
        let state = checked(&puzzle, &held, mid)["state"].clone();
        assert_eq!(state["ended"], "stopped");
        assert_eq!(int(&state["game"], "wind"), int(g, "force"), "{g}");
    }
    // before the first gust (2.5 s into the play) none
    let held: Vec<(i64, i64)> = inputs.iter().copied().filter(|&(t, _)| t < 3_000).collect();
    let state = checked(&puzzle, &held, 3_000)["state"]["game"].clone();
    assert_eq!(int(&state, "wind"), 0);
}

/// The computer's inputs kept up to the play's `ms`, with `extra` (`(t_ms, value)`) after them, and the
/// state the replay gives at `ms`.
fn held_to(puzzle: &Value, inputs: &[(i64, i64)], extra: &[(i64, i64)], ms: i64) -> Value {
    let mut kept: Vec<(i64, i64)> = inputs
        .iter()
        .copied()
        .filter(|&(t, _)| t < 1_000 + ms)
        .collect();
    kept.extend_from_slice(extra);
    checked(puzzle, &kept, 1_000 + ms)["state"]["game"].clone()
}

#[test]
fn the_state_warns_of_each_gust_before_it_blows_its_side_how_soon_and_how_strong() {
    let puzzle = make(3, json!({}));
    let inputs = drive(&puzzle);
    for g in puzzle["gusts"].as_array().unwrap().iter().take(5) {
        let (at, force) = (int(g, "at_ms"), int(g, "force"));
        // 1,210 ms ahead: nothing near yet
        let far = held_to(&puzzle, &inputs, &[], (at - 1_210) / 5 * 5);
        assert_eq!(
            (
                int(&far, "warn_side"),
                int(&far, "warn_in"),
                int(&far, "warn_force")
            ),
            (0, 0, 0),
            "{g}"
        );
        // 600 ms ahead (to a tick): the gust's side, the ms until it, and its strength
        let ms = (at - 600) / 5 * 5;
        let near = held_to(&puzzle, &inputs, &[], ms);
        assert_eq!(
            (
                int(&near, "warn_side"),
                int(&near, "warn_in"),
                int(&near, "warn_force")
            ),
            (force.signum(), at - ms, force.abs()),
            "{g}"
        );
        // and no wind yet
        assert_eq!(int(&near, "wind"), 0, "{g}");
    }
    // the play's first seconds: no gust is near
    let first = held_to(&puzzle, &inputs, &[], 2_000);
    assert_eq!(int(&first, "warn_side"), 0);
}

#[test]
fn each_second_the_sword_stays_steady_is_banked_and_leaning_past_the_small_lean_starts_it_over() {
    let puzzle = make(2, json!({}));
    let inputs = drive(&puzzle);
    // held: 2.5 s of the play, two seconds banked and half a second of the third
    let state = held_to(&puzzle, &inputs, &[], 2_500);
    assert_eq!((int(&state, "steady"), int(&state, "calm")), (2, 500));
    // the fingertip sent far off, 15 ms before: the lean is past the small one, the second starts over,
    // and what was banked stays
    let state = held_to(&puzzle, &inputs, &[(3_485, 900)], 2_500);
    assert_eq!((int(&state, "steady"), int(&state, "calm")), (2, 0));
    // the facts carry it
    let state = held_to(&puzzle, &inputs, &[], 3_500);
    assert_eq!((int(&state, "steady"), int(&state, "tenths")), (3, 35));
}

#[test]
fn a_sword_falls_later_in_a_gentler_pull() {
    for seed in 1..=4 {
        let fall = |pull: i64| {
            let r = played(
                &make(seed, json!({"pull_start": pull, "pull": pull})),
                &[],
                70_000,
            );
            assert_eq!(r["ended"], "fell");
            int(&r, "tenths")
        };
        assert!(fall(3) > fall(8) && fall(8) > fall(16), "seed {seed}");
    }
}

#[test]
fn the_computer_holds_the_sword_the_whole_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=20 {
        let puzzle = make(seed, json!({}));
        let solved = ok("sword_balance.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok(
            "sword_balance.check",
            json!({"puzzle": puzzle, "taps": taps}),
        );
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert_eq!(int(r, "tenths"), 600, "seed {seed}: {r}");
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        // and steady nearly all of it
        assert!(int(r, "steady") >= 50, "seed {seed}: {r}");
        // every 80 ms at most
        assert!(taps.len() <= 750, "seed {seed}: {} inputs", taps.len());
    }
}

#[test]
fn the_computer_holds_it_in_a_stronger_wind_and_a_quicker_sword_too() {
    let settings = json!({
        "pull": 12, "wind": 400, "wind_up": 12, "max_wind": 1_000, "gap_ms": 1_500, "min_gap_ms": 500
    });
    for seed in 1..=8 {
        let puzzle = make(seed, settings.clone());
        let r = ok("sword_balance.solve", json!({"puzzle": puzzle}))["result"].clone();
        assert_eq!(
            (r["ended"].as_str(), int(&r, "tenths")),
            (Some("time"), 600),
            "seed {seed}: {r}"
        );
    }
    // settings out of range are held to what plays
    let held = make(
        1,
        json!({"pull_start": 1, "pull": 1, "steer": 1, "play_s": 1, "wind": 99_999}),
    );
    assert_eq!(
        (
            int(&held, "pull_start"),
            int(&held, "pull"),
            int(&held, "steer"),
            int(&held, "play_s")
        ),
        (2, 2, 400, 10)
    );
    assert!(int(&held["gusts"][0], "force").abs() <= 3_000);
    // the pull never grows smaller than where it started
    let held = make(1, json!({"pull_start": 9, "pull": 3}));
    assert_eq!((int(&held, "pull_start"), int(&held, "pull")), (9, 9));
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    // The sword is unstable: a log played back blind drifts off and falls, so the computer holds it by
    // looking: each frame it reads the state, and in each 80 ms it moves the fingertip once.
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let rules: Puzzle = serde_json::from_value(puzzle.clone()).unwrap();
        // a frame every 16 or 17 ms
        let mut state = ok("sword_balance.start", json!({"puzzle": puzzle}));
        let (mut log, mut slot, mut t) = (Vec::new(), 0, 0);
        loop {
            t += 16 + t / 16 % 2;
            let frame = ok(
                "sword_balance.move",
                json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}),
            );
            state = frame["state"].clone();
            if frame["finished"] == true {
                break;
            }
            let ms = t - 1_000;
            if ms / 80 > slot {
                slot = ms / 80;
                let game: State = serde_json::from_value(state["game"].clone()).unwrap();
                if let Some(value) = SwordBalance::bot(&rules, &game, slot * 80) {
                    let input = ok(
                        "sword_balance.move",
                        json!({"puzzle": puzzle, "state": state, "move": value, "elapsed_ms": t}),
                    );
                    state = input["state"].clone();
                    log.push(json!({"t_ms": t, "cell": 0, "value": value}));
                }
            }
        }
        let back = ok(
            "sword_balance.check",
            json!({"puzzle": puzzle, "taps": log}),
        );
        assert_eq!(back["state"], state, "seed {seed}");
        assert_eq!(back["bad_log"], Value::Null);
        assert_eq!(state["ended"], "time", "seed {seed}");
    }
}

#[test]
fn a_state_that_doesnt_fit_the_field_is_refused() {
    let puzzle = make(1, json!({}));
    let mut state = ok("sword_balance.start", json!({"puzzle": puzzle}));
    state["game"]["x"] = json!(5_000);
    assert!(fails(
        "sword_balance.move",
        json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000})
    ));
}
