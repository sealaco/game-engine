//! Ninja Chop: fruit is tossed up from below the field in arcs and falls back; slice it by moving the
//! finger across it. A bomb sliced ends the game, and so do three fruits falling away whole. Several
//! fruits sliced in one stroke give a bonus. Tosses come faster and bigger, and gravity grows, as the
//! play goes on; each toss (the seed's) is one to a few fruits and sometimes a bomb.
//! The field is 1,000 × 1,600 units; a fruit's place is in thousandths of a unit and its way in
//! thousandths a tick. The input is a point of the finger's stroke, `x + y * 10_000` in units, and
//! `-(x + y * 10_000) - 1` where a stroke starts; a stroke slices along the segments between its points.

use crate::arcade::{Arcade, TICK_MS, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const W: i64 = 1_000;
const H: i64 = 1_600;
/// A fruit's (and a bomb's) radius, in units.
const R: i64 = 75;
/// How many looks a fruit has; a bomb is the look after them.
const FRUITS: usize = 5;
const BOMB: u8 = FRUITS as u8;
/// A toss keeps this far from the sides (units).
const MARGIN: i64 = 110;
/// How high a fruit goes above the bottom edge, in units (low, high).
const APEX: (i64, i64) = (1_000, 1_400);
/// The first toss, and from when bombs come (play ms).
const FIRST_MS: i64 = 500;
const BOMB_FROM_MS: i64 = 5_000;
/// Fruits sliced this close in time in one stroke are a combo.
const COMBO_MS: i64 = 500;
/// The points of the stroke kept for the scene.
const TRAIL: usize = 8;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Gravity at the start, in units a second squared, what each second adds, and its most.
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    /// The wait between two tosses (ms): at the start, and at the play's end.
    pub gap_ms: i64,
    pub min_gap_ms: i64,
    /// The most fruits in a toss at the play's end (two at the start, one more every 20 s).
    pub most: i64,
    /// The share (%) of fruits that are bombs, from 5 s in.
    pub bomb: i64,
    /// Fruits falling away whole that end it.
    pub misses: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            gravity: 2_000,
            gravity_up: 15,
            max_gravity: 2_800,
            gap_ms: 1_300,
            min_gap_ms: 600,
            most: 4,
            bomb: 12,
            misses: 3,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field's size and a fruit's radius, in units.
    pub w: i64,
    pub h: i64,
    pub r: i64,
    pub gravity: i64,
    pub gravity_up: i64,
    pub max_gravity: i64,
    pub gap_ms: i64,
    pub min_gap_ms: i64,
    pub most: i64,
    pub bomb: i64,
    pub misses: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Fruit {
    /// Its number, in the order tossed.
    pub id: i64,
    /// Its look (0 to 4), or 5 for a bomb.
    pub kind: u8,
    /// Its place, in thousandths of a unit (y down), and its way in thousandths a tick.
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    /// Its gravity, in thousandths a tick squared.
    pub g: i64,
    /// The play's ms when it was sliced (0: whole); a cut fruit flies on until it is out.
    pub cut: i64,
    /// The blade's line through it when sliced, for the pieces to part along: its way (x, y, in units)
    /// and where it passed, from the fruit's middle along the way turned a quarter, (-y, x) (units).
    #[serde(default)]
    pub blade: [i64; 3],
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub fruits: Vec<Fruit>,
    /// The tosses made, and the play's ms of the next.
    pub wave: i64,
    pub next_ms: i64,
    /// The fruits and bombs tossed.
    pub thrown: i64,
    pub sliced: i64,
    pub bonus: i64,
    /// Fruits that fell away whole.
    pub misses: i64,
    /// The latest stroke's last points: x, y (units) and the play's ms.
    pub trail: Vec<[i64; 3]>,
    /// Fruits sliced in the stroke's latest run, and the ms of the last.
    pub combo: i64,
    pub combo_ms: i64,
}

pub struct NinjaChop;

/// Whether the segment `a`-`b` passes within `r` of the centre `c` (all in thousandths of a unit).
fn cuts(a: (i64, i64), b: (i64, i64), c: (i64, i64), r: i64) -> bool {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let (acx, acy) = (c.0 - a.0, c.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let dot = abx * acx + aby * acy;
    let r2 = i128::from(r) * i128::from(r);
    if dot <= 0 || len2 == 0 {
        // nearest the segment's start
        return i128::from(acx * acx + acy * acy) <= r2;
    }
    if dot >= len2 {
        // nearest its end
        let (bcx, bcy) = (c.0 - b.0, c.1 - b.1);
        return i128::from(bcx * bcx + bcy * bcy) <= r2;
    }
    // nearest a point between: the distance to the line, squared, is cross² / len²
    let cross = i128::from(abx * acy - aby * acx);
    cross * cross <= r2 * i128::from(len2)
}

/// The blade's line `a`-`b` across a fruit at `c` (thousandths of a unit): its way (units) and where it
/// passed, from `c` along the way turned a quarter (units, held within the radius `r`).
fn blade(a: (i64, i64), b: (i64, i64), c: (i64, i64), r: i64) -> [i64; 3] {
    let (dx, dy) = ((b.0 - a.0) / 1_000, (b.1 - a.1) / 1_000);
    let len = isqrt(dx * dx + dy * dy).max(1);
    let cross =
        (b.0 - a.0) / 1_000 * ((c.1 - a.1) / 1_000) - (b.1 - a.1) / 1_000 * ((c.0 - a.0) / 1_000);
    [dx, dy, (-cross / len).clamp(-r, r)]
}

/// A point of the field as an input; `start` marks the first point of a stroke.
fn point(x: i64, y: i64, start: bool) -> i64 {
    let at = x + y * 10_000;
    if start { -at - 1 } else { at }
}

/// Where a fruit is, `ahead` ticks on (0 or 1), in thousandths of a unit.
fn after(f: &Fruit, ahead: i64) -> (i64, i64) {
    (f.x + ahead * f.vx, f.y + ahead * (f.vy + f.g))
}

/// The computer's strokes across a fruit whose middle is at `c` (units), best first: about 80 long,
/// straight across it, or across its side (to keep clear of a bomb next to it), four ways.
fn strokes(c: (i64, i64)) -> Vec<((i64, i64), (i64, i64))> {
    let mut all = Vec::new();
    for (ux, uy) in [(40, 0), (0, 40), (28, 28), (28, -28)] {
        for off in [0, 35, -35, 60, -60] {
            let (ox, oy) = (-uy * off / 40, ux * off / 40);
            all.push((
                (c.0 + ox - ux, c.1 + oy - uy),
                (c.0 + ox + ux, c.1 + oy + uy),
            ));
        }
    }
    all
}

impl NinjaChop {
    /// Toss `s.wave`: its fruits leave from below the field, and the next toss is set.
    fn toss(p: &Puzzle, s: &mut State, ms: i64) {
        let mut rng = Rng::new(part_seed(p.seed, "ninja_chop.toss", s.wave as u64));
        let most = (2 + ms / 20_000).min(p.most);
        let gravity = (p.gravity + p.gravity_up * ms / 1_000).min(p.max_gravity);
        let g = (gravity * TICK_MS * TICK_MS / 1_000).max(1);
        for _ in 0..rng.between(1, most) {
            let bomb = ms >= BOMB_FROM_MS && (rng.below(100) as i64) < p.bomb;
            let look = rng.below(FRUITS) as u8;
            let from = rng.between(MARGIN, p.w - MARGIN) * 1_000;
            let to = rng.between(MARGIN, p.w - MARGIN) * 1_000;
            let apex = rng.between(APEX.0, APEX.1) * 1_000;
            // up fast enough to reach `apex`, and across to `to` by the time it is back down
            let vy = -isqrt(2 * g * apex);
            let flight = (-2 * vy / g).max(1);
            s.fruits.push(Fruit {
                id: s.thrown,
                kind: if bomb { BOMB } else { look },
                x: from,
                y: (p.h + p.r) * 1_000,
                vx: (to - from) / flight,
                vy,
                g,
                cut: 0,
                blade: [0; 3],
            });
            s.thrown += 1;
        }
        s.wave += 1;
        let gap = p.gap_ms - (p.gap_ms - p.min_gap_ms) * ms / (p.play_s * 1_000);
        s.next_ms = ms + gap.max(TICK_MS);
    }
}

impl Arcade for NinjaChop {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let gravity = held(s.gravity, 500, 6_000);
        let gap_ms = held(s.gap_ms, 200, 5_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            r: R,
            gravity,
            gravity_up: held(s.gravity_up, 0, 200),
            max_gravity: held(s.max_gravity, gravity, 8_000),
            gap_ms,
            min_gap_ms: held(s.min_gap_ms, 100, gap_ms),
            most: held(s.most, 1, 6),
            bomb: held(s.bomb, 0, 100),
            misses: held(s.misses, 1, 9),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            fruits: Vec::new(),
            wave: 0,
            next_ms: FIRST_MS,
            thrown: 0,
            sliced: 0,
            bonus: 0,
            misses: 0,
            trail: Vec::new(),
            combo: 0,
            combo_ms: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        for f in s.fruits.iter_mut() {
            f.vy += f.g;
            f.x += f.vx;
            f.y += f.vy;
        }
        // back down below the field: a whole fruit is a miss
        let out = (p.h + p.r) * 1_000;
        let mut fell = 0;
        s.fruits.retain(|f| {
            let gone = f.vy > 0 && f.y > out;
            if gone && f.cut == 0 && f.kind != BOMB {
                fell += 1;
            }
            !gone
        });
        s.misses += fell;
        if ms >= s.next_ms {
            NinjaChop::toss(p, s, ms);
        }
        (s.misses >= p.misses).then_some("dropped")
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        let start = value < 0;
        let at = if start { -(value + 1) } else { value };
        let (x, y) = (at % 10_000, (at / 10_000).min(10_000));
        if start {
            s.trail.clear();
            s.combo = 0;
        }
        let from = s.trail.last().copied();
        s.trail.push([x, y, ms]);
        if s.trail.len() > TRAIL {
            s.trail.remove(0);
        }
        // the stroke so far goes on to this point: what it crosses is sliced
        let [fx, fy, _] = from?;
        let (a, b) = ((fx * 1_000, fy * 1_000), (x * 1_000, y * 1_000));
        let mut bomb = false;
        for f in s.fruits.iter_mut() {
            if f.cut != 0 || !cuts(a, b, (f.x, f.y), p.r * 1_000) {
                continue;
            }
            f.cut = ms;
            f.blade = blade(a, b, (f.x, f.y), p.r);
            if f.kind == BOMB {
                bomb = true;
                continue;
            }
            s.sliced += 1;
            if ms - s.combo_ms > COMBO_MS {
                s.combo = 0;
            }
            s.combo += 1;
            s.combo_ms = ms;
            // the second fruit of a stroke earns the bonus for both, each one after it one more
            s.bonus += match s.combo {
                0 | 1 => 0,
                2 => 2,
                _ => 1,
            };
        }
        bomb.then_some("bomb")
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        let units = |f: &Fruit, ahead: i64| {
            let c = after(f, ahead);
            (c.0 / 1_000, c.1 / 1_000)
        };
        let inside = |q: (i64, i64)| (0..p.w).contains(&q.0) && (0..p.h).contains(&q.1);
        // whether a stroke slices the fruit and no bomb, with everything `ahead` ticks on: a stroke's
        // second point comes a tick after its first, so it is judged one tick ahead
        let good = |ahead: i64, f: &Fruit, a: (i64, i64), b: (i64, i64)| {
            let (a, b) = ((a.0 * 1_000, a.1 * 1_000), (b.0 * 1_000, b.1 * 1_000));
            cuts(a, b, after(f, ahead), (p.r - 8) * 1_000)
                && !s.fruits.iter().any(|g| {
                    g.kind == BOMB && g.cut == 0 && cuts(a, b, after(g, ahead), (p.r + 8) * 1_000)
                })
        };
        // the stroke begun a tick ago goes on: its second point, across the fruit it was begun for
        if let [[x, y, at]] = s.trail[..] {
            if at == ms - TICK_MS {
                for f in s.fruits.iter().filter(|f| f.cut == 0 && f.kind != BOMB) {
                    let end = strokes(units(f, 0))
                        .into_iter()
                        .find(|&(a, b)| a == (x, y) && inside(b) && good(0, f, a, b));
                    if let Some((_, b)) = end {
                        return Some(point(b.0, b.1, false));
                    }
                }
            }
        }
        // else a fruit at the top of its arc or past it, the lowest first (the soonest to fall away),
        // sliced by the first stroke across it that keeps clear of the bombs
        let mut ready: Vec<&Fruit> = s
            .fruits
            .iter()
            .filter(|f| {
                f.cut == 0 && f.kind != BOMB && f.vy >= -3 * f.g && f.y / 1_000 <= p.h - 2 * p.r
            })
            .collect();
        ready.sort_by_key(|f| -f.y);
        ready.into_iter().find_map(|f| {
            strokes(units(f, 1))
                .into_iter()
                .find(|&(a, b)| inside(a) && inside(b) && good(1, f, a, b))
                .map(|(a, _)| point(a.0, a.1, true))
        })
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"fruits": s.sliced, "bonus": s.bonus, "misses": s.misses})
    }

    fn fits(_p: &Puzzle, s: &State) -> bool {
        s.trail.len() <= TRAIL && s.fruits.len() <= 64
    }
}
