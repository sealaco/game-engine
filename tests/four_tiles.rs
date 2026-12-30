//! Four Tiles: the 100 boards of Mossgrid's levels (tests/fixtures/four_tiles.json, made ahead with `four_tiles::make`) each have
//! exactly one answer that a solver reasoning like a person finds with no guessing, and a bot that follows the hints finishes
//! them. The first levels teach in turn, the boards grow and the reasoning they take grows. A seed makes the same board twice.

use game_engine::four_tiles::{self as ft, Kind, Why};
use serde::Deserialize;

#[derive(Deserialize)]
struct Level {
    size: usize,
    area: Vec<usize>,
    solution: Vec<usize>,
    grade: u32,
}

fn levels() -> Vec<Level> {
    serde_json::from_str(include_str!("fixtures/four_tiles.json")).unwrap()
}

#[test]
fn every_level_has_one_answer_found_by_reasoning() {
    let all = levels();
    assert_eq!(all.len(), 100);
    for (i, p) in all.iter().enumerate() {
        let n = i + 1;
        assert_eq!(p.area.len(), p.size * p.size, "level {n}");
        let (steps, solved) = ft::steps(p.size, &p.area);
        assert!(solved, "level {n}: the solver is stuck");
        // each step is one more square the answer agrees with
        assert!(steps.iter().all(|s| p.solution.contains(&s.cell) == s.shaded), "level {n}");
        assert_eq!(ft::solve(p.size, &p.area, 2), vec![p.solution.clone()], "level {n}: not one answer");
        let c = ft::check(p.size, &p.area, &p.solution);
        assert!(c.solved && c.bad.is_empty() && c.cut_off.is_empty(), "level {n}");
        assert!(!ft::check(p.size, &p.area, &[]).solved, "level {n}");
        if n > 60 {
            let shapes: std::collections::HashSet<i8> = c.shape.iter().copied().filter(|&s| s >= 0).collect();
            assert!(shapes.len() >= 3, "level {n}: only {} shapes", shapes.len());
        }
    }
    // 4 × 4 first, then 5 × 5 up to 8 × 8 and 9 × 9, and more to reason out as it goes
    assert_eq!((all[0].size, all[99].size), (4, 9));
    assert!(all[..44].windows(2).all(|w| w[1].size >= w[0].size));
    assert!(all[44..].iter().any(|p| p.size == 8) && all[44..].iter().any(|p| p.size == 9));
    let mean = |from: usize, to: usize| all[from..to].iter().map(|p| p.grade as f64).sum::<f64>() / (to - from) as f64;
    assert!(mean(80, 100) > 2.0 * mean(3, 23), "{} vs {}", mean(80, 100), mean(3, 23));
    assert!(all[44..].windows(2).all(|w| w[1].grade >= w[0].grade), "levels 45 to 100 are in order of grade");
}

#[test]
fn the_first_levels_teach_one_idea_each() {
    let all = levels();
    let reasons = |n: usize| ft::steps(all[n - 1].size, &all[n - 1].area).0.into_iter().map(|s| s.why).collect::<Vec<_>>();
    // 1: the area's four squares and what is next door; 2: touching shapes; 3: joining
    assert!(reasons(1).iter().all(|w| matches!(w, Why::Only | Why::Pool | Why::Touch | Why::Squeeze)));
    assert!(reasons(2).contains(&Why::Touch));
    assert!(reasons(3).iter().any(|w| matches!(w, Why::Cut | Why::Bridge | Why::Pool)));
}

/// A bot that does what the hint says, over and over, finishes the level; a wrong mark is told first.
#[test]
fn following_the_hints_solves_it() {
    let all = levels();
    for n in [1usize, 2, 3, 10, 30, 55, 80, 100] {
        let p = &all[n - 1];
        let (mut shaded, mut dots): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
        // a wrong square first: the hint takes it back
        let wrong = (0..p.size * p.size).find(|k| !p.solution.contains(k)).unwrap();
        shaded.push(wrong);
        let h = ft::hint(p.size, &p.area, &p.solution, &shaded, &dots).unwrap();
        assert!(h.cell == wrong && !h.shade && h.why == Why::Wrong, "level {n}");
        shaded.clear();
        for _ in 0..p.size * p.size * 3 {
            let Some(h) = ft::hint(p.size, &p.area, &p.solution, &shaded, &dots) else { break };
            assert!(!h.because.is_empty() || matches!(h.why, Why::Only | Why::Wrong), "level {n}: no reason shown");
            if h.shade { shaded.push(h.cell) } else { dots.push(h.cell) }
        }
        shaded.sort_unstable();
        assert_eq!(shaded, p.solution, "level {n}");
        assert!(ft::check(p.size, &p.area, &shaded).solved, "level {n}");
    }
}

#[test]
fn a_seed_makes_the_same_board_twice() {
    let (a, b) = (ft::make(5, 5, Kind::Plain, 50).unwrap(), ft::make(5, 5, Kind::Plain, 50).unwrap());
    assert!(a.area == b.area && a.solution == b.solution && a.grade == b.grade);
    assert_eq!(ft::solve(5, &a.area, 2), vec![a.solution]);
}

/// What the screen is told: shapes are named, and pieces that touch with one shape show as wrong (here with a 2 × 2 block too).
#[test]
fn the_check_tells_what_is_wrong() {
    let area = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3];
    let c = ft::check(4, &area, &[0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(c.shape[0] == 1 && c.shape[5] == 1, "{:?}", c.shape);
    assert_eq!(c.bad.len(), 8);
    assert!(!c.solved);
    // a finished piece alone, and one still being made, are not wrong
    assert_eq!(ft::check(4, &area, &[0, 1, 2, 3]).bad.len(), 0);
    assert_eq!(ft::check(4, &area, &[0, 1, 2]).bad.len(), 0);
    assert_eq!(ft::check(4, &area, &[0, 1, 2, 3, 4]).bad.len(), 0);
}
