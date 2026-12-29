//! Reversi on 8 × 8: a disc is put where it catches a line of the other side's between itself and one of its own; all
//! those caught turn over. A side with no move waits; when neither has one, the most discs win. Dark begins. The phone
//! answers (`reply`), as well as its level lets it.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// How far each level looks ahead, how much worse than its best a move of its may be, and with how many squares left it
/// plays to the very end.
const LEVELS: [(u32, i32, u32); 4] = [(1, 120, 0), (2, 40, 4), (4, 10, 8), (7, 0, 11)];
/// Positions a reply may look at.
const NODES: u32 = 150_000;
/// What a disc on each square is worth, by its row and column from the nearest corner.
const WORTH: [[i32; 4]; 4] = [[120, -25, 15, 8], [-25, -45, -4, -4], [15, -4, 6, 3], [8, -4, 3, 2]];
const WON: i32 = 10_000;

/// The discs, a bit a square, row by row from the top left: those of the side to move, and the other's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Board {
    pub own: u64,
    pub other: u64,
}

/// The game as the screen keeps it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// Row by row: `.` empty, `d` dark, `l` light.
    pub squares: String,
    /// Light to move.
    pub light: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Move {
    pub at: u8,
    pub flips: Vec<u8>,
}

#[derive(Serialize)]
pub struct View {
    pub state: State,
    pub moves: Vec<Move>,
    pub dark: u32,
    pub light: u32,
    /// The side to move has just moved: the other had no move.
    pub again: bool,
    /// `light` or `dark` has won, or `draw`; none while it goes on.
    pub over: Option<&'static str>,
}

const RIGHT: u64 = 0x7f7f_7f7f_7f7f_7f7f; // all but the last column
const LEFT: u64 = 0xfefe_fefe_fefe_fefe; // all but the first
/// A step each of the eight ways: the shift (down and right above 0) and the squares it may land on.
const STEPS: [(i32, u64); 8] = [(1, LEFT), (-1, RIGHT), (8, !0), (-8, !0), (9, LEFT), (-9, RIGHT), (7, RIGHT), (-7, LEFT)];

fn step(set: u64, (by, land): (i32, u64)) -> u64 {
    (if by > 0 { set << by } else { set >> -by }) & land
}

/// The squares of a set of bits, lowest first.
pub(crate) fn squares(mut set: u64) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        let next = (set != 0).then(|| set.trailing_zeros() as u8);
        set &= set.wrapping_sub(1);
        next
    })
}

impl Board {
    /// The squares the side to move may put a disc on.
    pub fn moves(self) -> u64 {
        let empty = !(self.own | self.other);
        STEPS.iter().fold(0, |all, &way| {
            let mut line = step(self.own, way) & self.other;
            for _ in 0..5 {
                line |= step(line, way) & self.other;
            }
            all | step(line, way) & empty
        })
    }

    /// The discs a disc at `at` turns over.
    pub fn flips(self, at: u8) -> u64 {
        STEPS.iter().fold(0, |all, &way| {
            let mut line = 0;
            let mut next = step(1 << at, way);
            while next & self.other != 0 {
                line |= next;
                next = step(next, way);
            }
            if next & self.own != 0 { all | line } else { all }
        })
    }

    /// The board after it, for the other side to move.
    pub fn after(self, at: u8) -> Board {
        let flips = self.flips(at);
        Board { own: self.other & !flips, other: self.own | flips | 1 << at }
    }

    pub fn turned(self) -> Board {
        Board { own: self.other, other: self.own }
    }

    /// How good it is for the side to move: where its discs are, and how many moves each side has.
    fn worth(self) -> i32 {
        let place = |k: u8| {
            let (r, c) = ((k / 8) as usize, (k % 8) as usize);
            WORTH[r.min(7 - r)][c.min(7 - c)]
        };
        let sum = |set: u64| squares(set).map(place).sum::<i32>();
        sum(self.own) - sum(self.other) + 9 * (self.moves().count_ones() as i32 - self.turned().moves().count_ones() as i32)
    }

    fn lead(self) -> i32 {
        self.own.count_ones() as i32 - self.other.count_ones() as i32
    }
}

struct Search {
    nodes: u32,
}

impl Search {
    /// How good `b` is for the side to move, `depth` moves ahead.
    fn best(&mut self, b: Board, depth: u32, mut low: i32, high: i32) -> i32 {
        self.nodes += 1;
        let moves = b.moves();
        if moves == 0 {
            if b.turned().moves() == 0 {
                return b.lead() * 100 + b.lead().signum() * WON;
            }
            return -self.best(b.turned(), depth, -high, -low);
        }
        if depth == 0 || self.nodes > NODES {
            return b.worth();
        }
        let mut order: Vec<u8> = squares(moves).collect();
        if depth > 2 {
            order.sort_by_key(|&at| b.after(at).moves().count_ones());
        }
        let mut best = i32::MIN / 2;
        for at in order {
            best = best.max(-self.best(b.after(at), depth - 1, -high, -low));
            low = low.max(best);
            if low >= high {
                break;
            }
        }
        best
    }
}

impl State {
    pub fn board(&self) -> Result<Board, String> {
        if self.squares.len() != 64 || !self.squares.bytes().all(|s| b".dl".contains(&s)) {
            return Err("squares are 64 of . d l".into());
        }
        let set = |side: u8| self.squares.bytes().enumerate().filter(|&(_, s)| s == side).fold(0, |m, (k, _)| m | 1u64 << k);
        let b = Board { own: set(b'd'), other: set(b'l') };
        Ok(if self.light { b.turned() } else { b })
    }

    fn of(b: Board, light: bool) -> State {
        let (dark, bright) = if light { (b.other, b.own) } else { (b.own, b.other) };
        State { squares: (0..64).map(|k| if dark >> k & 1 == 1 { 'd' } else if bright >> k & 1 == 1 { 'l' } else { '.' }).collect(), light }
    }
}

pub fn view(s: &State) -> Result<View, String> {
    let b = s.board()?;
    let moves: Vec<Move> = squares(b.moves()).map(|at| Move { at, flips: squares(b.flips(at)).collect() }).collect();
    let count = |side: u8| s.squares.bytes().filter(|&v| v == side).count() as u32;
    let (dark, light) = (count(b'd'), count(b'l'));
    let done = moves.is_empty() && b.turned().moves() == 0;
    let over = done.then(|| if dark > light { "dark" } else if light > dark { "light" } else { "draw" });
    Ok(View { state: s.clone(), moves, dark, light, again: false, over })
}

pub fn start() -> View {
    let b = Board { own: 1 << 28 | 1 << 35, other: 1 << 27 | 1 << 36 };
    view(&State::of(b, false)).expect("the first board is one")
}

/// The game after a disc at `at`, refused where it turns none; the other side's turn, unless it has no move.
pub fn play(s: &State, at: u8) -> Result<View, String> {
    let b = s.board()?;
    if at > 63 || b.moves() >> at & 1 == 0 {
        return Err("`at` is one of the view's moves".into());
    }
    let next = b.after(at);
    if next.moves() == 0 && next.turned().moves() != 0 {
        return Ok(View { again: true, ..view(&State::of(next.turned(), s.light))? });
    }
    view(&State::of(next, !s.light))
}

/// The square a player of `level` (0 to 3) plays; `seed` chooses between those as good. None with no move.
pub fn reply(s: &State, level: usize, seed: u64) -> Result<Option<u8>, String> {
    let &(depth, slack, end) = LEVELS.get(level).ok_or("level is 0 to 3")?;
    let b = s.board()?;
    let mut rng = Rng::new(seed);
    let mut moves: Vec<u8> = squares(b.moves()).collect();
    if moves.len() < 2 {
        return Ok(moves.first().copied());
    }
    rng.shuffle(&mut moves);
    let empty = 64 - (b.own | b.other).count_ones();
    let depth = if empty <= end { empty } else { depth };
    let mut worth: Vec<(i32, u8)> = moves.into_iter().map(|at| (0, at)).collect();
    let mut nodes = 0;
    for d in 1..=depth {
        let mut search = Search { nodes };
        let mut top = i32::MIN / 2;
        let mut now = worth.clone();
        for m in &mut now {
            m.0 = -search.best(b.after(m.1), d - 1, i32::MIN / 2, -(top - slack - 1));
            top = top.max(m.0);
        }
        nodes = search.nodes;
        if nodes > NODES && d > 1 {
            break;
        }
        now.sort_by_key(|m| std::cmp::Reverse(m.0));
        worth = now;
    }
    let good = worth.iter().filter(|m| m.0 >= worth[0].0 - slack).count();
    Ok(Some(worth[if slack == 0 { 0 } else { rng.below(good) }].1))
}
