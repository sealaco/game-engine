//! Zig Zag: a ball rolls along a path one tile wide that turns this way and that; tap to switch its
//! way. It falls when it leaves the path. It rolls faster and faster. The path is laid on a grid
//! going only one way or the other (`x` or `y`, both up the screen), so tile `k` of the path is the
//! one whose two coordinates add up to `k`: the ball is on the path while its tile is that one.
//! Places are in thousandths of a tile; the path is its runs (tiles one way, then the other,
//! starting `x`), from the seed.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const TILE: i64 = 1_000;
/// The first run: a straight start.
const FIRST_RUN: i64 = 5;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The ball's speed at the start, in thousandths of a tile a second, and what each second adds.
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// A run's length, in tiles.
    pub min_run: i64,
    pub max_run: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            speed: 3_000,
            speed_up: 60,
            max_speed: 7_000,
            min_run: 1,
            max_run: 4,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The path's runs, starting `x`: tiles one way, then the other.
    pub runs: Vec<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub x: i64,
    pub y: i64,
    /// 0: `x`, 1: `y`.
    pub dir: u8,
    /// The furthest tile reached.
    pub tiles: i64,
    pub turns: i64,
}

pub struct ZigZag;

/// Tile `k`'s `x` (None past the path's end).
pub fn tile_x(runs: &[i64], k: i64) -> Option<i64> {
    let (mut at, mut x, mut along_x) = (0, 0, true);
    for &run in runs {
        if k <= at + run {
            return Some(if along_x { x + (k - at) } else { x });
        }
        at += run;
        if along_x {
            x += run;
        }
        along_x = !along_x;
    }
    (k == at).then_some(x)
}

impl Arcade for ZigZag {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let speed = held(s.speed, 500, 20_000);
        let max_speed = held(s.max_speed, speed, 20_000);
        let min_run = held(s.min_run, 1, 10);
        let max_run = held(s.max_run, min_run, 12);
        // tiles enough for the whole play at the fastest
        let need = max_speed * play_s / TILE + 40;
        let mut rng = Rng::new(part_seed(seed, "zig_zag.path", 0));
        let mut runs = vec![FIRST_RUN];
        let mut total = FIRST_RUN;
        while total < need {
            let run = rng.between(min_run, max_run);
            runs.push(run);
            total += run;
        }
        Puzzle {
            seed,
            play_s,
            speed,
            speed_up: held(s.speed_up, 0, 2_000),
            max_speed,
            runs,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            x: TILE / 2,
            y: TILE / 2,
            dir: 0,
            tiles: 0,
            turns: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        let speed = (p.speed + p.speed_up * ms / 1_000).min(p.max_speed);
        let step = speed * TICK_MS / 1_000;
        if s.dir == 0 {
            s.x += step;
        } else {
            s.y += step;
        }
        let (cx, cy) = (s.x / TILE, s.y / TILE);
        let k = cx + cy;
        match tile_x(&p.runs, k) {
            None => return Some("end"),
            Some(x) if x != cx => return Some("fall"),
            Some(_) => {}
        }
        s.tiles = s.tiles.max(k);
        None
    }

    fn input(_p: &Puzzle, s: &mut State, _value: i64, _ms: i64) -> Option<&'static str> {
        s.dir = 1 - s.dir;
        s.turns += 1;
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // turn as soon as the ball is on a tile whose next one lies the other way
        let (cx, cy) = (s.x / TILE, s.y / TILE);
        let next = tile_x(&p.runs, cx + cy + 1)?;
        let need = if next == cx + 1 { 0 } else { 1 };
        (need != s.dir).then_some(0)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"tiles": s.tiles, "turns": s.turns})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        s.dir < 2 && s.x >= 0 && s.y >= 0 && !p.runs.is_empty() && p.runs.iter().all(|&r| r >= 0)
    }
}
