//! Trail: one line through every cell, from 1 through the numbers in order, never crossing a wall,
//! ending on the last number. Exactly one solution. The same rules as the server's
//! `apps/api/app/games/trail/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

const BACKBITES_PER_CELL: usize = 20;
const BUILD_BUDGET: i64 = 1_500_000;
const SEARCH_BUDGET: usize = 100_000;
const OTHERS: usize = 8;
const MAX_ROUNDS: usize = 60;

type Edge = (usize, usize);

fn edge(a: usize, b: usize) -> Edge {
    if a < b { (a, b) } else { (b, a) }
}

fn neighbours(size: usize) -> Vec<Vec<usize>> {
    (0..size * size)
        .map(|k| {
            let (r, c) = (k / size, k % size);
            let mut out = vec![];
            if r > 0 {
                out.push(k - size);
            }
            if c > 0 {
                out.push(k - 1);
            }
            if c + 1 < size {
                out.push(k + 1);
            }
            if r + 1 < size {
                out.push(k + size);
            }
            out
        })
        .collect()
}

fn mask(cells: impl IntoIterator<Item = usize>) -> u64 {
    cells.into_iter().fold(0, |m, c| m | 1 << c)
}

/// A random line through every cell: a zigzag reshaped by backbite moves.
fn random_line(rng: &mut Rng, size: usize) -> Vec<usize> {
    let mut line: Vec<usize> = (0..size)
        .flat_map(|r| (0..size).map(move |c| r * size + if r % 2 == 0 { c } else { size - 1 - c }))
        .collect();
    let near = neighbours(size);
    for _ in 0..BACKBITES_PER_CELL * size * size {
        if rng.unit() < 0.5 {
            line.reverse();
        }
        let end = line[line.len() - 1];
        let pick = near[end][rng.below(near[end].len())];
        let i = line.iter().position(|&c| c == pick).unwrap();
        line[i + 1..].reverse();
    }
    line
}

struct OverBudget;

/// The lines that solve a puzzle, counted up to `cap` within `budget` states; `count` is None
/// when it ran over. The line grows from 1 and is dropped as soon as it can't be finished.
pub struct Search {
    size: usize,
    near: Vec<Vec<usize>>,
    near_bits: Vec<u64>,
    right: u64,
    left: u64,
    down: u64,
    up: u64,
    cap: usize,
    budget: usize,
    number_at: Vec<i32>,
    start: usize,
    last: usize,
    full: u64,
    memo: HashMap<(usize, u64), usize>,
    pub states: usize,
    pub count: Option<usize>,
}

impl Search {
    pub fn new(
        size: usize,
        numbers: &[usize],
        walls: &[[usize; 2]],
        cap: usize,
        budget: usize,
    ) -> Self {
        let cells = size * size;
        let blocked: HashSet<Edge> = walls.iter().map(|w| edge(w[0], w[1])).collect();
        let near: Vec<Vec<usize>> = neighbours(size)
            .into_iter()
            .enumerate()
            .map(|(a, ns)| {
                ns.into_iter()
                    .filter(|&b| !blocked.contains(&edge(a, b)))
                    .collect()
            })
            .collect();
        let near_bits = near.iter().map(|ns| mask(ns.iter().copied())).collect();
        let has = |a: usize, b: Option<usize>| b.is_some_and(|b| near[a].contains(&b));
        let right = mask((0..cells).filter(|&a| has(a, Some(a + 1))));
        let left = mask((0..cells).filter(|&a| has(a, a.checked_sub(1))));
        let down = mask((0..cells).filter(|&a| has(a, Some(a + size))));
        let up = mask((0..cells).filter(|&a| has(a, a.checked_sub(size))));
        let mut number_at = vec![-1; cells];
        for (i, &c) in numbers.iter().enumerate() {
            number_at[c] = i as i32;
        }
        let start = numbers[0];
        let full = (if cells == 64 {
            u64::MAX
        } else {
            (1u64 << cells) - 1
        }) ^ (1 << start);
        let mut s = Search {
            size,
            near,
            near_bits,
            right,
            left,
            down,
            up,
            cap,
            budget,
            number_at,
            start,
            last: numbers[numbers.len() - 1],
            full,
            memo: HashMap::new(),
            states: 0,
            count: None,
        };
        s.count = s.count_from(start, full, 1).ok();
        s
    }

    fn moves(&self, head: usize, empty: u64, next_number: i32) -> Vec<(usize, u64, i32)> {
        let mut out = vec![];
        for &cell in &self.near[head] {
            let bit = 1u64 << cell;
            if empty & bit == 0 {
                continue;
            }
            let number = self.number_at[cell];
            if number != -1 && number != next_number {
                continue;
            }
            let rest = empty ^ bit;
            if rest == 0 {
                if cell == self.last {
                    out.push((cell, rest, next_number));
                }
                continue;
            }
            if cell == self.last {
                continue;
            }
            let cell_bits = self.near_bits[cell];
            let stranded = self.near[head].iter().any(|&other| {
                rest >> other & 1 == 1
                    && (self.near_bits[other] & rest).count_ones()
                        + ((cell_bits >> other & 1) as u32)
                        < (if other == self.last { 1 } else { 2 })
            });
            if stranded || self.cut_off(self.near_bits[head] & rest, bit, cell_bits, rest) {
                continue;
            }
            out.push((cell, rest, next_number + (number != -1) as i32));
        }
        out
    }

    fn cut_off(&self, targets: u64, mut reach: u64, near_new: u64, empty: u64) -> bool {
        if targets & !near_new == 0 {
            return false;
        }
        while targets & !reach != 0 {
            let spread = (reach & self.right) << 1
                | (reach & self.left) >> 1
                | (reach & self.down) << self.size
                | (reach & self.up) >> self.size;
            let grown = reach | (spread & empty);
            if grown == reach {
                return true;
            }
            reach = grown;
        }
        false
    }

    fn count_from(
        &mut self,
        head: usize,
        empty: u64,
        next_number: i32,
    ) -> Result<usize, OverBudget> {
        if empty == 0 {
            return Ok(1);
        }
        if let Some(&found) = self.memo.get(&(head, empty)) {
            return Ok(found);
        }
        self.states += 1;
        if self.states > self.budget {
            return Err(OverBudget);
        }
        let mut total = 0;
        for (cell, rest, after) in self.moves(head, empty, next_number) {
            total += self.count_from(cell, rest, after)?;
            if total >= self.cap {
                total = self.cap;
                break;
            }
        }
        self.memo.insert((head, empty), total);
        Ok(total)
    }

    /// Up to `limit` solving lines other than `but` (after a count that didn't run over).
    pub fn lines(&self, but: Option<&[usize]>, limit: usize) -> Vec<Vec<usize>> {
        let mut found = vec![];
        let mut line = vec![self.start];
        self.walk(self.start, self.full, 1, &mut line, but, limit, &mut found);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        head: usize,
        empty: u64,
        next: i32,
        line: &mut Vec<usize>,
        but: Option<&[usize]>,
        limit: usize,
        found: &mut Vec<Vec<usize>>,
    ) {
        if empty == 0 {
            if but != Some(line.as_slice()) {
                found.push(line.clone());
            }
            return;
        }
        for (cell, rest, after) in self.moves(head, empty, next) {
            if rest != 0 && self.memo.get(&(cell, rest)) == Some(&0) {
                continue;
            }
            line.push(cell);
            self.walk(cell, rest, after, line, but, limit, found);
            line.pop();
            if found.len() >= limit {
                return;
            }
        }
    }
}

/// Up to `limit` lines that solve the puzzle; None when the search runs over budget.
pub fn solve(
    size: usize,
    numbers: &[usize],
    walls: &[[usize; 2]],
    limit: usize,
) -> Option<Vec<Vec<usize>>> {
    let s = Search::new(size, numbers, walls, limit, SEARCH_BUDGET);
    s.count.map(|_| s.lines(None, limit))
}

// ---------------------------------------------------------------- making a puzzle

fn passed_numbers(line: &[usize], numbered: &HashSet<usize>) -> HashMap<usize, usize> {
    let mut passed = HashMap::new();
    let mut count = 0;
    for &cell in line {
        passed.insert(cell, count);
        count += numbered.contains(&cell) as usize;
    }
    passed
}

fn steps(line: &[usize]) -> HashSet<Edge> {
    line.windows(2).map(|w| edge(w[0], w[1])).collect()
}

fn best_wall(others: &[Vec<usize>], line: &[usize]) -> [usize; 2] {
    let mine = steps(line);
    let mut votes: HashMap<Edge, usize> = HashMap::new();
    for other in others {
        for e in steps(other) {
            if !mine.contains(&e) {
                *votes.entry(e).or_default() += 1;
            }
        }
    }
    let mut keys: Vec<Edge> = votes.keys().copied().collect();
    keys.sort();
    let mut best = keys[0];
    for &k in &keys {
        if votes[&k] > votes[&best] {
            best = k;
        }
    }
    [best.0, best.1]
}

fn best_number(
    rng: &mut Rng,
    line: &[usize],
    places: &[usize],
    others: &[Vec<usize>],
) -> Option<usize> {
    let numbered: HashSet<usize> = places.iter().map(|&i| line[i]).collect();
    let mine = passed_numbers(line, &numbered);
    let theirs: Vec<_> = others
        .iter()
        .map(|o| passed_numbers(o, &numbered))
        .collect();
    let mut votes: Vec<(usize, usize)> = vec![];
    for (i, cell) in line.iter().enumerate().take(line.len() - 1).skip(1) {
        if !places.contains(&i) {
            let ruled_out = theirs.iter().filter(|p| p[cell] != mine[cell]).count();
            if ruled_out > 0 {
                votes.push((i, ruled_out));
            }
        }
    }
    let most = votes.iter().map(|v| v.1).max()?;
    let tops: Vec<usize> = votes.iter().filter(|v| v.1 == most).map(|v| v.0).collect();
    Some(tops[rng.below(tops.len())])
}

fn spread(rng: &mut Rng, cells: usize, count: usize) -> Vec<usize> {
    let mut places: Vec<usize> = vec![0, cells - 1];
    for i in 1..count - 1 {
        let wobble = rng.below(3) as isize - 1;
        let mut place = ((i * (cells - 1) / (count - 1)) as isize + wobble)
            .clamp(1, cells as isize - 2) as usize;
        while places.contains(&place) {
            place = if place + 1 < cells - 1 { place + 1 } else { 1 };
        }
        places.push(place);
    }
    places.sort();
    places
}

fn more_walls(
    rng: &mut Rng,
    line: &[usize],
    walls: &[[usize; 2]],
    count: usize,
    size: usize,
) -> Vec<[usize; 2]> {
    let used = steps(line);
    let taken: HashSet<Edge> = walls.iter().map(|w| edge(w[0], w[1])).collect();
    let mut all: Vec<Edge> = (0..size * size)
        .flat_map(|k| {
            let mut v = vec![];
            if k % size + 1 < size {
                v.push((k, k + 1));
            }
            if k / size + 1 < size {
                v.push((k, k + size));
            }
            v
        })
        .collect();
    all.sort();
    let mut free: Vec<[usize; 2]> = all
        .into_iter()
        .filter(|e| !used.contains(e) && !taken.contains(e))
        .map(|e| [e.0, e.1])
        .collect();
    rng.shuffle(&mut free);
    let mut out = walls.to_vec();
    out.extend(free.into_iter().take(count.saturating_sub(walls.len())));
    out.sort();
    out
}

struct Budget(i64);

impl Budget {
    fn search(
        &mut self,
        size: usize,
        numbers: &[usize],
        walls: &[[usize; 2]],
        cap: usize,
    ) -> Search {
        let s = Search::new(
            size,
            numbers,
            walls,
            cap,
            (SEARCH_BUDGET as i64).min(self.0).max(1) as usize,
        );
        self.0 -= s.states as i64;
        s
    }
}

fn unique_line(
    rng: &mut Rng,
    size: usize,
    nums: usize,
    wall_count: usize,
    budget: &mut Budget,
) -> Option<(Vec<usize>, Vec<usize>, Vec<[usize; 2]>)> {
    let cells = size * size;
    let line = random_line(rng, size);
    let mut places = spread(rng, cells, nums.saturating_sub(2).max(2));
    let mut walls: Vec<[usize; 2]> = vec![];
    let mut done = false;
    for _ in 0..MAX_ROUNDS {
        let numbers: Vec<usize> = places.iter().map(|&i| line[i]).collect();
        let search = budget.search(size, &numbers, &walls, OTHERS);
        if budget.0 <= 0 {
            return None;
        }
        if search.count == Some(1) {
            done = true;
            break;
        }
        if search.count.is_none() {
            let (length, start) = places
                .windows(2)
                .map(|w| (w[1] - w[0], w[0]))
                .max()
                .unwrap();
            if length < 2 {
                return None;
            }
            places.push(start + length / 2);
            places.sort();
            places.dedup();
            continue;
        }
        let others = search.lines(Some(&line), OTHERS);
        if walls.len() < wall_count {
            walls.push(best_wall(&others, &line));
            continue;
        }
        let place = best_number(rng, &line, &places, &others)?;
        places.push(place);
        places.sort();
        places.dedup();
    }
    if !done {
        return None;
    }
    let mut inner: Vec<usize> = places[1..places.len() - 1].to_vec();
    rng.shuffle(&mut inner);
    for place in inner {
        if places.len() <= nums {
            break;
        }
        let fewer: Vec<usize> = places.iter().copied().filter(|&p| p != place).collect();
        let numbers: Vec<usize> = fewer.iter().map(|&i| line[i]).collect();
        if budget.search(size, &numbers, &walls, 2).count == Some(1) {
            places = fewer;
        }
        if budget.0 <= 0 {
            break;
        }
    }
    if places.len() < nums {
        let mut spare: Vec<usize> = (1..cells - 1).filter(|i| !places.contains(i)).collect();
        rng.shuffle(&mut spare);
        places.extend(spare.into_iter().take(nums - places.len()));
        places.sort();
    }
    Some((line, places, walls))
}

/// A puzzle: the numbered cells in order, the walls, and the solution.
#[derive(Serialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub numbers: Vec<usize>,
    pub walls: Vec<[usize; 2]>,
    pub solution: Vec<usize>,
}

pub fn make_puzzle(rng: &mut Rng, size: usize, nums: usize, wall_count: usize) -> Puzzle {
    make_checked(rng, size, nums, wall_count).0
}

/// `make_puzzle` and whether the puzzle has exactly one solution (false: no line got there in the
/// budget, and the puzzle is a plain random line with numbers on it).
pub fn make_checked(rng: &mut Rng, size: usize, nums: usize, wall_count: usize) -> (Puzzle, bool) {
    let mut budget = Budget(BUILD_BUDGET);
    let mut nearest: Option<(Vec<usize>, Vec<usize>, Vec<[usize; 2]>)> = None;
    while budget.0 > 0 {
        let Some(made) = unique_line(rng, size, nums, wall_count, &mut budget) else {
            continue;
        };
        if made.1.len() <= nums {
            nearest = Some(made);
            break;
        }
        if nearest.as_ref().is_none_or(|n| made.1.len() < n.1.len()) {
            nearest = Some(made);
        }
    }
    let unique = nearest.is_some();
    let (line, places, walls) = nearest.unwrap_or_else(|| {
        let line = random_line(rng, size);
        let places = spread(rng, size * size, nums);
        (line, places, vec![])
    });
    let walls = more_walls(rng, &line, &walls, wall_count, size);
    (
        Puzzle {
            size,
            numbers: places.iter().map(|&i| line[i]).collect(),
            walls,
            solution: line,
        },
        unique,
    )
}

// ---------------------------------------------------------------- the rules

/// The last number the line reached in order (0: it doesn't start on 1): counting stops at a step
/// not allowed or a number out of order.
pub fn numbers_reached(
    size: usize,
    numbers: &[usize],
    walls: &[[usize; 2]],
    line: &[usize],
) -> usize {
    if line.first() != numbers.first() || line.is_empty() {
        return 0;
    }
    let blocked: HashSet<Edge> = walls.iter().map(|w| edge(w[0], w[1])).collect();
    let near = neighbours(size);
    let mut reached = 1;
    let mut seen = HashSet::from([line[0]]);
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b >= size * size
            || !near[a].contains(&b)
            || blocked.contains(&edge(a, b))
            || !seen.insert(b)
        {
            break;
        }
        if let Some(n) = numbers.iter().position(|&c| c == b) {
            if n + 1 != reached + 1 {
                break;
            }
            reached = n + 1;
        }
    }
    reached
}

/// Every cell once, every step allowed, from 1 through the numbers in order to the last.
pub fn is_solved(size: usize, numbers: &[usize], walls: &[[usize; 2]], line: &[usize]) -> bool {
    let mut sorted = line.to_vec();
    sorted.sort();
    sorted == (0..size * size).collect::<Vec<_>>()
        && numbers_reached(size, numbers, walls, line) == numbers.len()
        && line.last() == numbers.last()
}

/// The line after a touch or a drag onto `cell`: back onto the line cuts it there; a cell next to
/// the head (no wall between, not yet on the line) extends it. An empty line starts on 1 only.
pub fn step(
    size: usize,
    numbers: &[usize],
    walls: &[[usize; 2]],
    line: &[usize],
    cell: usize,
) -> Vec<usize> {
    if let Some(at) = line.iter().position(|&c| c == cell) {
        return line[..=at].to_vec();
    }
    let Some(&head) = line.last() else {
        return if Some(&cell) == numbers.first() {
            vec![cell]
        } else {
            vec![]
        };
    };
    let near = (head / size).abs_diff(cell / size) + (head % size).abs_diff(cell % size) == 1;
    let walled = walls.iter().any(|w| edge(w[0], w[1]) == edge(head, cell));
    if !near || walled || line.last() == numbers.last() && line.len() > 1 {
        return line.to_vec();
    }
    let mut out = line.to_vec();
    out.push(cell);
    out
}

// ---------------------------------------------------------------- levels

/// A level's (size, numbers, walls, par seconds), from 1: the server's week, easiest first.
fn level_row(level: u32) -> (usize, usize, usize, u32) {
    match level {
        0..=8 => (5, 9, 1, 25),
        9..=16 => (6, 12, 2, 35),
        17..=24 => (6, 10, 3, 45),
        25..=32 => (7, 12, 3, 60),
        33..=40 => (7, 10, 4, 70),
        41..=45 => (8, 11, 5, 90),
        _ => (8, 9, 6, 110),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, nums, walls, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("trail", level), size, nums, walls),
        par,
    )
}

pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (size, nums, walls, par) = level_row(like);
    (
        make_puzzle(&mut Rng::for_level("trail.daily", day), size, nums, walls),
        par,
    )
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, HintKind, HintKinds, Refused, floor, int_list, issue, refuse, serve};
use serde::Deserialize;
use serde_json::{Value, json};

/// The least time a person takes a cell (La Promo's `MS_PER_CELL`).
const MS_PER_CELL: i64 = 150;

const HINTS: [&str; 3] = ["next_step", "show_turn", "check_line"];

/// A weekday's puzzle row (La Promo's `TrailDay`): the grid, the numbers and walls, and the
/// seconds for full points. Which row plays on which day is the caller's.
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub nums: usize,
    pub walls: usize,
    pub fast_s: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 6,
            nums: 12,
            walls: 2,
            fast_s: 15,
        }
    }
}

/// The day's puzzle as La Promo's content has it (`unique`: exactly one solution).
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub numbers: Vec<usize>,
    pub walls: Vec<[usize; 2]>,
    pub fast_s: u32,
    pub solution: Vec<usize>,
    #[serde(default = "yes")]
    pub unique: bool,
}

fn yes() -> bool {
    true
}

/// The line handed in and the hints given (`{key, hint}` each).
#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub answers: Value,
    #[serde(default)]
    pub hints: Vec<Value>,
}

pub struct TrailGame;

fn line_of(d: &Day, value: Option<&Value>) -> Option<Vec<usize>> {
    let cells = d.size * d.size;
    let list = int_list(value?, 0, cells as i64 - 1, cells)?;
    Some(list.into_iter().map(|k| k as usize).collect())
}

fn solved(d: &Day, line: &[usize]) -> bool {
    is_solved(d.size, &d.numbers, &d.walls, line)
}

/// How many cells two lines share from their first one on.
fn common_start(a: &[usize], b: &[usize]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// What a line makes of the puzzle, as La Promo's `score` reads it: `valid` (a list of cells),
/// `solved`, and the last number `reached` in order (0: not started on 1).
fn judge(d: &Day, answers: &Value) -> Value {
    let found = line_of(d, Some(answers));
    let valid = found.is_some();
    let line = found.unwrap_or_default();
    let is = solved(d, &line);
    let reached = if is || line.is_empty() {
        None
    } else {
        Some(numbers_reached(d.size, &d.numbers, &d.walls, &line))
    };
    json!({"valid": valid, "solved": is, "reached": reached, "numbers": d.numbers.len(),
           "cells": line.len()})
}

fn used(s: &State, key: &str) -> bool {
    s.hints.iter().any(|h| h["key"] == key)
}

impl Game for TrailGame {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(4..=8).contains(&s.size)
            || !(3..=20).contains(&s.nums)
            || s.walls > 12
            || !(5..=300).contains(&s.fast_s)
            || s.nums > s.size * s.size
        {
            return Err(
                "size 4 to 8, nums 3 to 20 (no more than cells), walls 0 to 12, fast_s 5 to 300"
                    .into(),
            );
        }
        let (p, unique) = make_checked(&mut Rng::new(seed), s.size, s.nums, s.walls);
        if !unique {
            return Err(format!(
                "No puzzle with exactly one solution from {} numbers and {} walls on a {}×{} grid: add numbers or walls.",
                s.nums, s.walls, s.size, s.size
            ));
        }
        Ok(Day {
            size: p.size,
            numbers: p.numbers,
            walls: p.walls,
            fast_s: s.fast_s,
            solution: p.solution,
            unique,
        })
    }

    fn fits(d: &Day, _state: Option<&State>) -> bool {
        let cells = d.size * d.size;
        (2..=8).contains(&d.size)
            && d.numbers.len() >= 2
            && d.numbers.len() <= cells
            && d.numbers.iter().all(|&k| k < cells)
            && d.walls.iter().flatten().all(|&k| k < cells)
            && d.solution.len() == cells
            && d.solution.iter().all(|&k| k < cells)
    }

    fn start(_d: &Day) -> State {
        State {
            answers: json!([]),
            hints: vec![],
        }
    }

    fn view(d: &Day, _s: &State) -> Value {
        json!({"size": d.size, "numbers": d.numbers, "walls": d.walls})
    }

    /// The line handed in: `valid`, `solved`, the number `reached` (null once solved) and the
    /// `numbers` there are.
    fn check(d: &Day, answers: &Value, _args: &Value) -> Option<Value> {
        Some(judge(d, answers))
    }

    fn result(d: &Day, s: &State) -> Value {
        let mut facts = judge(d, &s.answers);
        facts["hints"] = json!(s.hints.len());
        facts
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"solution": d.solution})
    }

    /// The puzzle's lines found from its numbers and walls alone: one of them and whether it is
    /// the only one (null when the search ran over its budget).
    fn solve(d: &Day) -> Option<Value> {
        Some(match solve(d.size, &d.numbers, &d.walls, 2) {
            Some(lines) => json!({"solution": lines.first(), "unique": lines.len() == 1}),
            None => json!({"solution": null, "unique": false}),
        })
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
                    unavailable: used(s, key).then(|| json!({"code": "used"})),
                })
                .collect(),
        })
    }

    /// `{answer: the line so far}`: `next_step` takes the right line on to the next number,
    /// `show_turn` names a cell after the right start where the line turns, `check_line` the
    /// wrong cells after the right start.
    fn hint(
        d: &Day,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !HINTS.contains(&key) {
                return Err(refuse("no_hint", "Trail has no such hint."));
            }
            if used(s, key) {
                return Err(refuse("no_hint", "You've had this hint already."));
            }
            let line = line_of(d, args.get("answer")).ok_or_else(|| {
                refuse(
                    "invalid_board",
                    "Send the line so far, as the game's answer.",
                )
            })?;
            if solved(d, &line) {
                return Err(refuse("no_hint", "The puzzle is solved already."));
            }
            let solution = &d.solution;
            let keep = common_start(&line, solution).max(1);
            let hint = match key {
                "next_step" => {
                    let end = (keep..solution.len())
                        .find(|&i| d.numbers.contains(&solution[i]))
                        .unwrap_or(solution.len() - 1);
                    json!({"line": solution[..=end], "cells": solution[keep.min(end + 1)..=end]})
                }
                "show_turn" => {
                    let turn = (keep..solution.len().saturating_sub(1)).find_map(|i| {
                        let (before, cell, after) = (solution[i - 1], solution[i], solution[i + 1]);
                        (cell as i64 - before as i64 != after as i64 - cell as i64)
                            .then(|| json!({"cell": cell, "from": before, "to": after}))
                    });
                    turn.ok_or_else(|| {
                        refuse("no_hint", "The line goes straight to its end from here.")
                    })?
                }
                _ => {
                    let wrong: Vec<usize> = if common_start(&line, solution) >= 1 {
                        line[keep.min(line.len())..].to_vec()
                    } else {
                        line.clone()
                    };
                    if wrong.is_empty() {
                        return Err(refuse("no_hint", "Your line is right so far."));
                    }
                    json!({"cells": wrong})
                }
            };
            let mut next = s.clone();
            next.hints.push(json!({"key": key, "hint": hint}));
            Ok((next, hint))
        })())
    }

    fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
        Some(if d.unique {
            vec![]
        } else {
            vec![issue(
                "not_unique",
                "bad",
                "This puzzle may have more than one solution: make a new one for the day.",
            )]
        })
    }
}

/// Every `trail.*` call of the contract; the older ones Mossgrid's screens use (`step`,
/// `is_solved`, `level`, `daily`) are not its names and fall through.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<TrailGame>(name, args)
}
