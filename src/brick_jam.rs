//! Brick Jam: coloured bricks in a framed board. One drag is one move: the brick follows the
//! finger anywhere it can go, cell by cell up, down, left or right over free cells, never over
//! another brick, ice or the frame (an arrow brick only along its arrow). Against the frame where
//! the first gate on that side spanning it is open and of its colour, it may go on out. A frozen
//! gate stays shut, and an ice block stays put, until its number of layers are out; a stacked
//! brick leaves its top layer and stays where it left it as the brick below. Clear every layer.
//!
//! Boards are built backwards from the empty board (bricks come in through the gates, then move
//! about), so a way out always exists; a search over moves finds the fewest.

use crate::arrow_escape::Dir;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// The longest board side, the most bricks, ice blocks and gates a board holds, the colours.
pub const MAX_SIDE: usize = 8;
pub const MAX_BRICKS: usize = 20;
pub const MAX_ICE: usize = 8;
pub const MAX_GATES: usize = 16;
pub const COLORS: u8 = 8;
/// States `solve` may keep by default (making a board keeps to its own budget).
pub const CAP: usize = 60_000;

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
/// The first column's cells: a cell (and a place, a brick's top-left cell) is bit r × 8 + c.
const COL0: u64 = 0x0101_0101_0101_0101;

/// The way an arrow brick moves: along its row (↔) or its column (↕).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Across,
    Down,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brick {
    /// Its top-left cell, rows and columns from 0, and its size.
    pub r: usize,
    pub c: usize,
    pub h: usize,
    pub w: usize,
    /// Its colour (the bottom layer's, when stacked).
    pub color: u8,
    /// The layer on top, when stacked: its colour is the brick's colour until it leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<u8>,
    /// An arrow brick moves only this way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<Axis>,
    /// Out of the board.
    #[serde(default, skip_serializing_if = "is_false")]
    pub gone: bool,
}

/// A gate in the frame: the rest of the frame is wall.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    /// The side of the frame it is on.
    pub side: Dir,
    /// Its first cell along that side (a column on the top and bottom, a row on the left and
    /// right), and how many cells it spans.
    pub at: usize,
    pub len: usize,
    pub color: u8,
    /// Shut (a wall) until this many layers are out; 0 is open from the start.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub frozen: u32,
}

/// An ice block: a wall inside the board until `melt` layers are out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ice {
    pub r: usize,
    pub c: usize,
    pub h: usize,
    pub w: usize,
    pub melt: u32,
}

/// What does not move: the size, the gates and the ice.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
    pub gates: Vec<Gate>,
    pub ice: Vec<Ice>,
}

/// One move, one drag: brick `brick` to the place `to`, or on out of the board from the place
/// `out`. A place is where the brick's top-left cell is: row × cols + column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, try_from = "Drop")]
pub enum Move {
    To { brick: usize, to: usize },
    Out { brick: usize, out: usize },
}

/// A move as it comes in: one of `to` and `out`, nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drop {
    brick: usize,
    to: Option<usize>,
    out: Option<usize>,
}

impl TryFrom<Drop> for Move {
    type Error = &'static str;

    fn try_from(d: Drop) -> Result<Move, Self::Error> {
        match (d.to, d.out) {
            (Some(to), None) => Ok(Move::To { brick: d.brick, to }),
            (None, Some(out)) => Ok(Move::Out {
                brick: d.brick,
                out,
            }),
            _ => Err("a move is {brick, to: place} or {brick, out: place}"),
        }
    }
}

fn is_false(v: &bool) -> bool {
    !v
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

// ---------------------------------------------------------------- the rules

fn across(d: Dir) -> bool {
    matches!(d, Dir::Left | Dir::Right)
}

fn may_move(arrow: Option<Axis>, d: Dir) -> bool {
    match arrow {
        None => true,
        Some(Axis::Across) => across(d),
        Some(Axis::Down) => !across(d),
    }
}

/// The cells of a rectangle as bits.
fn rect(r: usize, c: usize, h: usize, w: usize) -> u64 {
    let row = ((1u64 << w) - 1) << c;
    (r..r + h).fold(0, |m, y| m | row << (y * 8))
}

/// The cells a brick shows a side: its columns to the top and bottom, its rows to the sides.
fn span(d: Dir, r: usize, c: usize, h: usize, w: usize) -> (usize, usize) {
    if across(d) { (r, r + h) } else { (c, c + w) }
}

/// Whether a brick at (r, c) is against the frame on side `d`.
fn flush(b: &Board, d: Dir, r: usize, c: usize, h: usize, w: usize) -> bool {
    match d {
        Dir::Up => r == 0,
        Dir::Down => r + h == b.rows,
        Dir::Left => c == 0,
        Dir::Right => c + w == b.cols,
    }
}

/// The gate a brick showing side `d` the cells `lo..hi` meets: the first on that side spanning
/// them all, as La Promo's rules have it.
fn gate_on(b: &Board, d: Dir, (lo, hi): (usize, usize)) -> Option<usize> {
    b.gates
        .iter()
        .position(|g| g.side == d && g.at <= lo && hi <= g.at + g.len)
}

/// The fewest layers out at which that gate lets a layer of `color` through (u32::MAX: never; a
/// gate of another colour is a wall).
fn gate_at(b: &Board, d: Dir, span: (usize, usize), color: u8) -> u32 {
    match gate_on(b, d, span).map(|g| &b.gates[g]) {
        Some(g) if g.color == color => g.frozen,
        _ => u32::MAX,
    }
}

/// The ice still standing with `out` layers out.
fn ice_mask(b: &Board, out: u32) -> u64 {
    b.ice
        .iter()
        .filter(|i| i.melt > out)
        .fold(0, |m, i| m | rect(i.r, i.c, i.h, i.w))
}

/// The cells taken by the bricks on the board (but `skip`) and the ice still standing.
fn taken(b: &Board, bricks: &[Brick], out: u32, skip: usize) -> u64 {
    bricks
        .iter()
        .enumerate()
        .filter(|&(i, x)| i != skip && !x.gone)
        .fold(ice_mask(b, out), |m, (_, x)| m | rect(x.r, x.c, x.h, x.w))
}

fn color_now(x: &Brick) -> u8 {
    x.top.unwrap_or(x.color)
}

/// No place: a bit that is never set.
const NOWHERE: u8 = 0xFF;
/// Moves for a brick that can never leave.
const NEVER: u32 = 1000;

/// A brick's fixed facts at every place it fits.
struct Piece {
    h: usize,
    w: usize,
    arrow: Option<Axis>,
    /// The places it fits inside the board, and its cells at each.
    places: u64,
    cells: [u64; 64],
    /// Its own layer (0) and its top layer (1): the places it can leave from, by the fewest layers
    /// out that open the way.
    doors: [Vec<(u32, u64)>; 2],
    /// The fewest moves it needs, at least: one per layer when each has a way out it can get to
    /// on an empty board (an arrow brick along its line only), else NEVER.
    cost: [[u32; 64]; 2],
}

impl Piece {
    fn new(b: &Board, x: &Brick) -> Box<Piece> {
        let mut p = Box::new(Piece {
            h: x.h,
            w: x.w,
            arrow: x.arrow,
            places: 0,
            cells: [0; 64],
            doors: [vec![], vec![]],
            cost: [[NEVER; 64]; 2],
        });
        let colors = [Some(x.color), x.top];
        for r in 0..=b.rows - x.h {
            for c in 0..=b.cols - x.w {
                let k = r * 8 + c;
                p.places |= 1 << k;
                p.cells[k] = rect(r, c, x.h, x.w);
                for (layer, color) in colors.iter().enumerate() {
                    let Some(color) = *color else { continue };
                    let open = DIRS
                        .into_iter()
                        .filter(|&d| may_move(x.arrow, d) && flush(b, d, r, c, x.h, x.w))
                        .map(|d| gate_at(b, d, span(d, r, c, x.h, x.w), color))
                        .min()
                        .unwrap_or(u32::MAX);
                    if open == u32::MAX {
                        continue;
                    }
                    let doors = &mut p.doors[layer];
                    match doors.iter_mut().find(|e| e.0 == open) {
                        Some(e) => e.1 |= 1 << k,
                        None => doors.push((open, 1 << k)),
                    }
                }
            }
        }
        let has =
            |p: &Piece, layer: usize, line: u64| p.doors[layer].iter().any(|e| e.1 & line != 0);
        for k in (0..64).filter(|&k| p.places >> k & 1 == 1) {
            let line = p.line(k);
            if has(&p, 0, line) {
                p.cost[0][k] = 1;
                if x.top.is_some() && has(&p, 1, line) {
                    p.cost[1][k] = 2;
                }
            }
        }
        p
    }

    /// The places an arrow brick at place `k` can ever be at (its row or column); any other
    /// brick's: every place.
    fn line(&self, k: usize) -> u64 {
        self.places
            & match self.arrow {
                None => u64::MAX,
                Some(Axis::Across) => 0xFF << (k / 8 * 8),
                Some(Axis::Down) => COL0 << (k % 8),
            }
    }

    /// The places one step from the places `m`, each way it may move, on the board.
    fn grow(&self, m: u64) -> u64 {
        let mut g = 0;
        if self.arrow != Some(Axis::Down) {
            g |= (m << 1 & !COL0) | (m >> 1 & !(COL0 << 7));
        }
        if self.arrow != Some(Axis::Across) {
            g |= m << 8 | m >> 8;
        }
        g & self.places
    }

    /// The places where it covers none of the cells `other`.
    fn free(&self, other: u64) -> u64 {
        let row = (0..self.w).fold(0, |m, dx| m | other >> dx);
        let blocked = (0..self.h).fold(0, |m, dy| m | row >> (8 * dy));
        self.places & !blocked
    }

    /// The places it can get to from place `k`, cell by cell, with the cells `other` taken.
    fn reach(&self, k: usize, other: u64) -> u64 {
        let free = self.free(other);
        let mut seen = 1u64 << k;
        loop {
            let next = (seen | self.grow(seen)) & free;
            if next == seen {
                return seen;
            }
            seen = next;
        }
    }

    /// The places a layer (0 its own, 1 its top) can leave from with `out` layers out.
    fn exits(&self, layer: usize, out: u32) -> u64 {
        self.doors[layer]
            .iter()
            .filter(|e| e.0 <= out)
            .fold(0, |m, e| m | e.1)
    }
}

/// A place as the board numbers it (row × cols + column), from the search's r × 8 + c.
fn place(b: &Board, k: usize) -> usize {
    k / 8 * b.cols + k % 8
}

fn places(b: &Board, mut m: u64) -> Vec<usize> {
    let mut list = vec![];
    while m != 0 {
        list.push(place(b, m.trailing_zeros() as usize));
        m &= m - 1;
    }
    list
}

/// Where a brick can go in one move.
#[derive(Serialize, Debug, PartialEq)]
pub struct Reach {
    /// The places it can be dragged to (not its own).
    pub to: Vec<usize>,
    /// The places it can leave from (its own too), the top layer when stacked.
    pub out: Vec<usize>,
}

/// None when there is no such brick on the board.
pub fn reach(b: &Board, bricks: &[Brick], out: u32, i: usize) -> Option<Reach> {
    let x = bricks.get(i).filter(|x| !x.gone)?;
    let p = Piece::new(b, x);
    let here = x.r * 8 + x.c;
    let all = p.reach(here, taken(b, bricks, out, i));
    Some(Reach {
        to: places(b, all & !(1 << here)),
        out: places(b, all & p.exits(x.top.is_some() as usize, out)),
    })
}

/// The board after a move: every brick, how many layers are out, whether this one just left (its
/// top layer, when stacked) and whether the board is clear.
#[derive(Serialize, Debug, PartialEq)]
pub struct Slid {
    pub bricks: Vec<Brick>,
    pub out: u32,
    pub exited: bool,
    pub won: bool,
}

/// A move, or None when it isn't allowed. A brick that leaves keeps the place it left from; a
/// stacked brick loses its top layer there and stays.
pub fn slide(b: &Board, bricks: &[Brick], out: u32, mv: Move) -> Option<Slid> {
    let (i, to, exits) = match mv {
        Move::To { brick, to } => (brick, to, false),
        Move::Out { brick, out } => (brick, out, true),
    };
    let x = bricks.get(i).filter(|x| !x.gone)?;
    let (r, c) = (to / b.cols, to % b.cols);
    if r >= b.rows {
        return None;
    }
    let p = Piece::new(b, x);
    let (k, here) = (r * 8 + c, x.r * 8 + x.c);
    let mut can = p.reach(here, taken(b, bricks, out, i));
    if exits {
        can &= p.exits(x.top.is_some() as usize, out);
    } else {
        can &= !(1 << here);
    }
    if can >> k & 1 == 0 {
        return None;
    }
    let mut next = bricks.to_vec();
    let y = &mut next[i];
    (y.r, y.c) = (r, c);
    if exits {
        if y.top.is_some() {
            y.top = None;
        } else {
            y.gone = true;
        }
    }
    let won = next.iter().all(|x| x.gone);
    Some(Slid {
        bricks: next,
        out: out + exits as u32,
        exited: exits,
        won,
    })
}

/// A board as the rules need it: every brick, gate and ice block inside it, bricks on the board
/// never overlapping each other or standing ice, known colours, sizes within the limits.
pub fn valid(b: &Board, bricks: &[Brick], out: u32) -> bool {
    let inside = |r: usize, c: usize, h: usize, w: usize| {
        r < b.rows && c < b.cols && (1..=b.rows - r).contains(&h) && (1..=b.cols - c).contains(&w)
    };
    let fits = (2..=MAX_SIDE).contains(&b.rows)
        && (2..=MAX_SIDE).contains(&b.cols)
        && bricks.len() <= MAX_BRICKS
        && b.gates.len() <= MAX_GATES
        && b.ice.len() <= MAX_ICE
        && out <= 2 * MAX_BRICKS as u32
        && b.ice.iter().all(|i| inside(i.r, i.c, i.h, i.w))
        && b.gates.iter().all(|g| {
            let long = if across(g.side) { b.rows } else { b.cols };
            (1..=long).contains(&g.len) && g.at <= long - g.len && g.color < COLORS
        })
        && bricks.iter().all(|x| {
            inside(x.r, x.c, x.h, x.w) && x.color < COLORS && x.top.is_none_or(|t| t < COLORS)
        });
    if !fits {
        return false;
    }
    let mut seen = ice_mask(b, out);
    bricks.iter().filter(|x| !x.gone).all(|x| {
        let cells = rect(x.r, x.c, x.h, x.w);
        let clear = seen & cells == 0;
        seen |= cells;
        clear
    })
}

/// Bricks and layers still on the board.
pub fn layers(bricks: &[Brick]) -> u32 {
    bricks
        .iter()
        .filter(|x| !x.gone)
        .map(|x| 1 + x.top.is_some() as u32)
        .sum()
}

// ---------------------------------------------------------------- the search

const GONE: u8 = 0xFF;
const TOPPED: u8 = 0x40;
const PLACE: u8 = 0x3F;

type Key = [u8; MAX_BRICKS];

/// A cheap hash in 32-bit steps (the apps run the engine as plain JS, where 64-bit sums are slow).
#[derive(Default)]
struct KeyHash(u32);

impl Hasher for KeyHash {
    fn write(&mut self, bytes: &[u8]) {
        for w in bytes.chunks(4) {
            let v = w.iter().fold(0u32, |v, &b| v << 8 | b as u32);
            let h = (self.0 ^ v).wrapping_mul(0x9e37_79b1);
            self.0 = h ^ h >> 15;
        }
    }

    fn finish(&self) -> u64 {
        let h = (self.0 ^ self.0 >> 13).wrapping_mul(0x85eb_ca6b);
        (h ^ h >> 16) as u64
    }
}

/// A move in the search's terms: a brick, the place (r × 8 + c) it goes to or leaves from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    brick: u8,
    at: u8,
    out: bool,
}

struct Node {
    key: Key,
    g: u32,
    h: u32,
    parent: u32,
    step: Step,
    /// The brick dragged here, when nothing left after it: dragging it again next is never
    /// needed (it could have gone there at once).
    last: u8,
    shut: bool,
}

struct Search {
    n: usize,
    pieces: Vec<Box<Piece>>,
    /// The ice standing, by layers out.
    ice: Vec<u64>,
    /// Layers out once every layer is.
    total: u32,
    nodes: Vec<Node>,
    seen: HashMap<Key, u32, BuildHasherDefault<KeyHash>>,
    /// The states to look at, by moves so far plus the bound.
    open: Vec<Vec<u32>>,
    cap: usize,
}

impl Search {
    fn out(&self, key: &Key) -> u32 {
        let left: u32 = key[..self.n]
            .iter()
            .filter(|&&v| v != GONE)
            .map(|&v| 1 + (v & TOPPED != 0) as u32)
            .sum();
        self.total - left
    }

    fn ice(&self, out: u32) -> u64 {
        self.ice[(out as usize).min(self.ice.len() - 1)]
    }

    fn occupied(&self, key: &Key) -> u64 {
        (0..self.n).filter(|&i| key[i] != GONE).fold(0, |m, i| {
            m | self.pieces[i].cells[(key[i] & PLACE) as usize]
        })
    }

    /// Every single-layer brick that can leave, leaves: that never costs a way out (its cells
    /// only free up, the count of layers out only grows) and it is one move however late. Returns
    /// how many left, each logged as a move, and whether a stacked brick can leave its top now.
    fn settle(&self, key: &mut Key, mut log: Option<&mut Vec<Step>>) -> (u32, bool) {
        let mut out = self.out(key);
        let mut bricks = self.occupied(key);
        let mut left = 0;
        loop {
            let (mut any, mut top) = (false, false);
            let ice = self.ice(out);
            for i in 0..self.n {
                let v = key[i];
                if v == GONE {
                    continue;
                }
                let (p, k, topped) = (&self.pieces[i], (v & PLACE) as usize, v & TOPPED != 0);
                let doors = p.exits(topped as usize, out);
                if doors == 0 {
                    continue;
                }
                let can = p.reach(k, (bricks ^ p.cells[k]) | ice) & doors;
                if can == 0 {
                    continue;
                }
                if topped {
                    top = true;
                    continue;
                }
                key[i] = GONE;
                bricks ^= p.cells[k];
                out += 1;
                left += 1;
                any = true;
                if let Some(log) = log.as_deref_mut() {
                    log.push(Step {
                        brick: i as u8,
                        at: can.trailing_zeros() as u8,
                        out: true,
                    });
                }
            }
            if !any {
                return (left, top);
            }
        }
    }

    /// The fewest moves the layers left need, at least (NEVER or more: some never can leave): one
    /// each, and one more when none can leave now.
    fn bound(&self, key: &Key, top: bool) -> u32 {
        let on = (0..self.n).filter(|&i| key[i] != GONE);
        let h: u32 = on
            .clone()
            .map(|i| {
                self.pieces[i].cost[(key[i] & TOPPED != 0) as usize][(key[i] & PLACE) as usize]
            })
            .sum();
        h + (on.count() > 0 && !top) as u32
    }

    /// A state reached by a move from `parent`: settled and bounded (`quick` is its bound when
    /// the move can't have let a layer out), and kept when new or reached in fewer moves. False
    /// once the search outgrows its cap.
    fn visit(
        &mut self,
        mut key: Key,
        g: u32,
        quick: Option<u32>,
        parent: usize,
        step: Step,
        last: u8,
    ) -> bool {
        let (g, h, last) = match quick {
            Some(h) => (g, h, last),
            None => {
                let (left, top) = self.settle(&mut key, None);
                let last = if left > 0 { NOWHERE } else { last };
                (g + left, self.bound(&key, top), last)
            }
        };
        if h >= NEVER {
            return true;
        }
        let j = match self.seen.get(&key) {
            Some(&j) if self.nodes[j as usize].g <= g => return true,
            Some(&j) => {
                let node = &mut self.nodes[j as usize];
                (node.g, node.parent, node.step, node.last, node.shut) =
                    (g, parent as u32, step, last, false);
                j
            }
            None => {
                if self.nodes.len() >= self.cap {
                    return false;
                }
                let j = self.nodes.len() as u32;
                self.nodes.push(Node {
                    key,
                    g,
                    h,
                    parent: parent as u32,
                    step,
                    last,
                    shut: false,
                });
                self.seen.insert(key, j);
                j
            }
        };
        let f = (g + h) as usize;
        if self.open.len() <= f {
            self.open.resize(f + 1, vec![]);
        }
        self.open[f].push(j);
        true
    }

    /// Every move from state `j`; false once the search outgrows its cap.
    fn expand(&mut self, j: usize) -> bool {
        let (key, g, h, last) = {
            let node = &self.nodes[j];
            (node.key, node.g, node.h, node.last)
        };
        let out = self.out(&key);
        let ice = self.ice(out);
        let all = self.occupied(&key) | ice;
        // Where each brick can go, and the cells of the places just past (`near`): a move that
        // frees none of a brick's lets it no further. The bound without the one for "none can
        // leave", which a stacked brick that can leave its top takes away.
        let mut reach = [0u64; MAX_BRICKS];
        let mut near = [0u64; MAX_BRICKS];
        let mut base = 0;
        for i in (0..self.n).filter(|&i| key[i] != GONE) {
            let (p, k) = (&self.pieces[i], (key[i] & PLACE) as usize);
            reach[i] = p.reach(k, all ^ p.cells[k]);
            let mut edge = p.grow(reach[i]) & !reach[i];
            while edge != 0 {
                near[i] |= p.cells[edge.trailing_zeros() as usize];
                edge &= edge - 1;
            }
            base += p.cost[(key[i] & TOPPED != 0) as usize][k];
        }
        for i in (0..self.n).filter(|&i| key[i] != GONE) {
            let (k0, topped) = ((key[i] & PLACE) as usize, key[i] & TOPPED);
            let cells0 = self.pieces[i].cells[k0];
            if last != i as u8 {
                let mut to = reach[i] & !(1 << k0);
                while to != 0 {
                    let k = to.trailing_zeros() as usize;
                    to &= to - 1;
                    // Only the bricks it frees cells for may leave now: when none of them is a
                    // single brick, nothing leaves and the bound needs no settling.
                    let freed = cells0 & !self.pieces[i].cells[k];
                    let after = (all & !cells0) | self.pieces[i].cells[k];
                    let mut quick = Some(h);
                    for o in (0..self.n).filter(|&o| o != i && near[o] & freed != 0) {
                        let (p, ko, top) = (
                            &self.pieces[o],
                            (key[o] & PLACE) as usize,
                            key[o] & TOPPED != 0,
                        );
                        let doors = p.exits(top as usize, out);
                        if doors != 0 && p.reach(ko, after ^ p.cells[ko]) & doors != 0 {
                            if !top {
                                quick = None;
                                break;
                            }
                            quick = Some(base);
                        }
                    }
                    let mut child = key;
                    child[i] = k as u8 | topped;
                    let step = Step {
                        brick: i as u8,
                        at: k as u8,
                        out: false,
                    };
                    if !self.visit(child, g + 1, quick, j, step, i as u8) {
                        return false;
                    }
                }
            }
            if topped != 0 {
                let mut doors = reach[i] & self.pieces[i].exits(1, out);
                while doors != 0 {
                    let k = doors.trailing_zeros() as usize;
                    doors &= doors - 1;
                    let mut child = key;
                    child[i] = k as u8;
                    let step = Step {
                        brick: i as u8,
                        at: k as u8,
                        out: true,
                    };
                    if !self.visit(child, g + 1, None, j, step, NOWHERE) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// The fewest moves that clear the board, or None: no way out, or more than `cap` states to
/// search. A* over the bricks' places: every single brick that can leave leaves at once, and the
/// bound counts a move per layer and one more while none can leave.
pub fn solve(b: &Board, bricks: &[Brick], out: u32, cap: usize) -> Option<Vec<Move>> {
    search(b, bricks, out, cap).0
}

/// `solve`, and how many states it kept.
fn search(b: &Board, bricks: &[Brick], out: u32, cap: usize) -> (Option<Vec<Move>>, usize) {
    let n = bricks.len();
    if n > MAX_BRICKS || b.rows > MAX_SIDE || b.cols > MAX_SIDE {
        return (None, 0);
    }
    let total = out + layers(bricks);
    let mut s = Search {
        n,
        pieces: bricks.iter().map(|x| Piece::new(b, x)).collect(),
        ice: (0..=total).map(|o| ice_mask(b, o)).collect(),
        total,
        nodes: vec![],
        seen: HashMap::default(),
        open: vec![],
        cap,
    };
    let mut start: Key = [GONE; MAX_BRICKS];
    for (i, x) in bricks.iter().enumerate() {
        if !x.gone {
            start[i] = (x.r * 8 + x.c) as u8 | if x.top.is_some() { TOPPED } else { 0 };
        }
    }
    let none = Step {
        brick: 0,
        at: 0,
        out: false,
    };
    s.visit(start, 0, None, u32::MAX as usize, none, NOWHERE);
    let mut f = 0;
    let goal = loop {
        while f < s.open.len() && s.open[f].is_empty() {
            f += 1;
        }
        let Some(j) = s.open.get_mut(f).and_then(|o| o.pop()) else {
            return (None, s.nodes.len());
        };
        let j = j as usize;
        if s.nodes[j].shut {
            continue;
        }
        s.nodes[j].shut = true;
        if s.nodes[j].key[..n].iter().all(|&v| v == GONE) {
            break j;
        }
        if !s.expand(j) {
            return (None, s.nodes.len());
        }
    };
    // The moves found, replayed from the start with the bricks that leave on their own.
    let mut path = vec![];
    let mut j = goal;
    while s.nodes[j].parent != u32::MAX {
        path.push(s.nodes[j].step);
        j = s.nodes[j].parent as usize;
    }
    let mut key = start;
    let mut log = vec![];
    s.settle(&mut key, Some(&mut log));
    for step in path.into_iter().rev() {
        let i = step.brick as usize;
        key[i] = step.at | if step.out { 0 } else { key[i] & TOPPED };
        log.push(step);
        s.settle(&mut key, Some(&mut log));
    }
    let moves = log.into_iter().map(|st| as_move(b, st)).collect();
    (Some(moves), s.nodes.len())
}

fn as_move(b: &Board, st: Step) -> Move {
    let (brick, at) = (st.brick as usize, place(b, st.at as usize));
    if st.out {
        Move::Out { brick, out: at }
    } else {
        Move::To { brick, to: at }
    }
}

// ---------------------------------------------------------------- making a board

/// What a level asks for.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub rows: usize,
    pub cols: usize,
    pub colors: usize,
    /// Bricks, and how many of them carry a top layer.
    pub bricks: usize,
    pub stacks: usize,
    /// Arrow bricks, frozen gates and ice blocks.
    pub arrows: usize,
    pub frozen: usize,
    pub ice: usize,
    /// Moves mixed in while building, per layer.
    pub shuffle: f64,
    /// The moves aimed for beyond one per layer, fewest to most.
    pub extra: (usize, usize),
    /// Bricks 3 and 4 long too.
    pub big: bool,
}

/// Brick sizes (rows, columns) and how often each comes.
const SMALL: [(usize, usize, usize); 6] = [
    (1, 1, 1),
    (1, 2, 4),
    (2, 1, 4),
    (2, 2, 3),
    (1, 3, 2),
    (3, 1, 2),
];
const BIG: [(usize, usize, usize); 4] = [(2, 3, 2), (3, 2, 2), (2, 4, 1), (4, 2, 1)];

fn shape(rng: &mut Rng, big: bool, fit: impl Fn(usize, usize) -> bool) -> Option<(usize, usize)> {
    let all: Vec<_> = SMALL
        .iter()
        .chain(if big { &BIG[..] } else { &[] })
        .filter(|&&(h, w, _)| fit(h, w))
        .collect();
    let mut x = rng.below(all.iter().map(|s| s.2).sum::<usize>().max(1));
    for &&(h, w, often) in &all {
        if x < often {
            return Some((h, w));
        }
        x -= often;
    }
    None
}

/// One or two gates per colour, on the emptier sides, never touching.
fn make_gates(rng: &mut Rng, s: &Spec, palette: &[u8]) -> Option<Vec<Gate>> {
    let mut gates: Vec<Gate> = vec![];
    for &color in palette {
        let count = 1 + (rng.unit() < 0.45) as usize;
        for _ in 0..count {
            for _ in 0..40 {
                let (a, b) = (DIRS[rng.below(4)], DIRS[rng.below(4)]);
                let on = |d: Dir| gates.iter().filter(|g| g.side == d).count();
                let side = if on(a) <= on(b) { a } else { b };
                let long = if across(side) { s.rows } else { s.cols };
                let len = match rng.below(10) {
                    0 => 1,
                    1..=5 => 2,
                    6..=8 => 3,
                    _ => 3 + s.big as usize,
                }
                .min(long - 1);
                let at = rng.below(long - len + 1);
                if !gates
                    .iter()
                    .any(|g| g.side == side && at < g.at + g.len + 1 && g.at < at + len + 1)
                {
                    gates.push(Gate {
                        side,
                        at,
                        len,
                        color,
                        frozen: 0,
                    });
                    break;
                }
            }
        }
        if !gates.iter().any(|g| g.color == color) {
            return None;
        }
    }
    Some(gates)
}

/// The places a brick reaches from place `k` (r × 8 + c) with the cells `other` taken, nearest
/// first, and for each the place it came from.
fn tree(p: &Piece, k: usize, other: u64) -> (Vec<usize>, [u8; 64]) {
    let free = p.free(other);
    let mut from = [NOWHERE; 64];
    from[k] = k as u8;
    let mut order = vec![k];
    let mut at = 0;
    while at < order.len() {
        let k = order[at];
        at += 1;
        let mut next = p.grow(1 << k) & free;
        while next != 0 {
            let n = next.trailing_zeros() as usize;
            next &= next - 1;
            if from[n] == NOWHERE {
                from[n] = k as u8;
                order.push(n);
            }
        }
    }
    (order, from)
}

/// The way from place `end` back to the start of `tree`'s search, place by place.
fn way(from: &[u8; 64], end: usize) -> Vec<u8> {
    let mut path = vec![end as u8];
    let mut k = end;
    while from[k] as usize != k {
        k = from[k] as usize;
        path.push(k as u8);
    }
    path
}

/// A move made while building, forward: the step and the places its brick goes through.
type Drag = (Step, Vec<u8>);

/// A board built backwards and the moves (forward) that clear it.
struct Built {
    board: Board,
    bricks: Vec<Brick>,
    moves: Vec<Drag>,
}

/// A place from a tree's places, far ones more often: forward, the brick comes from there.
fn pick(rng: &mut Rng, order: &[usize], far: f64) -> usize {
    if rng.unit() < far {
        let end = order.len() - 1 - rng.below(order.len().min(3));
        order[end]
    } else {
        order[rng.below(order.len())]
    }
}

/// Backwards, a brick comes in through a gate and goes somewhere it can get to (forward: one drag
/// takes it from there out through that gate). `arrow`: it is an arrow brick, along the gate's way.
fn add_brick(
    rng: &mut Rng,
    b: &Board,
    bricks: &mut Vec<Brick>,
    back: &mut Vec<Drag>,
    big: bool,
    arrow: bool,
) -> bool {
    let t = taken(b, bricks, 0, usize::MAX);
    for _ in 0..40 {
        let g = &b.gates[rng.below(b.gates.len())];
        let side = g.side;
        let fit = |h: usize, w: usize| {
            h <= b.rows && w <= b.cols && (if across(side) { h } else { w }) <= g.len
        };
        let Some((h, w)) = shape(rng, big, fit) else {
            continue;
        };
        let off = g.at + rng.below(g.len - if across(side) { h } else { w } + 1);
        let (r, c) = match side {
            Dir::Up => (0, off),
            Dir::Down => (b.rows - h, off),
            Dir::Left => (off, 0),
            Dir::Right => (off, b.cols - w),
        };
        if rect(r, c, h, w) & t != 0 {
            continue;
        }
        let mut x = Brick {
            r,
            c,
            h,
            w,
            color: g.color,
            top: None,
            arrow: arrow.then_some(if across(side) {
                Axis::Across
            } else {
                Axis::Down
            }),
            gone: false,
        };
        let k = r * 8 + c;
        let (order, from) = tree(&Piece::new(b, &x), k, t);
        let at = pick(rng, &order, 0.6);
        back.push((
            Step {
                brick: bricks.len() as u8,
                at: k as u8,
                out: true,
            },
            way(&from, at),
        ));
        (x.r, x.c) = (at / 8, at % 8);
        bricks.push(x);
        return true;
    }
    false
}

/// Backwards, a top layer comes in through a gate onto a brick that got against the frame there
/// (forward: the stack leaves its top there, then the brick below goes back).
fn add_top(rng: &mut Rng, b: &Board, bricks: &mut [Brick], back: &mut Vec<Drag>) -> bool {
    let mut options = vec![];
    for (i, x) in bricks.iter().enumerate() {
        if x.top.is_some() {
            continue;
        }
        let p = Piece::new(b, x);
        let here = x.r * 8 + x.c;
        let mut can = p.reach(here, taken(b, bricks, 0, i));
        while can != 0 {
            let k = can.trailing_zeros() as usize;
            can &= can - 1;
            let (r, c) = (k / 8, k % 8);
            for d in DIRS {
                if !may_move(x.arrow, d) || !flush(b, d, r, c, x.h, x.w) {
                    continue;
                }
                if let Some(g) = gate_on(b, d, span(d, r, c, x.h, x.w)) {
                    if b.gates[g].color != x.color {
                        options.push((i, k, b.gates[g].color, x.h * x.w > 1));
                    }
                }
            }
        }
    }
    // A top on a brick of two cells or more shows best.
    if options.iter().any(|o| o.3) {
        options.retain(|o| o.3);
    }
    if options.is_empty() {
        return false;
    }
    let (i, k, color, _) = options[rng.below(options.len())];
    let t = taken(b, bricks, 0, i);
    let here = bricks[i].r * 8 + bricks[i].c;
    if k != here {
        let (_, from) = tree(&Piece::new(b, &bricks[i]), k, t);
        let path = way(&from, here);
        back.push((
            Step {
                brick: i as u8,
                at: here as u8,
                out: false,
            },
            path.into_iter().rev().collect(),
        ));
    }
    bricks[i].top = Some(color);
    let (order, from) = tree(&Piece::new(b, &bricks[i]), k, t);
    let at = if rng.unit() < 0.4 {
        k
    } else {
        pick(rng, &order, 0.5)
    };
    back.push((
        Step {
            brick: i as u8,
            at: k as u8,
            out: true,
        },
        way(&from, at),
    ));
    (bricks[i].r, bricks[i].c) = (at / 8, at % 8);
    true
}

/// The layers left once every brick that can leave has (a stacked one its top, staying where it
/// left it), over and over: what the board keeps in until something moves aside.
fn kept(pieces: &[Box<Piece>], bricks: &[Brick]) -> u32 {
    let mut at: Vec<_> = bricks
        .iter()
        .map(|x| (x.r * 8 + x.c, x.top.is_some() as usize, !x.gone))
        .collect();
    let mut taken = pieces
        .iter()
        .zip(&at)
        .fold(0, |m, (p, a)| if a.2 { m | p.cells[a.0] } else { m });
    loop {
        let mut any = false;
        for (p, (k, layer, on)) in pieces.iter().zip(at.iter_mut()) {
            if !*on {
                continue;
            }
            let can = p.reach(*k, taken ^ p.cells[*k]) & p.exits(*layer, u32::MAX);
            if can == 0 {
                continue;
            }
            any = true;
            taken ^= p.cells[*k];
            if *layer == 1 {
                (*k, *layer) = (can.trailing_zeros() as usize, 0);
                taken |= p.cells[*k];
            } else {
                *on = false;
            }
        }
        if !any {
            return at.iter().filter(|a| a.2).map(|a| 1 + a.1 as u32).sum();
        }
    }
}

/// A brick and a place it can get to: of the moves tried (every one when `tries` is 0), one that
/// keeps the most in.
fn pick_move(
    rng: &mut Rng,
    b: &Board,
    pieces: &[Box<Piece>],
    bricks: &mut [Brick],
    tries: usize,
) -> Option<(usize, usize)> {
    let mut best: Option<(u32, usize, usize)> = None;
    let mut ties = 0;
    let mut consider = |rng: &mut Rng, bricks: &mut [Brick], i: usize, at: usize| {
        let here = (bricks[i].r, bricks[i].c);
        (bricks[i].r, bricks[i].c) = (at / 8, at % 8);
        let score = kept(pieces, bricks);
        (bricks[i].r, bricks[i].c) = here;
        match best {
            Some((s, _, _)) if s > score => {}
            Some((s, _, _)) if s == score => {
                ties += 1;
                if rng.below(ties + 1) == 0 {
                    best = Some((score, i, at));
                }
            }
            _ => {
                ties = 0;
                best = Some((score, i, at));
            }
        }
    };
    for t in 0..if tries == 0 { bricks.len() } else { tries } {
        let i = if tries == 0 {
            t
        } else {
            rng.below(bricks.len())
        };
        if bricks[i].gone {
            continue;
        }
        let here = bricks[i].r * 8 + bricks[i].c;
        let mut to = pieces[i].reach(here, taken(b, bricks, 0, i)) & !(1 << here);
        if tries > 0 && to != 0 {
            for _ in 0..rng.below(to.count_ones() as usize) {
                to &= to - 1;
            }
            to &= to.wrapping_neg();
        }
        while to != 0 {
            let at = to.trailing_zeros() as usize;
            to &= to - 1;
            consider(rng, bricks, i, at);
        }
    }
    best.map(|(_, i, at)| (i, at))
}

/// Backwards, a brick goes somewhere else it can get to (forward: it goes back).
fn add_move(
    rng: &mut Rng,
    b: &Board,
    pieces: &[Box<Piece>],
    bricks: &mut [Brick],
    back: &mut Vec<Drag>,
) {
    let Some((i, at)) = pick_move(rng, b, pieces, bricks, 0) else {
        return;
    };
    let here = bricks[i].r * 8 + bricks[i].c;
    let (_, from) = tree(&pieces[i], here, taken(b, bricks, 0, i));
    back.push((
        Step {
            brick: i as u8,
            at: here as u8,
            out: false,
        },
        way(&from, at),
    ));
    (bricks[i].r, bricks[i].c) = (at / 8, at % 8);
}

fn build(rng: &mut Rng, s: &Spec, shuffle: f64) -> Option<Built> {
    let mut palette: Vec<u8> = (0..COLORS).collect();
    rng.shuffle(&mut palette);
    palette.truncate(s.colors);
    let b = Board {
        rows: s.rows,
        cols: s.cols,
        gates: make_gates(rng, s, &palette)?,
        ice: vec![],
    };
    let mut bricks: Vec<Brick> = vec![];
    let mut pieces: Vec<Box<Piece>> = vec![];
    let mut back = vec![];
    let (mut news, mut tops, mut arrows) = (s.bricks, s.stacks, s.arrows.min(s.bricks));
    while news + tops > 0 {
        let top = tops > 0 && (news == 0 || rng.below(news + tops) < tops);
        if top && add_top(rng, &b, &mut bricks, &mut back) {
            tops -= 1;
            pieces = bricks.iter().map(|x| Piece::new(&b, x)).collect();
        } else if news > 0 {
            let arrow = rng.below(news) < arrows;
            if !add_brick(rng, &b, &mut bricks, &mut back, s.big, arrow) {
                return None;
            }
            pieces.push(Piece::new(&b, bricks.last().unwrap()));
            news -= 1;
            arrows -= arrow as usize;
        } else {
            return None;
        }
        let moves = shuffle.floor() as usize + (rng.unit() < shuffle.fract()) as usize;
        for _ in 0..moves {
            add_move(rng, &b, &pieces, &mut bricks, &mut back);
        }
    }
    back.reverse();
    Some(Built {
        board: b,
        bricks,
        moves: back,
    })
}

/// Frozen gates and ice that the built moves still get past: a gate first used with n layers out
/// may stay frozen until n; cells free until n layers are out may be ice melting at n. False when
/// the level's wants can't be met.
fn decorate(rng: &mut Rng, s: &Spec, m: &mut Built) -> bool {
    let b = &m.board;
    let total = layers(&m.bricks);
    let mut first = vec![u32::MAX; b.gates.len()];
    let mut touch = [u32::MAX; 64];
    let mut mark = |cells: u64, out: u32| {
        for (k, t) in touch.iter_mut().enumerate() {
            if cells >> k & 1 == 1 {
                *t = (*t).min(out);
            }
        }
    };
    let (mut bricks, mut out) = (m.bricks.clone(), 0);
    mark(taken(b, &bricks, 0, usize::MAX), 0);
    for (st, path) in &m.moves {
        let x = &mut bricks[st.brick as usize];
        for &k in path {
            let k = k as usize;
            mark(rect(k / 8, k % 8, x.h, x.w), out);
        }
        let k = st.at as usize;
        (x.r, x.c) = (k / 8, k % 8);
        if st.out {
            for d in DIRS {
                if may_move(x.arrow, d) && flush(b, d, x.r, x.c, x.h, x.w) {
                    if let Some(g) = gate_on(b, d, span(d, x.r, x.c, x.h, x.w)) {
                        if b.gates[g].color == color_now(x) {
                            first[g] = first[g].min(out);
                        }
                    }
                }
            }
            if x.top.is_some() {
                x.top = None;
            } else {
                x.gone = true;
            }
            out += 1;
        }
    }

    let mut late: Vec<usize> = (0..first.len())
        .filter(|&g| first[g] >= 2 && first[g] != u32::MAX)
        .collect();
    rng.shuffle(&mut late);
    for &g in late.iter().take(s.frozen) {
        m.board.gates[g].frozen = first[g];
    }
    let mut ice: Vec<Ice> = vec![];
    for _ in 0..s.ice {
        let mut spots = vec![];
        for &(h, w) in &[(1, 1), (1, 2), (2, 1), (2, 2), (1, 3), (3, 1)] {
            for r in 0..=m.board.rows.saturating_sub(h) {
                for c in 0..=m.board.cols.saturating_sub(w) {
                    let cells = rect(r, c, h, w);
                    let melt = (0..64)
                        .filter(|k| cells >> k & 1 == 1)
                        .map(|k| touch[k])
                        .min()
                        .unwrap();
                    if melt >= 2 && ice.iter().all(|i| rect(i.r, i.c, i.h, i.w) & cells == 0) {
                        spots.push(Ice { r, c, h, w, melt });
                    }
                }
            }
        }
        // Ice the built moves wait for first; ice they never meet melts somewhere on the way.
        if spots.iter().any(|i| i.melt < total) {
            spots.retain(|i| i.melt < total);
        }
        if spots.is_empty() {
            break;
        }
        // Bigger blocks show better: each spot weighed by its area, squared.
        let weight = |i: &Ice| i.h * i.w * i.h * i.w;
        let mut x = rng.below(spots.iter().map(weight).sum());
        let k = spots.iter().position(|i| {
            x < weight(i) || {
                x -= weight(i);
                false
            }
        });
        let mut pick = spots.swap_remove(k.unwrap_or(0));
        if pick.melt >= total {
            pick.melt = 2 + rng.below(total.saturating_sub(2).clamp(1, 5) as usize) as u32;
        }
        ice.push(pick);
    }
    m.board.ice = ice;
    let got = [
        m.bricks.iter().filter(|x| x.arrow.is_some()).count(),
        m.board.gates.iter().filter(|g| g.frozen > 0).count(),
        m.board.ice.len(),
    ];
    if [s.arrows, s.frozen, s.ice]
        .iter()
        .zip(got)
        .any(|(&want, got)| want > 0 && got == 0)
    {
        return false;
    }
    // The built moves still clear the board.
    let (mut bricks, mut out) = (m.bricks.clone(), 0);
    for &(st, _) in &m.moves {
        match slide(&m.board, &bricks, out, as_move(&m.board, st)) {
            Some(next) => (bricks, out) = (next.bricks, next.out),
            None => return false,
        }
    }
    bricks.iter().all(|x| x.gone)
}

/// A board ready to play: its bricks, the fewest moves (`par`) and a way to clear it in them.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub rows: usize,
    pub cols: usize,
    pub gates: Vec<Gate>,
    pub ice: Vec<Ice>,
    pub bricks: Vec<Brick>,
    pub par: usize,
    pub solution: Vec<Move>,
}

/// How much searching making a board may take, in states kept: for each board tried, and in all.
#[derive(Clone, Copy)]
struct Budget {
    boards: usize,
    each: usize,
    all: usize,
    climbs: usize,
}

/// Levels are made ahead; dailies on the phone.
const LEVEL_BUDGET: Budget = Budget {
    boards: 60,
    each: 60_000,
    all: 400_000,
    climbs: 30,
};
const DAILY_BUDGET: Budget = Budget {
    boards: 12,
    each: 10_000,
    all: 25_000,
    climbs: 4,
};

/// Boards built and searched for `s` until one needs the extra moves aimed for (the closest
/// kept), within the budget. A board the search can't finish is passed over; when every one is,
/// the board is built again with no moves mixed in (its search is short).
fn make_board(rng: &mut Rng, s: &Spec, budget: Budget) -> Level {
    let mut best: Option<(usize, Built, Vec<Move>)> = None;
    let miss = |extra: usize| s.extra.0.saturating_sub(extra) * 2 + extra.saturating_sub(s.extra.1);
    let mut spent = 0;
    for _ in 0..budget.boards {
        if spent >= budget.all {
            break;
        }
        let Some(mut m) = build(rng, s, s.shuffle) else {
            continue;
        };
        if !decorate(rng, s, &mut m) {
            continue;
        }
        let (way, used) = search(&m.board, &m.bricks, 0, budget.each.min(budget.all - spent));
        spent += used;
        let Some(way) = way else {
            continue;
        };
        let score = miss(way.len() - layers(&m.bricks) as usize);
        if best.as_ref().is_none_or(|b| score < b.0) {
            best = Some((score, m, way));
        }
        if score == 0 {
            break;
        }
    }
    // Too few moves still: move bricks about on the best board (a move can always be moved back,
    // so a way out stays), keeping each that makes it need more.
    if let Some((score, m, way)) = best.as_mut() {
        let pieces: Vec<_> = m.bricks.iter().map(|x| Piece::new(&m.board, x)).collect();
        let total = layers(&m.bricks) as usize;
        for _ in 0..budget.climbs {
            if *score == 0 || spent >= budget.all || way.len() - total >= s.extra.0 {
                break;
            }
            let mut next = m.bricks.clone();
            let Some((i, at)) = pick_move(rng, &m.board, &pieces, &mut next, 6) else {
                break;
            };
            (next[i].r, next[i].c) = (at / 8, at % 8);
            let (found, used) = search(&m.board, &next, 0, budget.each.min(budget.all - spent));
            spent += used;
            // More moves: kept; as many: kept now and then, to look further.
            if let Some(found) =
                found.filter(|f| f.len() > way.len() || (f.len() == way.len() && rng.unit() < 0.5))
            {
                (*score, m.bricks, *way) = (miss(found.len() - total), next, found);
            }
        }
    }
    let (m, way) = match best {
        Some((_, m, way)) => (m, way),
        None => plain(rng, s),
    };
    Level {
        rows: m.board.rows,
        cols: m.board.cols,
        gates: m.board.gates,
        ice: m.board.ice,
        bricks: m.bricks,
        par: way.len(),
        solution: way,
    }
}

/// The fallback: bricks only, built with no moves mixed in, fewer each time it can't be built.
fn plain(rng: &mut Rng, s: &Spec) -> (Built, Vec<Move>) {
    let mut s = Spec {
        stacks: 0,
        arrows: 0,
        frozen: 0,
        ice: 0,
        ..*s
    };
    loop {
        if let Some(m) = build(rng, &s, 0.0) {
            if let Some(way) = solve(&m.board, &m.bricks, 0, CAP) {
                return (m, way);
            }
        }
        s.bricks = (s.bricks - 1).max(1);
    }
}

// ---------------------------------------------------------------- levels

/// A level's board: 4 × 4 with three bricks and two colours at level 1, up to 8 × 8 with 16
/// bricks and five colours at 50. Arrow bricks come in at 9, frozen gates at 17, ice at 25 and
/// stacked bricks at 35, each one at first, then more.
pub fn level_row(level: u32) -> Spec {
    let l = level.clamp(1, crate::LEVELS) as usize;
    // How far through levels a..=b this one is, as a number from lo to hi.
    let ramp = |a: usize, b: usize, lo: usize, hi: usize| {
        lo + ((hi - lo) * (l.clamp(a, b) - a) + (b - a) / 2) / (b - a)
    };
    let (rows, cols) = match l {
        1..=2 => (4, 4),
        3..=6 => (5, 5),
        7..=20 => (6, 6),
        21..=30 => (7, 6),
        31..=40 => (7, 7),
        41..=45 => (8, 7),
        _ => (8, 8),
    };
    Spec {
        rows,
        cols,
        colors: match l {
            1..=3 => 2,
            4..=16 => 3,
            17..=34 => 4,
            _ => 5,
        },
        bricks: match l {
            1..=8 => ramp(1, 8, 3, 8),
            9..=20 => ramp(9, 20, 7, 10),
            21..=34 => ramp(21, 34, 9, 12),
            _ => ramp(35, 50, 11, 16),
        },
        stacks: if l >= 35 { ramp(35, 50, 1, 3) } else { 0 },
        arrows: match l {
            9..=12 => 1,
            13..=16 => 2,
            17.. => ramp(17, 50, 1, 3),
            _ => 0,
        },
        frozen: match l {
            17..=24 => 1 + (l >= 21) as usize,
            25.. => ramp(25, 50, 1, 2),
            _ => 0,
        },
        ice: match l {
            25..=29 => 1,
            30.. => ramp(30, 50, 1, 3),
            _ => 0,
        },
        shuffle: if l <= 2 { 1.0 } else { 2.0 },
        extra: match l {
            1 => (0, 1),
            2..=8 => (1, 2),
            9..=24 => (2, 3),
            25..=34 => (3, 4),
            _ => (3, 5),
        },
        big: l >= 12,
    }
}

pub fn level(level: u32) -> Level {
    make_board(
        &mut Rng::for_level("brick_jam", level),
        &level_row(level),
        LEVEL_BUDGET,
    )
}

/// The daily board (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make_board(
        &mut Rng::for_level("brick_jam.daily", day),
        &level_row(like),
        DAILY_BUDGET,
    )
}

/// Stars for a board cleared in `moves`: as Tube Sort's, against the fewest moves.
pub fn stars(par: usize, moves: usize) -> u8 {
    crate::tube_sort::stars(par, moves)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Brick Jam: the rules above are the same; the puzzle and the state are La Promo's
// content and state, so a day made by La Promo plays here as it is. A gate's side is 0 up, 1
// right, 2 down, 3 left; a brick's `axis` 0 any way, 1 ↕, 2 ↔; `under` the colour of the layer
// below a stacked brick, else -1; a place is row × cols + column.)

pub mod contract {
    use super::{
        Axis, Board, Brick, Gate, Ice, LEVEL_BUDGET, Move, Spec, layers as layers_of, make_board,
        slide, solve as search, valid,
    };
    use crate::arrow_escape::Dir;
    use crate::game::{Game, Moved, Step, floor, issue, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};

    /// The least time a person takes a drag (La Promo's `MS_PER_MOVE`).
    const MS_PER_MOVE: i64 = 400;
    /// A brick that has left: its place.
    const GONE: i64 = -1;

    /// La Promo's settings the rules and the build read (its points and `par_s` stay with the
    /// caller; `gates` is not read: the engine's own builder gives each colour one or two).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub rows: usize,
        pub cols: usize,
        pub bricks: usize,
        pub colours: usize,
        pub arrows: usize,
        pub frozen_gates: usize,
        pub ice_blocks: usize,
        pub stacks: usize,
        pub extra_moves: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                rows: 7,
                cols: 7,
                bricks: 12,
                colours: 5,
                arrows: 2,
                frozen_gates: 2,
                ice_blocks: 0,
                stacks: 0,
                extra_moves: 1,
            }
        }
    }

    #[derive(Serialize, Deserialize, Clone)]
    pub struct DayGate {
        pub side: usize,
        pub at: usize,
        pub span: usize,
        pub color: u8,
        pub opens: u32,
    }

    #[derive(Serialize, Deserialize, Clone)]
    pub struct DayIce {
        pub row: usize,
        pub col: usize,
        pub h: usize,
        pub w: usize,
        pub melts: u32,
    }

    #[derive(Serialize, Deserialize, Clone)]
    pub struct DayBrick {
        pub row: usize,
        pub col: usize,
        pub h: usize,
        pub w: usize,
        pub color: u8,
        pub under: i64,
        pub axis: usize,
    }

    /// The day's board as La Promo's content has it (`layers`: the bricks and the stacked ones'
    /// tops; `solution`: `[brick, place, 1 when it leaves from there]` moves; `moves` their count;
    /// `fallback` when the build missed the moves asked), with the clock and what the settings
    /// asked (`bricks_asked`, `extra_moves`), for `issues`.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub rows: usize,
        pub cols: usize,
        pub gates: Vec<DayGate>,
        pub ice: Vec<DayIce>,
        pub bricks: Vec<DayBrick>,
        pub layers: u32,
        pub solution: Vec<[usize; 3]>,
        pub moves: usize,
        #[serde(default)]
        pub fallback: bool,
        pub time_limit_s: i64,
        #[serde(default)]
        pub bricks_asked: usize,
        #[serde(default)]
        pub extra_moves: usize,
    }

    /// Where each brick is (a place, or -1 once out), its layers left (0 out, 2 a stacked one with
    /// its top), the drags made, whether it was cleared (and when, on the clock).
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub at: Vec<i64>,
        pub layers: Vec<u32>,
        pub moves: usize,
        pub solved: bool,
        pub finished: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solved_ms: Option<i64>,
    }

    pub struct BrickJam;

    const SIDES: [Dir; 4] = [Dir::Up, Dir::Right, Dir::Down, Dir::Left];

    impl Day {
        fn board(&self) -> Board {
            Board {
                rows: self.rows,
                cols: self.cols,
                gates: self
                    .gates
                    .iter()
                    .map(|g| Gate {
                        side: SIDES[g.side.min(3)],
                        at: g.at,
                        len: g.span,
                        color: g.color,
                        frozen: g.opens,
                    })
                    .collect(),
                ice: self
                    .ice
                    .iter()
                    .map(|i| Ice {
                        r: i.row,
                        c: i.col,
                        h: i.h,
                        w: i.w,
                        melt: i.melts,
                    })
                    .collect(),
            }
        }

        /// The bricks as the rules read them for a state.
        fn bricks(&self, s: &State) -> Vec<Brick> {
            self.bricks
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let stacked = b.under >= 0;
                    let place = if s.at[i] >= 0 {
                        s.at[i] as usize
                    } else {
                        b.row * self.cols + b.col
                    };
                    Brick {
                        r: place / self.cols,
                        c: place % self.cols,
                        h: b.h,
                        w: b.w,
                        color: if stacked { b.under as u8 } else { b.color },
                        top: (stacked && s.layers[i] == 2).then_some(b.color),
                        arrow: match b.axis {
                            1 => Some(Axis::Down),
                            2 => Some(Axis::Across),
                            _ => None,
                        },
                        gone: s.layers[i] == 0,
                    }
                })
                .collect()
        }

        fn layers_out(&self, s: &State) -> u32 {
            self.layers.saturating_sub(s.layers.iter().sum())
        }
    }

    /// Where the bricks start, and each one's layers (2 for a stacked brick).
    fn start_state(d: &Day) -> State {
        State {
            at: d
                .bricks
                .iter()
                .map(|b| (b.row * d.cols + b.col) as i64)
                .collect(),
            layers: d
                .bricks
                .iter()
                .map(|b| 1 + u32::from(b.under >= 0))
                .collect(),
            moves: 0,
            solved: false,
            finished: false,
            solved_ms: None,
        }
    }

    fn numbers(s: &State) -> Value {
        json!({"at": s.at, "layers": s.layers, "moves": s.moves, "solved": s.solved,
               "finished": s.finished})
    }

    /// A move as the phone sends it, `{brick: i, to: k}` or `{brick: i, out: k}`, as the rules'
    /// move; None when it isn't one.
    fn move_of(d: &Day, mv: &Value) -> Option<Move> {
        let given = |key: &str| mv.get(key).filter(|v| !v.is_null());
        let (to, out) = (given("to"), given("out"));
        let i = whole(mv.get("brick"), 0, d.bricks.len() as i64 - 1)? as usize;
        if to.is_some() == out.is_some() {
            return None;
        }
        let k = whole(to.or(out), 0, (d.rows * d.cols) as i64 - 1)? as usize;
        Some(if out.is_some() {
            Move::Out { brick: i, out: k }
        } else {
            Move::To { brick: i, to: k }
        })
    }

    impl Game for BrickJam {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s)
                || !(5..=9).contains(&s.rows)
                || !(5..=8).contains(&s.cols)
                || s.rows > 8
                || !(4..=20).contains(&s.bricks)
                || !(3..=6).contains(&s.colours)
                || s.arrows > 8
                || s.frozen_gates > 4
                || s.ice_blocks > 4
                || s.stacks > 6
                || s.extra_moves > 10
            {
                return Err("rows 5 to 8, cols 5 to 8, bricks 4 to 20, colours 3 to 6, arrows 0 to 8, frozen_gates 0 to 4, ice_blocks 0 to 4, stacks 0 to 6, extra_moves 0 to 10".into());
            }
            let spec = Spec {
                rows: s.rows,
                cols: s.cols,
                colors: s.colours,
                bricks: s.bricks,
                stacks: s.stacks.min(s.bricks),
                arrows: s.arrows.min(s.bricks),
                frozen: s.frozen_gates,
                ice: s.ice_blocks.min(s.bricks),
                shuffle: 2.0,
                extra: (s.extra_moves, s.extra_moves + 2),
                big: true,
            };
            let level = make_board(&mut Rng::new(seed), &spec, LEVEL_BUDGET);
            let side = |d: Dir| SIDES.iter().position(|&x| x == d).unwrap_or(0);
            let layers = layers_of(&level.bricks);
            let extra = level.par.saturating_sub(layers as usize);
            Ok(Day {
                rows: level.rows,
                cols: level.cols,
                gates: level
                    .gates
                    .iter()
                    .map(|g| DayGate {
                        side: side(g.side),
                        at: g.at,
                        span: g.len,
                        color: g.color,
                        opens: g.frozen,
                    })
                    .collect(),
                ice: level
                    .ice
                    .iter()
                    .map(|i| DayIce {
                        row: i.r,
                        col: i.c,
                        h: i.h,
                        w: i.w,
                        melts: i.melt,
                    })
                    .collect(),
                bricks: level
                    .bricks
                    .iter()
                    .map(|b| DayBrick {
                        row: b.r,
                        col: b.c,
                        h: b.h,
                        w: b.w,
                        color: b.top.unwrap_or(b.color),
                        under: if b.top.is_some() {
                            i64::from(b.color)
                        } else {
                            -1
                        },
                        axis: match b.arrow {
                            None => 0,
                            Some(Axis::Down) => 1,
                            Some(Axis::Across) => 2,
                        },
                    })
                    .collect(),
                layers,
                solution: level
                    .solution
                    .iter()
                    .map(|m| match *m {
                        Move::To { brick, to } => [brick, to, 0],
                        Move::Out { brick, out } => [brick, out, 1],
                    })
                    .collect(),
                moves: level.par,
                fallback: extra < s.extra_moves || extra > s.extra_moves + 2,
                time_limit_s: s.time_limit_s,
                bricks_asked: s.bricks,
                extra_moves: s.extra_moves,
            })
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let n = d.bricks.len();
            let fine_sides = d.gates.iter().all(|g| g.side < 4)
                && d.bricks.iter().all(|b| b.axis < 3 && b.under < 8);
            if !fine_sides || n == 0 || d.layers as usize > 2 * n {
                return false;
            }
            let start = start_state(d);
            valid(&d.board(), &d.bricks(&start), 0)
                && d.solution
                    .iter()
                    .all(|m| m[0] < n && m[1] < d.rows * d.cols)
                && state.is_none_or(|s| {
                    s.at.len() == n
                        && s.layers.len() == n
                        && s.layers
                            .iter()
                            .enumerate()
                            .all(|(i, &l)| l <= 1 + u32::from(d.bricks[i].under >= 0))
                        && s.at.iter().zip(&s.layers).all(|(&a, &l)| {
                            if l == 0 {
                                a == GONE
                            } else {
                                (0..(d.rows * d.cols) as i64).contains(&a)
                            }
                        })
                        && valid(&d.board(), &d.bricks(s), d.layers_out(s))
                })
        }

        fn start(d: &Day) -> State {
            start_state(d)
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(s);
            out["rows"] = json!(d.rows);
            out["cols"] = json!(d.cols);
            out["gates"] = json!(d.gates);
            out["ice"] = json!(d.ice);
            out["bricks"] = json!(d.bricks);
            out
        }

        /// `{brick: i, to: k}` moves brick `i` to place `k` (its top-left cell, row × cols +
        /// column), `{brick: i, out: k}` takes it out from there; anything else, or a move it
        /// can't make, is refused (`invalid_move`). The move that takes the last layer out ends
        /// the game on the clock (`solved_ms`); a move at or past the clock counts, then the game
        /// is over.
        fn step(
            d: &Day,
            s: &State,
            mv: &Value,
            elapsed_ms: i64,
            _args: &Value,
        ) -> Option<Moved<State>> {
            Some((|| {
                playing(s.finished)?;
                let refused = || refuse("invalid_move", "Drag a brick where it can go.");
                let m = move_of(d, mv).ok_or_else(refused)?;
                let brick = match m {
                    Move::To { brick, .. } | Move::Out { brick, .. } => brick,
                };
                if s.layers[brick] == 0 {
                    return Err(refused());
                }
                let slid =
                    slide(&d.board(), &d.bricks(s), d.layers_out(s), m).ok_or_else(refused)?;
                let layers: Vec<u32> = slid
                    .bricks
                    .iter()
                    .map(|b| {
                        if b.gone {
                            0
                        } else {
                            1 + u32::from(b.top.is_some())
                        }
                    })
                    .collect();
                let at: Vec<i64> = slid
                    .bricks
                    .iter()
                    .zip(&layers)
                    .map(|(b, &l)| {
                        if l == 0 {
                            GONE
                        } else {
                            (b.r * d.cols + b.c) as i64
                        }
                    })
                    .collect();
                let solved = layers.iter().all(|&l| l == 0);
                let next = State {
                    at,
                    layers,
                    moves: s.moves + 1,
                    solved,
                    finished: solved || elapsed_ms >= d.time_limit_s * 1000,
                    solved_ms: if solved {
                        Some(elapsed_ms)
                    } else {
                        s.solved_ms
                    },
                };
                Ok(Step {
                    answer: numbers(&next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved` (and when, `solved_ms`), the `moves` made against the board's
        /// fewest, and the layers `out` of its `layers`.
        fn result(d: &Day, s: &State) -> Value {
            json!({"solved": s.solved, "solved_ms": s.solved_ms, "moves": s.moves,
                   "par": d.moves, "out": d.layers_out(s), "layers": d.layers,
                   "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"solution": d.solution})
        }

        /// The fewest moves found from the board alone, as `[brick, place, leaves]`.
        fn solve(d: &Day) -> Option<Value> {
            let s = start_state(d);
            let found = search(&d.board(), &d.bricks(&s), 0, super::CAP);
            let moves: Option<Vec<[usize; 3]>> = found.map(|f| {
                f.iter()
                    .map(|m| match *m {
                        Move::To { brick, to } => [brick, to, 0],
                        Move::Out { brick, out } => [brick, out, 1],
                    })
                    .collect()
            });
            Some(json!({"solution": moves, "moves": moves.as_ref().map(Vec::len)}))
        }

        /// `min_time_ms`: 400 ms a move of the fewest.
        fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
            Some(floor(d.moves as i64 * MS_PER_MOVE))
        }

        fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
            let mut found = vec![];
            if d.bricks.len() < d.bricks_asked {
                found.push(issue(
                    "fewer_bricks",
                    "warn",
                    &format!(
                        "This day's board holds {} bricks: {} don't fit.",
                        d.bricks.len(),
                        d.bricks_asked
                    ),
                ));
            }
            if d.fallback {
                let extra = d.moves as i64 - i64::from(d.layers);
                found.push(issue(
                    "moves_off",
                    "warn",
                    &format!(
                        "This day's board needs {extra} moves beyond one per brick out; {} to {} were asked.",
                        d.extra_moves,
                        d.extra_moves + 2
                    ),
                ));
            }
            Some(found)
        }
    }

    /// Every `brick_jam.*` call of the contract (Mossgrid's `reach`, `slide`, `level`, `daily` and
    /// `stars` are not its names and fall through).
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        serve::<BrickJam>(name, args)
    }
}
