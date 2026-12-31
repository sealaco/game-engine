//! Sky Crane: a floor swings from a crane's rope over a tower; tap to let it fall. It lands where the tower's top is
//! by then: right on it (`perfect`) it steadies the tower, a little off it makes the tower sway more, and with its
//! middle past the edge it falls away and costs a life. `streak` perfect floors in a row give a life back and still
//! the tower. The swing and the sway grow with the tower. Three floors lost end the game.
//! Places across are in thousandths of a unit (the field shows 1,000 units), the tower's base in the middle.
//!
//! A LEVEL (`settings.level` 1 to `LEVELS`, `levels.rs`) is a tower of `goal` floors to build with at most `drops` blocks, the
//! same everywhere (the seed is not read). A miss costs only its block: there are no lives. Reaching the goal, with the top floor
//! landed, ends the run `clear`; no blocks left ends it `out`. `stars` are the most blocks used (`State::used`) for three and two
//! stars. A level may bring: blocks in a set order, each plain, wide, thin, heavy or golden (`blocks`: a wide or thin floor makes
//! the tower's top a wider or narrower mark for the next block; a heavy one sways the tower more; a golden one must land within
//! `gold` units of the top's middle or it falls away); an uneven swing (`uneven`); wind (`wind`) that pushes a falling block
//! sideways; a base off the middle or narrow, and floors already built on it, some leaning (`base_x`, `base_w`, `start`);
//! a bird (`bird`) crossing the field, that knocks off a block falling through its lane. Level 0 is the endless game.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod levels;

/// The levels' number.
pub const LEVELS: usize = levels::ALL.len();

/// The base's middle, and a floor's width.
const MIDDLE: i64 = 500_000;
pub const FLOOR: i64 = 200_000;
/// A whole swing (`wave`), and its most.
const TURN: i64 = 4_000_000;
const TOP: i64 = 1_000_000;
/// A drop takes this many ticks, and a lost floor this many more to fall out of sight.
pub const FALL: i64 = 90;
const LOST: i64 = 150;
/// The tower's sway: its turn (ms), what a crooked floor adds (% of how far off it is) and its most.
const SWAY_MS: i64 = 3_400;
const LEAN_PCT: i64 = 22;
const MAX_LEAN: i64 = 95_000;
/// The kinds of block (`State::kind`), each with the letter a level's `blocks` writes it with and its width.
pub const PLAIN: i64 = 0;
pub const HEAVY: i64 = 3;
pub const GOLD: i64 = 4;
pub const KINDS: [(char, i64); 5] = [('n', FLOOR), ('w', 300_000), ('t', 130_000), ('h', FLOOR), ('g', FLOOR)];
/// What a heavy floor adds to the tower's sway.
const HEAVY_LEAN: i64 = 45_000;
/// A bird crosses from `BIRD_FROM` to `BIRD_TO` (places across, outside the field), and knocks off a block falling through its lane
/// (the falling ticks `LANE`) when its middle is this near the block's.
const BIRD_FROM: i64 = -150_000;
const BIRD_TO: i64 = 1_150_000;
pub const LANE: (i64, i64) = (35, 65);
const BIRD_HIT: i64 = 140_000;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s).
    pub play_s: i64,
    pub lives: i64,
    /// A drop this close (units) to the tower's top is perfect.
    pub perfect: i64,
    /// This many perfect floors in a row give a life back.
    pub streak: i64,
    /// How long a swing there and back takes at first, how much less with each floor, and its least (ms).
    pub swing_ms: i64,
    pub quicker_ms: i64,
    pub min_swing_ms: i64,
    /// 0 (the endless game) or a level, 1 to `LEVELS`.
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 3_600,
            lives: 3,
            perfect: 16,
            streak: 5,
            swing_ms: 2_900,
            quicker_ms: 24,
            min_swing_ms: 1_050,
            level: 0,
        }
    }
}

/// A bird crossing the field: its speed (places a tick, below 0 flying left), how long it is away between two crossings and
/// where in them the play's clock 0 is (ms).
#[derive(Serialize, Deserialize, Clone)]
pub struct Bird {
    pub speed: i64,
    pub gap_ms: i64,
    pub phase_ms: i64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub lives: i64,
    pub perfect: i64,
    pub streak: i64,
    pub swing_ms: i64,
    pub quicker_ms: i64,
    pub min_swing_ms: i64,
    /// A level (the seed is not read: the same everywhere), its goal in floors, the blocks it gives, and the most blocks used for
    /// three stars and for two. All are left out for the endless game.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub goal: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub drops: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
    /// The blocks in order, one `KINDS` letter each, over and over.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub blocks: String,
    /// How near (units) to the top's middle a golden floor must land.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold: i64,
    /// How much quicker (%) the swing goes on its right side than on its left (a level's `uneven`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub uneven: i64,
    /// The wind: places a falling block is pushed a tick (below 0 to the left).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wind: i64,
    /// The base: how far off the middle its middle is, and how wide it is (0: not a level).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub base_x: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub base_w: i64,
    /// Floors already built on the base, bottom first: each one's middle off the base's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bird: Option<Bird>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// Each floor's middle on the tower standing still, the base first.
    pub floors: Vec<i64>,
    /// The floor on the rope or falling: its middle.
    pub x: i64,
    /// How far the rope is in its swing (`TURN` a whole one), and what it swings about.
    pub swing: i64,
    pub about: i64,
    /// Ticks since it was let go (0: on the rope).
    pub falling: i64,
    /// Ticks before the next floor is on the rope.
    pub wait: i64,
    /// How far the tower's top sways, where it is in its sway, and how far off that puts it now.
    pub lean: i64,
    pub sway: i64,
    pub off: i64,
    pub lives: i64,
    pub perfects: i64,
    pub streak: i64,
    pub best_streak: i64,
    /// The lives given back.
    pub saved: i64,
    /// The floor lost last: its middle, and the play's ms.
    pub lost_x: i64,
    pub lost_ms: i64,
    /// The play's ms the last floor landed at.
    pub landed_ms: i64,
    /// The blocks let go.
    #[serde(default)]
    pub used: i64,
    /// A level's kind of block on the rope or falling, and of each floor, the base first (a level only).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub kind: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<i64>,
    /// The falling tick a lost block was knocked off by a bird at (0: it fell off the tower at its landing).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lost_at: i64,
    /// Where the bird is (a level with one, while it crosses the field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bird: Option<i64>,
}

pub struct SkyCrane;

/// A swing at `at` (of `TURN`): 0, up to `TOP`, back through 0 to `-TOP`; near enough a sine, in whole numbers.
fn wave(at: i64) -> i64 {
    let half = TURN / 2;
    let h = at % half;
    let y = h * (half - h) / TOP;
    if at % TURN < half { y } else { -y }
}

fn height(g: &State) -> i64 {
    g.floors.len() as i64 - 1
}

/// How far to either side the rope swings.
fn reach(g: &State) -> i64 {
    (240 + 2 * height(g)).min(330) * 1_000
}

/// The rope's swing in a tick (of `TURN`) from `at` in it: an uneven swing hurries on the first half (the right side) and lingers on the other.
fn pace(p: &Puzzle, g: &State, at: i64) -> i64 {
    let even = TURN * TICK_MS / (p.swing_ms - p.quicker_ms * height(g)).max(p.min_swing_ms);
    even * (if at < TURN / 2 { 100 + p.uneven } else { 100 - p.uneven }) / 100
}

const SWAY: i64 = TURN * TICK_MS / SWAY_MS;

/// Where the tower's top is `ticks` from now.
fn top_in(g: &State, ticks: i64) -> i64 {
    g.floors[g.floors.len() - 1] + g.lean * (wave(g.sway + SWAY * ticks) / 1_000) / 1_000
}

/// The rope's middle plus how far it swings at `at` in its swing.
fn rope_x(g: &State, at: i64) -> i64 {
    g.about + reach(g) * (wave(at) / 1_000) / 1_000
}

/// How wide the tower's top is.
fn top_width(p: &Puzzle, g: &State) -> i64 {
    match g.kinds.last() {
        _ if p.level == 0 => FLOOR,
        Some(&kind) if g.kinds.len() > 1 => KINDS.get(kind as usize).map_or(FLOOR, |k| k.1),
        _ => p.base_w,
    }
}

/// The kind of the level's block number `n` (from 0).
fn kind_at(p: &Puzzle, n: i64) -> i64 {
    let blocks = p.blocks.as_bytes();
    let letter = blocks.get(n as usize % blocks.len().max(1)).copied().unwrap_or(b'n');
    KINDS.iter().position(|k| k.0 as u8 == letter).unwrap_or(PLAIN as usize) as i64
}

/// Where the bird is at the play's `ms`: its crossing then its time away, over and over; None while it is away.
pub fn bird_at(b: &Bird, ms: i64) -> Option<i64> {
    let crossing = (BIRD_TO - BIRD_FROM) / b.speed.abs().max(1);
    let t = ((ms + b.phase_ms) / TICK_MS).rem_euclid(crossing + b.gap_ms / TICK_MS);
    let from = if b.speed > 0 { BIRD_FROM } else { BIRD_TO };
    (t < crossing).then(|| from + b.speed * t)
}

/// A new floor on the rope, somewhere in its swing.
fn hang(p: &Puzzle, g: &mut State) {
    let (seed, n) = match p.level {
        0 => (p.seed, g.floors.len() as u64 * 8 + (p.lives - g.lives).max(0) as u64),
        level => (level as u64, g.used as u64),
    };
    let mut rng = Rng::new(part_seed(seed, "sky_crane.floor", n));
    g.swing = rng.between(0, 1) * (TURN / 2) + TURN / 4;
    g.about = g.floors[g.floors.len() - 1];
    g.falling = 0;
    g.kind = if p.level > 0 { kind_at(p, g.used) } else { PLAIN };
    g.x = rope_x(g, g.swing);
}

/// A floor lost at falling tick `at` (0: at its landing): it costs a life in the endless game, only the block in a level.
fn lose(p: &Puzzle, g: &mut State, ms: i64, at: i64) {
    if p.level == 0 {
        g.lives -= 1;
    }
    g.streak = 0;
    g.lost_x = g.x;
    g.lost_ms = ms;
    g.lost_at = at;
    g.wait = LOST;
}

/// Why the play ends once a floor has landed or been lost, if it does.
fn over(p: &Puzzle, g: &State) -> Option<&'static str> {
    match p.level {
        0 => (g.lives == 0).then_some("lives"),
        _ if height(g) >= p.goal => Some("clear"),
        _ => (g.used >= p.drops).then_some("out"),
    }
}

/// Where a block let go `ahead` ticks from now lands against the tower's top (its miss), or None when a bird would knock it off.
fn aim(p: &Puzzle, g: &State, ms: i64, ahead: i64) -> Option<i64> {
    let mut swing = g.swing;
    for _ in 0..ahead {
        swing = (swing + pace(p, g, swing)) % TURN;
    }
    let x = rope_x(g, swing);
    let knocked = p.bird.as_ref().is_some_and(|b| {
        (LANE.0..=LANE.1).any(|f| bird_at(b, ms + (ahead + f - 1) * TICK_MS).is_some_and(|bx| (bx - (x + p.wind * (f - 1))).abs() < BIRD_HIT))
    });
    (!knocked).then(|| x + p.wind * (FALL - 1) - top_in(g, ahead + FALL))
}

impl Arcade for SkyCrane {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let least = held(s.min_swing_ms, 500, 10_000);
        let play_s = held(s.play_s, 10, 100_000);
        let n = held(s.level, 0, LEVELS as i64);
        match levels::ALL.get((n as usize).wrapping_sub(1)) {
            Some(level) => level.puzzle(n, seed, play_s),
            None => Puzzle {
                seed,
                play_s,
                lives: held(s.lives, 1, 9),
                perfect: held(s.perfect, 1, 80),
                streak: held(s.streak, 1, 100),
                swing_ms: held(s.swing_ms, least, 10_000),
                quicker_ms: held(s.quicker_ms, 0, 500),
                min_swing_ms: least,
                ..Puzzle::default()
            },
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let base = MIDDLE + p.base_x;
        let mut g = State {
            floors: vec![base],
            x: MIDDLE,
            swing: 0,
            about: MIDDLE,
            falling: 0,
            wait: 0,
            lean: 0,
            sway: 0,
            off: 0,
            lives: p.lives,
            perfects: 0,
            streak: 0,
            best_streak: 0,
            saved: 0,
            lost_x: 0,
            lost_ms: -1,
            landed_ms: -1,
            used: 0,
            kind: PLAIN,
            kinds: vec![],
            lost_at: 0,
            bird: p.bird.as_ref().and_then(|b| bird_at(b, 0)),
        };
        if p.level > 0 {
            g.floors.extend(p.start.iter().map(|off| base + off));
            g.kinds = vec![PLAIN; g.floors.len()];
        }
        hang(p, &mut g);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        g.sway = (g.sway + SWAY) % TURN;
        g.bird = p.bird.as_ref().and_then(|b| bird_at(b, ms));
        let top = top_in(g, 0);
        g.off = top - g.floors[g.floors.len() - 1];
        if g.wait > 0 {
            g.wait -= 1;
            if g.wait == 0 {
                if let Some(why) = over(p, g) {
                    return Some(why);
                }
                hang(p, g);
            }
            return None;
        }
        if g.falling == 0 {
            g.swing = (g.swing + pace(p, g, g.swing)) % TURN;
            g.x = rope_x(g, g.swing);
            return None;
        }
        g.falling += 1;
        if g.falling <= FALL {
            g.x += p.wind;
            let in_lane = (LANE.0..=LANE.1).contains(&g.falling);
            if in_lane && g.bird.is_some_and(|b| (b - g.x).abs() < BIRD_HIT) {
                lose(p, g, ms, g.falling);
            }
            return None;
        }
        let miss = g.x - top;
        // a golden floor must be put nearly right
        let most = match g.kind {
            GOLD => (top_width(p, g) / 2).min(p.gold * 1_000),
            _ => top_width(p, g) / 2,
        };
        if miss.abs() > most {
            lose(p, g, ms, 0);
            return None;
        }
        let below = g.floors[g.floors.len() - 1];
        g.landed_ms = ms;
        if miss.abs() <= p.perfect * 1_000 {
            g.floors.push(below);
            g.perfects += 1;
            g.streak += 1;
            g.best_streak = g.best_streak.max(g.streak);
            g.lean = g.lean * 80 / 100;
            if g.streak % p.streak == 0 {
                g.lean = 0;
                if g.lives < p.lives {
                    g.lives += 1;
                    g.saved += 1;
                }
            }
        } else {
            g.floors.push(below + miss);
            g.streak = 0;
            g.lean += miss.abs() * LEAN_PCT / 100;
        }
        if p.level > 0 {
            g.kinds.push(g.kind);
        }
        if g.kind == HEAVY {
            g.lean += HEAVY_LEAN;
        }
        // a taller tower is never quite still
        g.lean = g.lean.clamp((height(g) * 500).min(30_000), MAX_LEAN);
        g.wait = 40;
        None
    }

    fn input(_p: &Puzzle, g: &mut State, _value: i64, _ms: i64) -> Option<&'static str> {
        if g.wait == 0 && g.falling == 0 {
            g.falling = 1;
            g.used += 1;
        }
        None
    }

    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if g.wait != 0 || g.falling != 0 {
            return None;
        }
        if p.level == 0 {
            let near = (p.perfect * 500).max(reach(g) / 1_000 * pace(p, g, g.swing) * 2 / 1_000 / 1_000);
            return ((g.x - top_in(g, FALL)).abs() <= near).then_some(0);
        }
        // a level: let go where the block comes down nearest the top, on the way in or the way out
        let now = aim(p, g, ms, 0)?.abs();
        let nearer_next = aim(p, g, ms, 1).is_some_and(|next| next.abs() < now);
        (now <= p.perfect * 1_000 && !nearer_next).then_some(0)
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"floors": height(g), "perfects": g.perfects, "best_streak": g.best_streak});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        let level = (1..=LEVELS as i64).contains(&p.level);
        let kinds = g.kinds.len() == g.floors.len() && g.kinds.iter().chain([&g.kind]).all(|k| (0..KINDS.len() as i64).contains(k));
        !g.floors.is_empty()
            && p.streak > 0
            && p.bird.as_ref().is_none_or(|b| b.speed != 0 && b.gap_ms >= 0)
            && (if p.level == 0 { g.kinds.is_empty() } else { level && kinds && p.base_w > 0 && p.goal > 0 })
    }
}
