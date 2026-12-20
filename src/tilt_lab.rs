//! Tilt Lab: a board seen from above with holes and a goal; the phone's tilt pushes the ball, the board's
//! friction slows it and the walls bounce it back at half speed. A ball in a hole goes back to the start;
//! one in the goal scores a goal and brings a new board with more holes. A board is five cells across and
//! seven down: the ball starts in the bottom row, the goal is in the top row, and a way of cells joins
//! them with no hole on it (the seed lays each board).
//! The board is 1,000 × 1,400 units; the ball's place is in thousandths of a unit and its way in
//! thousandths a tick. The input is the tilt, `(tx + 100) + (ty + 100) * 1_000`, `tx` and `ty` each -100
//! to 100 (100,100 is level): the ball is pushed toward +x (right) and +y (down).

use crate::arcade::{Arcade, TICK_MS, aim, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A cell of the board (units), the cells across and down, and the board's size.
pub const CELL: i64 = 200;
pub const COLS: i64 = 5;
pub const ROWS: i64 = 7;
pub const W: i64 = COLS * CELL;
pub const H: i64 = ROWS * CELL;
/// The ball's radius, a hole's and the goal's (units): the ball falls or scores when its middle is
/// that near.
pub const BALL_R: i64 = 35;
pub const HOLE_R: i64 = 50;
pub const GOAL_R: i64 = 60;
/// The input's number: `(tx + 100) + (ty + 100) * TILT`.
pub const TILT: i64 = 1_000;
/// A hole lies this far off its cell's middle at most (units).
const JITTER: i64 = 35;
/// Each tick the ball keeps this share of its speed.
const KEEPS: (i64, i64) = (24, 25);
/// The computer's speed (thousandths of a unit a tick) and how often it sets the tilt (ticks).
const CRUISE: i64 = 3_000;
const DECIDE: i64 = 10;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// What a full tilt pushes the ball by (thousandths of a unit a tick squared).
    pub accel: i64,
    /// The holes on the first board, and how many more each board has.
    pub holes: i64,
    pub more: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            accel: 150,
            holes: 2,
            more: 2,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The board's size, in units.
    pub w: i64,
    pub h: i64,
    pub accel: i64,
    pub holes: i64,
    pub more: i64,
}

/// A board: the middle of each cell of the way from the start (the ball's, the first) to the goal (the
/// last), and the holes' middles, in units.
#[derive(Serialize, Deserialize, Clone)]
pub struct Board {
    pub path: Vec<[i64; 2]>,
    pub holes: Vec<[i64; 2]>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The ball's place and its way (thousandths of a unit, and a tick's).
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    /// The tilt now (-100 to 100 each).
    pub tx: i64,
    pub ty: i64,
    pub board: Board,
    pub goals: i64,
    pub falls: i64,
}

pub struct TiltLab;

/// Whether the ball at (`x`, `y`) (thousandths of a unit) is within `r` units of the middle `c`.
fn near(x: i64, y: i64, c: [i64; 2], r: i64) -> bool {
    (x - c[0] * 1_000).pow(2) + (y - c[1] * 1_000).pow(2) < (r * 1_000).pow(2)
}

/// A place and its speed held between `lo` and `hi`: a wall sends the ball back at half the speed.
fn bounce(at: &mut i64, v: &mut i64, lo: i64, hi: i64) {
    if *at < lo {
        *at = 2 * lo - *at;
        *v = v.abs() / 2;
    } else if *at > hi {
        *at = 2 * hi - *at;
        *v = -(v.abs() / 2);
    }
}

/// The ball back on its board's start, at rest.
fn at_start(s: &mut State) {
    let [x, y] = s.board.path[0];
    (s.x, s.y, s.vx, s.vy) = (x * 1_000, y * 1_000, 0, 0);
}

impl TiltLab {
    /// Board `k`: a way up from the bottom row (along each row to a column at most two off, then up) and
    /// the holes on cells off it.
    fn lay(p: &Puzzle, k: i64) -> Board {
        let mut rng = Rng::new(part_seed(p.seed, "tilt_lab.board", k as u64));
        let mut col = rng.between(0, COLS - 1);
        let mut cells = vec![(col, ROWS - 1)];
        for row in (0..ROWS).rev() {
            let to = (col + rng.between(-2, 2)).clamp(0, COLS - 1);
            while col != to {
                col += (to - col).signum();
                cells.push((col, row));
            }
            if row > 0 {
                cells.push((col, row - 1));
            }
        }
        let middle = |c: i64| c * CELL + CELL / 2;
        let mut free: Vec<(i64, i64)> = (0..ROWS)
            .flat_map(|r| (0..COLS).map(move |c| (c, r)))
            .filter(|cell| !cells.contains(cell))
            .collect();
        rng.shuffle(&mut free);
        let count = (p.holes + p.more * k).min(free.len() as i64) as usize;
        let holes = free[..count]
            .iter()
            .map(|&(c, r)| {
                [
                    middle(c) + rng.between(-JITTER, JITTER),
                    middle(r) + rng.between(-JITTER, JITTER),
                ]
            })
            .collect();
        Board {
            path: cells.iter().map(|&(c, r)| [middle(c), middle(r)]).collect(),
            holes,
        }
    }
}

impl Arcade for TiltLab {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            accel: held(s.accel, 40, 400),
            holes: held(s.holes, 0, 20),
            more: held(s.more, 0, 10),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let board = Self::lay(p, 0);
        let [x, y] = board.path[0];
        State {
            x: x * 1_000,
            y: y * 1_000,
            vx: 0,
            vy: 0,
            tx: 0,
            ty: 0,
            board,
            goals: 0,
            falls: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        // the tilt pushes the ball, the board's friction slows it, the walls bounce it
        s.vx = (s.vx + s.tx * p.accel / 100) * KEEPS.0 / KEEPS.1;
        s.vy = (s.vy + s.ty * p.accel / 100) * KEEPS.0 / KEEPS.1;
        s.x += s.vx;
        s.y += s.vy;
        bounce(&mut s.x, &mut s.vx, BALL_R * 1_000, (p.w - BALL_R) * 1_000);
        bounce(&mut s.y, &mut s.vy, BALL_R * 1_000, (p.h - BALL_R) * 1_000);
        let goal = s.board.path[s.board.path.len() - 1];
        if near(s.x, s.y, goal, GOAL_R) {
            s.goals += 1;
            s.board = Self::lay(p, s.goals);
            at_start(s);
        } else if s.board.holes.iter().any(|&h| near(s.x, s.y, h, HOLE_R)) {
            s.falls += 1;
            at_start(s);
        }
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.tx = (value % TILT - 100).clamp(-100, 100);
            s.ty = (value / TILT - 100).clamp(-100, 100);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // every so often: the tilt that brings the ball to a steady speed toward the middle of the next
        // cell of the way after the one it is in (the goal's, in the last)
        if (ms / TICK_MS) % DECIDE != 0 {
            return None;
        }
        let path = &s.board.path;
        let here = (s.x / 1_000 / CELL, s.y / 1_000 / CELL);
        let to = match path.iter().position(|q| (q[0] / CELL, q[1] / CELL) == here) {
            Some(i) => path[(i + 1).min(path.len() - 1)],
            // off the way (a bounce took it out): back to its nearest cell
            None => *path
                .iter()
                .min_by_key(|q| (q[0] * 1_000 - s.x).pow(2) + (q[1] * 1_000 - s.y).pow(2))?,
        };
        let (wx, wy) = aim(to[0] * 1_000 - s.x, to[1] * 1_000 - s.y, CRUISE);
        // the tilt that takes a speed to the wanted one in `DECIDE` ticks of it
        let tilt = |want: i64, v: i64| ((want - 2 * v / 3) * 100 / (8 * p.accel)).clamp(-100, 100);
        let (tx, ty) = (tilt(wx, s.vx), tilt(wy, s.vy));
        ((tx, ty) != (s.tx, s.ty)).then_some((tx + 100) + (ty + 100) * TILT)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"goals": s.goals, "falls": s.falls})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (2..=64).contains(&s.board.path.len())
            && s.board.holes.len() <= 64
            && s.goals >= 0
            && s.falls >= 0
            && s.tx.abs() <= 100
            && s.ty.abs() <= 100
            && (0..=p.w * 1_000).contains(&s.x)
            && (0..=p.h * 1_000).contains(&s.y)
            && s.vx.abs() <= 100_000
            && s.vy.abs() <= 100_000
    }
}
