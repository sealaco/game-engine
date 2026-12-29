//! Galaxies: divide the board into galaxies, one about each star: a piece of joined cells that looks the same turned
//! half way round its star. A star sits in the middle of a cell, on a line between two or where four meet. Exactly one
//! way: boards are dealt until the solver finds just one.
//! A star's place is in half cells: row `y` and column `x`, 0 the middle of the first cell, 1 the line after it.

use crate::hitori::neighbours;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

const TRY_STEPS: usize = 400; // guesses for one deal

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Star {
    pub y: usize,
    pub x: usize,
}

pub struct Puzzle {
    pub size: usize,
    pub stars: Vec<Star>,
    /// Each cell's star (its place in the list).
    pub solution: Vec<usize>,
}

impl Star {
    /// The cells it sits on: one, two or four.
    pub fn cells(self, n: usize) -> Vec<usize> {
        let span = |v: usize| if v % 2 == 0 { vec![v / 2] } else { vec![v / 2, v / 2 + 1] };
        span(self.y).into_iter().flat_map(|r| span(self.x).into_iter().map(move |c| r * n + c)).collect()
    }

    /// The cell opposite `k` across it, if it is on the board.
    pub fn across(self, n: usize, k: usize) -> Option<usize> {
        let (r, c) = (self.y.checked_sub(k / n)?, self.x.checked_sub(k % n)?);
        (r < n && c < n).then_some(r * n + c)
    }
}

/// The stars each cell may still belong to, a bit each.
struct Solver<'a> {
    n: usize,
    stars: &'a [Star],
    found: Vec<Vec<usize>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    /// A cell keeps a star only if the one across keeps it, and it can be reached from the star over cells that do.
    fn settle(&self, may: &mut [u64]) -> bool {
        loop {
            let mut more = false;
            for (s, star) in self.stars.iter().enumerate() {
                let bit = 1u64 << s;
                for k in 0..may.len() {
                    if may[k] & bit != 0 && !star.across(self.n, k).is_some_and(|o| may[o] & bit != 0) {
                        may[k] &= !bit;
                        more = true;
                    }
                }
                let mut seen = vec![false; may.len()];
                let mut stack: Vec<usize> = star.cells(self.n).into_iter().filter(|&k| may[k] & bit != 0).collect();
                stack.iter().for_each(|&k| seen[k] = true);
                while let Some(k) = stack.pop() {
                    for o in neighbours(self.n, k) {
                        if may[o] & bit != 0 && !seen[o] {
                            seen[o] = true;
                            stack.push(o);
                        }
                    }
                }
                for k in 0..may.len() {
                    if may[k] & bit != 0 && !seen[k] {
                        may[k] &= !bit;
                        more = true;
                    }
                }
                // a cell sure of this star makes the one across sure of it
                for k in 0..may.len() {
                    if may[k] == bit {
                        let o = star.across(self.n, k).unwrap();
                        if may[o] != bit {
                            may[o] &= bit;
                            more = true;
                        }
                    }
                }
            }
            if may.contains(&0) {
                return false;
            }
            if !more {
                return true;
            }
        }
    }

    fn go(&mut self, mut may: Vec<u64>) {
        self.steps += 1;
        if self.steps > self.budget || !self.settle(&mut may) {
            return;
        }
        let Some(k) = (0..may.len()).filter(|&k| may[k].count_ones() > 1).min_by_key(|&k| may[k].count_ones()) else {
            self.found.push(may.iter().map(|m| m.trailing_zeros() as usize).collect());
            return;
        };
        for s in (0..self.stars.len()).filter(|s| may[k] >> s & 1 == 1) {
            let mut next = may.clone();
            next[k] = 1 << s;
            self.go(next);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Divisions that fit, up to `limit`, and whether the search finished within `budget` guesses. 64 stars at most.
pub fn solve(n: usize, stars: &[Star], limit: usize, budget: usize) -> (Vec<Vec<usize>>, bool) {
    let all = if stars.len() == 64 { u64::MAX } else { (1 << stars.len()) - 1 };
    let mut may = vec![all; n * n];
    for (s, star) in stars.iter().enumerate() {
        star.cells(n).into_iter().for_each(|k| may[k] &= 1 << s);
    }
    let mut solver = Solver { n, stars, found: vec![], limit, steps: 0, budget };
    solver.go(may);
    (solver.found, solver.steps <= budget)
}

/// Galaxies grown at random, `big` cells each at most; kept when few are of one cell and only one division fits.
pub fn make_puzzle(rng: &mut Rng, n: usize, big: usize) -> Puzzle {
    'deal: loop {
        let mut owner = vec![usize::MAX; n * n];
        let mut stars: Vec<Star> = vec![];
        let mut order: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut order);
        let mut lone = 0;
        for k in order {
            if owner[k] != usize::MAX {
                continue;
            }
            // a star on this cell, one of its sides or corners, with all its cells free
            let (y, x) = (2 * (k / n), 2 * (k % n));
            let mut spots: Vec<Star> = (0..9)
                .filter(|&i| (y > 0 || i / 3 > 0) && (x > 0 || i % 3 > 0))
                .map(|i| Star { y: y + i / 3 - 1, x: x + i % 3 - 1 })
                .filter(|s| s.y <= 2 * n - 2 && s.x <= 2 * n - 2 && s.cells(n).iter().all(|&o| owner[o] == usize::MAX))
                .collect();
            rng.shuffle(&mut spots);
            let s = stars.len();
            let star = spots[0];
            stars.push(star);
            let mut cells = star.cells(n);
            cells.iter().for_each(|&o| owner[o] = s);
            let want = 3 + rng.below(big - 2);
            while cells.len() < want {
                let mut open: Vec<usize> = cells.iter().flat_map(|&c| neighbours(n, c)).filter(|&o| owner[o] == usize::MAX && star.across(n, o).is_some_and(|a| owner[a] == usize::MAX)).collect();
                if open.is_empty() {
                    break;
                }
                open.sort_unstable();
                let o = open[rng.below(open.len())];
                for c in [o, star.across(n, o).unwrap()] {
                    if owner[c] == usize::MAX {
                        owner[c] = s;
                        cells.push(c);
                    }
                }
            }
            lone += (cells.len() == 1) as usize;
            if lone > n / 3 || stars.len() > 60 {
                continue 'deal;
            }
        }
        let (found, done) = solve(n, &stars, 2, TRY_STEPS);
        if done && found.len() == 1 {
            return Puzzle { size: n, stars, solution: owner };
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: the stars whose galaxy is whole in itself (joined, and the same turned round), the cells cut
/// off from their star, and whether the board is divided.
#[derive(Serialize)]
pub struct Check {
    pub whole: Vec<bool>,
    pub cut: Vec<usize>,
    pub solved: bool,
}

/// `owner`: each cell's star, or none.
pub fn check(n: usize, stars: &[Star], owner: &[Option<usize>]) -> Check {
    let mut cut = vec![];
    let mut whole = vec![];
    for (s, star) in stars.iter().enumerate() {
        let mine = |k: usize| owner[k] == Some(s);
        let mut seen = vec![false; n * n];
        let mut stack: Vec<usize> = star.cells(n).into_iter().filter(|&k| mine(k)).collect();
        let seated = stack.len() == star.cells(n).len();
        stack.iter().for_each(|&k| seen[k] = true);
        while let Some(k) = stack.pop() {
            for o in neighbours(n, k).filter(|&o| mine(o)) {
                if !seen[o] {
                    seen[o] = true;
                    stack.push(o);
                }
            }
        }
        let before = cut.len();
        cut.extend((0..n * n).filter(|&k| mine(k) && !seen[k]));
        whole.push(seated && cut.len() == before && (0..n * n).filter(|&k| mine(k)).all(|k| star.across(n, k).is_some_and(mine)));
    }
    Check { solved: owner.iter().all(Option::is_some) && whole.iter().all(|&w| w), whole, cut }
}

// ---------------------------------------------------------------- levels

/// A level's size, most cells a galaxy and par seconds, from 1: 5 × 5 to 9 × 9, the galaxies growing in each size.
fn level_row(level: u32) -> (usize, usize, u32) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    let size = 5 + i / 10;
    (size, size + i % 10 / 2, [45, 80, 130, 190, 260][i / 10])
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (size, big, par) = level_row(level);
    (make_puzzle(rng, size, big), par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("galaxies", level), level)
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("galaxies.daily", day), like)
}
