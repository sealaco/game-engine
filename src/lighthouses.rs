//! Lighthouses: a coast at night, seen from above. The lighthouses stand where they are; each throws one beam that you turn to one of
//! eight directions. A beam runs straight on, over ships and houses, until a rock, another lighthouse or the edge stops it. Every ship
//! must be lit and no house may be.
//!
//! A level is made backwards: lighthouses and rocks are laid, each lighthouse is given a direction, and ships are put on what the
//! beams light, houses on what other directions would light. Clues are added until one answer is left, then taken away again while
//! logic still finishes the puzzle without guessing; the rules it may use grow with the level:
//!   0 a house rules out a direction; a ship that only one lighthouse can reach (and not yet lit) pins that lighthouse to the
//!     directions that reach it,
//!   1 try a direction: if the rules of 0 then leave a ship nobody can light, the direction is out.
//! A puzzle that logic finishes has exactly one answer.

use crate::rng::Rng;

/// Up, then clockwise: N, NE, E, SE, S, SW, W, NW as (x, y) steps.
pub const DIRS: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
/// The most rules a puzzle may need.
pub const MAX_GRADE: u8 = 1;
/// Ships and houses are bits of a `u32`.
const MAX_THINGS: usize = 32;

pub struct Puzzle {
    pub w: usize,
    pub h: usize,
    /// Cells (row by row) holding a rock.
    pub rocks: Vec<usize>,
    pub towers: Vec<usize>,
    pub ships: Vec<usize>,
    pub houses: Vec<usize>,
    pub solution: Vec<u8>,
    /// The directions the lighthouses start in (none is right).
    pub start: Vec<u8>,
    /// The rules the puzzle takes (0 to `MAX_GRADE`).
    pub grade: u8,
}

/// What the player sees of a position: each beam's lit cells (nearest first), and what is lit.
pub struct Check {
    pub beams: Vec<Vec<usize>>,
    pub ships_lit: Vec<bool>,
    pub houses_lit: Vec<bool>,
    pub solved: bool,
}

// ---------------------------------------------------------------- the beams

/// A board's fixed things: what stops a beam, and the lighthouses' places.
struct Coast<'a> {
    w: usize,
    h: usize,
    stops: Vec<bool>,
    towers: &'a [usize],
}

impl<'a> Coast<'a> {
    fn new(w: usize, h: usize, rocks: &[usize], towers: &'a [usize]) -> Self {
        let mut stops = vec![false; w * h];
        for &c in rocks.iter().chain(towers) {
            stops[c] = true;
        }
        Coast { w, h, stops, towers }
    }

    /// The cells a beam from `from` lights going `dir`: on until a rock, a lighthouse or the edge.
    fn beam(&self, from: usize, dir: u8) -> Vec<usize> {
        let (dx, dy) = DIRS[dir as usize];
        let (mut x, mut y) = ((from % self.w) as i32, (from / self.w) as i32);
        let mut out = vec![];
        loop {
            (x, y) = (x + dx, y + dy);
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || self.stops[y as usize * self.w + x as usize] {
                return out;
            }
            out.push(y as usize * self.w + x as usize);
        }
    }
}

/// `cells` that are in `list`, as bits of its places.
fn bits(list: &[usize], cells: &[usize]) -> u32 {
    list.iter().enumerate().filter(|(_, c)| cells.contains(c)).fold(0, |m, (i, _)| m | 1 << i)
}

/// A puzzle's board, ready for logic: for each lighthouse and direction, the ships and houses its beam lights (as bits of the lists).
struct Model {
    towers: usize,
    /// All the ships' bits.
    ships: u32,
    ship: Vec<[u32; 8]>,
    house: Vec<[u32; 8]>,
    ship_cells: Vec<usize>,
    house_cells: Vec<usize>,
}

impl Model {
    fn new(coast: &Coast, ships: &[usize], houses: &[usize]) -> Self {
        let beams: Vec<[Vec<usize>; 8]> = coast.towers.iter().map(|&t| std::array::from_fn(|d| coast.beam(t, d as u8))).collect();
        Model {
            towers: coast.towers.len(),
            ships: if ships.len() == MAX_THINGS { u32::MAX } else { (1u32 << ships.len()) - 1 },
            ship: beams.iter().map(|b| std::array::from_fn(|d| bits(ships, &b[d]))).collect(),
            house: beams.iter().map(|b| std::array::from_fn(|d| bits(houses, &b[d]))).collect(),
            ship_cells: ships.to_vec(),
            house_cells: houses.to_vec(),
        }
    }
}

// ---------------------------------------------------------------- the logic

/// The directions each lighthouse may still have (bits), and, when asked for, the cells of the clues that narrowed each.
#[derive(Clone)]
struct Logic<'a> {
    m: &'a Model,
    cand: Vec<u8>,
    why: Option<Vec<Vec<usize>>>,
}

/// A lighthouse settled by logic, with the ships and houses (cells) that settled it.
pub struct Fix {
    pub tower: usize,
    pub dir: u8,
    pub cells: Vec<usize>,
}

impl<'a> Logic<'a> {
    /// Every direction that lights a house is out from the start.
    fn new(m: &'a Model, explain: bool) -> Self {
        let cand = (0..m.towers).map(|t| (0..8).filter(|&d| m.house[t][d] == 0).fold(0u8, |a, d| a | 1 << d)).collect();
        let why = explain.then(|| {
            (0..m.towers)
                .map(|t| (0..8).flat_map(|d| (0..m.house_cells.len()).filter(move |&i| m.house[t][d] >> i & 1 == 1)).map(|i| m.house_cells[i]).collect())
                .collect()
        });
        Logic { m, cand, why }
    }

    fn fixed(&self, t: usize) -> bool {
        self.cand[t].count_ones() == 1
    }

    fn dir(&self, t: usize) -> usize {
        self.cand[t].trailing_zeros() as usize
    }

    /// Ships lit by lighthouses that are settled.
    fn lit(&self) -> u32 {
        (0..self.m.towers).filter(|&t| self.fixed(t)).fold(0, |l, t| l | self.m.ship[t][self.dir(t)])
    }

    fn note(&mut self, t: usize, clue: usize) {
        if let Some(w) = &mut self.why {
            w[t].push(clue);
        }
    }

    /// One use of rule 0: a ship not yet lit that only one lighthouse can reach pins that lighthouse to the directions that reach it.
    /// Ok(whether anything changed); Err(ship) when a ship can no longer be lit (`usize::MAX`: a lighthouse has no direction left).
    fn step(&mut self) -> Result<bool, usize> {
        if self.cand.contains(&0) {
            return Err(usize::MAX);
        }
        let lit = self.lit();
        for s in (0..self.m.ship_cells.len()).filter(|&s| lit >> s & 1 == 0) {
            let reach: Vec<u8> = (0..self.m.towers).map(|t| (0..8).filter(|&d| self.cand[t] >> d & 1 == 1 && self.m.ship[t][d] >> s & 1 == 1).fold(0u8, |a, d| a | 1 << d)).collect();
            let mut who = (0..self.m.towers).filter(|&t| reach[t] != 0);
            match (who.next(), who.next()) {
                (None, _) => return Err(s),
                (Some(t), None) if self.cand[t] & !reach[t] != 0 => {
                    self.cand[t] = reach[t];
                    self.note(t, self.m.ship_cells[s]);
                    return Ok(true);
                }
                _ => {}
            }
        }
        Ok(false)
    }

    /// The first direction that leads to a clash by the rules up to `tier` is taken out. Ok(whether one was).
    fn try_once(&mut self, tier: u8) -> Result<bool, usize> {
        for t in (0..self.m.towers).filter(|&t| !self.fixed(t)) {
            for d in (0..8).filter(|&d| self.cand[t] >> d & 1 == 1) {
                let mut guess = Logic { m: self.m, cand: self.cand.clone(), why: None };
                guess.cand[t] = 1 << d;
                if let Err(s) = guess.settle(tier) {
                    self.cand[t] &= !(1 << d);
                    if s != usize::MAX {
                        self.note(t, self.m.ship_cells[s]);
                    }
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// One more deduction by the rules up to `tier`, the cheapest first. Ok(whether there was one).
    fn advance(&mut self, tier: u8) -> Result<bool, usize> {
        if self.step()? {
            return Ok(true);
        }
        for dearer in 1..=tier {
            if self.try_once(dearer - 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The rules up to `tier` as far as they go. Err(ship) on a clash.
    fn settle(&mut self, tier: u8) -> Result<(), usize> {
        while self.advance(tier)? {}
        if self.cand.contains(&0) { Err(usize::MAX) } else { Ok(()) }
    }

    /// All lighthouses settled and every ship lit.
    fn done(&self) -> bool {
        (0..self.m.towers).all(|t| self.fixed(t)) && self.lit() == self.m.ships
    }
}

/// Logic with the rules up to `tier`: the answer and the dearest rule used, if it gets all the way.
fn logic(m: &Model, tier: u8) -> Option<(Vec<u8>, u8)> {
    (0..=tier).find_map(|t| {
        let mut l = Logic::new(m, false);
        (l.settle(t).is_ok() && l.done()).then(|| (l.cand.iter().map(|c| c.trailing_zeros() as u8).collect(), t))
    })
}

/// The lighthouses in the order logic settles them, each with the clues that decided it (cells of ships and houses): for hints.
fn plan(p: &Puzzle) -> Vec<Fix> {
    let coast = Coast::new(p.w, p.h, &p.rocks, &p.towers);
    let m = Model::new(&coast, &p.ships, &p.houses);
    let mut l = Logic::new(&m, true);
    let mut out: Vec<Fix> = vec![];
    loop {
        let new: Vec<usize> = (0..m.towers).filter(|&t| l.fixed(t) && out.iter().all(|f| f.tower != t)).collect();
        for t in new {
            let mut cells = l.why.as_ref().map_or(vec![], |w| w[t].clone());
            cells.sort_unstable();
            cells.dedup();
            out.push(Fix { tower: t, dir: l.dir(t) as u8, cells });
        }
        if !matches!(l.advance(MAX_GRADE), Ok(true)) {
            return out;
        }
    }
}

/// How many lighthouses a single clue settles by itself, from the start: a ship only that lighthouse can reach (or a coast that leaves it
/// one direction). The others need facts put together, or the lighthouses settled before them.
pub fn lone(p: &Puzzle) -> usize {
    let coast = Coast::new(p.w, p.h, &p.rocks, &p.towers);
    let alone = |ships: &[usize], houses: &[usize]| {
        let m = Model::new(&coast, ships, houses);
        let mut l = Logic::new(&m, false);
        let _ = l.settle(MAX_GRADE);
        (0..p.towers.len()).filter(|&t| l.fixed(t)).collect::<Vec<usize>>()
    };
    let singles = p.ships.iter().map(|&c| alone(&[c], &[])).chain(p.houses.iter().map(|&c| alone(&[], &[c]))).chain([alone(&[], &[])]);
    let mut settled = vec![false; p.towers.len()];
    singles.flatten().for_each(|t| settled[t] = true);
    settled.into_iter().filter(|&s| s).count()
}

/// The ways to point the lighthouses (up to `limit`) that light every ship and no house, by search: for the tests.
pub fn solutions(p: &Puzzle, limit: usize) -> Vec<Vec<u8>> {
    let coast = Coast::new(p.w, p.h, &p.rocks, &p.towers);
    let m = Model::new(&coast, &p.ships, &p.houses);
    solutions_of(&m, limit)
}

fn solutions_of(m: &Model, limit: usize) -> Vec<Vec<u8>> {
    // ships the lighthouses from `t` on could still light, to give up early
    let mut later = vec![0u32; m.towers + 1];
    for t in (0..m.towers).rev() {
        later[t] = later[t + 1] | (0..8).filter(|&d| m.house[t][d] == 0).fold(0, |a, d| a | m.ship[t][d]);
    }
    fn go(m: &Model, later: &[u32], t: usize, lit: u32, dirs: &mut Vec<u8>, out: &mut Vec<Vec<u8>>, limit: usize) {
        if m.ships & !(lit | later[t]) != 0 {
            return;
        }
        if t == m.towers {
            out.push(dirs.clone());
            return;
        }
        for d in (0..8).filter(|&d| m.house[t][d] == 0) {
            dirs.push(d as u8);
            go(m, later, t + 1, lit | m.ship[t][d], dirs, out, limit);
            dirs.pop();
            if out.len() >= limit {
                return;
            }
        }
    }
    let mut out = vec![];
    go(m, &later, 0, 0, &mut vec![], &mut out, limit);
    out
}

// ---------------------------------------------------------------- levels

/// What a level asks for: the board, the things on it, and the dearest rule a puzzle may need.
struct Shape {
    w: usize,
    h: usize,
    towers: usize,
    rocks: usize,
    tier: u8,
    /// Houses that stay on the board at the least: they are what makes the lighthouses hold back.
    houses: usize,
}

/// How many puzzles are tried for the grade a level asks for before the best so far is taken.
const TRIES: usize = 60;

/// Levels 1 and 2 have one lighthouse, the hundredth nine on 8 × 10.
fn shape(level: u32) -> Shape {
    let t = (level.clamp(1, 100) - 1) as f64 / 99.0;
    let towers = if level <= 2 { 1 } else { (2.0 + 7.0 * t.powf(1.1)).round() as usize };
    Shape {
        w: (5.0 + 3.0 * t).round() as usize,
        h: (5.0 + 5.0 * t).round() as usize,
        towers,
        rocks: (2.0 + 10.0 * t).round() as usize,
        tier: match level {
            0..=30 => 0,
            _ => 1,
        },
        houses: towers.div_ceil(3),
    }
}

/// Is cell `a` next to `b` (a step in any of the eight directions)?
fn touching(w: usize, a: usize, b: usize) -> bool {
    (a % w).abs_diff(b % w) <= 1 && (a / w).abs_diff(b / w) <= 1
}

/// Lighthouses (no two touching) and rocks laid on a board, and a direction for each lighthouse whose beam runs at least two cells.
fn laid(rng: &mut Rng, s: &Shape) -> Option<(Vec<usize>, Vec<usize>, Vec<u8>)> {
    let mut cells: Vec<usize> = (0..s.w * s.h).collect();
    rng.shuffle(&mut cells);
    let mut towers: Vec<usize> = vec![];
    for &c in &cells {
        if towers.len() < s.towers && towers.iter().all(|&t| !touching(s.w, t, c)) {
            towers.push(c);
        }
    }
    let rocks: Vec<usize> = cells.iter().copied().filter(|c| !towers.contains(c)).take(s.rocks).collect();
    if towers.len() < s.towers {
        return None;
    }
    let coast = Coast::new(s.w, s.h, &rocks, &towers);
    let mut dirs = vec![];
    for &t in &towers {
        let ok: Vec<u8> = (0..8).filter(|&d| coast.beam(t, d).len() >= 2).collect();
        if ok.is_empty() {
            return None;
        }
        dirs.push(*rng.pick(&ok));
    }
    Some((towers, rocks, dirs))
}

/// Sorted, without repeats.
fn tidy(mut cells: Vec<usize>) -> Vec<usize> {
    cells.sort_unstable();
    cells.dedup();
    cells
}

/// One try at a puzzle for `s`: a board, then ships and houses, then only the clues logic needs. None if this layout gives no good one.
fn attempt(rng: &mut Rng, s: &Shape, thin: bool) -> Option<Puzzle> {
    let (towers, rocks, solution) = laid(rng, s)?;
    let coast = Coast::new(s.w, s.h, &rocks, &towers);
    let lit = tidy(towers.iter().zip(&solution).flat_map(|(&t, &d)| coast.beam(t, d)).collect());
    // a house is tempting where a wrong direction would light it: on the beam of a direction that is not the answer
    let ahead = &coast;
    let others = tidy(towers.iter().zip(&solution).flat_map(|(&t, &d)| (0..8).filter(move |&e| e != d).flat_map(move |e| ahead.beam(t, e))).filter(|c| !lit.contains(c)).collect());
    let (n_ships, n_houses) = (s.towers + 2, (s.towers + 1).max(2).min(others.len()));
    if lit.len() < n_ships || others.len() < s.houses {
        return None;
    }
    // ships that another direction could light too make the lighthouses depend on each other; houses on the way to a ship make them hold back
    let options: Vec<Vec<usize>> = towers.iter().flat_map(|&t| (0..8).map(move |d| ahead.beam(t, d))).collect();
    let contested: Vec<usize> = lit.iter().copied().filter(|c| options.iter().filter(|b| b.contains(c)).count() > 1).collect();
    let mut ships = rng.sample(if contested.len() >= n_ships { &contested } else { &lit }, n_ships);
    let decoys: Vec<usize> = others.iter().copied().filter(|c| options.iter().any(|b| b.contains(c) && ships.iter().any(|s| b.contains(s)))).collect();
    let mut houses = rng.sample(if decoys.len() >= n_houses { &decoys } else { &others }, n_houses);
    // one answer: a clue is added that the other answer breaks, until there is none
    loop {
        let found = solutions_of(&Model::new(&coast, &ships, &houses), 2);
        let Some(other) = found.iter().find(|f| **f != solution) else { break };
        let beams: Vec<usize> = towers.iter().zip(other).flat_map(|(&t, &d)| coast.beam(t, d)).collect();
        let new_ships: Vec<usize> = lit.iter().copied().filter(|c| !beams.contains(c) && !ships.contains(c)).collect();
        let new_houses: Vec<usize> = beams.iter().copied().filter(|c| !lit.contains(c) && !houses.contains(c)).collect();
        let all = [new_ships.as_slice(), new_houses.as_slice()].concat();
        if all.is_empty() || ships.len() >= MAX_THINGS || houses.len() >= MAX_THINGS {
            return None;
        }
        let pick = *rng.pick(&all);
        if new_ships.contains(&pick) { ships.push(pick) } else { houses.push(pick) }
    }
    if logic(&Model::new(&coast, &ships, &houses), s.tier).is_none() {
        return None;
    }
    if thin {
        thin_out(rng, &coast, &mut ships, &mut houses, s);
    }
    let grade = logic(&Model::new(&coast, &ships, &houses), s.tier)?.1;
    let start = solution.iter().map(|&d| (d + 1 + rng.below(7) as u8) % 8).collect();
    Some(Puzzle { w: s.w, h: s.h, rocks, towers, ships: tidy(ships), houses: tidy(houses), solution, start, grade })
}

/// A puzzle for `level`. The first levels keep every clue so that they teach alone; later ones are thinned to what logic still
/// finishes, and the dearest rule of the level's tier is asked for (every tenth level from the fifth is a breather that may do without it).
fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let s = shape(level);
    let ask = if level % 10 == 5 { 0 } else { s.tier };
    let mut best: Option<Puzzle> = None;
    for _ in 0..TRIES {
        if let Some(p) = attempt(rng, &s, level > 4) {
            if best.as_ref().is_none_or(|b| p.grade > b.grade) {
                best = Some(p);
            }
            if best.as_ref().is_some_and(|b| b.grade >= ask) {
                break;
            }
        }
    }
    // a board that gave no puzzle in all those tries is rare: the loop goes on until one comes
    let p = best.unwrap_or_else(|| loop {
        if let Some(p) = attempt(rng, &s, level > 4) {
            break p;
        }
    });
    let par_s = 10 + 12 * p.towers.len() as u32;
    (p, par_s)
}

/// Clues taken away one at a time (in a random order) while logic with the rules up to the level's tier still finishes the puzzle;
/// the houses never fall below the level's own count.
fn thin_out(rng: &mut Rng, coast: &Coast, ships: &mut Vec<usize>, houses: &mut Vec<usize>, s: &Shape) {
    let mut order: Vec<(bool, usize)> = ships.iter().map(|&c| (true, c)).chain(houses.iter().map(|&c| (false, c))).collect();
    rng.shuffle(&mut order);
    for (is_ship, c) in order {
        if !is_ship && houses.len() <= s.houses {
            continue;
        }
        let (mut a, mut b) = (ships.clone(), houses.clone());
        let list = if is_ship { &mut a } else { &mut b };
        list.retain(|&x| x != c);
        if !a.is_empty() && logic(&Model::new(coast, &a, &b), s.tier).is_some() {
            (*ships, *houses) = (a, b);
        }
    }
}

/// Level 1 to 100.
pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("lighthouses", level), level)
}

// ---------------------------------------------------------------- playing

/// The cells each beam lights for `dirs`, and what is lit.
pub fn check(w: usize, h: usize, rocks: &[usize], towers: &[usize], ships: &[usize], houses: &[usize], dirs: &[u8]) -> Check {
    let coast = Coast::new(w, h, rocks, towers);
    let beams: Vec<Vec<usize>> = towers.iter().zip(dirs).map(|(&t, &d)| coast.beam(t, d)).collect();
    let lit = |c: &usize| beams.iter().any(|b| b.contains(c));
    let ships_lit: Vec<bool> = ships.iter().map(lit).collect();
    let houses_lit: Vec<bool> = houses.iter().map(lit).collect();
    Check { solved: ships_lit.iter().all(|&l| l) && !houses_lit.iter().any(|&l| l), beams, ships_lit, houses_lit }
}

/// The next lighthouse to settle that is not yet pointed right in `dirs`, as logic settles them: for the hint.
pub fn hint(p: &Puzzle, dirs: &[u8]) -> Option<Fix> {
    plan(p).into_iter().find(|f| dirs[f.tower] != f.dir)
}
