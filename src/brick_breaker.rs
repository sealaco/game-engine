//! Brick Breaker: keep the ball in play with the paddle and break the wall of bricks. Where the ball
//! meets the paddle sets its way back (straight up in the middle, up to 60° at the ends); it speeds
//! up with every brick. A ball past the paddle costs a life; a wall cleared brings the next, a row
//! deeper, some bricks taking two hits. The paddle's place is the input: `value` 0 to 250, a fourth
//! of the board's units. The board is 1,000 × 1,400 units, kept in thousandths of a unit; the ball
//! moves in whole thousandths a tick.

use crate::arcade::{Arcade, TICK_MS, aim, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000_000;
pub const H: i64 = 1_400_000;
/// The paddle's top.
pub const PADDLE_Y: i64 = 1_300_000;
pub const R: i64 = 12_000;
pub const TOP: i64 = 220_000;
pub const SIDE: i64 = 24_000;
pub const GAP: i64 = 8_000;
pub const BRICK_H: i64 = 44_000;
const MOST_ROWS: i64 = 9;
/// The ball rests on the paddle this long before it goes (at the start, after a life, a wall).
const RELAUNCH_MS: i64 = 700;
/// The paddle's place: `value` × this.
const PADDLE_STEP: i64 = 4_000;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    pub cols: i64,
    /// The first wall's rows (one more each wall).
    pub rows: i64,
    pub lives: i64,
    /// The paddle's width, in units.
    pub paddle: i64,
    /// The ball's speed at the start and what each brick adds (units a second).
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// From the second wall on, this share (%) of bricks take two hits, and as much again each wall.
    pub tough: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            cols: 8,
            rows: 5,
            lives: 3,
            paddle: 190,
            speed: 1_000,
            speed_up: 10,
            max_speed: 2_000,
            tough: 20,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub cols: i64,
    pub rows: i64,
    pub lives: i64,
    pub paddle: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    pub tough: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The wall's rows; `bricks` holds each brick's hits left, row by row (0: broken).
    pub rows: i64,
    pub bricks: Vec<u8>,
    pub walls: i64,
    pub broken: i64,
    pub lives: i64,
    /// The paddle's middle.
    pub paddle: i64,
    pub x: i64,
    pub y: i64,
    /// The ball's way, in thousandths of a unit a tick.
    pub vx: i64,
    pub vy: i64,
    /// Ticks before the ball leaves the paddle (0: it is in play).
    pub resting: i64,
    pub launches: i64,
}

pub struct BrickBreaker;

/// A brick's box: left, top, width (the height is `BRICK_H`).
pub fn brick_box(cols: i64, i: usize) -> (i64, i64, i64) {
    let bw = (W - 2 * SIDE - (cols - 1) * GAP) / cols;
    let (r, c) = (i as i64 / cols, i as i64 % cols);
    (SIDE + c * (bw + GAP), TOP + r * (BRICK_H + GAP), bw)
}

/// Wall `n`'s bricks (0 first).
fn wall(p: &Puzzle, n: i64) -> (i64, Vec<u8>) {
    let rows = (p.rows + n).min(MOST_ROWS);
    let mut rng = Rng::new(part_seed(p.seed, "brick_breaker.wall", n as u64));
    let share = (p.tough * n).min(80);
    let bricks = (0..rows * p.cols)
        .map(|_| if (rng.below(100) as i64) < share { 2 } else { 1 })
        .collect();
    (rows, bricks)
}

impl BrickBreaker {
    fn speed(p: &Puzzle, s: &State) -> i64 {
        (p.speed + p.speed_up * s.broken).min(p.max_speed) * TICK_MS
    }

    fn rest(s: &mut State) {
        s.resting = RELAUNCH_MS / TICK_MS;
        s.x = s.paddle;
        s.y = PADDLE_Y - R;
        s.vx = 0;
        s.vy = 0;
    }
}

impl Arcade for BrickBreaker {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let speed = held(s.speed, 200, 2_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            cols: held(s.cols, 3, 14),
            rows: held(s.rows, 1, MOST_ROWS),
            lives: held(s.lives, 1, 9),
            paddle: held(s.paddle, 60, 600),
            speed,
            speed_up: held(s.speed_up, 0, 100),
            max_speed: held(s.max_speed, speed, 2_500),
            tough: held(s.tough, 0, 100),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let (rows, bricks) = wall(p, 0);
        let mut s = State {
            rows,
            bricks,
            walls: 0,
            broken: 0,
            lives: p.lives,
            paddle: W / 2,
            x: 0,
            y: 0,
            vx: 0,
            vy: 0,
            resting: 0,
            launches: 0,
        };
        BrickBreaker::rest(&mut s);
        s
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        if s.resting > 0 {
            s.resting -= 1;
            s.x = s.paddle;
            s.y = PADDLE_Y - R;
            if s.resting == 0 {
                let mut rng = Rng::new(part_seed(p.seed, "brick_breaker.launch", s.launches as u64));
                s.launches += 1;
                let dx = rng.between(-600, 600);
                (s.vx, s.vy) = aim(dx, -1_000, BrickBreaker::speed(p, s));
            }
            return None;
        }
        let (px, py) = (s.x, s.y);
        s.x += s.vx;
        s.y += s.vy;
        if s.x < R {
            s.x = 2 * R - s.x;
            s.vx = s.vx.abs();
        }
        if s.x > W - R {
            s.x = 2 * (W - R) - s.x;
            s.vx = -s.vx.abs();
        }
        if s.y < R {
            s.y = 2 * R - s.y;
            s.vy = s.vy.abs();
        }
        let half = p.paddle * 500;
        if s.vy > 0 && py + R <= PADDLE_Y && s.y + R >= PADDLE_Y && (s.x - s.paddle).abs() <= half + R
        {
            s.y = PADDLE_Y - R;
            let off = ((s.x - s.paddle) * 1_000 / half).clamp(-1_000, 1_000);
            (s.vx, s.vy) = aim(off * 1_732 / 1_000, -1_000, BrickBreaker::speed(p, s));
            return None;
        }
        if s.y - R > H {
            s.lives -= 1;
            if s.lives <= 0 {
                return Some("out");
            }
            BrickBreaker::rest(s);
            return None;
        }
        let hit = (0..s.bricks.len()).find(|&i| {
            if s.bricks[i] == 0 {
                return false;
            }
            let (bx, by, bw) = brick_box(p.cols, i);
            s.x + R > bx && s.x - R < bx + bw && s.y + R > by && s.y - R < by + BRICK_H
        });
        if let Some(i) = hit {
            let (bx, _, bw) = brick_box(p.cols, i);
            s.bricks[i] -= 1;
            if s.bricks[i] == 0 {
                s.broken += 1;
            }
            if px + R > bx && px - R < bx + bw {
                s.vy = -s.vy;
                s.y = py;
            } else {
                s.vx = -s.vx;
                s.x = px;
            }
            (s.vx, s.vy) = aim(s.vx, s.vy, BrickBreaker::speed(p, s));
            if s.bricks.iter().all(|&b| b == 0) {
                s.walls += 1;
                (s.rows, s.bricks) = wall(p, s.walls);
                BrickBreaker::rest(s);
            }
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if (0..=250).contains(&value) {
            let half = p.paddle * 500;
            s.paddle = (value * PADDLE_STEP).clamp(half, W - half);
            if s.resting > 0 {
                s.x = s.paddle;
            }
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // once the ball comes down: where it meets the paddle's line, the paddle placed to send it
        // toward the side with more bricks
        if s.resting > 0 || s.vy <= 0 {
            return None;
        }
        let mut then = s.clone();
        let mut at = ms;
        for _ in 0..4_000 {
            at += TICK_MS;
            if Self::tick(p, &mut then, at).is_some()
                || then.vy < 0
                || then.resting > 0
                || then.y + R >= PADDLE_Y
            {
                break;
            }
        }
        if then.resting > 0 || then.y + R < PADDLE_Y {
            return None;
        }
        // dig the column with the fewest bricks left (nearest first), aiming at its lowest brick,
        // so the ball gets behind the wall
        let half = p.paddle * 500;
        let cols = p.cols as usize;
        let column = |c: usize| (0..s.rows as usize).filter(|r| s.bricks[r * cols + c] > 0).count();
        let (bx, by, bw) = (0..cols)
            .filter(|&c| column(c) > 0)
            .min_by_key(|&c| {
                let (x, _, w) = brick_box(p.cols, c);
                (column(c), (x + w / 2 - then.x).abs())
            })
            .and_then(|c| (0..s.rows as usize).rev().find(|r| s.bricks[r * cols + c] > 0).map(|r| r * cols + c))
            .map(|i| brick_box(p.cols, i))?;
        let (dx, dy) = (bx + bw / 2 - then.x, PADDLE_Y - (by + BRICK_H));
        let off = (dx * 1_000 / dy.max(1) * 1_000 / 1_732).clamp(-900, 900);
        let value = ((then.x - off * half / 1_000 + PADDLE_STEP / 2) / PADDLE_STEP).clamp(0, 250);
        let place = (value * PADDLE_STEP).clamp(half, W - half);
        (place != s.paddle).then_some(value)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"bricks": s.broken, "walls": s.walls, "lives": s.lives})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        s.rows >= 1 && s.bricks.len() as i64 == s.rows * p.cols
    }
}
