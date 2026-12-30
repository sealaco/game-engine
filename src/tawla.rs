//! Tawla, the backgammon played in Lebanon (Frangieh), for two: hit a lone checker and it goes to the bar, where it must
//! enter before anything else moves; two checkers shut a point; doubles are played four times; both dice must be played
//! if they can be, else the larger one; once all 15 are home they bear off. No cube. A game won while the loser has
//! borne off none (a gammon) counts 2, else 1; a match runs to 1, 3 or 5 points. The dice come from the seed and the
//! number of turns played, so two phones holding the same moves hold the same dice.
//!
//! A player's own numbering is used by every step: 24 down to 1 is the way round, 25 the bar and 0 off the board. The
//! board itself is kept by absolute point (player 0's numbering): positive for player 0, negative for player 1.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

const BAR: u8 = 25;
const CHECKERS: u8 = 15;
const GAMMON: u8 = 2;
/// Match lengths a game may be set to.
const MATCHES: [u8; 3] = [1, 3, 5];
/// The first position, in a player's own numbering: (point, checkers).
const START: [(u8, i8); 4] = [(24, 2), (13, 5), (8, 3), (6, 5)];
const DICE_SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

/// The checkers on the board, on the bar and borne off.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Board {
    pub pts: [i8; 24],
    pub bar: [u8; 2],
    pub off: [u8; 2],
}

/// The game of one match as both phones keep it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct State {
    pub seed: u64,
    /// Who played first in game 0; the games after alternate.
    pub first: u8,
    /// Points that win the match.
    pub to: u8,
    /// Games finished.
    pub game: u8,
    pub score: [u8; 2],
    /// Turns played in the match (passes too): the dice are made from it.
    pub turns: u32,
    pub turn: u8,
    /// The turn's dice, 0 and 0 once the match is over.
    pub dice: [u8; 2],
    pub board: Board,
    /// Who has won the match.
    pub winner: Option<u8>,
    /// The game before: who won it and for how many points.
    pub last: Option<Won>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Won {
    pub by: u8,
    pub points: u8,
}

/// One die played: a checker from a point to another, in the mover's numbering.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Step {
    pub from: u8,
    pub to: u8,
    pub die: u8,
}

/// A turn: the steps of its dice (none when none can be played).
pub type Move = Vec<Step>;

#[derive(Serialize)]
pub struct Choice {
    #[serde(flatten)]
    pub step: Step,
    /// It sends a lone checker of the other to the bar.
    pub hit: bool,
}

/// What a screen needs while a turn is made (the turn's whole state is in `State`).
#[derive(Serialize)]
pub struct View {
    /// The board after the steps given.
    pub board: Board,
    /// Each step that may come next, for any checker.
    pub steps: Vec<Choice>,
    /// The steps given make a whole turn: `play` takes them.
    pub done: bool,
    /// No step can be played at all: the turn is passed with an empty move.
    pub pass: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// A checker moved (`hit`: it sent one to the bar); `board` is the board after it.
    Step { from: u8, to: u8, die: u8, hit: bool, player: u8, board: Board },
    Pass { player: u8 },
    /// A game ended; the next one (or the end of the match) follows in the state.
    Game { by: u8, points: u8, board: Board },
}

#[derive(Serialize)]
pub struct Played {
    pub state: State,
    pub events: Vec<Event>,
}

impl Board {
    pub fn start() -> Board {
        let mut pts = [0; 24];
        for (q, n) in START {
            pts[usize::from(q) - 1] = n;
            pts[24 - usize::from(q)] = -n;
        }
        Board { pts, bar: [0; 2], off: [0; 2] }
    }

    /// The array place of player `p`'s own point `q`, and the sign that counts his checkers up.
    fn at(p: usize, q: u8) -> (usize, i8) {
        if p == 0 { (usize::from(q) - 1, 1) } else { (24 - usize::from(q), -1) }
    }

    /// Player `p`'s checkers on his own point `q`.
    fn mine(&self, p: usize, q: u8) -> u8 {
        let (k, sign) = Self::at(p, q);
        (self.pts[k] * sign).max(0) as u8
    }

    /// The other's checkers on `p`'s own point `q`.
    fn theirs(&self, p: usize, q: u8) -> u8 {
        let (k, sign) = Self::at(p, q);
        (-self.pts[k] * sign).max(0) as u8
    }

    /// Every step player `p` may make with one die, whatever else the turn holds.
    fn steps(&self, p: usize, die: u8) -> Vec<Step> {
        let step = |from, to| Step { from, to, die };
        let open = |q| self.theirs(p, q) < 2;
        if self.bar[p] > 0 {
            return if open(BAR - die) { vec![step(BAR, BAR - die)] } else { vec![] };
        }
        let home = (7..=24).all(|q| self.mine(p, q) == 0);
        let top = (1..=24).rev().find(|&q| self.mine(p, q) > 0);
        (1..=24)
            .rev()
            .filter(|&from| self.mine(p, from) > 0)
            .filter_map(|from| {
                if die < from {
                    open(from - die).then(|| step(from, from - die))
                } else {
                    // off the board: with the exact die, or a larger one from the farthest checker
                    (home && (die == from || Some(from) == top)).then(|| step(from, 0))
                }
            })
            .collect()
    }

    /// Whether `s` sends a lone checker to the bar.
    fn hits(&self, p: usize, s: Step) -> bool {
        s.to > 0 && self.theirs(p, s.to) == 1
    }

    fn apply(&mut self, p: usize, s: Step) {
        if s.from == BAR {
            self.bar[p] -= 1;
        } else {
            let (k, sign) = Self::at(p, s.from);
            self.pts[k] -= sign;
        }
        if s.to == 0 {
            self.off[p] += 1;
            return;
        }
        let (k, sign) = Self::at(p, s.to);
        if self.hits(p, s) {
            self.pts[k] = 0;
            self.bar[1 - p] += 1;
        }
        self.pts[k] += sign;
    }
}

/// Every turn the rules allow with `dice`: the most dice played, and of a single die the larger.
fn turns(board: &Board, p: usize, dice: [u8; 2]) -> Vec<Move> {
    fn walk(b: &Board, p: usize, left: &[u8], so_far: &mut Move, out: &mut Vec<Move>) {
        let steps = match left.first() {
            Some(&die) if b.off[p] < CHECKERS => b.steps(p, die),
            _ => vec![],
        };
        if steps.is_empty() {
            out.push(so_far.clone());
        }
        for s in steps {
            let mut next = b.clone();
            next.apply(p, s);
            so_far.push(s);
            walk(&next, p, &left[1..], so_far, out);
            so_far.pop();
        }
    }
    let orders: Vec<Vec<u8>> = if dice[0] == dice[1] { vec![vec![dice[0]; 4]] } else { vec![dice.to_vec(), vec![dice[1], dice[0]]] };
    let mut all = vec![];
    for order in orders {
        walk(board, p, &order, &mut vec![], &mut all);
    }
    all.sort();
    all.dedup();
    let most = all.iter().map(Vec::len).max().unwrap_or(0);
    all.retain(|t| t.len() == most);
    let larger = dice[0].max(dice[1]);
    if most == 1 && all.iter().any(|t| t[0].die == larger) {
        all.retain(|t| t[0].die == larger);
    }
    all
}

/// The two dice of the turn after `turns` turns.
fn roll(seed: u64, turns: u32) -> [u8; 2] {
    let mut rng = Rng::new(seed ^ u64::from(turns).wrapping_mul(DICE_SPREAD));
    [rng.below(6) as u8 + 1, rng.below(6) as u8 + 1]
}

/// A match to `to` points (1, 3 or 5) from `seed`; `first` (0 or 1) plays first, and the games after it alternate.
pub fn start(seed: u64, first: u8, to: u8) -> Result<State, String> {
    if !MATCHES.contains(&to) || first > 1 {
        return Err("`to` is 1, 3 or 5 and `first` 0 or 1".into());
    }
    // a seed JSON can carry whole: a number past 2^53 changes on its way through a phone's JavaScript
    let seed = seed & ((1 << 53) - 1);
    Ok(State { seed, first, to, game: 0, score: [0; 2], turns: 0, turn: first, dice: roll(seed, 0), board: Board::start(), winner: None, last: None })
}

pub fn view(s: &State, so_far: &[Step]) -> Result<View, String> {
    let p = usize::from(s.turn);
    let mut board = s.board.clone();
    let mut steps = vec![];
    let (mut done, mut pass) = (true, false);
    if s.winner.is_none() {
        let live: Vec<Move> = turns(&s.board, p, s.dice).into_iter().filter(|t| t.starts_with(so_far)).collect();
        if live.is_empty() {
            return Err("`steps` are the start of a turn the rules allow".into());
        }
        for &step in so_far {
            board.apply(p, step);
        }
        let mut next: Vec<Step> = live.iter().filter_map(|t| t.get(so_far.len()).copied()).collect();
        next.sort();
        next.dedup();
        steps = next.into_iter().map(|step| Choice { step, hit: board.hits(p, step) }).collect();
        done = live.iter().any(|t| t.len() == so_far.len());
        pass = done && so_far.is_empty();
    }
    Ok(View { board, steps, done, pass })
}

/// The match after `player` plays `mv` (a turn `view` allows), and what happened.
pub fn play(s: &State, player: u8, mv: &[Step]) -> Result<Played, String> {
    if s.winner.is_some() {
        return Err("the match is over".into());
    }
    if player != s.turn {
        return Err("it is the other player's turn".into());
    }
    let p = usize::from(player);
    if !turns(&s.board, p, s.dice).iter().any(|t| t == mv) {
        return Err("`move` is a whole turn the rules allow".into());
    }
    let mut next = s.clone();
    let mut events = vec![];
    for &step in mv {
        let hit = next.board.hits(p, step);
        next.board.apply(p, step);
        events.push(Event::Step { from: step.from, to: step.to, die: step.die, hit, player, board: next.board.clone() });
    }
    if mv.is_empty() {
        events.push(Event::Pass { player });
    }
    next.turns += 1;
    if next.board.off[p] == CHECKERS {
        let points = if next.board.off[1 - p] == 0 { GAMMON } else { 1 };
        events.push(Event::Game { by: player, points, board: next.board.clone() });
        next.score[p] += points;
        next.last = Some(Won { by: player, points });
        next.game += 1;
        if next.score[p] >= next.to {
            next.winner = Some(player);
            next.dice = [0, 0];
        } else {
            next.board = Board::start();
            next.turn = s.first ^ (next.game & 1);
            next.dice = roll(s.seed, next.turns);
        }
    } else {
        next.turn = 1 - player;
        next.dice = roll(s.seed, next.turns);
    }
    Ok(Played { state: next, events })
}
