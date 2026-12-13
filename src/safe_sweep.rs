//! Safe Sweep: Minesweeper that never needs a guess. Mines go away from the start, then a logic
//! solver plays from it; while it gets stuck, a mine on its frontier moves somewhere unexplored (or
//! is taken off), so every board clears by logic alone. The same rules as the server's
//! `apps/api/app/games/safe_sweep/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;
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
