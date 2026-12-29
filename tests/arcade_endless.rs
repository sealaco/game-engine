//! Marble Run, Sky Crane, Fruit Jar and Night Train (src/marble_run.rs, src/sky_crane.rs, src/fruit_jar.rs,
//! src/night_train.rs), Bubble Shooter and Timber (src/bubbles.rs, src/timber.rs): played until they are lost, with no levels.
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

#[test]
fn the_newer_ones_replay_to_their_own_end() {
    for game in ["fruit_jar", "night_train", "bubbles", "timber"] {
        for seed in 1..7 {
            let puzzle = make(game, seed, json!({"play_s": 600}));
            let start = std::time::Instant::now();
            let solved = ok(&format!("{game}.solve"), json!({"puzzle": puzzle}));
            println!("{game} {seed}: {} taps {} in {:?}", solved["taps"].as_array().unwrap().len(), solved["result"], start.elapsed());
            let checked = ok(&format!("{game}.check"), json!({"puzzle": puzzle, "taps": solved["taps"]}));
            assert_eq!(checked["result"], solved["result"], "{game} {seed}");
            assert!(solved["result"]["points"].as_i64().unwrap() > 20, "{game} {seed}");
        }
    }
}

/// The fruits of a play stay in the jar, never deep in each other, and a heap left alone comes to rest.
#[test]
fn fruits_stay_in_the_jar_and_settle() {
    let sizes = game_engine::fruit_jar::SIZES;
    for seed in 1..5 {
        let puzzle = make("fruit_jar", seed, json!({}));
        let mut state = ok("fruit_jar.start", json!({"puzzle": puzzle}));
        let mut ms = 1_010;
        let mut deepest = 0;
        let mut tight = 0;
        for n in 0..45i64 {
            state = on("fruit_jar", &puzzle, &state, json!(10_000 + 100 + (n * 377 + seed as i64 * 91) % 800), ms);
            for _ in 0..8 {
                ms += 100;
                state = on("fruit_jar", &puzzle, &state, json!(null), ms);
                if state["ended"] != Value::Null {
                    break;
                }
                let f = state["game"]["fruits"].as_array().unwrap();
                let of = |f: &Value| (f["x"].as_i64().unwrap(), f["y"].as_i64().unwrap(), sizes[f["k"].as_u64().unwrap() as usize] * 1_000);
                for (i, a) in f.iter().enumerate() {
                    let (x, y, r) = of(a);
                    assert!(a["age"].as_i64().unwrap() < 40 || x - r > 79_000 && x + r < 921_000 && y + r < 1_401_000, "seed {seed}: out of the jar at {x} {y} ({r})");
                    for b in &f[i + 1..] {
                        let (bx, by, br) = of(b);
                        let deep = r + br - (((bx - x).pow(2) + (by - y).pow(2)) as f64).sqrt() as i64;
                        // a fruit just made is still growing
                        if a["age"].as_i64().unwrap().min(b["age"].as_i64().unwrap()) > 60 {
                            deepest = deepest.max(deep);
                            tight += (deep > 8_000) as i32;
                        }
                    }
                }
            }
            if state["ended"] != Value::Null {
                break;
            }
        }
        if state["ended"] != Value::Null {
            continue;
        }
        state = on("fruit_jar", &puzzle, &state, json!(null), ms + 10_000);
        let later = on("fruit_jar", &puzzle, &state, json!(null), ms + 11_000);
        let fruits = later["game"]["fruits"].as_array().unwrap();
        // how far any went in a second (thousandths of a unit)
        let before = state["game"]["fruits"].as_array().unwrap();
        let far = |key: &str| fruits.iter().zip(before).map(|(a, b)| (a[key].as_i64().unwrap() - b[key].as_i64().unwrap()).abs()).max().unwrap_or(0);
        let fastest = far("x").max(far("y"));
        println!("jar {seed}: {} fruits, {} points, ended {}, deepest overlap {deepest} ({tight} over 8 units), moved in a second {fastest}", fruits.len(), state["game"]["points"], state["ended"]);
        assert!(deepest < 30_000, "seed {seed}: overlap {deepest}");
        // a heap may still creep a hair, too slow to see
        assert!(fastest < 5_000, "seed {seed}: still moving, {fastest} in a second");
    }
}

/// Left alone the train goes round the town, never off its rails, and the passengers nobody fetches cost the lives.
#[test]
fn a_train_left_alone_stays_on_its_rails() {
    for seed in 1..20 {
        let puzzle = make("night_train", seed, json!({}));
        let mut state = ok("night_train.start", json!({"puzzle": puzzle}));
        let mut ms = 1_000;
        while state["ended"] == Value::Null {
            ms += 50;
            // turned at random, by the seed
            let mv = if ms % 700 == 0 { json!((ms / 700 * 7 + seed as i64) % 4) } else { json!(null) };
            state = on("night_train", &puzzle, &state, mv, ms);
            let g = &state["game"];
            let (x, y) = (g["x"].as_i64().unwrap(), g["y"].as_i64().unwrap());
            assert!((0..=9_000).contains(&x) && (0..=12_000).contains(&y) && (x % 3_000 == 0 || y % 3_000 == 0), "seed {seed}: {x} {y}");
            assert!(ms < 3_000_000, "seed {seed}: it never ends");
        }
        assert_eq!((state["ended"].clone(), state["game"]["lives"].clone()), (json!("lives"), json!(0)));
        println!("random train {seed}: {} s, {} points", ms / 1_000, state["game"]["points"]);
    }
}

/// Shot anywhere, the bubbles stay on their places, none hang from nothing, and the line is reached in the end.
#[test]
fn bubbles_never_hang_from_nothing() {
    for seed in 1..8 {
        let puzzle = make("bubbles", seed, json!({}));
        let mut state = ok("bubbles.start", json!({"puzzle": puzzle}));
        let mut ms = 1_010;
        let mut shots = 0;
        while state["ended"] == Value::Null {
            state = on("bubbles", &puzzle, &state, json!((shots * 379 + seed as i64 * 53) % 1_000 + (200 + shots * 97 % 900) * 10_000), ms);
            shots += 1;
            ms += 1_500;
            state = on("bubbles", &puzzle, &state, json!(null), ms);
            assert!(state["game"]["shot"].is_null(), "seed {seed}: a shot never lands");
            assert!(shots < 2_000, "seed {seed}: it never ends");
            let rows = state["game"]["rows"].as_array().unwrap();
            for r in 1..rows.len() {
                let short = (r as u64 + state["game"]["turn"].as_u64().unwrap()) % 2 == 1;
                let row = rows[r].as_array().unwrap();
                assert_eq!(row.len(), if short { 9 } else { 10 });
                // each touches another somewhere
                for c in 0..row.len() {
                    let at = |r: usize, c: i64| c >= 0 && rows.get(r).and_then(|v| v.get(c as usize)).is_some_and(|v| !v.is_null());
                    let lean = if short { 0 } else { -1 };
                    let c = c as i64;
                    assert!(!at(r, c) || at(r, c - 1) || at(r, c + 1) || at(r - 1, c + lean) || at(r - 1, c + lean + 1) || at(r + 1, c + lean) || at(r + 1, c + lean + 1), "seed {seed}: a bubble hangs alone");
                }
            }
        }
        assert_eq!(state["ended"], "line");
        println!("bubbles {seed} shot anywhere: {shots} shots, {} points", state["game"]["points"]);
    }
}

#[test]
fn timber_left_alone_fills_up() {
    for seed in 1..6 {
        let puzzle = make("timber", seed, json!({}));
        let start = ok("timber.start", json!({"puzzle": puzzle}));
        let run = on("timber", &puzzle, &start, json!(null), 900_000);
        assert_eq!(run["ended"], "full");
        println!("timber {seed} left alone: {} pieces in {} s", run["game"]["laid"], run["tick"].as_i64().unwrap() / 200);
        // a full row never stays
        for row in run["game"]["board"].as_array().unwrap().chunks(8) {
            assert!(row.iter().any(Value::is_null));
        }
    }
}
