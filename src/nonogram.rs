//! Nonogram (LaPromo's Pixel Art): the numbers beside a row or column are its runs of filled
//! squares, in order; fill the picture from them. Every puzzle is solvable by line logic alone, so
//! it has exactly one solution. The same rules as the server's
//! `apps/api/app/games/pixel_art/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;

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
