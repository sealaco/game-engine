//! Keep Up: a ball falls and a tap on it kicks it up again. Where the tap lands on the ball sends it
//! sideways: on its left side it goes right, on its right side left, in the middle straight up (and each
//! kick drifts a little of its own, the seed's). The side walls bounce it, the top is open. A ball
//! already rising can't be kicked, and the ground ends the play. The ball gets heavier as the play goes
//! on (gravity grows). The score is the kicks.
//! The field is 1,000 × 1,600 units; the ball's place is in thousandths of a unit and its way in
//! thousandths a tick. The input is the tap's place, `x + y * 10_000` in units.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000;
pub const H: i64 = 1_600;
/// The ball's radius, and how far from its middle a tap still kicks it (units).
pub const R: i64 = 85;
pub const REACH: i64 = 120;
/// The input's number: `x + y * PLACE`.
pub const PLACE: i64 = 10_000;
/// Where the ball starts: its height, and across in this range (units).
const START_Y: i64 = 300;
const START_X: (i64, i64) = (300, 700);
/// The most the ball goes sideways at the start, either way (units a second).
const START_DRIFT: i64 = 150;
/// A tap at the edge of the ball's reach sends it this fast sideways (units a second).
const SIDE: i64 = 400;
/// The computer taps the ball as it falls past this height (units).
const LINE: i64 = 900;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Gravity at the start, what each second adds and its most (units a second squared).
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    /// A kick's speed, and the most a kick drifts sideways of itself (units a second).
    pub kick: i64,
    pub drift: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            gravity: 1_500,
            gravity_up: 60,
            max_gravity: 6_000,
            kick: 1_100,
            drift: 100,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field, the ball's radius and a tap's reach, in units.
    pub w: i64,
    pub h: i64,
    pub r: i64,
    pub reach: i64,
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    pub kick: i64,
    pub drift: i64,
    /// Where the ball starts across the field (units) and how fast it goes sideways (units a second).
    pub x0: i64,
    pub vx0: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The ball's place (thousandths of a unit, y down) and its way (thousandths a tick).
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    /// Gravity now, in thousandths of a unit a tick squared.
    pub g: i64,
    pub kicks: i64,
}

pub struct KeepUp;

/// A speed in units a second, as thousandths of a unit a tick.
fn per_tick(speed: i64) -> i64 {
    speed * TICK_MS
}

/// Gravity at `ms`, in thousandths of a unit a tick squared.
fn pull(p: &Puzzle, ms: i64) -> i64 {
    let g = (p.gravity + p.gravity_up * ms / 1_000).min(p.max_gravity);
    (g * TICK_MS * TICK_MS / 1_000).max(1)
}

/// The sideways drift of the `n`th kick (thousandths a tick), the seed's.
fn drift(p: &Puzzle, n: i64) -> i64 {
    let mut rng = Rng::new(part_seed(p.seed, "keep_up.drift", n as u64));
    per_tick(rng.between(-p.drift, p.drift))
}

impl Arcade for KeepUp {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let gravity = held(s.gravity, 300, 6_000);
        let mut rng = Rng::new(part_seed(seed, "keep_up.start", 0));
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            r: R,
            reach: REACH,
            gravity,
            gravity_up: held(s.gravity_up, 0, 500),
            max_gravity: held(s.max_gravity, gravity, 12_000),
            kick: held(s.kick, 300, 3_000),
            drift: held(s.drift, 0, 300),
            x0: rng.between(START_X.0, START_X.1),
            vx0: rng.between(-START_DRIFT, START_DRIFT),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            x: p.x0 * 1_000,
            y: START_Y * 1_000,
            vx: per_tick(p.vx0),
            vy: 0,
            g: pull(p, 0),
            kicks: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        s.g = pull(p, ms);
        s.vy += s.g;
        s.x += s.vx;
        s.y += s.vy;
        // the side walls bounce it
        let (left, right) = (p.r * 1_000, (p.w - p.r) * 1_000);
        if s.x < left {
            s.x = 2 * left - s.x;
            s.vx = s.vx.abs();
        } else if s.x > right {
            s.x = 2 * right - s.x;
            s.vx = -s.vx.abs();
        }
        (s.y + p.r * 1_000 >= p.h * 1_000).then_some("ground")
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value < 0 || s.vy <= 0 {
            return None;
        }
        // a tap on the falling ball, within reach of its middle (thousandths of a unit)
        let (dx, dy) = (
            (value % PLACE) * 1_000 - s.x,
            (value / PLACE).min(PLACE) * 1_000 - s.y,
        );
        let reach = p.reach * 1_000;
        if dx * dx + dy * dy > reach * reach {
            return None;
        }
        // up at the kick's speed; sideways away from the tap, more the nearer its edge
        s.kicks += 1;
        s.vy = -per_tick(p.kick);
        s.vx = -dx * per_tick(SIDE) / reach + drift(p, s.kicks);
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // the ball falling past the line: tapped on the side that sends it toward the middle of the
        // field by the time it falls back (the flight is twice the kick's speed over gravity)
        if s.vy <= 0 || s.y < LINE * 1_000 {
            return None;
        }
        let flight = (2 * per_tick(p.kick) / s.g.max(1)).max(1);
        let want = (p.w * 1_000 / 2 - s.x) / flight - drift(p, s.kicks + 1);
        let reach = p.reach * 1_000;
        let off = (-want * reach / per_tick(SIDE)).clamp(-(reach - 20_000), reach - 20_000);
        let (x, y) = ((s.x + off) / 1_000, s.y / 1_000);
        Some(x.clamp(0, p.w - 1) + y.clamp(0, p.h - 1) * PLACE)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"kicks": s.kicks})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (0..=p.w * 1_000).contains(&s.x)
            && (-10 * p.h * 1_000..=p.h * 1_000).contains(&s.y)
            && s.vx.abs() <= p.w * 1_000
            && s.vy.abs() <= p.h * 1_000
            && s.g >= 0
            && s.kicks >= 0
    }
}
