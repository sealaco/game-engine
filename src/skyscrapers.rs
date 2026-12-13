//! Skyscrapers: fill the grid with towers 1 to n, each once per row and column; a clue on the
//! edge says how many towers are seen from there (a taller one hides those behind it). Exactly
//! one solution: all clues first, numbers given where needed, then clues taken away.

use crate::futoshiki::latin_square;
use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 30; // solver steps to rule out another solution while making a level
const DEAL_STEPS: usize = 100; // solver steps to check a square with every clue
const MAKE_STEPS: usize = 1_500; // solver steps for taking clues away, so making stays quick

pub struct Puzzle {
    pub size: usize,
    /// Each column's clue seen from the top, and from the bottom: 0 none.
    pub top: Vec<u8>,
    pub bottom: Vec<u8>,
    /// Each row's clue seen from the left, and from the right: 0 none.
    pub left: Vec<u8>,
    pub right: Vec<u8>,
    /// Row by row: 0 empty, else the number shown.
    pub givens: Vec<u8>,
    pub solution: Vec<u8>,
}

/// Towers seen looking along `line`.
fn seen(line: impl Iterator<Item = u8>) -> u8 {
    let mut top = 0;
    line.filter(|&v| {
        let new = v > top;
        top = top.max(v);
        new
    })
    .count() as u8
}

/// The rows (left to right) then the columns (top to bottom), each with its two clues.
fn lines(p: &Puzzle) -> Vec<(Vec<usize>, u8, u8)> {
    let n = p.size;
    let rows = (0..n).map(|r| ((0..n).map(|c| r * n + c).collect(), p.left[r], p.right[r]));
    let cols = (0..n).map(|c| ((0..n).map(|r| r * n + c).collect(), p.top[c], p.bottom[c]));
    rows.chain(cols).collect()
}

/// Every order of 1 to n, with the towers seen from its start and from its end.
fn orders(n: usize) -> Vec<(Vec<u8>, u8, u8)> {
    let mut all: Vec<Vec<u8>> = vec![vec![]];
    for d in 1..=n as u8 {
        let put = |o: &Vec<u8>, at: usize| [&o[..at], &[d], &o[at..]].concat();
        all = all
            .iter()
            .flat_map(|o| (0..=o.len()).map(move |at| put(o, at)))
            .collect();
    }
    let see = |o: Vec<u8>| (seen(o.iter().copied()), seen(o.iter().rev().copied()), o);
    all.into_iter()
        .map(see)
        .map(|(a, b, o)| (o, a, b))
        .collect()
}

/// Depth-first search on each cell's possible towers (bit d for d), narrowed by the square's
/// rules and by the orders each clued line can still take, counting solutions up to `limit`.
struct Solver<'a> {
    n: usize,
    plain: Vec<Vec<usize>>,
    none: Vec<Vec<(usize, bool)>>,
    /// Each clued line: its cells and the orders its clues allow.
    clued: Vec<(&'a [usize], Vec<&'a [u8]>)>,
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    fn narrow(&self, dom: &mut [u32]) -> bool {
        loop {
            if !crate::futoshiki::narrow(self.n, &self.plain, &self.none, dom) {
                return false;
            }
            let mut changed = false;
            for (cells, orders) in &self.clued {
                let mut can = vec![0u32; self.n];
                for o in orders {
                    if cells
                        .iter()
                        .zip(o.iter())
                        .all(|(&k, &d)| dom[k] >> d & 1 == 1)
                    {
                        o.iter().enumerate().for_each(|(i, &d)| can[i] |= 1 << d);
                    }
                }
                for (i, &k) in cells.iter().enumerate() {
                    if dom[k] & can[i] != dom[k] {
                        dom[k] &= can[i];
                        changed = true;
                    }
                }
            }
            if dom.contains(&0) {
                return false;
            }
            if !changed {
                return true;
            }
        }
    }

    fn go(&mut self, mut dom: Vec<u32>) {
        self.steps += 1;
        if self.steps > self.budget || !self.narrow(&mut dom) {
            return;
        }
        let open = (0..dom.len()).filter(|&k| dom[k].count_ones() > 1);
        let Some(k) = open.min_by_key(|&k| dom[k].count_ones()) else {
            self.found
                .push(dom.iter().map(|m| m.trailing_zeros() as u8).collect());
            return;
        };
        for d in (1..=self.n).filter(|&d| dom[k] >> d & 1 == 1) {
            let mut next = dom.clone();
            next[k] = 1 << d;
            self.go(next);
            if self.found.len() >= self.limit || self.steps > self.budget {
                return;
            }
        }
    }
}

/// Solutions from a start up to `limit`, and the steps taken (over `budget` when it ran out).
fn search(
    p: &Puzzle,
    all: &[(Vec<u8>, u8, u8)],
    start: Vec<u32>,
    limit: usize,
    budget: usize,
) -> (Vec<Vec<u8>>, usize) {
    let n = p.size;
    let lines = lines(p);
    let clued = lines
        .iter()
        .filter(|(_, a, b)| *a != 0 || *b != 0)
        .map(|(cells, a, b)| {
            let fits = |(_, x, y): &&(Vec<u8>, u8, u8)| (*a == 0 || x == a) && (*b == 0 || y == b);
            (
                cells.as_slice(),
                all.iter()
                    .filter(fits)
                    .map(|(o, _, _)| o.as_slice())
                    .collect(),
            )
        })
        .collect();
    let mut s = Solver {
        n,
        plain: lines.iter().map(|(cells, _, _)| cells.clone()).collect(),
        none: vec![vec![]; n * n],
        clued,
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    s.go(start);
    (s.found, s.steps)
}

/// Each cell's possible towers from the givens alone.
fn start(p: &Puzzle) -> Vec<u32> {
    let full = ((1u32 << p.size) - 1) << 1;
    p.givens
        .iter()
        .map(|&d| if d == 0 { full } else { 1 << d })
        .collect()
}

/// Solutions up to `limit`, and whether the search finished within `budget` steps.
pub fn solve(p: &Puzzle, limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let (found, steps) = search(p, &orders(p.size), start(p), limit, budget);
    (found, steps <= budget)
}

/// A random square with every clue, numbers given until one solution is left, then clues taken
/// away in a random order while it stays so, down to `keep` of them (or as few as it can).
/// Another solution would break the clue taken away, so it would differ from this one on that
/// line: a clue can go when no cell there can take another tower.
pub fn make_puzzle(rng: &mut Rng, n: usize, keep: f64) -> Puzzle {
    let all = orders(n);
    let solution = latin_square(rng, n);
    let line = |i: usize, across: bool| -> Vec<u8> {
        (0..n)
            .map(|j| solution[if across { i * n + j } else { j * n + i }])
            .collect()
    };
    let mut p = Puzzle {
        size: n,
        top: (0..n).map(|c| seen(line(c, false).into_iter())).collect(),
        bottom: (0..n)
            .map(|c| seen(line(c, false).into_iter().rev()))
            .collect(),
        left: (0..n).map(|r| seen(line(r, true).into_iter())).collect(),
        right: (0..n)
            .map(|r| seen(line(r, true).into_iter().rev()))
            .collect(),
        givens: vec![0; n * n],
        solution,
    };
    loop {
        let (found, steps) = search(&p, &all, start(&p), 2, DEAL_STEPS);
        if steps <= DEAL_STEPS && found.len() == 1 {
            break;
        }
        let differ = (found.len() == 2).then(|| (0..n * n).find(|&k| found[0][k] != found[1][k]));
        let mut open: Vec<usize> = (0..n * n).filter(|&k| p.givens[k] == 0).collect();
        rng.shuffle(&mut open);
        let k = differ.flatten().unwrap_or(open[0]);
        p.givens[k] = p.solution[k];
    }
    let mut clues: Vec<(usize, usize)> = (0..4)
        .flat_map(|side| (0..n).map(move |i| (side, i)))
        .collect();
    let target = (clues.len() as f64 * keep) as usize;
    let (mut left, mut spent) = (clues.len(), 0);
    rng.shuffle(&mut clues);
    for (side, i) in clues {
        if left <= target || spent > MAKE_STEPS {
            break;
        }
        let was = std::mem::take(&mut edge(&mut p, side)[i]);
        let cells: Vec<usize> = (0..n)
            .map(|j| if side < 2 { j * n + i } else { i * n + j })
            .collect();
        let other = |k: usize| {
            let mut dom = start(&p);
            dom[k] &= !(1 << p.solution[k]);
            let (found, steps) = search(&p, &all, dom, 1, TRY_STEPS);
            spent += steps;
            steps > TRY_STEPS || !found.is_empty()
        };
        if cells.into_iter().any(other) {
            edge(&mut p, side)[i] = was;
        } else {
            left -= 1;
        }
    }
    p
}

/// One side's clues: top, bottom, left, right.
fn edge(p: &mut Puzzle, side: usize) -> &mut Vec<u8> {
    match side {
        0 => &mut p.top,
        1 => &mut p.bottom,
        2 => &mut p.left,
        _ => &mut p.right,
    }
}

// ---------------------------------------------------------------- the rules

/// A clue a full line misses: its side (top, bottom, left, right) and column or row.
#[derive(Debug, PartialEq, Serialize)]
pub struct WrongClue {
    pub side: &'static str,
    pub index: usize,
}

/// What the screen shows: cells repeating a number in their row or column, clues their full
/// line misses, and whether the grid is solved.
#[derive(Serialize)]
pub struct Check {
    pub conflicts: Vec<usize>,
    pub wrong_clues: Vec<WrongClue>,
    pub solved: bool,
}

pub fn check(p: &Puzzle, grid: &[u8]) -> Check {
    let n = p.size;
    let same_line = |a: usize, b: usize| a / n == b / n || a % n == b % n;
    let conflicts: Vec<usize> = (0..n * n)
        .filter(|&k| {
            grid[k] != 0 && (0..n * n).any(|o| o != k && grid[o] == grid[k] && same_line(o, k))
        })
        .collect();
    let mut wrong_clues = vec![];
    for i in 0..n {
        let row: Vec<u8> = grid[i * n..i * n + n].to_vec();
        let col: Vec<u8> = (0..n).map(|r| grid[r * n + i]).collect();
        let sides = [
            ("top", &col, false, p.top[i]),
            ("bottom", &col, true, p.bottom[i]),
            ("left", &row, false, p.left[i]),
            ("right", &row, true, p.right[i]),
        ];
        for (side, line, back, clue) in sides {
            let full = line.iter().all(|&v| v != 0);
            let count = if back {
                seen(line.iter().rev().copied())
            } else {
                seen(line.iter().copied())
            };
            if full && clue != 0 && count != clue {
                wrong_clues.push(WrongClue { side, index: i });
            }
        }
    }
    let solved = conflicts.is_empty()
        && wrong_clues.is_empty()
        && grid.iter().all(|&v| v != 0)
        && p.givens.iter().zip(grid).all(|(&g, &v)| g == 0 || g == v);
    Check {
        conflicts,
        wrong_clues,
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, share of clues kept, par seconds), from 1: 4 × 4 to 6 × 6, each size from
/// every clue down to as few as can be.
fn level_row(level: u32) -> (usize, f64, u32) {
    let (size, t, par) = crate::ramp(level, &[(10, 4, 60), (28, 5, 150), (50, 6, 270)]);
    (size, 0.9 * (1.0 - t), par + (t * par as f64 * 0.5) as u32)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(level);
    let mut rng = Rng::for_level("skyscrapers", level);
    (make_puzzle(&mut rng, size, keep), par)
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(like);
    let mut rng = Rng::for_level("skyscrapers.daily", day);
    (make_puzzle(&mut rng, size, keep), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
