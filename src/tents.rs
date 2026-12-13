//! Tents: put one tent beside each tree (up, down, left or right), tents never touching each
//! other, not even corner to corner, with as many tents in each row and column as its number.
//! Exactly one solution: boards are dealt until the solver finds just one.

use crate::hitori::neighbours;
use crate::rng::Rng;
use serde::Serialize;

const TRY_STEPS: usize = 20_000; // solver steps for one deal
const TREES: f64 = 0.2; // trees per cell

pub struct Puzzle {
    pub size: usize,
    /// The tree cells, in order.
    pub trees: Vec<usize>,
    /// Tents in each row, and in each column.
    pub row_counts: Vec<u8>,
    pub col_counts: Vec<u8>,
    /// The tent cells, in order.
    pub solution: Vec<usize>,
}

/// The cells around `k`, corners too.
fn around(n: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = ((k / n) as isize, (k % n) as isize);
    (-1..=1)
        .flat_map(move |dr| (-1..=1).map(move |dc| (r + dr, c + dc)))
        .filter(move |&(y, x)| {
            (y, x) != (r, c) && y >= 0 && x >= 0 && y < n as isize && x < n as isize
        })
        .map(move |(y, x)| y as usize * n + x as usize)
}

/// Whether every tree can have its own tent beside it (a matching, by augmenting paths).
fn paired(n: usize, trees: &[usize], tent: &[bool]) -> bool {
    fn grab(
        t: usize,
        n: usize,
        trees: &[usize],
        tent: &[bool],
        owner: &mut [usize],
        seen: &mut [bool],
    ) -> bool {
        for o in neighbours(n, trees[t]).filter(|&o| tent[o]) {
            if !seen[o] {
                seen[o] = true;
                if owner[o] == usize::MAX || grab(owner[o], n, trees, tent, owner, seen) {
                    owner[o] = t;
                    return true;
                }
            }
        }
        false
    }
    let mut owner = vec![usize::MAX; n * n];
    (0..trees.len()).all(|t| grab(t, n, trees, tent, &mut owner, &mut vec![false; n * n]))
}

/// Decides the cells beside trees one by one, row by row, keeping the counts reachable,
/// counting solutions up to `limit`.
struct Solver<'a> {
    n: usize,
    p: &'a Puzzle,
    tree: Vec<bool>,
    spots: Vec<usize>,
    /// 0 open, 1 tent, 2 none.
    state: Vec<u8>,
    have: [Vec<u8>; 2],
    open: [Vec<u8>; 2],
    found: Vec<Vec<usize>>,
    limit: usize,
    steps: usize,
    budget: usize,
}

impl Solver<'_> {
    fn go(&mut self, i: usize) {
        self.steps += 1;
        if self.steps > self.budget {
            return;
        }
        let n = self.n;
        if i == self.spots.len() {
            let tent: Vec<bool> = self.state.iter().map(|&s| s == 1).collect();
            if paired(n, &self.p.trees, &tent) {
                self.found.push((0..n * n).filter(|&k| tent[k]).collect());
            }
            return;
        }
        let k = self.spots[i];
        let lines = [k / n, k % n];
        let need = [self.p.row_counts[k / n], self.p.col_counts[k % n]];
        (0..2).for_each(|a| self.open[a][lines[a]] -= 1);
        for v in [1, 2] {
            let fits = if v == 1 {
                (0..2).all(|a| self.have[a][lines[a]] < need[a])
                    && around(n, k).all(|o| self.state[o] != 1)
            } else {
                (0..2).all(|a| self.have[a][lines[a]] + self.open[a][lines[a]] >= need[a])
            };
            if !fits {
                continue;
            }
            self.state[k] = v;
            if v == 1 {
                (0..2).for_each(|a| self.have[a][lines[a]] += 1);
            }
            if v == 1 || self.trees_ok(k) {
                self.go(i + 1);
            }
            if v == 1 {
                (0..2).for_each(|a| self.have[a][lines[a]] -= 1);
            }
            self.state[k] = 0;
            if self.found.len() >= self.limit || self.steps > self.budget {
                break;
            }
        }
        (0..2).for_each(|a| self.open[a][lines[a]] += 1);
    }

    /// Whether each tree beside `k` still has a tent or an open cell beside it.
    fn trees_ok(&self, k: usize) -> bool {
        let n = self.n;
        neighbours(n, k).filter(|&t| self.tree[t]).all(|t| {
            neighbours(n, t).any(|o| self.state[o] == 1 || (self.state[o] == 0 && !self.tree[o]))
        })
    }
}

/// Solutions (tent cells) up to `limit`, and whether the search finished within `budget` steps.
pub fn solve(p: &Puzzle, limit: usize, budget: usize) -> (Vec<Vec<usize>>, bool) {
    let n = p.size;
    let mut tree = vec![false; n * n];
    p.trees.iter().for_each(|&k| tree[k] = true);
    let spots: Vec<usize> = (0..n * n)
        .filter(|&k| !tree[k] && neighbours(n, k).any(|o| tree[o]))
        .collect();
    let mut open = [vec![0u8; n], vec![0u8; n]];
    for &k in &spots {
        open[0][k / n] += 1;
        open[1][k % n] += 1;
    }
    let mut s = Solver {
        n,
        p,
        tree,
        spots,
        state: vec![0; n * n],
        have: [vec![0; n], vec![0; n]],
        open,
        found: vec![],
        limit,
        steps: 0,
        budget,
    };
    let counts: usize = p
        .row_counts
        .iter()
        .chain(&p.col_counts)
        .map(|&v| v as usize)
        .sum();
    if counts == p.trees.len() * 2 {
        s.go(0);
    }
    let done = s.steps <= budget;
    (s.found, done)
}

/// Tents on random cells apart from each other, each with a tree on a free cell beside it; the
/// deal is kept once it has one solution.
pub fn make_puzzle(rng: &mut Rng, n: usize) -> Puzzle {
    let want = (TREES * (n * n) as f64) as usize;
    loop {
        let mut tent = vec![false; n * n];
        let mut tree = vec![false; n * n];
        let mut cells: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut cells);
        let mut count = 0;
        for k in cells {
            if count == want {
                break;
            }
            if tree[k] || around(n, k).any(|o| tent[o]) {
                continue;
            }
            let spots: Vec<usize> = neighbours(n, k).filter(|&o| !tree[o] && !tent[o]).collect();
            if spots.is_empty() {
                continue;
            }
            tent[k] = true;
            tree[spots[rng.below(spots.len())]] = true;
            count += 1;
        }
        let line = |k: &dyn Fn(usize) -> usize| {
            (0..n)
                .map(|i| (0..n * n).filter(|&o| tent[o] && k(o) == i).count() as u8)
                .collect()
        };
        let p = Puzzle {
            size: n,
            trees: (0..n * n).filter(|&k| tree[k]).collect(),
            row_counts: line(&|o| o / n),
            col_counts: line(&|o| o % n),
            solution: (0..n * n).filter(|&k| tent[k]).collect(),
        };
        let (found, done) = solve(&p, 2, TRY_STEPS);
        if done && found.len() == 1 {
            return p;
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: tents touching another, tents with no tree beside them, rows and
/// columns with too many tents, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub touching: Vec<usize>,
    pub lonely: Vec<usize>,
    pub rows_over: Vec<usize>,
    pub cols_over: Vec<usize>,
    pub solved: bool,
}

/// `trees` and `tents` hold cells of the board.
pub fn check(p: &Puzzle, tents: &[usize]) -> Check {
    let n = p.size;
    let mut tent = vec![false; n * n];
    tents.iter().for_each(|&k| tent[k] = true);
    let mut tree = vec![false; n * n];
    p.trees.iter().for_each(|&k| tree[k] = true);
    let mine: Vec<usize> = (0..n * n).filter(|&k| tent[k]).collect();
    let touching = mine
        .iter()
        .copied()
        .filter(|&k| around(n, k).any(|o| tent[o]))
        .collect();
    let lonely = mine
        .iter()
        .copied()
        .filter(|&k| tree[k] || !neighbours(n, k).any(|o| tree[o]))
        .collect();
    let count = |line: &dyn Fn(usize) -> usize, i: usize| {
        mine.iter().filter(|&&k| line(k) == i).count() as u8
    };
    let rows_over = (0..n)
        .filter(|&r| count(&|k| k / n, r) > p.row_counts[r])
        .collect();
    let cols_over = (0..n)
        .filter(|&c| count(&|k| k % n, c) > p.col_counts[c])
        .collect();
    let mut c = Check {
        touching,
        lonely,
        rows_over,
        cols_over,
        solved: false,
    };
    c.solved = c.touching.is_empty()
        && c.lonely.is_empty()
        && (0..n).all(|i| {
            count(&|k| k / n, i) == p.row_counts[i] && count(&|k| k % n, i) == p.col_counts[i]
        })
        && mine.len() == p.trees.len()
        && paired(n, &p.trees, &tent);
    c
}

// ---------------------------------------------------------------- levels

/// A level's (size, par seconds), from 1: 6 × 6 to 10 × 10.
fn level_row(level: u32) -> (usize, u32) {
    let size = 6 + (level.clamp(1, crate::LEVELS) as usize - 1) / 10;
    (size, [60, 100, 150, 210, 280][size - 6])
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(level);
    let mut rng = Rng::for_level("tents", level);
    (make_puzzle(&mut rng, size), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, par) = level_row(like);
    let mut rng = Rng::for_level("tents.daily", day);
    (make_puzzle(&mut rng, size), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
