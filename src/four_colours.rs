//! Four Colours: a map of areas with four paints. Two areas that touch never share a colour. Some areas come painted; paint
//! the rest. Touching means sharing a border (at least `MIN_BORDER` cells of it), never a corner alone.
//!
//! A map is made on a fine grid (`W` × `H` cells): seeds spread evenly (Lloyd), cells given to the nearest seed through a
//! smooth warp, so the borders wander like a hand-drawn map. A map is kept only when every area is big enough for a
//! fingertip (`MIN_DEPTH`), is one piece, and no two areas touch in a doubtful way (a corner, or a border too short to
//! see). The map is then coloured, and paints are taken away while a logic solver still finishes the puzzle without
//! guessing; the rules it is allowed grow with the level:
//!   0 a single possibility (an area that touches three colours is the fourth),
//!   1 pairs and trios: areas that touch each other and share the same two (three) possibilities use them up,
//!   2 two steps: try a colour on an area, and if the singles and pairs after it run into a clash, it is not that colour,
//!   3 chains: whatever is true whichever way an area with two or three possibilities goes.
//! A puzzle that logic finishes has exactly one answer.

use crate::rng::Rng;

/// The grid every map is made on.
pub const W: usize = 60;
pub const H: usize = 76;
/// The shortest shared border (cells) that counts as touching: long enough to see and to put a finger on.
pub const MIN_BORDER: usize = 5;
/// How far (cells) the middle of an area is from its edge at least: a disc 6 cells across fits, 37 px at 390 px width.
const MIN_DEPTH: f64 = 2.5;
/// The most rules a puzzle may need.
pub const MAX_GRADE: u8 = 3;
/// How the cells of a map are written: a character for each area.
pub const CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

pub struct Puzzle {
    pub n: usize,
    /// The area of each cell, row by row.
    pub cells: Vec<u8>,
    /// Pairs of areas that touch.
    pub edges: Vec<[usize; 2]>,
    /// The paint each area comes with (0 to 3), or -1.
    pub fixed: Vec<i8>,
    pub solution: Vec<u8>,
    /// The rules the puzzle takes (0 to `MAX_GRADE`).
    pub grade: u8,
}

// ---------------------------------------------------------------- the map

/// A smooth warp of the plane: a few waves each way.
struct Warp([[f64; 5]; 6]);

impl Warp {
    fn new(rng: &mut Rng, amp: f64) -> Self {
        let mut waves = [[0.0; 5]; 6];
        for (i, w) in waves.iter_mut().enumerate() {
            let (angle, len) = (rng.unit() * std::f64::consts::TAU, 15.0 + rng.unit() * 17.0);
            *w = [angle.cos() * std::f64::consts::TAU / len, angle.sin() * std::f64::consts::TAU / len, rng.unit() * std::f64::consts::TAU, amp * (0.6 + 0.8 * rng.unit()) / 3.0, (i / 3) as f64];
        }
        Warp(waves)
    }

    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let mut out = [0.0; 2];
        for &[kx, ky, phase, amp, axis] in &self.0 {
            out[axis as usize] += amp * (kx * x + ky * y + phase).sin();
        }
        (x + out[0], y + out[1])
    }
}

#[derive(Clone, Copy)]
struct Seed {
    x: f64,
    y: f64,
    weight: f64,
}

/// Every cell to the nearest seed (the warped plane, the weights making some areas bigger).
fn label(seeds: &[Seed], spot: &[(f64, f64)]) -> Vec<u8> {
    spot.iter()
        .map(|&(x, y)| {
            let mut best = (f64::MAX, 0);
            for (i, s) in seeds.iter().enumerate() {
                let d = (x - s.x).powi(2) + (y - s.y).powi(2) - s.weight;
                if d < best.0 {
                    best = (d, i);
                }
            }
            best.1 as u8
        })
        .collect()
}

/// Seeds spread evenly: random places moved to the middle of their own area a few times.
fn spread(rng: &mut Rng, n: usize) -> Vec<Seed> {
    let mut seeds: Vec<Seed> = (0..n).map(|_| Seed { x: 3.0 + rng.unit() * (W as f64 - 6.0), y: 3.0 + rng.unit() * (H as f64 - 6.0), weight: 0.0 }).collect();
    let plain: Vec<(f64, f64)> = (0..W * H).map(|c| ((c % W) as f64 + 0.5, (c / W) as f64 + 0.5)).collect();
    for _ in 0..14 {
        let owner = label(&seeds, &plain);
        let mut sum = vec![(0.0, 0.0, 0.0); n];
        for (c, &o) in owner.iter().enumerate() {
            let s = &mut sum[o as usize];
            *s = (s.0 + plain[c].0, s.1 + plain[c].1, s.2 + 1.0);
        }
        for (s, t) in seeds.iter_mut().zip(&sum) {
            if t.2 > 0.0 {
                (s.x, s.y) = (t.0 / t.2, t.1 / t.2);
            }
        }
    }
    seeds
}

/// What is wrong with a map: the areas to move (one piece? big enough? no doubtful touch?), or the pairs that touch.
fn judge(cells: &[u8], n: usize) -> Result<Vec<[usize; 2]>, (Vec<usize>, f64)> {
    let mut bad = vec![];
    let mut score = 0.0;
    let at = |x: usize, y: usize| cells[y * W + x] as usize;
    // one piece each
    let mut seen = vec![false; W * H];
    let mut pieces = vec![0usize; n];
    for start in 0..W * H {
        if seen[start] {
            continue;
        }
        let a = cells[start] as usize;
        pieces[a] += 1;
        seen[start] = true;
        let mut stack = vec![start];
        while let Some(c) = stack.pop() {
            let (x, y) = (c % W, c / W);
            for o in [(x > 0).then(|| c - 1), (x + 1 < W).then(|| c + 1), (y > 0).then(|| c - W), (y + 1 < H).then(|| c + W)].into_iter().flatten() {
                if !seen[o] && cells[o] as usize == a {
                    seen[o] = true;
                    stack.push(o);
                }
            }
        }
    }
    for a in (0..n).filter(|&a| pieces[a] != 1) {
        bad.push(a);
        score += 20.0;
    }
    // room for a fingertip: some cell of the area is far from every edge cell of it
    for a in 0..n {
        let mine: Vec<usize> = (0..W * H).filter(|&c| cells[c] as usize == a).collect();
        let edge: Vec<(f64, f64)> = mine
            .iter()
            .filter(|&&c| {
                let (x, y) = (c % W, c / W);
                x == 0 || y == 0 || x + 1 == W || y + 1 == H || [c - 1, c + 1, c - W, c + W].iter().any(|&o| cells[o] as usize != a)
            })
            .map(|&c| ((c % W) as f64, (c / W) as f64))
            .collect();
        let deep = mine.iter().map(|&c| edge.iter().map(|&(x, y)| (((c % W) as f64 - x).powi(2) + ((c / W) as f64 - y).powi(2)).sqrt()).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
        if deep < MIN_DEPTH {
            bad.push(a);
            score += (MIN_DEPTH - deep) * 4.0 + 1.0;
        }
    }
    // what touches what
    let mut border = vec![0usize; n * n];
    let mut corner = vec![false; n * n];
    for y in 0..H {
        for x in 0..W {
            let a = at(x, y);
            if x + 1 < W && at(x + 1, y) != a {
                border[a * n + at(x + 1, y)] += 1;
                border[at(x + 1, y) * n + a] += 1;
            }
            if y + 1 < H && at(x, y + 1) != a {
                border[a * n + at(x, y + 1)] += 1;
                border[at(x, y + 1) * n + a] += 1;
            }
            if x + 1 < W && y + 1 < H {
                for (p, q) in [(a, at(x + 1, y + 1)), (at(x + 1, y), at(x, y + 1))] {
                    if p != q {
                        corner[p * n + q] = true;
                        corner[q * n + p] = true;
                    }
                }
            }
        }
    }
    let mut edges = vec![];
    for a in 0..n {
        for b in a + 1..n {
            let len = border[a * n + b];
            if len >= MIN_BORDER {
                edges.push([a, b]);
            } else if len > 0 || corner[a * n + b] {
                bad.extend([a, b]);
                score += 1.0 + (MIN_BORDER - len) as f64;
            }
        }
    }
    if bad.is_empty() { Ok(edges) } else { Err((bad, score)) }
}

/// A map of `n` areas that passes `judge`: its cells and the pairs that touch.
fn make_map(rng: &mut Rng, n: usize) -> (Vec<u8>, Vec<[usize; 2]>) {
    let unit = ((W * H) as f64 / n as f64).sqrt();
    for _ in 0..200 {
        let warp = Warp::new(rng, (0.13 * unit).clamp(1.2, 3.0));
        let spot: Vec<(f64, f64)> = (0..W * H).map(|c| warp.at((c % W) as f64 + 0.5, (c / W) as f64 + 0.5)).collect();
        let mut seeds = spread(rng, n);
        for s in &mut seeds {
            s.weight = (rng.unit() - 0.5) * 0.2 * unit * unit;
        }
        // move one area at fault a little at a time, keeping what does not make the map worse
        let mut cells = label(&seeds, &spot);
        let mut score = match judge(&cells, n) {
            Ok(edges) => return (cells, edges),
            Err((_, score)) => score,
        };
        let mut faults = match judge(&cells, n) {
            Err((bad, _)) => bad,
            Ok(_) => vec![],
        };
        for _ in 0..1500 {
            let a = faults[rng.below(faults.len())];
            let was = seeds[a];
            let s = &mut seeds[a];
            s.x = (s.x + (rng.unit() - 0.5) * 0.4 * unit).clamp(2.0, W as f64 - 2.0);
            s.y = (s.y + (rng.unit() - 0.5) * 0.4 * unit).clamp(2.0, H as f64 - 2.0);
            s.weight = (s.weight + (rng.unit() - 0.5) * 0.1 * unit * unit).clamp(-0.25 * unit * unit, 0.25 * unit * unit);
            cells = label(&seeds, &spot);
            match judge(&cells, n) {
                Ok(edges) => return (cells, edges),
                Err((bad, now)) if now <= score => {
                    (score, faults) = (now, bad);
                }
                Err(_) => seeds[a] = was,
            }
        }
    }
    panic!("four_colours: no map of {n} areas");
}

// ---------------------------------------------------------------- the logic

/// The graph of a map: who touches whom, and the trios that all touch.
struct Graph {
    n: usize,
    next: Vec<Vec<usize>>,
    edges: Vec<[usize; 2]>,
    trios: Vec<[usize; 3]>,
}

impl Graph {
    fn new(n: usize, edges: &[[usize; 2]]) -> Self {
        let mut next = vec![vec![]; n];
        for &[a, b] in edges {
            next[a].push(b);
            next[b].push(a);
        }
        let mut trios = vec![];
        for &[a, b] in edges {
            for &c in &next[a] {
                if c > b && next[b].contains(&c) {
                    trios.push([a, b, c]);
                }
            }
        }
        Graph { n, next, edges: edges.to_vec(), trios }
    }

    fn touch(&self, a: usize, b: usize) -> bool {
        self.next[a].contains(&b)
    }
}

const ALL: u8 = 0b1111;
fn ones(m: u8) -> u32 {
    m.count_ones()
}

/// Take the possibilities `gone` from an area; false when none are left.
fn strike(cand: &mut [u8], v: usize, gone: u8) -> bool {
    cand[v] &= !gone;
    cand[v] != 0
}

/// Rule 0: an area with one possibility takes it from everything it touches. False: a clash.
fn singles(g: &Graph, cand: &mut [u8]) -> Option<bool> {
    let mut any = false;
    loop {
        let mut more = false;
        for v in 0..g.n {
            if ones(cand[v]) == 1 {
                for &u in &g.next[v] {
                    if cand[u] & cand[v] != 0 {
                        if !strike(cand, u, cand[v]) {
                            return None;
                        }
                        more = true;
                    }
                }
            }
        }
        if !more {
            return Some(any);
        }
        any = true;
    }
}

/// Rule 1: touching areas (two or three) with just as many possibilities between them use them up: what touches them all loses those.
fn groups(g: &Graph, cand: &mut [u8]) -> Option<bool> {
    let mut any = false;
    let act = |cand: &mut [u8], who: &[usize], union: u8| -> Option<bool> {
        let mut did = false;
        for v in 0..g.n {
            if !who.contains(&v) && who.iter().all(|&w| g.touch(v, w)) && cand[v] & union != 0 {
                if !strike(cand, v, union) {
                    return None;
                }
                did = true;
            }
        }
        Some(did)
    };
    for &[a, b] in &g.edges {
        if ones(cand[a]) > 1 && ones(cand[b]) > 1 && ones(cand[a] | cand[b]) == 2 {
            any |= act(cand, &[a, b], cand[a] | cand[b])?;
        }
    }
    for &[a, b, c] in &g.trios {
        if [a, b, c].iter().all(|&v| ones(cand[v]) > 1) {
            let union = cand[a] | cand[b] | cand[c];
            if ones(union) < 3 {
                return None;
            }
            if ones(union) == 3 {
                any |= act(cand, &[a, b, c], union)?;
            }
        }
    }
    Some(any)
}

/// Run the rules up to `tier` as far as they go, the cheapest first. Some(the dearest rule that was needed), or None on a clash.
fn settle(g: &Graph, cand: &mut [u8], tier: u8) -> Option<u8> {
    let mut used = 0;
    loop {
        if singles(g, cand)? {
            continue;
        }
        if tier >= 1 && groups(g, cand)? {
            used = used.max(1);
            continue;
        }
        if tier >= 2 {
            // a colour that leads to a clash in a step or two is out
            let mut gone = false;
            for v in 0..g.n {
                for c in 0..4 {
                    if cand[v] & (1 << c) != 0 && ones(cand[v]) > 1 {
                        let mut t = cand.to_vec();
                        t[v] = 1 << c;
                        if settle(g, &mut t, 1).is_none() {
                            if !strike(cand, v, 1 << c) {
                                return None;
                            }
                            gone = true;
                        }
                    }
                }
            }
            if gone {
                used = used.max(2);
                continue;
            }
        }
        if tier >= 3 {
            // what holds whichever way an area with two or three possibilities goes
            let mut gone = false;
            for v in 0..g.n {
                if !(2..=3).contains(&ones(cand[v])) {
                    continue;
                }
                let mut union = vec![0u8; g.n];
                let mut any = false;
                for c in 0..4 {
                    if cand[v] & (1 << c) != 0 {
                        let mut t = cand.to_vec();
                        t[v] = 1 << c;
                        if settle(g, &mut t, 1).is_some() {
                            any = true;
                            union.iter_mut().zip(&t).for_each(|(u, &x)| *u |= x);
                        }
                    }
                }
                if !any {
                    return None;
                }
                for u in 0..g.n {
                    if cand[u] & !union[u] != 0 {
                        if !strike(cand, u, !union[u]) {
                            return None;
                        }
                        gone = true;
                    }
                }
            }
            if gone {
                used = used.max(3);
                continue;
            }
        }
        return Some(used);
    }
}

/// Logic with the rules up to `tier` on a map with these paints: the answer and the dearest rule used, if it gets all the way.
fn logic(g: &Graph, fixed: &[i8], tier: u8) -> Option<(Vec<u8>, u8)> {
    let mut cand: Vec<u8> = fixed.iter().map(|&c| if c >= 0 { 1 << c } else { ALL }).collect();
    let used = settle(g, &mut cand, tier)?;
    cand.iter().all(|&m| ones(m) == 1).then(|| (cand.iter().map(|&m| m.trailing_zeros() as u8).collect(), used))
}

/// How many ways the map can be painted (up to `limit`) with these areas painted, by search: for the tests.
pub fn count_ways(n: usize, edges: &[[usize; 2]], fixed: &[i8], limit: usize) -> usize {
    fn go(g: &Graph, paint: &mut Vec<i8>, v: usize, limit: usize) -> usize {
        if v == g.n {
            return 1;
        }
        let was = paint[v];
        let mut ways = 0;
        for c in 0..4i8 {
            if (was < 0 || was == c) && g.next[v].iter().all(|&u| paint[u] != c) {
                paint[v] = c;
                ways += go(g, paint, v + 1, limit - ways);
                paint[v] = was;
                if ways >= limit {
                    break;
                }
            }
        }
        ways
    }
    go(&Graph::new(n, edges), &mut fixed.to_vec(), 0, limit)
}

/// A way to paint the whole map with all four paints (the search tries paints in the order the rng gives, areas with the most neighbours first).
fn paint_all(rng: &mut Rng, g: &Graph) -> Vec<u8> {
    fn go(g: &Graph, rng: &mut Rng, paint: &mut Vec<i8>, left: &mut usize) -> bool {
        // the area with the fewest paints left to it (most neighbours painted)
        let pick = (0..g.n).filter(|&v| paint[v] < 0).max_by_key(|&v| (g.next[v].iter().filter(|&&u| paint[u] >= 0).map(|&u| 1u32 << paint[u] as u32).fold(0u32, |a, b| a | b).count_ones(), g.next[v].len()));
        let Some(v) = pick else { return true };
        let mut order = [0i8, 1, 2, 3];
        rng.shuffle(&mut order);
        for c in order {
            if g.next[v].iter().all(|&u| paint[u] != c) {
                paint[v] = c;
                if *left == 0 {
                    return false;
                }
                *left -= 1;
                if go(g, rng, paint, left) {
                    return true;
                }
                paint[v] = -1;
            }
        }
        false
    }
    loop {
        let mut paint = vec![-1i8; g.n];
        let mut left = 20_000;
        if go(g, rng, &mut paint, &mut left) && (0..4).all(|c| paint.contains(&c)) {
            return paint.iter().map(|&c| c as u8).collect();
        }
    }
}

// ---------------------------------------------------------------- levels

/// Areas in a level: 8 on the first, 45 on the hundredth.
fn areas(level: u32) -> usize {
    8 + ((level.clamp(1, 100) - 1) as f64 * 37.0 / 99.0).round() as usize
}

/// The first levels teach: the areas left empty never touch each other, and each touches three paints, so it takes the fourth.
fn teaching(rng: &mut Rng, g: &Graph, level: u32) -> Option<(Vec<i8>, Vec<u8>)> {
    let want = 3 + level as usize / 5;
    for _ in 0..2000 {
        let paint = paint_all(rng, g);
        let mut order: Vec<usize> = (0..g.n).collect();
        rng.shuffle(&mut order);
        let mut empty: Vec<usize> = vec![];
        for v in order {
            let seen = g.next[v].iter().fold(0u8, |m, &u| m | 1 << paint[u]);
            if ones(seen) == 3 && g.next[v].iter().all(|u| !empty.contains(u)) && empty.len() < want {
                empty.push(v);
            }
        }
        // each one that stays empty must still see three paints from the painted ones
        if empty.len() == want {
            let fixed = (0..g.n).map(|v| if empty.contains(&v) { -1 } else { paint[v] as i8 }).collect();
            return Some((fixed, paint));
        }
    }
    None
}

/// Paints taken away one by one while logic still finishes, first with the simplest rules only, then with each dearer rule in turn:
/// what the dearer passes take away can only be found with that rule, so the puzzle really takes it. Down to `keep` painted, at most.
fn thin(rng: &mut Rng, g: &Graph, paint: &[u8], tier: u8, keep: usize) -> (Vec<i8>, u8) {
    let mut fixed: Vec<i8> = paint.iter().map(|&c| c as i8).collect();
    let mut left = g.n;
    for t in 0..=tier {
        let mut order: Vec<usize> = (0..g.n).filter(|&v| fixed[v] >= 0).collect();
        rng.shuffle(&mut order);
        for v in order {
            if left <= keep {
                break;
            }
            let was = std::mem::replace(&mut fixed[v], -1);
            if logic(g, &fixed, t).is_some() {
                left -= 1;
            } else {
                fixed[v] = was;
            }
        }
    }
    let grade = logic(g, &fixed, tier).map_or(0, |(_, used)| used);
    (fixed, grade)
}

/// The rules a level may use, and how many areas stay painted at the least (as a share).
fn demands(level: u32) -> (u8, f64) {
    match level {
        0..=6 => (0, 1.0),
        7..=40 => (0, 0.7 * (1.0 - (level as f64 - 7.0) / 27.0).max(0.0)),
        41..=60 => (1, 0.0),
        61..=85 => (2, 0.0),
        _ => (3, 0.0),
    }
}

/// A puzzle for `level`, its rules no dearer than `cap` (a daily one is made on a phone, in a moment).
fn made(rng: &mut Rng, level: u32, cap: u8) -> (Puzzle, u32) {
    let level = level.clamp(1, 100);
    let n = areas(level);
    let (tier, share) = demands(level);
    let tier = tier.min(cap);
    loop {
        let (cells, edges) = make_map(rng, n);
        let g = Graph::new(n, &edges);
        let (mut best, mut best_grade): (Option<(Vec<i8>, Vec<u8>)>, i32) = (None, -1);
        if level <= 6 {
            best = teaching(rng, &g, level);
            best_grade = 0;
        } else {
            for _ in 0..if tier >= 2 { 3 } else { 8 } {
                let paint = paint_all(rng, &g);
                let (fixed, grade) = thin(rng, &g, &paint, tier, (share * n as f64).ceil() as usize);
                if grade as i32 > best_grade || (grade as i32 == best_grade && best.as_ref().is_some_and(|b| fixed.iter().filter(|&&c| c >= 0).count() < b.0.iter().filter(|&&c| c >= 0).count())) {
                    best = Some((fixed, paint));
                    best_grade = grade as i32;
                }
                if grade >= tier {
                    break;
                }
            }
        }
        let Some((fixed, solution)) = best else { continue };
        let grade = best_grade as u8;
        return (Puzzle { n, cells, edges, fixed, solution, grade }, 20 + 6 * n as u32);
    }
}

/// Level 1 to 100.
pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("four_colours", level), level, MAX_GRADE)
}

/// The daily puzzle (days since 1970) as hard as level `like` of the 50 (the 2nd to the 100th).
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("four_colours.daily", day), like.clamp(1, 50) * 2, 1)
}

// ---------------------------------------------------------------- playing

pub struct Check {
    /// The pairs that touch and have the same paint.
    pub clash: Vec<[usize; 2]>,
    /// Every area painted.
    pub full: bool,
    pub solved: bool,
}

/// `paint`: each area's paint, or -1.
pub fn check(edges: &[[usize; 2]], paint: &[i8]) -> Check {
    let clash: Vec<[usize; 2]> = edges.iter().copied().filter(|&[a, b]| paint[a] >= 0 && paint[a] == paint[b]).collect();
    let full = paint.iter().all(|&c| c >= 0);
    Check { solved: full && clash.is_empty(), full, clash }
}

/// The cells of a puzzle as one text for each row.
pub fn rows(p: &Puzzle) -> Vec<String> {
    p.cells.chunks(W).map(|r| r.iter().map(|&a| CHARS[a as usize] as char).collect()).collect()
}
