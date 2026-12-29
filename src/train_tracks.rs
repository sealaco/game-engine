//! Train Tracks: lay one railway from the way in (on the left side) to the way out (at the bottom), never crossing or
//! branching. The numbers say how many cells of each row and column it runs through; some of its pieces are given.
//! Exactly one railway fits: pieces are given until the solver finds just one.

use crate::rng::Rng;
use serde::Serialize;

/// The sides a cell's track leaves by: up, right, down, left. A piece is two of them, a loose end one.
pub const SIDES: [u8; 4] = [UP, RIGHT, DOWN, LEFT];
const UP: u8 = 1;
const RIGHT: u8 = 2;
const DOWN: u8 = 4;
const LEFT: u8 = 8;

const TRY_STEPS: usize = 4_000; // guesses for one search of a deal
const FULL: f64 = 0.52; // cells the railway runs through

pub struct Puzzle {
    pub size: usize,
    /// The row it comes in by, from the left, and the column it leaves by, at the bottom.
    pub entry: usize,
    pub exit: usize,
    pub row_counts: Vec<u8>,
    pub col_counts: Vec<u8>,
    /// The cells whose piece is shown.
    pub givens: Vec<usize>,
    /// Each cell's piece, 0 for none.
    pub solution: Vec<u8>,
}

pub(crate) fn opposite(side: u8) -> u8 {
    if side <= RIGHT { side << 2 } else { side >> 2 }
}

/// The cell on that side of `k`, if the board goes on there.
pub(crate) fn beside(n: usize, k: usize, side: u8) -> Option<usize> {
    match side {
        UP => k.checked_sub(n),
        RIGHT => (k % n + 1 < n).then_some(k + 1),
        DOWN => (k + n < n * n).then_some(k + n),
        _ => (k % n > 0).then(|| k - 1),
    }
}

/// The side the railway leaves the board by at `k`: the way in and the way out.
fn gates(p: &Puzzle, k: usize) -> u8 {
    let n = p.size;
    (if k == p.entry * n { LEFT } else { 0 }) | (if k == (n - 1) * n + p.exit { DOWN } else { 0 })
}

/// The cells from the way in along the tracks, and whether they reach the way out.
fn follow(p: &Puzzle, tracks: &[u8]) -> (Vec<usize>, bool) {
    let n = p.size;
    let last = (n - 1) * n + p.exit;
    let (mut k, mut from) = (p.entry * n, LEFT);
    let mut way = vec![];
    while tracks[k] & from != 0 && way.len() < n * n {
        way.push(k);
        let on = tracks[k] & !from;
        if k == last && on == DOWN {
            return (way, true);
        }
        match (on.count_ones() == 1).then(|| beside(n, k, on)).flatten() {
            Some(next) => (k, from) = (next, opposite(on)),
            None => break,
        }
    }
    (way, false)
}

// ---------------------------------------------------------------- the solver

/// What is known of a board: each cell's sides with track and with none, and the cells with track and with none.
#[derive(Clone)]
struct Known {
    on: Vec<u8>,
    off: Vec<u8>,
    used: Vec<Option<bool>>,
}

struct Solver<'a> {
    p: &'a Puzzle,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Known {
    fn new(p: &Puzzle) -> Known {
        let n = p.size;
        let mut b = Known { on: vec![0; n * n], off: vec![0; n * n], used: vec![None; n * n] };
        for k in 0..n * n {
            b.on[k] = gates(p, k);
            for side in SIDES {
                if beside(n, k, side).is_none() && b.on[k] & side == 0 {
                    b.off[k] |= side;
                }
            }
        }
        for &k in &p.givens {
            for side in SIDES {
                if beside(n, k, side).is_some() {
                    b.set(n, k, side, p.solution[k] & side != 0);
                }
            }
        }
        b
    }

    /// Track, or none, over a side of `k`: on the cell beside it too.
    fn set(&mut self, n: usize, k: usize, side: u8, track: bool) {
        let list = if track { &mut self.on } else { &mut self.off };
        list[k] |= side;
        if let Some(o) = beside(n, k, side) {
            list[o] |= opposite(side);
        }
    }

    /// All that follows from what is known; false when it can't be.
    fn settle(&mut self, p: &Puzzle) -> bool {
        let n = p.size;
        loop {
            let mut more = false;
            for k in 0..n * n {
                if self.on[k] & self.off[k] != 0 {
                    return false;
                }
                let open = 15 & !(self.on[k] | self.off[k]);
                let (have, free) = (self.on[k].count_ones(), open.count_ones());
                match self.used[k] {
                    None if have > 0 => (self.used[k], more) = (Some(true), true),
                    None if free < 2 => (self.used[k], more) = (Some(false), true),
                    Some(true) if have > 2 || have + free < 2 => return false,
                    Some(false) if have > 0 => return false,
                    Some(used) if free > 0 && (!used || have == 2 || have + free == 2) => {
                        for side in SIDES.into_iter().filter(|s| open & s != 0) {
                            self.set(n, k, side, used && have < 2);
                        }
                        more = true;
                    }
                    _ => {}
                }
            }
            for i in 0..2 * n {
                let cell = |j: usize| if i < n { i * n + j } else { j * n + i - n };
                let need = if i < n { p.row_counts[i] } else { p.col_counts[i - n] } as usize;
                let have = (0..n).filter(|&j| self.used[cell(j)] == Some(true)).count();
                let open = (0..n).filter(|&j| self.used[cell(j)].is_none()).count();
                if have > need || have + open < need {
                    return false;
                }
                if open > 0 && (have == need || have + open == need) {
                    for j in 0..n {
                        self.used[cell(j)].get_or_insert(have < need);
                    }
                    more = true;
                }
            }
            if !more {
                return self.one_way(p, &mut more) && (!more || self.settle(p));
            }
        }
    }

    /// No piece of track closes on itself (`more`: a side that would is ruled out), and once the railway is whole
    /// nothing is left over.
    fn one_way(&mut self, p: &Puzzle, more: &mut bool) -> bool {
        let n = p.size;
        let mut piece: Vec<usize> = (0..n * n).collect();
        fn root(piece: &mut [usize], mut k: usize) -> usize {
            while piece[k] != k {
                piece[k] = piece[piece[k]];
                k = piece[k];
            }
            k
        }
        for k in 0..n * n {
            for side in [RIGHT, DOWN].into_iter().filter(|s| self.on[k] & s != 0) {
                let Some(o) = beside(n, k, side) else { continue };
                let (a, b) = (root(&mut piece, k), root(&mut piece, o));
                if a == b {
                    return false;
                }
                piece[a] = b;
            }
        }
        for k in 0..n * n {
            let known = self.on[k] | self.off[k];
            for side in [RIGHT, DOWN].into_iter().filter(|s| known & s == 0) {
                let Some(o) = beside(n, k, side) else { continue };
                if root(&mut piece, k) == root(&mut piece, o) {
                    self.set(n, k, side, false);
                    *more = true;
                }
            }
        }
        let ends = [p.entry * n, (n - 1) * n + p.exit].map(|k| root(&mut piece, k));
        if ends[0] == ends[1] && follow(p, &self.on).1 {
            let all: usize = p.row_counts.iter().map(|&v| v as usize).sum();
            return (0..n * n).filter(|&k| root(&mut piece, k) == ends[0]).count() == all;
        }
        true
    }
}

impl Solver<'_> {
    fn go(&mut self, mut b: Known) {
        self.steps += 1;
        if self.steps > self.budget || !b.settle(self.p) {
            return;
        }
        let (way, whole) = follow(self.p, &b.on);
        if whole {
            self.found.push(b.on);
            return;
        }
        // the end of the track laid from the way in goes on by one of its open sides
        let end = way[way.len() - 1];
        for side in SIDES.into_iter().filter(|s| (b.on[end] | b.off[end]) & s == 0) {
            let mut next = b.clone();
            next.set(self.p.size, end, side, true);
            self.go(next);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Railways that fit, up to `limit`, and whether the search finished within `budget` guesses.
pub fn solve(p: &Puzzle, limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let mut s = Solver { p, found: vec![], limit, steps: 0, budget };
    s.go(Known::new(p));
    (s.found, s.steps <= budget)
}

// ---------------------------------------------------------------- making one

/// A winding way over about `FULL` of the board: a straight one, then bent outwards a piece at a time.
fn wander(rng: &mut Rng, n: usize, entry: usize, exit: usize) -> Vec<usize> {
    let mut way: Vec<usize> = (0..=exit).map(|c| entry * n + c).chain((entry + 1..n).map(|r| r * n + exit)).collect();
    let mut taken = vec![false; n * n];
    way.iter().for_each(|&k| taken[k] = true);
    let want = (FULL * (n * n) as f64) as usize;
    for _ in 0..n * n * 40 {
        let at = rng.below(way.len() - 1);
        let (a, b) = (way[at], way[at + 1]);
        let side = SIDES[rng.below(4)];
        // a corner turned the other way
        if at + 2 < way.len() && rng.below(3) == 0 {
            let c = way[at + 2];
            let over = a + c - b;
            if a / n != c / n && a % n != c % n && !taken[over] {
                (taken[b], taken[over], way[at + 1]) = (false, true, over);
            }
            continue;
        }
        if way.len() >= want {
            break;
        }
        if let (Some(x), Some(y)) = (beside(n, a, side), beside(n, b, side)) {
            if !taken[x] && !taken[y] {
                (taken[x], taken[y]) = (true, true);
                way.splice(at + 1..at + 1, [x, y]);
            }
        }
    }
    way
}

/// A railway with the fewest given pieces that leave one solution, and `more` to spare.
pub fn make_puzzle(rng: &mut Rng, n: usize, more: usize) -> Puzzle {
    'deal: loop {
        let (entry, exit) = (rng.below(n - 1), 1 + rng.below(n - 1));
        let way = wander(rng, n, entry, exit);
        let mut p = Puzzle { size: n, entry, exit, row_counts: vec![0; n], col_counts: vec![0; n], givens: vec![], solution: vec![0; n * n] };
        for (i, &k) in way.iter().enumerate() {
            p.row_counts[k / n] += 1;
            p.col_counts[k % n] += 1;
            p.solution[k] = gates(&p, k);
            for side in SIDES {
                let o = beside(n, k, side);
                if o.is_some() && ((i > 0 && o == Some(way[i - 1])) || o == way.get(i + 1).copied()) {
                    p.solution[k] |= side;
                }
            }
        }
        p.givens = vec![way[0], way[way.len() - 1]];
        loop {
            let (found, done) = solve(&p, 2, TRY_STEPS);
            if !done {
                continue 'deal;
            }
            let Some(other) = found.iter().find(|f| **f != p.solution) else { break };
            let apart: Vec<usize> = way.iter().copied().filter(|&k| other[k] != p.solution[k]).collect();
            p.givens.push(apart[rng.below(apart.len())]);
        }
        // a later piece may have made an earlier one idle
        let mut i = 2;
        while i < p.givens.len() {
            let k = p.givens.remove(i);
            let (found, done) = solve(&p, 2, TRY_STEPS);
            if !done || found.len() != 1 {
                p.givens.insert(i, k);
                i += 1;
            }
        }
        let mut rest: Vec<usize> = way.iter().copied().filter(|k| !p.givens.contains(k)).collect();
        rng.shuffle(&mut rest);
        p.givens.extend(rest.into_iter().take(more));
        p.givens.sort_unstable();
        return p;
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: rows and columns with too much track, cells where it branches, the cells joined to the way
/// in, and whether the railway is whole.
#[derive(Serialize)]
pub struct Check {
    pub rows_over: Vec<usize>,
    pub cols_over: Vec<usize>,
    pub branches: Vec<usize>,
    pub way: Vec<usize>,
    pub solved: bool,
}

/// `tracks`: the sides each cell's track leaves by, as the player has laid it.
pub fn check(p: &Puzzle, tracks: &[u8]) -> Check {
    let n = p.size;
    let count = |i: usize, row: bool| (0..n).filter(|&j| tracks[if row { i * n + j } else { j * n + i }] != 0).count() as u8;
    let rows: Vec<u8> = (0..n).map(|r| count(r, true)).collect();
    let cols: Vec<u8> = (0..n).map(|c| count(c, false)).collect();
    let (way, whole) = follow(p, tracks);
    let laid = tracks.iter().filter(|&&t| t != 0).count();
    Check {
        rows_over: (0..n).filter(|&r| rows[r] > p.row_counts[r]).collect(),
        cols_over: (0..n).filter(|&c| cols[c] > p.col_counts[c]).collect(),
        branches: (0..n * n).filter(|&k| tracks[k].count_ones() > 2).collect(),
        solved: whole && way.len() == laid && rows == p.row_counts && cols == p.col_counts,
        way,
    }
}

// ---------------------------------------------------------------- levels

/// A level's size, par seconds and spare pieces, from 1: 5 × 5 to 9 × 9, the first of each size with more given.
fn level_row(level: u32) -> (usize, u32, usize) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    (5 + i / 10, [45, 80, 130, 190, 260][i / 10], (9 - i % 10) / 3)
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (size, par, more) = level_row(level);
    (make_puzzle(rng, size, more), par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("train_tracks", level), level)
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("train_tracks.daily", day), like)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
