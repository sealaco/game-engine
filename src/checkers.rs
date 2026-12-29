//! Checkers on 8 × 8, twelve men a side: a man steps forward along a diagonal, a king either way, one square at a
//! time. A piece beside another with an empty square behind it jumps over and takes it, and goes on jumping while it
//! can; when there is a jump, one must be made. A man on the far row becomes a king and its move ends there. A side
//! with no move has lost. The player has the light men and moves up the board; the phone answers (`reply`), as well
//! as its level lets it.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Moves (each side's counted) with no jump and no man moved, after which it is a draw.
const QUIET: u32 = 60;
/// How far each level looks ahead, and how much worse than its best a move of its may be (a man is 100).
const LEVELS: [(u32, i32); 4] = [(1, 90), (3, 30), (6, 8), (12, 0)];
/// Positions a reply may look at.
const NODES: u32 = 120_000;
const WON: i32 = 100_000;

/// A bit a square, row by row from the top left; `kings` are of both sides.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Board {
    pub light: u64,
    pub dark: u64,
    pub kings: u64,
}

/// The game as the screen keeps it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// Row by row: `.` empty, `l` and `d` men, `L` and `D` kings.
    pub squares: String,
    /// Light to move.
    pub light: bool,
    pub quiet: u32,
}

/// A move: the squares the piece goes through, from where it stands, and those it takes.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Move {
    pub path: Vec<u8>,
    pub taken: Vec<u8>,
}

#[derive(Serialize)]
pub struct View {
    pub state: State,
    pub moves: Vec<Move>,
    /// `light` or `dark` has won, or `draw`; none while it goes on.
    pub over: Option<&'static str>,
}

/// The square `rows` down and `cols` right of `k`, if there is one.
fn off(k: u8, rows: i8, cols: i8) -> Option<u8> {
    let (r, c) = ((k / 8) as i8 + rows, (k % 8) as i8 + cols);
    ((0..8).contains(&r) && (0..8).contains(&c)).then_some((r * 8 + c) as u8)
}

fn squares(mut set: u64) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        let next = (set != 0).then(|| set.trailing_zeros() as u8);
        set &= set.wrapping_sub(1);
        next
    })
}

impl Board {
    pub fn start() -> Board {
        let dark_squares = |rows: std::ops::Range<u8>| rows.flat_map(|r| (0..8).filter(move |c| (r + c) % 2 == 1).map(move |c| r * 8 + c)).fold(0, |m, k| m | 1u64 << k);
        Board { light: dark_squares(5..8), dark: dark_squares(0..3), kings: 0 }
    }

    fn ways(&self, k: u8, light: bool) -> &'static [(i8, i8)] {
        const ALL: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
        if self.kings >> k & 1 == 1 { &ALL } else if light { &ALL[..2] } else { &ALL[2..] }
    }

    /// Every move of a side: only the jumps, when there is one.
    pub fn moves(&self, light: bool) -> Vec<Move> {
        let own = if light { self.light } else { self.dark };
        let mut found = vec![];
        for k in squares(own) {
            self.jumps(k, light, &mut Move { path: vec![k], taken: vec![] }, &mut found);
        }
        if found.is_empty() {
            let empty = !(self.light | self.dark);
            for k in squares(own) {
                for &(r, c) in self.ways(k, light) {
                    if let Some(to) = off(k, r, c).filter(|&to| empty >> to & 1 == 1) {
                        found.push(Move { path: vec![k, to], taken: vec![] });
                    }
                }
            }
        }
        found
    }

    /// The jumps that go on from `so_far`, each to its end.
    fn jumps(&self, piece: u8, light: bool, so_far: &mut Move, found: &mut Vec<Move>) {
        let at = so_far.path[so_far.path.len() - 1];
        let other = if light { self.dark } else { self.light };
        // the piece has left its square; those it took stay on the board until it is done, never jumped twice
        let empty = !(self.light | self.dark) | 1 << piece;
        let mut more = false;
        let crowned = self.kings >> piece & 1 == 0 && at / 8 == if light { 0 } else { 7 };
        if !crowned {
            for &(r, c) in self.ways(piece, light) {
                let (Some(over), Some(to)) = (off(at, r, c), off(at, 2 * r, 2 * c)) else { continue };
                if other >> over & 1 == 0 || empty >> to & 1 == 0 || so_far.taken.contains(&over) {
                    continue;
                }
                more = true;
                so_far.path.push(to);
                so_far.taken.push(over);
                self.jumps(piece, light, so_far, found);
                so_far.path.pop();
                so_far.taken.pop();
            }
        }
        if !more && !so_far.taken.is_empty() {
            found.push(so_far.clone());
        }
    }

    pub fn after(&self, m: &Move, light: bool) -> Board {
        let (from, to) = (1u64 << m.path[0], 1u64 << m.path[m.path.len() - 1]);
        let gone = !m.taken.iter().fold(0, |g, &k| g | 1u64 << k);
        let mut b = *self;
        let own = if light { &mut b.light } else { &mut b.dark };
        *own = *own & !from | to;
        if light { b.dark &= gone } else { b.light &= gone }
        let far = if light { 0xff } else { 0xff << 56 };
        if self.kings & from != 0 || to & far != 0 {
            b.kings |= to;
        }
        b.kings &= b.light | b.dark;
        if from != to {
            b.kings &= !from;
        }
        b
    }

    /// How good it is for light: men, kings, men far on, the home row kept, the middle held.
    fn worth(&self) -> i32 {
        const HOME: u64 = 0xff << 56;
        const MIDDLE: u64 = 0x0000_3c3c_3c3c_0000;
        let side = |own: u64, home: u64, light: bool| {
            let men = own & !self.kings;
            let on: i32 = squares(men).map(|k| if light { 7 - k as i32 / 8 } else { k as i32 / 8 }).sum();
            100 * men.count_ones() as i32 + 165 * (own & self.kings).count_ones() as i32 + 3 * on + 8 * (men & home).count_ones() as i32 + 4 * (own & MIDDLE).count_ones() as i32
        };
        let (light, dark) = (side(self.light, HOME, true), side(self.dark, 0xff, false));
        // ahead, an even trade is good; and the kings ahead go after what is left
        let all = (self.light | self.dark).count_ones() as i32;
        let ahead = light - dark;
        let near = if all <= 8 && ahead.abs() > 80 {
            let (hunters, prey) = if ahead > 0 { (self.light & self.kings, self.dark) } else { (self.dark & self.kings, self.light) };
            let far: i32 = squares(hunters)
                .map(|a| squares(prey).map(|b| (a as i32 / 8 - b as i32 / 8).abs().max((a as i32 % 8 - b as i32 % 8).abs())).min().unwrap_or(0))
                .sum();
            -far * 2 * ahead.signum()
        } else {
            0
        };
        ahead + ahead * (24 - all) / 60 + near
    }
}

impl State {
    pub fn board(&self) -> Result<Board, String> {
        let set = |a: u8, b: u8| self.squares.bytes().enumerate().filter(|&(_, s)| s == a || s == b).fold(0, |m, (k, _)| m | 1u64 << k);
        if self.squares.len() != 64 || !self.squares.bytes().enumerate().all(|(k, s)| s == b'.' || (b"lLdD".contains(&s) && (k / 8 + k % 8) % 2 == 1)) {
            return Err("squares are 64 of . l L d D, pieces on the dark ones".into());
        }
        Ok(Board { light: set(b'l', b'L'), dark: set(b'd', b'D'), kings: set(b'L', b'D') })
    }

    pub fn of(b: Board, light: bool, quiet: u32) -> State {
        let square = |k: u32| match (b.light >> k & 1, b.dark >> k & 1, b.kings >> k & 1) {
            (1, _, 0) => 'l',
            (1, _, _) => 'L',
            (_, 1, 0) => 'd',
            (_, 1, _) => 'D',
            _ => '.',
        };
        State { squares: (0..64).map(square).collect(), light, quiet }
    }
}

pub fn view(s: &State) -> Result<View, String> {
    let moves = s.board()?.moves(s.light);
    let over = match (moves.is_empty(), s.light) {
        (true, true) => Some("dark"),
        (true, false) => Some("light"),
        _ => (s.quiet >= QUIET).then_some("draw"),
    };
    Ok(View { moves: if over.is_some() { vec![] } else { moves }, state: s.clone(), over })
}

/// A new game.
pub fn start(light_first: bool) -> View {
    view(&State::of(Board::start(), light_first, 0)).expect("the first board is one")
}

/// The game after the move `path`, refused when it isn't one.
pub fn play(s: &State, path: &[u8]) -> Result<View, String> {
    let v = view(s)?;
    let m = v.moves.iter().find(|m| m.path == path).ok_or("`path` is one of the view's moves")?;
    let b = s.board()?;
    let man = b.kings >> m.path[0] & 1 == 0;
    let quiet = if man || !m.taken.is_empty() { 0 } else { s.quiet + 1 };
    view(&State::of(b.after(m, s.light), !s.light, quiet))
}

// ---------------------------------------------------------------- the phone's side

struct Search {
    nodes: u32,
}

impl Search {
    /// How good `b` is for the side to move, looked `depth` moves ahead, and on while there is a jump.
    fn best(&mut self, b: Board, light: bool, depth: u32, ply: i32, mut low: i32, high: i32) -> i32 {
        self.nodes += 1;
        let mut moves = b.moves(light);
        if moves.is_empty() {
            return ply - WON;
        }
        let jump = !moves[0].taken.is_empty();
        if (depth == 0 && !jump) || self.nodes > NODES || ply > 60 {
            return if light { b.worth() } else { -b.worth() };
        }
        if jump {
            moves.sort_by_key(|m| std::cmp::Reverse(m.taken.len()));
        }
        let mut best = -WON * 2;
        for m in &moves {
            // a forced move costs no depth
            let left = if moves.len() == 1 && jump { depth } else { depth.saturating_sub(1) };
            best = best.max(-self.best(b.after(m, light), !light, left, ply + 1, -high, -low));
            low = low.max(best);
            if low >= high {
                break;
            }
        }
        best
    }
}

/// The move a player of `level` (0 to 3) makes; `seed` chooses between those as good. None when the game is over.
pub fn reply(s: &State, level: usize, seed: u64) -> Result<Option<Move>, String> {
    let (depth, slack) = *LEVELS.get(level).ok_or("level is 0 to 3")?;
    let v = view(s)?;
    if v.moves.len() < 2 {
        return Ok(v.moves.into_iter().next());
    }
    let b = s.board()?;
    let mut rng = Rng::new(seed);
    let mut moves = v.moves;
    rng.shuffle(&mut moves);
    let mut worth = vec![0; moves.len()];
    // each depth in turn, the best of the last one first, until the positions run out
    let mut nodes = 0;
    for d in 1..=depth {
        let mut now = vec![0; moves.len()];
        let mut search = Search { nodes };
        let mut top = -WON * 2;
        for (i, m) in moves.iter().enumerate() {
            // those far under the best need no exact worth
            now[i] = -search.best(b.after(m, s.light), !s.light, d - 1, 1, -WON * 2, -(top - slack - 1));
            top = top.max(now[i]);
        }
        nodes = search.nodes;
        if nodes > NODES && d > 1 {
            break;
        }
        let mut order: Vec<usize> = (0..moves.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(now[i]));
        moves = order.iter().map(|&i| moves[i].clone()).collect();
        worth = order.iter().map(|&i| now[i]).collect();
        if worth[0].abs() > WON / 2 {
            break;
        }
    }
    let good = worth.iter().filter(|&&w| w >= worth[0] - slack).count();
    Ok(Some(moves.swap_remove(if slack == 0 { 0 } else { rng.below(good) })))
}
