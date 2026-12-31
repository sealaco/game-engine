//! Cats: a lawn of cells and some cats, each with a number. Grow a garden from every cat over neighbouring cells: each garden
//! holds its cat alone and exactly as many flowers as the cat's number, no grass is left over, and no garden covers a hedge
//! (a cell that is not lawn). Any division that keeps the rules wins; one is kept with the level for the hints.
//!
//! A level is made from a division: the lawn (with its hedges) is grown into gardens and a cat and flowers are put in each. Many
//! lawns have many answers, so flowers and cats are then moved about inside their gardens until two things hold as often as the level
//! asks: a simple player who sends every cat, in a random order, to its nearest flowers gets stuck (`greedy_stuck`), and few cells
//! could go to the garden beside them on their own with every number still right (`slack`). The levels climb in both.

use crate::rng::Rng;

/// The most cats on a lawn.
pub const MAX_CATS: usize = 16;
/// Games of the greedy player that measure how hard a level is.
pub const TRIALS: u32 = 24;
/// The least cells in a garden.
const MIN_GARDEN: usize = 3;
/// Whole lawns tried for one level, of which the one that fits best is taken.
const ATTEMPTS: u32 = 5;
/// Moves of a flower or a cat tried on one lawn.
const MOVES: u32 = 60;

pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// The cells no garden may cover.
    pub walls: Vec<usize>,
    /// Where each cat sits, and the flowers its garden must hold.
    pub cats: Vec<usize>,
    pub need: Vec<u32>,
    pub flowers: Vec<usize>,
    /// One division that keeps the rules: each cell's cat, or -1 for a hedge.
    pub solution: Vec<i8>,
}

// ---------------------------------------------------------------- the lawn

/// What the searches need of a puzzle, in one place; `flower` and `need` change while a level is made.
struct Lawn {
    wall: Vec<bool>,
    cats: Vec<usize>,
    need: Vec<u32>,
    flower: Vec<bool>,
    /// The lawn cells beside each cell.
    near: Vec<Vec<usize>>,
}

impl Lawn {
    fn new(cols: usize, rows: usize, wall: Vec<bool>, cats: Vec<usize>) -> Self {
        let near = (0..cols * rows)
            .map(|c| {
                let (x, y) = (c % cols, c / cols);
                let beside = [(x > 0).then(|| c - 1), (x + 1 < cols).then(|| c + 1), (y > 0).then(|| c - cols), (y + 1 < rows).then(|| c + cols)];
                beside.into_iter().flatten().filter(|&d| !wall[d]).collect()
            })
            .collect();
        Lawn { need: vec![0; cats.len()], flower: vec![false; wall.len()], wall, cats, near }
    }

    fn of(p: &Puzzle) -> Self {
        let mut wall = vec![false; p.cols * p.rows];
        p.walls.iter().for_each(|&c| wall[c] = true);
        let mut lawn = Lawn::new(p.cols, p.rows, wall, p.cats.clone());
        lawn.need.clone_from(&p.need);
        p.flowers.iter().for_each(|&c| lawn.flower[c] = true);
        lawn
    }

    fn flower_cells(&self) -> Vec<usize> {
        (0..self.flower.len()).filter(|&c| self.flower[c]).collect()
    }

    /// The cells reached from a cat through cells `ok` lets by (other cats' cells never).
    fn reach(&self, g: usize, ok: impl Fn(usize) -> bool) -> Vec<bool> {
        let mut seen = vec![false; self.wall.len()];
        let mut queue = vec![self.cats[g]];
        seen[self.cats[g]] = true;
        while let Some(c) = queue.pop() {
            for &d in &self.near[c] {
                if !seen[d] && ok(d) && !self.cats.contains(&d) {
                    seen[d] = true;
                    queue.push(d);
                }
            }
        }
        seen
    }
}

// ---------------------------------------------------------------- the search

/// Which gardens each cell may still belong to, one bit a cat.
type Domains = Vec<u16>;
/// The search nodes a hint may spend looking for a way on from a position.
const BUDGET: u32 = 4000;

impl Lawn {
    /// What each cell may be before anything is placed or held: the cats where they sit, hedges nothing.
    fn open(&self) -> Domains {
        let all = ((1u32 << self.cats.len()) - 1) as u16;
        let mut dom: Domains = self.wall.iter().map(|&w| if w { 0 } else { all }).collect();
        for (g, &c) in self.cats.iter().enumerate() {
            dom[c] = 1 << g;
        }
        dom
    }

    /// Takes away the gardens a cell can't be in: those that don't reach it, and those that would have more flowers than their cat wants
    /// or fewer than it needs; false when some cell has none left or a count can't be met.
    fn narrow(&self, dom: &mut Domains) -> bool {
        let flowers: Vec<usize> = (0..dom.len()).filter(|&c| self.flower[c]).collect();
        loop {
            let mut changed = false;
            for g in 0..self.cats.len() {
                let bit = 1u16 << g;
                let seen = self.reach(g, |d| dom[d] & bit != 0);
                for c in 0..dom.len() {
                    if dom[c] & bit != 0 && !seen[c] && c != self.cats[g] {
                        dom[c] &= !bit;
                        changed = true;
                        if dom[c] == 0 {
                            return false;
                        }
                    }
                }
                let sure = flowers.iter().filter(|&&c| dom[c] == bit).count() as u32;
                let possible = flowers.iter().filter(|&&c| dom[c] & bit != 0).count() as u32;
                if sure > self.need[g] || possible < self.need[g] {
                    return false;
                }
                if sure < possible && (sure == self.need[g] || possible == self.need[g]) {
                    for &c in &flowers {
                        if dom[c] & bit != 0 && dom[c] != bit {
                            dom[c] = if sure == self.need[g] { dom[c] & !bit } else { bit };
                        }
                    }
                    changed = true;
                }
            }
            if !changed {
                return true;
            }
        }
    }

    /// A division within what `dom` allows, found by trying the gardens of the cell with the fewest left (flowers first).
    fn search(&self, mut dom: Domains, nodes: &mut u32) -> Option<Vec<i8>> {
        if *nodes >= BUDGET {
            return None;
        }
        *nodes += 1;
        if !self.narrow(&mut dom) {
            return None;
        }
        let Some(c) = (0..dom.len()).filter(|&c| dom[c].count_ones() > 1).min_by_key(|&c| (dom[c].count_ones(), !self.flower[c])) else {
            return Some(dom.iter().map(|&d| if d == 0 { -1 } else { d.trailing_zeros() as i8 }).collect());
        };
        (0..self.cats.len()).filter(|&g| dom[c] >> g & 1 == 1).find_map(|g| {
            let mut next = dom.clone();
            next[c] = 1 << g;
            self.search(next, nodes)
        })
    }

    /// A division that keeps every cell `held` has (and none found within the budget is None).
    fn complete(&self, held: &[i8]) -> Option<Vec<i8>> {
        let mut dom = self.open();
        held.iter().enumerate().filter(|&(_, &g)| g >= 0).for_each(|(c, &g)| dom[c] = 1 << g);
        self.search(dom, &mut 0)
    }
}

// ---------------------------------------------------------------- the greedy player

impl Lawn {
    /// One game of a player who takes the cats in a random order and sends each along the shortest way to the nearest flower no garden has
    /// yet, until it has its number: true when every cat gets there.
    fn greedy_wins(&self, rng: &mut Rng) -> bool {
        let n = self.wall.len();
        let mut own: Vec<i8> = vec![-1; n];
        self.cats.iter().enumerate().for_each(|(g, &c)| own[c] = g as i8);
        let mut order: Vec<usize> = (0..self.cats.len()).collect();
        rng.shuffle(&mut order);
        // the way each cell was reached (kept between searches: a search puts back what it used)
        let mut from = vec![usize::MAX; n];
        let mut queue: Vec<usize> = Vec::with_capacity(n);
        for g in order {
            for _ in 0..self.need[g] {
                queue.clear();
                queue.extend((0..n).filter(|&c| own[c] == g as i8));
                queue.iter().for_each(|&c| from[c] = c);
                let mut at = 0;
                let mut best: Vec<usize> = vec![];
                // breadth first, a whole step at a time: the nearest free flowers are all those met in the same step
                while best.is_empty() && at < queue.len() {
                    let end = queue.len();
                    for i in at..end {
                        for &d in &self.near[queue[i]] {
                            if own[d] < 0 && from[d] == usize::MAX {
                                from[d] = queue[i];
                                queue.push(d);
                                if self.flower[d] {
                                    best.push(d);
                                }
                            }
                        }
                    }
                    at = end;
                }
                if best.is_empty() {
                    return false;
                }
                let mut c = *rng.pick(&best);
                while own[c] < 0 {
                    own[c] = g as i8;
                    c = from[c];
                }
                queue.iter().for_each(|&c| from[c] = usize::MAX);
            }
        }
        true
    }
}

impl Lawn {
    /// How many of `TRIALS` games the greedy player gets stuck in; the same on every phone.
    fn stuck(&self) -> u32 {
        let mut rng = Rng::new(self.wall.len() as u64);
        (0..TRIALS).filter(|_| !self.greedy_wins(&mut rng)).count() as u32
    }

    /// Whether the garden of cell `c` stays one piece with its cat without it.
    fn holds_without(&self, own: &[i8], c: usize) -> bool {
        let g = own[c];
        let seen = self.reach(g as usize, |d| d != c && own[d] == g);
        (0..own.len()).all(|d| d == c || own[d] != g || seen[d])
    }

    /// The cells of the answer that could go to the garden beside them alone (no flower or cat on them, their own garden left whole, so every
    /// number stays right), and the lawn cells there are (hedges and cats left out): the more are loose, the more answers there are.
    fn slack(&self, own: &[i8]) -> (usize, usize) {
        let lawn: Vec<usize> = (0..own.len()).filter(|&c| own[c] >= 0 && !self.cats.contains(&c)).collect();
        let loose = lawn.iter().filter(|&&c| !self.flower[c] && self.near[c].iter().any(|&d| own[d] >= 0 && own[d] != own[c]) && self.holds_without(own, c)).count();
        (loose, lawn.len())
    }

    /// What a lawn asks of a player: the games the greedy player is stuck in, and the percent of the lawn that is loose.
    fn mark(&self, own: &[i8]) -> (u32, u32) {
        let (loose, lawn) = self.slack(own);
        (self.stuck(), (100 * loose / lawn.max(1)) as u32)
    }
}

/// How many of `TRIALS` games the greedy player (see `Lawn::greedy_wins`) gets stuck in.
pub fn greedy_stuck(p: &Puzzle) -> u32 {
    Lawn::of(p).stuck()
}

/// The cells of the answer that could go to the garden beside them alone, and the lawn cells there are (see `Lawn::slack`).
pub fn slack(p: &Puzzle) -> (usize, usize) {
    Lawn::of(p).slack(&p.solution)
}

// ---------------------------------------------------------------- making a level

struct Spec {
    cols: usize,
    rows: usize,
    cats: usize,
    walls: usize,
    /// The most flowers a garden may be asked for.
    most: usize,
    /// The least games (of `TRIALS`) the greedy player must be stuck in, and the most percent of the lawn that may be loose.
    stuck: u32,
    loose: u32,
}

/// The size and the hardness of level 1 to 100: three tiny ones teach, then it climbs, with a breath on every tenth.
fn spec(level: u32) -> Spec {
    let breath = level > 10 && level < 100 && level % 10 == 0;
    let l = level as usize;
    let (cols, rows) = match level {
        1 => (3, 4),
        2 => (4, 4),
        3 => (4, 5),
        _ => {
            // the lawn grows from 20 cells to 99, a little wider than tall until the phone's width is used up
            let cells = 20 + (l - 3) * 79 / 97 - usize::from(breath) * 6;
            let cols = (cells * 3 / 4).isqrt().clamp(4, 9);
            (cols, cells.div_ceil(cols).min(11))
        }
    };
    let cells = cols * rows;
    let cats = if level <= 3 { [2, 3, 3][l - 1] } else { (cells / 7).max(3) };
    let walls = if level < 12 || breath { 0 } else { cells * (l - 10) / 800 + 1 };
    let most = 2 + l / 25;
    let stuck = if level <= 3 { 0 } else { TRIALS * 10 * (level - 3) / 1000 - u32::from(breath) * TRIALS / 6 };
    let loose = if level <= 3 { 100 } else { 48 - 36 * (level - 3) / 97 + u32::from(breath) * 8 };
    Spec { cols, rows, cats, walls, most, stuck, loose }
}

/// The hedges: random cells, as long as the rest of the lawn stays one piece.
fn put_walls(rng: &mut Rng, cols: usize, rows: usize, count: usize) -> Vec<bool> {
    let mut wall = vec![false; cols * rows];
    for _ in 0..count * 8 {
        if wall.iter().filter(|&&w| w).count() == count {
            break;
        }
        let c = rng.below(wall.len());
        if wall[c] {
            continue;
        }
        wall[c] = true;
        let lawn = Lawn::new(cols, rows, wall.clone(), vec![]);
        let first = (0..wall.len()).find(|&d| !wall[d]).unwrap_or(0);
        let mut seen = vec![false; wall.len()];
        let mut queue = vec![first];
        seen[first] = true;
        while let Some(d) = queue.pop() {
            for &e in &lawn.near[d] {
                if !seen[e] {
                    seen[e] = true;
                    queue.push(e);
                }
            }
        }
        if (0..wall.len()).any(|d| !wall[d] && !seen[d]) {
            wall[c] = false;
        }
    }
    wall
}

/// The lawn grown into gardens from cats that don't touch: each cell's garden (-1 under a hedge), or none when a garden stayed too small.
/// The cats are put in a random cell of their garden.
fn grow(rng: &mut Rng, lawn: &mut Lawn, cats: usize) -> Option<Vec<i8>> {
    let cells = lawn.wall.len();
    let free: Vec<usize> = (0..cells).filter(|&c| !lawn.wall[c]).collect();
    let mut seeds: Vec<usize> = vec![];
    for _ in 0..200 {
        if seeds.len() == cats {
            break;
        }
        let c = *rng.pick(&free);
        if !seeds.contains(&c) && seeds.iter().all(|s| !lawn.near[c].contains(s)) {
            seeds.push(c);
        }
    }
    if seeds.len() < cats {
        return None;
    }
    let mut own: Vec<i8> = vec![-1; cells];
    seeds.iter().enumerate().for_each(|(g, &c)| own[c] = g as i8);
    let mut left = free.len() - cats;
    while left > 0 {
        let g = rng.below(cats) as i8;
        let edge: Vec<usize> = (0..cells).filter(|&c| own[c] == g).flat_map(|c| lawn.near[c].iter().copied()).filter(|&d| own[d] < 0).collect();
        if !edge.is_empty() {
            own[*rng.pick(&edge)] = g;
            left -= 1;
        }
    }
    if (0..cats).any(|g| own.iter().filter(|&&o| o == g as i8).count() < MIN_GARDEN) {
        return None;
    }
    for g in 0..cats {
        let cells_of: Vec<usize> = (0..cells).filter(|&c| own[c] == g as i8).collect();
        lawn.cats[g] = *rng.pick(&cells_of);
    }
    Some(own)
}

/// Whether a `Lawn::mark` is as hard as the level wants.
fn asked((stuck, loose): (u32, u32), want: &Spec) -> bool {
    stuck >= want.stuck && loose <= want.loose
}

/// One number for a mark, to climb by: the games stuck in plus the share of the lawn that is not loose, both out of `TRIALS`.
fn worth((stuck, loose): (u32, u32)) -> u32 {
    stuck + (100 - loose) * TRIALS / 100
}

/// A flower or a few in every garden, then flowers and cats moved about inside their gardens, each move kept if the level gets no easier,
/// until it asks what `want` says. Says what it asks (`Lawn::mark`).
fn flower(rng: &mut Rng, lawn: &mut Lawn, own: &[i8], most: usize, want: &Spec) -> (u32, u32) {
    let cells = own.len();
    let spare = |lawn: &Lawn, g: usize| -> Vec<usize> { (0..cells).filter(|&c| own[c] == g as i8 && !lawn.flower[c] && c != lawn.cats[g]).collect() };
    for g in 0..lawn.cats.len() {
        let want = (1 + rng.below(most)).min(own.iter().filter(|&&o| o == g as i8).count() - 1);
        for c in rng.sample(&spare(lawn, g), want) {
            lawn.flower[c] = true;
            lawn.need[g] += 1;
        }
    }
    let mut mark = lawn.mark(own);
    for _ in 0..MOVES {
        if asked(mark, want) {
            break;
        }
        let g = rng.below(lawn.cats.len());
        let free = spare(lawn, g);
        if free.is_empty() {
            continue;
        }
        let saved = (lawn.flower.clone(), lawn.cats[g]);
        let to = *rng.pick(&free);
        let flowers: Vec<usize> = (0..cells).filter(|&c| own[c] == g as i8 && lawn.flower[c]).collect();
        // a cat steps to a free cell, or a flower is moved there
        if rng.below(4) == 0 {
            lawn.cats[g] = to;
        } else {
            let from = *rng.pick(&flowers);
            lawn.flower[from] = false;
            lawn.flower[to] = true;
        }
        let now = lawn.mark(own);
        if worth(now) >= worth(mark) {
            mark = now;
        } else {
            (lawn.flower, lawn.cats[g]) = saved;
        }
    }
    mark
}

fn made(rng: &mut Rng, level: u32) -> Puzzle {
    let s = spec(level);
    let mut best: Option<((bool, i32), Puzzle)> = None;
    for _ in 0..ATTEMPTS {
        let wall = put_walls(rng, s.cols, s.rows, s.walls);
        let mut lawn = Lawn::new(s.cols, s.rows, wall, vec![0; s.cats]);
        let Some(own) = grow(rng, &mut lawn, s.cats) else { continue };
        let mark = flower(rng, &mut lawn, &own, s.most, &s);
        let puzzle = Puzzle {
            cols: s.cols,
            rows: s.rows,
            walls: (0..own.len()).filter(|&c| lawn.wall[c]).collect(),
            cats: lawn.cats.clone(),
            need: lawn.need.clone(),
            flowers: lawn.flower_cells(),
            solution: own,
        };
        // one that is as hard as asked, and the least harder than that; else the hardest seen
        let met = asked(mark, &s);
        let rank = (met, if met { -(worth(mark) as i32) } else { worth(mark) as i32 });
        if best.as_ref().is_none_or(|(b, _)| rank > *b) {
            best = Some((rank, puzzle));
        }
    }
    match best {
        Some((_, p)) => p,
        None => made(rng, level),
    }
}

/// Level 1 to 100, and the seconds that earn 3 stars.
pub fn level(level: u32) -> (Puzzle, u32) {
    let p = made(&mut Rng::for_level("cats", level), level);
    let par = par_s(&p);
    (p, par)
}

/// The daily puzzle (days since 1970) as hard as level `like` of the 50 (the 2nd to the 100th).
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let p = made(&mut Rng::for_level("cats.daily", day), like.clamp(1, 50) * 2);
    let par = par_s(&p);
    (p, par)
}

fn par_s(p: &Puzzle) -> u32 {
    10 + (p.cols * p.rows * 3 / 2 + 6 * p.cats.len()) as u32
}

// ---------------------------------------------------------------- playing

/// What a position of the lawn shows.
pub struct Check {
    /// The flowers in each cat's garden (the cells that hang together with the cat).
    pub counts: Vec<u32>,
    /// Lawn cells no garden covers.
    pub grass: usize,
    pub solved: bool,
}

/// `own`: each cell's garden (a cat's number), or -1 for lawn. Cells that don't hang together with their cat count as lawn.
pub fn tidy(p: &Puzzle, own: &[i8]) -> Vec<i8> {
    let lawn = Lawn::of(p);
    let mut held = vec![-1i8; own.len()];
    for (g, &cat) in lawn.cats.iter().enumerate() {
        for (c, &in_garden) in lawn.reach(g, |d| own[d] == g as i8).iter().enumerate() {
            if in_garden {
                held[c] = g as i8;
            }
        }
        held[cat] = g as i8;
    }
    held
}

pub fn check(p: &Puzzle, own: &[i8]) -> Check {
    let held = tidy(p, own);
    let mut counts = vec![0; p.cats.len()];
    p.flowers.iter().filter(|&&c| held[c] >= 0).for_each(|&c| counts[held[c] as usize] += 1);
    let grass = (0..held.len()).filter(|&c| held[c] < 0 && !p.walls.contains(&c)).count();
    Check { solved: grass == 0 && counts == p.need, counts, grass }
}

/// One step towards the answer.
pub struct Step {
    pub cell: usize,
    /// The garden that takes the cell, or -1 when the cell goes back to the lawn (it is where the answer has something else).
    pub garden: i8,
}

/// The next right step from any position, towards a division that keeps what the position holds (the answer, while it does; else one the search
/// finds; else the answer again): a cell that division has differently given back first (the one farthest from its cat), else a cell added
/// to the garden that is nearest to done. None when the position is solved.
pub fn hint(p: &Puzzle, own: &[i8]) -> Option<Step> {
    let held = tidy(p, own);
    let lawn = Lawn::of(p);
    let keeps = |division: &[i8]| (0..held.len()).all(|c| held[c] < 0 || held[c] == division[c]);
    let target = if keeps(&p.solution) { p.solution.clone() } else { lawn.complete(&held).unwrap_or_else(|| p.solution.clone()) };
    let mut wrong: Option<(usize, usize)> = None;
    for (g, &cat) in p.cats.iter().enumerate() {
        let mut dist = vec![usize::MAX; held.len()];
        dist[cat] = 0;
        let mut queue = std::collections::VecDeque::from([cat]);
        while let Some(c) = queue.pop_front() {
            for &d in &lawn.near[c] {
                if held[d] == g as i8 && dist[d] == usize::MAX {
                    dist[d] = dist[c] + 1;
                    queue.push_back(d);
                }
            }
        }
        for c in (0..held.len()).filter(|&c| held[c] == g as i8 && target[c] != g as i8) {
            if wrong.is_none_or(|(_, far)| dist[c] > far) {
                wrong = Some((c, dist[c]));
            }
        }
    }
    if let Some((cell, _)) = wrong {
        return Some(Step { cell, garden: -1 });
    }
    let mut best: Option<(usize, Step)> = None;
    for g in 0..p.cats.len() {
        let missing = (0..held.len()).filter(|&c| target[c] == g as i8 && held[c] != g as i8).count();
        let next = (0..held.len()).find(|&c| target[c] == g as i8 && held[c] < 0 && lawn.near[c].iter().any(|&d| held[d] == g as i8));
        if let Some(cell) = next {
            if best.as_ref().is_none_or(|(m, _)| missing < *m) {
                best = Some((missing, Step { cell, garden: g as i8 }));
            }
        }
    }
    best.map(|(_, s)| s)
}
