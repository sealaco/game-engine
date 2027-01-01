//! A computer's play of Gem Mine, as good or as careless as its `Skill`: it goes the cheapest way to the nearest gem, looks a little ahead at what
//! comes of it, and goes another way, or shoots, when that ends badly. Used by `solve` and the tests, never in a play.

use super::{Arcade, CELL, COLS, GemMine, Puzzle, ROWS, SHOOT, SIZE, State, WAYS, inside};

pub struct Skill {
    /// How many ticks ahead it sees a danger.
    pub sight: i64,
    /// How often (%) it makes no choice where it should.
    pub dull: i64,
}

impl Skill {
    pub const GOOD: Skill = Skill { sight: 420, dull: 0 };
}

/// The cheapest way on from the square the cube comes to next: toward the nearest gem, key, gold or fruit it can reach.
fn route(g: &State) -> Option<usize> {
    let (c, r) = if g.cube.far == 0 { (g.cube.c, g.cube.r) } else { g.cube.next() };
    let (c, r) = g.other_portal(c, r).filter(|_| g.cube.far > 0).unwrap_or((c, r));
    let mut cost = [20i64; SIZE];
    for m in &g.monsters {
        let (mc, mr) = m.at.cell();
        let steps = g.steps(mc, mr, |c, r| g.open(c, r) || (m.dig > 0 && !g.solid(c, r)));
        for (i, &n) in steps.iter().enumerate() {
            if g.feast == 0 && (0..4).contains(&n) {
                cost[i] += 200 / (n as i64 + 1);
            }
        }
    }
    for s in &g.sacks {
        for below in s.r + 1..ROWS {
            if s.wobble > 0 || s.v > 0 {
                cost[(below * COLS + s.c) as usize] += 150;
            }
            if !g.open(s.c, below) {
                break;
            }
        }
    }
    for p in &g.pools {
        for (dc, dr) in [(0, 1), (1, 0), (-1, 0)] {
            if inside(p.c + dc, p.r + dr) {
                cost[((p.r + dr) * COLS + p.c + dc) as usize] += 120;
            }
        }
    }
    for w in &g.wet {
        cost[(w.r * COLS + w.c) as usize] += 2_000;
    }
    // a small board: each square's cost settled until nothing is cheaper
    let from = (r * COLS + c) as usize;
    let mut best = [(i64::MAX, usize::MAX); SIZE];
    best[from] = (0, 4);
    let mut line = std::collections::BinaryHeap::from([(std::cmp::Reverse(0), from)]);
    while let Some((std::cmp::Reverse(spent), i)) = line.pop() {
        if spent > best[i].0 {
            continue;
        }
        let (c, r) = (i as i64 % COLS, i as i64 / COLS);
        let wanted = matches!(g.cells.as_bytes()[i], b'*' | b'o' | b'K' | b'k') || (g.fruit == 1 && g.spot == [c, r]) || g.gold.iter().any(|o| (o.c, o.r) == (c, r));
        let prey = g.feast > 200 && g.monsters.iter().any(|m| m.at.cell() == (c, r));
        if i != from && (wanted || prey) {
            return Some(best[i].1);
        }
        for (way, (dc, dr)) in WAYS.iter().enumerate() {
            let (nc, nr) = (c + dc, r + dr);
            if !inside(nc, nr) || g.solid(nc, nr) {
                continue;
            }
            let sack = match g.sack_at(nc, nr) {
                None => 0,
                // it can be pushed or shot, which takes time
                Some(_) if *dr == 0 && matches!(g.cell(nc + dc, nr), b'.' | b'_') && g.sack_at(nc + dc, nr).is_none() => 15,
                Some(_) => 400,
            };
            let (lc, lr) = g.other_portal(nc, nr).unwrap_or((nc, nr));
            let to = (lr * COLS + lc) as usize;
            let next = spent + cost[to] + sack + if g.open(nc, nr) { 0 } else { 5 };
            if next < best[to].0 {
                best[to] = (next, if i == from { way } else { best[i].1 });
                line.push((std::cmp::Reverse(next), to));
            }
        }
    }
    None
}

/// Whether the cube is where a turn is chosen: past the middle of a square's way, or standing.
fn chooses(g: &State, ms: i64) -> bool {
    if g.cube.v == 0 { ms % 50 == 0 } else { (CELL * 6 / 10..CELL * 6 / 10 + g.cube.v).contains(&g.cube.far) }
}

/// A monster straight ahead, with the way to it open.
fn aims(g: &State) -> bool {
    let (dx, dy) = WAYS[g.cube.way];
    let (c, r) = g.cube.cell();
    (1..8)
        .map(|n| (c + dx * n, r + dy * n))
        .take_while(|&(c, r)| g.open(c, r) && g.sack_at(c, r).is_none())
        .any(|at| g.monsters.iter().any(|m| m.rise == 0 && m.at.cell() == at))
}

/// How many ticks the cube lives (up to `sight`) when it does `first` now and then goes its way.
fn lives(p: &Puzzle, g: &State, ms: i64, first: &[i64], sight: i64) -> i64 {
    let mut g = g.clone();
    // what the monsters choose is not known
    g.dice = (g.dice * 7 + ms) % 2_147_483_646 + 1;
    for &value in first {
        GemMine::input(p, &mut g, value, ms);
    }
    let lost = g.used;
    for t in 1..=sight {
        GemMine::tick(p, &mut g, ms);
        if g.used > lost {
            return t;
        }
        if g.won() {
            return sight;
        }
        if t > 20 && g.charge == 0 && aims(&g) {
            GemMine::input(p, &mut g, SHOOT, ms);
        }
        if t > 40 && chooses(&g, t * 5) {
            if let Some(way) = route(&g) {
                GemMine::input(p, &mut g, way as i64, ms);
            }
        }
    }
    sight
}

/// What a player of this `skill` does now, if anything.
pub fn think(p: &Puzzle, g: &State, ms: i64, skill: &Skill) -> Option<i64> {
    if g.pause > 0 {
        return None;
    }
    if g.charge == 0 && g.shot.is_none() && g.feast == 0 && ms % 100 == 0 && aims(g) {
        return Some(SHOOT);
    }
    if !chooses(g, ms) || (g.dice / 7 + ms) % 100 < skill.dull {
        return None;
    }
    let way = route(g).unwrap_or(g.cube.way) as i64;
    let best = if g.monsters.is_empty() && g.sacks.iter().all(|s| s.v == 0 && s.wobble == 0) && g.pools.is_empty() {
        way
    } else {
        let planned = lives(p, g, ms, &[way], skill.sight);
        if planned == skill.sight {
            way
        } else {
            // the plan ends badly: the way that lasts longest
            (0..4).map(|w| (lives(p, g, ms, &[w], skill.sight) + i64::from(w == way), w)).max().map_or(way, |best| best.1)
        }
    };
    (best != g.cube.way as i64 || g.cube.v == 0).then_some(best)
}
