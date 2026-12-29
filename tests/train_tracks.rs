//! Train Tracks (src/train_tracks.rs): every level and a spread of dailies have exactly one railway, a second solver
//! written from the rules alone agrees on the small boards, and wrong tracks are never taken for solved.

use game_engine::train_tracks::{self, Puzzle, SIDES};
use game_engine::{LEVELS, call};
use serde_json::{Value, json};
use std::time::Instant;

fn ask(fn_name: &str, args: Value) -> Value {
    serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap()
}

/// Every way from the way in to the way out with these counts and given pieces, walked one by one.
fn walks(p: &Puzzle) -> usize {
    fn go(p: &Puzzle, r: isize, c: isize, from: u8, t: &mut Vec<u8>) -> usize {
        let n = p.size as isize;
        if r < 0 || c < 0 || r >= n || c >= n || t[(r * n + c) as usize] != 0 {
            return 0;
        }
        let k = (r * n + c) as usize;
        let mut found = 0;
        for (side, dr, dc) in [(SIDES[0], -1, 0), (SIDES[1], 0, 1), (SIDES[2], 1, 0), (SIDES[3], 0, -1)] {
            if side == from {
                continue;
            }
            t[k] = from | side;
            if r == n - 1 && c == p.exit as isize && side == SIDES[2] {
                let row = |i: usize| (0..p.size).filter(|j| t[i * p.size + j] != 0).count() as u8;
                let col = |i: usize| (0..p.size).filter(|j| t[j * p.size + i] != 0).count() as u8;
                let fits = (0..p.size).all(|i| row(i) == p.row_counts[i] && col(i) == p.col_counts[i]);
                found += (fits && p.givens.iter().all(|&g| t[g] == p.solution[g])) as usize;
            } else {
                let back = SIDES[(SIDES.iter().position(|&s| s == side).unwrap() + 2) % 4];
                found += go(p, r + dr, c + dc, back, t);
            }
        }
        t[k] = 0;
        found
    }
    go(p, p.entry as isize, 0, SIDES[3], &mut vec![0; p.size * p.size])
}

fn good(name: &str, p: &Puzzle) {
    let (found, done) = train_tracks::solve(p, 2, 1_000_000);
    assert!(done && found.len() == 1 && found[0] == p.solution, "{name}: {} railways", found.len());
    assert!(train_tracks::check(p, &p.solution).solved, "{name}");
    if p.size <= 5 {
        assert_eq!(walks(p), 1, "{name}");
    }
}

#[test]
fn levels_have_one_railway() {
    let mut worst = 0;
    for level in 1..=LEVELS {
        let start = Instant::now();
        let (p, _) = train_tracks::level(level);
        worst = worst.max(start.elapsed().as_millis());
        good(&format!("level {level}"), &p);
        let laid = p.solution.iter().filter(|&&t| t != 0).count();
        println!("level {level}: {0} x {0}, {laid} pieces, {1} given", p.size, p.givens.len());
    }
    println!("slowest level: {worst} ms");
    assert_eq!((train_tracks::level(1).0.size, train_tracks::level(50).0.size), (5, 9));
    assert_eq!(train_tracks::level(23).0.solution, train_tracks::level(23).0.solution);
}

#[test]
fn dailies_have_one_railway() {
    let mut worst = 0;
    for day in 19_000..19_300 {
        let like = day % LEVELS + 1;
        let start = Instant::now();
        let (p, _) = train_tracks::daily(day, like);
        worst = worst.max(start.elapsed().as_millis());
        good(&format!("day {day}"), &p);
    }
    println!("slowest daily: {worst} ms");
}

#[test]
fn wrong_tracks_are_not_solved() {
    for level in [1, 12, 27, 44] {
        let p = train_tracks::level(level).0;
        assert!(!train_tracks::check(&p, &vec![0; p.size * p.size]).solved);
        for k in 0..p.solution.len() {
            for side in SIDES {
                let mut t = p.solution.clone();
                t[k] ^= side;
                assert!(!train_tracks::check(&p, &t).solved, "level {level}: cell {k}, side {side}");
            }
        }
    }
}

#[test]
fn the_calls() {
    let lv = ask("train_tracks.level", json!({"level": 3}))["ok"].clone();
    let mut args = lv.clone();
    args["tracks"] = lv["solution"].clone();
    assert_eq!(ask("train_tracks.check", args.clone())["ok"]["solved"], true);
    args["tracks"] = json!([15]);
    assert!(ask("train_tracks.check", args.clone()).get("error").is_some());
    args["tracks"] = lv["solution"].clone();
    args["entry"] = json!(40);
    assert!(ask("train_tracks.check", args).get("error").is_some());
    assert_eq!(ask("train_tracks.stars", json!({"par_s": 45, "ms": 45_000}))["ok"], 3);
}
