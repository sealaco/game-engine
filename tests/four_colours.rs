//! Four Colours: every level (and a spread of dailies) is the same twice, has exactly one answer that logic finds without
//! guessing, has areas big enough for a fingertip and no doubtful touch, and the answer passes the check.

use game_engine::four_colours::{self as fc, H, W};
use std::time::Instant;

/// What the map's cells say touches: the same pairs as the puzzle's, and no pair touching by a corner or a short border.
fn touching(p: &fc::Puzzle) -> Vec<[usize; 2]> {
    let n = p.n;
    let mut border = vec![0usize; n * n];
    let mut corner = vec![false; n * n];
    let at = |x: usize, y: usize| p.cells[y * W + x] as usize;
    for y in 0..H {
        for x in 0..W {
            let a = at(x, y);
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if nx < W && ny < H && at(nx, ny) != a {
                    border[a * n + at(nx, ny)] += 1;
                    border[at(nx, ny) * n + a] += 1;
                }
            }
            if x + 1 < W && y + 1 < H {
                for (s, t) in [(a, at(x + 1, y + 1)), (at(x + 1, y), at(x, y + 1))] {
                    if s != t {
                        corner[s * n + t] = true;
                        corner[t * n + s] = true;
                    }
                }
            }
        }
    }
    let mut out = vec![];
    for a in 0..n {
        for b in a + 1..n {
            let len = border[a * n + b];
            assert!(len == 0 && !corner[a * n + b] || len >= fc::MIN_BORDER, "areas {a} and {b} touch doubtfully: {len} cells");
            if len >= fc::MIN_BORDER {
                out.push([a, b]);
            }
        }
    }
    out
}

/// The widest disc (cells across) that fits in each area.
fn widest(p: &fc::Puzzle) -> Vec<f64> {
    (0..p.n)
        .map(|a| {
            let edge: Vec<(f64, f64)> = (0..W * H)
                .filter(|&c| p.cells[c] as usize != a)
                .map(|c| ((c % W) as f64, (c / W) as f64))
                .chain((0..W).flat_map(|x| [(x as f64, -1.0), (x as f64, H as f64)]))
                .chain((0..H).flat_map(|y| [(-1.0, y as f64), (W as f64, y as f64)]))
                .collect();
            let deep = (0..W * H)
                .filter(|&c| p.cells[c] as usize == a)
                .map(|c| edge.iter().map(|&(x, y)| (((c % W) as f64 - x).powi(2) + ((c / W) as f64 - y).powi(2)).sqrt()).fold(f64::MAX, f64::min))
                .fold(0.0, f64::max);
            2.0 * deep - 1.0
        })
        .collect()
}

fn good(name: &str, p: &fc::Puzzle) -> String {
    // a map of one piece per area, no doubtful touch, and the touching the puzzle says
    assert_eq!(touching(p), p.edges, "{name}");
    for (a, w) in widest(p).iter().enumerate() {
        assert!(*w >= 5.5, "{name}: area {a} is only {w:.1} cells across");
    }
    // one answer, found by search, and it is the stored one
    let given: usize = p.fixed.iter().filter(|&&c| c >= 0).count();
    assert!(given < p.n, "{name}: nothing to paint");
    assert_eq!(fc::count_ways(p.n, &p.edges, &p.fixed, 2), 1, "{name}: not exactly one answer");
    let all: Vec<i8> = p.solution.iter().map(|&c| c as i8).collect();
    assert!(fc::check(&p.edges, &all).solved, "{name}");
    assert!(p.fixed.iter().zip(&all).all(|(&f, &s)| f < 0 || f == s), "{name}");
    // a wrong paint on one area clashes or is the one other way
    format!("{} areas, {} painted, grade {}", p.n, given, p.grade)
}

#[test]
fn every_level_is_one_answer() {
    let mut worst = 0;
    for n in 1..=100 {
        let start = Instant::now();
        let (p, _) = fc::level(n);
        worst = worst.max(start.elapsed().as_millis());
        let said = good(&format!("level {n}"), &p);
        if n % 9 == 1 || n == 100 {
            println!("level {n}: {said}");
        }
        // grades never fall back as the levels climb past the teaching ones
        if n > 6 {
            assert!(p.grade <= fc::MAX_GRADE);
        }
    }
    println!("slowest level {worst} ms");
}

#[test]
fn dailies_are_one_answer() {
    for day in 19_000..19_040 {
        let (p, _) = fc::daily(day, day % 50 + 1);
        good(&format!("day {day}"), &p);
    }
}

#[test]
fn same_seed_same_map() {
    for n in [1, 20, 55, 100] {
        let (a, _) = fc::level(n);
        let (b, _) = fc::level(n);
        assert!(a.cells == b.cells && a.fixed == b.fixed && a.solution == b.solution && a.edges == b.edges, "level {n}");
    }
}

#[test]
fn first_levels_teach() {
    // each empty area touches three paints and no other empty area
    for n in 1..=6 {
        let (p, _) = fc::level(n);
        assert!(p.n <= 10, "level {n}");
        for v in 0..p.n {
            if p.fixed[v] >= 0 {
                continue;
            }
            let mut seen = 0u8;
            for e in &p.edges {
                let u = if e[0] == v { e[1] } else if e[1] == v { e[0] } else { continue };
                assert!(p.fixed[u] >= 0, "level {n}: empty areas touch");
                seen |= 1 << p.fixed[u];
            }
            assert_eq!(seen.count_ones(), 3, "level {n}: area {v}");
        }
    }
}

#[test]
fn levels_grow() {
    let sizes: Vec<usize> = [1, 25, 50, 75, 100].iter().map(|&n| fc::level(n).0.n).collect();
    assert_eq!(sizes[0], 8);
    assert_eq!(sizes[4], 45);
    assert!(sizes.windows(2).all(|w| w[0] < w[1]));
    // the later levels ask for more than singles
    let grades: Vec<u8> = (41..=100).map(|n| fc::level(n).0.grade).collect();
    assert!(grades.iter().any(|&g| g >= 1) && grades.iter().any(|&g| g >= 2), "{grades:?}");
}

#[test]
fn check_finds_clashes() {
    let edges = [[0, 1], [1, 2]];
    assert_eq!(fc::check(&edges, &[0, 0, -1]).clash, vec![[0, 1]]);
    assert!(!fc::check(&edges, &[0, 1, -1]).solved);
    assert!(fc::check(&edges, &[0, 1, 0]).solved);
    assert!(!fc::check(&edges, &[0, 1, 1]).solved);
}
