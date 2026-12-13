//! Block Fill: place pieces, dealt three at a time, on an 8 × 8 board; full rows and columns
//! clear. A point per square placed, and 10 × lines² for the lines one piece clears. The pieces
//! come from a seed, the same on every phone; a level is a score to reach with its seed.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const SIZE: usize = 8;
const HAND: usize = 3;

/// The pieces, rows split by "/" ("#" a square), every shape in every way it can turn, each with
/// how often it is dealt: small ones more, the big ones seldom.
const SHAPES: [(&str, u32); 35] = [
    ("#", 6),
    ("##", 4),
    ("#/#", 4),
    ("###", 4),
    ("#/#/#", 4),
    ("####", 3),
    ("#/#/#/#", 3),
    ("#####", 1),
    ("#/#/#/#/#", 1),
    ("##/##", 6),
    ("###/###/###", 2),
    ("##/#.", 2),
    ("##/.#", 2),
    ("#./##", 2),
    (".#/##", 2),
    ("#./#./##", 1),
    (".#/.#/##", 1),
    ("##/#./#.", 1),
    ("##/.#/.#", 1),
    ("###/#..", 1),
    ("###/..#", 1),
    ("#../###", 1),
    ("..#/###", 1),
    ("###/.#.", 1),
    (".#./###", 1),
    ("#./##/#.", 1),
    (".#/##/.#", 1),
    ("##./.##", 1),
    (".##/##.", 1),
    ("#./##/.#", 1),
    (".#/##/#.", 1),
    ("###/#../#..", 1),
    ("###/..#/..#", 1),
    ("#../#../###", 1),
    ("..#/..#/###", 1),
];

/// Each piece's squares as [row, column] from its top-left corner.
pub fn pieces() -> Vec<Vec<[usize; 2]>> {
    SHAPES
        .iter()
        .map(|(s, _)| {
            s.split('/')
                .enumerate()
                .flat_map(|(r, row)| {
                    row.bytes()
                        .enumerate()
                        .filter(|&(_, b)| b == b'#')
                        .map(move |(c, _)| [r, c])
                })
                .collect()
        })
        .collect()
}

/// A game: the board (0 empty, 1 filled, row by row), the hand (null: placed), the score, how
/// many pieces were dealt, and the seed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub board: Vec<u8>,
    pub hand: Vec<Option<usize>>,
    pub score: u32,
    pub next_index: u32,
    pub seed: u32,
}

/// The `i`th piece dealt from `seed`.
fn piece_at(seed: u32, i: u32) -> usize {
    let total: u32 = SHAPES.iter().map(|s| s.1).sum();
    let mut pick = Rng::new((seed as u64) << 32 | i as u64).below(total as usize) as u32;
    SHAPES
        .iter()
        .position(|s| {
            let here = pick < s.1;
            pick = pick.saturating_sub(s.1);
            here
        })
        .unwrap()
}

fn deal(state: &mut State) {
    state.hand = (0..HAND as u32)
        .map(|j| Some(piece_at(state.seed, state.next_index + j)))
        .collect();
    state.next_index += HAND as u32;
}

pub fn new_game(seed: u32) -> State {
    let mut state = State {
        board: vec![0; SIZE * SIZE],
        hand: vec![],
        score: 0,
        next_index: 0,
        seed,
    };
    deal(&mut state);
    state
}

/// The squares piece `id` covers with its top-left corner on `cell`, or None when it doesn't fit.
pub fn fits(
    board: &[u8],
    id: usize,
    cell: usize,
    shapes: &[Vec<[usize; 2]>],
) -> Option<Vec<usize>> {
    let (r, c) = (cell / SIZE, cell % SIZE);
    shapes[id]
        .iter()
        .map(|&[dr, dc]| {
            let (r, c) = (r + dr, c + dc);
            (r < SIZE && c < SIZE && board[r * SIZE + c] == 0).then_some(r * SIZE + c)
        })
        .collect()
}

/// The game after placing hand piece `slot` with its top-left corner on `cell`; a new hand once
/// all three are placed.
pub fn place(state: &State, slot: usize, cell: usize) -> Result<State, String> {
    place_with(state, slot, cell, &pieces())
}

fn place_with(
    state: &State,
    slot: usize,
    cell: usize,
    shapes: &[Vec<[usize; 2]>],
) -> Result<State, String> {
    let id = state
        .hand
        .get(slot)
        .copied()
        .flatten()
        .ok_or("no piece in that slot")?;
    let squares = fits(&state.board, id, cell, shapes).ok_or("the piece doesn't fit there")?;
    let mut s = state.clone();
    squares.iter().for_each(|&k| s.board[k] = 1);
    let full_row = |r: usize| (0..SIZE).all(|c| s.board[r * SIZE + c] == 1);
    let full_col = |c: usize| (0..SIZE).all(|r| s.board[r * SIZE + c] == 1);
    let rows: Vec<usize> = (0..SIZE).filter(|&r| full_row(r)).collect();
    let cols: Vec<usize> = (0..SIZE).filter(|&c| full_col(c)).collect();
    for &r in &rows {
        (0..SIZE).for_each(|c| s.board[r * SIZE + c] = 0);
    }
    for &c in &cols {
        (0..SIZE).for_each(|r| s.board[r * SIZE + c] = 0);
    }
    let lines = (rows.len() + cols.len()) as u32;
    s.score += squares.len() as u32 + 10 * lines * lines;
    s.hand[slot] = None;
    if s.hand.iter().all(Option::is_none) {
        deal(&mut s);
    }
    Ok(s)
}

/// True when no piece in the hand fits anywhere.
pub fn game_over(state: &State) -> bool {
    let shapes = pieces();
    !state
        .hand
        .iter()
        .flatten()
        .any(|&id| (0..SIZE * SIZE).any(|cell| fits(&state.board, id, cell, &shapes).is_some()))
}

/// A state from outside, checked: 64 squares of 0 or 1, three slots of known pieces.
pub fn valid(state: &State) -> bool {
    state.board.len() == SIZE * SIZE
        && state.board.iter().all(|&v| v <= 1)
        && state.hand.len() == HAND
        && state.hand.iter().flatten().all(|&id| id < SHAPES.len())
}

// ---------------------------------------------------------------- levels

const SEEDS: usize = 20; // seeds tried for one the plain player wins

/// How rough a board is: the sides between an empty and a filled square (the edge counts as
/// filled).
fn rough(board: &[u8]) -> i64 {
    let n = SIZE as isize;
    let at =
        |r: isize, c: isize| r < 0 || c < 0 || r >= n || c >= n || board[(r * n + c) as usize] == 1;
    let mut sides = 0;
    for a in -1..n {
        for b in 0..n {
            sides += (at(a, b) != at(a + 1, b)) as i64 + (at(b, a) != at(b, a + 1)) as i64;
        }
    }
    sides
}

/// Whether the 3 × 3 square still fits somewhere.
fn room_for_square(board: &[u8]) -> bool {
    (0..SIZE - 2).any(|r| {
        (0..SIZE - 2).any(|c| (0..3).all(|i| (0..3).all(|j| board[(r + i) * SIZE + c + j] == 0)))
    })
}

/// Whether a plain player reaches `goal` from `seed`: each move the placement that scores most
/// while leaving the board smooth and room for the big square.
pub fn bot_reaches(seed: u32, goal: u32) -> bool {
    let shapes = pieces();
    let mut state = new_game(seed);
    while state.score < goal {
        let mut best: Option<(i64, State)> = None;
        for slot in 0..HAND {
            for cell in 0..SIZE * SIZE {
                let Ok(next) = place_with(&state, slot, cell, &shapes) else {
                    continue;
                };
                let value = (next.score - state.score) as i64 * 4 - rough(&next.board) * 3
                    + 20 * room_for_square(&next.board) as i64;
                if best.as_ref().is_none_or(|(v, _)| value > *v) {
                    best = Some((value, next));
                }
            }
        }
        let Some((_, next)) = best else {
            return false;
        };
        state = next;
    }
    true
}

/// The score to reach at a level (from 1).
pub fn target(level: u32) -> u32 {
    100 + 30 * (level.clamp(1, crate::LEVELS) - 1)
}

/// The first seed from `rng` on which the plain player reaches `goal` (else the last tried).
fn winnable_seed(mut rng: Rng, goal: u32) -> u32 {
    let mut seed = 0;
    for _ in 0..SEEDS {
        seed = rng.next_u64() as u32;
        if bot_reaches(seed, goal) {
            break;
        }
    }
    seed
}

/// A level's seed and target: a seed the plain player wins, so every level can be won.
pub fn level(level: u32) -> (u32, u32) {
    let goal = target(level);
    (
        winnable_seed(Rng::for_level("block_fill", level), goal),
        goal,
    )
}

/// The daily game (days since 1970): its seed, and level `like`'s target.
pub fn daily(day: u32, like: u32) -> (u32, u32) {
    let goal = target(like);
    (
        winnable_seed(Rng::for_level("block_fill.daily", day), goal),
        goal,
    )
}
