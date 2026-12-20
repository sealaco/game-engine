//! Trampbox: the ball bounces up a stack of yellow blocks seen from the side. Each bounce lifts it
//! from one block to the next above (the camera follows), landing there after the same flight
//! whatever it does; the bounces get quicker and the blocks narrower. Slide the ball across in the
//! air to be over the next block when it lands: its middle must be over the block. Missing a block
//! ends it; the score is the bounces. The blocks are laid from the seed, each one `GAP.0` to `GAP.1`
//! units (the farthest, growing) across from the one below, but never farther than the ball can slide
//! in the flight to it. The ball's place is the input (`value` 0 to `W - 1` across the field): it
//! slides there at its own pace. Places and heights are in units.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field the screen fits whole, how high one bounce lifts the ball (block to block), how far the
/// ball's arc rises over the line between them, the ball's radius and a block's thickness.
pub const W: i64 = 1_000;
pub const H: i64 = 1_400;
pub const RISE: i64 = 250;
pub const ARC: i64 = 170;
pub const BALL: i64 = 45;
pub const THICK: i64 = 40;
/// The nearest a block is across from the one below (more than half the widest block, so a ball
/// that doesn't slide never reaches the next), and the farthest at the start and at the top: the
/// farthest grows by `GROW` a block.
const GAP: (i64, i64) = (220, 620);
const GAP_START: i64 = 320;
const GROW: i64 = 6;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The first bounce's length, the shortest, and what each bounce takes off (ms).
    pub bounce_ms: i64,
    pub min_bounce_ms: i64,
    pub quicker_ms: i64,
    /// A block's width at the start, the narrowest and what each block takes off (units).
    pub block_w: i64,
    pub min_block_w: i64,
    pub shrink: i64,
    /// How fast the ball slides across (units a second).
    pub steer: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            bounce_ms: 1_000,
            min_bounce_ms: 500,
            quicker_ms: 10,
            block_w: 340,
            min_block_w: 150,
            shrink: 4,
            steer: 1_800,
        }
    }
}

/// A block: its middle across the field and its width.
#[derive(Serialize, Deserialize, Clone)]
pub struct Block {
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
    pub bounce_ms: i64,
    pub min_bounce_ms: i64,
    pub quicker_ms: i64,
    pub steer: i64,
    /// The blocks from the bottom, the one the ball starts on first; block `n` is `n * RISE` up.
    pub blocks: Vec<Block>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The ball's place across the field, and where it slides to.
    pub x: i64,
    pub to: i64,
    /// The bounces made (the blocks landed on), the ticks into this flight and how many it takes.
    pub bounces: i64,
    pub air: i64,
    pub flight: i64,
    /// The ball's height above the first block's top.
    pub y: i64,
}

pub struct Trampbox;

/// Units the ball slides a tick.
fn slide_step(steer: i64) -> i64 {
    (steer * TICK_MS / 1_000).max(1)
}

/// The ticks the flight from block `n` to the next takes: each bounce is quicker, to the shortest.
fn flight_ticks(bounce_ms: i64, min_bounce_ms: i64, quicker_ms: i64, n: i64) -> i64 {
    (bounce_ms - quicker_ms * n).max(min_bounce_ms) / TICK_MS
}

/// The height over the block `air` ticks into a flight of `flight`: the line up to the next block
/// and an arc over it (zero at both ends).
fn height(air: i64, flight: i64) -> i64 {
    (RISE * air * flight + 4 * ARC * air * (flight - air)) / (flight * flight)
}

impl Arcade for Trampbox {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let min_bounce = held(s.min_bounce_ms, 400, 3_000);
        let bounce = held(s.bounce_ms, min_bounce, 4_000);
        let quicker = held(s.quicker_ms, 0, 100);
        let first = held(s.block_w, 100, 400);
        let narrowest = held(s.min_block_w, 60, first);
        let shrink = held(s.shrink, 0, 40);
        let steer = held(s.steer, 1_000, 4_000);
        let width = |n: i64| (first - shrink * n).max(narrowest);
        // flights at the shortest, and a few blocks over
        let count = play_s * 1_000 / min_bounce + 3;
        let mut rng = Rng::new(part_seed(seed, "trampbox.blocks", 0));
        let mut blocks = vec![Block {
            x: W / 2,
            w: width(0),
        }];
        for n in 1..=count {
            let w = width(n);
            let x = blocks[n as usize - 1].x;
            // as far as the ball slides in 7/10 of the flight to this block
            let flight = flight_ticks(bounce, min_bounce, quicker, n - 1);
            let reach = slide_step(steer) * flight * 7 / 10;
            let far = (GAP_START + GROW * n).min(GAP.1).min(reach).max(GAP.0);
            // across to a random side, or to the other where there is no room
            let mut sign = if rng.below(2) == 0 { -1 } else { 1 };
            let room = |sign: i64| if sign < 0 { x - w / 2 } else { W - w / 2 - x };
            if room(sign) < GAP.0 {
                sign = -sign;
            }
            let gap = rng.between(GAP.0, far.min(room(sign)));
            blocks.push(Block {
                x: x + sign * gap,
                w,
            });
        }
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            bounce_ms: bounce,
            min_bounce_ms: min_bounce,
            quicker_ms: quicker,
            steer,
            blocks,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            x: W / 2,
            to: W / 2,
            bounces: 0,
            air: 0,
            flight: flight_ticks(p.bounce_ms, p.min_bounce_ms, p.quicker_ms, 0),
            y: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        let step = slide_step(p.steer);
        s.x += (s.to - s.x).clamp(-step, step);
        s.air += 1;
        if s.air >= s.flight {
            // the landing: the ball's middle over the block, or it misses
            let block = &p.blocks[s.bounces as usize + 1];
            if (s.x - block.x).abs() > block.w / 2 {
                s.y = (s.bounces + 1) * RISE;
                return Some("missed");
            }
            s.bounces += 1;
            s.air = 0;
            s.flight = flight_ticks(p.bounce_ms, p.min_bounce_ms, p.quicker_ms, s.bounces);
        }
        s.y = s.bounces * RISE + height(s.air, s.flight);
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.to = value.clamp(0, W - 1);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // to the middle of the block the ball is bound for, as soon as it has left the last
        let block = p.blocks.get(s.bounces as usize + 1)?;
        (block.x != s.to).then_some(block.x)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"bounces": s.bounces})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        // a ball that missed stands at the end of its flight (`air == flight`)
        p.min_bounce_ms >= TICK_MS
            && (0..W).contains(&s.x)
            && (0..W).contains(&s.to)
            && s.bounces >= 0
            && (s.bounces as usize) + 1 < p.blocks.len()
            && s.flight == flight_ticks(p.bounce_ms, p.min_bounce_ms, p.quicker_ms, s.bounces)
            && s.flight > 0
            && (0..=s.flight).contains(&s.air)
    }
}
