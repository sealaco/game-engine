//! Untangle: knots joined by strings, all in a tangle. Drag the knots until no two strings cross. The strings come from
//! a drawing where none do, so it can always be done, often in many ways. Places are `SIDE` × `SIDE` units.

use crate::rng::Rng;
use serde::Serialize;

pub const SIDE: i64 = 1_000;

pub struct Puzzle {
    /// Where each knot starts.
    pub knots: Vec<[i64; 2]>,
    /// The knots each string joins.
    pub strings: Vec<[usize; 2]>,
    /// A drawing with no crossing.
    pub solution: Vec<[i64; 2]>,
}

/// Which side of the line a → b the point c is on.
fn side(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> i64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).signum()
}

fn between(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> bool {
    (0..2).all(|i| c[i] >= a[i].min(b[i]) && c[i] <= a[i].max(b[i]))
}

/// Whether two strings cross or touch; two from the same knot, whether one lies over the other.
fn cross(at: &[[i64; 2]], p: [usize; 2], q: [usize; 2]) -> bool {
    if let Some(&shared) = p.iter().find(|k| q.contains(k)) {
        let far = |s: [usize; 2]| at[if s[0] == shared { s[1] } else { s[0] }];
        let (o, a, b) = (at[shared], far(p), far(q));
        return side(o, a, b) == 0 && (a[0] - o[0]) * (b[0] - o[0]) + (a[1] - o[1]) * (b[1] - o[1]) > 0;
    }
    let (a, b, c, d) = (at[p[0]], at[p[1]], at[q[0]], at[q[1]]);
    let (s1, s2, s3, s4) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    (s1 != s2 && s3 != s4) || (s1 == 0 && between(a, b, c)) || (s2 == 0 && between(a, b, d)) || (s3 == 0 && between(c, d, a)) || (s4 == 0 && between(c, d, b))
}

/// The strings that cross another, with the knots at `at`.
pub fn crossed(at: &[[i64; 2]], strings: &[[usize; 2]]) -> Vec<usize> {
    (0..strings.len()).filter(|&i| (0..strings.len()).any(|j| i != j && cross(at, strings[i], strings[j]))).collect()
}

/// `count` knots spread over the board, joined to near ones by strings that don't cross (each to `most` at most), then
/// put round a circle in a random order.
pub fn make_puzzle(rng: &mut Rng, count: usize, most: usize) -> Puzzle {
    loop {
        // a rough grid, so that none are on top of each other
        let cols = (1..).find(|c| c * c >= count).unwrap();
        let step = (SIDE - 160) / cols as i64;
        let mut spots: Vec<usize> = (0..cols * cols).collect();
        rng.shuffle(&mut spots);
        let solution: Vec<[i64; 2]> = spots[..count]
            .iter()
            .map(|&s| [s % cols, s / cols].map(|v| 80 + v as i64 * step + step / 2 + rng.between(-step / 3, step / 3)))
            .collect();
        let far = |a: usize, b: usize| (0..2).map(|i| (solution[a][i] - solution[b][i]).pow(2)).sum::<i64>();
        let mut pairs: Vec<[usize; 2]> = (0..count).flat_map(|a| (a + 1..count).map(move |b| [a, b])).collect();
        pairs.sort_by_key(|p| far(p[0], p[1]));
        let mut strings: Vec<[usize; 2]> = vec![];
        let mut held = vec![0; count];
        for p in pairs {
            if held[p[0]] < most && held[p[1]] < most && !strings.iter().any(|&q| cross(&solution, p, q)) {
                p.iter().for_each(|&k| held[k] += 1);
                strings.push(p);
            }
        }
        if held.iter().any(|&h| h < 2) {
            continue;
        }
        // all one piece
        let mut seen = vec![false; count];
        let mut stack = vec![0];
        while let Some(k) = stack.pop() {
            if !std::mem::replace(&mut seen[k], true) {
                stack.extend(strings.iter().filter(|s| s.contains(&k)).map(|s| s[0] + s[1] - k));
            }
        }
        if seen.contains(&false) {
            continue;
        }
        let mut order: Vec<usize> = (0..count).collect();
        rng.shuffle(&mut order);
        let mut knots = vec![[0; 2]; count];
        for (i, &k) in order.iter().enumerate() {
            knots[k] = round(i, count);
        }
        if crossed(&knots, &strings).len() * 2 >= strings.len() {
            return Puzzle { knots, strings, solution };
        }
    }
}

/// Place `i` of `count` on a circle.
fn round(i: usize, count: usize) -> [i64; 2] {
    let a = i as f64 / count as f64 * std::f64::consts::TAU;
    [a.sin(), -a.cos()].map(|v| SIDE / 2 + (v * 430.0).round() as i64)
}

/// A level's knots, strings a knot at most and par seconds, from 1.
fn level_row(level: u32) -> (usize, usize, u32) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    let count = 6 + i * 22 / 49;
    (count, if i < 8 { 3 } else { 4 + i / 25 }, 20 + (count * count) as u32 * 2 / 5)
}

#[derive(Serialize)]
pub struct Check {
    pub crossed: Vec<usize>,
    pub solved: bool,
}

pub fn check(at: &[[i64; 2]], strings: &[[usize; 2]]) -> Check {
    let crossed = crossed(at, strings);
    Check { solved: crossed.is_empty(), crossed }
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (count, most, par) = level_row(level);
    (make_puzzle(rng, count, most), par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("untangle", level), level)
}

/// The daily tangle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("untangle.daily", day), like)
}
