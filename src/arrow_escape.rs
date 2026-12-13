//! Arrow Escape: a tap slides an arrow off the board in its direction when nothing stands in its
//! way; else it is blocked (a mistake). Clear every arrow. Levels are built backwards, each new
//! arrow with a clear way out past the ones already placed, so a clearing order always exists.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrow {
    pub cell: usize,
    pub dir: Dir,
}

#[derive(Debug, PartialEq)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
    pub arrows: Vec<Arrow>,
}

/// The cells from `cell` to the edge in `dir`, the cell itself left out.
fn path(rows: usize, cols: usize, cell: usize, dir: Dir) -> Vec<usize> {
    let (r, c) = (cell / cols, cell % cols);
    match dir {
        Dir::Up => (0..r).rev().map(|r| r * cols + c).collect(),
        Dir::Down => (r + 1..rows).map(|r| r * cols + c).collect(),
        Dir::Left => (0..c).rev().map(|c| r * cols + c).collect(),
        Dir::Right => (c + 1..cols).map(|c| r * cols + c).collect(),
    }
}

/// Whether the arrow on `cell` pointing `dir` can slide off, past the cells taken in `taken`.
fn free(rows: usize, cols: usize, taken: &[bool], cell: usize, dir: Dir) -> bool {
    path(rows, cols, cell, dir).iter().all(|&k| !taken[k])
}

fn taken(rows: usize, cols: usize, arrows: &[Arrow]) -> Vec<bool> {
    let mut t = vec![false; rows * cols];
    arrows.iter().for_each(|a| t[a.cell] = true);
    t
}

/// What a tap does: the arrows left, and whether the tapped one escaped.
#[derive(Serialize)]
pub struct Tap {
    pub arrows: Vec<Arrow>,
    pub escaped: bool,
}

/// A tap on `cell`: None when no arrow is there.
pub fn tap(rows: usize, cols: usize, arrows: &[Arrow], cell: usize) -> Option<Tap> {
    let at = arrows.iter().position(|a| a.cell == cell)?;
    let escaped = free(rows, cols, &taken(rows, cols, arrows), cell, arrows[at].dir);
    let mut left = arrows.to_vec();
    if escaped {
        left.remove(at);
    }
    Some(Tap {
        arrows: left,
        escaped,
    })
}

/// An order that clears the board, taking any free arrow each time (None when stuck). Freeing
/// only ever grows, so this finds a way whenever one exists.
pub fn clear_order(rows: usize, cols: usize, arrows: &[Arrow]) -> Option<Vec<usize>> {
    let mut t = taken(rows, cols, arrows);
    let mut left: Vec<usize> = (0..arrows.len()).collect();
    let mut order = vec![];
    while !left.is_empty() {
        let i = left
            .iter()
            .position(|&i| free(rows, cols, &t, arrows[i].cell, arrows[i].dir))?;
        let a = left.remove(i);
        t[arrows[a].cell] = false;
        order.push(arrows[a].cell);
    }
    Some(order)
}

/// Arrows on about `fill` of the cells: each new one placed where it has a clear way out (it
/// leaves before all those placed earlier). Arrows pointing at the nearer edge are avoided where
/// another way is free, so fewer leave at once.
pub fn make_board(rng: &mut Rng, rows: usize, cols: usize, fill: f64) -> Board {
    let target = ((rows * cols) as f64 * fill).round() as usize;
    let mut t = vec![false; rows * cols];
    let mut placed: Vec<Arrow> = vec![];
    let mut cells: Vec<usize> = (0..rows * cols).collect();
    rng.shuffle(&mut cells);
    for _ in 0..2 {
        for &cell in &cells {
            if placed.len() >= target || t[cell] {
                continue;
            }
            let ways: Vec<Dir> = DIRS
                .into_iter()
                .filter(|&d| free(rows, cols, &t, cell, d))
                .collect();
            if ways.is_empty() {
                continue;
            }
            let longest = ways
                .iter()
                .map(|&d| path(rows, cols, cell, d).len())
                .max()
                .unwrap();
            let long: Vec<Dir> = ways
                .iter()
                .copied()
                .filter(|&d| path(rows, cols, cell, d).len() * 2 >= longest)
                .collect();
            let dir = long[rng.below(long.len())];
            t[cell] = true;
            placed.push(Arrow { cell, dir });
        }
    }
    placed.sort_by_key(|a| a.cell);
    Board {
        rows,
        cols,
        arrows: placed,
    }
}

// ---------------------------------------------------------------- levels

/// A level's (rows, columns, share of cells with an arrow, par seconds), from 1: 5 × 5 to 10 × 10.
fn level_row(level: u32) -> (usize, usize, f64, u32) {
    let step = (level.clamp(1, crate::LEVELS) - 1) as usize;
    let size = 5 + step * 6 / 50;
    let fill = 0.5 + 0.4 * step as f64 / 49.0;
    let par = (size * size) as f64 * fill * 1.2;
    (size, size, fill, par.round() as u32)
}

pub fn level(level: u32) -> (Board, u32) {
    let (rows, cols, fill, par) = level_row(level);
    let mut rng = Rng::for_level("arrow_escape", level);
    (make_board(&mut rng, rows, cols, fill), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (rows, cols, fill, par) = level_row(like);
    let mut rng = Rng::for_level("arrow_escape.daily", day);
    (make_board(&mut rng, rows, cols, fill), par)
}

/// Stars for a clear in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
