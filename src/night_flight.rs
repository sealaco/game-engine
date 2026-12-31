//! Night Flight: cities stand freely on a night map. Drag from city to city to open a flight. A short flight counts 1, a long one
//! (farther than `LONG`) counts 2. Each city's number is the sum of its flights; all cities are linked; no two flights cross and none
//! passes over another city. Any net that keeps the rules wins.
//!
//! Places are whole numbers (thousandths of the map's width) and every geometric decision is made with whole numbers, with a clear
//! margin so that the eye always agrees with the rules: no two cities are nearer than `GAP`, no pair is at a distance close to `LONG`
//! (`LEN_MARGIN`), and no flight goes by a third city at a distance close to `PASS` (`PASS_MARGIN`): a flight is either clearly over a
//! city (then it is not allowed) or clearly clear of it.
//!
//! A level is made backwards: cities are placed, a net that keeps the rules is drawn (short flights first, a few more after), its
//! numbers are written on the cities. The puzzle is kept only when it has exactly one answer and logic finishes it without guessing:
//!   0 a city's number against its remaining flights (all of them, none of them, one kind only), a flight that is chosen shuts out the
//!     ones that cross it, and a flight that alone keeps the cities linked is taken,
//!   1 look ahead: open a flight (or leave it out) and see whether what 0 then says is a clash; if so, the other holds.
//! Its grade is 0 when the first rule is enough, else 1; how hard it is within a grade is the size of the search that proves it has one
//! answer (`effort`) and how often a player has to look ahead (`logic`).

use crate::rng::Rng;

/// The map is `W` wide and `H` tall, in thousandths of its width.
pub const W: i64 = 1000;
pub const H: i64 = 1200;
/// How far from the sides a city stands at least.
pub const EDGE: i64 = 90;
/// How far apart two cities are at least (a thumb: 58 px on a 340 px map).
pub const GAP: i64 = 170;
/// A flight longer than this counts 2.
pub const LONG: i64 = 420;
/// No pair of cities is nearer than this to `LONG` (nor does a city's disc touch the dashed circle).
pub const LEN_MARGIN: i64 = 48;
/// A flight that goes by a third city nearer than this passes over it: not allowed.
pub const PASS: i64 = 66;
/// No flight goes by a third city nearer than `PASS - PASS_MARGIN` and not further than `PASS + PASS_MARGIN`.
pub const PASS_MARGIN: i64 = 10;
/// The most rules a puzzle may need.
pub const MAX_GRADE: u8 = 1;
/// The largest number a city may carry.
pub const MAX_NEED: u8 = 9;
/// How much sooner (percent of its length) a long flight comes in the drawing of a level's answer.
const LONG_FOND: i64 = 55;
/// The moves a map is given to get free of its faults, and the places tried for each.
const REPAIRS: usize = 2000;
const CANDIDATES: usize = 24;
/// How many nets are drawn on one map (placing the cities is the slow part).
const DRAWS: usize = 8;
/// The dearest level a daily puzzle is made like (bigger maps take too long to make on a phone).
const DAILY_MOST: u32 = 56;

/// A flight that may be opened: the two cities and what it counts (1 short, 2 long).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    pub worth: u8,
}

pub struct Puzzle {
    pub pts: Vec<[i64; 2]>,
    pub need: Vec<u8>,
    /// Every flight that does not pass over a city, by city (a < b), with its worth.
    pub pairs: Vec<Pair>,
    /// The stored answer: places in `pairs` (for hints).
    pub solution: Vec<usize>,
    /// The rules the puzzle takes (0 to `MAX_GRADE`: the numbers alone, or looking ahead).
    pub grade: u8,
    /// The size of the search that proves it has one answer (nodes): the measure of how hard it is.
    pub effort: u64,
}

// ---------------------------------------------------------------- the geometry, in whole numbers

fn d2(p: [i64; 2], q: [i64; 2]) -> i64 {
    (p[0] - q[0]).pow(2) + (p[1] - q[1]).pow(2)
}

/// Twice the signed area of the triangle o, a, b.
fn turn(o: [i64; 2], a: [i64; 2], b: [i64; 2]) -> i64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Is a flight longer than `LONG`?
pub fn is_long(p: [i64; 2], q: [i64; 2]) -> bool {
    d2(p, q) > LONG * LONG
}

/// How far the city `c` is from the line of the flight ab, as a square times the flight's length squared (so that it is compared with a
/// distance's square times that length, in whole numbers), and the flight's length squared. None when `c` is not beside the flight but past
/// an end of it (then it is at least `GAP` away from the flight).
fn beside(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> Option<(i64, i64)> {
    let l2 = d2(a, b);
    let along = (c[0] - a[0]) * (b[0] - a[0]) + (c[1] - a[1]) * (b[1] - a[1]);
    if along <= 0 || along >= l2 {
        return None;
    }
    let t = turn(a, b, c);
    Some((t * t, l2))
}

/// Does the flight ab pass over the city c (nearer to it than `PASS`)?
pub fn passes_over(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> bool {
    beside(a, b, c).is_some_and(|(t2, l2)| t2 < PASS * PASS * l2)
}

/// Does the flight ab go by the city c at a doubtful distance (neither clearly over it nor clearly clear)?
fn doubtful(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> bool {
    beside(a, b, c).is_some_and(|(t2, l2)| t2 > (PASS - PASS_MARGIN).pow(2) * l2 && t2 < (PASS + PASS_MARGIN).pow(2) * l2)
}

/// Do the flights ab and cd (four different cities) cross?
pub fn crosses(a: [i64; 2], b: [i64; 2], c: [i64; 2], d: [i64; 2]) -> bool {
    turn(a, b, c).signum() * turn(a, b, d).signum() < 0 && turn(c, d, a).signum() * turn(c, d, b).signum() < 0
}

/// A pair of cities at a doubtful length (near `LONG`).
fn doubtful_length(p: [i64; 2], q: [i64; 2]) -> bool {
    let l = d2(p, q);
    l > (LONG - LEN_MARGIN).pow(2) && l < (LONG + LEN_MARGIN).pow(2)
}

/// Does city `c` keep every margin on a map (as an end of a flight, or as a third city)?
fn fits(pts: &[[i64; 2]], c: usize) -> bool {
    let n = pts.len();
    (0..n).filter(|&a| a != c).all(|a| {
        d2(pts[a], pts[c]) >= GAP * GAP
            && !doubtful_length(pts[a], pts[c])
            && (0..n).filter(|&b| b != a && b != c).all(|b| !doubtful(pts[a], pts[c], pts[b]) && (b < a || !doubtful(pts[a], pts[b], pts[c])))
    })
}

/// Is a whole map fit: the margins hold for every pair and every third city?
pub fn sound(pts: &[[i64; 2]]) -> bool {
    let n = pts.len();
    pts.iter().all(|p| (EDGE..=W - EDGE).contains(&p[0]) && (EDGE..=H - EDGE).contains(&p[1]))
        && (0..n).all(|a| (a + 1..n).all(|b| d2(pts[a], pts[b]) >= GAP * GAP && !doubtful_length(pts[a], pts[b]) && (0..n).all(|c| c == a || c == b || !doubtful(pts[a], pts[b], pts[c]))))
}

// ---------------------------------------------------------------- the net of possible flights

/// What can be drawn on a map: the flights that may be opened, and which of them cross.
pub struct Net {
    pub n: usize,
    pub pts: Vec<[i64; 2]>,
    pub pairs: Vec<Pair>,
    /// For each flight, the flights (places in `pairs`) that cross it.
    pub cross: Vec<Vec<usize>>,
    /// For each city, the flights that end in it.
    pub at: Vec<Vec<usize>>,
    /// The place in `pairs` of the flight between two cities (n × n), or -1.
    pub slot: Vec<i32>,
}

impl Net {
    pub fn new(pts: &[[i64; 2]]) -> Net {
        let n = pts.len();
        let mut pairs = vec![];
        for a in 0..n {
            for b in a + 1..n {
                if (0..n).all(|c| c == a || c == b || !passes_over(pts[a], pts[b], pts[c])) {
                    pairs.push(Pair { a, b, worth: if is_long(pts[a], pts[b]) { 2 } else { 1 } });
                }
            }
        }
        let mut cross = vec![vec![]; pairs.len()];
        for i in 0..pairs.len() {
            for j in i + 1..pairs.len() {
                let (p, q) = (pairs[i], pairs[j]);
                if p.a != q.a && p.a != q.b && p.b != q.a && p.b != q.b && crosses(pts[p.a], pts[p.b], pts[q.a], pts[q.b]) {
                    cross[i].push(j);
                    cross[j].push(i);
                }
            }
        }
        let mut at = vec![vec![]; n];
        let mut slot = vec![-1; n * n];
        for (i, p) in pairs.iter().enumerate() {
            at[p.a].push(i);
            at[p.b].push(i);
            slot[p.a * n + p.b] = i as i32;
            slot[p.b * n + p.a] = i as i32;
        }
        Net { n, pts: pts.to_vec(), pairs, cross, at, slot }
    }

    /// The place in `pairs` of the flight between two cities, if it may be opened.
    pub fn find(&self, a: usize, b: usize) -> Option<usize> {
        (a < self.n && b < self.n && a != b).then(|| self.slot[a * self.n + b]).filter(|&s| s >= 0).map(|s| s as usize)
    }
}

/// The crossing table of a puzzle as hex text: one bit for each two flights i < j (row by row), 1 where they cross.
pub fn cross_hex(p: &Puzzle) -> String {
    let net = Net::new(&p.pts);
    let mut bits = vec![];
    for i in 0..net.pairs.len() {
        for j in i + 1..net.pairs.len() {
            bits.push(net.cross[i].contains(&j));
        }
    }
    bits.chunks(4).map(|c| char::from_digit(c.iter().enumerate().fold(0, |v, (k, &b)| v | (u32::from(b) << (3 - k))), 16).unwrap()).collect()
}

// ---------------------------------------------------------------- the search

/// Can `r` be made of `u1` flights of 1 and `u2` of 2 (each at most once)?
fn can(r: i32, u1: i32, u2: i32) -> bool {
    r >= 0 && r - 2 * u2.min(r / 2) <= u1
}

#[derive(Clone)]
struct State {
    /// 0 undecided, 1 opened, 2 left out.
    st: Vec<u8>,
    /// Each city's number less what its opened flights count.
    left: Vec<i32>,
    /// Each city's undecided flights, by worth (1, 2).
    u: Vec<[i32; 2]>,
}

struct Search<'a> {
    net: &'a Net,
    nodes: u64,
}

impl<'a> Search<'a> {
    fn start(&self, need: &[u8]) -> State {
        let n = self.net.n;
        let mut u = vec![[0; 2]; n];
        for p in &self.net.pairs {
            u[p.a][p.worth as usize - 1] += 1;
            u[p.b][p.worth as usize - 1] += 1;
        }
        State { st: vec![0; self.net.pairs.len()], left: need.iter().map(|&v| v as i32).collect(), u }
    }

    /// Open (1) or leave out (2) a flight; opening shuts out what crosses it. False: a clash.
    fn set(&self, s: &mut State, p: usize, v: u8) -> bool {
        if s.st[p] != 0 {
            return s.st[p] == v;
        }
        s.st[p] = v;
        let Pair { a, b, worth } = self.net.pairs[p];
        for c in [a, b] {
            s.u[c][worth as usize - 1] -= 1;
            if v == 1 {
                s.left[c] -= worth as i32;
                if s.left[c] < 0 {
                    return false;
                }
            }
        }
        if v == 1 {
            for &q in &self.net.cross[p] {
                if !self.set(s, q, 2) {
                    return false;
                }
            }
        }
        true
    }

    /// The first rules (numbers against flights, crossings, bridges), to the end. False: a clash.
    fn settle(&mut self, s: &mut State) -> bool {
        loop {
            self.nodes += 1;
            let mut changed = false;
            for c in 0..self.net.n {
                if !can(s.left[c], s.u[c][0], s.u[c][1]) {
                    return false;
                }
                for &p in &self.net.at[c] {
                    if s.st[p] != 0 {
                        continue;
                    }
                    let w = self.net.pairs[p].worth as i32;
                    let u = [s.u[c][0] - i32::from(w == 1), s.u[c][1] - i32::from(w == 2)];
                    match (s.left[c] >= w && can(s.left[c] - w, u[0], u[1]), can(s.left[c], u[0], u[1])) {
                        (false, false) => return false,
                        (false, true) => {
                            if !self.set(s, p, 2) {
                                return false;
                            }
                            changed = true;
                        }
                        (true, false) => {
                            if !self.set(s, p, 1) {
                                return false;
                            }
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
            if !self.linked(s) {
                return false;
            }
            if !changed {
                return self.bridges(s);
            }
        }
    }

    /// Union-find parents of the cities joined by the flights `keep` says yes to.
    fn roots(&self, s: &State, keep: impl Fn(u8) -> bool) -> Vec<usize> {
        let mut root: Vec<usize> = (0..self.net.n).collect();
        fn find(root: &mut [usize], x: usize) -> usize {
            let mut r = x;
            while root[r] != r {
                r = root[r];
            }
            let mut y = x;
            while root[y] != r {
                let next = root[y];
                root[y] = r;
                y = next;
            }
            r
        }
        for (i, p) in self.net.pairs.iter().enumerate() {
            if keep(s.st[i]) {
                let (x, y) = (find(&mut root, p.a), find(&mut root, p.b));
                root[x] = y;
            }
        }
        (0..self.net.n).map(|c| find(&mut root, c)).collect()
    }

    /// Can the cities still all be linked, and is no finished piece cut off from the rest?
    fn linked(&self, s: &State) -> bool {
        let n = self.net.n;
        let all = self.roots(s, |v| v != 2);
        if all.iter().any(|&r| r != all[0]) {
            return false;
        }
        let have = self.roots(s, |v| v == 1);
        let mut open = vec![false; n];
        for c in 0..n {
            if s.left[c] > 0 {
                open[have[c]] = true;
            }
        }
        // a piece whose every city is full can grow no more: it must be the whole map
        (0..n).all(|c| open[have[c]] || have.iter().all(|&r| r == have[c]))
    }

    /// A flight that alone keeps the cities linked (one whose going cuts the map in two) must be opened: set those. False: a clash.
    fn bridges(&mut self, s: &mut State) -> bool {
        struct Walk<'a> {
            net: &'a Net,
            st: &'a [u8],
            seen: Vec<usize>,
            low: Vec<usize>,
            clock: usize,
            cut: Vec<usize>,
        }
        impl Walk<'_> {
            fn go(&mut self, c: usize, from: usize) {
                self.clock += 1;
                (self.seen[c], self.low[c]) = (self.clock, self.clock);
                for &p in &self.net.at[c] {
                    if p == from || self.st[p] == 2 {
                        continue;
                    }
                    let q = self.net.pairs[p];
                    let o = if q.a == c { q.b } else { q.a };
                    if self.seen[o] == 0 {
                        self.go(o, p);
                        self.low[c] = self.low[c].min(self.low[o]);
                        if self.low[o] > self.seen[c] {
                            self.cut.push(p);
                        }
                    } else {
                        self.low[c] = self.low[c].min(self.seen[o]);
                    }
                }
            }
        }
        let n = self.net.n;
        let mut walk = Walk { net: self.net, st: &s.st, seen: vec![0; n], low: vec![0; n], clock: 0, cut: vec![] };
        walk.go(0, usize::MAX);
        let cut = walk.cut;
        let mut more = false;
        for p in cut {
            if s.st[p] == 0 {
                more = true;
                if !self.set(s, p, 1) {
                    return false;
                }
            }
        }
        if more { self.settle(s) } else { true }
    }

    /// The opened flights when nothing is left to decide and all is as it should be.
    fn done(&self, s: &State) -> bool {
        s.st.iter().all(|&v| v != 0) && s.left.iter().all(|&l| l == 0) && {
            let have = self.roots(s, |v| v == 1);
            have.iter().all(|&r| r == have[0])
        }
    }

    /// Search for answers until `limit` are found, each kept as the flights' states.
    fn count(&mut self, mut s: State, limit: usize, found: &mut Vec<Vec<u8>>) {
        if !self.settle(&mut s) {
            return;
        }
        // the city with the fewest flights still open, and one of its flights
        let pick = (0..self.net.n).filter(|&c| s.u[c][0] + s.u[c][1] > 0).min_by_key(|&c| (s.u[c][0] + s.u[c][1], c));
        let Some(c) = pick else {
            if self.done(&s) {
                found.push(s.st.clone());
            }
            return;
        };
        let p = *self.net.at[c].iter().find(|&&p| s.st[p] == 0).unwrap();
        for v in [1u8, 2] {
            let mut t = s.clone();
            if self.set(&mut t, p, v) {
                self.count(t, limit, found);
                if found.len() >= limit {
                    return;
                }
            }
        }
    }
}

/// The answers of a map with these numbers (up to `limit`), each as the flights opened (places in `net.pairs`), and the search's size.
pub fn answers(net: &Net, need: &[u8], limit: usize) -> (Vec<Vec<usize>>, u64) {
    let mut search = Search { net, nodes: 0 };
    let mut found = vec![];
    let s = search.start(need);
    search.count(s, limit, &mut found);
    (found.iter().map(|st| (0..st.len()).filter(|&i| st[i] == 1).collect()).collect(), search.nodes)
}

// ---------------------------------------------------------------- the logic

/// Looking ahead: try each flight that is undecided opened, then left out; where one of the two clashes (as far as the rules above
/// go) the other holds. How many flights that settled, or None on a clash.
fn look(search: &mut Search, s: &mut State) -> Option<usize> {
    let mut settled = 0;
    loop {
        let mut did = false;
        for p in 0..search.net.pairs.len() {
            if s.st[p] != 0 {
                continue;
            }
            for v in [1u8, 2] {
                let mut t = s.clone();
                if !(search.set(&mut t, p, v) && search.settle(&mut t)) {
                    if !search.set(s, p, 3 - v) || !search.settle(s) {
                        return None;
                    }
                    did = true;
                    settled += 1;
                    break;
                }
            }
        }
        if !did {
            return Some(settled);
        }
    }
}

/// How many flights the first rules alone open on an empty map (the numbers forcing flights at first sight), or None on a clash.
pub fn forced_at_start(net: &Net, need: &[u8]) -> Option<usize> {
    let mut search = Search { net, nodes: 0 };
    let mut s = search.start(need);
    search.settle(&mut s).then(|| s.st.iter().filter(|&&v| v == 1).count())
}

/// Logic: the answer if the rules get all the way (as places in `net.pairs`), and how many flights it took looking ahead to settle (none:
/// the numbers settle it by themselves).
pub fn logic(net: &Net, need: &[u8]) -> Option<(Vec<usize>, usize)> {
    let mut search = Search { net, nodes: 0 };
    let mut s = search.start(need);
    if !search.settle(&mut s) {
        return None;
    }
    let looks = if s.st.iter().any(|&v| v == 0) { look(&mut search, &mut s)? } else { 0 };
    search.done(&s).then(|| ((0..s.st.len()).filter(|&i| s.st[i] == 1).collect(), looks))
}

// ---------------------------------------------------------------- making a level

/// How many margins city `c` breaks on a map.
fn faults(pts: &[[i64; 2]], c: usize) -> usize {
    let n = pts.len();
    let mut f = 0;
    for a in (0..n).filter(|&a| a != c) {
        f += usize::from(d2(pts[a], pts[c]) < GAP * GAP || doubtful_length(pts[a], pts[c]));
        for b in (0..n).filter(|&b| b != a && b != c) {
            f += usize::from(doubtful(pts[a], pts[c], pts[b])) + usize::from(b > a && doubtful(pts[a], pts[b], pts[c]));
        }
    }
    f
}

/// A map of `n` cities that keeps every margin, or none: cities spread out, then the ones that break a margin moved until none does.
fn place(rng: &mut Rng, n: usize) -> Option<Vec<[i64; 2]>> {
    let mut pts: Vec<[i64; 2]> = vec![];
    while pts.len() < n {
        let at = [rng.between(EDGE, W - EDGE), rng.between(EDGE, H - EDGE)];
        if pts.iter().all(|&p| d2(p, at) >= GAP * GAP) {
            pts.push(at);
        } else if rng.below(3000) == 0 {
            return None;
        }
    }
    for _ in 0..REPAIRS {
        let bad: Vec<usize> = (0..n).filter(|&c| !fits(&pts, c)).collect();
        if bad.is_empty() {
            return Some(pts);
        }
        let c = bad[rng.below(bad.len())];
        let mut best = (faults(&pts, c), pts[c]);
        for k in 0..CANDIDATES {
            let at = if k % 2 == 0 {
                [rng.between(EDGE, W - EDGE), rng.between(EDGE, H - EDGE)]
            } else {
                [(pts[c][0] + rng.between(-120, 120)).clamp(EDGE, W - EDGE), (pts[c][1] + rng.between(-120, 120)).clamp(EDGE, H - EDGE)]
            };
            let was = std::mem::replace(&mut pts[c], at);
            let now = faults(&pts, c);
            pts[c] = was;
            if now <= best.0 && (0..n).all(|o| o == c || d2(pts[o], at) >= GAP * GAP) {
                best = (now, at);
            }
        }
        pts[c] = best.1;
    }
    None
}

/// A net that keeps the rules, drawn on the map: flights in a loose order of length (the long ones sooner than their length says), the
/// cities all linked, and `extra` flights at most that link what was already linked. None when the cities could not all be linked.
fn draw(rng: &mut Rng, net: &Net, extra: usize) -> Option<Vec<usize>> {
    let n = net.n;
    let mut order: Vec<(i64, usize)> = (0..net.pairs.len())
        .map(|i| {
            let p = net.pairs[i];
            (d2(net.pts[p.a], net.pts[p.b]) / 100 * rng.between(40, 160) * if p.worth == 2 { LONG_FOND } else { 100 }, i)
        })
        .collect();
    order.sort();
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], x: usize) -> usize {
        if root[x] == x { x } else { let r = find(root, root[x]); root[x] = r; r }
    }
    let mut chosen: Vec<usize> = vec![];
    let mut shut = vec![false; net.pairs.len()];
    let mut spare = extra;
    for &(_, i) in &order {
        if shut[i] {
            continue;
        }
        let p = net.pairs[i];
        let (x, y) = (find(&mut root, p.a), find(&mut root, p.b));
        if x == y && (spare == 0 || rng.below(100) < 55) {
            continue;
        }
        if x == y {
            spare -= 1;
        }
        root[x] = y;
        chosen.push(i);
        for &q in &net.cross[i] {
            shut[q] = true;
        }
    }
    let r0 = find(&mut root, 0);
    (0..n).all(|c| find(&mut root, c) == r0).then_some(chosen)
}

/// The puzzle that a drawn net makes: its numbers written on the cities.
fn puzzle_of(net: &Net, mut solution: Vec<usize>) -> Puzzle {
    solution.sort_unstable();
    let mut need = vec![0u8; net.n];
    for &i in &solution {
        let p = net.pairs[i];
        need[p.a] += p.worth;
        need[p.b] += p.worth;
    }
    Puzzle { pts: net.pts.clone(), need, pairs: net.pairs.clone(), solution, grade: 0, effort: 0 }
}

/// The levels at which a level has one more city than before: 4 on the first, 16 from the 95th (steep at first, gentler later).
const GROWS: [u32; 12] = [2, 6, 11, 18, 25, 33, 42, 52, 62, 72, 83, 95];

/// Cities in a level (a breath has as many as a level 14 earlier).
fn cities(level: u32) -> usize {
    4 + GROWS.iter().filter(|&&from| felt(level) >= from).count()
}

/// The level whose size and effort a level takes: itself, or 14 before it on a breath.
fn felt(level: u32) -> u32 {
    if level % 10 == 0 && (20..100).contains(&level) { level - 14 } else { level }
}

/// The search effort (nodes) a level aims at: it rises with the level.
fn aim(level: u32) -> u64 {
    3 + (felt(level) as u64).pow(2) / 90
}

/// A puzzle for `level`: of tries at it, the one whose search is nearest the level's aim. `few`: fewer tries (a daily one is made on a phone).
/// A map is drawn on a few times (it is the slow part to make); a try is kept when it has one answer, and the levels' own demands.
fn made(rng: &mut Rng, level: u32, few: bool) -> (Puzzle, u32) {
    let level = level.clamp(1, 100);
    let n = cities(level);
    let (want, enough) = (aim(level), if few { 2 } else { 6 });
    let mut best: Option<(u64, Puzzle)> = None;
    let (mut good, mut tries) = (0, 0);
    while good < enough || best.is_none() {
        let Some(pts) = place(rng, n) else { continue };
        let net = Net::new(&pts);
        for _ in 0..DRAWS {
            tries += 1;
            let extra = n / 3 + rng.below(n / 4 + 1);
            let Some(solution) = draw(rng, &net, extra) else { continue };
            let mut p = puzzle_of(&net, solution);
            if p.need.iter().any(|&v| v > MAX_NEED) {
                continue;
            }
            let longs = p.solution.iter().filter(|&&i| net.pairs[i].worth == 2).count();
            let forced = forced_at_start(&net, &p.need);
            // the first levels teach: the numbers decide most of it; later ones decide nothing at first sight (relaxed when a map is stubborn)
            let fit = tries > 3000
                || (longs >= (n / 4).max(1)
                    && match level {
                        1..=3 => forced.is_some_and(|f| f + 2 >= n),
                        4..=11 => forced.is_some_and(|f| f <= n * (12 - level as usize) / 10),
                        _ => tries > 400 || forced == Some(0),
                    });
            if !fit {
                continue;
            }
            let (found, nodes) = answers(&net, &p.need, 2);
            if found.len() != 1 {
                continue;
            }
            let Some((_, looks)) = logic(&net, &p.need) else { continue };
            (p.effort, p.grade) = (nodes, u8::from(looks > 0));
            good += 1;
            let off = nodes.max(want) * 100 / nodes.min(want);
            if best.as_ref().is_none_or(|b| off < b.0) {
                best = Some((off, p));
            }
        }
    }
    let p = best.unwrap().1;
    let par_s = 10 + 7 * p.pts.len() as u32 + (p.effort / 3).min(60) as u32;
    (p, par_s)
}

/// Level 1 to 100.
pub fn level(level: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("night_flight", level), level, false)
}

/// The daily puzzle (days since 1970) as hard as level `like` of the 50 (the 2nd to the 100th), but no bigger than the 56th's.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    made(&mut Rng::for_level("night_flight.daily", day), (like.clamp(1, 50) * 2).min(DAILY_MOST), true)
}

// ---------------------------------------------------------------- playing

pub struct Check {
    /// Each city's flights counted (long ones twice).
    pub sum: Vec<u8>,
    /// All the cities are joined by the flights.
    pub linked: bool,
    /// The flights that cross another one or pass over a city.
    pub clash: Vec<[usize; 2]>,
    pub solved: bool,
}

/// `flights`: pairs of cities (each pair once).
pub fn check(pts: &[[i64; 2]], need: &[u8], flights: &[[usize; 2]]) -> Check {
    let n = pts.len();
    let mut sum = vec![0u8; n];
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], x: usize) -> usize {
        if root[x] == x { x } else { let r = find(root, root[x]); root[x] = r; r }
    }
    for &[a, b] in flights {
        let w = if is_long(pts[a], pts[b]) { 2 } else { 1 };
        sum[a] += w;
        sum[b] += w;
        let (x, y) = (find(&mut root, a), find(&mut root, b));
        root[x] = y;
    }
    let r0 = find(&mut root, 0);
    let linked = (0..n).all(|c| find(&mut root, c) == r0);
    let clash: Vec<[usize; 2]> = flights
        .iter()
        .enumerate()
        .filter(|&(i, &[a, b])| {
            (0..n).any(|c| c != a && c != b && passes_over(pts[a], pts[b], pts[c]))
                || flights.iter().enumerate().any(|(j, &[c, d])| i != j && c != a && c != b && d != a && d != b && crosses(pts[a], pts[b], pts[c], pts[d]))
        })
        .map(|(_, &f)| f)
        .collect();
    Check { solved: linked && clash.is_empty() && sum == need, sum, linked, clash }
}

/// The next right step: open the flight between two cities, or (`open` false) take that one back.
#[derive(Debug, PartialEq, Eq)]
pub struct Hint {
    pub a: usize,
    pub b: usize,
    pub open: bool,
}

/// A way to finish from the flights held (places in `net.pairs`): the flights of an answer that has them all, if there is one.
fn finish(net: &Net, need: &[u8], held: &[usize]) -> Option<Vec<usize>> {
    let mut search = Search { net, nodes: 0 };
    let mut s = search.start(need);
    for &p in held {
        if !search.set(&mut s, p, 1) {
            return None;
        }
    }
    let mut found = vec![];
    search.count(s, 1, &mut found);
    let first = found.pop()?;
    Some((0..first.len()).filter(|&i| first[i] == 1).collect())
}

/// The hint from any position: a flight that is wrong goes back first (one that crosses another or passes over a city, or one that no
/// answer has, the stored one's flights being kept longest); else a flight that the numbers force, as far as logic goes; else one of an answer
/// that holds all the flights held. (Looking ahead is done once only: this is asked of a phone.)
pub fn hint(pts: &[[i64; 2]], need: &[u8], solution: &[[usize; 2]], flights: &[[usize; 2]]) -> Option<Hint> {
    let net = Net::new(pts);
    let c = check(pts, need, flights);
    if c.solved {
        return None;
    }
    if let Some(&[a, b]) = c.clash.first() {
        return Some(Hint { a, b, open: false });
    }
    let held: Vec<usize> = flights.iter().filter_map(|&[a, b]| net.find(a, b)).collect();
    let Some(done) = finish(&net, need, &held) else {
        // nothing finishes from here: take back the flight whose going makes it possible again (those outside the stored answer first)
        let stored: Vec<usize> = solution.iter().filter_map(|&[a, b]| net.find(a, b)).collect();
        let mut order: Vec<usize> = (0..held.len()).collect();
        order.sort_by_key(|&i| (stored.contains(&held[i]), i));
        let at = order.iter().copied().find(|&i| finish(&net, need, &[&held[..i], &held[i + 1..]].concat()).is_some()).unwrap_or(order[0]);
        let p = net.pairs[held[at]];
        return Some(Hint { a: p.a, b: p.b, open: false });
    };
    // a flight that the numbers force from here, by the first rules or after looking ahead; else one of the answer found
    let mut search = Search { net: &net, nodes: 0 };
    let mut s = search.start(need);
    for &p in &held {
        search.set(&mut s, p, 1);
    }
    let fresh = |s: &State| (0..s.st.len()).find(|&i| s.st[i] == 1 && !held.contains(&i));
    let forced = if !search.settle(&mut s) {
        None
    } else {
        fresh(&s).or_else(|| if look(&mut search, &mut s).is_some() { fresh(&s) } else { None })
    };
    let p = net.pairs[forced.unwrap_or_else(|| *done.iter().find(|i| !held.contains(i)).unwrap())];
    Some(Hint { a: p.a, b: p.b, open: true })
}
