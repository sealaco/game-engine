//! Half & Half: fill the grid with two icons, half of each in every row and column, never three of
//! the same side by side; cells joined by "=" match, by "x" differ. The same rules as the server's
//! `apps/api/app/games/sun_moon/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// A cell: -1 empty, 0 the first icon, 1 the second.
pub const EMPTY: i8 = -1;
const BUILD_BUDGET: usize = 200_000; // lines logic may look at for one puzzle, all tries together

/// A sign between two side-by-side cells (`a < b`): `same` for "=", else "x".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    pub a: usize,
    pub b: usize,
    pub same: bool,
}

/// Every full line that keeps the rules, as bits (bit i: the second icon in place i).
pub fn valid_lines(size: usize) -> Vec<u32> {
    let full = (1u32 << size) - 1;
    (0..1u32 << size)
        .filter(|&bits| bits.count_ones() as usize == size / 2 && !three(bits, full, size))
        .collect()
}

fn three(bits: u32, full: u32, size: usize) -> bool {
    let other = !bits & full;
    let runs = (bits & bits >> 1 & bits >> 2) | (other & other >> 1 & other >> 2);
    runs & ((1 << (size - 2)) - 1) != 0
}

/// The cells of every row, top to bottom, then of every column, left to right.
fn lines(size: usize) -> Vec<Vec<usize>> {
    let rows = (0..size).map(|r| (0..size).map(|c| r * size + c).collect());
    let cols = (0..size).map(|c| (0..size).map(|r| r * size + c).collect());
    rows.chain(cols).collect()
}

/// Solving by logic alone, one line at a time: a cell every way of finishing its line fills the
/// same is known; repeated until nothing changes. A puzzle it finishes has exactly one solution.
pub struct Logic {
    size: usize,
    full: u32,
    valid: Vec<u32>,
    lines: Vec<Vec<usize>>,
    signed: Vec<(u32, u32)>,
    memo: HashMap<(usize, u32, u32), Option<(u32, u32)>>,
    /// Lines looked at (the budget).
    pub checks: usize,
}

impl Logic {
    pub fn new(size: usize, signs: &[Sign]) -> Self {
        let lines = lines(size);
        let kind: HashMap<(usize, usize), bool> =
            signs.iter().map(|s| ((s.a, s.b), s.same)).collect();
        let signed = lines
            .iter()
            .map(|cells| {
                let (mut signed, mut differ) = (0, 0);
                for i in 0..size - 1 {
                    if let Some(&same) = kind.get(&(cells[i], cells[i + 1])) {
                        signed |= 1 << i;
                        differ |= (!same as u32) << i;
                    }
                }
                (signed, differ)
            })
            .collect();
        Logic {
            size,
            full: (1 << size) - 1,
            valid: valid_lines(size),
            lines,
            signed,
            memo: HashMap::new(),
            checks: 0,
        }
    }

    fn known(&self, board: &[i8], line: usize) -> (u32, u32) {
        let (mut known, mut values) = (0, 0);
        for (i, &cell) in self.lines[line].iter().enumerate() {
            if board[cell] != EMPTY {
                known |= 1 << i;
                values |= (board[cell] as u32) << i;
            }
        }
        (known, values)
    }

    /// The unknown places every way of finishing a line fills the same: (must be the second icon,
    /// must be the first); None when no way is left.
    fn forced(&mut self, line: usize, known: u32, values: u32) -> Option<(u32, u32)> {
        if let Some(&hit) = self.memo.get(&(line, known, values)) {
            return hit;
        }
        let (signed, differ) = self.signed[line];
        let (mut must_b, mut must_a, mut found) = (self.full, self.full, false);
        for &way in &self.valid {
            if way & known == values && (way ^ way >> 1) & signed == differ {
                must_b &= way;
                must_a &= !way;
                found = true;
            }
        }
        let out = found.then(|| (must_b & !known & self.full, must_a & !known & self.full));
        self.memo.insert((line, known, values), out);
        out
    }

    /// The board with every cell logic finds filled in; None when it breaks a rule.
    pub fn solve(&mut self, board: &[i8]) -> Option<Vec<i8>> {
        let mut board = board.to_vec();
        let n = 2 * self.size;
        let mut todo: VecDeque<usize> = (0..n).collect();
        let mut queued = vec![true; n];
        while let Some(line) = todo.pop_front() {
            queued[line] = false;
            self.checks += 1;
            let (known, values) = self.known(&board, line);
            let (must_b, must_a) = self.forced(line, known, values)?;
            if must_b | must_a == 0 {
                continue;
            }
            for i in 0..self.size {
                let cell = self.lines[line][i];
                if must_b >> i & 1 == 1 {
                    board[cell] = 1;
                } else if must_a >> i & 1 == 1 {
                    board[cell] = 0;
                } else {
                    continue;
                }
                for other in [cell / self.size, self.size + cell % self.size] {
                    if other != line && !queued[other] {
                        queued[other] = true;
                        todo.push_back(other);
                    }
                }
            }
        }
        Some(board)
    }

    /// True when logic alone fills the whole board.
    pub fn solves(&mut self, board: &[i8]) -> bool {
        self.solve(board).is_some_and(|b| !b.contains(&EMPTY))
    }
}

// ---------------------------------------------------------------- making a puzzle

fn full_grid(rng: &mut Rng, size: usize) -> Vec<i8> {
    let (half, full) = (size / 2, (1u32 << size) - 1);
    let options = valid_lines(size);
    let mut rows: Vec<u32> = vec![];

    fn fill(
        rng: &mut Rng,
        rows: &mut Vec<u32>,
        options: &[u32],
        size: usize,
        half: usize,
        full: u32,
    ) -> bool {
        if rows.len() == size {
            return true;
        }
        let mut order = options.to_vec();
        rng.shuffle(&mut order);
        for line in order {
            let depth = rows.len() + 1;
            let fits_cols = (0..size).all(|col| {
                let bs = rows.iter().filter(|&&r| r >> col & 1 == 1).count()
                    + (line >> col & 1) as usize;
                bs <= half && depth - bs <= half
            });
            let fits_three = rows.len() < 2 || {
                let (top, mid) = (rows[rows.len() - 2], rows[rows.len() - 1]);
                top & mid & line == 0 && !top & !mid & !line & full == 0
            };
            if fits_cols && fits_three {
                rows.push(line);
                if fill(rng, rows, options, size, half, full) {
                    return true;
                }
                rows.pop();
            }
        }
        false
    }

    fill(rng, &mut rows, &options, size, half, full);
    (0..size * size)
        .map(|k| (rows[k / size] >> (k % size) & 1) as i8)
        .collect()
}

fn edges(size: usize) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for k in 0..size * size {
        let (r, c) = (k / size, k % size);
        if c + 1 < size {
            out.push((k, k + 1));
        }
        if r + 1 < size {
            out.push((k, k + size));
        }
    }
    out.sort();
    out
}

fn signs(rng: &mut Rng, solution: &[i8], size: usize, eq: usize, x: usize) -> (Vec<Sign>, usize) {
    let (mut same, mut differ): (Vec<_>, Vec<_>) = edges(size)
        .into_iter()
        .partition(|&(a, b)| solution[a] == solution[b]);
    rng.shuffle(&mut same);
    rng.shuffle(&mut differ);
    let (eq_n, x_n) = (eq.min(same.len()), x.min(differ.len()));
    let mut out: Vec<Sign> = same[..eq_n]
        .iter()
        .map(|&(a, b)| Sign { a, b, same: true })
        .collect();
    out.extend(
        differ[..x_n]
            .iter()
            .map(|&(a, b)| Sign { a, b, same: false }),
    );
    out.sort_by_key(|s| (s.a, s.b));
    (out, eq - eq_n + x - x_n)
}

fn fewest_givens(rng: &mut Rng, solution: &[i8], logic: &mut Logic) -> Vec<usize> {
    let mut board = solution.to_vec();
    let mut order: Vec<usize> = (0..solution.len()).collect();
    rng.shuffle(&mut order);
    for cell in order {
        board[cell] = EMPTY;
        if !logic.solves(&board) {
            board[cell] = solution[cell];
        }
    }
    (0..board.len()).filter(|&k| board[k] != EMPTY).collect()
}

fn more_givens(
    rng: &mut Rng,
    kept: &[usize],
    signs: &[Sign],
    cells: usize,
    count: usize,
) -> Vec<usize> {
    let mut given: Vec<usize> = kept.to_vec();
    let partners = |k: usize| {
        signs.iter().filter_map(move |s| {
            if s.a == k {
                Some(s.b)
            } else if s.b == k {
                Some(s.a)
            } else {
                None
            }
        })
    };
    let mut spare: Vec<usize> = (0..cells).filter(|k| !kept.contains(k)).collect();
    rng.shuffle(&mut spare);
    let mut later = vec![];
    for cell in spare {
        if given.len() >= count {
            break;
        }
        if partners(cell).any(|p| given.contains(&p)) {
            later.push(cell);
        } else {
            given.push(cell);
        }
    }
    for cell in later {
        if given.len() >= count {
            break;
        }
        given.push(cell);
    }
    given.sort();
    given
}

/// A puzzle: its size, the given cells (-1 empty), the signs and the solution.
#[derive(Serialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub givens: Vec<i8>,
    pub signs: Vec<Sign>,
    pub solution: Vec<i8>,
}

/// A puzzle logic alone solves (so exactly one solution), with about `given` cells shown and
/// `eq` "=" and `x` "x" signs.
pub fn make_puzzle(rng: &mut Rng, size: usize, given: usize, eq: usize, x: usize) -> Puzzle {
    let mut checks = 0;
    let mut best: Option<(usize, Vec<i8>, Vec<Sign>, Vec<usize>)> = None;
    loop {
        let solution = full_grid(rng, size);
        let (signs, short) = signs(rng, &solution, size, eq, x);
        let mut logic = Logic::new(size, &signs);
        let kept = fewest_givens(rng, &solution, &mut logic);
        checks += logic.checks;
        let better = best
            .as_ref()
            .is_none_or(|b| (short, kept.len()) < (b.0, b.3.len()));
        if better {
            best = Some((short, solution, signs, kept));
        }
        let b = best.as_ref().unwrap();
        if (b.0 == 0 && b.3.len() <= given) || checks >= BUILD_BUDGET {
            break;
        }
    }
    let (_, solution, signs, kept) = best.unwrap();
    let at = more_givens(rng, &kept, &signs, size * size, given);
    let givens = (0..size * size)
        .map(|k| if at.contains(&k) { solution[k] } else { EMPTY })
        .collect();
    Puzzle {
        size,
        givens,
        signs,
        solution,
    }
}

// ---------------------------------------------------------------- the rules

/// True when the icon on `cell` breaks a rule: more than half of it in its row or column, three of
/// it side by side there, or a sign with a filled partner not kept.
pub fn breaks_rule(board: &[i8], size: usize, cell: usize, signs: &[Sign]) -> bool {
    let value = board[cell];
    if value == EMPTY {
        return false;
    }
    let (row, col) = (cell / size, cell % size);
    let row_line: Vec<i8> = board[row * size..(row + 1) * size].to_vec();
    let col_line: Vec<i8> = (0..size).map(|r| board[r * size + col]).collect();
    for (line, at) in [(row_line, col), (col_line, row)] {
        if line.iter().filter(|&&v| v == value).count() > size / 2 {
            return true;
        }
        let lo = at.saturating_sub(2);
        let hi = at.min(size - 3);
        if (lo..=hi).any(|s| line[s] == value && line[s + 1] == value && line[s + 2] == value) {
            return true;
        }
    }
    signs.iter().any(|s| {
        let other = if s.a == cell {
            s.b
        } else if s.b == cell {
            s.a
        } else {
            return false;
        };
        board[other] != EMPTY && (board[other] == value) != s.same
    })
}

/// Every cell filled, every line keeps the rules, every sign kept, the given cells as they are.
pub fn is_solved(size: usize, givens: &[i8], signs: &[Sign], board: &[i8]) -> bool {
    if board.len() != size * size || board.contains(&EMPTY) {
        return false;
    }
    let valid = valid_lines(size);
    let lines_ok = lines(size).iter().all(|cells| {
        let bits = cells
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, &c)| acc | (board[c] as u32) << i);
        valid.contains(&bits)
    });
    lines_ok
        && signs.iter().all(|s| (board[s.a] == board[s.b]) == s.same)
        && givens
            .iter()
            .zip(board)
            .all(|(&g, &v)| g == EMPTY || g == v)
}

/// What the screen shows: the cells breaking a rule, and whether the board is solved.
#[derive(Serialize)]
pub struct Check {
    pub breaks: Vec<usize>,
    pub solved: bool,
}

pub fn check(size: usize, givens: &[i8], signs: &[Sign], board: &[i8]) -> Check {
    Check {
        breaks: (0..board.len())
            .filter(|&k| breaks_rule(board, size, k, signs))
            .collect(),
        solved: is_solved(size, givens, signs, board),
    }
}

// ---------------------------------------------------------------- levels

/// A level's (size, given cells, "=" signs, "x" signs, par seconds), from 1: the server's week,
/// easiest first.
fn level_row(level: u32) -> (usize, usize, usize, usize, u32) {
    match level {
        0..=10 => (6, 10, 3, 4, 40),
        11..=20 => (6, 8, 3, 3, 50),
        21..=30 => (6, 6, 2, 3, 60),
        31..=40 => (8, 14, 4, 4, 110),
        _ => (8, 9, 3, 3, 150),
    }
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (size, given, eq, x, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("half_half", level), size, given, eq, x),
        par,
    )
}

/// The daily puzzle (days since 1970) at a level's difficulty.
pub fn daily(day: u32, like_level: u32) -> (Puzzle, u32) {
    let (size, given, eq, x, par) = level_row(like_level);
    (
        make_puzzle(
            &mut Rng::for_level("half_half.daily", day),
            size,
            given,
            eq,
            x,
        ),
        par,
    )
}

/// Stars for a solve in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    let par = par_s as u64 * 1000;
    if ms <= par {
        3
    } else if ms <= par * 2 {
        2
    } else {
        1
    }
}
