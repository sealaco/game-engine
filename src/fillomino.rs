//! Fillomino: fill every cell with a number so that each region of equal numbers side by side holds as many
//! cells as the number says (a 3 sits in a region of three 3s, never in a bigger one), which also means two
//! regions of one size never touch side by side. Some numbers are given. Exactly one solution: a board is cut
//! into regions, some numbers are shown, and numbers are added until the solver finds no other filling.

use crate::rng::Rng;
use serde::Serialize;

/// The biggest number: a region of more cells than this is not part of a puzzle (a phone's number pad stops at 9),
/// and the solver looks no further for another filling.
pub const TOP: usize = 9;

pub struct Puzzle {
    pub size: usize,
    /// Row by row: the number given, or 0.
    pub givens: Vec<u8>,
    /// Row by row: the number in every cell.
    pub solution: Vec<u8>,
}

/// The cells beside `k` (up, down, left, right) on an n × n board.
fn neighbours(n: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / n, k % n);
    [
        (r > 0).then(|| k.wrapping_sub(n)),
        (c > 0).then(|| k.wrapping_sub(1)),
        (c + 1 < n).then_some(k + 1),
        (r + 1 < n).then_some(k + n),
    ]
    .into_iter()
    .flatten()
}

#[derive(Clone)]
struct State {
    /// 0 while open.
    val: Vec<u8>,
    /// The numbers an open cell may still take, a bit each (bit `v` for the number `v`).
    cand: Vec<u16>,
}

/// Depth-first search with the rules pushed through after each guess, counting fillings up to `limit`.
struct Solver {
    n: usize,
    found: Vec<Vec<u8>>,
    limit: usize,
    nodes: usize,
    budget: usize,
}

impl Solver {
    fn put(st: &mut State, k: usize, v: u8) {
        st.val[k] = v;
        st.cand[k] = 1 << v;
    }

    /// Everything the rules give, until nothing more follows. False on a clash.
    fn propagate(&self, st: &mut State) -> bool {
        let n = self.n;
        let cells = n * n;
        let (mut group, mut size, mut stack) = (vec![usize::MAX; cells], vec![], vec![]);
        let mut ways: Vec<(u8, usize)> = vec![];
        let (mut area, mut sizes) = (vec![usize::MAX; cells], vec![]);
        loop {
            let mut changed = false;
            for k in 0..cells {
                if st.val[k] == 0 {
                    match st.cand[k].count_ones() {
                        0 => return false,
                        1 => {
                            Self::put(st, k, st.cand[k].trailing_zeros() as u8);
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
            // the regions so far: each group of equal numbers side by side
            group.iter_mut().for_each(|g| *g = usize::MAX);
            size.clear();
            for start in 0..cells {
                let v = st.val[start];
                if v == 0 || group[start] != usize::MAX {
                    continue;
                }
                let id = size.len();
                group[start] = id;
                stack.push(start);
                let mut count = 0;
                while let Some(k) = stack.pop() {
                    count += 1;
                    for o in neighbours(n, k) {
                        if st.val[o] == v && group[o] == usize::MAX {
                            group[o] = id;
                            stack.push(o);
                        }
                    }
                }
                if count > v as usize {
                    return false;
                }
                size.push(count);
            }
            // a region short of its number needs a way to grow; a whole one walls itself in
            ways.clear();
            ways.resize(size.len(), (0, 0));
            for k in (0..cells).filter(|&k| st.val[k] != 0) {
                let (v, id) = (st.val[k], group[k]);
                for o in neighbours(n, k).filter(|&o| st.val[o] == 0) {
                    if size[id] == v as usize {
                        if st.cand[o] >> v & 1 == 1 {
                            st.cand[o] &= !(1 << v);
                            changed = true;
                        }
                    } else if st.cand[o] >> v & 1 == 1 {
                        // (how many different cells it can grow into, 0, 1 or 2 for more, and one of them)
                        match ways[id] {
                            (0, _) => ways[id] = (1, o),
                            (1, first) if first != o => ways[id].0 = 2,
                            _ => {}
                        }
                    }
                }
            }
            for k in 0..cells {
                if st.val[k] == 0 || group[k] == usize::MAX {
                    continue;
                }
                let id = group[k];
                if size[id] < st.val[k] as usize && ways[id].0 == 0 {
                    return false;
                }
                if size[id] < st.val[k] as usize && ways[id].0 == 1 && st.val[ways[id].1] == 0 {
                    Self::put(st, ways[id].1, st.val[k]);
                    changed = true;
                }
            }
            if changed {
                continue;
            }
            // an open cell can't take a number that would join regions into one too big
            for k in (0..cells).filter(|&k| st.val[k] == 0) {
                for v in 1..=TOP as u8 {
                    if st.cand[k] >> v & 1 == 0 {
                        continue;
                    }
                    let mut joined = 1;
                    let mut seen = [usize::MAX; 4];
                    for (i, o) in neighbours(n, k).filter(|&o| st.val[o] == v).enumerate() {
                        if !seen[..i].contains(&group[o]) {
                            joined += size[group[o]];
                        }
                        seen[i] = group[o];
                    }
                    if joined > v as usize {
                        st.cand[k] &= !(1 << v);
                        changed = true;
                    }
                }
            }
            // a number needs room: the cells side by side that could hold it must be at least that many
            for v in 2..=TOP as u8 {
                area.iter_mut().for_each(|a| *a = usize::MAX);
                sizes.clear();
                for start in 0..cells {
                    if area[start] != usize::MAX
                        || !(st.val[start] == v
                            || (st.val[start] == 0 && st.cand[start] >> v & 1 == 1))
                    {
                        continue;
                    }
                    let id = sizes.len();
                    area[start] = id;
                    stack.push(start);
                    let mut count = 0;
                    while let Some(k) = stack.pop() {
                        count += 1;
                        for o in neighbours(n, k) {
                            if area[o] == usize::MAX
                                && (st.val[o] == v || (st.val[o] == 0 && st.cand[o] >> v & 1 == 1))
                            {
                                area[o] = id;
                                stack.push(o);
                            }
                        }
                    }
                    sizes.push(count);
                }
                for k in 0..cells {
                    if area[k] != usize::MAX && sizes[area[k]] < v as usize {
                        if st.val[k] == v {
                            return false;
                        }
                        if st.cand[k] >> v & 1 == 1 {
                            st.cand[k] &= !(1 << v);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                return true;
            }
        }
    }

    fn go(&mut self, st: State) {
        self.nodes += 1;
        if self.nodes > self.budget {
            return;
        }
        // the open cell with fewest numbers to try
        let Some(k) = (0..st.val.len())
            .filter(|&k| st.val[k] == 0)
            .min_by_key(|&k| st.cand[k].count_ones())
        else {
            self.found.push(st.val);
            return;
        };
        for v in 1..=TOP as u8 {
            if st.cand[k] >> v & 1 == 0 {
                continue;
            }
            let mut next = st.clone();
            Self::put(&mut next, k, v);
            if self.propagate(&mut next) {
                self.go(next);
            }
            if self.found.len() >= self.limit || self.nodes > self.budget {
                return;
            }
        }
    }
}

/// Fillings (a number a cell, 1 to `TOP`) that fit `givens` (0 for none), up to `limit`, and whether the search
/// finished within `budget` nodes.
pub fn solve(n: usize, givens: &[u8], limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let mut s = Solver {
        n,
        found: vec![],
        limit,
        nodes: 0,
        budget,
    };
    let all: u16 = (1..=TOP).fold(0, |m, v| m | 1 << v);
    let mut st = State {
        val: vec![0; n * n],
        cand: vec![all; n * n],
    };
    for (k, &g) in givens.iter().enumerate().filter(|(_, g)| **g != 0) {
        if g as usize > TOP {
            return (vec![], true);
        }
        Solver::put(&mut st, k, g);
    }
    if s.propagate(&mut st) {
        s.go(st);
    }
    (s.found, s.nodes <= budget)
}

// ---------------------------------------------------------------- making a board

/// A random cut of the board into regions of up to `most` cells, no two of a size side by side: the size of
/// each cell's region.
fn cut(rng: &mut Rng, n: usize, most: usize) -> Option<Vec<u8>> {
    let mut size = vec![0u8; n * n];
    for start in 0..n * n {
        if size[start] != 0 {
            continue;
        }
        let mut placed = false;
        for _ in 0..40 {
            let want = 1 + rng.below(most);
            let mut cells = vec![start];
            let mut taken = vec![false; n * n];
            taken[start] = true;
            while cells.len() < want {
                let open: Vec<usize> = cells
                    .iter()
                    .flat_map(|&k| neighbours(n, k))
                    .filter(|&o| size[o] == 0 && !taken[o])
                    .collect();
                if open.is_empty() {
                    break;
                }
                let o = open[rng.below(open.len())];
                taken[o] = true;
                cells.push(o);
            }
            let have = cells.len() as u8;
            if cells
                .iter()
                .any(|&k| neighbours(n, k).any(|o| size[o] == have))
            {
                continue;
            }
            cells.iter().for_each(|&k| size[k] = have);
            placed = true;
            break;
        }
        if !placed {
            return None;
        }
    }
    Some(size)
}

/// A board with one solution: regions of up to `most` cells, every number given at first, then numbers taken
/// away in random order while the solver still finds just one filling within `search` nodes (1: by the rules
/// alone, with no guess), until `keep` (0 to 1) of them are left or no more can go.
pub fn make_puzzle(rng: &mut Rng, n: usize, most: usize, keep: f64, search: usize) -> Puzzle {
    loop {
        let Some(solution) = cut(rng, n, most) else {
            continue;
        };
        let cells = n * n;
        let want = (keep * cells as f64).ceil() as usize;
        let mut givens = solution.clone();
        let mut left = cells;
        let mut order: Vec<usize> = (0..cells).collect();
        rng.shuffle(&mut order);
        for k in order {
            if left <= want {
                break;
            }
            givens[k] = 0;
            let (found, done) = solve(n, &givens, 2, search);
            if done && found.len() == 1 {
                left -= 1;
            } else {
                givens[k] = solution[k];
            }
        }
        return Puzzle {
            size: n,
            givens,
            solution,
        };
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: cells in a region bigger than its number, or not the number given there (`wrong`),
/// and whether the board is solved. A cell not yet filled is 0.
#[derive(Serialize)]
pub struct Check {
    pub wrong: Vec<usize>,
    pub solved: bool,
}

/// `grid` holds a number a cell, 0 for none.
pub fn check(n: usize, givens: &[u8], grid: &[u8]) -> Check {
    let mut wrong = vec![false; n * n];
    let mut seen = vec![false; n * n];
    let mut whole = true;
    for start in (0..n * n).filter(|&k| grid[k] != 0) {
        if seen[start] {
            continue;
        }
        let v = grid[start];
        seen[start] = true;
        let (mut stack, mut group) = (vec![start], vec![]);
        while let Some(k) = stack.pop() {
            group.push(k);
            for o in neighbours(n, k) {
                if grid[o] == v && !seen[o] {
                    seen[o] = true;
                    stack.push(o);
                }
            }
        }
        if group.len() > v as usize {
            group.iter().for_each(|&k| wrong[k] = true);
        }
        whole &= group.len() == v as usize;
    }
    for k in (0..n * n).filter(|&k| givens[k] != 0 && grid[k] != 0 && grid[k] != givens[k]) {
        wrong[k] = true;
    }
    let solved = whole && grid.iter().all(|&v| v != 0) && !wrong.iter().any(|&w| w);
    Check {
        wrong: (0..n * n).filter(|&k| wrong[k]).collect(),
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, biggest region, the share of the numbers left at most, par seconds), from 1: 4 × 4
/// to 9 × 9.
fn level_row(level: u32) -> (usize, usize, f64, u32) {
    let (size, t, _) = crate::ramp(
        level,
        &[
            (6, 4, 0),
            (14, 5, 0),
            (24, 6, 0),
            (34, 7, 0),
            (43, 8, 0),
            (50, 9, 0),
        ],
    );
    (
        size,
        (3 + size / 2 + (2.0 * t) as usize).min(TOP),
        0.8 - 0.5 * t,
        (size * size * 4) as u32,
    )
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, most, keep, par) = level_row(level);
    let mut rng = Rng::for_level("fillomino", level);
    (make_puzzle(&mut rng, size, most, keep, 1), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, most, keep, par) = level_row(like);
    let mut rng = Rng::for_level("fillomino.daily", day);
    (make_puzzle(&mut rng, size, most, keep, 1), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
