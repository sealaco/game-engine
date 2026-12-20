//! Keep Up: a ball falls and a tap on it kicks it up again; a gold star floats in the air, and the
//! ball touching it takes it (a bonus) and the next appears elsewhere. Where the tap lands on the
//! ball sends it sideways: on its left side it goes right, on its right side left, in the middle
//! straight up (each kick drifts a little of its own, the seed's), so kicks are aimed at the star.
//! Every kick sends the ball as high (`APEX` over where it was kicked), but the ball gets heavier as
//! the play goes on (gravity grows), so it falls quicker and the kicks come faster. A tap kicks the
//! ball rising or falling, but not twice within `COOL_MS`. The side walls bounce it, the top is
//! open, and the ground ends the play. The score is the kicks and the stars.
//! The field is 1,000 × 1,600 units; the ball's place is in thousandths of a unit and its way in
//! thousandths a tick. The input is the tap's place, `x + y * 10_000` in units.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000;
pub const H: i64 = 1_600;
/// The ball's radius, how far from its middle a tap still kicks it, and a star's radius (units).
pub const R: i64 = 85;
pub const REACH: i64 = 140;
pub const STAR: i64 = 60;
/// The input's number: `x + y * PLACE`.
pub const PLACE: i64 = 10_000;
/// The stars of a play, laid ahead (one in the air at a time): their places' range (units).
const STARS: usize = 240;
const STAR_X: (i64, i64) = (150, 850);
const STAR_Y: (i64, i64) = (260, 760);
/// Where the ball starts: its height (tossed up from there, so the first kick comes after a rise
/// and a fall), and across in this range (units).
const START_Y: i64 = 900;
const START_X: (i64, i64) = (300, 700);
/// The most the ball goes sideways at the start, either way (units a second).
const START_DRIFT: i64 = 150;
/// A tap at the edge of the ball's reach sends it this fast sideways (units a second).
const SIDE: i64 = 600;
/// The least time between two kicks (ms).
pub const COOL_MS: i64 = 150;
/// The lowest the computer lets the ball fall before kicking it (units).
const LINE: i64 = 1_300;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Gravity at the start, what each second adds and its most (units a second squared).
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    /// How high a kick sends the ball over where it was kicked, and the most a kick drifts sideways
    /// of itself (units, units a second).
    pub apex: i64,
    pub drift: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            gravity: 1_500,
            gravity_up: 70,
            max_gravity: 6_000,
            apex: 520,
            drift: 80,
        }
    }
}

/// A star's place (units).
#[derive(Serialize, Deserialize, Clone)]
pub struct Star {
    pub x: i64,
    pub y: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field, the ball's radius, a tap's reach and a star's radius, in units.
    pub w: i64,
    pub h: i64,
    pub r: i64,
    pub reach: i64,
    pub star_r: i64,
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    pub apex: i64,
    pub drift: i64,
    /// Where the ball starts across the field and its height (units), how fast it goes sideways
    /// (units a second), and whether it starts tossed up (as a kick would send it).
    pub x0: i64,
    pub y0: i64,
    pub vx0: i64,
    pub toss: bool,
    /// The stars in turn.
    pub stars: Vec<Star>,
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
    /// The stars taken (the one in the air is `stars`' next), and the play's ms of the last kick.
    pub stars: i64,
    pub kicked_ms: i64,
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

/// A kick's speed up (thousandths a tick) under gravity `g`: as high as `apex` units whatever `g`.
fn kick_speed(p: &Puzzle, g: i64) -> i64 {
    (2 * g * p.apex * 1_000).isqrt()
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
        let x0 = rng.between(START_X.0, START_X.1);
        let vx0 = rng.between(-START_DRIFT, START_DRIFT);
        // each star across the field from the one before, so a kick or two aims at it
        let mut stars = Vec::with_capacity(STARS);
        let mut last_x = W / 2;
        let mut stars_rng = Rng::new(part_seed(seed, "keep_up.stars", 0));
        while stars.len() < STARS {
            let x = stars_rng.between(STAR_X.0, STAR_X.1);
            if (x - last_x).abs() < 200 {
                continue;
            }
            stars.push(Star {
                x,
                y: stars_rng.between(STAR_Y.0, STAR_Y.1),
            });
            last_x = x;
        }
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            r: R,
            reach: REACH,
            star_r: STAR,
            gravity,
            gravity_up: held(s.gravity_up, 0, 500),
            max_gravity: held(s.max_gravity, gravity, 12_000),
            apex: held(s.apex, 200, 1_200),
            drift: held(s.drift, 0, 300),
            x0,
            y0: START_Y,
            vx0,
            toss: true,
            stars,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let g = pull(p, 0);
        State {
            x: p.x0 * 1_000,
            y: p.y0 * 1_000,
            vx: per_tick(p.vx0),
            vy: if p.toss { -kick_speed(p, g) } else { 0 },
            g,
            kicks: 0,
            stars: 0,
            kicked_ms: -COOL_MS,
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
        // the ball touching the star takes it
        if let Some(star) = p.stars.get(s.stars as usize) {
            let (dx, dy) = (s.x / 1_000 - star.x, s.y / 1_000 - star.y);
            let reach = p.r + p.star_r;
            if dx * dx + dy * dy <= reach * reach {
                s.stars += 1;
            }
        }
        (s.y + p.r * 1_000 >= p.h * 1_000).then_some("ground")
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        if value < 0 || ms - s.kicked_ms < COOL_MS {
            return None;
        }
        // a tap within reach of the ball's middle (thousandths of a unit)
        let (dx, dy) = (
            (value % PLACE) * 1_000 - s.x,
            (value / PLACE).min(PLACE) * 1_000 - s.y,
        );
        let reach = p.reach * 1_000;
        if dx * dx + dy * dy > reach * reach {
            return None;
        }
        // up as high as ever; sideways away from the tap, more the nearer its edge
        s.kicks += 1;
        s.kicked_ms = ms;
        s.vy = -kick_speed(p, s.g);
        s.vx = -dx.clamp(-reach, reach) * per_tick(SIDE) / reach + drift(p, s.kicks);
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // the ball falling to where a kick sends it up to the star: tapped on the side that sends it
        // over the star at the top of its rise (the rise takes the kick's speed over gravity)
        let star = p.stars.get(s.stars as usize);
        let line = star.map_or(LINE, |star| (star.y + p.apex).min(LINE));
        if s.vy <= 0 || s.y < line * 1_000 || ms - s.kicked_ms < COOL_MS {
            return None;
        }
        let rise = (kick_speed(p, s.g) / s.g.max(1)).max(1);
        let goal = star.map_or(p.w / 2, |star| star.x) * 1_000;
        let want = (goal - s.x) / rise - drift(p, s.kicks + 1);
        let reach = p.reach * 1_000;
        let off = (-want * reach / per_tick(SIDE)).clamp(-(reach - 20_000), reach - 20_000);
        let (x, y) = ((s.x + off) / 1_000, s.y / 1_000);
        Some(x.clamp(0, p.w - 1) + y.clamp(0, p.h - 1) * PLACE)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"kicks": s.kicks, "stars": s.stars})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (0..=p.w * 1_000).contains(&s.x)
            && (-10 * p.h * 1_000..=p.h * 1_000).contains(&s.y)
            && s.vx.abs() <= p.w * 1_000
            && s.vy.abs() <= p.h * 1_000
            && s.g >= 0
            && s.kicks >= 0
            && (0..=p.stars.len() as i64).contains(&s.stars)
    }
}
