//! Animal Rooms: animals to house in a building of rooms that share walls. Every room has places for so many animals, and
//! all places are filled. Some animals can't share a room, some can't be next door, some need a window, a garden or water in
//! their room, and a few are in their places already. There is one way to fill the rooms (up to swapping animals of one
//! kind), and the clues alone lead to it with no guessing (`deduce`).

use crate::rng::Rng;
use serde::Serialize;

/// The kinds of animal (their pictures are the app's): cat, horse, elephant, lion, bull, whale.
pub const KINDS: usize = 6;
/// What a room may have: a window, a garden, water (a bit each).
pub const FEATURES: usize = 3;
/// How many of each kind a room holds.
type Mix = [u8; KINDS];

pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    /// The room of each square of the floor plan, row by row.
    pub room: Vec<usize>,
    /// Places in each room.
    pub caps: Vec<usize>,
    /// Each room's features, a bit each.
    pub feats: Vec<u8>,
    /// How many animals of each kind there are.
    pub counts: Vec<usize>,
    /// The feature each kind needs in its room, or -1.
    pub need: Vec<i32>,
    /// Kinds that can't share a room (a kind with itself: no two together).
    pub apart: Vec<[usize; 2]>,
    /// Kinds that can't be in rooms next door to each other.
    pub far: Vec<[usize; 2]>,
    /// Animals in their places from the start: [room, kind].
    pub fixed: Vec<[usize; 2]>,
    /// Rooms that share a wall.
    pub next: Vec<[usize; 2]>,
    /// How many of each kind end up in each room.
    pub solution: Vec<Vec<usize>>,
}

/// Every way to fill `cap` places with the kinds in `kinds`.
fn mixes(cap: usize, kinds: &[usize]) -> Vec<Mix> {
    let mut all = vec![];
    fn walk(left: usize, kinds: &[usize], now: &mut Mix, all: &mut Vec<Mix>) {
        match kinds.split_first() {
            None if left == 0 => all.push(*now),
            None => {}
            Some((&k, rest)) => {
                for n in 0..=left {
                    now[k] = n as u8;
                    walk(left - n, rest, now, all);
                }
                now[k] = 0;
            }
        }
    }
    walk(cap, kinds, &mut [0; KINDS], &mut all);
    all
}

/// What the clues say, with the rules as the app draws them.
struct Rules<'a> {
    p: &'a Puzzle,
    kinds: Vec<usize>,
}

impl Rules<'_> {
    /// Whether a room may hold this mix by itself.
    fn fits(&self, r: usize, m: &Mix) -> bool {
        let p = self.p;
        (0..KINDS).all(|k| m[k] == 0 || (p.need[k] < 0 || p.feats[r] >> p.need[k] & 1 == 1) && m[k] as usize <= p.counts[k])
            && p.apart.iter().all(|&[a, b]| if a == b { m[a] < 2 } else { m[a] == 0 || m[b] == 0 })
            && (0..KINDS).all(|k| m[k] as usize >= p.fixed.iter().filter(|&&f| f == [r, k]).count())
    }

    /// Whether rooms next door may hold these mixes.
    fn friendly(&self, m: &Mix, n: &Mix) -> bool {
        self.p.far.iter().all(|&[a, b]| !(m[a] > 0 && n[b] > 0 || m[b] > 0 && n[a] > 0))
    }

    fn options(&self) -> Vec<Vec<Mix>> {
        (0..self.p.caps.len()).map(|r| mixes(self.p.caps[r], &self.kinds).into_iter().filter(|m| self.fits(r, m)).collect()).collect()
    }
}

fn rules(p: &Puzzle) -> Rules<'_> {
    Rules { p, kinds: (0..KINDS).filter(|&k| p.counts[k] > 0).collect() }
}

/// Up to `most` ways to fill the rooms (as a mix for each), by search; `most` of them means at least that many.
pub fn solve(p: &Puzzle, most: usize) -> Vec<Vec<Mix>> {
    let rules = rules(p);
    let options = rules.options();
    let mut found = vec![];
    let mut now: Vec<Mix> = vec![];
    fn go(r: usize, rules: &Rules, options: &[Vec<Mix>], left: &mut [usize], now: &mut Vec<Mix>, found: &mut Vec<Vec<Mix>>, most: usize) {
        if found.len() >= most {
            return;
        }
        if r == options.len() {
            found.push(now.clone());
            return;
        }
        for m in &options[r] {
            if (0..KINDS).any(|k| m[k] as usize > left[k]) || rules.p.next.iter().any(|&[a, b]| (a == r && b < r && !rules.friendly(m, &now[b])) || (b == r && a < r && !rules.friendly(m, &now[a]))) {
                continue;
            }
            (0..KINDS).for_each(|k| left[k] -= m[k] as usize);
            now.push(*m);
            go(r + 1, rules, options, left, now, found, most);
            now.pop();
            (0..KINDS).for_each(|k| left[k] += m[k] as usize);
        }
    }
    go(0, &rules, &options, &mut p.counts.clone(), &mut now, &mut found, most);
    found
}

/// One round of what a room's options allow: a mix goes when it can't live beside any mix of a neighbour, or when the
/// animals would not be enough (or too many) for the other rooms. False when a room is left with none.
fn narrow(p: &Puzzle, rules: &Rules, options: &mut [Vec<Mix>]) -> bool {
    loop {
        let before: usize = options.iter().map(Vec::len).sum();
        for r in 0..options.len() {
            let (low, high): (Vec<usize>, Vec<usize>) = (0..KINDS)
                .map(|k| {
                    let others = (0..options.len()).filter(|&q| q != r);
                    (others.clone().map(|q| options[q].iter().map(|m| m[k] as usize).min().unwrap_or(0)).sum::<usize>(), others.map(|q| options[q].iter().map(|m| m[k] as usize).max().unwrap_or(0)).sum::<usize>())
                })
                .unzip();
            let keep: Vec<bool> = options[r]
                .iter()
                .map(|m| {
                    (0..KINDS).all(|k| m[k] as usize + low[k] <= p.counts[k] && m[k] as usize + high[k] >= p.counts[k])
                        && p.next.iter().filter_map(|&[a, b]| (a == r).then_some(b).or((b == r).then_some(a))).all(|q| options[q].iter().any(|n| rules.friendly(m, n)))
                })
                .collect();
            let mut keep = keep.into_iter();
            options[r].retain(|_| keep.next().unwrap());
            if options[r].is_empty() {
                return false;
            }
        }
        if options.iter().map(Vec::len).sum::<usize>() == before {
            return true;
        }
    }
}

/// Whether the clues lead to the answer by reasoning alone, never by trying a way and seeing: a mix goes when it can't fit
/// (`narrow`), or when assuming it leads to a room with no mix left.
pub fn deduce(p: &Puzzle) -> bool {
    let rules = rules(p);
    let mut options = rules.options();
    loop {
        if !narrow(p, &rules, &mut options) {
            return false;
        }
        let mut gone = false;
        for r in 0..options.len() {
            for m in options[r].clone() {
                if options[r].len() > 1 {
                    let mut tried = options.clone();
                    tried[r] = vec![m];
                    if !narrow(p, &rules, &mut tried) {
                        options[r].retain(|x| *x != m);
                        gone = true;
                    }
                }
            }
        }
        if !gone {
            return options.iter().all(|o| o.len() == 1);
        }
    }
}

/// A floor plan of `cols` × `rows` squares cut into `rooms` rectangles: each square's room.
fn plan(rng: &mut Rng, cols: usize, rows: usize, rooms: usize) -> Vec<usize> {
    // rectangles as (x, y, w, h)
    let mut rects = vec![(0, 0, cols, rows)];
    while rects.len() < rooms {
        let at = (0..rects.len()).filter(|&i| rects[i].2 * rects[i].3 > 1).max_by_key(|&i| rects[i].2 * rects[i].3 * 4 + rng.below(5)).unwrap();
        let (x, y, w, h) = rects.swap_remove(at);
        // across the longer side, at a random line
        let across = if w == 1 { false } else if h == 1 { true } else { w > h || (w == h && rng.below(2) == 0) };
        if across {
            let cut = rng.between(1, w as i64 - 1) as usize;
            rects.extend([(x, y, cut, h), (x + cut, y, w - cut, h)]);
        } else {
            let cut = rng.between(1, h as i64 - 1) as usize;
            rects.extend([(x, y, w, cut), (x, y + cut, w, h - cut)]);
        }
    }
    let mut room = vec![0; cols * rows];
    for (i, &(x, y, w, h)) in rects.iter().enumerate() {
        for (a, b) in (0..w).flat_map(|a| (0..h).map(move |b| (a, b))) {
            room[(y + b) * cols + x + a] = i;
        }
    }
    room
}

fn walls(room: &[usize], cols: usize) -> Vec<[usize; 2]> {
    let mut next: Vec<[usize; 2]> = (0..room.len())
        .flat_map(|c| [(c % cols + 1 < cols).then(|| c + 1), (c + cols < room.len()).then(|| c + cols)].into_iter().flatten().map(move |d| (c, d)))
        .filter(|&(c, d)| room[c] != room[d])
        .map(|(c, d)| [room[c].min(room[d]), room[c].max(room[d])])
        .collect();
    next.sort();
    next.dedup();
    next
}

/// A level's floor plan, rooms, kinds of animal, and whether clues beyond the first sort are used.
fn level_row(level: u32) -> (usize, usize, usize, usize, usize) {
    let i = level.clamp(1, crate::LEVELS) as usize - 1;
    let rooms = 3 + i * 5 / 49;
    (3, (rooms * 3).div_ceil(5).min(4), rooms, 3 + i * 3 / 49, i)
}

/// One try at a level: None when the animals don't fit the features.
fn attempt(rng: &mut Rng, level: u32) -> Option<Puzzle> {
    let (cols, rows, rooms, kinds, i) = level_row(level);
    let room = plan(rng, cols, rows, rooms);
    let area: Vec<usize> = (0..rooms).map(|r| room.iter().filter(|&&x| x == r).count()).collect();
    let caps: Vec<usize> = area.iter().map(|&a| (a + rng.below(2)).min(5)).collect();
    let total: usize = caps.iter().sum();
    // the kinds, and how many of each
    let mut all: Vec<usize> = (0..KINDS).collect();
    rng.shuffle(&mut all);
    let chosen = &all[..kinds];
    let mut counts = vec![0; KINDS];
    chosen.iter().for_each(|&k| counts[k] = 1);
    (kinds..total).for_each(|_| counts[*rng.pick(chosen)] += 1);
    // what a kind needs: most of the animals' natural homes, from the second level on
    // a cat likes a window, a horse and a bull a garden, an elephant and a whale water, a lion anything
    let natural = [0, 1, 2, -1, 1, 2];
    let need: Vec<i32> = (0..KINDS).map(|k| if i >= 2 && natural[k] >= 0 && rng.below(3) > 0 { natural[k] } else { -1 }).collect();
    let mut feats: Vec<u8> = (0..rooms).map(|_| (0..FEATURES).filter(|_| rng.below(3) == 0).fold(0, |a, f| a | 1 << f)).collect();
    for f in 0..FEATURES {
        if (0..KINDS).any(|k| need[k] == f as i32 && counts[k] > 0) && feats.iter().all(|&m| m >> f & 1 == 0) {
            feats[rng.below(rooms)] |= 1 << f;
        }
    }
    // one way to house them all
    let mut solution = vec![vec![0usize; KINDS]; rooms];
    let mut free = caps.clone();
    let mut order: Vec<usize> = chosen.to_vec();
    order.sort_by_key(|&k| need[k] < 0);
    for &k in &order {
        for _ in 0..counts[k] {
            let homes: Vec<usize> = (0..rooms).filter(|&r| free[r] > 0 && (need[k] < 0 || feats[r] >> need[k] & 1 == 1)).collect();
            if homes.is_empty() {
                return None;
            }
            let r = *rng.pick(&homes);
            solution[r][k] += 1;
            free[r] -= 1;
        }
    }
    let next = walls(&room, cols);
    // every clue the answer allows
    let has = |r: usize, k: usize| solution[r][k] > 0;
    let mut apart = vec![];
    let mut far = vec![];
    for a in 0..KINDS {
        for b in a..KINDS {
            if counts[a] == 0 || counts[b] == 0 {
                continue;
            }
            if (0..rooms).all(|r| if a == b { solution[r][a] < 2 } else { !(has(r, a) && has(r, b)) }) {
                apart.push([a, b]);
            }
            if i >= 8 && next.iter().all(|&[x, y]| !(has(x, a) && has(y, b) || has(x, b) && has(y, a))) {
                far.push([a, b]);
            }
        }
    }
    let mut places: Vec<[usize; 2]> = vec![];
    for r in 0..rooms {
        for k in 0..KINDS {
            places.extend(std::iter::repeat_n([r, k], solution[r][k]));
        }
    }
    rng.shuffle(&mut places);
    let mut p = Puzzle { cols, rows, room, caps, feats, counts, need, apart, far, fixed: vec![], next, solution };
    // animals in place until the clues lead to the answer
    while !deduce(&p) {
        p.fixed.push(places.pop()?);
    }
    // then each clue in turn, in no order: out if the rest still lead to the answer
    let mut clues: Vec<Clue> = p.fixed.iter().map(|&f| Clue::Fixed(f)).chain(p.apart.iter().map(|&a| Clue::Apart(a))).chain(p.far.iter().map(|&a| Clue::Far(a))).chain((0..KINDS).filter(|&k| p.need[k] >= 0).map(Clue::Need)).collect();
    rng.shuffle(&mut clues);
    // animals in place are the clues that give most away: they go first
    clues.sort_by_key(|c| !matches!(c, Clue::Fixed(_)));
    for clue in clues {
        let was = match clue {
            Clue::Fixed(f) => {
                p.fixed.remove(p.fixed.iter().position(|&x| x == f).unwrap());
                -1
            }
            Clue::Apart(a) => {
                p.apart.retain(|&x| x != a);
                -1
            }
            Clue::Far(a) => {
                p.far.retain(|&x| x != a);
                -1
            }
            Clue::Need(k) => std::mem::replace(&mut p.need[k], -1),
        };
        if !deduce(&p) {
            match clue {
                Clue::Fixed(f) => p.fixed.push(f),
                Clue::Apart(a) => p.apart.push(a),
                Clue::Far(a) => p.far.push(a),
                Clue::Need(k) => p.need[k] = was,
            }
        }
    }
    // a feature nobody needs is only a picture
    for r in 0..rooms {
        p.feats[r] &= (0..FEATURES).filter(|&f| (0..KINDS).any(|k| p.need[k] == f as i32)).fold(0, |a, f| a | 1 << f);
    }
    p.apart.sort();
    p.far.sort();
    p.fixed.sort();
    Some(p)
}

enum Clue {
    Fixed([usize; 2]),
    Apart([usize; 2]),
    Far([usize; 2]),
    Need(usize),
}

/// A level's floor plan and rooms, a few tries if need be; par seconds.
fn made(rng: &mut Rng, level: u32) -> (Puzzle, u32) {
    let p = loop {
        if let Some(p) = attempt(rng, level) {
            break p;
        }
    };
    let par = 15 + 12 * p.counts.iter().sum::<usize>() as u32;
    (p, par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("animal_rooms", level), level)
}

/// The daily building (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("animal_rooms.daily", day), like)
}

#[derive(Serialize)]
pub struct Check {
    /// Rooms that break a clue.
    pub bad: Vec<bool>,
    pub solved: bool,
}

/// What a player has done: `put[r][k]` animals of kind k in room r (the fixed ones included).
pub fn check(p: &Puzzle, put: &[Vec<usize>]) -> Check {
    let rules = rules(p);
    let mix = |r: usize| -> Mix { std::array::from_fn(|k| put[r][k].min(255) as u8) };
    let mut bad: Vec<bool> = (0..p.caps.len())
        .map(|r| {
            let m = mix(r);
            let over = put[r].iter().sum::<usize>() > p.caps[r];
            // the same checks as the clues, without the counts
            over || !rules.fits(r, &m)
        })
        .collect();
    for &[a, b] in &p.next {
        if !rules.friendly(&mix(a), &mix(b)) {
            bad[a] = true;
            bad[b] = true;
        }
    }
    let whole = (0..KINDS).all(|k| put.iter().map(|r| r[k]).sum::<usize>() == p.counts[k]);
    Check { solved: whole && bad.iter().all(|&b| !b), bad }
}
