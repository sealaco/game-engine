//! Go: Black plays first and takes the marked white stones in a given number of moves, whatever White answers.
//! Holds the rules (taking, no suicide, ko) and a full search of each answer, so a move is right when it still takes
//! them in time. A board is a bit a point, row by row from the top left, 8 × 8 at most.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Board {
    pub size: u8,
    pub black: u64,
    pub white: u64,
    /// The point that can't be played now: a stone was just taken there and would be put straight back.
    pub ko: Option<u8>,
}

/// The points of a bit set.
pub fn points(mut set: u64) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        let next = (set != 0).then(|| set.trailing_zeros() as u8);
        set &= set.wrapping_sub(1);
        next
    })
}

impl Board {
    pub fn all(&self) -> u64 {
        u64::MAX >> (64 - self.size as u32 * self.size as u32)
    }

    pub fn empty(&self) -> u64 {
        self.all() & !(self.black | self.white)
    }

    /// The points beside those of `set`.
    pub fn beside(&self, set: u64) -> u64 {
        let n = self.size as u32;
        let left = (0..n).fold(0, |m, r| m | 1 << (r * n));
        let right = left << (n - 1);
        ((set & !right) << 1 | (set & !left) >> 1 | set << n | set >> n) & self.all() & !set
    }

    /// The stones joined to the point `at`, all of one colour.
    pub fn chain(&self, at: u8) -> u64 {
        let own = if self.black >> at & 1 == 1 { self.black } else { self.white };
        let mut chain = 1 << at & own;
        loop {
            let more = chain | self.beside(chain) & own;
            if more == chain {
                return chain;
            }
            chain = more;
        }
    }

    pub fn liberties(&self, chain: u64) -> u64 {
        self.beside(chain) & self.empty()
    }

    /// The board after a stone at `at`, and the stones it took; none when the rules forbid it.
    pub fn play(&self, at: u8, black: bool) -> Option<(Board, u64)> {
        let stone = 1u64 << at;
        if self.empty() & stone == 0 || self.ko == Some(at) {
            return None;
        }
        let mut next = Board { ko: None, ..*self };
        let (own, other) = if black { (&mut next.black, &mut next.white) } else { (&mut next.white, &mut next.black) };
        *own |= stone;
        let near = *other;
        let mut taken = 0;
        for k in points(next.beside(stone) & near) {
            let chain = next.chain(k);
            if taken & chain == 0 && next.liberties(chain) == 0 {
                taken |= chain;
            }
        }
        if black {
            next.white &= !taken;
        } else {
            next.black &= !taken;
        }
        let chain = next.chain(at);
        let free = next.liberties(chain);
        if free == 0 {
            return None;
        }
        if taken.count_ones() == 1 && chain == stone && free == taken {
            next.ko = Some(taken.trailing_zeros() as u8);
        }
        Some((next, taken))
    }
}

/// Whether Black can take the white stones at `target`, searched to the end. White may answer a ko at once, so what
/// it finds never rests on a ko.
#[derive(Default)]
pub struct Search {
    seen: HashMap<(Board, u8, u8, bool), bool>,
}

impl Search {
    /// Black to move, with `left` moves.
    pub fn takes(&mut self, b: Board, target: u8, left: u8) -> bool {
        let chain = b.chain(target);
        let free = b.liberties(chain);
        if free.count_ones() > left as u32 {
            return false;
        }
        if free.count_ones() == 1 {
            return b.play(free.trailing_zeros() as u8, true).is_some();
        }
        if let Some(&known) = self.seen.get(&(b, target, left, true)) {
            return known;
        }
        // with a liberty for each move left, every move must fill one
        let rest = if free.count_ones() < left as u32 { b.empty() & !free } else { 0 };
        let found = points(free).chain(points(rest)).any(|at| self.works(b, target, left, at));
        self.seen.insert((b, target, left, true), found);
        found
    }

    /// Black's stone at `at`, the first of `left` moves, still takes them.
    pub fn works(&mut self, b: Board, target: u8, left: u8, at: u8) -> bool {
        b.play(at, true).is_some_and(|(next, _)| self.holds(next, target, left - 1))
    }

    /// White to move: whatever it plays, Black still takes them in `left` moves (or has).
    fn holds(&mut self, b: Board, target: u8, left: u8) -> bool {
        if b.white >> target & 1 == 0 {
            return true;
        }
        if b.liberties(b.chain(target)).count_ones() > left as u32 {
            return false;
        }
        if let Some(&known) = self.seen.get(&(b, target, left, false)) {
            return known;
        }
        let b = Board { ko: None, ..b };
        let holds = self.takes(b, target, left)
            && points(b.empty()).all(|at| b.play(at, false).is_none_or(|(next, _)| self.takes(next, target, left)));
        self.seen.insert((b, target, left, false), holds);
        holds
    }

    /// Black's moves to take them, `most` at most, at its best.
    pub fn fewest(&mut self, b: Board, target: u8, most: u8) -> Option<u8> {
        (1..=most).find(|&left| self.takes(b, target, left))
    }

    /// White's best answer: the one that holds out longest, then the one that leaves the stones most liberties.
    /// None when it has nothing better than to pass.
    pub fn answer(&mut self, b: Board, target: u8, left: u8) -> Option<u8> {
        let mut best = None;
        for at in points(b.empty()) {
            let Some((next, taken)) = b.play(at, false) else { continue };
            let lasts = self.fewest(next, target, left).unwrap_or(left + 1);
            let free = next.liberties(next.chain(target)).count_ones();
            let worth = (lasts, free, taken.count_ones());
            if best.is_none_or(|(_, w)| worth > w) {
                best = Some((at, worth));
            }
        }
        best.map(|(at, _)| at)
    }
}

// ---------------------------------------------------------------- what the screen asks

#[derive(Serialize, Deserialize, Clone)]
pub struct Puzzle {
    pub size: u8,
    /// Row by row: `.` empty, `b` black, `w` white.
    pub stones: String,
    /// The point that can't be played now.
    #[serde(default)]
    pub ko: Option<u8>,
    /// One of the white stones to take.
    pub target: u8,
    /// Black's moves left.
    pub left: u8,
}

/// What a stone of the player's did.
#[derive(Serialize)]
pub struct Played {
    /// The rules allow it.
    legal: bool,
    /// It still takes the stones in time.
    right: bool,
    solved: bool,
    /// The board after it.
    stones: String,
    /// White's answer, and the board after that; none when solved, or when White passes.
    answer: Option<u8>,
    next: Puzzle,
}

impl Puzzle {
    pub fn board(&self) -> Result<Board, String> {
        let n = self.size as usize * self.size as usize;
        let set = |stone| self.stones.bytes().enumerate().filter(|&(_, s)| s == stone).fold(0, |m, (k, _)| m | 1u64 << k);
        if !(2..=8).contains(&self.size) || self.stones.len() != n || self.left > 6 {
            return Err("stones is size × size (2 to 8), with 6 moves left at most".into());
        }
        let b = Board { size: self.size, black: set(b'b'), white: set(b'w'), ko: self.ko };
        if self.target as usize >= n || b.white >> self.target & 1 == 0 || self.left == 0 {
            return Err("target is a white stone, with a move left to take it".into());
        }
        Ok(b)
    }

    pub fn of(b: Board, target: u8, left: u8) -> Puzzle {
        let stone = |k: u8| if b.black >> k & 1 == 1 { 'b' } else if b.white >> k & 1 == 1 { 'w' } else { '.' };
        Puzzle { size: b.size, stones: (0..b.size * b.size).map(stone).collect(), ko: b.ko, target, left }
    }
}

pub fn play(p: &Puzzle, at: u8) -> Result<Played, String> {
    let b = p.board()?;
    if at >= p.size * p.size {
        return Err("`at` is a point of the board".into());
    }
    let mut search = Search::default();
    let Some((after, _)) = b.play(at, true) else {
        return Ok(Played { legal: false, right: false, solved: false, stones: p.stones.clone(), answer: None, next: p.clone() });
    };
    let solved = after.white >> p.target & 1 == 0;
    let right = solved || search.works(b, p.target, p.left, at);
    let answer = if right && !solved { search.answer(after, p.target, p.left - 1) } else { None };
    let next = answer.map_or(Board { ko: None, ..after }, |k| after.play(k, false).unwrap().0);
    Ok(Played {
        legal: true,
        right,
        solved,
        stones: Puzzle::of(after, p.target, 0).stones,
        answer,
        next: if right { Puzzle::of(next, p.target, p.left - 1) } else { p.clone() },
    })
}

/// A right point to play.
pub fn hint(p: &Puzzle) -> Result<Option<u8>, String> {
    let b = p.board()?;
    let mut search = Search::default();
    Ok(points(b.empty()).find(|&at| search.works(b, p.target, p.left, at)))
}

/// Stars for a solve: each wrong move or hint costs one.
pub fn stars(misses: u32) -> u8 {
    3 - misses.min(2) as u8
}
