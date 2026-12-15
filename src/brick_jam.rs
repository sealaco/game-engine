//! Brick Jam: coloured bricks in a framed board. A move drags one brick up, down, left or right
//! as far as you like over free cells; it stops at another brick, ice or the frame. A brick that
//! reaches a gate of its colour spanning its whole side may slide on, out through the gate. Arrow
//! bricks move along their arrow only; a frozen gate stays shut, and an ice block stays put, until
//! its number of bricks are out; a stacked brick leaves its top layer through the top colour's
//! gate and stays where it was as the brick below. Clear every brick.
//!
//! Boards are built backwards from the empty board (bricks come in through the gates, then slide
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
    /// Shut (a wall) until this many bricks are out; 0 is open from the start.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub frozen: u32,
}

/// An ice block: a wall inside the board until `melt` bricks are out.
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

/// One move: brick `brick` dragged `steps` cells toward `dir`. One step more than the free
/// cells before the frame takes it out through a gate of its colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub brick: usize,
    pub dir: Dir,
    pub steps: usize,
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

fn opposite(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
    }
}

fn index(d: Dir) -> usize {
    match d {
        Dir::Up => 0,
        Dir::Down => 1,
        Dir::Left => 2,
        Dir::Right => 3,
    }
}

fn may_move(arrow: Option<Axis>, d: Dir) -> bool {
    match arrow {
        None => true,
        Some(Axis::Across) => across(d),
        Some(Axis::Down) => !across(d),
    }
}

/// The cells of a rectangle as bits, cell (r, c) at bit r × 8 + c.
fn rect(r: usize, c: usize, h: usize, w: usize) -> u64 {
    let row = ((1u64 << w) - 1) << c;
    (r..r + h).fold(0, |m, y| m | row << (y * 8))
}

/// The cells a brick shows a side: its columns to the top and bottom, its rows to the sides.
fn span(d: Dir, r: usize, c: usize, h: usize, w: usize) -> (usize, usize) {
    if across(d) { (r, r + h) } else { (c, c + w) }
}

/// The fewest bricks out at which a gate of `color` on side `d` lets the span through
/// (u32::MAX: none). The gate is the first on that side spanning it, as La Promo's rules have it;
/// a gate of another colour there is a wall.
fn gate_at(b: &Board, d: Dir, (lo, hi): (usize, usize), color: u8) -> u32 {
    match b
        .gates
        .iter()
        .find(|g| g.side == d && g.at <= lo && hi <= g.at + g.len)
    {
        Some(g) if g.color == color => g.frozen,
        _ => u32::MAX,
    }
}

/// The ice still standing with `out` bricks out.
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

/// A brick's top-left after `k` steps toward `d`, when still on the board.
fn step(b: &Board, x: &Brick, d: Dir, k: usize) -> Option<(usize, usize)> {
    match d {
        Dir::Up => x.r.checked_sub(k).map(|r| (r, x.c)),
        Dir::Down => (x.r + k + x.h <= b.rows).then_some((x.r + k, x.c)),
        Dir::Left => x.c.checked_sub(k).map(|c| (x.r, c)),
        Dir::Right => (x.c + k + x.w <= b.cols).then_some((x.r, x.c + k)),
    }
}

/// The free cells from a brick toward `d`, and whether the frame is what stops it.
fn free(b: &Board, taken: u64, x: &Brick, d: Dir) -> (usize, bool) {
    let mut k = 0;
    loop {
        match step(b, x, d, k + 1) {
            None => return (k, true),
            Some((r, c)) if rect(r, c, x.h, x.w) & taken != 0 => return (k, false),
            _ => k += 1,
        }
    }
}

fn color_now(x: &Brick) -> u8 {
    x.top.unwrap_or(x.color)
}

/// Whether brick `x`, against the frame on side `d`, may leave there now.
fn leaves(b: &Board, x: &Brick, d: Dir, out: u32) -> bool {
    gate_at(b, d, span(d, x.r, x.c, x.h, x.w), color_now(x)) <= out
}

/// What a brick can do: the free cells each way (none the way an arrow forbids), and the sides
/// it can leave by now, one step past its free cells.
#[derive(Serialize, Debug, PartialEq)]
pub struct Reach {
    pub up: usize,
    pub down: usize,
    pub left: usize,
    pub right: usize,
    pub exits: Vec<Dir>,
}

/// None when there is no such brick on the board.
pub fn reach(b: &Board, bricks: &[Brick], out: u32, i: usize) -> Option<Reach> {
    let x = bricks.get(i).filter(|x| !x.gone)?;
    let t = taken(b, bricks, out, i);
    let mut ways = [0; 4];
    let mut exits = vec![];
    for d in DIRS.into_iter().filter(|&d| may_move(x.arrow, d)) {
        let (k, frame) = free(b, t, x, d);
        ways[index(d)] = k;
        if frame && leaves(b, x, d, out) {
            exits.push(d);
        }
    }
    Some(Reach {
        up: ways[0],
        down: ways[1],
        left: ways[2],
        right: ways[3],
        exits,
    })
}

/// The board after a move: every brick, how many are out, whether this one just left (its top
/// layer, when stacked) and whether the board is clear.
#[derive(Serialize, Debug, PartialEq)]
pub struct Slid {
    pub bricks: Vec<Brick>,
    pub out: u32,
    pub exited: bool,
    pub won: bool,
}

/// A move, or None when it isn't allowed. A brick that leaves keeps the place it left from
/// (against the frame); a stacked brick loses its top layer there and stays.
pub fn slide(b: &Board, bricks: &[Brick], out: u32, mv: Move) -> Option<Slid> {
    let x = bricks.get(mv.brick).filter(|x| !x.gone)?;
    if mv.steps == 0 || !may_move(x.arrow, mv.dir) {
        return None;
    }
    let (k, frame) = free(b, taken(b, bricks, out, mv.brick), x, mv.dir);
    let exited = mv.steps == k + 1 && frame && leaves(b, x, mv.dir, out);
    if mv.steps > k && !exited {
        return None;
    }
    let (r, c) = step(b, x, mv.dir, mv.steps.min(k))?;
    let mut next = bricks.to_vec();
    let y = &mut next[mv.brick];
    (y.r, y.c) = (r, c);
    if exited {
        if y.top.is_some() {
            y.top = None;
        } else {
            y.gone = true;
        }
    }
    let won = next.iter().all(|x| x.gone);
    Some(Slid {
        bricks: next,
        out: out + exited as u32,
        exited,
        won,
    })
}

/// A board as the rules need it: every brick, gate and ice block inside it, bricks on the board
/// never overlapping each other or standing ice, known colours, sizes within the limits.
pub fn valid(b: &Board, bricks: &[Brick], out: u32) -> bool {
    let inside = |r: usize, c: usize, h: usize, w: usize| {
        r < b.rows && c < b.cols && (1..=b.rows - r).contains(&h) && (1..=b.cols - c).contains(&w)
    };
    let mut seen = ice_mask(b, out);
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
    fits && bricks.iter().filter(|x| !x.gone).all(|x| {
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
/// Moves for a brick that can never leave.
const NEVER: u32 = 1000;

/// A brick's fixed facts, worked out for every place it can be (a place is r × 8 + c).
struct Piece {
    h: usize,
    w: usize,
    arrow: Option<Axis>,
    /// Its cells.
    cells: [u64; 64],
    /// The cells between it and the frame, each way.
    lane: [[u64; 4]; 64],
    /// The fewest bricks out at which its own layer (0) and its top layer (1) may leave each way.
    gate: [[[u32; 4]; 64]; 2],
    /// The fewest moves it needs from there, at least. Alone (0): 1 lined up with a gate of its
    /// colour, 2 when a move across can line it up. Stacked (1): its top's moves, then the
    /// bottom's from where the top leaves it. NEVER when it can't leave.
    cost: [[u32; 64]; 2],
}

impl Piece {
    fn new(b: &Board, x: &Brick) -> Box<Piece> {
        let mut p = Box::new(Piece {
            h: x.h,
            w: x.w,
            arrow: x.arrow,
            cells: [0; 64],
            lane: [[0; 4]; 64],
            gate: [[[u32::MAX; 4]; 64]; 2],
            cost: [[NEVER; 64]; 2],
        });
        // A colour has a gate the brick fits through, somewhere along its side.
        let fits = |color: u8| {
            b.gates
                .iter()
                .any(|g| g.color == color && g.len >= if across(g.side) { x.h } else { x.w })
        };
        let places = || (0..=b.rows - x.h).flat_map(|r| (0..=b.cols - x.w).map(move |c| (r, c)));
        for (r, c) in places() {
            let k = r * 8 + c;
            p.cells[k] = rect(r, c, x.h, x.w);
            let at = Brick { r, c, ..x.clone() };
            for d in DIRS {
                let mut lane = 0;
                let mut n = 1;
                while let Some((r, c)) = step(b, &at, d, n) {
                    lane |= rect(r, c, x.h, x.w);
                    n += 1;
                }
                p.lane[k][index(d)] = lane & !p.cells[k];
                if may_move(x.arrow, d) {
                    let span = span(d, r, c, x.h, x.w);
                    p.gate[0][k][index(d)] = gate_at(b, d, span, x.color);
                    if let Some(top) = x.top {
                        p.gate[1][k][index(d)] = gate_at(b, d, span, top);
                    }
                }
            }
            p.cost[0][k] = if p.gate[0][k].iter().any(|&g| g != u32::MAX) {
                1
            } else if x.arrow.is_none() && fits(x.color) {
                2
            } else {
                NEVER
            };
        }
        if let Some(top) = x.top {
            for (r, c) in places() {
                let k = r * 8 + c;
                let mut best = if x.arrow.is_none() && fits(top) {
                    3
                } else {
                    NEVER
                };
                for d in DIRS
                    .into_iter()
                    .filter(|&d| p.gate[1][k][index(d)] != u32::MAX)
                {
                    let edge = match d {
                        Dir::Up => c,
                        Dir::Down => (b.rows - x.h) * 8 + c,
                        Dir::Left => r * 8,
                        Dir::Right => r * 8 + b.cols - x.w,
                    };
                    best = best.min(1 + p.cost[0][edge]);
                }
                p.cost[1][k] = best;
            }
        }
        p
    }

    /// The place after one step toward `d`, when still on the board.
    fn next(&self, rows: usize, cols: usize, k: usize, d: Dir) -> Option<usize> {
        let (r, c) = (k / 8, k % 8);
        match d {
            Dir::Up => (r > 0).then(|| k - 8),
            Dir::Down => (r + self.h < rows).then(|| k + 8),
            Dir::Left => (c > 0).then(|| k - 1),
            Dir::Right => (c + self.w < cols).then(|| k + 1),
        }
    }

    /// Free cells between place `k` and the frame toward `d`.
    fn to_frame(&self, rows: usize, cols: usize, k: usize, d: Dir) -> usize {
        let (r, c) = (k / 8, k % 8);
        match d {
            Dir::Up => r,
            Dir::Down => rows - r - self.h,
            Dir::Left => c,
            Dir::Right => cols - c - self.w,
        }
    }
}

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

struct Node {
    key: Key,
    g: u32,
    h: u32,
    parent: u32,
    mv: Move,
    /// The brick and line (brick × 2, +1 across) of the move here, when no brick left after it:
    /// the same brick along the same line next would be one move with it.
    last: u32,
    shut: bool,
}

const NO_LAST: u32 = u32::MAX;

struct Search<'a> {
    b: &'a Board,
    n: usize,
    pieces: Vec<Box<Piece>>,
    /// The ice standing, by bricks out.
    ice: Vec<u64>,
    /// Bricks out once every layer is.
    total: u32,
    nodes: Vec<Node>,
    seen: HashMap<Key, u32, BuildHasherDefault<KeyHash>>,
    /// The states to look at, by moves so far plus the bound.
    open: Vec<Vec<u32>>,
    cap: usize,
}

impl Search<'_> {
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
    /// only free up, the count only grows) and it is one move however late. Returns how many
    /// left, each logged as a move.
    fn settle(&self, key: &mut Key, mut log: Option<&mut Vec<Move>>) -> u32 {
        let mut out = self.out(key);
        let mut bricks = self.occupied(key);
        let mut left = 0;
        loop {
            let mut any = false;
            for i in 0..self.n {
                let v = key[i];
                if v == GONE || v & TOPPED != 0 {
                    continue;
                }
                let (p, k) = (&self.pieces[i], v as usize);
                let other = (bricks ^ p.cells[k]) | self.ice(out);
                let Some(d) = DIRS
                    .into_iter()
                    .find(|&d| p.gate[0][k][index(d)] <= out && p.lane[k][index(d)] & other == 0)
                else {
                    continue;
                };
                key[i] = GONE;
                bricks ^= p.cells[k];
                out += 1;
                left += 1;
                any = true;
                if let Some(log) = log.as_deref_mut() {
                    let steps = p.to_frame(self.b.rows, self.b.cols, k, d) + 1;
                    log.push(Move {
                        brick: i,
                        dir: d,
                        steps,
                    });
                }
            }
            if !any {
                return left;
            }
        }
    }

    fn cost(&self, i: usize, v: u8) -> u32 {
        self.pieces[i].cost[(v & TOPPED != 0) as usize][(v & PLACE) as usize]
    }

    /// The fewest moves the bricks left need, at least (NEVER or more: some never can leave).
    fn bound(&self, key: &Key) -> u32 {
        (0..self.n)
            .filter(|&i| key[i] != GONE)
            .map(|i| self.cost(i, key[i]))
            .sum()
    }

    /// A move on a key (the search's own moves: a step past the frame takes the top layer).
    fn apply(&self, key: &mut Key, mv: Move) {
        let p = &self.pieces[mv.brick];
        let mut k = (key[mv.brick] & PLACE) as usize;
        let mut flag = key[mv.brick] & TOPPED;
        for _ in 0..mv.steps {
            match p.next(self.b.rows, self.b.cols, k, mv.dir) {
                Some(j) => k = j,
                None => flag = 0,
            }
        }
        key[mv.brick] = k as u8 | flag;
    }

    /// A state reached by a move from `parent`: settled and bounded (`quick` is its bound when
    /// the move can't have let a brick out), and kept when new or reached in fewer moves. False
    /// once the search outgrows its cap.
    fn visit(
        &mut self,
        mut key: Key,
        g: u32,
        quick: Option<u32>,
        parent: usize,
        mv: Move,
        last: u32,
    ) -> bool {
        let (g, h, last) = match quick {
            Some(h) => (g, h, last),
            None => {
                let left = self.settle(&mut key, None);
                (
                    g + left,
                    self.bound(&key),
                    if left > 0 { NO_LAST } else { last },
                )
            }
        };
        if h >= NEVER {
            return true;
        }
        let j = match self.seen.get(&key) {
            Some(&j) if self.nodes[j as usize].g <= g => return true,
            Some(&j) => {
                let node = &mut self.nodes[j as usize];
                (node.g, node.parent, node.mv, node.last, node.shut) =
                    (g, parent as u32, mv, last, false);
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
                    mv,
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
        let (rows, cols) = (self.b.rows, self.b.cols);
        let out = self.out(&key);
        let all = self.occupied(&key) | self.ice(out);
        // The lanes of single bricks lined up with an open gate: a slide that clears one may let
        // that brick out; any other slide lets none out but maybe the brick moved.
        let mut lanes = 0;
        for i in 0..self.n {
            let v = key[i];
            if v != GONE && v & TOPPED == 0 {
                let (p, k) = (&self.pieces[i], v as usize);
                for d in 0..4 {
                    if p.gate[0][k][d] <= out {
                        lanes |= p.lane[k][d];
                    }
                }
            }
        }
        for i in 0..self.n {
            let v = key[i];
            if v == GONE {
                continue;
            }
            let (k0, topped) = ((v & PLACE) as usize, v & TOPPED);
            let (arrow, cells0) = (self.pieces[i].arrow, self.pieces[i].cells[k0]);
            let other = all ^ cells0;
            let h0 = h - self.cost(i, v);
            for d in DIRS {
                let line = i as u32 * 2 + across(d) as u32;
                if !may_move(arrow, d) || line == last {
                    continue;
                }
                let mut k = k0;
                let mut steps = 0;
                let frame = loop {
                    let p = &self.pieces[i];
                    let Some(nk) = p.next(rows, cols, k, d) else {
                        break true;
                    };
                    if p.cells[nk] & other != 0 {
                        break false;
                    }
                    (k, steps) = (nk, steps + 1);
                    let free = topped == 0
                        && (0..4).any(|e| p.gate[0][nk][e] <= out && p.lane[nk][e] & other == 0);
                    let quick = (cells0 & !p.cells[nk] & lanes == 0 && !free)
                        .then(|| h0 + p.cost[(topped != 0) as usize][nk]);
                    let mut child = key;
                    child[i] = nk as u8 | topped;
                    if !self.visit(
                        child,
                        g + 1,
                        quick,
                        j,
                        Move {
                            brick: i,
                            dir: d,
                            steps,
                        },
                        line,
                    ) {
                        return false;
                    }
                };
                if frame && topped != 0 && self.pieces[i].gate[1][k0][index(d)] <= out {
                    let mut child = key;
                    child[i] = k as u8;
                    let mv = Move {
                        brick: i,
                        dir: d,
                        steps: steps + 1,
                    };
                    if !self.visit(child, g + 1, None, j, mv, NO_LAST) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// The fewest moves that clear the board, or None: no way out, or more than `cap` states to
/// search. A* over the bricks' places: every brick that can leave leaves at once, and the bound
/// counts a move per layer and one more for each not lined up with a gate.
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
        b,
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
    let none = Move {
        brick: 0,
        dir: Dir::Up,
        steps: 0,
    };
    s.visit(start, 0, None, u32::MAX as usize, none, NO_LAST);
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
        path.push(s.nodes[j].mv);
        j = s.nodes[j].parent as usize;
    }
    let mut key = start;
    let mut log = vec![];
    s.settle(&mut key, Some(&mut log));
    for mv in path.into_iter().rev() {
        s.apply(&mut key, mv);
        log.push(mv);
        s.settle(&mut key, Some(&mut log));
    }
    (Some(log), s.nodes.len())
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
    /// Slides mixed in while building, per layer.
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

/// A board built backwards and the moves (forward) that clear it.
struct Built {
    board: Board,
    bricks: Vec<Brick>,
    moves: Vec<Move>,
}

/// Backwards, a brick comes in through a gate and stops somewhere along the way (forward: it
/// slides out through that gate).
fn add_brick(
    rng: &mut Rng,
    b: &Board,
    bricks: &mut Vec<Brick>,
    back: &mut Vec<Move>,
    big: bool,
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
            arrow: None,
            gone: false,
        };
        let (k, _) = free(b, t, &x, opposite(side));
        let depth = if rng.unit() < 0.6 {
            k
        } else {
            rng.below(k + 1)
        };
        (x.r, x.c) = step(b, &x, opposite(side), depth).unwrap();
        back.push(Move {
            brick: bricks.len(),
            dir: side,
            steps: depth + 1,
        });
        bricks.push(x);
        return true;
    }
    false
}

/// Backwards, a top layer comes in through a gate onto a brick against the frame there
/// (forward: the stack slides to that gate and its top leaves).
fn add_top(rng: &mut Rng, b: &Board, bricks: &mut [Brick], back: &mut Vec<Move>) -> bool {
    let mut options = vec![];
    for (i, x) in bricks.iter().enumerate() {
        if x.top.is_some() {
            continue;
        }
        let t = taken(b, bricks, 0, i);
        for (gi, g) in b.gates.iter().enumerate() {
            let (lo, hi) = span(g.side, x.r, x.c, x.h, x.w);
            if g.color != x.color && g.at <= lo && hi <= g.at + g.len {
                let (k, frame) = free(b, t, x, g.side);
                if frame {
                    options.push((i, gi, k, x.h * x.w > 1));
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
    let (i, gi, k, _) = options[rng.below(options.len())];
    let (side, color) = (b.gates[gi].side, b.gates[gi].color);
    if k > 0 {
        (bricks[i].r, bricks[i].c) = step(b, &bricks[i], side, k).unwrap();
        back.push(Move {
            brick: i,
            dir: opposite(side),
            steps: k,
        });
    }
    bricks[i].top = Some(color);
    let (k, _) = free(b, taken(b, bricks, 0, i), &bricks[i], opposite(side));
    let depth = if rng.unit() < 0.5 {
        0
    } else {
        rng.below(k + 1)
    };
    (bricks[i].r, bricks[i].c) = step(b, &bricks[i], opposite(side), depth).unwrap();
    back.push(Move {
        brick: i,
        dir: side,
        steps: depth + 1,
    });
    true
}

/// Backwards, a brick slides somewhere free (forward: it slides back).
fn add_slide(rng: &mut Rng, b: &Board, bricks: &mut [Brick], back: &mut Vec<Move>) {
    for _ in 0..8 {
        let i = rng.below(bricks.len());
        let d = DIRS[rng.below(4)];
        let (k, _) = free(b, taken(b, bricks, 0, i), &bricks[i], d);
        if k > 0 {
            let steps = 1 + rng.below(k);
            (bricks[i].r, bricks[i].c) = step(b, &bricks[i], d, steps).unwrap();
            back.push(Move {
                brick: i,
                dir: opposite(d),
                steps,
            });
            return;
        }
    }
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
    let mut bricks = vec![];
    let mut back = vec![];
    let (mut news, mut tops) = (s.bricks, s.stacks);
    while news + tops > 0 {
        let top = tops > 0 && (news == 0 || rng.below(news + tops) < tops);
        if top && add_top(rng, &b, &mut bricks, &mut back) {
            tops -= 1;
        } else if news > 0 && add_brick(rng, &b, &mut bricks, &mut back, s.big) {
            news -= 1;
        } else {
            return None;
        }
        let slides = shuffle.floor() as usize + (rng.unit() < shuffle.fract()) as usize;
        for _ in 0..slides {
            add_slide(rng, &b, &mut bricks, &mut back);
        }
    }
    back.reverse();
    Some(Built {
        board: b,
        bricks,
        moves: back,
    })
}

/// Arrows, frozen gates and ice that the built moves still get past: a brick that only ever
/// moved one way may be an arrow brick; a gate first used with n bricks out may stay frozen until
/// n; cells free until n bricks are out may be ice melting at n. False when the level's wants
/// can't be met.
fn decorate(rng: &mut Rng, s: &Spec, m: &mut Built) -> bool {
    let b = &m.board;
    let total = layers(&m.bricks);
    let mut lines = vec![0u8; m.bricks.len()];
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
    for &mv in &m.moves {
        let x = &bricks[mv.brick];
        lines[mv.brick] |= if across(mv.dir) { 1 } else { 2 };
        let (k, _) = free(b, taken(b, &bricks, out, mv.brick), x, mv.dir);
        for j in 0..=mv.steps.min(k) {
            let (r, c) = step(b, x, mv.dir, j).unwrap();
            mark(rect(r, c, x.h, x.w), out);
        }
        if mv.steps > k {
            let (lo, hi) = span(mv.dir, x.r, x.c, x.h, x.w);
            if let Some(gi) = b.gates.iter().position(|g| {
                g.side == mv.dir && g.color == color_now(x) && g.at <= lo && hi <= g.at + g.len
            }) {
                first[gi] = first[gi].min(out);
            }
        }
        let Some(next) = slide(b, &bricks, out, mv) else {
            return false;
        };
        (bricks, out) = (next.bricks, next.out);
    }

    let mut ones: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i] == 1 || lines[i] == 2)
        .collect();
    rng.shuffle(&mut ones);
    for &i in ones.iter().take(s.arrows) {
        m.bricks[i].arrow = Some(if lines[i] == 1 {
            Axis::Across
        } else {
            Axis::Down
        });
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
    for &mv in &m.moves {
        match slide(&m.board, &bricks, out, mv) {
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
    each: usize,
    all: usize,
}

/// Levels are made ahead; dailies on the phone.
const LEVEL_BUDGET: Budget = Budget {
    each: 40_000,
    all: 250_000,
};
const DAILY_BUDGET: Budget = Budget {
    each: 10_000,
    all: 25_000,
};

/// Boards built and searched for `s` until one needs the extra moves aimed for (the closest
/// kept), within the budget. A board the search can't finish is passed over; when every one is,
/// the board is built again with no slides mixed in (its search is short).
fn make_board(rng: &mut Rng, s: &Spec, budget: Budget) -> Level {
    let mut best: Option<(usize, Built, Vec<Move>)> = None;
    let miss = |extra: usize| s.extra.0.saturating_sub(extra) * 2 + extra.saturating_sub(s.extra.1);
    let mut spent = 0;
    for _ in 0..60 {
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

/// The fallback: bricks only, built with no slides, fewer each time it can't be built.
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
        shuffle: if l <= 2 { 0.5 } else { 1.0 },
        extra: match l {
            1 => (0, 1),
            2..=4 => (1, 2),
            5..=8 => (2, 3),
            9..=16 => (2, 4),
            17..=24 => (3, 5),
            25..=34 => (3, 6),
            _ => (4, 8),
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
