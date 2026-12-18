//! Knife Throw: a log spins; tap to throw a knife up into it from below. A knife that lands within
//! `gap` degrees of one already in the log hits it and ends the game. Each log takes its number of
//! knives, then the next one comes: more knives, a faster spin, a few knives already in it, and from
//! the second log on a spin of its own (the seed's): steady, swinging to and fro, or in bursts.
//! Angles are in thousandths of a degree, in the log's own turn (0 its top; a knife lands at 180°,
//! the bottom).

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const TURN: i64 = 360_000;
const BOTTOM: i64 = 180_000;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Knives the first log takes.
    pub knives: i64,
    /// What each log after adds, up to `max_knives`.
    pub more_knives: i64,
    pub max_knives: i64,
    /// Two knives closer than this (degrees) clash.
    pub gap: i64,
    /// The first log's spin, in degrees a second.
    pub speed: i64,
    /// What each log after adds.
    pub speed_up: i64,
    pub max_speed: i64,
    /// Knives already in a log, at most (one more every two logs from the second).
    pub max_stuck: i64,
    /// A knife's flight, from the tap to the log.
    pub flight_ms: i64,
    /// Between a log done and the next.
    pub break_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            knives: 6,
            more_knives: 1,
            max_knives: 10,
            gap: 11,
            speed: 120,
            speed_up: 18,
            max_speed: 280,
            max_stuck: 4,
            flight_ms: 70,
            break_ms: 700,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub knives: i64,
    pub more_knives: i64,
    pub max_knives: i64,
    pub gap: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    pub max_stuck: i64,
    pub flight_ms: i64,
    pub break_ms: i64,
}

/// A log's spin: `steady` (one speed), `swing` (to and fro) or `burst` (fast, then slow).
#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Spin {
    pub kind: u8,
    /// +1 clockwise, -1 the other way.
    pub dir: i64,
    /// Its speed, in thousandths of a degree a tick.
    pub speed: i64,
    /// A swing's or a burst's length, in ticks.
    pub period: i64,
}

const STEADY: u8 = 0;
const SWING: u8 = 1;
const BURST: u8 = 2;

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The logs done.
    pub logs: i64,
    /// How far the log has turned.
    pub rot: i64,
    pub spin: Spin,
    /// Ticks since this log came.
    pub age: i64,
    /// The knives in the log (their angles in its turn), those it came with first.
    pub knives: Vec<i64>,
    /// How many of `knives` it came with.
    pub came_with: usize,
    /// Knives left to throw at this log.
    pub left: i64,
    /// Ticks before the knife in flight lands (0: none).
    pub flying: i64,
    /// Ticks before the next log comes (0: none waiting).
    pub pause: i64,
    /// Knives thrown into logs.
    pub thrown: i64,
    /// Where the knife that clashed landed.
    pub clash: Option<i64>,
}

pub struct KnifeThrow;

/// The spin of log `n` (0 first) and its knives to throw.
fn log_of(p: &Puzzle, n: i64) -> (Spin, i64, Vec<i64>) {
    let mut rng = Rng::new(part_seed(p.seed, "knife_throw.log", n as u64));
    let speed = (p.speed + p.speed_up * n).min(p.max_speed) * TICK_MS;
    let dir = if n == 0 || rng.below(2) == 0 { 1 } else { -1 };
    let kind = match n {
        0 => STEADY,
        _ => [STEADY, SWING, BURST][rng.below(3)],
    };
    let period = rng.between(1_400, 2_600) / TICK_MS;
    let knives = (p.knives + p.more_knives * n).min(p.max_knives);
    let stuck_count = ((n + 1) / 2).min(p.max_stuck).max(0) as usize;
    let mut stuck: Vec<i64> = Vec::new();
    for _ in 0..60 {
        if stuck.len() == stuck_count {
            break;
        }
        let a = rng.below(TURN as usize) as i64;
        if stuck.iter().all(|&k| apart(a, k) >= p.gap * 3_000) {
            stuck.push(a);
        }
    }
    let spin = Spin {
        kind,
        dir,
        speed,
        period: period.max(2),
    };
    (spin, knives, stuck)
}

/// How far apart two angles are, either way round.
fn apart(a: i64, b: i64) -> i64 {
    let d = (a - b).rem_euclid(TURN);
    d.min(TURN - d)
}

/// The spin this tick, `age` ticks into the log's life (thousandths of a degree a tick).
fn turn_now(spin: &Spin, age: i64) -> i64 {
    let s = spin.speed;
    let p = spin.period;
    let at = age % p;
    let v = match spin.kind {
        SWING => {
            // from +s down to -s*2/3 and back up, over one period
            let low = -s * 2 / 3;
            let half = p / 2;
            if at < half {
                s - (s - low) * at / half.max(1)
            } else {
                low + (s - low) * (at - half) / (p - half).max(1)
            }
        }
        BURST => {
            if at < p * 3 / 5 {
                s * 3 / 2
            } else {
                s / 5
            }
        }
        _ => s,
    };
    v * spin.dir
}

impl KnifeThrow {
    fn next_log(p: &Puzzle, s: &mut State) {
        let (spin, knives, stuck) = log_of(p, s.logs);
        s.spin = spin;
        s.left = knives;
        s.came_with = stuck.len();
        s.knives = stuck;
        s.age = 0;
        s.rot = 0;
    }
}

impl Arcade for KnifeThrow {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let speed = held(s.speed, 10, 720);
        let knives = held(s.knives, 1, 30);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            knives,
            more_knives: held(s.more_knives, 0, 10),
            max_knives: held(s.max_knives, knives, 30),
            gap: held(s.gap, 2, 40),
            speed,
            speed_up: held(s.speed_up, 0, 200),
            max_speed: held(s.max_speed, speed, 900),
            max_stuck: held(s.max_stuck, 0, 8),
            flight_ms: held(s.flight_ms, TICK_MS, 500),
            break_ms: held(s.break_ms, 0, 3_000),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut s = State {
            logs: 0,
            rot: 0,
            spin: Spin {
                kind: STEADY,
                dir: 1,
                speed: 0,
                period: 2,
            },
            age: 0,
            knives: Vec::new(),
            came_with: 0,
            left: 0,
            flying: 0,
            pause: 0,
            thrown: 0,
            clash: None,
        };
        KnifeThrow::next_log(p, &mut s);
        s
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        if s.pause > 0 {
            s.pause -= 1;
            if s.pause == 0 {
                KnifeThrow::next_log(p, s);
            }
            return None;
        }
        s.rot = (s.rot + turn_now(&s.spin, s.age)).rem_euclid(TURN);
        s.age += 1;
        if s.flying > 0 {
            s.flying -= 1;
            if s.flying == 0 {
                let at = (BOTTOM - s.rot).rem_euclid(TURN);
                if s.knives.iter().any(|&k| apart(at, k) < p.gap * 1_000) {
                    s.clash = Some(at);
                    return Some("clash");
                }
                s.knives.push(at);
                s.left -= 1;
                s.thrown += 1;
                if s.left <= 0 {
                    s.logs += 1;
                    s.pause = (p.break_ms / TICK_MS).max(1);
                }
            }
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, _value: i64, _ms: i64) -> Option<&'static str> {
        if s.pause == 0 && s.flying == 0 && s.left > 0 {
            s.flying = (p.flight_ms / TICK_MS).max(1);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // throw when the knife would land clear of the others
        if s.pause > 0 || s.flying > 0 || s.left <= 0 {
            return None;
        }
        let mut then = s.clone();
        Self::input(p, &mut then, 0, ms);
        let mut at = ms;
        while then.flying > 0 {
            at += TICK_MS;
            if Self::tick(p, &mut then, at).is_some() {
                return None;
            }
        }
        Some(0)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"knives": s.thrown, "logs": s.logs})
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        s.came_with <= s.knives.len() && s.spin.period > 0
    }
}
