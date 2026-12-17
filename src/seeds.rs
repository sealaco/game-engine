//! Seeds (LaPromo's Cedars): one seed in every row, column and colour, and no two seeds touch, not
//! even at a corner. Exactly one solution. The same rules as the server's
//! `apps/api/app/games/crowns/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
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
    make_checked(rng, size, shape, given).0
}

/// `make_puzzle`, whether the map has exactly one solution (false: the budget ran out and the map
/// may have more) and the shape its colours came out as.
pub fn make_checked(
    rng: &mut Rng,
    size: usize,
    shape: Shape,
    given: usize,
) -> (Puzzle, bool, Shape) {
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
    let (regions, mut solution, unique, shape_made) =
        match made.or_else(|| others.into_iter().next()) {
            Some((regions, seeds)) => {
                let shape_made = shape_of(size, &regions);
                (regions, seeds, true, shape_made)
            }
            None => {
                // Past the budget: a map that may have more than one solution (never seen in tests).
                let seeds = layout(rng, size);
                let regions = grow(rng, size, &seeds, shape);
                let shape_made = shape_of(size, &regions);
                (regions, seeds, false, shape_made)
            }
        };
    solution.sort();
    let mut pool = solution.clone();
    rng.shuffle(&mut pool);
    let mut shown: Vec<usize> = pool.into_iter().take(given).collect();
    shown.sort();
    (
        Puzzle {
            size,
            regions: in_reading_order(&regions),
            given: shown,
            solution,
        },
        unique,
        shape_made,
    )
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

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Cedars: `crowns.*`; this file's `seeds.*` calls are Mossgrid's)

use crate::game::{
    Game, HintKind, HintKinds, Refused, cell_set, fits_clock, floor, issue, refuse, serve,
    state_arg, taps_of, whole,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The least time a person takes a cell of the board (La Promo's `MS_PER_CELL`).
const MS_PER_CELL: i64 = 250;
const HINTS: [&str; 3] = ["plant_cedar", "check_cedars", "show_colour"];

/// A weekday's puzzle row (La Promo's `CedarsDay`: which row plays on which day is the caller's),
/// the day's auto-mark (`off`, `on` or `choice`) and the clash costs that make a log that can't
/// be believed count the most clashes.
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    /// `simple`, `mixed` or `tricky`.
    pub shape: String,
    pub given: usize,
    pub fast_s: u32,
    pub auto_mark: String,
    pub clash_cost: u32,
    pub clash_max: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 6,
            shape: "simple".into(),
            given: 1,
            fast_s: 45,
            auto_mark: "choice".into(),
            clash_cost: 20,
            clash_max: 200,
        }
    }
}

/// The day's puzzle as La Promo's content has it, with `clash_cap`: the clashes that cost the
/// most (what a log that can't be believed counts; 0 when clashes are free).
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub regions: Vec<usize>,
    pub given: Vec<usize>,
    pub shape: String,
    pub fast_s: u32,
    pub auto_mark: String,
    pub solution: Vec<usize>,
    #[serde(default = "yes")]
    pub unique: bool,
    #[serde(default)]
    pub shape_made: Option<String>,
    pub clash_cap: usize,
}

fn yes() -> bool {
    true
}

/// The cedars handed in, the clashes counted from the taps, whether auto-mark was used, why the
/// tap log is no proof (`bad_log`: `no_log`, `clock` or `board`) and the hints given (`{key, at_ms,
/// hint}`).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct State {
    pub answers: Value,
    pub clashes: usize,
    pub auto_used: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bad_log: Option<String>,
    #[serde(default)]
    pub hints: Vec<Value>,
}

pub struct Cedars;

/// A cell of the board, as the taps say: empty, ✕ or a cedar (the auto-mark switch is the cell
/// after the board's last: 1 on, 0 off).
const MARK: i64 = 1;
const CEDAR: i64 = 2;

/// Python's `value == n` for a tap's value (a bool equals 0 or 1).
fn is_value(value: Option<&Value>, n: i64) -> bool {
    match value {
        Some(Value::Bool(b)) => i64::from(*b) == n,
        Some(Value::Number(x)) => x.as_i64() == Some(n) || x.as_f64() == Some(n as f64),
        _ => false,
    }
}

/// The cedars the "Plant a cedar" hints planted: cell → the clock when it did.
fn planted(s: &State) -> BTreeMap<usize, i64> {
    s.hints
        .iter()
        .filter(|h| h["key"] == "plant_cedar")
        .filter_map(|h| {
            Some((
                whole(h["hint"].get("cell"), 0, 81)? as usize,
                h["at_ms"].as_i64().unwrap_or(0),
            ))
        })
        .collect()
}

fn breaks(d: &Day, cedars: &BTreeSet<usize>, cell: usize) -> bool {
    let list: Vec<usize> = cedars.iter().copied().collect();
    breaks_rule(d.size, &d.regions, &list, cell)
}

fn solved(d: &Day, cedars: &BTreeSet<usize>) -> bool {
    let list: Vec<usize> = cedars.iter().copied().collect();
    is_solved(d.size, &d.regions, &list)
}

/// The taps played again, oldest first: the clashes (each planting that breaks a rule), whether
/// auto-mark was on and the cedars standing at the end (the fixed ones among them). A tap the game
/// can't take changes nothing.
fn play(d: &Day, taps: &[Value], hinted: &BTreeMap<usize, i64>) -> (usize, bool, BTreeSet<usize>) {
    let cells = (d.size * d.size) as i64;
    let mut fixed: BTreeSet<usize> = d.given.iter().copied().collect();
    let mut cedars = fixed.clone();
    let mut coming: Vec<(i64, usize)> = hinted.iter().map(|(&c, &at)| (at, c)).collect();
    coming.sort();
    let mut coming = coming.into_iter().peekable();
    let (mut clashes, mut switched_on) = (0, false);
    for tap in taps {
        let (Some(t_ms), Some(cell)) = (
            whole(tap.get("t_ms"), 0, 1_000_000_000),
            whole(tap.get("cell"), 0, cells),
        ) else {
            continue;
        };
        while let Some(&(_, hint_cell)) = coming.peek().filter(|(at, _)| *at <= t_ms) {
            coming.next();
            fixed.insert(hint_cell);
            cedars.insert(hint_cell);
        }
        let value = tap.get("value");
        if cell == cells {
            switched_on = switched_on || is_value(value, 1);
            continue;
        }
        let cell = cell as usize;
        let known = [0, MARK, CEDAR].iter().any(|&n| is_value(value, n));
        if fixed.contains(&cell) || !known {
            continue;
        }
        if !is_value(value, CEDAR) {
            cedars.remove(&cell);
        } else if !cedars.contains(&cell) {
            clashes += usize::from(breaks(d, &cedars, cell));
            cedars.insert(cell);
        }
    }
    (clashes, switched_on, cedars)
}

/// The cedars handed in as a set, None when they aren't cells of the board.
fn board(d: &Day, answers: &Value) -> Option<BTreeSet<usize>> {
    cell_set(answers, d.size * d.size)
}

fn fixed_of(d: &Day, s: &State) -> BTreeSet<usize> {
    d.given
        .iter()
        .copied()
        .chain(planted(s).into_keys())
        .collect()
}

/// The clashes of the taps so far (never fewer than counted before) and whether auto-mark was
/// turned on (its cost, on a day the student chooses, once on stays).
fn take_moves(d: &Day, s: &State, taps: &[Value]) -> State {
    let (clashes, switched_on) = {
        let (c, on, _) = play(d, taps, &planted(s));
        (c, on)
    };
    State {
        clashes: s.clashes.max(clashes),
        auto_used: s.auto_used || (switched_on && d.auto_mark == "choice"),
        ..s.clone()
    }
}

/// Why the log can't be believed (`no_log`, `clock`, `board`), None when it can.
fn doubt(
    d: &Day,
    s: &State,
    taps: Option<&[Value]>,
    answers: &Value,
    since_ms: Option<i64>,
) -> Option<&'static str> {
    let taps = taps.map_or(Err("no_log"), Ok);
    let taps = match taps {
        Ok(t) => t,
        Err(why) => return Some(why),
    };
    if !fits_clock(taps, since_ms) {
        return Some("clock");
    }
    let mine = board(d, answers).filter(|m| !m.is_empty());
    if let Some(mine) = mine {
        let standing = play(d, taps, &planted(s)).2;
        let fixed = fixed_of(d, s);
        if !mine.difference(&fixed).all(|c| standing.contains(c)) {
            return Some("board");
        }
    }
    None
}

/// The log against the cedars sent with it and the clock. A missing, backward or too-long log, or
/// one that leaves out the student's own cedar, is charged as the most clashes and auto-mark.
fn check_moves(
    d: &Day,
    s: &State,
    taps: Option<&[Value]>,
    answers: &Value,
    since_ms: Option<i64>,
) -> State {
    if s.bad_log.is_some() {
        return s.clone();
    }
    match doubt(d, s, taps, answers, since_ms) {
        None => s.clone(),
        Some(why) => State {
            bad_log: Some(why.into()),
            clashes: s.clashes.max(d.clash_cap),
            auto_used: s.auto_used || d.auto_mark == "choice",
            ..s.clone()
        },
    }
}

/// What the cedars make of the puzzle, as La Promo's `score` reads them: `valid`, `solved`, the
/// player's own cedars `right` and `wrong`, the `clashes` counted and `auto_used` (charged on a
/// day the student chooses), and the log's `bad_log`.
fn judge(d: &Day, s: &State, answers: &Value) -> Value {
    let found = board(d, answers);
    let valid = found.is_some();
    let mine = found.unwrap_or_default();
    let fixed = fixed_of(d, s);
    let all: BTreeSet<usize> = mine.union(&fixed).copied().collect();
    let own: Vec<usize> = mine.difference(&fixed).copied().collect();
    let right = own.iter().filter(|c| d.solution.contains(c)).count();
    json!({"valid": valid, "solved": solved(d, &all), "right": right, "wrong": own.len() - right,
           "clashes": s.clashes, "auto_used": d.auto_mark == "choice" && s.auto_used,
           "bad_log": s.bad_log, "hints": s.hints.len()})
}

impl Game for Cedars {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        let shape = match s.shape.as_str() {
            "simple" => Shape::Simple,
            "mixed" => Shape::Mixed,
            "tricky" => Shape::Tricky,
            _ => return Err("shape is simple, mixed or tricky".into()),
        };
        if !(5..=9).contains(&s.size)
            || s.given > 3
            || !(10..=600).contains(&s.fast_s)
            || !["off", "on", "choice"].contains(&s.auto_mark.as_str())
            || s.clash_cost > 200
            || s.clash_max > 1000
        {
            return Err(
                "size 5 to 9, given 0 to 3, fast_s 10 to 600, auto_mark off, on or choice".into(),
            );
        }
        let (p, unique, made) = make_checked(&mut Rng::new(seed), s.size, shape, s.given);
        let name = |sh: Shape| match sh {
            Shape::Simple => "simple",
            Shape::Mixed => "mixed",
            Shape::Tricky => "tricky",
        };
        Ok(Day {
            size: p.size,
            regions: p.regions,
            given: p.given,
            shape: s.shape.clone(),
            fast_s: s.fast_s,
            auto_mark: s.auto_mark.clone(),
            solution: p.solution,
            unique,
            shape_made: Some(name(made).into()),
            clash_cap: if s.clash_cost == 0 {
                0
            } else {
                s.clash_max.div_ceil(s.clash_cost) as usize
            },
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let cells = d.size * d.size;
        (2..=9).contains(&d.size)
            && d.regions.len() == cells
            && d.regions.iter().all(|&r| r < d.size)
            && d.given.iter().chain(&d.solution).all(|&c| c < cells)
            && state.is_none_or(|s| {
                s.hints
                    .iter()
                    .filter(|h| h["key"] == "plant_cedar")
                    .all(|h| whole(h["hint"].get("cell"), 0, cells as i64 - 1).is_some())
            })
    }

    fn start(_d: &Day) -> State {
        State {
            answers: json!([]),
            clashes: 0,
            auto_used: false,
            bad_log: None,
            hints: vec![],
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        json!({"size": d.size, "regions": d.regions, "given": d.given,
               "planted": planted(s).keys().collect::<Vec<_>>(), "fast_s": d.fast_s,
               "auto_mark": d.auto_mark, "auto_used": s.auto_used, "clashes": s.clashes})
    }

    /// The cedars a save or submit hands in (`answers`), with the tap log (`taps`, each `{t_ms,
    /// cell, value}`: 0 empties a cell, 1 a ✕, 2 a cedar; the cell after the board's last is the
    /// auto-mark switch) read as La Promo's `take_moves` and `check_moves` read it. The answer is
    /// `valid`, `solved`, the player's own cedars `right` and `wrong`, the `clashes`, `auto_used`
    /// and `bad_log` (`no_log`, `clock` with `since_ms`, or `board`: the log leaves out a cedar the
    /// player handed in: charged at the most clashes and auto-mark, never refused), and the `state`
    /// after the log (for `result` and the next save). The hints given come in `state`.
    fn check(d: &Day, answers: &Value, args: &Value) -> Option<Value> {
        let before = state_arg::<State>(args).unwrap_or_else(|| Self::start(d));
        let taps = taps_of(args);
        let read = match taps {
            Some(t) => take_moves(d, &before, t),
            None => before,
        };
        let since_ms = args.get("since_ms").and_then(Value::as_i64);
        let mut after = check_moves(d, &read, taps.map(Vec::as_slice), answers, since_ms);
        after.answers = answers.clone();
        let mut out = judge(d, &after, answers);
        out["state"] = json!(after);
        Some(out)
    }

    fn result(d: &Day, s: &State) -> Value {
        judge(d, s, &s.answers)
    }

    /// La Promo shows it when the settings say so (`show_solution`): the caller decides.
    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"solution": d.solution})
    }

    /// The colour map's solution found from the map alone and whether it is the only one.
    fn solve(d: &Day) -> Option<Value> {
        let found = solutions(d.size, &d.regions, 2);
        Some(json!({"solution": found.first(), "unique": found.len() == 1}))
    }

    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        Some(floor((d.size * d.size) as i64 * MS_PER_CELL))
    }

    fn hint_kinds(_d: &Day, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys: HINTS
                .iter()
                .map(|&key| HintKind {
                    key,
                    unavailable: s
                        .hints
                        .iter()
                        .any(|h| h["key"] == key)
                        .then(|| json!({"code": "used"})),
                })
                .collect(),
        })
    }

    /// The hint for the cedars on the board (`{answer: the cedars}`): `plant_cedar` the first
    /// missing right cedar, in reading order, that breaks no rule; `check_cedars` the cedars not
    /// in the solution; `show_colour` the row of the first colour's right cedar, with that
    /// colour's cells in it. A board with more cedars than its size is refused (`invalid_board`).
    /// The clock the hint came at (`elapsed_ms`) is kept with it: a planted cedar counts from then.
    fn hint(
        d: &Day,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !HINTS.contains(&key) {
                return Err(refuse("no_hint", "Cedars has no such hint."));
            }
            if s.hints.iter().any(|h| h["key"] == key) {
                return Err(refuse("no_hint", "You've had this hint already."));
            }
            let mine = board(d, args.get("answer").unwrap_or(&Value::Null)).ok_or_else(|| {
                refuse(
                    "invalid_board",
                    "Send the cedars so far, as the game's answer.",
                )
            })?;
            let all: BTreeSet<usize> = mine.union(&fixed_of(d, s)).copied().collect();
            if all.len() > d.size {
                return Err(refuse(
                    "invalid_board",
                    format!("A board holds at most {} cedars.", d.size),
                ));
            }
            if solved(d, &all) {
                return Err(refuse("no_hint", "The puzzle is solved already."));
            }
            let hint = if key == "check_cedars" {
                let wrong: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|c| !d.solution.contains(c))
                    .collect();
                if wrong.is_empty() {
                    return Err(refuse("no_hint", "Your cedars are all right so far."));
                }
                json!({"cells": wrong})
            } else {
                let missing: Vec<usize> = d
                    .solution
                    .iter()
                    .copied()
                    .filter(|c| !all.contains(c))
                    .collect();
                if missing.is_empty() {
                    return Err(refuse(
                        "no_hint",
                        "Every right cedar is planted: take off the others.",
                    ));
                }
                if key == "plant_cedar" {
                    let free = missing.iter().copied().find(|&c| !breaks(d, &all, c));
                    json!({"cell": free.unwrap_or(missing[0])})
                } else {
                    let cell = *missing.iter().min_by_key(|&&c| d.regions[c]).unwrap();
                    let (colour, row) = (d.regions[cell], cell / d.size);
                    let cells: Vec<usize> = (row * d.size..(row + 1) * d.size)
                        .filter(|&c| d.regions[c] == colour)
                        .collect();
                    json!({"colour": colour, "row": row, "cells": cells})
                }
            };
            let at_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            let mut next = s.clone();
            next.hints
                .push(json!({"key": key, "at_ms": at_ms, "hint": hint}));
            Ok((next, hint))
        })())
    }

    fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
        let mut found = vec![];
        if !d.unique {
            found.push(issue(
                "not_unique",
                "bad",
                "This puzzle may have more than one solution: make a new one for the day.",
            ));
        }
        let made = d.shape_made.as_deref().unwrap_or(&d.shape);
        if made != d.shape {
            found.push(issue(
                "shape_off",
                "warn",
                &format!(
                    "The colour shapes came out {made}, not {}: make a new puzzle for the day.",
                    d.shape
                ),
            ));
        }
        Some(found)
    }
}

/// Every `crowns.*` call of the contract.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<Cedars>(name, args)
}
