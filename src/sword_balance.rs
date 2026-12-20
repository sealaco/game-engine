//! Sword Balance: a sword stands point-down on the player's fingertip, an inverted pendulum: gravity
//! pulls its top further away from the point the more it leans, and only the fingertip, sliding under
//! it, can bring it back. The play starts calm (a gentle pull, no wind for the first seconds) and gets
//! harder: the pull grows over the play, and gusts of wind from the seed push the top about, more of
//! them and stronger, each warned (its side and how soon) `WARN_MS` before it blows. The sword falling
//! past `LIMIT` ends it; the score is the tenths of a second it stood, and each whole second it stays
//! within `STEADY` of the fingertip is a bonus (`steady`). The fingertip's place is the input (`value`
//! 0 to `W - 1` across the field): it slides there at a pace the finger can hardly beat, so it feels
//! one to one. Places are in units; the sword's top is kept in millionths of a unit, so that a slow
//! lean still pulls (a tick's pull on a lean of a unit is a few millionths).

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field: the fingertip stands `TIP_Y` down it, the sword is `LEN` long and falls once its top is
/// `LIMIT` to either side of the fingertip.
pub const W: i64 = 1_000;
pub const H: i64 = 1_400;
pub const TIP_Y: i64 = 1_100;
pub const LEN: i64 = 760;
pub const LIMIT: i64 = 460;
/// A sword whose top is within this many units of the fingertip (to either side) is steady.
pub const STEADY: i64 = 50;
/// A gust is warned this long before it blows (ms).
pub const WARN_MS: i64 = 1_200;
/// Millionths in a unit: the top's place and speed are kept in them.
pub const FINE: i64 = 1_000_000;
/// A tick (1/200 s) pulls the top by its lean in millionths × `pull` ÷ this: the tick squared, 1/40,000 s².
const PULL_DIV: i64 = 40_000;
/// The pull is worked out in this many steps to the unit, so it grows smoothly.
const PULL_STEPS: i64 = 16;
/// A wind of one unit a second squared moves the top this many millionths a tick, each tick.
const WIND_K: i64 = 25;
/// The sword starts leaning this far (units, to a side from the seed): nearly upright, so it drifts
/// over slowly at first.
const START_LEAN: (i64, i64) = (1, 3);
/// The first gust comes this long into the play; a gust lasts this long (ms), rising and easing off
/// over `RAMP_MS` at each end.
const FIRST_MS: i64 = 5_000;
const GUST_MS: (i64, i64) = (800, 1_600);
const RAMP_MS: i64 = 250;
/// The computer moves the fingertip this often (ms): a human's drag is no faster, and the log is
/// short.
const BOT_MS: i64 = 80;
/// The computer steers the top to the middle slowly (a stiffness, 1/s²) and damps its speed (1/s).
const BOT_STIFF: i64 = 1;
const BOT_DAMP: i64 = 2;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// How hard the sword's lean pulls it over (units a second squared per unit of lean): at the start
    /// of the play, and at its end (it grows evenly between).
    pub pull_start: i64,
    pub pull: i64,
    /// How fast the fingertip slides across (units a second).
    pub steer: i64,
    /// The first gusts' strength, what each second adds and its top (units a second squared).
    pub wind: i64,
    pub wind_up: i64,
    pub max_wind: i64,
    /// The wait between gusts at the start and at the end of the play (ms).
    pub gap_ms: i64,
    pub min_gap_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            pull_start: 4,
            pull: 10,
            steer: 8_000,
            wind: 150,
            wind_up: 7,
            max_wind: 480,
            gap_ms: 3_000,
            min_gap_ms: 1_000,
        }
    }
}

/// A gust of wind: from `at_ms` for `len_ms` (the play's clock), at its strongest `force` (to the
/// right positive).
#[derive(Serialize, Deserialize, Clone)]
pub struct Gust {
    pub at_ms: i64,
    pub len_ms: i64,
    pub force: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field the screen fits whole.
    pub w: i64,
    pub h: i64,
    /// The pull at the start and at the end of the play.
    pub pull_start: i64,
    pub pull: i64,
    pub steer: i64,
    /// How far the sword's top starts from the fingertip (units, left negative).
    pub lean: i64,
    pub gusts: Vec<Gust>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The fingertip's place across the field, and where it slides to.
    pub x: i64,
    pub to: i64,
    /// The sword's top across the field and its speed: millionths of a unit, and of a unit a tick.
    pub top: i64,
    pub v: i64,
    /// The wind now (units a second squared, to the right positive).
    pub wind: i64,
    /// Tenths of a second the sword has stood.
    pub tenths: i64,
    /// Whole seconds the sword has stayed steady (within `STEADY` of the fingertip) one after the
    /// other, banked; and the ms of the second now going (it starts over when the sword leans past).
    pub steady: i64,
    pub calm: i64,
    /// The next gust, while it is within `WARN_MS`: its side (-1 left, 1 right), the ms until it
    /// blows and its strength (units a second squared). All 0 when none is near.
    pub warn_side: i64,
    pub warn_in: i64,
    pub warn_force: i64,
}

pub struct SwordBalance;

/// Units the fingertip slides a tick.
fn slide_step(steer: i64) -> i64 {
    (steer * TICK_MS / 1_000).max(1)
}

/// The pull at `ms`, in `PULL_STEPS` to the unit: from `pull_start` to `pull` over the play.
fn pull_at(p: &Puzzle, ms: i64) -> i64 {
    let play_ms = p.play_s * 1_000;
    (p.pull_start * play_ms + (p.pull - p.pull_start) * ms.clamp(0, play_ms)) * PULL_STEPS / play_ms
}

/// The wind at `ms`: a gust rises over `RAMP_MS`, holds and eases off; none between gusts.
fn wind_at(p: &Puzzle, ms: i64) -> i64 {
    p.gusts
        .iter()
        .find(|g| g.at_ms <= ms && ms < g.at_ms + g.len_ms)
        .map_or(0, |g| {
            let into = ms - g.at_ms;
            g.force * into.min(g.len_ms - into).min(RAMP_MS) / RAMP_MS
        })
}

impl Arcade for SwordBalance {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let wind = held(s.wind, 0, 3_000);
        let max_wind = held(s.max_wind, wind, 4_000);
        let wind_up = held(s.wind_up, 0, 300);
        let min_gap = held(s.min_gap_ms, 300, 10_000);
        let gap = held(s.gap_ms, min_gap, 20_000);
        let pull_start = held(s.pull_start, 2, 20);
        let play_ms = play_s * 1_000;
        let mut rng = Rng::new(part_seed(seed, "sword_balance.wind", 0));
        let size = rng.between(START_LEAN.0, START_LEAN.1);
        let lean = if rng.below(2) == 0 { -size } else { size };
        let mut gusts = Vec::new();
        let mut at = FIRST_MS;
        while at < play_ms {
            let peak = (wind + wind_up * at / 1_000).min(max_wind);
            let len = rng.between(GUST_MS.0, GUST_MS.1);
            let force = rng.between(peak * 6 / 10, peak);
            gusts.push(Gust {
                at_ms: at,
                len_ms: len,
                force: if rng.below(2) == 0 { -force } else { force },
            });
            // the wait shrinks over the play: more gusts
            let wait = gap - (gap - min_gap) * at / play_ms;
            at += len + rng.between(wait * 3 / 4, wait * 5 / 4);
        }
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            pull_start,
            pull: held(s.pull, pull_start, 20),
            steer: held(s.steer, 400, 20_000),
            lean,
            gusts,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            x: W / 2,
            to: W / 2,
            top: (W / 2 + p.lean) * FINE,
            v: 0,
            wind: 0,
            tenths: 0,
            steady: 0,
            calm: 0,
            warn_side: 0,
            warn_in: 0,
            warn_force: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        let step = slide_step(p.steer);
        s.x += (s.to - s.x).clamp(-step, step);
        s.wind = wind_at(p, ms);
        let lean = s.top - s.x * FINE;
        s.v += lean * pull_at(p, ms) / (PULL_DIV * PULL_STEPS) + s.wind * WIND_K;
        s.top += s.v;
        let lean = (s.top - s.x * FINE).abs();
        if lean >= LIMIT * FINE {
            return Some("fell");
        }
        s.tenths = ms / 100;
        // a second within the small lean banks a bonus; leaning past it starts the second over
        if lean <= STEADY * FINE {
            s.calm += TICK_MS;
            if s.calm >= 1_000 {
                s.calm -= 1_000;
                s.steady += 1;
            }
        } else {
            s.calm = 0;
        }
        // the next gust, once it is near
        let next = p.gusts.iter().find(|g| g.at_ms > ms);
        (s.warn_side, s.warn_in, s.warn_force) = match next {
            Some(g) if g.at_ms - ms <= WARN_MS => (g.force.signum(), g.at_ms - ms, g.force.abs()),
            _ => (0, 0, 0),
        };
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.to = value.clamp(0, W - 1);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        if ms % BOT_MS != 0 {
            return None;
        }
        // The top's acceleration is the pull times its lean over the fingertip, plus the wind. The lean
        // that makes it that of a slow spring to the middle, damped, and cancels the wind about to blow,
        // puts the fingertip at (units, a second, a second squared):
        //   top + (stiffness * (top - middle) + damping * speed + wind) / pull
        let pull = pull_at(p, ms);
        let middle = W / 2 * FINE;
        let speed = s.v * 200;
        let wind = wind_at(p, ms + BOT_MS) * FINE;
        let beyond = (BOT_STIFF * (s.top - middle) + BOT_DAMP * speed + wind) * PULL_STEPS / pull;
        let want = (s.top + beyond + FINE / 2).div_euclid(FINE).clamp(0, W - 1);
        (want != s.to).then_some(want)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"tenths": s.tenths, "steady": s.steady})
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        (0..W).contains(&s.x)
            && (0..W).contains(&s.to)
            && (0..=3_000).contains(&s.tenths)
            && (0..=300).contains(&s.steady)
            && (0..1_000).contains(&s.calm)
            && s.top.abs() <= 4 * W * FINE
            && s.v.abs() <= 100 * FINE
            && s.wind.abs() <= 4_000
            && (-1..=1).contains(&s.warn_side)
            && (0..=WARN_MS).contains(&s.warn_in)
            && (0..=4_000).contains(&s.warn_force)
    }
}
