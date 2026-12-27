//! Marble Run and Sky Crane (src/marble_run.rs, src/sky_crane.rs): played until they are lost, with no levels.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

const GAMES: [&str; 2] = ["marble_run", "sky_crane"];

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn make(game: &str, seed: u64, settings: Value) -> Value {
    ok(&format!("{game}.make"), json!({"seed": seed, "settings": settings}))
}

fn on(game: &str, puzzle: &Value, state: &Value, mv: Value, ms: i64) -> Value {
    ok(&format!("{game}.move"), json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}))["state"].clone()
}

#[test]
fn the_computers_play_replays_to_its_own_end() {
    for game in GAMES {
        for seed in 1..4 {
            let puzzle = make(game, seed, json!({"play_s": 120}));
            let solved = ok(&format!("{game}.solve"), json!({"puzzle": puzzle}));
            println!("{game} {seed}: {} taps {}", solved["taps"].as_array().unwrap().len(), solved["result"]);
            let checked = ok(&format!("{game}.check"), json!({"puzzle": puzzle, "taps": solved["taps"]}));
            assert_eq!(checked["result"], solved["result"], "{game} {seed}");
            assert_eq!(solved["result"]["ended"], "time", "{game} {seed}: two minutes are not the end of a good play");
        }
    }
}

#[test]
fn left_alone_marbles_reach_the_hole_and_a_crane_waits() {
    let puzzle = make("marble_run", 5, json!({}));
    let start = ok("marble_run.start", json!({"puzzle": puzzle}));
    let run = on("marble_run", &puzzle, &start, json!(null), 400_000);
    println!("nobody shooting: lost after {} s", run["tick"].as_i64().unwrap() / 200);
    assert_eq!(run["ended"], "hole");
    assert_eq!(run["game"]["marbles"], json!([]), "the whole chain goes down the hole");

    let puzzle = make("sky_crane", 5, json!({}));
    let start = ok("sky_crane.start", json!({"puzzle": puzzle}));
    let run = on("sky_crane", &puzzle, &start, json!(null), 60_000);
    assert_eq!(run["ended"], Value::Null);
}

#[test]
fn the_track_is_smooth_and_the_chain_never_overlaps() {
    let puzzle = make("marble_run", 9, json!({}));
    let path = puzzle["path"].as_array().unwrap();
    let at = |i: usize| (path[i][0].as_i64().unwrap(), path[i][1].as_i64().unwrap());
    println!("track: {} units", (path.len() - 1) * 10);
    for i in 1..path.len() {
        let ((ax, ay), (bx, by)) = (at(i - 1), at(i));
        let far = (((ax - bx).pow(2) + (ay - by).pow(2)) as f64).sqrt();
        assert!((9_000.0..=10_100.0).contains(&far), "point {i}: {far}");
    }
    let taps = ok("marble_run.solve", json!({"puzzle": make("marble_run", 9, json!({"play_s": 60}))}))["taps"].clone();
    let mut state = ok("marble_run.start", json!({"puzzle": puzzle}));
    for tap in taps.as_array().unwrap() {
        state = on("marble_run", &puzzle, &state, tap["value"].clone(), tap["t_ms"].as_i64().unwrap());
        let s: Vec<i64> = state["game"]["marbles"].as_array().unwrap().iter().map(|m| m["s"].as_i64().unwrap()).collect();
        assert!(s.windows(2).all(|w| w[1] - w[0] >= 64_000 - 1), "{s:?}");
    }
    assert!(state["game"]["popped"].as_i64().unwrap() > 30);
}

#[test]
fn a_tap_on_the_shooter_swaps_and_a_quick_second_tap_waits() {
    let puzzle = make("marble_run", 3, json!({}));
    let mut state = ok("marble_run.start", json!({"puzzle": puzzle}));
    state["game"]["now"] = json!(1);
    state["game"]["next"] = json!(2);
    let state = on("marble_run", &puzzle, &state, json!(520 + 760 * 10_000), 2_000);
    assert_eq!((state["game"]["now"].as_i64(), state["game"]["next"].as_i64()), (Some(2), Some(1)));
    let state = on("marble_run", &puzzle, &state, json!(520), 2_000);
    let state = on("marble_run", &puzzle, &state, json!(520), 2_000);
    assert_eq!(state["game"]["shots"].as_array().unwrap().len(), 1);
    let state = on("marble_run", &puzzle, &state, json!(null), 2_225);
    assert_eq!(state["game"]["shots"].as_array().unwrap().len(), 2);
}

#[test]
fn a_gap_of_one_colour_closes_and_counts_double() {
    let puzzle = make("marble_run", 3, json!({}));
    let mut state = ok("marble_run.start", json!({"puzzle": puzzle}));
    // red red | blue blue | red, with a third blue shot in: the blues pop, the reds meet and pop
    let at = 1_520_000;
    let c = [0, 0, 1, 1, 0];
    state["game"]["marbles"] = json!((0..5).map(|i| json!({"id": i, "c": c[i as usize], "s": at + i * 64_000, "v": 0})).collect::<Vec<_>>());
    state["game"]["made"] = json!(100);
    state["tick"] = json!(400);
    let p = &puzzle["path"][((at + 2 * 64_000) / 10_000) as usize];
    state["game"]["shots"] = json!([{"id": 99, "c": 1, "x": p[0], "y": p[1], "vx": 0, "vy": 0}]);
    let state = on("marble_run", &puzzle, &state, json!(null), 2_010);
    assert_eq!(state["game"]["points"], 30);
    let state = on("marble_run", &puzzle, &state, json!(null), 5_000);
    // three reds, or more when a red is the next to roll in behind them
    assert!(state["game"]["points"].as_i64().unwrap() >= 30 + 60, "{}", state["game"]);
    assert_eq!(state["game"]["best_chain"], 2);
}

#[test]
fn three_floors_lost_end_the_tower_and_five_perfect_give_one_back() {
    let puzzle = make("sky_crane", 3, json!({}));
    let mut state = ok("sky_crane.start", json!({"puzzle": puzzle}));
    // let go at the end of the swing: past the edge
    for ms in [1_010, 5_010, 9_010] {
        assert_eq!(state["ended"], Value::Null);
        state["game"]["swing"] = json!(1_000_000);
        state = on("sky_crane", &puzzle, &state, json!(0), ms);
        state = on("sky_crane", &puzzle, &state, json!(null), ms + 2_000);
    }
    assert_eq!(state["ended"], "lives");
    assert_eq!(state["game"]["floors"].as_array().unwrap().len(), 1);

    let solved = ok("sky_crane.solve", json!({"puzzle": make("sky_crane", 3, json!({"play_s": 60}))}));
    assert!(solved["result"]["best_streak"].as_i64().unwrap() >= 5, "{}", solved["result"]);
    let mut state = ok("sky_crane.start", json!({"puzzle": puzzle}));
    state["game"]["lives"] = json!(1);
    state["game"]["streak"] = json!(4);
    state["game"]["swing"] = json!(3_999_000);
    let state = on("sky_crane", &puzzle, &state, json!(0), 1_010);
    let state = on("sky_crane", &puzzle, &state, json!(null), 2_000);
    assert_eq!(state["game"]["lives"], 2, "{}", state["game"]);
}
