//! Hitori: shade cells so no number repeats in a row or column among the white ones, no two
//! shaded cells touch side by side, and the white cells stay joined. Exactly one solution:
//! boards are dealt until the solver finds just one.

use crate::futoshiki::latin_square;
use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 20_000; // solver steps for one deal
const SHADED: f64 = 0.3; // share of cells shaded

pub struct Puzzle {
    pub size: usize,
    /// Row by row, 1 to size.
    pub numbers: Vec<u8>,
    /// The shaded cells, in order.
    pub solution: Vec<usize>,
}

/// The cells beside `k` (up, down, left, right) on an n × n board.
pub(crate) fn neighbours(n: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / n, k % n);
    [
        (r.wrapping_sub(1), c),
        (r, c.wrapping_sub(1)),
        (r, c + 1),
        (r + 1, c),
    ]
    .into_iter()
    .filter(move |&(r, c)| r < n && c < n)
    .map(move |(r, c)| r * n + c)
}

/// Whether the cells where `open` holds are all joined side by side.
fn joined(n: usize, open: &dyn Fn(usize) -> bool) -> bool {
    let cells: Vec<usize> = (0..n * n).filter(|&k| open(k)).collect();
    let Some(&start) = cells.first() else {
        return true;
    };
    let mut seen = vec![false; n * n];
    let mut stack = vec![start];
    seen[start] = true;
    let mut reached = 1;
    while let Some(k) = stack.pop() {
        for o in neighbours(n, k) {
            if open(o) && !seen[o] {
                seen[o] = true;
                reached += 1;
                stack.push(o);
            }
        }
    }
    reached == cells.len()
}

const OPEN: u8 = 0;
const WHITE: u8 = 1;
const BLACK: u8 = 2;

/// Depth-first search with the rules pushed through after each guess, counting shadings up to
/// `limit` where each shaded cell repeats a white one (no needless shading).
struct Solver {
    n: usize,
    /// Each cell's other cells with the same number in its row or column.
    twins: Vec<Vec<usize>>,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver {
    /// Sets `k` and what follows from it; false on a clash.
    fn put(&self, state: &mut [u8], k: usize, v: u8) -> bool {
        let mut todo = vec![(k, v)];
        while let Some((k, v)) = todo.pop() {
            if state[k] == v {
                continue;
            }
            if state[k] != OPEN {
                return false;
            }
            state[k] = v;
            if v == BLACK {
                todo.extend(neighbours(self.n, k).map(|o| (o, WHITE)));
            } else {
                todo.extend(self.twins[k].iter().map(|&o| (o, BLACK)));
            }
        }
        joined(self.n, &|k| state[k] != BLACK)
    }

    fn go(&mut self, state: Vec<u8>) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let Some(k) = (0..state.len()).find(|&k| state[k] == OPEN) else {
            let needed =
                |k: usize| state[k] != BLACK || self.twins[k].iter().any(|&o| state[o] == WHITE);
            if (0..state.len()).all(needed) {
                self.found.push(state);
            }
            return;
        };
        for v in [BLACK, WHITE] {
            let mut next = state.clone();
            if self.put(&mut next, k, v) {
                self.go(next);
            }
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Shadings (each cell 1 white, 2 shaded) up to `limit`, and whether the search finished
/// within `budget` steps.
pub fn solve(n: usize, numbers: &[u8], limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let twins: Vec<Vec<usize>> = (0..n * n)
        .map(|k| {
            (0..n * n)
                .filter(|&o| {
                    o != k && numbers[o] == numbers[k] && (o / n == k / n || o % n == k % n)
                })
                .collect()
        })
        .collect();
    let mut s = Solver {
        n,
        twins,
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    let mut state = vec![OPEN; n * n];
    for k in 0..n * n {
        if s.twins[k].is_empty() && !s.put(&mut state, k, WHITE) {
            return (vec![], true);
        }
    }
    s.go(state);
    let done = s.steps <= budget;
    (s.found, done)
}

/// Shaded cells, none touching and the rest joined; each shows a number already white in its
/// row or column; the deal is kept once it has one solution.
pub fn make_puzzle(rng: &mut Rng, n: usize) -> Puzzle {
    loop {
        let square = latin_square(rng, n);
        let mut black = vec![false; n * n];
        let mut cells: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut cells);
        let want = (SHADED * (n * n) as f64) as usize;
        let mut count = 0;
        for k in cells {
            if count == want {
                break;
            }
            if neighbours(n, k).any(|o| black[o]) {
                continue;
            }
            black[k] = true;
            if joined(n, &|o| !black[o]) {
                count += 1;
            } else {
                black[k] = false;
            }
        }
        let mut numbers = square.clone();
        for k in (0..n * n).filter(|&k| black[k]) {
            let line: Vec<u8> = (0..n * n)
                .filter(|&o| !black[o] && (o / n == k / n || o % n == k % n))
                .map(|o| square[o])
                .collect();
            numbers[k] = line[rng.below(line.len())];
        }
        let (found, done) = solve(n, &numbers, 2, TRY_STEPS);
        if done
            && found.len() == 1
            && found[0]
                .iter()
                .zip(&black)
                .all(|(&v, &b)| (v == BLACK) == b)
        {
            let solution = (0..n * n).filter(|&k| black[k]).collect();
            return Puzzle {
                size: n,
                numbers,
                solution,
            };
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: white cells repeating a number in their row or column, shaded cells
/// touching another, white cells cut off from the biggest white group, and whether solved.
#[derive(Serialize)]
pub struct Check {
    pub repeats: Vec<usize>,
    pub touching: Vec<usize>,
    pub cut_off: Vec<usize>,
    pub solved: bool,
}

/// `shaded` holds cells of the board.
pub fn check(n: usize, numbers: &[u8], shaded: &[usize]) -> Check {
    let mut black = vec![false; n * n];
    shaded.iter().for_each(|&k| black[k] = true);
    let same_line = |a: usize, b: usize| a / n == b / n || a % n == b % n;
    let repeats: Vec<usize> = (0..n * n)
        .filter(|&k| {
            !black[k]
                && (0..n * n)
                    .any(|o| o != k && !black[o] && numbers[o] == numbers[k] && same_line(o, k))
        })
        .collect();
    let touching: Vec<usize> = (0..n * n)
        .filter(|&k| black[k] && neighbours(n, k).any(|o| black[o]))
        .collect();
    // Each white group by size; all but the biggest are cut off.
    let mut group = vec![usize::MAX; n * n];
    let mut sizes = vec![];
    for start in (0..n * n).filter(|&k| !black[k]) {
        if group[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let (mut stack, mut size) = (vec![start], 1);
        group[start] = id;
        while let Some(k) = stack.pop() {
            for o in neighbours(n, k) {
                if !black[o] && group[o] == usize::MAX {
                    group[o] = id;
                    size += 1;
                    stack.push(o);
                }
            }
        }
        sizes.push(size);
    }
    let main = (0..sizes.len())
        .max_by_key(|&g| (sizes[g], usize::MAX - g))
        .unwrap_or(0);
    let cut_off: Vec<usize> = (0..n * n)
        .filter(|&k| !black[k] && group[k] != main)
        .collect();
    let solved = repeats.is_empty() && touching.is_empty() && cut_off.is_empty();
    Check {
        repeats,
        touching,
        cut_off,
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, par seconds), from 1: 5 × 5 to 9 × 9.
fn level_row(level: u32) -> (usize, u32) {
    match level {
        0..=8 => (5, 60),
        9..=18 => (6, 100),
        19..=30 => (7, 150),
        31..=42 => (8, 220),
        _ => (9, 300),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(level);
    let mut rng = Rng::for_level("hitori", level);
    (make_puzzle(&mut rng, size), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(like);
    let mut rng = Rng::for_level("hitori.daily", day);
    (make_puzzle(&mut rng, size), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
