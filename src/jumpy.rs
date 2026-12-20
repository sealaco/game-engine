//! Jumpy: the player bounces on its own from platform to platform, climbing; hold the left or right
//! side to steer (it speeds up quickly, coasts a little when let go, and off one side comes back on the
//! other). A bounce is the same each time (up about 357 units), so each platform must be near enough
//! above the last: they come further apart, narrower, and from a height some slide to and fro or
//! crumble (a crumbling platform bounces the player once, then it is gone). Some platforms carry a
//! spring: coming down on it bounces much higher (about 900). Coins float between the platforms, a
//! column of them over each spring; touching one takes it. A platform is landed on when the player
//! comes down on it, never going up through it. The screen climbs with the player, easing after it,
//! and never goes down: falling off its bottom ends the game. The score is the height climbed and the
//! coins taken. The input is 0 (none), 1 (left) or 2 (right).
//! Places are in units, a place in thousandths, a speed in units a second.

use crate::arcade::{Arcade, TICK_MS, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field the screen fits whole: it is `W` wide, wrapping, and `H` of the height shows.
pub const W: i64 = 1_000;
pub const H: i64 = 1_600;
/// Half the player's width: it lands when this near a platform's end.
pub const FOOT: i64 = 35;
/// The bounce's speed (units a second) and what gravity takes off it each tick (2,000 a second squared);
/// a spring's bounce goes this much faster.
pub const BOUNCE: i64 = 1_200;
pub const SPRING: i64 = 1_900;
const G: i64 = 10;
/// The screen's bottom follows the player when it climbs past this far above it (units), easing after it.
pub const HIGH: i64 = H / 2;
const CAM_EASE: i64 = 12;
/// Where the screen's bottom starts, below the first platform (units).
const FLOOR: i64 = 200;
/// A metre is this many units.
pub const METRE: i64 = 100;
/// The platforms' kinds.
pub const SOLID: i64 = 0;
pub const MOVING: i64 = 1;
pub const CRUMBLING: i64 = 2;
/// A spring stands this tall on its platform, is landed on within this of its middle (units), and
/// comes on this share of the platforms (%) from this height on (never a crumbling one).
pub const SPRING_H: i64 = 30;
pub const SPRING_R: i64 = 55;
const SPRING_PCT: usize = 10;
const SPRING_FROM: i64 = 600;
/// A coin is taken when the player's middle is this near its middle (units).
pub const COIN_R: i64 = 70;
/// The coins: between two levels with this chance (%), a row of three with this one; over a spring a
/// column of three, from this far above it at this spacing (units).
const COIN_PCT: usize = 38;
const ROW_PCT: usize = 12;
const COLUMN: (i64, i64) = (250, 270);
/// The gap above a platform to the next level: at most `GAP_HI` plus a unit in `GAP_GROW` of the height,
/// never over `GAP_MAX` (a bounce reaches 357), at least 3/5 of that.
const GAP_HI: i64 = 190;
const GAP_GROW: i64 = 30;
const GAP_MAX: i64 = 300;
/// A level's platform is this far sideways of the last at most (`REACH.0` plus a unit in `REACH.1` of
/// the height, never over `REACH.2`), and now and then a second one stands at about the same height
/// (this share, %).
const REACH: (i64, i64, i64) = (130, 40, 230);
const EXTRA: usize = 30;
/// Platforms are this wide at the start (units), a unit narrower for each `NARROW` of height, down to `LEAST`.
const WIDE: i64 = 270;
const NARROW: i64 = 80;
const LEAST: i64 = 130;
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
const CLIMB: i64 = 500;
/// The ticks the player takes to get up to its top speed holding a side, and to stop letting go.
const SPEED_UP: i64 = 16;
const COAST: i64 = 40;
/// The computer looks this many ticks ahead (a spring's flight lasts 380), aims this far (units) inside
/// a platform's end, a spring's and a coin's touch, and stops steering once this near its target (units).
const FLIGHT: i64 = 460;
const SAFE: i64 = 25;
const SAFE_SPRING: i64 = 15;
const GRAB: i64 = 20;
const STOP: i64 = 6;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// How fast the player moves sideways at most (units a second).
    pub steer: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            steer: 600,
        }
    }
}

/// A platform: its middle `x`, its top `y` (units, up from the first platform), its width and kind. A
/// sliding one goes to and fro `amp` either side of `x`, `speed` units a second, `phase` units into its
/// way at the play's start. A spring stands on it `spring` units across from its middle, if it has one.
#[derive(Serialize, Deserialize, Clone)]
pub struct Plat {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub kind: i64,
    pub amp: i64,
    pub speed: i64,
    pub phase: i64,
    #[serde(default)]
    pub spring: Option<i64>,
}

/// A coin: its middle (units, up from the first platform).
#[derive(Serialize, Deserialize, Clone)]
pub struct Coin {
    pub x: i64,
    pub y: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    /// How fast the player steers at most (units a second).
    pub steer: i64,
    /// The platforms from the bottom: the first is as wide as the field, and the rest come in order of
    /// height.
    pub plats: Vec<Plat>,
    /// The coins, in order of height.
    #[serde(default)]
    pub coins: Vec<Coin>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The player's place across the field and up it: its feet (thousandths of a unit).
    pub x: i64,
    pub y: i64,
    /// Its speed sideways and up (units a second; left and down are below 0).
    pub vx: i64,
    pub vy: i64,
    /// The input held: 0 none, 1 left, 2 right.
    pub dir: i64,
    /// The screen's bottom: it only climbs.
    pub cam: i64,
    /// The highest the player has been.
    pub best: i64,
    /// The crumbling platforms already gone.
    pub gone: Vec<usize>,
    /// The coins taken (their numbers in the puzzle's) and how many.
    pub taken: Vec<usize>,
    pub coins: i64,
    /// The landings so far, the ones on a spring among them, and the platform of the last (-1: none yet).
    pub bounces: i64,
    pub springs: i64,
    pub last: i64,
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

/// A distance across the field (thousandths) as the shorter way round: above 0 to the right.
fn wrap(d: i64) -> i64 {
    let ring = W * 1_000;
    let d = d.rem_euclid(ring);
    if d > ring / 2 { d - ring } else { d }
}

/// Whether `x` is within `half` units of `middle` (both in thousandths) across the field, round the
/// back too.
fn near(x: i64, middle: i64, half: i64) -> bool {
    wrap(x - middle).abs() <= half * 1_000
}

/// The platforms' width at a height (units).
fn width_at(y: i64) -> i64 {
    (WIDE - y / NARROW).max(LEAST)
}

/// A level's platform at (`x`, `y`): solid, or from a height sliding or crumbling by chance, and now
/// and then with a spring.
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
        spring: None,
    };
    if roll < crumble {
        pl.kind = CRUMBLING;
    } else if roll < crumble + moving && room >= SLIDE.0 {
        pl.kind = MOVING;
        pl.amp = rng.between(SLIDE.0, room.min(SLIDE.1));
        pl.speed = rng.between(SLIDE_SPEED.0, SLIDE_SPEED.1) + y / 100;
        pl.phase = rng.between(0, 4 * pl.amp - 1);
    }
    // the spring's dice are thrown for every platform, so the platforms after it don't depend on it
    let spring = rng.below(100) < SPRING_PCT;
    let at = rng.between(-(w / 2 - 25), w / 2 - 25);
    if spring && pl.kind != CRUMBLING && y >= SPRING_FROM {
        pl.spring = Some(at);
    }
    pl
}

/// Whether a coin at (`x`, `y`) is clear of every platform near its height.
fn clear(plats: &[Plat], x: i64, y: i64) -> bool {
    let lo = plats.partition_point(|pl| pl.y < y - 45);
    let hi = plats.partition_point(|pl| pl.y <= y + 75);
    plats[lo..hi]
        .iter()
        .all(|pl| (x - pl.x).abs() >= pl.w / 2 + pl.amp + 45)
}

/// The coins laid from the seed: now and then one between two levels, on the way from the one to the
/// next, sometimes a row of three, and a column over each spring. `levels` are the main platforms' numbers.
fn lay_coins(seed: u64, plats: &[Plat], levels: &[usize]) -> Vec<Coin> {
    let mut rng = Rng::new(part_seed(seed, "jumpy.coins", 0));
    let mut coins = Vec::new();
    let put = |coins: &mut Vec<Coin>, x: i64, y: i64| {
        if (60..=W - 60).contains(&x) && clear(plats, x, y) {
            coins.push(Coin { x, y });
        }
    };
    for pair in levels.windows(2) {
        let (a, b) = (&plats[pair[0]], &plats[pair[1]]);
        let (lo, hi) = (a.y + 45, b.y - 70);
        // the dice are thrown for every level, so the coins after one don't depend on it
        let roll = rng.below(100);
        let row = rng.below(100) < ROW_PCT;
        let up = rng.between(lo, hi.max(lo));
        let jitter = rng.between(-110, 110);
        if roll >= COIN_PCT || hi < lo {
            continue;
        }
        let gap = (b.y - a.y).max(1);
        let x = a.x + (b.x - a.x) * (up - a.y) / gap + jitter;
        put(&mut coins, x, up);
        if row {
            put(&mut coins, x - 90, up);
            put(&mut coins, x + 90, up);
        }
    }
    for pl in plats {
        if let Some(at) = pl.spring {
            for k in 0..3 {
                put(
                    &mut coins,
                    pl.x + at,
                    pl.y + SPRING_H + COLUMN.0 + k * COLUMN.1,
                );
            }
        }
    }
    coins.sort_by_key(|c| (c.y, c.x));
    coins
}

impl Jumpy {
    /// What the player's speed sideways gains a tick holding a side, and loses a tick coasting (units
    /// a second).
    fn speed_up(p: &Puzzle) -> i64 {
        (p.steer / SPEED_UP).max(1)
    }

    fn coast(p: &Puzzle) -> i64 {
        (p.steer / COAST).max(1)
    }

    /// What the player's feet meet coming down from `from` to `to` (thousandths) at `x`: the highest
    /// platform top or spring top they pass through with the foot over it, as (the platform's number,
    /// the level, whether it is a spring's).
    fn meets(
        p: &Puzzle,
        gone: &[usize],
        x: i64,
        from: i64,
        to: i64,
        ms: i64,
    ) -> Option<(usize, i64, bool)> {
        let lo = p.plats.partition_point(|pl| (pl.y + SPRING_H) * 1_000 < to);
        let hi = p.plats.partition_point(|pl| pl.y * 1_000 <= from);
        let mut best: Option<(usize, i64, bool)> = None;
        for i in lo..hi.max(lo) {
            if gone.contains(&i) {
                continue;
            }
            let pl = &p.plats[i];
            let mid = plat_x(pl, ms);
            let mut hit = None;
            if let Some(at) = pl.spring {
                let level = (pl.y + SPRING_H) * 1_000;
                if (to..=from).contains(&level) && near(x, (mid + at) * 1_000, SPRING_R) {
                    hit = Some((i, level, true));
                }
            }
            if hit.is_none() {
                let level = pl.y * 1_000;
                if (to..=from).contains(&level) && near(x, mid * 1_000, pl.w / 2 + FOOT) {
                    hit = Some((i, level, false));
                }
            }
            if let Some(h) = hit {
                if best.is_none_or(|b| h.1 > b.1) {
                    best = Some(h);
                }
            }
        }
        best
    }

    /// The coins the player's middle touches now: taken.
    fn take(p: &Puzzle, s: &mut State) {
        let middle = s.y + FOOT * 1_000;
        let reach = COIN_R * 1_000;
        let lo = p.coins.partition_point(|c| c.y * 1_000 < middle - reach);
        let hi = p.coins.partition_point(|c| c.y * 1_000 <= middle + reach);
        for i in lo..hi {
            let c = &p.coins[i];
            let (dx, dy) = (wrap(c.x * 1_000 - s.x), c.y * 1_000 - middle);
            if dx * dx + dy * dy <= reach * reach && !s.taken.contains(&i) {
                s.taken.push(i);
                s.coins += 1;
            }
        }
    }

    /// The input that takes the player `off` across (thousandths, above 0 to the right) and stops it
    /// there: it holds a side until where it would coast to, let go now, is near enough, then lets go
    /// (or holds the other side if it would coast past).
    fn drive(p: &Puzzle, s: &State, off: i64, band: i64) -> i64 {
        let n = s.vx.abs() / Self::coast(p);
        let coasting = s.vx.signum() * TICK_MS * s.vx.abs() * (n + 1) / 2;
        let gap = off - coasting;
        if gap.abs() <= band {
            0
        } else if gap > 0 {
            2
        } else {
            1
        }
    }

    /// The input for now. The way down is played out (it doesn't depend on the steering) and of the
    /// platforms and springs it comes down through, the highest the player can reach in time, over its
    /// zone, is where it heads (a sliding platform where it will be then); on the way, the first coin
    /// it can take and still land is where it heads first. None in reach: the nearest platform. (A
    /// spring below the highest platform in reach is left: the way to it may come down on that platform.)
    fn aim(p: &Puzzle, s: &State, ms: i64) -> i64 {
        let top = p.steer * TICK_MS;
        // how far the player gets in `k` ticks, losing the ticks it takes to speed up
        let can = |k: i64| (top * k - top * SPEED_UP / 2).max(0);
        let mut path = [0i64; FLIGHT as usize + 1];
        path[0] = s.y;
        let (mut y, mut vy) = (s.y, s.vy);
        // the platform to land on: (the tick, across, its zone, whether a spring)
        let mut land: Option<(i64, i64, i64, bool)> = None;
        let mut nearest: Option<(i64, i64, i64)> = None;
        for k in 1..=FLIGHT {
            let from = y;
            vy -= G;
            y += vy * TICK_MS;
            path[k as usize] = y;
            if land.is_some() {
                break;
            }
            if vy >= 0 {
                continue;
            }
            let lo = p.plats.partition_point(|pl| (pl.y + SPRING_H) * 1_000 < y);
            let hi = p.plats.partition_point(|pl| pl.y * 1_000 <= from);
            for i in (lo..hi.max(lo)).rev() {
                if s.gone.contains(&i) {
                    continue;
                }
                let pl = &p.plats[i];
                let mid = plat_x(pl, ms + k * TICK_MS) * 1_000;
                // its spring, then its own top: (the level, across, the zone, a spring)
                let tries = [
                    pl.spring.map(|at| {
                        (
                            (pl.y + SPRING_H) * 1_000,
                            mid + at * 1_000,
                            (SPRING_R - SAFE_SPRING) * 1_000,
                            true,
                        )
                    }),
                    Some((pl.y * 1_000, mid, (pl.w / 2 + FOOT - SAFE) * 1_000, false)),
                ];
                for (level, at, zone, spring) in tries.into_iter().flatten() {
                    if !(y..=from).contains(&level) {
                        continue;
                    }
                    let off = wrap(at - s.x);
                    // how far short of its zone the player would be, going flat out
                    let short = off.abs() - zone - can(k);
                    if short <= 0 {
                        // the first in reach (the highest)
                        if land.is_none() {
                            land = Some((k, off, zone, spring));
                        }
                    } else if land.is_none() && nearest.is_none_or(|(least, _, _)| short < least) {
                        nearest = Some((short, off, zone));
                    }
                }
            }
        }
        let Some((k_land, off_land, zone_land, _)) = land else {
            return nearest.map_or(0, |(_, off, zone)| {
                Self::drive(p, s, off, (zone / 3).max(STOP * 1_000))
            });
        };
        // a coin on the way: in its touch at some tick before the landing, within the player's reach,
        // and the landing still within reach of the coin
        let reach = COIN_R * 1_000;
        for k in 1..k_land {
            let middle = path[k as usize] + FOOT * 1_000;
            let lo = p.coins.partition_point(|c| c.y * 1_000 < middle - reach);
            let hi = p.coins.partition_point(|c| c.y * 1_000 <= middle + reach);
            for i in lo..hi {
                if s.taken.contains(&i) {
                    continue;
                }
                let c = &p.coins[i];
                let dy = c.y * 1_000 - middle;
                let half = isqrt(reach * reach - dy * dy) - GRAB * 1_000;
                if half <= 0 {
                    continue;
                }
                let off = wrap(c.x * 1_000 - s.x);
                if off.abs() - half > can(k) * 4 / 5 {
                    continue;
                }
                if wrap(off_land - off).abs() - zone_land > can(k_land - k) * 4 / 5 {
                    continue;
                }
                return Self::drive(p, s, off, (half / 3).max(STOP * 1_000));
            }
        }
        Self::drive(p, s, off_land, (zone_land / 3).max(STOP * 1_000))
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
            spring: None,
        }];
        let mut levels = vec![0];
        // platforms enough for the highest climb in the play, and the screen above it
        let need = play_s * CLIMB + 2 * H;
        let (mut x, mut y) = (W / 2, 0);
        while y < need {
            let most = (GAP_HI + y / GAP_GROW).min(GAP_MAX);
            y += rng.between(most * 3 / 5, most);
            let w = width_at(y);
            let reach = (REACH.0 + y / REACH.1).min(REACH.2);
            x = (x + rng.between(-reach, reach)).clamp(w / 2, W - w / 2);
            levels.push(plats.len());
            plats.push(plat(&mut rng, x, y, w));
            // now and then another, about level with it
            if rng.below(100) < EXTRA {
                let other = rng.between(w / 2, W - w / 2);
                let up = rng.between(0, 20);
                plats.push(plat(&mut rng, other, y + up, w));
            }
        }
        let coins = lay_coins(seed, &plats, &levels);
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            steer: held(s.steer, 300, 900),
            plats,
            coins,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            x: W / 2 * 1_000,
            y: 0,
            vx: 0,
            vy: BOUNCE,
            dir: 0,
            cam: -FLOOR * 1_000,
            best: 0,
            gone: Vec::new(),
            taken: Vec::new(),
            coins: 0,
            bounces: 0,
            springs: 0,
            last: -1,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        // sideways: up to the speed of the side held, or down to a stop when none is
        let (want, rate) = match s.dir {
            1 => (-p.steer, Self::speed_up(p)),
            2 => (p.steer, Self::speed_up(p)),
            _ => (0, Self::coast(p)),
        };
        s.vx += (want - s.vx).clamp(-rate, rate);
        s.x = (s.x + s.vx * TICK_MS).rem_euclid(W * 1_000);
        let from = s.y;
        s.vy -= G;
        s.y += s.vy * TICK_MS;
        if s.vy < 0 {
            if let Some((i, level, spring)) = Self::meets(p, &s.gone, s.x, from, s.y, ms) {
                s.y = level;
                s.vy = if spring { SPRING } else { BOUNCE };
                s.bounces += 1;
                s.springs += i64::from(spring);
                s.last = i as i64;
                if !spring && p.plats[i].kind == CRUMBLING {
                    s.gone.push(i);
                }
            }
        }
        Self::take(p, s);
        s.best = s.best.max(s.y);
        s.cam += (s.y - HIGH * 1_000 - s.cam).max(0) / CAM_EASE;
        // off the bottom: the player's top is under the screen
        (s.y + 2 * FOOT * 1_000 < s.cam).then_some("fall")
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
        json!({"height": s.best / (METRE * 1_000), "coins": s.coins})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        (0..W * 1_000).contains(&s.x)
            && s.vx.abs() <= p.steer
            && s.vy.abs() <= 2 * SPRING
            && (0..=2).contains(&s.dir)
            && s.best >= 0
            && s.y.abs() < 1_000_000_000_000
            && s.cam.abs() < 1_000_000_000_000
            && s.gone.iter().all(|&i| i < p.plats.len())
            && s.taken.iter().all(|&i| i < p.coins.len())
            && s.coins == s.taken.len() as i64
            && (0..=p.plats.len() as i64).contains(&(s.last + 1))
            && s.bounces >= 0
            && (0..=s.bounces).contains(&s.springs)
            && p.plats.windows(2).all(|w| w[0].y <= w[1].y)
            && p.coins.windows(2).all(|w| w[0].y <= w[1].y)
    }
}
