//! Battleships: find the hidden fleet. The numbers say how many cells of each row and column hold a part of a ship;
//! ships lie across or down and never touch, not even at a corner. A few cells are shown. Exactly one fleet fits:
//! cells are shown until the solver finds just one.

use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 30_000; // solver steps for one deal

/// What a cell holds: open water, a ship of one, a ship's end (named by where it points) or its middle.
pub const WATER: u8 = 0;
pub const ONE: u8 = 1;
const TOP: u8 = 2;
const BOTTOM: u8 = 3;
const LEFT_END: u8 = 4;
const RIGHT_END: u8 = 5;
const MIDDLE: u8 = 6;

pub struct Puzzle {
    pub size: usize,
    /// The ships' lengths, the longest first.
    pub fleet: Vec<usize>,
    pub row_counts: Vec<u8>,
    pub col_counts: Vec<u8>,
    /// The cells shown.
    pub givens: Vec<usize>,
    /// What each cell holds.
    pub solution: Vec<u8>,
}

/// The cells around `k`, corners too.
fn around(n: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / n, k % n);
    (r.saturating_sub(1)..=(r + 1).min(n - 1)).flat_map(move |y| (c.saturating_sub(1)..=(c + 1).min(n - 1)).map(move |x| y * n + x)).filter(move |&o| o != k)
}

/// The cells of a ship of `long` from `k`, across or down; none off the board.
fn ship(n: usize, k: usize, long: usize, across: bool) -> Option<Vec<usize>> {
    let room = if across { k % n + long <= n } else { k / n + long <= n };
    room.then(|| (0..long).map(|i| k + i * if across { 1 } else { n }).collect())
}

/// The part at place `i` of a ship.
fn part(i: usize, long: usize, across: bool) -> u8 {
    match (long, i) {
        (1, _) => ONE,
        (_, 0) => if across { LEFT_END } else { TOP },
        (_, i) if i == long - 1 => if across { RIGHT_END } else { BOTTOM },
        _ => MIDDLE,
    }
}

struct Solver<'a> {
    p: &'a Puzzle,
    /// What a shown cell must hold.
    shown: Vec<Option<u8>>,
    board: Vec<u8>,
    /// Ships beside or over each cell.
    taken: Vec<u8>,
    rows: Vec<i32>,
    cols: Vec<i32>,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    /// The ship number `i`, at a place after `from` (the last one of its length's).
    fn go(&mut self, i: usize, from: usize) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let n = self.p.size;
        if i == self.p.fleet.len() {
            // every shown part must have been laid
            if self.shown.iter().zip(&self.board).all(|(s, b)| s.is_none_or(|s| s == *b)) {
                self.found.push(self.board.clone());
            }
            return;
        }
        let long = self.p.fleet[i];
        for place in from..2 * n * n {
            let (k, across) = (place / 2, place % 2 == 0);
            if long == 1 && !across {
                continue;
            }
            let Some(cells) = ship(n, k, long, across) else { continue };
            let fits = cells.iter().enumerate().all(|(j, &o)| self.taken[o] == 0 && self.shown[o].is_none_or(|s| s == part(j, long, across)));
            let (r, c) = (k / n, k % n);
            let room = if across {
                self.rows[r] >= long as i32 && cells.iter().all(|&o| self.cols[o % n] > 0)
            } else {
                self.cols[c] >= long as i32 && cells.iter().all(|&o| self.rows[o / n] > 0)
            };
            if !fits || !room {
                continue;
            }
            self.lay(&cells, across, 1);
            let next = if self.p.fleet.get(i + 1) == Some(&long) { place + 1 } else { 0 };
            if self.can(i + 1) {
                self.go(i + 1, next);
            }
            self.lay(&cells, across, -1);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }

    fn lay(&mut self, cells: &[usize], across: bool, way: i32) {
        let n = self.p.size;
        for (j, &o) in cells.iter().enumerate() {
            self.board[o] = if way > 0 { part(j, cells.len(), across) } else { WATER };
            self.rows[o / n] -= way;
            self.cols[o % n] -= way;
            self.taken[o] = (self.taken[o] as i32 + way) as u8;
            around(n, o).for_each(|a| self.taken[a] = (self.taken[a] as i32 + way) as u8);
        }
    }

    /// Whether each line still has the free cells it needs, and each shown part a ship to come.
    fn can(&self, next: usize) -> bool {
        let n = self.p.size;
        let free = |k: usize| self.taken[k] == 0 && self.shown[k] != Some(WATER) && self.rows[k / n] > 0 && self.cols[k % n] > 0;
        (0..n).all(|i| {
            (0..n).filter(|&j| free(i * n + j)).count() as i32 >= self.rows[i] && (0..n).filter(|&j| free(j * n + i)).count() as i32 >= self.cols[i]
        }) && (next < self.p.fleet.len() || self.rows.iter().all(|&v| v == 0))
            && (0..n * n).all(|k| self.shown[k].is_none_or(|s| s == self.board[k] || (s != WATER && self.taken[k] == 0)))
    }
}

/// Fleets that fit, up to `limit`, and whether the search finished within `budget` steps.
pub fn solve(p: &Puzzle, limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let n = p.size;
    let mut shown = vec![None; n * n];
    p.givens.iter().for_each(|&k| shown[k] = Some(p.solution[k]));
    let counts = |list: &[u8]| list.iter().map(|&v| v as i32).collect();
    let mut s = Solver {
        p,
        shown,
        board: vec![WATER; n * n],
        taken: vec![0; n * n],
        rows: counts(&p.row_counts),
        cols: counts(&p.col_counts),
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    s.go(0, 0);
    (s.found, s.steps <= budget)
}

/// A fleet at random, and the fewest cells shown that leave one answer, with `more` to spare.
pub fn make_puzzle(rng: &mut Rng, n: usize, fleet: &[usize], more: usize) -> Puzzle {
    'deal: loop {
        let mut board = vec![WATER; n * n];
        for &long in fleet {
            let mut laid = false;
            for _ in 0..200 {
                let across = rng.below(2) == 0;
                let Some(cells) = ship(n, rng.below(n * n), long, across) else { continue };
                if cells.iter().any(|&o| board[o] != WATER || around(n, o).any(|a| board[a] != WATER)) {
                    continue;
                }
                cells.iter().enumerate().for_each(|(i, &o)| board[o] = part(i, long, across));
                laid = true;
                break;
            }
            if !laid {
                continue 'deal;
            }
        }
        let line = |of: &dyn Fn(usize) -> usize| (0..n).map(|i| (0..n * n).filter(|&k| board[k] != WATER && of(k) == i).count() as u8).collect();
        let mut p = Puzzle { size: n, fleet: fleet.to_vec(), row_counts: line(&|k| k / n), col_counts: line(&|k| k % n), givens: vec![], solution: board.clone() };
        let one = |p: &Puzzle| {
            let (found, done) = solve(p, 2, TRY_STEPS);
            done && found.len() == 1
        };
        loop {
            let (found, done) = solve(&p, 2, TRY_STEPS);
            if done && found.len() == 1 {
                break;
            }
            // where another fleet differs, else (too many to tell) anywhere on a line that isn't empty
            let other = found.iter().find(|f| **f != p.solution);
            let open: Vec<usize> = (0..n * n)
                .filter(|k| !p.givens.contains(k) && p.row_counts[k / n] > 0 && p.col_counts[k % n] > 0)
                .filter(|&k| other.is_none_or(|f| f[k] != p.solution[k]))
                .collect();
            if open.is_empty() {
                continue 'deal;
            }
            p.givens.push(open[rng.below(open.len())]);
        }
        let mut i = 0;
        while i < p.givens.len() {
            let k = p.givens.remove(i);
            if !one(&p) {
                p.givens.insert(i, k);
                i += 1;
            }
        }
        let mut rest: Vec<usize> = (0..n * n).filter(|k| !p.givens.contains(k) && p.row_counts[k / n] > 0 && p.col_counts[k % n] > 0).collect();
        rng.shuffle(&mut rest);
        p.givens.extend(rest.into_iter().take(more));
        p.givens.sort_unstable();
        return p;
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: rows and columns with too many parts, parts that touch at a corner, the ships of the fleet
/// afloat (as many of each length as there are to find, at most), and whether all is found.
#[derive(Serialize)]
pub struct Check {
    pub rows_over: Vec<usize>,
    pub cols_over: Vec<usize>,
    pub touching: Vec<usize>,
    pub afloat: Vec<bool>,
    pub solved: bool,
}

/// `parts`: the cells the player has put a part of a ship on.
pub fn check(n: usize, fleet: &[usize], row_counts: &[u8], col_counts: &[u8], parts: &[usize]) -> Check {
    let mut on = vec![false; n * n];
    parts.iter().for_each(|&k| on[k] = true);
    let count = |i: usize, row: bool| (0..n).filter(|&j| on[if row { i * n + j } else { j * n + i }]).count() as u8;
    // a corner touch, or a bend: both have two parts at a corner
    let touching: Vec<usize> = (0..n * n).filter(|&k| on[k] && around(n, k).any(|o| on[o] && o / n != k / n && o % n != k % n)).collect();
    let mut runs = vec![];
    for k in (0..n * n).filter(|&k| on[k]) {
        let (r, c) = (k / n, k % n);
        let (left, up) = (c > 0 && on[k - 1], r > 0 && on[k - n]);
        if left || up {
            continue;
        }
        let across = (c..n).take_while(|&x| on[r * n + x]).count();
        let down = (r..n).take_while(|&y| on[y * n + c]).count();
        runs.push(across.max(down));
    }
    let mut left = runs.clone();
    let afloat: Vec<bool> = fleet.iter().map(|long| left.iter().position(|r| r == long).map(|i| left.swap_remove(i)).is_some()).collect();
    let exact = (0..n).all(|i| count(i, true) == row_counts[i] && count(i, false) == col_counts[i]);
    Check {
        rows_over: (0..n).filter(|&i| count(i, true) > row_counts[i]).collect(),
        cols_over: (0..n).filter(|&i| count(i, false) > col_counts[i]).collect(),
        solved: exact && touching.is_empty() && left.is_empty() && afloat.iter().all(|&a| a),
        touching,
        afloat,
    }
}

// ---------------------------------------------------------------- levels

/// A level's size, fleet, par seconds and spare cells shown, from 1: 6 × 6 to 10 × 10.
fn level_row(level: u32) -> (usize, &'static [usize], u32, usize) {
    const FLEETS: [&[usize]; 5] = [&[3, 2, 2, 1, 1], &[3, 3, 2, 2, 1, 1], &[4, 3, 2, 2, 2, 1, 1], &[4, 3, 3, 2, 2, 1, 1, 1], &[4, 3, 3, 2, 2, 2, 1, 1, 1, 1]];
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    (6 + i / 10, FLEETS[i / 10], [60, 100, 150, 210, 280][i / 10], (9 - i % 10) / 4)
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (size, fleet, par, more) = level_row(level);
    (make_puzzle(rng, size, fleet, more), par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("battleships", level), level)
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("battleships.daily", day), like)
}
