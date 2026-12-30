//! Four Tiles (the pencil puzzle LITS): the board is cut into areas. In each area shade four squares that touch side by side
//! and make one of the shapes L, I, T or S (never the 2 × 2 square). All shaded squares are one piece, no 2 × 2 block is
//! fully shaded, and two pieces of one shape (turned or mirrored is the same shape) never touch side by side.
//!
//! A level has exactly one answer, and a solver that reasons like a person finds it with no guessing (`walk`): it keeps,
//! for every area, the ways its piece could still lie, and takes ways away by rules, the easiest first:
//!   1 a way goes when it makes a 2 × 2 with squares that are shaded for sure, or when a neighbouring area is left with
//!     no way that fits beside it (same shape touching, or a 2 × 2 across the border);
//!   2 a way goes when it would cut a shaded square off from the rest, and a square is shaded when leaving it out would;
//!   3 a way goes when trying it, and reasoning with 1 from there, leaves an area with no way at all.
//! The levels teach in turn: the first only needs rule 1's 2 × 2, the second the touching shapes, the third joining.

use crate::nurikabe::{blocks, neighbours, sea_without};
use crate::rng::Rng;
use serde::Serialize;

/// Squares in a piece.
const SIZE: usize = 4;
/// The shapes, as the screen draws them: L 0, I 1, T 2, S 3.
const L: u8 = 0;
const I: u8 = 1;
const T: u8 = 2;
const S: u8 = 3;
type Piece = [usize; SIZE];
/// A way an area's piece can lie, and its shape.
type Way = (Piece, u8);

pub struct Puzzle {
    pub size: usize,
    /// The area of each square, row by row.
    pub area: Vec<usize>,
    /// The shaded squares, in order.
    pub solution: Vec<usize>,
    /// How much reasoning the level takes (see `Walk::grade`).
    pub grade: u32,
}

// ---------------------------------------------------------------- shapes

/// The squares of the 2 × 2 block whose top-left square is `t`.
fn block(n: usize, t: usize) -> [usize; 4] {
    [t, t + 1, t + n, t + n + 1]
}

/// The most squares of the piece in one row or column.
fn longest_line(n: usize, piece: &Piece) -> usize {
    let in_line = |of: fn(usize, usize) -> usize, k: usize| piece.iter().filter(|&&o| of(n, o) == of(n, k)).count();
    piece.iter().map(|&k| in_line(|n, k| k / n, k).max(in_line(|n, k| k % n, k))).max().unwrap_or(0)
}

/// The shape of four squares that touch, or none for the 2 × 2 square.
fn shape_of(n: usize, piece: &Piece) -> Option<u8> {
    let degrees = piece.map(|k| neighbours(n, k).filter(|o| piece.contains(o)).count());
    if degrees.iter().all(|&d| d == 2) {
        return None;
    }
    Some(if degrees.contains(&3) {
        T
    } else {
        match longest_line(n, piece) {
            4 => I,
            3 => L,
            _ => S,
        }
    })
}

/// Every way four squares of `cells` touch to make a shape.
fn placements(n: usize, cells: &[usize]) -> Vec<Way> {
    let mut sets: Vec<Vec<usize>> = cells.iter().map(|&k| vec![k]).collect();
    for _ in 1..SIZE {
        let mut next: Vec<Vec<usize>> = vec![];
        for set in &sets {
            for &k in set {
                for o in neighbours(n, k).filter(|o| cells.contains(o) && !set.contains(o)) {
                    next.push([set.as_slice(), &[o]].concat());
                }
            }
        }
        next.iter_mut().for_each(|s| s.sort_unstable());
        next.sort_unstable();
        next.dedup();
        sets = next;
    }
    sets.into_iter()
        .filter_map(|s| {
            let piece = Piece::try_from(s).ok()?;
            Some((piece, shape_of(n, &piece)?))
        })
        .collect()
}

/// Whether two pieces of one shape touch side by side.
fn alike_and_touching(n: usize, a: &Way, b: &Way) -> bool {
    a.1 == b.1 && a.0.iter().any(|&k| neighbours(n, k).any(|o| b.0.contains(&o)))
}

/// Whether two pieces together fill a 2 × 2 block.
fn pooling(n: usize, a: &Way, b: &Way) -> bool {
    a.0.iter().any(|&k| blocks(n, k).any(|t| block(n, t).iter().all(|c| a.0.contains(c) || b.0.contains(c))))
}

// ---------------------------------------------------------------- reasoning

/// Why a way is taken away: the rules in the order a person tries them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Every way left for the area uses the square (or none does): not a rule, how a square is known at the start.
    Only,
    /// It would fill a 2 × 2 block.
    Pool,
    /// The neighbouring area would have only ways that touch it with the same shape.
    Touch,
    /// The neighbouring area would have no way that fits beside it.
    Squeeze,
    /// A shaded square would be cut off from the rest.
    Cut,
    /// A square nothing can go round: it is shaded.
    Bridge,
    /// Trying it, the reasoning runs into an area with no way.
    WhatIf,
    /// Only the hint says it: a mark of the player's that is not in the answer.
    Wrong,
}

/// How long a rule takes a person: what a way taken away by it adds to the grade.
fn weight(why: Why) -> u32 {
    match why {
        Why::Pool | Why::Touch | Why::Squeeze => 1,
        Why::Cut | Why::Bridge => 3,
        Why::WhatIf => 20,
        Why::Only | Why::Wrong => 0,
    }
}

struct Link {
    to: usize,
    /// `fits[p][q]`: way p of this area beside way q of the other.
    fits: Vec<Vec<bool>>,
}

/// What a board's areas allow.
struct Rules<'a> {
    n: usize,
    area: &'a [usize],
    cells: Vec<Vec<usize>>,
    ways: Vec<Vec<Way>>,
    /// Each area's links to the areas it shares a 2 × 2 block with.
    links: Vec<Vec<Link>>,
}

/// Which ways of each area are still possible.
type Alive = Vec<Vec<bool>>;

/// A way taken away, and why.
struct Cut {
    area: usize,
    way: usize,
    why: Why,
    /// The squares that show why.
    because: Vec<usize>,
}

/// What is known of each square: shaded or not, once the ways left agree.
type Known = Vec<Option<bool>>;

pub struct Step {
    pub cell: usize,
    pub shaded: bool,
    pub why: Why,
    /// The squares that show why.
    pub because: Vec<usize>,
}

/// A solver's walk through a level.
pub struct Walk {
    pub steps: Vec<Step>,
    pub solved: bool,
    /// The ways taken away, by the rule that did it.
    pub used: Vec<Why>,
}

impl Walk {
    /// How much reasoning: the rules used, each as heavy as it is hard.
    pub fn grade(&self) -> u32 {
        self.used.iter().map(|&w| weight(w)).sum()
    }
}

impl<'a> Rules<'a> {
    fn new(n: usize, area: &'a [usize]) -> Self {
        let areas = area.iter().max().map_or(0, |m| m + 1);
        let cells: Vec<Vec<usize>> = (0..areas).map(|a| (0..n * n).filter(|&k| area[k] == a).collect()).collect();
        let ways: Vec<Vec<Way>> = cells.iter().map(|c| placements(n, c)).collect();
        let mut links: Vec<Vec<Link>> = (0..areas).map(|_| vec![]).collect();
        let mut met = vec![vec![false; areas]; areas];
        for t in (0..n * n).filter(|&t| t % n + 1 < n && t / n + 1 < n) {
            let seen = block(n, t).map(|k| area[k]);
            for (a, b) in seen.iter().flat_map(|&a| seen.iter().map(move |&b| (a, b))).filter(|(a, b)| a < b) {
                met[a][b] = true;
            }
        }
        for (a, b) in (0..areas).flat_map(|a| (a + 1..areas).map(move |b| (a, b))).filter(|&(a, b)| met[a][b]) {
            let fits = |x: usize, y: usize| -> Vec<Vec<bool>> { ways[x].iter().map(|p| ways[y].iter().map(|q| !alike_and_touching(n, p, q) && !pooling(n, p, q)).collect()).collect() };
            let ab = fits(a, b);
            let ba = (0..ways[b].len()).map(|q| (0..ways[a].len()).map(|p| ab[p][q]).collect()).collect();
            links[a].push(Link { to: b, fits: ab });
            links[b].push(Link { to: a, fits: ba });
        }
        Rules { n, area, cells, ways, links }
    }

    fn start(&self) -> Alive {
        self.ways.iter().map(|w| vec![true; w.len()]).collect()
    }

    fn alive<'s>(&'s self, st: &'s Alive, a: usize) -> impl Iterator<Item = usize> + 's {
        (0..self.ways[a].len()).filter(move |&p| st[a][p])
    }

    /// For each square: shaded for sure (in every way left), and possibly shaded (in some way left).
    fn squares(&self, st: &Alive) -> (Vec<bool>, Vec<bool>) {
        let mut sure = vec![false; self.n * self.n];
        let mut maybe = vec![false; self.n * self.n];
        for a in 0..self.cells.len() {
            let left: Vec<&Piece> = self.alive(st, a).map(|p| &self.ways[a][p].0).collect();
            for &k in &self.cells[a] {
                let uses = left.iter().filter(|p| p.contains(&k)).count();
                sure[k] = uses > 0 && uses == left.len();
                maybe[k] = uses > 0;
            }
        }
        (sure, maybe)
    }

    /// The first area that the flood from `start` through `open` squares leaves out: a shaded
    /// square (`sure`) not reached, or an area with no open square reached.
    fn left_out(&self, open: &[bool], sure: &[bool], start: usize) -> Option<usize> {
        let mut seen = vec![false; self.n * self.n];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(k) = stack.pop() {
            for o in neighbours(self.n, k).collect::<Vec<_>>() {
                if open[o] && !seen[o] {
                    seen[o] = true;
                    stack.push(o);
                }
            }
        }
        (0..self.cells.len()).find(|&a| {
            let mut shaded = self.cells[a].iter().filter(|&&k| sure[k]).peekable();
            if shaded.peek().is_some() { shaded.any(|&k| !seen[k]) } else { !self.cells[a].iter().any(|&k| open[k] && seen[k]) }
        })
    }

    /// The ways the easy rules take away: the 2 × 2 blocks and the neighbours.
    fn sweep_local(&self, st: &Alive) -> Vec<Cut> {
        let n = self.n;
        let (sure, _) = self.squares(st);
        let mut cuts = vec![];
        for a in 0..self.cells.len() {
            for p in self.alive(st, a) {
                let piece = &self.ways[a][p].0;
                let pool = piece.iter().flat_map(|&k| blocks(n, k)).map(|t| block(n, t)).find(|b| b.iter().all(|c| piece.contains(c) || sure[*c]));
                if let Some(b) = pool {
                    cuts.push(Cut { area: a, way: p, why: Why::Pool, because: b.to_vec() });
                    continue;
                }
                for link in &self.links[a] {
                    let beside: Vec<usize> = self.alive(st, link.to).filter(|&q| link.fits[p][q]).collect();
                    if beside.is_empty() {
                        let all_alike = self.alive(st, link.to).all(|q| alike_and_touching(n, &self.ways[a][p], &self.ways[link.to][q]));
                        cuts.push(Cut { area: a, way: p, why: if all_alike { Why::Touch } else { Why::Squeeze }, because: self.cells[link.to].clone() });
                        break;
                    }
                }
            }
        }
        cuts
    }

    /// The ways the joining rules take away: one that cuts a shaded square off, and those that leave out a square
    /// the rest can't be joined without.
    fn sweep_joined(&self, st: &Alive) -> Vec<Cut> {
        let (sure, maybe) = self.squares(st);
        let mut cuts = vec![];
        for a in 0..self.cells.len() {
            for p in self.alive(st, a) {
                let piece = &self.ways[a][p].0;
                let open: Vec<bool> = (0..sure.len()).map(|k| if self.area[k] == a { piece.contains(&k) } else { maybe[k] }).collect();
                if let Some(out) = self.left_out(&open, &sure, piece[0]) {
                    cuts.push(Cut { area: a, way: p, why: Why::Cut, because: self.cells[out].clone() });
                }
            }
        }
        let Some(start) = sure.iter().position(|&s| s) else {
            return cuts;
        };
        for k in (0..sure.len()).filter(|&k| maybe[k] && !sure[k]) {
            let mut open = maybe.clone();
            open[k] = false;
            if self.left_out(&open, &sure, start).is_some() {
                let a = self.area[k];
                cuts.extend(self.alive(st, a).filter(|&p| !self.ways[a][p].0.contains(&k)).map(|p| Cut { area: a, way: p, why: Why::Bridge, because: vec![k] }));
            }
        }
        cuts
    }

    /// Takes the cuts away. False when an area is left with no way.
    fn apply(&self, st: &mut Alive, cuts: &[Cut]) -> bool {
        cuts.iter().for_each(|c| st[c.area][c.way] = false);
        st.iter().all(|a| a.contains(&true))
    }

    /// Rule 1 (and 2 when `joined`) until nothing more goes, each round's cuts handed to `seen`. False on a clash.
    fn settle(&self, st: &mut Alive, joined: bool, mut seen: impl FnMut(&Alive, &[Cut])) -> bool {
        loop {
            let mut cuts = self.sweep_local(st);
            if cuts.is_empty() && joined {
                cuts = self.sweep_joined(st);
            }
            if cuts.is_empty() {
                return true;
            }
            let fine = self.apply(st, &cuts);
            seen(st, &cuts);
            if !fine {
                return false;
            }
        }
    }

    /// Ways that trying them runs into a clash, by reasoning with rule 1.
    fn sweep_what_if(&self, st: &Alive) -> Vec<Cut> {
        let mut cuts = vec![];
        for a in (0..self.cells.len()).filter(|&a| self.alive(st, a).nth(1).is_some()) {
            for p in self.alive(st, a) {
                let mut trial = st.clone();
                trial[a] = (0..trial[a].len()).map(|q| q == p).collect();
                if !self.settle(&mut trial, false, |_, _| {}) {
                    cuts.push(Cut { area: a, way: p, why: Why::WhatIf, because: self.ways[a][p].0.to_vec() });
                }
            }
        }
        cuts
    }

    fn known(&self, st: &Alive) -> Known {
        let (sure, maybe) = self.squares(st);
        (0..sure.len()).map(|k| if sure[k] { Some(true) } else if !maybe[k] { Some(false) } else { None }).collect()
    }

    /// The squares that are known now and were not, each with what told it.
    fn learn(&self, before: &mut Known, st: &Alive, cuts: &[Cut], steps: &mut Vec<Step>) {
        let now = self.known(st);
        for k in (0..now.len()).filter(|&k| now[k] != before[k]) {
            let cut = cuts.iter().rev().find(|c| c.area == self.area[k]);
            let (why, because) = cut.map_or((Why::Only, self.cells[self.area[k]].clone()), |c| (c.why, c.because.clone()));
            steps.push(Step { cell: k, shaded: now[k] == Some(true), why, because });
        }
        *before = now;
    }

    /// A person's way through the level with the rules `skill` has: everything the easy rules give, then one round of
    /// the next rule, and back to the easy ones.
    fn walk(&self, skill: Skill) -> (Alive, Walk) {
        let mut st = self.start();
        let mut known: Known = vec![None; self.n * self.n];
        let mut walk = Walk { steps: vec![], solved: false, used: vec![] };
        self.learn(&mut known, &st, &[], &mut walk.steps);
        loop {
            let mut cuts = self.sweep_local(&st);
            if cuts.is_empty() && skill.joined {
                cuts = self.sweep_joined(&st);
            }
            if cuts.is_empty() && skill.what_if {
                cuts = self.sweep_what_if(&st);
            }
            if cuts.is_empty() {
                break;
            }
            walk.used.extend(cuts.iter().map(|c| c.why));
            if !self.apply(&mut st, &cuts) {
                break;
            }
            self.learn(&mut known, &st, &cuts, &mut walk.steps);
        }
        walk.solved = st.iter().all(|a| a.iter().filter(|&&on| on).count() == 1);
        (st, walk)
    }

    /// Up to `limit` answers (the shaded squares), by search.
    fn answers(&self, mut st: Alive, limit: usize, found: &mut Vec<Vec<usize>>) {
        if !self.settle(&mut st, true, |_, _| {}) {
            return;
        }
        let Some(a) = (0..self.cells.len()).filter(|&a| self.alive(&st, a).nth(1).is_some()).min_by_key(|&a| self.alive(&st, a).count()) else {
            let mut shaded: Vec<usize> = (0..self.cells.len()).flat_map(|a| self.alive(&st, a).flat_map(move |p| self.ways[a][p].0).collect::<Vec<_>>()).collect();
            shaded.sort_unstable();
            if check(self.n, self.area, &shaded).solved {
                found.push(shaded);
            }
            return;
        };
        for p in self.alive(&st, a) {
            let mut next = st.clone();
            next[a] = (0..next[a].len()).map(|q| q == p).collect();
            self.answers(next, limit, found);
            if found.len() >= limit {
                return;
            }
        }
    }
}

/// The answers of a board (up to `limit`): the shaded squares of each.
pub fn solve(n: usize, area: &[usize], limit: usize) -> Vec<Vec<usize>> {
    let rules = Rules::new(n, area);
    let mut found = vec![];
    rules.answers(rules.start(), limit, &mut found);
    found
}

/// A solver's steps through the board, one square at a time, and whether it found the whole answer.
pub fn steps(n: usize, area: &[usize]) -> (Vec<Step>, bool) {
    let (_, walk) = Rules::new(n, area).walk(Skill { joined: true, what_if: true });
    (walk.steps, walk.solved)
}

// ---------------------------------------------------------------- making a level

/// A board of `n` × `n` squares with `count` pieces laid in it: joined, no 2 × 2 block, and no two of a shape touching.
fn lay(rng: &mut Rng, n: usize, count: usize) -> Option<Vec<Piece>> {
    let every: Vec<Way> = placements(n, &(0..n * n).collect::<Vec<_>>());
    let mut laid: Vec<Way> = vec![];
    while laid.len() < count {
        let shaded = |k: usize| laid.iter().any(|l| l.0.contains(&k));
        let fit: Vec<&Way> = every
            .iter()
            .filter(|w| {
                w.0.iter().all(|&k| !shaded(k))
                    && (laid.is_empty() || w.0.iter().any(|&k| neighbours(n, k).any(shaded)))
                    && laid.iter().all(|l| !alike_and_touching(n, w, l))
                    && w.0.iter().flat_map(|&k| blocks(n, k)).all(|t| !block(n, t).iter().all(|&c| w.0.contains(&c) || shaded(c)))
            })
            .collect();
        if fit.is_empty() {
            return None;
        }
        laid.push(**rng.pick(&fit));
    }
    Some(laid.into_iter().map(|w| w.0).collect())
}

/// The area of each square when each piece grows into the squares around it, one square at a time.
fn grow(rng: &mut Rng, n: usize, pieces: &[Piece]) -> Vec<usize> {
    let mut area = vec![usize::MAX; n * n];
    pieces.iter().enumerate().for_each(|(a, p)| p.iter().for_each(|&k| area[k] = a));
    loop {
        let edge: Vec<(usize, usize)> = (0..n * n).filter(|&k| area[k] == usize::MAX).flat_map(|k| neighbours(n, k).filter(|&o| area[o] != usize::MAX).map(move |o| (k, o))).collect();
        if edge.is_empty() {
            return area;
        }
        let (k, o) = edge[rng.below(edge.len())];
        area[k] = area[o];
    }
}

/// Whether area `a` is one piece without square `k`.
fn whole_without(n: usize, area: &[usize], a: usize, k: usize) -> bool {
    let mine: Vec<bool> = (0..n * n).map(|o| area[o] == a && o != k).collect();
    sea_without(n, &mine, n * n)
}

/// Gives a square of `out` that the answer doesn't shade to a neighbouring area, so that way is gone. False when none can go.
fn trim(rng: &mut Rng, n: usize, area: &mut [usize], a: usize, truth: &Piece, out: &Piece) -> bool {
    let mut free: Vec<usize> = out.iter().copied().filter(|k| !truth.contains(k)).collect();
    rng.shuffle(&mut free);
    for k in free {
        let mut to: Vec<usize> = neighbours(n, k).map(|o| area[o]).filter(|&b| b != a).collect();
        to.sort_unstable();
        to.dedup();
        if !to.is_empty() && whole_without(n, area, a, k) {
            area[k] = to[rng.below(to.len())];
            return true;
        }
    }
    false
}

/// The rules a solver may use besides the easy ones: joining, trying a way out.
#[derive(Clone, Copy)]
struct Skill {
    joined: bool,
    what_if: bool,
}
const LOCAL: Skill = Skill { joined: false, what_if: false };
const JOINING: Skill = Skill { joined: true, what_if: false };
const EVERYTHING: Skill = Skill { joined: true, what_if: true };

/// What a board is made for: the rules its solver may use, and one it must use.
#[derive(Clone, Copy)]
pub enum Kind {
    /// The first lesson: four squares in each area, the 2 × 2 and what is next door.
    Squares,
    /// The second: same shapes never touch.
    Touching,
    /// The third: all joined.
    Joining,
    /// An ordinary level: the easy rules and joining.
    Plain,
    /// A hard one: trying ways out is allowed too.
    Hard,
}

impl Kind {
    fn aim(self) -> (Skill, &'static [Why]) {
        match self {
            Kind::Squares => (LOCAL, &[]),
            Kind::Touching => (LOCAL, &[Why::Touch]),
            Kind::Joining => (JOINING, &[Why::Cut, Why::Bridge, Why::Pool]),
            Kind::Plain => (JOINING, &[]),
            Kind::Hard => (EVERYTHING, &[]),
        }
    }
}

/// One try at a board: pieces, their areas, and the areas trimmed, a way at a time, until the solver finds the answer.
fn attempt(rng: &mut Rng, n: usize, count: usize, (skill, must): (Skill, &[Why])) -> Option<Puzzle> {
    let truth = lay(rng, n, count)?;
    let mut area = grow(rng, n, &truth);
    let mut shaded: Vec<usize> = truth.iter().flatten().copied().collect();
    shaded.sort_unstable();
    for _ in 0..4 * n * n {
        let rules = Rules::new(n, &area);
        // what-ifs are slow: only once the easy rules leave little to decide
        let (mut left, mut walk) = rules.walk(Skill { what_if: false, ..skill });
        let surplus: usize = (0..truth.len()).map(|a| rules.alive(&left, a).count() - 1).sum();
        if skill.what_if && !walk.solved && surplus <= 4 * truth.len() {
            (left, walk) = rules.walk(skill);
        }
        if walk.solved {
            let teaches = must.is_empty() || must.iter().any(|w| walk.used.contains(w));
            return (teaches && check(n, &area, &shaded).solved).then(|| Puzzle { size: n, area, solution: shaded, grade: walk.grade() });
        }
        // stuck: shut a way an area still has, by giving one of its squares to a neighbour
        let ways = &rules.ways;
        let mut open: Vec<(usize, Piece)> = (0..truth.len()).flat_map(|a| rules.alive(&left, a).map(move |p| (a, ways[a][p].0)).filter(|&(a, w)| w != truth[a]).collect::<Vec<_>>()).collect();
        rng.shuffle(&mut open);
        if !open.iter().any(|(a, out)| trim(rng, n, &mut area, *a, &truth[*a], out)) {
            return None;
        }
    }
    None
}

/// A board of `size` × `size` squares from `seed` (the same seed makes the same board), or none within `tries` attempts.
pub fn make(seed: u64, size: usize, kind: Kind, tries: usize) -> Option<Puzzle> {
    let mut rng = Rng::new(seed);
    let count = ((size * size) as f64 * 0.15).round() as usize;
    (0..tries).find_map(|_| attempt(&mut rng, size, count.max(2), kind.aim()))
}

// ---------------------------------------------------------------- playing

#[derive(Serialize)]
pub struct Check {
    /// The shape (0 to 3) of each square of a finished piece, else -1.
    pub shape: Vec<i8>,
    /// Squares that break a rule: a 2 × 2 block, two pieces of a shape touching, too many or four that don't touch in an area.
    pub bad: Vec<usize>,
    /// When every area holds a piece: the squares not joined to the biggest group.
    pub cut_off: Vec<usize>,
    pub solved: bool,
}

/// What a player has done: `shaded` holds squares of the board.
pub fn check(n: usize, area: &[usize], shaded: &[usize]) -> Check {
    let areas = area.iter().max().map_or(0, |m| m + 1);
    let mut on = vec![false; n * n];
    shaded.iter().for_each(|&k| on[k] = true);
    let mut shape = vec![-1i8; n * n];
    let mut bad = vec![false; n * n];
    let mut finished = 0;
    for a in 0..areas {
        let mine: Vec<usize> = (0..n * n).filter(|&k| area[k] == a && on[k]).collect();
        let piece = Piece::try_from(mine.clone()).ok().filter(|p| sea_without(n, &(0..n * n).map(|k| p.contains(&k)).collect::<Vec<_>>(), n * n));
        match piece.and_then(|p| shape_of(n, &p)) {
            Some(s) => {
                finished += 1;
                mine.iter().for_each(|&k| shape[k] = s as i8);
            }
            None => mine.iter().filter(|_| mine.len() >= SIZE).for_each(|&k| bad[k] = true),
        }
    }
    for k in (0..n * n).filter(|&k| on[k]) {
        if blocks(n, k).any(|t| block(n, t).iter().all(|&o| on[o])) {
            bad[k] = true;
        }
        for o in neighbours(n, k).filter(|&o| on[o] && area[o] != area[k] && shape[o] >= 0 && shape[o] == shape[k]) {
            bad[k] = true;
            bad[o] = true;
        }
    }
    let mut cut_off = vec![];
    let joined = sea_without(n, &on, n * n);
    if finished == areas && !joined {
        let mut group = vec![usize::MAX; n * n];
        let mut sizes = vec![];
        for start in 0..n * n {
            if !on[start] || group[start] != usize::MAX {
                continue;
            }
            let (mut stack, mut size) = (vec![start], 0);
            group[start] = sizes.len();
            while let Some(k) = stack.pop() {
                size += 1;
                for o in neighbours(n, k).collect::<Vec<_>>() {
                    if on[o] && group[o] == usize::MAX {
                        group[o] = sizes.len();
                        stack.push(o);
                    }
                }
            }
            sizes.push(size);
        }
        let main = (0..sizes.len()).max_by_key(|&g| (sizes[g], usize::MAX - g));
        cut_off = (0..n * n).filter(|&k| on[k] && Some(group[k]) != main).collect();
    }
    let bad: Vec<usize> = (0..n * n).filter(|&k| bad[k]).collect();
    let solved = finished == areas && bad.is_empty() && joined;
    Check { shape, bad, cut_off, solved }
}

/// One step toward the answer, and why.
#[derive(Serialize)]
pub struct Hint {
    pub cell: usize,
    /// Whether the square is shaded in the answer.
    pub shade: bool,
    pub why: Why,
    /// The squares that show why.
    pub because: Vec<usize>,
}

/// The next step from what the player has: a mark that is wrong, else the first square the solver knows that isn't marked.
/// `dots` are the squares marked as not shaded. None once solved.
pub fn hint(n: usize, area: &[usize], solution: &[usize], shaded: &[usize], dots: &[usize]) -> Option<Hint> {
    if solution.iter().all(|k| shaded.contains(k)) && shaded.len() == solution.len() {
        return None;
    }
    let wrong = shaded.iter().find(|k| !solution.contains(k)).map(|&k| (k, false)).or_else(|| dots.iter().find(|k| solution.contains(k)).map(|&k| (k, true)));
    if let Some((cell, shade)) = wrong {
        return Some(Hint { cell, shade, why: Why::Wrong, because: vec![] });
    }
    let (steps, _) = steps(n, area);
    steps
        .into_iter()
        .find(|s| if s.shaded { !shaded.contains(&s.cell) } else { !dots.contains(&s.cell) })
        .map(|s| Hint { cell: s.cell, shade: s.shaded, why: s.why, because: s.because })
        .or_else(|| solution.iter().find(|k| !shaded.contains(k)).map(|&cell| Hint { cell, shade: true, why: Why::Only, because: Rules::new(n, area).cells[area[cell]].clone() }))
}
