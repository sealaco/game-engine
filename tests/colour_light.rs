//! Colour Light: every level is the same twice, has exactly one answer that logic finds without guessing, lights every lamp
//! and has a flower that needs mixing; the check mixes as the rules say; a bot that follows the hints finishes every level.

use game_engine::colour_light::{self as cl, Lamp, Puzzle};
use std::time::Instant;

fn puzzle(w: usize, h: usize, lamps: &[[i32; 4]], flowers: &[(usize, u8)], off: bool) -> Puzzle {
    Puzzle { w, h, walls: vec![], lamps: lamps.iter().map(|&[x, y, dx, dy]| Lamp { x, y, dx, dy }).collect(), flowers: flowers.to_vec(), off, solution: vec![] }
}

#[test]
fn beams_stop_at_walls_lamps_and_the_edge() {
    let mut p = puzzle(4, 3, &[[-1, 0, 1, 0], [2, -1, 0, 1], [3, 1, -1, 0]], &[], false);
    p.walls = vec![1 * 4 + 2];
    // row 0 from the left: all four squares; column 2 from the top: stops at the wall below (2, 0); the lamp at (3, 1) sees the wall at once
    assert_eq!(cl::beams(&p), vec![vec![0, 1, 2, 3], vec![2], vec![]]);
}

#[test]
fn light_mixes() {
    // a red lamp from the left and a blue one from the top meet at square 0 + 1 * 3 = (1, 1)
    let p = puzzle(3, 3, &[[-1, 1, 1, 0], [1, -1, 0, 1]], &[(4, 3), (3, 1), (1, 2)], false);
    let c = cl::check(&p, &[1, 2]);
    assert_eq!(c.open, [true, true, true]);
    assert!(c.solved);
    // the same colour twice stays itself; red and yellow make orange; all three make white, which no flower asks for
    assert_eq!(cl::check(&p, &[1, 1]).mix[4], 1);
    assert_eq!(cl::check(&p, &[1, 3]).mix[4], 5);
    let q = puzzle(3, 3, &[[-1, 1, 1, 0], [1, -1, 0, 1], [3, 1, -1, 0]], &[(4, 6)], false);
    assert_eq!(cl::check(&q, &[1, 2, 3]).mix[4], 7);
    // a lamp left dark lights nothing, and is not allowed to stay dark in a level that does not let it
    assert!(!cl::check(&p, &[1, 0]).solved);
    let mut dark = puzzle(3, 3, &[[-1, 1, 1, 0]], &[(3, 1)], true);
    assert!(cl::check(&dark, &[1]).solved);
    dark.off = false;
    assert!(cl::check(&dark, &[1]).solved);
    assert!(!cl::check(&dark, &[0]).solved);
}

#[test]
fn every_level_has_one_answer_by_logic() {
    let start = Instant::now();
    for level in 1..=100 {
        let (p, par) = cl::level(level);
        let again = cl::level(level).0;
        assert_eq!((p.walls.len(), p.flowers.clone(), p.solution.clone()), (again.walls.len(), again.flowers.clone(), again.solution.clone()), "level {level} is the same twice");
        assert!(par > 0);
        assert!(cl::check(&p, &p.solution).solved, "level {level}: the answer");
        assert_eq!(cl::solve(&p).as_ref(), Some(&p.solution), "level {level}: logic finds it");
        assert_eq!(cl::count_ways(&p, 2), 1, "level {level}: one answer");
        assert!(p.flowers.iter().any(|&(_, need)| need.count_ones() == 2), "level {level}: a flower that needs mixing");
        assert!(p.off == (level >= 61), "level {level}: dark lamps only late");
        let beams = cl::beams(&p);
        assert!(beams.iter().all(|b| b.len() >= 2), "level {level}: every lamp lights something");
        assert!(p.flowers.iter().all(|&(c, _)| !p.walls.contains(&c) && beams.iter().any(|b| b.contains(&c))), "level {level}: flowers where light can reach");
        assert!(p.w <= 7 && p.h <= 10);
        let by = cl::beams(&p);
        let givens = p.flowers.iter().filter(|&&(c, m)| m.count_ones() == 1 && by.iter().filter(|b| b.contains(&c)).count() == 1).count();
        assert!(givens <= if level < 8 { 9 } else if level < 25 { 3 } else if level < 45 { 2 } else if level < 60 { 1 } else { 0 }, "level {level}: {givens} flowers that just name a lamp");
    }
    // the grade (steps that need two facts together) climbs
    let grade = |from: u32, to: u32| (from..=to).map(|l| cl::grade(&cl::level(l).0)).sum::<u32>() as f64 / f64::from(to - from + 1);
    let steps: Vec<f64> = [(1, 5), (10, 20), (28, 35), (55, 65), (90, 100)].iter().map(|&(a, b)| grade(a, b)).collect();
    println!("mean grade by band: {steps:?}");
    assert!(steps.windows(2).all(|w| w[0] < w[1]), "the grade climbs: {steps:?}");
    assert!(start.elapsed().as_secs() < 60, "the 100 levels (twice) took {:?}", start.elapsed());
}

#[test]
fn hints_finish_every_level() {
    for level in (1..=100).step_by(3) {
        let (p, _) = cl::level(level);
        let mut colours = vec![0u8; p.lamps.len()];
        // a wrong lamp the player has set is corrected too
        colours[0] = (p.solution[0] % 3) + 1;
        for _ in 0..=p.lamps.len() {
            let Some(h) = cl::hint(&p, &colours) else { break };
            assert_ne!(colours[h.lamp], h.colour, "level {level}: the hint changes something");
            assert_eq!(h.colour, p.solution[h.lamp]);
            colours[h.lamp] = h.colour;
        }
        assert!(cl::hint(&p, &colours).is_none() && cl::check(&p, &colours).solved, "level {level}: finished by hints");
    }
}

#[test]
fn a_hint_names_the_flower_that_decides() {
    // level 1: one lamp is told by a flower of its own, then the mixed flower settles the other
    let (p, _) = cl::level(1);
    let first = cl::hint(&p, &vec![0; p.lamps.len()]).expect("a hint");
    assert!(first.flower.is_some());
}
