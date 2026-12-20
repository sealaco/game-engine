//! Lane Rush: a car drives down a road of three lanes, faster and faster, at cars and vans standing
//! in it; tap the left or right side to move one lane over (a tap before the move is done goes on
//! from the lane it was headed for, so two lanes in one go). A crash ends the game; the score is
//! the metres driven. The start is always the same: a car in the middle lane at 67 m, a van in the
//! right lane at 98 m; then a wave of cars every 30 m or so, closer and closer, and from 228 m a
//! wave is two cars about half the time. Every wave leaves a lane free and the waves are far enough
//! apart to cross two lanes between them. Places are in millimetres, a speed in millimetres a second.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A lane's width, and the road's (three lanes).
pub const LANE: i64 = 3_000;
pub const ROAD: i64 = 3 * LANE;
/// A lane change takes 60 ms: this many ticks.
const LANE_TICKS: i64 = 12;
/// Half the width and half the length of the player's car, of a car and of a van (the hit boxes).
pub const YOU: (i64, i64) = (700, 1_900);
pub const CAR: (i64, i64) = (800, 2_100);
pub const VAN: (i64, i64) = (900, 2_900);
/// What stands in a lane of a wave: nothing, a car, a van.
const NONE: u8 = 0;
const IS_CAR: u8 = 1;
const IS_VAN: u8 = 2;
/// A wave is within reach of the car (a hit is possible) this close, front or back.
const REACH: i64 = YOU.1 + VAN.1;
/// The first two waves, always: a car in the middle lane, a van in the right one.
const FIRST: [(i64, [u8; 3]); 2] = [
    (67_000, [NONE, IS_CAR, NONE]),
    (98_000, [NONE, NONE, IS_VAN]),
];
/// The space between waves at the start, and how much of it each metre driven takes (thousandths).
const GAP: i64 = 31_000;
const CLOSER: i64 = 27;
/// A wave's place is off its gap by this much at most.
const JITTER: i64 = 3_000;
/// From here a wave is two cars about half the time; a car is a van this share (%) of the time.
const PAIRS_FROM: i64 = 228_000;
const VAN_SHARE: usize = 20;
/// The speed's rise besides the steady one: 11.7 mm/s each second squared, as `mm/s = a × ms² / b`.
const CURVE: (i64, i64) = (117, 10_000_000);

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The car's speed at the start, what each second adds, and the fastest it goes (mm a second).
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            speed: 14_100,
            speed_up: 700,
            max_speed: 40_000,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Wave {
    /// Where its cars stand, in millimetres from the start.
    pub at: i64,
    /// What stands in each lane, left to right: 0 nothing, 1 a car, 2 a van.
    pub lanes: [u8; 3],
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The waves on the road, the nearest first.
    pub waves: Vec<Wave>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// How far the car has driven.
    pub dist: i64,
    /// Where it is across the road, from the left edge.
    pub x: i64,
    /// The lane it is headed for (0 left to 2 right).
    pub lane: i64,
    /// Its speed.
    pub speed: i64,
}

pub struct LaneRush;

/// The middle of lane `lane`, across the road.
pub fn centre(lane: i64) -> i64 {
    lane * LANE + LANE / 2
}

/// How far a car at `speed` drives in a tick, rounded.
fn tick_step(speed: i64) -> i64 {
    (speed * TICK_MS + 500) / 1_000
}

/// The car's speed `ms` into the play.
fn speed_at(p: &Puzzle, ms: i64) -> i64 {
    (p.speed + p.speed_up * ms / 1_000 + CURVE.0 * ms * ms / CURVE.1).min(p.max_speed)
}

/// Whether the car has hit a car or a van.
fn hit(p: &Puzzle, s: &State) -> bool {
    let from = p.waves.partition_point(|w| w.at < s.dist - REACH);
    p.waves[from..]
        .iter()
        .take_while(|w| w.at < s.dist + REACH)
        .any(|w| {
            w.lanes.iter().enumerate().any(|(lane, &kind)| {
                let (hw, hl) = match kind {
                    IS_CAR => CAR,
                    IS_VAN => VAN,
                    _ => return false,
                };
                (s.x - centre(lane as i64)).abs() < YOU.0 + hw && (w.at - s.dist).abs() < YOU.1 + hl
            })
        })
}

/// A car, or a van `VAN_SHARE` % of the time.
fn vehicle(rng: &mut Rng) -> u8 {
    if rng.below(100) < VAN_SHARE {
        IS_VAN
    } else {
        IS_CAR
    }
}

/// What stands in a wave's lanes: one car or van, or from 228 m two of them about half the time.
fn lanes_of(rng: &mut Rng, at: i64) -> [u8; 3] {
    let mut lanes = [NONE; 3];
    if at >= PAIRS_FROM && rng.below(2) == 0 {
        let free = rng.below(3);
        for (lane, slot) in lanes.iter_mut().enumerate() {
            if lane != free {
                *slot = vehicle(rng);
            }
        }
    } else {
        lanes[rng.below(3)] = vehicle(rng);
    }
    lanes
}

impl Arcade for LaneRush {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let speed = held(s.speed, 4_000, 60_000);
        let max_speed = held(s.max_speed, speed, 60_000);
        // two waves are never closer than two lane changes at the fastest need, with room each side
        let min_gap = 2 * REACH + (2 * LANE_TICKS + 2) * tick_step(max_speed) + 100;
        // road enough for the whole play at the fastest
        let need = max_speed * play_s + 30_000;
        let mut rng = Rng::new(part_seed(seed, "lane_rush.road", 0));
        let mut waves: Vec<Wave> = FIRST
            .iter()
            .map(|&(at, lanes)| Wave { at, lanes })
            .collect();
        let mut at = FIRST[1].0;
        while at < need {
            let gap = GAP - at * CLOSER / 1_000 + rng.between(-JITTER, JITTER);
            at += gap.max(min_gap);
            let lanes = lanes_of(&mut rng, at);
            waves.push(Wave { at, lanes });
        }
        Puzzle {
            seed,
            play_s,
            speed,
            speed_up: held(s.speed_up, 0, 3_000),
            max_speed,
            waves,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            dist: 0,
            x: centre(1),
            lane: 1,
            speed: p.speed,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        s.speed = speed_at(p, ms);
        s.dist += tick_step(s.speed);
        s.x += (centre(s.lane) - s.x).clamp(-LANE / LANE_TICKS, LANE / LANE_TICKS);
        hit(p, s).then_some("crash")
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value == 0 || value == 1 {
            s.lane = (s.lane + 2 * value - 1).clamp(0, 2);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // alongside a wave it holds its lane; between two it goes to the nearest lane free at the next
        // (the one free after it too, if there is a choice)
        let i = p.waves.partition_point(|w| w.at + REACH <= s.dist);
        let next = p.waves.get(i)?;
        if next.at - s.dist < REACH {
            return None;
        }
        let after = p.waves.get(i + 1);
        let lane = (0..3i64)
            .filter(|&l| next.lanes[l as usize] == NONE)
            .min_by_key(|&l| {
                let blocked = after.is_some_and(|w| w.lanes[l as usize] != NONE);
                ((l - s.lane).abs(), blocked, l)
            })?;
        match lane.cmp(&s.lane) {
            std::cmp::Ordering::Less => Some(0),
            std::cmp::Ordering::Greater => Some(1),
            std::cmp::Ordering::Equal => None,
        }
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"metres": s.dist / 1_000})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (0..=2).contains(&s.lane)
            && (0..=ROAD).contains(&s.x)
            && s.dist >= 0
            && p.waves.windows(2).all(|w| w[0].at <= w[1].at)
            && p.waves.iter().all(|w| w.lanes.iter().all(|&k| k <= IS_VAN))
    }
}
