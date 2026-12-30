//! Paper Fold: a sheet of paper, one side cream and the back another colour, lies on a table with a few creases at
//! fixed lines. A fold takes the paper on one side of a crease and turns it over the line, on top of what lies on the
//! other side: every layer on those squares goes, in a pile turned upside down, and lands on top. It must land on the
//! table (the sheet's own frame) and leave paper behind. The folded paper must show the target: what is seen from above,
//! moved to wherever it lies (the colour of each square, and the mark printed on a cream one).
//!
//! A position is which layers lie on each square, bottom first. A layer is a square of the sheet with the two ways it has
//! been turned (across the crease lines up and down, and across those left to right); it shows its back when exactly one
//! of the two is on. Every level's fewest folds is proven by a search of all the positions, and is the number said.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{BuildHasherDefault, Hasher};

/// The marks printed on the cream side, 0 for none: a dot, a leaf (it shows turned half round when the sheet has been
/// turned over twice), and stripes.
pub const DOT: u8 = 1;
pub const LEAF: u8 = 2;
pub const STRIPES: u8 = 3;

/// Most squares in a sheet.
pub const MAX_CELLS: usize = 36;
/// Positions a search may hold before it gives up.
const MAX_STATES: usize = 300_000;
/// Folds a hint looks ahead.
const HINT_DEPTH: u32 = 12;

/// A crease: the line before column (a vertical crease) or row (a horizontal one) `at`.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Crease {
    pub vertical: bool,
    pub at: usize,
}

/// A fold: along crease number `crease`, the side that turns over being the higher numbered one (right of a vertical crease,
/// below a horizontal) when `high`, else the other.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Fold {
    pub crease: usize,
    pub high: bool,
}

/// What is seen of folded paper, cropped to its bounding box: the look of each square (0 for none), row by row.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Target {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<u8>,
}

#[derive(Clone)]
pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// Each square of the table, row by row: 0 for none, else 1 plus the mark printed on the sheet there.
    pub paper: Vec<u8>,
    pub creases: Vec<Crease>,
    pub target: Target,
    /// The fewest folds that make the target.
    pub best: u32,
}

/// A position as bytes: how many layers lie on each square, then the layers square by square, bottom first. A layer is the
/// square of the sheet it is (low six bits) and whether it has been turned over a vertical and a horizontal crease.
type Key = [u8; 2 * MAX_CELLS];
const SOURCE: u8 = 0x3F;
const TURNED_X: u8 = 0x40;
const TURNED_Y: u8 = 0x80;

impl Puzzle {
    fn squares(&self) -> usize {
        self.cols * self.rows
    }

    /// The position before any fold: the sheet laid flat.
    fn start(&self) -> Key {
        let mut key = [0; 2 * MAX_CELLS];
        let mut at = MAX_CELLS;
        for cell in (0..self.squares()).filter(|&c| self.paper[c] > 0) {
            key[cell] = 1;
            key[at] = cell as u8;
            at += 1;
        }
        key
    }

    /// The square across crease `c` from `cell`, or none when that is off the table.
    fn mirror(&self, cell: usize, c: Crease) -> Option<usize> {
        let (x, y) = (cell % self.cols, cell / self.cols);
        if c.vertical {
            let m = (2 * c.at).checked_sub(1 + x).filter(|&m| m < self.cols)?;
            Some(y * self.cols + m)
        } else {
            let m = (2 * c.at).checked_sub(1 + y).filter(|&m| m < self.rows)?;
            Some(m * self.cols + x)
        }
    }

    /// Whether `cell` is on the side of crease `c` that turns over.
    fn flaps(&self, cell: usize, c: Crease, high: bool) -> bool {
        let line = if c.vertical { cell % self.cols } else { cell / self.cols };
        (line >= c.at) == high
    }

    /// The position after a fold, or none when it can't be made: no paper on a side, or paper that would land off the table.
    fn fold(&self, key: &Key, f: Fold) -> Option<Key> {
        let n = self.squares();
        let c = *self.creases.get(f.crease)?;
        let mut from = [0; MAX_CELLS + 1];
        for cell in 0..n {
            from[cell + 1] = from[cell] + key[cell] as usize;
        }
        let (mut turns, mut stays) = (false, false);
        for cell in (0..n).filter(|&cell| key[cell] > 0) {
            if self.flaps(cell, c, f.high) {
                self.mirror(cell, c)?;
                turns = true;
            } else {
                stays = true;
            }
        }
        if !(turns && stays) {
            return None;
        }
        let turn = if c.vertical { TURNED_X } else { TURNED_Y };
        let pile = |cell: usize| &key[MAX_CELLS + from[cell]..MAX_CELLS + from[cell + 1]];
        let mut out = [0; 2 * MAX_CELLS];
        let mut at = MAX_CELLS;
        for cell in (0..n).filter(|&cell| !self.flaps(cell, c, f.high)) {
            let own = pile(cell);
            out[at..at + own.len()].copy_from_slice(own);
            at += own.len();
            let mut count = own.len();
            // what lands here: the pile across the crease, upside down
            if let Some(m) = self.mirror(cell, c) {
                for &layer in pile(m).iter().rev() {
                    out[at] = layer ^ turn;
                    at += 1;
                    count += 1;
                }
            }
            out[cell] = count as u8;
        }
        Some(out)
    }

    /// What a layer looks like from above: 0 is nothing; else 1, plus 1 if its back shows, plus 2 for the mark
    /// (a cream layer only), plus 8 for a leaf turned half round.
    fn look(&self, layer: u8) -> u8 {
        let back = u8::from(layer & TURNED_X != 0) ^ u8::from(layer & TURNED_Y != 0);
        if back == 1 {
            return 2;
        }
        let mark = self.paper[(layer & SOURCE) as usize] - 1;
        1 + 2 * mark + if mark == LEAF && layer & TURNED_X != 0 { 8 } else { 0 }
    }

    /// The top layer of each square, plus 1 (0: none).
    fn tops(&self, key: &Key) -> Vec<u16> {
        let mut at = MAX_CELLS;
        (0..self.squares())
            .map(|cell| {
                let count = key[cell] as usize;
                at += count;
                if count > 0 { key[at - 1] as u16 + 1 } else { 0 }
            })
            .collect()
    }

    fn looks(&self, key: &Key) -> Vec<u8> {
        self.tops(key).iter().map(|&t| if t > 0 { self.look((t - 1) as u8) } else { 0 }).collect()
    }

    /// What `looks` shows, cropped to its bounding box.
    fn crop(&self, looks: &[u8]) -> Target {
        let seen = |cell: usize| looks[cell] > 0;
        let (xs, ys): (Vec<usize>, Vec<usize>) = (0..self.squares()).filter(|&c| seen(c)).map(|c| (c % self.cols, c / self.cols)).unzip();
        let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (xs.iter().min(), xs.iter().max(), ys.iter().min(), ys.iter().max()) else {
            return Target { cols: 0, rows: 0, cells: vec![] };
        };
        let cells = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).map(|(x, y)| looks[y * self.cols + x]).collect();
        Target { cols: x1 - x0 + 1, rows: y1 - y0 + 1, cells }
    }

    fn shows_target(&self, key: &Key) -> bool {
        self.crop(&self.looks(key)) == self.target
    }

    fn moves(&self) -> Vec<Fold> {
        (0..self.creases.len()).flat_map(|crease| [false, true].map(|high| Fold { crease, high })).collect()
    }

    /// The position after `folds` from the start, or none when one of them can't be made.
    fn replay(&self, folds: &[Fold]) -> Option<Key> {
        folds.iter().try_fold(self.start(), |key, &f| self.fold(&key, f))
    }
}

/// What the table shows after some folds.
#[derive(Serialize, Debug)]
pub struct View {
    /// The top layer of each square, plus 1 (0: none): which square of the sheet it is (low six bits of the number before
    /// the plus) and whether it is turned across a vertical (64) and a horizontal (128) crease.
    pub top: Vec<u16>,
    /// What each square looks like from above: 0 none; else after taking 1, bit 0 is the back showing, bits 1-2 the mark (a
    /// cream layer only), bit 3 a leaf turned half round.
    pub looks: Vec<u8>,
    /// How many layers lie on each square.
    pub layers: Vec<u8>,
    pub solved: bool,
}

/// The table after `folds` made one by one from the start: none when one of them can't be made.
pub fn play(p: &Puzzle, folds: &[Fold]) -> Option<View> {
    let key = p.replay(folds)?;
    let looks = p.looks(&key);
    Some(View { top: p.tops(&key), solved: p.crop(&looks) == p.target, looks, layers: key[..p.squares()].to_vec() })
}

/// The next fold of a shortest way to the target from the table after `folds`, or none when it shows the target or no way is left (undo).
pub fn hint(p: &Puzzle, folds: &[Fold]) -> Option<Fold> {
    p.search(p.replay(folds)?, HINT_DEPTH)?.first
}

// ---------------------------------------------------------------- search

/// A hasher for positions: they are many, and the standard one is slow.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// How the search came to a position: at what depth, by how many shortest ways, and by which first fold (an index into `moves`).
struct Came {
    depth: u32,
    ways: u64,
    first: usize,
}

/// The fewest folds from a position to the target, how many shortest ways there are, and the first fold of one of them.
struct Found {
    fewest: u32,
    ways: u64,
    first: Option<Fold>,
}

impl Puzzle {
    /// A breadth-first search of the positions reachable from `from` in at most `limit` folds, for the target; none if it
    /// isn't shown by then (or there are too many positions).
    fn search(&self, from: Key, limit: u32) -> Option<Found> {
        if self.shows_target(&from) {
            return Some(Found { fewest: 0, ways: 1, first: None });
        }
        let moves = self.moves();
        let mut seen: HashMap<Key, Came, BuildHasherDefault<Fnv>> = HashMap::default();
        seen.insert(from, Came { depth: 0, ways: 1, first: 0 });
        let mut now = vec![from];
        for depth in 1..=limit {
            let mut next = vec![];
            for key in &now {
                let (ways, first) = (seen[key].ways, seen[key].first);
                for (i, &m) in moves.iter().enumerate() {
                    let Some(child) = self.fold(key, m) else { continue };
                    match seen.entry(child) {
                        Entry::Vacant(v) => {
                            v.insert(Came { depth, ways, first: if depth == 1 { i } else { first } });
                            next.push(child);
                        }
                        Entry::Occupied(mut o) if o.get().depth == depth => o.get_mut().ways += ways,
                        Entry::Occupied(_) => {}
                    }
                }
            }
            let done: Vec<&Key> = next.iter().filter(|k| self.shows_target(k)).collect();
            if let Some(&k) = done.first() {
                return Some(Found { fewest: depth, ways: done.iter().map(|k| seen[*k].ways).sum(), first: Some(moves[seen[k].first]) });
            }
            if next.is_empty() || seen.len() > MAX_STATES {
                return None;
            }
            now = next;
        }
        None
    }
}

// ---------------------------------------------------------------- levels

/// What a level asks: the sheet, the creases, the marks and how hard the order is to find.
struct Spec {
    cols: usize,
    rows: usize,
    folds: u32,
    creases: usize,
    /// Pieces cut off the sheet's edge.
    cuts: usize,
    /// The target must not be a rectangle (every fourth level may be).
    irregular: bool,
    /// Marks printed: how many squares, and of how many kinds.
    marks: usize,
    kinds: u8,
    /// How many orders of the same folds, at least, must fail.
    wrong: usize,
}

fn spec(level: u32) -> Spec {
    let l = level.clamp(1, 100) as usize;
    let (cols, rows) = match l {
        1..=3 => (3, 3),
        4..=6 => (3, 4),
        7..=14 => (4, 4),
        15..=26 => (4, 5),
        27..=50 => (5, 5),
        51..=72 => (5, 6),
        _ => (6, 6),
    };
    let folds = match l {
        1..=6 => 1,
        7..=26 => 2,
        27..=50 => 3,
        51..=72 => 4,
        73..=88 => 5,
        _ => 6,
    };
    Spec {
        cols,
        rows,
        folds,
        creases: match l {
            1..=2 => 1,
            3..=6 => 2,
            7..=14 => 3,
            15..=50 => 4,
            _ => 5,
        },
        cuts: if l <= 2 { 0 } else { (l / 25 + 1).min(3) },
        irregular: l >= 7 && l % 4 != 0,
        marks: (cols * rows * (18 + l / 6) / 100).max(2),
        kinds: 1 + u8::from(l > 6) + u8::from(l > 20),
        wrong: match folds {
            1 => 0,
            2 => 1,
            3 => 2,
            4 => 3,
            _ => 4,
        },
    }
}

/// Whether the squares kept form one piece.
fn connected(cols: usize, rows: usize, kept: &[bool]) -> bool {
    let Some(first) = kept.iter().position(|&k| k) else { return false };
    let mut seen = vec![false; kept.len()];
    let mut stack = vec![first];
    seen[first] = true;
    while let Some(c) = stack.pop() {
        let (x, y) = (c % cols, c / cols);
        let around = [(x > 0).then(|| c - 1), (x + 1 < cols).then(|| c + 1), (y > 0).then(|| c - cols), (y + 1 < rows).then(|| c + cols)];
        for n in around.into_iter().flatten() {
            if kept[n] && !seen[n] {
                seen[n] = true;
                stack.push(n);
            }
        }
    }
    seen == kept
}

/// The squares of a sheet: a rectangle with `cuts` pieces taken off its edge (a block off a corner or the middle of a side, or a
/// stair), each also off the other side half the time, so the shapes are L, T, U or stepped, and in one piece.
fn sheet(rng: &mut Rng, s: &Spec) -> Vec<bool> {
    let (cols, rows) = (s.cols, s.rows);
    let mut kept = vec![true; cols * rows];
    for _ in 0..s.cuts {
        let (w, h) = (1 + rng.below(cols / 2), 1 + rng.below(rows / 2));
        let (x0, y0) = ([0, cols - w, (cols - w) / 2][rng.below(3)], [0, rows - h, (rows - h) / 2][rng.below(3)]);
        let stair = rng.below(3) == 0;
        let (flip_x, flip_y) = (x0 > 0, y0 > 0);
        let mut gone: Vec<usize> = (0..cols * rows)
            .filter(|&c| {
                let (x, y) = (c % cols, c / cols);
                if stair {
                    // a stair off the corner the block would be in
                    let (dx, dy) = (if flip_x { cols - 1 - x } else { x }, if flip_y { rows - 1 - y } else { y });
                    dx + dy + 1 < w.max(h) + 1
                } else {
                    (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y)
                }
            })
            .collect();
        if rng.below(2) == 0 {
            gone.extend(gone.clone().into_iter().map(|c| c / cols * cols + (cols - 1 - c % cols)));
        }
        let mut after = kept.clone();
        for c in gone {
            after[c] = false;
        }
        if connected(cols, rows, &after) && after.iter().filter(|&&k| k).count() * 10 >= cols * rows * 6 {
            kept = after;
        }
    }
    kept
}

/// Creases: some of each direction (when the sheet has room for both), none twice.
fn creases(rng: &mut Rng, s: &Spec) -> Vec<Crease> {
    let lines = |vertical: bool| (1..if vertical { s.cols } else { s.rows }).map(move |at| Crease { vertical, at });
    let all: Vec<Crease> = lines(true).chain(lines(false)).collect();
    // lines near the edge fold a thin flap and keep the paper big: they come first, with some chance in it
    let near = |c: &Crease| c.at == 1 || c.at == if c.vertical { s.cols - 1 } else { s.rows - 1 };
    let mut rank: Vec<(usize, Crease)> = all.into_iter().map(|c| (rng.below(3) + 2 * usize::from(!near(&c)), c)).collect();
    rank.sort_by_key(|r| r.0);
    let all: Vec<Crease> = rank.into_iter().map(|r| r.1).collect();
    // one of each direction first (in a random order), then any
    let mut dirs = [true, false];
    rng.shuffle(&mut dirs);
    let mut picked: Vec<Crease> = dirs.iter().filter_map(|&v| all.iter().find(|c| c.vertical == v).copied()).take(s.creases).collect();
    let more: Vec<Crease> = all.into_iter().filter(|c| !picked.contains(c)).take(s.creases.saturating_sub(picked.len())).collect();
    picked.extend(more);
    picked.sort_by_key(|c| (!c.vertical, c.at));
    picked
}

impl Puzzle {
    /// `n` random folds from the start, each one that can be made: the position and the folds.
    fn walk(&self, rng: &mut Rng, n: u32) -> Option<(Key, Vec<Fold>)> {
        let moves = self.moves();
        let (mut key, mut folds) = (self.start(), vec![]);
        for _ in 0..n {
            let options: Vec<(Fold, Key)> = moves.iter().filter_map(|&m| self.fold(&key, m).map(|k| (m, k))).collect();
            if options.is_empty() {
                return None;
            }
            // the larger of two random folds' results is kept, so the paper doesn't shrink to nothing
            let wide = |o: &(Fold, Key)| o.1[..self.squares()].iter().filter(|&&n| n > 0).count();
            let (m, k) = *[rng.pick(&options), rng.pick(&options)].into_iter().max_by_key(|o| wide(o)).unwrap_or(&options[0]);
            folds.push(m);
            key = k;
        }
        Some((key, folds))
    }

    /// How many orders of these same folds can be made and don't show the target.
    fn wrong_orders(&self, folds: &[Fold]) -> usize {
        fn go(p: &Puzzle, folds: &[Fold], used: u32, key: Key) -> usize {
            if used.count_ones() as usize == folds.len() {
                return usize::from(!p.shows_target(&key));
            }
            (0..folds.len()).filter(|i| used & 1 << i == 0).filter_map(|i| p.fold(&key, folds[i]).map(|k| go(p, folds, used | 1 << i, k))).sum()
        }
        go(self, folds, 0, self.start())
    }

    /// A target that is worth showing: at least `least` squares of paper, wide and tall enough, with both sides of the
    /// paper in it and a printed mark, and (if `irregular`) not a rectangle.
    fn pleasing(&self, least: usize, irregular: bool) -> bool {
        let t = &self.target;
        let seen = t.cells.iter().filter(|&&l| l > 0).count();
        let backs = t.cells.iter().filter(|&&l| l > 0 && (l - 1) & 1 == 1).count();
        let marks = t.cells.iter().filter(|&&l| l > 2).count();
        t.cols >= 2 && t.rows >= 2 && seen >= least && backs > 0 && backs < seen && marks > 0 && (!irregular || seen < t.cells.len())
    }
}

/// One try at a level, `eased` times more forgiving than the spec: a sheet and its creases, a walk of random folds, and
/// what it shows as the target, kept when no shorter way makes it and few ways do, and when some other order of its folds fails.
fn attempt(rng: &mut Rng, s: &Spec, eased: u64, taken: &[Puzzle]) -> Option<Puzzle> {
    let kept = sheet(rng, s);
    let mut paper: Vec<u8> = kept.iter().map(|&k| u8::from(k)).collect();
    let squares: Vec<usize> = (0..paper.len()).filter(|&c| kept[c]).collect();
    for c in rng.sample(&squares, s.marks) {
        paper[c] += 1 + rng.below(s.kinds as usize) as u8;
    }
    let mut p = Puzzle { cols: s.cols, rows: s.rows, paper, creases: creases(rng, s), target: Target { cols: 0, rows: 0, cells: vec![] }, best: s.folds };
    let (end, folds) = p.walk(rng, s.folds)?;
    p.target = p.crop(&p.looks(&end));
    if taken.iter().any(|q| q.target == p.target) || !p.pleasing((s.cols * s.rows * 35 / 100).saturating_sub(eased as usize).max(4), s.irregular && eased < 2) || p.wrong_orders(&folds) < s.wrong.saturating_sub(eased as usize) {
        return None;
    }
    let found = p.search(p.start(), s.folds)?;
    (found.fewest == s.folds && found.ways <= MOST_WAYS).then_some(p)
}

/// Most shortest ways a level's target may be made by (orders of folds that don't touch each other count each).
const MOST_WAYS: u64 = 12;

/// Tries at a level before it asks for a little less.
const TRIES_PER_EASING: u64 = 400;

/// A level made after the ones before it, none of which may show its target.
fn make(level: u32, taken: &[Puzzle]) -> Puzzle {
    let s = spec(level);
    let mut rng = Rng::for_level("paper_fold", level);
    (0..).find_map(|n| attempt(&mut rng, &s, n / TRIES_PER_EASING, taken)).unwrap_or_else(|| unreachable!("the tries never end"))
}

thread_local! {
    /// The levels made so far, in order: a level is made after those before it (so no two share a target), and kept.
    static MADE: RefCell<Vec<Puzzle>> = const { RefCell::new(vec![]) };
}

/// Level 1 to 100.
pub fn level(level: u32) -> Puzzle {
    let level = level.clamp(1, 100) as usize;
    MADE.with_borrow_mut(|made| {
        while made.len() < level {
            let next = make(made.len() as u32 + 1, made);
            made.push(next);
        }
        made[level - 1].clone()
    })
}
