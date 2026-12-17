//! Mini Golf: one hole; sink it in as few shots as you can. Each shot (an angle and a power) rolls
//! the ball in fixed steps: rails, walls and trees bounce it, sand slows it, the cup's lip pulls
//! it in. Course units are 100 wide and 140 tall, y down; an angle is in degrees from +x toward
//! +y (270 aims up). The same course and physics as the server's
//! `apps/api/app/games/mini_golf/course.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

const WW: f64 = 100.0;
const HH: f64 = 140.0;
const BALL_R: f64 = 1.8;
const CUP_R: f64 = 3.4;
const MAX_SPEED: f64 = 160.0; // a full-power shot's speed (units/s)
pub const MIN_POWER_PCT: u32 = 5; // a softer shot is played at this
const STEP_HZ: u32 = 240;
const DT: f64 = 1.0 / STEP_HZ as f64;
const MAX_STEPS: u32 = STEP_HZ * 10; // a roll ends after 10 s whatever happens
const PATH_EVERY: u32 = 4; // a path point every this many steps (60 a second)
const BOUNCE: f64 = 0.72;
const GRASS: (f64, f64) = (12.0, 0.6); // slowdown: a constant part plus a part growing with speed
const SAND: (f64, f64) = (90.0, 3.0);
const STOP: f64 = 2.0;
const SINK_SPEED: f64 = 75.0; // faster than this, the ball skips over the cup
const LIP_PULL: f64 = 40.0;
const LIP_R: f64 = CUP_R + BALL_R;
const WALL_ROWS: [f64; 4] = [44.0, 62.0, 80.0, 98.0];
const HOLE_TRIES: usize = 40; // holes drawn at most to find one with an ace
const PROBE_DT: f64 = DT * 4.0; // the ace search's rough rolls
const ACE_LEADS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// A hole: the tee at the bottom, the cup at the top, walls, sand traps and trees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub tee: Point,
    pub cup: Point,
    pub walls: Vec<Rect>,
    pub sand: Vec<Circle>,
    pub trees: Vec<Circle>,
}

/// A shot that sinks the ball from the tee: degrees and power (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ace {
    pub angle: f64,
    pub power: f64,
}

/// `v` rounded to `digits` decimals as the server rounds (the nearest, ties to even).
fn round_to(v: f64, digits: usize) -> f64 {
    format!("{v:.digits$}").parse().unwrap()
}

fn r1(v: f64) -> f64 {
    round_to(v, 1)
}

fn rnd(rng: &mut Rng, a: f64, b: f64) -> f64 {
    a + rng.unit() * (b - a)
}

/// The length of (dx, dy) (libm's `hypot` doesn't build to plain JS).
fn dist(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

fn rect_dist(w: &Rect, x: f64, y: f64) -> f64 {
    let cx = x.clamp(w.x, w.x + w.w);
    let cy = y.clamp(w.y, w.y + w.h);
    dist(x - cx, y - cy)
}

/// One hole: walls with a gap, trees and sand (one of each, or 3 walls, 3 trees and 2 sand
/// traps when `many`). The first tree stands near the straight line from the tee.
pub fn draw_hole(rng: &mut Rng, many: bool) -> Hole {
    let tee = Point {
        x: r1(rnd(rng, 20.0, 80.0)),
        y: 126.0,
    };
    let cup = Point {
        x: r1(rnd(rng, 15.0, 85.0)),
        y: r1(rnd(rng, 14.0, 24.0)),
    };
    let mut rows = WALL_ROWS;
    rng.shuffle(&mut rows);
    let mut walls = vec![];
    for &y in &rows[..if many { 3 } else { 1 }] {
        let w = rnd(rng, 30.0, 50.0);
        let x = match rng.below(3) {
            0 => 0.0,
            1 => WW - w,
            _ => rnd(rng, 12.0, WW - w - 12.0),
        };
        walls.push(Rect {
            x: r1(x),
            y,
            w: r1(w),
            h: 3.0,
        });
    }
    let (mut sand, mut trees): (Vec<Circle>, Vec<Circle>) = (vec![], vec![]);
    let free = |c: &Circle, sand: &[Circle], trees: &[Circle]| {
        dist(c.x - tee.x, c.y - tee.y) > c.r + 10.0
            && dist(c.x - cup.x, c.y - cup.y) > c.r + 8.0
            && walls.iter().all(|w| rect_dist(w, c.x, c.y) > c.r + 4.0)
            && sand
                .iter()
                .chain(trees)
                .all(|o| dist(c.x - o.x, c.y - o.y) > c.r + o.r + 4.0)
    };
    // `on_line`: near the straight line from the tee to the cup, else anywhere
    let place = |rng: &mut Rng,
                 into_trees: bool,
                 n: usize,
                 lo: f64,
                 hi: f64,
                 on_line: bool,
                 sand: &mut Vec<Circle>,
                 trees: &mut Vec<Circle>| {
        let mut k = 0;
        for _ in 0..80 {
            if k >= n {
                return;
            }
            let r = rnd(rng, lo, hi);
            let (x, y) = if on_line {
                let t = rnd(rng, 0.3, 0.7);
                let x = (tee.x + (cup.x - tee.x) * t + rnd(rng, -4.0, 4.0)).clamp(8.0, WW - 8.0);
                (x, tee.y + (cup.y - tee.y) * t)
            } else {
                (rnd(rng, r + 2.0, WW - r - 2.0), rnd(rng, 30.0, 112.0))
            };
            let c = Circle {
                x: r1(x),
                y: r1(y),
                r: r1(r),
            };
            if free(&c, sand, trees) {
                if into_trees {
                    trees.push(c)
                } else {
                    sand.push(c)
                }
                k += 1;
            }
        }
    };
    place(rng, true, 1, 4.0, 5.5, true, &mut sand, &mut trees);
    let more = (if many { 3 } else { 1 }) - trees.len();
    place(rng, true, more, 4.0, 5.5, false, &mut sand, &mut trees);
    place(
        rng,
        false,
        if many { 2 } else { 1 },
        7.0,
        12.0,
        false,
        &mut sand,
        &mut trees,
    );
    Hole {
        tee,
        cup,
        walls,
        sand,
        trees,
    }
}

/// A hole and an ace on it: holes are drawn until one has an ace (None after `HOLE_TRIES`).
pub fn make_hole(rng: &mut Rng, many: bool) -> Option<(Hole, Ace)> {
    (0..HOLE_TRIES).find_map(|_| {
        let hole = draw_hole(rng, many);
        find_ace(&hole).map(|ace| (hole, ace))
    })
}

// ---------------------------------------------------------------- the ball

/// A shot's outcome: where the ball stopped (the cup's centre when it sank, to a hundredth), its
/// path (the start, a point to a tenth every `PATH_EVERY` steps, the stop), how long it rolled and
/// how near the cup it came.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Roll {
    pub x: f64,
    pub y: f64,
    pub sunk: bool,
    pub steps: u32,
    pub ms: u32,
    pub closest: f64,
    pub path: Vec<[f64; 2]>,
}

/// The ball hit from (x, y) at an angle (tenths of a degree) and a power (%).
pub fn roll(hole: &Hole, x: f64, y: f64, angle_tenths: u32, power_pct: u32) -> Roll {
    run(hole, x, y, angle_tenths, power_pct, DT, PATH_EVERY)
}

/// A shot as the screen sends it (degrees, power 0 to 1), to a tenth of a degree and a hundredth
/// of power (at least `MIN_POWER_PCT`): (tenths, percent).
pub fn shot_of(angle: f64, power: f64) -> (u32, u32) {
    let tenths = ((angle.rem_euclid(360.0) * 10.0 + 0.5).floor() as u32) % 3600;
    let pct = ((power.clamp(0.0, 1.0) * 100.0 + 0.5).floor() as u32).max(MIN_POWER_PCT);
    (tenths, pct)
}

#[allow(clippy::too_many_arguments)]
fn bounce(x: f64, y: f64, vx: f64, vy: f64, px: f64, py: f64, reach: f64) -> (f64, f64, f64, f64) {
    let (dx, dy) = (x - px, y - py);
    let d2 = dx * dx + dy * dy;
    if d2 >= reach * reach || d2 < 1e-12 {
        return (x, y, vx, vy);
    }
    let d = d2.sqrt();
    let (nx, ny) = (dx / d, dy / d);
    let (x, y) = (px + nx * reach, py + ny * reach);
    let vn = vx * nx + vy * ny;
    if vn < 0.0 {
        (
            x,
            y,
            vx - (1.0 + BOUNCE) * vn * nx,
            vy - (1.0 + BOUNCE) * vn * ny,
        )
    } else {
        (x, y, vx, vy)
    }
}

/// Steps of `dt` (`every`: a path point every so many, 0 for none).
fn run(
    hole: &Hole,
    mut x: f64,
    mut y: f64,
    angle_tenths: u32,
    power_pct: u32,
    dt: f64,
    every: u32,
) -> Roll {
    let a = (angle_tenths as f64 / 10.0).to_radians();
    let speed = MAX_SPEED * power_pct as f64 / 100.0;
    let (mut vx, mut vy) = (a.cos() * speed, a.sin() * speed);
    let walls: Vec<(f64, f64, f64, f64)> = hole
        .walls
        .iter()
        .map(|w| (w.x, w.y, w.x + w.w, w.y + w.h))
        .collect();
    let trees: Vec<(f64, f64, f64)> = hole
        .trees
        .iter()
        .map(|t| (t.x, t.y, t.r + BALL_R))
        .collect();
    let sand: Vec<(f64, f64, f64)> = hole.sand.iter().map(|s| (s.x, s.y, s.r * s.r)).collect();
    let (cx, cy) = (hole.cup.x, hole.cup.y);
    let (lo_x, hi_x, lo_y, hi_y) = (BALL_R, WW - BALL_R, BALL_R, HH - BALL_R);
    let limit = (MAX_STEPS as f64 * DT / dt).round() as u32;
    let mut path = if every > 0 { vec![[x, y]] } else { vec![] };
    let mut closest = dist(cx - x, cy - y);
    let mut sunk = false;
    let mut steps = 0;
    while steps < limit {
        steps += 1;
        x += vx * dt;
        y += vy * dt;
        if x < lo_x {
            (x, vx) = (lo_x, vx.abs() * BOUNCE);
        } else if x > hi_x {
            (x, vx) = (hi_x, -vx.abs() * BOUNCE);
        }
        if y < lo_y {
            (y, vy) = (lo_y, vy.abs() * BOUNCE);
        } else if y > hi_y {
            (y, vy) = (hi_y, -vy.abs() * BOUNCE);
        }
        for &(x0, y0, x1, y1) in &walls {
            let px = if x < x0 {
                x0
            } else if x > x1 {
                x1
            } else {
                x
            };
            let py = if y < y0 {
                y0
            } else if y > y1 {
                y1
            } else {
                y
            };
            (x, y, vx, vy) = bounce(x, y, vx, vy, px, py, BALL_R);
        }
        for &(tx, ty, reach) in &trees {
            (x, y, vx, vy) = bounce(x, y, vx, vy, tx, ty, reach);
        }
        let (dx, dy) = (cx - x, cy - y);
        let dc = (dx * dx + dy * dy).sqrt();
        closest = closest.min(dc);
        let mut speed = (vx * vx + vy * vy).sqrt();
        let on_lip = dc < LIP_R;
        if dc < CUP_R && speed < SINK_SPEED {
            sunk = true;
            (x, y) = (cx, cy);
            break;
        }
        if on_lip && dc > 1e-6 {
            vx += dx / dc * LIP_PULL * dt;
            vy += dy / dc * LIP_PULL * dt;
            speed = (vx * vx + vy * vy).sqrt();
        }
        let (mut drag, mut grow) = GRASS;
        for &(sx, sy, r2) in &sand {
            if (x - sx) * (x - sx) + (y - sy) * (y - sy) < r2 {
                (drag, grow) = SAND;
                break;
            }
        }
        let after = speed - (drag + grow * speed) * dt;
        if after <= STOP && !on_lip {
            break;
        }
        let m = if speed > 1e-6 {
            after.max(0.0) / speed
        } else {
            0.0
        };
        vx *= m;
        vy *= m;
        if every > 0 && steps % every == 0 {
            path.push([r1(x), r1(y)]);
        }
    }
    let (x, y) = (round_to(x, 2), round_to(y, 2));
    if every > 0 {
        path.push([x, y]);
    }
    Roll {
        x,
        y,
        sunk,
        steps,
        ms: steps * 1000 / STEP_HZ,
        closest,
        path,
    }
}

// ---------------------------------------------------------------- the ace

/// A hole in one from the tee, or None: rough full-power rolls each whole degree find the aims
/// that pass near the cup; around those, each tenth that passes over the lip tries the powers.
pub fn find_ace(hole: &Hole) -> Option<Ace> {
    let (tx, ty) = (hole.tee.x, hole.tee.y);
    let mut rough: Vec<(f64, u32)> = (0..3600)
        .step_by(10)
        .map(|a| (run(hole, tx, ty, a, 100, PROBE_DT, 0).closest, a))
        .collect();
    rough.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
    for &(_, lead) in &rough[..ACE_LEADS] {
        for off in [
            0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6, -6, 7, -7, 8, -8, 9, -9,
        ] {
            let angle = (lead as i32 + off).rem_euclid(3600) as u32;
            if run(hole, tx, ty, angle, 100, PROBE_DT, 0).closest >= LIP_R + 2.0 {
                continue;
            }
            if let Some(power) = ace_power(hole, tx, ty, angle) {
                return Some(Ace {
                    angle: angle as f64 / 10.0,
                    power: power as f64 / 100.0,
                });
            }
        }
    }
    None
}

/// The softest power that sinks a ball shot at `angle`, or None.
fn ace_power(hole: &Hole, x: f64, y: f64, angle: u32) -> Option<u32> {
    if run(hole, x, y, angle, 100, DT, 0).closest >= LIP_R {
        return None;
    }
    (MIN_POWER_PCT..=100).find(|&p| run(hole, x, y, angle, p, DT, 0).sunk)
}

/// The hole's name for a player's shots: "ace" … "over" (three or more over par), or "out" when
/// the ball isn't in.
pub fn outcome(shots: u32, par: u32, sunk: bool) -> &'static str {
    if !sunk {
        return "out";
    }
    if shots == 1 {
        return "ace";
    }
    match shots as i64 - par as i64 {
        ..-2 => "albatross",
        -2 => "eagle",
        -1 => "birdie",
        0 => "par",
        1 => "bogey",
        2 => "double_bogey",
        _ => "over",
    }
}

// ---------------------------------------------------------------- levels

/// A level: the hole, its par, the most shots, and an ace on it.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub hole: Hole,
    pub par: u32,
    pub max_shots: u32,
    pub ace: Ace,
}

/// A level's (crowded, par).
fn level_row(level: u32) -> (bool, u32) {
    match level {
        0..=15 => (false, 3),
        16..=30 => (true, 3),
        31..=40 => (false, 2),
        _ => (true, 2),
    }
}

fn make(rng: &mut Rng, like: u32) -> Level {
    let (many, par) = level_row(like);
    let (hole, ace) = (0..)
        .find_map(|_| make_hole(rng, many))
        .expect("holes are drawn until one has an ace");
    Level {
        hole,
        par,
        max_shots: 8,
        ace,
    }
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("mini_golf", level), level)
}

/// The daily hole (days since 1970) as crowded as level `like`'s.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("mini_golf.daily", day), like)
}

/// Stars for a hole sunk in `shots`: 3 at par or under, 2 one over, else 1.
pub fn stars(par: u32, shots: u32) -> u8 {
    if shots <= par {
        3
    } else if shots <= par + 1 {
        2
    } else {
        1
    }
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, Moved, Step, playing, refuse, serve};
use serde_json::{Value, json};

/// La Promo's settings the rules read (its points ladder and clock stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub par: u32,
    pub max_shots: u32,
    /// `few` or `many`.
    pub obstacles: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            par: 3,
            max_shots: 8,
            obstacles: "few".into(),
        }
    }
}

/// The day's hole as La Promo's content has it: the hole, its par, the most shots and an ace on
/// it (a shot that sinks the ball from the tee).
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub hole: Hole,
    pub par: u32,
    pub max_shots: u32,
    pub ace: Ace,
}

/// A shot played: its aim, where it started and stopped, whether it sank and its time.
#[derive(Serialize, Deserialize, Clone)]
pub struct Shot {
    pub angle: f64,
    pub power: f64,
    pub from: Point,
    pub to: Point,
    pub sunk: bool,
    pub ms: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub ball: Point,
    pub shots: Vec<Shot>,
    pub sunk: bool,
    pub finished: bool,
}

pub struct MiniGolf;

/// A number a shot is aimed with: a whole or decimal number that is finite (a bool is none).
fn number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|v| v.is_finite())
}

/// The ball and the count: what a shot answers and the view holds.
fn numbers(d: &Day, s: &State) -> Value {
    let shots = s.shots.len() as u32;
    json!({"ball": s.ball, "shots": shots,
           "stops": s.shots.iter().map(|x| x.to).collect::<Vec<_>>(),
           "sunk": s.sunk, "finished": s.finished,
           "outcome": if s.finished { json!(outcome(shots, d.par, s.sunk)) } else { Value::Null }})
}

impl Game for MiniGolf {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(2..=5).contains(&s.par)
            || !(5..=12).contains(&s.max_shots)
            || !["few", "many"].contains(&s.obstacles.as_str())
        {
            return Err("par 2 to 5, max_shots 5 to 12, obstacles few or many".into());
        }
        let (hole, ace) = make_hole(&mut Rng::new(seed), s.obstacles == "many")
            .ok_or("No hole with a hole in one came from this seed.")?;
        Ok(Day {
            hole,
            par: s.par,
            max_shots: s.max_shots,
            ace,
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let inside = |p: &Point| (0.0..=100.0).contains(&p.x) && (0.0..=140.0).contains(&p.y);
        inside(&d.hole.tee)
            && inside(&d.hole.cup)
            && d.hole.walls.len() + d.hole.sand.len() + d.hole.trees.len() <= 30
            && d.max_shots >= 1
            && state.is_none_or(|s| {
                inside(&s.ball)
                    && s.shots.len() <= d.max_shots as usize
                    && s.shots.iter().all(|x| inside(&x.from) && inside(&x.to))
            })
    }

    fn start(d: &Day) -> State {
        State {
            ball: d.hole.tee,
            shots: vec![],
            sunk: false,
            finished: false,
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        let mut out = numbers(d, s);
        out["hole"] = json!(d.hole);
        out["par"] = json!(d.par);
        out["max_shots"] = json!(d.max_shots);
        out
    }

    /// A shot `{angle: degrees, power: 0 to 1}` (0° aims right, 270° up), to a tenth of a degree
    /// and a hundredth of power (at least 5%). The answer holds the ball's `path` (a point every
    /// 1000/60 ms, `ms` in all, taken off the clock as `pause_ms`); a sunk ball or the last shot
    /// ends the game.
    fn step(
        d: &Day,
        s: &State,
        mv: &Value,
        _elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some((|| {
            playing(s.finished)?;
            let (Some(angle), Some(power)) = (number(mv.get("angle")), number(mv.get("power")))
            else {
                return Err(refuse("invalid_move", "Aim and pull back to shoot."));
            };
            let (tenths, pct) = shot_of(angle, power);
            let rolled = roll(&d.hole, s.ball.x, s.ball.y, tenths, pct);
            let to = Point {
                x: rolled.x,
                y: rolled.y,
            };
            let shot = Shot {
                angle: f64::from(tenths) / 10.0,
                power: f64::from(pct) / 100.0,
                from: s.ball,
                to,
                sunk: rolled.sunk,
                ms: rolled.ms,
            };
            let mut shots = s.shots.clone();
            shots.push(shot.clone());
            let finished = rolled.sunk || shots.len() >= d.max_shots as usize;
            let next = State {
                ball: to,
                shots,
                sunk: rolled.sunk,
                finished,
            };
            let mut answer = numbers(d, &next);
            answer["shot"] = json!(next.shots.len());
            answer["angle"] = json!(shot.angle);
            answer["power"] = json!(shot.power);
            answer["path"] = json!(rolled.path);
            answer["ms"] = json!(rolled.ms);
            Ok(Step {
                state: next,
                answer,
                finished,
                pause_ms: i64::from(rolled.ms),
            })
        })())
    }

    /// Whether the ball is `sunk`, in how many `shots` of the most (`max_shots`) against `par`,
    /// and the hole's name for it (`outcome`).
    fn result(d: &Day, s: &State) -> Value {
        let shots = s.shots.len() as u32;
        json!({"sunk": s.sunk, "shots": shots, "par": d.par, "max_shots": d.max_shots,
               "finished": s.finished, "outcome": outcome(shots, d.par, s.sunk)})
    }

    /// The hole, every shot's start, stop and aim, the outcome and the ace.
    fn reveal(d: &Day, s: &State) -> Value {
        json!({"hole": d.hole, "par": d.par, "max_shots": d.max_shots,
               "shots": s.shots.iter().map(|x| json!({"from": x.from, "to": x.to, "sunk": x.sunk,
                   "angle": x.angle, "power": x.power})).collect::<Vec<_>>(),
               "sunk": s.sunk, "outcome": outcome(s.shots.len() as u32, d.par, s.sunk),
               "ace": d.ace})
    }

    /// A hole in one found from the hole alone (null when there is none).
    fn solve(d: &Day) -> Option<Value> {
        Some(json!({"ace": find_ace(&d.hole)}))
    }
}

/// Every `mini_golf.*` call: the contract's (`make` with `settings`), and the older ones
/// Mossgrid's screens use (`make` with `many`, `shot`, `outcome`, `stars`, `level`, `daily`).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if name == "make" && args.get("settings").is_none() {
        return None;
    }
    serve::<MiniGolf>(name, args)
}
