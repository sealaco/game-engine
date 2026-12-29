//! Slitherlink: draw one closed loop along the lines of the grid. A number in a cell says how many of the
//! cell's four sides the loop uses; the loop never crosses or branches. Exactly one solution: a loop is cut
//! from a random shape, some of its numbers are shown, and numbers are added until the solver finds no other
//! loop (the solver's search is the proof, `tests/new_games.rs` checks it again another way).
//!
//! A board is `size` × `size` cells with (`size` + 1)² dots. Its lines are numbered: the horizontal line
//! under dot row `r` between columns `c` and `c + 1` is `r * size + c` (`r` 0 to `size`, `c` 0 to `size - 1`),
//! the vertical line between dot rows `r` and `r + 1` in dot column `c` is `(size + 1) * size + r * (size + 1)
//! + c` (`r` 0 to `size - 1`, `c` 0 to `size`).

use crate::rng::Rng;
use serde::Serialize;

const NODES: usize = 3_000; // solver nodes for one search
const NONE: u16 = u16::MAX;

pub struct Puzzle {
    pub size: usize,
    /// Row by row: the sides of the cell the loop uses (0 to 3), or none.
    pub clues: Vec<Option<u8>>,
    /// The loop's lines, in order of number.
    pub solution: Vec<usize>,
}

/// The board's lines, dots and cells: which belongs to which.
struct Geo {
    n: usize,
    ends: Vec<[u16; 2]>,
    /// The lines at a dot (up to 4, then `NONE`).
    at_dot: Vec<[u16; 4]>,
    /// The cells a line borders (one or two, then `NONE`).
    by_edge: Vec<[u16; 2]>,
    /// The four lines around a cell: top, bottom, left, right.
    sides: Vec<[u16; 4]>,
}

fn geo(n: usize) -> Geo {
    let w = n + 1;
    let across = w * n;
    let mut ends = vec![[0u16; 2]; 2 * across];
    let mut by_edge = vec![[NONE; 2]; 2 * across];
    let put = |slot: &mut [u16; 2], cell: usize| slot[usize::from(slot[0] != NONE)] = cell as u16;
    for r in 0..=n {
        for c in 0..n {
            ends[r * n + c] = [(r * w + c) as u16, (r * w + c + 1) as u16];
            if r > 0 {
                put(&mut by_edge[r * n + c], (r - 1) * n + c);
            }
            if r < n {
                put(&mut by_edge[r * n + c], r * n + c);
            }
        }
    }
    for r in 0..n {
        for c in 0..=n {
            let e = across + r * w + c;
            ends[e] = [(r * w + c) as u16, ((r + 1) * w + c) as u16];
            if c > 0 {
                put(&mut by_edge[e], r * n + c - 1);
            }
            if c < n {
                put(&mut by_edge[e], r * n + c);
            }
        }
    }
    let mut at_dot = vec![[NONE; 4]; w * w];
    for (e, dots) in ends.iter().enumerate() {
        for &d in dots {
            let slot = at_dot[d as usize].iter().position(|&x| x == NONE).unwrap();
            at_dot[d as usize][slot] = e as u16;
        }
    }
    let sides = (0..n * n)
        .map(|k| {
            let (r, c) = (k / n, k % n);
            [
                (r * n + c) as u16,
                ((r + 1) * n + c) as u16,
                (across + r * w + c) as u16,
                (across + r * w + c + 1) as u16,
            ]
        })
        .collect();
    Geo {
        n,
        ends,
        at_dot,
        by_edge,
        sides,
    }
}

const UNKNOWN: u8 = 0;
const ON: u8 = 1;
const OFF: u8 = 2;

#[derive(Clone)]
struct State {
    e: Vec<u8>,
    /// For a dot at the end of a path of lines (or alone): the dot at its other end, and the path's length.
    far: Vec<u16>,
    len: Vec<u16>,
    on: usize,
    /// A loop is closed: nothing else may be drawn.
    closed: bool,
    sealed: bool,
}

/// Depth-first search with the rules pushed through after each guess, counting loops up to `limit`.
struct Solver<'a> {
    g: &'a Geo,
    /// A cell's number, or `NONE as u8`.
    clue: &'a [u8],
    found: Vec<Vec<u8>>,
    limit: usize,
    nodes: usize,
    budget: usize,
}

const NO_CLUE: u8 = u8::MAX;

impl Solver<'_> {
    fn dots(&self) -> usize {
        (self.g.n + 1) * (self.g.n + 1)
    }

    /// Sets line `e`, queueing what it touches. False on a clash.
    fn set(&self, st: &mut State, queue: &mut Vec<usize>, e: usize, v: u8) -> bool {
        if st.e[e] == v {
            return true;
        }
        if st.e[e] != UNKNOWN {
            return false;
        }
        let [a, b] = self.g.ends[e];
        if v == ON {
            // a dot has at most two lines
            for d in [a, b] {
                let on = self.g.at_dot[d as usize]
                    .iter()
                    .filter(|&&x| x != NONE && st.e[x as usize] == ON)
                    .count();
                if on >= 2 {
                    return false;
                }
            }
            st.e[e] = ON;
            st.on += 1;
            let (fa, fb) = (st.far[a as usize], st.far[b as usize]);
            if fa == b {
                // the two ends of one path meet: the loop, which must be all there is
                if st.len[a as usize] as usize + 1 != st.on {
                    return false;
                }
                st.closed = true;
            } else {
                let len = st.len[fa as usize] + st.len[fb as usize] + 1;
                st.far[fa as usize] = fb;
                st.far[fb as usize] = fa;
                st.len[fa as usize] = len;
                st.len[fb as usize] = len;
            }
        } else {
            st.e[e] = OFF;
        }
        queue.push(a as usize);
        queue.push(b as usize);
        for k in self.g.by_edge[e] {
            if k != NONE && self.clue[k as usize] != NO_CLUE {
                queue.push(self.dots() + k as usize);
            }
        }
        true
    }

    /// The rules for each dot and numbered cell the queue names, until nothing more follows. False on a clash.
    fn propagate(&self, st: &mut State, queue: &mut Vec<usize>) -> bool {
        loop {
            if st.closed && !st.sealed {
                st.sealed = true;
                for e in 0..st.e.len() {
                    if st.e[e] == UNKNOWN && !self.set(st, queue, e, OFF) {
                        return false;
                    }
                }
            }
            let Some(item) = queue.pop() else {
                return true;
            };
            let (lines, want): (&[u16], Option<usize>) = if item < self.dots() {
                (&self.g.at_dot[item], None)
            } else {
                let k = item - self.dots();
                (&self.g.sides[k], Some(self.clue[k] as usize))
            };
            let (mut on, mut unknown) = (0, 0);
            for &e in lines.iter().filter(|&&e| e != NONE) {
                match st.e[e as usize] {
                    ON => on += 1,
                    UNKNOWN => unknown += 1,
                    _ => {}
                }
            }
            // what the lines must be: all the unknown ones on, or all off, or nothing follows
            let make = match want {
                Some(w) => {
                    if on > w || on + unknown < w {
                        return false;
                    }
                    if unknown == 0 {
                        continue;
                    } else if on == w {
                        OFF
                    } else if on + unknown == w {
                        ON
                    } else {
                        continue;
                    }
                }
                None => match (on, unknown) {
                    (o, _) if o > 2 => return false,
                    (2, u) if u > 0 => OFF,
                    (1, 0) => return false,
                    (1, 1) => ON,
                    (0, 1) => OFF,
                    _ => continue,
                },
            };
            for &e in lines.iter().filter(|&&e| e != NONE) {
                if st.e[e as usize] == UNKNOWN && !self.set(st, queue, e as usize, make) {
                    return false;
                }
            }
        }
    }

    /// The line to guess at: one leaving the end of a path, else one of the numbered cell with fewest left.
    fn pick(&self, st: &State) -> Option<usize> {
        for d in 0..self.dots() {
            let lines = &self.g.at_dot[d];
            let on = lines
                .iter()
                .filter(|&&e| e != NONE && st.e[e as usize] == ON)
                .count();
            if on == 1 {
                if let Some(&e) = lines
                    .iter()
                    .find(|&&e| e != NONE && st.e[e as usize] == UNKNOWN)
                {
                    return Some(e as usize);
                }
            }
        }
        let mut best: Option<(usize, usize)> = None;
        for (k, sides) in self.g.sides.iter().enumerate() {
            if self.clue[k] == NO_CLUE {
                continue;
            }
            let unknown = sides
                .iter()
                .filter(|&&e| st.e[e as usize] == UNKNOWN)
                .count();
            if unknown > 0 && best.is_none_or(|(_, u)| unknown < u) {
                best = Some((k, unknown));
            }
        }
        if let Some((k, _)) = best {
            return self.g.sides[k]
                .iter()
                .find(|&&e| st.e[e as usize] == UNKNOWN)
                .map(|&e| e as usize);
        }
        st.e.iter().position(|&v| v == UNKNOWN)
    }

    fn go(&mut self, st: State) {
        self.nodes += 1;
        if self.nodes > self.budget {
            return;
        }
        if st.closed {
            self.found.push(st.e);
            return;
        }
        let Some(e) = self.pick(&st) else {
            return;
        };
        let mut queue = vec![];
        for v in [ON, OFF] {
            let mut next = st.clone();
            queue.clear();
            if self.set(&mut next, &mut queue, e, v) && self.propagate(&mut next, &mut queue) {
                self.go(next);
            }
            if self.found.len() >= self.limit || self.nodes > self.budget {
                return;
            }
        }
    }
}

/// Loops (each a sorted list of lines) that fit `clues`, up to `limit`, and whether the search finished within
/// `budget` nodes.
pub fn solve(
    n: usize,
    clues: &[Option<u8>],
    limit: usize,
    budget: usize,
) -> (Vec<Vec<usize>>, bool) {
    let g = geo(n);
    let clue: Vec<u8> = clues.iter().map(|c| c.unwrap_or(NO_CLUE)).collect();
    let mut s = Solver {
        g: &g,
        clue: &clue,
        found: vec![],
        limit,
        nodes: 0,
        budget,
    };
    let dots = (n + 1) * (n + 1);
    let mut st = State {
        e: vec![UNKNOWN; g.ends.len()],
        far: (0..dots as u16).collect(),
        len: vec![0; dots],
        on: 0,
        closed: false,
        sealed: false,
    };
    let mut queue: Vec<usize> = (0..dots + n * n)
        .filter(|&i| i < dots || clue[i - dots] != NO_CLUE)
        .collect();
    if s.propagate(&mut st, &mut queue) {
        s.go(st);
    }
    let done = s.nodes <= budget;
    let loops = s
        .found
        .iter()
        .map(|e| (0..e.len()).filter(|&k| e[k] == ON).collect())
        .collect();
    (loops, done)
}

// ---------------------------------------------------------------- making a board

/// A random loop's inside: `want` cells, one piece with no hole and no two cells meeting only at a corner,
/// so that its edge is a single loop.
pub(crate) fn random_inside(rng: &mut Rng, n: usize, want: usize) -> Vec<bool> {
    let mut inside = vec![false; n * n];
    inside[rng.below(n * n)] = true;
    let at = |inside: &[bool], r: isize, c: isize| {
        r >= 0
            && c >= 0
            && (r as usize) < n
            && (c as usize) < n
            && inside[r as usize * n + c as usize]
    };
    let mut count = 1;
    while count < want {
        // the cells beside the shape, those with one neighbour in it (a bump) first
        let mut open: Vec<(usize, usize)> = vec![];
        for k in (0..n * n).filter(|&k| !inside[k]) {
            let (r, c) = ((k / n) as isize, (k % n) as isize);
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .filter(|&&(dr, dc)| at(&inside, r + dr, c + dc))
                .count();
            if near > 0 {
                open.push((k, near));
            }
        }
        rng.shuffle(&mut open);
        let bumps = open.iter().filter(|o| o.1 == 1).count();
        if bumps > 0 && rng.unit() < 0.6 {
            open.sort_by_key(|o| o.1 != 1);
        }
        let mut added = false;
        for (k, _) in open {
            inside[k] = true;
            let (r, c) = ((k / n) as isize, (k % n) as isize);
            let pinched = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
                .iter()
                .any(|&(dr, dc)| {
                    at(&inside, r + dr, c + dc)
                        && !at(&inside, r + dr, c)
                        && !at(&inside, r, c + dc)
                });
            if !pinched && no_hole(&inside, n) {
                added = true;
                break;
            }
            inside[k] = false;
        }
        if !added {
            break;
        }
        count += 1;
    }
    inside
}

/// Whether every cell outside the shape can walk to the edge of the board over cells outside it.
fn no_hole(inside: &[bool], n: usize) -> bool {
    let mut seen = vec![false; n * n];
    let mut stack: Vec<usize> = (0..n * n)
        .filter(|&k| !inside[k] && (k / n == 0 || k / n == n - 1 || k % n == 0 || k % n == n - 1))
        .collect();
    stack.iter().for_each(|&k| seen[k] = true);
    let mut reached = stack.len();
    while let Some(k) = stack.pop() {
        let (r, c) = (k / n, k % n);
        let next = [
            (r > 0).then(|| k - n),
            (r + 1 < n).then(|| k + n),
            (c > 0).then(|| k - 1),
            (c + 1 < n).then(|| k + 1),
        ];
        for o in next.into_iter().flatten() {
            if !inside[o] && !seen[o] {
                seen[o] = true;
                reached += 1;
                stack.push(o);
            }
        }
    }
    reached == inside.iter().filter(|&&v| !v).count()
}

/// The lines between a cell inside the shape and one outside it (or the edge of the board).
pub(crate) fn edge_of(inside: &[bool], n: usize) -> Vec<usize> {
    let w = n + 1;
    let across = w * n;
    let is = |r: isize, c: isize| {
        r >= 0
            && c >= 0
            && (r as usize) < n
            && (c as usize) < n
            && inside[r as usize * n + c as usize]
    };
    let mut lines = vec![];
    for r in 0..=n {
        for c in 0..n {
            if is(r as isize - 1, c as isize) != is(r as isize, c as isize) {
                lines.push(r * n + c);
            }
        }
    }
    for r in 0..n {
        for c in 0..=n {
            if is(r as isize, c as isize - 1) != is(r as isize, c as isize) {
                lines.push(across + r * w + c);
            }
        }
    }
    lines
}

/// How many of each cell's four sides are among `lines`.
fn counts(n: usize, lines: &[usize]) -> Vec<u8> {
    let g = geo(n);
    let mut used = vec![false; g.ends.len()];
    lines.iter().for_each(|&e| used[e] = true);
    g.sides
        .iter()
        .map(|s| s.iter().filter(|&&e| used[e as usize]).count() as u8)
        .collect()
}

/// A board with one solution: the numbers of a random loop, `keep` (0 to 1) of them shown to begin with, and
/// a number added wherever another loop still fits until none does.
pub fn make_puzzle(rng: &mut Rng, n: usize, keep: f64) -> Puzzle {
    loop {
        let cells = n * n;
        let want = cells * 6 / 10 + rng.below(cells / 8 + 1);
        let inside = random_inside(rng, n, want);
        let solution = edge_of(&inside, n);
        let truth = counts(n, &solution);
        let mut shown: Vec<bool> = (0..cells).map(|_| rng.unit() < keep).collect();
        for _ in 0..cells {
            let clues: Vec<Option<u8>> = (0..cells).map(|k| shown[k].then_some(truth[k])).collect();
            let (found, done) = solve(n, &clues, 2, NODES);
            if done && found.len() == 1 {
                if found[0] != solution {
                    break; // never: the loop that was cut fits its own numbers
                }
                return Puzzle {
                    size: n,
                    clues,
                    solution,
                };
            }
            let hidden: Vec<usize> = (0..cells).filter(|&k| !shown[k]).collect();
            let mut add: Vec<usize> = vec![];
            if let Some(other) = found.iter().find(|f| **f != solution).filter(|_| done) {
                // numbers the other loop breaks
                let theirs = counts(n, other);
                add = hidden
                    .iter()
                    .copied()
                    .filter(|&k| theirs[k] != truth[k])
                    .collect();
                if add.is_empty() {
                    break; // no number tells the two loops apart: another loop
                }
                rng.shuffle(&mut add);
                add.truncate(1 + add.len() / 8);
            } else if !hidden.is_empty() {
                // too many loops to tell: a few numbers more
                add = rng.sample(&hidden, 1 + hidden.len() / 6);
            }
            if add.is_empty() {
                break;
            }
            add.iter().for_each(|&k| shown[k] = true);
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows of the lines drawn: cells with more of their sides drawn than their number says
/// (`over`), cells with fewer (`short`: most of them until the loop is done), dots where three or four lines
/// meet (`branches`), whether the lines make one closed loop, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub over: Vec<usize>,
    pub short: Vec<usize>,
    pub branches: Vec<usize>,
    pub closed: bool,
    pub solved: bool,
}

/// `lines` are lines of the board (a line drawn twice counts once).
pub fn check(n: usize, clues: &[Option<u8>], lines: &[usize]) -> Check {
    let g = geo(n);
    let mut used = vec![false; g.ends.len()];
    lines.iter().for_each(|&e| used[e] = true);
    let drawn = |k: usize| g.sides[k].iter().filter(|&&e| used[e as usize]).count() as u8;
    let over: Vec<usize> = (0..n * n)
        .filter(|&k| clues[k].is_some_and(|c| drawn(k) > c))
        .collect();
    let short: Vec<usize> = (0..n * n)
        .filter(|&k| clues[k].is_some_and(|c| drawn(k) < c))
        .collect();
    let degree = |d: usize| {
        g.at_dot[d]
            .iter()
            .filter(|&&e| e != NONE && used[e as usize])
            .count()
    };
    let branches: Vec<usize> = (0..(n + 1) * (n + 1)).filter(|&d| degree(d) > 2).collect();
    // one loop: every dot has none or two lines, and walking from one line comes back after all of them
    let total = used.iter().filter(|&&u| u).count();
    let closed = total > 0 && (0..(n + 1) * (n + 1)).all(|d| degree(d) == 0 || degree(d) == 2) && {
        let start = used.iter().position(|&u| u).unwrap();
        let (mut at, mut from, mut walked) = (g.ends[start][1] as usize, start, 1);
        while walked <= total {
            let next = g.at_dot[at]
                .iter()
                .map(|&e| e as usize)
                .find(|&e| e != NONE as usize && used[e] && e != from)
                .unwrap();
            if next == start {
                break;
            }
            walked += 1;
            let [a, b] = g.ends[next];
            at = if a as usize == at {
                b as usize
            } else {
                a as usize
            };
            from = next;
        }
        walked == total
    };
    let solved = closed && over.is_empty() && short.is_empty();
    Check {
        over,
        short,
        branches,
        closed,
        solved,
    }
}

/// Whether `e` is a line of an n × n board.
pub fn on_board(n: usize, e: usize) -> bool {
    e < 2 * n * (n + 1)
}

// ---------------------------------------------------------------- levels

/// A level's (size, share of the numbers shown to begin with, par seconds), from 1: 4 × 4 to 8 × 8. A size
/// lasts 6 to 13 levels, its numbers thinning across them.
fn level_row(level: u32) -> (usize, f64, u32) {
    let (size, t, _) = crate::ramp(
        level,
        &[(6, 4, 0), (15, 5, 0), (25, 6, 0), (37, 7, 0), (50, 8, 0)],
    );
    (size, 0.75 - 0.6 * t, (size * size * 5) as u32)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(level);
    let mut rng = Rng::for_level("slitherlink", level);
    (make_puzzle(&mut rng, size, keep), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, keep, par) = level_row(like);
    let mut rng = Rng::for_level("slitherlink.daily", day);
    (make_puzzle(&mut rng, size, keep), par)
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
