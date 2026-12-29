//! Fruit Jar: hold a fruit over the jar and let it go. It falls, rolls and settles; two of a kind that touch become
//! one of the next kind, up to the biggest, and two of those vanish. The jar's rim is the end: a fruit that stays over
//! it for `RIM_TICKS` ends the game. The field is `W` × `H` units; places and speeds are in thousandths of a unit, a
//! tick's.
//!
//! The fruits are discs with weight, spin and friction: each tick the pairs that touch are found once, their speeds
//! settled in a few rounds of pushes, and what still overlaps is eased apart.

use crate::arcade::{Arcade, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const W: i64 = 1_000;
pub const H: i64 = 1_440;
/// The jar's inside: its walls, its floor and its rim (units); and how high a fruit is let go.
const LEFT: i64 = 80;
const RIGHT: i64 = 920;
const FLOOR: i64 = 1_400;
const RIM: i64 = 360;
const HAND: i64 = 210;
/// Each kind's half width (units), small to big.
pub const SIZES: [i64; 11] = [30, 40, 53, 64, 79, 95, 112, 132, 152, 176, 204];
/// How often each of the smallest kinds comes to the hand.
const DEALT: [i64; 5] = [30, 27, 20, 14, 9];
/// A drop's value in `input`: the place, and this for letting go.
const DROP: i64 = 10_000;

/// What the fall gains a tick, and its most.
const PULL: i64 = 80;
const FASTEST: i64 = 9_000;
/// Rounds of pushes a tick, friction (%), what is left of a hit's speed (%), and the overlap left alone.
const ROUNDS: usize = 8;
const GRIP: i64 = 35;
const BOUNCE: i64 = 12;
const SLACK: i64 = 300;
/// A hit slower than this doesn't bounce.
const SOFT: i64 = 700;
/// A fruit that touches something and is slower than this comes to rest, keeping this much of its speed (%) each tick.
const SLOW: i64 = 60;
const REST: i64 = 94;
/// Fruits this near each other touch.
const TOUCH: i64 = 1_500;
/// Ticks a fruit may be over the rim, and those a new one is let be.
const RIM_TICKS: i64 = 400;
const NEW_TICKS: i64 = 240;
/// Ticks a fruit made of two takes to grow from their size to its own, pushing the others aside.
const GROW: i64 = 36;
/// Pops this close together (ms) are one run.
const RUN_MS: i64 = 900;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s).
    pub play_s: i64,
    /// The time between two drops.
    pub reload_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, reload_ms: 520 }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub w: i64,
    pub h: i64,
    pub reload_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fruit {
    pub id: i64,
    /// Its kind: an index of `SIZES`.
    pub k: usize,
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    /// How fast its skin turns (as a speed), and how far it has turned (millionths of a radian).
    pub spin: i64,
    pub turn: i64,
    /// Its age in ticks, and how long it has been over the rim.
    pub age: i64,
    pub over: i64,
    /// Made of two (else let go by the hand).
    pub made: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub fruits: Vec<Fruit>,
    /// The hand: where it is (units), its fruit, the next one, and the ticks before it can let go.
    pub x: i64,
    pub now: usize,
    pub next: usize,
    pub cool: i64,
    pub points: i64,
    pub merged: i64,
    /// The biggest kind made or dropped.
    pub biggest: usize,
    /// The pops of the run now, the longest run, and the play's ms of the last pop.
    pub run: i64,
    pub best_run: i64,
    pub pop_ms: i64,
    pub dealt: i64,
    pub ids: i64,
    /// The longest any fruit has been over the rim now (of `RIM_TICKS`).
    pub over: i64,
}

pub struct FruitJar;

fn weight(k: usize) -> i64 {
    SIZES[k] * SIZES[k]
}

impl Fruit {
    /// Its half width now (thousandths of a unit).
    fn half(&self) -> i64 {
        let whole = SIZES[self.k] * 1_000;
        if !self.made || self.age >= GROW || self.k == 0 {
            return whole;
        }
        let from = SIZES[self.k - 1] * 1_000;
        from + (whole - from) * self.age / GROW
    }
}

fn dealt(p: &Puzzle, n: i64) -> usize {
    let mut rng = Rng::new(part_seed(p.seed, "fruit_jar.fruit", n as u64));
    let mut at = rng.between(0, DEALT.iter().sum::<i64>() - 1);
    DEALT.iter().position(|&share| { at -= share; at < 0 }).unwrap_or(0)
}

/// Where the hand can be with a fruit of kind `k`.
fn reach(k: usize, x: i64) -> i64 {
    x.clamp(LEFT + SIZES[k] + 1, RIGHT - SIZES[k] - 1)
}

/// Two bodies that touch: `b` none for the jar. The way from `a` to the other (thousandths), and the overlap.
struct Touching {
    a: usize,
    b: Option<usize>,
    nx: i64,
    ny: i64,
    deep: i64,
    /// The speed they part with after a hit.
    back: i64,
    /// The push so far (weight × speed): friction holds within its share.
    push: i64,
    rub: i64,
}

/// The speed at which `t`'s two close in, and slide past each other.
fn speeds(f: &[Fruit], t: &Touching) -> (i64, i64) {
    let a = &f[t.a];
    let (bx, by, spin) = t.b.map_or((0, 0, 0), |b| (f[b].vx, f[b].vy, f[b].spin));
    let (dx, dy) = (a.vx - bx, a.vy - by);
    ((dx * t.nx + dy * t.ny) / 1_000, (dy * t.nx - dx * t.ny) / 1_000 + a.spin + spin)
}

fn settle(f: &mut [Fruit], all: &mut [Touching]) {
    for t in all.iter_mut() {
        let close = speeds(f, t).0;
        t.back = if close > SOFT { close * BOUNCE / 100 } else { 0 };
    }
    for _ in 0..ROUNDS {
        for t in all.iter_mut() {
            let ma = weight(f[t.a].k);
            // the weight the two are felt as
            let felt = t.b.map_or(ma, |b| ma * weight(f[b].k) / (ma + weight(f[b].k)));
            let push = (t.push + (speeds(f, t).0 + t.back) * felt).max(0);
            let more = push - t.push;
            t.push = push;
            give(f, t, more, 0);
            // a disc's skin gives way three times as easily as its middle
            let most = t.push * GRIP / 100;
            let rub = (t.rub + speeds(f, t).1 * felt / 3).clamp(-most, most);
            let more = rub - t.rub;
            t.rub = rub;
            give(f, t, 0, more);
        }
    }
}

/// A push between the two along their line, and a rub across it.
fn give(f: &mut [Fruit], t: &Touching, push: i64, rub: i64) {
    let (x, y) = ((push * t.nx - rub * t.ny) / 1_000, (push * t.ny + rub * t.nx) / 1_000);
    let mut one = |k: usize, sign: i64| {
        let m = weight(f[k].k);
        f[k].vx -= sign * x / m;
        f[k].vy -= sign * y / m;
        f[k].spin -= 2 * rub / m;
    };
    one(t.a, 1);
    if let Some(b) = t.b {
        one(b, -1);
    }
}

fn touching(f: &[Fruit]) -> Vec<Touching> {
    let mut all = vec![];
    let mut add = |a, b, nx, ny, deep| all.push(Touching { a, b, nx, ny, deep, back: 0, push: 0, rub: 0 });
    for (i, a) in f.iter().enumerate() {
        let r = a.half();
        for (nx, ny, deep) in [(-1_000, 0, LEFT * 1_000 - a.x + r), (1_000, 0, a.x + r - RIGHT * 1_000), (0, 1_000, a.y + r - FLOOR * 1_000)] {
            if deep > 0 {
                add(i, None, nx, ny, deep);
            }
        }
        for (j, b) in f.iter().enumerate().skip(i + 1) {
            let (dx, dy, near) = (b.x - a.x, b.y - a.y, r + b.half());
            if dx.abs() >= near || dy.abs() >= near || dx * dx + dy * dy >= near * near {
                continue;
            }
            let far = isqrt(dx * dx + dy * dy).max(1);
            add(i, Some(j), dx * 1_000 / far, dy * 1_000 / far, near - far);
        }
    }
    all
}

/// The first two of a kind that touch become one of the next, or vanish as the biggest.
fn merge(g: &mut State, ms: i64) -> bool {
    let f = &g.fruits;
    let pair = (0..f.len()).find_map(|i| {
        (i + 1..f.len()).find(|&j| f[j].k == f[i].k && {
            let (dx, dy, near) = (f[j].x - f[i].x, f[j].y - f[i].y, f[i].half() + f[j].half() + TOUCH);
            dx * dx + dy * dy <= near * near
        }).map(|j| (i, j))
    });
    let Some((i, j)) = pair else { return false };
    let (b, a) = (g.fruits.remove(j), g.fruits.remove(i));
    let kind = a.k + 1;
    g.points += (kind * (kind + 1) / 2) as i64;
    g.merged += 1;
    g.run = if g.pop_ms >= 0 && ms - g.pop_ms <= RUN_MS { g.run + 1 } else { 1 };
    g.best_run = g.best_run.max(g.run);
    g.pop_ms = ms;
    if kind < SIZES.len() {
        g.biggest = g.biggest.max(kind);
        g.ids += 1;
        let r = SIZES[a.k] * 1_000;
        g.fruits.push(Fruit {
            id: g.ids,
            k: kind,
            x: ((a.x + b.x) / 2).clamp(LEFT * 1_000 + r, RIGHT * 1_000 - r),
            y: ((a.y + b.y) / 2).min(FLOOR * 1_000 - r),
            vx: (a.vx + b.vx) / 2,
            vy: (a.vy + b.vy) / 2,
            spin: (a.spin + b.spin) / 2,
            turn: a.turn,
            age: 0,
            over: 0,
            made: true,
        });
    }
    true
}

impl Arcade for FruitJar {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        Puzzle { seed, play_s: held(s.play_s, 10, 3_600), w: W, h: H, reload_ms: held(s.reload_ms, 100, 3_000) }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            fruits: vec![],
            x: W / 2,
            now: dealt(p, 0),
            next: dealt(p, 1),
            cool: 0,
            points: 0,
            merged: 0,
            biggest: 0,
            run: 0,
            best_run: 0,
            pop_ms: -1,
            dealt: 2,
            ids: 0,
            over: 0,
        }
    }

    fn tick(_p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        g.cool = (g.cool - 1).max(0);
        for f in &mut g.fruits {
            f.vy = (f.vy + PULL).min(FASTEST);
        }
        let mut all = touching(&g.fruits);
        settle(&mut g.fruits, &mut all);
        for k in all.iter().flat_map(|t| [Some(t.a), t.b]).flatten() {
            let f = &mut g.fruits[k];
            if f.vx.abs() + f.vy.abs() < SLOW {
                (f.vx, f.vy, f.spin) = (f.vx * REST / 100, f.vy * REST / 100, f.spin * REST / 100);
            }
        }
        for f in &mut g.fruits {
            f.x += f.vx;
            f.y += f.vy;
            f.turn = (f.turn + f.spin * 1_000 / SIZES[f.k]) % 6_283_185;
            f.spin = f.spin * 995 / 1_000;
            f.vx = f.vx * 999 / 1_000;
            f.age += 1;
        }
        for t in &all {
            let deep = (t.deep - SLACK).max(0) * 30 / 100;
            let ma = weight(g.fruits[t.a].k);
            let share = t.b.map_or(1_000, |b| 1_000 * weight(g.fruits[b].k) / (ma + weight(g.fruits[b].k)));
            let mut ease = |k: usize, by: i64| {
                g.fruits[k].x += by * t.nx / 1_000;
                g.fruits[k].y += by * t.ny / 1_000;
            };
            ease(t.a, -deep * share / 1_000);
            if let Some(b) = t.b {
                ease(b, deep * (1_000 - share) / 1_000);
            }
        }
        // the jar gives way to nothing, however heavy what presses
        for f in &mut g.fruits {
            let r = f.half() - SLACK;
            f.x = f.x.clamp(LEFT * 1_000 + r, RIGHT * 1_000 - r);
            f.y = f.y.min(FLOOR * 1_000 - r);
        }
        while merge(g, ms) {}
        g.over = 0;
        for f in &mut g.fruits {
            let high = f.age > NEW_TICKS && f.y - SIZES[f.k] * 1_000 < RIM * 1_000;
            f.over = if high { f.over + 1 } else { 0 };
            g.over = g.over.max(f.over);
        }
        (g.over >= RIM_TICKS).then_some("full")
    }

    /// The hand moved to a place (`x`), or moved there and opened (`x + DROP`).
    fn input(p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if !(0..2 * DROP).contains(&value) {
            return None;
        }
        g.x = reach(g.now, value % DROP);
        if value < DROP || g.cool > 0 {
            return None;
        }
        g.ids += 1;
        g.biggest = g.biggest.max(g.now);
        // a hair to one side, so nothing balances on a point
        let lean = if g.ids % 2 == 0 { 150 } else { -150 };
        g.fruits.push(Fruit { id: g.ids, k: g.now, x: g.x * 1_000 + lean, y: HAND * 1_000, vx: 0, vy: 1_000, spin: 0, turn: 0, age: 0, over: 0, made: false });
        g.now = g.next;
        g.next = dealt(p, g.dealt);
        g.dealt += 1;
        g.x = reach(g.now, g.x);
        g.cool = p.reload_ms / crate::arcade::TICK_MS;
        None
    }

    /// Onto one of its kind that nothing covers, else beside the next kind up, else where the heap is lowest.
    fn bot(_p: &Puzzle, g: &State, _ms: i64) -> Option<i64> {
        if g.cool > 0 || g.fruits.iter().any(|f| f.age < 160) {
            return None;
        }
        let top = |x: i64| {
            g.fruits.iter().filter(|f| (f.x / 1_000 - x).abs() < SIZES[f.k] + SIZES[g.now]).map(|f| f.y / 1_000 - SIZES[f.k]).min().unwrap_or(FLOOR)
        };
        let open = |f: &&Fruit| top(f.x / 1_000) >= f.y / 1_000 - SIZES[f.k];
        let onto = g.fruits.iter().filter(|f| f.k == g.now).find(open).or_else(|| g.fruits.iter().filter(|f| f.k == g.now + 1).find(open));
        let x = onto.map(|f| f.x / 1_000).unwrap_or_else(|| (0..20).map(|i| reach(g.now, 90 + i * 43)).max_by_key(|&x| top(x)).unwrap_or(W / 2));
        Some(reach(g.now, x) + DROP)
    }

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"points": g.points, "merged": g.merged, "biggest": g.biggest, "best_run": g.best_run})
    }

    fn fits(_p: &Puzzle, g: &State) -> bool {
        g.now < SIZES.len() && g.next < SIZES.len() && g.fruits.len() < 400 && g.fruits.iter().all(|f| f.k < SIZES.len())
    }
}
