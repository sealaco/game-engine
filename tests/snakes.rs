//! Snakes: every level (and a spread of dailies) is the same twice, is laid on the board with no snake in its own way, is cleared
//! by the game's own hint alone from the start, and gets harder as the levels climb; `check` is the rules as a plain walk would
//! have them, and `hint` finds a right tap from any state a player can be in.

use game_engine::snakes::{self as sn, Puzzle};
use std::time::Instant;

/// A board that holds together: snakes on the board, in whole pieces, one cell each, none on a hole or in its own way.
fn sound(name: &str, p: &Puzzle) {
    let mut seen = vec![false; p.cols * p.rows];
    for &h in &p.holes {
        seen[h] = true;
    }
    for (i, s) in p.snakes.iter().enumerate() {
        assert!(s.len() >= 2, "{name}: snake {i} is too short");
        for w in s.windows(2) {
            let ((a, b), (c, d)) = (((w[0] / p.cols) as i32, (w[0] % p.cols) as i32), ((w[1] / p.cols) as i32, (w[1] % p.cols) as i32));
            assert_eq!((a - c).abs() + (b - d).abs(), 1, "{name}: snake {i} breaks");
        }
        for &c in s {
            assert!(c < p.cols * p.rows && !seen[c], "{name}: snake {i} lies on a cell twice or on a hole");
            seen[c] = true;
        }
    }
    // no snake lies in its own way
    for (i, s) in p.snakes.iter().enumerate() {
        let (dr, dc) = [(-1i32, 0i32), (0, 1), (1, 0), (0, -1)][sn::dir_of(p.cols, s)];
        let (mut r, mut c) = ((s[0] / p.cols) as i32 + dr, (s[0] % p.cols) as i32 + dc);
        while (0..p.rows as i32).contains(&r) && (0..p.cols as i32).contains(&c) {
            assert!(!s.contains(&(r as usize * p.cols + c as usize)), "{name}: snake {i} is in its own way");
            (r, c) = (r + dr, c + dc);
        }
    }
}

/// The rules by a plain walk, cell by cell, to hold `check` to: who a tap on `i` would bump into, and how far it runs first.
fn walk(p: &Puzzle, gone: &[bool], i: usize) -> (Option<usize>, usize) {
    let (dr, dc) = [(-1i32, 0i32), (0, 1), (1, 0), (0, -1)][sn::dir_of(p.cols, &p.snakes[i])];
    let (mut r, mut c) = ((p.snakes[i][0] / p.cols) as i32 + dr, (p.snakes[i][0] % p.cols) as i32 + dc);
    let mut steps = 0;
    while (0..p.rows as i32).contains(&r) && (0..p.cols as i32).contains(&c) {
        let cell = r as usize * p.cols + c as usize;
        if let Some(o) = (0..p.snakes.len()).find(|&o| !gone[o] && p.snakes[o].contains(&cell)) {
            return (Some(o), steps);
        }
        (r, c, steps) = (r + dr, c + dc, steps + 1);
    }
    (None, steps)
}

/// The hint's way through a board from `gone`: the taps, each of which must leave.
fn clear(p: &Puzzle, mut gone: Vec<bool>) -> Vec<usize> {
    let mut order = vec![];
    while !sn::check(p, &gone).solved {
        let i = sn::hint(p, &gone).expect("a hint while snakes are left");
        assert!(sn::check(p, &gone).free.contains(&i), "the hint is a snake that cannot leave");
        gone[i] = true;
        order.push(i);
    }
    assert!(sn::hint(p, &gone).is_none());
    order
}

#[test]
fn every_level_clears_by_hint() {
    let mut worst = 0;
    let mut rows = vec![];
    for n in 1..=100 {
        let start = Instant::now();
        let (p, par_s) = sn::level(n);
        worst = worst.max(start.elapsed().as_millis());
        let name = format!("level {n}");
        sound(&name, &p);
        let none = vec![false; p.snakes.len()];
        assert_eq!(sn::check(&p, &none).free.len(), p.free, "{name}");
        assert_eq!(clear(&p, none).len(), p.snakes.len(), "{name}");
        assert!(p.cols <= 10 && p.rows <= 13, "{name}: a board of {} × {}", p.cols, p.rows);
        assert!(par_s > 0);
        let cells = p.cols * p.rows - p.holes.len();
        let covered: usize = p.snakes.iter().map(|s| s.len()).sum();
        rows.push((n, p.cols, p.rows, p.holes.len(), p.snakes.len(), covered * 100 / cells, p.free, p.depth, sn::hardness(&p)));
    }
    println!("level  board    holes snakes fill% free depth traps");
    for r in rows.iter().filter(|r| r.0 % 10 == 1 || r.0 % 10 == 0) {
        println!("{:>5}  {:>2} × {:<2}  {:>4} {:>6} {:>5} {:>4} {:>5} {:>5}", r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8);
    }
    println!("slowest level {worst} ms");
    // harder as the levels climb: each ten, on average, asks more than the ten before (a breath apart)
    let mean = |from: usize| rows[from..from + 10].iter().map(|r| r.8).sum::<usize>() / 10;
    for from in (0..90).step_by(10) {
        assert!(mean(from) < mean(from + 10), "levels {}-{} ask {} and the next ten {}", from + 1, from + 10, mean(from), mean(from + 10));
    }
    // a breath: a tenth level asks less than the level before it (from the 20s on)
    for n in (20..=100).step_by(10) {
        assert!(rows[n - 1].8 < rows[n - 2].8, "level {n} is no breath");
    }
}

#[test]
fn dailies_clear_by_hint() {
    for day in 19_000..19_040 {
        let started = Instant::now();
        let (p, _) = sn::daily(day, day % 50 + 1);
        // far over what it takes: only a search run wild is caught, not a busy machine
        assert!(started.elapsed().as_millis() < 2_000, "day {day} took {:?}", started.elapsed());
        sound(&format!("day {day}"), &p);
        assert_eq!(clear(&p, vec![false; p.snakes.len()]).len(), p.snakes.len());
    }
}

#[test]
fn same_seed_same_board() {
    for n in [1, 20, 55, 100] {
        let (a, _) = sn::level(n);
        let (b, _) = sn::level(n);
        assert!(a.snakes == b.snakes && a.holes == b.holes, "level {n}");
    }
}

#[test]
fn check_is_the_plain_rules() {
    let mut seed = 7u64;
    for n in [3, 17, 40, 63, 90] {
        let (p, _) = sn::level(n);
        // a random order of leavings: taps that bump are left out, as in play
        let mut gone = vec![false; p.snakes.len()];
        loop {
            let c = sn::check(&p, &gone);
            for i in (0..p.snakes.len()).filter(|&i| !gone[i]) {
                let (by, steps) = walk(&p, &gone, i);
                assert_eq!((c.by[i], c.reach[i]), (by, steps), "level {n}, snake {i}");
                assert_eq!(c.free.contains(&i), by.is_none());
            }
            if c.solved {
                break;
            }
            // the hint works from where this player is
            assert!(c.free.contains(&sn::hint(&p, &gone).unwrap()));
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            gone[c.free[(seed >> 33) as usize % c.free.len()]] = true;
        }
    }
}

#[test]
fn few_leave_at_the_start() {
    for n in 1..=100 {
        let (p, _) = sn::level(n);
        let most = if n <= 3 { 2 } else { 1 + p.snakes.len() / 5 };
        assert!(p.free <= most, "level {n}: {} of {} snakes are free", p.free, p.snakes.len());
        assert!(p.depth >= 2 && p.depth * 2 >= p.snakes.len().min(8), "level {n}: chains no longer than {}", p.depth);
    }
}

#[test]
fn pictures_are_whole() {
    let mut shaped = 0;
    for n in 1..=100 {
        let (p, _) = sn::level(n);
        if p.holes.is_empty() {
            continue;
        }
        shaped += 1;
        // the cells left in the board are one piece
        let on: Vec<usize> = (0..p.cols * p.rows).filter(|c| !p.holes.contains(c)).collect();
        let mut seen = vec![on[0]];
        let mut at = 0;
        while at < seen.len() {
            let c = seen[at];
            at += 1;
            for o in [(c % p.cols > 0).then(|| c - 1), (c % p.cols + 1 < p.cols).then(|| c + 1), (c >= p.cols).then(|| c - p.cols), (c + p.cols < p.cols * p.rows).then(|| c + p.cols)].into_iter().flatten() {
                if on.contains(&o) && !seen.contains(&o) {
                    seen.push(o);
                }
            }
        }
        assert_eq!(seen.len(), on.len(), "level {n}: the picture is in pieces");
    }
    println!("{shaped} levels fill a picture");
    assert!(shaped >= 15);
}

#[test]
fn stars_by_misses() {
    assert_eq!((sn::stars(0), sn::stars(1), sn::stars(2), sn::stars(7)), (3, 2, 1, 1));
}
