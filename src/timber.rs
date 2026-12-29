//! Timber: wooden pieces of three to five blocks fall onto a stack `COLS` wide. Move them, turn them, let them drop; a
//! row filled from side to side is sawn away. They fall faster as rows go; a piece with no room to come in ends the game.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const COLS: i64 = 8;
pub const ROWS: i64 = 13;
/// The pieces: their blocks, as (column, row) about the first, which they turn about.
pub const PIECES: [&[(i64, i64)]; 9] = [
    &[(0, 0), (-1, 0), (1, 0)],
    &[(0, 0), (1, 0), (0, 1)],
    &[(0, 0), (1, 0), (0, 1), (1, 1)],
    &[(0, 0), (-1, 0), (1, 0), (0, 1)],
    &[(0, 0), (0, -1), (0, 1), (1, 1)],
    &[(0, 0), (0, -1), (0, 1), (-1, 1)],
    &[(0, 0), (-1, 0), (1, 0), (0, 1), (0, -1)],
    &[(0, 0), (1, 0), (-1, 0), (1, -1), (-1, -1)],
    &[(0, 0), (1, 0), (2, 0), (0, 1), (0, 2)],
];
/// How often each comes.
const SHARE: [i64; 9] = [15, 15, 12, 13, 11, 11, 5, 7, 5];
/// The inputs: turn, left, right, drop.
const TURN: i64 = 0;
const LEFT: i64 = 1;
const RIGHT: i64 = 2;
const FALL: i64 = 3;
/// A piece at rest may still be moved this long (ticks).
const REST: i64 = 90;
/// Rows sawn away at once count for more.
const POINTS: [i64; 6] = [0, 1, 3, 6, 10, 15];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// A step down takes so long at first and at least (ms), and so much less with each row gone.
    pub step_ms: i64,
    pub faster_ms: i64,
    pub min_step_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, step_ms: 850, faster_ms: 13, min_step_ms: 130 }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub step_ms: i64,
    pub faster_ms: i64,
    pub min_step_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Piece {
    pub k: usize,
    pub turns: i64,
    pub x: i64,
    pub y: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// Row by row from the top: the kind of piece a block came from, or none.
    pub board: Vec<Option<usize>>,
    pub piece: Piece,
    pub next: usize,
    /// Ticks since the last step down, of how many; and at rest.
    pub since: i64,
    pub step: i64,
    pub rest: i64,
    pub dealt: i64,
    pub rows: i64,
    pub points: i64,
    pub laid: i64,
    /// The rows sawn away last, what was in them, and the play's ms.
    pub sawn: Vec<i64>,
    pub sawn_board: Vec<Option<usize>>,
    pub sawn_ms: i64,
    /// The play's ms the last piece came to rest, and how far it dropped by hand.
    pub laid_ms: i64,
    pub dropped: i64,
}

pub struct Timber;

/// The cells a piece covers.
pub fn cells(p: Piece) -> Vec<(i64, i64)> {
    PIECES[p.k]
        .iter()
        .map(|&(x, y)| (0..p.turns.rem_euclid(4)).fold((x, y), |(x, y), _| (-y, x)))
        .map(|(x, y)| (p.x + x, p.y + y))
        .collect()
}

fn fits(board: &[Option<usize>], p: Piece) -> bool {
    cells(p).iter().all(|&(x, y)| (0..COLS).contains(&x) && y < ROWS && (y < 0 || board[(y * COLS + x) as usize].is_none()))
}

fn kind(p: &Puzzle, n: i64) -> usize {
    let mut rng = Rng::new(part_seed(p.seed, "timber.piece", n as u64));
    let mut at = rng.between(0, SHARE.iter().sum::<i64>() - 1);
    SHARE.iter().position(|&s| { at -= s; at < 0 }).unwrap_or(0)
}

/// A piece as it comes in: its lowest block in the first row.
fn coming(k: usize) -> Piece {
    let low = PIECES[k].iter().map(|c| c.1).max().unwrap_or(0);
    Piece { k, turns: 0, x: COLS / 2 - 1, y: -low }
}

fn lowest(g: &State) -> Piece {
    let mut p = g.piece;
    while fits(&g.board, Piece { y: p.y + 1, ..p }) {
        p.y += 1;
    }
    p
}

/// The piece stays where it is; full rows go, and the next piece comes in. `Some` when it has no room.
fn lay(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
    let own = cells(g.piece);
    let over = own.iter().any(|c| c.1 < 0);
    for (x, y) in own.into_iter().filter(|c| c.1 >= 0) {
        g.board[(y * COLS + x) as usize] = Some(g.piece.k);
    }
    g.laid += 1;
    g.laid_ms = ms;
    let full: Vec<i64> = (0..ROWS).filter(|&r| (0..COLS).all(|c| g.board[(r * COLS + c) as usize].is_some())).collect();
    if !full.is_empty() {
        g.sawn_board = full.iter().flat_map(|&r| g.board[(r * COLS) as usize..((r + 1) * COLS) as usize].to_vec()).collect();
        for &r in &full {
            g.board.drain((r * COLS) as usize..((r + 1) * COLS) as usize);
            g.board.splice(0..0, vec![None; COLS as usize]);
        }
        g.rows += full.len() as i64;
        g.points += POINTS[full.len().min(5)];
        g.sawn = full;
        g.sawn_ms = ms;
    }
    g.piece = coming(g.next);
    g.next = kind(p, g.dealt);
    g.dealt += 1;
    (g.since, g.rest) = (0, 0);
    g.step = (p.step_ms - p.faster_ms * g.rows).max(p.min_step_ms) / TICK_MS;
    (over || !fits(&g.board, g.piece)).then_some("full")
}

impl Arcade for Timber {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let least = held(s.min_step_ms, 50, 5_000);
        Puzzle { seed, play_s: held(s.play_s, 10, 3_600), step_ms: held(s.step_ms, least, 5_000), faster_ms: held(s.faster_ms, 0, 200), min_step_ms: least }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            board: vec![None; (COLS * ROWS) as usize],
            piece: coming(kind(p, 0)),
            next: kind(p, 1),
            since: 0,
            step: p.step_ms / TICK_MS,
            rest: 0,
            dealt: 2,
            rows: 0,
            points: 0,
            laid: 0,
            sawn: vec![],
            sawn_board: vec![],
            sawn_ms: -1,
            laid_ms: -1,
            dropped: 0,
        }
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        if !fits(&g.board, Piece { y: g.piece.y + 1, ..g.piece }) {
            g.rest += 1;
            g.since = 0;
            if g.rest >= REST {
                g.dropped = 0;
                return lay(p, g, ms);
            }
            return None;
        }
        g.since += 1;
        if g.since >= g.step {
            g.piece.y += 1;
            (g.since, g.rest) = (0, 0);
        }
        None
    }

    fn input(p: &Puzzle, g: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        match value {
            TURN => {
                // against a wall or a block it steps aside to turn
                let turned = Piece { turns: (g.piece.turns + 1) % 4, ..g.piece };
                let aside = [(0, 0), (-1, 0), (1, 0), (0, -1), (-2, 0), (2, 0)].into_iter().map(|(x, y)| Piece { x: turned.x + x, y: turned.y + y, ..turned });
                if let Some(to) = aside.into_iter().find(|&t| fits(&g.board, t)) {
                    g.piece = to;
                }
            }
            LEFT | RIGHT => {
                let to = Piece { x: g.piece.x + if value == LEFT { -1 } else { 1 }, ..g.piece };
                if fits(&g.board, to) {
                    g.piece = to;
                }
            }
            FALL => {
                let to = lowest(g);
                g.dropped = to.y - g.piece.y;
                g.piece = to;
                return lay(p, g, ms);
            }
            _ => {}
        }
        None
    }

    /// The place that leaves the lowest, flattest stack with fewest holes; an input at a time.
    fn bot(_p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if ms % 60 != 0 {
            return None;
        }
        let cost = |p: Piece| {
            let mut board = g.board.clone();
            let mut p = p;
            while fits(&board, Piece { y: p.y + 1, ..p }) {
                p.y += 1;
            }
            for (x, y) in cells(p) {
                if y < 0 {
                    return i64::MAX;
                }
                board[(y * COLS + x) as usize] = Some(0);
            }
            let full = (0..ROWS).filter(|&r| (0..COLS).all(|c| board[(r * COLS + c) as usize].is_some())).count() as i64;
            let tops: Vec<i64> = (0..COLS).map(|c| (0..ROWS).find(|&r| board[(r * COLS + c) as usize].is_some()).map_or(0, |r| ROWS - r)).collect();
            let holes = (0..COLS).map(|c| (ROWS - tops[c as usize]..ROWS).filter(|&r| board[(r * COLS + c) as usize].is_none()).count() as i64).sum::<i64>();
            holes * 40 + tops.iter().sum::<i64>() * 5 + tops.windows(2).map(|w| (w[0] - w[1]).abs()).sum::<i64>() * 3 - full * 60
        };
        let to = (0..4)
            .flat_map(|t| (0..COLS).map(move |x| Piece { turns: t, x, ..g.piece }))
            .filter(|&p| fits(&g.board, p))
            .min_by_key(|&p| cost(p))?;
        Some(if to.turns != g.piece.turns { TURN } else if to.x < g.piece.x { LEFT } else if to.x > g.piece.x { RIGHT } else { FALL })
    }

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"points": g.points, "rows": g.rows, "laid": g.laid})
    }

    fn fits(_p: &Puzzle, g: &State) -> bool {
        g.board.len() == (COLS * ROWS) as usize && g.piece.k < PIECES.len() && g.next < PIECES.len() && (0..COLS).contains(&g.piece.x)
    }
}
