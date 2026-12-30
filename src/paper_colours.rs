//! Paper Colours: a sheet made of areas of coloured paper. Choose a colour and tap an area: all of it turns that colour, and
//! joins the neighbours that already have it. Make the whole sheet one colour in as few taps as it can be done: every level's
//! fewest is proven by a search (and no level is solved by the obvious first tap from level 25 on).
//!
//! A sheet is a grid of squares or of triangles; its cells are cut into *areas* (rings, fans, waves, tiles…) that are the
//! pieces of paper at the start. An area only ever joins others, so a position is one colour for each of the first areas.

use crate::rng::Rng;
use serde::Serialize;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Most areas at the start (a colour is three bits of a position's number) and most colours.
pub const MAX_AREAS: usize = 21;
pub const MAX_COLOURS: usize = 5;
/// The grids: squares, or triangles (an up one and a down one alternate along a row).
pub const SQUARE: u8 = 0;
pub const TRIANGLE: u8 = 1;
/// A triangle row's height when its sides are one unit.
const ROW: f64 = 0.866_025_403_784_438_6;
/// Positions a search may visit before a level is given up (the hint is allowed more: it may start from a worse position).
const LEVEL_SEARCH: usize = 120_000;
const HINT_SEARCH: usize = 3_000_000;
/// The level from which the obvious first tap is never part of a fewest way.
pub const TRICKY_FROM: u32 = 25;

#[derive(Clone, Serialize)]
pub struct Puzzle {
    pub kind: u8,
    pub cols: usize,
    pub rows: usize,
    /// The area of each cell, row by row.
    pub cells: Vec<u8>,
    /// The pairs of areas that touch along a side.
    pub edges: Vec<[u8; 2]>,
    /// Each area's colour at the start.
    pub colours: Vec<u8>,
    pub palette: u8,
    /// The fewest taps that make the sheet one colour (proven).
    pub best: u32,
}

// ---------------------------------------------------------------------------------------------------------------- rules

/// Which areas touch which, as bits.
struct Graph {
    touch: Vec<u32>,
}

impl Graph {
    fn new(n: usize, edges: &[[u8; 2]]) -> Graph {
        let mut touch = vec![0; n];
        for &[a, b] in edges {
            touch[a as usize] |= 1 << b;
            touch[b as usize] |= 1 << a;
        }
        Graph { touch }
    }

    /// The areas joined to `from` by touching and sharing its colour.
    fn group(&self, colours: &[u8], from: usize) -> u32 {
        let (mut seen, mut todo) = (1u32 << from, 1u32 << from);
        while todo != 0 {
            let i = todo.trailing_zeros() as usize;
            todo &= todo - 1;
            let next: u32 = members(self.touch[i] & !seen).filter(|&j| colours[j] == colours[from]).fold(0, |m, j| m | 1 << j);
            seen |= next;
            todo |= next;
        }
        seen
    }

    /// Every group, as a set of areas.
    fn groups(&self, colours: &[u8]) -> Vec<u32> {
        let mut all: Vec<u32> = vec![];
        let mut covered = 0u32;
        for i in 0..colours.len() {
            if covered >> i & 1 == 0 {
                let g = self.group(colours, i);
                covered |= g;
                all.push(g);
            }
        }
        all
    }
}

fn members(set: u32) -> impl Iterator<Item = usize> {
    (0..32).filter(move |&i| set >> i & 1 == 1)
}

fn one_colour(colours: &[u8]) -> bool {
    colours.iter().all(|&c| c == colours[0])
}

/// What a tap did.
#[derive(Serialize)]
pub struct Tapped {
    pub colours: Vec<u8>,
    /// The areas that turned: the whole group of the tapped one.
    pub turned: Vec<usize>,
    pub solved: bool,
}

/// Tap `area` with `colour`: None when it is that colour already (or the colour or area isn't there).
pub fn tap(edges: &[[u8; 2]], colours: &[u8], palette: u8, area: usize, colour: u8) -> Option<Tapped> {
    if area >= colours.len() || colour >= palette || colours[area] == colour {
        return None;
    }
    let turned = Graph::new(colours.len(), edges).group(colours, area);
    let mut now = colours.to_vec();
    members(turned).for_each(|i| now[i] = colour);
    Some(Tapped { solved: one_colour(&now), turned: members(turned).collect(), colours: now })
}

// -------------------------------------------------------------------------------------------------------------- search

/// A position as a number, with the colours named in the order they first appear (so that the same sheet in other paper
/// is the same position).
fn pack(colours: &[u8]) -> u64 {
    let mut name = [u8::MAX; MAX_COLOURS];
    let mut next = 0;
    colours.iter().fold(0, |key, &c| {
        if name[c as usize] == u8::MAX {
            name[c as usize] = next;
            next += 1;
        }
        key << 3 | name[c as usize] as u64
    })
}

/// A search for the fewest taps: depth first, each depth in turn, remembering the positions that can't be done in the taps left.
struct Search<'a> {
    graph: &'a Graph,
    palette: u8,
    failed: HashMap<u64, u32>,
    visited: usize,
    cap: usize,
    /// The way found, last tap first: (area, colour).
    way: Vec<(usize, u8)>,
}

impl Search<'_> {
    /// Whether `colours` can be made one colour in `left` taps; None when the search ran out of room.
    fn within(&mut self, colours: &[u8], left: u32) -> Option<bool> {
        let kinds = (0..self.palette).filter(|&c| colours.contains(&c)).count() as u32;
        // a tap takes away at most one colour
        if kinds <= 1 {
            return Some(true);
        }
        if kinds - 1 > left {
            return Some(false);
        }
        let key = pack(colours);
        if self.failed.get(&key).is_some_and(|&f| f >= left) {
            return Some(false);
        }
        self.visited += 1;
        if self.visited > self.cap {
            return None;
        }
        let mut tried: Vec<u64> = vec![];
        for g in self.graph.groups(colours) {
            let first = g.trailing_zeros() as usize;
            for colour in (0..self.palette).filter(|&c| c != colours[first]) {
                let mut now = colours.to_vec();
                members(g).for_each(|i| now[i] = colour);
                let k = pack(&now);
                if tried.contains(&k) {
                    continue;
                }
                tried.push(k);
                if self.within(&now, left - 1)? {
                    self.way.push((first, colour));
                    return Some(true);
                }
            }
        }
        self.failed.insert(key, left);
        Some(false)
    }

    /// The fewest taps from `colours`, and a way of that many (first tap first).
    fn fewest(&mut self, colours: &[u8]) -> Option<(u32, Vec<(usize, u8)>)> {
        for left in 0..=24 {
            self.way.clear();
            if self.within(colours, left)? {
                let way: Vec<_> = self.way.iter().rev().copied().collect();
                return Some((left, way));
            }
        }
        None
    }
}

fn solve(g: &Graph, colours: &[u8], palette: u8, cap: usize) -> Option<(u32, Vec<(usize, u8)>)> {
    Search { graph: g, palette, failed: HashMap::new(), visited: 0, cap, way: vec![] }.fewest(colours)
}

/// The fewest taps from `colours`: None when the search ran out of room.
pub fn fewest(edges: &[[u8; 2]], colours: &[u8], palette: u8) -> Option<u32> {
    solve(&Graph::new(colours.len(), edges), colours, palette, HINT_SEARCH).map(|(n, _)| n)
}

/// The next tap of a shortest way: the area, its new colour, and the areas that join it.
#[derive(Serialize)]
pub struct Hint {
    pub area: usize,
    pub colour: u8,
    pub joins: Vec<usize>,
}

/// None when the sheet is one colour already, or the search ran out of room.
pub fn hint(edges: &[[u8; 2]], colours: &[u8], palette: u8) -> Option<Hint> {
    let g = Graph::new(colours.len(), edges);
    let (_, way) = solve(&g, colours, palette, HINT_SEARCH)?;
    let &(area, colour) = way.first()?;
    let turned = tap(edges, colours, palette, area, colour)?;
    let now = g.group(&turned.colours, area);
    let before = g.group(colours, area);
    Some(Hint { area, colour, joins: members(now & !before).collect() })
}

/// 3 stars at the fewest taps, 2 within half as many again, else 1.
pub fn stars(best: u32, taps: u32) -> u8 {
    crate::tube_sort::stars(best as usize, taps as usize)
}

// ------------------------------------------------------------------------------------------------------------- layouts

/// Cells' middles, about the sheet's middle, and the sheet's width and height (a side is one unit).
fn middles(kind: u8, cols: usize, rows: usize) -> (Vec<(f64, f64)>, f64, f64) {
    if kind == SQUARE {
        let (w, h) = (cols as f64, rows as f64);
        ((0..cols * rows).map(|c| ((c % cols) as f64 + 0.5 - w / 2.0, (c / cols) as f64 + 0.5 - h / 2.0)).collect(), w, h)
    } else {
        let (w, h) = ((cols + 1) as f64 / 2.0, rows as f64 * ROW);
        let at = |c: usize| {
            let (i, r) = (c % cols, c / cols);
            let up = (i + r) % 2 == 0;
            (i as f64 / 2.0 + 0.5 - w / 2.0, (r as f64 + if up { 2.0 / 3.0 } else { 1.0 / 3.0 }) * ROW - h / 2.0)
        };
        ((0..cols * rows).map(at).collect(), w, h)
    }
}

/// The cells that share a side with cell `c`.
fn neighbours(kind: u8, cols: usize, rows: usize, c: usize) -> Vec<usize> {
    let (i, r) = (c % cols, c / cols);
    if kind == SQUARE {
        let mut all = vec![];
        if i > 0 {
            all.push(c - 1);
        }
        if i + 1 < cols {
            all.push(c + 1);
        }
        if r > 0 {
            all.push(c - cols);
        }
        if r + 1 < rows {
            all.push(c + cols);
        }
        all
    } else {
        let mut all = vec![];
        if i > 0 {
            all.push(c - 1);
        }
        if i + 1 < cols {
            all.push(c + 1);
        }
        // an up triangle sits on a down one, a down triangle under an up one
        if (i + r) % 2 == 0 && r + 1 < rows {
            all.push(c + cols);
        }
        if (i + r) % 2 == 1 && r > 0 {
            all.push(c - cols);
        }
        all
    }
}

/// How a family cuts a sheet: each cell's piece, and which pieces are the same by the sheet's symmetry (they get one colour).
struct Cut {
    piece: Vec<i64>,
    same: Vec<i64>,
}

const FAMILIES: usize = 6;

/// Cut the cells (their middles `at`, the sheet `w` × `h`) by family `f`, with this level's random choices.
fn cut(rng: &mut Rng, f: usize, at: &[(f64, f64)], w: f64, h: f64) -> Cut {
    let part = |rng: &mut Rng| 0.9 + rng.unit() * 0.9;
    let (piece, same): (Vec<i64>, Vec<i64>) = match f {
        // rings (diamond, square or round) cut into sectors
        0 => {
            let (metric, step, sectors, half) = (rng.below(3), part(rng), *rng.pick(&[1usize, 2, 4, 6, 8]), rng.unit() * 0.5 * (rng.below(2) as f64));
            at.iter()
                .map(|&(x, y)| {
                    let d = match metric {
                        0 => x.abs() + y.abs(),
                        1 => x.abs().max(y.abs()),
                        _ => x.hypot(y),
                    };
                    let ring = (d / step).floor() as i64;
                    let sector = if ring == 0 { 0 } else { ((y.atan2(x) + PI) / TAU * sectors as f64 + half).floor() as i64 % sectors as i64 };
                    (ring * 16 + sector, ring * 16 + sector.min(sectors as i64 - 1 - sector))
                })
                .unzip()
        }
        // a fan opening upwards from the middle of the bottom edge
        1 => {
            let (step, sectors) = (part(rng) * 1.3, rng.between(3, 8));
            at.iter()
                .map(|&(x, y)| {
                    let up = h / 2.0 - y;
                    let ring = (x.hypot(up) / step).floor() as i64;
                    let sector = ((up.atan2(x) / PI * sectors as f64).floor() as i64).clamp(0, sectors - 1);
                    (ring * 16 + sector, ring * 16 + sector.min(sectors - 1 - sector))
                })
                .unzip()
        }
        // waves, perhaps in columns
        2 => {
            let (amp, period, step, columns) = (0.4 + rng.unit() * 1.1, w * (0.6 + rng.unit() * 0.5), part(rng), *rng.pick(&[1.0, 1.0, 2.0, 3.0]));
            at.iter()
                .map(|&(x, y)| {
                    let band = ((y + amp * (TAU * x / period).cos() + 20.0) / step).floor() as i64;
                    let col = (((x + w / 2.0) / (w / columns)).floor() as i64).clamp(0, columns as i64 - 1);
                    (band * 16 + col, band * 16 + col.min(columns as i64 - 1 - col))
                })
                .unzip()
        }
        // tiles: blocks, or diamonds
        3 => {
            let (size, tilted) = (1.1 + rng.unit() * 1.6, rng.below(2) == 1);
            at.iter()
                .map(|&(x, y)| {
                    let (a, b) = if tilted { ((x + y) / size, (x - y) / size) } else { ((x + w / 2.0) / size, (y + h / 2.0) / size) };
                    let (i, j) = (a.floor() as i64, b.floor() as i64);
                    // the mirror image of a tile: left for right
                    let twin = if tilted { (-j - 1, -i - 1) } else { (((w / size).ceil() as i64) - 1 - i, j) };
                    let key = |(i, j): (i64, i64)| (i + 40) * 64 + j + 40;
                    (key((i, j)), key((i, j).min(twin)))
                })
                .unzip()
        }
        // chevrons
        4 => {
            let (slope, step) = (*rng.pick(&[0.5, 0.8, 1.2]), part(rng) * 1.2);
            at.iter()
                .map(|&(x, y)| {
                    let band = ((slope * x.abs() + y + 20.0) / step).floor() as i64;
                    (band, band)
                })
                .unzip()
        }
        // a pinwheel: rings whose sectors swirl
        _ => {
            let (step, sectors, swirl) = (part(rng), rng.between(3, 6), *rng.pick(&[0.25, 0.5, 1.0 / 3.0, 0.75]));
            at.iter()
                .map(|&(x, y)| {
                    let ring = (x.hypot(y) / step).floor() as i64;
                    let turn = ((y.atan2(x) + PI) / TAU * sectors as f64 + ring as f64 * swirl).floor() as i64;
                    let piece = if ring == 0 { 0 } else { ring * 16 + turn.rem_euclid(sectors) };
                    (piece, piece)
                })
                .unzip()
        }
    };
    Cut { piece, same }
}

/// A sheet cut into areas, not yet coloured: its cells' areas, the pairs that touch, and the colour group (symmetry class)
/// of each area. None when it has too few or too many areas.
struct Sheet {
    cells: Vec<u8>,
    edges: Vec<[u8; 2]>,
    class: Vec<i64>,
}

fn sheet(kind: u8, cols: usize, rows: usize, cut: &Cut, areas: std::ops::RangeInclusive<usize>) -> Option<Sheet> {
    let n = cols * rows;
    // an area is a piece's connected part
    let mut cells = vec![u8::MAX; n];
    let (mut count, mut class) = (0usize, vec![]);
    for start in 0..n {
        if cells[start] != u8::MAX {
            continue;
        }
        if count == MAX_AREAS {
            return None;
        }
        let mut todo = vec![start];
        cells[start] = count as u8;
        while let Some(c) = todo.pop() {
            for d in neighbours(kind, cols, rows, c) {
                if cells[d] == u8::MAX && cut.piece[d] == cut.piece[start] {
                    cells[d] = count as u8;
                    todo.push(d);
                }
            }
        }
        class.push(cut.same[start]);
        count += 1;
    }
    if !areas.contains(&count) {
        return None;
    }
    let mut edges: Vec<[u8; 2]> = vec![];
    for c in 0..n {
        for d in neighbours(kind, cols, rows, c) {
            let (a, b) = (cells[c], cells[d]);
            if a < b && !edges.contains(&[a, b]) {
                edges.push([a, b]);
            }
        }
    }
    edges.sort();
    Some(Sheet { cells, edges, class })
}

/// Colours for the areas: the same for areas of one class, none the same as a neighbour's, all `palette` colours used.
fn colour(rng: &mut Rng, s: &Sheet, palette: u8) -> Option<Vec<u8>> {
    let n = s.class.len();
    let mut classes: Vec<i64> = s.class.clone();
    classes.sort();
    classes.dedup();
    for _ in 0..30 {
        let by_class: HashMap<i64, u8> = classes.iter().map(|&c| (c, rng.below(palette as usize) as u8)).collect();
        let colours: Vec<u8> = (0..n).map(|a| by_class[&s.class[a]]).collect();
        if s.edges.iter().all(|e| colours[e[0] as usize] != colours[e[1] as usize]) && (0..palette).all(|c| colours.contains(&c)) {
            return Some(colours);
        }
    }
    None
}

/// What a level asks: the taps it takes, the colours, the areas at most, and whether the obvious tap must be wrong.
struct Spec {
    best: u32,
    palette: u8,
    areas: usize,
    tricky: bool,
}

fn spec(rng: &mut Rng, level: u32) -> Spec {
    let l = level.clamp(1, 100);
    // 2 taps in the first levels, 6 in the last
    let best = match l {
        1..=15 => 2,
        16..=40 => 3,
        41..=65 => 4,
        66..=88 => 5,
        _ => 6,
    };
    let palette = match l {
        1..=8 => 2,
        9..=25 => 2 + rng.below(2) as u8,
        26..=50 => 3,
        51..=70 => 3 + rng.below(2) as u8,
        71..=85 => 4,
        _ => 5,
    };
    Spec { best, palette, areas: (5 + (l as usize - 1) * 16 / 99).max(best as usize + 3), tricky: l >= TRICKY_FROM }
}

/// The first tap a player would make: the one that leaves the biggest joined area (every one that ties).
fn obvious(s: &Sheet, colours: &[u8], palette: u8) -> Vec<(usize, u8)> {
    let g = Graph::new(colours.len(), &s.edges);
    let size = |set: u32| members(set).map(|a| s.cells.iter().filter(|&&c| c as usize == a).count()).sum::<usize>();
    let mut taps: Vec<(usize, (usize, u8))> = vec![];
    for set in g.groups(colours) {
        let first = set.trailing_zeros() as usize;
        for c in (0..palette).filter(|&c| c != colours[first]) {
            let mut now = colours.to_vec();
            members(set).for_each(|i| now[i] = c);
            taps.push((size(g.group(&now, first)), (first, c)));
        }
    }
    let most = taps.iter().map(|t| t.0).max().unwrap_or(0);
    taps.into_iter().filter(|t| t.0 == most).map(|t| t.1).collect()
}

/// Whether the sheet has the fewest `want` (or within `slack` of it), and its obvious first tap is no start of a fewest way.
fn good(s: &Sheet, colours: &[u8], sp: &Spec, slack: u32) -> Option<u32> {
    let g = Graph::new(colours.len(), &s.edges);
    let (best, _) = solve(&g, colours, sp.palette, LEVEL_SEARCH)?;
    if best.abs_diff(sp.best) > slack || best < 2 {
        return None;
    }
    if sp.tricky {
        for (a, c) in obvious(s, colours, sp.palette) {
            let now = tap(&s.edges, colours, sp.palette, a, c)?.colours;
            if solve(&g, &now, sp.palette, LEVEL_SEARCH)?.0 + 1 == best {
                return None;
            }
        }
    }
    Some(best)
}

/// Level 1 to 100.
pub fn level(level: u32) -> Puzzle {
    let mut rng = Rng::for_level("paper_colours", level);
    let sp = spec(&mut rng, level);
    for attempt in 0.. {
        let kind = rng.below(2) as u8;
        let (cols, rows) = if kind == SQUARE { (rng.between(5, 8) as usize, rng.between(6, 9) as usize) } else { (rng.between(7, 12) as usize, rng.between(6, 10) as usize) };
        let (at, w, h) = middles(kind, cols, rows);
        // the families take turns, so neighbouring levels don't look alike
        let family = (level as usize + attempt / 20) % FAMILIES;
        let cut = cut(&mut rng, family, &at, w, h);
        let Some(s) = sheet(kind, cols, rows, &cut, sp.best as usize + 2..=sp.areas) else { continue };
        let Some(colours) = colour(&mut rng, &s, sp.palette) else { continue };
        // a level whose number of taps nothing reaches asks for one more or less after a while
        let slack = (attempt / 1500) as u32;
        if let Some(best) = good(&s, &colours, &sp, slack) {
            return Puzzle { kind, cols, rows, cells: s.cells, edges: s.edges, colours, palette: sp.palette, best };
        }
    }
    unreachable!()
}
