//! Snakes: a board of snakes lying head to tail along their own bends. Tap one: if nothing is in front of its head, all
//! the way to the edge of the board, it slithers out along its own body; if something is, it bumps into it and that costs a
//! heart. Free them all before the three hearts are gone.
//!
//! A snake's head is its first cell and it looks along the line from its second cell to its first. Its way is that straight
//! line to the edge (over cells a picture's shape leaves out, too); a snake never lies in its own way.
//!
//! A board is made backwards, so that an order always exists: snakes are laid one at a time, each with its way clear of every
//! snake laid before it, so taking them out last laid first frees them all. What a player meets is the order the other
//! way round, and a taken snake only ever clears the way for others, so no tap is a dead end and any free snake may go.
//! Among the many snakes that fit, each is chosen to sit in the way of the snakes that can leave so far (few leave at the
//! start) and of the one that has the longest chain behind it (long chains of "this one first").

use crate::rng::Rng;

/// Up, right, down, left as (row, column) steps.
const STEP: [(isize, isize); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
/// A cell nothing lies on, and one the board leaves out.
const EMPTY: usize = usize::MAX;
const HOLE: usize = usize::MAX - 1;
/// Hearts a player has.
pub const HEARTS: u32 = 3;
/// Snakes tried for a place at each step of laying a board: the best of them is laid.
const CANDIDATES: usize = 48;

#[derive(Clone)]
pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// The cells the board leaves out (a picture's shape), row by row from 0. A snake's way passes over them.
    pub holes: Vec<usize>,
    /// Each snake's cells (row * cols + column), the head first.
    pub snakes: Vec<Vec<usize>>,
    /// How many snakes can leave at the start, and the longest chain of "this one first".
    pub free: usize,
    pub depth: usize,
}

// ---------------------------------------------------------------- the rules

/// The way a snake looks: 0 up, 1 right, 2 down, 3 left.
pub fn dir_of(cols: usize, snake: &[usize]) -> usize {
    let at = |c: usize| ((c / cols) as isize, (c % cols) as isize);
    let ((hr, hc), (nr, nc)) = (at(snake[0]), at(snake[1]));
    STEP.iter().position(|&s| s == (hr - nr, hc - nc)).expect("a snake's cells touch")
}

/// The cells from the one past `from` to the edge of the board, going `dir`.
fn ray(cols: usize, rows: usize, from: usize, dir: usize) -> Vec<usize> {
    let (dr, dc) = STEP[dir];
    let (mut r, mut c) = ((from / cols) as isize + dr, (from % cols) as isize + dc);
    let mut cells = vec![];
    while (0..rows as isize).contains(&r) && (0..cols as isize).contains(&c) {
        cells.push(r as usize * cols + c as usize);
        (r, c) = (r + dr, c + dc);
    }
    cells
}

/// What lies in front of each snake that is still on the board.
struct Ahead {
    /// The snakes in its way, nearest first (none for a snake that has left).
    snakes: Vec<Vec<usize>>,
    /// The empty cells before the first of them (or the edge).
    reach: Vec<usize>,
}

fn ahead(p: &Puzzle, gone: &[bool]) -> Ahead {
    let mut owner = vec![EMPTY; p.cols * p.rows];
    for (i, s) in p.snakes.iter().enumerate().filter(|&(i, _)| !gone[i]) {
        for &c in s {
            owner[c] = i;
        }
    }
    let mut out = Ahead { snakes: vec![vec![]; p.snakes.len()], reach: vec![0; p.snakes.len()] };
    for (i, s) in p.snakes.iter().enumerate().filter(|&(i, _)| !gone[i]) {
        let mut empty = true;
        for c in ray(p.cols, p.rows, s[0], dir_of(p.cols, s)) {
            match owner[c] {
                EMPTY => out.reach[i] += empty as usize,
                o => {
                    empty = false;
                    if !out.snakes[i].contains(&o) {
                        out.snakes[i].push(o);
                    }
                }
            }
        }
    }
    out
}

pub struct Check {
    /// For each snake, the one it would bump into (the nearest in its way), or none: it is free, or it has left.
    pub by: Vec<Option<usize>>,
    /// How many empty cells lie before that snake (before the edge, for a free one): how far a tap runs.
    pub reach: Vec<usize>,
    /// The snakes that can leave now.
    pub free: Vec<usize>,
    pub solved: bool,
}

/// `gone`: which snakes have left.
pub fn check(p: &Puzzle, gone: &[bool]) -> Check {
    let a = ahead(p, gone);
    let free = (0..p.snakes.len()).filter(|&i| !gone[i] && a.snakes[i].is_empty()).collect();
    Check { by: a.snakes.iter().map(|s| s.first().copied()).collect(), reach: a.reach, free, solved: gone.iter().all(|&g| g) }
}

/// The longest chain of "this one first" from each snake that is still on the board (counting itself), and the snakes it needs to leave.
fn chains(a: &Ahead, gone: &[bool]) -> Vec<usize> {
    let n = gone.len();
    let mut height = vec![0; n];
    // snakes in the order they can leave: a snake is read after every one in its way
    let mut order = vec![];
    let mut left: Vec<usize> = (0..n).filter(|&i| !gone[i]).collect();
    while !left.is_empty() {
        let (now, later): (Vec<usize>, Vec<usize>) = left.iter().copied().partition(|&i| a.snakes[i].iter().all(|b| order.contains(b)));
        if now.is_empty() {
            break;
        }
        order.extend(now);
        left = later;
    }
    for &i in order.iter().rev() {
        height[i] = 1 + (0..n).filter(|&j| a.snakes[j].contains(&i)).map(|j| height[j]).max().unwrap_or(0);
    }
    height
}

/// The next right tap from any state: a snake that can leave, the one at the head of the longest chain (it frees the most).
pub fn hint(p: &Puzzle, gone: &[bool]) -> Option<usize> {
    let a = ahead(p, gone);
    let height = chains(&a, gone);
    (0..p.snakes.len()).filter(|&i| !gone[i] && a.snakes[i].is_empty()).max_by_key(|&i| (height[i], usize::MAX - i))
}

/// How hard a board is: the wrong taps on offer along the hint's way, each time as many as the snakes that cannot leave.
/// More snakes, longer chains and fewer free all raise it.
pub fn hardness(p: &Puzzle) -> usize {
    let mut gone = vec![false; p.snakes.len()];
    let mut total = 0;
    while let Some(i) = hint(p, &gone) {
        total += gone.iter().filter(|&&g| !g).count() - check(p, &gone).free.len();
        gone[i] = true;
    }
    total
}

/// 3 stars for a clear that cost no heart and no hint, a star off for each, one at the least.
pub fn stars(misses: u32) -> u8 {
    3 - misses.min(2) as u8
}

// ---------------------------------------------------------------- the pictures

/// A board's shape: a `#` for a cell, a `.` for a place left out.
type Shape = &'static [&'static str];

const PICTURES: [Shape; 10] = [
    // a heart, a star, an apple and a drop, then bigger ones
    &[".##..##.", "########", "########", "########", ".######.", "..####..", "...##..."],
    &["....#....", "...###...", "#########", ".#######.", "..#####..", "..#####..", ".###.###.", ".##...##."],
    &["....##...", "....##...", ".###.###.", "#########", "#########", "#########", ".#######.", ".#######.", "..##.##.."],
    &["....#....", "...###...", "..#####..", ".#######.", "#########", "#########", ".#######.", "..#####.."],
    &[".###..###.", "##########", "##########", "##########", "##########", "##########", ".########.", "..######..", "...####...", "....##...."],
    &["....#....", "....#....", "...###...", "...###...", "#########", "#########", ".#######.", "..#####..", "..#####..", ".###.###.", ".###.###.", ".##...##."],
    &["....#....", "....#....", "...###...", "...###...", "..#####..", "..#####..", ".#######.", "#########", "#########", "#########", "#########", ".#######.", "..#####.."],
    &["....###...", "....##....", ".###.####.", "##########", "##########", "##########", "##########", "##########", ".########.", ".########.", "..######..", "...#..#..."],
    &[".###..###.", "##########", "##########", "##########", "##########", "##########", "##########", ".########.", ".########.", "..######..", "...####...", "....##...."],
    &["....###...", "....##....", ".###.####.", "##########", "##########", "##########", "##########", "##########", "##########", "##########", ".########.", ".########.", "..######.."],
];

/// The cells a shape leaves out, and its size.
fn holes_of(shape: Shape) -> (usize, usize, Vec<usize>) {
    let cols = shape.iter().map(|r| r.len()).max().unwrap_or(0);
    let holes = shape.iter().enumerate().flat_map(|(r, row)| (0..cols).filter(move |&c| row.as_bytes().get(c) != Some(&b'#')).map(move |c| r * cols + c)).collect();
    (cols, shape.len(), holes)
}

// ---------------------------------------------------------------- making a board

/// What a board is made to be.
struct Spec {
    cols: usize,
    rows: usize,
    holes: Vec<usize>,
    /// Snakes at most, and the share of the board (percent) they cover at most.
    count: usize,
    fill: usize,
    /// Cells a snake has: the fewest and the most.
    len: (usize, usize),
    /// Snakes that may leave at the start, at most.
    free: usize,
    /// How many boards are laid before the best is kept.
    tries: usize,
}

/// The board of level `level`: how many snakes, how long, on how big a board, how few leave at the start.
fn spec(level: u32, tries: usize) -> Spec {
    let level = level.clamp(1, 100) as usize;
    let teach = |cols, rows, count| Spec { cols, rows, holes: vec![], count, fill: 100, len: (3, 4), free: 1 + (level > 1) as usize, tries };
    match level {
        1 => return teach(4, 4, 3),
        2 => return teach(4, 5, 3),
        3 => return teach(5, 5, 4),
        _ => {}
    }
    // every tenth level is a breath: as easy as one a way back
    let feel = if level % 10 == 0 { level * 2 / 3 } else { level };
    let t = (feel - 4) * 100 / 96;
    // a snake has 3 cells on average on the early levels and 5 on the last (hundredths); the board is what they take at about 72 in 100
    let avg = 300 + 2 * t;
    let snakes = 3 + feel * 20 / 100;
    // from a quarter of the way on, some levels fill a picture: the first of the pictures from this level's own turn that the snakes just fill
    let need = snakes * avg / 72;
    let picture = (feel >= 24 && level % 10 != 0 && level % 3 == 0).then(|| (0..PICTURES.len()).map(|k| holes_of(PICTURES[(level / 3 + k) % PICTURES.len()])).find(|(c, r, h)| (need * 9 / 10..=need * 12 / 10).contains(&(c * r - h.len())))).flatten();
    let (cols, rows, holes) = picture.unwrap_or_else(|| {
        // as wide as a phone allows, a little taller than wide
        let cols = (4..10).find(|c| c * (c * 5 / 4) >= need).unwrap_or(10);
        (cols, need.div_ceil(cols).clamp(cols, 13), vec![])
    });
    Spec { cols, rows, holes, count: snakes, fill: 90, len: (2, avg * 2 / 100 - 2), free: 1 + (t + 30) / 50, tries }
}

/// The best of a few snakes that could be laid next, as laid so far.
struct Laying<'a> {
    spec: &'a Spec,
    /// What lies on each cell: a snake, empty, or a hole.
    owner: Vec<usize>,
    /// For each cell, the snakes laid whose way passes over it.
    through: Vec<Vec<usize>>,
    snakes: Vec<Vec<usize>>,
    /// Whether some snake laid later lies in the way of each snake laid.
    stopped: Vec<bool>,
    /// The longest chain that starts at each snake laid.
    chain: Vec<usize>,
    /// The cells in the way of each snake laid.
    ways: Vec<Vec<usize>>,
    free: usize,
}

impl Laying<'_> {
    /// Every place a snake could start: a head on an empty cell looking along a clear way to the edge, with an empty neck behind it.
    fn starts(&self) -> Vec<(usize, usize)> {
        let Spec { cols, rows, .. } = *self.spec;
        (0..cols * rows)
            .filter(|&head| self.owner[head] == EMPTY)
            .flat_map(|head| (0..4).map(move |dir| (head, dir)))
            .filter(|&(head, dir)| {
                let (dr, dc) = STEP[dir];
                let (r, c) = ((head / cols) as isize - dr, (head % cols) as isize - dc);
                (0..rows as isize).contains(&r) && (0..cols as isize).contains(&c) && self.owner[r as usize * cols + c as usize] == EMPTY && ray(cols, rows, head, dir).iter().all(|&c| self.owner[c] >= HOLE)
            })
            .collect()
    }

    /// A snake that could lie here next, with how good that is: its head and the way it looks are one of `starts`.
    fn candidate(&self, rng: &mut Rng, (head, dir): (usize, usize)) -> Option<(i64, Vec<usize>)> {
        let Spec { cols, rows, len, .. } = *self.spec;
        let way = ray(cols, rows, head, dir);
        // the neck lies behind the head
        let (dr, dc) = STEP[dir];
        let (r, c) = ((head / cols) as isize - dr, (head % cols) as isize - dc);
        let mut body = vec![head, r as usize * cols + c as usize];
        let want = rng.between(len.0 as i64, len.1 as i64) as usize;
        while body.len() < want {
            let last = *body.last().unwrap();
            let (r, c) = ((last / cols) as isize, (last % cols) as isize);
            let options: Vec<usize> = STEP
                .iter()
                .filter_map(|&(dr, dc)| ((0..rows as isize).contains(&(r + dr)) && (0..cols as isize).contains(&(c + dc))).then(|| (r + dr) as usize * cols + (c + dc) as usize))
                .filter(|&n| self.owner[n] == EMPTY && !body.contains(&n) && !way.contains(&n))
                .collect();
            if options.is_empty() {
                break;
            }
            body.push(*rng.pick(&options));
        }
        if body.len() < len.0 {
            return None;
        }
        // which snakes it would stop, and how much that helps
        let mut stops: Vec<usize> = body.iter().flat_map(|&c| self.through[c].iter().copied()).collect();
        stops.sort_unstable();
        stops.dedup();
        let stops_free = stops.iter().filter(|&&e| !self.stopped[e]).count();
        let chain = 1 + stops.iter().map(|&e| self.chain[e]).max().unwrap_or(0);
        let free_after = self.free + 1 - stops_free;
        // snakes packed against others and the walls leave no gaps nobody can fill
        let packed = body.iter().flat_map(|&c| STEP.iter().map(move |&(dr, dc)| ((c / cols) as isize + dr, (c % cols) as isize + dc))).filter(|&(r, c)| (0..rows as isize).contains(&r) && (0..cols as isize).contains(&c) && self.owner[r as usize * cols + c as usize] != EMPTY).count();
        let score = chain as i64 * 150 + stops_free as i64 * 500 - free_after.abs_diff(self.spec.free) as i64 * 500 + packed as i64 * 35 + way.len() as i64 * 60 + rng.below(250) as i64;
        Some((score, body))
    }

    fn lay(&mut self, body: Vec<usize>) {
        let Spec { cols, rows, .. } = *self.spec;
        let id = self.snakes.len();
        let mut chain = 1;
        for &c in &body {
            for &e in &self.through[c] {
                if !self.stopped[e] {
                    self.free -= 1;
                }
                self.stopped[e] = true;
                chain = chain.max(1 + self.chain[e]);
            }
            self.owner[c] = id;
        }
        let way = ray(cols, rows, body[0], dir_of(cols, &body));
        for &c in &way {
            self.through[c].push(id);
        }
        self.ways.push(way);
        self.chain.push(chain);
        self.stopped.push(false);
        self.free += 1;
        self.snakes.push(body);
    }
}

/// One whole board laid, snake by snake, as the spec asks.
fn laid(rng: &mut Rng, spec: &Spec) -> Puzzle {
    let n = spec.cols * spec.rows;
    let mut laying = Laying { spec, owner: vec![EMPTY; n], through: vec![vec![]; n], snakes: vec![], stopped: vec![], chain: vec![], ways: vec![], free: 0 };
    for &h in &spec.holes {
        laying.owner[h] = HOLE;
    }
    let (room, mut covered) = ((n - spec.holes.len()) * spec.fill / 100, 0);
    while covered < room && laying.snakes.len() < spec.count {
        let starts = laying.starts();
        if starts.is_empty() {
            break;
        }
        // too many can leave: half the candidates start in the way of one that can
        let aimed: Vec<(usize, usize)> = if laying.free > spec.free { starts.iter().copied().filter(|&(h, _)| laying.through[h].iter().any(|&e| !laying.stopped[e])).collect() } else { vec![] };
        let best = (0..CANDIDATES).filter_map(|k| {
            let pool = if k % 2 == 0 && !aimed.is_empty() { &aimed } else { &starts };
            let start = *rng.pick(pool);
            laying.candidate(rng, start)
        });
        let Some((_, body)) = best.max_by_key(|(score, _)| *score) else { break };
        covered += body.len();
        laying.lay(body);
    }
    let p = Puzzle { cols: spec.cols, rows: spec.rows, holes: spec.holes.clone(), snakes: laying.snakes, free: laying.free, depth: 0 };
    let depth = chains(&ahead(&p, &vec![false; p.snakes.len()]), &vec![false; p.snakes.len()]).into_iter().max().unwrap_or(0);
    Puzzle { depth, ..p }
}

/// How good a laid board is: all the snakes the spec asks, as many free at the start as it says, then as hard as it can be.
fn quality(spec: &Spec, p: &Puzzle) -> i64 {
    hardness(p) as i64 - p.free.abs_diff(spec.free) as i64 * 15 - spec.count.saturating_sub(p.snakes.len()) as i64 * 50
}

fn made(rng: &mut Rng, level: u32, tries: usize) -> (Puzzle, u32) {
    let spec = spec(level, tries);
    let best = (0..spec.tries).map(|_| laid(rng, &spec)).max_by_key(|p| quality(&spec, p)).expect("a board");
    let par_s = 8 + 3 * best.snakes.len() as u32 + 2 * best.depth as u32;
    (best, par_s)
}

/// Level 1 to 100.
pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("snakes", level), level, 24)
}

/// The daily puzzle (days since 1970) as hard as level `like` of the 50 (the 2nd to the 100th).
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("snakes.daily", day), like.clamp(1, 50) * 2, 6)
}
