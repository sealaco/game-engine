//! Bubble Shooter: coloured bubbles hang from the ceiling. Aim and let go: the bubble flies, bounces off the walls and
//! sticks where it touches. Three or more of a colour together burst, and what hangs from nothing falls. After a few
//! shots that burst nothing, a new row pushes all of them down; a bubble past the line ends the game.
//! The field is `W` × `H` units; places are kept in thousandths of a unit.

use crate::arcade::{Arcade, aim, held, isqrt, part_seed};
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
/// Bubbles burst before the fifth and the sixth colour come.
const MORE: [i64; 2] = [60, 180];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Rows at the start, and shots that burst nothing before a new one comes: at first, and at least.
    pub rows: i64,
    pub misses: i64,
    pub min_misses: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, rows: 6, misses: 6, min_misses: 4 }
    }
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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Shot {
    pub c: usize,
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
}

/// A bubble that went: where it was (units), its colour, and whether it fell.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Gone {
    pub x: i64,
    pub y: i64,
    pub c: usize,
    pub fell: bool,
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
    /// What the last shot took, and the play's ms; the play's ms of the last row pushed in.
    pub gone: Vec<Gone>,
    pub gone_ms: i64,
    pub push_ms: i64,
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

/// The next bubble for the shooter: a colour still up there.
fn deal(p: &Puzzle, g: &mut State) -> usize {
    let mut up: Vec<usize> = g.rows.iter().flatten().flatten().copied().collect();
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

impl Arcade for Bubbles {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let least = held(s.min_misses, 1, 20);
        Puzzle { seed, play_s: held(s.play_s, 10, 3_600), w: W, h: H, rows: held(s.rows, 1, 9), misses: held(s.misses, least, 20), min_misses: least }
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
            gone_ms: -1,
            push_ms: -1,
        };
        (0..p.rows).for_each(|_| push(p, &mut g, -1));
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
        let hit = s.y <= r || (0..g.rows.len()).any(|i| (0..g.rows[i].len()).any(|c| g.rows[i][c].is_some() && { let (x, y) = middle(g.turn, i, c); far(x, y) < NEAR }));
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
        let (i, c) = spot?;
        g.rows[i][c] = Some(s.c);
        let same = joined(g, vec![(i, c)], |a, b| g.rows[a][b] == Some(s.c));
        if same.len() >= 3 {
            let mut gone = vec![];
            let mut take = |g: &mut State, list: &[(usize, usize)], fell: bool| {
                for &(a, b) in list {
                    let (x, y) = middle(g.turn, a, b);
                    if let Some(c) = g.rows[a][b].take() {
                        gone.push(Gone { x: x / 1_000, y: y / 1_000, c, fell });
                    }
                }
            };
            take(g, &same, false);
            let top: Vec<(usize, usize)> = g.rows.first().map_or(vec![], |r| (0..r.len()).filter(|&c| r[c].is_some()).map(|c| (0, c)).collect());
            let held = joined(g, top, |a, b| g.rows[a][b].is_some());
            let loose: Vec<(usize, usize)> = (0..g.rows.len()).flat_map(|a| (0..g.rows[a].len()).map(move |b| (a, b))).filter(|&(a, b)| g.rows[a][b].is_some() && !held.contains(&(a, b))).collect();
            take(g, &loose, true);
            let (popped, fell) = (same.len() as i64, loose.len() as i64);
            // those that fall count for more
            g.points += popped + 2 * fell;
            g.burst += popped + fell;
            g.best = g.best.max(popped + fell);
            (g.gone, g.gone_ms) = (gone, ms);
        } else {
            g.missed += 1;
        }
        while g.rows.last().is_some_and(|r| r.iter().all(Option::is_none)) {
            g.rows.pop();
        }
        if g.missed >= g.allowed {
            g.missed = 0;
            g.allowed = (p.misses - g.burst / 70).max(p.min_misses);
            push(p, g, ms);
        }
        // the field never empties
        while g.rows.len() < 3 {
            push(p, g, ms);
        }
        lost(g).then_some("line")
    }

    /// Where it aims (`-(x + y * PLACE) - 1`), and a shot there (`x + y * PLACE`); under the shooter, its two swap.
    fn input(p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        let place = if value < 0 { -value - 1 } else { value };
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
        if value < 0 || g.shot.is_some() {
            return None;
        }
        let (vx, vy) = aim(g.aim[0] - AT[0], g.aim[1] - AT[1], SHOT);
        g.shot = Some(Shot { c: g.now, x: AT[0] * 1_000, y: AT[1] * 1_000, vx, vy });
        g.now = g.next;
        g.next = deal(p, g);
        None
    }

    /// The straight shot that bursts most, of a fan of them.
    fn bot(p: &Puzzle, g: &State, ms: i64) -> Option<i64> {
        if g.shot.is_some() || ms % 400 != 0 {
            return None;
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

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"points": g.points, "burst": g.burst, "best": g.best})
    }

    fn fits(_p: &Puzzle, g: &State) -> bool {
        g.turn < 2 && g.rows.len() < 40 && g.rows.iter().enumerate().all(|(i, r)| r.len() == wide(g.turn, i))
    }
}
