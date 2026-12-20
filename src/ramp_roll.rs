//! Ramp Roll: the car drives on its own along a road that scrolls toward it, faster and faster. Slide
//! it across to keep out of the holes and to be on the ramp at the lip of each gap, which it then
//! flies over (nothing steers it in the air). A hole, or a gap with no ramp under the car, ends it.
//! The road is laid from the seed as holes and gaps along its distance, far enough apart that the car
//! can always cross the whole road between two. The car's place is the input (`value` 0 to `W - 1`
//! across the road): it slides there at its own pace. Places are in units, the distance in thousandths
//! of a unit (a metre is 50 units).

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The road's width and the field's height: the car stands `CAR_Y` down it, the road ahead above.
pub const W: i64 = 1_000;
pub const H: i64 = 1_400;
pub const CAR_Y: i64 = 1_150;
/// The car's half width: it keeps this far from the road's edges.
pub const CAR: i64 = 65;
/// Units in a metre.
pub const METRE: i64 = 50;
/// A ramp's length (up to its gap) and width, and how far past a gap the car lands.
pub const RAMP_LEN: i64 = 220;
pub const RAMP_W: i64 = 300;
pub const LAND: i64 = 120;
/// Where the first hole or gap begins.
const FIRST: i64 = 1_500;
/// A row of holes is this deep, leaves a free stretch of road this wide, and each hole is this wide.
const ROW_DEPTH: (i64, i64) = (140, 240);
const FREE: (i64, i64) = (300, 420);
const HOLE: (i64, i64) = (180, 460);
/// A gap is this long.
const GAP_LEN: (i64, i64) = (260, 420);

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The road's speed at the start, what each second adds and its top (units a second).
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// How fast the car slides across (units a second).
    pub steer: i64,
    /// The share (%) of the road's stretches that are gaps; the rest are rows of holes.
    pub gap_share: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            speed: 600,
            speed_up: 6,
            max_speed: 900,
            steer: 1_200,
            gap_share: 30,
        }
    }
}

/// A cut in the road: a hole across `x..x + w` for `len` along it from `at`; or, in `gaps`, the whole
/// road cut from `at` (the lip) for `len`, with the ramp leading up to it across `x..x + w`.
#[derive(Serialize, Deserialize, Clone)]
pub struct Cut {
    pub at: i64,
    pub len: i64,
    pub x: i64,
    pub w: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    pub steer: i64,
    pub holes: Vec<Cut>,
    pub gaps: Vec<Cut>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The distance driven, in thousandths of a unit.
    pub dist: i64,
    /// The car's place across the road, and where it slides to.
    pub x: i64,
    pub to: i64,
    /// Gaps flown over.
    pub jumps: i64,
}

pub struct RampRoll;

/// Units the car slides a tick.
fn slide_step(steer: i64) -> i64 {
    (steer * TICK_MS / 1_000).max(1)
}

/// Whether the car is in the air at distance `at` (units): over a gap or landing past it.
fn flying(p: &Puzzle, at: i64) -> bool {
    p.gaps
        .iter()
        .any(|g| g.at <= at && at < g.at + g.len + LAND)
}

/// A row of holes at `at`, `len` deep: a free stretch the car can always use, and a hole in the wider
/// side of the road around it (now and then one in the other side too).
fn row(rng: &mut Rng, at: i64, len: i64, holes: &mut Vec<Cut>) {
    let free = rng.between(FREE.0, FREE.1);
    let left = rng.between(0, W - free);
    let sides = [(0, left), (left + free, W)];
    let wider = usize::from(left < W - left - free);
    for (i, (a, b)) in sides.into_iter().enumerate() {
        if b - a >= HOLE.0 && (i == wider || rng.below(100) < 60) {
            let w = rng.between(HOLE.0, (b - a).min(HOLE.1));
            holes.push(Cut {
                at,
                len,
                x: rng.between(a, b - w),
                w,
            });
        }
    }
}

/// The middle of the widest free stretch of the road across the holes that overlap `at..end`.
fn widest_free(p: &Puzzle, at: i64, end: i64) -> i64 {
    let mut holes: Vec<(i64, i64)> = p
        .holes
        .iter()
        .filter(|h| h.at < end && h.at + h.len > at)
        .map(|h| (h.x, h.x + h.w))
        .collect();
    holes.sort();
    let (mut best, mut from) = ((0, 0), CAR);
    for (a, b) in holes.into_iter().chain([(W - CAR, W - CAR)]) {
        if a - from > best.1 - best.0 {
            best = (from, a);
        }
        from = from.max(b);
    }
    (best.0 + best.1) / 2
}

/// Where the car should be for the next hole row or ramp ahead of `at`: whichever ends first.
fn safe_x(p: &Puzzle, at: i64) -> Option<i64> {
    let ramp = p
        .gaps
        .iter()
        .map(|g| (g.at + g.len + LAND, g.x + g.w / 2))
        .find(|&(end, _)| end > at);
    let next_row = p
        .holes
        .iter()
        .map(|h| h.at + h.len)
        .filter(|&e| e > at)
        .min();
    let free = next_row.map(|end| (end, widest_free(p, at, end)));
    [ramp, free]
        .into_iter()
        .flatten()
        .min_by_key(|&(end, _)| end)
        .map(|(_, x)| x)
}

impl Arcade for RampRoll {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let speed = held(s.speed, 200, 3_000);
        let max_speed = held(s.max_speed, speed, 4_000);
        let steer = held(s.steer, 400, 4_000);
        let gap_share = held(s.gap_share, 0, 100);
        // room between two stretches for the car to cross the whole road at the fastest
        let space = W * max_speed / (slide_step(steer) * 1_000 / TICK_MS) + 100;
        let need = max_speed * play_s + 2 * FIRST;
        let mut rng = Rng::new(part_seed(seed, "ramp_roll.road", 0));
        let (mut holes, mut gaps) = (Vec::new(), Vec::new());
        let mut at = FIRST;
        while at < need {
            if (rng.below(100) as i64) < gap_share {
                let len = rng.between(GAP_LEN.0, GAP_LEN.1);
                let lip = at + RAMP_LEN;
                gaps.push(Cut {
                    at: lip,
                    len,
                    x: rng.between(0, W - RAMP_W),
                    w: RAMP_W,
                });
                at = lip + len + LAND;
            } else {
                let len = rng.between(ROW_DEPTH.0, ROW_DEPTH.1);
                row(&mut rng, at, len, &mut holes);
                at += len;
            }
            at += space + rng.between(0, 500);
        }
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            speed,
            speed_up: held(s.speed_up, 0, 100),
            max_speed,
            steer,
            holes,
            gaps,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            dist: 0,
            x: W / 2,
            to: W / 2,
            jumps: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        let before = s.dist / 1_000;
        if !flying(p, before) {
            let step = slide_step(p.steer);
            s.x += (s.to - s.x).clamp(-step, step);
        }
        let speed = (p.speed + p.speed_up * ms / 1_000).min(p.max_speed);
        s.dist += speed * TICK_MS;
        let at = s.dist / 1_000;
        if let Some(g) = p.gaps.iter().find(|g| before < g.at && g.at <= at) {
            // the lip of a gap: on the ramp the car flies, off it the car drops
            if !(g.x..=g.x + g.w).contains(&s.x) {
                return Some("gap");
            }
            s.jumps += 1;
            s.to = s.x;
        } else if !flying(p, at)
            && p.holes
                .iter()
                .any(|h| h.at <= at && at < h.at + h.len && (h.x..h.x + h.w).contains(&s.x))
        {
            return Some("hole");
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 && !flying(p, s.dist / 1_000) {
            s.to = value.clamp(CAR, W - CAR);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // as soon as a stretch is passed: to the free stretch of the next row, or onto the next ramp
        let at = s.dist / 1_000;
        if flying(p, at) {
            return None;
        }
        let want = safe_x(p, at)?;
        (want != s.to).then_some(want)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"metres": s.dist / (METRE * 1_000), "jumps": s.jumps})
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        (0..1_000_000_000_000_000).contains(&s.dist)
            && s.jumps >= 0
            && (CAR..=W - CAR).contains(&s.x)
            && (CAR..=W - CAR).contains(&s.to)
    }
}
