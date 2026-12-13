//! Waterworks: a square of pipe tiles; turn them a quarter at a time until the water runs from the
//! tank (west of the top-left tile) to the tap (east of the bottom-right one). A tile is a bit
//! mask of its openings (N 1, E 2, S 4, W 8). The same rules as the server's
//! `apps/api/app/games/waterworks/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;

pub const N: u8 = 1;
pub const E: u8 = 2;
pub const S: u8 = 4;
pub const W: u8 = 8;
/// Each side: its bit, the bit of the side facing it on the next tile, and the step to that tile.
const SIDES: [(u8, u8, isize, isize); 4] =
    [(N, S, -1, 0), (E, W, 0, 1), (S, N, 1, 0), (W, E, 0, -1)];
const MAX_OPENINGS: u32 = 3; // a cross can't be turned wrong: the build avoids it
const TREES: usize = 50; // trees tried for one without a cross before taking any

/// `mask` turned `quarters` quarters clockwise.
pub fn rotate(mask: u8, quarters: usize) -> u8 {
    (0..quarters % 4).fold(mask, |m, _| ((m << 1) | (m >> 3)) & 15)
}

/// The tiles the water reaches (sorted): it enters the top-left tile from the west and passes
/// between two tiles only where both sides are open.
pub fn wet_tiles(size: usize, masks: &[u8]) -> Vec<usize> {
    let mut wet = vec![false; masks.len()];
    if masks[0] & W == 0 {
        return vec![];
    }
    wet[0] = true;
    let mut todo = vec![0];
    while let Some(cell) = todo.pop() {
        let (row, col) = ((cell / size) as isize, (cell % size) as isize);
        for (bit, facing, dr, dc) in SIDES {
            let (r, c) = (row + dr, col + dc);
            if masks[cell] & bit != 0
                && (0..size as isize).contains(&r)
                && (0..size as isize).contains(&c)
            {
                let other = r as usize * size + c as usize;
                if !wet[other] && masks[other] & facing != 0 {
                    wet[other] = true;
                    todo.push(other);
                }
            }
        }
    }
    (0..masks.len()).filter(|&k| wet[k]).collect()
}

/// The water reaches the bottom-right tile and leaves it to the east, to the tap.
pub fn is_solved(size: usize, masks: &[u8]) -> bool {
    let last = size * size - 1;
    masks[last] & E != 0 && wet_tiles(size, masks).contains(&last)
}

/// The fewest quarters that turn `start` into `built`; None when no turn does.
pub fn right_turns(start: u8, built: u8) -> Option<usize> {
    (0..4).find(|&k| rotate(start, k) == built)
}

/// Each tile turned its quarters.
pub fn masks_of(tiles: &[u8], turns: &[usize]) -> Vec<u8> {
    tiles
        .iter()
        .zip(turns)
        .map(|(&m, &k)| rotate(m, k))
        .collect()
}

// ---------------------------------------------------------------- the build

fn toward(size: usize, cell: usize, other: usize) -> u8 {
    if other + size == cell {
        N
    } else if other == cell + size {
        S
    } else if other + 1 == cell {
        W
    } else {
        E
    }
}

fn neighbours(size: usize, cell: usize) -> Vec<usize> {
    let (r, c) = (cell / size, cell % size);
    let mut out = vec![];
    if r > 0 {
        out.push(cell - size);
    }
    if c > 0 {
        out.push(cell - 1);
    }
    if c + 1 < size {
        out.push(cell + 1);
    }
    if r + 1 < size {
        out.push(cell + size);
    }
    out
}

/// A random depth-first spanning tree from the top-left tile with at most `most` openings a tile
/// (the tank and the tap count): each tile's mask and its parent; None if it got stuck.
fn tree(rng: &mut Rng, size: usize, most: u32) -> Option<(Vec<u8>, Vec<usize>)> {
    let cells = size * size;
    let (mut masks, mut parent) = (vec![0u8; cells], vec![usize::MAX; cells]);
    masks[0] |= W;
    masks[cells - 1] |= E;
    let mut seen = vec![false; cells];
    seen[0] = true;
    let (mut count, mut stack) = (1, vec![0]);
    while let Some(&cell) = stack.last() {
        let near: Vec<usize> = neighbours(size, cell)
            .into_iter()
            .filter(|&o| !seen[o] && masks[cell].count_ones() < most)
            .collect();
        if near.is_empty() {
            stack.pop();
            continue;
        }
        let other = near[rng.below(near.len())];
        masks[cell] |= toward(size, cell, other);
        masks[other] |= toward(size, other, cell);
        parent[other] = cell;
        seen[other] = true;
        count += 1;
        stack.push(other);
    }
    (count == cells).then_some((masks, parent))
}

/// A board: the start tiles, the tiles as built (solved), the route from the tank's tile to the
/// tap's.
#[derive(Serialize, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    pub tiles: Vec<u8>,
    pub built: Vec<u8>,
    pub route: Vec<usize>,
}

/// The tree's tiles turned 1 to 3 quarters away from the built ones, so none starts right (a
/// cross can't be) and the tank's tile starts dry.
pub fn make_board(rng: &mut Rng, size: usize) -> Board {
    let (built, parent) = (0..TREES)
        .find_map(|_| tree(rng, size, MAX_OPENINGS))
        .or_else(|| tree(rng, size, 4))
        .expect("a tree with crosses allowed always spans");
    let mut route = vec![size * size - 1];
    while *route.last().unwrap() != 0 {
        route.push(parent[*route.last().unwrap()]);
    }
    route.reverse();
    let tiles = built
        .iter()
        .enumerate()
        .map(|(cell, &mask)| {
            let turns: Vec<usize> = (1..4)
                .filter(|&k| rotate(mask, k) != mask && (cell != 0 || rotate(mask, k) & W == 0))
                .collect();
            if turns.is_empty() {
                mask
            } else {
                rotate(mask, turns[rng.below(turns.len())])
            }
        })
        .collect();
    Board {
        size,
        tiles,
        built,
        route,
    }
}

/// What the screen shows: the wet tiles and whether the water reaches the tap.
#[derive(Serialize)]
pub struct Check {
    pub wet: Vec<usize>,
    pub solved: bool,
}

/// The board with each tile turned `turns` quarters from the start.
pub fn check(size: usize, tiles: &[u8], turns: &[usize]) -> Check {
    let masks = masks_of(tiles, turns);
    Check {
        wet: wet_tiles(size, &masks),
        solved: is_solved(size, &masks),
    }
}

/// The "Turn a tile" hint: the first tile of the route, from the tank, not as built, with the
/// turns from the start that set it right; None when solved or the route is right already.
pub fn hint(b: &Board, turns: &[usize]) -> Option<[usize; 2]> {
    let masks = masks_of(&b.tiles, turns);
    if is_solved(b.size, &masks) {
        return None;
    }
    let cell = *b.route.iter().find(|&&c| masks[c] != b.built[c])?;
    Some([cell, right_turns(b.tiles[cell], b.built[cell])?])
}

// ---------------------------------------------------------------- levels

/// A level's (size, par seconds), from 1: the server's week, smallest first.
fn level_row(level: u32) -> (usize, u32) {
    match level {
        0..=8 => (5, 20),
        9..=22 => (6, 35),
        23..=38 => (7, 50),
        _ => (8, 70),
    }
}

pub fn level(level: u32) -> (Board, u32) {
    let (size, par) = level_row(level);
    (
        make_board(&mut Rng::for_level("waterworks", level), size),
        par,
    )
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (size, par) = level_row(like);
    (
        make_board(&mut Rng::for_level("waterworks.daily", day), size),
        par,
    )
}

/// Stars for a solve in `ms`: as Half & Half's.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
