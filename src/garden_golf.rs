//! Garden Golf: one long course through gardens, seen from above. Pull back and let go to putt; the ball rolls to the hole
//! (a cup) and the next hole's tee is just beyond it. You start with a stock of strokes; each putt costs one, water costs
//! one more, and a sunk hole gives back its par (a stroke less for every `TIRING` holes into the course) and one
//! more for each stroke saved (a stroke less for every two `TIRING`); the stock never holds more than `MOST`. When the strokes are gone and the ball
//! has stopped, the course is over; the score is the holes sunk.
//!
//! The field is the phone's SCREEN (`W` × `H` units): the camera follows the ball, so a pull is a vector in screen units
//! and the world has no fixed size. Each hole is a grid of `CELL`-unit cells, `COLS` wide, `ROWS` tall (hedges and beds
//! are walls, water drowns, sand is slow, a stone path is quick), made from the seed by `hole`; holes run up the screen
//! (world y falls). Places are in 1/`FP` units, speeds in 1/`FP` units a sub-step (`SUB` of them to a tick), so the
//! same log always ends the same way. Windmills, gates and barrows move on a function of the clock.
//!
//! Beside hedges, water, sand and a stone path the grid has ice (hardly slows), boosters (a strip that pushes a rolling ball its
//! way, up to a speed), slopes (a steady push one way), bumpers (round: they knock the ball away faster than it came) and tunnels
//! (a pair of mouths: in at one, out of the other at the same speed). Boosters and slopes push a rolling ball only: one at rest stays.
//!
//! A LEVEL (`settings.level` 1 to `LEVELS`) is one hole drawn by hand (`levels.rs`), the same everywhere: its strokes are all you
//! get, sinking it ends the run `sunk` and no strokes left with the ball at rest ends it `out`. `stars` are the most strokes used for
//! three and two stars. Level 0 is the endless course.

use crate::arcade::{Arcade, aim, held, isqrt, TICK_MS};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod levels;
pub use levels::hole as level_hole;

pub const W: i64 = 600;
pub const H: i64 = 1_080;
pub const CELL: i64 = 40;
pub const COLS: usize = 15;
pub const ROWS: usize = 26;
/// The grass between two holes (a stone path, no play), and from one hole's top to the next's.
pub const GAP: i64 = 120;
pub const PITCH: i64 = ROWS as i64 * CELL + GAP;
/// Fixed point: places and speeds are this many to the unit; the sub-steps of a tick.
pub const FP: i64 = 4_096;
const SUB: i64 = 4;
/// The ball's and the cup's radius (units), the ball's greatest speed a sub-step (fixed point), and what a cup holds.
pub const BALL: i64 = 18;
pub const CUP: i64 = 22;
const TOP: i64 = 7_168;
const CAPTURE: i64 = 4 * FP / SUB;
/// What slows a rolling ball each tick: a little always (of its speed a sub-step, fixed point), and one part in so many of
/// its speed: quick at first, then a long soft roll to its stop.
type Ground = (i64, i64);
/// Grass, a stone path, a bridge and sand.
const GRASS: Ground = (8, 175);
const PATH: Ground = (4, 350);
const PLANK: Ground = (6, 233);
const SAND: Ground = (120, 30);
const ICE: Ground = (3, 600);
/// A slope's push a tick, a booster's, and the speed along its way a booster brings a ball to (fixed point).
const SLOPE: i64 = 24;
const BOOST: i64 = 120;
const BOOST_TO: i64 = 5_000;
/// A bumper's radius (units), what it gives back of the speed a ball came with (%) and the least it knocks away with.
pub const BUMP: i64 = 17;
const KICK: i64 = 135;
const KICK_MIN: i64 = 2_500;
/// A tunnel's mouth: a ball this near its middle goes in (units); one that came out is free of it from this far.
pub const MOUTH: i64 = 20;
const OUT: i64 = 28;
/// What is left of a hit's speed (%): a wall, a moving thing.
const BOUNCE: i64 = 60;
const KNOCK: i64 = 50;
/// A pull (units): the dead zone, and the one that is a full putt.
const DEAD: i64 = 24;
const FULL: i64 = 240;
/// A putt rolls this many ticks at most.
const MOST_ROLL: i64 = 2_400;
/// After a sunk hole nothing can be putt for this long (ms).
const PAUSE_MS: i64 = 900;
/// A place of the field as one number: `x + y * PLACE`.
const PLACE: i64 = 10_000;
pub const START: i64 = 10;
/// The most strokes a player holds, and how many holes it takes for each stroke less a sunk hole gives back.
pub const MOST: i64 = 12;
const TIRING: i64 = 7;
/// The levels' number.
pub const LEVELS: usize = levels::ALL.len();
/// The cells that are walls.
const WALLS: &[u8] = b"hfr";

const SIN: [i64; 256] = [
    0, 101, 201, 301, 401, 501, 601, 700, 799, 897, 995, 1092, 1189, 1285, 1380, 1474,
    1567, 1660, 1751, 1842, 1931, 2019, 2106, 2191, 2276, 2359, 2440, 2520, 2598, 2675, 2751, 2824,
    2896, 2967, 3035, 3102, 3166, 3229, 3290, 3349, 3406, 3461, 3513, 3564, 3612, 3659, 3703, 3745,
    3784, 3822, 3857, 3889, 3920, 3948, 3973, 3996, 4017, 4036, 4052, 4065, 4076, 4085, 4091, 4095,
    4096, 4095, 4091, 4085, 4076, 4065, 4052, 4036, 4017, 3996, 3973, 3948, 3920, 3889, 3857, 3822,
    3784, 3745, 3703, 3659, 3612, 3564, 3513, 3461, 3406, 3349, 3290, 3229, 3166, 3102, 3035, 2967,
    2896, 2824, 2751, 2675, 2598, 2520, 2440, 2359, 2276, 2191, 2106, 2019, 1931, 1842, 1751, 1660,
    1567, 1474, 1380, 1285, 1189, 1092, 995, 897, 799, 700, 601, 501, 401, 301, 201, 101,
    0, -101, -201, -301, -401, -501, -601, -700, -799, -897, -995, -1092, -1189, -1285, -1380, -1474,
    -1567, -1660, -1751, -1842, -1931, -2019, -2106, -2191, -2276, -2359, -2440, -2520, -2598, -2675, -2751, -2824,
    -2896, -2967, -3035, -3102, -3166, -3229, -3290, -3349, -3406, -3461, -3513, -3564, -3612, -3659, -3703, -3745,
    -3784, -3822, -3857, -3889, -3920, -3948, -3973, -3996, -4017, -4036, -4052, -4065, -4076, -4085, -4091, -4095,
    -4096, -4095, -4091, -4085, -4076, -4065, -4052, -4036, -4017, -3996, -3973, -3948, -3920, -3889, -3857, -3822,
    -3784, -3745, -3703, -3659, -3612, -3564, -3513, -3461, -3406, -3349, -3290, -3229, -3166, -3102, -3035, -2967,
    -2896, -2824, -2751, -2675, -2598, -2520, -2440, -2359, -2276, -2191, -2106, -2019, -1931, -1842, -1751, -1660,
    -1567, -1474, -1380, -1285, -1189, -1092, -995, -897, -799, -700, -601, -501, -401, -301, -201, -101,
];

/// sin of an angle in 1/4096 turns, in 1/4096 (a turn is 4096; the table has 256 steps, eased between).
fn sin(a: i64) -> i64 {
    let (i, f) = ((a >> 4) & 255, a & 15);
    let (s, t) = (SIN[i as usize], SIN[((i + 1) & 255) as usize]);
    s + (t - s) * f / 16
}

fn cos(a: i64) -> i64 {
    sin(a + 1_024)
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    pub strokes: i64,
    /// 0 (the endless course) or a level, 1 to `LEVELS`.
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, strokes: START, level: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub w: i64,
    pub h: i64,
    /// The strokes to start with; a level's are what it allows.
    pub strokes: i64,
    /// The level (the seed is not read), left out for the endless course; and its stars: the most strokes used for three and for two.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Something that moves on the clock. `k` 0: a windmill (two blades about the hub `x`,`y`, `len` long, `r` thick, a turn in
/// `period` ticks); 1: a gate and 2: a barrow (a bar `len` either side of `x`,`y`, `r` thick, sliding `amp` either way
/// along x in `period` ticks). `phase` is where in its turn (of 4096) it is at the clock's 0.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Mover {
    pub k: i64,
    pub x: i64,
    pub y: i64,
    pub len: i64,
    pub r: i64,
    pub amp: i64,
    pub period: i64,
    pub phase: i64,
}

/// One hole. `rows` (top to bottom, `COLS` letters each): `h` hedge, `f` flower bed, `r` bridge rail (walls); `.` grass,
/// `s` sand, `p` stone path, `~` water, `=` bridge planks, `i` ice, `^ v < >` boosters (up, down, left, right), `N S W E` slopes,
/// `o` a bumper, `1` to `6` a tunnel's mouths (the two of a number are a pair). `y0` is the grid's top; the tee and the cup are
/// places (units). A level's `par` is its three-star strokes.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Hole {
    pub n: i64,
    pub par: i64,
    pub garden: i64,
    pub y0: i64,
    pub rows: Vec<String>,
    pub tee: [i64; 2],
    pub cup: [i64; 2],
    pub movers: Vec<Mover>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The hole before (while the camera leaves it), this one and the next: `at` is this one's place.
    pub holes: Vec<Hole>,
    pub at: usize,
    /// The ball and its speed (fixed point), and where its last putt began (what water gives back).
    pub ball: [i64; 2],
    pub vel: [i64; 2],
    pub spot: [i64; 2],
    /// Ticks rolling since the putt.
    pub roll: i64,
    /// Strokes left, used on this hole, putts in all, holes sunk.
    pub strokes: i64,
    pub used: i64,
    pub putts: i64,
    pub holes_sunk: i64,
    /// A finger pulling: where it went down (units) and the pull (units): from the finger to the ball's side, `0` for none.
    pub aiming: bool,
    pub from: [i64; 2],
    pub pull: [i64; 2],
    /// The play's ms of the last hole sunk (-1: none) and where its cup was; of the last splash and where; no putt before `wait`.
    pub sunk_ms: i64,
    pub sunk_at: [i64; 2],
    pub splash_ms: i64,
    pub splash_at: [i64; 2],
    pub putt_ms: i64,
    pub wait: i64,
    /// The tunnel mouth the ball came out of, as its cell + 1 (0: none): it stays out of that one until it has left it.
    #[serde(default)]
    pub warp: i64,
}

pub struct GardenGolf;

/// What sinking hole `n` gives back: its par and a stroke for each saved, both less and less as the course goes on.
pub fn refund(par: i64, used: i64, n: i64) -> i64 {
    (par - n / TIRING).max(0) + (par - used - n / (2 * TIRING)).max(0)
}

/// The grid's top (units) for hole `n`.
fn top(n: i64) -> i64 {
    -(n + 1) * PITCH + GAP
}

fn cell_of(h: &Hole, col: i64, row: i64) -> u8 {
    if col < 0 || row < 0 || col >= COLS as i64 || row >= ROWS as i64 {
        return b'h';
    }
    h.rows[row as usize].as_bytes()[col as usize]
}

/// The cell under a place (fixed point).
pub fn zone(h: &Hole, x: i64, y: i64) -> u8 {
    cell_of(h, (x / FP).div_euclid(CELL), (y / FP - h.y0).div_euclid(CELL))
}

fn solid(h: &Hole, col: i64, row: i64) -> bool {
    WALLS.contains(&cell_of(h, col, row))
}

// ------------------------------------------------------------------------------------------------ the course

type Grid = Vec<Vec<u8>>;

fn fill(g: &mut Grid, c0: i64, r0: i64, c1: i64, r1: i64, ch: u8) {
    for r in r0.max(0)..=r1.min(ROWS as i64 - 1) {
        for c in c0.max(0)..=c1.min(COLS as i64 - 1) {
            g[r as usize][c as usize] = ch;
        }
    }
}

/// A corridor `w` cells wide about column `c`, rows `a..=b`; or about row `c`, columns `a..=b` when `across`.
fn carve(g: &mut Grid, c: i64, a: i64, b: i64, w: i64, across: bool) {
    let (lo, hi) = (a.min(b), a.max(b));
    let first = c - (w - 1) / 2;
    if across {
        fill(g, lo, first, hi, first + w - 1, b'.');
    } else {
        fill(g, first, lo, first + w - 1, hi, b'.');
    }
}

/// Rows `a..=b` of column `c` are free for a part; it takes `need` of them.
type Slot = (i64, i64, i64);

fn take(slots: &mut Vec<Slot>, rng: &mut Rng, need: i64) -> Option<(i64, i64)> {
    let fits: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].2 - slots[i].1 + 1 >= need).collect();
    if fits.is_empty() {
        return None;
    }
    let i = fits[rng.below(fits.len())];
    let (c, a, b) = slots.remove(i);
    let start = a + rng.below((b - a + 2 - need) as usize) as i64;
    // a row of grass is left either side
    if start - 1 >= a + 2 {
        slots.push((c, a, start - 2));
    }
    if b >= start + need + 2 {
        slots.push((c, start + need + 1, b));
    }
    Some((c, start))
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Pond,
    Sand,
    Island,
    Mill,
    Gate,
    Barrow,
    Booster,
    Bumper,
    Tunnel,
    Ice,
    Slope,
}

/// The hole where each part is met for the first time, alone: from the next one on it comes with the others.
const FIRST: [(i64, Part); 10] = [
    (2, Part::Pond),
    (4, Part::Island),
    (6, Part::Mill),
    (8, Part::Booster),
    (10, Part::Gate),
    (12, Part::Bumper),
    (14, Part::Tunnel),
    (16, Part::Ice),
    (18, Part::Slope),
    (20, Part::Barrow),
];

/// Hole `n` of the course made from `seed`: the same everywhere.
pub fn hole(seed: u64, n: i64) -> Hole {
    let mut rng = Rng::new(crate::arcade::part_seed(seed, "garden_golf.hole", n as u64));
    let mut g: Grid = vec![vec![b'h'; COLS]; ROWS];
    let k = n.max(0);
    // the parts of this hole: those the course has met by now, one more of them every few holes, and a new one alone
    let mut pool = vec![Part::Sand];
    pool.extend(FIRST.iter().filter(|(at, _)| *at < k).map(|(_, part)| *part));
    let count = match k {
        0..=1 => 0,
        2..=4 => 1,
        5..=19 => 2,
        _ => 3 + rng.below(2),
    };
    let mut parts: Vec<Part> = (0..count).map(|_| *rng.pick(&pool)).collect();
    if let Some((_, part)) = FIRST.iter().find(|(at, _)| *at == k) {
        parts = vec![*part];
    }
    parts.sort_by_key(|p| *p as u8);
    // one of each part, except sand, which may come in several patches
    parts.dedup_by(|a, b| *a == *b && *a != Part::Sand);
    let wide = parts.contains(&Part::Mill);
    // the corridor: straight, or a dogleg, narrower as the course goes on
    let cw = if k < 3 { 7 } else if k < 6 { 6 } else if k < 14 { 5 } else { 4 };
    let half = cw / 2 + 1;
    let (lo, hi) = if wide { (5, 9) } else { (half, COLS as i64 - 1 - half) };
    let tc = rng.between(lo, hi);
    let dogleg = !wide && k >= 3 && rng.below(100) < 55 + (k.min(30) as usize);
    let (cc, bend) = if dogleg {
        let far = if tc >= 7 { rng.between(lo, tc - 3) } else { rng.between(tc + 3, hi) };
        (far.clamp(lo, hi), rng.between(9, 15))
    } else {
        (tc, 13)
    };
    let (tee_row, cup_row) = (22, 3);
    let mut slots: Vec<Slot> = vec![];
    if dogleg {
        carve(&mut g, tc, bend, 24, cw, false);
        carve(&mut g, bend, tc, cc, cw, true);
        carve(&mut g, cc, 1, bend, cw, false);
        slots.push((tc, bend + cw / 2 + 2, 20));
        slots.push((cc, 6, bend - cw / 2 - 2));
    } else {
        carve(&mut g, tc, 1, 24, cw, false);
        slots.push((tc, 6, 20));
    }
    // the moving parts turn and slide faster as the course goes on
    let fast = (k - 12).clamp(0, 30);
    let mut movers = vec![];
    for part in parts {
        let need = match part {
            Part::Pond => 6,
            Part::Sand => 4,
            Part::Island => 6,
            Part::Mill => 11,
            Part::Gate => 4,
            Part::Barrow => 5,
            Part::Booster => 4,
            Part::Bumper => 3,
            Part::Tunnel => 5,
            Part::Ice | Part::Slope => 5,
        };
        let Some((c, a)) = take(&mut slots, &mut rng, need) else { continue };
        let (l, r) = (c - (cw - 1) / 2, c - (cw - 1) / 2 + cw - 1);
        let mid = c * CELL + CELL / 2;
        let y = |row: i64| top(n) + row * CELL + CELL / 2;
        match part {
            Part::Pond => {
                // a lake wider than the way in, with a bridge somewhere along it
                let (ll, rr) = ((c - 3).max(1), (c + 3).min(COLS as i64 - 2));
                fill(&mut g, ll, a + 1, rr, a + 4, b'~');
                let p = rng.between(l.max(ll + 1), (r - 1).min(rr - 2));
                fill(&mut g, p, a + 1, p + 1, a + 4, b'=');
                fill(&mut g, p - 1, a + 1, p - 1, a + 4, b'r');
                fill(&mut g, p + 2, a + 1, p + 2, a + 4, b'r');
                // the bridge's ends are planks too
                fill(&mut g, p, a, p + 1, a, b'=');
                fill(&mut g, p, a + 5, p + 1, a + 5, b'=');
            }
            Part::Sand => {
                let side = rng.below(3);
                let (s0, s1) = match side {
                    0 => (l, r),
                    1 => (l, c),
                    _ => (c, r),
                };
                fill(&mut g, s0, a + 1, s1, a + 2, b's');
            }
            Part::Island => {
                carve(&mut g, c, a, a + 5, 8, false);
                let ch = if rng.below(2) == 0 { b'h' } else { b'f' };
                fill(&mut g, c - 1, a + 1, c, a + 4, ch);
            }
            Part::Mill => {
                carve(&mut g, c, a, a + 10, 9, false);
                movers.push(Mover { k: 0, x: mid, y: y(a + 5), len: 150, r: 9, amp: 0, period: rng.between(700 - 6 * fast, 1_000 - 8 * fast), phase: rng.between(0, 4_095) });
            }
            Part::Gate => {
                fill(&mut g, l, a + 1, r, a + 1, b'h');
                fill(&mut g, c - 1, a + 1, c + 1, a + 1, b'.');
                movers.push(Mover { k: 1, x: mid, y: y(a + 1), len: 70, r: 8, amp: 150, period: rng.between(300 - 3 * fast, 420 - 4 * fast), phase: rng.between(0, 4_095) });
            }
            Part::Barrow => {
                let reach = (r - l + 1) * CELL / 2 - 60;
                movers.push(Mover { k: 2, x: (l + r + 1) * CELL / 2, y: y(a + 2), len: 22, r: 24, amp: reach, period: rng.between(360 - 4 * fast, 520 - 5 * fast), phase: rng.between(0, 4_095) });
            }
            Part::Booster => {
                // a strip across the way that pushes up, or sideways
                let ch = *rng.pick(&[b'^', b'<', b'>']);
                fill(&mut g, l, a + 1, r, a + 2, ch);
            }
            Part::Bumper => {
                // a row of them, one cell apart, from one wall: the other side is open
                let from_left = rng.below(2) == 0;
                let mut x = if from_left { l + 1 } else { r - 1 };
                while x >= l && x <= r {
                    g[(a + 1) as usize][x as usize] = b'o';
                    x += if from_left { 2 } else { -2 };
                }
            }
            Part::Tunnel => {
                // a hedge right across, and the way under it
                fill(&mut g, l, a + 2, r, a + 2, b'h');
                g[(a + 3) as usize][c as usize] = b'1';
                g[(a + 1) as usize][c as usize] = b'1';
            }
            Part::Ice => fill(&mut g, l, a + 1, r, a + 3, b'i'),
            Part::Slope => {
                let ch = *rng.pick(&[b'W', b'E']);
                fill(&mut g, l, a + 1, r, a + 3, ch);
            }
        }
    }
    // flower beds in the hedge: the same wall, a different look
    for r in 1..ROWS - 1 {
        for c in 1..COLS - 1 {
            let near = [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|&(dc, dr)| !WALLS.contains(&g[(r as i64 + dr) as usize][(c as i64 + dc) as usize]));
            if g[r][c] == b'h' && near && rng.below(100) < 14 {
                g[r][c] = b'f';
            }
        }
    }
    // a stone path under the tee
    let cup = [cc * CELL + CELL / 2, top(n) + cup_row * CELL + CELL / 2];
    let tee = [tc * CELL + CELL / 2, top(n) + tee_row * CELL + CELL / 2];
    fill(&mut g, tc - 1, 23, tc + 1, 24, b'p');
    let rows: Vec<String> = g.iter().map(|r| String::from_utf8(r.clone()).expect("ascii")).collect();
    // par: what a good player needs, with one to spare: two putts, one more for a bend and one for something that moves
    let par = 2 + i64::from(dogleg) + i64::from(!movers.is_empty());
    Hole { n, par, garden: (n / 5) % 4, y0: top(n), rows, tee, cup, movers }
}

// ------------------------------------------------------------------------------------------------ moving parts

/// A bar of a mover (fixed point): its two ends and its thickness.
#[derive(Clone, Copy, Default)]
struct Bar {
    a: [i64; 2],
    b: [i64; 2],
    r: i64,
}

/// A mover's bars at a clock of `q` sub-steps.
fn bars(m: &Mover, q: i64) -> ([Bar; 2], usize) {
    let angle = m.phase + q * 4_096 / (m.period * SUB);
    let (x, y, r) = (m.x * FP, m.y * FP, m.r * FP);
    if m.k == 0 {
        let blade = |a: i64| Bar { a: [x, y], b: [x + m.len * cos(a), y + m.len * sin(a)], r };
        ([blade(angle), blade(angle + 2_048)], 2)
    } else {
        let off = m.amp * sin(angle);
        ([Bar { a: [x - m.len * FP + off, y], b: [x + m.len * FP + off, y], r }, Bar::default()], 1)
    }
}

/// Where a mover's bar `i` is at `q`, as a share (of 1 << 16) along it.
fn along(b: &Bar, s: i64) -> [i64; 2] {
    [b.a[0] + ((b.b[0] - b.a[0]) as i128 * s as i128 >> 16) as i64, b.a[1] + ((b.b[1] - b.a[1]) as i128 * s as i128 >> 16) as i64]
}

// ------------------------------------------------------------------------------------------------ physics

fn ground(ch: u8) -> Ground {
    match ch {
        b's' => SAND,
        b'i' => ICE,
        b'p' => PATH,
        b'=' => PLANK,
        _ => GRASS,
    }
}

/// What a cell's letter pushes a rolling ball: its way, and whether it is a booster (up to a speed) or a slope (a steady push).
fn way(ch: u8) -> Option<(bool, [i64; 2])> {
    Some(match ch {
        b'^' => (true, [0, -1]),
        b'v' => (true, [0, 1]),
        b'<' => (true, [-1, 0]),
        b'>' => (true, [1, 0]),
        b'N' => (false, [0, -1]),
        b'S' => (false, [0, 1]),
        b'W' => (false, [-1, 0]),
        b'E' => (false, [1, 0]),
        _ => return None,
    })
}

/// A hit on a surface moving at `u` with the ball's relative speed taken along the normal (`dx`, `dy`, `len`): bounces it.
fn bounce(v: &mut [i64; 2], u: [i64; 2], n: [i64; 2], len: i64, keep: i64) {
    let rel = [v[0] - u[0], v[1] - u[1]];
    let along = (rel[0] as i128 * n[0] as i128 + rel[1] as i128 * n[1] as i128) / len as i128;
    if along < 0 {
        let k = (100 + keep) as i128;
        v[0] -= (k * along * n[0] as i128 / (100 * len as i128)) as i64;
        v[1] -= (k * along * n[1] as i128 / (100 * len as i128)) as i64;
    }
}

/// The ball pushed out of the walls about it.
fn off_walls(h: &Hole, ball: &mut [i64; 2], v: &mut [i64; 2]) {
    let (col, row) = ((ball[0] / FP).div_euclid(CELL), (ball[1] / FP - h.y0).div_euclid(CELL));
    let r = BALL * FP;
    for dr in -1..=1 {
        for dc in -1..=1 {
            let (c, rw) = (col + dc, row + dr);
            if !solid(h, c, rw) {
                continue;
            }
            let (x0, y0) = (c * CELL * FP, (h.y0 + rw * CELL) * FP);
            let (x1, y1) = (x0 + CELL * FP, y0 + CELL * FP);
            let (px, py) = (ball[0].clamp(x0, x1), ball[1].clamp(y0, y1));
            let (mut dx, mut dy) = (ball[0] - px, ball[1] - py);
            // a corner that another wall hides is that wall's face
            if dx != 0 && dy != 0 && (solid(h, c + dx.signum(), rw) || solid(h, c, rw + dy.signum())) {
                continue;
            }
            if dx == 0 && dy == 0 {
                // inside the wall (it never should be): out by the nearest face
                let out = [(ball[0] - x0, [-1, 0]), (x1 - ball[0], [1, 0]), (ball[1] - y0, [0, -1]), (y1 - ball[1], [0, 1])];
                let (d, n) = out.iter().min_by_key(|o| o.0).copied().expect("four faces");
                (dx, dy) = (n[0] * (d + 1), n[1] * (d + 1));
            }
            let d2 = dx * dx + dy * dy;
            if d2 >= r * r {
                continue;
            }
            let d = isqrt(d2).max(1);
            ball[0] += dx * (r - d) / d;
            ball[1] += dy * (r - d) / d;
            bounce(v, [0, 0], [dx, dy], d, BOUNCE);
        }
    }
}

/// The ball pushed off the moving parts.
fn off_movers(h: &Hole, q: i64, ball: &mut [i64; 2], v: &mut [i64; 2]) {
    for m in &h.movers {
        let (now, count) = bars(m, q);
        let (before, _) = bars(m, q - 1);
        for i in 0..count {
            let (b, o) = (now[i], before[i]);
            let ab = [b.b[0] - b.a[0], b.b[1] - b.a[1]];
            let len2 = (ab[0] as i128 * ab[0] as i128 + ab[1] as i128 * ab[1] as i128).max(1);
            let dot = (ball[0] - b.a[0]) as i128 * ab[0] as i128 + (ball[1] - b.a[1]) as i128 * ab[1] as i128;
            let s = (dot * 65_536 / len2).clamp(0, 65_536) as i64;
            let at = along(&b, s);
            let (dx, dy) = (ball[0] - at[0], ball[1] - at[1]);
            let reach = BALL * FP + b.r;
            let d2 = dx * dx + dy * dy;
            if d2 >= reach * reach {
                continue;
            }
            let d = isqrt(d2).max(1);
            ball[0] += dx * (reach - d) / d;
            ball[1] += dy * (reach - d) / d;
            let was = along(&o, s);
            bounce(v, [at[0] - was[0], at[1] - was[1]], [dx, dy], d, KNOCK);
        }
    }
}

/// The ball knocked off the bumpers about it: away faster than it came.
fn off_bumpers(h: &Hole, ball: &mut [i64; 2], v: &mut [i64; 2]) {
    let (col, row) = ((ball[0] / FP).div_euclid(CELL), (ball[1] / FP - h.y0).div_euclid(CELL));
    let reach = (BALL + BUMP) * FP;
    for dr in -1..=1 {
        for dc in -1..=1 {
            let (c, rw) = (col + dc, row + dr);
            if cell_of(h, c, rw) != b'o' {
                continue;
            }
            let (dx, dy) = (ball[0] - (c * CELL + CELL / 2) * FP, ball[1] - (h.y0 + rw * CELL + CELL / 2) * FP);
            let d2 = dx * dx + dy * dy;
            if d2 >= reach * reach {
                continue;
            }
            let d = isqrt(d2).max(1);
            ball[0] += dx * (reach - d) / d;
            ball[1] += dy * (reach - d) / d;
            let along = (v[0] * dx + v[1] * dy) / d;
            if along < 0 {
                // the speed along the way out goes from `along` (in) to the kick (out)
                let out = (-along * KICK / 100).clamp(KICK_MIN, TOP);
                v[0] += (out - along) * dx / d;
                v[1] += (out - along) * dy / d;
            }
        }
    }
}

/// A tunnel: a ball at the middle of a mouth comes out of the other one with the speed it had, and stays out of that mouth until it has left it.
fn tunnel(h: &Hole, ball: &mut [i64; 2], warp: &mut i64) {
    let middle = |i: i64| [(i % COLS as i64 * CELL + CELL / 2) * FP, (h.y0 + i / COLS as i64 * CELL + CELL / 2) * FP];
    let near = |ball: &[i64; 2], i: i64, r: i64| {
        let at = middle(i);
        (ball[0] - at[0]).pow(2) + (ball[1] - at[1]).pow(2) < (r * FP).pow(2)
    };
    if *warp > 0 && !near(ball, *warp - 1, OUT) {
        *warp = 0;
    }
    let (col, row) = ((ball[0] / FP).div_euclid(CELL), (ball[1] / FP - h.y0).div_euclid(CELL));
    let ch = cell_of(h, col, row);
    let here = row * COLS as i64 + col;
    if *warp != 0 || !(b'1'..=b'6').contains(&ch) || !near(ball, here, MOUTH) {
        return;
    }
    let mate = h.rows.iter().enumerate().find_map(|(r, line)| {
        line.bytes().enumerate().find(|&(c, b)| b == ch && (r * COLS + c) as i64 != here).map(|(c, _)| (r * COLS + c) as i64)
    });
    if let Some(to) = mate {
        *ball = middle(to);
        *warp = to + 1;
    }
}

/// What a sub-step of the ball ended in.
#[derive(PartialEq)]
enum Went {
    On,
    Sunk,
    Drowned,
}

fn substep(h: &Hole, q: i64, g: &mut State_) -> Went {
    let State_ { ball, vel: v, warp } = g;
    ball[0] += v[0];
    ball[1] += v[1];
    let mut speed = isqrt(v[0] * v[0] + v[1] * v[1]);
    if speed > 0 && q % SUB == 0 {
        let ch = zone(h, ball[0], ball[1]);
        if let Some((boost, d)) = way(ch) {
            let push = if boost { BOOST.min(BOOST_TO - (v[0] * d[0] + v[1] * d[1])) } else { SLOPE };
            if push > 0 {
                v[0] += d[0] * push;
                v[1] += d[1] * push;
                speed = isqrt(v[0] * v[0] + v[1] * v[1]);
            }
        }
        let (least, share) = ground(ch);
        let slow = least + speed / share;
        // toward zero: it always stops
        *v = if speed <= slow { [0, 0] } else { [v[0] * (speed - slow) / speed, v[1] * (speed - slow) / speed] };
    }
    for _ in 0..2 {
        off_walls(h, ball, v);
        off_movers(h, q, ball, v);
        off_bumpers(h, ball, v);
    }
    off_walls(h, ball, v);
    tunnel(h, ball, warp);
    if zone(h, ball[0], ball[1]) == b'~' {
        return Went::Drowned;
    }
    let (dx, dy) = (ball[0] - h.cup[0] * FP, ball[1] - h.cup[1] * FP);
    let fast = isqrt(v[0] * v[0] + v[1] * v[1]) >= CAPTURE;
    if !fast && isqrt(dx * dx + dy * dy) < CUP * FP {
        return Went::Sunk;
    }
    Went::On
}

/// The state's own part that a sub-step changes.
struct State_ {
    ball: [i64; 2],
    vel: [i64; 2],
    warp: i64,
}

impl State {
    pub fn hole(&self) -> &Hole {
        &self.holes[self.at]
    }

    pub fn resting(&self) -> bool {
        self.vel == [0, 0]
    }

    /// The ball's place in units.
    pub fn at_units(&self) -> [i64; 2] {
        [self.ball[0] / FP, self.ball[1] / FP]
    }

    fn arrive(&mut self, p: &Puzzle, ms: i64) {
        let cup = self.hole().cup;
        self.holes_sunk += 1;
        self.sunk_ms = ms;
        self.sunk_at = cup;
        if p.level > 0 {
            // a level is the one hole: the ball stays in its cup
            (self.ball, self.vel) = ([cup[0] * FP, cup[1] * FP], [0, 0]);
            return;
        }
        let par = self.hole().par;
        self.strokes = (self.strokes + refund(par, self.used, self.hole().n)).min(MOST);
        let n = self.hole().n;
        self.holes.push(hole(p.seed, n + 2));
        if self.holes.len() > 3 {
            self.holes.remove(0);
        } else {
            self.at += 1;
        }
        self.place_at_tee();
        self.wait = ms + PAUSE_MS;
    }

    fn place_at_tee(&mut self) {
        let tee = self.hole().tee;
        self.ball = [tee[0] * FP, tee[1] * FP];
        self.spot = self.ball;
        self.vel = [0, 0];
        self.used = 0;
        self.roll = 0;
    }
}

impl Arcade for GardenGolf {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 100_000);
        let n = held(s.level, 0, LEVELS as i64);
        match levels::ALL.get((n as usize).wrapping_sub(1)) {
            Some(level) => Puzzle { seed, play_s, w: W, h: H, strokes: level.strokes, level: n, stars: Some(level.stars) },
            None => Puzzle { seed, play_s, w: W, h: H, strokes: held(s.strokes, 1, 40), level: 0, stars: None },
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        match levels::hole(p.level) {
            Some(hole) => begin(p, vec![hole]),
            None => at_hole(p, 0),
        }
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        let q0 = ms / TICK_MS * SUB;
        let moves = !g.resting() || !g.hole().movers.is_empty();
        if moves {
            if !g.resting() {
                g.roll += 1;
            }
            for i in 1..=SUB {
                let mut s = State_ { ball: g.ball, vel: g.vel, warp: g.warp };
                let went = substep(&g.holes[g.at], q0 + i, &mut s);
                (g.ball, g.vel, g.warp) = (s.ball, s.vel, s.warp);
                match went {
                    Went::Sunk => {
                        g.arrive(p, ms);
                        break;
                    }
                    Went::Drowned => {
                        g.splash_ms = ms;
                        g.splash_at = [g.ball[0] / FP, g.ball[1] / FP];
                        g.ball = g.spot;
                        g.vel = [0, 0];
                        g.strokes = (g.strokes - 1).max(0);
                        g.used += 1;
                        break;
                    }
                    Went::On => {}
                }
            }
            if g.roll > MOST_ROLL {
                g.vel = [0, 0];
            }
        }
        if p.level > 0 && g.holes_sunk > 0 {
            return Some("sunk");
        }
        (g.resting() && g.strokes <= 0).then_some("out")
    }

    /// A finger down and moving (`-(x + y * PLACE) - 1`): the pull; up (`x + y * PLACE`): the putt. A place off the field
    /// puts the pull away (a finger the phone took).
    fn input(_p: &Puzzle, g: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        let place = if value < 0 { !value } else { value };
        let (x, y) = (place % PLACE, place / PLACE);
        if x >= W || y >= H {
            (g.aiming, g.pull) = (false, [0, 0]);
            return None;
        }
        if value < 0 && !g.aiming {
            (g.aiming, g.from) = (true, [x, y]);
        }
        if !g.aiming {
            return None;
        }
        // the pull: from the finger to where it began, the way the ball goes
        let (dx, dy) = (g.from[0] - x, g.from[1] - y);
        let len = isqrt(dx * dx + dy * dy);
        g.pull = if len <= FULL { [dx, dy] } else { [dx * FULL / len, dy * FULL / len] };
        if value < 0 {
            return None;
        }
        let pull = g.pull;
        (g.aiming, g.pull) = (false, [0, 0]);
        let power = len.min(FULL);
        if power < DEAD || !g.resting() || ms < g.wait || g.strokes <= 0 {
            return None;
        }
        let (vx, vy) = aim(pull[0], pull[1], TOP * power / FULL);
        g.vel = [vx, vy];
        g.strokes -= 1;
        g.used += 1;
        g.putts += 1;
        g.spot = g.ball;
        g.roll = 0;
        g.putt_ms = ms;
        None
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"holes": g.holes_sunk, "putts": g.putts, "strokes": g.strokes});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        let good = |h: &Hole| h.rows.len() == ROWS && h.rows.iter().all(|r| r.len() == COLS && r.is_ascii()) && h.movers.len() < 6;
        let warp = g.warp >= 0 && g.warp <= (ROWS * COLS) as i64;
        g.at < g.holes.len() && g.holes.len() <= 4 && g.holes.iter().all(good) && g.strokes <= 100_000 && p.strokes > 0 && (0..=LEVELS as i64).contains(&p.level) && warp
    }
}

/// A play begun at hole `n` with the start's strokes (for the tests: the course up to there isn't played).
pub fn at_hole(p: &Puzzle, n: i64) -> State {
    begin(p, vec![hole(p.seed, n), hole(p.seed, n + 1)])
}

/// A play on `holes`, the ball on the first one's tee.
fn begin(p: &Puzzle, holes: Vec<Hole>) -> State {
    let mut g = State {
        holes,
        at: 0,
        ball: [0, 0],
        vel: [0, 0],
        spot: [0, 0],
        roll: 0,
        strokes: p.strokes,
        used: 0,
        putts: 0,
        holes_sunk: 0,
        aiming: false,
        from: [0, 0],
        pull: [0, 0],
        sunk_ms: -1,
        sunk_at: [0, 0],
        splash_ms: -1,
        splash_at: [0, 0],
        putt_ms: -1,
        wait: 0,
        warp: 0,
    };
    g.place_at_tee();
    g
}
