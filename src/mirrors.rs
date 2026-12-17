//! Mirrors: a laser on an edge cell shoots into the board. Each mirror is "/" or "\" and a tap
//! turns it to the other. The beam runs straight, turns 90° off every mirror it meets and stops at
//! a wall or the board's edge; pass it through every target. Boards are laid from a beam path
//! through the targets (its turns become the mirrors), so a way always exists; the par is the
//! fewest turns from the start, found by following the beam.

use crate::arrow_escape::Dir;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A mirror's slant: 0 "/", 1 "\".
pub type Slant = u8;

const SEARCH_STEPS: usize = 2_000_000; // beam steps one solve may take

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Laser {
    pub cell: usize,
    pub dir: Dir,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    pub laser: Laser,
    pub targets: Vec<usize>,
    pub walls: Vec<usize>,
    /// The mirrors' cells, in order.
    pub mirrors: Vec<usize>,
}

/// A level: the board, each mirror's slant at the start, and its slants after the fewest turns.
#[derive(Debug, PartialEq)]
pub struct Level {
    pub board: Board,
    pub start: Vec<Slant>,
    pub solution: Vec<Slant>,
}

fn step(n: usize, cell: usize, dir: Dir) -> Option<usize> {
    let (r, c) = (cell / n, cell % n);
    match dir {
        Dir::Up => (r > 0).then(|| cell - n),
        Dir::Down => (r + 1 < n).then(|| cell + n),
        Dir::Left => (c > 0).then(|| cell - 1),
        Dir::Right => (c + 1 < n).then(|| cell + 1),
    }
}

/// The way a beam going `dir` leaves a mirror of `slant`.
pub fn reflect(dir: Dir, slant: Slant) -> Dir {
    match (dir, slant) {
        (Dir::Right, 0) | (Dir::Left, 1) => Dir::Up,
        (Dir::Left, 0) | (Dir::Right, 1) => Dir::Down,
        (Dir::Up, 0) | (Dir::Down, 1) => Dir::Right,
        _ => Dir::Left,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Open,
    /// A wall or the laser: the beam stops before it.
    Stop,
    Mirror(usize),
}

fn spots(b: &Board) -> Vec<Spot> {
    let mut s = vec![Spot::Open; b.size * b.size];
    b.mirrors
        .iter()
        .enumerate()
        .for_each(|(i, &k)| s[k] = Spot::Mirror(i));
    b.walls
        .iter()
        .chain([&b.laser.cell])
        .for_each(|&k| s[k] = Spot::Stop);
    s
}

/// Where the beam goes with the mirrors at `slants`.
#[derive(Debug, Serialize)]
pub struct Beam {
    /// The cells it crosses, from the laser's.
    pub path: Vec<usize>,
    /// Its way at the end, as it leaves the board or meets a wall.
    pub out: Dir,
    /// The targets it passes.
    pub hit: Vec<usize>,
    pub solved: bool,
}

/// The beam from the laser. A beam's way back is unique, so it can't loop; the cap is a guard.
pub fn beam(b: &Board, slants: &[Slant]) -> Beam {
    let spots = spots(b);
    let (mut cell, mut dir) = (b.laser.cell, b.laser.dir);
    let mut path = vec![cell];
    for _ in 0..4 * b.size * b.size {
        let Some(next) = step(b.size, cell, dir) else {
            break;
        };
        match spots[next] {
            Spot::Stop => break,
            Spot::Mirror(i) => dir = reflect(dir, slants[i]),
            Spot::Open => {}
        }
        cell = next;
        path.push(cell);
    }
    let hit: Vec<usize> = b
        .targets
        .iter()
        .copied()
        .filter(|t| path.contains(t))
        .collect();
    Beam {
        solved: hit.len() == b.targets.len(),
        path,
        out: dir,
        hit,
    }
}

/// Follows the beam; at each mirror met for the first time it tries the mirror as it is, then
/// turned, and drops any branch already turning as many as the best found.
struct Search<'a> {
    b: &'a Board,
    spots: Vec<Spot>,
    /// Each cell's target bit.
    bits: Vec<u32>,
    start: &'a [Slant],
    set: Vec<Option<Slant>>,
    best: Option<(usize, Vec<Slant>)>,
    steps: usize,
}

impl Search<'_> {
    fn go(&mut self, mut cell: usize, mut dir: Dir, mut hit: u32, turned: usize) {
        let all = (1u32 << self.b.targets.len()) - 1;
        loop {
            if self.best.as_ref().is_some_and(|(t, _)| turned >= *t) || self.steps > SEARCH_STEPS {
                return;
            }
            if hit == all {
                let slants = (0..self.start.len())
                    .map(|i| self.set[i].unwrap_or(self.start[i]))
                    .collect();
                self.best = Some((turned, slants));
                return;
            }
            self.steps += 1;
            let Some(next) = step(self.b.size, cell, dir) else {
                return;
            };
            match self.spots[next] {
                Spot::Stop => return,
                Spot::Open => {}
                Spot::Mirror(i) => match self.set[i] {
                    Some(s) => dir = reflect(dir, s),
                    None => {
                        let now = self.start[i];
                        for (s, cost) in [(now, 0), (1 - now, 1)] {
                            self.set[i] = Some(s);
                            self.go(next, reflect(dir, s), hit | self.bits[next], turned + cost);
                        }
                        self.set[i] = None;
                        return;
                    }
                },
            }
            cell = next;
            hit |= self.bits[cell];
        }
    }
}

/// The slants after the fewest turns from `slants` that pass the beam through every target, or
/// None when none do (or the search runs out of steps first).
pub fn solve(b: &Board, slants: &[Slant]) -> Option<Vec<Slant>> {
    let mut bits = vec![0u32; b.size * b.size];
    b.targets
        .iter()
        .enumerate()
        .for_each(|(i, &k)| bits[k] |= 1 << i);
    let hit = bits[b.laser.cell];
    let mut search = Search {
        b,
        spots: spots(b),
        start: slants,
        set: vec![None; slants.len()],
        best: None,
        steps: 0,
        bits,
    };
    search.go(b.laser.cell, b.laser.dir, hit, 0);
    search.best.map(|(_, s)| s)
}

/// How many mirrors differ between two sets of slants.
pub fn turns_between(a: &[Slant], b: &[Slant]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

// ---------------------------------------------------------------- making boards

/// What a cell holds while a path is laid: crossed across, down, both ways, or taken (the laser
/// or a mirror).
#[derive(Clone, Copy, PartialEq)]
enum Laid {
    Empty,
    Across,
    Down,
    Both,
    Taken,
}

fn axis(dir: Dir) -> Laid {
    match dir {
        Dir::Left | Dir::Right => Laid::Across,
        _ => Laid::Down,
    }
}

/// Whether a beam going `dir` may cross a cell: empty, or crossed only the other way.
fn crossable(laid: Laid, dir: Dir) -> bool {
    laid == Laid::Empty || (matches!(laid, Laid::Across | Laid::Down) && laid != axis(dir))
}

/// A beam path from a laser on a random edge cell (not a corner), with `turns` mirrors on fresh
/// cells, each run at least two cells where it can: the laser, the mirrors (cell, slant), the
/// open cells of each run (the last run ending where the path ends), and every cell's state.
/// None when the walk boxes itself in.
#[allow(clippy::type_complexity)]
fn lay_path(
    rng: &mut Rng,
    n: usize,
    turns: usize,
) -> Option<(Laser, Vec<(usize, Slant)>, Vec<Vec<usize>>, Vec<Laid>)> {
    let along = 1 + rng.below(n - 2);
    let laser = match rng.below(4) {
        0 => Laser {
            cell: along,
            dir: Dir::Down,
        },
        1 => Laser {
            cell: (n - 1) * n + along,
            dir: Dir::Up,
        },
        2 => Laser {
            cell: along * n,
            dir: Dir::Right,
        },
        _ => Laser {
            cell: along * n + n - 1,
            dir: Dir::Left,
        },
    };
    let mut laid = vec![Laid::Empty; n * n];
    laid[laser.cell] = Laid::Taken;
    let (mut cell, mut dir) = (laser.cell, laser.dir);
    let (mut mirrors, mut runs) = (vec![], vec![]);
    for turn in 0..=turns {
        let mut ahead = vec![];
        let mut k = cell;
        while let Some(next) = step(n, k, dir).filter(|&x| crossable(laid[x], dir)) {
            ahead.push(next);
            k = next;
        }
        let stops: Vec<usize> = (0..ahead.len())
            .filter(|&i| laid[ahead[i]] == Laid::Empty)
            .collect();
        let far: Vec<usize> = stops.iter().copied().filter(|&i| i >= 1).collect();
        let pool = if far.is_empty() { stops } else { far };
        if pool.is_empty() {
            return None;
        }
        let i = pool[rng.below(pool.len())];
        for &k in &ahead[..i] {
            laid[k] = if laid[k] == Laid::Empty {
                axis(dir)
            } else {
                Laid::Both
            };
        }
        let stop = ahead[i];
        if turn == turns {
            laid[stop] = axis(dir);
            runs.push(ahead[..=i].to_vec());
            break;
        }
        runs.push(ahead[..i].to_vec());
        let mut ways = match dir {
            Dir::Up | Dir::Down => [Dir::Left, Dir::Right],
            _ => [Dir::Up, Dir::Down],
        };
        rng.shuffle(&mut ways);
        let way = ways
            .into_iter()
            .find(|&w| step(n, stop, w).is_some_and(|x| crossable(laid[x], w)))?;
        laid[stop] = Laid::Taken;
        mirrors.push((stop, if reflect(dir, 0) == way { 0 } else { 1 }));
        (cell, dir) = (stop, way);
    }
    Some((laser, mirrors, runs, laid))
}

/// A board of side `n` with `targets` targets on a beam path of `turns` mirrors, plus `decoys`
/// mirrors and `walls` walls off the path, every mirror then slanted at random. Boards already
/// solved, needing fewer than `min_par` turns, or whose best beam meets fewer than 3 mirrors are
/// laid again (the bar drops to one turn after many tries, so a board always comes).
pub fn make_level(
    rng: &mut Rng,
    n: usize,
    targets: usize,
    turns: usize,
    decoys: usize,
    walls: usize,
    min_par: usize,
) -> Level {
    for attempt in 0.. {
        let need = if attempt < 2_000 { min_par.max(1) } else { 1 };
        let Some((laser, path, runs, laid)) = lay_path(rng, n, turns) else {
            continue;
        };
        // The last target ends the path; the others sit on the runs between mirrors, one a run,
        // never in the laser's own line.
        let end = *runs[turns].last().unwrap();
        let mut middle: Vec<&Vec<usize>> = runs[1..turns]
            .iter()
            .filter(|run| run.iter().any(|k| !runs[0].contains(k)))
            .collect();
        if middle.len() + 1 < targets {
            continue;
        }
        rng.shuffle(&mut middle);
        let mut aims = vec![end];
        for run in middle.into_iter().take(targets - 1) {
            let open: Vec<usize> = run
                .iter()
                .copied()
                .filter(|k| !runs[0].contains(k) && !aims.contains(k))
                .collect();
            if let Some(&k) = open.get(rng.below(open.len().max(1))) {
                aims.push(k);
            }
        }
        if aims.len() < targets {
            continue;
        }
        let mut free: Vec<usize> = (0..n * n).filter(|&k| laid[k] == Laid::Empty).collect();
        if free.len() < decoys + walls {
            continue;
        }
        rng.shuffle(&mut free);
        let mut all: Vec<usize> = path.iter().map(|&(k, _)| k).collect();
        all.extend(&free[..decoys]);
        all.sort();
        let mut board = Board {
            size: n,
            laser,
            targets: aims,
            walls: free[decoys..decoys + walls].to_vec(),
            mirrors: all,
        };
        board.targets.sort();
        board.walls.sort();
        for _ in 0..8 {
            let start: Vec<Slant> = (0..board.mirrors.len())
                .map(|_| rng.below(2) as Slant)
                .collect();
            let Some(solution) = solve(&board, &start) else {
                continue;
            };
            let met = beam(&board, &solution)
                .path
                .iter()
                .filter(|k| board.mirrors.binary_search(k).is_ok())
                .count();
            if turns_between(&start, &solution) >= need && met >= 3.min(turns) {
                return Level {
                    board,
                    start,
                    solution,
                };
            }
        }
    }
    unreachable!()
}

// ---------------------------------------------------------------- levels

/// A level's (side, targets, mirrors on the path, decoy mirrors, walls, fewest turns), from 1:
/// 6 × 6 with one target up to 8 × 8 with three.
fn level_row(level: u32) -> (usize, usize, usize, usize, usize, usize) {
    let (size, t, _) = crate::ramp(level, &[(15, 6, 0), (32, 7, 0), (50, 8, 0)]);
    let at = |lo: usize, hi: usize| lo + ((hi - lo) as f64 * t).round() as usize;
    let (targets, turns, decoys, walls) = match size {
        6 => (1, at(3, 5), at(1, 3), at(1, 2)),
        7 => (2, at(4, 6), at(2, 4), at(2, 3)),
        _ => (3, at(5, 8), at(3, 5), at(2, 4)),
    };
    (
        size,
        targets,
        turns,
        decoys,
        walls,
        turns.div_ceil(2).max(2),
    )
}

fn make(rng: &mut Rng, like: u32) -> Level {
    let (n, targets, turns, decoys, walls, min_par) = level_row(like);
    make_level(rng, n, targets, turns, decoys, walls, min_par)
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("mirrors", level), level)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("mirrors.daily", day), like)
}

/// Stars for a board solved in `taps` turns: as Tube Sort's (3 at par or better, 2 within half
/// again).
pub fn stars(par: usize, taps: usize) -> u8 {
    crate::tube_sort::stars(par, taps)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Mirrors. It was built apart from Mossgrid's: the laser is a cell and a direction
// number (0 up, 1 right, 2 down, 3 left), a mirror's tilt is 0 "/" or 1 "\", the board is laid by
// La Promo's way-finding and its tap turns a mirror by its cell; the engine's own board and rules
// above are Mossgrid's and stay as they are.)

pub mod contract {
    use crate::game::{Game, Moved, Step, floor, issue, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};

    /// Up, right, down, left as (row, column) steps.
    const STEPS: [(isize, isize); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
    const SLASH: u8 = 0;
    const BACKSLASH: u8 = 1;
    /// Ways tried (fewer turns as they fail) before the day is left empty.
    const ATTEMPTS: usize = 400;
    /// Random tilts tried for a start that lights no target, with mirrors to turn.
    const STARTS: usize = 60;
    /// The least time a person takes a mirror on the path (La Promo's `MS_PER_MIRROR`).
    const MS_PER_MIRROR: i64 = 400;

    /// The beam's direction after a mirror: "/" swaps up and right, down and left; "\" swaps up
    /// and left, down and right.
    fn bounce(d: usize, tilt: u8) -> usize {
        if tilt == SLASH { d ^ 1 } else { 3 - d }
    }

    /// The cell one step on in direction `d`, None off the board.
    fn step(n: usize, k: usize, d: usize) -> Option<usize> {
        let (r, c) = ((k / n) as isize + STEPS[d].0, (k % n) as isize + STEPS[d].1);
        ((0..n as isize).contains(&r) && (0..n as isize).contains(&c))
            .then(|| r as usize * n + c as usize)
    }

    /// The cells the beam passes, in order, from the laser until a wall, the laser or the edge.
    fn trace(
        n: usize,
        laser: usize,
        mut d: usize,
        walls: &BTreeSet<usize>,
        tilts: &BTreeMap<usize, u8>,
    ) -> Vec<usize> {
        let mut at = laser;
        let mut out = vec![];
        for _ in 0..4 * n * n + 4 {
            // each cell at most once in each direction
            let Some(k) = step(n, at, d) else { break };
            if walls.contains(&k) || k == laser {
                break;
            }
            out.push(k);
            at = k;
            if let Some(&t) = tilts.get(&k) {
                d = bounce(d, t);
            }
        }
        out
    }

    /// The cells ahead of `k` going `d` until a stop (false) or the edge (true).
    fn run(n: usize, mut k: usize, d: usize, stops: &BTreeSet<usize>) -> (Vec<usize>, bool) {
        let mut out = vec![];
        loop {
            let Some(next) = step(n, k, d) else {
                return (out, true);
            };
            if stops.contains(&next) {
                return (out, false);
            }
            out.push(next);
            k = next;
        }
    }

    type Laid = (usize, usize, Vec<usize>, Vec<(usize, u8)>);

    /// A random way for the beam: (the laser, its direction, the cells in order, the mirrors on it
    /// with their tilts, in the order the beam meets them). It may cross itself, never on a
    /// mirror; it ends at the edge.
    fn lay_path(rng: &mut Rng, n: usize, turns: usize) -> Option<Laid> {
        let i = 1 + rng.below(n - 2);
        let (r, c, d0) = [(0, i, 2), (i, n - 1, 3), (n - 1, i, 0), (i, 0, 1)][rng.below(4)];
        let laser = r * n + c;
        let (mut k, mut d) = (laser, d0);
        let mut path: Vec<usize> = vec![];
        let mut bends: Vec<(usize, u8)> = vec![];
        let stops = |bends: &[(usize, u8)]| -> BTreeSet<usize> {
            std::iter::once(laser)
                .chain(bends.iter().map(|b| b.0))
                .collect()
        };
        for t in 0..=turns {
            let (ahead, edge) = run(n, k, d, &stops(&bends));
            if t == turns {
                return edge.then(|| (laser, d0, [path, ahead].concat(), bends));
            }
            let seen: BTreeSet<usize> = path.iter().copied().collect();
            let mut choices: Vec<(usize, usize)> = vec![];
            for (j, &cell) in ahead.iter().enumerate() {
                if seen.contains(&cell) || !(j > 0 || ahead.len() == 1) {
                    continue;
                }
                for nd in [(d + 1) % 4, (d + 3) % 4] {
                    if !run(n, cell, nd, &stops(&bends)).0.is_empty() {
                        choices.push((j, nd));
                    }
                }
            }
            if choices.is_empty() {
                return None;
            }
            let (j, nd) = choices[rng.below(choices.len())];
            k = ahead[j];
            path.extend_from_slice(&ahead[..=j]);
            bends.push((k, if d ^ 1 == nd { SLASH } else { BACKSLASH }));
            d = nd;
        }
        None
    }

    /// The path's mirrors a start has turned the wrong way, at least: never a one-tap board.
    fn min_wrong(turns: usize) -> usize {
        2.max(turns.div_ceil(2))
    }

    /// A board made by La Promo's rules; Err when none came.
    struct Made {
        laser: usize,
        dir: usize,
        walls: Vec<usize>,
        targets: Vec<usize>,
        mirrors: Vec<usize>,
        start: Vec<u8>,
        solution: Vec<u8>,
        path: Vec<usize>,
        turns: usize,
    }

    fn make_board(
        rng: &mut Rng,
        n: usize,
        targets: usize,
        turns: usize,
        decoys: usize,
        walls: usize,
    ) -> Option<Made> {
        for attempt in 0..ATTEMPTS {
            let want = 2.max(turns.saturating_sub(attempt / 50)); // a crowded board gets fewer turns
            let Some((laser, d, path, bends)) = lay_path(rng, n, want) else {
                continue;
            };
            let mut order: Vec<usize> = vec![];
            for &k in &path {
                if !order.contains(&k) {
                    order.push(k);
                }
            }
            if path.len() < n + want {
                continue; // too short to be a puzzle
            }
            let is_bend = |k: usize| bends.iter().any(|b| b.0 == k);
            let marks: Vec<usize> = bends
                .iter()
                .map(|b| order.iter().position(|&k| k == b.0).unwrap())
                .collect();
            let after_first: Vec<usize> = order[marks[0] + 1..]
                .iter()
                .copied()
                .filter(|&k| !is_bend(k))
                .collect();
            let tail: Vec<usize> = order[marks[marks.len() - 1] + 1..].to_vec();
            if tail.is_empty() || after_first.len() < targets {
                continue;
            }
            let mut aims = vec![tail[rng.below(tail.len())]];
            let rest: Vec<usize> = after_first
                .iter()
                .copied()
                .filter(|&k| k != aims[0])
                .collect();
            aims.extend(rng.sample(&rest, targets - 1));
            let on_path: BTreeSet<usize> = path.iter().copied().collect();
            let mut free: Vec<usize> = (0..n * n)
                .filter(|&k| k != laser && !on_path.contains(&k))
                .collect();
            rng.shuffle(&mut free);
            let blocks: BTreeSet<usize> = free.iter().skip(decoys).take(walls).copied().collect();
            let mirrors: Vec<usize> = bends
                .iter()
                .map(|b| b.0)
                .chain(free.iter().take(decoys).copied())
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .collect();
            let bend_of = |k: usize| bends.iter().find(|b| b.0 == k).map(|b| b.1);
            let aimed: BTreeSet<usize> = aims.iter().copied().collect();
            let mut start = vec![];
            let mut found = false;
            for _ in 0..STARTS {
                start = mirrors.iter().map(|_| rng.below(2) as u8).collect();
                let tilts: BTreeMap<usize, u8> =
                    mirrors.iter().copied().zip(start.iter().copied()).collect();
                let beam: BTreeSet<usize> =
                    trace(n, laser, d, &blocks, &tilts).into_iter().collect();
                let wrong = mirrors
                    .iter()
                    .zip(&start)
                    .filter(|&(&k, &t)| bend_of(k).unwrap_or(t) != t)
                    .count();
                if wrong >= min_wrong(bends.len()) && beam.is_disjoint(&aimed) {
                    found = true;
                    break;
                }
            }
            if !found {
                continue;
            }
            let solution: Vec<u8> = mirrors
                .iter()
                .zip(&start)
                .map(|(&k, &t)| bend_of(k).unwrap_or(t))
                .collect();
            let tilts: BTreeMap<usize, u8> = mirrors
                .iter()
                .copied()
                .zip(solution.iter().copied())
                .collect();
            if trace(n, laser, d, &blocks, &tilts) != path {
                continue;
            }
            let mut targets_sorted = aims;
            targets_sorted.sort();
            return Some(Made {
                laser,
                dir: d,
                walls: blocks.into_iter().collect(),
                targets: targets_sorted,
                mirrors,
                start,
                solution,
                path,
                turns: bends.len(),
            });
        }
        None
    }

    /// La Promo's settings the rules read (its points and `par_s` stay with the caller).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub size: usize,
        pub targets: usize,
        pub turns: usize,
        pub decoys: usize,
        pub walls: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                size: 7,
                targets: 2,
                turns: 4,
                decoys: 4,
                walls: 3,
            }
        }
    }

    /// The day's board as La Promo's content has it (`laser` a cell, `dir` 0 up, 1 right, 2 down,
    /// 3 left; `start` and `solution` a tilt for each mirror, 0 "/" and 1 "\"; `path` the beam's
    /// way when solved; `turns` the mirrors on it; `asked` the turns the settings asked for), with
    /// the clock.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub size: usize,
        pub laser: usize,
        pub dir: usize,
        pub walls: Vec<usize>,
        pub targets: Vec<usize>,
        pub mirrors: Vec<usize>,
        pub start: Vec<u8>,
        pub solution: Vec<u8>,
        pub path: Vec<usize>,
        pub turns: usize,
        #[serde(default)]
        pub asked: usize,
        pub time_limit_s: i64,
    }

    /// Each mirror's tilt now, the taps made, whether it was solved (and when, on the clock).
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub tilts: Vec<u8>,
        pub taps: usize,
        pub solved: bool,
        pub finished: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solved_ms: Option<i64>,
    }

    pub struct Mirrors;

    /// The targets the beam passes with these tilts.
    fn lit_targets(d: &Day, tilts: &[u8]) -> Vec<usize> {
        let walls: BTreeSet<usize> = d.walls.iter().copied().collect();
        let map: BTreeMap<usize, u8> = d
            .mirrors
            .iter()
            .copied()
            .zip(tilts.iter().copied())
            .collect();
        let beam: BTreeSet<usize> = trace(d.size, d.laser, d.dir, &walls, &map)
            .into_iter()
            .collect();
        let mut lit: Vec<usize> = d
            .targets
            .iter()
            .copied()
            .filter(|t| beam.contains(t))
            .collect();
        lit.sort();
        lit.dedup();
        lit
    }

    fn numbers(d: &Day, s: &State) -> Value {
        json!({"tilts": s.tilts, "lit": lit_targets(d, &s.tilts), "solved": s.solved,
               "finished": s.finished})
    }

    impl Game for Mirrors {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s)
                || !(5..=9).contains(&s.size)
                || !(1..=3).contains(&s.targets)
                || !(2..=10).contains(&s.turns)
                || s.decoys > 12
                || s.walls > 12
            {
                return Err(
                    "size 5 to 9, targets 1 to 3, turns 2 to 10, decoys and walls 0 to 12".into(),
                );
            }
            let m = make_board(
                &mut Rng::new(seed),
                s.size,
                s.targets,
                s.turns,
                s.decoys,
                s.walls,
            )
            .ok_or("No mirror board came from this seed: try fewer mirrors or walls.")?;
            Ok(Day {
                size: s.size,
                laser: m.laser,
                dir: m.dir,
                walls: m.walls,
                targets: m.targets,
                mirrors: m.mirrors,
                start: m.start,
                solution: m.solution,
                path: m.path,
                turns: m.turns,
                asked: s.turns,
                time_limit_s: s.time_limit_s,
            })
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let cells = d.size * d.size;
            (3..=12).contains(&d.size)
                && d.laser < cells
                && d.dir < 4
                && d.walls
                    .iter()
                    .chain(&d.targets)
                    .chain(&d.mirrors)
                    .chain(&d.path)
                    .all(|&k| k < cells)
                && d.start.len() == d.mirrors.len()
                && d.solution.len() == d.mirrors.len()
                && d.start.iter().chain(&d.solution).all(|&t| t <= 1)
                && state.is_none_or(|s| {
                    s.tilts.len() == d.mirrors.len() && s.tilts.iter().all(|&t| t <= 1)
                })
        }

        fn start(d: &Day) -> State {
            State {
                tilts: d.start.clone(),
                taps: 0,
                solved: false,
                finished: false,
                solved_ms: None,
            }
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(d, s);
            for (key, value) in [
                ("size", json!(d.size)),
                ("laser", json!(d.laser)),
                ("dir", json!(d.dir)),
                ("walls", json!(d.walls)),
                ("targets", json!(d.targets)),
                ("mirrors", json!(d.mirrors)),
            ] {
                out[key] = value;
            }
            out
        }

        /// `{turn: k}` turns the mirror on cell `k` the other way. Every target lit ends the game
        /// on the clock (`solved_ms`); a move at or past the clock counts, then the game is over.
        fn step(
            d: &Day,
            s: &State,
            mv: &Value,
            elapsed_ms: i64,
            _args: &Value,
        ) -> Option<Moved<State>> {
            Some((|| {
                playing(s.finished)?;
                let at = whole(mv.get("turn"), 0, (d.size * d.size) as i64 - 1)
                    .and_then(|k| d.mirrors.iter().position(|&m| m == k as usize))
                    .ok_or_else(|| refuse("invalid_move", "Tap a mirror."))?;
                let mut tilts = s.tilts.clone();
                tilts[at] ^= 1;
                let solved = lit_targets(d, &tilts).len() == d.targets.len();
                let next = State {
                    tilts,
                    taps: s.taps + 1,
                    solved,
                    finished: solved || elapsed_ms >= d.time_limit_s * 1000,
                    solved_ms: if solved {
                        Some(elapsed_ms)
                    } else {
                        s.solved_ms
                    },
                };
                Ok(Step {
                    answer: numbers(d, &next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved` (and when, `solved_ms`), the `taps` made and the targets `lit`
        /// of the board's `targets`.
        fn result(d: &Day, s: &State) -> Value {
            json!({"solved": s.solved, "solved_ms": s.solved_ms, "taps": s.taps,
                   "lit": lit_targets(d, &s.tilts).len(), "targets": d.targets.len(),
                   "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"solution": d.solution})
        }

        /// `min_time_ms`: 400 ms a mirror the beam turns on.
        fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
            Some(floor(d.turns as i64 * MS_PER_MIRROR))
        }

        fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
            Some(if d.turns >= d.asked {
                vec![]
            } else {
                vec![issue(
                    "fewer_turns",
                    "warn",
                    &format!(
                        "The beam turns on {} mirrors, not {}: it fits.",
                        d.turns, d.asked
                    ),
                )]
            })
        }
    }

    /// Every `mirrors.*` call of the contract (Mossgrid's `beam`, `solve`, `level`, `daily` and
    /// `stars` are not its names or take no puzzle).
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        if name == "solve" && args.get("puzzle").is_none() {
            return None;
        }
        serve::<Mirrors>(name, args)
    }
}
