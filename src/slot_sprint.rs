//! Slot Sprint: a slot car on a track, a loop of straights and bends laid from the seed. Hold to
//! accelerate, let go to brake: the car answers at once (the top speed comes in a second, a full stop
//! in half of one). Too fast in a bend flies the car off the track: it is put back at the start of that
//! bend a second later, standing still, which costs the time. The play is the laps (2 by default)
//! driven as fast as can be: finishing them ends the game and the score is the time left, and each bend
//! taken near its speed limit without a crash (a clean bend) scores too; the laps not done by the end
//! are scored by the distance. The loop is the outline of a shape of seven cells of a grid (so it
//! closes and never crosses itself) with every corner a quarter circle of its own radius: the tighter
//! the bend, the slower it must be taken. Places are in units, the distance in thousandths of a unit, a
//! speed in units a second. The input is 1 (the finger down: throttle) or 0 (up: brake).

use crate::arcade::{Arcade, TICK_MS, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The grid the loop is cut from: cells across and down, a cell's side, and the room round it (units).
const COLS: usize = 3;
const ROWS: usize = 4;
const CELL: i64 = 300;
const MARGIN: i64 = 50;
/// The field the screen fits whole.
pub const W: i64 = COLS as i64 * CELL + 2 * MARGIN;
pub const H: i64 = ROWS as i64 * CELL + 2 * MARGIN;
/// The loop is the outline of this many cells, with this many corners at most; shapes are tried this often.
const CELLS: usize = 7;
const MOST_CORNERS: usize = 12;
const TRIES: usize = 200;
/// A bend's radius is this at least, this at most, and at most half of the shorter side beside it.
pub const R_MIN: i64 = 60;
pub const R_MAX: i64 = 200;
/// A bend is a quarter circle: its length is `r × ARC / 1,000` (π ÷ 2).
const ARC: i64 = 1_571;
/// What the car gains a tick on the throttle and loses off it, in units a second (600 and 1,200 a
/// second squared): from a standstill the top speed (600) comes in a second, from it a full stop in
/// half of one.
pub const ACCEL: i64 = 3;
pub const BRAKE: i64 = 6;
/// The least grip: a bend's limit is `√(grip × r)`.
const GRIP_MIN: i64 = 1_300;
/// A crashed car is put back after this many ticks (1 s).
const OUT_TICKS: i64 = 200;
/// A bend is taken clean when the car's fastest speed in it, and no crash, is above this many % of
/// what the bend allows (its limit, or the car's top speed if that is lower).
pub const CLEAN_PCT: i64 = 85;
/// A metre is this many units.
pub const METRE: i64 = 50;
/// The computer goes back on the throttle only if it could hold it this many ticks.
const RESUME: i64 = 10;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The laps to drive.
    pub laps: i64,
    /// The car's fastest speed (units a second).
    pub top: i64,
    /// The tyres' grip (units a second squared): a bend's speed limit is `√(grip × radius)`.
    pub grip: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            laps: 2,
            top: 600,
            grip: 1_800,
        }
    }
}

/// A straight or a bend of the track, from the start line on.
#[derive(Serialize, Deserialize, Clone)]
pub struct Part {
    /// Where it begins in a lap, and how long it is (units).
    pub at: i64,
    pub len: i64,
    /// 0 a straight, -1 a bend to the left, 1 a bend to the right (a quarter of a circle).
    pub turn: i64,
    /// A bend's radius and the fastest the car may go in it (units, units a second); 0 on a straight.
    pub r: i64,
    pub limit: i64,
    /// How far before a bend (units) the throttle must come off for a car at its top speed to reach
    /// the bend at its limit, braking all the way; 0 on a straight, and where the limit is no less
    /// than the top speed.
    pub brake: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    pub laps: i64,
    pub top: i64,
    /// A lap's length (units).
    pub length: i64,
    /// Where the start line is on the field (units) and the way the car sets off there: 0 right,
    /// 1 down, 2 left, 3 up (the screen's, y down).
    pub x: i64,
    pub y: i64,
    pub dir: i64,
    /// The track from the start line: the parts follow each other and end at the line again.
    pub parts: Vec<Part>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// How far the car has driven since the start line, laps on laps (thousandths of a unit).
    pub dist: i64,
    /// Its speed (units a second).
    pub v: i64,
    /// The input: 1 the throttle (finger down), 0 the brake.
    pub gas: i64,
    /// Ticks left before a crashed car is put back (0: on the track).
    pub out: i64,
    pub crashes: i64,
    /// The bends taken clean.
    pub clean: i64,
    /// The bend the car is in (its place among the track's parts, from 1; 0 on a straight) and the
    /// fastest it has gone there (-1 once it has crashed there: that bend can't be clean).
    pub bend: i64,
    pub peak: i64,
    /// The play's ms the laps were done at; none while they are not.
    pub done_ms: Option<i64>,
}

pub struct SlotSprint;

/// A lap's length (thousandths of a unit).
fn lap(p: &Puzzle) -> i64 {
    (p.length * 1_000).max(1)
}

/// The finish line's distance.
fn total(p: &Puzzle) -> i64 {
    p.laps * lap(p)
}

/// The bend the car is in at `dist`, if any.
fn bend_at(p: &Puzzle, dist: i64) -> Option<&Part> {
    let at = dist % lap(p) / 1_000;
    p.parts
        .iter()
        .find(|b| b.turn != 0 && b.at <= at && at < b.at + b.len)
}

/// The bend the car is in at `dist`: its place among the parts, from 1; 0 on a straight.
fn bend_index(p: &Puzzle, dist: i64) -> i64 {
    let at = dist % lap(p) / 1_000;
    p.parts
        .iter()
        .position(|b| b.turn != 0 && b.at <= at && at < b.at + b.len)
        .map_or(0, |i| i as i64 + 1)
}

/// Whether the bend `bend` (a place from 1, or 0) was taken clean: the car's fastest speed there was
/// above `CLEAN_PCT` of what it allowed (never after a crash there, `peak` -1).
fn is_clean(p: &Puzzle, bend: i64, peak: i64) -> bool {
    bend > 0
        && p.parts
            .get(bend as usize - 1)
            .is_some_and(|b| peak * 100 > CLEAN_PCT * b.limit.min(p.top))
}

/// Whether a car at `dist` going `v` is too fast for the bend it is in.
fn off(p: &Puzzle, dist: i64, v: i64) -> bool {
    bend_at(p, dist).is_some_and(|b| v > b.limit)
}

/// The speed a tick on: the throttle gains, the brake loses.
fn step(p: &Puzzle, v: i64, gas: bool) -> i64 {
    if gas {
        (v + ACCEL).min(p.top)
    } else {
        (v - BRAKE).max(0)
    }
}

/// Where a crash is made good: the start of the bend `dist` is in, in the same lap.
fn bend_start(p: &Puzzle, dist: i64) -> i64 {
    let at = bend_at(p, dist).map_or(0, |b| b.at);
    dist - dist % lap(p) + at * 1_000
}

// ---------------------------------------------------------------- the track

type Cells = [[bool; COLS]; ROWS];

/// Whether the cell at row `r`, column `c` is in the shape (none outside the grid is).
fn filled(cells: &Cells, r: i64, c: i64) -> bool {
    (0..ROWS as i64).contains(&r) && (0..COLS as i64).contains(&c) && cells[r as usize][c as usize]
}

/// `CELLS` cells grown from one, each next to one before.
fn grow(rng: &mut Rng) -> Cells {
    let mut cells = [[false; COLS]; ROWS];
    cells[rng.below(ROWS)][rng.below(COLS)] = true;
    for _ in 1..CELLS {
        let mut beside = Vec::new();
        for r in 0..ROWS as i64 {
            for c in 0..COLS as i64 {
                let next_to = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .any(|&(dr, dc)| filled(&cells, r + dr, c + dc));
                if !filled(&cells, r, c) && next_to {
                    beside.push((r as usize, c as usize));
                }
            }
        }
        let &(r, c) = rng.pick(&beside);
        cells[r][c] = true;
    }
    cells
}

/// Whether two cells of the shape meet only at a corner (the outline would touch itself there).
fn pinched(cells: &Cells) -> bool {
    (1..ROWS as i64).any(|r| {
        (1..COLS as i64).any(|c| {
            let (a, b) = (filled(cells, r - 1, c - 1), filled(cells, r - 1, c));
            let (d, e) = (filled(cells, r, c - 1), filled(cells, r, c));
            a == e && b == d && a != b
        })
    })
}

/// The shape's outline, clockwise on the screen: its corners, as points of the grid (column, row).
fn corners(cells: &Cells) -> Option<Vec<(i64, i64)>> {
    // the way on from each point of the grid: the shape's edges, the shape on their right
    let mut next: [[Option<(usize, usize)>; COLS + 1]; ROWS + 1] = [[None; COLS + 1]; ROWS + 1];
    for r in 0..ROWS {
        for c in 0..COLS {
            if !cells[r][c] {
                continue;
            }
            let (ri, ci) = (r as i64, c as i64);
            if !filled(cells, ri - 1, ci) {
                next[r][c] = Some((c + 1, r));
            }
            if !filled(cells, ri, ci + 1) {
                next[r][c + 1] = Some((c + 1, r + 1));
            }
            if !filled(cells, ri + 1, ci) {
                next[r + 1][c + 1] = Some((c, r + 1));
            }
            if !filled(cells, ri, ci - 1) {
                next[r + 1][c] = Some((c, r));
            }
        }
    }
    // from the first cell's top left corner, round
    let first = (0..ROWS)
        .flat_map(|r| (0..COLS).map(move |c| (r, c)))
        .find(|&(r, c)| cells[r][c])?;
    let start = (first.1, first.0);
    let mut path = vec![start];
    let mut at = next[start.1][start.0]?;
    while at != start {
        if path.len() > (COLS + 1) * (ROWS + 1) {
            return None;
        }
        path.push(at);
        at = next[at.1][at.0]?;
    }
    // the corners are where the way turns
    let n = path.len();
    let point = |i: usize| (path[i % n].0 as i64, path[i % n].1 as i64);
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b, c) = (point(i + n - 1), point(i), point(i + 1));
        if (b.0 - a.0, b.1 - a.1) != (c.0 - b.0, c.1 - b.1) {
            out.push(b);
        }
    }
    Some(out)
}

/// The distance (units) the brake takes to bring a car from `top` down to `to` or less.
fn braking(top: i64, to: i64) -> i64 {
    let (mut v, mut dist) = (top, 0);
    while v > to {
        v = (v - BRAKE).max(0);
        dist += v * TICK_MS;
    }
    dist / 1_000
}

/// The track round the outline `corners` (clockwise): its parts from the start line, which is at the
/// end of the bend before the longest side, and where that is (units) with the way the car sets off.
fn lay(rng: &mut Rng, corners: &[(i64, i64)], grip: i64, top: i64) -> (Vec<Part>, (i64, i64, i64)) {
    let m = corners.len();
    // the side from corner `i` to the next (units)
    let side = |i: usize| {
        let (a, b) = (corners[i], corners[(i + 1) % m]);
        ((b.0 - a.0).abs() + (b.1 - a.1).abs()) * CELL
    };
    // a corner turns right (1) or left (-1) on the screen
    let turn = |i: usize| {
        let (a, b, c) = (corners[(i + m - 1) % m], corners[i], corners[(i + 1) % m]);
        let cross = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if cross > 0 { 1 } else { -1 }
    };
    // each corner's radius: half of the shorter side beside it at most, so two bends never overlap
    let radii: Vec<i64> = (0..m)
        .map(|i| {
            let room = (side((i + m - 1) % m).min(side(i)) / 2).min(R_MAX);
            rng.between(R_MIN, room)
        })
        .collect();
    let longest = (0..m).fold(0, |best, i| if side(i) > side(best) { i } else { best });
    let mut parts = Vec::new();
    let mut at = 0;
    for k in 0..m {
        // the straight along the side from corner `i`, then the bend at corner `j`
        let (i, j) = ((longest + k) % m, (longest + k + 1) % m);
        let len = side(i) - radii[i] - radii[j];
        if len > 0 {
            parts.push(Part {
                at,
                len,
                turn: 0,
                r: 0,
                limit: 0,
                brake: 0,
            });
            at += len;
        }
        let arc = radii[j] * ARC / 1_000;
        let limit = isqrt(grip * radii[j]);
        parts.push(Part {
            at,
            len: arc,
            turn: turn(j),
            r: radii[j],
            limit,
            brake: braking(top, limit),
        });
        at += arc;
    }
    // the line is where the first straight begins: on the longest side, after the bend at its start
    let (a, b) = (corners[longest], corners[(longest + 1) % m]);
    let (dx, dy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let dir = match (dx, dy) {
        (1, 0) => 0,
        (0, 1) => 1,
        (-1, 0) => 2,
        _ => 3,
    };
    let (x, y) = (
        MARGIN + a.0 * CELL + dx * radii[longest],
        MARGIN + a.1 * CELL + dy * radii[longest],
    );
    (parts, (x, y, dir))
}

impl SlotSprint {
    /// Whether the car, the throttle held `ticks` more ticks and then let go, is never too fast in a
    /// bend (or is over the line by then).
    fn holds(p: &Puzzle, mut dist: i64, mut v: i64, ticks: i64) -> bool {
        for _ in 0..ticks {
            v = step(p, v, true);
            dist += v * TICK_MS;
            if dist >= total(p) {
                return true;
            }
            if off(p, dist, v) {
                return false;
            }
        }
        while v > 0 {
            v = step(p, v, false);
            dist += v * TICK_MS;
            if dist >= total(p) {
                return true;
            }
            if off(p, dist, v) {
                return false;
            }
        }
        true
    }
}

impl Arcade for SlotSprint {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let mut rng = Rng::new(part_seed(seed, "slot_sprint.track", 0));
        let mut found = None;
        for _ in 0..TRIES {
            let cells = grow(&mut rng);
            if pinched(&cells) {
                continue;
            }
            if let Some(c) = corners(&cells).filter(|c| c.len() <= MOST_CORNERS) {
                found = Some(c);
                break;
            }
        }
        // a plain rectangle if no shape came
        let outline = found.unwrap_or_else(|| vec![(0, 0), (2, 0), (2, 3), (0, 3)]);
        let top = held(s.top, 200, 1_200);
        let (parts, (x, y, dir)) = lay(&mut rng, &outline, held(s.grip, GRIP_MIN, 10_000), top);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            laps: held(s.laps, 1, 5),
            top,
            length: parts.last().map_or(0, |last| last.at + last.len),
            x,
            y,
            dir,
            parts,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            dist: 0,
            v: 0,
            gas: 0,
            out: 0,
            crashes: 0,
            clean: 0,
            bend: 0,
            peak: 0,
            done_ms: None,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        if s.out > 0 {
            s.out -= 1;
            if s.out == 0 {
                s.dist = bend_start(p, s.dist);
            }
            return None;
        }
        s.v = step(p, s.v, s.gas == 1);
        s.dist += s.v * TICK_MS;
        let done = s.dist >= total(p);
        if done {
            s.dist = total(p);
        }
        // leaving a bend settles it: clean or not
        let now = if done { 0 } else { bend_index(p, s.dist) };
        if now != s.bend {
            if is_clean(p, s.bend, s.peak) {
                s.clean += 1;
            }
            s.bend = now;
            s.peak = 0;
        }
        if done {
            s.done_ms = Some(ms);
            return Some("done");
        }
        if now > 0 && s.peak >= 0 {
            s.peak = s.peak.max(s.v);
        }
        if off(p, s.dist, s.v) {
            s.crashes += 1;
            s.v = 0;
            s.out = OUT_TICKS;
            s.peak = -1;
        }
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value == 0 || value == 1 {
            s.gas = value;
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // the throttle stays down while one more tick of it still leaves room to brake for every bend
        // ahead; once let go, it goes down again only if it could be held a while (no flutter in a bend)
        if s.out > 0 {
            return None;
        }
        let go =
            Self::holds(p, s.dist, s.v, 1) && (s.gas == 1 || Self::holds(p, s.dist, s.v, RESUME));
        let gas = i64::from(go);
        (gas != s.gas).then_some(gas)
    }

    fn facts(p: &Puzzle, s: &State) -> Value {
        json!({
            "laps": s.dist / lap(p),
            "metres": s.dist / (METRE * 1_000),
            "crashes": s.crashes,
            "clean": s.clean,
            "finish_ms": s.done_ms,
        })
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        p.length > 0
            && p.laps >= 1
            && !p.parts.is_empty()
            && (0..=total(p)).contains(&s.dist)
            && (0..=p.top.max(0)).contains(&s.v)
            && matches!(s.gas, 0 | 1)
            && (0..=OUT_TICKS).contains(&s.out)
            && s.crashes >= 0
            && (0..=p.parts.len() as i64).contains(&s.bend)
            && (-1..=p.top.max(0)).contains(&s.peak)
            && s.clean >= 0
            && s.clean <= p.parts.len() as i64 * p.laps
    }
}
