//! Rolling Block: a stone block, 1 × 1 × 2, on a floor of tiles with gaps. A swipe tips it over an edge: standing it covers one
//! tile, lying two. Bring it to stand upright in the hole. Off the edge it falls and goes back to where it was (the fall costs
//! the move). A weak tile breaks under a standing block; a plate (any touch, or only a standing block) raises or lowers the
//! bridge tiles of its group. Every level's fewest moves is proven by a search of all the positions the block can come to.

use crate::rng::Rng;

/// A tile kind: nothing, plain stone, weak (breaks under a standing block), the hole, a plate any touch presses, a plate only a
/// standing block presses, and a bridge tile (there while its group is raised).
pub const GAP: u8 = 0;
pub const STONE: u8 = 1;
pub const WEAK: u8 = 2;
pub const GOAL: u8 = 3;
pub const SOFT: u8 = 4;
pub const HEAVY: u8 = 5;
pub const BRIDGE: u8 = 6;
/// How the block lies: standing on one tile, lying along x over two, lying along y over two.
pub const STAND: u8 = 0;
pub const LIE_X: u8 = 1;
pub const LIE_Y: u8 = 2;
/// Up, right, down, left.
const STEP: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// Plates and bridges come in groups; each is a bit of the mask of raised bridges.
pub const GROUPS: usize = 2;
/// The most columns or rows (a position's number is made of them).
const SIDE: usize = 16;
const POSITIONS: usize = SIDE * SIDE * 3 << GROUPS;
/// The level from which each new idea comes.
const WEAK_FROM: u32 = 15;
const PLATE_FROM: u32 = 35;
const HEAVY_FROM: u32 = 60;
const SECOND_GROUP_FROM: u32 = 80;
/// The shallow level that brings an idea in, and how many moves it takes at most.
const INTROS: [u32; 4] = [WEAK_FROM, PLATE_FROM, HEAVY_FROM, SECOND_GROUP_FROM];
const INTRO_MOVES: u32 = 7;

#[derive(Clone)]
pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// Each tile, row by row: a kind above.
    pub cells: Vec<u8>,
    /// The group (0 or 1) of each plate and bridge tile; 0 for the others.
    pub group: Vec<u8>,
    /// Where the block starts standing, and the hole (tiles).
    pub start: usize,
    pub goal: usize,
    /// The groups raised at the start (a bit each).
    pub up: u8,
    /// The fewest moves that bring the block upright into the hole.
    pub best: u32,
}

/// The block's place: its first tile (the left or upper one of two), how it lies, and the bridges raised.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State {
    pub x: i32,
    pub y: i32,
    pub o: u8,
    pub mask: u8,
}

/// Why the block fell: past an edge (or a bridge that went down under it), or through a weak tile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fall {
    Off,
    Weak,
}

/// What a swipe did.
pub struct Step {
    /// Where the block came to lie (the bridges as they were, when it fell).
    pub to: State,
    pub fall: Option<Fall>,
    /// It stands in the hole.
    pub solved: bool,
}

impl State {
    /// The tiles the block covers.
    fn feet(&self) -> ([(i32, i32); 2], usize) {
        let first = (self.x, self.y);
        match self.o {
            STAND => ([first, first], 1),
            LIE_X => ([first, (self.x + 1, self.y)], 2),
            _ => ([first, (self.x, self.y + 1)], 2),
        }
    }

    /// The block tipped over the edge towards `dir`.
    fn tipped(&self, dir: usize) -> State {
        let (x, y, o) = (self.x, self.y, self.o);
        let (dx, dy) = STEP[dir];
        let (nx, ny, no) = match (o, dx != 0) {
            // standing: lies over the next two tiles
            (STAND, true) => (if dx > 0 { x + 1 } else { x - 2 }, y, LIE_X),
            (STAND, false) => (x, if dy > 0 { y + 1 } else { y - 2 }, LIE_Y),
            // lying along the way it tips: stands at its far end; across it: rolls on, still lying
            (LIE_X, true) => (if dx > 0 { x + 2 } else { x - 1 }, y, STAND),
            (LIE_X, false) => (x, y + dy, LIE_X),
            (_, true) => (x + dx, y, LIE_Y),
            (_, false) => (x, if dy > 0 { y + 2 } else { y - 1 }, STAND),
        };
        State { x: nx, y: ny, o: no, mask: self.mask }
    }

    /// A number for the position, below `POSITIONS` (the block is on the floor, so x and y are not negative).
    fn key(&self) -> usize {
        ((self.y as usize * SIDE + self.x as usize) * 3 + self.o as usize) << GROUPS | self.mask as usize
    }

    fn from_key(k: usize) -> State {
        let (mask, k) = ((k & ((1 << GROUPS) - 1)) as u8, k >> GROUPS);
        let (o, k) = ((k % 3) as u8, k / 3);
        State { x: (k % SIDE) as i32, y: (k / SIDE) as i32, o, mask }
    }
}

impl Puzzle {
    /// The tile at (x, y), if it is on the grid.
    fn at(&self, (x, y): (i32, i32)) -> Option<usize> {
        ((0..self.cols as i32).contains(&x) && (0..self.rows as i32).contains(&y)).then(|| y as usize * self.cols + x as usize)
    }

    fn kind(&self, p: (i32, i32)) -> u8 {
        self.at(p).map_or(GAP, |c| self.cells[c])
    }

    /// The bit of a plate's or bridge's group in the mask.
    fn bit(&self, p: (i32, i32)) -> u8 {
        self.at(p).map_or(0, |c| 1 << self.group[c])
    }

    /// The start: standing on its tile, with the groups the level raises.
    pub fn first(&self) -> State {
        State { x: (self.start % self.cols) as i32, y: (self.start / self.cols) as i32, o: STAND, mask: self.up }
    }

    /// Whether the floor holds the block where it lies (with the bridges of `s.mask`).
    fn holds(&self, s: &State) -> Option<Fall> {
        let (feet, n) = s.feet();
        for &t in &feet[..n] {
            match self.kind(t) {
                GAP => return Some(Fall::Off),
                WEAK if s.o == STAND => return Some(Fall::Weak),
                BRIDGE if s.mask & self.bit(t) == 0 => return Some(Fall::Off),
                _ => {}
            }
        }
        None
    }

    /// The bridges as the plates under the block leave them.
    fn pressed(&self, s: &State) -> u8 {
        let (feet, n) = s.feet();
        feet[..n].iter().fold(s.mask, |mask, &t| {
            match self.kind(t) {
                SOFT => mask ^ self.bit(t),
                HEAVY if s.o == STAND => mask ^ self.bit(t),
                _ => mask,
            }
        })
    }

    /// Where the block is in the hole.
    fn home(&self, s: &State) -> bool {
        s.o == STAND && self.kind((s.x, s.y)) == GOAL
    }
}

/// Tip the block `s` towards `dir`. A fall leaves the block where it was; the step says where it tried to lie.
pub fn step(p: &Puzzle, s: &State, dir: usize) -> Step {
    let mut to = s.tipped(dir);
    if let Some(fall) = p.holds(&to) {
        return Step { to, fall: Some(fall), solved: false };
    }
    if p.home(&to) {
        return Step { to, fall: None, solved: true };
    }
    let pressed = State { mask: p.pressed(&to), ..to };
    // a bridge may go down under the block that pressed its plate
    if let Some(fall) = p.holds(&pressed) {
        return Step { to, fall: Some(fall), solved: false };
    }
    to = pressed;
    Step { to, fall: None, solved: false }
}

/// A search from a position: the moves to every position it reaches, and how many shortest ways there are to each.
struct Search {
    /// Moves to each position (`u32::MAX`: not reached), and the position and swipe it came from.
    dist: Vec<u32>,
    came: Vec<(usize, u8)>,
    ways: Vec<u64>,
    /// The positions in the order they were found: nearest first.
    order: Vec<usize>,
}

/// Every position reachable from `from` (the hole ends a way); with `until_home`, it stops at the first one in the hole.
fn explore(p: &Puzzle, from: &State, until_home: bool) -> Search {
    let mut q = Search { dist: vec![u32::MAX; POSITIONS], came: vec![(0, 0); POSITIONS], ways: vec![0; POSITIONS], order: vec![from.key()] };
    q.dist[from.key()] = 0;
    q.ways[from.key()] = 1;
    let mut head = 0;
    while head < q.order.len() {
        let k = q.order[head];
        head += 1;
        let s = State::from_key(k);
        if p.home(&s) {
            if until_home {
                break;
            }
            continue;
        }
        for dir in 0..4 {
            let m = step(p, &s, dir);
            if m.fall.is_some() {
                continue;
            }
            let n = m.to.key();
            if q.dist[n] == u32::MAX {
                q.dist[n] = q.dist[k] + 1;
                q.came[n] = (k, dir as u8);
                q.order.push(n);
            }
            if q.dist[n] == q.dist[k] + 1 {
                q.ways[n] += q.ways[k];
            }
        }
    }
    q
}

impl Search {
    /// The positions in the hole that were reached nearest, and the number of shortest ways to them.
    fn home(&self, p: &Puzzle) -> Option<(u32, u64)> {
        let first = self.order.iter().find(|&&k| p.home(&State::from_key(k)))?;
        let d = self.dist[*first];
        Some((d, self.order.iter().filter(|&&k| self.dist[k] == d && p.home(&State::from_key(k))).map(|&k| self.ways[k]).sum()))
    }
}

/// The fewest moves from the start, and the number of ways to do it: None when the hole can't be reached.
fn solve(p: &Puzzle) -> Option<(u32, u64)> {
    explore(p, &p.first(), false).home(p)
}

/// The next swipe of a shortest way into the hole from `s`: None when the block is home or no way is left (undo).
pub fn hint(p: &Puzzle, s: &State) -> Option<usize> {
    let q = explore(p, s, true);
    let mut k = *q.order.iter().find(|&&k| p.home(&State::from_key(k)))?;
    if q.dist[k] == 0 {
        return None;
    }
    while q.dist[q.came[k].0] > 0 {
        k = q.came[k].0;
    }
    Some(q.came[k].1 as usize)
}

/// Stars for a level done in `moves`: 3 at the fewest, 2 within half as many again, else 1 (as Harbour's).
pub fn stars(best: u32, moves: u32) -> u8 {
    if moves <= best {
        3
    } else if moves * 2 <= best * 3 {
        2
    } else {
        1
    }
}

// ---- making a level ----

/// What a level looks like.
struct Spec {
    level: u32,
    cols: usize,
    rows: usize,
    /// The moves the level should take.
    depth: u32,
    spurs: usize,
    /// The most weak tiles, and plate groups, a floor has (the level that brings an idea in has all of them).
    weak: usize,
    groups: usize,
    /// The chance (percent) that a plate is a heavy one.
    heavy: usize,
    /// How many moves more than `depth` a level may take (a level that brings an idea in takes `INTRO_MOVES` at most, and few).
    slack: u32,
    /// The most shortest ways a level may have.
    ways: u64,
}

fn spec(level: u32) -> Spec {
    let l = level.clamp(1, 100);
    let intro = INTROS.contains(&l);
    let cols = 5 + (l as usize * 4 / 100);
    let depth = 3 + (l - 1) * 25 / 99;
    Spec {
        level: l,
        cols,
        rows: cols + 4,
        depth: if intro { depth.min(INTRO_MOVES) - 2 } else { depth },
        spurs: 1 + l as usize / 12,
        weak: if l >= WEAK_FROM { 1 + (l - WEAK_FROM) as usize / 14 } else { 0 },
        groups: (l >= PLATE_FROM) as usize + (l >= SECOND_GROUP_FROM) as usize,
        heavy: match l {
            HEAVY_FROM => 100,
            _ if l > HEAVY_FROM => 50,
            _ => 0,
        },
        slack: if intro { 2 } else if l < 12 { 0 } else { 3 },
        ways: if l < 10 { 6 } else { 3 },
    }
}

/// The floor as a plain grid while it is made.
struct Floor {
    cols: usize,
    rows: usize,
    cells: Vec<u8>,
    group: Vec<u8>,
}

impl Floor {
    fn cell(&self, x: i32, y: i32) -> Option<usize> {
        ((0..self.cols as i32).contains(&x) && (0..self.rows as i32).contains(&y)).then(|| y as usize * self.cols + x as usize)
    }

    fn is_floor(&self, x: i32, y: i32) -> bool {
        self.cell(x, y).is_some_and(|c| self.cells[c] != GAP)
    }

    /// The floor tiles beside (x, y).
    fn neighbours(&self, x: i32, y: i32) -> usize {
        STEP.iter().filter(|(dx, dy)| self.is_floor(x + dx, y + dy)).count()
    }
}

/// Walk the block over an empty grid for `moves` tips, leaving stone under it, and keep away from its own trail so the floor
/// winds in corridors with few shortcuts. Returns the tiles in the order they were first laid, and those it stood on (the start excepted).
fn walk(rng: &mut Rng, f: &mut Floor, moves: usize) -> (Vec<usize>, Vec<usize>) {
    let start = State { x: rng.below(f.cols) as i32, y: rng.below(f.rows) as i32, o: STAND, mask: 0 };
    let (mut trail, mut stood) = (vec![], vec![]);
    let mut lay = |f: &mut Floor, (x, y): (i32, i32)| {
        let c = f.cell(x, y).expect("on the grid");
        if f.cells[c] == GAP {
            f.cells[c] = STONE;
            trail.push(c);
        }
    };
    lay(f, (start.x, start.y));
    let mut s = start;
    for _ in 0..moves {
        let mut pick: Option<(usize, State)> = None;
        for dir in 0..4 {
            let to = s.tipped(dir);
            let (feet, n) = to.feet();
            if feet[..n].iter().any(|&(x, y)| f.cell(x, y).is_none()) {
                continue;
            }
            let (now, m) = s.feet();
            // the cost of a tip: a tile laid already, and tiles it would crowd that are not part of the way it came
            let mut cost = rng.below(4);
            for &(x, y) in &feet[..n] {
                if f.is_floor(x, y) {
                    cost += 5;
                }
                let near = STEP.iter().filter(|(dx, dy)| f.is_floor(x + dx, y + dy) && !now[..m].contains(&(x + dx, y + dy)) && !feet[..n].contains(&(x + dx, y + dy))).count();
                cost += 4 * near;
            }
            if pick.is_none_or(|(c, _)| cost < c) {
                pick = Some((cost, to));
            }
        }
        let Some((_, to)) = pick else { break };
        s = to;
        let (feet, n) = s.feet();
        for &p in &feet[..n] {
            lay(f, p);
        }
        if s.o == STAND {
            stood.push(f.cell(s.x, s.y).expect("on the grid"));
        }
    }
    (trail, stood)
}

/// A tile of stone laid beside the floor, as a dead end or a decoy.
fn spur(rng: &mut Rng, f: &mut Floor) {
    let free: Vec<usize> = (0..f.cells.len()).filter(|&c| f.cells[c] == GAP && f.neighbours((c % f.cols) as i32, (c / f.cols) as i32) == 1).collect();
    if !free.is_empty() {
        f.cells[free[rng.below(free.len())]] = STONE;
    }
}

/// The grid cut down to the rows and columns that have floor in them, and where two of its tiles come to be.
fn crop(f: &Floor, keep: [usize; 2]) -> (Floor, [usize; 2]) {
    let used: Vec<usize> = (0..f.cells.len()).filter(|&c| f.cells[c] != GAP).collect();
    let (x0, x1) = used.iter().fold((usize::MAX, 0), |(a, b), &c| (a.min(c % f.cols), b.max(c % f.cols)));
    let (y0, y1) = used.iter().fold((usize::MAX, 0), |(a, b), &c| (a.min(c / f.cols), b.max(c / f.cols)));
    let (cols, rows) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut g = Floor { cols, rows, cells: vec![GAP; cols * rows], group: vec![0; cols * rows] };
    for y in 0..rows {
        for x in 0..cols {
            let from = (y + y0) * f.cols + x + x0;
            g.cells[y * cols + x] = f.cells[from];
            g.group[y * cols + x] = f.group[from];
        }
    }
    (g, keep.map(|c| (c / f.cols - y0) * cols + c % f.cols - x0))
}

/// Weak tiles under places the block would stand on its way to some hole a few moves nearer than the level asks, so that they are in the
/// way; returns that hole's tile (the level's hole is there, if it has weak tiles).
fn weaken(rng: &mut Rng, p: &mut Puzzle, s: &Spec, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let q = explore(p, &p.first(), false);
    let near = s.depth.saturating_sub(2).max(2)..=s.depth + s.slack;
    let ends: Vec<usize> = q.order.iter().copied().filter(|&k| near.contains(&q.dist[k]) && State::from_key(k).o == STAND && p.kind((State::from_key(k).x, State::from_key(k).y)) == STONE).collect();
    let &end = ends.get(rng.below(ends.len().max(1)))?;
    let mut standing = vec![];
    let mut k = end;
    while q.dist[k] > 1 {
        k = q.came[k].0;
        let st = State::from_key(k);
        if st.o == STAND && p.kind((st.x, st.y)) == STONE {
            standing.push(st.y as usize * p.cols + st.x as usize);
        }
    }
    rng.shuffle(&mut standing);
    for &c in standing.iter().take(count) {
        p.cells[c] = WEAK;
    }
    let e = State::from_key(end);
    Some(e.y as usize * p.cols + e.x as usize)
}

/// One try: a winding floor with the level's ideas laid on it, and a hole for the block at the depth wanted.
fn attempt(rng: &mut Rng, s: &Spec) -> Option<Puzzle> {
    let mut f = Floor { cols: s.cols, rows: s.rows, cells: vec![GAP; s.cols * s.rows], group: vec![0; s.cols * s.rows] };
    let (trail, stood) = walk(rng, &mut f, s.depth as usize * 2 + 2);
    let start = trail[0];
    for _ in 0..s.spurs {
        spur(rng, &mut f);
    }
    let mut up = 0;
    let groups = if INTROS.contains(&s.level) { s.groups } else { rng.below(s.groups + 1) };
    for g in 0..groups {
        // a bridge of two tiles along the way, and its plate on a tile laid before it
        if trail.len() < 12 {
            return None;
        }
        let at = 6 + rng.below(trail.len() - 8);
        for &c in &trail[at..at + 2] {
            f.cells[c] = BRIDGE;
            f.group[c] = g as u8;
        }
        // the plate where the block stood on its way, before the bridge
        let early: Vec<usize> = stood.iter().copied().filter(|c| trail.iter().position(|t| t == c).is_some_and(|i| i < at - 1)).collect();
        if early.is_empty() {
            return None;
        }
        let plate = early[rng.below(early.len())];
        f.cells[plate] = if rng.below(100) < s.heavy { HEAVY } else { SOFT };
        f.group[plate] = g as u8;
        if rng.below(4) == 0 {
            up |= 1 << g;
        }
    }
    let (f, [start, _]) = crop(&f, [start, start]);
    let mut p = Puzzle { cols: f.cols, rows: f.rows, cells: f.cells, group: f.group, start, goal: start, up, best: 0 };
    let weak = if s.level == WEAK_FROM { s.weak } else { rng.below(s.weak + 1) };
    let pinned = weaken(rng, &mut p, s, weak);
    // the hole: a plain tile the block reaches standing, as deep as wanted
    let q = explore(&p, &p.first(), false);
    let mut best: Option<(u64, usize)> = None;
    for &k in &q.order {
        let st = State::from_key(k);
        let c = st.y as usize * p.cols + st.x as usize;
        if st.o != STAND || p.cells[c] != STONE || pinned.is_some_and(|g| g != c) || !(s.depth..=s.depth + s.slack).contains(&q.dist[k]) {
            continue;
        }
        // the one with the fewest shortest ways
        if best.is_none_or(|(w, _)| q.ways[k] < w) {
            best = Some((q.ways[k], c));
        }
    }
    let (_, goal) = best?;
    p.cells[goal] = GOAL;
    p.goal = goal;
    let (moves, ways) = solve(&p)?;
    p.best = moves;
    if ways > s.ways || !(s.depth..=s.depth + s.slack).contains(&moves) {
        return None;
    }
    let p = turned(pruned(p), rng.below(8));
    (tiles(&p) * 100 <= p.cols * p.rows * 68 && brings(&p, s.level) && matters(&p) && detours(&p)).then_some(p)
}

/// The level flipped across, flipped down and turned on its side (a wide one always, a square one by bit 2) so that it is never wider than
/// tall: the game plays the same every way round, and the short levels would otherwise come out alike.
fn turned(p: Puzzle, how: usize) -> Puzzle {
    let side = p.cols > p.rows || (how & 4 != 0 && p.cols == p.rows);
    let (cols, rows) = if side { (p.rows, p.cols) } else { (p.cols, p.rows) };
    let place = |c: usize| {
        let (mut x, mut y) = (c % p.cols, c / p.cols);
        if side {
            (x, y) = (y, x);
        }
        let x = if how & 1 != 0 { cols - 1 - x } else { x };
        let y = if how & 2 != 0 { rows - 1 - y } else { y };
        y * cols + x
    };
    let (mut cells, mut group) = (p.cells.clone(), p.group.clone());
    for c in 0..cells.len() {
        cells[place(c)] = p.cells[c];
        group[place(c)] = p.group[c];
    }
    Puzzle { cols, rows, cells, group, start: place(p.start), goal: place(p.goal), ..p }
}

/// How many tiles the floor has.
fn tiles(p: &Puzzle) -> usize {
    p.cells.iter().filter(|&&c| c != GAP).count()
}

/// The level without the floor the block could only come to after the fewest moves (the way and its dead ends stay, and the weak tiles it
/// could have stood on): a plain floor to read.
fn pruned(p: Puzzle) -> Puzzle {
    let mut plain = p.clone();
    plain.cells.iter_mut().filter(|c| **c == WEAK).for_each(|c| *c = STONE);
    let mut f = Floor { cols: p.cols, rows: p.rows, cells: vec![GAP; p.cells.len()], group: p.group.clone() };
    for q in [&p, &plain] {
        let search = explore(q, &q.first(), false);
        for &k in search.order.iter().filter(|&&k| search.dist[k] <= p.best) {
            let (feet, n) = State::from_key(k).feet();
            for &t in &feet[..n] {
                let c = p.at(t).expect("on the floor");
                f.cells[c] = p.cells[c];
            }
        }
    }
    let (f, [start, goal]) = crop(&f, [p.start, p.goal]);
    Puzzle { cols: f.cols, rows: f.rows, cells: f.cells, group: f.group, start, goal, ..p }
}

/// Whether a level that brings an idea in shows it (the others bring none).
fn brings(p: &Puzzle, level: u32) -> bool {
    let plates = |g: u8| (0..p.cells.len()).any(|c| [SOFT, HEAVY].contains(&p.cells[c]) && p.group[c] == g);
    match level {
        WEAK_FROM => p.cells.contains(&WEAK),
        PLATE_FROM => plates(0),
        HEAVY_FROM => p.cells.contains(&HEAVY),
        SECOND_GROUP_FROM => plates(1),
        _ => true,
    }
}

/// Whether the way is longer than a block heading straight there would need (a tip carries it about a tile and a half).
fn detours(p: &Puzzle) -> bool {
    let (dx, dy) = ((p.goal % p.cols).abs_diff(p.start % p.cols) as u32, (p.goal / p.cols).abs_diff(p.start / p.cols) as u32);
    p.best < 6 || p.best >= (dx + dy) * 2 / 3 + 4
}

/// Whether every idea the level holds changes its answer when it is taken away: a weak tile as plain stone, a plate as plain
/// stone.
fn matters(p: &Puzzle) -> bool {
    let changed = |q: Puzzle| solve(&q).map(|(m, _)| m) != Some(p.best);
    let mut plain = p.clone();
    plain.cells.iter_mut().filter(|c| **c == WEAK).for_each(|c| *c = STONE);
    (!p.cells.contains(&WEAK) || changed(plain)) && (0..p.cells.len()).filter(|&c| [SOFT, HEAVY].contains(&p.cells[c])).all(|c| {
        let mut q = p.clone();
        q.cells[c] = STONE;
        changed(q)
    })
}

/// Valid floors to choose from for a level, and the tries after which the best so far is taken.
const CHOICE: usize = 30;
const MAX_TRIES: usize = 6000;
/// The levels before this stay on small floors.
const SMALL_UNTIL: u32 = 12;

/// Level 1 to 100: the best of a few floors that suit it.
pub fn level(level: u32) -> Puzzle {
    let mut rng = Rng::for_level("rolling_block", level);
    let mut s = spec(level);
    let (mut best, mut found) = (None::<Puzzle>, 0);
    for tries in 1.. {
        match attempt(&mut rng, &s) {
            Some(p) => {
                found += 1;
                // the hardest, and of those the one with the most floor to go wrong on (the least in the first levels, which stay small)
                let rank = |p: &Puzzle| (p.best, if level < SMALL_UNTIL { usize::MAX - tiles(p) } else { tiles(p) });
                if best.as_ref().is_none_or(|b| rank(&p) > rank(b)) {
                    best = Some(p);
                }
            }
            // a level whose depth no floor reaches asks a move less after a while
            None if best.is_none() && tries % 300 == 0 && s.depth > 3 => s.depth -= 1,
            None => {}
        }
        if found == CHOICE || (best.is_some() && tries >= MAX_TRIES) {
            break;
        }
    }
    best.expect("a floor was found")
}
