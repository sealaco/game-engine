//! Marble Run's 50 levels (src/marble_run.rs, src/marble_run/levels.rs): the tracks are well drawn and fair to the shooter, the
//! computer clears every level (and its log replays to the same end), every new kind of marble does what it says, and a level is
//! the same everywhere. `maps` (ignored) prints each track as a picture.
#![cfg(feature = "arcade")]

use game_engine::call;
use game_engine::marble_run::levels::{LEVELS, TRACKS};
use game_engine::marble_run::{BOMB, ICE, STONE, codes, track};
use serde_json::{Value, json};

const D: i64 = 64_000;
const HIT: i64 = 58_000;

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("marble_run.make", json!({"seed": seed, "settings": settings}))
}

fn level(n: usize) -> Value {
    make(1, json!({"level": n}))
}

fn on(puzzle: &Value, state: &Value, mv: Value, ms: i64) -> Value {
    ok("marble_run.move", json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}))["state"].clone()
}

fn path(puzzle: &Value) -> Vec<[i64; 2]> {
    puzzle["path"].as_array().unwrap().iter().map(|p| [p[0].as_i64().unwrap(), p[1].as_i64().unwrap()]).collect()
}

/// The place `s` along the track (thousandths of a unit).
fn place(path: &[[i64; 2]], s: i64) -> [i64; 2] {
    let k = ((s.max(0) / 10_000) as usize).min(path.len() - 2);
    let r = s.clamp(0, (path.len() as i64 - 1) * 10_000) - k as i64 * 10_000;
    [0, 1].map(|i| path[k][i] + (path[k + 1][i] - path[k][i]) * r / 10_000)
}

fn far(a: [i64; 2], b: [i64; 2]) -> i64 {
    (((a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2)) as f64).sqrt() as i64
}

fn shooter(puzzle: &Value) -> [i64; 2] {
    puzzle.get("at").map_or([520, 760], |a| [a[0].as_i64().unwrap(), a[1].as_i64().unwrap()])
}

/// The input that shoots at the place `s` along the track.
fn aim(puzzle: &Value, s: i64) -> i64 {
    let at = place(&path(puzzle), s);
    at[0] / 1_000 + at[1] / 1_000 * 10_000
}

/// What a full chain (a marble every `D`) of the level's track shows the shooter: the shares of the track, from its start and
/// from its last two fifths (the end by the hole), where a straight shot at a marble hits it or its neighbour first, outside
/// the tunnels.
fn shown(puzzle: &Value) -> (f64, f64) {
    let path = path(puzzle);
    let len = (path.len() as i64 - 1) * 10_000;
    let at = shooter(puzzle).map(|n| n * 1_000);
    let tunnels: Vec<(i64, i64)> = puzzle.get("tunnels").map_or(vec![], |t| t.as_array().unwrap().iter().map(|t| (t[0].as_i64().unwrap(), t[1].as_i64().unwrap())).collect());
    let marbles: Vec<i64> = (0..).map(|k| D / 2 + k * D).take_while(|&s| s < len).filter(|s| !tunnels.iter().any(|t| (t.0..t.1).contains(s))).collect();
    let (mut all, mut head) = ((0, 0), (0, 0));
    for (i, &s) in marbles.iter().enumerate() {
        let to = place(&path, s);
        let steps = far(at, to) / (HIT / 2) + 1;
        let first = (1..=steps)
            .find_map(|t| {
                let p = [0, 1].map(|n| at[n] + (to[n] - at[n]) * t / steps);
                marbles.iter().position(|&m| far(place(&path, m), p) < HIT)
            })
            .unwrap();
        let seen = first.abs_diff(i) <= 1;
        for (share, on) in [(&mut all, true), (&mut head, s * 5 >= len * 3)] {
            if on {
                share.0 += seen as i64;
                share.1 += 1;
            }
        }
    }
    (all.0 as f64 / all.1 as f64, head.0 as f64 / head.1 as f64)
}

/// The track as a picture, a character a 25-unit square: `#` the track, `S` the shooter, `H` the hole, `~` a tunnel.
fn map(puzzle: &Value) -> Vec<String> {
    let path = path(puzzle);
    let mut rows = vec![vec![' '; 40]; 62];
    let tunnels: Vec<(i64, i64)> = puzzle.get("tunnels").map_or(vec![], |t| t.as_array().unwrap().iter().map(|t| (t[0].as_i64().unwrap(), t[1].as_i64().unwrap())).collect());
    let mut mark = |p: [i64; 2], c: char| {
        let (x, y) = (p[0] / 25_000, p[1] / 25_000);
        if (0..40).contains(&x) && (0..62).contains(&y) {
            rows[y as usize][x as usize] = c;
        }
    };
    for (k, p) in path.iter().enumerate() {
        mark(*p, if tunnels.iter().any(|t| (t.0..t.1).contains(&(k as i64 * 10_000))) { '~' } else { '#' });
    }
    mark(*path.last().unwrap(), 'H');
    mark(shooter(puzzle).map(|n| n * 1_000), 'S');
    rows.into_iter().map(|r| r.into_iter().collect()).collect()
}

#[test]
#[ignore]
fn maps() {
    for k in 0..TRACKS.len() {
        let n = LEVELS.iter().position(|l| l.track == k).unwrap() + 1;
        let puzzle = level(n);
        println!("track {k} (level {n}): {:?}\n{}", shown(&puzzle), map(&puzzle).join("\n"));
    }
}

#[test]
fn the_tracks_are_well_drawn() {
    assert_eq!(LEVELS.len(), 50);
    println!("level  track  chain  speed  tunnels  seen  head  three  two");
    let mut unfair = vec![];
    for n in 1..=LEVELS.len() {
        let puzzle = level(n);
        let (path, at) = (path(&puzzle), shooter(&puzzle));
        let len = (path.len() as i64 - 1) * 10_000;
        let chain: Vec<usize> = puzzle["chain"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap() as usize).collect();
        // the track stays on the field, never bends tighter than a marble can follow, and its passes keep a marble and a half apart
        for (k, p) in path.iter().enumerate() {
            assert!((40_000..=960_000).contains(&p[0]) || k < 10, "level {n}: point {k} {p:?} leaves the field");
            assert!(p[1] <= 1_460_000, "level {n}: point {k} {p:?} leaves the field");
            assert!(far(*p, [at[0] * 1_000, at[1] * 1_000]) >= 150_000, "level {n}: the shooter is on the track at point {k}");
            for (j, q) in path.iter().enumerate().skip(k + 1) {
                if (j - k) as i64 * 10_000 > 3 * D {
                    assert!(far(*p, *q) >= 130_000 || p[1] < 0 || q[1] < 0, "level {n}: points {k} and {j} of the track are too close");
                }
            }
        }
        assert!(chain.len() as i64 * D * 10 <= len * 8, "level {n}: the chain must fit the track with room to spare");
        // no stone beside a stone; a stone, a bomb or ice never among the first two
        for (k, w) in chain.windows(2).enumerate() {
            assert!(w[0] != STONE || w[1] != STONE, "level {n}: stones side by side at {k}");
        }
        assert!(chain.iter().all(|&c| c < ICE + 6));
        let tunnels = puzzle.get("tunnels").map_or(0, |t| t.as_array().unwrap().len());
        assert!(puzzle["tunnels"].as_array().is_none_or(|t| t.iter().all(|t| t[0].as_i64() < t[1].as_i64() && t[1].as_i64().unwrap() < len)));
        let (all, head) = shown(&puzzle);
        let [three, two] = [puzzle["stars"][0].as_i64().unwrap(), puzzle["stars"][1].as_i64().unwrap()];
        println!("{n:5} {:5} {:6} {:6} {tunnels:7} {all:5.2} {head:5.2} {three:6} {two:4}", LEVELS[n - 1].track, chain.len(), puzzle["speed"]);
        assert!(three < two, "level {n}: the stars must be in order");
        if all < 0.4 || head < 0.85 {
            unfair.push(format!("level {n}: the shooter sees {all:.2} of the track and {head:.2} of its end"));
        }
        // `view` refuses a state that does not fit the puzzle
        let state = ok("marble_run.start", json!({"puzzle": puzzle}));
        ok("marble_run.view", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(puzzle["level"], n);
    }
    assert!(unfair.is_empty(), "{unfair:#?}");
    // the endless game's puzzle says nothing of levels, and a level is the same everywhere: the seed is not read
    let endless = make(7, json!({}));
    assert!(["level", "stars", "chain", "tunnels", "at"].iter().all(|k| endless.get(k).is_none()));
    assert_eq!(make(1, json!({"level": 12})), make(99, json!({"level": 12})));
    assert_eq!(ok("marble_run.start", json!({"puzzle": level(12)})), ok("marble_run.start", json!({"puzzle": make(99, json!({"level": 12}))})));
    // a level that is not there is the last one, and an endless game may last many days
    assert_eq!(make(1, json!({"level": 51}))["level"], 50);
    assert_eq!(make(1, json!({"play_s": 90_000}))["play_s"], 90_000);
    assert_eq!(make(1, json!({"play_s": 900_000}))["play_s"], 100_000);
}

/// The computer clears every level, and the log it makes replays to the same end.
#[test]
fn the_computer_clears_every_level() {
    println!("level  used  three  two  popped  points  seconds");
    let mut failed = vec![];
    for n in 1..=LEVELS.len() {
        let puzzle = level(n);
        let solved = ok("marble_run.solve", json!({"puzzle": puzzle}));
        let used = solved["result"]["used"].as_i64().unwrap();
        println!("{n:5} {used:5} {:6} {:4} {:7} {:7} {:8}", puzzle["stars"][0], puzzle["stars"][1], solved["result"]["popped"], solved["result"]["points"], solved["result"]["ms"].as_i64().unwrap() / 1_000);
        if solved["result"]["ended"] != "clear" || used > puzzle["stars"][0].as_i64().unwrap() {
            failed.push(format!("level {n}: {} after {used} shots", solved["result"]["ended"]));
        }
        let checked = ok("marble_run.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
        assert_eq!(checked["result"], solved["result"], "level {n}");
        assert_eq!(checked["bad_log"], Value::Null, "level {n}");
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A play of level `n` with `list` as the chain (each marble's colour or kind, and whether it is frozen) from the place `from`
/// on, all of the level's chain in: the state to shoot into.
fn scene(n: usize, from: i64, list: &[(usize, bool)]) -> (Value, Value) {
    let puzzle = level(n);
    let mut state = ok("marble_run.start", json!({"puzzle": puzzle}));
    let marbles: Vec<Value> = list.iter().enumerate().map(|(k, &(c, ice))| json!({"id": 1_000 + k, "c": c, "s": from + k as i64 * D, "v": 0, "ice": ice})).collect();
    state["game"]["marbles"] = json!(marbles);
    state["game"]["fed"] = json!(puzzle["chain"].as_array().unwrap().len());
    state["game"]["v"] = json!(0);
    (puzzle, state)
}

/// The ids of the marbles in the chain, and what a shot of colour `c` aimed at marble `k`'s middle leaves.
fn ids(state: &Value) -> Vec<i64> {
    state["game"]["marbles"].as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect()
}

fn shot_at(puzzle: &Value, mut state: Value, c: usize, k: usize, ms: i64) -> Value {
    let s = state["game"]["marbles"][k]["s"].as_i64().unwrap();
    let used = state["game"]["used"].as_i64().unwrap();
    state["game"]["now"] = json!(c);
    let state = on(puzzle, &state, json!(aim(puzzle, s)), ms);
    assert_eq!(state["game"]["used"].as_i64().unwrap(), used + 1);
    on(puzzle, &state, json!(null), ms + 3_000)
}

/// A bomb that a shot lands beside blows up itself, the two marbles each side of it and the bombs among them with theirs.
#[test]
fn a_bomb_blows_up_all_around_it() {
    let (puzzle, state) = scene(1, 700_000, &[(0, false), (1, false), (BOMB, false), (2, false), (0, false), (1, false), (2, false), (0, false)]);
    // the shot lands before marble 3, beside the bomb: it, the bomb and the two before and after it go (marbles 0 and 1, the shot, 3)
    let after = shot_at(&puzzle, state, 1, 3, 1_010);
    assert_eq!(ids(&after), [1_004, 1_005, 1_006, 1_007]);
    assert_eq!(after["game"]["popped"], 5);
    // a bomb in the blast goes off too: the shot lands beside one of two bombs next to each other, and both go with what is around them
    let (puzzle, state) = scene(1, 700_000, &[(0, false), (1, false), (BOMB, false), (BOMB, false), (0, false), (1, false), (2, false), (0, false), (1, false), (2, false)]);
    let after = shot_at(&puzzle, state, 1, 3, 1_010);
    assert!(ids(&after).iter().all(|&id| id != 1_002 && id != 1_003) && ids(&after).len() <= 5, "{:?}", ids(&after));
    // a bomb nothing landed beside stays
    let (puzzle, state) = scene(1, 700_000, &[(0, false), (1, false), (BOMB, false), (2, false), (0, false), (1, false), (2, false)]);
    let after = shot_at(&puzzle, state, 1, 5, 1_010);
    assert_eq!(after["game"]["marbles"].as_array().unwrap().len(), 8);
}

/// A burst thaws the ice beside it, and the thawed marble bursts on if it now makes three; ice takes no part before.
#[test]
fn ice_thaws_beside_a_burst() {
    let (puzzle, state) = scene(1, 700_000, &[(2, false), (0, false), (0, false), (1, true), (1, false), (1, false), (2, false)]);
    // the shot makes three red: the ice beside them thaws and with its two friends makes three blue
    let after = shot_at(&puzzle, state, 0, 2, 1_010);
    assert_eq!(ids(&after), [1_000, 1_006]);
    assert_eq!(after["game"]["best_chain"], 2);
    // ice takes no part: two blue and the ice beside them are not three
    let (puzzle, state) = scene(1, 700_000, &[(2, false), (0, false), (1, true), (1, false), (2, false), (0, false)]);
    let after = shot_at(&puzzle, state, 1, 3, 1_010);
    assert_eq!(after["game"]["marbles"].as_array().unwrap().len(), 7);
    assert_eq!(after["game"]["marbles"].as_array().unwrap().iter().filter(|m| m["ice"] == true).count(), 1);
}

/// A stone matches nothing, and goes when both its neighbours have burst (one side is enough at an end of the chain).
#[test]
fn a_stone_goes_when_both_neighbours_burst() {
    let (puzzle, state) = scene(1, 700_000, &[(2, false), (0, false), (0, false), (STONE, false), (1, false), (1, false), (2, false)]);
    let after = shot_at(&puzzle, state, 0, 2, 1_010);
    assert_eq!(ids(&after), [1_000, 1_003, 1_004, 1_005, 1_006]);
    assert_eq!(after["game"]["marbles"][1]["crack"], 1, "the stone is cracked on the side that burst");
    // the other side bursts: the stone goes with it
    let k = ids(&after).iter().position(|&id| id == 1_005).unwrap();
    let after = shot_at(&puzzle, after, 1, k, 5_010);
    assert_eq!(ids(&after), [1_000, 1_006]);
    // a stone is no part of a burst: three stones' worth of colour beside it make nothing of it
    let (puzzle, state) = scene(1, 700_000, &[(2, false), (0, false), (STONE, false), (0, false), (0, false), (2, false)]);
    let after = shot_at(&puzzle, state, 0, 4, 1_010);
    assert!(ids(&after).contains(&1_002), "the stone does not join the red");
}

/// A shot flies over a marble under a tunnel.
#[test]
fn a_tunnel_hides_the_marbles_under_it() {
    let (mut puzzle, state) = scene(1, 700_000, &[(0, false), (1, false), (2, false)]);
    puzzle["tunnels"] = json!([[600_000, 900_000]]);
    // aimed at the middle one, the shot flies on out of the field
    let after = shot_at(&puzzle, state, 0, 1, 1_010);
    assert_eq!(ids(&after), [1_000, 1_001, 1_002]);
    assert_eq!(after["game"]["shots"].as_array().unwrap().len(), 0);
}

/// The last marble out ends the level "clear", and the shooter only gets colours still in the chain.
#[test]
fn the_whole_chain_gone_ends_clear() {
    let (puzzle, state) = scene(1, 700_000, &[(0, false), (0, false)]);
    let after = shot_at(&puzzle, state, 0, 1, 1_010);
    assert_eq!(after["ended"], "clear");
    assert_eq!(after["game"]["used"], 1);
    for n in 1..=LEVELS.len() {
        let puzzle = level(n);
        let state = ok("marble_run.start", json!({"puzzle": puzzle}));
        let colours: Vec<u64> = puzzle["chain"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap()).map(|c| if c >= ICE as u64 { c - ICE as u64 } else { c }).collect();
        assert!([&state["game"]["now"], &state["game"]["next"]].iter().all(|c| colours.contains(&c.as_u64().unwrap())), "level {n}");
    }
}

/// Levels tried before they are in `levels.rs`: `SPEC=/tmp/mrgen/spec.json cargo test … try -- --ignored --nocapture`, the file a list of
/// `{corners, at, chain, speed, tunnels, stars}` (and `n`, the level's number, which is the seed it is played with); prints how the computer plays each and what a person sees of the track.
#[test]
#[ignore]
fn try_levels() {
    let spec: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(std::env::var("SPEC").unwrap()).unwrap()).unwrap();
    let only: Option<usize> = std::env::var("LEVEL").ok().and_then(|v| v.parse().ok());
    println!("level  chain  speed  used  ended  seconds  popped  seen  head");
    for (k, l) in spec.iter().enumerate().filter(|(k, _)| only.is_none_or(|o| o == k + 1)) {
        let mut puzzle = level(1);
        let corners: Vec<[i64; 2]> = l["corners"].as_array().unwrap().iter().map(|c| [c[0].as_i64().unwrap(), c[1].as_i64().unwrap()]).collect();
        puzzle["path"] = json!(track(&corners));
        puzzle["at"] = l["at"].clone();
        puzzle["seed"] = l.get("n").cloned().unwrap_or(json!(k + 1));
        let len = (puzzle["path"].as_array().unwrap().len() as i64 - 1) * 10_000;
        puzzle["chain"] = json!(codes(l["chain"].as_str().unwrap()));
        puzzle["speed"] = l["speed"].clone();
        puzzle["max_speed"] = l["speed"].clone();
        puzzle["tunnels"] = json!(l["tunnels"].as_array().unwrap().iter().map(|t| [t[0].as_i64().unwrap() * len / 1_000, t[1].as_i64().unwrap() * len / 1_000]).collect::<Vec<_>>());
        let solved = ok("marble_run.solve", json!({"puzzle": puzzle}));
        let (all, head) = shown(&puzzle);
        println!("{:5} {:6} {:6} {:5} {:>7} {:8} {:7} {all:5.2} {head:5.2}", k + 1, puzzle["chain"].as_array().unwrap().len(), l["speed"], solved["result"]["used"], solved["result"]["ended"].as_str().unwrap(), solved["result"]["ms"].as_i64().unwrap() / 1_000, solved["result"]["popped"]);
    }
}
