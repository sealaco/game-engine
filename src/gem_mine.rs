//! Gem Mine: a small cube digs through a mine seen from the side, `COLS` × `ROWS` squares, its tunnels where it goes. All the
//! gems collected clear the mine, and so does the last of its monsters gone.
//!
//! The cube keeps going the way it was last turned, and stops only at what it can't dig. A turn is remembered (`WISH`) until the next
//! square's middle, and one asked just past a middle (`LATE`) still turns there. It shoots one shot straight ahead, along open
//! squares, and then waits `charge` ticks for the next.
//! - Gems: `ROW` of them, each within `ROW_TICKS` of the one before, fill the shot at once and give points.
//! - Sacks: with nothing under it a sack wobbles (`WOBBLE` ticks), then falls, on whatever is there. Down more than one square, or shot, it bursts into gold,
//!   which fills the shot. The cube pushes a sack sideways, through earth too.
//! - Monsters come out of the burrow one by one and follow the tunnels. One may turn into a digger for a while (`warn` ticks before it does) and
//!   goes through earth. They never come out while the cube stands near.
//! - Once the last is out a fruit lies in the mine: eaten, the monsters flee for `feast` ticks and can be eaten, each worth twice the one before.
//! - Stone is never dug, a door opens with the mine's key, a portal leads to the other one, and a pool of lava beside an open square runs out, down
//!   first and then along, and dries again. A gem under it is not lost.
//! - A life lost sends the monsters back; what was dug stays dug.
//!
//! Places are in thousandths of a square (`CELL`). A LEVEL (`settings.level` 1 to `LEVELS`, `levels.rs`) is one drawn mine, the same
//! everywhere (the seed is not read); `State::used` are the lives lost in it, and `stars` the most lost for three stars and for two. Level 0 is the
//! endless game: mine after mine (`maps.rs`), each harder, a life more with every `LIFE_EACH`th. Either ends `clear` (a level won) or `lives`.

use crate::arcade::{Arcade, held, part_seed};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod bot;
pub mod levels;
pub mod maps;

pub use bot::{Skill, think};

/// The levels' number.
pub const LEVELS: usize = levels::ALL.len();

/// The mine, in squares, and a square's side.
pub const COLS: i64 = 11;
pub const ROWS: i64 = 16;
pub const CELL: i64 = 1_000;
const SIZE: usize = (COLS * ROWS) as usize;
/// The ways: up, right, down, left, as a swipe's number; `SHOOT` is a tap's.
const WAYS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
pub const SHOOT: i64 = 4;

/// The cube's speed along a tunnel, through earth and behind a sack (a tick).
const RUN: i64 = 20;
const DIG: i64 = 16;
const PUSH: i64 = 11;
/// A turn asked is kept this long (ticks), and one asked this little past a square's middle goes back to it.
const WISH: i64 = 160;
const LATE: i64 = 220;
/// Gems in a row, and the most ticks from one to the next.
pub const ROW: i64 = 8;
const ROW_TICKS: i64 = 215;
/// A sack with nothing under it wobbles this long (one pushed over a hole only `TIPPED`), then falls faster and faster.
pub const WOBBLE: i64 = 200;
const TIPPED: i64 = 60;
const FALL: i64 = 60;
/// The gold of a burst sack lies this long.
pub const GOLD: i64 = 2_400;
const SHOT: i64 = 70;
/// Nearer than this (both ways) is a touch, and under a falling sack this near is crushed.
const TOUCH: i64 = 560;
const UNDER: i64 = 760;
/// A monster comes out of the burrow in `RISE` ticks, never while the cube is within `NEAR` squares; it stands `WARN` before it turns digger.
pub const RISE: i64 = 120;
const NEAR: i64 = 3;
pub const WARN: i64 = 130;
/// Lava: a pool bubbles this long before it runs, then fills a square every `FLOW`, `POOL` squares in all; each dries after `WET`.
pub const SEEP: i64 = 140;
const FLOW: i64 = 80;
const POOL: i64 = 4;
pub const WET: i64 = 1_500;
/// The pause after a life is lost, and after a mine is cleared.
pub const DYING: i64 = 280;
pub const WON: i64 = 260;
/// The endless game's points, its life with every so many mines, and the most lives.
const GEM_POINTS: i64 = 25;
const ROW_POINTS: i64 = 250;
const GOLD_POINTS: i64 = 100;
const KILL_POINTS: i64 = 250;
const EAT_POINTS: i64 = 200;
const MINE_POINTS: i64 = 500;
const LIFE_EACH: i64 = 3;
const MOST_LIVES: i64 = 5;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s).
    pub play_s: i64,
    pub lives: i64,
    /// 0 (the endless game) or a level, 1 to `LEVELS`.
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, lives: 3, level: 0 }
    }
}

/// How hard a mine is.
#[derive(Serialize, Deserialize, Clone)]
pub struct Hard {
    /// The monsters that come in all, the most at once, and the ticks between two.
    pub monsters: i64,
    pub most: i64,
    pub gap: i64,
    /// A monster's speed along a tunnel (a tick), and how often (%) it takes the best way.
    pub speed: i64,
    pub smart: i64,
    /// The ticks between two turns into a digger (0: never), how long it stays one and its speed through earth.
    pub dig_every: i64,
    pub dig_for: i64,
    pub dig_speed: i64,
    /// The ticks before the cube can shoot again.
    pub charge: i64,
    /// How long the monsters flee (0: no fruit).
    pub feast: i64,
    /// Only the cube's lamp lights the mine (for the screen: no rule reads it).
    pub dark: bool,
}

/// A mine as it starts: its squares row by row (`maps.rs` says each letter) and how hard it is.
#[derive(Serialize, Deserialize, Clone)]
pub struct Mine {
    pub cells: String,
    pub hard: Hard,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub lives: i64,
    /// A level: its gems, the most lives lost for three stars and for two, and its mine. All are left out for the endless game.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub goal: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine: Option<Mine>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Who walks: on the square (`c`, `r`), `far` of the way (`CELL`) to the next one `way`, `v` its speed this tick.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct Walk {
    pub c: i64,
    pub r: i64,
    pub way: usize,
    pub far: i64,
    pub v: i64,
}

impl Walk {
    fn on(c: i64, r: i64, way: usize) -> Walk {
        Walk { c, r, way, far: 0, v: 0 }
    }
    /// Its place, and the square it goes to.
    pub fn x(&self) -> i64 {
        self.c * CELL + WAYS[self.way].0 * self.far
    }
    pub fn y(&self) -> i64 {
        self.r * CELL + WAYS[self.way].1 * self.far
    }
    fn next(&self) -> (i64, i64) {
        (self.c + WAYS[self.way].0, self.r + WAYS[self.way].1)
    }
    /// The square its middle is on.
    fn cell(&self) -> (i64, i64) {
        if self.far * 2 >= CELL { self.next() } else { (self.c, self.r) }
    }
    fn turn_back(&mut self) {
        (self.c, self.r) = self.next();
        self.way = (self.way + 2) % 4;
        self.far = CELL - self.far;
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Sack {
    pub id: i64,
    pub c: i64,
    pub r: i64,
    /// How far off its square's middle a push has it yet, and how far down to the next square it fell.
    pub x: i64,
    pub y: i64,
    /// Ticks it wobbled, its fall's speed (0: it stands) and the squares it fell.
    pub wobble: i64,
    pub v: i64,
    pub fell: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Gold {
    pub c: i64,
    pub r: i64,
    /// The ticks it lies yet.
    pub left: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Monster {
    pub id: i64,
    pub at: Walk,
    /// Ticks before it is out of the burrow.
    pub rise: i64,
    /// Ticks before it next turns into a digger, those it stands before it does, and those it is one yet.
    pub calm: i64,
    pub warn: i64,
    pub dig: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Shot {
    pub x: i64,
    pub y: i64,
    pub way: usize,
}

/// A pool's square: how many squares it fills yet, and the ticks it has bubbled.
#[derive(Serialize, Deserialize, Clone)]
pub struct Pool {
    pub c: i64,
    pub r: i64,
    pub left: i64,
    pub warm: i64,
}

/// A tunnel's square under lava, and for how long.
#[derive(Serialize, Deserialize, Clone)]
pub struct Wet {
    pub c: i64,
    pub r: i64,
    pub age: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The mine's number in the endless game, from 0.
    pub map: i64,
    pub hard: Hard,
    /// The mine now, a letter a square (`maps.rs`).
    pub cells: String,
    /// Where the cube starts, the burrow and where the fruit comes.
    pub home: [i64; 2],
    pub burrow: [i64; 2],
    pub spot: [i64; 2],
    pub cube: Walk,
    /// Whether it was ever turned: until then it stands.
    pub awake: bool,
    pub pushing: bool,
    /// The turn asked (-1: none) and the ticks it is kept.
    pub wish: i64,
    pub wish_left: i64,
    pub sacks: Vec<Sack>,
    pub gold: Vec<Gold>,
    pub monsters: Vec<Monster>,
    /// Monsters that came out, the ticks before the next, and those gone for good.
    pub out: i64,
    pub due: i64,
    pub killed: i64,
    pub shot: Option<Shot>,
    /// Ticks before the next shot (0: ready), the shots made and the taps that had nowhere to shoot.
    pub charge: i64,
    pub shots: i64,
    pub dry: i64,
    pub pools: Vec<Pool>,
    pub wet: Vec<Wet>,
    /// The fruit: 0 not yet, 1 there, 2 eaten; the ticks the monsters flee yet, and those eaten in this one.
    pub fruit: i64,
    pub feast: i64,
    pub eaten: i64,
    /// The gems in a row, the ticks before the row breaks, and the rows made.
    pub row: i64,
    pub row_left: i64,
    pub rows: i64,
    /// The gems collected, in all.
    pub gems: i64,
    /// The endless game's points; in a level its gems.
    pub points: i64,
    pub lives: i64,
    /// The lives lost, and given.
    pub used: i64,
    pub saved: i64,
    /// A pause: its ticks left, and why: `monster`, `sack`, `lava` (a life lost) or `clear`; else empty.
    pub pause: i64,
    pub why: String,
    dice: i64,
}

pub struct GemMine;

fn inside(c: i64, r: i64) -> bool {
    (0..COLS).contains(&c) && (0..ROWS).contains(&r)
}

/// An open square: dug, whatever lies in it.
fn is_open(cell: u8) -> bool {
    matches!(cell, b'_' | b'o' | b'k' | b'O')
}

impl State {
    /// The square's letter (stone outside the mine).
    fn cell(&self, c: i64, r: i64) -> u8 {
        if inside(c, r) { self.cells.as_bytes()[(r * COLS + c) as usize] } else { b'#' }
    }
    fn set(&mut self, c: i64, r: i64, to: &str) {
        let i = (r * COLS + c) as usize;
        self.cells.replace_range(i..=i, to);
    }
    fn open(&self, c: i64, r: i64) -> bool {
        is_open(self.cell(c, r))
    }
    /// The square dug: earth, or the earth round a gem or a key.
    fn dig(&mut self, c: i64, r: i64) {
        match self.cell(c, r) {
            b'.' => self.set(c, r, "_"),
            b'*' => self.set(c, r, "o"),
            b'K' => self.set(c, r, "k"),
            _ => {}
        }
    }
    /// The sack on the square, or falling through it.
    fn sack_at(&self, c: i64, r: i64) -> Option<usize> {
        self.sacks.iter().position(|s| s.c == c && (s.r == r || (s.y > 0 && s.r + 1 == r)))
    }
    fn solid(&self, c: i64, r: i64) -> bool {
        matches!(self.cell(c, r), b'#' | b'D' | b'~')
    }
    fn roll(&mut self, n: i64) -> i64 {
        self.dice = self.dice * 48_271 % 2_147_483_647;
        self.dice % n
    }
    pub fn won(&self) -> bool {
        self.why == "clear"
    }

    /// Each square's steps from (`c`, `r`) (-1: no way there), over the squares `through` lets by; the two portals are one.
    fn steps(&self, c: i64, r: i64, through: impl Fn(i64, i64) -> bool) -> [i16; SIZE] {
        let mut steps = [-1i16; SIZE];
        let mut line = Vec::with_capacity(SIZE);
        let mark = |steps: &mut [i16; SIZE], line: &mut Vec<(i64, i64)>, c: i64, r: i64, n: i16| {
            for (c, r) in [Some((c, r)), self.other_portal(c, r)].into_iter().flatten() {
                let i = (r * COLS + c) as usize;
                if steps[i] < 0 {
                    steps[i] = n;
                    line.push((c, r));
                }
            }
        };
        mark(&mut steps, &mut line, c, r, 0);
        let mut head = 0;
        while let Some(&(c, r)) = line.get(head) {
            head += 1;
            let n = steps[(r * COLS + c) as usize] + 1;
            for (dc, dr) in WAYS {
                let (c, r) = (c + dc, r + dr);
                if inside(c, r) && through(c, r) {
                    mark(&mut steps, &mut line, c, r, n);
                }
            }
        }
        steps
    }
    fn other_portal(&self, c: i64, r: i64) -> Option<(i64, i64)> {
        if self.cell(c, r) != b'O' {
            return None;
        }
        let here = (r * COLS + c) as usize;
        let there = self.cells.bytes().enumerate().position(|(i, cell)| cell == b'O' && i != here)? as i64;
        Some((there % COLS, there / COLS))
    }
    /// Whoever arrives on the square `at` in a portal is in the other one.
    fn land(&self, at: &mut Walk) {
        (at.c, at.r) = at.next();
        at.far = 0;
        if let Some((c, r)) = self.other_portal(at.c, at.r) {
            (at.c, at.r) = (c, r);
        }
    }
}

/// Points of the endless game (a level counts only its gems).
fn score(p: &Puzzle, g: &mut State, points: i64) {
    if p.level == 0 {
        g.points += points;
    }
}

/// A life lost: everything stands still a moment.
fn lose(g: &mut State, why: &str) {
    if g.pause == 0 {
        g.lives -= 1;
        g.used += 1;
        g.pause = DYING;
        g.why = why.into();
    }
}

fn kill(p: &Puzzle, g: &mut State, i: usize, points: i64) {
    g.monsters.remove(i);
    g.killed += 1;
    score(p, g, points);
}

// ---------------------------------------------------------------- the cube

/// What stands in the cube's way into the square beside (`c`, `r`), `way`.
enum Ahead {
    Free,
    /// The sack it would push.
    Push(usize),
    Shut,
}

fn ahead(g: &State, c: i64, r: i64, way: usize) -> Ahead {
    let (dc, dr) = WAYS[way];
    let (nc, nr) = (c + dc, r + dr);
    if g.solid(nc, nr) {
        return Ahead::Shut;
    }
    let Some(i) = g.sack_at(nc, nr) else { return Ahead::Free };
    let (sack, to) = (&g.sacks[i], nc + dc);
    let free = dr == 0
        && sack.v == 0
        && sack.wobble == 0
        && sack.x == 0
        && matches!(g.cell(to, nr), b'.' | b'_')
        && g.sack_at(to, nr).is_none()
        && !g.monsters.iter().any(|m| (m.at.x() - to * CELL).abs() < CELL && (m.at.y() - nr * CELL).abs() < CELL);
    if free { Ahead::Push(i) } else { Ahead::Shut }
}

/// The cube sets off from a square's middle `way`, if it can.
fn set_off(g: &mut State, way: usize) -> bool {
    let (c, r) = (g.cube.c, g.cube.r);
    let (dc, _) = WAYS[way];
    g.pushing = false;
    match ahead(g, c, r, way) {
        Ahead::Shut => return false,
        Ahead::Push(i) => {
            g.pushing = true;
            g.dig(c + dc, r);
            g.dig(c + 2 * dc, r);
            let hole = g.open(c + 2 * dc, r + 1) && g.sack_at(c + 2 * dc, r + 1).is_none();
            let sack = &mut g.sacks[i];
            sack.c += dc;
            sack.x = -dc * CELL;
            sack.wobble = if hole { WOBBLE - TIPPED } else { 0 };
        }
        Ahead::Free => {}
    }
    g.cube.way = way;
    true
}

/// A turn asked while the cube is between two squares: back at once, or at the middle it has just passed.
fn steer(g: &mut State) {
    if g.wish < 0 || g.cube.far == 0 {
        return;
    }
    let wish = g.wish as usize;
    if wish == g.cube.way {
        g.wish = -1;
    } else if wish == (g.cube.way + 2) % 4 {
        g.cube.turn_back();
        g.wish = -1;
    } else if g.cube.far <= LATE && !g.pushing && g.cell(g.cube.c, g.cube.r) != b'O' && !matches!(ahead(g, g.cube.c, g.cube.r, wish), Ahead::Shut) {
        g.cube.turn_back();
    }
}

fn walk_cube(p: &Puzzle, g: &mut State) {
    g.cube.v = 0;
    if !g.awake {
        return;
    }
    steer(g);
    let mut left = None;
    loop {
        if g.cube.far == 0 {
            let asked = g.wish >= 0 && set_off(g, g.wish as usize);
            if asked {
                g.wish = -1;
            } else if !set_off(g, g.cube.way) {
                break;
            }
        }
        let (c, r) = g.cube.next();
        let speed = if g.pushing { PUSH } else if g.open(c, r) { RUN } else { DIG };
        g.cube.v = speed;
        let step = left.unwrap_or(speed).min(CELL - g.cube.far);
        g.cube.far += step;
        if g.cube.far * 2 >= CELL {
            g.dig(c, r);
            collect(p, g, c, r);
        }
        if g.cube.far < CELL {
            break;
        }
        let mut cube = g.cube;
        g.land(&mut cube);
        g.cube = cube;
        g.pushing = false;
        left = Some(left.unwrap_or(speed) - step);
        if left == Some(0) {
            break;
        }
    }
    if g.wish >= 0 {
        g.wish_left -= 1;
        if g.wish_left <= 0 {
            g.wish = -1;
        }
    }
}

/// What lies on the square the cube came to.
fn collect(p: &Puzzle, g: &mut State, c: i64, r: i64) {
    match g.cell(c, r) {
        b'o' => {
            g.set(c, r, "_");
            g.gems += 1;
            if p.level > 0 {
                g.points += 1;
            }
            score(p, g, GEM_POINTS);
            g.row = if g.row_left > 0 { g.row + 1 } else { 1 };
            g.row_left = ROW_TICKS;
            if g.row == ROW {
                g.rows += 1;
                g.row = 0;
                g.charge = 0;
                score(p, g, ROW_POINTS);
            }
        }
        b'k' => {
            g.set(c, r, "_");
            g.cells = g.cells.replace('D', "_");
        }
        _ => {}
    }
    if let Some(i) = g.gold.iter().position(|gold| gold.c == c && gold.r == r) {
        g.gold.remove(i);
        g.charge = 0;
        score(p, g, GOLD_POINTS);
    }
    if g.fruit == 1 && g.spot == [c, r] {
        g.fruit = 2;
        g.feast = g.hard.feast;
        g.eaten = 0;
    }
}

fn shoot(g: &mut State) {
    if g.charge > 0 || g.shot.is_some() {
        return;
    }
    let (x, y) = (g.cube.x(), g.cube.y());
    let (dx, dy) = WAYS[g.cube.way];
    let (c, r) = (round(x + dx * 600), round(y + dy * 600));
    // straight into earth there is no shot, unless a monster comes through it
    let near = g.monsters.iter().any(|m| {
        let (ahead, aside) = ((m.at.x() - x) * dx + (m.at.y() - y) * dy, (m.at.x() - x) * dy + (m.at.y() - y) * dx);
        (0..CELL * 3 / 2).contains(&ahead) && aside.abs() < TOUCH
    });
    if !g.open(c, r) && !near {
        g.dry += 1;
        return;
    }
    g.shot = Some(Shot { x, y, way: g.cube.way });
    g.shots += 1;
    g.charge = g.hard.charge;
}

/// The square a place is on.
fn round(x: i64) -> i64 {
    (x + CELL / 2).div_euclid(CELL)
}

fn fly(p: &Puzzle, g: &mut State) {
    let Some(mut shot) = g.shot.take() else { return };
    let (dx, dy) = WAYS[shot.way];
    shot.x += dx * SHOT;
    shot.y += dy * SHOT;
    if let Some(i) = g.monsters.iter().position(|m| m.rise == 0 && touch(shot.x, shot.y, m.at.x(), m.at.y())) {
        return kill(p, g, i, KILL_POINTS);
    }
    let (c, r) = (round(shot.x + dx * 300), round(shot.y + dy * 300));
    if let Some(i) = g.sack_at(c, r) {
        let sack = g.sacks.remove(i);
        g.dig(sack.c, sack.r);
        g.gold.push(Gold { c, r, left: GOLD });
        return;
    }
    if g.open(c, r) {
        g.shot = Some(shot);
    }
}

fn touch(ax: i64, ay: i64, bx: i64, by: i64) -> bool {
    (ax - bx).abs() < TOUCH && (ay - by).abs() < TOUCH
}

// ---------------------------------------------------------------- the sacks

fn move_sacks(p: &Puzzle, g: &mut State) {
    for i in (0..g.sacks.len()).rev() {
        let s = g.sacks[i].clone();
        if s.x != 0 {
            g.sacks[i].x -= s.x.signum() * s.x.abs().min(PUSH);
            continue;
        }
        let held = |g: &State, r: i64| !g.open(s.c, r + 1) || g.sack_at(s.c, r + 1).is_some_and(|j| j != i);
        if s.v == 0 {
            let wobble = if held(g, s.r) { 0 } else { s.wobble + 1 };
            g.sacks[i].wobble = wobble;
            if wobble >= WOBBLE {
                g.dig(s.c, s.r);
                g.sacks[i] = Sack { v: 10, wobble: 0, fell: 0, ..s };
            }
            continue;
        }
        let sack = &mut g.sacks[i];
        sack.v = (s.v + 1).min(FALL);
        sack.y += sack.v;
        let (x, y) = (s.c * CELL, s.r * CELL + sack.y);
        let down = sack.y >= CELL;
        let crushed = |at: &Walk| (at.x() - x).abs() < 620 && (0..UNDER).contains(&(at.y() - y));
        if crushed(&g.cube) {
            lose(g, "sack");
        }
        while let Some(m) = g.monsters.iter().position(|m| m.rise == 0 && crushed(&m.at)) {
            kill(p, g, m, KILL_POINTS);
        }
        if !down {
            continue;
        }
        let (r, fell) = (s.r + 1, s.fell + 1);
        let sack = &mut g.sacks[i];
        (sack.r, sack.fell) = (r, fell);
        sack.y -= CELL;
        if !held(g, r) {
            continue;
        }
        g.sacks[i] = Sack { y: 0, v: 0, ..g.sacks[i].clone() };
        // never at rest on a gem or a key: it would be lost under it
        if fell > 1 || g.cell(s.c, r) != b'_' {
            g.sacks.remove(i);
            g.gold.push(Gold { c: s.c, r, left: GOLD });
        }
    }
    g.gold.retain_mut(|gold| {
        gold.left -= 1;
        gold.left > 0
    });
}

// ---------------------------------------------------------------- the monsters

/// One more out of the burrow, when it is time, there is room and the cube is not near.
fn come_out(g: &mut State) {
    if g.out == g.hard.monsters {
        if g.fruit == 0 && g.hard.feast > 0 && g.hard.monsters > 0 && g.monsters.iter().all(|m| m.rise == 0) {
            g.fruit = 1;
        }
        return;
    }
    g.due = (g.due - 1).max(0);
    let [c, r] = g.burrow;
    let (cc, cr) = g.cube.cell();
    if g.due > 0 || g.monsters.len() as i64 >= g.hard.most || (cc - c).abs() + (cr - r).abs() < NEAR || g.sack_at(c, r).is_some() {
        return;
    }
    let calm = if g.hard.dig_every > 0 { g.hard.dig_every / 2 + g.roll(g.hard.dig_every) } else { 0 };
    g.monsters.push(Monster { id: g.map * 100 + g.out + g.used * 1_000, at: Walk::on(c, r, 2), rise: RISE, calm, warn: 0, dig: 0 });
    g.out += 1;
    g.due = g.hard.gap;
}

/// The way a monster on a square's middle goes on, if it can go at all.
fn choose(g: &mut State, i: usize, far: &[i16; SIZE], through: &[i16; SIZE]) -> Option<usize> {
    let Monster { at, dig, .. } = g.monsters[i];
    let digs = dig > 0 && g.feast == 0;
    let ways: Vec<usize> = (0..4)
        .filter(|&w| {
            let (c, r) = (at.c + WAYS[w].0, at.r + WAYS[w].1);
            g.sack_at(c, r).is_none() && if digs { !g.solid(c, r) } else { g.open(c, r) }
        })
        .collect();
    // it turns round only at a dead end, and when it flees
    let back = (at.way + 2) % 4;
    let on: Vec<usize> = ways.iter().copied().filter(|&w| w != back || g.feast > 0).collect();
    let on = if on.is_empty() { ways } else { on };
    if on.is_empty() {
        return None;
    }
    let lost = g.roll(100) >= if digs || g.feast > 0 { 90 } else { g.hard.smart };
    if lost {
        return Some(on[g.roll(on.len() as i64) as usize]);
    }
    let (cc, cr) = g.cube.cell();
    let steps = |w: usize| {
        let (c, r) = (at.c + WAYS[w].0, at.r + WAYS[w].1);
        let (c, r) = g.other_portal(c, r).unwrap_or((c, r));
        let n = if digs { through } else { far }[(r * COLS + c) as usize] as i64;
        // no way there: nearer as the crow flies
        if n < 0 { 1_000 + (c - cc).abs() + (r - cr).abs() } else { n }
    };
    if g.feast > 0 { on.into_iter().max_by_key(|&w| steps(w)) } else { on.into_iter().min_by_key(|&w| steps(w)) }
}

fn move_monsters(g: &mut State) {
    come_out(g);
    let (cc, cr) = g.cube.cell();
    let mut maps = None;
    for i in 0..g.monsters.len() {
        let m = &mut g.monsters[i];
        m.at.v = 0;
        if m.rise > 0 {
            m.rise -= 1;
            continue;
        }
        if m.warn > 0 {
            m.warn -= 1;
            if m.warn == 0 {
                m.dig = g.hard.dig_for;
            }
            continue;
        }
        m.calm = (m.calm - 1).max(0);
        m.dig = (m.dig - 1).max(0);
        let mut left = None;
        loop {
            if g.monsters[i].at.far == 0 {
                let m = &mut g.monsters[i];
                if m.dig == 0 && m.calm == 0 && g.hard.dig_every > 0 && g.feast == 0 {
                    m.warn = WARN;
                    m.calm = g.hard.dig_every + g.hard.dig_for;
                    break;
                }
                let (far, through) = maps.get_or_insert_with(|| {
                    (g.steps(cc, cr, |c, r| g.open(c, r) && g.sack_at(c, r).is_none()), g.steps(cc, cr, |c, r| !g.solid(c, r) && g.sack_at(c, r).is_none()))
                });
                let (far, through) = (*far, *through);
                let Some(way) = choose(g, i, &far, &through) else { break };
                g.monsters[i].at.way = way;
            }
            let Monster { mut at, dig, .. } = g.monsters[i];
            let (c, r) = at.next();
            let speed = match (g.feast > 0, g.open(c, r)) {
                (true, _) => g.hard.speed * 60 / 100,
                (_, false) => g.hard.dig_speed,
                _ if dig > 0 => g.hard.speed * 110 / 100,
                _ => g.hard.speed,
            };
            at.v = speed;
            let step = left.unwrap_or(speed).min(CELL - at.far);
            at.far += step;
            if at.far * 2 >= CELL {
                g.dig(c, r);
            }
            let there = at.far == CELL;
            if there {
                g.land(&mut at);
            }
            g.monsters[i].at = at;
            left = Some(left.unwrap_or(speed) - step);
            if !there || left == Some(0) {
                break;
            }
        }
    }
}

/// The cube and a monster meet: it is eaten, or a life is lost.
fn meet(p: &Puzzle, g: &mut State) {
    let (x, y) = (g.cube.x(), g.cube.y());
    while let Some(i) = g.monsters.iter().position(|m| m.rise == 0 && touch(x, y, m.at.x(), m.at.y())) {
        if g.feast == 0 {
            return lose(g, "monster");
        }
        g.eaten += 1;
        kill(p, g, i, EAT_POINTS << (g.eaten - 1).min(6));
    }
}

// ---------------------------------------------------------------- the lava

/// The next square a pool fills: of those open beside or under what it has filled, the lowest, then the nearest.
fn runs_to(g: &State, pool: &Pool) -> Option<(i64, i64)> {
    let mut line = vec![(pool.c, pool.r)];
    let mut best: Option<(i64, i64)> = None;
    let mut head = 0;
    while head < line.len() {
        let (c, r) = line[head];
        head += 1;
        for (dc, dr) in [(0, 1), (-1, 0), (1, 0)] {
            let to = (c + dc, r + dr);
            if line.contains(&to) {
                continue;
            }
            if g.wet.iter().any(|w| (w.c, w.r) == to) {
                line.push(to);
            } else if g.open(to.0, to.1) && g.cell(to.0, to.1) != b'O' && g.sack_at(to.0, to.1).is_none() && best.is_none_or(|b| to.1 > b.1) {
                best = Some(to);
            }
        }
    }
    best
}

fn run_lava(p: &Puzzle, g: &mut State) {
    for i in (0..g.pools.len()).rev() {
        let pool = g.pools[i].clone();
        let to = runs_to(g, &pool);
        let warm = if pool.warm > 0 || to.is_some() { pool.warm + 1 } else { 0 };
        g.pools[i].warm = warm;
        if warm < SEEP || (warm - SEEP) % FLOW != 0 {
            continue;
        }
        if let Some((c, r)) = to {
            g.wet.push(Wet { c, r, age: 0 });
            g.pools[i].left -= 1;
            // run dry, it is cold stone
            if g.pools[i].left == 0 {
                g.pools.remove(i);
                g.set(pool.c, pool.r, "#");
            }
        }
    }
    g.wet.retain_mut(|w| {
        w.age += 1;
        w.age < WET
    });
    let burns = |at: &Walk| g.wet.iter().any(|w| w.age > 25 && touch(at.x(), at.y(), w.c * CELL, w.r * CELL));
    let cube = burns(&g.cube);
    let burnt: Vec<usize> = (0..g.monsters.len()).rev().filter(|&i| g.monsters[i].rise == 0 && burns(&g.monsters[i].at)).collect();
    for i in burnt {
        kill(p, g, i, KILL_POINTS);
    }
    if cube {
        lose(g, "lava");
    }
}

// ---------------------------------------------------------------- the play

/// The mine laid out: what it holds read from its letters, the rest of the state as it was.
fn enter(g: &mut State, mine: &Mine) {
    let found = |letter: u8| mine.cells.bytes().position(|c| c == letter).map(|i| [i as i64 % COLS, i as i64 / COLS]);
    let all = |letter: u8| {
        let cells = mine.cells.clone();
        (0..SIZE).filter(move |&i| cells.as_bytes()[i] == letter).map(|i| (i as i64 % COLS, i as i64 / COLS))
    };
    g.home = found(b'C').unwrap_or([5, 14]);
    g.burrow = found(b'B').unwrap_or([5, 0]);
    g.spot = found(b'F').unwrap_or(g.burrow);
    g.sacks = all(b'$').enumerate().map(|(id, (c, r))| Sack { id: id as i64, c, r, x: 0, y: 0, wobble: 0, v: 0, fell: 0 }).collect();
    g.pools = all(b'~').map(|(c, r)| Pool { c, r, left: POOL, warm: 0 }).collect();
    g.cells = mine.cells.replace(['C', 'B', 'F'], "_").replace('$', ".");
    g.hard = mine.hard.clone();
    g.gold = vec![];
    g.out = 0;
    g.killed = 0;
    g.fruit = 0;
    g.charge = 0;
    g.row_left = 0;
    begin_life(g);
}

/// The cube at its start and the monsters back in the burrow; the earth, the sacks and the gold stay.
fn begin_life(g: &mut State) {
    let [c, r] = g.home;
    g.cube = Walk::on(c, r, 1);
    g.awake = false;
    g.pushing = false;
    g.wish = -1;
    g.out -= g.monsters.len() as i64;
    g.monsters = vec![];
    g.due = g.hard.gap / 2;
    g.shot = None;
    g.feast = 0;
    g.wet = vec![];
    // nothing stands on its start
    if let Some(i) = g.sack_at(c, r) {
        g.sacks.remove(i);
        g.gold.push(Gold { c, r, left: GOLD });
    }
}

impl Arcade for GemMine {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let n = held(s.level, 0, LEVELS as i64);
        let mine = levels::ALL.get((n as usize).wrapping_sub(1)).map(levels::Level::mine);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 100_000),
            lives: held(s.lives, 1, MOST_LIVES),
            level: n,
            goal: mine.as_ref().map_or(0, |m| m.cells.bytes().filter(|&c| c == b'*' || c == b'o').count() as i64),
            stars: mine.as_ref().map(|_| [0, 1]),
            mine,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mine = p.mine.clone().unwrap_or_else(|| maps::endless(p.seed, 0));
        let mut g = State {
            map: 0,
            hard: mine.hard.clone(),
            cells: String::new(),
            home: [0, 0],
            burrow: [0, 0],
            spot: [0, 0],
            cube: Walk::on(0, 0, 1),
            awake: false,
            pushing: false,
            wish: -1,
            wish_left: 0,
            sacks: vec![],
            gold: vec![],
            monsters: vec![],
            out: 0,
            due: 0,
            killed: 0,
            shot: None,
            charge: 0,
            shots: 0,
            dry: 0,
            pools: vec![],
            wet: vec![],
            fruit: 0,
            feast: 0,
            eaten: 0,
            row: 0,
            row_left: 0,
            rows: 0,
            gems: 0,
            points: 0,
            lives: p.lives,
            used: 0,
            saved: 0,
            pause: 0,
            why: String::new(),
            dice: (part_seed(if p.level > 0 { p.level as u64 } else { p.seed }, "gem_mine.dice", 0) % 2_147_483_646) as i64 + 1,
        };
        enter(&mut g, &mine);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, _ms: i64) -> Option<&'static str> {
        if g.pause > 0 {
            g.pause -= 1;
            if g.pause > 0 {
                return None;
            }
            let won = g.won();
            g.why.clear();
            if won && p.level > 0 {
                return Some("clear");
            }
            if won {
                g.map += 1;
                if g.map % LIFE_EACH == 0 && g.lives < MOST_LIVES {
                    g.lives += 1;
                    g.saved += 1;
                }
                g.monsters.clear();
                enter(g, &maps::endless(p.seed, g.map));
            } else if g.lives == 0 {
                return Some("lives");
            } else {
                begin_life(g);
            }
            return None;
        }
        g.charge = (g.charge - 1).max(0);
        g.row_left = (g.row_left - 1).max(0);
        g.feast = (g.feast - 1).max(0);
        walk_cube(p, g);
        move_sacks(p, g);
        move_monsters(g);
        fly(p, g);
        run_lava(p, g);
        meet(p, g);
        let gems = g.cells.bytes().any(|c| c == b'*' || c == b'o');
        if g.pause == 0 && (!gems || (g.hard.monsters > 0 && g.killed == g.hard.monsters)) {
            score(p, g, MINE_POINTS);
            g.pause = WON;
            g.why = "clear".into();
        }
        None
    }

    fn input(_p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if g.pause > 0 {
            return None;
        }
        match value {
            0..=3 => {
                g.wish = value;
                g.wish_left = WISH;
                g.awake = true;
            }
            SHOOT => shoot(g),
            _ => {}
        }
        None
    }

    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        think(p, g, ms, &Skill::GOOD)
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"points": g.points, "gems": g.gems, "mines": g.map});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        let walks = |w: &Walk| inside(w.c, w.r) && w.way < 4 && (0..=CELL).contains(&w.far);
        g.cells.len() == SIZE
            && g.cells.is_ascii()
            && (0..=LEVELS as i64).contains(&p.level)
            && (p.level == 0 || p.mine.is_some())
            && p.mine.as_ref().is_none_or(|m| m.cells.len() == SIZE && m.cells.is_ascii())
            && inside(g.home[0], g.home[1])
            && inside(g.burrow[0], g.burrow[1])
            && walks(&g.cube)
            && g.wish < 4
            && g.monsters.iter().all(|m| walks(&m.at))
            && g.sacks.iter().all(|s| inside(s.c, s.r))
            && g.pools.iter().all(|w| inside(w.c, w.r))
            && g.shot.as_ref().is_none_or(|s| s.way < 4)
            && (1..2_147_483_647).contains(&g.dice)
    }
}
