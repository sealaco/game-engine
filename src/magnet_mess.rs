//! Magnet Mess: drag your magnet about the field, a chain of nuts trailing it, and keep it away from
//! the rival magnets, which drift and chase (more of them, and faster, as the time goes) and rip nuts
//! off: one touching the chain tears away every nut from that point to the chain's end, one touching
//! the magnet itself a single nut. When the play is over the nuts left are the score; none left ends
//! it. A rival that has just come in or ripped is harmless for a second. The magnet's place is the
//! input: `value` is `x + y × 10,000` in the field's units (10,000 × 12,000); the magnet goes there at
//! its own pace and each nut follows the one before, like a rope. A rival's pace is in units a tick.

use crate::arcade::{Arcade, TICK_MS, aim, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 10_000;
pub const H: i64 = 12_000;
/// The radii of the magnet, a nut and a rival, and how far apart the nuts hang.
pub const MAGNET_R: i64 = 300;
pub const NUT_R: i64 = 120;
pub const RIVAL_R: i64 = 400;
pub const LINK: i64 = 220;
/// The input's number: `x + y × STEER`.
pub const STEER: i64 = 10_000;
/// Where the magnet starts, the chain hanging down from it.
const START: (i64, i64) = (5_000, 5_000);
/// The magnet's pace: units a tick (10,000 a second).
const MAGNET_STEP: i64 = 50;
/// Ticks a rival is harmless for after it comes in or rips (a second).
pub const COOL_TICKS: i64 = 200;
/// A rival turns toward the magnet by one unit of its way every this many ticks.
const TURN_EVERY: i64 = 8;
/// The most rivals a play has.
const MOST_RIVALS: i64 = 8;
/// A rival comes in this far inside the field's edge.
const EDGE: i64 = RIVAL_R;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    pub nuts: i64,
    /// Rivals at the start, and one more every `more_s` seconds.
    pub rivals: i64,
    pub more_s: i64,
    /// A rival's speed at the start, what each second adds and its top (units a second).
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 30,
            nuts: 20,
            rivals: 2,
            more_s: 10,
            speed: 1_200,
            speed_up: 60,
            max_speed: 3_000,
        }
    }
}

/// A rival's way in: when, where on the field's edge, and the way it sets off.
#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub at_ms: i64,
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    /// The nuts at the start.
    pub nuts: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The rivals, in the order they come in.
    pub rivals: Vec<Entry>,
}

/// A rival in play: its place, its way (units a tick) and the ticks it is still harmless for.
#[derive(Serialize, Deserialize, Clone)]
pub struct Rival {
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    pub cool: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The magnet's place and where it is going.
    pub x: i64,
    pub y: i64,
    pub to_x: i64,
    pub to_y: i64,
    /// The chain's nuts, the one by the magnet first.
    pub nuts: Vec<(i64, i64)>,
    pub lost: i64,
    pub rivals: Vec<Rival>,
}

pub struct MagnetMess;

/// A rival's pace at `ms`: units a tick.
fn pace(p: &Puzzle, ms: i64) -> i64 {
    ((p.speed + p.speed_up * ms / 1_000).min(p.max_speed) * TICK_MS / 1_000).max(1)
}

/// The rivals that come in by `ms` join the play.
fn bring_in(p: &Puzzle, s: &mut State, ms: i64) {
    while let Some(e) = p.rivals.get(s.rivals.len()).filter(|e| e.at_ms <= ms) {
        s.rivals.push(Rival {
            x: e.x,
            y: e.y,
            vx: e.vx,
            vy: e.vy,
            cool: COOL_TICKS,
        });
    }
}

// What the computer tries: staying put, or a straight run in each of sixteen directions (thousandths),
// played out on a copy of the game for `HORIZON` ticks.
const RUNS: [(i64, i64); 17] = [
    (0, 0),
    (1_000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1_000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1_000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1_000),
    (383, -924),
    (707, -707),
    (924, -383),
];
/// How far ahead a run is aimed (units), how long it is played out (ticks), how often the room is
/// measured in it (ticks) and how often the computer chooses again (ticks).
const REACH: i64 = 8_000;
const HORIZON: i64 = 200;
const SAMPLE: i64 = 10;
const DECIDE: i64 = 20;
/// The most room that counts (squared units), and what a lost nut weighs against it.
const ENOUGH: i64 = 25_000_000;
const LOSS: i64 = 1_000_000_000;

impl MagnetMess {
    /// The least room (the squared gap, below 0 touching) any rival has from the magnet or a nut.
    fn room(s: &State) -> i64 {
        let mut room = ENOUGH;
        for r in &s.rivals {
            let gap =
                |x: i64, y: i64, reach: i64| (r.x - x).pow(2) + (r.y - y).pow(2) - reach.pow(2);
            room = room.min(gap(s.x, s.y, RIVAL_R + MAGNET_R));
            for &(x, y) in &s.nuts {
                room = room.min(gap(x, y, RIVAL_R + NUT_R));
            }
        }
        room
    }

    /// How the play goes on if the magnet is sent to `value` now, played out: the nuts it loses weigh
    /// most, then the least room the rivals leave, then keeping to the field's middle.
    fn outlook(p: &Puzzle, s: &State, value: i64, ms: i64) -> i64 {
        let mut then = s.clone();
        Self::input(p, &mut then, value, ms);
        let mut room = ENOUGH;
        for k in 1..=HORIZON {
            Self::tick(p, &mut then, ms + k * TICK_MS);
            if k % SAMPLE == 0 {
                room = room.min(Self::room(&then));
            }
        }
        let middle = (then.x - W / 2).pow(2) + (then.y - H / 2).pow(2);
        room - (then.lost - s.lost) * LOSS - middle / 8
    }
}

impl Arcade for MagnetMess {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 120);
        let first = held(s.rivals, 1, 6);
        let more_s = held(s.more_s, 1, 60);
        let speed = held(s.speed, 200, 6_000);
        let mut p = Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            nuts: held(s.nuts, 3, 25),
            speed,
            speed_up: held(s.speed_up, 0, 500),
            max_speed: held(s.max_speed, speed, 8_000),
            rivals: Vec::new(),
        };
        let mut rng = Rng::new(part_seed(seed, "magnet_mess.rivals", 0));
        let count = (first + (play_s - 1) / more_s).min(MOST_RIVALS);
        for i in 0..count {
            let at_ms = (i - first + 1).max(0) * more_s * 1_000;
            let (x, y) = match rng.below(4) {
                0 => (rng.between(EDGE, W - EDGE), EDGE),
                1 => (W - EDGE, rng.between(EDGE, H - EDGE)),
                2 => (rng.between(EDGE, W - EDGE), H - EDGE),
                _ => (EDGE, rng.between(EDGE, H - EDGE)),
            };
            // it sets off for somewhere inside the field
            let (tx, ty) = (rng.between(2_000, 8_000), rng.between(2_500, 9_500));
            let (vx, vy) = aim(tx - x, ty - y, pace(&p, at_ms));
            p.rivals.push(Entry {
                at_ms,
                x,
                y,
                vx,
                vy,
            });
        }
        p
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut s = State {
            x: START.0,
            y: START.1,
            to_x: START.0,
            to_y: START.1,
            nuts: (1..=p.nuts)
                .map(|k| (START.0, START.1 + k * LINK))
                .collect(),
            lost: 0,
            rivals: Vec::new(),
        };
        bring_in(p, &mut s, 0);
        s
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        bring_in(p, s, ms);
        // the magnet goes where it was sent, each nut follows the one before, a link behind it
        let (dx, dy) = (s.to_x - s.x, s.to_y - s.y);
        if dx * dx + dy * dy <= MAGNET_STEP * MAGNET_STEP {
            (s.x, s.y) = (s.to_x, s.to_y);
        } else {
            let (mx, my) = aim(dx, dy, MAGNET_STEP);
            s.x += mx;
            s.y += my;
        }
        let mut lead = (s.x, s.y);
        for nut in s.nuts.iter_mut() {
            let (dx, dy) = (nut.0 - lead.0, nut.1 - lead.1);
            let d2 = dx * dx + dy * dy;
            if d2 > LINK * LINK {
                let d = d2.isqrt();
                *nut = (lead.0 + dx * LINK / d, lead.1 + dy * LINK / d);
            }
            lead = *nut;
        }
        // the rivals bear toward the magnet, a little at a time, and rip what they touch
        let rate = pace(p, ms);
        let turn = (ms / TICK_MS) % TURN_EVERY == 0;
        for r in s.rivals.iter_mut() {
            if turn {
                let (wx, wy) = aim(s.x - r.x, s.y - r.y, rate);
                r.vx += (wx - r.vx).clamp(-1, 1);
                r.vy += (wy - r.vy).clamp(-1, 1);
            }
            r.x += r.vx;
            r.y += r.vy;
            if r.x < 0 {
                (r.x, r.vx) = (-r.x, r.vx.abs());
            }
            if r.x > W {
                (r.x, r.vx) = (2 * W - r.x, -r.vx.abs());
            }
            if r.y < 0 {
                (r.y, r.vy) = (-r.y, r.vy.abs());
            }
            if r.y > H {
                (r.y, r.vy) = (2 * H - r.y, -r.vy.abs());
            }
            if r.cool > 0 {
                r.cool -= 1;
                continue;
            }
            let touch =
                |x: i64, y: i64, reach: i64| (r.x - x).pow(2) + (r.y - y).pow(2) < reach.pow(2);
            let (from, at) = if touch(s.x, s.y, RIVAL_R + MAGNET_R) {
                (s.nuts.len().saturating_sub(1), (s.x, s.y))
            } else if let Some(k) = s
                .nuts
                .iter()
                .position(|&(x, y)| touch(x, y, RIVAL_R + NUT_R))
            {
                (k, s.nuts[k])
            } else {
                continue;
            };
            s.lost += (s.nuts.len() - from) as i64;
            s.nuts.truncate(from);
            // it bounces off, harmless for a while
            r.cool = COOL_TICKS;
            (r.vx, r.vy) = aim(r.x - at.0, r.y - at.1, 2 * rate);
        }
        s.nuts.is_empty().then_some("bare")
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.to_x = (value % STEER).clamp(MAGNET_R, W - MAGNET_R);
            s.to_y = (value / STEER).clamp(MAGNET_R, H - MAGNET_R);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // every so often: of a straight run each way, the one that goes best over the next second
        // (played out on a copy of the game), as the magnet's new place
        if (ms / TICK_MS) % DECIDE != 0 {
            return None;
        }
        let mut best: Option<(i64, i64)> = None;
        for (dx, dy) in RUNS {
            let to_x = (s.x + dx * REACH / 1_000).clamp(MAGNET_R, W - MAGNET_R);
            let to_y = (s.y + dy * REACH / 1_000).clamp(MAGNET_R, H - MAGNET_R);
            let value = to_x + to_y * STEER;
            let score = Self::outlook(p, s, value, ms);
            if best.is_none_or(|(b, _)| score > b) {
                best = Some((score, value));
            }
        }
        let (_, value) = best?;
        (value != s.to_x + s.to_y * STEER).then_some(value)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"nuts": s.nuts.len(), "lost": s.lost})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        let inside = |x: i64, y: i64| (-W..=2 * W).contains(&x) && (-H..=2 * H).contains(&y);
        s.rivals.len() <= p.rivals.len()
            && s.nuts.len() <= 64
            && inside(s.x, s.y)
            && inside(s.to_x, s.to_y)
            && s.nuts.iter().all(|&(x, y)| inside(x, y))
            && s.rivals
                .iter()
                .all(|r| inside(r.x, r.y) && r.vx.abs() <= W && r.vy.abs() <= W && r.cool >= 0)
    }
}
