//! Sword Balance: a sword stands point-down on the player's fingertip, an inverted pendulum: gravity
//! pulls its top further away from the point the more it leans, and only the fingertip, sliding under
//! it, can bring it back. Gusts of wind from the seed push the top about, more of them and stronger as
//! the play goes on. The sword falling past `LIMIT` ends it; the score is the tenths of a second it
//! stood. The fingertip's place is the input (`value` 0 to `W - 1` across the field): it slides there
//! at its own pace. Places are in units; the sword's top is kept in millionths of a unit, so that a
//! slow lean still pulls (a tick's pull on a lean of a unit is a few millionths).

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field: the fingertip stands `TIP_Y` down it, the sword is `LEN` long and falls once its top is
/// `LIMIT` to either side of the fingertip.
pub const W: i64 = 1_000;
pub const H: i64 = 1_400;
pub const TIP_Y: i64 = 1_150;
pub const LEN: i64 = 760;
pub const LIMIT: i64 = 460;
/// Millionths in a unit: the top's place and speed are kept in them.
pub const FINE: i64 = 1_000_000;
/// A tick (1/200 s) pulls the top by its lean in millionths × `pull` ÷ this: the tick squared, 1/40,000 s².
const PULL_DIV: i64 = 40_000;
/// A wind of one unit a second squared moves the top this many millionths a tick, each tick.
const WIND_K: i64 = 25;
/// The sword starts leaning this far (units, to a side from the seed).
const START_LEAN: (i64, i64) = (10, 25);
/// The first gust comes this long into the play; a gust lasts this long (ms), rising and easing off
/// over `RAMP_MS` at each end.
const FIRST_MS: i64 = 2_500;
const GUST_MS: (i64, i64) = (700, 1_500);
const RAMP_MS: i64 = 250;
/// The computer moves the fingertip this often (ms): a human's drag is no faster, and the log is
/// short.
const BOT_MS: i64 = 80;
/// The computer puts the fingertip ahead of the top by this many ticks of the top's speed (half a
/// second), and a half step further from the middle than the top, which draws the sword back there.
const LEAD: i64 = 100;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// How hard the sword's lean pulls it over (units a second squared per unit of lean).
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
            pull: 8,
            steer: 2_400,
            wind: 250,
            wind_up: 10,
            max_wind: 1_200,
            gap_ms: 2_500,
            min_gap_ms: 700,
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
}

pub struct SwordBalance;

/// Units the fingertip slides a tick.
fn slide_step(steer: i64) -> i64 {
    (steer * TICK_MS / 1_000).max(1)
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
            pull: held(s.pull, 2, 20),
            steer: held(s.steer, 400, 6_000),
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
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        let step = slide_step(p.steer);
        s.x += (s.to - s.x).clamp(-step, step);
        s.wind = wind_at(p, ms);
        let lean = s.top - s.x * FINE;
        s.v += lean * p.pull / PULL_DIV + s.wind * WIND_K;
        s.top += s.v;
        if (s.top - s.x * FINE).abs() >= LIMIT * FINE {
            return Some("fell");
        }
        s.tenths = ms / 100;
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.to = value.clamp(0, W - 1);
        }
        None
    }

    fn bot(_p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        if ms % BOT_MS != 0 {
            return None;
        }
        // under the top, ahead of the way it goes, and a half step beyond it from the middle
        let middle = W / 2 * FINE;
        let want = s.top + LEAD * s.v + (s.top - middle) / 2;
        let want = (want + FINE / 2).div_euclid(FINE).clamp(0, W - 1);
        (want != s.to).then_some(want)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"tenths": s.tenths})
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        (0..W).contains(&s.x)
            && (0..W).contains(&s.to)
            && (0..=3_000).contains(&s.tenths)
            && s.top.abs() <= 4 * W * FINE
            && s.v.abs() <= 100 * FINE
            && s.wind.abs() <= 4_000
    }
}
