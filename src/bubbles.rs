//! Bubble Shooter: coloured bubbles hang from the ceiling. Aim and let go: the bubble flies, bounces off the walls and
//! sticks where it touches. Three or more of a colour together burst, and what hangs from nothing falls. After a few
//! shots that burst nothing, a new row pushes all of them down; a bubble past the line ends the game.
//! Beside that endless game, 30 levels (`levels.rs`): a fixed picture to clear with the shots given, and five kinds of
//! bubble that the endless game never has. The field is `W` × `H` units; places are kept in thousandths of a unit.

pub mod levels;

use crate::arcade::{Arcade, aim, held, isqrt, part_seed};
use levels::{LEVELS, Level};
use std::collections::HashSet;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000;
pub const H: i64 = 1_440;
/// Bubbles in a full row (one fewer in the rows between), a bubble's width and the rows' distance (units).
pub const COLS: usize = 10;
pub const D: i64 = 100;
pub const ROW: i64 = 87;
/// The shooter's place, and the last row that is no loss.
pub const AT: [i64; 2] = [500, 1_340];
pub const LAST: usize = 13;
/// A shot's way in a tick, and how near a bubble it sticks (thousandths).
const SHOT: i64 = 12_000;
const NEAR: i64 = 86_000;
/// A bubble's place in an aim; below this, a touch swaps the shooter's two.
const PLACE: i64 = 10_000;
const SWAP: i64 = 1_270;
/// An input that swaps the shooter's two.
const FLIP: i64 = AT[0] + (SWAP + 30) * PLACE;
/// Bubbles burst before the fifth and the sixth colour come.
const MORE: [i64; 2] = [60, 180];
/// What a place holds: 0 to 5 a colour, then the kinds only a level has. A stone has no colour and never bursts; a bomb
/// blows up all around it when a shot touches it; a rainbow bubble counts as any colour; a chick is freed (and flutters
/// away) when a bubble beside it bursts or when it falls. A frozen bubble is `FROZEN` + its colour: it takes no part in a
/// burst until a burst beside it thaws it into that colour.
pub const STONE: usize = 6;
pub const BOMB: usize = 7;
pub const RAINBOW: usize = 8;
pub const CHICK: usize = 9;
pub const FROZEN: usize = 10;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Rows at the start, and shots that burst nothing before a new one comes: at first, and at least.
    pub rows: i64,
    pub misses: i64,
    pub min_misses: i64,
    /// 0 the endless game, or a level (1 to `LEVELS.len()`).
    pub level: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, rows: 6, misses: 6, min_misses: 4, level: 0 }
    }
}

fn zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub w: i64,
    pub h: i64,
    pub rows: i64,
    pub misses: i64,
    pub min_misses: i64,
    /// A level (the seed is not read: the same everywhere), the shots it allows, the most shots used for three and for
    /// two stars, and the chicks in it (only they must be freed). Left out of the endless game's puzzle.
    #[serde(default, skip_serializing_if = "zero")]
    pub level: i64,
    #[serde(default, skip_serializing_if = "zero")]
    pub shots: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "zero")]
    pub chicks: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Shot {
    pub c: usize,
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
}

/// A bubble that went: where it was (units), what it was (a colour or a kind), and whether it fell or was blown up.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Gone {
    pub x: i64,
    pub y: i64,
    pub c: usize,
    pub fell: bool,
    #[serde(default)]
    pub blast: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The rows from the ceiling: each place's colour, or none. Row `i` is a short one when `i + turn` is odd.
    pub rows: Vec<Vec<Option<usize>>>,
    pub turn: usize,
    pub shot: Option<Shot>,
    pub now: usize,
    pub next: usize,
    /// Where it aims (units).
    pub aim: [i64; 2],
    /// Shots that burst nothing since the last row, and how many bring the next.
    pub missed: i64,
    pub allowed: i64,
    pub points: i64,
    pub burst: i64,
    pub best: i64,
    pub dealt: i64,
    pub pushed: i64,
    /// What the last shot took, what it thawed (x, y and colour, units), and the play's ms; the play's ms of the last row
    /// pushed in.
    pub gone: Vec<Gone>,
    #[serde(default)]
    pub thawed: Vec<[i64; 3]>,
    pub gone_ms: i64,
    pub push_ms: i64,
    /// Shots fired (a swap costs nothing), and the chicks freed.
    #[serde(default)]
    pub used: i64,
    #[serde(default)]
    pub freed: i64,
}

pub struct Bubbles;

/// The middle of place `c` of row `r` (thousandths).
pub fn middle(turn: usize, r: usize, c: usize) -> (i64, i64) {
    let short = (r + turn) % 2 == 1;
    ((D / 2 + c as i64 * D + if short { D / 2 } else { 0 }) * 1_000, (D / 2 + r as i64 * ROW) * 1_000)
}

fn wide(turn: usize, r: usize) -> usize {
    COLS - (r + turn) % 2
}

fn beside(g: &State, r: usize, c: usize) -> Vec<(usize, usize)> {
    let short = (r + g.turn) % 2 == 1;
    let (r, c) = (r as i64, c as i64);
    let lean = if short { 0 } else { -1 };
    [(r, c - 1), (r, c + 1), (r - 1, c + lean), (r - 1, c + lean + 1), (r + 1, c + lean), (r + 1, c + lean + 1)]
        .into_iter()
        .filter(|&(y, x)| y >= 0 && (y as usize) < g.rows.len() && x >= 0 && (x as usize) < wide(g.turn, y as usize))
        .map(|(y, x)| (y as usize, x as usize))
        .collect()
}

/// All joined to `from` over places that `ok`.
fn joined(g: &State, from: Vec<(usize, usize)>, ok: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let mut seen = from.clone();
    let mut stack = from;
    while let Some((r, c)) = stack.pop() {
        for p in beside(g, r, c) {
            if ok(p.0, p.1) && !seen.contains(&p) {
                seen.push(p);
                stack.push(p);
            }
        }
    }
    seen
}

fn colours(burst: i64) -> usize {
    4 + MORE.iter().filter(|&&n| burst >= n).count()
}

fn row(p: &Puzzle, n: i64, wide: usize, kinds: usize) -> Vec<Option<usize>> {
    let mut rng = Rng::new(part_seed(p.seed, "bubbles.row", n as u64));
    let mut last = rng.below(kinds);
    // runs of a colour, so that there is always something to aim at
    (0..wide)
        .map(|_| {
            if rng.below(100) >= 45 {
                last = rng.below(kinds);
            }
            Some(last)
        })
        .collect()
}

/// The colour of a bubble that has one (a frozen one has it too).
fn colour(kind: usize) -> Option<usize> {
    match kind {
        0..=5 => Some(kind),
        FROZEN..=15 => Some(kind - FROZEN),
        _ => None,
    }
}

/// A level's picture: its letters as the places' kinds (`.` none, `rygbvk` the colours, the same in capitals frozen, `#` a
/// stone, `*` a bomb, `@` a rainbow bubble, `c` a chick). Spaces only line the rows up: a short row is drawn half a place in.
fn picture(level: &Level) -> Vec<Vec<Option<usize>>> {
    let kind = |c: char| {
        "rygbvk".find(c).or_else(|| "RYGBVK".find(c).map(|k| FROZEN + k)).or(match c {
            '#' => Some(STONE),
            '*' => Some(BOMB),
            '@' => Some(RAINBOW),
            'c' => Some(CHICK),
            _ => None,
        })
    };
    level.rows.iter().map(|row| row.chars().filter(|&c| c != ' ').map(kind).collect()).collect()
}

/// The next bubble for the shooter: a colour still up there.
fn deal(p: &Puzzle, g: &mut State) -> usize {
    let mut up: Vec<usize> = g.rows.iter().flatten().flatten().filter_map(|&k| colour(k)).collect();
    up.sort_unstable();
    up.dedup();
    let mut rng = Rng::new(part_seed(p.seed, "bubbles.shot", g.dealt as u64));
    g.dealt += 1;
    if up.is_empty() { rng.below(4) } else { *rng.pick(&up) }
}

fn push(p: &Puzzle, g: &mut State, ms: i64) {
    g.turn = 1 - g.turn;
    let new = row(p, g.pushed, wide(g.turn, 0), colours(g.burst));
    g.pushed += 1;
    g.rows.insert(0, new);
    g.push_ms = ms;
}

fn lost(g: &State) -> bool {
    g.rows.iter().skip(LAST).any(|r| r.iter().any(Option::is_some))
}

/// Takes the bubbles at `list` off the field into `gone`; a chick that goes is freed.
fn take(g: &mut State, list: &[(usize, usize)], gone: &mut Vec<Gone>, fell: bool, blast: bool) {
    for &(a, b) in list {
        let (x, y) = middle(g.turn, a, b);
        if let Some(c) = g.rows[a][b].take() {
            g.freed += (c == CHICK) as i64;
            gone.push(Gone { x: x / 1_000, y: y / 1_000, c, fell, blast });
        }
    }
}

/// What a shot that came to rest at `at` blows up: it, the bombs it touches and all around each of them (a bomb in the
/// blast goes off too). Nothing when it touches no bomb.
fn blown(g: &State, at: (usize, usize)) -> Vec<(usize, usize)> {
    let is_bomb = |&(a, b): &(usize, usize)| g.rows[a][b] == Some(BOMB);
    let mut fuse: Vec<(usize, usize)> = beside(g, at.0, at.1).into_iter().filter(is_bomb).collect();
    let mut gone = if fuse.is_empty() { vec![] } else { vec![at] };
    while let Some(bomb) = fuse.pop() {
        if gone.contains(&bomb) {
            continue;
        }
        gone.push(bomb);
        for q in beside(g, bomb.0, bomb.1) {
            if g.rows[q.0][q.1].is_some() && !gone.contains(&q) {
                if is_bomb(&q) {
                    fuse.push(q);
                } else {
                    gone.push(q);
                }
            }
        }
    }
    gone
}

/// What a level still asks: the chicks not freed, or else the bubbles that are no stone (stones fall with what holds them).
fn left(p: &Puzzle, g: &State) -> i64 {
    if p.chicks > 0 { p.chicks - g.freed } else { g.rows.iter().flatten().flatten().filter(|&&k| k != STONE).count() as i64 }
}

/// Why the play ends after a shot has landed, if it does: a level cleared (won), a bubble past the line, or the last shot used.
fn verdict(p: &Puzzle, g: &State) -> Option<&'static str> {
    if p.level > 0 && left(p, g) == 0 {
        Some("clear")
    } else if lost(g) {
        Some("line")
    } else {
        (p.level > 0 && g.used >= p.shots).then_some("out")
    }
}

/// The aims to try, a step apart from wall to wall: a high one for the steep shots and a low one for the flat ones.
fn aims(step: usize) -> Vec<i64> {
    (0..W).step_by(step).map(|x| x + (if (x - AT[0]).abs() < 250 { 700 } else { 1_150 }) * PLACE).collect()
}

/// A shot at `at` played out in a copy: where the game stands when it has landed, and why the play ended (if it did).
fn shoot(p: &Puzzle, g: &State, at: i64, ms: i64) -> (State, Option<&'static str>) {
    let mut t = g.clone();
    Bubbles::input(p, &mut t, at, ms);
    for _ in 0..600 {
        if t.shot.is_none() {
            break;
        }
        if let Some(why) = Bubbles::tick(p, &mut t, ms) {
            return (t, Some(why));
        }
    }
    (t, None)
}

/// What a shot may do from here, with the swap before it or not, the aims a `step` apart: the first input, where the game
/// stands when the shot has landed and why the play ended (if it did). Shots that end alike are one.
fn plies(p: &Puzzle, g: &State, ms: i64, step: usize) -> Vec<(i64, State, Option<&'static str>)> {
    let mut swapped = g.clone();
    Bubbles::input(p, &mut swapped, FLIP, ms);
    let mut seen = HashSet::new();
    let mut plies = vec![];
    for (first, from) in [(None, g), (Some(FLIP), &swapped)] {
        for at in aims(step) {
            let (t, why) = shoot(p, from, at, ms);
            if seen.insert((t.rows.clone(), t.now, t.next, why)) {
                plies.push((first.unwrap_or(at), t, why));
            }
        }
    }
    plies
}

/// How far a level is from won after a shot (less is better): what is left, ice counting for two (it must thaw and then go).
fn grade(p: &Puzzle, g: &State) -> i64 {
    left(p, g) * 1_000 + g.rows.iter().flatten().flatten().filter(|&&k| k != STONE).map(|&k| 1 + (k >= FROZEN) as i64).sum::<i64>()
}

/// The best plan of up to `depth` shots by a beam search `width` wide (the aims a `step` apart): its first input, the grade it
/// ends in (0: the level cleared) and its shots. The computer's play looks a few shots ahead; the tests look as far as it takes.
pub fn plan(p: &Puzzle, g: &State, ms: i64, step: usize, width: usize, depth: usize) -> (i64, i64, usize) {
    let mut front = vec![(0, g.clone())];
    let mut best = (0, i64::MAX, 0);
    for shots in 1..=depth {
        let mut next = vec![];
        let mut seen = HashSet::new();
        for (first, from) in &front {
            for (input, t, why) in plies(p, from, ms, step) {
                let first = if shots == 1 { input } else { *first };
                match why {
                    Some("clear") => return (first, 0, shots),
                    Some(_) => {}
                    None => {
                        if seen.insert((t.rows.clone(), t.now, t.next)) {
                            next.push((grade(p, &t), first, t));
                        }
                    }
                }
            }
        }
        next.sort_by_key(|n| n.0);
        next.truncate(width);
        let Some(top) = next.first() else { break };
        best = (top.1, top.0, shots);
        front = next.into_iter().map(|(_, first, t)| (first, t)).collect();
    }
    best
}

impl Arcade for Bubbles {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let least = held(s.min_misses, 1, 20);
        let level = held(s.level, 0, LEVELS.len() as i64);
        let mut p = Puzzle {
            seed,
            play_s: held(s.play_s, 10, 100_000),
            w: W,
            h: H,
            rows: held(s.rows, 1, 9),
            misses: held(s.misses, least, 20),
            min_misses: least,
            level,
            shots: 0,
            stars: None,
            chicks: 0,
        };
        if level > 0 {
            let at = &LEVELS[level as usize - 1];
            // dealt from its picture (a number a phone reads as it is), so that moving a level changes nothing in it
            p.seed = at.rows.iter().flat_map(|r| r.bytes()).fold(0, |h: u64, b| h.wrapping_mul(31).wrapping_add(b as u64)) % (1 << 52);
            p.shots = at.shots;
            p.stars = Some(at.stars);
            p.chicks = picture(at).iter().flatten().flatten().filter(|&&k| k == CHICK).count() as i64;
        }
        p
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            rows: vec![],
            turn: 0,
            shot: None,
            now: 0,
            next: 0,
            aim: [AT[0], 500],
            missed: 0,
            allowed: p.misses,
            points: 0,
            burst: 0,
            best: 0,
            dealt: 0,
            pushed: 0,
            gone: vec![],
            thawed: vec![],
            gone_ms: -1,
            push_ms: -1,
            used: 0,
            freed: 0,
        };
        if p.level > 0 {
            g.rows = picture(&LEVELS[p.level as usize - 1]);
        } else {
            (0..p.rows).for_each(|_| push(p, &mut g, -1));
        }
        g.now = deal(p, &mut g);
        g.next = deal(p, &mut g);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        let mut s = g.shot.take()?;
        s.x += s.vx;
        s.y += s.vy;
        let r = D / 2 * 1_000;
        if s.x < r || s.x > W * 1_000 - r {
            s.x = if s.x < r { 2 * r - s.x } else { 2 * (W * 1_000 - r) - s.x };
            s.vx = -s.vx;
        }
        let far = |x: i64, y: i64| isqrt((x - s.x).pow(2) + (y - s.y).pow(2));
        // only the rows within reach are looked at
        let hit = s.y <= r
            || (0..g.rows.len()).filter(|&i| (middle(g.turn, i, 0).1 - s.y).abs() < NEAR).any(|i| {
                (0..g.rows[i].len()).any(|c| g.rows[i][c].is_some() && { let (x, y) = middle(g.turn, i, c); (x - s.x).pow(2) + (y - s.y).pow(2) < NEAR * NEAR })
            });
        if !hit {
            g.shot = Some(s);
            return None;
        }
        // into the nearest empty place that holds: at the ceiling or beside another
        if g.rows.last().is_none_or(|r| r.iter().any(Option::is_some)) {
            g.rows.push(vec![None; wide(g.turn, g.rows.len())]);
        }
        let spot = (0..g.rows.len())
            .flat_map(|i| (0..g.rows[i].len()).map(move |c| (i, c)))
            .filter(|&(i, c)| g.rows[i][c].is_none() && (i == 0 || beside(g, i, c).iter().any(|&(a, b)| g.rows[a][b].is_some())))
            .min_by_key(|&(i, c)| { let (x, y) = middle(g.turn, i, c); far(x, y) });
        let Some((i, c)) = spot else { return verdict(p, g) };
        g.rows[i][c] = Some(s.c);
        // three of the colour (a rainbow bubble is any), and what a bomb it touches blows up
        let same = joined(g, vec![(i, c)], |a, b| g.rows[a][b].is_some_and(|k| k == s.c || k == RAINBOW));
        let blast = blown(g, (i, c));
        let burst: Vec<(usize, usize)> = if same.len() >= 3 { same.into_iter().filter(|q| !blast.contains(q)).collect() } else { vec![] };
        if burst.is_empty() && blast.is_empty() {
            if p.level == 0 {
                g.missed += 1;
            }
        } else {
            let mut gone = vec![];
            take(g, &burst, &mut gone, false, false);
            take(g, &blast, &mut gone, false, true);
            // beside what went, ice thaws and chicks are freed
            let mut thawed = vec![];
            for &(a, b) in burst.iter().chain(&blast) {
                for (y, x) in beside(g, a, b) {
                    match g.rows[y][x] {
                        Some(CHICK) => take(g, &[(y, x)], &mut gone, false, false),
                        Some(k) if k >= FROZEN => {
                            g.rows[y][x] = Some(k - FROZEN);
                            let (px, py) = middle(g.turn, y, x);
                            thawed.push([px / 1_000, py / 1_000, (k - FROZEN) as i64]);
                        }
                        _ => {}
                    }
                }
            }
            let top: Vec<(usize, usize)> = g.rows.first().map_or(vec![], |r| (0..r.len()).filter(|&c| r[c].is_some()).map(|c| (0, c)).collect());
            let held = joined(g, top, |a, b| g.rows[a][b].is_some());
            let loose: Vec<(usize, usize)> = (0..g.rows.len()).flat_map(|a| (0..g.rows[a].len()).map(move |b| (a, b))).filter(|&(a, b)| g.rows[a][b].is_some() && !held.contains(&(a, b))).collect();
            let popped = gone.len() as i64;
            take(g, &loose, &mut gone, true, false);
            let fell = loose.len() as i64;
            // those that fall count for more
            g.points += popped + 2 * fell;
            g.burst += popped + fell;
            g.best = g.best.max(popped + fell);
            (g.gone, g.thawed, g.gone_ms) = (gone, thawed, ms);
        }
        while g.rows.last().is_some_and(|r| r.iter().all(Option::is_none)) {
            g.rows.pop();
        }
        // a level's picture stays as it is: no new rows
        if p.level == 0 {
            if g.missed >= g.allowed {
                g.missed = 0;
                g.allowed = (p.misses - g.burst / 70).max(p.min_misses);
                push(p, g, ms);
            }
            // the field never empties
            while g.rows.len() < 3 {
                push(p, g, ms);
            }
        }
        verdict(p, g)
    }

    /// Where it aims (`-(x + y * PLACE) - 1`), and a shot there (`x + y * PLACE`); under the shooter, its two swap.
    fn input(p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        let place = if value < 0 { !value } else { value };
        let (x, y) = (place % PLACE, place / PLACE);
        if x >= W || y >= H {
            return None;
        }
        if y > SWAP {
            if value >= 0 {
                std::mem::swap(&mut g.now, &mut g.next);
            }
            return None;
        }
        // never flatter than it can climb
        g.aim = [x, y.min(AT[1] - 90 - (x - AT[0]).abs() / 6)];
        // no shot flying, and in a level one left to fire
        if value < 0 || g.shot.is_some() || (p.level > 0 && g.used >= p.shots) {
            return None;
        }
        let (vx, vy) = aim(g.aim[0] - AT[0], g.aim[1] - AT[1], SHOT);
        g.shot = Some(Shot { c: g.now, x: AT[0] * 1_000, y: AT[1] * 1_000, vx, vy });
        g.used += 1;
        g.now = g.next;
        g.next = deal(p, g);
        None
    }

    /// The straight shot that bursts most, of a fan of them; in a level, the first of the best plan of a few shots.
    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if g.shot.is_some() || ms % 400 != 0 {
            return None;
        }
        if p.level > 0 {
            // looks a few shots ahead, and further while that finds nothing better than now
            let now = grade(p, g);
            let mut best = (0, i64::MAX, 0);
            for (width, depth) in [(6, 3), (12, 7), (20, 12)] {
                best = plan(p, g, ms, 6, width, depth);
                if best.1 < now {
                    break;
                }
            }
            return Some(best.0);
        }
        (0..41)
            .map(|i| 25 + i * 23)
            .map(|x| x + 700 * PLACE)
            .max_by_key(|&at| {
                let mut t = g.clone();
                Self::input(p, &mut t, at, ms);
                for _ in 0..600 {
                    if t.shot.is_none() || Self::tick(p, &mut t, ms).is_some() {
                        break;
                    }
                }
                // else high up, by one of its colour
                (t.points - g.points) * 1_000 - t.rows.len() as i64 * 10 - (t.missed - g.missed)
            })
    }

    fn facts(p: &Puzzle, g: &State) -> Value {
        let mut facts = json!({"points": g.points, "burst": g.burst, "best": g.best});
        if p.level > 0 {
            facts["used"] = json!(g.used);
        }
        facts
    }

    fn fits(_p: &Puzzle, g: &State) -> bool {
        g.turn < 2 && g.rows.len() < 40 && g.rows.iter().enumerate().all(|(i, r)| r.len() == wide(g.turn, i))
    }
}
