//! Marble Run: a chain of coloured marbles rolls along one winding track toward a hole. Tap where to shoot: the
//! marble in the shooter flies that way and joins the chain where it hits; three or more of a colour together pop.
//! What a pop leaves behind a gap waits there, and rolls back when both sides of the gap are one colour: a new pop
//! where they meet counts more (`chain`). A tap on the shooter swaps its marble with the next one. The marbles never
//! end: they come faster, and in more colours, the more have popped. The first to reach the hole ends the game.
//! Beside that endless game, 50 levels (`levels.rs`): a chain of a fixed length on a track of its own, to clear with as few
//! shots as you can (the whole chain gone ends "clear"). A level's chain may hold marbles the endless game never has: a
//! stone matches nothing and goes when both its neighbours have burst, ice takes no part until a burst beside it thaws it,
//! a bomb blows up all around it when a shot lands beside it, and a tunnel hides a stretch of the track from the shots.
//! The field is `W` × `H` units; places are kept in thousandths of a unit, and along the track from its start.

pub mod levels;

use crate::arcade::{Arcade, TICK_MS, aim, held, isqrt, part_seed};
use crate::rng::Rng;
use levels::{LEVELS, TRACKS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ops::Range;

/// The field, in units, and the shooter's place in it.
pub const W: i64 = 1_000;
pub const H: i64 = 1_500;
pub const AT: [i64; 2] = [520, 760];
/// A tap this near the shooter (units) swaps its two marbles.
const SWAP: i64 = 90;
/// A marble's width along the track.
const D: i64 = 64_000;
/// A shot this near a marble's middle has hit it.
const HIT: i64 = 58_000;
/// Marbles this near each other (past touching) are together.
const SLACK: i64 = 500;
/// The track's points stand this far apart.
const STEP: i64 = 10_000;
/// The endless game's track: its corners, the start (above the field) first and the hole last (units); each is rounded.
const CORNERS: [[i64; 2]; 10] = [
    [60, -80],
    [60, 1_440],
    [940, 1_440],
    [940, 60],
    [195, 60],
    [195, 1_305],
    [805, 1_305],
    [805, 200],
    [340, 200],
    [340, 940],
];
/// How far from a corner its bend begins, at most (units).
const BEND: i64 = 300;
/// A shot's way in a tick, and how quickly the chain and a part rolling back gain speed (thousandths a tick).
const SHOT: i64 = 13_000;
const EASE: i64 = 40;
const PULL: i64 = 16;
const MOST_PULL: i64 = 5_500;
/// The chain rolls in this fast (thousandths a tick) until its front is `INTRO` % along the track.
const RUSH: i64 = 4_500;
const INTRO: i64 = 28;
/// Once one is in the hole, the rest follow this fast, for this long at most (ticks).
const FALL: i64 = 34_000;
const FALL_TICKS: i64 = 240;
/// The marbles popped before the fourth, fifth and sixth colour come.
const MORE: [i64; 3] = [40, 130, 280];
pub const COLOURS: usize = 6;
/// What a marble is besides a colour (0 to 5): a stone or a bomb. A level's chain is listed in these and, for ice,
/// `ICE` + the colour.
pub const STONE: usize = 6;
pub const BOMB: usize = 7;
pub const ICE: usize = 8;
/// The time between two shots.
const RELOAD_MS: i64 = 220;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s): it ends at the hole long before.
    pub play_s: i64,
    /// The chain's speed at the start and its most (units a second), and what a hundred marbles popped add.
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The time between two shots.
    pub reload_ms: i64,
    /// 0 the endless game, or a level (1 to `LEVELS.len()`).
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 3_600,
            speed: 45,
            speed_up: 12,
            max_speed: 170,
            reload_ms: RELOAD_MS,
            level: 0,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub w: i64,
    pub h: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    pub reload_ms: i64,
    /// The track, a point every 10 units (thousandths of a unit): the first above the field, the last the hole.
    pub path: Vec<[i64; 2]>,
    /// A level (the seed is not read: the same everywhere), the most shots used for three and for two stars, the chain's
    /// marbles in the order they roll in (`STONE`, `BOMB`, a colour, or `ICE` + a colour), the stretches of the track under a
    /// tunnel (places along it, thousandths of a unit) and the shooter's place (units). Left out of the endless game's puzzle.
    #[serde(default, skip_serializing_if = "zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tunnels: Vec<[i64; 2]>,
    #[serde(default = "home", skip_serializing_if = "is_home")]
    pub at: [i64; 2],
}

fn zero(n: &i64) -> bool {
    *n == 0
}

fn home() -> [i64; 2] {
    AT
}

fn is_home(at: &[i64; 2]) -> bool {
    *at == AT
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Marble {
    /// Its number, for good: the ones that roll in and the ones shot share the count.
    pub id: i64,
    pub c: usize,
    /// Its middle, along the track (below 0: not in yet).
    pub s: i64,
    /// The first of a part rolling back: how fast (thousandths a tick).
    pub v: i64,
    /// Frozen: it takes no part until a burst beside it thaws it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ice: bool,
    /// A stone: the sides whose neighbour has burst (1 the one nearer the start of the track, 2 the other).
    #[serde(default, skip_serializing_if = "zero_u8")]
    pub crack: u8,
}

fn zero_u8(n: &u8) -> bool {
    *n == 0
}

impl Marble {
    fn new(id: i64, c: usize, s: i64) -> Marble {
        Marble { id, c, s, v: 0, ice: false, crack: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Shot {
    pub id: i64,
    pub c: usize,
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The chain, the last to come in first; the one nearest the hole last.
    pub marbles: Vec<Marble>,
    pub shots: Vec<Shot>,
    /// The shooter's marble and the one after it.
    pub now: usize,
    pub next: usize,
    /// Where the shooter last aimed (units).
    pub aim: [i64; 2],
    /// Ticks before it can shoot again, and a tap made meanwhile.
    pub cool: i64,
    pub waiting: Option<i64>,
    /// The chain's speed now (thousandths a tick).
    pub v: i64,
    pub points: i64,
    pub popped: i64,
    pub pops: i64,
    /// The pops of the last shot, one bringing on the next.
    pub chain: i64,
    pub best_chain: i64,
    /// The marbles and the colours dealt.
    pub made: i64,
    pub dealt: i64,
    /// Ticks since the first marble was in the hole (0: none is).
    pub lost: i64,
    /// The shots fired (a swap costs nothing), and the marbles rolled in.
    #[serde(default)]
    pub used: i64,
    #[serde(default)]
    pub fed: i64,
}

pub struct MarbleRun;

/// The track's points, from its corners (the hole last): straight runs, each corner a bend.
pub fn track(all: &[[i64; 2]]) -> Vec<[i64; 2]> {
    let mut line = vec![[all[0][0] * 1_000, all[0][1] * 1_000]];
    for k in 1..all.len() - 1 {
        let (a, c, b) = (all[k - 1], all[k], all[k + 1]);
        let reach = |p: [i64; 2]| {
            let long = (p[0] - c[0]).abs() + (p[1] - c[1]).abs();
            let bend = BEND.min(long / 2);
            [
                c[0] * 1_000 + (p[0] - c[0]).signum() * bend * 1_000,
                c[1] * 1_000 + (p[1] - c[1]).signum() * bend * 1_000,
            ]
        };
        let (from, to) = (reach(a), reach(b));
        const N: i64 = 32;
        for t in 0..=N {
            let on = |i: usize| {
                ((N - t) * (N - t) * from[i] + 2 * t * (N - t) * c[i] * 1_000 + t * t * to[i]) / (N * N)
            };
            line.push([on(0), on(1)]);
        }
    }
    let hole = all[all.len() - 1];
    line.push([hole[0] * 1_000, hole[1] * 1_000]);
    // the same line, a point every `STEP`
    let mut path = vec![line[0]];
    let mut need = STEP;
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = isqrt(dx * dx + dy * dy);
        while long > 0 && need <= long {
            path.push([a[0] + dx * need / long, a[1] + dy * need / long]);
            need += STEP;
        }
        need -= long;
    }
    path
}

/// The track's length.
fn length(p: &Puzzle) -> i64 {
    (p.path.len() as i64 - 1) * STEP
}

/// The place `s` along the track.
pub fn place(p: &Puzzle, s: i64) -> [i64; 2] {
    let s = s.clamp(0, length(p));
    let k = (s / STEP) as usize;
    let a = p.path[k];
    let b = p.path[(k + 1).min(p.path.len() - 1)];
    let r = s % STEP;
    [
        a[0] + (b[0] - a[0]) * r / STEP,
        a[1] + (b[1] - a[1]) * r / STEP,
    ]
}

fn far2(a: [i64; 2], b: [i64; 2]) -> i64 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

fn colours(popped: i64) -> usize {
    3 + MORE.iter().filter(|&&n| popped >= n).count()
}

/// A level's chain as its letters list it, in the order the marbles roll in, as the codes `Puzzle::chain` holds: `rbygvw` a
/// marble of that colour (red, blue, yellow, green, violet, white), the same in capitals frozen, `#` a stone, `*` a bomb.
pub fn codes(letters: &str) -> Vec<usize> {
    letters
        .chars()
        .filter_map(|letter| match letter {
            '#' => Some(STONE),
            '*' => Some(BOMB),
            _ => "rbygvw".find(letter).or_else(|| "RBYGVW".find(letter).map(|c| ICE + c)),
        })
        .collect()
}

/// What a level's chain lists at `code`: the marble's colour (or kind) and whether it is frozen.
fn made(code: usize) -> (usize, bool) {
    if code >= ICE { (code - ICE, true) } else { (code, false) }
}

/// The next marble to roll in behind the chain, at `s`: in the endless game often the colour of the one before; in a level
/// the next of its chain, and none once all are in (false).
fn roll_in(p: &Puzzle, g: &mut State, s: i64) -> bool {
    let id = g.made;
    let mut marble = Marble::new(id, 0, s);
    if p.level > 0 {
        let Some(&code) = p.chain.get(g.fed as usize) else { return false };
        (marble.c, marble.ice) = made(code);
    } else {
        let mut rng = Rng::new(part_seed(p.seed, "marble_run.marble", g.made as u64));
        marble.c = match g.marbles.first() {
            Some(m) if rng.below(100) < 42 => m.c,
            _ => rng.below(colours(g.popped)),
        };
    }
    g.made += 1;
    g.fed += 1;
    g.marbles.insert(0, marble);
    true
}

/// A colour for the shooter: one of those still in the chain.
fn deal(p: &Puzzle, g: &mut State) -> usize {
    let mut rng = Rng::new(part_seed(p.seed, "marble_run.shot", g.dealt as u64));
    g.dealt += 1;
    let on: Vec<usize> = (0..COLOURS).filter(|&c| alive(p, g, c)).collect();
    if on.is_empty() {
        rng.below(colours(g.popped))
    } else {
        *rng.pick(&on)
    }
}

/// Whether the colour is on the track, or in the part of a level's chain still to come.
fn alive(p: &Puzzle, g: &State, c: usize) -> bool {
    g.marbles.iter().any(|m| m.c == c && m.s >= 0) || p.chain.iter().skip(g.fed as usize).any(|&code| made(code).0 == c)
}

/// Whether a marble is under a tunnel: the shots fly over it.
fn hidden(p: &Puzzle, m: &Marble) -> bool {
    p.tunnels.iter().any(|t| (t[0]..t[1]).contains(&m.s))
}

/// Whether marble `i` touches the one behind it.
fn touches(m: &[Marble], i: usize) -> bool {
    m[i].s - m[i - 1].s <= D + SLACK
}

/// Marbles in front of `i` make room for it.
fn push(m: &mut [Marble], i: usize) {
    for k in i + 1..m.len() {
        if m[k].s >= m[k - 1].s + D {
            break;
        }
        m[k].s = m[k - 1].s + D;
    }
}

/// Whether two marbles match: one colour, and neither frozen (a stone or a bomb has no colour).
fn same(a: &Marble, b: &Marble) -> bool {
    a.c == b.c && a.c < COLOURS && !a.ice && !b.ice
}

/// The marbles of one colour together around `i`.
fn run(m: &[Marble], i: usize) -> Range<usize> {
    let (mut a, mut b) = (i, i + 1);
    while a > 0 && same(&m[a - 1], &m[i]) && touches(m, a) {
        a -= 1;
    }
    while b < m.len() && same(&m[b], &m[i]) && touches(m, b) {
        b += 1;
    }
    a..b
}

/// Three or more together around `i` pop; whether they did.
fn pop(p: &Puzzle, g: &mut State, i: usize, chain: i64) -> bool {
    let gone = run(&g.marbles, i);
    if gone.len() < 3 {
        return false;
    }
    let n = gone.len() as i64;
    let at = gone.start;
    g.marbles.drain(gone);
    g.chain = chain;
    g.best_chain = g.best_chain.max(chain);
    g.points += n * 10 * chain;
    g.popped += n;
    g.pops += 1;
    settle(p, g, at, chain);
    true
}

/// A marble that joined at `i` beside a bomb sets it off: the bomb and the two marbles each side of it go, and the bombs
/// among them go off too; whether one did.
fn blast(p: &Puzzle, g: &mut State, i: usize) -> bool {
    let bomb = |g: &State, k: usize| g.marbles.get(k).is_some_and(|m| m.c == BOMB);
    let mut fuse: Vec<usize> = [i.wrapping_sub(1), i + 1].into_iter().filter(|&k| bomb(g, k)).collect();
    if fuse.is_empty() {
        return false;
    }
    let (mut lo, mut hi) = (i, i + 1);
    while let Some(b) = fuse.pop() {
        let (from, to) = (b.saturating_sub(2), (b + 3).min(g.marbles.len()));
        fuse.extend((from..to).filter(|&k| !(lo..hi).contains(&k) && bomb(g, k)));
        (lo, hi) = (lo.min(from), hi.max(to));
    }
    let n = (hi - lo) as i64;
    g.marbles.drain(lo..hi);
    g.chain = 1;
    g.best_chain = g.best_chain.max(1);
    g.points += n * 10;
    g.popped += n;
    g.pops += 1;
    settle(p, g, lo, 1);
    true
}

/// After marbles went from `at` on: the ice beside the gap thaws (and pops on, if it now makes three) and a stone beside it
/// cracks, going when both its neighbours have burst (a stone at an end of the chain has none on that side); a colour gone
/// from the chain is no use in the shooter.
fn settle(p: &Puzzle, g: &mut State, at: usize, chain: i64) {
    let mut thawed = vec![];
    for (k, side) in [(at.checked_sub(1), 2), (Some(at), 1)] {
        if let Some(m) = k.and_then(|k| g.marbles.get_mut(k)) {
            if m.ice {
                m.ice = false;
                thawed.push(m.id);
            } else if m.c == STONE {
                m.crack |= side;
            }
        }
    }
    let (len, all_in, mut k) = (g.marbles.len(), g.fed >= p.chain.len() as i64, 0);
    g.marbles.retain(|m| {
        k += 1;
        !(m.c == STONE && (m.crack & 1 != 0 || k == 1 && all_in) && (m.crack & 2 != 0 || k == len))
    });
    for id in thawed {
        if let Some(i) = g.marbles.iter().position(|m| m.id == id) {
            pop(p, g, i, chain + 1);
        }
    }
    if !alive(p, g, g.now) {
        g.now = deal(p, g);
    }
    if !alive(p, g, g.next) {
        g.next = deal(p, g);
    }
}

/// The shooter's marble off toward the tap `value` (`x + y * 10,000`).
fn shoot(p: &Puzzle, g: &mut State, value: i64) {
    let (x, y) = (value % 10_000, value / 10_000);
    let (vx, vy) = aim((x - p.at[0]) * 1_000, (y - p.at[1]) * 1_000, SHOT);
    if vx == 0 && vy == 0 {
        return;
    }
    let id = g.made;
    g.made += 1;
    g.aim = [x, y];
    g.used += 1;
    g.shots.push(Shot {
        id,
        c: g.now,
        x: p.at[0] * 1_000,
        y: p.at[1] * 1_000,
        vx,
        vy,
    });
    g.now = g.next;
    g.next = deal(p, g);
    g.cool = p.reload_ms / TICK_MS;
}

/// Whether a shot at marble `i`'s middle hits it first.
fn sees(p: &Puzzle, g: &State, i: usize) -> bool {
    let to = place(p, g.marbles[i].s);
    let (dx, dy) = (to[0] - p.at[0] * 1_000, to[1] - p.at[1] * 1_000);
    let steps = isqrt(dx * dx + dy * dy) / (HIT / 2) + 1;
    (1..=steps).find_map(|t| hit(p, g, [p.at[0] * 1_000 + dx * t / steps, p.at[1] * 1_000 + dy * t / steps])) == Some(i)
}

/// The input that shoots at the place `s` along the track.
fn at_s(p: &Puzzle, s: i64) -> i64 {
    let to = place(p, s);
    (to[0] / 1_000).clamp(0, p.w - 1) + (to[1] / 1_000).clamp(0, p.h - 1) * 10_000
}

/// The marble a shot at `at` has hit: the nearest within reach.
fn hit(p: &Puzzle, g: &State, at: [i64; 2]) -> Option<usize> {
    let end = length(p);
    g.marbles
        .iter()
        .enumerate()
        .filter(|(_, m)| m.s > 0 && m.s < end && !hidden(p, m))
        .map(|(i, m)| (far2(place(p, m.s), at), i))
        .filter(|&(far, _)| far < HIT * HIT)
        .min()
        .map(|(_, i)| i)
}

/// The shots fly on: each joins the chain where it hits it, or leaves the field.
fn fly(p: &Puzzle, g: &mut State) {
    let mut k = 0;
    while k < g.shots.len() {
        let shot = &mut g.shots[k];
        shot.x += shot.vx;
        shot.y += shot.vy;
        let at = [shot.x, shot.y];
        if let Some(i) = hit(p, g, at) {
            let shot = g.shots.remove(k);
            let m = &mut g.marbles;
            let ahead = far2(place(p, m[i].s + D / 2), at) < far2(place(p, m[i].s - D / 2), at);
            let (to, s) = if ahead {
                (i + 1, m[i].s + D)
            } else if i > 0 && m[i].s - m[i - 1].s < 2 * D {
                (i, m[i - 1].s + D)
            } else {
                (i, m[i].s - D)
            };
            m.insert(to, Marble::new(shot.id, shot.c, s));
            push(m, to);
            if !blast(p, g, to) && !pop(p, g, to, 1) {
                g.chain = 0;
            }
            continue;
        }
        let out = |n: i64, most: i64| n < -D || n > most * 1_000 + D;
        if out(at[0], p.w) || out(at[1], p.h) {
            g.shots.remove(k);
        } else {
            k += 1;
        }
    }
}

/// The parts with a gap behind them roll back to a marble of their own colour; where they meet, three or more pop.
fn pull(p: &Puzzle, g: &mut State) {
    let mut i = 1;
    while i < g.marbles.len() {
        let m = &mut g.marbles;
        let gap = m[i].s - m[i - 1].s - D;
        if gap <= SLACK && m[i].v == 0 {
            i += 1;
            continue;
        }
        if !same(&m[i], &m[i - 1]) {
            m[i].v = 0;
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < m.len() && touches(m, end) {
            end += 1;
        }
        m[i].v = (m[i].v + PULL).min(MOST_PULL);
        let back = m[i].v.min(gap.max(0));
        for one in &mut m[i..end] {
            one.s -= back;
        }
        if back >= gap {
            m[i].v = 0;
            let chain = g.chain + 1;
            if pop(p, g, i, chain) {
                // the places in the chain moved: the rest at the next tick
                return;
            }
        }
        i = end;
    }
}

/// What a level's chain is worth to clear: each marble by how hard it is to take (ice twice, a stone little) and how near the
/// hole it is.
fn worth(p: &Puzzle, g: &State) -> i64 {
    if g.lost > 0 {
        return LOST;
    }
    g.marbles
        .iter()
        .map(|m| {
            let each = match (m.ice, m.c) {
                (true, _) => 160,
                (_, STONE) => 50,
                (_, BOMB) => 30,
                _ => 100,
            };
            let along = 100 * m.s.max(0) / length(p);
            each * (100 + 3 * along * along / 100) / 100
        })
        .sum()
}

/// What a level is worth when the chain has reached the hole.
const LOST: i64 = 1_000_000;
/// The ticks a shot is followed, at most, and the ticks after it lands for what it sets going.
const FLIGHT: i64 = 250;
const AFTER: i64 = 50;
/// What a pair that the shooter can complete takes off.
const PAIR: i64 = 40;

/// The shot `at` played out on a copy: the state once it has landed and what it set going has run, and what the chain is worth then.
fn tried(p: &Puzzle, g: &State, at: i64) -> (i64, State) {
    let mut t = g.clone();
    MarbleRun::input(p, &mut t, at, 0);
    let mut landed = 0;
    for _ in 0..FLIGHT + AFTER {
        if t.shots.is_empty() {
            landed += 1;
        }
        if landed > AFTER {
            break;
        }
        match MarbleRun::tick(p, &mut t, 0) {
            Some("clear") => return (0, t),
            Some(_) => return (LOST, t),
            None => {}
        }
    }
    let pairs = (1..t.marbles.len())
        .filter(|&i| same(&t.marbles[i], &t.marbles[i - 1]) && touches(&t.marbles, i) && [t.now, t.next].contains(&t.marbles[i].c))
        .count() as i64;
    (worth(p, &t) - PAIR * pairs, t)
}

/// The shots to try from `g` (the swap before one, or not), each played out on a copy: what the chain is worth after it, the
/// input that starts it and the state it leaves. Onto the marbles of the shooter's colour and the bombs, or anywhere when none of
/// those takes anything off.
fn options(p: &Puzzle, g: &State) -> Vec<(i64, i64, State)> {
    let swap = p.at[0] + p.at[1] * 10_000;
    let mut swapped = g.clone();
    MarbleRun::input(p, &mut swapped, swap, 0);
    let base = worth(p, g);
    let mut all = vec![];
    for anywhere in [false, true] {
        for (first, from) in [(None, g), (Some(swap), &swapped)] {
            for (i, m) in from.marbles.iter().enumerate().rev() {
                let wanted = anywhere || m.c == BOMB || m.c == from.now && !m.ice;
                if m.s <= 0 || hidden(p, m) || !wanted || !sees(p, from, i) {
                    continue;
                }
                for off in [-D / 3, 0, D / 3] {
                    let at = at_s(p, m.s + off);
                    let (w, t) = tried(p, from, at);
                    all.push((w, first.unwrap_or(at), t));
                }
            }
        }
        if all.iter().any(|o| o.0 < base - 50) {
            break;
        }
    }
    all
}

/// The best few shots, each followed by the best shot after it: a level's next input is the first of the pair that leaves the
/// chain worth least.
const LOOK: usize = 8;

fn look(p: &Puzzle, g: &State) -> Option<i64> {
    let mut first = options(p, g);
    first.sort_by_key(|o| o.0);
    first.truncate(LOOK);
    first
        .into_iter()
        .map(|(w, at, t)| (options(p, &t).iter().map(|o| o.0).min().unwrap_or(w), w, at))
        .min()
        .map(|(_, _, at)| at)
}

impl Arcade for MarbleRun {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let speed = held(s.speed, 10, 400);
        let mut p = Puzzle {
            seed,
            play_s: held(s.play_s, 10, 100_000),
            w: W,
            h: H,
            speed,
            speed_up: held(s.speed_up, 0, 200),
            max_speed: held(s.max_speed, speed, 600),
            reload_ms: held(s.reload_ms, 50, 2_000),
            path: track(&CORNERS),
            level: held(s.level, 0, LEVELS.len() as i64),
            stars: None,
            chain: vec![],
            tunnels: vec![],
            at: AT,
        };
        if p.level > 0 {
            // a level is the same everywhere: its own seed and speed, and the track and chain it lists
            let level = &LEVELS[p.level as usize - 1];
            let shape = &TRACKS[level.track];
            p.seed = p.level as u64;
            (p.speed, p.speed_up, p.max_speed, p.reload_ms) = (level.speed, 0, level.speed, RELOAD_MS);
            p.path = track(shape.corners);
            p.stars = Some(level.stars);
            p.chain = codes(level.chain);
            p.tunnels = level.tunnels.iter().map(|t| t.map(|n| length(&p) * n / 1_000)).collect();
            p.at = shape.at;
        }
        p
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            marbles: vec![],
            shots: vec![],
            now: 0,
            next: 0,
            aim: [p.at[0], 0],
            cool: 0,
            waiting: None,
            v: RUSH,
            points: 0,
            popped: 0,
            pops: 0,
            chain: 0,
            best_chain: 0,
            made: 0,
            dealt: 0,
            lost: 0,
            used: 0,
            fed: 0,
        };
        roll_in(p, &mut g, 0);
        if p.level > 0 {
            g.now = deal(p, &mut g);
            g.next = deal(p, &mut g);
        } else {
            let mut rng = Rng::new(part_seed(p.seed, "marble_run.first", 0));
            g.now = rng.below(3);
            g.next = rng.below(3);
        }
        g
    }

    fn tick(p: &Puzzle, g: &mut State, _ms: i64) -> Option<&'static str> {
        let end = length(p);
        if g.lost > 0 {
            g.lost += 1;
            g.shots.clear();
            for m in &mut g.marbles {
                m.s += FALL;
            }
            g.marbles.retain(|m| m.s < end);
            return (g.marbles.is_empty() || g.lost > FALL_TICKS).then_some("hole");
        }
        if g.cool > 0 {
            g.cool -= 1;
            if g.cool == 0 {
                if let Some(value) = g.waiting.take() {
                    shoot(p, g, value);
                }
            }
        }

        // the last part, all the marbles touching the last one, rolls on and pushes what it meets
        let mut front = 0;
        while front + 1 < g.marbles.len() && touches(&g.marbles, front + 1) {
            front += 1;
        }
        let far = g.marbles.get(front).map_or(0, |m| m.s);
        let speed = (p.speed + p.speed_up * g.popped / 100).min(p.max_speed) * TICK_MS;
        let want = if far < end * INTRO / 100 { RUSH } else { speed };
        g.v += (want - g.v).clamp(-EASE, EASE);
        if let Some(m) = g.marbles.first_mut() {
            m.s += g.v;
        }
        push(&mut g.marbles, 0);
        while g.marbles.first().is_none_or(|m| m.s > 0) {
            let s = g.marbles.first().map_or(0, |m| m.s - D);
            if !roll_in(p, g, s) {
                break;
            }
        }

        pull(p, g);
        fly(p, g);
        if g.marbles.last().is_some_and(|m| m.s >= end) {
            g.lost = 1;
        } else if p.level > 0 && g.marbles.is_empty() && g.fed >= p.chain.len() as i64 {
            return Some("clear");
        }
        None
    }

    fn input(p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value < 0 || g.lost > 0 {
            return None;
        }
        let (dx, dy) = (value % 10_000 - p.at[0], value / 10_000 - p.at[1]);
        if dx * dx + dy * dy <= SWAP * SWAP {
            (g.now, g.next) = (g.next, g.now);
        } else if g.cool > 0 {
            g.waiting = Some(value);
        } else {
            shoot(p, g, value);
        }
        None
    }

    /// Shoots at the longest run of its colour it can see, the nearest the hole first; else swaps, else anywhere. In a level
    /// it plays each shot out on a copy, and takes the one after which the chain is worth least to clear.
    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if g.cool > 0 || g.lost > 0 || !g.shots.is_empty() || ms % 100 != 0 {
            return None;
        }
        if p.level > 0 {
            // not while the chain still rushes in
            return if g.v <= 2 * p.speed * TICK_MS { look(p, g) } else { None };
        }
        let best = |c: usize| {
            (0..g.marbles.len())
                .rev()
                .filter(|&i| g.marbles[i].s > 0 && g.marbles[i].c == c && sees(p, g, i))
                .map(|i| (run(&g.marbles, i).len().min(2), i))
                .max()
        };
        match (best(g.now), best(g.next)) {
            (Some((2, i)), _) => Some(at_s(p, g.marbles[i].s)),
            (_, Some((2, _))) => Some(p.at[0] + p.at[1] * 10_000),
            (Some((_, i)), _) => Some(at_s(p, g.marbles[i].s)),
            _ => (0..g.marbles.len()).rev().find(|&i| g.marbles[i].s > 0 && sees(p, g, i)).map(|i| at_s(p, g.marbles[i].s)),
        }
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"points": g.points, "popped": g.popped, "best_chain": g.best_chain});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        p.path.len() > 1 && g.now < COLOURS && g.next < COLOURS && p.chain.iter().all(|&k| k < ICE + COLOURS) && g.marbles.iter().all(|m| m.c < ICE)
    }
}
