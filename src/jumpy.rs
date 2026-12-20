//! Jumpy: the player bounces on its own from platform to platform, climbing; hold the left or right
//! side to steer, and off one side comes back on the other. A bounce is the same each time (up
//! about 357 units), so each platform must be near enough above the last: they come further apart,
//! narrower, and from a height some slide to and fro or crumble (a crumbling platform bounces the
//! player once, then it is gone). A platform is landed on when the player comes down on it, never
//! going up through it. The screen climbs with the player and never goes down: falling off its bottom
//! ends the game. The score is the height climbed. The input is 0 (none), 1 (left) or 2 (right).
//! Places are in units, a place in thousandths, a speed in units a second.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field the screen fits whole: it is `W` wide, wrapping, and `H` of the height shows.
pub const W: i64 = 1_000;
pub const H: i64 = 1_600;
/// Half the player's width: it lands when this near a platform's end.
pub const FOOT: i64 = 35;
/// The bounce's speed (units a second) and what gravity takes off it each tick (2,000 a second squared).
pub const BOUNCE: i64 = 1_200;
const G: i64 = 10;
/// The screen's bottom follows the player when it climbs past this far above it (units).
pub const HIGH: i64 = H / 2;
/// Where the screen's bottom starts, below the first platform (units).
const FLOOR: i64 = 200;
/// A metre is this many units.
pub const METRE: i64 = 100;
/// The platforms' kinds.
pub const SOLID: i64 = 0;
pub const MOVING: i64 = 1;
pub const CRUMBLING: i64 = 2;
/// The gap above a platform to the next level: at most `GAP_HI` plus a unit in `GAP_GROW` of the height,
/// never over `GAP_MAX` (a bounce reaches 357), at least half of that.
const GAP_HI: i64 = 180;
const GAP_GROW: i64 = 40;
const GAP_MAX: i64 = 300;
/// A level's platform is this far sideways of the last at most, and now and then a second one stands
/// at about the same height (this share, %).
const REACH: i64 = 200;
const EXTRA: usize = 30;
/// Platforms are this wide at the start (units), a unit narrower for each `NARROW` of height, down to `LEAST`.
const WIDE: i64 = 180;
const NARROW: i64 = 150;
const LEAST: i64 = 110;
/// A level moves from this height, with a chance a % for each `MOVING_RISE` of it (35% at most); a
/// level crumbles from this height the same way (25% at most).
const MOVING_FROM: i64 = 1_500;
const MOVING_RISE: i64 = 100;
const CRUMBLE_FROM: i64 = 3_000;
const CRUMBLE_RISE: i64 = 150;
/// A sliding platform goes this far either side of its place (units) and this fast (units a second).
const SLIDE: (i64, i64) = (50, 160);
const SLIDE_SPEED: (i64, i64) = (100, 200);
/// The most a platform can climb in a second, for the platforms laid (units).
const CLIMB: i64 = 400;
/// The computer looks this many ticks ahead (a bounce lasts 240), aims this far (units) inside a
/// platform's end, and stops steering once this near (units) its middle.
const FLIGHT: i64 = 260;
const SAFE: i64 = 25;
const STOP: i64 = 10;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// How fast the player moves sideways (units a second).
    pub steer: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            steer: 500,
        }
    }
}

/// A platform: its middle `x`, its top `y` (units, up from the first platform), its width and kind. A
/// sliding one goes to and fro `amp` either side of `x`, `speed` units a second, `phase` units into its
/// way at the play's start.
#[derive(Serialize, Deserialize, Clone)]
pub struct Plat {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub kind: i64,
    pub amp: i64,
    pub speed: i64,
    pub phase: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    /// How fast the player steers (units a second).
    pub steer: i64,
    /// The platforms from the bottom: the first is as wide as the field, and the rest come in order of
    /// height.
    pub plats: Vec<Plat>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The player's place across the field and up it: its feet (thousandths of a unit).
    pub x: i64,
    pub y: i64,
    /// Its speed up (units a second; down is below 0).
    pub vy: i64,
    /// The input held: 0 none, 1 left, 2 right.
    pub dir: i64,
    /// The screen's bottom: it only climbs.
    pub cam: i64,
    /// The highest the player has been.
    pub best: i64,
    /// The crumbling platforms already gone.
    pub gone: Vec<usize>,
}

pub struct Jumpy;

/// A platform's middle at `ms` on the play's clock (units).
pub fn plat_x(pl: &Plat, ms: i64) -> i64 {
    if pl.amp <= 0 {
        return pl.x;
    }
    let t = (pl.phase + pl.speed * ms / 1_000).rem_euclid(4 * pl.amp);
    pl.x + if t < 2 * pl.amp {
        t - pl.amp
    } else {
        3 * pl.amp - t
    }
}

/// Whether `x` is within `half` units of `middle` (both in thousandths) across the field, round the
/// back too.
fn near(x: i64, middle: i64, half: i64) -> bool {
    let d = (x - middle).abs();
    d.min(W * 1_000 - d) <= half * 1_000
}

/// A level's platform at (`x`, `y`): solid, or from a height sliding or crumbling by chance.
fn plat(rng: &mut Rng, x: i64, y: i64, w: i64) -> Plat {
    let roll = rng.below(100) as i64;
    let crumble = ((y - CRUMBLE_FROM) / CRUMBLE_RISE).clamp(0, 25);
    let moving = ((y - MOVING_FROM) / MOVING_RISE).clamp(0, 35);
    // a sliding platform needs room to slide
    let room = (x - w / 2).min(W - w / 2 - x);
    let mut pl = Plat {
        x,
        y,
        w,
        kind: SOLID,
        amp: 0,
        speed: 0,
        phase: 0,
    };
    if roll < crumble {
        pl.kind = CRUMBLING;
    } else if roll < crumble + moving && room >= SLIDE.0 {
        pl.kind = MOVING;
        pl.amp = rng.between(SLIDE.0, room.min(SLIDE.1));
        pl.speed = rng.between(SLIDE_SPEED.0, SLIDE_SPEED.1) + y / 100;
        pl.phase = rng.between(0, 4 * pl.amp - 1);
    }
    pl
}

impl Jumpy {
    /// The platform the player lands on in this tick, which it fell `from` (thousandths) to `s.y`: the
    /// highest one whose top it came down through, with its feet over it.
    fn landing(p: &Puzzle, s: &State, from: i64, ms: i64) -> Option<usize> {
        let lo = p.plats.partition_point(|pl| pl.y * 1_000 < s.y);
        let hi = p.plats.partition_point(|pl| pl.y * 1_000 <= from);
        (lo..hi).rev().find(|&i| {
            let pl = &p.plats[i];
            !s.gone.contains(&i) && near(s.x, plat_x(pl, ms) * 1_000, pl.w / 2 + FOOT)
        })
    }

    /// The input that heads for a platform `off` away (thousandths, above 0 to the right), given the
    /// one now held: it sets off once the platform is further than half its zone and keeps on until it
    /// is about over it (so a platform that slides doesn't make it flutter).
    fn head(dir: i64, off: i64, zone: i64) -> i64 {
        let band = if dir == 0 { zone / 2 } else { STOP * 1_000 };
        if off.abs() <= band {
            0
        } else if off > 0 {
            2
        } else {
            1
        }
    }

    /// The input for now: the bounce's way down is played out (it doesn't depend on the steering), and
    /// of the platforms it comes down through, the highest the player can reach in time, over its zone,
    /// is where it heads (a sliding one where it will be then). None in reach: the nearest.
    fn aim(p: &Puzzle, s: &State, ms: i64) -> i64 {
        let ring = W * 1_000;
        let reach = p.steer * TICK_MS;
        let (mut y, mut vy) = (s.y, s.vy);
        let mut nearest: Option<(i64, i64, i64)> = None;
        for k in 1..=FLIGHT {
            let from = y;
            vy -= G;
            y += vy * TICK_MS;
            if vy >= 0 {
                continue;
            }
            let lo = p.plats.partition_point(|pl| pl.y * 1_000 < y);
            let hi = p.plats.partition_point(|pl| pl.y * 1_000 <= from);
            for i in (lo..hi).rev() {
                if s.gone.contains(&i) {
                    continue;
                }
                let pl = &p.plats[i];
                let mut off = (plat_x(pl, ms + k * TICK_MS) * 1_000 - s.x).rem_euclid(ring);
                if off > ring / 2 {
                    off -= ring;
                }
                let zone = (pl.w / 2 + FOOT - SAFE) * 1_000;
                // how far short of its zone the player would be, going flat out
                let short = off.abs() - zone - k * reach;
                if short <= 0 {
                    return Self::head(s.dir, off, zone);
                }
                if nearest.is_none_or(|(least, _, _)| short < least) {
                    nearest = Some((short, off, zone));
                }
            }
        }
        nearest.map_or(0, |(_, off, zone)| Self::head(s.dir, off, zone))
    }
}

impl Arcade for Jumpy {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 120);
        let mut rng = Rng::new(part_seed(seed, "jumpy.plats", 0));
        // the first platform is the whole field, so the start is safe
        let mut plats = vec![Plat {
            x: W / 2,
            y: 0,
            w: W,
            kind: SOLID,
            amp: 0,
            speed: 0,
            phase: 0,
        }];
        // platforms enough for the highest climb in the play, and the screen above it
        let need = play_s * CLIMB + 2 * H;
        let (mut x, mut y) = (W / 2, 0);
        while y < need {
            let most = (GAP_HI + y / GAP_GROW).min(GAP_MAX);
            y += rng.between(most / 2, most);
            let w = (WIDE - y / NARROW).max(LEAST);
            x = (x + rng.between(-REACH, REACH)).clamp(w / 2, W - w / 2);
            plats.push(plat(&mut rng, x, y, w));
            // now and then another, about level with it
            if rng.below(100) < EXTRA {
                let other = rng.between(w / 2, W - w / 2);
                let up = rng.between(0, 20);
                plats.push(plat(&mut rng, other, y + up, w));
            }
        }
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            steer: held(s.steer, 300, 900),
            plats,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            x: W / 2 * 1_000,
            y: 0,
            vy: BOUNCE,
            dir: 0,
            cam: -FLOOR * 1_000,
            best: 0,
            gone: Vec::new(),
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        match s.dir {
            1 => s.x -= p.steer * TICK_MS,
            2 => s.x += p.steer * TICK_MS,
            _ => {}
        }
        s.x = s.x.rem_euclid(W * 1_000);
        let from = s.y;
        s.vy -= G;
        s.y += s.vy * TICK_MS;
        if s.vy < 0 {
            if let Some(i) = Self::landing(p, s, from, ms) {
                let pl = &p.plats[i];
                s.y = pl.y * 1_000;
                s.vy = BOUNCE;
                if pl.kind == CRUMBLING {
                    s.gone.push(i);
                }
            }
        }
        s.best = s.best.max(s.y);
        s.cam = s.cam.max(s.y - HIGH * 1_000);
        (s.y < s.cam).then_some("fall")
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if (0..=2).contains(&value) {
            s.dir = value;
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        let dir = Self::aim(p, s, ms);
        (dir != s.dir).then_some(dir)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"height": s.best / (METRE * 1_000)})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (0..W * 1_000).contains(&s.x)
            && s.vy.abs() <= 2 * BOUNCE
            && (0..=2).contains(&s.dir)
            && s.best >= 0
            && s.y.abs() < 1_000_000_000_000
            && s.cam.abs() < 1_000_000_000_000
            && s.gone.iter().all(|&i| i < p.plats.len())
            && p.plats.windows(2).all(|w| w[0].y <= w[1].y)
    }
}
