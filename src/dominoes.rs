//! Dominoes: a full domino set (double-3 up to double-6) lies on the board, only its numbers
//! shown; find where each domino lies. Every pair of numbers is used once, so exactly one way
//! fits: boards are dealt until the solver finds just one.

use crate::rng::Rng;
use serde::Serialize;

const TRIES: usize = 400; // deals tried for a board with one solution
const TRY_STEPS: usize = 20_000; // solver steps for one deal

pub struct Puzzle {
    pub rows: usize,
    pub cols: usize,
    /// Row by row: the half-domino's number.
    pub numbers: Vec<u8>,
    pub max_pip: u8,
    /// The dominoes, each as its two cells.
    pub solution: Vec<[usize; 2]>,
}

fn tile(numbers: &[u8], a: usize, b: usize, max_pip: u8) -> usize {
    let (x, y) = (numbers[a].min(numbers[b]), numbers[a].max(numbers[b]));
    x as usize * (max_pip as usize + 1) + y as usize
}

fn neighbours(rows: usize, cols: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / cols, k % cols);
    [
        (r.wrapping_sub(1), c),
        (r, c.wrapping_sub(1)),
        (r, c + 1),
        (r + 1, c),
    ]
    .into_iter()
    .filter(move |&(r, c)| r < rows && c < cols)
    .map(move |(r, c)| r * cols + c)
}

/// Depth-first search, the cell with fewest dominoes left first, counting tilings up to `limit`.
struct Solver<'a> {
    rows: usize,
    cols: usize,
    numbers: &'a [u8],
    max_pip: u8,
    covered: Vec<bool>,
    used: Vec<bool>,
    placed: Vec<[usize; 2]>,
    found: Vec<Vec<[usize; 2]>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    fn go(&mut self) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let mut best: Option<(usize, Vec<usize>)> = None;
        for k in (0..self.covered.len()).filter(|&k| !self.covered[k]) {
            let options: Vec<usize> = neighbours(self.rows, self.cols, k)
                .filter(|&o| !self.covered[o] && !self.used[tile(self.numbers, k, o, self.max_pip)])
                .collect();
            if best.as_ref().is_none_or(|(_, b)| options.len() < b.len()) {
                let stop = options.len() <= 1;
                best = Some((k, options));
                if stop {
                    break;
                }
            }
        }
        let Some((k, options)) = best else {
            self.found.push(self.placed.clone());
            return;
        };
        for o in options {
            let t = tile(self.numbers, k, o, self.max_pip);
            (self.covered[k], self.covered[o], self.used[t]) = (true, true, true);
            self.placed.push([k.min(o), k.max(o)]);
            self.go();
            self.placed.pop();
            (self.covered[k], self.covered[o], self.used[t]) = (false, false, false);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// The ways to lay the set on the numbers, up to `limit`, and whether the search finished within
/// `budget` steps.
pub fn solve(
    rows: usize,
    cols: usize,
    numbers: &[u8],
    max_pip: u8,
    limit: usize,
    budget: usize,
) -> (Vec<Vec<[usize; 2]>>, bool) {
    let side = max_pip as usize + 1;
    let mut s = Solver {
        rows,
        cols,
        numbers,
        max_pip,
        covered: vec![false; rows * cols],
        used: vec![false; side * side],
        placed: vec![],
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    s.go();
    let done = s.steps <= budget;
    (s.found, done)
}

/// A random tiling of the board by dominoes: all lying along an even side, then turned in many
/// random 2 × 2 squares (which reaches every tiling).
fn tiling(rng: &mut Rng, rows: usize, cols: usize) -> Vec<[usize; 2]> {
    let mut mate: Vec<usize> = (0..rows * cols)
        .map(|k| match (cols % 2 == 0, k % 2 == 0, (k / cols) % 2 == 0) {
            (true, true, _) => k + 1,
            (true, false, _) => k - 1,
            (false, _, true) => k + cols,
            (false, _, false) => k - cols,
        })
        .collect();
    for _ in 0..rows * cols * 8 {
        let (r, c) = (rng.below(rows - 1), rng.below(cols - 1));
        let [a, b, x, y] = [
            r * cols + c,
            r * cols + c + 1,
            (r + 1) * cols + c,
            (r + 1) * cols + c + 1,
        ];
        if mate[a] == b && mate[x] == y {
            (mate[a], mate[x], mate[b], mate[y]) = (x, a, y, b);
        } else if mate[a] == x && mate[b] == y {
            (mate[a], mate[b], mate[x], mate[y]) = (b, a, y, x);
        }
    }
    (0..rows * cols)
        .filter(|&k| mate[k] > k)
        .map(|k| [k, mate[k]])
        .collect()
}

/// A board of the double-`max_pip` set with one solution (the last deal if none was found).
pub fn make_puzzle(rng: &mut Rng, rows: usize, cols: usize, max_pip: u8) -> Puzzle {
    let mut tiles: Vec<[u8; 2]> = (0..=max_pip)
        .flat_map(|a| (a..=max_pip).map(move |b| [a, b]))
        .collect();
    let mut numbers = vec![0u8; rows * cols];
    let mut dominoes = vec![];
    for _ in 0..TRIES {
        dominoes = tiling(rng, rows, cols);
        rng.shuffle(&mut tiles);
        for (&[a, b], &[x, y]) in dominoes.iter().zip(&tiles) {
            let flip = rng.below(2) == 1;
            (numbers[a], numbers[b]) = if flip { (y, x) } else { (x, y) };
        }
        let (found, done) = solve(rows, cols, &numbers, max_pip, 2, TRY_STEPS);
        if done && found.len() == 1 {
            break;
        }
    }
    dominoes.sort();
    Puzzle {
        rows,
        cols,
        numbers,
        max_pip,
        solution: dominoes,
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: placed dominoes (by index) whose numbers another one also has, those
/// sharing a cell with another, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub duplicates: Vec<usize>,
    pub overlaps: Vec<usize>,
    pub solved: bool,
}

/// Every placed pair must be two side-by-side cells on the board.
pub fn check(
    rows: usize,
    cols: usize,
    numbers: &[u8],
    max_pip: u8,
    placed: &[[usize; 2]],
) -> Check {
    let tiles: Vec<usize> = placed
        .iter()
        .map(|&[a, b]| tile(numbers, a, b, max_pip))
        .collect();
    let clash = |i: usize, j: usize| placed[i].iter().any(|k| placed[j].contains(k));
    let others = |i: usize| (0..placed.len()).filter(move |&j| j != i);
    let duplicates: Vec<usize> = (0..placed.len())
        .filter(|&i| others(i).any(|j| tiles[j] == tiles[i]))
        .collect();
    let overlaps: Vec<usize> = (0..placed.len())
        .filter(|&i| others(i).any(|j| clash(i, j)))
        .collect();
    let solved = duplicates.is_empty() && overlaps.is_empty() && placed.len() * 2 == rows * cols;
    Check {
        duplicates,
        overlaps,
        solved,
    }
}

/// Whether `[a, b]` are two side-by-side cells of the board.
pub fn is_domino(rows: usize, cols: usize, [a, b]: [usize; 2]) -> bool {
    a < rows * cols && neighbours(rows, cols, a).any(|o| o == b)
}

// ---------------------------------------------------------------- levels

/// A level's (rows, columns, highest number, par seconds), from 1: double-3 to double-6.
fn level_row(level: u32) -> (usize, usize, u8, u32) {
    match level {
        0..=8 => (5, 4, 3, 60),
        9..=20 => (6, 5, 4, 120),
        21..=35 => (7, 6, 5, 200),
        _ => (8, 7, 6, 300),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (rows, cols, max_pip, par) = level_row(level);
    let mut rng = Rng::for_level("dominoes", level);
    (make_puzzle(&mut rng, rows, cols, max_pip), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (rows, cols, max_pip, par) = level_row(like);
    let mut rng = Rng::for_level("dominoes.daily", day);
    (make_puzzle(&mut rng, rows, cols, max_pip), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
