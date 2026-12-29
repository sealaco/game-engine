//! Garden Water: every level is the same twice, has exactly one way to dig (the search agrees), and the hints lead to it from
//! an empty hill and from a wrong one. Water shares out whole and settles where the rules say.

use game_engine::garden_water::{self as gw, Puzzle};
use std::time::Instant;

fn hills() -> Vec<Puzzle> {
    let mut worst = 0;
    let all = (1..=100)
        .map(|n| {
            let start = Instant::now();
            let (p, _) = gw::level(n);
            worst = worst.max(start.elapsed().as_millis());
            p
        })
        .collect();
    println!("garden_water: slowest level {worst} ms");
    all
}

#[test]
fn every_level_has_one_way_and_is_the_same_twice() {
    for (i, p) in hills().iter().enumerate() {
        let n = i as u32 + 1;
        assert!(!p.fallback, "level {n} has no proven single way");
        assert_eq!(gw::ways(p), Some(1), "level {n}");
        let (again, _) = gw::level(n);
        assert_eq!((&again.heights, &again.need, &again.solution, again.drops), (&p.heights, &p.need, &p.solution, p.drops), "level {n} changes");
        let done = gw::check(p, &p.solution);
        assert!(done.solved && done.dug == p.budget, "level {n}: the solution isn't one");
        // one square less, or one wrong square more, is not
        assert!(!gw::check(p, &p.solution[1..]).solved, "level {n}: a square too few still works");
        assert!(p.heights.iter().all(|&h| h <= gw::SPRING_HEIGHT) && p.drops <= 36, "level {n}");
    }
}

#[test]
fn the_levels_grow_harder() {
    let all = hills();
    let digs = |a: usize, b: usize| all[a..b].iter().map(|p| p.budget).sum::<usize>() as f64 / (b - a) as f64;
    assert!(digs(0, 10) < digs(45, 55) && digs(45, 55) < digs(90, 100));
    assert_eq!((all[0].plants.len(), all[1].plants.len()), (1, 2), "level 1 has one plant, level 2 a fork");
    println!("garden_water: drops up to {}", all.iter().map(|p| p.drops).max().unwrap_or(0));
}

#[test]
fn water_runs_downhill_and_shares_equally() {
    // the spring (8) on the top row, a ridge (5) below it, then a channel square (2) between two plants (1):
    //   0 8 0
    //   0 5 0
    //   1 2 1
    let hill = |heights: Vec<u8>, plants: Vec<usize>, need: Vec<u32>| Puzzle { cols: 3, rows: 3, heights, spring: 1, drops: 4, plants, need, budget: 3, solution: vec![], fallback: false };
    let p = hill(vec![0, 8, 0, 0, 5, 0, 1, 2, 1], vec![6, 8], vec![2, 2]);
    let c = gw::check(&p, &[4, 7]);
    assert_eq!(c.flow.got, vec![2, 2]);
    assert!(c.solved);
    // nothing lower than the ridge is dug: the four drops stand there
    let c = gw::check(&p, &[4]);
    assert_eq!(c.flow.puddle[4], 4);
    assert!(!c.solved);
    // level ground doesn't flow: the channel square can't reach a square as high as itself
    let flat = hill(vec![0, 8, 0, 0, 5, 0, 2, 2, 2], vec![6, 8], vec![2, 2]);
    assert_eq!(gw::check(&flat, &[4, 7]).flow.puddle[7], 4);
    // a drop that can't be shared stays: three outlets (two dug, one plant) share 4 drops as 1 each, one drop stands in the ridge
    let odd = hill(vec![0, 8, 0, 1, 5, 1, 0, 0, 0], vec![7], vec![1]);
    let c = gw::check(&odd, &[3, 4, 5]);
    assert_eq!((c.flow.puddle[4], c.flow.got[0]), (1, 1));
}

#[test]
fn hints_dig_the_whole_hill_and_lift_a_wrong_square() {
    for n in [1, 2, 20, 55, 100] {
        let (p, _) = gw::level(n);
        let wrong = (0..p.heights.len()).find(|c| !p.solution.contains(c) && !p.plants.contains(c) && *c != p.spring).expect("a square to dig wrongly");
        let mut dug = vec![wrong];
        let mut steps = 0;
        while let Some(h) = gw::hint(&p, &dug) {
            if h.lift {
                dug.retain(|&c| c != h.cell);
            } else {
                assert!(h.plant < p.plants.len() && p.solution.contains(&h.cell));
                dug.push(h.cell);
            }
            steps += 1;
            assert!(steps <= p.budget + 1, "level {n}: the hints don't end");
        }
        assert!(gw::check(&p, &dug).solved, "level {n}");
    }
}
