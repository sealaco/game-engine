//! City Cables: a city seen from above at night. Power stations and dark houses; lay cable from cell to cell and light every
//! house for no more than the budget. A cable costs what the ground under it costs (street, park, river; other buildings
//! are in the way); stations and houses cost nothing. A station may carry only so many houses (its capacity). The budget is
//! the proven cheapest way (`best`, found exactly by `cheapest`) or a little over it on the first levels.

use crate::rng::Rng;
use serde::Serialize;
use std::collections::BinaryHeap;

pub const STREET: u8 = 0;
pub const PARK: u8 = 1;
pub const RIVER: u8 = 2;
/// Another building: in the way.
pub const BLOCK: u8 = 3;
pub const HOUSE: u8 = 4;
pub const STATION: u8 = 5;
/// What a cable costs on each kind of ground.
const COST: [u32; 6] = [1, 3, 6, 0, 0, 0];

pub struct Puzzle {
    pub w: usize,
    pub h: usize,
    /// The kind of ground of each cell, row by row.
    pub cells: Vec<u8>,
    /// What each station (in cell order) can light: 0 for any number.
    pub caps: Vec<u32>,
    /// The most to spend, and the least that can be.
    pub budget: u32,
    pub best: u32,
    /// Cables (pairs of neighbouring cells) lighting every house for `best`.
    pub solution: Vec<[usize; 2]>,
}

fn cells_of(cells: &[u8], kind: u8) -> Vec<usize> {
    (0..cells.len()).filter(|&c| cells[c] == kind).collect()
}

fn neighbours(w: usize, h: usize, c: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (c % w, c / w);
    [(x > 0).then(|| c - 1), (x + 1 < w).then(|| c + 1), (y > 0).then(|| c - w), (y + 1 < h).then(|| c + w)].into_iter().flatten()
}

/// Where a cell of a tree came from: its start, a step from a neighbour, or two trees meeting there (the first one's terminals).
#[derive(Clone, Copy)]
enum How {
    Leaf,
    Step(usize),
    Meet(usize),
}

/// The cheapest cables lighting every house, with the stations' capacities (Dreyfus-Wagner over the houses and stations,
/// then the best split of them into networks that each have a station and no more houses than it carries): its cost and
/// its cables. None when a house can't be reached.
pub fn cheapest(w: usize, h: usize, cells: &[u8], caps: &[u32]) -> Option<(u32, Vec<[usize; 2]>)> {
    let (stations, houses) = (cells_of(cells, STATION), cells_of(cells, HOUSE));
    let terminals: Vec<usize> = stations.iter().chain(&houses).copied().collect();
    let (t, ns, n) = (terminals.len(), stations.len(), w * h);
    const NONE: u32 = u32::MAX / 4;
    let mut cost = vec![vec![NONE; n]; 1 << t];
    let mut how = vec![vec![How::Leaf; n]; 1 << t];
    for set in 1usize..1 << t {
        if set.is_power_of_two() {
            cost[set][terminals[set.trailing_zeros() as usize]] = 0;
        } else {
            let mut part = (set - 1) & set;
            while part > 0 {
                if part < (set ^ part) {
                    for v in 0..n {
                        let sum = (cost[part][v] + cost[set ^ part][v]).saturating_sub(COST[cells[v] as usize]);
                        if cells[v] != BLOCK && cost[part][v] < NONE && cost[set ^ part][v] < NONE && sum < cost[set][v] {
                            cost[set][v] = sum;
                            how[set][v] = How::Meet(part);
                        }
                    }
                }
                part = (part - 1) & set;
            }
        }
        // spread each tree over the ground: a cell costs its own ground when the cable comes into it
        let mut heap: BinaryHeap<(std::cmp::Reverse<u32>, usize)> = (0..n).filter(|&v| cost[set][v] < NONE).map(|v| (std::cmp::Reverse(cost[set][v]), v)).collect();
        while let Some((std::cmp::Reverse(d), v)) = heap.pop() {
            if d > cost[set][v] {
                continue;
            }
            for u in neighbours(w, h, v).filter(|&u| cells[u] != BLOCK) {
                if d + COST[cells[u] as usize] < cost[set][u] {
                    cost[set][u] = d + COST[cells[u] as usize];
                    how[set][u] = How::Step(v);
                    heap.push((std::cmp::Reverse(cost[set][u]), u));
                }
            }
        }
    }
    // networks: a set of terminals with at least one station and few enough houses
    let valid = |set: usize| {
        let on = (0..ns).filter(|&s| set >> s & 1 == 1).collect::<Vec<_>>();
        let carried = on.iter().map(|&s| caps[s]).try_fold(0u32, |a, c| (c != 0).then_some(a + c));
        !on.is_empty() && carried.is_none_or(|c| (set >> ns).count_ones() <= c)
    };
    let best_tree = |set: usize| (0..n).min_by_key(|&v| cost[set][v]).map(|v| (cost[set][v], v));
    let mut total = vec![(NONE, 0usize); 1 << t];
    total[0] = (0, 0);
    for set in 1usize..1 << t {
        let low = set & set.wrapping_neg();
        let mut part = set;
        while part > 0 {
            if part & low != 0 && valid(part) {
                let rest = total[set ^ part].0;
                let tree = best_tree(part).unwrap().0;
                if rest + tree < total[set].0 {
                    total[set] = (rest + tree, part);
                }
            }
            part = (part - 1) & set;
        }
    }
    let full = (1 << t) - 1;
    if total[full].0 >= NONE {
        return None;
    }
    // the cables of each network
    let mut cables = vec![];
    let mut rest = full;
    while rest > 0 {
        let part = total[rest].1;
        let mut work = vec![(part, best_tree(part).unwrap().1)];
        while let Some((set, v)) = work.pop() {
            match how[set][v] {
                How::Leaf => {}
                How::Step(u) => {
                    cables.push([u.min(v), u.max(v)]);
                    work.push((set, u));
                }
                How::Meet(a) => work.extend([(a, v), (set ^ a, v)]),
            }
        }
        rest ^= part;
    }
    cables.sort();
    cables.dedup();
    Some((total[full].0, cables))
}

#[derive(Serialize)]
pub struct Check {
    /// Spent so far: the ground under every cell a cable touches.
    pub cost: u32,
    /// Whether each cell is cabled to a station (the cable there is live).
    pub powered: Vec<bool>,
    /// Whether each house (in cell order) is lit.
    pub lit: Vec<bool>,
    /// Whether each station (in cell order) carries more houses than it can.
    pub over: Vec<bool>,
    pub solved: bool,
}

/// What the cables `laid` (pairs of neighbouring cells) do. Bad pairs are ignored.
pub fn check(p: &Puzzle, laid: &[[usize; 2]]) -> Check {
    let n = p.w * p.h;
    let mut group: Vec<usize> = (0..n).collect();
    let mut cabled = vec![false; n];
    fn root(group: &mut [usize], mut c: usize) -> usize {
        while group[c] != c {
            group[c] = group[group[c]];
            c = group[c];
        }
        c
    }
    for &[a, b] in laid {
        if a < n && b < n && p.cells[a] != BLOCK && p.cells[b] != BLOCK && neighbours(p.w, p.h, a).any(|x| x == b) {
            cabled[a] = true;
            cabled[b] = true;
            let (ra, rb) = (root(&mut group, a), root(&mut group, b));
            group[ra] = rb;
        }
    }
    let cost = (0..n).filter(|&c| cabled[c]).map(|c| COST[p.cells[c] as usize]).sum();
    let (stations, houses) = (cells_of(&p.cells, STATION), cells_of(&p.cells, HOUSE));
    // each network's stations: how many houses they carry, and its houses
    let mut room = vec![(0u32, false); n];
    for (i, &s) in stations.iter().enumerate() {
        let r = root(&mut group, s);
        room[r] = (if p.caps[i] == 0 || room[r].0 == u32::MAX { u32::MAX } else { room[r].0 + p.caps[i] }, true);
    }
    let mut load = vec![0u32; n];
    for &c in &houses {
        load[root(&mut group, c)] += 1;
    }
    let fits = |group: &mut [usize], c: usize| {
        let r = root(group, c);
        room[r].1 && load[r] <= room[r].0
    };
    let lit: Vec<bool> = houses.iter().map(|&c| fits(&mut group, c)).collect();
    let over: Vec<bool> = stations.iter().map(|&c| load[root(&mut group, c)] > room[root(&mut group, c)].0).collect();
    let powered = (0..n).map(|c| room[root(&mut group, c)].1).collect();
    Check { solved: cost <= p.budget && lit.iter().all(|&l| l), cost, powered, lit, over }
}

/// What a player who never plans ahead spends: the nearest unlit house is reached from what is already cabled, over and over,
/// with no limit on the stations.
pub fn nearest_first(p: &Puzzle) -> u32 {
    let n = p.w * p.h;
    let mut on: Vec<bool> = (0..n).map(|c| p.cells[c] == STATION).collect();
    let mut todo = cells_of(&p.cells, HOUSE);
    let mut spent = 0;
    while !todo.is_empty() {
        let mut dist = vec![u32::MAX; n];
        let mut from = vec![usize::MAX; n];
        let mut heap: BinaryHeap<(std::cmp::Reverse<u32>, usize)> = (0..n).filter(|&c| on[c]).map(|c| (std::cmp::Reverse(0), c)).collect();
        (0..n).filter(|&c| on[c]).for_each(|c| dist[c] = 0);
        while let Some((std::cmp::Reverse(d), v)) = heap.pop() {
            if d > dist[v] {
                continue;
            }
            for u in neighbours(p.w, p.h, v).filter(|&u| p.cells[u] != BLOCK) {
                let next = d + COST[p.cells[u] as usize];
                if next < dist[u] {
                    (dist[u], from[u]) = (next, v);
                    heap.push((std::cmp::Reverse(next), u));
                }
            }
        }
        let Some(&near) = todo.iter().min_by_key(|&&c| dist[c]) else { break };
        let mut c = near;
        while !on[c] {
            spent += COST[p.cells[c] as usize];
            on[c] = true;
            c = from[c];
        }
        todo.retain(|&h| h != near);
    }
    spent
}

/// A city of `w` × `h`: streets in a lattice with gaps, parks, a river across, buildings between.
fn city(rng: &mut Rng, w: usize, h: usize, houses: usize, stations: usize) -> Option<Vec<u8>> {
    let mut cells = vec![BLOCK; w * h];
    let (gap_x, gap_y) = (rng.below(2), rng.below(2));
    for c in 0..w * h {
        let (x, y) = (c % w, c / w);
        if (x + gap_x) % 2 == 0 || (y + gap_y) % 2 == 0 {
            cells[c] = if rng.below(6) == 0 { PARK } else { STREET };
        } else if rng.below(4) == 0 {
            cells[c] = PARK;
        }
    }
    // a river from top to bottom, wandering
    let mut x = w / 2 + rng.below(3) - 1;
    for y in 0..h {
        cells[y * w + x.min(w - 1)] = RIVER;
        x = (x + rng.below(3)).saturating_sub(1).clamp(1, w - 2);
    }
    // houses stand where a building was and touch open ground; stations are on streets or parks
    let mut spots: Vec<usize> = (0..w * h).filter(|&c| cells[c] == BLOCK && neighbours(w, h, c).any(|u| matches!(cells[u], STREET | PARK))).collect();
    rng.shuffle(&mut spots);
    if spots.len() < houses + 3 {
        return None;
    }
    spots[..houses].iter().for_each(|&c| cells[c] = HOUSE);
    let mut open: Vec<usize> = (0..w * h).filter(|&c| matches!(cells[c], STREET | PARK)).collect();
    rng.shuffle(&mut open);
    if open.len() < stations {
        return None;
    }
    open[..stations].iter().for_each(|&c| cells[c] = STATION);
    Some(cells)
}

/// A level's size, houses, stations, whether stations are limited, and how many percent over the least the budget is.
fn level_row(level: u32) -> (usize, usize, usize, bool, u32) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    (5 + i * 4 / 49, 2 + i * 5 / 49, 1 + (i >= 8) as usize + (i >= 32) as usize, i >= 24, 40usize.saturating_sub(i) as u32)
}

fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let (side, houses, stations, limited, over) = level_row(level);
    let (w, h) = (side, side + (side > 5) as usize);
    let tries = if level < 10 { 1 } else { 5 };
    let mut chosen: Option<(u32, Puzzle)> = None;
    let mut done = 0;
    while done < tries {
        let Some(cells) = city(rng, w, h, houses, stations) else { continue };
        // stations carry a few houses over: just enough in all, a little more at first
        let mut caps = vec![0; stations];
        if limited {
            let mut left = houses as u32 + rng.below(2) as u32;
            for (i, cap) in caps.iter_mut().enumerate() {
                let share = if i + 1 == stations { left } else { rng.between(1, left.saturating_sub((stations - i - 1) as u32).max(1) as i64) as u32 };
                *cap = share.max(1);
                left = left.saturating_sub(share);
            }
        }
        let Some((best, solution)) = cheapest(w, h, &cells, &caps) else { continue };
        done += 1;
        let p = Puzzle { w, h, cells, caps, budget: best + (best * over).div_ceil(100), best, solution };
        // worth most when the nearest-first way goes wrong: dearer than the least, or too cheap to be allowed by the capacities
        let gap = nearest_first(&p).abs_diff(best);
        if chosen.as_ref().is_none_or(|c| gap > c.0) {
            chosen = Some((gap, p));
        }
    }
    (chosen.unwrap().1, 20 + 15 * houses as u32)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("city_cables", level), level)
}

/// The daily city (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("city_cables.daily", day), like)
}
