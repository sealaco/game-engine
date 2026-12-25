//! Chess puzzles: a position, the other side's move, then the player finds the only good answer to each move, as on
//! Lichess (whose puzzles these are: CC0). Holds the rules of chess (every legal move), the judging of a puzzle's
//! moves and the player's rating. Squares run 0 to 63, row by row from a8 to h1, as a FEN reads; moves are written
//! `e2e4`, a promotion `e7e8q`.

use serde::{Deserialize, Serialize};

const EMPTY: u8 = b'.';
const KNIGHT: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
/// Straight ways first, then slanted.
const WAYS: [(i8, i8); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Clone, PartialEq, Debug)]
pub struct Position {
    /// A letter a square as in a FEN (white in capitals), `.` for an empty one.
    pub squares: [u8; 64],
    pub white: bool,
    /// Who can still castle: K, Q, k, q.
    castling: [bool; 4],
    /// The square a pawn has just jumped over.
    en_passant: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    from: usize,
    to: usize,
    /// The piece a pawn becomes, in small letters.
    promotion: Option<u8>,
}

fn square(name: &[u8]) -> Option<usize> {
    let (file, rank) = (name[0].wrapping_sub(b'a'), name[1].wrapping_sub(b'1'));
    (file < 8 && rank < 8).then(|| (7 - rank as usize) * 8 + file as usize)
}

fn name(square: usize) -> [char; 2] {
    [(b'a' + (square % 8) as u8) as char, (b'8' - (square / 8) as u8) as char]
}

impl Move {
    pub fn parse(text: &str) -> Option<Move> {
        let b = text.as_bytes();
        let promotion = match b.len() {
            4 => None,
            5 if b"qrbn".contains(&b[4]) => Some(b[4]),
            _ => return None,
        };
        Some(Move { from: square(&b[..2])?, to: square(&b[2..4])?, promotion })
    }

    pub fn text(&self) -> String {
        name(self.from).into_iter().chain(name(self.to)).chain(self.promotion.map(|p| p as char)).collect()
    }
}

/// The square `(right, down)` steps away, if it is on the board.
fn step(from: usize, (right, down): (i8, i8)) -> Option<usize> {
    let (file, row) = ((from % 8) as i8 + right, (from / 8) as i8 + down);
    ((0..8).contains(&file) && (0..8).contains(&row)).then(|| (row * 8 + file) as usize)
}

fn is_white(piece: u8) -> bool {
    piece.is_ascii_uppercase()
}

impl Position {
    /// Reads a FEN (its two counters are not needed).
    pub fn parse(fen: &str) -> Option<Position> {
        let mut parts = fen.split(' ');
        let mut squares = vec![];
        for row in parts.next()?.split('/') {
            let start = squares.len();
            for c in row.bytes() {
                match c {
                    b'1'..=b'8' => squares.extend(vec![EMPTY; (c - b'0') as usize]),
                    _ if b"pnbrqk".contains(&c.to_ascii_lowercase()) => squares.push(c),
                    _ => return None,
                }
            }
            if squares.len() != start + 8 {
                return None;
            }
        }
        let squares: [u8; 64] = squares.try_into().ok()?;
        let kings = |king| squares.iter().filter(|&&p| p == king).count();
        if kings(b'K') != 1 || kings(b'k') != 1 {
            return None;
        }
        let white = match parts.next()? {
            "w" => true,
            "b" => false,
            _ => return None,
        };
        let rights = parts.next()?.as_bytes();
        let en_passant = match parts.next()?.as_bytes() {
            [file, rank] => Some(square(&[*file, *rank])?),
            _ => None,
        };
        Some(Position { squares, white, castling: [b'K', b'Q', b'k', b'q'].map(|r| rights.contains(&r)), en_passant })
    }

    fn mine(&self, square: usize) -> bool {
        self.squares[square] != EMPTY && is_white(self.squares[square]) == self.white
    }

    /// Whether the side `white` attacks a square.
    fn attacked(&self, square: usize, white: bool) -> bool {
        let is = |at: Option<usize>, kinds: &[u8]| {
            at.is_some_and(|k| {
                let p = self.squares[k];
                p != EMPTY && is_white(p) == white && kinds.contains(&p.to_ascii_lowercase())
            })
        };
        // a pawn attacks forward, so its attacker stands behind: below for white
        let down = if white { 1 } else { -1 };
        [-1, 1].iter().any(|&side| is(step(square, (side, down)), b"p"))
            || KNIGHT.iter().any(|&way| is(step(square, way), b"n"))
            || WAYS.iter().enumerate().any(|(i, &way)| {
                let far: &[u8] = if i < 4 { b"rq" } else { b"bq" };
                if is(step(square, way), b"k") {
                    return true;
                }
                let mut at = step(square, way);
                while let Some(k) = at {
                    if self.squares[k] != EMPTY {
                        return is(at, far);
                    }
                    at = step(k, way);
                }
                false
            })
    }

    fn king(&self, white: bool) -> usize {
        let king = if white { b'K' } else { b'k' };
        self.squares.iter().position(|&p| p == king).unwrap()
    }

    /// The king to move stands attacked.
    pub fn check(&self) -> bool {
        self.attacked(self.king(self.white), !self.white)
    }

    /// Every legal move.
    pub fn moves(&self) -> Vec<Move> {
        let mut out = vec![];
        for from in (0..64).filter(|&k| self.mine(k)) {
            match self.squares[from].to_ascii_lowercase() {
                b'p' => self.pawn(from, &mut out),
                b'n' => self.steps(from, &KNIGHT, false, &mut out),
                b'b' => self.steps(from, &WAYS[4..], true, &mut out),
                b'r' => self.steps(from, &WAYS[..4], true, &mut out),
                b'q' => self.steps(from, &WAYS, true, &mut out),
                _ => {
                    self.steps(from, &WAYS, false, &mut out);
                    self.castles(from, &mut out);
                }
            }
        }
        out.retain(|m| {
            let after = self.after(*m);
            !after.attacked(after.king(self.white), !self.white)
        });
        out
    }

    fn steps(&self, from: usize, ways: &[(i8, i8)], far: bool, out: &mut Vec<Move>) {
        for &way in ways {
            let mut at = step(from, way);
            while let Some(to) = at {
                if !self.mine(to) {
                    out.push(Move { from, to, promotion: None });
                }
                at = if far && self.squares[to] == EMPTY { step(to, way) } else { None };
            }
        }
    }

    fn pawn(&self, from: usize, out: &mut Vec<Move>) {
        let (up, home) = if self.white { (-1, 6) } else { (1, 1) };
        let mut add = |to: usize| {
            if to / 8 == 0 || to / 8 == 7 {
                out.extend(b"qrbn".map(|p| Move { from, to, promotion: Some(p) }));
            } else {
                out.push(Move { from, to, promotion: None });
            }
        };
        let ahead = step(from, (0, up)).filter(|&to| self.squares[to] == EMPTY);
        if let Some(to) = ahead {
            add(to);
            if from / 8 == home {
                step(to, (0, up)).filter(|&to| self.squares[to] == EMPTY).into_iter().for_each(&mut add);
            }
        }
        for to in [-1, 1].iter().filter_map(|&side| step(from, (side, up))) {
            if (self.squares[to] != EMPTY && !self.mine(to)) || self.en_passant == Some(to) {
                add(to);
            }
        }
    }

    fn castles(&self, king: usize, out: &mut Vec<Move>) {
        let (home, first) = if self.white { (60, 0) } else { (4, 2) };
        let safe = |k: usize| !self.attacked(k, !self.white);
        let empty = |k: usize| self.squares[k] == EMPTY;
        if king != home || !(self.castling[first] || self.castling[first + 1]) || !safe(king) {
            return;
        }
        let rook = if self.white { b'R' } else { b'r' };
        let mut add = |to| out.push(Move { from: king, to, promotion: None });
        if self.castling[first] && self.squares[king + 3] == rook && empty(king + 1) && empty(king + 2) && safe(king + 1) {
            add(king + 2);
        }
        if self.castling[first + 1]
            && self.squares[king - 4] == rook
            && (1..4).all(|k| empty(king - k))
            && safe(king - 1)
        {
            add(king - 2);
        }
    }

    /// The position after a move (one of `moves`).
    pub fn after(&self, m: Move) -> Position {
        let mut next = self.clone();
        let piece = self.squares[m.from];
        let pawn = piece.eq_ignore_ascii_case(&b'p');
        next.squares[m.from] = EMPTY;
        next.squares[m.to] = match m.promotion {
            Some(p) if self.white => p.to_ascii_uppercase(),
            Some(p) => p,
            None => piece,
        };
        if pawn && self.en_passant == Some(m.to) {
            // the pawn taken stands beside where this one came from
            next.squares[m.from / 8 * 8 + m.to % 8] = EMPTY;
        }
        if piece.eq_ignore_ascii_case(&b'k') && m.from.abs_diff(m.to) == 2 {
            let (rook, lands) = if m.to > m.from { (m.to + 1, m.to - 1) } else { (m.to - 2, m.to + 1) };
            next.squares[lands] = self.squares[rook];
            next.squares[rook] = EMPTY;
        }
        next.en_passant = (pawn && m.from.abs_diff(m.to) == 16).then_some((m.from + m.to) / 2);
        // a king or rook that moved, or a rook taken in its corner
        for (right, squares) in [[60, 63], [60, 56], [4, 7], [4, 0]].iter().enumerate() {
            if squares.contains(&m.from) || squares.contains(&m.to) {
                next.castling[right] = false;
            }
        }
        next.white = !self.white;
        next
    }
}

// ---------------------------------------------------------------- puzzles

#[derive(Deserialize)]
pub struct Puzzle {
    pub fen: String,
    /// The other side's move first, then the player's and the other side's in turn; the player's is last.
    pub moves: Vec<String>,
}

/// What the screen shows after `at` of a puzzle's moves.
#[derive(Serialize)]
pub struct View {
    /// 64 letters, a8 to h1: white in capitals, `.` empty.
    squares: String,
    white: bool,
    /// The legal moves of the side to move.
    moves: Vec<String>,
    /// The square of the king in check.
    check: Option<usize>,
    /// The last move's two squares.
    last: Option<[usize; 2]>,
}

#[derive(Serialize)]
pub struct Judged {
    right: bool,
    solved: bool,
    /// The board after the move, right or not.
    view: View,
}

fn view(p: &Position, last: Option<Move>) -> View {
    View {
        squares: p.squares.iter().map(|&b| b as char).collect(),
        white: p.white,
        moves: p.moves().iter().map(Move::text).collect(),
        check: p.check().then(|| p.king(p.white)),
        last: last.map(|m| [m.from, m.to]),
    }
}

fn legal(p: &Position, text: &str) -> Option<Move> {
    let m = Move::parse(text)?;
    p.moves().contains(&m).then_some(m)
}

/// The position after `at` moves of the puzzle, and the last of them.
fn reach(puzzle: &Puzzle, at: usize) -> Result<(Position, Option<Move>), String> {
    let mut p = Position::parse(&puzzle.fen).ok_or("bad `fen`")?;
    let mut last = None;
    for text in puzzle.moves.get(..at).ok_or("`at` is past the puzzle's moves")? {
        let m = legal(&p, text).ok_or_else(|| format!("`{text}` is not legal there"))?;
        p = p.after(m);
        last = Some(m);
    }
    Ok((p, last))
}

pub fn view_at(puzzle: &Puzzle, at: usize) -> Result<View, String> {
    let (p, last) = reach(puzzle, at)?;
    Ok(view(&p, last))
}

/// The player's move after `at` moves of the puzzle: right when it is the puzzle's, or mates another way.
pub fn play(puzzle: &Puzzle, at: usize, text: &str) -> Result<Judged, String> {
    let (p, _) = reach(puzzle, at)?;
    let expected = puzzle.moves.get(at).ok_or("the puzzle is solved already")?;
    let m = legal(&p, text).ok_or_else(|| format!("`{text}` is not legal there"))?;
    let view = view(&p.after(m), Some(m));
    let mates = view.moves.is_empty() && view.check.is_some();
    let right = mates || text == expected;
    Ok(Judged { right, solved: right && (mates || at + 1 == puzzle.moves.len()), view })
}

// ---------------------------------------------------------------- the rating

/// Where a new player starts.
pub const START: u32 = 800;

/// The player's rating after a puzzle (Elo's rule): big steps for the first puzzles, to find their level fast,
/// then smaller ones.
pub fn rated(rating: u32, played: u32, puzzle: u32, won: bool) -> u32 {
    let expected = 1.0 / (1.0 + 10f64.powf((puzzle as f64 - rating as f64) / 400.0));
    let step = (160.0 / (1.0 + played as f64 / 8.0)).max(24.0);
    let change = step * (if won { 1.0 } else { 0.0 } - expected);
    (rating as f64 + change).round().clamp(400.0, 3200.0) as u32
}
