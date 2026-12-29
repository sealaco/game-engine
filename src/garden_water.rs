//! Garden Water: a hillside in terraces seen from above. A spring on the top terrace gives `drops`; dig channels (no more
//! than `budget` squares) and the water runs from the spring into every dug square beside it that is lower, and on from
//! each dug square the same way, sharing its drops equally. Level ground doesn't flow. A drop that can't be shared stays
//! as a puddle. Each plant (a square it can reach) needs exactly its drops. Every level has one way to dig.

use crate::rng::Rng;
use serde::Serialize;

/// The spring's terrace; the rest of the hill is 0 to `TOP`.
pub const SPRING_HEIGHT: u8 = 8;
const TOP: i64 = 7;
/// What a search tries before it gives up on a hill.
const SEARCH_NODES: u32 = 1_500_000;
/// Hills tried for a level before the last good one is taken.
const TRIES: usize = 6000;
/// The numbers of drops a spring gives, in the order tried (small first: the fewer, the plainer).
const DROPS: [u32; 14] = [2, 3, 4, 5, 6, 8, 9, 10, 12, 16, 18, 24, 30, 36];
/// A spring gives no more drops than this where it can be helped (the first levels, fewer).
const PLAIN_DROPS: u32 = 12;

pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// Each square's terrace, row by row.
    pub heights: Vec<u8>,
    pub spring: usize,
    pub drops: u32,
    /// The squares of the plants, and the drops each needs.
    pub plants: Vec<usize>,
    pub need: Vec<u32>,
    /// The most squares that may be dug.
    pub budget: usize,
    /// The squares to dig (the only way).
    pub solution: Vec<usize>,
    /// The search gave up: the level may have more than one way.
    pub fallback: bool,
}

fn neighbours(cols: usize, rows: usize, c: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (c % cols, c / cols);
    [(x > 0).then(|| c - 1), (x + 1 < cols).then(|| c + 1), (y > 0).then(|| c - cols), (y + 1 < rows).then(|| c + cols)].into_iter().flatten()
}

/// The hill's slopes, ready for running water: each square's lower neighbours, and the squares from the highest down.
struct Hill {
    lower: Vec<Vec<usize>>,
    order: Vec<usize>,
    plant_of: Vec<Option<usize>>,
}

impl Hill {
    fn new(p: &Puzzle) -> Self {
        let lower = (0..p.heights.len()).map(|c| neighbours(p.cols, p.rows, c).filter(|&n| p.heights[n] < p.heights[c]).collect()).collect();
        let mut order: Vec<usize> = (0..p.heights.len()).collect();
        order.sort_by_key(|&c| std::cmp::Reverse(p.heights[c]));
        let mut plant_of = vec![None; p.heights.len()];
        p.plants.iter().enumerate().for_each(|(i, &c)| plant_of[c] = Some(i));
        Hill { lower, order, plant_of }
    }

    /// Where the water goes with the squares `dug[c]` dug: the drops reaching each square, the puddle left in it, and
    /// what each plant got.
    fn run(&self, p: &Puzzle, dug: &[bool]) -> Flow {
        let mut flow = Flow { water: vec![0; p.heights.len()], puddle: vec![0; p.heights.len()], got: vec![0; p.plants.len()] };
        flow.water[p.spring] = p.drops;
        for &c in &self.order {
            let k = flow.water[c];
            if k == 0 {
                continue;
            }
            if let Some(i) = self.plant_of[c] {
                flow.got[i] = k;
                continue;
            }
            let onward: Vec<usize> = self.lower[c].iter().copied().filter(|&n| dug[n] || self.plant_of[n].is_some()).collect();
            if onward.is_empty() {
                flow.puddle[c] = k;
                continue;
            }
            let share = k / onward.len() as u32;
            flow.puddle[c] = k - share * onward.len() as u32;
            onward.iter().for_each(|&n| flow.water[n] += share);
        }
        flow
    }
}

#[derive(Serialize)]
pub struct Flow {
    /// The drops that reach each square (a plant's: what it gets).
    pub water: Vec<u32>,
    /// The drops left standing in each square that can't share them.
    pub puddle: Vec<u32>,
    /// The drops each plant gets.
    pub got: Vec<u32>,
}

#[derive(Serialize)]
pub struct Check {
    #[serde(flatten)]
    pub flow: Flow,
    /// How many squares are dug.
    pub dug: usize,
    pub solved: bool,
}

fn dug_flags(p: &Puzzle, dug: &[usize]) -> Vec<bool> {
    let n = p.heights.len();
    let mut flags = vec![false; n];
    for &c in dug.iter().filter(|&&c| c < n && c != p.spring && !p.plants.contains(&c)) {
        flags[c] = true;
    }
    flags
}

/// What the squares `dug` do: the water in each, and whether every plant has exactly its drops with no more dug than the budget.
pub fn check(p: &Puzzle, dug: &[usize]) -> Check {
    let flags = dug_flags(p, dug);
    let flow = Hill::new(p).run(p, &flags);
    let count = flags.iter().filter(|&&d| d).count();
    let solved = count <= p.budget && flow.got == p.need && flow.puddle.iter().all(|&k| k == 0);
    Check { flow, dug: count, solved }
}

#[derive(Serialize)]
pub struct Hint {
    pub cell: usize,
    /// The square is wrong: fill it in again. Otherwise dig it.
    pub lift: bool,
    /// The plant (its place in `plants`) the water of a square to dig goes on to feed.
    pub plant: usize,
}

/// One step: a dug square that is not in the way, else the highest square still to dig (water already comes to it), and
/// the plant it feeds. None once solved.
pub fn hint(p: &Puzzle, dug: &[usize]) -> Option<Hint> {
    let flags = dug_flags(p, dug);
    let hill = Hill::new(p);
    let wrong = hill.order.iter().copied().find(|&c| flags[c] && !p.solution.contains(&c));
    if let Some(cell) = wrong {
        return Some(Hint { cell, lift: true, plant: 0 });
    }
    let cell = hill.order.iter().copied().find(|&c| p.solution.contains(&c) && !flags[c])?;
    // down the solution's slopes to the first plant
    let mut at = cell;
    let plant = loop {
        if let Some(i) = hill.plant_of[at] {
            break i;
        }
        at = *hill.lower[at].iter().find(|&&n| p.solution.contains(&n) || hill.plant_of[n].is_some())?;
    };
    Some(Hint { cell, lift: false, plant })
}

// ---------------------------------------------------------------- the one way

/// The ways to dig at most `p.budget` squares (each reached by water from the spring) that give every plant its drops: 0, 1,
/// or 2 for more than one. None when the search gave up.
pub fn ways(p: &Puzzle) -> Option<usize> {
    let hill = Hill::new(p);
    let low = hill.lower.iter().map(|l| l.iter().fold(0, |m, &n| m | 1u64 << n)).collect::<Vec<u64>>();
    let plants = p.plants.iter().fold(0u64, |m, &c| m | 1 << c);
    let first = low[p.spring];
    let mut search = Search { p, hill: &hill, low, plants, dug: vec![false; p.heights.len()], found: 0, nodes: 0 };
    search.dig(0, first, 0).then_some(search.found)
}

struct Search<'a> {
    p: &'a Puzzle,
    hill: &'a Hill,
    /// Each square's lower neighbours, as a mask.
    low: Vec<u64>,
    plants: u64,
    dug: Vec<bool>,
    found: usize,
    nodes: u32,
}

impl Search<'_> {
    /// Every set of dug squares that water reaches, once each: `reach` is the squares that may be dug next, `passed` those
    /// already left out in this branch or dug. False when out of nodes. Stops at a second way.
    fn dig(&mut self, count: usize, reach: u64, passed: u64) -> bool {
        self.nodes += 1;
        if self.nodes > SEARCH_NODES {
            return false;
        }
        let flow = self.hill.run(self.p, &self.dug);
        if flow.got == self.p.need && flow.puddle.iter().all(|&k| k == 0) {
            self.found += 1;
        }
        if count == self.p.budget || self.found > 1 {
            return true;
        }
        let (mut left, mut next) = (passed, reach & !passed & !self.plants);
        while next != 0 {
            let c = next.trailing_zeros() as usize;
            next &= next - 1;
            self.dug[c] = true;
            let ok = self.dig(count + 1, reach | self.low[c], left | 1 << c);
            self.dug[c] = false;
            if !ok || self.found > 1 {
                return ok;
            }
            left |= 1 << c;
        }
        true
    }
}

// ---------------------------------------------------------------- making levels

/// A level's board, plants and squares to dig: easy to hard over the 100.
struct Shape {
    cols: usize,
    rows: usize,
    plants: usize,
    digs: usize,
    /// The drops the spring gives, if it can be helped.
    drops: u32,
    /// How rough the ground is (terrace steps up and down against the slope).
    rough: f64,
}

fn shape(level: u32) -> Shape {
    let i = level.clamp(1, 100) as usize - 1;
    let plants = if i == 0 { 1 } else { 2 + i * 3 / 99 };
    Shape { cols: 5 + (i >= 25) as usize + (i >= 60) as usize, rows: 6 + i * 3 / 99, plants, digs: plants + 1 + i * 6 / 99, drops: (3 + i as u32 / 6).min(PLAIN_DROPS), rough: 0.6 + i as f64 * 0.012 }
}

/// A hill: the slope down from the spring's top row in terraces, with the ground heaving a little (blurred, so each terrace is a patch).
fn hill(rng: &mut Rng, s: &Shape) -> (Vec<u8>, usize) {
    let (cols, rows) = (s.cols, s.rows);
    let noise: Vec<f64> = (0..cols * rows).map(|_| rng.unit() - 0.5).collect();
    let blurred = |c: usize| {
        let near: Vec<f64> = neighbours(cols, rows, c).map(|n| noise[n]).collect();
        (noise[c] * 2.0 + near.iter().sum::<f64>()) / (2.0 + near.len() as f64)
    };
    let mut heights: Vec<u8> = (0..cols * rows)
        .map(|c| {
            let slope = (rows - 1 - c / cols) as f64 * TOP as f64 / (rows - 1) as f64;
            (slope + blurred(c) * s.rough * 8.0).round().clamp(0.0, TOP as f64) as u8
        })
        .collect();
    let spring = rng.below(cols);
    heights[spring] = SPRING_HEIGHT;
    (heights, spring)
}

/// A random downhill tree of water from the spring: its squares, with `plants` ends and `digs` squares between.
fn channels(rng: &mut Rng, p: &Puzzle, s: &Shape) -> Option<Vec<usize>> {
    let hill = Hill::new(p);
    let mut made = vec![p.spring];
    for _ in 0..4 * (s.digs + s.plants) {
        let from = made[rng.below(made.len())];
        let open: Vec<usize> = hill.lower[from].iter().copied().filter(|n| !made.contains(n)).collect();
        if open.is_empty() {
            continue;
        }
        made.push(open[rng.below(open.len())]);
        let ends = made.iter().filter(|&&c| c != p.spring && hill.lower[c].iter().all(|n| !made.contains(n))).count();
        let digs = made.len() - 1 - ends;
        if digs > s.digs || ends > s.plants {
            return None;
        }
        if digs == s.digs && ends == s.plants {
            return Some(made);
        }
    }
    None
}

/// A hill, a spring's drops and plants from one try: only when the water shares out whole (in a plain number of drops, unless
/// `any`). `fallback` when the way found is not known to be the only one.
fn attempt(rng: &mut Rng, s: &Shape, any: bool) -> Option<Puzzle> {
    let (heights, spring) = hill(rng, s);
    let mut p = Puzzle { cols: s.cols, rows: s.rows, heights, spring, drops: 0, plants: vec![], need: vec![], budget: s.digs, solution: vec![], fallback: false };
    let tree = channels(rng, &p, s)?;
    let slopes = Hill::new(&p);
    p.plants = tree.iter().copied().filter(|&c| c != spring && slopes.lower[c].iter().all(|n| !tree.contains(n))).collect();
    p.solution = tree.iter().copied().filter(|&c| c != spring && !p.plants.contains(&c)).collect();
    p.solution.sort();
    let dug = dug_flags(&p, &p.solution);
    let hill = Hill::new(&p);
    // the numbers of drops that share out whole with every plant watered: a plain one at random, else the smallest
    let fits: Vec<u32> = DROPS
        .iter()
        .copied()
        .filter(|&n| {
            p.drops = n;
            let flow = hill.run(&p, &dug);
            flow.puddle.iter().all(|&k| k == 0) && flow.got.iter().all(|&k| k > 0)
        })
        .collect();
    let plain: Vec<u32> = fits.iter().copied().filter(|&n| n <= s.drops).collect();
    p.drops = if !plain.is_empty() { plain[rng.below(plain.len())] } else if any { *fits.first()? } else { return None };
    p.need = hill.run(&p, &dug).got;
    p.fallback = ways(&p) != Some(1);
    Some(p)
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let s = shape(level);
    let mut tried = 0;
    let p = loop {
        tried += 1;
        if let Some(p) = attempt(rng, &s, tried > TRIES / 2) {
            if !p.fallback || tried >= TRIES {
                break p;
            }
        }
    };
    (p, 20 + 10 * s.digs as u32)
}

/// Level 1 to 100.
pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("garden_water", level), level)
}
