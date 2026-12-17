//! Unjam: cars and trucks slide along their own lane; slide them until the red car (vehicle 0, on
//! the exit row) reaches the exit on the right. Sliding one vehicle any distance is one move. The
//! same rules as the server's `apps/api/app/games/beirut_traffic/game.py` (tests/parity.rs checks
//! them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

const UNDO: u8 = b'-';
const RESET: u8 = b'*';
/// A log's longest text.
pub const MAX_LOG: usize = 20_000;
const BITS: u32 = 3; // a layout is one number, each vehicle's place in 3 bits (a side is at most 6)
const PLACE: u64 = (1 << BITS) - 1;
/// The most vehicles a layout number holds.
pub const MAX_VEHICLES: usize = 21;

/// A vehicle: across (else down), its length, and its row (across) or column (down).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vehicle {
    pub across: bool,
    pub len: usize,
    pub line: usize,
}

/// Each cell: -1 free, -2 a roadblock, else the vehicle on it.
pub fn occupied(n: usize, vs: &[Vehicle], pos: &[usize], walls: &[usize]) -> Vec<i32> {
    let mut grid = vec![-1; n * n];
    for &w in walls {
        grid[w] = -2;
    }
    for (i, v) in vs.iter().enumerate() {
        for k in 0..v.len {
            grid[cell(n, v, pos[i] + k)] = i as i32;
        }
    }
    grid
}

fn cell(n: usize, v: &Vehicle, at: usize) -> usize {
    if v.across {
        v.line * n + at
    } else {
        at * n + v.line
    }
}

/// The places vehicle `i` can slide to, from `lo` to `hi`.
pub fn slide_range(
    n: usize,
    vs: &[Vehicle],
    pos: &[usize],
    i: usize,
    grid: &[i32],
) -> (usize, usize) {
    let v = &vs[i];
    let free = |x: usize| grid[cell(n, v, x)] == -1;
    let (mut lo, mut hi) = (pos[i], pos[i]);
    while lo >= 1 && free(lo - 1) {
        lo -= 1;
    }
    while hi + v.len < n && free(hi + v.len) {
        hi += 1;
    }
    (lo, hi)
}

/// The places after sliding vehicle `i` to `to`, or None when it can't get there.
pub fn slide(
    n: usize,
    vs: &[Vehicle],
    walls: &[usize],
    pos: &[usize],
    i: usize,
    to: usize,
) -> Option<Vec<usize>> {
    if i >= vs.len() || to == pos[i] {
        return None;
    }
    let (lo, hi) = slide_range(n, vs, pos, i, &occupied(n, vs, pos, walls));
    if !(lo..=hi).contains(&to) {
        return None;
    }
    let mut out = pos.to_vec();
    out[i] = to;
    Some(out)
}

/// The red car at the exit.
pub fn is_out(n: usize, pos: &[usize]) -> bool {
    pos[0] == n - 2
}

/// The cells a vehicle covers at each place along its lane, as bit masks.
fn places(n: usize, v: &Vehicle) -> Vec<u64> {
    (0..=n - v.len)
        .map(|p| (0..v.len).fold(0, |m, k| m | 1 << cell(n, v, p + k)))
        .collect()
}

/// A cheap hash of a layout number in 32-bit steps (the apps run the engine as plain JS, where
/// 64-bit sums are slow).
#[derive(Default)]
struct LayoutHash(u32);

impl Hasher for LayoutHash {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u32(b as u32));
    }

    fn write_u32(&mut self, v: u32) {
        let h = (self.0 ^ v).wrapping_mul(0x9e37_79b1);
        self.0 = h ^ h >> 15;
    }

    fn write_u64(&mut self, v: u64) {
        self.write_u32(v as u32);
        self.write_u32((v >> 32) as u32);
    }

    fn finish(&self) -> u64 {
        let h = (self.0 ^ self.0 >> 13).wrapping_mul(0x85eb_ca6b);
        let h = h ^ h >> 16;
        (h as u64) << 32 | h as u64
    }
}

/// Every layout reachable from a start, with each one's fewest moves out (`dist`).
pub struct Cluster {
    shifts: Vec<u32>,
    states: Vec<u64>,
    adj: Vec<Vec<u32>>,
    dist: Vec<i32>,
    by_dist: Vec<Vec<usize>>,
    /// Layouts found (at most the cap).
    pub size: usize,
    /// More layouts than the cap: not explored to the end.
    pub big: bool,
    /// The fewest moves of the hardest layout; -1 when the red car can never get out.
    pub max_dist: i32,
}

impl Cluster {
    pub fn new(n: usize, vs: &[Vehicle], start: &[usize], walls: &[usize], cap: usize) -> Self {
        let shifts: Vec<u32> = (0..vs.len() as u32).map(|i| BITS * i).collect();
        let lanes: Vec<(Vec<u64>, usize, u32)> = vs
            .iter()
            .zip(&shifts)
            .map(|(v, &sh)| {
                let m = places(n, v);
                let last = m.len() - 1;
                (m, last, sh)
            })
            .collect();
        let wall = walls.iter().fold(0u64, |m, &w| m | 1 << w);
        let first = start
            .iter()
            .zip(&shifts)
            .fold(0u64, |s, (&p, &sh)| s + ((p as u64) << sh));
        let mut index: HashMap<u64, u32, BuildHasherDefault<LayoutHash>> = HashMap::default();
        index.insert(first, 0);
        let mut states = vec![first];
        let mut adj: Vec<Vec<u32>> = vec![];
        let mut q = 0;
        let mut big = false;
        while q < states.len() && !big {
            let s = states[q];
            let mut occ = wall;
            for (m, _, sh) in &lanes {
                occ |= m[(s >> sh & PLACE) as usize];
            }
            let mut row = vec![];
            for (m, last, sh) in &lanes {
                let p = (s >> sh & PLACE) as usize;
                let other = occ ^ m[p];
                let (mut lo, mut hi) = (p, p);
                while lo > 0 && other & m[lo - 1] == 0 {
                    lo -= 1;
                }
                while hi < *last && other & m[hi + 1] == 0 {
                    hi += 1;
                }
                if lo == hi {
                    continue;
                }
                let base = s - ((p as u64) << sh);
                for x in lo..=hi {
                    if x == p {
                        continue;
                    }
                    let nxt = base + ((x as u64) << sh);
                    let j = match index.get(&nxt) {
                        Some(&j) => j,
                        None => {
                            let j = states.len();
                            if j >= cap {
                                big = true;
                                break;
                            }
                            index.insert(nxt, j as u32);
                            states.push(nxt);
                            j as u32
                        }
                    };
                    row.push(j);
                }
                if big {
                    break;
                }
            }
            adj.push(row);
            q += 1;
        }
        let mut c = Cluster {
            shifts,
            size: states.len(),
            states,
            adj,
            dist: vec![],
            by_dist: vec![],
            big,
            max_dist: -1,
        };
        if big {
            return c;
        }
        let goal = (n - 2) as u64;
        let mut dist = vec![-1; c.states.len()];
        let mut frontier: Vec<usize> = (0..c.states.len())
            .filter(|&k| c.states[k] & PLACE == goal)
            .collect();
        for &k in &frontier {
            dist[k] = 0;
        }
        if !frontier.is_empty() {
            c.by_dist.push(frontier.clone());
        }
        while !frontier.is_empty() {
            let mut next = vec![];
            for &k in &frontier {
                for &j in &c.adj[k] {
                    let j = j as usize;
                    if dist[j] == -1 {
                        dist[j] = dist[k] + 1;
                        next.push(j);
                    }
                }
            }
            if !next.is_empty() {
                c.by_dist.push(next.clone());
            }
            frontier = next;
        }
        c.dist = dist;
        c.max_dist = c.by_dist.len() as i32 - 1;
        c
    }

    fn pick(&self, rng: &mut Rng, target: i32) -> usize {
        let at = target.clamp(0, self.by_dist.len() as i32 - 1) as usize;
        let pool = &self.by_dist[at];
        pool[rng.below(pool.len())]
    }

    /// Layout `k`: each vehicle's place along its lane.
    pub fn layout(&self, k: usize) -> Vec<usize> {
        self.shifts
            .iter()
            .map(|&sh| (self.states[k] >> sh & PLACE) as usize)
            .collect()
    }

    /// The fewest moves out from layout `k` (the start is 0); -1 when there is no way out.
    pub fn dist(&self, k: usize) -> i32 {
        self.dist[k]
    }

    /// The fewest slides out from layout `k`: [vehicle, where to].
    pub fn path(&self, mut k: usize) -> Vec<[usize; 2]> {
        let mut out = vec![];
        while self.dist[k] > 0 {
            let j = self.adj[k]
                .iter()
                .map(|&j| j as usize)
                .find(|&j| self.dist[j] == self.dist[k] - 1)
                .unwrap();
            let (a, b) = (self.layout(k), self.layout(j));
            let i = (0..a.len()).find(|&i| a[i] != b[i]).unwrap();
            out.push([i, b[i]]);
            k = j;
        }
        out
    }
}

/// The fewest slides that get the red car out from `start` (None: no way out, or more layouts
/// than `cap`).
pub fn solve(
    n: usize,
    vs: &[Vehicle],
    walls: &[usize],
    start: &[usize],
    cap: usize,
) -> Option<Vec<[usize; 2]>> {
    let c = Cluster::new(n, vs, start, walls, cap);
    (!c.big && c.dist(0) >= 0).then(|| c.path(0))
}

// ---------------------------------------------------------------- making a board

/// One more random vehicle in a free spot (never across on the exit row).
fn add_vehicle(
    rng: &mut Rng,
    n: usize,
    exit_row: usize,
    vs: &mut Vec<Vehicle>,
    pos: &mut Vec<usize>,
    trucks: f64,
    walls: &[usize],
) {
    let grid = occupied(n, vs, pos, walls);
    for _ in 0..60 {
        let across = rng.unit() < 0.5;
        let len = if rng.unit() < trucks { 3 } else { 2 };
        let line = rng.below(n);
        if across && line == exit_row {
            continue;
        }
        let p = rng.below(n - len + 1);
        let v = Vehicle { across, len, line };
        if (0..len).all(|k| grid[cell(n, &v, p + k)] == -1) {
            vs.push(v);
            pos.push(p);
            return;
        }
    }
}

fn random_layout(
    rng: &mut Rng,
    n: usize,
    exit_row: usize,
    count: usize,
    trucks: f64,
    walls: &[usize],
) -> (Vec<Vehicle>, Vec<usize>) {
    let mut vs = vec![Vehicle {
        across: true,
        len: 2,
        line: exit_row,
    }];
    let mut pos = vec![rng.below(n - 3)];
    for _ in 0..count * 3 {
        if vs.len() >= count {
            break;
        }
        add_vehicle(rng, n, exit_row, &mut vs, &mut pos, trucks, walls);
    }
    (vs, pos)
}

/// A board: its vehicles, their start places, roadblocks and the fewest slides out.
#[derive(Serialize, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    pub exit_row: usize,
    pub vehicles: Vec<Vehicle>,
    pub start: Vec<usize>,
    pub walls: Vec<usize>,
    /// The fewest moves; `solution` takes them.
    pub optimal: usize,
    pub solution: Vec<[usize; 2]>,
    /// A lighter layout than asked for (the walk found none).
    pub fallback: bool,
}

/// What a board aims for: the fewest moves wanted (lo to hi), and the search's layouts a vehicle
/// set may reach (cap) and may explore in all (budget).
#[derive(Clone, Copy)]
pub struct Aim {
    pub lo: i32,
    pub hi: i32,
    pub cap: usize,
    pub budget: usize,
}

/// A board of side `n` with about `vehicles` vehicles (on a 6 × 6), `trucks` of them 3 long and
/// `roadblocks` fixed blocks: the hardest layout the walk finds, else a lighter one.
pub fn make_board(
    rng: &mut Rng,
    n: usize,
    vehicles: usize,
    trucks: f64,
    aim: Aim,
    roadblocks: usize,
) -> Board {
    let exit_row = (n - 1) / 2;
    let most = n * n * 2 / 5;
    let want = ((vehicles * n * n) as f64 / 36.0).round() as usize;
    let want = want.min(most).max(3);
    let mut walls: Vec<usize> = vec![];
    for _ in 0..50 {
        if walls.len() >= roadblocks {
            break;
        }
        let (r, c) = (rng.below(n), rng.below(n));
        if r != exit_row && !walls.contains(&(r * n + c)) {
            walls.push(r * n + c);
        }
    }
    match walk(rng, n, exit_row, want, most, trucks, &walls, aim) {
        Some((vs, cluster)) => {
            let k = cluster.pick(rng, aim.hi);
            board(n, exit_row, vs, &cluster, k, walls, false)
        }
        None => fallback(rng, n, exit_row, want, trucks, walls, aim),
    }
}

/// A walk over layouts from a random one: a cluster too big gets a vehicle more, a stuck one a
/// vehicle less, else one is swapped, added or taken off. The hardest cluster seen, once one
/// reaches `aim.lo` or the budget is spent.
#[allow(clippy::too_many_arguments)]
fn walk(
    rng: &mut Rng,
    n: usize,
    exit_row: usize,
    want: usize,
    most: usize,
    trucks: f64,
    walls: &[usize],
    aim: Aim,
) -> Option<(Vec<Vehicle>, Cluster)> {
    let (mut vs, mut pos) = random_layout(rng, n, exit_row, want, trucks, walls);
    let mut best: Option<(Vec<Vehicle>, Cluster)> = None;
    let mut back: Vec<usize> = vec![];
    let mut cur_dist = -1;
    let mut budget = aim.budget as i64;
    let remove_one = |rng: &mut Rng, vs: &mut Vec<Vehicle>, pos: &mut Vec<usize>| {
        if vs.len() > 2 {
            let i = 1 + rng.below(vs.len() - 1);
            vs.remove(i);
            pos.remove(i);
        }
    };
    while budget > 0 {
        let cluster = Cluster::new(n, &vs, &pos, walls, aim.cap);
        budget -= cluster.size as i64;
        let (mut nvs, mut npos) = (vs.clone(), pos.clone());
        if cluster.big {
            if nvs.len() >= most {
                remove_one(rng, &mut nvs, &mut npos);
            }
            add_vehicle(rng, n, exit_row, &mut nvs, &mut npos, trucks, walls);
            (vs, pos) = (nvs, npos);
            continue;
        }
        if cluster.max_dist < 0 {
            // stuck: most often a vehicle down the exit row's far side
            let blockers: Vec<usize> = (1..nvs.len())
                .filter(|&i| {
                    let v = nvs[i];
                    !v.across
                        && v.line > npos[0] + 1
                        && npos[i] <= exit_row
                        && exit_row < npos[i] + v.len
                })
                .collect();
            if !blockers.is_empty() && rng.unit() < 0.7 {
                let i = blockers[rng.below(blockers.len())];
                nvs.remove(i);
                npos.remove(i);
            } else {
                remove_one(rng, &mut nvs, &mut npos);
            }
            if nvs.len() + 2 < want {
                add_vehicle(rng, n, exit_row, &mut nvs, &mut npos, trucks, walls);
            }
            (vs, pos) = (nvs, npos);
            continue;
        }
        let hardest = cluster.layout(cluster.pick(rng, cluster.max_dist));
        let max_dist = cluster.max_dist;
        if best.as_ref().is_none_or(|b| max_dist > b.1.max_dist) {
            best = Some((vs.clone(), cluster));
            back = hardest.clone();
        }
        let (best_vs, best_c) = best.as_ref().unwrap();
        if best_c.max_dist >= aim.lo {
            break;
        }
        if max_dist + 1 < cur_dist {
            // much easier than before: back to the best
            vs = best_vs.clone();
            pos = back.clone();
            cur_dist = best_c.max_dist;
        } else {
            cur_dist = max_dist;
            pos = hardest;
        }
        let (mut nvs, mut npos) = (vs.clone(), pos.clone());
        let x = rng.unit();
        if x < 0.6 || nvs.len() >= want + 2 {
            remove_one(rng, &mut nvs, &mut npos);
            add_vehicle(rng, n, exit_row, &mut nvs, &mut npos, trucks, walls);
        } else if x < 0.8 && nvs.len() + 2 > want {
            remove_one(rng, &mut nvs, &mut npos);
        } else {
            add_vehicle(rng, n, exit_row, &mut nvs, &mut npos, trucks, walls);
        }
        (vs, pos) = (nvs, npos);
    }
    best
}

fn board(
    n: usize,
    exit_row: usize,
    vehicles: Vec<Vehicle>,
    cluster: &Cluster,
    k: usize,
    mut walls: Vec<usize>,
    fallback: bool,
) -> Board {
    let solution = cluster.path(k);
    walls.sort();
    Board {
        size: n,
        exit_row,
        vehicles,
        start: cluster.layout(k),
        walls,
        optimal: solution.len(),
        solution,
        fallback,
    }
}

/// Lighter random layouts until one is solvable; the red car alone at worst.
fn fallback(
    rng: &mut Rng,
    n: usize,
    exit_row: usize,
    want: usize,
    trucks: f64,
    walls: Vec<usize>,
    aim: Aim,
) -> Board {
    for t in 0..16 {
        let count = want.saturating_sub(2 + t / 2).max(2);
        let (vs, pos) = random_layout(rng, n, exit_row, count, trucks, &walls);
        let cluster = Cluster::new(n, &vs, &pos, &walls, 3000);
        if !cluster.big && cluster.max_dist >= aim.lo.min(3) {
            let k = cluster.pick(rng, cluster.max_dist.min(aim.hi));
            return board(n, exit_row, vs, &cluster, k, walls, true);
        }
    }
    let red = vec![Vehicle {
        across: true,
        len: 2,
        line: exit_row,
    }];
    let cluster = Cluster::new(n, &red, &[0], &walls, 10);
    board(n, exit_row, red, &cluster, 0, walls, true)
}

// ---------------------------------------------------------------- the log

/// Slides as a log: a vehicle's letter (a = the red car) and where to; "-" an undo, "*" a reset.
pub fn encode(slides: &[[usize; 2]]) -> String {
    slides
        .iter()
        .map(|&[i, to]| format!("{}{to}", (b'a' + i as u8) as char))
        .collect()
}

enum Token {
    Slide(usize, usize),
    Undo,
    Reset,
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let t = text.as_bytes();
    if text.chars().count() > MAX_LOG {
        return None;
    }
    let mut out = vec![];
    let mut k = 0;
    while k < t.len() {
        match t[k] {
            UNDO => out.push(Token::Undo),
            RESET => out.push(Token::Reset),
            ch @ b'a'..=b'z' if k + 1 < t.len() && t[k + 1].is_ascii_digit() => {
                out.push(Token::Slide(
                    (ch - b'a') as usize,
                    (t[k + 1] - b'0') as usize,
                ));
                k += 1;
            }
            _ => return None,
        }
        k += 1;
    }
    Some(out)
}

/// A log played from the start.
#[derive(Serialize, Debug, PartialEq)]
pub struct Replay {
    /// Each vehicle's place now.
    pub pos: Vec<usize>,
    /// The red car is out.
    pub out: bool,
    pub moves: usize,
}

/// The log played from the start; None when a step is illegal (a slide through another vehicle,
/// an undo with none or not allowed). Sliding the vehicle just moved again is the same move, and
/// back where it was takes the move back; undo and reset never give a move back. Steps after the
/// red car is out don't count.
pub fn replay(
    n: usize,
    vs: &[Vehicle],
    walls: &[usize],
    start: &[usize],
    log: &str,
    undo: bool,
) -> Option<Replay> {
    let mut pos = start.to_vec();
    let mut history: Vec<(usize, usize)> = vec![];
    let mut last: Option<usize> = None;
    let mut moves = 0usize;
    for token in tokens(log)? {
        match token {
            Token::Reset => {
                pos = start.to_vec();
                history.clear();
                last = None;
            }
            Token::Undo => {
                if !undo {
                    return None;
                }
                let (j, from) = history.pop()?;
                pos[j] = from;
                last = None;
            }
            Token::Slide(i, to) => {
                pos = slide(n, vs, walls, &pos, i, to).map(|mut after| {
                    after[i] = pos[i]; // the place before, for the history
                    after
                })?;
                if history.last().is_some_and(|h| h.0 == i) && last == Some(i) {
                    if history.last().unwrap().1 == to {
                        history.pop();
                        moves -= 1;
                        last = None;
                    }
                } else {
                    history.push((i, pos[i]));
                    moves += 1;
                    last = Some(i);
                }
                pos[i] = to;
                if i == 0 && to == n - 2 {
                    return Some(Replay {
                        pos,
                        out: true,
                        moves,
                    });
                }
            }
        }
    }
    Some(Replay {
        pos,
        out: false,
        moves,
    })
}

// ---------------------------------------------------------------- levels

/// A level's (vehicles on a 6 × 6, share of trucks, roadblocks, the aim), from 1: the server's
/// easy, medium, hard and expert boards, easiest first (expert from 16 moves, not 18: few
/// searches a phone can afford reach 18).
fn level_row(level: u32) -> (usize, f64, usize, Aim) {
    let easy = Aim {
        lo: 3,
        hi: 6,
        cap: 4000,
        budget: 45_000,
    };
    let medium = Aim {
        lo: 7,
        hi: 11,
        ..easy
    };
    let hard = Aim {
        lo: 12,
        hi: 17,
        cap: 8000,
        budget: 100_000,
    };
    let expert = Aim {
        lo: 16,
        hi: 60,
        cap: 8000,
        budget: 120_000,
    };
    match level {
        0..=6 => (12, 0.25, 0, easy),
        7..=18 => (12, 0.25, 0, medium),
        19..=30 => (12, 0.25, 0, hard),
        31..=35 => (12, 0.25, 1, hard),
        36..=45 => (12, 0.3, 0, expert),
        _ => (13, 0.3, 1, expert),
    }
}

/// A board as hard as level `like`'s: drawn once more (the harder kept) when the walk falls short
/// of the fewest moves aimed for. Every draw is a search of up to 120,000 layouts: kept few for
/// the phones.
fn make(rng: &mut Rng, like: u32) -> Board {
    let (vehicles, trucks, roadblocks, aim) = level_row(like);
    let mut best: Option<Board> = None;
    for _ in 0..2 {
        let b = make_board(rng, 6, vehicles, trucks, aim, roadblocks);
        let rank = |b: &Board| (!b.fallback, b.optimal);
        if best.as_ref().is_none_or(|x| rank(&b) > rank(x)) {
            best = Some(b);
        }
        let b = best.as_ref().unwrap();
        if !b.fallback && b.optimal as i32 >= aim.lo {
            break;
        }
    }
    best.unwrap()
}

/// A level's board; its par is `optimal`.
pub fn level(level: u32) -> Board {
    make(&mut Rng::for_level("unjam", level), level)
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Board {
    make(&mut Rng::for_level("unjam.daily", day), like)
}

/// Stars for a board cleared in `moves`: as Tube Sort's, against the fewest moves.
pub fn stars(optimal: usize, moves: usize) -> u8 {
    crate::tube_sort::stars(optimal, moves)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Beirut Traffic: `beirut_traffic.*`; this file's `unjam.*` calls are Mossgrid's)

use crate::game::{Game, floor, issue, serve};
use serde_json::{Value, json};

/// The least time a person takes a move (La Promo's `MS_PER_MOVE`).
const MS_PER_MOVE: i64 = 600;
/// A log goes in strings of this many characters at most.
const CHUNK: usize = 100;

/// La Promo's settings that make a board and the rules of its play (the points and the clock stay
/// with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `easy`, `medium`, `hard` or `expert`: the fewest moves the puzzle needs.
    pub difficulty: String,
    pub size: usize,
    pub vehicles: usize,
    pub trucks_pct: usize,
    pub roadblocks: usize,
    /// The fewest moves shows while playing.
    pub show_optimal: bool,
    /// Undo puts a vehicle back, but its move still counts.
    pub undo: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            difficulty: "medium".into(),
            size: 6,
            vehicles: 12,
            trucks_pct: 25,
            roadblocks: 0,
            show_optimal: true,
            undo: true,
        }
    }
}

/// The fewest moves each difficulty aims for, and its search (La Promo's `LEVELS` and `SEARCH`).
fn aim_of(difficulty: &str) -> Option<Aim> {
    let (lo, hi, cap, budget) = match difficulty {
        "easy" => (3, 6, 4000, 45_000),
        "medium" => (7, 11, 4000, 45_000),
        "hard" => (12, 17, 8000, 100_000),
        "expert" => (18, 60, 8000, 120_000),
        _ => return None,
    };
    Some(Aim {
        lo,
        hi,
        cap,
        budget,
    })
}

/// The day's board as La Promo's content has it (vehicles `[across, length, line]`, the solution
/// as a log in strings of 100 characters), with the settings the rules and the checks read.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub exit_row: usize,
    pub vehicles: Vec<[usize; 3]>,
    pub start: Vec<usize>,
    pub walls: Vec<usize>,
    pub optimal: usize,
    pub solution: Vec<String>,
    #[serde(default)]
    pub fallback: bool,
    pub undo: bool,
    pub show_optimal: bool,
    pub difficulty: String,
}

impl Day {
    fn vehicles(&self) -> Vec<Vehicle> {
        self.vehicles
            .iter()
            .map(|&[a, len, line]| Vehicle {
                across: a != 0,
                len,
                line,
            })
            .collect()
    }
}

/// The log the player has sent (`log`) and the moves of the logs that started over before it
/// (`carried`): starting again never wipes the moves made.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct State {
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub carried: usize,
}

pub struct BeirutTraffic;

/// A log's answer strings as one text; None when it isn't a list of texts or is too long (a
/// value that isn't a list is an empty log).
fn log_text(answers: &Value) -> Option<String> {
    let parts: &[Value] = answers.as_array().map_or(&[], Vec::as_slice);
    let text: Option<String> = parts.iter().map(|p| p.as_str()).collect();
    text.filter(|t| t.chars().count() <= MAX_LOG)
}

/// The log played from the start: `(out, moves)`, None when it isn't a log or a step is illegal.
fn played(d: &Day, answers: &Value) -> Option<(bool, usize)> {
    let text = log_text(answers)?;
    let r = replay(d.size, &d.vehicles(), &d.walls, &d.start, &text, d.undo)?;
    Some((r.out, r.moves))
}

/// A save's or the submit's log against the one saved before: a log that starts over keeps the
/// earlier log's moves (`carried`).
fn check_moves(d: &Day, s: &State, answers: &Value) -> State {
    let Some(text) = log_text(answers) else {
        return s.clone();
    };
    if s.log.starts_with(&text) {
        return s.clone(); // nothing new, or an older save arriving late
    }
    if text.starts_with(&s.log) {
        return State {
            log: text,
            ..s.clone()
        };
    }
    let before = played(d, &json!([s.log]));
    State {
        log: text,
        carried: s.carried + before.map_or(0, |b| b.1),
    }
}

/// What a log makes of the board, as La Promo's `score` reads it: `valid` (a log of legal steps),
/// `solved` (the red car is out), the `moves` made (the log's and the `carried` ones) against the
/// board's `optimal`.
fn judge(d: &Day, s: &State, answers: &Value) -> Value {
    let found = played(d, answers);
    json!({"valid": found.is_some(), "solved": found.is_some_and(|p| p.0),
           "moves": found.map_or(0, |p| p.1 + s.carried), "carried": s.carried,
           "optimal": d.optimal})
}

impl Game for BeirutTraffic {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        let aim = aim_of(&s.difficulty).ok_or("difficulty is easy, medium, hard or expert")?;
        if !(5..=6).contains(&s.size)
            || !(6..=15).contains(&s.vehicles)
            || s.trucks_pct > 60
            || s.roadblocks > 4
        {
            return Err(
                "size 5 to 6, vehicles 6 to 15, trucks_pct 0 to 60, roadblocks 0 to 4".into(),
            );
        }
        let b = make_board(
            &mut Rng::new(seed),
            s.size,
            s.vehicles,
            s.trucks_pct as f64 / 100.0,
            aim,
            s.roadblocks,
        );
        let log = encode(&b.solution);
        let chars: Vec<char> = log.chars().collect();
        Ok(Day {
            size: b.size,
            exit_row: b.exit_row,
            vehicles: b
                .vehicles
                .iter()
                .map(|v| [usize::from(v.across), v.len, v.line])
                .collect(),
            start: b.start,
            walls: b.walls,
            optimal: b.optimal,
            solution: chars
                .chunks(CHUNK)
                .map(|c| c.iter().collect::<String>())
                .collect(),
            fallback: b.fallback,
            undo: s.undo,
            show_optimal: s.show_optimal,
            difficulty: s.difficulty.clone(),
        })
    }

    fn fits(d: &Day, _state: Option<&State>) -> bool {
        let n = d.size;
        let vs = d.vehicles();
        (4..=8).contains(&n)
            && (1..=MAX_VEHICLES).contains(&vs.len())
            && vs[0].across
            && vs[0].len == 2
            && d.start.len() == vs.len()
            && vs
                .iter()
                .zip(&d.start)
                .all(|(v, &p)| (1..=n).contains(&v.len) && v.line < n && p + v.len <= n)
            && d.walls.iter().all(|&w| w < n * n)
    }

    fn start(_d: &Day) -> State {
        State::default()
    }

    /// The board as it starts (anyone sees it) and, when the day shows it, the fewest moves;
    /// never the way out.
    fn view(d: &Day, _s: &State) -> Value {
        let mut view = json!({"size": d.size, "exit_row": d.exit_row, "vehicles": d.vehicles,
                              "start": d.start, "walls": d.walls});
        if d.show_optimal {
            view["optimal"] = json!(d.optimal);
        }
        view
    }

    /// The log handed in (a list of strings: each slide is a vehicle's letter, `a` the red car,
    /// and where to; `-` an undo, `*` a reset), as the submit reads it: `valid`, `solved`, the
    /// `moves` and the board's `optimal`. The logs saved before come in `state` (`{log,
    /// carried}`): a log that starts over keeps the earlier one's moves (`carried`); the answer
    /// carries the `state` after this log.
    fn check(d: &Day, answers: &Value, args: &Value) -> Option<Value> {
        let before = crate::game::state_arg::<State>(args).unwrap_or_default();
        let s = check_moves(d, &before, answers);
        let mut out = judge(d, &s, answers);
        out["state"] = json!(s);
        Some(out)
    }

    fn result(d: &Day, s: &State) -> Value {
        judge(d, s, &json!([s.log]))
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"optimal": d.optimal, "solution": d.solution})
    }

    /// The fewest slides found from the board alone, as a log, and how many (null when there is
    /// no way out or the search is too big).
    fn solve(d: &Day) -> Option<Value> {
        let found = solve(d.size, &d.vehicles(), &d.walls, &d.start, 200_000);
        Some(json!({"solution": found.as_ref().map(|f| encode(f)),
                    "moves": found.as_ref().map(Vec::len)}))
    }

    /// `min_time_ms`: 600 ms a move of the fewest.
    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        Some(floor(d.optimal as i64 * MS_PER_MOVE))
    }

    fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
        let lo = aim_of(&d.difficulty).map_or(0, |a| a.lo);
        Some(if d.fallback || (d.optimal as i32) < lo {
            vec![issue(
                "easier",
                "warn",
                &format!(
                    "This day's board takes {} moves, under the {} level's {}.",
                    d.optimal, d.difficulty, lo
                ),
            )]
        } else {
            vec![]
        })
    }
}

/// Every `beirut_traffic.*` call of the contract.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<BeirutTraffic>(name, args)
}
