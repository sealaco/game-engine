//! The computer's pilot: `solve`'s player, and the tests' proof that a level can be won. It looks for a way through the open squares from
//! the next pad back to the ship, flies towards the furthest point of it in sight and comes down over the pad. It never looks
//! ahead at more than a person sees: the falling rocks once they shake, a gate as it stands.

use super::*;
use std::collections::VecDeque;

/// It thinks this often (ms).
pub const EVERY_MS: i64 = 50;
/// The squares it looks for a way through (units), and how clear of everything solid the ship's middle stays.
const CELL: i64 = 28;
const CLEAR: i64 = BODY + 12;
/// How far ahead on its way it aims (squares).
const SIGHT: usize = 9;
/// How high over a pad the way to it ends (units).
const OVER: i64 = 56;

/// Where the ship should go now, in units: the pad's place, or a can's.
struct Aim {
    x: i64,
    y: i64,
    /// The pad's speed across and up, and its half width; 0 for a can, which is flown through.
    vx: i64,
    vy: i64,
    half: i64,
}

fn aims(p: &Puzzle, g: &State, ms: i64) -> Vec<Aim> {
    let all = parts(p, g);
    let pad = |id: i64, pad: &Pad| {
        let (x, y) = pad_at(pad, ms);
        let (next, above) = pad_at(pad, ms + 100);
        (id, Aim { x: x / 1_000, y: y / 1_000, vx: (next - x) * 10, vy: (above - y) * 10, half: pad.half })
    };
    let pads: Vec<(i64, i64, Aim)> = all
        .iter()
        .flat_map(|part| part.pads.iter().enumerate().map(move |(i, one)| (part.n * 100 + i as i64, one)))
        .map(|(id, one)| (one.kind, pad(id, one)))
        .map(|(kind, (id, aim))| (kind, id, aim))
        .collect();
    let far = |aim: &Aim| (aim.x - g.x / FINE).abs() + (aim.y - g.y / FINE).abs();
    let mut list: Vec<(i64, Aim)> = Vec::new();
    let low = g.fuel < p.tank * 20 / 100;
    for (kind, id, aim) in pads {
        let new = !g.done.contains(&id);
        let order = match kind {
            _ if p.level == 0 => if new && id > g.home && aim.half >= 62 { id } else { continue },
            FRIEND if !g.aboard.contains(&id) => 20_000 + far(&aim),
            GOAL if all_aboard(p, g) => 10_000,
            FUEL if (new || low) && g.on != id => far(&aim),
            BUTTON if g.open_ms < 0 => 90_000,
            _ => continue,
        };
        list.push((order, aim));
    }
    // a can on the way, unless the pad is as near
    let pad_far = list.iter().map(|(_, aim)| far(aim)).min().unwrap_or(0);
    for part in all {
        for (i, can) in part.cans.iter().enumerate() {
            if !g.cans.contains(&(part.n * 100 + i as i64)) && g.fuel < p.tank - CAN {
                let aim = Aim { x: can[0], y: can[1], vx: 0, vy: 0, half: 0 };
                let order = if p.level == 0 && (can[0] < g.x / FINE || far(&aim) > 500) || far(&aim) > pad_far { continue } else { far(&aim) };
                list.push((order, aim));
            }
        }
    }
    list.sort_by_key(|(order, _)| *order);
    list.into_iter().map(|(_, aim)| aim).collect()
}

/// The open squares around the ship and where it goes.
struct Map {
    x0: i64,
    y0: i64,
    cols: i64,
    rows: i64,
    open: Vec<bool>,
}

impl Map {
    fn cell(&self, x: i64, y: i64) -> Option<usize> {
        let (c, r) = ((x - self.x0).div_euclid(CELL), (y - self.y0).div_euclid(CELL));
        (c >= 0 && r >= 0 && c < self.cols && r < self.rows).then(|| (r * self.cols + c) as usize)
    }
    fn middle(&self, i: usize) -> (i64, i64) {
        let i = i as i64;
        (self.x0 + (i % self.cols) * CELL + CELL / 2, self.y0 + (i / self.cols) * CELL + CELL / 2)
    }
}

/// Whether the ship's middle may be at (`x`, `y`) with `clear` units round it.
fn free(p: &Puzzle, g: &State, ms: i64, x: i64, y: i64, clear: i64) -> bool {
    let at = (x * 1_000, y * 1_000);
    for part in parts(p, g) {
        if x < part.x0 - 80 || x > part.x0 + part.wide + 80 {
            continue;
        }
        if part.has(x) && (under(&part.ground, x).is_some_and(|top| y < top) || under(&part.roof, x).is_some_and(|low| y > low)) {
            return false;
        }
        if part.rocks.iter().any(|rock| inside(rock, x, y)) {
            return false;
        }
        // not low over a pad: that would be a landing
        let low = part.pads.iter().map(|pad| (pad_at(pad, ms), pad.half)).any(|((px, py), half)| (x - px / 1_000).abs() < half + 30 && (-20..FOOT + 24).contains(&(y - py / 1_000)));
        if low {
            return false;
        }
        let mut hit = false;
        // what moves far away will have moved by then
        let near = (x - g.x / FINE).abs();
        let mut look = |ms: i64, timed: bool| {
            part.solids(g, ms, timed, |a, b| {
                let beside = a[0].max(b[0]) < x - clear || a[0].min(b[0]) > x + clear;
                hit = hit || (!beside && from_line(a, b, at).2 < clear * 1_000);
            });
        };
        look(ms, near < 200);
        if near < 200 && part.gates.iter().any(|gate| gate.every > 0) {
            // it must still be open when the ship gets there
            look(ms + 1_800, true);
        }
        if hit {
            return false;
        }
        // a rock's lane, from its first shake until it is down; the ship already in it goes on
        for d in part.drops.iter().filter(|_| near < 130) {
            let t = drop_time(d, ms);
            let falls = isqrt(2 * (d.top - d.bottom) * 1_000_000 / ROCK_PULL) + SHAKE_MS;
            let lane = BODY + ROCK + 12;
            let soon = t < falls || d.every - t < 900;
            if soon && (x - d.x).abs() < lane && (g.x / FINE - d.x).abs() >= lane && (d.bottom - 30..d.top + 60).contains(&y) {
                return false;
            }
        }
    }
    true
}

/// A line's height at `x`: the ground's or the roof's.
pub fn under(line: &[[i64; 2]], x: i64) -> Option<i64> {
    line.windows(2).find(|w| w[0][0] <= x && x <= w[1][0]).map(|w| {
        let [a, b] = [w[0], w[1]];
        if a[0] == b[0] { a[1].max(b[1]) } else { a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]) }
    })
}

/// Whether the closed outline holds the point.
pub fn inside(rock: &[[i64; 2]], x: i64, y: i64) -> bool {
    let mut odd = false;
    for (i, a) in rock.iter().enumerate() {
        let b = rock[(i + 1) % rock.len()];
        // the side of the edge the point is on, and the way the edge goes
        let side = (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]);
        if (a[1] > y) != (b[1] > y) && (side > 0) == (b[1] > a[1]) {
            odd = !odd;
        }
    }
    odd
}

/// The way from the ship to the aim as points, the ship's first; None when there is none.
fn way(p: &Puzzle, g: &State, ms: i64, aim: &Aim) -> Option<Vec<(i64, i64)>> {
    let (x, y) = (g.x / FINE, g.y / FINE);
    let all = parts(p, g);
    let (left, right) = (all[0].x0, all.last().map_or(0, |l| l.x0 + l.wide));
    let (lo, hi) = ((x.min(aim.x) - 420).max(left), (x.max(aim.x) + 420).min(right));
    let tall = all.iter().map(|part| part.tall).max().unwrap_or(0);
    let deep = all.iter().flat_map(|part| part.ground.iter().map(|q| q[1])).min().unwrap_or(0);
    let mut map = Map { x0: lo, y0: deep, cols: (hi - lo) / CELL, rows: (tall - deep) / CELL, open: vec![] };
    map.open = vec![false; (map.cols * map.rows) as usize];
    // over the pad's own ground the way comes down straight: its end is above it
    let goal = map.cell(aim.x, if aim.half > 0 { aim.y + FOOT + OVER } else { aim.y })?;
    let mut from = vec![usize::MAX; map.open.len()];
    let mut queue = VecDeque::from([goal]);
    from[goal] = goal;
    let here = map.cell(x, y)?;
    let mut nearest = (i64::MAX, goal);
    while let Some(at) = queue.pop_front() {
        let (cx, cy) = map.middle(at);
        let far = (cx - x).pow(2) + (cy - y).pow(2);
        if far < nearest.0 {
            nearest = (far, at);
        }
        if at == here {
            break;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (cx + dx * CELL, cy + dy * CELL);
            let Some(next) = map.cell(nx, ny) else { continue };
            if from[next] != usize::MAX || !free(p, g, ms, nx, ny, CLEAR) {
                continue;
            }
            from[next] = at;
            queue.push_back(next);
        }
    }
    // the ship may be nearer to something than the way keeps: the nearest open square will do
    if nearest.0 > (3 * CELL).pow(2) {
        return None;
    }
    let mut list = vec![(x, y)];
    let mut at = nearest.1;
    while at != goal {
        list.push(map.middle(at));
        at = from[at];
    }
    list.push(if aim.half > 0 { (aim.x, aim.y + FOOT + OVER) } else { (aim.x, aim.y) });
    Some(list)
}

/// Whether the straight line between two points is open.
fn sees(p: &Puzzle, g: &State, ms: i64, a: (i64, i64), b: (i64, i64)) -> bool {
    let steps = (isqrt((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) / 14).max(1);
    (1..=steps).all(|i| free(p, g, ms, a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps, CLEAR - 5))
}

/// The lean that points the engine along (`ax`, `ay`), at most `most` either way.
fn lean(ax: i64, ay: i64, most: i64) -> i64 {
    let mut a = 0;
    while a < most && ax.abs() * cosine(a) > ay.max(0) * sine(a) {
        a += 1_500;
    }
    a * ax.signum()
}

/// The keys a good pilot holds now.
pub fn keys(p: &Puzzle, g: &State, ms: i64) -> i64 {
    if g.wait > 0 || (g.on >= 0 && g.rest < REST) || g.cut {
        return 0;
    }
    let (x, y) = (g.x / FINE, g.y / FINE);
    let Some(part) = part_of(p, g, x) else { return 0 };
    let Some((aim, path)) = aims(p, g, ms).into_iter().find_map(|aim| way(p, g, ms, &aim).map(|path| (aim, path))) else {
        // no way now (a rock falls, a gate is shut): stay where it is
        return if g.on >= 0 { 0 } else { steer(g, ms, part, 0, 0, 20_000) };
    };
    if g.asleep || g.on >= 0 {
        return ENGINE;
    }
    let (dx, up) = (aim.x - x, y - FOOT - aim.y);
    let [pull, _, push] = WORLDS[part.world as usize];
    let rise = push - pull;
    if aim.half > 0 && dx.abs() < aim.half * 7 / 10 && up < 150 && up > -8 {
        // over the pad: come down, slower and slower, with its speed
        let quick = (g.vx - aim.vx).abs() > 32_000 || g.turn.abs() > 14_000;
        let down = if quick && up < 70 { 12_000 } else { -(20 + up * 45 / 100).min(70) * 1_000 };
        return steer(g, ms, part, aim.vx + (dx * 750).clamp(-45_000, 45_000), aim.vy + down, if up < 40 && !quick { 7_500 } else { 18_000 });
    }
    if let Some(home) = pad_of(p, g, g.home) {
        // straight up off the pad first, whichever way it goes on
        let (hx, hy) = pad_at(home, ms);
        if (hx / 1_000 - x).abs() < home.half + 30 && (0..48).contains(&(y - FOOT - hy / 1_000)) {
            return steer(g, ms, part, 0, 55_000, 10_000);
        }
    }
    // the furthest point of the way in sight, and how much way is left in all
    let last = path.len() - 1;
    let to = (1..=SIGHT.min(last)).rev().find(|i| sees(p, g, ms, path[0], path[*i])).unwrap_or(1);
    let (tx, ty) = (path[to].0 - x, path[to].1 - y);
    let far = isqrt(tx * tx + ty * ty).max(1);
    let left = (if to == last { far } else { far + (last - to) as i64 * CELL / 2 }).max(1);
    // no quicker than it can stop in
    let fast = isqrt(2 * (rise * 14 / 100) * left).min(50 + push / 3);
    steer(g, ms, part, aim.vx * i64::from(to == last) + tx * fast * 1_000 / far, ty * fast * 1_000 / far, 34_000)
}

/// The keys that bring the ship to this speed (thousandths a second), leaning at most `most`.
fn steer(g: &State, ms: i64, part: &Part, vx: i64, vy: i64, most: i64) -> i64 {
    let [pull, air, _] = WORLDS[part.world as usize];
    let (mut fx, mut fy) = (wind_at(part, ms) / 1_000 - g.vx * air / 1_000_000, -pull - g.vy * air / 1_000_000);
    for fan in &part.fans {
        if (g.x / FINE - fan.x).abs() <= fan.w / 2 && (fan.y..=fan.y + fan.h).contains(&(g.y / FINE)) {
            fx += fan.ax;
            fy += fan.ay;
        }
    }
    let push = push(part, g);
    let (ax, ay) = ((vx - g.vx) * 17 / 10_000 - fx, (vy - g.vy) * 26 / 10_000 - fy);
    let want = lean(ax, ay.max(push / 4), most);
    let mut keys = 0;
    let off = want - g.turn - g.spin * 16 / 100;
    if off < -3_000 {
        keys |= LEFT;
    } else if off > 3_000 {
        keys |= RIGHT;
    }
    if (ax * sine(g.turn) + ay * cosine(g.turn)) / 10_000 > pull.min(push / 2) {
        keys |= ENGINE;
    }
    keys
}
