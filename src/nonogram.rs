//! Nonogram (LaPromo's Pixel Art): the numbers beside a row or column are its runs of filled
//! squares, in order; fill the picture from them. Every puzzle is solvable by line logic alone, so
//! it has exactly one solution. The same rules as the server's
//! `apps/api/app/games/pixel_art/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const UNKNOWN: i8 = -1;
pub const EMPTY: i8 = 0;
pub const FILLED: i8 = 1;
const BLOB_TRIES: usize = 30;

/// The runs of filled squares of a line, in order.
pub fn line_clue(line: &[i8]) -> Vec<usize> {
    let (mut out, mut run) = (vec![], 0);
    for &v in line {
        if v == FILLED {
            run += 1;
        } else if run > 0 {
            out.push(run);
            run = 0;
        }
    }
    if run > 0 {
        out.push(run);
    }
    out
}

/// The clues of a picture (rows of 0/1): its rows' and its columns'.
pub fn clues(picture: &[Vec<i8>]) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let rows = picture.iter().map(|r| line_clue(r)).collect();
    let cols = (0..picture[0].len())
        .map(|c| line_clue(&picture.iter().map(|r| r[c]).collect::<Vec<_>>()))
        .collect();
    (rows, cols)
}

/// A line (-1 unknown, 0 empty, 1 filled) with every square its clue forces set, or None when no
/// arrangement fits.
pub fn solve_line(line: &[i8], clue: &[usize]) -> Option<Vec<i8>> {
    let (n, k) = (line.len(), clue.len());
    let block_ok = |i: usize, length: usize| {
        i + length <= n
            && !line[i..i + length].contains(&EMPTY)
            && (i + length == n || line[i + length] != FILLED)
    };
    // fits[i][j]: clue blocks j.. fit in squares i..
    let mut fits = vec![vec![false; k + 1]; n + 2];
    for i in (0..=n + 1).rev() {
        for j in (0..=k).rev() {
            if i >= n {
                fits[i][j] = j == k;
                continue;
            }
            let mut ok = line[i] != FILLED && fits[i + 1][j];
            if !ok && j < k && block_ok(i, clue[j]) {
                ok = fits[n.min(i + clue[j] + 1)][j + 1];
            }
            fits[i][j] = ok;
        }
    }
    if !fits[0][0] {
        return None;
    }
    let (mut can_fill, mut can_empty) = (vec![false; n], vec![false; n]);
    let mut seen = vec![vec![false; k + 1]; n + 1];
    seen[0][0] = true;
    let mut stack = vec![(0usize, 0usize)];
    while let Some((i, j)) = stack.pop() {
        if i >= n {
            continue;
        }
        if line[i] != FILLED && fits[i + 1][j] {
            can_empty[i] = true;
            if !seen[i + 1][j] {
                seen[i + 1][j] = true;
                stack.push((i + 1, j));
            }
        }
        if j < k && block_ok(i, clue[j]) {
            let next = n.min(i + clue[j] + 1);
            if fits[next][j + 1] {
                can_fill[i..i + clue[j]].iter_mut().for_each(|c| *c = true);
                if i + clue[j] < n {
                    can_empty[i + clue[j]] = true;
                }
                if !seen[next][j + 1] {
                    seen[next][j + 1] = true;
                    stack.push((next, j + 1));
                }
            }
        }
    }
    Some(
        line.iter()
            .enumerate()
            .map(|(i, &v)| match (v, can_fill[i], can_empty[i]) {
                (UNKNOWN, true, false) => FILLED,
                (UNKNOWN, false, true) => EMPTY,
                _ => v,
            })
            .collect(),
    )
}

/// Line logic until stuck: the squares (-1 where undecided) and whether it solved them all.
pub fn line_solve(rows: &[Vec<usize>], cols: &[Vec<usize>]) -> (Vec<Vec<i8>>, bool) {
    let (h, w) = (rows.len(), cols.len());
    let mut cells = vec![vec![UNKNOWN; w]; h];
    let (mut dirty_rows, mut dirty_cols): (Vec<bool>, Vec<bool>) = (vec![true; h], vec![true; w]);
    for _ in 0..500 {
        if !dirty_rows.contains(&true) && !dirty_cols.contains(&true) {
            break;
        }
        let mut next_rows = vec![false; h];
        let mut next_cols = dirty_cols.clone();
        for r in (0..h).filter(|&r| dirty_rows[r]) {
            let Some(found) = solve_line(&cells[r], &rows[r]) else {
                return (cells, false);
            };
            for (c, &v) in found.iter().enumerate() {
                if v != cells[r][c] {
                    cells[r][c] = v;
                    next_cols[c] = true;
                }
            }
        }
        for c in (0..w).filter(|&c| next_cols[c]) {
            let col: Vec<i8> = cells.iter().map(|row| row[c]).collect();
            let Some(found) = solve_line(&col, &cols[c]) else {
                return (cells, false);
            };
            for (r, &v) in found.iter().enumerate() {
                if v != cells[r][c] {
                    cells[r][c] = v;
                    next_rows[r] = true;
                }
            }
        }
        dirty_rows = next_rows;
        dirty_cols = vec![false; w];
    }
    let solved = cells.iter().flatten().all(|&v| v != UNKNOWN);
    (cells, solved)
}

/// A random blobby picture nudged until line logic solves it (None if it never does).
fn random_solvable(rng: &mut Rng, n: usize) -> Option<Vec<Vec<i8>>> {
    for _ in 0..BLOB_TRIES {
        let density = 0.5 + rng.unit() * 0.15;
        let mut grid: Vec<Vec<i8>> = (0..n)
            .map(|_| (0..n).map(|_| (rng.unit() < density) as i8).collect())
            .collect();
        if n >= 8 {
            // One smoothing pass: a square follows the majority of its 3 × 3 block.
            let old = grid.clone();
            for r in 0..n {
                for c in 0..n {
                    let (mut s, mut m) = (0, 0);
                    for dr in -1i32..=1 {
                        for dc in -1i32..=1 {
                            let (rr, cc) = (r as i32 + dr, c as i32 + dc);
                            if rr >= 0 && cc >= 0 && (rr as usize) < n && (cc as usize) < n {
                                s += old[rr as usize][cc as usize] as i32;
                                m += 1;
                            }
                        }
                    }
                    grid[r][c] = if s * 2 > m {
                        1
                    } else if s * 2 < m {
                        0
                    } else {
                        old[r][c]
                    };
                }
            }
        }
        for _ in 0..3 * n {
            let (rows, cols) = clues(&grid);
            let (cells, solved) = line_solve(&rows, &cols);
            if solved {
                let filled: usize = grid.iter().flatten().map(|&v| v as usize).sum();
                let area = (n * n) as f64;
                if (area * 0.3..=area * 0.8).contains(&(filled as f64)) {
                    return Some(grid);
                }
                break;
            }
            let unknown: Vec<(usize, usize)> = (0..n)
                .flat_map(|r| (0..n).map(move |c| (r, c)))
                .filter(|&(r, c)| cells[r][c] == UNKNOWN)
                .collect();
            if unknown.is_empty() {
                break;
            }
            let (r, c) = unknown[rng.below(unknown.len())];
            grid[r][c] = 1 - grid[r][c];
        }
    }
    None
}

/// A puzzle: its clues, and the picture they draw.
#[derive(Serialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub rows: Vec<Vec<usize>>,
    pub cols: Vec<Vec<usize>>,
    pub picture: Vec<Vec<i8>>,
}

fn puzzle(rng: &mut Rng, n: usize) -> Puzzle {
    // A plain checker of solid rows is the fallback, never seen at these sizes.
    let picture =
        random_solvable(rng, n).unwrap_or_else(|| (0..n).map(|r| vec![(r % 2) as i8; n]).collect());
    let (rows, cols) = clues(&picture);
    Puzzle {
        size: n,
        rows,
        cols,
        picture,
    }
}

/// What the screen shows: which rows' and columns' clues the filled squares match, and whether
/// all of them do (then the picture is the one solution).
#[derive(Serialize)]
pub struct Check {
    pub rows_done: Vec<bool>,
    pub cols_done: Vec<bool>,
    pub solved: bool,
}

pub fn check(rows: &[Vec<usize>], cols: &[Vec<usize>], grid: &[Vec<i8>]) -> Check {
    let filled = |v: i8| if v == FILLED { FILLED } else { EMPTY };
    let rows_done: Vec<bool> = grid
        .iter()
        .zip(rows)
        .map(|(r, clue)| line_clue(&r.iter().map(|&v| filled(v)).collect::<Vec<_>>()) == *clue)
        .collect();
    let cols_done: Vec<bool> = cols
        .iter()
        .enumerate()
        .map(|(c, clue)| line_clue(&grid.iter().map(|r| filled(r[c])).collect::<Vec<_>>()) == *clue)
        .collect();
    let solved = rows_done.iter().chain(&cols_done).all(|&d| d);
    Check {
        rows_done,
        cols_done,
        solved,
    }
}

fn level_row(level: u32) -> (usize, u32) {
    match level {
        0..=10 => (5, 30),
        11..=20 => (7, 60),
        21..=32 => (10, 120),
        33..=42 => (12, 180),
        _ => (15, 300),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (n, par) = level_row(level);
    (puzzle(&mut Rng::for_level("nonogram", level), n), par)
}

pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (n, par) = level_row(like);
    (puzzle(&mut Rng::for_level("nonogram.daily", day), n), par)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Pixel Art: `pixel_art.*`; this file's `nonogram.*` calls are Mossgrid's)

use crate::game::{Game, Moved, Step, floor, int_list, playing, refuse, serve, whole};
use serde_json::{Value, json};

/// A square ✕-marked, and a wrong fill that was shown at once (locked).
const MARKED: i8 = 2;
const WRONG: i8 = 3;
/// The least time a person takes a filled square (La Promo's `MS_PER_CELL`).
const MS_PER_CELL: i64 = 150;

/// La Promo's settings the rules read (its points, clock and par stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    /// `random`, or `icons` (the hand-drawn ones come as `content`).
    pub source: String,
    pub show_mistakes: bool,
    pub lives: usize,
    pub auto_cross: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 10,
            source: "random".into(),
            show_mistakes: true,
            lives: 3,
            auto_cross: true,
        }
    }
}

/// The day's picture as La Promo's content has it (`name` and `colours` null for a random one),
/// with the rules of its mistakes.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub rows: Vec<Vec<usize>>,
    pub cols: Vec<Vec<usize>>,
    pub name: Option<String>,
    pub picture: Vec<Vec<i8>>,
    pub colours: Value,
    pub show_mistakes: bool,
    pub lives: usize,
    pub auto_cross: bool,
}

/// The squares (0 empty, 1 filled, 2 ✕, 3 a wrong fill locked), the wrong squares so far, and how
/// it ended (`solved`, and `ended_ms` on the clock).
#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub cells: Vec<Vec<i8>>,
    pub mistakes: usize,
    pub finished: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solved: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_ms: Option<i64>,
}

pub struct PixelArt;

fn done_line(line: &[i8], clue: &[usize]) -> bool {
    line_clue(line) == clue
}

/// The grid after a stroke and the wrong squares it made: each square that is as the stroke began
/// (`from`) becomes `to`; a wrong fill (shown at once) is locked and ends the stroke.
fn stroke(
    d: &Day,
    grid: &[Vec<i8>],
    from: i8,
    to: i8,
    cells: &[(usize, usize)],
) -> (Vec<Vec<i8>>, usize) {
    let n = d.size;
    let mut grid = grid.to_vec();
    let mut mistakes = 0;
    for &(r, c) in cells {
        let cur = grid[r][c];
        if cur == WRONG || cur != from {
            continue;
        }
        if to == FILLED && d.show_mistakes && d.picture[r][c] == 0 {
            grid[r][c] = WRONG;
            mistakes += 1;
            break;
        }
        grid[r][c] = to;
        if d.auto_cross && to == FILLED {
            if done_line(&grid[r], &d.rows[r]) {
                grid[r].iter_mut().for_each(|v| {
                    if *v == EMPTY {
                        *v = MARKED;
                    }
                });
            }
            let col: Vec<i8> = grid.iter().map(|row| row[c]).collect();
            if done_line(&col, &d.cols[c]) {
                for row in grid.iter_mut().take(n) {
                    if row[c] == EMPTY {
                        row[c] = MARKED;
                    }
                }
            }
        }
    }
    (grid, mistakes)
}

fn picture_solved(d: &Day, grid: &[Vec<i8>]) -> bool {
    grid.iter().enumerate().all(|(r, row)| {
        row.iter()
            .enumerate()
            .all(|(c, &v)| (v == FILLED) == (d.picture[r][c] != 0))
    })
}

/// The squares filled right, filled wrong (not shown at once) and the picture's squares.
fn tally(d: &Day, grid: &[Vec<i8>]) -> (usize, usize, usize) {
    let (mut right, mut wrong, mut need) = (0, 0, 0);
    for (r, row) in grid.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            let want = d.picture[r][c] != 0;
            need += usize::from(want);
            right += usize::from(v == FILLED && want);
            wrong += usize::from(v == FILLED && !want);
        }
    }
    (right, wrong, need)
}

fn end(grid: Vec<Vec<i8>>, mistakes: usize, why: &str, elapsed_ms: i64) -> Moved<State> {
    let answer = json!({"result": why, "cells": grid, "mistakes": mistakes});
    Ok(Step {
        state: State {
            cells: grid,
            mistakes,
            finished: true,
            solved: Some(why == "solved"),
            ended_ms: Some(elapsed_ms),
        },
        answer,
        finished: true,
        pause_ms: 0,
    })
}

impl Game for PixelArt {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    /// A random picture line logic solves, else (`source: icons`, or none came) one of the hand-
    /// drawn icons of this size from `content: {icons: {"5": [{name, rows}], …}, palette: {char:
    /// colour}, avoid: [names]}` (an icon the days around don't show if there is one).
    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Day, String> {
        if ![5, 10, 15].contains(&s.size)
            || !["random", "icons"].contains(&s.source.as_str())
            || s.lives > 9
        {
            return Err("size 5, 10 or 15, source random or icons, lives 0 to 9".into());
        }
        let n = s.size;
        let mut rng = Rng::new(seed);
        let grid = if s.source == "random" {
            random_solvable(&mut rng, n)
        } else {
            None
        };
        let (name, picture, colours) = match grid {
            Some(grid) => (None, grid, Value::Null),
            None => {
                let all = content["icons"][n.to_string()]
                    .as_array()
                    .filter(|l| !l.is_empty());
                let all = all.ok_or("No random picture came out: send the icons as content")?;
                let avoid: Vec<&str> = content["avoid"]
                    .as_array()
                    .map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
                let fresh: Vec<&Value> = all
                    .iter()
                    .filter(|i| !i["name"].as_str().is_some_and(|x| avoid.contains(&x)))
                    .collect();
                let pool: Vec<&Value> = if fresh.is_empty() {
                    all.iter().collect()
                } else {
                    fresh
                };
                let icon = pool[rng.below(pool.len())];
                let rows: Vec<&str> = icon["rows"]
                    .as_array()
                    .ok_or("an icon has rows")?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let picture = rows
                    .iter()
                    .map(|r| r.chars().map(|ch| i8::from(ch != '.')).collect())
                    .collect();
                let colours = rows
                    .iter()
                    .map(|r| {
                        r.chars()
                            .map(|ch| {
                                if ch == '.' {
                                    Value::Null
                                } else {
                                    content["palette"][ch.to_string()].clone()
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                (
                    icon["name"].as_str().map(str::to_string),
                    picture,
                    json!(colours),
                )
            }
        };
        let (rows, cols) = clues(&picture);
        Ok(Day {
            size: n,
            rows,
            cols,
            name,
            picture,
            colours,
            show_mistakes: s.show_mistakes,
            lives: s.lives,
            auto_cross: s.auto_cross,
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let n = d.size;
        let square = |g: &Vec<Vec<i8>>, hi: i8| {
            g.len() == n
                && g.iter()
                    .all(|r| r.len() == n && r.iter().all(|&v| (0..=hi).contains(&v)))
        };
        (1..=20).contains(&n)
            && square(&d.picture, 1)
            && d.rows.len() == n
            && d.cols.len() == n
            && state.is_none_or(|s| square(&s.cells, WRONG))
    }

    fn start(d: &Day) -> State {
        State {
            cells: vec![vec![EMPTY; d.size]; d.size],
            mistakes: 0,
            finished: false,
            solved: None,
            ended_ms: None,
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        json!({"size": d.size, "rows": d.rows, "cols": d.cols, "cells": s.cells,
               "mistakes": s.mistakes, "finished": s.finished})
    }

    /// `{from: 0, to: 1, cells: [[row, col], …]}`: a stroke over squares (0 empty, 1 filled, 2 ✕):
    /// each square that is as the stroke began becomes `to`; a wrong fill shown at once is locked
    /// and ends the stroke (a mistake). `{type: "give_up"}` ends the game. The answer is the
    /// result (`ok`, `solved`, `out_of_lives`, `gave_up`), the squares and the mistakes.
    fn step(
        d: &Day,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some((|| {
            playing(s.finished)?;
            if mv.get("type").and_then(Value::as_str) == Some("give_up") {
                return end(s.cells.clone(), s.mistakes, "gave_up", elapsed_ms);
            }
            let n = d.size;
            let (from, to) = (whole(mv.get("from"), 0, 2), whole(mv.get("to"), 0, 2));
            let raw = mv
                .get("cells")
                .and_then(Value::as_array)
                .filter(|l| l.len() <= n * n);
            let (Some(from), Some(to), Some(raw)) = (from, to, raw) else {
                return Err(refuse(
                    "invalid_move",
                    "Send the stroke's squares and what they become.",
                ));
            };
            if from == to {
                return Err(refuse(
                    "invalid_move",
                    "Send the stroke's squares and what they become.",
                ));
            }
            let cells: Option<Vec<(usize, usize)>> = raw
                .iter()
                .map(|p| {
                    let p = int_list(p, 0, n as i64 - 1, 2)?;
                    (p.len() == 2).then(|| (p[0] as usize, p[1] as usize))
                })
                .collect();
            let cells =
                cells.ok_or_else(|| refuse("invalid_move", "Send each square as [row, col]."))?;
            let (grid, wrong) = stroke(d, &s.cells, from as i8, to as i8, &cells);
            let mistakes = s.mistakes + wrong;
            if picture_solved(d, &grid) {
                return end(grid, mistakes, "solved", elapsed_ms);
            }
            if d.show_mistakes && d.lives > 0 && mistakes >= d.lives {
                return end(grid, mistakes, "out_of_lives", elapsed_ms);
            }
            let answer = json!({"result": "ok", "cells": grid, "mistakes": mistakes});
            Ok(Step {
                state: State {
                    cells: grid,
                    mistakes,
                    ..s.clone()
                },
                answer,
                finished: false,
                pause_ms: 0,
            })
        })())
    }

    /// Whether the picture was `solved` (and when, `ended_ms`), the wrong squares shown at once
    /// (`mistakes`), and the squares `right`, `wrong` (filled, not shown at once) of the
    /// picture's `need`.
    fn result(d: &Day, s: &State) -> Value {
        let (right, wrong, need) = tally(d, &s.cells);
        json!({"solved": s.solved.unwrap_or(false), "ended_ms": s.ended_ms,
               "mistakes": s.mistakes, "right": right, "wrong": wrong, "need": need,
               "finished": s.finished})
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"name": d.name, "picture": d.picture, "colours": d.colours})
    }

    /// What line logic alone decides from the clues: each square -1 (unknown), 0 or 1, and
    /// whether every square is decided.
    fn solve(d: &Day) -> Option<Value> {
        let (cells, solved) = line_solve(&d.rows, &d.cols);
        Some(json!({"cells": cells, "solved": solved}))
    }

    /// `min_time_ms`: 150 ms a filled square of the picture.
    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        let filled: i64 = d.picture.iter().flatten().map(|&v| i64::from(v)).sum();
        Some(floor(filled * MS_PER_CELL))
    }
}

/// Every `pixel_art.*` call of the contract.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<PixelArt>(name, args)
}
