//! Pinball: a portrait table with a plunger lane, three rollover lanes, pop bumpers, slingshots, a bank of brick targets
//! that rebuilds, and two flippers; three balls. Hold the left or the right half of the screen for that flipper (the
//! same holds the plunger: hold, then let go to launch); a flipper sends the ball by its own movement.
//!
//! Whole numbers only: places are kept in 1/65536 of a unit (`FP`), the table is `W` × `H` units, and the ball moves
//! in `SUB` small steps for every tick, never more than a tenth of its own width, so it cannot pass a wall or a
//! flipper. Everything the ball touches is a capsule (a line with a width) or a circle; the flippers add their own
//! speed to the contact.

use crate::arcade::{Arcade, TICK_MS, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000;
pub const H: i64 = 1_900;
/// One unit, in the fixed-point places are kept in.
pub const FP: i64 = 65_536;
/// Steps of the ball in each tick.
const SUB: i64 = 8;
/// The ball's radius (units).
pub const BALL: i64 = 24;
/// The flippers: pivot, length, and the radii at pivot and tip (units); the swing is in thousandths of a radian.
pub const FLIPPERS: [[i64; 2]; 2] = [[300, 1_640], [644, 1_640]];
pub const FLIPPER_LEN: i64 = 140;
pub const FLIPPER_R: [i64; 2] = [26, 13];
/// The flipper's rest angle below the horizontal, and its whole swing (mrad).
pub const REST_ANGLE: i64 = 490;
pub const SWING: i64 = 980;
/// How far a flipper turns in a step going up, and coming down (mrad).
const RISE: i64 = 12;
const FALL: i64 = 7;
/// The plunger: where the ball waits (units), how long a full charge is (ticks), the speeds of a launch (units a second).
pub const LANE: [i64; 2] = [947, 1_766];
const CHARGE: i64 = 120;
const LAUNCH: [i64; 2] = [2_350, 3_150];
/// A bumper, a brick's capsule, a sling's rubber, a lane's rollover (units).
pub const BUMPER_R: i64 = 48;
pub const BRICK_R: i64 = 15;
pub const SLING_R: i64 = 9;
const ROLL_R: i64 = 28;
/// The pull of the table: a step's gain in speed. Speeds are places a step; a unit a second is `PER_SECOND` of them.
const GRAVITY: i64 = 56;
/// 1 / 8192 of the speed is lost to the felt each step.
const DRAG: i64 = 13;
/// The fastest ball (places a step), and the speeds of a bumper's and a sling's kick, and a flipper's, in units a second.
const FASTEST: i64 = 3_300;
const BUMP_KICK: i64 = 1_050;
const SLING_KICK: i64 = 1_250;
/// A hit slower than this (places a step) is not a bounce but a rest.
const REST: i64 = 1_500;
/// A sling kicks when hit this hard (units a second).
const SLING_HIT: i64 = 260;
/// The ball is saved if it drains this long after a launch (ms).
const SAVE_MS: i64 = 6_000;
/// A ball that has not travelled this far (units) in this long (ticks) is kicked.
const STILL_UNITS: i64 = 40;
const STILL_TICKS: i64 = 500;
/// Points.
const BUMP: i64 = 100;
const SLING: i64 = 10;
const LANE_POINTS: i64 = 500;
const BRICK: i64 = 250;
const BANK: i64 = 5_000;
const LANES_DONE: i64 = 1_000;
const MOST_MULT: i64 = 5;

/// A speed in units a second as places a step.
const fn per_step(units_a_second: i64) -> i64 {
    units_a_second * FP * TICK_MS / SUB / 1_000
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    pub balls: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, balls: 3 }
    }
}

/// The table: everything is in units. A wall is `[x1, y1, x2, y2]`; a bumper `[x, y, r]`; a brick is a wall with the
/// brick's own width (`BRICK_R`).
#[derive(Serialize, Deserialize, Clone)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub w: i64,
    pub h: i64,
    pub balls: i64,
    pub layout: i64,
    pub walls: Vec<[i64; 4]>,
    /// Flaps that let the ball up and not back down: the plunger lane's door.
    pub gates: Vec<[i64; 4]>,
    pub bumpers: Vec<[i64; 3]>,
    pub slings: Vec<[i64; 4]>,
    pub bricks: Vec<[i64; 4]>,
    pub rollovers: Vec<[i64; 3]>,
    pub posts: Vec<[i64; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Ball {
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub ball: Ball,
    /// The ball waits on the plunger; how long it has been charged (ticks).
    pub plunger: bool,
    pub charge: i64,
    /// Which halves of the screen are held: 1 left, 2 right.
    pub held: i64,
    /// Each flipper's lift, 0 (rest) to `SWING`.
    pub flip: [i64; 2],
    pub lit: [bool; 3],
    pub mult: i64,
    pub points: i64,
    /// Balls left, the one in play included.
    pub balls: i64,
    /// The play's ms the ball save ends (-1: none).
    pub save_until: i64,
    /// For each brick: 0 there, else the play's ms it went; and the play's ms the bank was last rebuilt (-1: never).
    pub bricks: Vec<i64>,
    pub bank_ms: i64,
    /// The play's ms each bumper and each sling was last hit, and the lane multiplier was last raised.
    pub bumper_ms: Vec<i64>,
    pub sling_ms: Vec<i64>,
    pub mult_ms: i64,
    /// What happened, counted, for the sounds and the screen.
    pub bumps: i64,
    pub rolls: i64,
    pub broken: i64,
    pub banks: i64,
    pub saves: i64,
    pub lost: i64,
    pub kicks: i64,
    pub launches: i64,
    /// The ball's place when last it moved far, and the ticks it has stayed near it.
    pub anchor: [i64; 2],
    pub still: i64,
}

pub struct Pinball;

// ---------------------------------------------------------------- the whole numbers' trigonometry

/// Sine and cosine of `a` thousandths of a radian (|a| under 3,300), in places: a Taylor series in whole numbers.
pub fn sincos(a: i64) -> (i64, i64) {
    const S: i128 = 1_000_000;
    let x = a as i128 * 1_000;
    let x2 = x * x / S;
    let (mut sin, mut cos) = (x, S);
    let (mut ts, mut tc) = (x, S);
    for k in 1..=9i128 {
        ts = -ts * x2 / S / ((2 * k) * (2 * k + 1));
        tc = -tc * x2 / S / ((2 * k - 1) * (2 * k));
        sin += ts;
        cos += tc;
    }
    ((sin * FP as i128 / S) as i64, (cos * FP as i128 / S) as i64)
}

/// A flipper's tip (places) and its angle's sine and cosine, for its lift.
fn flipper_at(side: usize, lift: i64) -> ((i64, i64), (i64, i64), (i64, i64)) {
    let (s, c) = sincos(REST_ANGLE - lift);
    let [px, py] = FLIPPERS[side];
    let sign = if side == 0 { 1 } else { -1 };
    let (dx, dy) = (sign * c, s);
    let pivot = (px * FP, py * FP);
    (pivot, (pivot.0 + dx * FLIPPER_LEN, pivot.1 + dy * FLIPPER_LEN), (dx, dy))
}

// ---------------------------------------------------------------- the table

fn walls(layout: i64) -> Vec<[i64; 4]> {
    let mut w: Vec<[i64; 4]> = Vec::new();
    // the arch, from the left wall over the top to the right wall
    let (cx, cy, r) = (505, 520, 475);
    let steps = 32;
    let mut last = [cx - r, cy];
    for i in 1..=steps {
        let t = 3_142 * i / steps;
        let (s, c) = sincos(t);
        let p = if i == steps { [cx + r, cy] } else { [cx - r * c / FP, cy - r * s / FP] };
        w.push([last[0], last[1], p[0], p[1]]);
        last = p;
    }
    w.extend([
        [30, 520, 30, 1_820],
        [980, 520, 980, 1_800],
        // the plunger lane's floor and its inner wall
        [915, 1_790, 980, 1_790],
        [915, 1_790, 915, 640],
        // the slopes down to the flippers, and the slings' backs
        [125, 1_540, 276, 1_628],
        [819, 1_540, 668, 1_628],
        [125, 1_330, 125, 1_540],
        [819, 1_330, 819, 1_540],
        // the lanes' dividers
        [355, 170, 355, 255],
        [440, 170, 440, 255],
        [525, 170, 525, 255],
        [610, 170, 610, 255],
    ]);
    if layout == 1 {
        // a rail along each side above the slings, steering the ball in
        w.extend([[30, 1_000, 120, 1_100], [915, 1_000, 825, 1_100]]);
    }
    w
}

/// A table for a seed: the layout of the bumpers is one of three.
pub fn table(seed: u64, balls: i64, play_s: i64) -> Puzzle {
    let layout = (Rng::new(part_seed(seed, "pinball.layout", 0)).below(3)) as i64;
    let bumpers = match layout {
        0 => vec![[352, 660, BUMPER_R], [592, 660, BUMPER_R], [472, 840, BUMPER_R]],
        1 => vec![[300, 720, BUMPER_R], [644, 720, BUMPER_R], [472, 600, BUMPER_R], [472, 900, BUMPER_R]],
        _ => vec![[400, 640, BUMPER_R], [570, 760, BUMPER_R], [330, 860, BUMPER_R]],
    };
    // two rows of five bricks, tilted alternately so no ball can rest on them
    let mut bricks = Vec::new();
    for row in 0..2i64 {
        for k in 0..5i64 {
            let tilt = if (k + row) % 2 == 0 { 170 } else { -170 };
            let (s, c) = sincos(tilt);
            let (cx, cy) = (275 + 37 + k * 80 + 18 * row, 350 + row * 52);
            let half = 22;
            bricks.push([cx - half * c / FP, cy - half * s / FP, cx + half * c / FP, cy + half * s / FP]);
        }
    }
    Puzzle {
        seed,
        play_s,
        w: W,
        h: H,
        balls,
        layout,
        walls: walls(layout),
        gates: vec![[980, 560, 915, 612]],
        bumpers,
        slings: vec![[125, 1_330, 245, 1_610], [819, 1_330, 699, 1_610]],
        bricks,
        rollovers: vec![[397, 215, ROLL_R], [482, 215, ROLL_R], [567, 215, ROLL_R]],
        posts: vec![[355, 170, 7], [440, 170, 7], [525, 170, 7], [610, 170, 7]],
    }
}

// ---------------------------------------------------------------- the ball against what it touches

struct Contact {
    nx: i64,
    ny: i64,
    push: i64,
    qx: i64,
    qy: i64,
}

/// The ball (`c`, places) against a capsule from `a` to `b` of radius `ra` at `a` and `rb` at `b` (places): the contact if
/// they overlap.
fn near(c: (i64, i64), a: (i64, i64), b: (i64, i64), ra: i64, rb: i64) -> Option<Contact> {
    let reach = BALL * FP + ra.max(rb);
    if c.0 < a.0.min(b.0) - reach || c.0 > a.0.max(b.0) + reach || c.1 < a.1.min(b.1) - reach || c.1 > a.1.max(b.1) + reach {
        return None;
    }
    let (dx, dy) = ((b.0 - a.0) as i128, (b.1 - a.1) as i128);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0 { 0 } else { (((c.0 - a.0) as i128 * dx + (c.1 - a.1) as i128 * dy) * FP as i128 / len2).clamp(0, FP as i128) };
    let (qx, qy) = (a.0 + (dx * t / FP as i128) as i64, a.1 + (dy * t / FP as i128) as i64);
    let r = BALL * FP + ra + (rb - ra) * t as i64 / FP;
    let (ex, ey) = (c.0 - qx, c.1 - qy);
    if ex.abs() >= r || ey.abs() >= r {
        return None;
    }
    let d2 = ex * ex + ey * ey;
    if d2 >= r * r {
        return None;
    }
    let d = isqrt(d2);
    let (nx, ny) = if d == 0 { (0, -FP) } else { (ex * FP / d, ey * FP / d) };
    Some(Contact { nx, ny, push: r - d, qx, qy })
}

/// The ball moved out of `ct` and its speed turned: a hit at `bounce` percent (below `REST` it only rests), kicked up to
/// `kick` if that is more (places a step); `surface` is how fast what it touches moves. The speed it came in at.
fn rebound(b: &mut Ball, ct: &Contact, surface: (i64, i64), bounce: i64, kick: i64) -> i64 {
    b.x += ct.nx * ct.push / FP;
    b.y += ct.ny * ct.push / FP;
    let vn = ((b.vx - surface.0) * ct.nx + (b.vy - surface.1) * ct.ny) / FP;
    if vn >= 0 {
        return 0;
    }
    let out = if -vn < REST { 0 } else { -vn * bounce / 100 }.max(kick);
    b.vx += ct.nx * (out - vn) / FP;
    b.vy += ct.ny * (out - vn) / FP;
    -vn
}

fn limit(b: &mut Ball) {
    let fastest = per_step(FASTEST);
    let speed = isqrt(b.vx * b.vx + b.vy * b.vy);
    if speed > fastest {
        b.vx = b.vx * fastest / speed;
        b.vy = b.vy * fastest / speed;
    }
}

fn wall_at(w: [i64; 4]) -> ((i64, i64), (i64, i64)) {
    ((w[0] * FP, w[1] * FP), (w[2] * FP, w[3] * FP))
}

// ---------------------------------------------------------------- the play

/// A new ball on the plunger.
fn serve(g: &mut State) {
    g.ball = Ball { x: LANE[0] * FP, y: LANE[1] * FP, vx: 0, vy: 0 };
    g.plunger = true;
    g.charge = 0;
    g.save_until = -1;
    g.anchor = [LANE[0], LANE[1]];
    g.still = 0;
}

fn spend(g: &mut State, points: i64) {
    g.points += points * g.mult;
}

/// One step of the ball; `Some` when it drained.
fn step(p: &Puzzle, g: &mut State, ms: i64) -> bool {
    // the flippers
    let mut turn = [0i64; 2];
    for side in 0..2 {
        let want = if g.held & (1 << side) != 0 { SWING } else { 0 };
        let to = if g.flip[side] < want { (g.flip[side] + RISE).min(want) } else { (g.flip[side] - FALL).max(want) };
        turn[side] = to - g.flip[side];
        g.flip[side] = to;
    }
    let b = &mut g.ball;
    b.vy += GRAVITY;
    b.vx -= b.vx >> DRAG;
    b.vy -= b.vy >> DRAG;
    limit(b);
    b.x += b.vx;
    b.y += b.vy;

    for _ in 0..3 {
        // the flippers: the angle's own speed goes into the ball
        for side in 0..2 {
            let (pivot, tip, _) = flipper_at(side, g.flip[side]);
            if let Some(ct) = near((g.ball.x, g.ball.y), pivot, tip, FLIPPER_R[0] * FP, FLIPPER_R[1] * FP) {
                // the contact's own speed: the turn a step (mrad) across its distance from the pivot
                let spin = if side == 0 { -turn[side] } else { turn[side] };
                let (rx, ry) = (ct.qx - pivot.0, ct.qy - pivot.1);
                let surface = (-ry * spin / 1_000, rx * spin / 1_000);
                rebound(&mut g.ball, &ct, surface, 35, 0);
            }
        }
        for w in &p.walls {
            let (a, c) = wall_at(*w);
            if let Some(ct) = near((g.ball.x, g.ball.y), a, c, 0, 0) {
                rebound(&mut g.ball, &ct, (0, 0), 45, 0);
            }
        }
        if g.ball.vy > 0 {
            for w in &p.gates {
                let (a, c) = wall_at(*w);
                if let Some(ct) = near((g.ball.x, g.ball.y), a, c, 0, 0) {
                    rebound(&mut g.ball, &ct, (0, 0), 30, 0);
                }
            }
        }
        for post in &p.posts {
            let at = (post[0] * FP, post[1] * FP);
            if let Some(ct) = near((g.ball.x, g.ball.y), at, at, post[2] * FP, post[2] * FP) {
                rebound(&mut g.ball, &ct, (0, 0), 45, 0);
            }
        }
        for (i, bump) in p.bumpers.iter().enumerate() {
            let at = (bump[0] * FP, bump[1] * FP);
            if let Some(ct) = near((g.ball.x, g.ball.y), at, at, bump[2] * FP, bump[2] * FP) {
                let came = rebound(&mut g.ball, &ct, (0, 0), 60, per_step(BUMP_KICK));
                if came > 0 {
                    g.bumper_ms[i] = ms;
                    g.bumps += 1;
                    spend(g, BUMP);
                }
            }
        }
        for (i, sling) in p.slings.iter().enumerate() {
            let (a, c) = wall_at(*sling);
            if let Some(ct) = near((g.ball.x, g.ball.y), a, c, SLING_R * FP, SLING_R * FP) {
                let hard = per_step(SLING_HIT);
                let came = rebound(&mut g.ball, &ct, (0, 0), 50, 0);
                if came > hard {
                    // the rubber kicks it away along its normal
                    let speed = per_step(SLING_KICK);
                    g.ball.vx += ct.nx * speed / FP;
                    g.ball.vy += ct.ny * speed / FP;
                    g.sling_ms[i] = ms;
                    g.bumps += 1;
                    spend(g, SLING);
                }
            }
        }
        for (i, brick) in p.bricks.iter().enumerate() {
            let (a, c) = wall_at(*brick);
            if let Some(ct) = near((g.ball.x, g.ball.y), a, c, BRICK_R * FP, BRICK_R * FP) {
                // a brick that stands is a wall; the one that went lets the ball by
                if g.bricks[i] == 0 {
                    rebound(&mut g.ball, &ct, (0, 0), 55, 0);
                    g.bricks[i] = ms.max(1);
                    g.broken += 1;
                    spend(g, BRICK);
                }
            }
        }
    }
    limit(&mut g.ball);
    // the lanes' rollovers
    for (i, r) in p.rollovers.iter().enumerate() {
        let (dx, dy) = (g.ball.x / FP - r[0], g.ball.y / FP - r[1]);
        if dx * dx + dy * dy < (r[2] + BALL / 2) * (r[2] + BALL / 2) && !g.lit[i] {
            g.lit[i] = true;
            g.rolls += 1;
            spend(g, LANE_POINTS);
        }
    }
    // the ball in the lane at rest is back on the plunger
    let slow = g.ball.vx.abs() + g.ball.vy.abs() < per_step(40);
    if g.ball.x / FP > 915 + BALL && g.ball.y / FP > LANE[1] - 6 && slow {
        g.plunger = true;
        g.ball.vx = 0;
        g.ball.vy = 0;
        g.ball.y = LANE[1] * FP;
    }
    g.ball.y / FP > H + 40 || g.ball.x / FP < -60 || g.ball.x / FP > W + 60 || g.ball.y / FP < -80
}

/// The ball is out: saved, or one fewer.
fn drained(g: &mut State, ms: i64) -> Option<&'static str> {
    if g.save_until > ms {
        g.saves += 1;
        serve(g);
        return None;
    }
    g.lost += 1;
    g.balls -= 1;
    if g.balls <= 0 {
        return Some("out");
    }
    g.lit = [false; 3];
    g.mult = 1;
    serve(g);
    None
}

/// Lanes all lit: the multiplier goes up; all bricks gone: they are built again.
fn rewards(g: &mut State, ms: i64) {
    if g.lit.iter().all(|&l| l) {
        g.lit = [false; 3];
        g.points += LANES_DONE * g.mult;
        if g.mult < MOST_MULT {
            g.mult += 1;
        }
        g.mult_ms = ms;
    }
    if g.bricks.iter().all(|&b| b != 0) {
        g.points += BANK * g.mult;
        g.banks += 1;
        g.bank_ms = ms;
        g.bricks.iter_mut().for_each(|b| *b = 0);
    }
}

impl Arcade for Pinball {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        table(seed, held(s.balls, 1, 5), held(s.play_s, 10, 3_600))
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            ball: Ball { x: 0, y: 0, vx: 0, vy: 0 },
            plunger: true,
            charge: 0,
            held: 0,
            flip: [0, 0],
            lit: [false; 3],
            mult: 1,
            points: 0,
            balls: p.balls,
            save_until: -1,
            bricks: vec![0; p.bricks.len()],
            bank_ms: -1,
            bumper_ms: vec![-1; p.bumpers.len()],
            sling_ms: vec![-1; p.slings.len()],
            mult_ms: -1,
            bumps: 0,
            rolls: 0,
            broken: 0,
            banks: 0,
            saves: 0,
            lost: 0,
            kicks: 0,
            launches: 0,
            anchor: [0, 0],
            still: 0,
        };
        serve(&mut g);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        if g.plunger {
            if g.held != 0 {
                g.charge = (g.charge + 1).min(CHARGE);
            } else if g.charge > 0 {
                // let go: the ball goes up the lane, faster for a longer pull
                let speed = LAUNCH[0] + (LAUNCH[1] - LAUNCH[0]) * g.charge / CHARGE;
                g.ball.vy = -per_step(speed);
                g.plunger = false;
                g.charge = 0;
                g.save_until = ms + SAVE_MS;
                g.launches += 1;
                g.anchor = [g.ball.x / FP, g.ball.y / FP];
                g.still = 0;
            }
        }
        // the flippers keep moving while the ball waits
        if g.plunger {
            for side in 0..2 {
                let want = if g.held & (1 << side) != 0 { SWING } else { 0 };
                g.flip[side] = if g.flip[side] < want { (g.flip[side] + RISE * SUB).min(want) } else { (g.flip[side] - FALL * SUB).max(want) };
            }
            return None;
        }
        for _ in 0..SUB {
            if step(p, g, ms) {
                return drained(g, ms);
            }
            if g.plunger {
                break;
            }
        }
        rewards(g, ms);
        // a ball that stays where it is is kicked
        let at = [g.ball.x / FP, g.ball.y / FP];
        if (at[0] - g.anchor[0]).abs() + (at[1] - g.anchor[1]).abs() > STILL_UNITS {
            g.anchor = at;
            g.still = 0;
        } else {
            g.still += 1;
            if g.still >= STILL_TICKS && !g.plunger {
                let mut rng = Rng::new(part_seed(p.seed, "pinball.kick", g.kicks as u64));
                g.kicks += 1;
                g.ball.vx = per_step(rng.between(-700, 700));
                g.ball.vy = -per_step(rng.between(800, 1_300));
                g.still = 0;
            }
        }
        None
    }

    /// 1 the left half, 2 the right, 3 both, 0 neither.
    fn input(_p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if !(0..=3).contains(&value) {
            return None;
        }
        // a flipper pressed turns the lanes' lights one way or the other
        let pressed = value & !g.held;
        if pressed & 1 != 0 {
            g.lit = [g.lit[1], g.lit[2], g.lit[0]];
        }
        if pressed & 2 != 0 {
            g.lit = [g.lit[2], g.lit[0], g.lit[1]];
        }
        g.held = value;
        None
    }

    /// Plunges, then holds each flipper when the ball is near it and coming down.
    fn bot(_p: &Puzzle, g: &State, _ms: i64) -> Option<i64> {
        let want = if g.plunger {
            if g.charge > 70 { 0 } else { 1 }
        } else {
            let (x, y) = (g.ball.x / FP, g.ball.y / FP);
            let mut mask = 0;
            if y > 1_480 && x > 100 && x < 520 {
                mask |= 1;
            }
            if y > 1_480 && x > 420 && x < 880 {
                mask |= 2;
            }
            mask
        };
        (want != g.held).then_some(want)
    }

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"points": g.points, "bricks": g.broken, "banks": g.banks, "mult": g.mult, "balls": g.balls})
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        g.bricks.len() == p.bricks.len() && g.bumper_ms.len() == p.bumpers.len() && g.sling_ms.len() == p.slings.len()
    }
}

/// The ball's distance from the nearest thing it can touch, less its own radius, in units (negative: inside it): what a
/// test checks never goes far below zero.
pub fn clearance(p: &Puzzle, g: &State) -> i64 {
    let c = (g.ball.x, g.ball.y);
    let mut least = i64::MAX;
    let mut see = |a: (i64, i64), b: (i64, i64), ra: i64, rb: i64| {
        let (dx, dy) = ((b.0 - a.0) as i128, (b.1 - a.1) as i128);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0 { 0 } else { (((c.0 - a.0) as i128 * dx + (c.1 - a.1) as i128 * dy) * FP as i128 / len2).clamp(0, FP as i128) };
        let (qx, qy) = (a.0 + (dx * t / FP as i128) as i64, a.1 + (dy * t / FP as i128) as i64);
        let r = ra + (rb - ra) * t as i64 / FP;
        let d = isqrt((c.0 - qx) * (c.0 - qx) + (c.1 - qy) * (c.1 - qy));
        least = least.min((d - r) / FP - BALL);
    };
    for w in &p.walls {
        let (a, b) = wall_at(*w);
        see(a, b, 0, 0);
    }
    for side in 0..2 {
        let (pivot, tip, _) = flipper_at(side, g.flip[side]);
        see(pivot, tip, FLIPPER_R[0] * FP, FLIPPER_R[1] * FP);
    }
    for b in &p.bumpers {
        see((b[0] * FP, b[1] * FP), (b[0] * FP, b[1] * FP), b[2] * FP, b[2] * FP);
    }
    least
}
