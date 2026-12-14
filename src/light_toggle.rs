//! Light Toggle: a square of lights, some on. A tap flips a light and the ones beside it (up,
//! down, left, right); turn every light off. Boards are made by tapping an all-off board, so a way
//! back always exists. Taps commute and a tap twice undoes itself, so the fewest taps come from
//! linear algebra over GF(2). Boards are at most 11 × 11 (a board fits in a u128).

use crate::rng::Rng;

pub const MAX_SIZE: usize = 11;
const MIN_PAR: usize = 3; // fewer taps than this is too easy a board
const DEALS: usize = 200; // boards tried before taking the hardest seen

/// The lights a tap on `cell` flips, as a bit set.
fn flips(n: usize, cell: usize) -> u128 {
    let (r, c) = (cell / n, cell % n);
    let mut m = 1u128 << cell;
    if r > 0 {
        m |= 1 << (cell - n);
    }
    if r + 1 < n {
        m |= 1 << (cell + n);
    }
    if c > 0 {
        m |= 1 << (cell - 1);
    }
    if c + 1 < n {
        m |= 1 << (cell + 1);
    }
    m
}

/// The lights after a tap on `cell`.
pub fn tap(n: usize, lights: &[bool], cell: usize) -> Vec<bool> {
    let m = flips(n, cell);
    lights
        .iter()
        .enumerate()
        .map(|(k, &on)| on ^ (m >> k & 1 == 1))
        .collect()
}

pub fn is_off(lights: &[bool]) -> bool {
    lights.iter().all(|&on| !on)
}

/// The fewest taps that turn every light off (cells, in order), or None when no taps do. A
/// solution is a set of cells x with A·x = lights over GF(2): the shortest is one solution mixed
/// with the best combination of the null space (at most 8 dimensions up to 11 × 11).
pub fn solve(n: usize, lights: &[bool]) -> Option<Vec<usize>> {
    let cells = n * n;
    // Row i of [A | b]: the taps that flip light i (A is symmetric), and whether it is on.
    let mut rows: Vec<(u128, bool)> = (0..cells).map(|i| (flips(n, i), lights[i])).collect();
    let mut pivots = vec![];
    for col in 0..cells {
        let r = pivots.len();
        let Some(p) = (r..cells).find(|&i| rows[i].0 >> col & 1 == 1) else {
            continue;
        };
        rows.swap(r, p);
        let (bits, on) = rows[r];
        for (i, row) in rows.iter_mut().enumerate() {
            if i != r && row.0 >> col & 1 == 1 {
                row.0 ^= bits;
                row.1 ^= on;
            }
        }
        pivots.push(col);
    }
    if rows[pivots.len()..].iter().any(|&(_, on)| on) {
        return None;
    }
    let base = pivots
        .iter()
        .enumerate()
        .filter(|&(i, _)| rows[i].1)
        .fold(0u128, |x, (_, &col)| x | 1 << col);
    // One null-space vector per free column: it, and each pivot its row has a 1 under it.
    let kernel: Vec<u128> = (0..cells)
        .filter(|c| !pivots.contains(c))
        .map(|f| {
            pivots
                .iter()
                .enumerate()
                .filter(|&(i, _)| rows[i].0 >> f & 1 == 1)
                .fold(1u128 << f, |v, (_, &col)| v | 1 << col)
        })
        .collect();
    let best = (0..1u32 << kernel.len())
        .map(|mix| {
            kernel
                .iter()
                .enumerate()
                .filter(|&(j, _)| mix >> j & 1 == 1)
                .fold(base, |x, (_, v)| x ^ v)
        })
        .min_by_key(|x| x.count_ones())
        .unwrap_or(base);
    Some((0..cells).filter(|&k| best >> k & 1 == 1).collect())
}

/// A board from `taps` distinct random taps on an all-off board, and the fewest taps that clear
/// it. Boards that clear in under 3 taps (or are already off) are dealt again; the hardest is
/// kept if none passes.
pub fn make_board(rng: &mut Rng, n: usize, taps: usize) -> (Vec<bool>, Vec<usize>) {
    let mut kept: Option<(Vec<bool>, Vec<usize>)> = None;
    for _ in 0..DEALS {
        let mut cells: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut cells);
        let lights = cells[..taps.min(n * n)]
            .iter()
            .fold(vec![false; n * n], |l, &k| tap(n, &l, k));
        let best = solve(n, &lights).expect("made by taps");
        if best.len() >= MIN_PAR {
            return (lights, best);
        }
        if kept.as_ref().is_none_or(|k| best.len() > k.1.len()) {
            kept = Some((lights, best));
        }
    }
    kept.unwrap()
}

// ---------------------------------------------------------------- levels

/// A level's (side, random taps), from 1: 4 × 4 with 3 taps up to 7 × 7 with 12.
fn level_row(level: u32) -> (usize, usize) {
    let (size, t, _) = crate::ramp(level, &[(10, 4, 0), (25, 5, 0), (40, 6, 0), (50, 7, 0)]);
    let (lo, hi) = match size {
        4 => (3, 5),
        5 => (5, 7),
        6 => (7, 9),
        _ => (9, 12),
    };
    (size, lo + ((hi - lo) as f64 * t).round() as usize)
}

/// A level's side, lights and fewest taps.
pub fn level(level: u32) -> (usize, Vec<bool>, Vec<usize>) {
    let (n, taps) = level_row(level);
    let (lights, best) = make_board(&mut Rng::for_level("light_toggle", level), n, taps);
    (n, lights, best)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (usize, Vec<bool>, Vec<usize>) {
    let (n, taps) = level_row(like);
    let (lights, best) = make_board(&mut Rng::for_level("light_toggle.daily", day), n, taps);
    (n, lights, best)
}

/// Stars for a board cleared in `taps`: as Tube Sort's (3 at par or better, 2 within half again).
pub fn stars(par: usize, taps: usize) -> u8 {
    crate::tube_sort::stars(par, taps)
}
