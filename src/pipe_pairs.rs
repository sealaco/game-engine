//! Pipe Pairs: join each pair of same-coloured dots with a pipe; pipes never cross and together
//! fill every cell. The same rules as the server's `apps/api/app/games/pipe_pairs/game.py`
//! (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;

const MIN_PAIRS: usize = 4;
const MAX_PAIRS: usize = 9; // the app's pipe colours
const MIN_PIECE: usize = 3; // cells of a pipe, its two dots included
const SHUFFLES_PER_CELL: usize = 30; // backbite moves per cell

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

/// A random path through every cell once: a row-by-row snake shuffled by backbite moves.
fn snake(rng: &mut Rng, size: usize) -> Vec<usize> {
    let mut path: Vec<usize> = (0..size)
        .flat_map(|r| (0..size).map(move |k| r * size + if r % 2 == 1 { size - 1 - k } else { k }))
        .collect();
    let near = neighbours(size);
    for _ in 0..size * size * SHUFFLES_PER_CELL {
        if rng.unit() < 0.5 {
            path.reverse();
        }
        let options: Vec<usize> = near[path[0]]
            .iter()
            .copied()
            .filter(|&c| c != path[1])
            .collect();
        let step = options[rng.below(options.len())];
        let at = path.iter().position(|&c| c == step).unwrap();
        path[..at].reverse();
    }
    path
}

/// The board's pipes as built: the snake cut into pieces of 3 cells or more, one a pair.
pub fn make_board(rng: &mut Rng, size: usize) -> Vec<Vec<usize>> {
    let path = snake(rng, size);
    let pairs = ((size as isize + rng.below(3) as isize - 1).max(MIN_PAIRS as isize) as usize)
        .min(MAX_PAIRS);
    let mut pieces = vec![];
    let mut rest: &[usize] = &path;
    for left in (2..=pairs).rev() {
        let longest = rest.len() - MIN_PIECE * (left - 1);
        let ideal = (2 * rest.len() + left) / (2 * left);
        let wobble = rng.below(5) as isize - 2;
        let length = ((ideal as isize + wobble).max(MIN_PIECE as isize) as usize)
            .min(longest)
            .max(MIN_PIECE);
        pieces.push(rest[..length].to_vec());
        rest = &rest[length..];
    }
    pieces.push(rest.to_vec());
    pieces
}

/// Each pair joined by its pipe (from one dot to the other) through side-by-side cells, no cell
/// twice, every cell used.
pub fn is_filled(size: usize, dots: &[[usize; 2]], paths: &[Vec<usize>]) -> bool {
    if paths.len() != dots.len() {
        return false;
    }
    let near = neighbours(size);
    let mut used = vec![false; size * size];
    let mut count = 0;
    for (&[a, b], path) in dots.iter().zip(paths) {
        let (Some(&first), Some(&last)) = (path.first(), path.last()) else {
            return false;
        };
        if path.len() < 2 || !((first == a && last == b) || (first == b && last == a)) {
            return false;
        }
        for (i, &cell) in path.iter().enumerate() {
            if cell >= size * size || used[cell] || (i > 0 && !near[path[i - 1]].contains(&cell)) {
                return false;
            }
            used[cell] = true;
            count += 1;
        }
    }
    count == size * size
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    /// Each pipe's two dots.
    pub dots: Vec<[usize; 2]>,
    /// One way to join them (any full, valid fill counts).
    pub solution: Vec<Vec<usize>>,
}

fn board(rng: &mut Rng, size: usize) -> Board {
    let pieces = make_board(rng, size);
    Board {
        size,
        dots: pieces.iter().map(|p| [p[0], p[p.len() - 1]]).collect(),
        solution: pieces,
    }
}

/// A level's board size and par seconds, from 1.
fn level_row(level: u32) -> (usize, u32) {
    match level {
        0..=8 => (5, 20),
        9..=18 => (6, 30),
        19..=30 => (7, 45),
        31..=42 => (8, 60),
        _ => (9, 80),
    }
}

pub fn level(level: u32) -> (Board, u32) {
    let (size, par) = level_row(level);
    (board(&mut Rng::for_level("pipe_pairs", level), size), par)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (size, par) = level_row(like);
    (
        board(&mut Rng::for_level("pipe_pairs.daily", day), size),
        par,
    )
}

// ---------------------------------------------------------------- drawing (the apps' touches)

/// One pipe a pair, in the pairs' order: its cells from where it was started (empty: none).
pub type Pipes = Vec<Vec<usize>>;

fn side_by_side(size: usize, a: usize, b: usize) -> bool {
    (a / size).abs_diff(b / size) + (a % size).abs_diff(b % size) == 1
}

fn dot_owner(dots: &[[usize; 2]], cell: usize) -> Option<usize> {
    dots.iter().position(|d| d.contains(&cell))
}

/// True when the pair's pipe goes from one of its dots to the other.
pub fn is_joined(dots: &[[usize; 2]], pipes: &Pipes, pair: usize) -> bool {
    let pipe = &pipes[pair];
    pipe.len() >= 2
        && pipe[0] != pipe[pipe.len() - 1]
        && dots[pair].contains(&pipe[0])
        && dots[pair].contains(&pipe[pipe.len() - 1])
}

/// The pipe of `pair` stepping onto `cell` next to its head: back onto its own cell cuts it there;
/// another pair's dot, or a pipe already joined, blocks; another pipe in the way is cut before
/// `cell`. None when the step can't be taken.
fn step_onto(
    size: usize,
    dots: &[[usize; 2]],
    pipes: &Pipes,
    pair: usize,
    cell: usize,
) -> Option<Pipes> {
    let pipe = &pipes[pair];
    let &head = pipe.last()?;
    if cell == head || !side_by_side(size, head, cell) {
        return None;
    }
    if let Some(back) = pipe.iter().position(|&c| c == cell) {
        let mut out = pipes.clone();
        out[pair].truncate(back + 1);
        return Some(out);
    }
    if dot_owner(dots, cell).is_some_and(|d| d != pair) || is_joined(dots, pipes, pair) {
        return None;
    }
    Some(
        pipes
            .iter()
            .enumerate()
            .map(|(k, p)| {
                if k == pair {
                    let mut grown = p.clone();
                    grown.push(cell);
                    grown
                } else {
                    p.iter()
                        .position(|&c| c == cell)
                        .map_or_else(|| p.clone(), |at| p[..at].to_vec())
                }
            })
            .collect(),
    )
}

/// A touch on `cell`: a dot starts its pair's pipe again from there; a cell of a pipe cuts the pipe
/// back to it; a cell next to the head of the pipe being drawn (`active`) extends it. The pipes and
/// the pair now being drawn (None: the touch does nothing).
pub fn press(
    size: usize,
    dots: &[[usize; 2]],
    pipes: &Pipes,
    active: Option<usize>,
    cell: usize,
) -> (Pipes, Option<usize>) {
    if let Some(dot) = dot_owner(dots, cell) {
        let mut out = pipes.clone();
        out[dot] = vec![cell];
        return (out, Some(dot));
    }
    if let Some(owner) = pipes.iter().position(|p| p.contains(&cell)) {
        let mut out = pipes.clone();
        let at = out[owner].iter().position(|&c| c == cell).unwrap();
        out[owner].truncate(at + 1);
        return (out, Some(owner));
    }
    if let Some(pair) = active {
        if let Some(grown) = step_onto(size, dots, pipes, pair, cell) {
            return (grown, Some(pair));
        }
    }
    (pipes.clone(), None)
}

/// A drag of `pair`'s pipe onto `cell`; a cut corner goes through whichever cell works.
pub fn drag(size: usize, dots: &[[usize; 2]], pipes: &Pipes, pair: usize, cell: usize) -> Pipes {
    let Some(&head) = pipes[pair].last() else {
        return pipes.clone();
    };
    if cell == head {
        return pipes.clone();
    }
    if let Some(stepped) = step_onto(size, dots, pipes, pair, cell) {
        return stepped;
    }
    let (ra, ca, rb, cb) = (head / size, head % size, cell / size, cell % size);
    if ra.abs_diff(rb) == 1 && ca.abs_diff(cb) == 1 {
        for corner in [ra * size + cb, rb * size + ca] {
            if let Some(via) = step_onto(size, dots, pipes, pair, corner) {
                if let Some(next) = step_onto(size, dots, &via, pair, cell) {
                    return next;
                }
            }
        }
    }
    pipes.clone()
}
