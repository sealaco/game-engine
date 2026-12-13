//! Cage Maths (the KenKen idea): fill the grid with 1 to N, each once in every row and column, so
//! the numbers in each cage make its target with its operation (12+, 2÷, 3−, 24×; a cage of one
//! cell is its number). Exactly one solution. The same rules as the server's
//! `apps/api/app/games/cage_maths/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A cage: its cells (sorted), its operation ("=", "+", "-", "×", "÷") and its target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cage {
    pub cells: Vec<usize>,
    pub op: String,
    pub target: u64,
}

fn latin(rng: &mut Rng, n: usize) -> Vec<u8> {
    fn order(rng: &mut Rng, n: usize) -> Vec<u8> {
        let mut v: Vec<u8> = (1..=n as u8).collect();
        rng.shuffle(&mut v);
        v
    }
    #[allow(clippy::too_many_arguments)]
    fn fill(
        rng: &mut Rng,
        n: usize,
        k: usize,
        grid: &mut [u8],
        rows: &mut [u32],
        cols: &mut [u32],
        nodes: &mut usize,
    ) -> bool {
        if k == n * n {
            return true;
        }
        *nodes += 1;
        if *nodes > 20_000 {
            return false;
        }
        let (r, c) = (k / n, k % n);
        for v in order(rng, n) {
            let bit = 1 << v;
            if rows[r] & bit != 0 || cols[c] & bit != 0 {
                continue;
            }
            grid[k] = v;
            rows[r] |= bit;
            cols[c] |= bit;
            if fill(rng, n, k + 1, grid, rows, cols, nodes) {
                return true;
            }
            rows[r] &= !bit;
            cols[c] &= !bit;
        }
        false
    }
    let mut grid = vec![0; n * n];
    let (mut rows, mut cols, mut nodes) = (vec![0; n], vec![0; n], 0);
    if fill(rng, n, 0, &mut grid, &mut rows, &mut cols, &mut nodes) {
        return grid;
    }
    let (rs, cs) = (order(rng, n), order(rng, n));
    (0..n * n)
        .map(|k| (rs[k / n] + cs[k % n]) % n as u8 + 1)
        .collect()
}

fn op(rng: &mut Rng, values: &[u8], ops: &str) -> (String, u64) {
    let v: Vec<u64> = values.iter().map(|&x| x as u64).collect();
    if v.len() == 1 {
        return ("=".into(), v[0]);
    }
    if v.len() == 2 {
        let (a, b) = (v[0].max(v[1]), v[0].min(v[1]));
        if ops == "all" && a % b == 0 && rng.unit() < 0.55 {
            return ("÷".into(), a / b);
        }
        if ops != "add" && rng.unit() < 0.55 {
            return ("-".into(), a - b);
        }
        if ops == "all" && rng.unit() < 0.35 {
            return ("×".into(), a * b);
        }
        return ("+".into(), a + b);
    }
    let product: u64 = v.iter().product();
    if ops == "all" && product <= 2000 && rng.unit() < 0.4 {
        return ("×".into(), product);
    }
    ("+".into(), v.iter().sum())
}

fn sides(n: usize, k: usize) -> Vec<usize> {
    let (r, c) = (k / n, k % n);
    let mut out = vec![];
    if r > 0 {
        out.push(k - n);
    }
    if r + 1 < n {
        out.push(k + n);
    }
    if c > 0 {
        out.push(k - 1);
    }
    if c + 1 < n {
        out.push(k + 1);
    }
    out
}

fn cut(rng: &mut Rng, n: usize, max_cage: usize) -> Vec<Vec<usize>> {
    let none = usize::MAX;
    let mut owner = vec![none; n * n];
    let mut cages: Vec<Vec<usize>> = vec![];
    let mut cells: Vec<usize> = (0..n * n).collect();
    rng.shuffle(&mut cells);
    for start in cells {
        if owner[start] != none {
            continue;
        }
        let x = rng.unit();
        let mut size = if x < 0.08 {
            1
        } else if x < 0.5 {
            2
        } else if x < 0.8 {
            3
        } else {
            4
        };
        if size >= 4 && max_cage >= 5 && rng.unit() < 0.35 {
            size = 5;
        }
        let size = size.min(max_cage);
        let cid = cages.len();
        let mut cage = vec![start];
        owner[start] = cid;
        while cage.len() < size {
            let mut options = vec![];
            for &k in &cage {
                for m in sides(n, k) {
                    if owner[m] == none && !options.contains(&m) {
                        options.push(m);
                    }
                }
            }
            if options.is_empty() {
                break;
            }
            let m = options[rng.below(options.len())];
            owner[m] = cid;
            cage.push(m);
        }
        cages.push(cage);
    }
    for cid in 0..cages.len() {
        // A lone cell joins a small neighbouring cage, mostly.
        if cages[cid].len() != 1 || rng.unit() < 0.3 {
            continue;
        }
        let k = cages[cid][0];
        let near: Vec<usize> = sides(n, k)
            .into_iter()
            .map(|m| owner[m])
            .filter(|&o| o != cid && !cages[o].is_empty() && cages[o].len() < max_cage)
            .collect();
        if near.is_empty() {
            continue;
        }
        let other = near[rng.below(near.len())];
        cages[other].push(k);
        owner[k] = other;
        cages[cid].clear();
    }
    cages.into_iter().filter(|c| !c.is_empty()).collect()
}

/// Whether a cage's full set of values makes its target.
pub fn cage_ok(op: &str, target: u64, values: &[u8]) -> bool {
    let v: Vec<u64> = values.iter().map(|&x| x as u64).collect();
    match op {
        "=" => v[0] == target,
        "+" => v.iter().sum::<u64>() == target,
        "×" => v.iter().product::<u64>() == target,
        _ => {
            let (a, b) = (*v.iter().max().unwrap(), *v.iter().min().unwrap());
            if op == "-" {
                a - b == target
            } else {
                a == b * target
            }
        }
    }
}

/// Every set of values a cage allows (cells in one row or column differ).
pub fn tuples(n: usize, cage: &Cage) -> Vec<Vec<u8>> {
    fn rec(n: usize, cage: &Cage, i: usize, cur: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
        let cells = &cage.cells;
        if i == cells.len() {
            if cage_ok(&cage.op, cage.target, cur) {
                out.push(cur.clone());
            }
            return;
        }
        for v in 1..=n as u8 {
            let clash = (0..i).any(|j| {
                cur[j] == v && (cells[j] / n == cells[i] / n || cells[j] % n == cells[i] % n)
            });
            if clash {
                continue;
            }
            if cage.op == "+"
                && cur.iter().map(|&x| x as u64).sum::<u64>()
                    + v as u64
                    + (cells.len() - i - 1) as u64
                    > cage.target
            {
                break;
            }
            cur.push(v);
            rec(n, cage, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut out = vec![];
    rec(n, cage, 0, &mut vec![], &mut out);
    out
}

/// Solutions up to `limit` and whether the search was complete (not out of states).
pub fn solve(n: usize, cages: &[Cage], limit: usize, max_nodes: usize) -> (Vec<Vec<u8>>, bool) {
    struct S<'a> {
        n: usize,
        cages: &'a [Cage],
        options: Vec<Vec<Vec<u8>>>,
        rows: Vec<u32>,
        cols: Vec<u32>,
        grid: Vec<u8>,
        done: Vec<bool>,
        solutions: Vec<Vec<u8>>,
        nodes: usize,
        max_nodes: usize,
        complete: bool,
        limit: usize,
        full: u32,
    }
    impl S<'_> {
        fn fits(&self, ci: usize, values: &[u8]) -> bool {
            self.cages[ci].cells.iter().zip(values).all(|(&cell, &v)| {
                let bit = 1 << v;
                self.rows[cell / self.n] & bit == 0 && self.cols[cell % self.n] & bit == 0
            })
        }
        fn rec(&mut self, left: usize) {
            if self.solutions.len() >= self.limit {
                return;
            }
            self.nodes += 1;
            if self.nodes > self.max_nodes {
                self.complete = false;
                return;
            }
            if left == 0 {
                self.solutions.push(self.grid.clone());
                return;
            }
            let n = self.n;
            let mut best: Option<(usize, Vec<Vec<u8>>)> = None;
            let mut mask = vec![0u32; n * n];
            for ci in 0..self.cages.len() {
                if self.done[ci] {
                    continue;
                }
                let fitting: Vec<Vec<u8>> = self.options[ci]
                    .iter()
                    .filter(|t| self.fits(ci, t))
                    .cloned()
                    .collect();
                if fitting.is_empty() {
                    return;
                }
                for t in &fitting {
                    for (&cell, &v) in self.cages[ci].cells.iter().zip(t) {
                        mask[cell] |= 1 << v;
                    }
                }
                if best.as_ref().is_none_or(|b| fitting.len() < b.1.len()) {
                    best = Some((ci, fitting));
                }
            }
            for i in 0..n {
                // Each value a line lacks needs an open cell there that can take it.
                let (mut rc, mut cc) = (0, 0);
                for j in 0..n {
                    rc |= mask[i * n + j];
                    cc |= mask[j * n + i];
                }
                if self.full & !self.rows[i] & !rc != 0 || self.full & !self.cols[i] & !cc != 0 {
                    return;
                }
            }
            let (best, list) = best.unwrap();
            let cells = self.cages[best].cells.clone();
            self.done[best] = true;
            for t in list {
                for (&cell, &v) in cells.iter().zip(&t) {
                    self.rows[cell / n] |= 1 << v;
                    self.cols[cell % n] |= 1 << v;
                    self.grid[cell] = v;
                }
                self.rec(left - 1);
                for (&cell, &v) in cells.iter().zip(&t) {
                    self.rows[cell / n] &= !(1 << v);
                    self.cols[cell % n] &= !(1 << v);
                    self.grid[cell] = 0;
                }
                if self.solutions.len() >= self.limit || !self.complete {
                    break;
                }
            }
            self.done[best] = false;
        }
    }
    let mut s = S {
        n,
        cages,
        options: cages.iter().map(|c| tuples(n, c)).collect(),
        rows: vec![0; n],
        cols: vec![0; n],
        grid: vec![0; n * n],
        done: vec![false; cages.len()],
        solutions: vec![],
        nodes: 0,
        max_nodes,
        complete: true,
        limit,
        full: (1..=n).map(|v| 1u32 << v).sum(),
    };
    s.rec(cages.len());
    (s.solutions, s.complete)
}

fn parts(n: usize, cells: &[usize]) -> Vec<Vec<usize>> {
    let mut left: Vec<usize> = cells.to_vec();
    left.sort();
    let mut out = vec![];
    while !left.is_empty() {
        let mut part = vec![left.remove(0)];
        let mut i = 0;
        while i < part.len() {
            for m in sides(n, part[i]) {
                if let Some(at) = left.iter().position(|&x| x == m) {
                    left.remove(at);
                    part.push(m);
                }
            }
            i += 1;
        }
        out.push(part);
    }
    out
}

/// A puzzle: its cages and the solution.
#[derive(Serialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub cages: Vec<Cage>,
    pub solution: Vec<u8>,
}

pub fn make_puzzle(rng: &mut Rng, n: usize, ops: &str, max_cage: usize) -> Puzzle {
    let solution = latin(rng, n);
    let build = |rng: &mut Rng, parts: Vec<Vec<usize>>| -> Vec<Cage> {
        parts
            .into_iter()
            .map(|mut cells| {
                cells.sort();
                let values: Vec<u8> = cells.iter().map(|&c| solution[c]).collect();
                let (op, target) = op(rng, &values, ops);
                Cage { cells, op, target }
            })
            .collect()
    };
    let mut cages = vec![];
    for _ in 0..if n >= 7 { 5 } else { 10 } {
        let cut = cut(rng, n, max_cage);
        cages = build(rng, cut);
        let (found, complete) = solve(n, &cages, 2, 4000);
        if complete && found.len() == 1 {
            return Puzzle {
                size: n,
                cages,
                solution,
            };
        }
    }
    for _ in 0..n * n {
        // Cells where solutions differ become one-cell cages.
        let (found, complete) = solve(n, &cages, 2, 20_000);
        if complete && found.len() == 1 {
            break;
        }
        let k = match found.iter().find(|s| **s != solution) {
            Some(other) => (0..n * n).find(|&i| other[i] != solution[i]).unwrap(),
            None => {
                let big = cages
                    .iter()
                    .max_by_key(|c| c.cells.len())
                    .unwrap()
                    .cells
                    .clone();
                big[rng.below(big.len())]
            }
        };
        let ci = cages.iter().position(|c| c.cells.contains(&k)).unwrap();
        let rest: Vec<usize> = cages[ci]
            .cells
            .iter()
            .copied()
            .filter(|&c| c != k)
            .collect();
        let mut pieces = vec![vec![k]];
        pieces.extend(parts(n, &rest));
        let new = build(rng, pieces);
        cages.splice(ci..=ci, new);
    }
    Puzzle {
        size: n,
        cages,
        solution,
    }
}

/// Every row and column holds 1 to N once and every cage makes its target.
pub fn is_solved(n: usize, cages: &[Cage], grid: &[u8]) -> bool {
    let full: Vec<u8> = (1..=n as u8).collect();
    for i in 0..n {
        let mut row: Vec<u8> = (0..n).map(|j| grid[i * n + j]).collect();
        let mut col: Vec<u8> = (0..n).map(|j| grid[j * n + i]).collect();
        row.sort();
        col.sort();
        if row != full || col != full {
            return false;
        }
    }
    cages.iter().all(|c| {
        cage_ok(
            &c.op,
            c.target,
            &c.cells.iter().map(|&k| grid[k]).collect::<Vec<_>>(),
        )
    })
}

/// What the screen shows: cells repeating a number in their row or column, full cages missing
/// their target, and whether the grid is solved (0 is an empty cell).
#[derive(Serialize)]
pub struct Check {
    pub repeats: Vec<usize>,
    pub wrong_cages: Vec<usize>,
    pub solved: bool,
}

pub fn check(n: usize, cages: &[Cage], grid: &[u8]) -> Check {
    let repeats = (0..n * n)
        .filter(|&k| {
            grid[k] != 0
                && (0..n * n)
                    .any(|o| o != k && grid[o] == grid[k] && (o / n == k / n || o % n == k % n))
        })
        .collect();
    let wrong_cages = cages
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            let v: Vec<u8> = c.cells.iter().map(|&k| grid[k]).collect();
            !v.contains(&0) && !cage_ok(&c.op, c.target, &v)
        })
        .map(|(i, _)| i)
        .collect();
    Check {
        repeats,
        wrong_cages,
        solved: !grid.contains(&0) && is_solved(n, cages, grid),
    }
}

/// A level's (size, operations, biggest cage, par seconds), from 1.
fn level_row(level: u32) -> (usize, &'static str, usize, u32) {
    match level {
        0..=8 => (4, "add", 3, 45),
        9..=16 => (4, "all", 3, 60),
        17..=28 => (5, "all", 4, 100),
        29..=40 => (6, "all", 4, 160),
        _ => (7, "all", 5, 240),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (n, ops, max_cage, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("cage_maths", level), n, ops, max_cage),
        par,
    )
}

pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (n, ops, max_cage, par) = level_row(like);
    (
        make_puzzle(
            &mut Rng::for_level("cage_maths.daily", day),
            n,
            ops,
            max_cage,
        ),
        par,
    )
}
