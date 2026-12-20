//! Trampbox: the ball hops forward from tile to tile over the void, seen from behind it. Each hop
//! takes the same flight whatever it does; the hops get quicker and the tiles narrower. Slide the
//! ball across in the air to be over the next tile when it lands: its middle over the tile lands it,
//! and near the tile's middle is a Perfect (Perfects in a row are a combo). Missing a tile ends it;
//! the score is the hops and the Perfects. The first tiles lie straight ahead; then each is `GAP.0`
//! to the farthest (growing) units across from the one before, never farther than the ball slides in
//! most of the flight. The ball's place is the input (`value` 0 to `W - 1` across the field): it
//! slides there quickly. Places and heights are in units.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The field the screen fits whole (the drag's scale), how high a hop's arc rises, the ball's radius
/// and a tile's thickness.
pub const W: i64 = 1_000;
pub const H: i64 = 1_400;
pub const ARC: i64 = 300;
pub const BALL: i64 = 45;
pub const THICK: i64 = 40;
/// The tiles straight ahead at the start, after the one the ball starts on.
pub const STRAIGHT: i64 = 3;
/// A landing within a tile's width over this of its middle (each side) is a Perfect.
pub const PERFECT_PART: i64 = 6;
/// The nearest a tile is across from the one before, and the farthest at the start and at the top:
/// the farthest grows by `GROW` a tile.
const GAP: (i64, i64) = (90, 560);
const GAP_START: i64 = 260;
const GROW: i64 = 6;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The first hop's length, the shortest, and what each hop takes off (ms).
    pub bounce_ms: i64,
    pub min_bounce_ms: i64,
    pub quicker_ms: i64,
    /// A tile's width at the start, the narrowest and what each tile takes off (units).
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
            steer: 4_000,
        }
    }
}

/// A tile: its middle across the field and its width.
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
    /// The tiles ahead, the one the ball starts on first.
    pub blocks: Vec<Block>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The ball's place across the field, and where it slides to.
    pub x: i64,
    pub to: i64,
    /// The hops made (the tiles landed on), the ticks into this hop and how many it takes.
    pub bounces: i64,
    pub air: i64,
    pub flight: i64,
    /// The ball's height over the tiles.
    pub y: i64,
    /// The Perfects, the Perfects in a row now and the most in a row.
    pub perfects: i64,
    pub combo: i64,
    pub best: i64,
    /// The last landing: 0 none yet, 1 on the tile, 2 a Perfect.
    pub landed: i64,
}

pub struct Trampbox;

/// Units the ball slides a tick.
fn slide_step(steer: i64) -> i64 {
    (steer * TICK_MS / 1_000).max(1)
}

/// The ticks the hop from tile `n` to the next takes: each hop is quicker, to the shortest.
fn flight_ticks(bounce_ms: i64, min_bounce_ms: i64, quicker_ms: i64, n: i64) -> i64 {
    (bounce_ms - quicker_ms * n).max(min_bounce_ms) / TICK_MS
}

/// The height over the tiles `air` ticks into a hop of `flight`: an arc, zero at both ends.
fn height(air: i64, flight: i64) -> i64 {
    4 * ARC * air * (flight - air) / (flight * flight)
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
        let steer = held(s.steer, 1_000, 8_000);
        let width = |n: i64| (first - shrink * n).max(narrowest);
        // hops at the shortest, and a few tiles over
        let count = play_s * 1_000 / min_bounce + 3;
        let mut rng = Rng::new(part_seed(seed, "trampbox.blocks", 0));
        let mut blocks = vec![Block {
            x: W / 2,
            w: width(0),
        }];
        for n in 1..=count {
            let w = width(n);
            let x = blocks[n as usize - 1].x;
            if n <= STRAIGHT {
                blocks.push(Block { x, w });
                continue;
            }
            // as far as the ball slides in 7/10 of the hop to this tile
            let flight = flight_ticks(bounce, min_bounce, quicker, n - 1);
            let reach = slide_step(steer) * flight * 7 / 10;
            let far = (GAP_START + GROW * (n - STRAIGHT))
                .min(GAP.1)
                .min(reach)
                .max(GAP.0);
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
            perfects: 0,
            combo: 0,
            best: 0,
            landed: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        let step = slide_step(p.steer);
        s.x += (s.to - s.x).clamp(-step, step);
        s.air += 1;
        if s.air >= s.flight {
            // the landing: the ball's middle over the tile, near its middle a Perfect, or it misses
            let block = &p.blocks[s.bounces as usize + 1];
            let off = (s.x - block.x).abs();
            if off > block.w / 2 {
                s.y = 0;
                return Some("missed");
            }
            s.bounces += 1;
            if off * PERFECT_PART <= block.w {
                s.perfects += 1;
                s.combo += 1;
                s.best = s.best.max(s.combo);
                s.landed = 2;
            } else {
                s.combo = 0;
                s.landed = 1;
            }
            s.air = 0;
            s.flight = flight_ticks(p.bounce_ms, p.min_bounce_ms, p.quicker_ms, s.bounces);
        }
        s.y = height(s.air, s.flight);
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.to = value.clamp(0, W - 1);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // to the middle of the tile the ball is bound for, as soon as it has left the last
        let block = p.blocks.get(s.bounces as usize + 1)?;
        (block.x != s.to).then_some(block.x)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"bounces": s.bounces, "perfects": s.perfects, "best": s.best})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        // a ball that missed stands at the end of its hop (`air == flight`)
        p.min_bounce_ms >= TICK_MS
            && (0..W).contains(&s.x)
            && (0..W).contains(&s.to)
            && s.bounces >= 0
            && (s.bounces as usize) + 1 < p.blocks.len()
            && s.flight == flight_ticks(p.bounce_ms, p.min_bounce_ms, p.quicker_ms, s.bounces)
            && s.flight > 0
            && (0..=s.flight).contains(&s.air)
            && (0..=s.bounces).contains(&s.perfects)
            && (0..=s.best).contains(&s.combo)
            && s.best <= s.perfects
            && (0..=2).contains(&s.landed)
    }
}
