//! Kakuro: put 1 to 9 in the white cells so each run (across or down) adds up to the clue on its
//! black cell, with no number twice in a run. Exactly one solution: a few cells are given when
//! the clues alone leave more than one.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const MAX_RUN: usize = 5; // so a cell always has a number its two runs leave free
const TRIES: usize = 6; // layouts tried, the one needing fewest cells given kept
const LEAN_NOISE: f64 = 2.0; // how much chance outweighs a run's lean
const TRY_STEPS: usize = 5_000; // solver steps for one search

/// A cell: black, with the sums of the runs right of it and below it, or white.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub black: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub across: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down: Option<u8>,
}

pub struct Puzzle {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Cell>,
    /// Row by row: 0 empty, else a number shown.
    pub givens: Vec<u8>,
    /// Row by row: 0 on black cells.
    pub solution: Vec<u8>,
}

/// A run: the black cell holding its clue, its direction, and its white cells.
pub struct Run {
    pub clue: usize,
    pub across: bool,
    pub cells: Vec<usize>,
}

/// Every run of white cells right of or below a black cell.
pub fn runs(rows: usize, cols: usize, black: &[bool]) -> Vec<Run> {
    let mut out = vec![];
    for k in (0..rows * cols).filter(|&k| black[k]) {
        let (r, c) = (k / cols, k % cols);
        let right: Vec<usize> = (c + 1..cols)
            .map(|c| r * cols + c)
            .take_while(|&o| !black[o])
            .collect();
        let below: Vec<usize> = (r + 1..rows)
            .map(|r| r * cols + c)
            .take_while(|&o| !black[o])
            .collect();
        for (across, cells) in [(true, right), (false, below)] {
            if !cells.is_empty() {
                out.push(Run {
                    clue: k,
                    across,
                    cells,
                });
            }
        }
    }
    out
}

/// The digits a run can still take, for each (digits used, cells left, sum still needed): every
/// digit of some set of unused digits that fills it.
fn options_table() -> &'static [u16] {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = vec![0u16; 512 * 10 * 46];
        for used in 0..512usize {
            let free = !used & 511;
            let mut m = free;
            loop {
                let sum: usize = (0..9).filter(|d| m >> d & 1 == 1).map(|d| d + 1).sum();
                table[(used * 10 + m.count_ones() as usize) * 46 + sum] |= (m as u16) << 1;
                if m == 0 {
                    break;
                }
                m = (m - 1) & free;
            }
        }
        table
    })
}

/// Depth-first search, the cell with fewest choices first, counting solutions up to `limit`.
struct Solver<'a> {
    runs: &'a [Run],
    sums: Vec<usize>,
    of_cell: Vec<[usize; 2]>,
    table: &'static [u16],
    used: Vec<u16>,
    filled: Vec<usize>,
    total: Vec<usize>,
    grid: Vec<u8>,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    fn options(&self, run: usize) -> u16 {
        let left = self.runs[run].cells.len() - self.filled[run];
        let Some(need) = self.sums[run].checked_sub(self.total[run]) else {
            return 0;
        };
        if need > 45 {
            return 0;
        }
        let used = (self.used[run] >> 1) as usize;
        self.table[(used * 10 + left) * 46 + need]
    }

    fn set(&mut self, k: usize, d: u8, on: bool) {
        for run in self.of_cell[k] {
            self.used[run] ^= 1 << d;
            if on {
                self.filled[run] += 1;
                self.total[run] += d as usize;
            } else {
                self.filled[run] -= 1;
                self.total[run] -= d as usize;
            }
        }
        self.grid[k] = if on { d } else { 0 };
    }

    fn go(&mut self, whites: &[usize]) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let open: Vec<u16> = (0..self.runs.len()).map(|r| self.options(r)).collect();
        let mut best: Option<(usize, u16)> = None;
        for &k in whites {
            if self.grid[k] != 0 {
                continue;
            }
            let [a, b] = self.of_cell[k];
            let m = open[a] & open[b];
            if best.is_none_or(|(_, o)| m.count_ones() < o.count_ones()) {
                best = Some((k, m));
                if m.count_ones() <= 1 {
                    break;
                }
            }
        }
        let Some((k, m)) = best else {
            self.found.push(self.grid.clone());
            return;
        };
        for d in (1..=9u8).filter(|&d| m >> d & 1 == 1) {
            self.set(k, d, true);
            self.go(whites);
            self.set(k, d, false);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Solutions of a puzzle (black cells, runs with their sums, given numbers) up to `limit`, and
/// whether the search finished within `budget` steps. Every white cell must sit in two runs.
pub fn solve(
    rows: usize,
    cols: usize,
    black: &[bool],
    sums: &dyn Fn(&Run) -> usize,
    givens: &[u8],
    limit: usize,
    budget: usize,
) -> (Vec<Vec<u8>>, bool) {
    let runs = runs(rows, cols, black);
    let mut of_cell = vec![[usize::MAX; 2]; rows * cols];
    for (i, run) in runs.iter().enumerate() {
        for &k in &run.cells {
            of_cell[k][if run.across { 0 } else { 1 }] = i;
        }
    }
    let whites: Vec<usize> = (0..rows * cols).filter(|&k| !black[k]).collect();
    let n = runs.len();
    let mut s = Solver {
        sums: runs.iter().map(sums).collect(),
        runs: &runs,
        of_cell,
        table: options_table(),
        used: vec![0; n],
        filled: vec![0; n],
        total: vec![0; n],
        grid: vec![0; rows * cols],
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    for &k in &whites {
        let [a, b] = s.of_cell[k];
        let d = givens[k];
        if d != 0 {
            if s.used[a] >> d & 1 == 1 || s.used[b] >> d & 1 == 1 {
                return (vec![], true);
            }
            s.set(k, d, true);
        }
    }
    s.go(&whites);
    let done = s.steps <= budget;
    (s.found, done)
}

/// Black cells: the top row and left column, then scattered ones mirrored through the centre,
/// then cuts in runs longer than `max_run`; never leaving a run of one cell. None when stuck, or
/// the white cells are too few or not all joined.
fn layout(rng: &mut Rng, rows: usize, cols: usize, max_run: usize) -> Option<Vec<bool>> {
    let mut black: Vec<bool> = (0..rows * cols)
        .map(|k| k / cols == 0 || k % cols == 0)
        .collect();
    let mirror = |k: usize| (rows - k / cols) % rows * cols + (cols - k % cols) % cols;
    let try_black = |black: &mut Vec<bool>, k: usize| {
        let mut next = black.clone();
        (next[k], next[mirror(k)]) = (true, true);
        let fine = runs(rows, cols, &next).iter().all(|r| r.cells.len() >= 2);
        if fine {
            *black = next;
        }
        fine
    };
    let mut cells: Vec<usize> = (0..rows * cols).filter(|&k| !black[k]).collect();
    rng.shuffle(&mut cells);
    for &k in &cells {
        if !black[k] && rng.unit() < 0.2 {
            try_black(&mut black, k);
        }
    }
    while let Some(run) = runs(rows, cols, &black)
        .into_iter()
        .find(|r| r.cells.len() > max_run)
    {
        let mut cuts: Vec<usize> = run.cells[2..run.cells.len() - 2].to_vec();
        rng.shuffle(&mut cuts);
        if !cuts.into_iter().any(|k| try_black(&mut black, k)) {
            return None;
        }
    }
    let whites: Vec<usize> = (0..rows * cols).filter(|&k| !black[k]).collect();
    if whites.len() * 2 < (rows - 1) * (cols - 1) {
        return None;
    }
    let mut seen = vec![false; rows * cols];
    let mut stack = vec![whites[0]];
    seen[whites[0]] = true;
    let mut reached = 1;
    while let Some(k) = stack.pop() {
        let (r, c) = (k / cols, k % cols);
        for (r, c) in [
            (r + 1, c),
            (r.wrapping_sub(1), c),
            (r, c + 1),
            (r, c.wrapping_sub(1)),
        ] {
            let o = r * cols + c;
            if r < rows && c < cols && !black[o] && !seen[o] {
                seen[o] = true;
                reached += 1;
                stack.push(o);
            }
        }
    }
    (reached == whites.len()).then_some(black)
}

/// Random numbers for the white cells, none twice in a run (a run holds at most `MAX_RUN`, so a
/// cell always has one left). Each run leans to low or high numbers: sums near the ends have few
/// ways to make them, so fewer puzzles need cells given.
fn fill(rng: &mut Rng, rows: usize, cols: usize, black: &[bool]) -> Vec<u8> {
    let runs = runs(rows, cols, black);
    let lean: Vec<f64> = runs
        .iter()
        .map(|_| if rng.below(2) == 0 { -1.0 } else { 1.0 })
        .collect();
    let mut of_cell = vec![vec![]; rows * cols];
    for (i, run) in runs.iter().enumerate() {
        run.cells.iter().for_each(|&k| of_cell[k].push(i));
    }
    let mut used = vec![0u16; runs.len()];
    let mut grid = vec![0u8; rows * cols];
    for k in (0..rows * cols).filter(|&k| !black[k]) {
        let pull: f64 = of_cell[k].iter().map(|&r| lean[r]).sum();
        let d = (1..=9u8)
            .filter(|&d| of_cell[k].iter().all(|&r| used[r] >> d & 1 == 0))
            .map(|d| (pull * (d as f64 - 5.0) + LEAN_NOISE * rng.unit(), d))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
            .1;
        of_cell[k].iter().for_each(|&r| used[r] |= 1 << d);
        grid[k] = d;
    }
    grid
}

fn cells_with_clues(rows: usize, cols: usize, black: &[bool], solution: &[u8]) -> Vec<Cell> {
    let mut cells: Vec<Cell> = black
        .iter()
        .map(|&b| Cell {
            black: b,
            ..Cell::default()
        })
        .collect();
    for run in runs(rows, cols, black) {
        let sum: u8 = run.cells.iter().map(|&k| solution[k]).sum();
        if run.across {
            cells[run.clue].across = Some(sum);
        } else {
            cells[run.clue].down = Some(sum);
        }
    }
    cells
}

fn clue_sum(cells: &[Cell]) -> impl Fn(&Run) -> usize + '_ {
    move |run: &Run| {
        let c = &cells[run.clue];
        (if run.across { c.across } else { c.down }).unwrap_or(0) as usize
    }
}

/// The cells to give so exactly one solution is left: each time, one where two solutions differ
/// (any open cell when the search runs out).
fn givens_needed(
    rng: &mut Rng,
    rows: usize,
    cols: usize,
    black: &[bool],
    cells: &[Cell],
    solution: &[u8],
) -> Vec<u8> {
    let mut givens = vec![0u8; rows * cols];
    let mut whites: Vec<usize> = (0..rows * cols).filter(|&k| !black[k]).collect();
    rng.shuffle(&mut whites);
    loop {
        let (found, done) = solve(rows, cols, black, &clue_sum(cells), &givens, 2, TRY_STEPS);
        if done && found.len() == 1 {
            return givens;
        }
        let differ = (found.len() == 2)
            .then(|| whites.iter().copied().find(|&k| found[0][k] != found[1][k]))
            .flatten();
        let k = differ.unwrap_or_else(|| *whites.iter().find(|&&k| givens[k] == 0).unwrap());
        givens[k] = solution[k];
    }
}

/// Of a few layouts, the one needing fewest cells given (none: the clues alone settle it).
pub fn make_puzzle(rng: &mut Rng, rows: usize, cols: usize) -> Puzzle {
    let mut best: Option<Puzzle> = None;
    let (mut tries, mut stuck) = (0, 0);
    // Runs of four settle more often; boards from 8 × 8 rarely find room for them.
    let mut max_run = if rows.max(cols) <= 7 { 4 } else { MAX_RUN };
    while tries < TRIES {
        let Some(black) = layout(rng, rows, cols, max_run) else {
            stuck += 1;
            if stuck % 100 == 0 {
                max_run = MAX_RUN;
            }
            continue;
        };
        tries += 1;
        let solution = fill(rng, rows, cols, &black);
        let cells = cells_with_clues(rows, cols, &black, &solution);
        let givens = givens_needed(rng, rows, cols, &black, &cells, &solution);
        let count = |g: &[u8]| g.iter().filter(|&&v| v != 0).count();
        if best
            .as_ref()
            .is_none_or(|b| count(&givens) < count(&b.givens))
        {
            best = Some(Puzzle {
                rows,
                cols,
                cells,
                givens,
                solution,
            });
        }
        if best.as_ref().is_some_and(|b| count(&b.givens) == 0) {
            break;
        }
    }
    best.unwrap()
}

// ---------------------------------------------------------------- the rules

/// A full run off its sum: its clue cell and direction.
#[derive(Debug, PartialEq, Serialize)]
pub struct WrongRun {
    pub clue: usize,
    pub across: bool,
}

/// What the screen shows: full runs off their sum, cells repeating a number in a run, and
/// whether the grid is solved.
#[derive(Serialize)]
pub struct Check {
    pub wrong_runs: Vec<WrongRun>,
    pub repeats: Vec<usize>,
    pub solved: bool,
}

pub fn check(rows: usize, cols: usize, cells: &[Cell], givens: &[u8], grid: &[u8]) -> Check {
    let black: Vec<bool> = cells.iter().map(|c| c.black).collect();
    let sum_of = clue_sum(cells);
    let mut wrong_runs = vec![];
    let mut repeats = vec![false; rows * cols];
    for run in runs(rows, cols, &black) {
        let values: Vec<u8> = run.cells.iter().map(|&k| grid[k]).collect();
        for (i, &k) in run.cells.iter().enumerate() {
            if values[i] != 0 && values.iter().filter(|&&v| v == values[i]).count() > 1 {
                repeats[k] = true;
            }
        }
        let need = sum_of(&run);
        let full = values.iter().all(|&v| v != 0);
        if full && need != 0 && values.iter().map(|&v| v as usize).sum::<usize>() != need {
            wrong_runs.push(WrongRun {
                clue: run.clue,
                across: run.across,
            });
        }
    }
    let repeats: Vec<usize> = (0..rows * cols).filter(|&k| repeats[k]).collect();
    let solved = wrong_runs.is_empty()
        && repeats.is_empty()
        && (0..rows * cols).all(|k| black[k] || grid[k] != 0)
        && givens.iter().zip(grid).all(|(&g, &v)| g == 0 || g == v);
    Check {
        wrong_runs,
        repeats,
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size with the clue row and column, par seconds), from 1: 6 × 6 to 10 × 10.
fn level_row(level: u32) -> (usize, u32) {
    let size = 6 + (level.clamp(1, crate::LEVELS) as usize - 1) / 10;
    (size, [120, 180, 260, 360, 480][size - 6])
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(level);
    let mut rng = Rng::for_level("kakuro", level);
    (make_puzzle(&mut rng, size, size), par)
}

/// The daily puzzle (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(like);
    let mut rng = Rng::for_level("kakuro.daily", day);
    (make_puzzle(&mut rng, size, size), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
