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
    make_checked(rng, size, given, eq, x).0
}

/// `make_puzzle`, with what the budget made it give up: the given cells above the asked number
/// and the signs short of the asked ones.
pub fn make_checked(
    rng: &mut Rng,
    size: usize,
    given: usize,
    eq: usize,
    x: usize,
) -> (Puzzle, usize, usize) {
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
    let (short, solution, signs, kept) = best.unwrap();
    let extra = kept.len().saturating_sub(given);
    let at = more_givens(rng, &kept, &signs, size * size, given);
    let givens = (0..size * size)
        .map(|k| if at.contains(&k) { solution[k] } else { EMPTY })
        .collect();
    (
        Puzzle {
            size,
            givens,
            signs,
            solution,
        },
        extra,
        short,
    )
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

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Half & Half: `sun_moon.*`; this file's `half_half.*` calls are Mossgrid's)

use crate::game::{
    Game, HintKind, HintKinds, Refused, fits_clock, floor, issue, refuse, serve, state_arg,
    taps_of, whole,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The least time a person takes a cell they fill (La Promo's `MS_PER_CELL`).
const MS_PER_CELL: i64 = 250;
/// A tap cycles through the icons: one replaced on its cell sooner than this was only passed on
/// the way, never a rule break (La Promo's `PASS_MS`).
const PASS_MS: i64 = 400;
const HINTS: [&str; 3] = ["fill_cell", "show_mistake", "next_step"];
const THEME_FIELDS: [&str; 7] = [
    "key",
    "name",
    "icon_a",
    "icon_b",
    "name_a",
    "name_b",
    "grid_colour",
];
const PUBLIC_FIELDS: [&str; 6] = [
    "name",
    "icon_a",
    "icon_b",
    "name_a",
    "name_b",
    "grid_colour",
];

/// A weekday's puzzle row (La Promo's `HalfDay`: which row plays on which day is the caller's) and
/// the break costs that make a log that can't be believed count the most breaks. The day's theme
/// comes as `content: {theme}` (La Promo's own Sun & Moon when it is left out).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub given: usize,
    pub eq: usize,
    pub x: usize,
    pub fast_s: u32,
    pub break_cost: u32,
    pub break_max: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 6,
            given: 10,
            eq: 3,
            x: 4,
            fast_s: 40,
            break_cost: 15,
            break_max: 150,
        }
    }
}

/// The day's puzzle as La Promo's content has it (`givens` null where empty, `signs` as `[a, b,
/// "=" or "x"]`), with `break_cap`: the breaks that cost the most (what a log that can't be
/// believed counts; 0 when breaks are free).
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub givens: Vec<Option<i8>>,
    pub signs: Vec<(usize, usize, String)>,
    pub fast_s: u32,
    pub solution: Vec<i8>,
    #[serde(default)]
    pub extra_given: usize,
    #[serde(default)]
    pub signs_short: usize,
    pub theme: Value,
    pub break_cap: usize,
}

/// The board handed in, the board the taps made, the rule breaks counted, why the tap log is no
/// proof (`bad_log`) and the hints given (`{key, at_ms, hint}`).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct State {
    pub answers: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Vec<Option<i8>>>,
    pub breaks: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bad_log: Option<String>,
    #[serde(default)]
    pub hints: Vec<Value>,
}

pub struct SunMoon;

type Board = Vec<Option<i8>>;

impl Day {
    fn signs(&self) -> Vec<Sign> {
        self.signs
            .iter()
            .map(|(a, b, kind)| Sign {
                a: *a,
                b: *b,
                same: kind == "=",
            })
            .collect()
    }
}

fn plain(board: &[Option<i8>]) -> Vec<i8> {
    board.iter().map(|v| v.unwrap_or(EMPTY)).collect()
}

/// A value as a board of the puzzle (a value per cell: 0, 1 or null), None when it isn't one.
fn parse(d: &Day, value: &Value) -> Option<Board> {
    let list = value.as_array().filter(|l| l.len() == d.size * d.size)?;
    list.iter()
        .map(|v| match v {
            Value::Null => Some(None),
            _ => whole(Some(v), 0, 1).map(|n| Some(n as i8)),
        })
        .collect()
}

/// The cells "Fill a cell" hints filled and locked: cell → value.
fn hinted(s: &State) -> BTreeMap<usize, i8> {
    s.hints
        .iter()
        .filter(|h| h["key"] == "fill_cell")
        .filter_map(|h| {
            let hint = &h["hint"];
            let cell = hint.get("cell")?.as_i64()?;
            let value = whole(hint.get("value"), 0, 1)?;
            Some((usize::try_from(cell).ok()?, value as i8))
        })
        .collect()
}

/// The board with the given cells and the hint-filled ones as they are (no tap moves them).
fn locked_board(d: &Day, s: &State, board: &[Option<i8>]) -> Board {
    let mut out = board.to_vec();
    for (cell, v) in d.givens.iter().enumerate() {
        if v.is_some() {
            out[cell] = *v;
        }
    }
    for (cell, value) in hinted(s) {
        if cell < out.len() {
            out[cell] = Some(value);
        }
    }
    out
}

/// The cells the student filled in (neither given nor from a hint), right and wrong.
fn cell_counts(d: &Day, s: &State, board: &[Option<i8>]) -> (usize, usize) {
    let locked = hinted(s);
    let (mut right, mut wrong) = (0, 0);
    for (cell, value) in board.iter().enumerate() {
        let Some(value) = value else { continue };
        if d.givens[cell].is_some() || locked.contains_key(&cell) {
            continue;
        }
        if *value == d.solution[cell] {
            right += 1;
        } else {
            wrong += 1;
        }
    }
    (right, wrong)
}

/// Whether the board is solved: filled, every line and sign kept, the given cells as they are.
fn board_solved(d: &Day, board: &[Option<i8>]) -> bool {
    let givens: Vec<i8> = plain(&d.givens);
    is_solved(d.size, &givens, &d.signs(), &plain(board))
}

/// The taps so far, replayed on the puzzle: each puts an icon (0 or 1) or empties its cell (-1); a
/// tap on a given or hint-filled cell or off the grid is ignored. An icon placed where it breaks a
/// rule is a rule break once the log shows it stayed `PASS_MS` (the most counted from any log
/// sent). Keeps the board and the breaks.
fn take_moves(d: &Day, s: &State, taps: &[Value]) -> State {
    let cells = d.size * d.size;
    let signs = d.signs();
    let mut board: Board = d.givens.clone();
    let mut locked: BTreeSet<usize> = (0..cells).filter(|&c| board[c].is_some()).collect();
    let mut fills: Vec<(i64, usize, i8)> = s
        .hints
        .iter()
        .filter(|h| h["key"] == "fill_cell")
        .filter_map(|h| {
            let hint = &h["hint"];
            let cell = hint.get("cell")?.as_i64()?;
            let value = whole(hint.get("value"), 0, 1)?;
            let cell = usize::try_from(cell).ok().filter(|&c| c < cells)?;
            Some((h["at_ms"].as_i64().unwrap_or(0), cell, value as i8))
        })
        .collect();
    fills.sort();
    let (mut breaks, mut last, mut filled) = (0usize, 0i64, 0usize);
    let mut broke: BTreeMap<usize, i64> = BTreeMap::new(); // cell -> when an icon that breaks a rule went there
    for tap in taps {
        let at = whole(tap.get("t_ms"), 0, 1_000_000_000).unwrap_or(last);
        while filled < fills.len() && fills[filled].0 <= at {
            let (_, cell, value) = fills[filled];
            board[cell] = Some(value);
            locked.insert(cell);
            filled += 1;
        }
        last = last.max(at);
        let Some(cell) = whole(tap.get("cell"), 0, cells as i64 - 1).map(|c| c as usize) else {
            continue;
        };
        if locked.contains(&cell) {
            continue;
        }
        let Some(value) = whole(tap.get("value"), -1, 1) else {
            continue;
        };
        if let Some(when) = broke.remove(&cell) {
            if at - when >= PASS_MS {
                breaks += 1;
            }
        }
        board[cell] = if value == -1 { None } else { Some(value as i8) };
        if value != -1 && breaks_rule(&plain(&board), d.size, cell, &signs) {
            broke.insert(cell, at);
        }
    }
    for &(at, cell, value) in &fills[filled..] {
        board[cell] = Some(value);
        last = at;
    }
    breaks += broke.values().filter(|&&at| last - at >= PASS_MS).count();
    State {
        board: Some(board),
        breaks: s.breaks.max(breaks),
        ..s.clone()
    }
}

/// Why the log can't be believed (`no_log`, `clock`, `board`), None when it can: each cell the
/// student filled must be what the taps left there.
fn doubt(
    d: &Day,
    s: &State,
    taps: Option<&[Value]>,
    answers: &Value,
    since_ms: Option<i64>,
) -> Option<&'static str> {
    let Some(taps) = taps else {
        return Some("no_log");
    };
    if !fits_clock(taps, since_ms) {
        return Some("clock");
    }
    let sent = parse(
        d,
        &if answers.is_array() {
            answers.clone()
        } else {
            json!([])
        },
    )?;
    let made = s.board.clone();
    let locked = hinted(s);
    for (cell, value) in sent.iter().enumerate() {
        let own = value.is_some() && d.givens[cell].is_none() && !locked.contains_key(&cell);
        if own && made.as_ref().is_none_or(|m| m[cell] != *value) {
            return Some("board");
        }
    }
    None
}

fn check_moves(
    d: &Day,
    s: &State,
    taps: Option<&[Value]>,
    answers: &Value,
    since_ms: Option<i64>,
) -> State {
    if s.bad_log.is_some() {
        return s.clone();
    }
    match doubt(d, s, taps, answers, since_ms) {
        None => s.clone(),
        Some(why) => State {
            bad_log: Some(why.into()),
            breaks: s.breaks.max(d.break_cap),
            ..s.clone()
        },
    }
}

/// The board to score: the answers sent (or saved), else the one the taps made, else none
/// filled; the given and hint-filled cells as they are.
fn scored_board(d: &Day, s: &State, answers: &Value) -> Board {
    let sent = answers
        .as_array()
        .filter(|l| !l.is_empty())
        .and_then(|_| parse(d, answers));
    let board = sent
        .or_else(|| s.board.clone())
        .unwrap_or_else(|| vec![None; d.size * d.size]);
    locked_board(d, s, &board)
}

/// What the board makes of the puzzle, as La Promo's `score` reads it: `valid` (a board of the
/// puzzle), `solved`, the `breaks` counted, the cells the player filled `right` and `wrong`, and
/// the log's `bad_log`.
fn judge(d: &Day, s: &State, answers: &Value) -> Value {
    let board = scored_board(d, s, answers);
    let (right, wrong) = cell_counts(d, s, &board);
    json!({"valid": parse(d, answers).is_some(), "solved": board_solved(d, &board),
           "breaks": s.breaks, "right": right, "wrong": wrong, "bad_log": s.bad_log,
           "hints": s.hints.len()})
}

fn line_name(size: usize, line: usize) -> Value {
    if line < size {
        json!({"line": "row", "index": line})
    } else {
        json!({"line": "column", "index": line - size})
    }
}

/// The cells logic finds from the `known` ones in one look at a row or a column.
fn one_step(d: &Day, known: &[i8]) -> BTreeSet<usize> {
    let mut logic = Logic::new(d.size, &d.signs());
    let mut out = BTreeSet::new();
    for (line, cells) in lines(d.size).iter().enumerate() {
        let (k, v) = logic.known(known, line);
        if let Some((must_b, must_a)) = logic.forced(line, k, v) {
            for (i, &cell) in cells.iter().enumerate() {
                if (must_b | must_a) >> i & 1 == 1 {
                    out.insert(cell);
                }
            }
        }
    }
    out
}

/// A cell that can be worked out now from the `known` cells (-1 for unknown), its value and why,
/// by the simplest rule that finds one (the first cell in reading order): `sign`, `three` (two of
/// the same next to it make it the other), `half` (its line has half of one icon already) or
/// `line` (every way of finishing its line puts this icon there). None when nothing can be.
fn next_step(d: &Day, known: &[i8]) -> Option<(usize, i8, Value)> {
    let size = d.size;
    let first = |found: Vec<(usize, i8, Value)>| {
        found
            .into_iter()
            .reduce(|best, x| if x.0 < best.0 { x } else { best })
    };
    let mut found: Vec<(usize, i8, Value)> = vec![];
    for (a, b, kind) in &d.signs {
        for (cell, other) in [(*a, *b), (*b, *a)] {
            if known[cell] == EMPTY && known[other] != EMPTY {
                let value = if kind == "=" {
                    known[other]
                } else {
                    1 - known[other]
                };
                found.push((
                    cell,
                    value,
                    json!({"rule": "sign", "cells": [other], "sign": kind}),
                ));
            }
        }
    }
    if !found.is_empty() {
        return first(found);
    }
    let every = lines(size);
    for cells in &every {
        for (at, &cell) in cells.iter().enumerate() {
            if known[cell] != EMPTY {
                continue;
            }
            let at = at as i64;
            for (p, q) in [(at - 2, at - 1), (at + 1, at + 2), (at - 1, at + 1)] {
                if p < 0 || q >= size as i64 {
                    continue;
                }
                let (p, q) = (cells[p as usize], cells[q as usize]);
                if known[p] != EMPTY && known[p] == known[q] {
                    found.push((
                        cell,
                        1 - known[p],
                        json!({"rule": "three", "cells": [p, q]}),
                    ));
                    break;
                }
            }
        }
    }
    if !found.is_empty() {
        return first(found);
    }
    for (line, cells) in every.iter().enumerate() {
        for icon in [0i8, 1] {
            let have: Vec<usize> = cells
                .iter()
                .copied()
                .filter(|&c| known[c] == icon)
                .collect();
            if have.len() == size / 2 {
                let mut why = line_name(size, line);
                why["rule"] = json!("half");
                why["cells"] = json!(have);
                for &cell in cells.iter().filter(|&&c| known[c] == EMPTY) {
                    found.push((cell, 1 - icon, why.clone()));
                }
            }
        }
    }
    if !found.is_empty() {
        return first(found);
    }
    let mut logic = Logic::new(size, &d.signs());
    for (line, cells) in every.iter().enumerate() {
        let (k, v) = logic.known(known, line);
        let Some((must_b, must_a)) = logic.forced(line, k, v) else {
            continue;
        };
        let mut why = line_name(size, line);
        why["rule"] = json!("line");
        for (i, &cell) in cells.iter().enumerate() {
            if must_b >> i & 1 == 1 {
                found.push((cell, 1, why.clone()));
            } else if must_a >> i & 1 == 1 {
                found.push((cell, 0, why.clone()));
            }
        }
    }
    first(found)
}

impl Game for SunMoon {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Day, String> {
        if ![4, 6, 8].contains(&s.size)
            || s.given > 30
            || s.eq > 12
            || s.x > 12
            || !(10..=600).contains(&s.fast_s)
            || s.break_cost > 200
            || s.break_max > 1000
        {
            return Err("size 4, 6 or 8, given 0 to 30, eq and x 0 to 12, fast_s 10 to 600".into());
        }
        let (p, extra, short) = make_checked(&mut Rng::new(seed), s.size, s.given, s.eq, s.x);
        let theme = if content["theme"].is_object() {
            content["theme"].clone()
        } else {
            json!({"key": "sun", "name": "Sun & Moon", "icon_a": "☀️", "icon_b": "🌙",
                   "name_a": "sun", "name_b": "moon", "grid_colour": "#16171b",
                   "source": "fallback", "why": null})
        };
        Ok(Day {
            size: p.size,
            givens: p
                .givens
                .iter()
                .map(|&v| (v != EMPTY).then_some(v))
                .collect(),
            signs: p
                .signs
                .iter()
                .map(|g| (g.a, g.b, if g.same { "=" } else { "x" }.to_string()))
                .collect(),
            fast_s: s.fast_s,
            solution: p.solution,
            extra_given: extra,
            signs_short: short,
            theme,
            break_cap: if s.break_cost == 0 {
                0
            } else {
                s.break_max.div_ceil(s.break_cost) as usize
            },
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let cells = d.size * d.size;
        [4, 6, 8].contains(&d.size)
            && d.givens.len() == cells
            && d.solution.len() == cells
            && d.givens.iter().flatten().all(|&v| v == 0 || v == 1)
            && d.solution.iter().all(|&v| v == 0 || v == 1)
            && d.signs
                .iter()
                .all(|(a, b, k)| *a < cells && *b < cells && (k == "=" || k == "x"))
            && d.theme.is_object()
            && state.is_none_or(|s| {
                s.board.as_ref().is_none_or(|b| b.len() == cells)
                    && s.hints.iter().filter(|h| h["key"] == "fill_cell").all(|h| {
                        whole(h["hint"].get("cell"), 0, cells as i64 - 1).is_some()
                            && whole(h["hint"].get("value"), 0, 1).is_some()
                    })
            })
    }

    fn start(_d: &Day) -> State {
        State {
            answers: json!([]),
            board: None,
            breaks: 0,
            bad_log: None,
            hints: vec![],
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        let theme: serde_json::Map<String, Value> = PUBLIC_FIELDS
            .iter()
            .map(|f| (f.to_string(), d.theme[*f].clone()))
            .collect();
        json!({"size": d.size, "givens": d.givens,
               "signs": d.signs.iter().map(|(a, b, k)| json!([a, b, k])).collect::<Vec<_>>(),
               "hinted": hinted(s).iter().map(|(c, v)| json!([c, v])).collect::<Vec<_>>(),
               "breaks": s.breaks, "theme": theme})
    }

    /// The board a save or submit hands in (`answers`: a value per cell, 0, 1 or null), with the
    /// tap log (`taps`, each `{t_ms, cell, value}`: 0 or 1 puts an icon, -1 empties the cell)
    /// read as La Promo's `take_moves` and `check_moves` read it. The answer is `valid`, `solved`,
    /// the `breaks` counted, the cells the player filled `right` and `wrong`, `bad_log` (`no_log`,
    /// `clock` with `since_ms`, or `board`: the log leaves out a cell the player filled: charged at
    /// the most breaks, never refused), and the `state` after the log (for `result` and the next
    /// save). The hints given come in `state`.
    fn check(d: &Day, answers: &Value, args: &Value) -> Option<Value> {
        let before = state_arg::<State>(args).unwrap_or_else(|| Self::start(d));
        let taps = taps_of(args);
        let read = match taps {
            Some(t) => take_moves(d, &before, t),
            None => before,
        };
        let since_ms = args.get("since_ms").and_then(Value::as_i64);
        let mut after = check_moves(d, &read, taps.map(Vec::as_slice), answers, since_ms);
        after.answers = answers.clone();
        let mut out = judge(d, &after, answers);
        out["state"] = json!(after);
        Some(out)
    }

    fn result(d: &Day, s: &State) -> Value {
        judge(d, s, &s.answers)
    }

    /// The breaks counted, the right and wrong cells of the board the taps made, and the
    /// solution (La Promo shows it when its settings say so: the caller decides).
    fn reveal(d: &Day, s: &State) -> Value {
        let mut out = json!({"breaks": s.breaks, "solution": d.solution});
        if let Some(board) = &s.board {
            let (right, wrong) = cell_counts(d, s, &locked_board(d, s, board));
            out["right"] = json!(right);
            out["wrong"] = json!(wrong);
        }
        out
    }

    /// The puzzle's solution found by line logic alone from its given cells: the board and
    /// whether logic finished it (one solution).
    fn solve(d: &Day) -> Option<Value> {
        let mut logic = Logic::new(d.size, &d.signs());
        let found = logic.solve(&plain(&d.givens));
        let solved = found.as_ref().is_some_and(|b| !b.contains(&EMPTY));
        Some(json!({"solution": found.filter(|_| solved), "solved": solved}))
    }

    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        let free = d.givens.iter().filter(|v| v.is_none()).count();
        Some(floor(free as i64 * MS_PER_CELL))
    }

    fn hint_kinds(_d: &Day, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys: HINTS
                .iter()
                .map(|&key| HintKind {
                    key,
                    unavailable: s
                        .hints
                        .iter()
                        .any(|h| h["key"] == key)
                        .then(|| json!({"code": "used"})),
                })
                .collect(),
        })
    }

    /// The hint for the board so far (`{answer: the board}`): `fill_cell` fills and locks a right
    /// cell that can't be worked out in one step yet; `show_mistake` names the first wrong filled
    /// cell; `next_step` gives a cell that can be worked out now and why, from the right cells
    /// only. The clock the hint came at (`elapsed_ms`) is kept with it: a filled cell counts from
    /// then.
    fn hint(
        d: &Day,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !HINTS.contains(&key) {
                return Err(refuse("no_hint", "Half & Half has no such hint."));
            }
            if s.hints.iter().any(|h| h["key"] == key) {
                return Err(refuse("no_hint", "You've had this hint already."));
            }
            let board = parse(d, args.get("answer").unwrap_or(&Value::Null)).ok_or_else(|| {
                refuse(
                    "invalid_board",
                    "Send the board so far, as the game's answer.",
                )
            })?;
            let board = locked_board(d, s, &board);
            if board_solved(d, &board) {
                return Err(refuse("no_hint", "The puzzle is solved already."));
            }
            let locked: BTreeSet<usize> = (0..board.len())
                .filter(|&c| d.givens[c].is_some())
                .chain(hinted(s).into_keys())
                .collect();
            let wrong: Vec<usize> = (0..board.len())
                .filter(|&c| board[c].is_some_and(|v| v != d.solution[c]) && !locked.contains(&c))
                .collect();
            let known: Vec<i8> = (0..board.len())
                .map(|c| match board[c] {
                    Some(v) if v == d.solution[c] => v,
                    _ => EMPTY,
                })
                .collect();
            let hint = match key {
                "show_mistake" => {
                    let cell = *wrong
                        .first()
                        .ok_or_else(|| refuse("no_hint", "Nothing you have filled in is wrong."))?;
                    json!({"cell": cell})
                }
                "fill_cell" => {
                    let empty: Vec<usize> =
                        (0..board.len()).filter(|&c| board[c].is_none()).collect();
                    let quick = one_step(d, &known);
                    let cell = empty
                        .iter()
                        .copied()
                        .find(|c| !quick.contains(c))
                        .or_else(|| empty.first().or(wrong.first()).copied())
                        .ok_or_else(|| refuse("no_hint", "Nothing is left to fill."))?;
                    json!({"cell": cell, "value": d.solution[cell]})
                }
                _ => {
                    let (cell, value, why) = next_step(d, &known)
                        .ok_or_else(|| refuse("no_hint", "Nothing can be worked out from here."))?;
                    json!({"cell": cell, "value": value, "why": why})
                }
            };
            let at_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            let mut next = s.clone();
            next.hints
                .push(json!({"key": key, "at_ms": at_ms, "hint": hint}));
            Ok((next, hint))
        })())
    }

    /// The puzzle's `extra_given` cells and `signs_short` signs (`warn`), and the theme: a
    /// default theme that isn't in the Themes tab (`content.default_theme_id` names it, for the
    /// message) and a day's theme that has changed since (`content.theme`: the theme the day
    /// would take now; `bad`).
    fn issues(d: &Day, args: &Value) -> Option<Vec<Value>> {
        let mut found = vec![];
        if d.extra_given > 0 {
            let have = d.givens.iter().filter(|v| v.is_some()).count();
            let cells = |n: usize| format!("{n} given cell{}", if n == 1 { "" } else { "s" });
            found.push(issue(
                "extra_given",
                "warn",
                &format!(
                    "No puzzle with {} came in time: this one has {have}. Make a new one, or give the day more given cells or signs.",
                    cells(have - d.extra_given)
                ),
            ));
        }
        if d.signs_short > 0 {
            found.push(issue(
                "signs_short",
                "warn",
                &format!(
                    "This puzzle has {} sign{} fewer than the day's: its grid has too few cells alike or unlike side by side. Make a new one, or give the day fewer signs.",
                    d.signs_short,
                    if d.signs_short > 1 { "s" } else { "" }
                ),
            ));
        }
        let name = |t: &Value| t["name"].as_str().unwrap_or("").to_string();
        if d.theme["source"] == "fallback" {
            let default = args["content"]["default_theme_id"].as_str().unwrap_or("");
            found.push(issue(
                "theme_missing",
                "warn",
                &format!(
                    "The default theme “{default}” is not in the Themes tab: the day plays {}.",
                    name(&d.theme)
                ),
            ));
        }
        let now = &args["content"]["theme"];
        if now.is_object() && THEME_FIELDS.iter().any(|f| now[*f] != d.theme[*f]) {
            found.push(issue(
                "theme_changed",
                "bad",
                &format!(
                    "This day's theme is now {} (it was made with {}): unpin it to take the new one.",
                    name(now),
                    name(&d.theme)
                ),
            ));
        }
        Some(found)
    }
}

/// Every `sun_moon.*` call of the contract.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<SunMoon>(name, args)
}
