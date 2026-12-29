//! Pearls (Masyu): draw one closed loop through the middles of cells, through every pearl. On a white pearl it goes
//! straight on, and turns in the cell before or after; on a black one it turns, and goes straight on in the cells
//! before and after. Exactly one loop fits: a random loop is given every pearl it can hold, then loses those that
//! aren't needed.

use crate::rng::Rng;
use crate::slitherlink::{edge_of, random_inside};
use crate::train_tracks::{SIDES, beside, opposite};
use serde::Serialize;

const TRY_STEPS: usize = 150; // guesses for one search of a deal
pub const WHITE: u8 = 1;
pub const BLACK: u8 = 2;

pub struct Puzzle {
    pub size: usize,
    /// Row by row: 0 none, `WHITE`, `BLACK`.
    pub pearls: Vec<u8>,
    /// Each cell's sides the loop leaves by, added up (1 up, 2 right, 4 down, 8 left), 0 for none.
    pub solution: Vec<u8>,
}

fn straight(sides: u8) -> bool {
    sides == 5 || sides == 10
}

/// Whether the loop does on `k` what its pearl asks.
fn holds(n: usize, pearl: u8, loops: &[u8], k: usize) -> bool {
    let sides = loops[k];
    if pearl == 0 {
        return true;
    }
    if sides.count_ones() != 2 {
        return false;
    }
    let mut next = SIDES.into_iter().filter(|s| sides & s != 0).map(|s| beside(n, k, s).is_some_and(|o| straight(loops[o])));
    let (a, b) = (next.next().unwrap(), next.next().unwrap());
    if pearl == WHITE { straight(sides) && !(a && b) } else { !straight(sides) && a && b }
}

// ---------------------------------------------------------------- the solver

#[derive(Clone)]
struct Known {
    on: Vec<u8>,
    off: Vec<u8>,
}

/// What a pearl may be: sides with the loop and without it, by cell.
type Way = Vec<(usize, u8, bool)>;

struct Solver<'a> {
    n: usize,
    pearls: &'a [u8],
    /// Each pearl's ways.
    ways: Vec<Vec<Way>>,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

fn ways(n: usize, k: usize, pearl: u8) -> Vec<Way> {
    let far = |s: u8| beside(n, k, s).filter(|&o| beside(n, o, s).is_some());
    let mut all = vec![];
    if pearl == WHITE {
        for (a, b) in [(SIDES[0], SIDES[2]), (SIDES[1], SIDES[3])] {
            let (Some(ka), Some(kb)) = (beside(n, k, a), beside(n, k, b)) else { continue };
            for (o, s) in [(ka, a), (kb, b)] {
                all.push(vec![(k, a, true), (k, b, true), (o, s, false)]);
            }
        }
    } else {
        for a in [SIDES[0], SIDES[2]] {
            for b in [SIDES[1], SIDES[3]] {
                if let (Some(ka), Some(kb)) = (far(a), far(b)) {
                    all.push(vec![(k, a, true), (k, b, true), (ka, a, true), (kb, b, true)]);
                }
            }
        }
    }
    all
}

impl Solver<'_> {
    fn set(&self, b: &mut Known, k: usize, side: u8, on: bool) {
        let list = if on { &mut b.on } else { &mut b.off };
        list[k] |= side;
        if let Some(o) = beside(self.n, k, side) {
            list[o] |= opposite(side);
        }
    }

    /// All that follows; false when it can't be. `Some(loop)` in `whole` once the loop closes.
    fn settle(&mut self, b: &mut Known, whole: &mut bool) -> bool {
        let n = self.n;
        loop {
            let mut more = false;
            for k in 0..n * n {
                if b.on[k] & b.off[k] != 0 {
                    return false;
                }
                let open = 15 & !(b.on[k] | b.off[k]);
                let (have, free) = (b.on[k].count_ones(), open.count_ones());
                if have > 2 || (have == 1 && free == 0) || (self.pearls[k] != 0 && have + free < 2) {
                    return false;
                }
                let make = match (have, free) {
                    (_, 0) => continue,
                    (2, _) | (0, 1) => false,
                    (1, 1) => true,
                    _ => continue,
                };
                for side in SIDES.into_iter().filter(|s| open & s != 0) {
                    self.set(b, k, side, make);
                }
                more = true;
            }
            for ways in &self.ways {
                let fits = |w: &&Way| w.iter().all(|&(k, s, on)| (if on { b.off[k] } else { b.on[k] }) & s == 0);
                let mut left = ways.iter().filter(fits);
                let Some(first) = left.next() else { return false };
                let mut sure = first.clone();
                left.for_each(|w| sure.retain(|x| w.contains(x)));
                for (k, s, on) in sure {
                    if (if on { b.on[k] } else { b.off[k] }) & s == 0 {
                        self.set(b, k, s, on);
                        more = true;
                    }
                }
            }
            if more {
                continue;
            }
            // pieces of the loop: one that closes must hold every pearl and all that is drawn
            let mut piece: Vec<usize> = (0..n * n).collect();
            fn root(piece: &mut [usize], mut k: usize) -> usize {
                while piece[k] != k {
                    piece[k] = piece[piece[k]];
                    k = piece[k];
                }
                k
            }
            let mut closed = false;
            for k in 0..n * n {
                for side in [SIDES[1], SIDES[2]].into_iter().filter(|s| b.on[k] & s != 0) {
                    let (a, o) = (root(&mut piece, k), root(&mut piece, beside(n, k, side).unwrap()));
                    closed |= a == o;
                    piece[a] = o;
                }
            }
            let drawn: Vec<usize> = (0..n * n).filter(|&k| b.on[k] != 0 || self.pearls[k] != 0).collect();
            let one = drawn.windows(2).all(|w| root(&mut piece, w[0]) == root(&mut piece, w[1]));
            if closed {
                *whole = one;
                return one;
            }
            for k in 0..n * n {
                let known = b.on[k] | b.off[k];
                for side in [SIDES[1], SIDES[2]].into_iter().filter(|s| known & s == 0) {
                    // it would close a part of the loop
                    if !one && root(&mut piece, k) == root(&mut piece, beside(n, k, side).unwrap()) {
                        self.set(b, k, side, false);
                        more = true;
                    }
                }
            }
            if !more {
                return true;
            }
        }
    }

    fn go(&mut self, mut b: Known) {
        self.steps += 1;
        let mut whole = false;
        if self.steps > self.budget || !self.settle(&mut b, &mut whole) {
            return;
        }
        if whole {
            self.found.push(b.on);
            return;
        }
        // a loose end of the loop, else a pearl not settled
        let open = |k: usize| 15 & !(b.on[k] | b.off[k]);
        let spot = (0..b.on.len()).find(|&k| b.on[k].count_ones() == 1).or_else(|| (0..b.on.len()).find(|&k| self.pearls[k] != 0 && open(k) != 0));
        let Some(k) = spot else { return };
        let side = SIDES.into_iter().find(|s| open(k) & s != 0).unwrap();
        for on in [true, false] {
            let mut next = b.clone();
            self.set(&mut next, k, side, on);
            self.go(next);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Loops that fit, up to `limit`, and whether the search finished within `budget` guesses.
pub fn solve(n: usize, pearls: &[u8], limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let ways = (0..n * n).filter(|&k| pearls[k] != 0).map(|k| ways(n, k, pearls[k])).collect();
    let mut s = Solver { n, pearls, ways, found: vec![], limit, steps: 0, budget };
    let off = (0..n * n).map(|k| SIDES.into_iter().filter(|&s| beside(n, k, s).is_none()).sum()).collect();
    s.go(Known { on: vec![0; n * n], off });
    (s.found, s.steps <= budget)
}

// ---------------------------------------------------------------- making one

/// A board with one loop, and `more` pearls than it needs.
pub fn make_puzzle(rng: &mut Rng, n: usize, more: usize) -> Puzzle {
    loop {
        // the loop is the edge of a random shape on the board of (n - 1)² squares between the cells' middles
        let m = n - 1;
        let want = m * m * 5 / 10 + rng.below(m * m / 8 + 1);
        let mut solution = vec![0u8; n * n];
        for e in edge_of(&random_inside(rng, m, want), m) {
            let across = n * m;
            let (k, side) = if e < across { (e / m * n + e % m, SIDES[1]) } else { (e - across, SIDES[2]) };
            solution[k] |= side;
            solution[beside(n, k, side).unwrap()] |= opposite(side);
        }
        let mut pearls: Vec<u8> = (0..n * n)
            .map(|k| if holds(n, WHITE, &solution, k) { WHITE } else if holds(n, BLACK, &solution, k) { BLACK } else { 0 })
            .collect();
        // not every one: those left out at first make boards that aren't alike
        let one = |pearls: &[u8]| {
            let (found, done) = solve(n, pearls, 2, TRY_STEPS);
            done && found.len() == 1
        };
        if pearls.iter().filter(|&&p| p == BLACK).count() < 2 || !one(&pearls) {
            continue;
        }
        let mut idle = vec![];
        let mut order: Vec<usize> = (0..n * n).filter(|&k| pearls[k] != 0).collect();
        rng.shuffle(&mut order);
        // the white ones go first: a board keeps the few black ones it has
        order.sort_by_key(|&k| pearls[k] == BLACK);
        for k in order {
            if pearls[k] == BLACK && pearls.iter().filter(|&&p| p == BLACK).count() <= 2 {
                break;
            }
            let was = std::mem::take(&mut pearls[k]);
            if one(&pearls) {
                idle.push((k, was));
            } else {
                pearls[k] = was;
            }
        }
        rng.shuffle(&mut idle);
        idle.into_iter().take(more).for_each(|(k, was)| pearls[k] = was);
        return Puzzle { size: n, pearls, solution };
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: cells where the loop branches, pearls it goes wrong on (their cell and those beside it done),
/// whether it is one closed loop, and whether that is the answer.
#[derive(Serialize)]
pub struct Check {
    pub branches: Vec<usize>,
    pub wrong: Vec<usize>,
    pub closed: bool,
    pub solved: bool,
}

/// `loops`: the sides each cell's line leaves by, as drawn.
pub fn check(n: usize, pearls: &[u8], loops: &[u8]) -> Check {
    let drawn: Vec<usize> = (0..n * n).filter(|&k| loops[k] != 0).collect();
    let mut closed = !drawn.is_empty() && drawn.iter().all(|&k| loops[k].count_ones() == 2);
    if closed {
        let (mut k, mut from, mut walked) = (drawn[0], 0u8, 0);
        loop {
            let Some(side) = SIDES.into_iter().find(|&s| loops[k] & s != 0 && s != from) else { break };
            let Some(next) = beside(n, k, side) else { break };
            (k, from, walked) = (next, opposite(side), walked + 1);
            if k == drawn[0] || walked > n * n || loops[k] & from == 0 {
                break;
            }
        }
        closed = k == drawn[0] && walked == drawn.len();
    }
    let done = |k: usize| loops[k].count_ones() == 2;
    let wrong: Vec<usize> = (0..n * n)
        .filter(|&k| pearls[k] != 0 && done(k))
        .filter(|&k| {
            let near = SIDES.into_iter().filter(|s| loops[k] & s != 0).all(|s| beside(n, k, s).is_some_and(done));
            straight(loops[k]) != (pearls[k] == WHITE) || (near && !holds(n, pearls[k], loops, k))
        })
        .collect();
    let solved = closed && (0..n * n).all(|k| holds(n, pearls[k], loops, k));
    Check { branches: (0..n * n).filter(|&k| loops[k].count_ones() > 2).collect(), wrong, closed, solved }
}

// ---------------------------------------------------------------- levels

/// A level's size, par seconds and spare pearls, from 1: 5 × 5 to 9 × 9, the first of each size with more.
fn level_row(level: u32) -> (usize, u32, usize) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    (5 + i / 10, [45, 80, 130, 190, 260][i / 10], (9 - i % 10) / 2)
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (size, par, more) = level_row(level);
    (make_puzzle(rng, size, more), par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("pearls", level), level)
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("pearls.daily", day), like)
}
