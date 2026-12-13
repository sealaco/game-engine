//! Futoshiki: fill the grid so every row and column holds 1 to n once, keeping every < and >
//! sign between neighbours. Exactly one solution: all signs first, numbers given where needed,
//! then signs taken away while one solution stays.

use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 100; // solver steps for one search while making a level
const MAKE_STEPS: usize = 1_500; // solver steps for taking signs away, so making stays quick

pub struct Puzzle {
    pub size: usize,
    /// Row by row: 0 empty, else the number shown.
    pub givens: Vec<u8>,
    /// Row by row, the sign to the cell's right: 0 none, 1 this cell is smaller, 2 larger.
    pub right: Vec<u8>,
    /// Row by row, the sign to the cell below: 0 none, 1 this cell is smaller, 2 larger.
    pub down: Vec<u8>,
    pub solution: Vec<u8>,
}

/// A random Latin square: each row and column holds 1 to n once.
pub fn latin_square(rng: &mut Rng, n: usize) -> Vec<u8> {
    fn go(k: usize, n: usize, grid: &mut [u8], rng: &mut Rng) -> bool {
        if k == n * n {
            return true;
        }
        let (r, c) = (k / n, k % n);
        let mut digits: Vec<u8> = (1..=n as u8).collect();
        rng.shuffle(&mut digits);
        for d in digits {
            let clash =
                (0..c).any(|o| grid[r * n + o] == d) || (0..r).any(|o| grid[o * n + c] == d);
            if !clash {
                grid[k] = d;
                if go(k + 1, n, grid, rng) {
                    return true;
                }
            }
        }
        grid[k] = 0;
        false
    }
    let mut grid = vec![0; n * n];
    go(0, n, &mut grid, rng);
    grid
}

/// Each cell's signs as (other cell, this one is smaller).
fn relations(n: usize, right: &[u8], down: &[u8]) -> Vec<Vec<(usize, bool)>> {
    let mut rel = vec![vec![]; n * n];
    for k in 0..n * n {
        for (o, sign) in [(k + 1, right[k]), (k + n, down[k])] {
            let on_board = if o == k + 1 { k % n + 1 < n } else { o < n * n };
            if on_board && sign != 0 {
                rel[k].push((o, sign == 1));
                rel[o].push((k, sign == 2));
            }
        }
    }
    rel
}

/// Each cell's numbers still possible (bit d for d), narrowed by every rule until nothing
/// changes: a settled number leaves its row and column, a number with one place left in a
/// line takes it, and each sign bounds both its cells. False when a cell runs out.
pub(crate) fn narrow(
    n: usize,
    lines: &[Vec<usize>],
    rel: &[Vec<(usize, bool)>],
    dom: &mut [u32],
) -> bool {
    let mut changed = true;
    while changed {
        changed = false;
        let mut cut = |dom: &mut [u32], k: usize, keep: u32| {
            if dom[k] & keep != dom[k] {
                dom[k] &= keep;
                changed = true;
            }
        };
        for line in lines {
            for &k in line {
                if dom[k].count_ones() == 1 {
                    line.iter()
                        .filter(|&&o| o != k)
                        .for_each(|&o| cut(dom, o, !dom[k]));
                }
            }
            for d in 1..=n {
                let mut at = line.iter().filter(|&&k| dom[k] >> d & 1 == 1);
                if let (Some(&k), None) = (at.next(), at.next()) {
                    cut(dom, k, 1 << d);
                }
            }
        }
        for (k, rel) in rel.iter().enumerate() {
            for &(o, smaller) in rel {
                let b = dom[o];
                let keep = match (b, smaller) {
                    (0, _) => 0,
                    (_, true) => (1 << (31 - b.leading_zeros())) - 1,
                    (_, false) => !((2 << b.trailing_zeros()) - 1),
                };
                cut(dom, k, keep);
            }
        }
        if dom.contains(&0) {
            return false;
        }
    }
    true
}

/// Depth-first search on the narrowed cells, the one with fewest numbers left first, counting
/// solutions up to `limit`.
struct Solver<'a> {
    n: usize,
    lines: Vec<Vec<usize>>,
    rel: &'a [Vec<(usize, bool)>],
    found: Vec<Vec<u8>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    fn go(&mut self, mut dom: Vec<u32>) {
        self.steps += 1;
        if self.steps > self.budget || !narrow(self.n, &self.lines, self.rel, &mut dom) {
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

/// Solutions up to `limit`, and whether the search finished within `budget` steps.
pub fn solve(
    n: usize,
    givens: &[u8],
    right: &[u8],
    down: &[u8],
    limit: usize,
    budget: usize,
) -> (Vec<Vec<u8>>, bool) {
    let (found, steps) = search(n, givens, right, down, limit, budget);
    (found, steps <= budget)
}

/// Solutions up to `limit`, and the steps taken (over `budget` when it ran out).
fn search(
    n: usize,
    givens: &[u8],
    right: &[u8],
    down: &[u8],
    limit: usize,
    budget: usize,
) -> (Vec<Vec<u8>>, usize) {
    let rel = relations(n, right, down);
    let full = ((1u32 << n) - 1) << 1;
    let dom = givens
        .iter()
        .map(|&d| if d == 0 { full } else { 1 << d })
        .collect();
    let lines = (0..n)
        .map(|r| (0..n).map(|c| r * n + c).collect())
        .chain((0..n).map(|c| (0..n).map(|r| r * n + c).collect()))
        .collect();
    let mut s = Solver {
        n,
        lines,
        rel: &rel,
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    s.go(dom);
    (s.found, s.steps)
}

/// A random square with every sign, numbers given until one solution is left, then signs taken
/// away in a random order while it stays so, down to `keep` of them (or as few as it can). A
/// sign can go when no solution breaks it: none is found with it turned round.
pub fn make_puzzle(rng: &mut Rng, n: usize, keep: f64) -> Puzzle {
    let solution = latin_square(rng, n);
    let sign = |a: usize, b: usize| if solution[a] < solution[b] { 1 } else { 2 };
    let right: Vec<u8> = (0..n * n)
        .map(|k| if k % n + 1 < n { sign(k, k + 1) } else { 0 })
        .collect();
    let down: Vec<u8> = (0..n * n)
        .map(|k| if k + n < n * n { sign(k, k + n) } else { 0 })
        .collect();
    let mut p = Puzzle {
        size: n,
        givens: vec![0; n * n],
        right,
        down,
        solution,
    };
    let unique = |p: &Puzzle| {
        let (found, done) = solve(n, &p.givens, &p.right, &p.down, 2, TRY_STEPS);
        (done && found.len() == 1, found)
    };
    loop {
        let (one, found) = unique(&p);
        if one {
            break;
        }
        let differ = (found.len() == 2).then(|| (0..n * n).find(|&k| found[0][k] != found[1][k]));
        let mut open: Vec<usize> = (0..n * n).filter(|&k| p.givens[k] == 0).collect();
        rng.shuffle(&mut open);
        let k = differ.flatten().unwrap_or(open[0]);
        p.givens[k] = p.solution[k];
    }
    let mut signs: Vec<(bool, usize)> = (0..n * n)
        .flat_map(|k| [(false, k), (true, k)])
        .filter(|&(d, k)| if d { p.down[k] != 0 } else { p.right[k] != 0 })
        .collect();
    let target = (signs.len() as f64 * keep) as usize;
    let (mut left, mut spent) = (signs.len(), 0);
    rng.shuffle(&mut signs);
    for (is_down, k) in signs {
        if left <= target || spent > MAKE_STEPS {
            break;
        }
        let line = if is_down { &mut p.down } else { &mut p.right };
        line[k] = 3 - line[k];
        let (found, steps) = search(n, &p.givens, &p.right, &p.down, 1, TRY_STEPS);
        spent += steps;
        let line = if is_down { &mut p.down } else { &mut p.right };
        if steps <= TRY_STEPS && found.is_empty() {
            line[k] = 0;
            left -= 1;
        } else {
            line[k] = 3 - line[k];
        }
    }
    p
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: cells repeating a number in their row or column, cells on a sign
/// they break, and whether the grid is solved.
#[derive(Serialize)]
pub struct Check {
    pub conflicts: Vec<usize>,
    pub broken: Vec<usize>,
    pub solved: bool,
}

pub fn check(n: usize, givens: &[u8], right: &[u8], down: &[u8], grid: &[u8]) -> Check {
    let same_line = |a: usize, b: usize| a / n == b / n || a % n == b % n;
    let conflicts: Vec<usize> = (0..n * n)
        .filter(|&k| {
            grid[k] != 0 && (0..n * n).any(|o| o != k && grid[o] == grid[k] && same_line(o, k))
        })
        .collect();
    let mut bad = vec![false; n * n];
    for (k, rel) in relations(n, right, down).iter().enumerate() {
        for &(o, smaller) in rel {
            if grid[k] != 0 && grid[o] != 0 && (grid[k] < grid[o]) != smaller {
                bad[k] = true;
            }
        }
    }
    let broken: Vec<usize> = (0..n * n).filter(|&k| bad[k]).collect();
    let solved = conflicts.is_empty()
        && broken.is_empty()
        && grid.iter().all(|&v| v != 0)
        && givens.iter().zip(grid).all(|(&g, &v)| g == 0 || g == v);
    Check {
        conflicts,
        broken,
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, share of signs kept, par seconds), from 1: 4 × 4 to 7 × 7, each size from
/// many signs down to as few as can be.
fn level_row(level: u32) -> (usize, f64, u32) {
    let (size, t, par) = crate::ramp(
        level,
        &[(8, 4, 60), (20, 5, 120), (35, 6, 210), (50, 7, 330)],
    );
    (size, 0.5 * (1.0 - t), par + (t * par as f64 * 0.5) as u32)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(level);
    let mut rng = Rng::for_level("futoshiki", level);
    (make_puzzle(&mut rng, size, keep), par)
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(like);
    let mut rng = Rng::for_level("futoshiki.daily", day);
    (make_puzzle(&mut rng, size, keep), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
