//! Night Flight: every level (and a spread of dailies) is the same twice, keeps the margins that let the eye agree with the rules, has exactly
//! one answer (counted again by a plain search that shares nothing with the solver), and is finished by the hint alone, from the start and
//! from any state the player may be in.

use game_engine::night_flight::{self as nf, Net, Puzzle};
use std::time::Instant;

fn flights(net: &Net, picks: &[usize]) -> Vec<[usize; 2]> {
    picks.iter().map(|&i| [net.pairs[i].a, net.pairs[i].b]).collect()
}

/// The ways to open flights that keep every rule, by a plain search that knows nothing of the solver's rules: flights in order, each in
/// or out, a flight in only when it crosses none opened and a city's number is not passed; at the end the numbers and the linking are checked
/// by `check`. Counts up to `limit`.
fn count_plainly(pts: &[[i64; 2]], need: &[u8], limit: usize) -> usize {
    let n = pts.len();
    let mut pairs = vec![];
    for a in 0..n {
        for b in a + 1..n {
            if (0..n).all(|c| c == a || c == b || !nf::passes_over(pts[a], pts[b], pts[c])) {
                pairs.push([a, b]);
            }
        }
    }
    // what each city can still be given by the flights from `i` on
    let mut room = vec![vec![0i32; n]; pairs.len() + 1];
    for i in (0..pairs.len()).rev() {
        room[i] = room[i + 1].clone();
        let w = if nf::is_long(pts[pairs[i][0]], pts[pairs[i][1]]) { 2 } else { 1 };
        room[i][pairs[i][0]] += w;
        room[i][pairs[i][1]] += w;
    }
    fn go(pts: &[[i64; 2]], need: &[u8], pairs: &[[usize; 2]], room: &[Vec<i32>], i: usize, open: &mut Vec<[usize; 2]>, sum: &mut Vec<i32>, found: &mut usize, limit: usize) {
        if *found >= limit {
            return;
        }
        if (0..need.len()).any(|c| sum[c] + room[i][c] < need[c] as i32) {
            return;
        }
        if i == pairs.len() {
            if nf::check(pts, need, open).solved {
                *found += 1;
            }
            return;
        }
        let [a, b] = pairs[i];
        let w = if nf::is_long(pts[a], pts[b]) { 2 } else { 1 };
        if sum[a] + w <= need[a] as i32 && sum[b] + w <= need[b] as i32 && !open.iter().any(|&[c, d]| c != a && c != b && d != a && d != b && nf::crosses(pts[a], pts[b], pts[c], pts[d])) {
            open.push([a, b]);
            sum[a] += w;
            sum[b] += w;
            go(pts, need, pairs, room, i + 1, open, sum, found, limit);
            sum[a] -= w;
            sum[b] -= w;
            open.pop();
        }
        go(pts, need, pairs, room, i + 1, open, sum, found, limit);
    }
    let mut found = 0;
    go(pts, need, &pairs, &room, 0, &mut vec![], &mut vec![0; n], &mut found, limit);
    found
}

/// The margins, measured in floating point (not what the engine decides with): each pair is clearly long or short, each flight clearly over
/// a city or clearly clear of it, cities a thumb apart and off the edge.
fn margins(name: &str, p: &Puzzle) {
    let pts = &p.pts;
    assert!(nf::sound(pts), "{name}");
    let at = |i: usize| (pts[i][0] as f64, pts[i][1] as f64);
    for a in 0..pts.len() {
        assert!((nf::EDGE..=nf::W - nf::EDGE).contains(&pts[a][0]) && (nf::EDGE..=nf::H - nf::EDGE).contains(&pts[a][1]), "{name}: city {a} by the edge");
        for b in a + 1..pts.len() {
            let (pa, pb) = (at(a), at(b));
            let len = ((pa.0 - pb.0).powi(2) + (pa.1 - pb.1).powi(2)).sqrt();
            assert!(len >= nf::GAP as f64, "{name}: cities {a} and {b} are {len:.0} apart");
            assert!((len - nf::LONG as f64).abs() >= nf::LEN_MARGIN as f64 - 1.0, "{name}: {a}-{b} is {len:.0} long, near {}", nf::LONG);
            assert_eq!(len > nf::LONG as f64, nf::is_long(pts[a], pts[b]), "{name}");
            for c in (0..pts.len()).filter(|&c| c != a && c != b) {
                let pc = at(c);
                let along = ((pc.0 - pa.0) * (pb.0 - pa.0) + (pc.1 - pa.1) * (pb.1 - pa.1)) / (len * len);
                let near = if along <= 0.0 || along >= 1.0 { f64::MAX } else { ((pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0)).abs() / len };
                let (lo, hi) = ((nf::PASS - nf::PASS_MARGIN) as f64, (nf::PASS + nf::PASS_MARGIN) as f64);
                assert!(near <= lo + 0.01 || near >= hi - 0.01, "{name}: {a}-{b} goes by city {c} at {near:.1}");
                assert_eq!(nf::passes_over(pts[a], pts[b], pts[c]), near < nf::PASS as f64, "{name}");
            }
        }
    }
}

fn good(name: &str, p: &Puzzle) -> String {
    margins(name, p);
    let net = Net::new(&p.pts);
    assert_eq!(net.pairs, p.pairs, "{name}");
    let (found, _) = nf::answers(&net, &p.need, 2);
    assert_eq!(found, vec![p.solution.clone()], "{name}: not exactly one answer");
    let open = flights(&net, &p.solution);
    let c = nf::check(&p.pts, &p.need, &open);
    assert!(c.solved && c.clash.is_empty() && c.sum == p.need, "{name}");
    assert!(p.need.iter().all(|&v| (1..=nf::MAX_NEED).contains(&v)), "{name}");
    assert!(p.solution.iter().any(|&i| net.pairs[i].worth == 2) && p.solution.iter().any(|&i| net.pairs[i].worth == 1), "{name}: both kinds of flight");
    // the crossing table the board is given reads back as the net's
    let hex = nf::cross_hex(p);
    let mut bit = 0;
    for i in 0..net.pairs.len() {
        for j in i + 1..net.pairs.len() {
            let v = u8::from_str_radix(&hex[bit / 4..bit / 4 + 1], 16).unwrap() >> (3 - bit % 4) & 1 == 1;
            assert_eq!(v, net.cross[i].contains(&j), "{name}");
            bit += 1;
        }
    }
    assert_eq!(hex.len(), bit.div_ceil(4), "{name}");
    format!("{} cities", p.pts.len())
}

/// Follow the hint from `held` until solved: how many hints it took (never a flight that clashes, and a flight taken back is one that is open),
/// and how long the slowest hint took (ms).
fn finish_by_hint(p: &Puzzle, net: &Net, mut held: Vec<[usize; 2]>) -> (usize, u128) {
    let solution = flights(net, &p.solution);
    let mut slowest = 0;
    for step in 0..=net.pairs.len() * 2 {
        if nf::check(&p.pts, &p.need, &held).solved {
            return (step, slowest);
        }
        let start = Instant::now();
        let h = nf::hint(&p.pts, &p.need, &solution, &held).expect("a hint while unsolved");
        slowest = slowest.max(start.elapsed().as_millis());
        let at = held.iter().position(|&[a, b]| (a, b) == (h.a, h.b) || (a, b) == (h.b, h.a));
        if h.open {
            assert!(at.is_none(), "the hint opens a flight that is open");
            held.push([h.a, h.b]);
            assert!(nf::check(&p.pts, &p.need, &held).clash.is_empty(), "the hint opens a flight that clashes");
        } else {
            held.remove(at.expect("the hint takes back a flight that is open"));
        }
    }
    panic!("the hint does not finish");
}

/// Chance for the random states (xorshift), the same at every run.
struct Chance(u64);

impl Chance {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, self.below(i + 1));
        }
    }
}

#[test]
fn every_level_is_one_answer() {
    let mut worst = 0;
    let mut efforts = vec![];
    let mut grades = [0; 2];
    for level in 1..=100 {
        let start = Instant::now();
        let (p, par_s) = nf::level(level);
        worst = worst.max(start.elapsed().as_millis());
        let (again, _) = nf::level(level);
        assert!(p.pts == again.pts && p.need == again.need && p.solution == again.solution, "level {level} changes");
        assert!(par_s > 0 && p.grade <= nf::MAX_GRADE, "level {level}");
        good(&format!("level {level}"), &p);
        efforts.push(p.effort);
        if level == 1 || level % 10 == 0 {
            let net = Net::new(&p.pts);
            let (_, looks) = nf::logic(&net, &p.need).expect("logic finishes it");
            println!(
                "level {level:>3}: {:>2} cities, {:>2} flights possible, answer {:>2} flights ({} long), {} flights forced at first sight, grade {}, looks ahead {looks:>2}, search {:>3}, par {par_s}s",
                p.pts.len(),
                p.pairs.len(),
                p.solution.len(),
                p.solution.iter().filter(|&&i| net.pairs[i].worth == 2).count(),
                nf::forced_at_start(&net, &p.need).unwrap(),
                p.grade,
                p.effort
            );
        }
        grades[p.grade as usize] += 1;
    }
    println!("slowest level {worst} ms; grades 0/1: {grades:?}");
    // the climb: bigger maps, and a search that grows from one stretch of levels to the next (a breath may dip)
    let mean = |from: usize, to: usize| efforts[from..to].iter().sum::<u64>() as f64 / (to - from) as f64;
    let stretches: Vec<f64> = (0..5).map(|k| mean(k * 20, k * 20 + 20)).collect();
    println!("effort by twenties: {stretches:.1?}");
    assert!(stretches.windows(2).all(|w| w[0] < w[1]), "{stretches:?}");
    assert!([1, 25, 50, 75, 100].windows(2).all(|w| nf::level(w[0]).0.pts.len() < nf::level(w[1]).0.pts.len()));
    assert_eq!(nf::level(1).0.pts.len(), 4);
    assert_eq!(nf::level(100).0.pts.len(), 16);
}

#[test]
fn dailies_are_one_answer_and_quick() {
    let mut worst = 0;
    for day in 19_000..19_060 {
        let like = day % 50 + 1;
        let start = Instant::now();
        let (p, _) = nf::daily(day, like);
        worst = worst.max(start.elapsed().as_millis());
        good(&format!("day {day}"), &p);
    }
    println!("slowest daily {worst} ms");
    // far over what it takes: only a search run wild is caught, not a busy machine
    assert!(worst < 5_000, "{worst} ms");
}

#[test]
fn the_search_agrees_with_a_plain_one() {
    // numbers drawn from random nets on small maps (linked or not, so with one answer, several or none): both searches count the same
    let (mut maps, mut several, mut none) = (0, 0, 0);
    for level in 1..=40 {
        let (p, _) = nf::level(level);
        if p.pairs.len() > 18 {
            continue;
        }
        let net = Net::new(&p.pts);
        let mut rng = Chance(level as u64);
        for _ in 0..16 {
            let mut order: Vec<usize> = (0..net.pairs.len()).collect();
            rng.shuffle(&mut order);
            let mut net_of: Vec<usize> = vec![];
            for i in order {
                if net_of.iter().all(|&h| !net.cross[i].contains(&h)) && rng.below(100) < 60 {
                    net_of.push(i);
                }
            }
            let mut need = vec![0u8; p.pts.len()];
            for &i in &net_of {
                need[net.pairs[i].a] += net.pairs[i].worth;
                need[net.pairs[i].b] += net.pairs[i].worth;
            }
            let plain = count_plainly(&p.pts, &need, 50);
            let (found, _) = nf::answers(&net, &need, 50);
            assert_eq!(found.len(), plain, "level {level} numbers {need:?}");
            for a in &found {
                assert!(nf::check(&p.pts, &need, &flights(&net, a)).solved);
            }
            maps += 1;
            several += usize::from(plain > 1);
            none += usize::from(plain == 0);
        }
    }
    println!("{maps} maps and numbers: {several} with several answers, {none} with none");
    assert!(maps > 100 && several > 5 && none > 5);
}

#[test]
fn the_hint_finishes_from_the_start() {
    let (mut longest, mut slowest) = (0, 0);
    for level in 1..=100 {
        let (p, _) = nf::level(level);
        let net = Net::new(&p.pts);
        let (steps, ms) = finish_by_hint(&p, &net, vec![]);
        assert!(steps <= p.solution.len(), "level {level}: {steps} steps for {} flights", p.solution.len());
        (longest, slowest) = (longest.max(steps), slowest.max(ms));
    }
    println!("longest hint walk {longest}, slowest hint {slowest} ms");
    assert!(slowest < 2_000, "{slowest} ms");
}

#[test]
fn the_hint_finishes_from_any_state() {
    let mut rng = Chance(7);
    let (mut wrong, mut other) = (0, 0);
    for level in (1..=100).step_by(3) {
        let (p, _) = nf::level(level);
        let net = Net::new(&p.pts);
        for _ in 0..4 {
            // some flights that keep the rules (not nearly all of them an answer's): the answer's, or any that crosses none opened
            let mut held: Vec<usize> = vec![];
            let mut order: Vec<usize> = (0..net.pairs.len()).collect();
            rng.shuffle(&mut order);
            let want = rng.below(p.solution.len() + 3);
            for i in order {
                if held.len() < want && held.iter().all(|&h| !net.cross[i].contains(&h)) {
                    held.push(i);
                }
            }
            wrong += held.iter().filter(|i| !p.solution.contains(i)).count();
            let open = flights(&net, &held);
            let (steps, _) = finish_by_hint(&p, &net, open.clone());
            assert!(steps <= open.len() + p.solution.len() + 1, "level {level}");
            // a first hint that takes a flight back names one that no answer has with the others held
            let sol = flights(&net, &p.solution);
            if let Some(h) = nf::hint(&p.pts, &p.need, &sol, &open) {
                other += usize::from(!h.open);
            }
        }
    }
    println!("{wrong} wrong flights held in all, {other} first hints that took one back");
    assert!(wrong > 50 && other > 5);
}

#[test]
fn check_finds_clashes() {
    let pts = vec![[200, 200], [800, 200], [800, 800], [200, 800], [500, 500]];
    let need = vec![1, 1, 1, 1, 2];
    // the two diagonals cross; a flight over the middle city is blocked
    let c = nf::check(&pts, &need, &[[0, 2], [1, 3]]);
    assert_eq!(c.clash.len(), 2);
    assert!(!c.solved);
    let c = nf::check(&pts, &need, &[[0, 2]]);
    assert_eq!(c.clash, vec![[0, 2]]);
    // the middle city to two corners: each flight is a hair over `LONG` (424), so it counts 2 each, and the numbers are not met
    let c = nf::check(&pts, &need, &[[0, 4], [4, 2]]);
    assert!(c.clash.is_empty() && !c.solved && c.sum == vec![2, 0, 2, 0, 4]);
    assert!(nf::hint(&pts, &need, &[], &[[0, 2]]).is_some_and(|h| !h.open && (h.a, h.b) == (0, 2)));
}

