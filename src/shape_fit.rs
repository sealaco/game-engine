//! Shape Fit: fill an outlined shape with a tray of pieces of 3 to 5 squares. Pieces turn a
//! quarter at a time (never flip) and may not overlap or leave the shape. A shape is grown at
//! random and cut into the pieces, so the cut always fits; any exact fill wins.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A piece's squares as [row, column] from its top-left corner.
pub type Piece = Vec<[usize; 2]>;

const CUTS: usize = 40; // cuts tried on one shape before growing another

/// Where a piece lies: its quarter turns clockwise from the tray, and its top-left cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub turns: u8,
    pub cell: usize,
}

#[derive(Debug, PartialEq)]
pub struct Puzzle {
    pub rows: usize,
    pub cols: usize,
    /// The shape's cells, row by row.
    pub shape: Vec<usize>,
    /// The tray: each piece as dealt.
    pub pieces: Vec<Piece>,
    /// One fill: where each piece goes.
    pub solution: Vec<Spot>,
}

/// `piece` turned a quarter clockwise `turns` times, its top-left corner at [0, 0].
pub fn turned(piece: &[[usize; 2]], turns: u8) -> Piece {
    let mut squares = piece.to_vec();
    for _ in 0..turns % 4 {
        let h = squares.iter().map(|s| s[0]).max().unwrap_or(0);
        squares = squares.iter().map(|&[r, c]| [c, h - r]).collect();
    }
    squares.sort();
    squares
}

/// The board cells a piece covers at `spot`, or None when it runs off the board.
fn cover(p: &Puzzle, piece: &[[usize; 2]], spot: Spot) -> Option<Vec<usize>> {
    let (r0, c0) = (spot.cell / p.cols, spot.cell % p.cols);
    turned(piece, spot.turns)
        .iter()
        .map(|&[r, c]| (r0 + r < p.rows && c0 + c < p.cols).then(|| (r0 + r) * p.cols + c0 + c))
        .collect()
}

/// How many pieces cover each cell, leaving piece `skip` out; None when a piece runs off the board.
fn counts(p: &Puzzle, placed: &[Option<Spot>], skip: usize) -> Option<Vec<u8>> {
    let mut count = vec![0u8; p.rows * p.cols];
    for (i, spot) in placed.iter().enumerate() {
        if let (Some(spot), true) = (spot, i != skip) {
            cover(p, &p.pieces[i], *spot)?
                .iter()
                .for_each(|&k| count[k] += 1);
        }
    }
    Some(count)
}

/// The pieces after laying piece `i` at `spot` (moved if it was down), or None when it leaves
/// the shape or overlaps another piece.
pub fn place(
    p: &Puzzle,
    placed: &[Option<Spot>],
    i: usize,
    spot: Spot,
) -> Option<Vec<Option<Spot>>> {
    let count = counts(p, placed, i)?;
    let fits = cover(p, &p.pieces[i], spot)?
        .iter()
        .all(|&k| count[k] == 0 && p.shape.binary_search(&k).is_ok());
    fits.then(|| {
        let mut out = placed.to_vec();
        out[i] = Some(spot);
        out
    })
}

/// The cells the pieces cover, and whether they fill the shape exactly.
#[derive(Debug, Serialize)]
pub struct Check {
    pub covered: Vec<usize>,
    pub solved: bool,
}

pub fn check(p: &Puzzle, placed: &[Option<Spot>]) -> Check {
    let Some(count) = counts(p, placed, usize::MAX) else {
        return Check {
            covered: vec![],
            solved: false,
        };
    };
    let in_shape = |k: usize| p.shape.binary_search(&k).is_ok();
    Check {
        covered: (0..count.len()).filter(|&k| count[k] > 0).collect(),
        solved: (0..count.len()).all(|k| count[k] == in_shape(k) as u8),
    }
}

// ---------------------------------------------------------------- making puzzles

fn neighbours(rows: usize, cols: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / cols, k % cols);
    [
        (r > 0).then(|| k - cols),
        (r + 1 < rows).then(|| k + cols),
        (c > 0).then(|| k - 1),
        (c + 1 < cols).then(|| k + 1),
    ]
    .into_iter()
    .flatten()
}

/// One of `items`, each as likely as its weight.
fn pick(rng: &mut Rng, items: &[(usize, usize)]) -> usize {
    let mut at = rng.below(items.iter().map(|w| w.1).sum::<usize>().max(1));
    for &(item, w) in items {
        if at < w {
            return item;
        }
        at -= w;
    }
    items[0].0
}

/// A connected shape of `size` cells grown from the middle of a `frame` × `frame` square, each
/// new cell weighted by the square of the sides it shares with the shape, so it grows as a blob.
fn grow_shape(rng: &mut Rng, frame: usize, size: usize) -> Vec<bool> {
    let mut on = vec![false; frame * frame];
    on[(frame / 2) * frame + frame / 2] = true;
    for _ in 1..size {
        let edge: Vec<(usize, usize)> = (0..on.len())
            .filter(|&k| !on[k])
            .map(|k| (k, neighbours(frame, frame, k).filter(|&o| on[o]).count()))
            .filter(|&(_, sides)| sides > 0)
            .map(|(k, sides)| (k, sides * sides))
            .collect();
        on[pick(rng, &edge)] = true;
    }
    on
}

/// The shape cut into `count` connected pieces of 3 to 5 cells, or None when the cut corners
/// itself. Each piece starts on the free cell with fewest free neighbours (so none is stranded)
/// and grows the same way; what is left must still split into the pieces to come.
fn cut(
    rng: &mut Rng,
    rows: usize,
    cols: usize,
    shape: &[bool],
    count: usize,
) -> Option<Vec<Vec<usize>>> {
    let mut free = shape.to_vec();
    let free_sides =
        |free: &[bool], k: usize| neighbours(rows, cols, k).filter(|&o| free[o]).count();
    let mut pieces = vec![];
    for made in 0..count {
        let (left, cells) = (count - made - 1, free.iter().filter(|&&f| f).count());
        let lo = 3.max(cells.saturating_sub(5 * left));
        let hi = 5.min(cells.checked_sub(3 * left)?);
        if lo > hi {
            return None;
        }
        let size = lo + rng.below(hi - lo + 1);
        let open: Vec<usize> = (0..free.len()).filter(|&k| free[k]).collect();
        let fewest = open.iter().map(|&k| free_sides(&free, k)).min()?;
        let seeds: Vec<usize> = open
            .into_iter()
            .filter(|&k| free_sides(&free, k) == fewest)
            .collect();
        let mut piece = vec![seeds[rng.below(seeds.len())]];
        free[piece[0]] = false;
        while piece.len() < size {
            let mut edge: Vec<(usize, usize)> = piece
                .iter()
                .flat_map(|&k| neighbours(rows, cols, k))
                .filter(|&o| free[o])
                .map(|o| (o, 5 - free_sides(&free, o)))
                .collect();
            edge.sort();
            edge.dedup();
            if edge.is_empty() {
                return None;
            }
            let k = pick(rng, &edge);
            free[k] = false;
            piece.push(k);
        }
        pieces.push(piece);
        // Every free patch must hold at least one piece, and the patches the pieces left.
        let (mut least, mut most) = (0, 0);
        let mut seen = vec![false; free.len()];
        for k in 0..free.len() {
            if !free[k] || seen[k] {
                continue;
            }
            let (mut patch, mut todo) = (0usize, vec![k]);
            seen[k] = true;
            while let Some(x) = todo.pop() {
                patch += 1;
                for o in neighbours(rows, cols, x) {
                    if free[o] && !seen[o] {
                        seen[o] = true;
                        todo.push(o);
                    }
                }
            }
            least += patch.div_ceil(5);
            most += patch / 3;
        }
        if least > left || most < left {
            return None;
        }
    }
    Some(pieces)
}

/// A puzzle of `count` pieces: a shape of 20 to 30 cells (as the pieces allow) cut into them,
/// the tray shuffled and each piece turned at random.
pub fn make_puzzle(rng: &mut Rng, count: usize) -> Puzzle {
    let lo = 20.max(3 * count);
    let size = lo + rng.below(30.min(5 * count).max(lo) - lo + 1);
    let frame = if size <= 24 { 6 } else { 7 };
    let (shape, cut_up) = loop {
        let shape = grow_shape(rng, frame, size);
        if let Some(pieces) = (0..CUTS).find_map(|_| cut(rng, frame, frame, &shape, count)) {
            break (shape, pieces);
        }
    };
    // Crop the frame to the shape.
    let on: Vec<usize> = (0..shape.len()).filter(|&k| shape[k]).collect();
    let (top, left) = (
        on.iter().map(|k| k / frame).min().unwrap(),
        on.iter().map(|k| k % frame).min().unwrap(),
    );
    let rows = on.iter().map(|k| k / frame).max().unwrap() - top + 1;
    let cols = on.iter().map(|k| k % frame).max().unwrap() - left + 1;
    let at = |k: usize| [k / frame - top, k % frame - left];
    let mut tray: Vec<(Piece, Spot)> = cut_up
        .iter()
        .map(|cells| {
            let squares: Vec<[usize; 2]> = cells.iter().map(|&k| at(k)).collect();
            let (r0, c0) = (
                squares.iter().map(|s| s[0]).min().unwrap(),
                squares.iter().map(|s| s[1]).min().unwrap(),
            );
            let piece = turned(
                &squares
                    .iter()
                    .map(|&[r, c]| [r - r0, c - c0])
                    .collect::<Piece>(),
                0,
            );
            let dealt = rng.below(4) as u8;
            (
                turned(&piece, dealt),
                Spot {
                    turns: (4 - dealt) % 4,
                    cell: r0 * cols + c0,
                },
            )
        })
        .collect();
    rng.shuffle(&mut tray);
    let mut cells: Vec<usize> = on
        .iter()
        .map(|&k| at(k))
        .map(|[r, c]| r * cols + c)
        .collect();
    cells.sort();
    Puzzle {
        rows,
        cols,
        shape: cells,
        pieces: tray.iter().map(|t| t.0.clone()).collect(),
        solution: tray.iter().map(|t| t.1).collect(),
    }
}

// ---------------------------------------------------------------- levels

/// A level's (pieces, par seconds), from 1: 4 pieces up to 8.
fn level_row(level: u32) -> (usize, u32) {
    let (count, _, par) = crate::ramp(
        level,
        &[
            (8, 4, 60),
            (17, 5, 90),
            (26, 6, 120),
            (38, 7, 160),
            (50, 8, 200),
        ],
    );
    (count, par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (count, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("shape_fit", level), count),
        par,
    )
}

/// The daily puzzle (days since 1970) with as many pieces as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (count, par) = level_row(like);
    (
        make_puzzle(&mut Rng::for_level("shape_fit.daily", day), count),
        par,
    )
}

/// Stars for a fill in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
