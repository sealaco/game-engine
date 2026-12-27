//! Sky Crane: a floor swings from a crane's rope over a tower; tap to let it fall. It lands where the tower's top is
//! by then: right on it (`perfect`) it steadies the tower, a little off it makes the tower sway more, and with its
//! middle past the edge it falls away and costs a life. `streak` perfect floors in a row give a life back and still
//! the tower. The swing and the sway grow with the tower. Three floors lost end the game.
//! Places across are in thousandths of a unit (the field shows 1,000 units), the tower's base in the middle.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The base's middle, and a floor's width.
const MIDDLE: i64 = 500_000;
pub const FLOOR: i64 = 200_000;
/// A whole swing (`wave`), and its most.
const TURN: i64 = 4_000_000;
const TOP: i64 = 1_000_000;
/// A drop takes this many ticks, and a lost floor this many more to fall out of sight.
const FALL: i64 = 90;
const LOST: i64 = 150;
/// The tower's sway: its turn (ms), what a crooked floor adds (% of how far off it is) and its most.
const SWAY_MS: i64 = 3_400;
const LEAN_PCT: i64 = 22;
const MAX_LEAN: i64 = 95_000;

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
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub lives: i64,
    pub perfect: i64,
    pub streak: i64,
    pub swing_ms: i64,
    pub quicker_ms: i64,
    pub min_swing_ms: i64,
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

/// The rope's swing in a tick (of `TURN`).
fn pace(p: &Puzzle, g: &State) -> i64 {
    TURN * TICK_MS / (p.swing_ms - p.quicker_ms * height(g)).max(p.min_swing_ms)
}

const SWAY: i64 = TURN * TICK_MS / SWAY_MS;

/// Where the tower's top is `ticks` from now.
fn top_in(g: &State, ticks: i64) -> i64 {
    g.floors[g.floors.len() - 1] + g.lean * (wave(g.sway + SWAY * ticks) / 1_000) / 1_000
}

/// A new floor on the rope, somewhere in its swing.
fn hang(p: &Puzzle, g: &mut State) {
    let n = g.floors.len() as u64 * 8 + (p.lives - g.lives).max(0) as u64;
    let mut rng = Rng::new(part_seed(p.seed, "sky_crane.floor", n));
    g.swing = rng.between(0, 1) * (TURN / 2) + TURN / 4;
    g.about = g.floors[g.floors.len() - 1];
    g.falling = 0;
    g.x = g.about + reach(g) * (wave(g.swing) / 1_000) / 1_000;
}

impl Arcade for SkyCrane {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let least = held(s.min_swing_ms, 500, 10_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 3_600),
            lives: held(s.lives, 1, 9),
            perfect: held(s.perfect, 1, 80),
            streak: held(s.streak, 1, 100),
            swing_ms: held(s.swing_ms, least, 10_000),
            quicker_ms: held(s.quicker_ms, 0, 500),
            min_swing_ms: least,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            floors: vec![MIDDLE],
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
        };
        hang(p, &mut g);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        g.sway = (g.sway + SWAY) % TURN;
        let top = top_in(g, 0);
        g.off = top - g.floors[g.floors.len() - 1];
        if g.wait > 0 {
            g.wait -= 1;
            if g.wait == 0 {
                if g.lives == 0 {
                    return Some("lives");
                }
                hang(p, g);
            }
            return None;
        }
        if g.falling == 0 {
            g.swing = (g.swing + pace(p, g)) % TURN;
            g.x = g.about + reach(g) * (wave(g.swing) / 1_000) / 1_000;
            return None;
        }
        g.falling += 1;
        if g.falling <= FALL {
            return None;
        }
        let miss = g.x - top;
        if miss.abs() > FLOOR / 2 {
            g.lives -= 1;
            g.streak = 0;
            g.lost_x = g.x;
            g.lost_ms = ms;
            g.wait = LOST;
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
        // a taller tower is never quite still
        g.lean = g.lean.clamp((height(g) * 500).min(30_000), MAX_LEAN);
        g.wait = 40;
        None
    }

    fn input(_p: &Puzzle, g: &mut State, _value: i64, _ms: i64) -> Option<&'static str> {
        if g.wait == 0 && g.falling == 0 {
            g.falling = 1;
        }
        None
    }

    fn bot(p: &Puzzle, g: &State, _ms: i64) -> Option<i64> {
        let near = (p.perfect * 500).max(reach(g) / 1_000 * pace(p, g) * 2 / 1_000 / 1_000);
        (g.wait == 0 && g.falling == 0 && (g.x - top_in(g, FALL)).abs() <= near).then_some(0)
    }

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"floors": height(g), "perfects": g.perfects, "best_streak": g.best_streak})
    }

    fn fits(_p: &Puzzle, g: &State) -> bool {
        !g.floors.is_empty()
    }
}
