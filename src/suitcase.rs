//! Suitcase: pack things into an upright case seen from the front. A thing is dropped in at a column (some turn a quarter) and
//! falls straight down until it rests on the floor or on another thing. It must stay inside the case (the lid has to close),
//! and nothing may rest on a fragile thing. Every thing must be in. Any packing that keeps the rules wins.
//!
//! What makes it a puzzle is that few packings do: a thing can't be slid under another, so the order matters, and a fragile
//! thing must end up with nothing above it. Levels are made from a packing found by dropping things at random, kept when a
//! few simple players (biggest first, tray order, random drops) mostly fail at it: the harder the level, the fewer succeed.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// What a thing is: the squares it covers (x across, y down) turned upright, whether nothing may rest on it, and whether it
/// may turn a quarter (a bottle must stand, a book may lie). The order is the pictures': compass, books, camera, binoculars,
/// vase, boots, hat, duck, radio, teapot.
pub struct Kind {
    pub cells: &'static [[usize; 2]],
    pub fragile: bool,
    pub turns: bool,
}

const SQUARE: &[[usize; 2]] = &[[0, 0], [1, 0], [0, 1], [1, 1]];
pub const KINDS: [Kind; 10] = [
    Kind { cells: &[[0, 0]], fragile: true, turns: false },
    Kind { cells: &[[0, 0], [1, 0]], fragile: false, turns: true },
    Kind { cells: &[[0, 0], [1, 0]], fragile: true, turns: false },
    Kind { cells: &[[0, 0], [1, 0], [2, 0]], fragile: false, turns: true },
    Kind { cells: &[[0, 0], [0, 1], [0, 2]], fragile: true, turns: false },
    Kind { cells: &[[0, 0], [0, 1], [0, 2], [1, 2]], fragile: false, turns: false },
    Kind { cells: &[[1, 0], [0, 1], [1, 1], [2, 1]], fragile: false, turns: false },
    Kind { cells: SQUARE, fragile: false, turns: false },
    Kind { cells: &[[0, 0], [1, 0], [2, 0], [0, 1], [1, 1], [2, 1]], fragile: false, turns: false },
    Kind { cells: SQUARE, fragile: true, turns: false },
];

/// A thing put in the case: which (an index into `things`), turned how (0 or 1 quarter), its left column and where it came to rest.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Put {
    pub thing: usize,
    pub turn: usize,
    pub x: usize,
    pub y: usize,
}

pub struct Puzzle {
    pub w: usize,
    pub h: usize,
    /// The kind of each thing, in the order of the tray.
    pub things: Vec<usize>,
    /// A packing that keeps the rules, in an order they can be dropped in.
    pub solution: Vec<Put>,
}

/// The squares of a kind turned `turn` quarters (all rest in a box from 0,0).
pub fn shape(kind: usize, turn: usize) -> Vec<[usize; 2]> {
    let cells = KINDS[kind].cells;
    if turn % 2 == 0 || !KINDS[kind].turns {
        return cells.to_vec();
    }
    let low = cells.iter().map(|c| c[1]).max().unwrap_or(0);
    cells.iter().map(|c| [low - c[1], c[0]]).collect()
}

fn width(cells: &[[usize; 2]]) -> usize {
    cells.iter().map(|c| c[0]).max().map_or(0, |m| m + 1)
}

fn height(cells: &[[usize; 2]]) -> usize {
    cells.iter().map(|c| c[1]).max().map_or(0, |m| m + 1)
}

/// Why a thing can't be dropped there.
#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Refusal {
    /// It is in the case already, or isn't a thing of this level.
    Placed,
    /// It doesn't turn.
    Turn,
    /// It would stick out at the side.
    Beside,
    /// It would stick out of the top: the lid wouldn't close.
    Lid,
    /// It would rest on something fragile.
    Fragile,
}

/// Who holds each square (the index of the thing), row by row.
fn owners(p: &Puzzle, puts: &[Put]) -> Vec<Option<usize>> {
    let mut grid = vec![None; p.w * p.h];
    for put in puts {
        for c in shape(p.things[put.thing], put.turn) {
            grid[(put.y + c[1]) * p.w + put.x + c[0]] = Some(put.thing);
        }
    }
    grid
}

/// Where a thing of these `cells` dropped at column `x` comes to rest (its top row), or `Lid`.
fn fall(p: &Puzzle, grid: &[Option<usize>], cells: &[[usize; 2]], x: usize) -> Result<usize, Refusal> {
    let free = |y: i64| {
        cells.iter().all(|c| {
            let row = y + c[1] as i64;
            row < 0 || (row < p.h as i64 && grid[row as usize * p.w + x + c[0]].is_none())
        })
    };
    let mut y = -(height(cells) as i64);
    while free(y + 1) {
        y += 1;
    }
    usize::try_from(y).map_err(|_| Refusal::Lid)
}

fn drop_into(p: &Puzzle, puts: &[Put], grid: &[Option<usize>], thing: usize, turn: usize, x: usize) -> Result<usize, Refusal> {
    let Some(&kind) = p.things.get(thing) else { return Err(Refusal::Placed) };
    if puts.iter().any(|u| u.thing == thing) {
        return Err(Refusal::Placed);
    }
    if turn > 1 || (turn == 1 && !KINDS[kind].turns) {
        return Err(Refusal::Turn);
    }
    let cells = shape(kind, turn);
    if x + width(&cells) > p.w {
        return Err(Refusal::Beside);
    }
    let y = fall(p, grid, &cells, x)?;
    let on_fragile = cells.iter().any(|c| {
        let below = (y + c[1] + 1 < p.h).then(|| grid[(y + c[1] + 1) * p.w + x + c[0]]).flatten();
        below.is_some_and(|o| KINDS[p.things[o]].fragile)
    });
    if on_fragile { Err(Refusal::Fragile) } else { Ok(y) }
}

/// Drop `thing` (turned `turn` quarters) at column `x` into a case holding `puts`: the row it rests at, or why not.
pub fn drop(p: &Puzzle, puts: &[Put], thing: usize, turn: usize, x: usize) -> Result<usize, Refusal> {
    drop_into(p, puts, &owners(p, puts), thing, turn, x)
}

#[derive(Serialize)]
pub struct Check {
    /// Every thing came to rest where it is said to (the puts are a game that could be played).
    pub valid: bool,
    /// Every thing is in.
    pub solved: bool,
    /// For each put: nothing rests on it, so it may be taken out.
    pub free: Vec<bool>,
}

/// What a game stands at: `puts` in the order they were dropped.
pub fn check(p: &Puzzle, puts: &[Put]) -> Check {
    let mut played: Vec<Put> = vec![];
    let mut valid = true;
    for put in puts {
        if drop(p, &played, put.thing, put.turn, put.x) != Ok(put.y) {
            valid = false;
            break;
        }
        played.push(*put);
    }
    let grid = owners(p, if valid { puts } else { &[] });
    let free = puts
        .iter()
        .map(|put| {
            shape(p.things.get(put.thing).copied().unwrap_or(0), put.turn)
                .iter()
                .all(|c| put.y + c[1] == 0 || grid.get((put.y + c[1] - 1) * p.w + put.x + c[0]).copied().flatten().is_none_or(|o| o == put.thing))
        })
        .collect();
    Check { solved: valid && puts.len() == p.things.len(), valid, free }
}

// ---------------------------------------------------------------- packings

/// A thing in a packing: its kind, turn and top-left square.
#[derive(Clone, Copy)]
struct Piece {
    kind: usize,
    turn: usize,
    x: usize,
    y: usize,
}

const EMPTY: usize = usize::MAX;
/// Room left spare in a search (held by nothing that can be placed).
const SPARE: usize = EMPTY - 1;

/// Who holds each square of a packing (a piece index, or `EMPTY`).
fn packed(w: usize, h: usize, pieces: &[Piece]) -> Vec<usize> {
    let mut grid = vec![EMPTY; w * h];
    for (i, q) in pieces.iter().enumerate() {
        for c in shape(q.kind, q.turn) {
            grid[(q.y + c[1]) * w + q.x + c[0]] = i;
        }
    }
    grid
}

/// An order in which the pieces can be dropped to make this packing, or none: each must rest on something and none on a fragile
/// thing, and a piece can't be dropped past one already below it, so those below come first (and two that hold each other
/// can't be dropped at all).
fn order(w: usize, h: usize, pieces: &[Piece]) -> Option<Vec<usize>> {
    let grid = packed(w, h, pieces);
    let n = pieces.len();
    let (mut after, mut held) = (vec![vec![]; n], vec![false; n]);
    for x in 0..w {
        for y in 0..h {
            let a = grid[y * w + x];
            if a == EMPTY {
                continue;
            }
            let below = grid.get((y + 1) * w + x).copied().filter(|_| y + 1 < h);
            match below {
                None => held[a] = true,
                Some(b) if b != EMPTY && b != a => {
                    held[a] = true;
                    if KINDS[pieces[b].kind].fragile {
                        return None;
                    }
                }
                _ => {}
            }
            for y2 in y + 1..h {
                let b = grid[y2 * w + x];
                if b != EMPTY && b != a {
                    after[b].push(a);
                }
            }
        }
    }
    if held.contains(&false) {
        return None;
    }
    let mut waiting = vec![0; n];
    for next in after.iter().flatten() {
        waiting[*next] += 1;
    }
    let mut ready: Vec<usize> = (0..n).filter(|&i| waiting[i] == 0).collect();
    let mut out = vec![];
    while let Some(a) = ready.pop() {
        out.push(a);
        for &b in &after[a] {
            waiting[b] -= 1;
            if waiting[b] == 0 {
                ready.push(b);
            }
        }
    }
    (out.len() == n).then_some(out)
}

/// Every way to fill the squares left (the first empty one covered each time, or left as spare room while `spare` lasts) by
/// the kinds still to place, until a packing that can be dropped is found (or `visits` run out).
struct Search {
    w: usize,
    h: usize,
    visits: usize,
}

impl Search {
    fn run(&mut self, grid: &mut Vec<usize>, pieces: &mut Vec<Piece>, left: &mut [usize; KINDS.len()], spare: usize) -> Option<(Vec<Piece>, Vec<usize>)> {
        if self.visits == 0 {
            return None;
        }
        self.visits -= 1;
        let Some(first) = grid.iter().position(|&c| c == EMPTY) else {
            return order(self.w, self.h, pieces).map(|o| (pieces.clone(), o));
        };
        let (fx, fy) = (first % self.w, first / self.w);
        for kind in 0..KINDS.len() {
            for turn in 0..if KINDS[kind].turns { 2 } else { 1 } {
                if left[kind] == 0 {
                    break;
                }
                let cells = shape(kind, turn);
                // the first square of a piece, reading row by row, sits on the first empty square
                let top = cells.iter().min_by_key(|c| (c[1], c[0])).copied().unwrap_or([0, 0]);
                let (Some(x), Some(y)) = (fx.checked_sub(top[0]), fy.checked_sub(top[1])) else { continue };
                if x + width(&cells) > self.w || y + height(&cells) > self.h || cells.iter().any(|c| grid[(y + c[1]) * self.w + x + c[0]] != EMPTY) {
                    continue;
                }
                let id = pieces.len();
                for c in &cells {
                    grid[(y + c[1]) * self.w + x + c[0]] = id;
                }
                left[kind] -= 1;
                pieces.push(Piece { kind, turn, x, y });
                let on_fragile = cells.iter().any(|c| (y + c[1] + 1 < self.h) && matches!(grid[(y + c[1] + 1) * self.w + x + c[0]], b if b < SPARE && b != id && KINDS[pieces[b].kind].fragile));
                let found = if on_fragile { None } else { self.run(grid, pieces, left, spare) };
                pieces.pop();
                left[kind] += 1;
                for c in &cells {
                    grid[(y + c[1]) * self.w + x + c[0]] = EMPTY;
                }
                if found.is_some() {
                    return found;
                }
            }
        }
        if spare > 0 {
            grid[first] = SPARE;
            let found = self.run(grid, pieces, left, spare - 1);
            grid[first] = EMPTY;
            return found;
        }
        None
    }
}

/// Complete the packing of the things not yet in: `puts` stay where they are, the rest are found (`pieces` with the order
/// to drop them in), or none if they can't be placed (or the search gave up).
fn complete(p: &Puzzle, puts: &[Put]) -> Option<(Vec<Piece>, Vec<usize>)> {
    let mut pieces: Vec<Piece> = puts.iter().map(|u| Piece { kind: p.things[u.thing], turn: u.turn, x: u.x, y: u.y }).collect();
    let mut grid = packed(p.w, p.h, &pieces);
    let mut left = [0; KINDS.len()];
    for &k in &p.things {
        left[k] += 1;
    }
    for q in &pieces {
        left[q.kind] -= 1;
    }
    let area: usize = p.things.iter().map(|&k| KINDS[k].cells.len()).sum();
    let mut search = Search { w: p.w, h: p.h, visits: SEARCH_VISITS };
    search.run(&mut grid, &mut pieces, &mut left, p.w * p.h - area)
}

/// Squares of a packing a search may look at before it gives up.
const SEARCH_VISITS: usize = 400_000;

#[derive(Serialize)]
pub struct Hint {
    /// The next thing of a packing that still works from here, and where it goes.
    #[serde(rename = "put")]
    pub next: Option<Put>,
    /// The squares of that packing that rest on it.
    pub carries: Vec<[usize; 2]>,
    /// When no packing works from here: a thing to take out (one with nothing on it) so that one does.
    pub take: Option<usize>,
}

/// A hint for a game standing at `puts` (a valid one).
pub fn hint(p: &Puzzle, puts: &[Put]) -> Hint {
    let free = check(p, puts).free;
    let whole = |from: &[Put]| complete(p, from);
    if let Some((pieces, order)) = whole(puts) {
        let placed = puts.len();
        let Some(&at) = order.iter().find(|&&i| i >= placed) else { return Hint { next: None, carries: vec![], take: None } };
        let q = pieces[at];
        let taken: Vec<usize> = puts.iter().map(|u| u.thing).collect();
        let thing = (0..p.things.len()).find(|t| p.things[*t] == q.kind && !taken.contains(t)).unwrap_or(0);
        let grid = packed(p.w, p.h, &pieces);
        let mut carries: Vec<[usize; 2]> = vec![];
        for c in shape(q.kind, q.turn) {
            let (cx, cy) = (q.x + c[0], q.y + c[1]);
            if cy > 0 && grid[(cy - 1) * p.w + cx] != EMPTY && grid[(cy - 1) * p.w + cx] != at && !carries.contains(&[cx, cy - 1]) {
                carries.push([cx, cy - 1]);
            }
        }
        return Hint { next: Some(Put { thing, turn: q.turn, x: q.x, y: q.y }), carries, take: None };
    }
    // stuck: the latest thing that can come out and leaves a way on, else the latest that can come out
    let latest = (0..puts.len()).rev().filter(|&i| free[i]);
    let mut first = None;
    for i in latest {
        first.get_or_insert(i);
        let rest: Vec<Put> = puts.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, u)| *u).collect();
        if whole(&rest).is_some() {
            return Hint { next: None, carries: vec![], take: Some(puts[i].thing) };
        }
    }
    Hint { next: None, carries: vec![], take: first.map(|i| puts[i].thing) }
}

// ---------------------------------------------------------------- levels

/// How the simple players do, 0 to 1: biggest thing first and lowest and leftmost that fits, the tray in order the same way,
/// and drops at random (the share of `TRIES` that pack everything).
pub struct Players {
    pub biggest: bool,
    pub tray: bool,
    pub random: f64,
}

const TRIES: usize = 300;

/// A player's whole game: the things in `order`, each put where `choose` picks among the drops that are allowed.
fn play(p: &Puzzle, order: &[usize], mut choose: impl FnMut(&[(usize, usize, usize)]) -> usize) -> bool {
    let mut puts: Vec<Put> = vec![];
    for &thing in order {
        let grid = owners(p, &puts);
        let kind = p.things[thing];
        let mut moves = vec![];
        for turn in 0..if KINDS[kind].turns { 2 } else { 1 } {
            for x in 0..p.w {
                if let Ok(y) = drop_into(p, &puts, &grid, thing, turn, x) {
                    moves.push((turn, x, y));
                }
            }
        }
        if moves.is_empty() {
            return false;
        }
        let (turn, x, y) = moves[choose(&moves)];
        puts.push(Put { thing, turn, x, y });
    }
    true
}

pub fn players(p: &Puzzle, seed: u64) -> Players {
    let mut rng = Rng::new(seed);
    let area = |t: usize| KINDS[p.things[t]].cells.len();
    let lowest = |m: &[(usize, usize, usize)]| (0..m.len()).max_by_key(|&i| (m[i].2, usize::MAX - m[i].1, usize::MAX - m[i].0)).unwrap_or(0);
    let mut big: Vec<usize> = (0..p.things.len()).collect();
    big.sort_by_key(|&t| usize::MAX - area(t));
    let tray: Vec<usize> = (0..p.things.len()).collect();
    let mut won = 0;
    for _ in 0..TRIES {
        let mut order = tray.clone();
        rng.shuffle(&mut order);
        // the picks are made first, so the closure doesn't borrow `rng` twice
        let picks: Vec<usize> = (0..order.len()).map(|_| rng.below(1 << 20)).collect();
        let mut n = 0;
        won += play(p, &order, |m| {
            n += 1;
            picks[n - 1] % m.len()
        }) as usize;
    }
    Players { biggest: play(p, &big, lowest), tray: play(p, &tray, lowest), random: won as f64 / TRIES as f64 }
}

/// What a level asks: the case, spare squares, the fewest fragile things, and the share of random games that should pack it.
struct Spec {
    w: usize,
    h: usize,
    spare: usize,
    fragile: usize,
    rate: f64,
}

/// The cases, smallest first, and the level each is used from.
const CASES: [(u32, usize, usize); 8] = [(1, 3, 2), (3, 3, 3), (8, 4, 3), (16, 4, 4), (30, 5, 4), (46, 5, 5), (64, 6, 5), (82, 6, 6)];

fn spec(level: u32) -> Spec {
    let (_, w, h) = *CASES.iter().rev().find(|c| c.0 <= level).unwrap_or(&CASES[0]);
    let step = f64::from(level - 1) / 99.0;
    // levels 1 to 3 almost always pack, level 20 about one game in five, the hardest under one in fifty
    let rate = if level <= 3 { 0.9 } else { 0.2 * (0.012_f64 / 0.2).powf((f64::from(level) - 20.0).max(-16.0) / 80.0) };
    Spec { w, h, spare: if level <= 3 { 2 } else { 1 + usize::from(level >= 35) + usize::from(level >= 70) }, fragile: if level < 2 { 0 } else if step < 0.4 { 1 } else { 2 }, rate }
}

/// Empty squares a drop leaves shut in under the thing (no later drop can reach them).
fn shut_in(p: &Puzzle, grid: &[Option<usize>], cells: &[[usize; 2]], x: usize, y: usize) -> usize {
    (0..width(cells))
        .map(|dx| {
            let bottom = cells.iter().filter(|c| c[0] == dx).map(|c| y + c[1]).max().unwrap_or(0);
            (bottom + 1..p.h).take_while(|&row| grid[row * p.w + x + dx].is_none()).count()
        })
        .sum()
}

/// A packing made by dropping things at random, each where it shuts in no room (until only spare room is left), and the
/// order they were dropped in.
fn random_packing(rng: &mut Rng, s: &Spec) -> Option<Puzzle> {
    let mut p = Puzzle { w: s.w, h: s.h, things: vec![], solution: vec![] };
    let mut left = s.w * s.h;
    while left > s.spare {
        let grid = owners(&p, &p.solution);
        let thing = p.things.len();
        let mut options = vec![];
        for kind in 0..KINDS.len() {
            if p.things.iter().filter(|&&k| k == kind).count() >= 2 || KINDS[kind].cells.len() > left {
                continue;
            }
            p.things.push(kind);
            for turn in 0..if KINDS[kind].turns { 2 } else { 1 } {
                for x in 0..s.w {
                    if let Ok(y) = drop_into(&p, &p.solution, &grid, thing, turn, x) {
                        if shut_in(&p, &grid, &shape(kind, turn), x, y) == 0 {
                            options.push(Put { thing: kind, turn, x, y });
                        }
                    }
                }
            }
            p.things.pop();
        }
        if options.is_empty() {
            break;
        }
        let pick = *rng.pick(&options);
        left -= KINDS[pick.thing].cells.len();
        p.things.push(pick.thing);
        p.solution.push(Put { thing, ..pick });
    }
    let fragile = p.things.iter().filter(|&&k| KINDS[k].fragile).count();
    if left > s.spare || fragile < s.fragile || p.things.len() < 3 {
        return None;
    }
    // the tray holds the things by kind: renumber them, the solution keeping its order
    let mut kinds = p.things.clone();
    kinds.sort_unstable();
    let mut used = vec![false; kinds.len()];
    for put in &mut p.solution {
        let kind = p.things[put.thing];
        let thing = (0..kinds.len()).find(|&t| kinds[t] == kind && !used[t])?;
        used[thing] = true;
        put.thing = thing;
    }
    p.things = kinds;
    Some(p)
}

/// A level's packing and the seconds a good player takes. Only the first levels let the simple players pack it.
pub fn level(level: u32) -> (Puzzle, u32) {
    let s = spec(level);
    let mut rng = Rng::for_level("suitcase", level);
    let mut best: Option<(f64, Puzzle)> = None;
    for _ in 0..ATTEMPTS {
        let Some(p) = random_packing(&mut rng, &s) else { continue };
        let found = players(&p, rng.next_u64());
        let off = (found.random.max(0.001) / s.rate).ln().abs();
        let naive = found.biggest || found.tray;
        if (level > 3 && naive) || best.as_ref().is_some_and(|b| b.0 <= off) {
            continue;
        }
        best = Some((off, p));
        // within a factor of two of what the level asks
        if off < std::f64::consts::LN_2 {
            break;
        }
    }
    let p = best.map(|b| b.1).unwrap_or_else(|| Puzzle { w: 1, h: 1, things: vec![0], solution: vec![Put { thing: 0, turn: 0, x: 0, y: 0 }] });
    let par = 15 + 10 * p.things.len() as u32;
    (p, par)
}

/// Packings tried for a level.
const ATTEMPTS: usize = 20_000;
