//! Rectangles (Shikaku): cut the board into rectangles, each holding exactly one number, the
//! number of cells it covers. Exactly one solution: boards are dealt until the solver finds
//! just one. Boards are at most 11 × 11 (a cell set fits in a u128).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

const TRY_STEPS: usize = 20_000; // solver steps for one deal

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub row: usize,
    pub col: usize,
    pub height: usize,
    pub width: usize,
}

impl Rect {
    fn cells(&self, cols: usize) -> impl Iterator<Item = usize> + '_ {
        (self.row..self.row + self.height)
            .flat_map(move |r| (self.col..self.col + self.width).map(move |c| r * cols + c))
    }

    fn mask(&self, cols: usize) -> u128 {
        self.cells(cols).fold(0, |m, k| m | 1 << k)
    }
}

pub struct Puzzle {
    pub size: usize,
    /// Row by row: 0 none, else a rectangle's size.
    pub numbers: Vec<u8>,
    /// The rectangles, top to bottom.
    pub solution: Vec<Rect>,
}

/// Every rectangle a number could be: its size, over the number's cell, on no other number.
fn options(n: usize, numbers: &[u8], k: usize) -> Vec<(Rect, u128)> {
    let area = numbers[k] as usize;
    let (r, c) = (k / n, k % n);
    let mut out = vec![];
    for height in (1..=area.min(n)).filter(|h| area % h == 0 && area / h <= n) {
        let width = area / height;
        for row in (r + 1).saturating_sub(height)..=r.min(n - height) {
            for col in (c + 1).saturating_sub(width)..=c.min(n - width) {
                let rect = Rect {
                    row,
                    col,
                    height,
                    width,
                };
                if rect.cells(n).all(|o| o == k || numbers[o] == 0) {
                    out.push((rect, rect.mask(n)));
                }
            }
        }
    }
    out
}

/// Depth-first search, the number with fewest rectangles left first, counting up to `limit`.
struct Solver {
    full: u128,
    options: Vec<Vec<(Rect, u128)>>,
    placed: Vec<Option<Rect>>,
    found: Vec<Vec<Rect>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver {
    fn go(&mut self, covered: u128) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let mut best: Option<(usize, usize)> = None;
        let mut reach = covered;
        for (i, opts) in self
            .options
            .iter()
            .enumerate()
            .filter(|(i, _)| self.placed[*i].is_none())
        {
            let fit = opts
                .iter()
                .filter(|(_, m)| m & covered == 0)
                .inspect(|(_, m)| reach |= m)
                .count();
            if best.is_none_or(|(_, b)| fit < b) {
                best = Some((i, fit));
            }
        }
        let Some((i, fit)) = best else {
            let mut rects: Vec<Rect> = self.placed.iter().flatten().copied().collect();
            rects.sort_by_key(|r| (r.row, r.col));
            self.found.push(rects);
            return;
        };
        if fit == 0 || reach != self.full {
            return;
        }
        for j in 0..self.options[i].len() {
            let (rect, m) = self.options[i][j];
            if m & covered != 0 {
                continue;
            }
            self.placed[i] = Some(rect);
            self.go(covered | m);
            self.placed[i] = None;
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Solutions up to `limit`, and whether the search finished within `budget` steps.
pub fn solve(n: usize, numbers: &[u8], limit: usize, budget: usize) -> (Vec<Vec<Rect>>, bool) {
    let clues: Vec<usize> = (0..n * n).filter(|&k| numbers[k] != 0).collect();
    let mut s = Solver {
        full: if n * n == 128 {
            u128::MAX
        } else {
            (1 << (n * n)) - 1
        },
        options: clues.iter().map(|&k| options(n, numbers, k)).collect(),
        placed: vec![None; clues.len()],
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    if clues.iter().map(|&k| numbers[k] as usize).sum::<usize>() == n * n {
        s.go(0);
    }
    let done = s.steps <= budget;
    (s.found, done)
}

/// A random cut: from each first open cell, a rectangle of open cells of 2 to `most` cells
/// (one when nothing else fits), its number on a random cell of it.
fn deal(rng: &mut Rng, n: usize, most: usize) -> (Vec<u8>, Vec<Rect>) {
    let mut taken = vec![false; n * n];
    let mut rects = vec![];
    let mut numbers = vec![0u8; n * n];
    while let Some(k) = (0..n * n).find(|&k| !taken[k]) {
        let (row, col) = (k / n, k % n);
        let mut shapes = vec![];
        for height in 1..=n - row {
            for width in 1..=n - col {
                let rect = Rect {
                    row,
                    col,
                    height,
                    width,
                };
                if height * width <= most && rect.cells(n).all(|o| !taken[o]) {
                    shapes.push(rect);
                }
            }
        }
        // A size cap drawn first, so small and big rectangles come about as often.
        let cap = 2 + rng.below(most - 1);
        let fit: Vec<Rect> = shapes
            .iter()
            .copied()
            .filter(|r| (2..=cap).contains(&(r.height * r.width)))
            .collect();
        let pick = if fit.is_empty() { shapes } else { fit };
        let rect = pick[rng.below(pick.len())];
        let cells: Vec<usize> = rect.cells(n).collect();
        cells.iter().for_each(|&o| taken[o] = true);
        numbers[cells[rng.below(cells.len())]] = cells.len() as u8;
        rects.push(rect);
    }
    rects.sort_by_key(|r| (r.row, r.col));
    (numbers, rects)
}

/// A board with one solution, rectangles of up to `most` cells.
pub fn make_puzzle(rng: &mut Rng, n: usize, most: usize) -> Puzzle {
    loop {
        let (numbers, solution) = deal(rng, n, most);
        let (found, done) = solve(n, &numbers, 2, TRY_STEPS);
        if done && found.len() == 1 {
            return Puzzle {
                size: n,
                numbers,
                solution,
            };
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: rectangles (by index) not holding exactly one number equal to their
/// size, those overlapping another, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub wrong: Vec<usize>,
    pub overlaps: Vec<usize>,
    pub solved: bool,
}

/// Every rectangle must lie on the board.
pub fn check(n: usize, numbers: &[u8], rects: &[Rect]) -> Check {
    let masks: Vec<u128> = rects.iter().map(|r| r.mask(n)).collect();
    let wrong: Vec<usize> = (0..rects.len())
        .filter(|&i| {
            let held: Vec<u8> = rects[i]
                .cells(n)
                .map(|k| numbers[k])
                .filter(|&v| v != 0)
                .collect();
            held.len() != 1 || held[0] as usize != rects[i].height * rects[i].width
        })
        .collect();
    let overlaps: Vec<usize> = (0..rects.len())
        .filter(|&i| (0..rects.len()).any(|j| j != i && masks[i] & masks[j] != 0))
        .collect();
    let area: usize = rects.iter().map(|r| r.height * r.width).sum();
    let solved = wrong.is_empty() && overlaps.is_empty() && area == n * n;
    Check {
        wrong,
        overlaps,
        solved,
    }
}

/// Whether `rect` lies on an n × n board.
pub fn on_board(n: usize, r: &Rect) -> bool {
    r.row < n
        && r.col < n
        && (1..=n - r.row).contains(&r.height)
        && (1..=n - r.col).contains(&r.width)
}

// ---------------------------------------------------------------- levels

/// A level's (size, biggest rectangle, par seconds), from 1: 5 × 5 to 10 × 10.
fn level_row(level: u32) -> (usize, usize, u32) {
    let level = level.clamp(1, crate::LEVELS) as usize;
    let size = 5 + (level - 1) * 6 / 50;
    (size, 4 + size, (size * size) as u32 * 2)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, most, par) = level_row(level);
    let mut rng = Rng::for_level("rectangles", level);
    (make_puzzle(&mut rng, size, most), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, most, par) = level_row(like);
    let mut rng = Rng::for_level("rectangles.daily", day);
    (make_puzzle(&mut rng, size, most), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
