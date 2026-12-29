//! Colour Light: a garden bed with lamps. Each lamp shines straight along its row or column until a wall or another lamp stops
//! it; give every lamp a colour (red, blue or yellow, in the later levels also dark) so that every flower gets the light it
//! needs. Where beams meet the colours mix: red and blue make purple, red and yellow orange, blue and yellow green, the
//! same colour twice stays itself. A flower opens when what reaches it is exactly its colour.
//!
//! Lamps stand in the margin round the bed (shining in) or, in the later levels, on a square of it. A level is made by
//! giving the lamps colours at random, listing every flower that colouring could ask for, then taking flowers away while a
//! logic solver still finishes the puzzle without guessing. The solver has one rule, a flower's own light: a colour of a
//! lamp that no choice of the other lamps of that flower can make right is out. A puzzle that logic finishes has exactly
//! one answer. A level's grade is the number of steps that needed two facts together: a lamp narrowed by a flower
//! whose other lamps had already been narrowed by other flowers.

use crate::rng::Rng;

/// A lamp's colour is 0 (dark), 1 red, 2 blue or 3 yellow.
pub const COLOURS: usize = 4;
/// The primaries as bits, so that what a square gets is the OR of its beams: red 1, blue 2, yellow 4 (purple 3, orange 5, green 6).
pub const BITS: [u8; COLOURS] = [0, 1, 2, 4];
/// All three at once: no flower asks for it.
const WHITE: u8 = 7;
/// Puzzles a level is chosen from (the hardest of them), and tries after which it is given up.
const CHOICE: u32 = 30;
const GIVE_UP: u32 = 3000;
/// Times a colouring is mended (a lamp logic cannot pin down gets another colour) before it is dropped.
const REPAIRS: usize = 150;
/// A beam shorter than this lights too little to be worth a lamp.
const MIN_BEAM: usize = 2;

/// A lamp at (`x`, `y`) shining toward (`dx`, `dy`). In the margin a coordinate is -1 or the bed's size.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
}

pub struct Puzzle {
    pub w: usize,
    pub h: usize,
    /// Squares of the bed that are walls.
    pub walls: Vec<usize>,
    pub lamps: Vec<Lamp>,
    /// Each flower's square and the mix it needs (a set of primaries, `BITS`).
    pub flowers: Vec<(usize, u8)>,
    /// Lamps may stay dark.
    pub off: bool,
    pub solution: Vec<u8>,
}

// ---------------------------------------------------------------- the light

/// The square at (`x`, `y`) of a `w` × `h` bed, if it is in it.
fn square(w: usize, h: usize, x: i32, y: i32) -> Option<usize> {
    (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| y as usize * w + x as usize)
}

/// The squares each lamp lights, nearest first: on until the bed ends or a wall or a lamp stands in the way.
pub fn beams(p: &Puzzle) -> Vec<Vec<usize>> {
    let mut solid = vec![false; p.w * p.h];
    for &c in &p.walls {
        solid[c] = true;
    }
    for l in &p.lamps {
        if let Some(c) = square(p.w, p.h, l.x, l.y) {
            solid[c] = true;
        }
    }
    p.lamps
        .iter()
        .map(|l| {
            let mut lit = vec![];
            let (mut x, mut y) = (l.x + l.dx, l.y + l.dy);
            while let Some(c) = square(p.w, p.h, x, y).filter(|&c| !solid[c]) {
                lit.push(c);
                (x, y) = (x + l.dx, y + l.dy);
            }
            lit
        })
        .collect()
}

/// What every square of the bed gets (a set of primaries) when the lamps are `colours`.
pub fn mix(beams: &[Vec<usize>], cells: usize, colours: &[u8]) -> Vec<u8> {
    let mut got = vec![0u8; cells];
    for (lit, &c) in beams.iter().zip(colours) {
        for &s in lit {
            got[s] |= BITS[c as usize];
        }
    }
    got
}

pub struct Check {
    /// What each square gets.
    pub mix: Vec<u8>,
    /// For each flower: whether it gets what it needs.
    pub open: Vec<bool>,
    pub solved: bool,
}

/// `colours`: each lamp's, 0 to 3. Solved: every flower open, and (unless lamps may stay dark) every lamp lit.
pub fn check(p: &Puzzle, colours: &[u8]) -> Check {
    let got = mix(&beams(p), p.w * p.h, colours);
    let open: Vec<bool> = p.flowers.iter().map(|&(c, need)| got[c] == need).collect();
    Check { solved: open.iter().all(|&o| o) && (p.off || colours.iter().all(|&c| c > 0)), mix: got, open }
}

// ---------------------------------------------------------------- the logic

/// One flower seen by the solver: the lamps that light it and the mix it needs.
struct Need {
    lamps: Vec<usize>,
    mix: u8,
}

/// The mixes (bits of a set over 0..8) that a lamp can add to each of those in `set`, the lamp being any of the colours in `dom`.
fn step(set: u8, dom: u8) -> u8 {
    let mut out = 0u8;
    for a in (0..8u8).filter(|a| set >> a & 1 == 1) {
        for c in (0..COLOURS).filter(|c| dom >> c & 1 == 1) {
            out |= 1 << (a | BITS[c]);
        }
    }
    out
}

/// The mixes reachable by one of `a` joined with one of `b`.
fn join(a: u8, b: u8) -> u8 {
    let mut out = 0u8;
    for x in (0..8u8).filter(|x| a >> x & 1 == 1) {
        for y in (0..8u8).filter(|y| b >> y & 1 == 1) {
            out |= 1 << (x | y);
        }
    }
    out
}

/// The rule on one flower: a colour of a lamp that no choice of the others (from what they still may be) makes right is out.
/// Some(whether anything went), or None when a lamp is left with nothing.
fn prune(dom: &mut [u8], need: &Need) -> Option<bool> {
    let k = need.lamps.len();
    let (mut before, mut after) = (vec![1u8; k + 1], vec![1u8; k + 1]);
    for i in 0..k {
        before[i + 1] = step(before[i], dom[need.lamps[i]]);
        after[k - 1 - i] = step(after[k - i], dom[need.lamps[k - 1 - i]]);
    }
    let mut changed = false;
    for (i, &lamp) in need.lamps.iter().enumerate() {
        let others = join(before[i], after[i + 1]);
        let keep = (0..COLOURS).filter(|&c| dom[lamp] >> c & 1 == 1 && (0..8u8).any(|o| others >> o & 1 == 1 && (o | BITS[c]) == need.mix)).fold(0u8, |m, c| m | 1 << c);
        if keep != dom[lamp] {
            dom[lamp] = keep;
            changed = true;
            if keep == 0 {
                return None;
            }
        }
    }
    Some(changed)
}

/// The rule on every flower until nothing more goes. `told` gets (lamp, flower) each time a lamp's last colour is settled by
/// that flower. Some(the joins), or None on a clash.
fn settle(dom: &mut [u8], needs: &[Need], told: &mut Vec<(usize, usize)>) -> Option<u32> {
    let first = dom.to_vec();
    let mut joins = 0;
    loop {
        let mut any = false;
        for (f, need) in needs.iter().enumerate() {
            let was: Vec<u32> = need.lamps.iter().map(|&l| dom[l].count_ones()).collect();
            let joined = need.lamps.iter().any(|&l| dom[l] != first[l]);
            if prune(dom, need)? {
                any = true;
                joins += u32::from(joined);
                for (&l, w) in need.lamps.iter().zip(was) {
                    if w > 1 && dom[l].count_ones() == 1 {
                        told.push((l, f));
                    }
                }
            }
        }
        if !any {
            return Some(joins);
        }
    }
}

/// The needs of `flowers` (squares with the mix they ask for) given what lights each square.
fn needs(lit_by: &[Vec<usize>], flowers: &[(usize, u8)]) -> Vec<Need> {
    flowers.iter().map(|&(c, mix)| Need { lamps: lit_by[c].clone(), mix }).collect()
}

/// The lamps' starting possibilities, as bits over the colours.
fn start(lamps: usize, off: bool) -> Vec<u8> {
    vec![if off { 0b1111 } else { 0b1110 }; lamps]
}

/// What logic makes of these flowers: each lamp's colour and its joins, if it gets all the way.
fn logic(lit_by: &[Vec<usize>], flowers: &[(usize, u8)], lamps: usize, off: bool) -> Option<(Vec<u8>, u32)> {
    let mut dom = start(lamps, off);
    let joins = settle(&mut dom, &needs(lit_by, flowers), &mut vec![])?;
    dom.iter().all(|d| d.count_ones() == 1).then(|| (dom.iter().map(|d| d.trailing_zeros() as u8).collect(), joins))
}

/// For each square the lamps that light it.
fn lit_by(p: &Puzzle) -> Vec<Vec<usize>> {
    let mut by = vec![vec![]; p.w * p.h];
    for (l, lit) in beams(p).iter().enumerate() {
        for &c in lit {
            by[c].push(l);
        }
    }
    by
}

/// The grade of a puzzle: the steps of its logic that needed two facts together.
pub fn grade(p: &Puzzle) -> u32 {
    logic(&lit_by(p), &p.flowers, p.lamps.len(), p.off).map_or(0, |(_, joins)| joins)
}

/// The colours logic finds for a puzzle: None if it can't finish.
pub fn solve(p: &Puzzle) -> Option<Vec<u8>> {
    logic(&lit_by(p), &p.flowers, p.lamps.len(), p.off).map(|(colours, _)| colours)
}

/// How many ways the lamps can be coloured so that every flower is open (up to `limit`), by search: for the tests.
pub fn count_ways(p: &Puzzle, limit: usize) -> usize {
    fn go(p: &Puzzle, beams: &[Vec<usize>], colours: &mut Vec<u8>, limit: usize) -> usize {
        let k = colours.len();
        if k == p.lamps.len() {
            return usize::from(check(p, colours).solved);
        }
        let mut ways = 0;
        for c in u8::from(!p.off)..COLOURS as u8 {
            colours.push(c);
            // a flower whose lamps are all chosen must be right already
            let got = mix(&beams[..=k], p.w * p.h, colours);
            let fine = p.flowers.iter().all(|&(s, need)| beams[k + 1..].iter().any(|b| b.contains(&s)) || got[s] == need);
            if fine {
                ways += go(p, beams, colours, limit - ways);
            }
            colours.pop();
            if ways >= limit {
                break;
            }
        }
        ways
    }
    go(p, &beams(p), &mut vec![], limit)
}

// ---------------------------------------------------------------- the levels

/// What a level is made of.
struct Spec {
    w: usize,
    h: usize,
    /// Lamps in the margin and lamps on the bed.
    margin: usize,
    inner: usize,
    walls: usize,
    off: bool,
    /// Flowers kept beyond the fewest that logic needs.
    slack: usize,
    /// Pure-colour flowers lit by one lamp alone (they just say its colour) are the first to go, and at most `givens` stay.
    thin: bool,
    givens: usize,
}

fn spec(level: u32) -> Spec {
    let level = level.clamp(1, 100) as usize;
    let side = 4 + usize::from(level >= 8) + usize::from(level >= 30) + usize::from(level >= 60);
    let inner = if level >= 41 { 1 + (level - 41) / 14 } else { 0 };
    Spec {
        w: side,
        h: side + usize::from(level >= 20) + usize::from(level >= 45) + usize::from(level >= 75),
        margin: 2 + (level * 17 + 60) / 110 - inner,
        inner,
        walls: if level >= 11 { 1 + (level - 11) / 12 } else { 0 },
        off: level >= 61,
        slack: usize::from(level <= 10),
        thin: level >= 8,
        givens: match level {
            0..=7 => usize::MAX,
            8..=24 => 3,
            25..=59 => 2 - usize::from(level >= 45),
            _ => 0,
        },
    }
}

/// Walls, lamps on the bed and in the margin, every one lighting at least `MIN_BEAM` squares: each lamp is put down only where
/// it and the lamps before it keep that.
fn layout(rng: &mut Rng, s: &Spec) -> Option<(Vec<usize>, Vec<Lamp>)> {
    let mut cells: Vec<usize> = (0..s.w * s.h).collect();
    rng.shuffle(&mut cells);
    let walls: Vec<usize> = cells.drain(..s.walls).collect();
    let (w, h) = (s.w as i32, s.h as i32);
    let ahead = |x, y| [[1, 0], [-1, 0], [0, 1], [0, -1]].map(|[dx, dy]| Lamp { x, y, dx, dy });
    let mut tries: Vec<Vec<Lamp>> = cells[..s.inner].iter().map(|&c| ahead((c % s.w) as i32, (c / s.w) as i32).to_vec()).collect();
    let mut slots: Vec<Lamp> = (0..h).flat_map(|y| [Lamp { x: -1, y, dx: 1, dy: 0 }, Lamp { x: w, y, dx: -1, dy: 0 }]).chain((0..w).flat_map(|x| [Lamp { x, y: -1, dx: 0, dy: 1 }, Lamp { x, y: h, dx: 0, dy: -1 }])).collect();
    rng.shuffle(&mut slots);
    tries.extend(slots.into_iter().take(s.margin * 3).map(|l| vec![l]));
    let mut p = Puzzle { w: s.w, h: s.h, walls, lamps: vec![], flowers: vec![], off: s.off, solution: vec![] };
    for mut options in tries {
        rng.shuffle(&mut options);
        if p.lamps.len() == s.inner + s.margin {
            break;
        }
        for l in options {
            p.lamps.push(l);
            if beams(&p).iter().all(|b| b.len() >= MIN_BEAM) {
                break;
            }
            p.lamps.pop();
        }
    }
    (p.lamps.len() == s.inner + s.margin).then_some((p.walls, p.lamps))
}

/// One try at a level: its puzzle and its grade.
fn attempt(rng: &mut Rng, s: &Spec) -> Option<(Puzzle, u32)> {
    let (walls, lamps) = layout(rng, s)?;
    let mut p = Puzzle { w: s.w, h: s.h, walls, lamps, flowers: vec![], off: s.off, solution: vec![] };
    // the lamps' colours, and every flower they could be asked for; lamps that logic cannot pin down are recoloured
    p.solution = (0..p.lamps.len()).map(|_| if s.off && rng.below(4) == 0 { 0 } else { 1 + rng.below(3) as u8 }).collect();
    let by = lit_by(&p);
    // a pure colour lit by one lamp is a given; the rest are mixed or shared
    let given = |&(c, m): &(usize, u8)| by[c].len() == 1 && m.count_ones() == 1;
    let mut all = vec![];
    for _ in 0..REPAIRS {
        let got = mix(&beams(&p), p.w * p.h, &p.solution);
        all = (0..p.w * p.h).filter(|&c| !by[c].is_empty() && got[c] != 0 && got[c] != WHITE).map(|c| (c, got[c])).filter(|f| s.givens > 0 || !given(f)).collect();
        let mut dom = start(p.lamps.len(), s.off);
        settle(&mut dom, &needs(&by, &all), &mut vec![])?;
        let loose: Vec<usize> = (0..dom.len()).filter(|&l| dom[l].count_ones() > 1).collect();
        if loose.is_empty() {
            break;
        }
        for l in loose {
            if rng.below(2) == 0 {
                p.solution[l] = if s.off && rng.below(4) == 0 { 0 } else { 1 + rng.below(3) as u8 };
            }
        }
    }
    let works = |flowers: &[(usize, u8)]| logic(&by, flowers, p.lamps.len(), s.off).is_some();
    if !works(&all) {
        return None;
    }
    // take flowers away while logic still finishes
    let mut order = all.clone();
    rng.shuffle(&mut order);
    if s.thin {
        order.sort_by_key(|f| !given(f));
    }
    let mut kept = all.clone();
    let mut gone = vec![];
    for f in order {
        let without: Vec<(usize, u8)> = kept.iter().copied().filter(|&k| k != f).collect();
        if works(&without) {
            kept = without;
            gone.push(f);
        }
    }
    rng.shuffle(&mut gone);
    kept.extend(gone.into_iter().take(s.slack));
    kept.sort_unstable();
    if kept.iter().filter(|f| given(f)).count() > s.givens {
        return None;
    }
    // flowers that need mixing are what the game is about
    if !kept.iter().any(|&(_, m)| m.count_ones() == 2) {
        return None;
    }
    let (colours, joins) = logic(&by, &kept, p.lamps.len(), s.off)?;
    debug_assert_eq!(colours, p.solution);
    p.flowers = kept;
    Some((p, joins))
}

/// Level 1 to 100, and the seconds a good player takes.
pub fn level(level: u32) -> (Puzzle, u32) {
    let s = spec(level);
    let mut rng = Rng::for_level("colour_light", level);
    let mut best: Option<(Puzzle, u32)> = None;
    for tries in 0.. {
        if tries >= CHOICE && best.is_some() || tries >= GIVE_UP {
            break;
        }
        let Some((p, joins)) = attempt(&mut rng, &s) else { continue };
        // more steps that need two facts together make a level harder
        if best.as_ref().is_none_or(|(_, most)| joins > *most) {
            best = Some((p, joins));
        }
    }
    let p = best.map(|(p, _)| p).unwrap_or_else(|| panic!("colour_light: no level {level}"));
    let par = 10 + 7 * p.lamps.len() as u32;
    (p, par)
}

// ---------------------------------------------------------------- the hint

pub struct Hint {
    pub lamp: usize,
    pub colour: u8,
    /// The flower whose light settles it, if logic does.
    pub flower: Option<usize>,
}

/// A step to take: a lamp the right colours of those already set decide (the one decided soonest) with the flower that decides it;
/// else the first lamp that is wrong. None when every lamp is right. `colours`: each lamp's, 0 to 3 (dark counts as not set).
pub fn hint(p: &Puzzle, colours: &[u8]) -> Option<Hint> {
    let wrong: Vec<usize> = (0..p.lamps.len()).filter(|&l| colours[l] != p.solution[l]).collect();
    let first = *wrong.first()?;
    let mut dom = start(p.lamps.len(), p.off);
    for (l, d) in dom.iter_mut().enumerate() {
        if colours[l] > 0 && colours[l] == p.solution[l] {
            *d = 1 << colours[l];
        }
    }
    let mut told = vec![];
    settle(&mut dom, &needs(&lit_by(p), &p.flowers), &mut told)?;
    let found = told.iter().find(|(l, _)| wrong.contains(l));
    Some(match found {
        Some(&(lamp, flower)) => Hint { lamp, colour: p.solution[lamp], flower: Some(flower) },
        None => Hint { lamp: first, colour: p.solution[first], flower: None },
    })
}
