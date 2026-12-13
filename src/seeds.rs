//! Seeds (LaPromo's Cedars): one seed in every row, column and colour, and no two seeds touch, not
//! even at a corner. Exactly one solution. The same rules as the server's
//! `apps/api/app/games/crowns/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;
use std::collections::HashMap;

/// Search states one puzzle may take, all its searches together.
const BUILD_BUDGET: usize = 1_000_000;
const SEEN: usize = 4; // solutions counted while a map is reshaped
const MOVES_PER_TRY: usize = 30;
const MIN_COLOUR: usize = 2; // a colour of one cell would be a seed given away
const OTHER_SHAPES: usize = 20;
const THIN_SIMPLE: f64 = 0.35;
const THIN_TRICKY: f64 = 0.6;

/// Colour shapes: blocky, mixed, or thin snakes.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Simple,
    Mixed,
    Tricky,
}

/// The cells next to each cell: above, left, right, below.
fn neighbours(size: usize) -> Vec<Vec<usize>> {
    (0..size * size)
        .map(|k| {
            let (r, c) = ((k / size) as isize, (k % size) as isize);
            [(r - 1, c), (r, c - 1), (r, c + 1), (r + 1, c)]
                .into_iter()
                .filter(|&(r, c)| r >= 0 && c >= 0 && (r as usize) < size && (c as usize) < size)
                .map(|(r, c)| r as usize * size + c as usize)
                .collect()
        })
        .collect()
}

/// For each cell, the cells a seed there rules out by its row, column and touch.
fn ruled_out(size: usize) -> Vec<u128> {
    (0..size * size)
        .map(|k| {
            let (r, c) = (k / size, k % size);
            let mut bits = 0u128;
            for o in 0..size * size {
                let (or, oc) = (o / size, o % size);
                if or == r || oc == c || (or.abs_diff(r) <= 1 && oc.abs_diff(c) <= 1) {
                    bits |= 1 << o;
                }
            }
            bits
        })
        .collect()
}

/// Whether a seed on `cell` breaks a rule with the other `seeds`: one in its row, column or
/// colour, or touching it.
pub fn breaks_rule(size: usize, regions: &[usize], seeds: &[usize], cell: usize) -> bool {
    let ruled = ruled_out(size)[cell];
    seeds
        .iter()
        .any(|&o| o != cell && (ruled >> o & 1 == 1 || regions[o] == regions[cell]))
}

/// One seed in every row, column and colour, none touching.
pub fn is_solved(size: usize, regions: &[usize], seeds: &[usize]) -> bool {
    let distinct = |f: &dyn Fn(usize) -> usize| {
        let mut v: Vec<usize> = seeds.iter().map(|&k| f(k)).collect();
        v.sort();
        v.dedup();
        v.len()
    };
    let one_each = seeds.len() == size
        && distinct(&|k| k / size) == size
        && distinct(&|k| k % size) == size
        && distinct(&|k| regions[k]) == size;
    one_each && !seeds.iter().any(|&k| breaks_rule(size, regions, seeds, k))
}

struct OverBudget;

/// Up to `limit` solutions of a colour map, each as its seed cells in order; a seed goes in each
/// colour, the colour with the fewest free cells first.
pub fn solutions(size: usize, regions: &[usize], limit: usize) -> Vec<Vec<usize>> {
    let mut left = usize::MAX;
    solutions_within(size, regions, limit, &mut left).unwrap_or_default()
}

fn solutions_within(
    size: usize,
    regions: &[usize],
    limit: usize,
    budget: &mut usize,
) -> Result<Vec<Vec<usize>>, OverBudget> {
    let ruled = ruled_out(size);
    let mut colour = vec![0u128; size];
    for (k, &r) in regions.iter().enumerate() {
        colour[r] |= 1 << k;
    }
    struct Search<'a> {
        ruled: &'a [u128],
        colour: &'a [u128],
        limit: usize,
        found: Vec<Vec<usize>>,
        seeds: Vec<usize>,
        budget: &'a mut usize,
    }
    impl Search<'_> {
        fn place(&mut self, free: u128, todo: &[usize]) -> Result<(), OverBudget> {
            if *self.budget == 0 {
                return Err(OverBudget);
            }
            *self.budget -= 1;
            if todo.is_empty() {
                let mut s = self.seeds.clone();
                s.sort();
                self.found.push(s);
                return Ok(());
            }
            let mut region = todo[0];
            for &r in todo {
                if (self.colour[r] & free).count_ones() < (self.colour[region] & free).count_ones()
                {
                    region = r;
                }
            }
            let others: Vec<usize> = todo.iter().copied().filter(|&r| r != region).collect();
            let mut bits = self.colour[region] & free;
            while bits != 0 {
                let cell = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                self.seeds.push(cell);
                self.place(free & !self.ruled[cell], &others)?;
                self.seeds.pop();
                if self.found.len() >= self.limit {
                    return Ok(());
                }
            }
            Ok(())
        }
    }
    let all = if size * size == 128 {
        u128::MAX
    } else {
        (1u128 << (size * size)) - 1
    };
    let todo: Vec<usize> = (0..size).collect();
    let mut s = Search {
        ruled: &ruled,
        colour: &colour,
        limit,
        found: vec![],
        seeds: vec![],
        budget,
    };
    s.place(all, &todo)?;
    Ok(s.found)
}

// ---------------------------------------------------------------- making a puzzle

fn layout(rng: &mut Rng, size: usize) -> Vec<usize> {
    fn place(rng: &mut Rng, cols: &mut Vec<usize>, size: usize) -> bool {
        if cols.len() == size {
            return true;
        }
        let mut options: Vec<usize> = (0..size)
            .filter(|c| !cols.contains(c) && cols.last().is_none_or(|&p| p.abs_diff(*c) > 1))
            .collect();
        rng.shuffle(&mut options);
        for col in options {
            cols.push(col);
            if place(rng, cols, size) {
                return true;
            }
            cols.pop();
        }
        false
    }
    let mut cols = vec![];
    place(rng, &mut cols, size);
    cols.iter()
        .enumerate()
        .map(|(r, &c)| r * size + c)
        .collect()
}

fn blobs(rng: &mut Rng, size: usize, seeds: &[usize]) -> Vec<usize> {
    let near = neighbours(size);
    let none = usize::MAX;
    let mut regions = vec![none; size * size];
    for (r, &s) in seeds.iter().enumerate() {
        regions[s] = r;
    }
    let mut ring: Vec<usize> = seeds.to_vec();
    while !ring.is_empty() {
        rng.shuffle(&mut ring);
        let mut claims: Vec<(usize, usize)> = vec![];
        for &cell in &ring {
            for &n in &near[cell] {
                if regions[n] == none && !claims.iter().any(|&(c, _)| c == n) {
                    claims.push((n, regions[cell]));
                }
            }
        }
        for &(c, r) in &claims {
            regions[c] = r;
        }
        ring = claims.into_iter().map(|(c, _)| c).collect();
    }
    regions
}

fn patches(rng: &mut Rng, size: usize, seeds: &[usize]) -> Vec<usize> {
    let near = neighbours(size);
    let none = usize::MAX;
    let mut regions = vec![none; size * size];
    let mut frontier: Vec<(usize, usize)> = vec![];
    for (r, &s) in seeds.iter().enumerate() {
        regions[s] = r;
        frontier.extend(near[s].iter().map(|&c| (c, r)));
    }
    while !frontier.is_empty() {
        let (cell, region) = frontier.swap_remove(rng.below(frontier.len()));
        if regions[cell] == none {
            regions[cell] = region;
            frontier.extend(
                near[cell]
                    .iter()
                    .filter(|&&n| regions[n] == none)
                    .map(|&n| (n, region)),
            );
        }
    }
    regions
}

fn snakes(rng: &mut Rng, size: usize, seeds: &[usize]) -> Vec<usize> {
    let near = neighbours(size);
    let none = usize::MAX;
    let mut regions = vec![none; size * size];
    let mut cells: Vec<Vec<usize>> = seeds.iter().map(|&s| vec![s]).collect();
    for (r, &s) in seeds.iter().enumerate() {
        regions[s] = r;
    }
    for _ in 0..size * size - size {
        let sides = |regions: &[usize], cell: usize, region: usize| {
            near[cell].iter().filter(|&&n| regions[n] == region).count()
        };
        let mut growing = vec![];
        for (region, own) in cells.iter().enumerate() {
            let mut free: Vec<usize> = own
                .iter()
                .flat_map(|&c| near[c].iter().copied())
                .filter(|&n| regions[n] == none)
                .collect();
            free.sort();
            free.dedup();
            if !free.is_empty() {
                growing.push((region, free));
            }
        }
        let (region, free) = growing.swap_remove(rng.below(growing.len()));
        let head = *cells[region].last().unwrap();
        let ahead: Vec<usize> = near[head]
            .iter()
            .copied()
            .filter(|&n| regions[n] == none && sides(&regions, n, region) == 1)
            .collect();
        let thin: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&c| sides(&regions, c, region) == 1)
            .collect();
        let pool = if !ahead.is_empty() {
            ahead
        } else if !thin.is_empty() {
            thin
        } else {
            free
        };
        let cell = pool[rng.below(pool.len())];
        regions[cell] = region;
        cells[region].push(cell);
    }
    regions
}

/// How thin a map's colours are, 0 to 1: from a block's shared sides towards a snake's.
pub fn thinness(size: usize, regions: &[usize]) -> f64 {
    let near = neighbours(size);
    let (mut shared, mut count) = (vec![0usize; size], vec![0usize; size]);
    for (cell, &r) in regions.iter().enumerate() {
        count[r] += 1;
        shared[r] += near[cell]
            .iter()
            .filter(|&&n| n > cell && regions[n] == r)
            .count();
    }
    let mut total = 0.0;
    for (&k, &sides) in count.iter().zip(&shared) {
        let kf = k as f64;
        let most = 2.0 * kf - (2.0 * kf.sqrt()).ceil();
        let least = kf - 1.0;
        if most > least {
            total += kf * (most - sides as f64) / (most - least);
        }
    }
    total / (size * size) as f64
}

pub fn shape_of(size: usize, regions: &[usize]) -> Shape {
    let thin = thinness(size, regions);
    if thin < THIN_SIMPLE {
        Shape::Simple
    } else if thin < THIN_TRICKY {
        Shape::Mixed
    } else {
        Shape::Tricky
    }
}

fn connected(size: usize, cells: &[usize]) -> bool {
    let near = neighbours(size);
    let mut todo: Vec<usize> = cells.to_vec();
    let Some(start) = todo.pop() else { return true };
    let mut stack = vec![start];
    while let Some(c) = stack.pop() {
        for &n in &near[c] {
            if let Some(i) = todo.iter().position(|&t| t == n) {
                todo.swap_remove(i);
                stack.push(n);
            }
        }
    }
    todo.is_empty()
}

fn moves(size: usize, regions: &[usize], cells: &[usize]) -> Vec<(usize, usize)> {
    let near = neighbours(size);
    let mut cells = cells.to_vec();
    cells.sort();
    let mut out = vec![];
    for cell in cells {
        let own = regions[cell];
        let mut into: Vec<usize> = near[cell]
            .iter()
            .map(|&n| regions[n])
            .filter(|&r| r != own)
            .collect();
        into.sort();
        into.dedup();
        let rest: Vec<usize> = (0..regions.len())
            .filter(|&o| regions[o] == own && o != cell)
            .collect();
        if !into.is_empty() && rest.len() >= MIN_COLOUR && connected(size, &rest) {
            out.extend(into.into_iter().map(|r| (cell, r)));
        }
    }
    out
}

fn pick(
    rng: &mut Rng,
    size: usize,
    regions: &[usize],
    moves: &[(usize, usize)],
    shape: Shape,
) -> (usize, usize) {
    if shape == Shape::Mixed {
        return moves[rng.below(moves.len())];
    }
    let near = neighbours(size);
    let joined = |&(cell, region): &(usize, usize)| {
        let into = near[cell].iter().filter(|&&n| regions[n] == region).count() as isize;
        let own = near[cell]
            .iter()
            .filter(|&&n| regions[n] == regions[cell])
            .count() as isize;
        into - own
    };
    let sign = if shape == Shape::Simple { -1 } else { 1 };
    let mut ranked: Vec<((isize, u64), (usize, usize))> = moves
        .iter()
        .map(|m| ((sign * joined(m), rng.next_u64()), *m))
        .collect();
    ranked.sort();
    ranked[rng.below((ranked.len() / 3).max(1))].1
}

fn reshape(
    rng: &mut Rng,
    size: usize,
    seeds: &[usize],
    regions: &[usize],
    shape: Shape,
    budget: &mut usize,
) -> Result<Option<Vec<usize>>, OverBudget> {
    let near = neighbours(size);
    let mut regions = regions.to_vec();
    let mut found = solutions_within(size, &regions, SEEN, budget)?;
    for _ in 0..MOVES_PER_TRY {
        if found.len() == 1 {
            break;
        }
        let mut contested: Vec<usize> = found
            .iter()
            .flatten()
            .copied()
            .filter(|c| !seeds.contains(c))
            .collect();
        contested.sort();
        contested.dedup();
        let mut nearby: Vec<usize> = contested
            .iter()
            .flat_map(|&c| near[c].iter().copied())
            .filter(|c| !seeds.contains(c))
            .collect();
        nearby.sort();
        nearby.dedup();
        let mut options = moves(size, &regions, &contested);
        if options.is_empty() {
            options = moves(size, &regions, &nearby);
        }
        if options.is_empty() {
            return Ok(None);
        }
        let (cell, region) = pick(rng, size, &regions, &options, shape);
        let before = regions[cell];
        regions[cell] = region;
        let after = solutions_within(size, &regions, SEEN, budget)?;
        if after.len() > found.len() {
            regions[cell] = before;
        } else {
            found = after;
        }
    }
    let mut counts: HashMap<usize, usize> = HashMap::new();
    regions
        .iter()
        .for_each(|&r| *counts.entry(r).or_default() += 1);
    if found.len() != 1 || counts.values().any(|&n| n < MIN_COLOUR) {
        return Ok(None);
    }
    Ok(Some(regions))
}

fn in_reading_order(regions: &[usize]) -> Vec<usize> {
    let mut numbers: HashMap<usize, usize> = HashMap::new();
    regions
        .iter()
        .map(|&r| {
            let next = numbers.len();
            *numbers.entry(r).or_insert(next)
        })
        .collect()
}

fn grow(rng: &mut Rng, size: usize, seeds: &[usize], shape: Shape) -> Vec<usize> {
    match shape {
        Shape::Simple => blobs(rng, size, seeds),
        Shape::Mixed => patches(rng, size, seeds),
        Shape::Tricky => snakes(rng, size, seeds),
    }
}

/// A puzzle: the colour map (a colour per cell), the given seeds and the solution.
#[derive(Serialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub regions: Vec<usize>,
    pub given: Vec<usize>,
    pub solution: Vec<usize>,
}

/// A colour map with exactly one solution, its colours of the asked shape where the budget allows.
pub fn make_puzzle(rng: &mut Rng, size: usize, shape: Shape, given: usize) -> Puzzle {
    let mut budget = BUILD_BUDGET;
    let mut others: Vec<(Vec<usize>, Vec<usize>)> = vec![];
    let mut made: Option<(Vec<usize>, Vec<usize>)> = None;
    while budget > 0 && others.len() < OTHER_SHAPES {
        let seeds = layout(rng, size);
        let start = grow(rng, size, &seeds, shape);
        match reshape(rng, size, &seeds, &start, shape, &mut budget) {
            Err(OverBudget) => break,
            Ok(None) => continue,
            Ok(Some(regions)) => {
                if shape_of(size, &regions) == shape {
                    made = Some((regions, seeds));
                    break;
                }
                others.push((regions, seeds));
            }
        }
    }
    let (regions, mut solution) = made
        .or_else(|| others.into_iter().next())
        .unwrap_or_else(|| {
            // Past the budget: a map that may have more than one solution (never seen in tests).
            let seeds = layout(rng, size);
            (grow(rng, size, &seeds, shape), seeds)
        });
    solution.sort();
    let mut pool = solution.clone();
    rng.shuffle(&mut pool);
    let mut shown: Vec<usize> = pool.into_iter().take(given).collect();
    shown.sort();
    Puzzle {
        size,
        regions: in_reading_order(&regions),
        given: shown,
        solution,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, shapes, seeds given, par seconds), from 1: the server's week, easiest first.
fn level_row(level: u32) -> (usize, Shape, usize, u32) {
    match level {
        0..=8 => (5, Shape::Simple, 1, 30),
        9..=16 => (6, Shape::Simple, 1, 45),
        17..=24 => (6, Shape::Mixed, 0, 60),
        25..=32 => (7, Shape::Simple, 1, 75),
        33..=40 => (7, Shape::Mixed, 0, 90),
        41..=45 => (8, Shape::Mixed, 0, 110),
        _ => (8, Shape::Tricky, 0, 130),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, shape, given, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("seeds", level), size, shape, given),
        par,
    )
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, shape, given, par) = level_row(like);
    (
        make_puzzle(&mut Rng::for_level("seeds.daily", day), size, shape, given),
        par,
    )
}

/// What the screen shows: the seeds breaking a rule, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub breaks: Vec<usize>,
    pub solved: bool,
}

pub fn check(size: usize, regions: &[usize], seeds: &[usize]) -> Check {
    Check {
        breaks: seeds
            .iter()
            .copied()
            .filter(|&k| breaks_rule(size, regions, seeds, k))
            .collect(),
        solved: is_solved(size, regions, seeds),
    }
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
