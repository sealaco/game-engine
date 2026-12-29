//! Harbour: boats on a grid of water, stone and currents. A swipe sends a boat gliding until something stops it (stone, the
//! edge, another boat); a current it glides over turns it along the flow. Each boat has its own dock, and must rest in it.
//! Every level's fewest swipes is proven by a search of all the positions the boats can come to, and none is a swipe or two
//! of luck: the docks are a position at least two swipes from the start.

use crate::rng::Rng;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

/// Water, and a block of stone (quay or rock: both stop a boat).
pub const WATER: u8 = 0;
pub const STONE: u8 = 1;
/// A cell with no current.
pub const STILL: i8 = -1;
/// Up, right, down, left.
const STEP: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// Most boats, and most cells in a grid (a boat's place is six bits of a position's number).
pub const MAX_BOATS: usize = 4;
pub const MAX_CELLS: usize = 64;
/// The level from which a boat must be parked against another to solve it in the fewest swipes.
pub const PARKING_FROM: usize = 25;
/// Positions a search may hold before the layout is given up.
const MAX_STATES: usize = 120_000;

#[derive(Clone)]
pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// Each cell, row by row: `WATER` or `STONE`.
    pub cells: Vec<u8>,
    /// Each cell's current: 0 to 3 for up, right, down, left, or `STILL`.
    pub flow: Vec<i8>,
    /// Where each boat starts, and the dock of the same boat.
    pub boats: Vec<usize>,
    pub docks: Vec<usize>,
    /// The fewest swipes that bring every boat to its dock.
    pub best: u32,
}

/// What a swipe does.
enum Glide {
    /// The boat can't move that way.
    Stuck,
    /// The boat would circle in currents for ever.
    Circles,
    /// It comes to rest, going in this direction when it stopped.
    Rests(usize),
}

impl Puzzle {
    fn next(&self, at: usize, dir: usize) -> Option<usize> {
        let (x, y) = ((at % self.cols) as i32 + STEP[dir].0, (at / self.cols) as i32 + STEP[dir].1);
        ((0..self.cols as i32).contains(&x) && (0..self.rows as i32).contains(&y)).then(|| y as usize * self.cols + x as usize)
    }

    /// Whether a boat that came to rest at `at`, going `last`, was stopped by another boat.
    fn parked(&self, boats: &[usize], i: usize, at: usize, last: usize) -> bool {
        self.next(at, last).is_some_and(|c| other(boats, i, c))
    }

    /// Sends boat `i` of `boats` in `dir`; `path` is left with the cells it passes, from where it was to where it stops.
    fn glide(&self, boats: &[usize], i: usize, mut dir: usize, path: &mut Vec<usize>) -> Glide {
        path.clear();
        let mut at = boats[i];
        path.push(at);
        while let Some(to) = self.next(at, dir).filter(|&c| self.cells[c] == WATER && !other(boats, i, c)) {
            at = to;
            path.push(at);
            if self.flow[at] != STILL {
                dir = self.flow[at] as usize;
            }
            // a boat has only 4 × cells (cell, direction) pairs to pass through
            if path.len() > 4 * self.cells.len() {
                return Glide::Circles;
            }
        }
        if at == boats[i] { Glide::Stuck } else { Glide::Rests(dir) }
    }
}

/// Whether a boat other than boat `i` is in cell `c`.
fn other(boats: &[usize], i: usize, c: usize) -> bool {
    boats.iter().enumerate().any(|(j, &b)| j != i && b == c)
}

/// Where up to four boats are (the first `n` count).
type Boats = [usize; MAX_BOATS];

/// A position packed into a number: six bits a boat (a grid has at most 64 cells).
fn pack(boats: &[usize]) -> u32 {
    boats.iter().fold(0, |k, &b| k << 6 | b as u32)
}

fn unpack(mut key: u32, n: usize) -> Boats {
    let mut boats = [0; MAX_BOATS];
    for b in boats[..n].iter_mut().rev() {
        *b = (key & 63) as usize;
        key >>= 6;
    }
    boats
}

/// A hasher for the positions' numbers: they are many, and the standard one is slow.
#[derive(Default)]
struct Spread(u64);

impl std::hash::Hasher for Spread {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only numbers are hashed")
    }
    fn write_u32(&mut self, k: u32) {
        self.0 = (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

type Seen = HashMap<u32, Came, BuildHasherDefault<Spread>>;

/// How the search came to a position: from which, by which boat going which way, and whether another boat stopped it.
struct Came {
    from: u32,
    swipe: (u8, u8),
    depth: u32,
    braked: bool,
}

/// The positions reachable from `start` in at most `reach` swipes, nearest first (the order is the same every time), or None
/// when there are too many or a swipe circles. With `until`, the search stops at once when that position is found; without
/// `parking`, a swipe that ends against another boat is not taken.
fn explore(p: &Puzzle, start: &[usize], reach: u32, until: Option<u32>, parking: bool) -> Option<(Vec<u32>, Seen)> {
    let n = start.len();
    let first = pack(start);
    let mut seen = Seen::default();
    seen.insert(first, Came { from: first, swipe: (0, 0), depth: 0, braked: false });
    let mut queue = vec![first];
    let mut path = vec![];
    let mut head = 0;
    while head < queue.len() && until.is_none_or(|u| !seen.contains_key(&u)) {
        let key = queue[head];
        head += 1;
        let depth = seen[&key].depth + 1;
        if depth > reach {
            // the queue is nearest first: nothing after this is nearer
            break;
        }
        let boats = unpack(key, n);
        for i in 0..n {
            for dir in 0..4 {
                let braked = match p.glide(&boats[..n], i, dir, &mut path) {
                    Glide::Stuck => continue,
                    Glide::Circles => return None,
                    Glide::Rests(last) => p.parked(&boats[..n], i, path[path.len() - 1], last),
                };
                if braked && !parking {
                    continue;
                }
                let mut now = boats;
                now[i] = path[path.len() - 1];
                let k = pack(&now[..n]);
                if let std::collections::hash_map::Entry::Vacant(v) = seen.entry(k) {
                    v.insert(Came { from: key, swipe: (i as u8, dir as u8), depth, braked });
                    queue.push(k);
                }
            }
        }
        if seen.len() > MAX_STATES {
            return None;
        }
    }
    Some((queue, seen))
}

/// The swipes of a shortest way from the search's start to `key`, first swipe first: (boat, direction, stopped by a boat).
fn way(seen: &Seen, mut key: u32) -> Vec<(usize, usize, bool)> {
    let mut swipes = vec![];
    while seen[&key].depth > 0 {
        let c = &seen[&key];
        swipes.push((c.swipe.0 as usize, c.swipe.1 as usize, c.braked));
        key = c.from;
    }
    swipes.reverse();
    swipes
}

/// What a level looks like: its size, boats, the swipes it takes, stone and current cells.
struct Spec {
    cols: usize,
    rows: usize,
    boats: usize,
    depth: u32,
    stones: usize,
    streams: usize,
    /// Every shortest way parks a boat against another (from level 25 on, in levels of several boats).
    parking: bool,
}

fn spec(level: u32) -> Spec {
    let l = level.clamp(1, 100) as usize;
    let cols = 5 + l / 34;
    let boats = [1, 2, 3, 4][(l > 12) as usize + (l > 45) as usize + (l > 80) as usize];
    Spec {
        cols,
        // the screens are tall: two rows more than columns (7 × 9 is the most a position can hold)
        rows: cols + 2,
        boats,
        parking: l >= PARKING_FROM && boats > 1,
        // 2 swipes at the first level, about 14 at the last
        depth: 2 + ((l - 1) * 12 / 99) as u32,
        stones: cols * (cols + 2) * (12 + l / 12) / 100,
        // none before level 10: the first levels teach gliding alone
        streams: if l < 10 { 0 } else { 1 + l / 20 },
    }
}

/// A random layout of stone and currents (a stream is one to three cells of one flow in a line) and boats on free water.
fn layout(rng: &mut Rng, s: &Spec) -> Puzzle {
    let n = s.cols * s.rows;
    let mut p = Puzzle { cols: s.cols, rows: s.rows, cells: vec![WATER; n], flow: vec![STILL; n], boats: vec![], docks: vec![], best: 0 };
    for _ in 0..s.stones {
        p.cells[rng.below(n)] = STONE;
    }
    for _ in 0..s.streams {
        let (dir, len, mut at) = (rng.below(4), rng.between(1, 3), rng.below(n));
        for _ in 0..len {
            if p.cells[at] == WATER {
                p.flow[at] = dir as i8;
            }
            match p.next(at, dir) {
                Some(c) => at = c,
                None => break,
            }
        }
    }
    let mut free: Vec<usize> = (0..n).filter(|&c| p.cells[c] == WATER).collect();
    rng.shuffle(&mut free);
    p.boats = free.into_iter().take(s.boats).collect();
    p
}

/// One try: a layout, and the docks as a position `s.depth` swipes from the start, in which every boat has moved and that
/// takes a waiting boat as a stop (in a level of several boats; from `PARKING_FROM` on, no shortest way is without one).
fn attempt(rng: &mut Rng, s: &Spec) -> Option<Puzzle> {
    let mut p = layout(rng, s);
    if p.boats.len() < s.boats {
        return None;
    }
    let (queue, seen) = explore(&p, &p.boats, s.depth, None, true)?;
    // what the boats reach in as many swipes without parking one against another
    let plain = if s.parking { Some(explore(&p, &p.boats, s.depth, None, false)?.1) } else { None };
    let mut here: Vec<u32> = queue.into_iter().filter(|k| seen[k].depth == s.depth).collect();
    rng.shuffle(&mut here);
    let good = |&k: &u32| {
        let docks = unpack(k, s.boats);
        docks[..s.boats].iter().zip(&p.boats).all(|(d, b)| d != b) && (s.boats == 1 || way(&seen, k).iter().any(|&(_, _, braked)| braked)) && plain.as_ref().is_none_or(|plain| !plain.contains_key(&k))
    };
    let goal = here.into_iter().find(good)?;
    p.docks = unpack(goal, s.boats)[..s.boats].to_vec();
    p.best = s.depth;
    Some(p)
}

/// Level 1 to 100.
pub fn level(level: u32) -> Puzzle {
    let mut rng = Rng::for_level("harbour", level);
    let mut s = spec(level);
    loop {
        if let Some(p) = attempt(&mut rng, &s) {
            return p;
        }
        // a level whose depth no layout reaches asks a swipe less after a few tries
        if rng.below(60) == 0 && s.depth > 2 {
            s.depth -= 1;
        }
    }
}

/// What a swipe did.
pub struct Moved {
    /// The cells the boat passed, from where it was to where it rests.
    pub path: Vec<usize>,
    pub boats: Vec<usize>,
    pub solved: bool,
    /// The boat came to rest against another boat.
    pub braked: bool,
}

/// Swipe boat `boat` of `boats` towards `dir`: None when it can't move that way.
pub fn swipe(p: &Puzzle, boats: &[usize], boat: usize, dir: usize) -> Option<Moved> {
    let mut path = vec![];
    match p.glide(boats, boat, dir, &mut path) {
        Glide::Rests(last) => {
            let mut now = boats.to_vec();
            now[boat] = path[path.len() - 1];
            Some(Moved { solved: now == p.docks, braked: p.parked(boats, boat, now[boat], last), boats: now, path })
        }
        _ => None,
    }
}

/// The next swipe of a shortest way to the docks from `boats`, as (boat, direction, cell it rests in): None when they are in
/// their docks or no way is left from here (the player should undo).
pub fn hint(p: &Puzzle, boats: &[usize]) -> Option<(usize, usize, usize)> {
    let goal = pack(&p.docks);
    let (_, seen) = explore(p, boats, u32::MAX, Some(goal), true)?;
    let &(boat, dir, _) = seen.contains_key(&goal).then(|| way(&seen, goal))?.first()?;
    let mut path = vec![];
    p.glide(boats, boat, dir, &mut path);
    Some((boat, dir, path[path.len() - 1]))
}
