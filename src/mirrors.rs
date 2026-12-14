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
