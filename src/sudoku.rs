//! Sudoku: fill the 9 × 9 grid so every row, column and box holds 1 to 9 once. Four difficulties, by the steps a
//! person needs to solve it (`grade`), and as many puzzles of each as wanted: number `n` of a difficulty is the
//! same on every phone. Every puzzle is solved by logic alone, never by a guess, so it has exactly one solution.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

const CELLS: usize = 81;
const ALL: u16 = 0b11_1111_1110;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    /// The only place left for a number in a box, row or column.
    Easy,
    /// Also the only number left for a cell.
    Medium,
    /// Also numbers locked in a line of a box, pairs and triples.
    Hard,
    /// Also X-wings, swordfish and wings.
    Expert,
}

#[derive(Serialize)]
pub struct Puzzle {
    /// Row by row: 0 empty, else the number shown.
    pub givens: Vec<u8>,
    pub solution: Vec<u8>,
    /// Seconds under which a solve earns 3 stars.
    pub par_s: u32,
}

/// The 27 rows, columns and boxes (in that order), each its 9 cells.
static UNITS: [[usize; 9]; 27] = {
    let mut out = [[0; 9]; 27];
    let mut k = 0;
    while k < CELLS {
        let (r, c) = (k / 9, k % 9);
        out[r][c] = k;
        out[9 + c][r] = k;
        out[18 + r / 3 * 3 + c / 3][r % 3 * 3 + c % 3] = k;
        k += 1;
    }
    out
};

/// The 20 cells each cell shares a row, column or box with.
static PEERS: [[usize; 20]; CELLS] = {
    let mut out = [[0; 20]; CELLS];
    let mut a = 0;
    while a < CELLS {
        let (mut b, mut n) = (0, 0);
        while b < CELLS {
            if sees(a, b) {
                out[a][n] = b;
                n += 1;
            }
            b += 1;
        }
        a += 1;
    }
    out
};

const fn sees(a: usize, b: usize) -> bool {
    a != b && (a / 9 == b / 9 || a % 9 == b % 9 || (a / 27 == b / 27 && a % 9 / 3 == b % 9 / 3))
}

// ---------------------------------------------------------------- solving as a person does

const fn choose<const N: usize>(n: u32) -> [u16; N] {
    let mut out = [0; N];
    let (mut pick, mut i) = (0u16, 0);
    while i < N {
        if pick.count_ones() == n {
            out[i] = pick;
            i += 1;
        }
        pick += 1;
    }
    out
}

/// Every way to pick 2 or 3 of nine things, a bit each.
fn picks(n: u32) -> &'static [u16] {
    static TWO: [u16; 36] = choose(2);
    static THREE: [u16; 84] = choose(3);
    if n == 2 { &TWO } else { &THREE }
}

/// The bits of the picked sets together, when there are just `n` and no set is empty.
fn together(sets: &[u16; 9], pick: u16, n: u32) -> Option<u16> {
    let (mut all, mut rest) = (0, pick);
    while rest != 0 {
        let set = sets[rest.trailing_zeros() as usize];
        if set == 0 {
            return None;
        }
        all |= set;
        rest &= rest - 1;
    }
    (all.count_ones() == n).then_some(all)
}

/// A grid with, for each empty cell, the numbers it can still take (a bit each; 0 for a filled cell).
struct Notes {
    left: [u16; CELLS],
    empty: usize,
}

impl Notes {
    fn new(givens: &[u8]) -> Self {
        let mut n = Notes {
            left: [ALL; CELLS],
            empty: CELLS,
        };
        for (k, &v) in givens.iter().enumerate() {
            if v != 0 {
                n.put(k, 1 << v);
            }
        }
        n
    }

    fn put(&mut self, k: usize, bit: u16) {
        self.left[k] = 0;
        self.empty -= 1;
        for o in PEERS[k] {
            self.left[o] &= !bit;
        }
    }

    /// Takes `bits` out of the cells `at`; whether anything changed.
    fn drop(&mut self, at: impl Iterator<Item = usize>, bits: u16) -> bool {
        let mut any = false;
        for k in at {
            any |= self.left[k] & bits != 0;
            self.left[k] &= !bits;
        }
        any
    }

    /// Where in unit `u` the number `bit` can still go, as places 0 to 8 (a bit each).
    fn places(&self, u: usize, bit: u16) -> u16 {
        (0..9)
            .filter(|&i| self.left[UNITS[u][i]] & bit != 0)
            .fold(0, |m, i| m | 1 << i)
    }

    fn hidden_single(&mut self) -> bool {
        for unit in &UNITS {
            // the numbers met in one cell, and in more than one
            let (once, more) = unit.iter().fold((0, 0), |(once, more), &k| (once | self.left[k], more | once & self.left[k]));
            let single = once & !more;
            if single != 0 {
                let bit = single & single.wrapping_neg();
                let k = unit.iter().find(|&&k| self.left[k] & bit != 0).unwrap();
                self.put(*k, bit);
                return true;
            }
        }
        false
    }

    fn naked_single(&mut self) -> bool {
        let Some(k) = (0..CELLS).find(|&k| self.left[k].count_ones() == 1) else {
            return false;
        };
        self.put(k, self.left[k]);
        true
    }

    /// A number whose places in one unit all lie in another (a box and a line) goes from the rest of that other.
    fn locked(&mut self) -> bool {
        for d in 1..=9 {
            for u in 0..27 {
                let places = self.places(u, 1 << d);
                if !(2..=3).contains(&places.count_ones()) {
                    continue;
                }
                let cells: Vec<usize> = (0..9)
                    .filter(|i| places >> i & 1 == 1)
                    .map(|i| UNITS[u][i])
                    .collect();
                for o in 0..27 {
                    let other = UNITS[o];
                    if o != u
                        && cells.iter().all(|k| other.contains(k))
                        && self.drop(other.into_iter().filter(|k| !cells.contains(k)), 1 << d)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `n` cells of a unit holding only `n` numbers between them keep them (naked), and `n` numbers with only `n`
    /// places between them take those cells (hidden).
    fn sets(&mut self, n: u32) -> bool {
        for (u, cells) in UNITS.iter().enumerate() {
            let left = cells.map(|k| self.left[k]);
            if left.iter().filter(|&&l| l != 0).count() as u32 <= n {
                continue;
            }
            let places: [u16; 9] = std::array::from_fn(|d| self.places(u, 2 << d));
            for &pick in picks(n) {
                // the cells picked, and the numbers left in them
                if let Some(numbers) = together(&left, pick, n)
                    && self.drop((0..9).filter(|i| pick >> i & 1 == 0).map(|i| cells[i]), numbers)
                {
                    return true;
                }
                // the same pick as numbers, and the places left for them
                if let Some(place) = together(&places, pick, n)
                    && self.drop((0..9).filter(|i| place >> i & 1 == 1).map(|i| cells[i]), !(pick << 1))
                {
                    return true;
                }
            }
        }
        false
    }

    /// X-wing (`n` 2) and swordfish (3): a number held to the same `n` columns in `n` rows leaves those columns
    /// elsewhere, and the same with rows and columns swapped.
    fn fish(&mut self, n: u32) -> bool {
        for d in 1..=9 {
            for (from, to) in [(0, 9), (9, 0)] {
                let lines: [u16; 9] = std::array::from_fn(|i| self.places(from + i, 1 << d));
                for &pick in picks(n) {
                    let picked = |i: usize| pick >> i & 1 == 1;
                    let Some(cover) = together(&lines, pick, n) else { continue };
                    let mut cells = vec![];
                    for c in (0..9).filter(|c| cover >> c & 1 == 1) {
                        cells.extend((0..9).filter(|&i| !picked(i)).map(|i| UNITS[to + c][i]));
                    }
                    if self.drop(cells.into_iter(), 1 << d) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// XY-wing and XYZ-wing: a cell of two (or three) numbers and two pairs it sees that share one number between
    /// them: a cell that sees all of those holding it can't take it.
    fn wing(&mut self) -> bool {
        let pairs: Vec<usize> = (0..CELLS).filter(|&k| self.left[k].count_ones() == 2).collect();
        for hinge in 0..CELLS {
            let h = self.left[hinge];
            if !(2..=3).contains(&h.count_ones()) {
                continue;
            }
            for (i, &a) in pairs.iter().enumerate() {
                for &b in &pairs[i + 1..] {
                    let (x, y) = (self.left[a], self.left[b]);
                    let shared = x & y;
                    if !sees(hinge, a)
                        || !sees(hinge, b)
                        || shared.count_ones() != 1
                        || h | shared != x | y
                        || h & !shared != (x | y) & !shared
                    {
                        continue;
                    }
                    let holds = h & shared != 0;
                    let cells: Vec<usize> = (0..CELLS)
                        .filter(|&k| k != hinge && sees(k, a) && sees(k, b) && (!holds || sees(k, hinge)))
                        .collect();
                    if self.drop(cells.into_iter(), shared) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The easiest step there is, as hard as `most` at most: how hard it was.
    fn step(&mut self, most: Difficulty) -> Option<Difficulty> {
        use Difficulty::*;
        if self.hidden_single() {
            Some(Easy)
        } else if most >= Medium && self.naked_single() {
            Some(Medium)
        } else if most >= Hard && (self.locked() || self.sets(2) || self.sets(3)) {
            Some(Hard)
        } else if most >= Expert && (self.fish(2) || self.wing() || self.fish(3)) {
            Some(Expert)
        } else {
            None
        }
    }
}

/// The hardest step a grid needs, `most` at most; none when it can't be solved that way.
pub fn grade(givens: &[u8], most: Difficulty) -> Option<Difficulty> {
    let mut notes = Notes::new(givens);
    let mut worst = Difficulty::Easy;
    while notes.empty > 0 {
        worst = worst.max(notes.step(most)?);
    }
    Some(worst)
}

// ---------------------------------------------------------------- making

/// A full grid, drawn at random: the cell with the fewest numbers left first.
fn full(rng: &mut Rng) -> Vec<u8> {
    fn fill(grid: &mut [u8], rng: &mut Rng) -> bool {
        let free = |grid: &[u8], k: usize| {
            PEERS[k].iter().fold(ALL, |m, &o| m & !(1 << grid[o]))
        };
        let Some((k, left)) = (0..CELLS)
            .filter(|&k| grid[k] == 0)
            .map(|k| (k, free(grid, k)))
            .min_by_key(|(_, left)| left.count_ones())
        else {
            return true;
        };
        let mut digits: Vec<u8> = (1..=9).filter(|d| left >> d & 1 == 1).collect();
        rng.shuffle(&mut digits);
        for d in digits {
            grid[k] = d;
            if fill(grid, rng) {
                return true;
            }
        }
        grid[k] = 0;
        false
    }
    let mut grid = vec![0; CELLS];
    fill(&mut grid, rng);
    grid
}

/// The fewest numbers a puzzle shows, and its par in seconds.
fn shape(difficulty: Difficulty) -> (usize, u32) {
    match difficulty {
        Difficulty::Easy => (38, 360),
        Difficulty::Medium => (30, 600),
        Difficulty::Hard => (25, 960),
        Difficulty::Expert => (0, 1500),
    }
}

/// Puzzle `number` (from 1) of a difficulty: a full grid with numbers taken away while it can still be solved with
/// its steps, made again until it needs one of its own.
pub fn puzzle(difficulty: Difficulty, number: u32) -> Puzzle {
    let mut rng = Rng::for_level(&format!("sudoku.{difficulty:?}"), number);
    let (fewest, par_s) = shape(difficulty);
    loop {
        let solution = full(&mut rng);
        let mut givens = solution.clone();
        let mut order: Vec<usize> = (0..CELLS).collect();
        rng.shuffle(&mut order);
        let mut left = CELLS;
        for k in order {
            if left == fewest {
                break;
            }
            givens[k] = 0;
            if grade(&givens, difficulty).is_some() {
                left -= 1;
            } else {
                givens[k] = solution[k];
            }
        }
        if grade(&givens, difficulty) == Some(difficulty) {
            return Puzzle {
                givens,
                solution,
                par_s,
            };
        }
    }
}

// ---------------------------------------------------------------- the rules

/// What the screen shows: the cells clashing with another in their row, column or box, and
/// whether the grid is solved.
#[derive(Serialize)]
pub struct Check {
    pub conflicts: Vec<usize>,
    pub solved: bool,
}

pub fn check(givens: &[u8], grid: &[u8]) -> Check {
    let conflicts: Vec<usize> = (0..CELLS)
        .filter(|&k| grid[k] != 0 && PEERS[k].iter().any(|&o| grid[o] == grid[k]))
        .collect();
    let solved = conflicts.is_empty()
        && grid.iter().all(|&v| v != 0)
        && givens.iter().zip(grid).all(|(&g, &v)| g == 0 || g == v);
    Check { conflicts, solved }
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
