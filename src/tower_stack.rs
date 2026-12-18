//! Tower Stack: a block slides to and fro above the tower; tap to drop it. What hangs past the floor
//! below falls away and the next block is as wide as what stayed; a drop that misses the floor ends the
//! game. A drop within `perfect` of the floor below lands exactly on it and keeps the width. Each
//! block comes in at a place and a heading of its own (the seed's), faster the higher the tower.
//! The board is 1,000 units wide; places and widths are kept in thousandths of a unit.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The board's width, in thousandths of a unit.
pub const W: i64 = 1_000_000;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The first block's width, in units (of 1,000).
    pub width: i64,
    /// The first block's speed, in units a second.
    pub speed: i64,
    /// What each floor adds to the speed, in units a second.
    pub speed_up: i64,
    pub max_speed: i64,
    /// A drop this close (units) to the floor below lands on it exactly.
    pub perfect: i64,
    /// After a drop, the next block comes in this long later (a tap then changes nothing).
    pub spawn_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            width: 400,
            speed: 450,
            speed_up: 18,
            max_speed: 1_300,
            perfect: 8,
            spawn_ms: 250,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub width: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    pub perfect: i64,
    pub spawn_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Span {
    pub x: i64,
    pub w: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The tower, the base first.
    pub floors: Vec<Span>,
    /// The sliding block.
    pub block: Span,
    /// Its speed, in thousandths of a unit a tick (the sign its heading).
    pub v: i64,
    /// Ticks before the next block comes in (0: it is sliding).
    pub wait: i64,
    pub perfects: i64,
    pub streak: i64,
    pub best_streak: i64,
    /// What fell off at the last drop (the whole block when it missed), and when (the play's ms).
    pub cut: Option<Span>,
    pub cut_ms: i64,
}

pub struct TowerStack;

/// Where a block of width `w` may slide: half of it past either end of the board.
fn track(w: i64) -> (i64, i64) {
    (-w / 2, W - w / 2)
}

/// The block for floor `n` (the tower's height): its place and heading from the seed.
fn new_block(p: &Puzzle, n: usize, w: i64) -> (Span, i64) {
    let mut rng = Rng::new(part_seed(p.seed, "tower_stack.block", n as u64));
    let (lo, hi) = track(w);
    let x = lo + (rng.next_u64() % ((hi - lo) as u64 + 1)) as i64;
    let speed = (p.speed + p.speed_up * (n as i64 - 1).max(0)).min(p.max_speed);
    let v = speed * TICK_MS * if rng.below(2) == 0 { 1 } else { -1 };
    (Span { x, w }, v)
}

impl Arcade for TowerStack {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let speed = held(s.speed, 100, 3_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            width: held(s.width, 50, 1_000),
            speed,
            speed_up: held(s.speed_up, 0, 500),
            max_speed: held(s.max_speed, speed, 5_000),
            perfect: held(s.perfect, 0, 100),
            spawn_ms: held(s.spawn_ms, 0, 2_000),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let w = p.width * 1_000;
        let base = Span { x: (W - w) / 2, w };
        let (block, v) = new_block(p, 1, w);
        State {
            floors: vec![base],
            block,
            v,
            wait: 0,
            perfects: 0,
            streak: 0,
            best_streak: 0,
            cut: None,
            cut_ms: 0,
        }
    }

    fn tick(_p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        if s.wait > 0 {
            s.wait -= 1;
            return None;
        }
        let (lo, hi) = track(s.block.w);
        let mut x = s.block.x + s.v;
        if x > hi {
            x = 2 * hi - x;
            s.v = -s.v;
        }
        if x < lo {
            x = 2 * lo - x;
            s.v = -s.v;
        }
        s.block.x = x.clamp(lo, hi);
        None
    }

    fn input(p: &Puzzle, s: &mut State, _value: i64, ms: i64) -> Option<&'static str> {
        if s.wait > 0 {
            return None;
        }
        let below = *s.floors.last().expect("the base");
        let b = s.block;
        s.cut_ms = ms;
        let (left, right) = (b.x.max(below.x), (b.x + b.w).min(below.x + below.w));
        if (b.x - below.x).abs() <= p.perfect * 1_000 {
            s.floors.push(Span { x: below.x, w: b.w });
            s.cut = None;
            s.perfects += 1;
            s.streak += 1;
            s.best_streak = s.best_streak.max(s.streak);
        } else if right <= left {
            s.cut = Some(b);
            return Some("miss");
        } else {
            let stays = Span { x: left, w: right - left };
            s.cut = Some(if b.x < left {
                Span { x: b.x, w: left - b.x }
            } else {
                Span { x: right, w: b.x + b.w - right }
            });
            s.floors.push(stays);
            s.streak = 0;
        }
        let top = *s.floors.last().expect("a floor");
        let (block, v) = new_block(p, s.floors.len(), top.w);
        s.block = block;
        s.v = v;
        s.wait = p.spawn_ms / TICK_MS;
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // drop on the floor below, as near as a tick allows
        let below = s.floors.last()?;
        let near = (p.perfect * 1_000).max(s.v.abs() / 2 + 1);
        (s.wait == 0 && (s.block.x - below.x).abs() <= near).then_some(0)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({
            "floors": s.floors.len() - 1,
            "perfects": s.perfects,
            "best_streak": s.best_streak,
        })
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        !s.floors.is_empty() && s.block.w > 0
    }
}
