//! Mosaic (Fill-a-Pix): fill cells so each number counts the filled cells in its 3 × 3 square
//! (itself included). Exactly one picture: every number first, then numbers taken away in a
//! random order while one solution stays.

use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 30; // solver steps to rule out another solution while making a level
const DEAL_STEPS: usize = 2_000; // solver steps to check a picture with every number
const MAKE_READS: usize = 30_000; // numbers read while taking numbers away, so making stays quick
const FILLED: f64 = 0.5; // share of cells filled

pub struct Puzzle {
    pub size: usize,
    /// Row by row: the number shown, or None.
    pub clues: Vec<Option<u8>>,
    /// Row by row: true filled.
    pub solution: Vec<bool>,
}

/// The cells of `k`'s 3 × 3 square on the board.
fn square(n: usize, k: usize) -> Vec<usize> {
    let (r, c) = (k / n, k % n);
    (r.saturating_sub(1)..=(r + 1).min(n - 1))
        .flat_map(|y| (c.saturating_sub(1)..=(c + 1).min(n - 1)).map(move |x| y * n + x))
        .collect()
}

const OPEN: u8 = 0;
const FILL: u8 = 1;
const EMPTY: u8 = 2;

/// Cells as bits of a u128: boards are at most 11 × 11 for the solver.
type Cells = u128;

fn bits(mut m: Cells) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (m != 0).then(|| {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            k
        })
    })
}

fn count(m: Cells) -> i32 {
    m.count_ones() as i32
}

/// The board's shape: each cell's 3 × 3 square, and the cells within two steps (whose squares
/// share a cell with it).
struct Board {
    n: usize,
    all: Cells,
    squares: Vec<Cells>,
    near: Vec<Cells>,
}

impl Board {
    fn new(n: usize) -> Self {
        let within = |k: usize, d: usize| -> Cells {
            (0..n * n)
                .filter(|&o| (o / n).abs_diff(k / n) <= d && (o % n).abs_diff(k % n) <= d)
                .fold(0, |m, o| m | 1 << o)
        };
        Board {
            n,
            all: (1 << (n * n)) - 1,
            squares: (0..n * n).map(|k| within(k, 1)).collect(),
            near: (0..n * n).map(|k| within(k, 2) & !(1 << k)).collect(),
        }
    }
}

/// Filled and empty cells; the rest are open.
#[derive(Clone, Copy)]
struct State {
    fill: Cells,
    empty: Cells,
}

/// Depth-first search, each guess followed by the numbers' sure moves, counting up to `limit`.
/// Guesses stay near `focus` when given, where a clash is looked for.
struct Solver<'a> {
    b: &'a Board,
    clues: &'a [Option<u8>],
    shown: Cells,
    /// Whether numbers are read in pairs too (slower, sees more).
    pairs: bool,
    focus: Option<usize>,
    found: Vec<State>,
    limit: usize,
    steps: usize,
    budget: usize,
    /// Numbers read so far: the work done.
    reads: std::cell::Cell<usize>,
}

impl Solver<'_> {
    /// The cells number `k` settles (to fill, to empty), alone or with a number whose square
    /// overlaps its own (the filled cells they share are bounded by both); None on a clash.
    fn moves(&self, s: State, k: usize) -> Option<(Cells, Cells)> {
        self.reads.set(self.reads.get() + 1);
        let open = self.b.all & !(s.fill | s.empty);
        let rest = |j: usize| self.clues[j].unwrap_or(0) as i32 - count(s.fill & self.b.squares[j]);
        let (ra, oa) = (rest(k), self.b.squares[k] & open);
        if ra < 0 || ra > count(oa) {
            return None;
        }
        if ra == 0 {
            return Some((0, oa));
        }
        if ra == count(oa) {
            return Some((oa, 0));
        }
        if !self.pairs {
            return Some((0, 0));
        }
        let (mut fill, mut empty) = (0, 0);
        for j in bits(self.b.near[k] & self.shown) {
            let (rb, ob) = (rest(j), self.b.squares[j] & open);
            let (both, only_a, only_b) = (oa & ob, oa & !ob, ob & !oa);
            let (na, nb, nc) = (count(only_a), count(only_b), count(both));
            let lo = 0.max(ra - na).max(rb - nb);
            let hi = nc.min(ra).min(rb);
            if lo > hi {
                return None;
            }
            for (cells, all_filled, all_empty) in [
                (only_a, ra - hi == na, ra == lo),
                (only_b, rb - hi == nb, rb == lo),
                (both, lo == nc, hi == 0),
            ] {
                if all_filled {
                    fill |= cells;
                } else if all_empty {
                    empty |= cells;
                }
            }
        }
        (fill & empty == 0).then_some((fill, empty))
    }

    /// Plays every sure move, starting from the numbers in `todo` and rechecking those near
    /// each change; None when a number can't be met.
    fn settle(&self, mut s: State, mut todo: Cells) -> Option<State> {
        todo &= self.shown;
        while todo != 0 {
            let k = todo.trailing_zeros() as usize;
            todo &= todo - 1;
            let (fill, empty) = self.moves(s, k)?;
            if fill & s.empty != 0 || empty & s.fill != 0 {
                return None;
            }
            let new = (fill & !s.fill) | (empty & !s.empty);
            (s.fill, s.empty) = (s.fill | fill, s.empty | empty);
            for o in bits(new) {
                todo |= (self.b.near[o] | 1 << o) & self.shown;
            }
        }
        Some(s)
    }

    fn go(&mut self, s: State, todo: Cells) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let Some(s) = self.settle(s, todo) else {
            return;
        };
        let open = self.b.all & !(s.fill | s.empty);
        if open == 0 {
            self.found.push(s);
            return;
        }
        // An open cell beside the number nearest the focus, then with fewest open cells around.
        let n = self.b.n;
        let far = |k: usize| {
            self.focus
                .map_or(0, |f| (k / n).abs_diff(f / n).max((k % n).abs_diff(f % n)))
        };
        let tight = bits(self.shown)
            .filter(|&k| self.b.squares[k] & open != 0)
            .min_by_key(|&k| (far(k), count(self.b.squares[k] & open)));
        let k = tight
            .map_or(open, |k| self.b.squares[k] & open)
            .trailing_zeros() as usize;
        for to_fill in [true, false] {
            let mut next = s;
            if to_fill {
                next.fill |= 1 << k;
            } else {
                next.empty |= 1 << k;
            }
            self.go(next, self.b.squares[k]);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

fn solver<'a>(
    b: &'a Board,
    clues: &'a [Option<u8>],
    focus: Option<usize>,
    limit: usize,
    budget: usize,
) -> Solver<'a> {
    Solver {
        b,
        clues,
        shown: (0..clues.len())
            .filter(|&k| clues[k].is_some())
            .fold(0, |m, k| m | 1 << k),
        pairs: true,
        focus,
        found: vec![],
        limit,
        steps: 0,
        budget,
        reads: std::cell::Cell::new(0),
    }
}

/// Solutions (each cell 1 filled, 2 empty) up to `limit`, and whether the search finished
/// within `budget` steps. The board is at most 11 × 11.
pub fn solve(n: usize, clues: &[Option<u8>], limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let b = Board::new(n);
    let mut s = solver(&b, clues, None, limit, budget);
    s.go(State { fill: 0, empty: 0 }, b.all);
    let cell = |st: &State, k: usize| if st.fill >> k & 1 == 1 { FILL } else { EMPTY };
    let found = s
        .found
        .iter()
        .map(|st| (0..n * n).map(|k| cell(st, k)).collect())
        .collect();
    (found, s.steps <= budget)
}

/// A random picture with every number (dealt again in the rare case that has two solutions),
/// then numbers taken away while one solution stays, down to `keep` of them (or as few as it
/// can). Another solution would break the number taken away, so it would differ from the
/// picture in that number's square: a number can go when no cell there can be turned round.
pub fn make_puzzle(rng: &mut Rng, n: usize, keep: f64) -> Puzzle {
    let b = Board::new(n);
    let none = State { fill: 0, empty: 0 };
    loop {
        let solution: Vec<bool> = (0..n * n).map(|_| rng.unit() < FILLED).collect();
        let picture: Cells = (0..n * n)
            .filter(|&k| solution[k])
            .fold(0, |m, k| m | 1 << k);
        let mut clues: Vec<Option<u8>> = (0..n * n)
            .map(|k| Some(count(b.squares[k] & picture) as u8))
            .collect();
        let mut s = solver(&b, &clues, None, 2, DEAL_STEPS);
        s.go(none, b.all);
        if s.steps > DEAL_STEPS || s.found.len() != 1 {
            continue;
        }
        let mut order: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut order);
        let target = ((n * n) as f64 * keep) as usize;
        let (mut left, mut spent) = (n * n, 0);
        for k in order {
            if left <= target || spent > MAKE_READS {
                break;
            }
            let was = clues[k].take();
            let mut s = solver(&b, &clues, None, 1, 0);
            // What the numbers settle (one by one first, quicker); a cell left open is tried the
            // other way round.
            s.pairs = false;
            let mut root = s.settle(none, b.all).unwrap_or(none);
            if root.fill | root.empty != b.all {
                s.pairs = true;
                root = s.settle(root, b.all).unwrap_or(root);
            }
            spent += s.reads.get();
            let open = b.all & !(root.fill | root.empty);
            let other = bits(b.squares[k] & open).any(|o| {
                let mut s = solver(&b, &clues, Some(o), 1, TRY_STEPS);
                let mut start = root;
                if picture >> o & 1 == 1 {
                    start.empty |= 1 << o;
                } else {
                    start.fill |= 1 << o;
                }
                s.go(start, b.squares[o]);
                spent += s.reads.get();
                s.steps > TRY_STEPS || !s.found.is_empty()
            });
            if other {
                clues[k] = was;
            } else {
                left -= 1;
            }
        }
        return Puzzle {
            size: n,
            clues,
            solution,
        };
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: numbers that can no longer be met (too many filled around them, or
/// too few cells left to fill), and whether the picture is solved.
#[derive(Serialize)]
pub struct Check {
    pub wrong: Vec<usize>,
    pub solved: bool,
}

/// `grid` row by row: 0 not yet played, 1 filled, 2 marked empty.
pub fn check(n: usize, clues: &[Option<u8>], grid: &[u8]) -> Check {
    let mut wrong = vec![];
    let mut met = true;
    for (k, clue) in clues.iter().enumerate() {
        let Some(clue) = *clue else { continue };
        let sq = square(n, k);
        let filled = sq.iter().filter(|&&o| grid[o] == FILL).count() as u8;
        let open = sq.iter().filter(|&&o| grid[o] == OPEN).count() as u8;
        if filled > clue || filled + open < clue {
            wrong.push(k);
        }
        met &= filled == clue;
    }
    Check {
        solved: wrong.is_empty() && met,
        wrong,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, share of numbers kept, par seconds), from 1: 6 × 6 to 10 × 10, each size
/// from many numbers down to as few as can be.
fn level_row(level: u32) -> (usize, f64, u32) {
    let bands = [
        (7, 6, 40),
        (15, 7, 60),
        (24, 8, 90),
        (36, 9, 120),
        (50, 10, 160),
    ];
    let (size, t, par) = crate::ramp(level, &bands);
    (size, 0.75 * (1.0 - t), par + (t * par as f64 * 0.5) as u32)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(level);
    let mut rng = Rng::for_level("mosaic", level);
    (make_puzzle(&mut rng, size, keep), par)
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(like);
    let mut rng = Rng::for_level("mosaic.daily", day);
    (make_puzzle(&mut rng, size, keep), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
