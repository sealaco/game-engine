//! Rope Jump: a rope turns around the player; tap to jump just before it reaches the feet. The rope
//! speeds up and slows down without warning (a schedule of legs from the seed, each with a speed to
//! go to) and is faster and faster on the whole. A jump lasts `air_ms`, a parabola up and down; the
//! rope clears if it reaches the feet while the jump is above `CLEAR`. Caught once ends the game; the
//! score is the jumps cleared. Angles are in thousandths of a degree, in the rope's turn (0 at the
//! feet); the jump's height is of 1,000 at the top.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A turn of the rope.
pub const TURN: i64 = 360_000;
/// The jump's top, and the height that clears the rope.
pub const TOP: i64 = 1_000;
pub const CLEAR: i64 = 400;
/// Where the rope is at the start: just past the feet, going up.
const START: i64 = 60_000;
/// The most the rope's speed changes in a tick: 600 degrees a second, each second.
const ACCEL: i64 = 15;
/// The first leg is steady, so the first jump is no surprise; the others last this long, give or take.
const FIRST_MS: i64 = 2_000;
const LEG_MIN_MS: i64 = 1_200;
const LEG_MAX_MS: i64 = 2_600;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The rope's speed at the start, and what each second adds, in degrees a second.
    pub speed: i64,
    pub speed_up: i64,
    /// The fastest the rope turns.
    pub max_speed: i64,
    /// A leg's speed is this far (degrees a second) either side of the steady rise, at most.
    pub swing: i64,
    /// A jump's length.
    pub air_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            speed: 200,
            speed_up: 13,
            max_speed: 600,
            swing: 250,
            air_ms: 400,
        }
    }
}

/// A stretch of the rope's turning: how long it lasts and the speed the rope goes to.
#[derive(Serialize, Deserialize, Clone)]
pub struct Leg {
    pub ticks: i64,
    /// In thousandths of a degree a tick.
    pub speed: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub air_ms: i64,
    /// The rope's speeds, leg by leg.
    pub legs: Vec<Leg>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// How far the rope is in its turn.
    pub rot: i64,
    /// Its speed, in thousandths of a degree a tick.
    pub v: i64,
    /// The leg it is in, and the ticks left of it.
    pub leg: usize,
    pub left: i64,
    /// Ticks since the jump began (0: on the ground).
    pub air: i64,
    /// The height off the ground.
    pub h: i64,
    pub jumps: i64,
}

pub struct RopeJump;

/// A jump's height `air` ticks into one of `n` ticks.
fn height(air: i64, n: i64) -> i64 {
    if air <= 0 || air >= n {
        0
    } else {
        4 * TOP * air * (n - air) / (n * n)
    }
}

impl Arcade for RopeJump {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let speed = held(s.speed, 60, 900);
        let max_speed = held(s.max_speed, speed, 1_200);
        let speed_up = held(s.speed_up, 0, 100);
        let swing = held(s.swing, 0, 600);
        let mut rng = Rng::new(part_seed(seed, "rope_jump.legs", 0));
        let mut legs = vec![Leg {
            ticks: FIRST_MS / TICK_MS,
            speed: speed * TICK_MS,
        }];
        let mut total = legs[0].ticks;
        while total * TICK_MS < play_s * 1_000 {
            // the steady rise, and a speed within the swing of it
            let rise = speed + speed_up * total * TICK_MS / 1_000;
            let lo = (rise - swing / 2).clamp(speed, max_speed);
            let hi = (rise + swing / 2).clamp(lo, max_speed);
            let ticks = rng.between(LEG_MIN_MS, LEG_MAX_MS) / TICK_MS;
            legs.push(Leg {
                ticks,
                speed: rng.between(lo, hi) * TICK_MS,
            });
            total += ticks;
        }
        Puzzle {
            seed,
            play_s,
            air_ms: held(s.air_ms, 200, 800),
            legs,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            rot: START,
            v: p.legs[0].speed,
            leg: 0,
            left: p.legs[0].ticks,
            air: 0,
            h: 0,
            jumps: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        let n = p.air_ms / TICK_MS;
        s.v += (p.legs[s.leg].speed - s.v).clamp(-ACCEL, ACCEL);
        s.left -= 1;
        if s.left <= 0 && s.leg + 1 < p.legs.len() {
            s.leg += 1;
            s.left = p.legs[s.leg].ticks;
        }
        if s.air > 0 {
            s.air += 1;
            if s.air >= n {
                s.air = 0;
            }
        }
        s.h = height(s.air, n);
        s.rot += s.v;
        if s.rot >= TURN {
            s.rot -= TURN;
            if s.h < CLEAR {
                return Some("caught");
            }
            s.jumps += 1;
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, _value: i64, _ms: i64) -> Option<&'static str> {
        // a jump begins on the ground only
        if s.air == 0 {
            s.air = 1;
            s.h = height(1, p.air_ms / TICK_MS);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // on the ground, jump so the rope reaches the feet at the top of the jump: the ticks to the
        // rope (it comes the same whatever the player does) are the jump's half
        if s.air != 0 {
            return None;
        }
        let mut then = s.clone();
        let mut ticks = 0;
        // the rope's turn takes 6 s at the slowest, so this reaches it
        while ticks < 2_000 {
            ticks += 1;
            if Self::tick(p, &mut then, ms + ticks * TICK_MS).is_some() {
                break;
            }
        }
        (ticks <= p.air_ms / TICK_MS / 2 - 1).then_some(0)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"jumps": s.jumps})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        !p.legs.is_empty()
            && p.air_ms >= TICK_MS
            && s.leg < p.legs.len()
            && (0..TURN).contains(&s.rot)
            && s.v >= 0
            && s.air >= 0
            && s.air < p.air_ms / TICK_MS
    }
}
