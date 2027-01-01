//! Soft Landing's endless world: a part at a time, made from the seed and the part's number. Every part has one wide pad to go to and now
//! and then a small one that gives more. A new thing comes every few parts, first alone, then mixed; the worlds change every six parts.

use super::*;
use crate::arcade::part_seed;
use crate::rng::Rng;

/// The parts of one world, and the worlds in their order.
const SPELL: i64 = 6;
const ORDER: [i64; 6] = [MOON, DESERT, ICY, GREEN, LAVA, HEAVY];
const TALL: i64 = 1_150;
/// The parts kept ahead of the ship.
const AHEAD: i64 = 2;

/// What the `n`th landing that counts puts in the tank (ticks): a full half at first, in the end barely what a part takes.
pub fn refill(n: i64) -> i64 {
    (1_700 - n * 20).max(880)
}

/// The parts around the ship: new ones ahead, and the ones behind its home let go.
pub fn grow(p: &Puzzle, g: &mut State) {
    let here = part_of(p, g, g.x / FINE).map_or(0, |part| part.n);
    while g.parts.last().is_none_or(|last| last.n < here + AHEAD) {
        let (n, x0, y) = g.parts.last().map_or((0, 0, 260), |last| (last.n + 1, last.x0 + last.wide, last.ground[last.ground.len() - 1][1]));
        g.parts.push(part(p.seed, n, x0, y));
    }
    let keep = (g.home / 100).min(here - 1);
    if g.parts[0].n < keep {
        g.parts.retain(|part| part.n >= keep);
        g.done.retain(|id| id / 100 >= keep);
        g.cans.retain(|id| id / 100 >= keep);
    }
}

/// Part `n`, its ground going on from `y` at its left edge.
fn part(seed: u64, n: i64, x0: i64, y: i64) -> Part {
    let mut rng = Rng::new(part_seed(seed, "soft_landing.part", n as u64));
    let world = ORDER[(n / SPELL) as usize % ORDER.len()];
    let hard = n.min(40);
    let chance = |rng: &mut Rng, pct: i64| rng.between(1, 100) <= pct;
    if n == 0 {
        // the first pad, and the way out to the right
        let ground = vec![[0, 420], [60, 260], [90, 100], [290, 100], [360, 130], [440, 170]];
        return Part { n, x0, wide: 440, tall: TALL, world, ground, pads: vec![pad(185, 100, 80)], ..Part::default() };
    }
    // the first few are a beginner's: near, low and wide
    let easy = (4 - n).max(0);
    let long = 620 - easy * 20 + hard * 6 + rng.between(0, 120);
    let half = (92 - hard + easy * 6).max(62);
    // a hill, then the pad's own shelf, then the way on
    let peak = [x0 + 150 + rng.between(0, 60), rng.between(200 - easy * 15, 260 + hard * 8 - easy * 20)];
    let shelf = rng.between(90, 200 + hard * 6);
    let middle = (x0 + long - 190 - rng.between(0, 40)).max(peak[0] + 170 + half);
    let wide = long.max(middle + half + 80 - x0);
    let edge = [x0 + wide, rng.between(120, 240)];
    let mut ground = vec![
        [x0, y],
        [x0 + 70, (y + peak[1]) / 2 + rng.between(-20, 20)],
        peak,
        [peak[0] + 70, peak[1] - rng.between(10, 50)],
        [middle - half - 34, shelf + rng.between(0, 30)],
        [middle - half - 14, shelf],
        [middle + half + 14, shelf],
        [middle + half + 30, shelf + rng.between(-20, 20)],
        edge,
    ];
    let mut pads = vec![pad(middle, shelf, half)];
    let mut made = Part { n, x0, wide, tall: TALL, world, ..Part::default() };
    // the thing of the world, more and more often
    let often = 45 + hard;
    let mut roofed = false;
    match world {
        DESERT | LAVA if chance(&mut rng, often) => {
            let x = peak[0] + 90;
            let top = peak[1] + 480;
            roofed = true;
            made.roof = vec![[x0, TALL], [x - 90, TALL], [x - 60, top + 30], [x, top], [x + 70, top + 20], [x + 100, TALL], [x0 + wide, TALL]];
            let foot = pilot::under(&ground, x).unwrap_or(0);
            made.drops = vec![Drop { x, top: top - 10, bottom: foot, every: 6_400 - hard * 20, phase: rng.between(0, 5_000) }];
        }
        ICY => pads[0].ice = i64::from(chance(&mut rng, often)),
        GREEN => {
            made.wind = rng.between(6, 9 + hard / 5) * if chance(&mut rng, 50) { 1 } else { -1 };
            if n > 30 && chance(&mut rng, 50) {
                made.gust = 9_000;
            }
        }
        _ => {}
    }
    if n > SPELL && pads[0].ice == 0 && chance(&mut rng, 15 + hard / 2) {
        // the shelf is a hollow with a raft or a lift over it
        let low = shelf - 60;
        for spot in &mut ground[5..7] {
            spot[1] = low;
        }
        let up = rng.between(0, 1);
        pads[0].y = shelf + 50 + 40 * up;
        pads[0].half = half.max(70);
        (pads[0].dx, pads[0].dy, pads[0].every) = if up == 1 { (0, 46, 8_000) } else { (40 + hard / 2, 0, 8_000) };
    } else if n > 2 && chance(&mut rng, 40) {
        // a small pad on the hill's top: more points for a better pilot
        let small = if n > 14 && chance(&mut rng, 50) { 40 } else { 50 };
        let top = peak[1] + 30;
        ground[2] = [peak[0] - small - 10, top];
        ground.insert(3, [peak[0] + small + 10, top]);
        ground[4][0] = ground[4][0].max(peak[0] + small + 40);
        if !roofed {
            pads.push(pad(peak[0], top, small));
        }
    }
    if n > 8 && chance(&mut rng, 30) && !roofed {
        made.cans = vec![[x0 + 90 + rng.between(0, wide / 3), peak[1] + rng.between(200, 330)]];
    }
    if n > 12 && world != GREEN && !roofed && chance(&mut rng, hard) {
        made.fans = vec![Fan { x: x0 + 70, y: (y + peak[1]) / 2, w: 110, h: 560, ax: 0, ay: 40 }];
    }
    (made.ground, made.pads) = (ground, pads);
    made
}

fn pad(x: i64, y: i64, half: i64) -> Pad {
    Pad { x, y: y + PAD_UP, half, kind: PLAIN, ..Pad::default() }
}
