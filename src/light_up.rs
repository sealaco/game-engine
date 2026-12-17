//! Light Up (Akari): place bulbs so every white cell is lit. A bulb shines along its row and column
//! until a black cell; no two bulbs may see each other; a number on a black cell says how many
//! bulbs touch it. Exactly one solution. The same rules as the server's
//! `apps/api/app/games/light_up/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A cell: WHITE, 0..=4 a numbered black cell, BLACK an unnumbered one.
pub const WHITE: i8 = -1;
pub const BLACK: i8 = 5;
const ATTEMPTS: usize = 60; // layouts tried before the fallback board
const MAX_NODES: usize = 20_000; // search states before a solve gives up (not proven unique)

fn near(n: usize, k: usize) -> Vec<usize> {
    let (r, c) = (k / n, k % n);
    let mut out = vec![];
    if r > 0 {
        out.push(k - n);
    }
    if r < n - 1 {
        out.push(k + n);
    }
    if c > 0 {
        out.push(k - 1);
    }
    if c < n - 1 {
        out.push(k + 1);
    }
    out
}

fn is_number(v: i8) -> bool {
    (0..=4).contains(&v)
}

/// For each white cell its row run and column run (indexes into the runs), and the runs.
struct Lines {
    h: Vec<usize>,
    v: Vec<usize>,
    segs: Vec<Vec<usize>>,
}

fn sight_lines(n: usize, cells: &[i8]) -> Lines {
    let none = usize::MAX;
    let (mut h, mut v) = (vec![none; n * n], vec![none; n * n]);
    let mut segs: Vec<Vec<usize>> = vec![];
    for r in 0..n {
        for c in 0..n {
            let k = r * n + c;
            if cells[k] != WHITE {
                continue;
            }
            if h[k] == none {
                let run: Vec<usize> = (c..n)
                    .map(|x| r * n + x)
                    .take_while(|&m| cells[m] == WHITE)
                    .collect();
                run.iter().for_each(|&m| h[m] = segs.len());
                segs.push(run);
            }
            if v[k] == none {
                let run: Vec<usize> = (r..n)
                    .map(|y| y * n + c)
                    .take_while(|&m| cells[m] == WHITE)
                    .collect();
                run.iter().for_each(|&m| v[m] = segs.len());
                segs.push(run);
            }
        }
    }
    Lines { h, v, segs }
}

const UNKNOWN: u8 = 0;
const BULB: u8 = 1;
const EMPTY: u8 = 2;

struct Solver<'a> {
    cells: &'a [i8],
    lines: Lines,
    whites: Vec<usize>,
    numbered: Vec<usize>,
    near: Vec<Vec<usize>>,
    seen: Vec<Vec<usize>>,
    limit: usize,
    count: usize,
    first: Option<Vec<usize>>,
    nodes: usize,
    complete: bool,
}

impl Solver<'_> {
    fn set_bulb(&self, st: &mut [u8], k: usize) -> bool {
        match st[k] {
            EMPTY => return false,
            BULB => return true,
            _ => {}
        }
        if self.seen[k].iter().any(|&m| st[m] == BULB) {
            return false;
        }
        st[k] = BULB;
        self.seen[k].iter().for_each(|&m| st[m] = EMPTY);
        true
    }

    fn lit(&self, st: &[u8], k: usize) -> bool {
        st[k] == BULB || self.seen[k].iter().any(|&m| st[m] == BULB)
    }

    fn options(&self, st: &[u8], k: usize) -> Vec<usize> {
        let l = &self.lines;
        let mut out: Vec<usize> = l.segs[l.h[k]]
            .iter()
            .copied()
            .filter(|&m| st[m] == UNKNOWN)
            .collect();
        out.extend(
            l.segs[l.v[k]]
                .iter()
                .copied()
                .filter(|&m| st[m] == UNKNOWN && m != k),
        );
        out
    }

    fn propagate(&self, st: &mut [u8]) -> bool {
        let mut changed = true;
        while changed {
            changed = false;
            for &k in &self.numbered {
                let bulbs = self.near[k].iter().filter(|&&m| st[m] == BULB).count();
                let free = self.near[k].iter().filter(|&&m| st[m] == UNKNOWN).count();
                let need = self.cells[k] as usize;
                if bulbs > need || bulbs + free < need {
                    return false;
                }
                if free > 0 && bulbs == need {
                    for &m in &self.near[k] {
                        if st[m] == UNKNOWN {
                            st[m] = EMPTY;
                        }
                    }
                    changed = true;
                } else if free > 0 && bulbs + free == need {
                    for &m in &self.near[k] {
                        if st[m] == UNKNOWN && !self.set_bulb(st, m) {
                            return false;
                        }
                    }
                    changed = true;
                }
            }
            for &k in &self.whites {
                if self.lit(st, k) {
                    continue;
                }
                let opts = self.options(st, k);
                if opts.is_empty() {
                    return false;
                }
                if opts.len() == 1 {
                    if !self.set_bulb(st, opts[0]) {
                        return false;
                    }
                    changed = true;
                }
            }
        }
        true
    }

    fn search(&mut self, mut st: Vec<u8>) {
        if self.count >= self.limit || !self.complete {
            return;
        }
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            self.complete = false;
            return;
        }
        if !self.propagate(&mut st) {
            return;
        }
        let mut best: Option<Vec<usize>> = None;
        for &k in &self.whites {
            if self.lit(&st, k) {
                continue;
            }
            let opts = self.options(&st, k);
            if best.as_ref().is_none_or(|b| opts.len() < b.len()) {
                best = Some(opts);
            }
        }
        let Some(best) = best else {
            let exact = self.numbered.iter().all(|&k| {
                self.near[k].iter().filter(|&&m| st[m] == BULB).count() == self.cells[k] as usize
            });
            if exact {
                self.count += 1;
                if self.first.is_none() {
                    self.first = Some((0..st.len()).filter(|&k| st[k] == BULB).collect());
                }
            }
            return;
        };
        let pick = best[0];
        let mut a = st.clone();
        if self.set_bulb(&mut a, pick) {
            self.search(a);
        }
        st[pick] = EMPTY;
        self.search(st);
    }
}

/// Solutions of a board up to `limit`: (count, complete, the first one's bulbs). `complete` is
/// false when the search ran out of states.
pub fn count_solutions(n: usize, cells: &[i8], limit: usize) -> (usize, bool, Option<Vec<usize>>) {
    let lines = sight_lines(n, cells);
    let whites: Vec<usize> = (0..n * n).filter(|&k| cells[k] == WHITE).collect();
    let seen = (0..n * n)
        .map(|k| {
            if cells[k] != WHITE {
                return vec![];
            }
            let (h, v) = (&lines.segs[lines.h[k]], &lines.segs[lines.v[k]]);
            h.iter().chain(v).copied().filter(|&m| m != k).collect()
        })
        .collect();
    let mut solver = Solver {
        cells,
        whites,
        numbered: (0..n * n).filter(|&k| is_number(cells[k])).collect(),
        near: (0..n * n)
            .map(|k| {
                near(n, k)
                    .into_iter()
                    .filter(|&m| cells[m] == WHITE)
                    .collect()
            })
            .collect(),
        seen,
        lines,
        limit,
        count: 0,
        first: None,
        nodes: 0,
        complete: true,
    };
    solver.search(vec![UNKNOWN; n * n]);
    (solver.count, solver.complete, solver.first)
}

fn layout(rng: &mut Rng, n: usize, density: f64, symmetric: bool) -> Vec<i8> {
    let mut cells = vec![WHITE; n * n];
    for k in 0..n * n {
        let twin = n * n - 1 - k;
        if symmetric && twin < k {
            cells[k] = cells[twin];
        } else if rng.unit() < density {
            cells[k] = BLACK;
        }
    }
    cells
}

#[derive(Serialize)]
pub struct Board {
    pub size: usize,
    pub cells: Vec<i8>,
    pub bulbs: Vec<usize>,
    pub fallback: bool,
}

/// A board with exactly one solution: its cells and the solution's bulbs; `fallback` when no
/// random layout made one (a plain board of black rows).
pub fn make_board(
    rng: &mut Rng,
    n: usize,
    mut density: f64,
    numbered: f64,
    symmetric: bool,
) -> Board {
    for attempt in 0..ATTEMPTS {
        if attempt > 0 && attempt % 15 == 0 {
            density = (density + 0.04).min(0.4);
        }
        let mut cells = layout(rng, n, density, symmetric);
        if !cells.contains(&WHITE) {
            continue;
        }
        let lines = sight_lines(n, &cells);
        let mut solution = vec![false; n * n];
        let mut lit = vec![false; n * n];
        let mut order: Vec<usize> = (0..n * n).filter(|&k| cells[k] == WHITE).collect();
        rng.shuffle(&mut order);
        for k in order {
            // a random maximal set of bulbs
            if lit[k] {
                continue;
            }
            solution[k] = true;
            for &m in lines.segs[lines.h[k]].iter().chain(&lines.segs[lines.v[k]]) {
                lit[m] = true;
            }
        }
        for k in 0..n * n {
            if cells[k] != WHITE {
                cells[k] = near(n, k).iter().filter(|&&m| solution[m]).count() as i8;
            }
        }
        let (count, complete, _) = count_solutions(n, &cells, 2);
        if !complete || count != 1 {
            continue;
        }
        let mut blacks: Vec<usize> = (0..n * n).filter(|&k| cells[k] != WHITE).collect();
        rng.shuffle(&mut blacks);
        let target = (blacks.len() as f64 * numbered.clamp(0.0, 1.0)).round() as usize;
        let mut shown = blacks.len();
        for k in blacks {
            // numbers taken off while the solution stays the only one
            if shown <= target {
                break;
            }
            let keep = cells[k];
            cells[k] = BLACK;
            let (count, complete, _) = count_solutions(n, &cells, 2);
            if complete && count == 1 {
                shown -= 1;
            } else {
                cells[k] = keep;
            }
        }
        let bulbs = (0..n * n).filter(|&k| solution[k]).collect();
        return Board {
            size: n,
            cells,
            bulbs,
            fallback: false,
        };
    }
    fallback(n)
}

/// Every other row black and numbered: each white row lit by one bulb the numbers pin.
fn fallback(n: usize) -> Board {
    let mut cells = vec![WHITE; n * n];
    for r in (1..n).step_by(2) {
        (0..n).for_each(|c| cells[r * n + c] = BLACK);
    }
    let bulbs: Vec<usize> = (0..n).step_by(2).map(|r| r * n + r % n).collect();
    for k in 0..n * n {
        if cells[k] != WHITE {
            cells[k] = near(n, k).iter().filter(|m| bulbs.contains(m)).count() as i8;
        }
    }
    Board {
        size: n,
        cells,
        bulbs,
        fallback: true,
    }
}

/// What the screen shows for the bulbs placed: the lit cells, the bulbs that see another (or sit
/// off a white cell), the numbers with too many bulbs, and whether the board is solved.
#[derive(Serialize, Debug, PartialEq)]
pub struct Check {
    pub lit: Vec<usize>,
    pub clashes: Vec<usize>,
    pub over: Vec<usize>,
    pub solved: bool,
}

pub fn check(n: usize, cells: &[i8], bulbs: &[usize]) -> Check {
    let on = |k: usize| bulbs.contains(&k);
    let lines = sight_lines(n, cells);
    let mut lit = vec![false; n * n];
    let mut clash = vec![false; n * n];
    for run in &lines.segs {
        let here: Vec<usize> = run.iter().copied().filter(|&k| on(k)).collect();
        if here.len() > 1 {
            here.iter().for_each(|&k| clash[k] = true);
        }
        if !here.is_empty() {
            run.iter().for_each(|&k| lit[k] = true);
        }
    }
    bulbs
        .iter()
        .filter(|&&k| k >= n * n || cells[k] != WHITE)
        .for_each(|&k| {
            if k < n * n {
                clash[k] = true;
            }
        });
    let touching = |k: usize| near(n, k).into_iter().filter(|&m| on(m)).count();
    let over: Vec<usize> = (0..n * n)
        .filter(|&k| is_number(cells[k]) && touching(k) > cells[k] as usize)
        .collect();
    let numbers_exact = (0..n * n)
        .filter(|&k| is_number(cells[k]))
        .all(|k| touching(k) == cells[k] as usize);
    let all_lit = (0..n * n).all(|k| cells[k] != WHITE || lit[k]);
    let clashes: Vec<usize> = (0..n * n).filter(|&k| clash[k]).collect();
    let off_board = bulbs.iter().any(|&k| k >= n * n);
    Check {
        lit: (0..n * n).filter(|&k| lit[k]).collect(),
        solved: all_lit && clashes.is_empty() && numbers_exact && !off_board,
        clashes,
        over,
    }
}

/// Every white cell lit, no bulb in sight of another, every number's bulbs exact.
pub fn is_solved(n: usize, cells: &[i8], bulbs: &[usize]) -> bool {
    check(n, cells, bulbs).solved
}

// ---------------------------------------------------------------- Pocket Puzzles levels

/// A level's board size (from 1): 5 cells a side, growing to 10.
pub fn level_size(level: u32) -> usize {
    match level {
        0..=5 => 5,
        6..=12 => 6,
        13..=22 => 7,
        23..=34 => 8,
        35..=44 => 9,
        _ => 10,
    }
}

/// A level's board and its par time in seconds (3 s a cell).
pub fn level(level: u32) -> (Board, u32) {
    let n = level_size(level);
    // Numbers thin out as the levels climb: 80% at the start, 30% from level 40.
    let numbered = (0.8 - level.saturating_sub(1) as f64 * 0.5 / 39.0).max(0.3);
    let board = make_board(
        &mut Rng::for_level("light_up", level),
        n,
        0.2,
        numbered,
        true,
    );
    (board, 3 * (n * n) as u32)
}

/// The daily puzzle for a day (days since 1970): its board and par, the same on every phone.
pub fn daily(day: u32, size: usize, numbered: f64) -> (Board, u32) {
    let n = size.clamp(5, 10);
    let board = make_board(
        &mut Rng::for_level("light_up.daily", day),
        n,
        0.2,
        numbered,
        true,
    );
    (board, 3 * (n * n) as u32)
}

/// Stars for a level solved in `ms`: 3 within half the par, 2 within the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    let par_ms = par_s as u64 * 1000;
    if ms * 2 <= par_ms {
        3
    } else if ms <= par_ms {
        2
    } else {
        1
    }
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, cell_set, floor, issue, serve};
use serde_json::{Value, json};

/// The least time a person takes a cell of the board (La Promo's `MS_PER_CELL`).
const MS_PER_CELL: i64 = 250;

/// La Promo's settings that make a board (its points and clock stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub density_pct: u32,
    pub numbered_pct: u32,
    pub symmetric: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 7,
            density_pct: 20,
            numbered_pct: 50,
            symmetric: true,
        }
    }
}

/// The day's board as La Promo's content has it: its cells, the bulbs of its solution, and
/// whether no random layout came out (a plain board).
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub cells: Vec<i8>,
    pub solution: Vec<usize>,
    #[serde(default)]
    pub fallback: bool,
}

/// What the player has handed in: the cells holding a bulb.
#[derive(Serialize, Deserialize)]
pub struct State {
    pub answers: Value,
}

pub struct LightUp;

/// What a list of bulbs makes of the board, as La Promo's `score` reads it: `valid` (a list of
/// cells), `solved`, the bulbs `right` (in the solution) and `wrong` (on a white cell, not in it),
/// the solution's `need`, and the screen's `lit`, `clashes` and `over` for the valid bulbs.
fn judge(d: &Day, answers: &Value) -> Value {
    let n = d.size;
    let found = cell_set(answers, n * n);
    let valid = found.is_some();
    let bulbs: Vec<usize> = found.unwrap_or_default().into_iter().collect();
    let solution: std::collections::BTreeSet<usize> = d.solution.iter().copied().collect();
    let placed: Vec<usize> = bulbs
        .iter()
        .copied()
        .filter(|&k| d.cells[k] == WHITE)
        .collect();
    let right = placed.iter().filter(|k| solution.contains(k)).count();
    let marks = check(n, &d.cells, &bulbs);
    json!({"valid": valid, "solved": !bulbs.is_empty() && marks.solved, "right": right,
           "wrong": placed.len() - right, "need": solution.len(), "bulbs": bulbs.len(),
           "lit": marks.lit, "clashes": marks.clashes, "over": marks.over})
}

impl Game for LightUp {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(5..=10).contains(&s.size)
            || !(10..=35).contains(&s.density_pct)
            || s.numbered_pct > 100
        {
            return Err("size 5 to 10, density_pct 10 to 35, numbered_pct 0 to 100".into());
        }
        let b = make_board(
            &mut Rng::new(seed),
            s.size,
            f64::from(s.density_pct) / 100.0,
            f64::from(s.numbered_pct) / 100.0,
            s.symmetric,
        );
        Ok(Day {
            size: b.size,
            cells: b.cells,
            solution: b.bulbs,
            fallback: b.fallback,
        })
    }

    fn fits(d: &Day, _state: Option<&State>) -> bool {
        (5..=10).contains(&d.size)
            && d.cells.len() == d.size * d.size
            && d.cells.iter().all(|&c| (WHITE..=BLACK).contains(&c))
            && d.solution.iter().all(|&k| k < d.cells.len())
    }

    fn start(_d: &Day) -> State {
        State { answers: json!([]) }
    }

    fn view(d: &Day, _s: &State) -> Value {
        json!({"size": d.size, "cells": d.cells})
    }

    /// The bulbs handed in, marked: `valid`, `solved`, `right`, `wrong`, `need` and the screen's
    /// `lit`, `clashes`, `over`.
    fn check(d: &Day, answers: &Value, _args: &Value) -> Option<Value> {
        Some(judge(d, answers))
    }

    /// `valid`, `solved`, the bulbs `right` and `wrong` and the solution's `need`.
    fn result(d: &Day, s: &State) -> Value {
        let mut facts = judge(d, &s.answers);
        for key in ["lit", "clashes", "over"] {
            facts.as_object_mut().unwrap().remove(key);
        }
        facts
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"solution": d.solution})
    }

    /// A solution found from the numbers alone, its bulbs and whether it is the only one.
    fn solve(d: &Day) -> Option<Value> {
        let (count, complete, first) = count_solutions(d.size, &d.cells, 2);
        let moves = first.as_ref().map(Vec::len);
        Some(json!({"solution": first, "moves": moves, "unique": complete && count == 1}))
    }

    /// `min_time_ms`: 250 ms a cell.
    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        Some(floor((d.size * d.size) as i64 * MS_PER_CELL))
    }

    fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
        Some(if d.fallback {
            vec![issue(
                "fallback",
                "warn",
                "No random board came out: this day plays a plain one.",
            )]
        } else {
            vec![]
        })
    }
}

/// Every `light_up.*` call: the contract's, and Mossgrid's own `check` (cells and bulbs, no
/// puzzle).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if matches!(name, "check") && args.get("puzzle").is_none() {
        return None;
    }
    serve::<LightUp>(name, args)
}
