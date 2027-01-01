//! Soft Landing: a small round ship flown down onto pads. The engine pushes along the ship, the sides turn it, and let go it slowly
//! stands up straight again; a world has its own gravity, air and wind. A pad takes the ship when it comes down slow enough and
//! straight enough; too fast, too tilted or off a pad it crashes, which costs one of three ships. The next one starts from the last
//! pad landed on. Walls and roofs only bump a slow ship back.
//!
//! The input is the keys held: 1 left, 2 right, 4 the engine, added up (0: none). A ship that begins in the air waits for the first
//! key. The world is a list of parts side by side (`Part`): a level is one part drawn by hand (`levels.rs`), the endless game makes them as
//! the ship flies on (`endless.rs`).
//!
//! A LEVEL (`settings.level` 1 to `LEVELS`) is won (`clear`) by resting on the pad with the flag, with every friend who waits on a pad fetched first.
//! No ships left ends it `crash`, or `out` when the last one stood with no fuel. `stars` are the most fuel spent (`State::used`, in
//! tenths of a second of engine, a rough landing and a crash costing more) for three and two stars.
//! The ENDLESS game: every new pad gives points (more for a small one and for a soft landing) and fuel, less of it the further on.
//! It ends (`lives`) when the three ships are gone; soft landings in a row give one back.
//!
//! Whole numbers only: a place is in millionths of a unit (`FINE`), a speed in thousandths of a unit a second, an angle in
//! thousandths of a degree, clockwise from upright. `y` goes up.

use crate::arcade::{Arcade, TICK_MS, held, isqrt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod endless;
pub mod levels;
pub mod pilot;

/// The levels' number.
pub const LEVELS: usize = levels::ALL.len();

/// A unit's places.
pub const FINE: i64 = 1_000_000;
/// The ship: its round body, and how far its feet are under its middle (units).
pub const BODY: i64 = 24;
pub const FOOT: i64 = 32;
/// A pad's top is this far over the ground it stands on.
pub const PAD_UP: i64 = 12;
/// How far past a pad's edge the ship's middle may still be.
const EDGE: i64 = 6;

pub const LEFT: i64 = 1;
pub const RIGHT: i64 = 2;
pub const ENGINE: i64 = 4;

/// Turning: the quickest, how soon it gets there (a second), the most the ship leans, and how it stands up by itself when no side is held.
const TURN: i64 = 120_000;
const TURN_ACC: i64 = 700_000;
pub const LEAN: i64 = 70_000;
const STAND: i64 = 45_000;
/// The fastest the ship goes either way.
const FASTEST: i64 = 600_000;

/// What a pad takes: coming down, along it, and how tilted. Within `SOFT` it is a soft landing, within `SAFE` a rough one.
pub const SOFT: [i64; 3] = [52_000, 28_000, 10_000];
pub const SAFE: [i64; 3] = [100_000, 60_000, 24_000];
/// A wall or roof met slower than this bumps the ship back; ground flatter than `FLAT` (thousandths) always breaks it.
const BUMP: i64 = 70_000;
const FLAT: i64 = 700;
/// How quickly a pad stops a sliding ship (thousandths of a unit a second, each second), and an icy one.
const GRIP: i64 = 420_000;
const ICE: i64 = 26_000;
/// The ticks at rest that make a landing, those of a crash and of a level's end, and the ones with no fuel before the ship is lost.
pub const REST: i64 = 90;
const WRECK: i64 = 300;
const CHEER: i64 = 260;
const STUCK: i64 = 300;

/// The ships, and what a level's `used` takes for a rough landing and for a crash.
const LIVES: i64 = 3;
const ROUGH: i64 = 10;
const CRASH: i64 = 50;
/// The endless game: a tank (ticks of engine), and the soft landings in a row that give a ship back.
pub const TANK: i64 = 2_800;
const STREAK: i64 = 5;
/// A fuel can's fuel.
const CAN: i64 = 900;
/// How near the ship's middle a can is taken (units).
const REACH: i64 = 46;
/// A friend aboard takes this share (%) of the engine's push.
const LOAD: i64 = 9;

/// A falling rock: its size, how hard it falls, and how long it shakes first (ms).
pub const ROCK: i64 = 20;
pub const ROCK_PULL: i64 = 260;
pub const SHAKE_MS: i64 = 1_100;
/// A gate takes this long to open or shut (ms).
const SLIDE_MS: i64 = 700;

/// What a pad is for.
pub const PLAIN: i64 = 0;
pub const GOAL: i64 = 1;
pub const FUEL: i64 = 2;
pub const FRIEND: i64 = 3;
pub const BUTTON: i64 = 4;

/// The worlds: gravity, the air's drag (thousandths a second) and the engine's push.
pub const WORLDS: [[i64; 3]; 6] = [[50, 0, 135], [68, 60, 165], [60, 0, 150], [84, 260, 200], [128, 140, 285], [92, 60, 215]];
pub const MOON: i64 = 0;
pub const DESERT: i64 = 1;
pub const ICY: i64 = 2;
pub const GREEN: i64 = 3;
pub const HEAVY: i64 = 4;
pub const LAVA: i64 = 5;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s).
    pub play_s: i64,
    /// 0 (the endless game) or a level, 1 to `LEVELS`.
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, level: 0 }
    }
}

/// A pad: the middle of its top, half its width and what it is for. A moving one swings `dx`, `dy` to either side of its place, once in `every` ms.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Pad {
    pub x: i64,
    pub y: i64,
    pub half: i64,
    pub kind: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ice: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dx: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dy: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub every: i64,
}

/// A rock that falls from `top` to `bottom` once in `every` ms, over and over: it shakes, falls, and is gone until the next.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Drop {
    pub x: i64,
    pub top: i64,
    pub bottom: i64,
    pub every: i64,
    pub phase: i64,
}

/// A fan's draught: a box (its middle across, its foot, its width and height) and how hard it pushes.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fan {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub ax: i64,
    pub ay: i64,
}

/// A gate: a post over its foot that slides up out of the way: once the button is landed on (`every` 0), or open for the second half of every `every` ms.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Gate {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub every: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub phase: i64,
}

/// A piece of the world, `wide` units from `x0`: the ground's line from its left edge to its right, a cave's roof, islands (closed outlines)
/// and everything that stands or moves in it. All places are the world's.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Part {
    pub n: i64,
    pub x0: i64,
    pub wide: i64,
    pub tall: i64,
    /// An index of `WORLDS`.
    pub world: i64,
    pub ground: Vec<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roof: Vec<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rocks: Vec<Vec<[i64; 2]>>,
    pub pads: Vec<Pad>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cans: Vec<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drops: Vec<Drop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fans: Vec<Fan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<Gate>,
    /// The wind's push to the right (below 0 to the left); with `gust` (ms) it swings from one side to the other and back in that time.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wind: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gust: i64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub lives: i64,
    /// A full tank (ticks of engine).
    pub tank: i64,
    /// A level (the seed is not read: the same everywhere), the most fuel spent for three stars and for two, its world and where its ship
    /// begins: in the air, or on its first pad when left out. All are left out for the endless game.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<[i64; 2]>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    pub turn: i64,
    pub spin: i64,
    /// The keys held, and whether the engine burns now.
    pub keys: i64,
    pub burns: bool,
    /// The fuel left, and how much was burnt in all (ticks of engine).
    pub fuel: i64,
    pub burnt: i64,
    /// A level's fuel spent, in tenths of a second, with what the rough landings and the crashes cost.
    pub used: i64,
    pub lives: i64,
    /// The pad the ship stands on and the one a new ship starts from (`Part::n` * 100 + its place in `pads`), or -1.
    pub on: i64,
    pub home: i64,
    /// Waiting in the air for the first key.
    pub asleep: bool,
    /// The engine held while landing does nothing until it is let go.
    pub cut: bool,
    /// Ticks at rest on the pad, and with no fuel.
    pub rest: i64,
    pub stuck: i64,
    /// Ticks left of a crash, or of the joy at the flag (`won`).
    pub wait: i64,
    pub won: bool,
    /// The pads landed on, the cans taken and the friends aboard (ids as `on`).
    pub done: Vec<i64>,
    pub cans: Vec<i64>,
    pub aboard: Vec<i64>,
    /// The play's ms: the gates opened, the last touchdown, bump and crash (-1: none yet); whether the last touchdown was soft, and where the last bump was (units).
    pub open_ms: i64,
    pub down_ms: i64,
    pub bump_ms: i64,
    pub crash_ms: i64,
    pub soft: bool,
    pub bump: [i64; 2],
    /// The landings that counted, the soft ones in a row, the ships given back and the last pad's points (the endless game).
    pub landed: i64,
    pub streak: i64,
    pub saved: i64,
    pub points: i64,
    pub gain: i64,
    /// The endless game's parts around the ship, left to right.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

pub struct SoftLanding;

/// The sine of an angle (thousandths of a degree), in ten-thousandths: near enough to two in a thousand, in whole numbers.
pub fn sine(a: i64) -> i64 {
    let a = a.rem_euclid(360_000);
    let (h, sign) = if a < 180_000 { (a, 1) } else { (a - 180_000, -1) };
    let q = h * (180_000 - h) / 1_000;
    sign * 40_000 * q / (40_500_000 - q)
}
pub fn cosine(a: i64) -> i64 {
    sine(a + 90_000)
}

/// Where a pad's middle is (thousandths of a unit) at the play's `ms`.
pub fn pad_at(pad: &Pad, ms: i64) -> (i64, i64) {
    let s = if pad.every > 0 { sine(ms.rem_euclid(pad.every) * 360_000 / pad.every) } else { 0 };
    (pad.x * 1_000 + pad.dx * s / 10, pad.y * 1_000 + pad.dy * s / 10)
}

/// How far along a drop is at the play's `ms`: how long it has shaken or fallen.
fn drop_time(d: &Drop, ms: i64) -> i64 {
    (ms + d.phase).rem_euclid(d.every.max(1))
}

/// Where a falling rock's middle is (units); None while it shakes or is gone.
pub fn rock_at(d: &Drop, ms: i64) -> Option<i64> {
    let t = drop_time(d, ms) - SHAKE_MS;
    let y = d.top - ROCK_PULL * t * t / 2_000_000;
    (t >= 0 && y > d.bottom).then_some(y)
}

/// How far a gate is open at the play's `ms` (0 shut to 1,000).
pub fn gate_open(gate: &Gate, open_ms: i64, ms: i64) -> i64 {
    if gate.every == 0 {
        return if open_ms < 0 { 0 } else { ((ms - open_ms) * 1_000 / SLIDE_MS).clamp(0, 1_000) };
    }
    let t = (ms + gate.phase).rem_euclid(gate.every) - gate.every / 2;
    if t < 0 { 0 } else { (t.min(gate.every / 2 - t) * 1_000 / SLIDE_MS).clamp(0, 1_000) }
}

/// The wind's push at the play's `ms` (thousandths of a unit a second, each second).
pub fn wind_at(part: &Part, ms: i64) -> i64 {
    if part.gust > 0 { part.wind * sine(ms.rem_euclid(part.gust) * 360_000 / part.gust) / 10 } else { part.wind * 1_000 }
}

/// From the nearest point of the line `a`-`b` (units) to `at` (thousandths): how far across, up, and straight.
fn from_line(a: [i64; 2], b: [i64; 2], at: (i64, i64)) -> (i64, i64, i64) {
    let (ax, ay, bx, by) = (a[0] * 1_000, a[1] * 1_000, b[0] * 1_000, b[1] * 1_000);
    let (dx, dy) = (bx - ax, by - ay);
    let long = (dx * dx + dy * dy).max(1);
    // thousandths of the way along
    let t = (((at.0 - ax) * dx + (at.1 - ay) * dy) * 1_000 / long).clamp(0, 1_000);
    let (x, y) = (at.0 - ax - dx * t / 1_000, at.1 - ay - dy * t / 1_000);
    (x, y, isqrt(x * x + y * y))
}

impl Part {
    fn has(&self, x: i64) -> bool {
        (self.x0..self.x0 + self.wide).contains(&x)
    }

    /// Calls `f` with every solid line: the ground, the roof, the islands, what a gate still shuts and the underside of a moving pad. The gates that
    /// open by themselves are left out unless `timed`.
    fn solids(&self, g: &State, ms: i64, timed: bool, mut f: impl FnMut([i64; 2], [i64; 2])) {
        for line in [&self.ground, &self.roof] {
            line.windows(2).for_each(|w| f(w[0], w[1]));
        }
        for rock in &self.rocks {
            for (i, a) in rock.iter().enumerate() {
                f(*a, rock[(i + 1) % rock.len()]);
            }
        }
        for gate in self.gates.iter().filter(|gate| timed || gate.every == 0) {
            let foot = gate.y + gate.h * gate_open(gate, g.open_ms, ms) / 1_000;
            let (l, r, top) = (gate.x - gate.w / 2, gate.x + gate.w / 2, gate.y + gate.h);
            if foot < top {
                f([l, top], [l, foot]);
                f([l, foot], [r, foot]);
                f([r, foot], [r, top]);
            }
        }
        for pad in self.pads.iter().filter(|p| p.every > 0) {
            let (x, y) = pad_at(pad, ms);
            let (x, y) = (x / 1_000, y / 1_000 - 14);
            f([x - pad.half, y], [x + pad.half, y]);
        }
    }
}

/// The parts of the world: a level's one, or the endless game's.
pub fn parts<'a>(p: &'a Puzzle, g: &'a State) -> &'a [Part] {
    p.part.as_ref().map_or(&g.parts[..], std::slice::from_ref)
}

fn part_of<'a>(p: &'a Puzzle, g: &'a State, x: i64) -> Option<&'a Part> {
    let all = parts(p, g);
    all.iter().find(|part| part.has(x)).or(if all.first().is_some_and(|f| x < f.x0) { all.first() } else { all.last() })
}

/// The pad with this id.
pub fn pad_of<'a>(p: &'a Puzzle, g: &'a State, id: i64) -> Option<&'a Pad> {
    if id < 0 {
        return None;
    }
    parts(p, g).iter().find(|part| part.n == id / 100)?.pads.get((id % 100) as usize)
}

/// Whether every friend of the level is aboard.
pub fn all_aboard(p: &Puzzle, g: &State) -> bool {
    p.part.as_ref().is_none_or(|part| part.pads.iter().enumerate().all(|(i, pad)| pad.kind != FRIEND || g.aboard.contains(&(part.n * 100 + i as i64))))
}

/// The engine's push now (units a second, each second).
fn push(part: &Part, g: &State) -> i64 {
    WORLDS[part.world as usize][2] * (100 - LOAD * (g.aboard.len() as i64).min(4)) / 100
}

/// A pad's points: the smaller, the more.
pub fn worth(pad: &Pad) -> i64 {
    if pad.half >= 62 { 10 } else if pad.half >= 48 { 20 } else { 30 }
}

/// A new ship: on its home pad, or in the air where the level begins.
fn launch(p: &Puzzle, g: &mut State, ms: i64) {
    let (x, y, asleep) = match (pad_of(p, g, g.home), p.air) {
        (Some(pad), _) => {
            let (x, y) = pad_at(pad, ms);
            (x, y + FOOT * 1_000, false)
        }
        (None, air) => {
            let [x, y] = air.unwrap_or([0, 0]);
            (x * 1_000, y * 1_000, true)
        }
    };
    (g.x, g.y, g.vx, g.vy, g.turn, g.spin) = (x * 1_000, y * 1_000, 0, 0, 0, 0);
    (g.on, g.asleep, g.cut, g.rest, g.stuck, g.burns) = (g.home, asleep, g.keys & ENGINE > 0, REST + 1, 0, false);
}

/// A ship lost: what it costs, and the next one's fuel.
fn lose(p: &Puzzle, g: &mut State) {
    g.lives -= 1;
    g.streak = 0;
    g.fuel = if p.level > 0 { p.tank } else { g.fuel.max(p.tank / 2) };
    if p.level > 0 {
        g.used += CRASH;
        // the cans come back with the tank; the friends fetched stay aboard
        g.cans.clear();
    }
}

fn crash(p: &Puzzle, g: &mut State, ms: i64) {
    lose(p, g);
    g.crash_ms = ms;
    g.wait = WRECK;
    g.burns = false;
}

/// The ship at rest on the pad: what the pad does, once.
fn land(p: &Puzzle, g: &mut State, pad: &Pad, ms: i64) {
    let id = g.on;
    let first = !g.done.contains(&id);
    if first {
        g.done.push(id);
    }
    g.home = id;
    if p.level == 0 {
        if first {
            g.landed += 1;
            g.streak = if g.soft { g.streak + 1 } else { 0 };
            g.gain = worth(pad) + if g.soft { 10 } else { 0 };
            g.points += g.gain;
            g.fuel = (g.fuel + endless::refill(g.landed)).min(p.tank);
            if g.streak > 0 && g.streak % STREAK == 0 && g.lives < p.lives {
                g.lives += 1;
                g.saved += 1;
            }
        }
        return;
    }
    g.landed += 1;
    match pad.kind {
        GOAL if all_aboard(p, g) => {
            g.won = true;
            g.wait = CHEER;
        }
        FUEL => g.fuel = p.tank,
        FRIEND if !g.aboard.contains(&id) => g.aboard.push(id),
        BUTTON if g.open_ms < 0 => g.open_ms = ms,
        _ => {}
    }
}

/// A tick standing on the pad; the ship may lift off, slide or settle.
fn stand(p: &Puzzle, g: &mut State, pad: &Pad, ms: i64) {
    let (x, y) = pad_at(pad, ms);
    let (was_x, _) = pad_at(pad, ms - TICK_MS);
    // along with the pad, and its own slide on it
    g.x += (x - was_x) * 1_000 + g.vx * TICK_MS;
    g.y = (y + FOOT * 1_000) * 1_000;
    g.vy = 0;
    let grip = (if pad.ice > 0 { ICE } else { GRIP }) * TICK_MS / 1_000;
    g.vx -= g.vx.clamp(-grip, grip);
    g.turn = g.turn * 92 / 100;
    g.spin = 0;
    g.stuck = if g.fuel == 0 { g.stuck + 1 } else { 0 };
    if (g.x / 1_000 - x).abs() > (pad.half + EDGE) * 1_000 {
        g.on = -1;
        g.rest = 0;
        return;
    }
    if g.vx == 0 && g.rest <= REST {
        g.rest += 1;
        if g.rest == REST {
            land(p, g, pad, ms);
        }
    }
}

/// The ship meets the lines near it: a slow touch of a wall or a roof bumps it back; anything else breaks it (true).
fn hits(p: &Puzzle, g: &mut State, ms: i64) -> bool {
    let at = (g.x / 1_000, g.y / 1_000);
    let mut near = (BODY * 1_000, (0, 0));
    for part in parts(p, g) {
        let side = (at.0 / 1_000 - part.x0 - part.wide / 2).abs();
        if side > part.wide / 2 + 2 * BODY {
            continue;
        }
        part.solids(g, ms, true, |a, b| {
            let (x, y, far) = from_line(a, b, at);
            if far < near.0 {
                near = (far, (x, y));
            }
        });
        for d in &part.drops {
            if let Some(y) = rock_at(d, ms) {
                let (x, y) = (at.0 - d.x * 1_000, at.1 - y * 1_000);
                let most = (BODY + ROCK - 4) * 1_000;
                if x * x + y * y < most * most {
                    return true;
                }
            }
        }
    }
    let (far, (x, y)) = near;
    if far >= BODY * 1_000 {
        return false;
    }
    let (nx, ny) = (x * 1_000 / far.max(1), y * 1_000 / far.max(1));
    let into = -(g.vx * nx + g.vy * ny) / 1_000;
    if far == 0 || ny > FLAT || into > BUMP {
        return true;
    }
    // pushed out, and back a little
    let out = BODY * 1_000 - far;
    g.x += nx * out;
    g.y += ny * out;
    if into > 0 {
        g.vx += nx * into * 14 / 10_000;
        g.vy += ny * into * 14 / 10_000;
        if ms - g.bump_ms > 250 || g.bump_ms < 0 {
            g.bump = [(at.0 - x) / 1_000, (at.1 - y) / 1_000];
            g.bump_ms = ms;
        }
    }
    false
}

/// The pad the ship came down on this tick, and how: None when it met none, else its id, its speed and whether the landing holds.
fn touches(p: &Puzzle, g: &State, was_y: i64, ms: i64) -> Option<(i64, i64, [i64; 3])> {
    for part in parts(p, g) {
        for (i, pad) in part.pads.iter().enumerate() {
            let (x, y) = pad_at(pad, ms);
            let (bx, by) = pad_at(pad, ms - TICK_MS);
            let (px, py) = ((x - bx) * 1_000 / TICK_MS, (y - by) * 1_000 / TICK_MS);
            let foot = g.y / 1_000 - FOOT * 1_000;
            let over = (g.x / 1_000 - x).abs() <= (pad.half + EDGE) * 1_000;
            if over && g.vy <= py && foot <= y && was_y / 1_000 - FOOT * 1_000 > by - 6_000 {
                return Some((part.n * 100 + i as i64, g.vx - px, [py - g.vy, (g.vx - px).abs(), g.turn.abs()]));
            }
        }
    }
    None
}

/// A tick in the air.
fn fly(p: &Puzzle, g: &mut State, ms: i64) {
    let Some(part) = part_of(p, g, g.x / FINE) else { return };
    let (x0, tall) = (parts(p, g)[0].x0, part.tall);
    let end = parts(p, g).last().map_or(0, |l| l.x0 + l.wide);
    let [pull, air, _] = WORLDS[part.world as usize];
    let (mut ax, mut ay) = (wind_at(part, ms) - g.vx * air / 1_000, -pull * 1_000 - g.vy * air / 1_000);
    let (ux, uy) = (g.x / FINE, g.y / FINE);
    for fan in &part.fans {
        if (ux - fan.x).abs() <= fan.w / 2 && (fan.y..=fan.y + fan.h).contains(&uy) {
            ax += fan.ax * 1_000;
            ay += fan.ay * 1_000;
        }
    }
    let push = push(part, g);
    g.burns = g.keys & ENGINE > 0 && g.fuel > 0 && !g.cut;
    if g.burns {
        ax += push * sine(g.turn) / 10;
        ay += push * cosine(g.turn) / 10;
        g.fuel -= 1;
        g.burnt += 1;
        if p.level > 0 && g.burnt % 20 == 0 {
            g.used += 1;
        }
    }
    let way = i64::from(g.keys & RIGHT > 0) - i64::from(g.keys & LEFT > 0);
    turn(g, way);
    g.vx = (g.vx + ax * TICK_MS / 1_000).clamp(-FASTEST, FASTEST);
    g.vy = (g.vy + ay * TICK_MS / 1_000).clamp(-FASTEST, FASTEST);
    let was_y = g.y;
    g.x += g.vx * TICK_MS;
    g.y += g.vy * TICK_MS;
    // the world's sides and its top hold the ship in
    let (lo, hi) = ((x0 + BODY) * FINE, (end - BODY) * FINE);
    if g.x < lo || g.x > hi {
        g.x = g.x.clamp(lo, hi);
        g.vx = -g.vx * 3 / 10;
    }
    if g.y > (tall - BODY) * FINE {
        g.y = (tall - BODY) * FINE;
        g.vy = g.vy.min(0);
    }
    if let Some((id, along, how)) = touches(p, g, was_y, ms) {
        if (0..3).any(|i| how[i] > SAFE[i]) {
            return crash(p, g, ms);
        }
        g.soft = (0..3).all(|i| how[i] <= SOFT[i]);
        if !g.soft && p.level > 0 && !g.done.contains(&id) {
            g.used += ROUGH;
        }
        (g.on, g.vx, g.rest, g.cut, g.burns, g.down_ms) = (id, along, 0, g.keys & ENGINE > 0, false, ms);
        return;
    }
    if hits(p, g, ms) {
        return crash(p, g, ms);
    }
    if p.level == 0 || !g.cans.is_empty() || p.part.as_ref().is_some_and(|part| !part.cans.is_empty()) {
        take_cans(p, g);
    }
}

/// The ship turned by the side held, or standing up by itself.
fn turn(g: &mut State, way: i64) {
    let want = if way != 0 { way * TURN } else { (-g.turn * 2).clamp(-STAND, STAND) };
    let most = TURN_ACC * TICK_MS / 1_000;
    g.spin += (want - g.spin).clamp(-most, most);
    g.turn += g.spin * TICK_MS / 1_000;
    if g.turn.abs() > LEAN {
        g.turn = g.turn.clamp(-LEAN, LEAN);
        g.spin = 0;
    }
}

fn take_cans(p: &Puzzle, g: &mut State) {
    let (x, y) = (g.x / FINE, g.y / FINE);
    let found = parts(p, g).iter().flat_map(|part| part.cans.iter().enumerate().map(|(i, can)| (part.n * 100 + i as i64, *can)));
    let near = found.filter(|(id, _)| !g.cans.contains(id)).find(|(_, can)| (can[0] - x).pow(2) + (can[1] - y).pow(2) < REACH * REACH);
    if let Some((id, _)) = near {
        g.cans.push(id);
        g.fuel = (g.fuel + CAN).min(p.tank);
    }
}

impl Arcade for SoftLanding {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 100_000);
        let n = held(s.level, 0, LEVELS as i64);
        match levels::ALL.get((n as usize).wrapping_sub(1)) {
            Some(level) => level.puzzle(n, seed, play_s),
            None => Puzzle { seed, play_s, lives: LIVES, tank: TANK, ..Puzzle::default() },
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            x: 0,
            y: 0,
            vx: 0,
            vy: 0,
            turn: 0,
            spin: 0,
            keys: 0,
            burns: false,
            fuel: p.tank,
            burnt: 0,
            used: 0,
            lives: p.lives,
            on: -1,
            home: if p.air.is_some() { -1 } else { 0 },
            asleep: false,
            cut: false,
            rest: 0,
            stuck: 0,
            wait: 0,
            won: false,
            done: vec![],
            cans: vec![],
            aboard: vec![],
            open_ms: -1,
            down_ms: -1,
            bump_ms: -1,
            crash_ms: -1,
            soft: false,
            bump: [0, 0],
            landed: 0,
            streak: 0,
            saved: 0,
            points: 0,
            gain: 0,
            parts: vec![],
        };
        if p.level == 0 {
            endless::grow(p, &mut g);
        }
        if g.home == 0 {
            g.done.push(0);
        }
        launch(p, &mut g, 0);
        g.cut = false;
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        if g.wait > 0 {
            g.wait -= 1;
            if g.wait > 0 {
                return None;
            }
            if g.won {
                return Some("clear");
            }
            if g.lives == 0 {
                return Some(if p.level > 0 { "crash" } else { "lives" });
            }
            launch(p, g, ms);
            return None;
        }
        if g.asleep {
            return None;
        }
        if g.on < 0 {
            fly(p, g, ms);
        } else if g.keys & ENGINE > 0 && g.fuel > 0 && !g.cut {
            // off the pad, with its speed
            if let Some(pad) = pad_of(p, g, g.on) {
                let ((x, y), (bx, by)) = (pad_at(pad, ms), pad_at(pad, ms - TICK_MS));
                g.vx += (x - bx) * 1_000 / TICK_MS;
                g.vy = ((y - by) * 1_000 / TICK_MS).max(0) + 4_000;
            }
            g.on = -1;
            fly(p, g, ms);
        } else if let Some(pad) = pad_of(p, g, g.on).cloned() {
            stand(p, g, &pad, ms);
            if g.stuck >= STUCK && !g.won {
                lose(p, g);
                g.stuck = 0;
                if g.lives == 0 {
                    return Some(if p.level > 0 { "out" } else { "lives" });
                }
            }
        }
        if p.level == 0 && g.wait == 0 {
            endless::grow(p, g);
        }
        None
    }

    fn input(_p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if !(0..8).contains(&value) {
            return None;
        }
        g.keys = value;
        if value & ENGINE == 0 {
            g.cut = false;
        }
        if value > 0 {
            g.asleep = false;
        }
        None
    }

    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if ms % pilot::EVERY_MS != 0 {
            return None;
        }
        let keys = pilot::keys(p, g, ms);
        (keys != g.keys).then_some(keys)
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"points": g.points, "landed": g.landed});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        let all = parts(p, g);
        !all.is_empty()
            && p.tank > 0
            && all.iter().all(|part| (0..WORLDS.len() as i64).contains(&part.world) && part.rocks.iter().all(|r| !r.is_empty()))
            && (g.on < 0 || pad_of(p, g, g.on).is_some())
            && (g.home < 0 || pad_of(p, g, g.home).is_some())
    }
}
