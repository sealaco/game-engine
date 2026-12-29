//! Pearls, Battleships, Galaxies and Untangle: every level and a spread of dailies have exactly one answer (Untangle:
//! one with no crossing), the answer passes the check and a wrong one doesn't. Reversi: the known counts of positions,
//! and each level stronger than the one before.

use game_engine::{LEVELS, battleships, call, galaxies, pearls, reversi, untangle};
use serde_json::{Value, json};
use std::time::Instant;

fn each<T>(game: &str, level: impl Fn(u32) -> (T, u32), daily: impl Fn(u32, u32) -> (T, u32), good: impl Fn(&str, &T) -> String) {
    let mut worst = 0;
    for n in 1..=LEVELS {
        let start = Instant::now();
        let (p, _) = level(n);
        worst = worst.max(start.elapsed().as_millis());
        let said = good(&format!("{game} level {n}"), &p);
        if n % 7 == 1 {
            println!("{game} {n}: {said}");
        }
    }
    println!("{game}: slowest level {worst} ms");
    worst = 0;
    for day in 19_000..19_150 {
        let start = Instant::now();
        let (p, _) = daily(day, day % LEVELS + 1);
        worst = worst.max(start.elapsed().as_millis());
        good(&format!("{game} day {day}"), &p);
    }
    println!("{game}: slowest daily {worst} ms");
}

#[test]
fn pearls_have_one_loop() {
    each("pearls", pearls::level, pearls::daily, |name, p| {
        let (found, done) = pearls::solve(p.size, &p.pearls, 2, 1_000_000);
        assert!(done && found == [p.solution.clone()], "{name}: {} loops", found.len());
        assert!(pearls::check(p.size, &p.pearls, &p.solution).solved, "{name}");
        for k in 0..p.solution.len() {
            for side in [1, 2, 4, 8] {
                let mut t = p.solution.clone();
                t[k] ^= side;
                assert!(!pearls::check(p.size, &p.pearls, &t).solved, "{name}");
            }
        }
        assert!(p.pearls.iter().filter(|&&v| v == 2).count() >= 2, "{name}");
        format!("{0} x {0}, {1} white {2} black", p.size, p.pearls.iter().filter(|&&v| v == 1).count(), p.pearls.iter().filter(|&&v| v == 2).count())
    });
}

/// Every closed loop of a small board, walked one by one, against the solver.
#[test]
fn pearls_small_boards_by_brute_force() {
    fn walk(n: usize, k: usize, from: u8, start: usize, t: &mut Vec<u8>, pearls: &[u8], found: &mut usize) {
        for (side, back, next) in [(1u8, 4u8, k.checked_sub(n)), (2, 8, (k % n + 1 < n).then_some(k + 1)), (4, 1, (k + n < n * n).then_some(k + n)), (8, 2, (k % n > 0).then(|| k - 1))] {
            let Some(o) = next.filter(|_| side != from) else { continue };
            t[k] = from | side;
            if o == start {
                // each loop is met both ways round: count the one that leaves its first cell to the right
                let first = t[start];
                t[start] = 2 | back;
                if back == 4 && first == 2 {
                    *found += pearls::check(n, pearls, t).solved as usize;
                }
                t[start] = first;
            } else if o > start && t[o] == 0 {
                walk(n, o, back, start, t, pearls, found);
            }
        }
        t[k] = 0;
    }
    for level in 1..=10 {
        let p = pearls::level(level).0;
        let n = p.size;
        let mut found = 0;
        for start in 0..n * n {
            if start % n + 1 < n && start + n < n * n {
                // the loop's first cell (by row, then column) is a corner: right and down
                let mut t = vec![0; n * n];
                t[start] = 2;
                walk(n, start + 1, 8, start, &mut t, &p.pearls, &mut found);
            }
        }
        assert_eq!(found, 1, "level {level}");
    }
}

#[test]
fn battleships_have_one_fleet() {
    each("battleships", battleships::level, battleships::daily, |name, p| {
        let (found, done) = battleships::solve(p, 2, 30_000_000);
        assert!(done && found == [p.solution.clone()], "{name}: {} fleets, {done}", found.len());
        let parts: Vec<usize> = (0..p.solution.len()).filter(|&k| p.solution[k] != 0).collect();
        let check = |parts: &[usize]| battleships::check(p.size, &p.fleet, &p.row_counts, &p.col_counts, parts);
        assert!(check(&parts).solved && !check(&parts[1..]).solved && !check(&[]).solved, "{name}");
        format!("{0} x {0}, {1} shown", p.size, p.givens.len())
    });
}

#[test]
fn galaxies_have_one_division() {
    each("galaxies", galaxies::level, galaxies::daily, |name, p| {
        let (found, done) = galaxies::solve(p.size, &p.stars, 2, 1_000_000);
        assert!(done && found == [p.solution.clone()], "{name}: {} divisions", found.len());
        let mut owner: Vec<Option<usize>> = p.solution.iter().map(|&s| Some(s)).collect();
        assert!(galaxies::check(p.size, &p.stars, &owner).solved, "{name}");
        for k in 0..owner.len() {
            let was = std::mem::replace(&mut owner[k], Some((p.solution[k] + 1) % p.stars.len()));
            assert!(!galaxies::check(p.size, &p.stars, &owner).solved, "{name}");
            owner[k] = was;
        }
        format!("{0} x {0}, {1} stars", p.size, p.stars.len())
    });
}

#[test]
fn tangles_come_undone() {
    each("untangle", untangle::level, untangle::daily, |name, p| {
        assert!(untangle::check(&p.solution, &p.strings).solved, "{name}");
        let start = untangle::check(&p.knots, &p.strings);
        assert!(!start.solved, "{name}");
        format!("{} knots, {} strings, {} crossed", p.knots.len(), p.strings.len(), start.crossed.len())
    });
}

fn paths(b: reversi::Board, depth: u32, waited: bool) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = b.moves();
    if moves == 0 {
        return if waited { 1 } else { paths(b.turned(), depth - 1, true) };
    }
    (0..64).filter(|k| moves >> k & 1 == 1).map(|k| paths(b.after(k), depth - 1, false)).sum()
}

#[test]
fn reversi_counts_and_levels() {
    let first = reversi::start().state.board().unwrap();
    for (d, known) in [4, 12, 56, 244, 1_396, 8_200, 55_092, 390_216, 3_005_288].into_iter().enumerate() {
        assert_eq!(paths(first, d as u32 + 1, false), known, "depth {}", d + 1);
    }
    let mut worst = 0;
    for (weak, games) in [(0, 40), (1, 40), (2, 16)] {
        let (mut won, mut lost) = (0, 0);
        for seed in 0..games {
            // the stronger is dark in every other game
            let strong_dark = seed % 2 == 0;
            let mut v = reversi::start();
            for n in 0..200 {
                if v.over.is_some() {
                    break;
                }
                let strong = v.state.light != strong_dark;
                let start = Instant::now();
                let at = reversi::reply(&v.state, weak + strong as usize, seed * 1_000 + n).unwrap().unwrap();
                worst = worst.max(start.elapsed().as_millis());
                v = reversi::play(&v.state, at).unwrap();
            }
            match v.over.expect("a game ends") {
                "draw" => {}
                side if (side == "dark") == strong_dark => won += 1,
                _ => lost += 1,
            }
        }
        println!("reversi level {} against {weak}: won {won}, lost {lost} of {games}", weak + 1);
        assert!(won > lost * 2);
    }
    println!("reversi: slowest reply {worst} ms");
}

#[test]
fn the_calls() {
    let ask = |name: &str, args: Value| -> Value { serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap() };
    for (game, key, of) in [("pearls", "loops", "solution"), ("untangle", "knots", "solution"), ("galaxies", "owner", "solution")] {
        let mut lv = ask(&format!("{game}.level"), json!({"level": 4}))["ok"].clone();
        lv[key] = lv[of].clone();
        assert_eq!(ask(&format!("{game}.check"), lv.clone())["ok"]["solved"], true, "{game}");
        lv[key] = json!([99]);
        assert!(ask(&format!("{game}.check"), lv).get("error").is_some(), "{game}");
    }
    let mut lv = ask("battleships.level", json!({"level": 4}))["ok"].clone();
    lv["parts"] = lv["solution"].as_array().unwrap().iter().enumerate().filter(|(_, v)| **v != json!(0)).map(|(k, _)| json!(k)).collect();
    assert_eq!(ask("battleships.check", lv)["ok"]["solved"], true);
    let v = ask("reversi.start", json!({}))["ok"].clone();
    assert_eq!(v["moves"].as_array().unwrap().len(), 4);
    assert!(ask("reversi.play", json!({"state": v["state"], "at": 0})).get("error").is_some());
    assert_eq!(ask("reversi.play", json!({"state": v["state"], "at": v["moves"][0]["at"]}))["ok"]["dark"], 4);
}
