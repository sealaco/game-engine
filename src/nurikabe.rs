//! Nurikabe: shade cells so that each number sits in an unshaded island of exactly that many cells, with one
//! number to an island, no two islands touching side by side, every shaded cell joined to the others, and no
//! 2 × 2 block shaded. Exactly one solution: boards are dealt until the solver finds just one.

use crate::rng::Rng;
use serde::Serialize;

/// Solver nodes a deal may take to show that its numbers have one shading.
const SEARCH: usize = 30;

pub struct Puzzle {
    pub size: usize,
    /// Row by row: the cells an island holds where its number sits, else none.
    pub clues: Vec<Option<u8>>,
    /// The shaded cells, in order.
    pub solution: Vec<usize>,
}

/// The cells beside `k` (up, down, left, right) on an n × n board.
pub(crate) fn neighbours(n: usize, k: usize) -> impl Iterator<Item = usize> {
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

/// The 2 × 2 blocks (top-left cells) a cell is in.
pub(crate) fn blocks(n: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / n, k % n);
    [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .filter_map(move |(dr, dc)| {
            let (tr, tc) = (r.checked_sub(dr)?, c.checked_sub(dc)?);
            (tr + 1 < n && tc + 1 < n).then_some(tr * n + tc)
        })
}

const OPEN: u8 = 0;
const WHITE: u8 = 1;
const BLACK: u8 = 2;
const NO_ISLAND: u8 = u8::MAX;

#[derive(Clone)]
struct State {
    v: Vec<u8>,
    /// The island (by its place in the list of numbers) a white cell is in.
    owner: Vec<u8>,
    /// Cells that shading would leave a shaded 2 × 2 block: they must be white.
    must_white: Vec<bool>,
    size: Vec<usize>,
    black: usize,
}

/// Depth-first search with the rules pushed through after each guess, counting shadings up to `limit`.
struct Solver<'a> {
    n: usize,
    /// Each number's cell and size.
    islands: &'a [(usize, usize)],
    black_total: usize,
    found: Vec<Vec<u8>>,
    limit: usize,
    nodes: usize,
    budget: usize,
}

impl Solver<'_> {
    /// Whether `k` is beside a white cell of an island other than `i`.
    fn touches_other(&self, st: &State, k: usize, i: u8) -> bool {
        neighbours(self.n, k).any(|o| st.v[o] == WHITE && st.owner[o] != i)
    }

    fn whiten(&self, st: &mut State, k: usize, i: usize) -> bool {
        if st.v[k] == BLACK || self.touches_other(st, k, i as u8) {
            return false;
        }
        if st.v[k] == WHITE {
            return st.owner[k] == i as u8;
        }
        st.v[k] = WHITE;
        st.owner[k] = i as u8;
        st.size[i] += 1;
        st.size[i] <= self.islands[i].1
    }

    fn blacken(&self, st: &mut State, k: usize) -> bool {
        if st.v[k] == BLACK {
            return true;
        }
        if st.v[k] == WHITE || st.must_white[k] {
            return false;
        }
        st.v[k] = BLACK;
        st.black += 1;
        if st.black > self.black_total {
            return false;
        }
        // a shaded 2 × 2 block is never allowed; one short of it makes the last cell white
        for b in blocks(self.n, k) {
            let cells = [b, b + 1, b + self.n, b + self.n + 1];
            let shaded = cells.iter().filter(|&&o| st.v[o] == BLACK).count();
            if shaded == 4 {
                return false;
            }
            if shaded == 3 {
                let last = *cells.iter().find(|&&o| st.v[o] != BLACK).unwrap();
                st.must_white[last] = true;
            }
        }
        true
    }

    /// Everything the rules give for the cells so far, until nothing more follows. False on a clash.
    fn propagate(&self, st: &mut State) -> bool {
        let n = self.n;
        let cells = n * n;
        let count = self.islands.len();
        // buffers, made once for the call
        let mut reached = vec![false; cells];
        let mut stamp = vec![0u32; cells];
        let mut ring = vec![0u32; cells];
        let (mut now, mut near_now) = (0u32, 0u32);
        let mut queue: Vec<(usize, usize)> = Vec::with_capacity(cells);
        let mut members: Vec<usize> = Vec::with_capacity(cells);
        let mut first = vec![0usize; count + 1];
        loop {
            let mut changed = false;
            // each island's cells, together
            members.clear();
            for (i, at) in first.iter_mut().enumerate().take(count) {
                *at = members.len();
                members.extend((0..cells).filter(|&k| st.v[k] == WHITE && st.owner[k] == i as u8));
            }
            first[count] = members.len();
            // a finished island is walled in; a cell beside two islands is shaded
            for i in 0..count {
                if st.size[i] != self.islands[i].1 {
                    continue;
                }
                for m in first[i]..first[i + 1] {
                    for o in neighbours(n, members[m]) {
                        if st.v[o] == OPEN {
                            if !self.blacken(st, o) {
                                return false;
                            }
                            changed = true;
                        }
                    }
                }
            }
            for k in 0..cells {
                if st.v[k] != OPEN {
                    continue;
                }
                let mut seen = NO_ISLAND;
                for o in neighbours(n, k).filter(|&o| st.v[o] == WHITE) {
                    if seen != NO_ISLAND && seen != st.owner[o] {
                        if !self.blacken(st, k) {
                            return false;
                        }
                        changed = true;
                        break;
                    }
                    seen = st.owner[o];
                }
            }
            // where each unfinished island can still reach, in the cells it has left
            reached.iter_mut().for_each(|r| *r = false);
            for i in 0..count {
                let left = self.islands[i].1 - st.size[i];
                if left == 0 {
                    continue;
                }
                now += 1;
                near_now += 1;
                queue.clear();
                for m in first[i]..first[i + 1] {
                    stamp[members[m]] = now;
                    queue.push((members[m], 0));
                }
                // the open cells beside the island (one way out: the island must take it)
                let (mut ways, mut way) = (0, 0);
                let (mut room, mut head) = (0, 0);
                while head < queue.len() {
                    let (k, depth) = queue[head];
                    head += 1;
                    for o in neighbours(n, k) {
                        if st.v[o] != OPEN {
                            continue;
                        }
                        if depth == 0 && ring[o] != near_now {
                            ring[o] = near_now;
                            ways += 1;
                            way = o;
                        }
                        if depth < left && stamp[o] != now && !self.touches_other(st, o, i as u8) {
                            stamp[o] = now;
                            room += 1;
                            reached[o] = true;
                            queue.push((o, depth + 1));
                        }
                    }
                }
                if room < left || ways == 0 {
                    return false;
                }
                if ways == 1 {
                    if !self.whiten(st, way, i) {
                        return false;
                    }
                    changed = true;
                }
            }
            for k in 0..cells {
                if st.v[k] != OPEN || reached[k] {
                    continue;
                }
                // no island can come this far
                if !self.blacken(st, k) {
                    return false;
                }
                changed = true;
            }
            // cells that must be white and have an island beside them
            for k in 0..cells {
                if st.v[k] != OPEN || !st.must_white[k] {
                    continue;
                }
                let mine = neighbours(n, k)
                    .find(|&o| st.v[o] == WHITE)
                    .map(|o| st.owner[o]);
                if let Some(i) = mine {
                    if !self.whiten(st, k, i as usize) {
                        return false;
                    }
                    changed = true;
                }
            }
            if st.black > self.black_total || !self.sea_joined(st) {
                return false;
            }
            if !changed {
                return true;
            }
        }
    }

    /// Whether the shaded cells can all be joined through shaded and open cells.
    fn sea_joined(&self, st: &State) -> bool {
        let n = self.n;
        let Some(start) = (0..n * n).find(|&k| st.v[k] == BLACK) else {
            return true;
        };
        let mut seen = vec![false; n * n];
        let (mut stack, mut black) = (vec![start], 1);
        seen[start] = true;
        while let Some(k) = stack.pop() {
            for o in neighbours(n, k) {
                if st.v[o] != WHITE && !seen[o] {
                    seen[o] = true;
                    black += usize::from(st.v[o] == BLACK);
                    stack.push(o);
                }
            }
        }
        black == st.black
    }

    fn go(&mut self, st: State) {
        self.nodes += 1;
        if self.nodes > self.budget {
            return;
        }
        let n = self.n;
        // the cell beside an island to guess at: the island with fewest ways out first
        let mut best: Option<(usize, usize, usize)> = None;
        for i in 0..self.islands.len() {
            if st.size[i] == self.islands[i].1 {
                continue;
            }
            let mut ways: Vec<usize> = (0..n * n)
                .filter(|&k| st.v[k] == WHITE && st.owner[k] == i as u8)
                .flat_map(|k| neighbours(n, k).filter(|&o| st.v[o] == OPEN))
                .collect();
            ways.sort_unstable();
            ways.dedup();
            if best.is_none_or(|b| ways.len() < b.2) {
                best = Some((ways[0], i, ways.len()));
            }
        }
        let Some((k, i, _)) = best else {
            // every island is whole, so what was left open is shaded: this is a shading
            if st.black == self.black_total && (0..n * n).all(|k| st.v[k] != OPEN) {
                self.found.push(st.v);
            }
            return;
        };
        for white in [true, false] {
            let mut next = st.clone();
            let fine = if white {
                self.whiten(&mut next, k, i)
            } else {
                self.blacken(&mut next, k)
            };
            if fine && self.propagate(&mut next) {
                self.go(next);
            }
            if self.found.len() >= self.limit || self.nodes > self.budget {
                return;
            }
        }
    }
}

/// Shadings (each cell 1 white, 2 shaded) that fit `clues`, up to `limit`, and whether the search finished
/// within `budget` nodes.
pub fn solve(n: usize, clues: &[Option<u8>], limit: usize, budget: usize) -> (Vec<Vec<u8>>, bool) {
    let islands: Vec<(usize, usize)> = (0..n * n)
        .filter_map(|k| clues[k].map(|c| (k, c as usize)))
        .collect();
    let white: usize = islands.iter().map(|i| i.1).sum();
    if islands.is_empty() || islands.len() > 60 || white >= n * n {
        return (vec![], true);
    }
    let mut s = Solver {
        n,
        islands: &islands,
        black_total: n * n - white,
        found: vec![],
        limit,
        nodes: 0,
        budget,
    };
    let mut st = State {
        v: vec![OPEN; n * n],
        owner: vec![NO_ISLAND; n * n],
        must_white: vec![false; n * n],
        size: vec![0; islands.len()],
        black: 0,
    };
    let fine = islands
        .iter()
        .enumerate()
        .all(|(i, &(k, _))| s.whiten(&mut st, k, i));
    if fine && s.propagate(&mut st) {
        s.go(st);
    }
    (s.found, s.nodes <= budget)
}

// ---------------------------------------------------------------- making a board

/// A random shading with no shaded 2 × 2 block and every shaded cell joined, made from an all-shaded board by
/// whitening a cell of a block until none is left, then growing the islands some more. Each island is a list
/// of cells; the shading's cells are the rest.
fn deal(rng: &mut Rng, n: usize, grow: f64, most: usize) -> Option<(Vec<bool>, Vec<Vec<usize>>)> {
    let mut island_of = vec![usize::MAX; n * n];
    let mut islands: Vec<Vec<usize>> = vec![];
    let black = |island_of: &[usize], k: usize| island_of[k] == usize::MAX;
    // whitening `k` keeps the shaded cells joined (and no island touches another)
    let joined = |island_of: &[usize], gone: usize| {
        let cells: Vec<usize> = (0..n * n)
            .filter(|&k| k != gone && black(island_of, k))
            .collect();
        let Some(&start) = cells.first() else {
            return false;
        };
        let mut seen = vec![false; n * n];
        let mut stack = vec![start];
        seen[start] = true;
        let mut reached = 1;
        while let Some(k) = stack.pop() {
            for o in neighbours(n, k) {
                if o != gone && black(island_of, o) && !seen[o] {
                    seen[o] = true;
                    reached += 1;
                    stack.push(o);
                }
            }
        }
        reached == cells.len()
    };
    let place = |island_of: &mut Vec<usize>,
                 islands: &mut Vec<Vec<usize>>,
                 k: usize,
                 most: usize|
     -> bool {
        let mut near: Vec<usize> = neighbours(n, k)
            .filter(|&o| !black(island_of, o))
            .map(|o| island_of[o])
            .collect();
        near.sort_unstable();
        near.dedup();
        match near.len() {
            0 => {
                island_of[k] = islands.len();
                islands.push(vec![k]);
            }
            1 if islands[near[0]].len() < most => {
                island_of[k] = near[0];
                islands[near[0]].push(k);
            }
            _ => return false,
        }
        true
    };
    // break every shaded 2 × 2 block
    for _ in 0..4 * n * n {
        let pools: Vec<usize> = (0..(n - 1) * n)
            .filter(|&b| b % n + 1 < n)
            .filter(|&b| {
                [b, b + 1, b + n, b + n + 1]
                    .iter()
                    .all(|&k| black(&island_of, k))
            })
            .collect();
        if pools.is_empty() {
            break;
        }
        let b = pools[rng.below(pools.len())];
        let mut cells = [b, b + 1, b + n, b + n + 1];
        rng.shuffle(&mut cells);
        // a cell beside an island joins it (usually), rather than starting an island of one
        if rng.unit() < 0.4 {
            cells.sort_by_key(|&k| !neighbours(n, k).any(|o| !black(&island_of, o)));
        }
        let mut done = false;
        for k in cells {
            if joined(&island_of, k) && place(&mut island_of, &mut islands, k, most) {
                done = true;
                break;
            }
        }
        if !done {
            return None;
        }
    }
    if (0..(n - 1) * n).any(|b| {
        b % n + 1 < n
            && [b, b + 1, b + n, b + n + 1]
                .iter()
                .all(|&k| black(&island_of, k))
    }) {
        return None;
    }
    // some islands grow: the shaded cells beside exactly one island, while the sea stays joined
    let want = (grow * (n * n) as f64) as usize;
    for _ in 0..3 * n * n {
        let white = island_of.iter().filter(|&&i| i != usize::MAX).count();
        if white >= want {
            break;
        }
        let at: Vec<usize> = (0..n * n)
            .filter(|&k| black(&island_of, k) && neighbours(n, k).any(|o| !black(&island_of, o)))
            .collect();
        if at.is_empty() {
            break;
        }
        let k = at[rng.below(at.len())];
        if joined(&island_of, k) {
            place(&mut island_of, &mut islands, k, most);
        }
    }
    let shaded = (0..n * n).map(|k| black(&island_of, k)).collect();
    Some((shaded, islands))
}

/// Whether the shaded cells stay joined (and some are left) when `gone` is no longer shaded.
pub(crate) fn sea_without(n: usize, shaded: &[bool], gone: usize) -> bool {
    let cells: Vec<usize> = (0..n * n).filter(|&k| k != gone && shaded[k]).collect();
    let Some(&start) = cells.first() else {
        return false;
    };
    let mut seen = vec![false; n * n];
    let mut stack = vec![start];
    seen[start] = true;
    let mut reached = 1;
    while let Some(k) = stack.pop() {
        for o in neighbours(n, k) {
            if o != gone && shaded[o] && !seen[o] {
                seen[o] = true;
                reached += 1;
                stack.push(o);
            }
        }
    }
    reached == cells.len()
}

/// A board with one solution: islands of up to `most` cells covering about `grow` of the board. Where a second
/// shading fits the numbers, the board is changed where that shading has an island cell the first lacks: the
/// cell becomes an island of one, or the island beside it takes it in, and the numbers are looked at again.
pub fn make_puzzle(rng: &mut Rng, n: usize, grow: f64, most: usize, search: usize) -> Puzzle {
    loop {
        let Some((mut shaded, mut islands)) = deal(rng, n, grow, most) else {
            continue;
        };
        if islands.len() < 3 {
            continue;
        }
        // where each number sits: a cell of its island
        let mut at: Vec<usize> = islands
            .iter()
            .map(|cells| cells[rng.below(cells.len())])
            .collect();
        for _ in 0..24 {
            let mut clues = vec![None; n * n];
            for (i, cells) in islands.iter().enumerate() {
                clues[at[i]] = Some(cells.len() as u8);
            }
            let (found, done) = solve(n, &clues, 2, search);
            if done && found.len() == 1 {
                let solution: Vec<usize> = (0..n * n).filter(|&k| shaded[k]).collect();
                return Puzzle {
                    size: n,
                    clues,
                    solution,
                };
            }
            let truth: Vec<u8> = (0..n * n)
                .map(|k| if shaded[k] { BLACK } else { WHITE })
                .collect();
            let Some(other) = found.iter().find(|f| **f != truth).filter(|_| done) else {
                break;
            };
            // the cells the other shading leaves white that this one shades
            let mut cells: Vec<usize> = (0..n * n)
                .filter(|&k| shaded[k] && other[k] == WHITE)
                .collect();
            rng.shuffle(&mut cells);
            let mut changed = false;
            for k in cells {
                if !sea_without(n, &shaded, k) {
                    continue;
                }
                let mut near: Vec<usize> = (0..islands.len())
                    .filter(|&i| neighbours(n, k).any(|o| islands[i].contains(&o)))
                    .collect();
                near.dedup();
                match near.len() {
                    0 => {
                        islands.push(vec![k]);
                        at.push(k);
                    }
                    1 if islands[near[0]].len() < most + 2 => islands[near[0]].push(k),
                    _ => continue,
                }
                shaded[k] = false;
                changed = true;
                break;
            }
            if !changed {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: unshaded cells in a group holding two numbers or more cells than its number, and
/// shaded numbers (`wrong`), cells of a shaded 2 × 2 block (`pools`), shaded cells cut off from the biggest shaded group
/// (`cut_off`), and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub wrong: Vec<usize>,
    pub pools: Vec<usize>,
    pub cut_off: Vec<usize>,
    pub solved: bool,
}

/// `shaded` holds cells of the board.
pub fn check(n: usize, clues: &[Option<u8>], shaded: &[usize]) -> Check {
    let mut black = vec![false; n * n];
    shaded.iter().for_each(|&k| black[k] = true);
    let pools: Vec<usize> = (0..n * n)
        .filter(|&k| blocks(n, k).any(|b| [b, b + 1, b + n, b + n + 1].iter().all(|&o| black[o])))
        .collect();
    // the groups of unshaded cells (when `shade` is false) or of shaded ones, by size and numbers held
    let groups = |shade: bool| -> Vec<Vec<usize>> {
        let mut seen = vec![false; n * n];
        let mut out = vec![];
        for start in (0..n * n).filter(|&k| black[k] == shade) {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let (mut stack, mut cells) = (vec![start], vec![]);
            while let Some(k) = stack.pop() {
                cells.push(k);
                for o in neighbours(n, k) {
                    if black[o] == shade && !seen[o] {
                        seen[o] = true;
                        stack.push(o);
                    }
                }
            }
            out.push(cells);
        }
        out
    };
    let islands = groups(false);
    let held = |cells: &[usize]| -> Vec<usize> {
        cells
            .iter()
            .filter_map(|&k| clues[k].map(|c| c as usize))
            .collect()
    };
    let mut wrong: Vec<usize> = vec![];
    let mut islands_fine = true;
    for cells in &islands {
        let numbers = held(cells);
        let fine = numbers.len() == 1 && numbers[0] == cells.len();
        islands_fine &= fine;
        if numbers.len() > 1 || (numbers.len() == 1 && numbers[0] < cells.len()) {
            wrong.extend(cells);
        }
    }
    // a number is never shaded
    let covered: Vec<usize> = (0..n * n)
        .filter(|&k| black[k] && clues[k].is_some())
        .collect();
    wrong.extend(&covered);
    wrong.sort_unstable();
    let seas = groups(true);
    let main = (0..seas.len()).max_by_key(|&g| (seas[g].len(), usize::MAX - g));
    let mut cut_off: Vec<usize> = (0..seas.len())
        .filter(|&g| Some(g) != main)
        .flat_map(|g| seas[g].iter().copied())
        .collect();
    cut_off.sort_unstable();
    let solved = islands_fine && covered.is_empty() && pools.is_empty() && cut_off.is_empty();
    Check {
        wrong,
        pools,
        cut_off,
        solved,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, share of the board white, biggest island, par seconds), from 1: 5 × 5 to 8 × 8, the
/// islands growing bigger and fewer across a size.
fn level_row(level: u32) -> (usize, f64, usize, u32) {
    let (size, t, _) = crate::ramp(level, &[(10, 5, 0), (22, 6, 0), (36, 7, 0), (50, 8, 0)]);
    (
        size,
        0.46 - 0.08 * t,
        3 + size / 2 + (3.0 * t) as usize,
        (size * size * 4) as u32,
    )
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, grow, most, par) = level_row(level);
    let mut rng = Rng::for_level("nurikabe", level);
    (make_puzzle(&mut rng, size, grow, most, SEARCH), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, grow, most, par) = level_row(like);
    let mut rng = Rng::for_level("nurikabe.daily", day);
    (make_puzzle(&mut rng, size, grow, most, SEARCH), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
