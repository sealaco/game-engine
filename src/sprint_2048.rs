//! 2048 Sprint: slide and merge tiles to build the target tile within a limited number of moves.
//! A new tile comes after each move from the game's seed and the number of tiles so far (the
//! same tiles for everyone; an undo brings back the same one). The same slide, merge and bot
//! rules as the server's `apps/api/app/games/sprint_2048/game.py` (tests/parity.rs checks them).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const DIRS: [&str; 4] = ["up", "down", "left", "right"];
const BOT_MOVES: usize = 3000; // the bot's game for a level, at most

/// A row slid toward index 0, equal neighbours merged once: (the row, points, merged places).
pub fn slide(row: &[u32]) -> (Vec<u32>, u32, Vec<usize>) {
    let tiles: Vec<u32> = row.iter().copied().filter(|&v| v != 0).collect();
    let (mut out, mut merged, mut gained, mut i) = (vec![], vec![], 0, 0);
    while i < tiles.len() {
        if i + 1 < tiles.len() && tiles[i] == tiles[i + 1] {
            out.push(tiles[i] * 2);
            gained += tiles[i] * 2;
            merged.push(out.len() - 1);
            i += 2;
        } else {
            out.push(tiles[i]);
            i += 1;
        }
    }
    out.resize(row.len(), 0);
    (out, gained, merged)
}

/// The cells of each line in the direction of travel (the first is where tiles pile up).
fn lines(n: usize, dir: usize) -> Vec<Vec<usize>> {
    (0..n)
        .map(|a| {
            (0..n)
                .map(|b| match dir {
                    2 => a * n + b,
                    3 => a * n + (n - 1 - b),
                    0 => b * n + a,
                    _ => (n - 1 - b) * n + a,
                })
                .collect()
        })
        .collect()
}

/// The index of a direction's name.
pub fn dir_index(dir: &str) -> Option<usize> {
    DIRS.iter().position(|&d| d == dir)
}

/// A swipe's outcome: the board, points gained, whether anything moved, the merged cells.
#[derive(Serialize, Debug, PartialEq)]
pub struct Swipe {
    pub board: Vec<u32>,
    pub gained: u32,
    pub moved: bool,
    pub merged: Vec<usize>,
}

/// The board after a swipe (`dir` an index into `DIRS`).
pub fn swipe(board: &[u32], n: usize, dir: usize) -> Swipe {
    let mut out = board.to_vec();
    let (mut gained, mut merged) = (0, vec![]);
    for line in lines(n, dir) {
        let (row, points, places) = slide(&line.iter().map(|&i| board[i]).collect::<Vec<_>>());
        for (j, &cell) in line.iter().enumerate() {
            out[cell] = row[j];
        }
        merged.extend(places.iter().map(|&j| line[j]));
        gained += points;
    }
    Swipe {
        moved: out != board,
        board: out,
        gained,
        merged,
    }
}

pub fn can_move(board: &[u32], n: usize) -> bool {
    (0..4).any(|d| swipe(board, n, d).moved)
}

/// The `k`-th new tile of a game: it depends only on the seed and `k`. (board, its cell; None
/// when the board is full).
pub fn spawn(board: &[u32], seed: u32, k: u32, four_pct: u32) -> (Vec<u32>, Option<usize>) {
    let empty: Vec<usize> = (0..board.len()).filter(|&i| board[i] == 0).collect();
    if empty.is_empty() {
        return (board.to_vec(), None);
    }
    let mut rng = Rng::new(((seed as u64) << 32 | k as u64).wrapping_mul(0x2545_f491_4f6c_dd1d));
    let at = empty[rng.below(empty.len())];
    let mut out = board.to_vec();
    out[at] = if rng.unit() * 100.0 < four_pct as f64 {
        4
    } else {
        2
    };
    (out, Some(at))
}

pub fn start_board(n: usize, seed: u32, four_pct: u32) -> Vec<u32> {
    let (board, _) = spawn(&vec![0; n * n], seed, 0, four_pct);
    spawn(&board, seed, 1, four_pct).0
}

fn log2(v: u32) -> f64 {
    (v.max(1) as f64).log2()
}

/// The bot's liking of a board: empty cells, big tiles in a corner, smooth monotone lines.
pub fn value(b: &[u32], n: usize) -> f64 {
    let mut mono = 0.0;
    let mut pair = |x: u32, y: u32| {
        mono += if x >= y { log2(x) } else { -log2(y) * 1.5 };
    };
    for r in 0..n {
        for c in 0..n - 1 {
            pair(b[r * n + c], b[r * n + c + 1]);
        }
    }
    for c in 0..n {
        for r in 0..n - 1 {
            pair(b[r * n + c], b[(r + 1) * n + c]);
        }
    }
    let top = *b.iter().max().unwrap();
    let corner = if b[0] == top { log2(top) * 6.0 } else { 0.0 };
    b.iter().filter(|&&v| v == 0).count() as f64 * 12.0 + mono * 1.2 + corner
}

/// The greedy one-ply bot's swipe: the direction, and the swipe; None when nothing moves.
pub fn bot_move(board: &[u32], n: usize) -> Option<(usize, Swipe)> {
    let mut best: Option<(f64, usize, Swipe)> = None;
    for d in 0..4 {
        let s = swipe(board, n, d);
        if s.moved {
            let v = value(&s.board, n) + s.gained as f64 * 0.1;
            if best.as_ref().is_none_or(|b| v > b.0) {
                best = Some((v, d, s));
            }
        }
    }
    best.map(|(_, d, s)| (d, s))
}

/// A game in play.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct State {
    pub board: Vec<u32>,
    /// New tiles made so far (the next one's number).
    pub spawns: u32,
    /// Merge points.
    pub score: u32,
    /// Moves made.
    pub used: u32,
}

/// What a swipe answers.
#[derive(Serialize, Debug)]
pub struct Played {
    pub state: State,
    pub moved: bool,
    pub gained: u32,
    pub merged: Vec<usize>,
    /// The new tile's cell (None: nothing moved).
    pub fresh: Option<usize>,
    /// A move is left on the board.
    pub can_move: bool,
}

/// The game after a swipe: the merge, then the next new tile. A swipe that moves nothing is not
/// a move.
pub fn play(n: usize, seed: u32, four_pct: u32, state: &State, dir: usize) -> Played {
    let s = swipe(&state.board, n, dir);
    if !s.moved {
        return Played {
            state: state.clone(),
            moved: false,
            gained: 0,
            merged: vec![],
            fresh: None,
            can_move: can_move(&state.board, n),
        };
    }
    let (board, fresh) = spawn(&s.board, seed, state.spawns, four_pct);
    Played {
        can_move: can_move(&board, n),
        state: State {
            board,
            spawns: state.spawns + 1,
            score: state.score + s.gained,
            used: state.used + 1,
        },
        moved: true,
        gained: s.gained,
        merged: s.merged,
        fresh,
    }
}

/// The game at its start.
pub fn new_game(n: usize, seed: u32, four_pct: u32) -> State {
    State {
        board: start_board(n, seed, four_pct),
        spawns: 2,
        score: 0,
        used: 0,
    }
}

/// The bot's game: its swipes until it builds `target` (None: stuck first, or past `most`).
pub fn bot_to_target(
    n: usize,
    seed: u32,
    four_pct: u32,
    target: u32,
    most: usize,
) -> Option<(Vec<usize>, State)> {
    let mut state = new_game(n, seed, four_pct);
    let mut dirs = vec![];
    while dirs.len() < most {
        let (d, _) = bot_move(&state.board, n)?;
        state = play(n, seed, four_pct, &state, d).state;
        dirs.push(d);
        if state.board.iter().any(|&v| v >= target) {
            return Some((dirs, state));
        }
    }
    None
}

// ---------------------------------------------------------------- levels

/// A level: build `target` within `moves` from `seed`; `par` is the bot's moves to the target.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub size: usize,
    pub seed: u32,
    pub four_pct: u32,
    pub target: u32,
    pub moves: usize,
    pub par: usize,
    pub board: Vec<u32>,
    /// The bot's swipes (indexes into `DIRS`): they build the target in `par` moves.
    pub solution: Vec<usize>,
}

/// A level's (size, target, moves allowed as a share of the bot's, in percent). The bot builds
/// 512 on about a seed in four, 1024 on one in a hundred: the last levels allow fewer moves.
fn level_row(level: u32) -> (usize, u32, usize) {
    match level {
        0..=5 => (4, 64, 200),
        6..=15 => (4, 128, 175),
        16..=28 => (4, 256, 150),
        29..=40 => (4, 512, 140),
        _ => (4, 512, 115),
    }
}

/// Seeds drawn until the bot builds the target on one.
fn make(rng: &mut Rng, like: u32) -> Level {
    let (size, target, slack) = level_row(like);
    let four_pct = 10;
    (0..)
        .find_map(|_| {
            let seed = rng.next_u64() as u32;
            let (dirs, _) = bot_to_target(size, seed, four_pct, target, BOT_MOVES)?;
            Some(Level {
                size,
                seed,
                four_pct,
                target,
                moves: dirs.len() * slack / 100,
                par: dirs.len(),
                board: start_board(size, seed, four_pct),
                solution: dirs,
            })
        })
        .unwrap()
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("sprint_2048", level), level)
}

/// The daily game (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("sprint_2048.daily", day), like)
}

/// Stars for a target built in `moves`: as Tube Sort's, against the bot's moves.
pub fn stars(par: usize, moves: usize) -> u8 {
    crate::tube_sort::stars(par, moves)
}
