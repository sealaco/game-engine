//! Sudoku: fill the grid so every row, column and box holds each number once. Exactly one
//! solution; 6 × 6 first, then 9 × 9 with fewer numbers given as the levels climb.

use crate::rng::Rng;
use serde::Serialize;

pub struct Puzzle {
    pub size: usize,
    pub box_rows: usize,
    pub box_cols: usize,
    /// Row by row: 0 empty, else the number shown.
    pub givens: Vec<u8>,
    pub solution: Vec<u8>,
}

/// The grid's shape: each cell's row, column and box.
struct Shape {
    size: usize,
    units: Vec<[usize; 3]>,
}

impl Shape {
    fn new(size: usize, box_rows: usize, box_cols: usize) -> Self {
        let units = (0..size * size)
            .map(|k| {
                let (r, c) = (k / size, k % size);
                [r, c, (r / box_rows) * (size / box_cols) + c / box_cols]
            })
            .collect();
        Shape { size, units }
    }
}

/// Depth-first search, the cell with fewest choices first: fills `grid` (in a random order when
/// `rng` is given) and counts solutions up to `limit`, keeping the first found.
struct Search<'a> {
    shape: &'a Shape,
    used: [Vec<u16>; 3],
    found: usize,
    first: Option<Vec<u8>>,
    limit: usize,
}

impl Search<'_> {
    fn run(&mut self, grid: &mut [u8], rng: &mut Option<&mut Rng>) {
        let full = ((1u16 << self.shape.size) - 1) << 1;
        let mut best: Option<(usize, u16)> = None;
        for (k, &v) in grid.iter().enumerate() {
            if v != 0 {
                continue;
            }
            let [r, c, b] = self.shape.units[k];
            let free = full & !(self.used[0][r] | self.used[1][c] | self.used[2][b]);
            if best.is_none_or(|(_, m)| free.count_ones() < m.count_ones()) {
                best = Some((k, free));
                if free.count_ones() <= 1 {
                    break;
                }
            }
        }
        let Some((k, free)) = best else {
            self.found += 1;
            if self.first.is_none() {
                self.first = Some(grid.to_vec());
            }
            return;
        };
        let mut digits: Vec<u8> = (1..=self.shape.size as u8)
            .filter(|&d| free >> d & 1 == 1)
            .collect();
        if let Some(rng) = rng {
            rng.shuffle(&mut digits);
        }
        let [r, c, b] = self.shape.units[k];
        for d in digits {
            self.set(r, c, b, d);
            grid[k] = d;
            self.run(grid, rng);
            grid[k] = 0;
            self.set(r, c, b, d);
            if self.found >= self.limit {
                return;
            }
        }
    }

    fn set(&mut self, r: usize, c: usize, b: usize, d: u8) {
        self.used[0][r] ^= 1 << d;
        self.used[1][c] ^= 1 << d;
        self.used[2][b] ^= 1 << d;
    }
}

/// Solutions of `grid` counted up to `limit`, and the first one (None also when givens clash).
fn search(
    shape: &Shape,
    grid: &[u8],
    limit: usize,
    mut rng: Option<&mut Rng>,
) -> (usize, Option<Vec<u8>>) {
    let n = shape.size;
    let mut s = Search {
        shape,
        used: [vec![0; n], vec![0; n], vec![0; n]],
        found: 0,
        first: None,
        limit,
    };
    for (k, &d) in grid.iter().enumerate() {
        if d != 0 {
            let [r, c, b] = shape.units[k];
            if (s.used[0][r] | s.used[1][c] | s.used[2][b]) >> d & 1 == 1 {
                return (0, None);
            }
            s.set(r, c, b, d);
        }
    }
    s.run(&mut grid.to_vec(), &mut rng);
    (s.found, s.first)
}

/// Solutions of a grid (0 empty) counted up to `limit`, and the first one.
pub fn count_solutions(
    size: usize,
    box_rows: usize,
    box_cols: usize,
    grid: &[u8],
    limit: usize,
) -> (usize, Option<Vec<u8>>) {
    search(&Shape::new(size, box_rows, box_cols), grid, limit, None)
}

/// A full random grid, then numbers taken away in a random order while exactly one solution
/// stays, down to `given` numbers (or as few as it can).
pub fn make_puzzle(
    rng: &mut Rng,
    size: usize,
    box_rows: usize,
    box_cols: usize,
    given: usize,
) -> Puzzle {
    let shape = Shape::new(size, box_rows, box_cols);
    let solution = search(&shape, &vec![0; size * size], 1, Some(rng))
        .1
        .unwrap();
    let mut givens = solution.clone();
    let mut order: Vec<usize> = (0..size * size).collect();
    rng.shuffle(&mut order);
    let mut left = size * size;
    for k in order {
        if left <= given {
            break;
        }
        givens[k] = 0;
        if search(&shape, &givens, 2, None).0 == 1 {
            left -= 1;
        } else {
            givens[k] = solution[k];
        }
    }
    Puzzle {
        size,
        box_rows,
        box_cols,
        givens,
        solution,
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: the cells clashing with another in their row, column or box, and
/// whether the grid is solved.
#[derive(Serialize)]
pub struct Check {
    pub conflicts: Vec<usize>,
    pub solved: bool,
}

pub fn check(size: usize, box_rows: usize, box_cols: usize, givens: &[u8], grid: &[u8]) -> Check {
    let shape = Shape::new(size, box_rows, box_cols);
    let clash = |k: usize| {
        grid[k] != 0
            && (0..grid.len()).any(|o| {
                o != k
                    && grid[o] == grid[k]
                    && (0..3).any(|u| shape.units[o][u] == shape.units[k][u])
            })
    };
    let conflicts: Vec<usize> = (0..grid.len()).filter(|&k| clash(k)).collect();
    let solved = conflicts.is_empty()
        && grid.iter().all(|&v| v != 0)
        && givens.iter().zip(grid).all(|(&g, &v)| g == 0 || g == v);
    Check { conflicts, solved }
}

// ---------------------------------------------------------------- levels

/// A level's (size, box rows, box columns, numbers given, par seconds), from 1: 6 × 6 for the
/// first ten, then 9 × 9 from 40 numbers down to 24.
fn level_row(level: u32) -> (usize, usize, usize, usize, u32) {
    let level = level.clamp(1, crate::LEVELS) as usize;
    if level <= 10 {
        let given = 20 - (level - 1) * 6 / 9;
        (6, 2, 3, given, 60 + (20 - given as u32) * 10)
    } else {
        let given = 40 - (level - 11) * 16 / 39;
        (9, 3, 3, given, 180 + (40 - given as u32) * 20)
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, br, bc, given, par) = level_row(level);
    let mut rng = Rng::for_level("sudoku", level);
    (make_puzzle(&mut rng, size, br, bc, given), par)
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, br, bc, given, par) = level_row(like);
    let mut rng = Rng::for_level("sudoku.daily", day);
    (make_puzzle(&mut rng, size, br, bc, given), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
