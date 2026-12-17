//! Safe Sweep: Minesweeper that never needs a guess. Mines go away from the start, then a logic
//! solver plays from it; while it gets stuck, a mine on its frontier moves somewhere unexplored (or
//! is taken off), so every board clears by logic alone. The same rules as the server's
//! `apps/api/app/games/safe_sweep/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const FIXES: usize = 600;
const MOVE_UNTIL: usize = 450;

pub fn neighbours(rows: usize, cols: usize, k: usize) -> Vec<usize> {
    let (r, c) = ((k / cols) as isize, (k % cols) as isize);
    let mut out = vec![];
    for rr in r - 1..=r + 1 {
        for cc in c - 1..=c + 1 {
            if (rr, cc) != (r, c)
                && rr >= 0
                && cc >= 0
                && (rr as usize) < rows
                && (cc as usize) < cols
            {
                out.push(rr as usize * cols + cc as usize);
            }
        }
    }
    out
}

pub fn counts_of(rows: usize, cols: usize, mines: &[bool]) -> Vec<usize> {
    (0..rows * cols)
        .map(|k| {
            neighbours(rows, cols, k)
                .iter()
                .filter(|&&m| mines[m])
                .count()
        })
        .collect()
}

/// Open `k`, and through zeros every cell around them.
pub fn flood(
    rows: usize,
    cols: usize,
    counts: &[usize],
    mines: &[bool],
    opened: &mut [bool],
    k: usize,
) {
    let mut stack = vec![k];
    while let Some(x) = stack.pop() {
        if opened[x] || mines[x] {
            continue;
        }
        opened[x] = true;
        if counts[x] == 0 {
            stack.extend(
                neighbours(rows, cols, x)
                    .into_iter()
                    .filter(|&m| !opened[m]),
            );
        }
    }
}

/// Play by logic alone from the start: single cells, overlapping pairs, the mine total. The cells
/// opened and flagged when it stops.
pub fn logic_solve(
    rows: usize,
    cols: usize,
    mines: &[bool],
    start: usize,
) -> (Vec<bool>, Vec<bool>) {
    let n = rows * cols;
    let counts = counts_of(rows, cols, mines);
    let near: Vec<Vec<usize>> = (0..n).map(|k| neighbours(rows, cols, k)).collect();
    let mut opened = vec![false; n];
    let mut flagged = vec![false; n];
    let total = mines.iter().filter(|&&m| m).count();
    flood(rows, cols, &counts, mines, &mut opened, start);
    let mut progress = true;
    while progress {
        progress = false;
        let mut cons: Vec<(BTreeSet<usize>, isize)> = vec![];
        for k in (0..n).filter(|&k| opened[k] && counts[k] > 0) {
            let unknown: BTreeSet<usize> = near[k]
                .iter()
                .copied()
                .filter(|&m| !opened[m] && !flagged[m])
                .collect();
            if !unknown.is_empty() {
                let flags = near[k].iter().filter(|&&m| flagged[m]).count();
                cons.push((unknown, counts[k] as isize - flags as isize));
            }
        }
        let reveal = |cells: &BTreeSet<usize>,
                      opened: &mut [bool],
                      flagged: &[bool],
                      progress: &mut bool| {
            for &m in cells {
                if !opened[m] && !flagged[m] {
                    flood(rows, cols, &counts, mines, opened, m);
                    *progress = true;
                }
            }
        };
        let mark = |cells: &BTreeSet<usize>,
                    opened: &[bool],
                    flagged: &mut [bool],
                    progress: &mut bool| {
            for &m in cells {
                if !flagged[m] && !opened[m] {
                    flagged[m] = true;
                    *progress = true;
                }
            }
        };
        for (cells, left) in &cons {
            if *left == 0 {
                reveal(cells, &mut opened, &flagged, &mut progress);
            } else if *left == cells.len() as isize {
                mark(cells, &opened, &mut flagged, &mut progress);
            }
        }
        if progress {
            continue;
        }
        'pairs: for (i, (a, a_left)) in cons.iter().enumerate() {
            for (j, (b, b_left)) in cons.iter().enumerate() {
                if i == j || progress || a.is_disjoint(b) {
                    continue;
                }
                let only_a: BTreeSet<usize> = a.difference(b).copied().collect();
                let only_b: BTreeSet<usize> = b.difference(a).copied().collect();
                let d = a_left - b_left;
                if d == only_a.len() as isize {
                    mark(&only_a, &opened, &mut flagged, &mut progress);
                    reveal(&only_b, &mut opened, &flagged, &mut progress);
                } else if only_a.is_empty() && d == 0 && !only_b.is_empty() {
                    reveal(&only_b, &mut opened, &flagged, &mut progress);
                }
            }
            if progress {
                break 'pairs;
            }
        }
        if progress {
            continue;
        }
        let unknown_all: BTreeSet<usize> = (0..n).filter(|&k| !opened[k] && !flagged[k]).collect();
        let left = total - flagged.iter().filter(|&&f| f).count();
        if !unknown_all.is_empty() && left == 0 {
            reveal(&unknown_all, &mut opened, &flagged, &mut progress);
        } else if !unknown_all.is_empty() && left == unknown_all.len() {
            mark(&unknown_all, &opened, &mut flagged, &mut progress);
        }
    }
    (opened, flagged)
}

/// A board logic clears from its start: its size, the start and the mines.
#[derive(Serialize, Debug, PartialEq)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
    pub start: usize,
    pub mines: Vec<usize>,
}

pub fn make_board(rng: &mut Rng, rows: usize, cols: usize, want: usize) -> Board {
    let n = rows * cols;
    let r = (rows as f64 / 3.0 + rng.unit() * (rows as f64 / 3.0)) as usize;
    let c = (cols as f64 / 3.0 + rng.unit() * (cols as f64 / 3.0)) as usize;
    let start = r * cols + c;
    let mut safe = neighbours(rows, cols, start);
    safe.push(start);
    // Mines on at most 30% of the cells away from the start's 3 × 3.
    let want = want.min((n - safe.len()) * 3 / 10).max(1);
    let mut spots: Vec<usize> = (0..n).filter(|k| !safe.contains(k)).collect();
    rng.shuffle(&mut spots);
    let mut mines = vec![false; n];
    spots.iter().take(want).for_each(|&k| mines[k] = true);
    let mine_count = |m: &[bool]| m.iter().filter(|&&x| x).count();
    for fix in 0..FIXES {
        let (opened, flagged) = logic_solve(rows, cols, &mines, start);
        if opened.iter().filter(|&&o| o).count() == n - mine_count(&mines) {
            break;
        }
        let (mut stuck, mut far) = (vec![], vec![]);
        for k in 0..n {
            if opened[k] || flagged[k] {
                continue;
            }
            if neighbours(rows, cols, k).iter().any(|&m| opened[m]) {
                if mines[k] {
                    stuck.push(k);
                }
            } else if !mines[k] && !safe.contains(&k) {
                far.push(k);
            }
        }
        if stuck.is_empty() {
            break;
        }
        mines[stuck[rng.below(stuck.len())]] = false;
        if !far.is_empty() && fix < MOVE_UNTIL {
            mines[far[rng.below(far.len())]] = true;
        }
    }
    for _ in 0..n {
        // Last resort: take mines off until logic clears it.
        let (opened, flagged) = logic_solve(rows, cols, &mines, start);
        if opened.iter().filter(|&&o| o).count() == n - mine_count(&mines) {
            break;
        }
        let Some(loose) = (0..n).find(|&k| mines[k] && !flagged[k]) else {
            break;
        };
        mines[loose] = false;
    }
    Board {
        rows,
        cols,
        start,
        mines: (0..n).filter(|&k| mines[k]).collect(),
    }
}

/// The cells open after a tap on `k` (with the zeros' flood), from those already open.
pub fn open(rows: usize, cols: usize, mines: &[usize], opened: &[usize], k: usize) -> Vec<usize> {
    let n = rows * cols;
    let mut is_mine = vec![false; n];
    mines.iter().for_each(|&m| is_mine[m] = true);
    let mut open = vec![false; n];
    opened.iter().for_each(|&o| open[o] = true);
    flood(
        rows,
        cols,
        &counts_of(rows, cols, &is_mine),
        &is_mine,
        &mut open,
        k,
    );
    (0..n).filter(|&c| open[c]).collect()
}

/// A level's (rows, columns, mines, par seconds), from 1.
fn level_row(level: u32) -> (usize, usize, usize, u32) {
    match level {
        0..=8 => (8, 8, 8, 40),
        9..=18 => (10, 8, 12, 60),
        19..=30 => (12, 9, 18, 90),
        31..=42 => (14, 10, 26, 130),
        _ => (16, 10, 34, 170),
    }
}

pub fn level(level: u32) -> (Board, u32) {
    let (rows, cols, mines, par) = level_row(level);
    (
        make_board(&mut Rng::for_level("safe_sweep", level), rows, cols, mines),
        par,
    )
}

pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (rows, cols, mines, par) = level_row(like);
    (
        make_board(
            &mut Rng::for_level("safe_sweep.daily", day),
            rows,
            cols,
            mines,
        ),
        par,
    )
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, Moved, Step, issue, playing, refuse, serve, whole};
use serde_json::{Value, json};

/// A cell in the view that is hidden; open cells show their count, a mine hit shows `BOOM`.
const HIDDEN: i64 = -1;
const BOOM: i64 = 9;

/// La Promo's settings the rules read (its points and `par_s` stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub lives: usize,
    pub chording: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 480,
            rows: 12,
            cols: 8,
            mines: 16,
            lives: 1,
            chording: true,
        }
    }
}

/// The day's board as La Promo's content has it (`asked`: the mines the settings asked for), with
/// the clock, the lives and whether a tap on a number opens around it.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub rows: usize,
    pub cols: usize,
    #[serde(default)]
    pub asked: usize,
    pub mines: Vec<usize>,
    pub start: usize,
    pub time_limit_s: i64,
    pub lives: usize,
    pub chording: bool,
}

/// The cells opened, the mines hit, whether it is over and cleared (and when, on the clock).
#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub opened: Vec<usize>,
    pub booms: Vec<usize>,
    pub finished: bool,
    pub won: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won_ms: Option<i64>,
}

pub struct SafeSweep;

fn mine_flags(d: &Day) -> Vec<bool> {
    let mut is = vec![false; d.rows * d.cols];
    d.mines.iter().for_each(|&m| is[m] = true);
    is
}

impl Game for SafeSweep {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(8..=20).contains(&s.rows)
            || !(6..=10).contains(&s.cols)
            || !(5..=60).contains(&s.mines)
            || s.lives > 3
            || !(10..=900).contains(&s.time_limit_s)
        {
            return Err(
                "rows 8 to 20, cols 6 to 10, mines 5 to 60, lives 0 to 3, time_limit_s 10 to 900"
                    .into(),
            );
        }
        let b = make_board(&mut Rng::new(seed), s.rows, s.cols, s.mines);
        Ok(Day {
            rows: b.rows,
            cols: b.cols,
            asked: s.mines,
            mines: b.mines,
            start: b.start,
            time_limit_s: s.time_limit_s,
            lives: s.lives,
            chording: s.chording,
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let n = d.rows * d.cols;
        (1..=20).contains(&d.rows)
            && (1..=20).contains(&d.cols)
            && d.mines.iter().all(|&m| m < n)
            && d.mines.len() < n
            && d.start < n
            && state.is_none_or(|s| s.opened.iter().chain(&s.booms).all(|&k| k < n))
    }

    fn start(_d: &Day) -> State {
        State {
            opened: vec![],
            booms: vec![],
            finished: false,
            won: false,
            won_ms: None,
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        let counts = counts_of(d.rows, d.cols, &mine_flags(d));
        let mut cells = vec![HIDDEN; d.rows * d.cols];
        s.opened.iter().for_each(|&k| cells[k] = counts[k] as i64);
        s.booms.iter().for_each(|&k| cells[k] = BOOM);
        json!({"rows": d.rows, "cols": d.cols, "mines": d.mines.len(), "start": d.start,
               "cells": cells, "lives": d.lives,
               "lives_left": d.lives.saturating_sub(s.booms.len()),
               "finished": s.finished, "won": s.won})
    }

    /// `{open: cell}` a hidden cell, or `{chord: cell, flags: [cells]}` the cells around an open
    /// number whose mines are flagged (or hit). A mine hit uses a life; one more than the lives
    /// ends the game, as does the clock (the move at or past it counts). The answer has the
    /// cells opened with their counts, the mines hit and the lives left.
    fn step(
        d: &Day,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some((|| {
            playing(s.finished)?;
            let n = d.rows * d.cols;
            let mines = mine_flags(d);
            let counts = counts_of(d.rows, d.cols, &mines);
            let mut opened = vec![false; n];
            s.opened.iter().for_each(|&k| opened[k] = true);
            let mut boomed = vec![false; n];
            s.booms.iter().for_each(|&k| boomed[k] = true);
            let targets: Vec<usize> = if let Some(k) = whole(mv.get("open"), 0, n as i64 - 1) {
                let k = k as usize;
                if opened[k] || boomed[k] {
                    return Err(refuse("already_open", "That cell is open."));
                }
                vec![k]
            } else if let Some(k) = whole(mv.get("chord"), 0, n as i64 - 1) {
                let k = k as usize;
                if !d.chording {
                    return Err(refuse("invalid_move", "Opening around a number is off."));
                }
                let around = neighbours(d.rows, d.cols, k);
                let flags = crate::game::int_list(
                    mv.get("flags").unwrap_or(&Value::Null),
                    0,
                    n as i64 - 1,
                    8,
                );
                let Some(flags) = flags.filter(|_| opened[k] && counts[k] > 0) else {
                    return Err(refuse("invalid_move", "Tap an open number."));
                };
                let mut marked: Vec<usize> = flags
                    .iter()
                    .map(|&m| m as usize)
                    .filter(|m| around.contains(m) && !opened[*m])
                    .collect();
                marked.extend(around.iter().copied().filter(|&m| boomed[m]));
                marked.sort();
                marked.dedup();
                if marked.len() != counts[k] {
                    return Err(refuse(
                        "chord_count",
                        "Flag as many mines as the number first.",
                    ));
                }
                around
                    .iter()
                    .copied()
                    .filter(|m| !opened[*m] && !marked.contains(m))
                    .collect()
            } else {
                return Err(refuse("invalid_move", "Open a cell."));
            };
            let before = opened.clone();
            let mut hit = vec![];
            for m in targets {
                if mines[m] {
                    boomed[m] = true;
                    hit.push(m);
                } else {
                    flood(d.rows, d.cols, &counts, &mines, &mut opened, m);
                }
            }
            let cells = |flags: &[bool]| -> Vec<usize> { (0..n).filter(|&k| flags[k]).collect() };
            let (now, booms) = (cells(&opened), cells(&boomed));
            let won = now.len() == n - d.mines.len();
            let lost = booms.len() > d.lives;
            let late = elapsed_ms >= d.time_limit_s * 1000;
            let finished = won || lost || late;
            let lives_left = d.lives.saturating_sub(booms.len());
            let answer = json!({
                "opened": (0..n).filter(|&k| opened[k] && !before[k])
                    .map(|k| json!([k, counts[k]])).collect::<Vec<_>>(),
                "booms": hit, "lives_left": lives_left, "won": won, "finished": finished});
            Ok(Step {
                state: State {
                    opened: now,
                    booms,
                    finished,
                    won,
                    won_ms: if won { Some(elapsed_ms) } else { s.won_ms },
                },
                answer,
                finished,
                pause_ms: 0,
            })
        })())
    }

    /// Whether it was `won` (and `won_ms`, when on the clock), the safe cells `opened` of all the
    /// `safe` ones, the mines hit (`booms`) and the `lives_used` of the `lives`.
    fn result(d: &Day, s: &State) -> Value {
        json!({"won": s.won, "won_ms": s.won_ms, "opened": s.opened.len(),
               "safe": d.rows * d.cols - d.mines.len(), "booms": s.booms.len(),
               "lives": d.lives, "lives_used": s.booms.len().min(d.lives),
               "finished": s.finished})
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"mines": d.mines})
    }

    /// A board with fewer mines than asked (fewer keep it guess-free).
    fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
        Some(if d.mines.len() >= d.asked {
            vec![]
        } else {
            vec![issue(
                "fewer_mines",
                "warn",
                &format!(
                    "{} mines, not {}: fewer keep it guess-free.",
                    d.mines.len(),
                    d.asked
                ),
            )]
        })
    }
}

/// Every `safe_sweep.*` call of the contract (Mossgrid's `open`, `level` and `daily` are not its
/// names and fall through).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<SafeSweep>(name, args)
}
