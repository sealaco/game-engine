//! Harbour: every level is the same twice, starts with no boat at home, takes the fewest swipes it says (found again here by
//! a plain search over the public swipe), is no luck of a swipe or two, needs a boat parked against another from level 25 on, and the hint leads home along a shortest way.

use game_engine::harbour::{self, Puzzle};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// The fewest swipes to the docks, by a breadth-first search that only uses `swipe`; with `parking` false, a swipe that ends
/// against another boat is left out (None: the docks can't be reached so).
fn fewest(p: &Puzzle, parking: bool) -> Option<u32> {
    let mut seen = HashSet::from([p.boats.clone()]);
    let mut now = vec![p.boats.clone()];
    for depth in 0.. {
        if now.contains(&p.docks) {
            return Some(depth);
        }
        let mut next = vec![];
        for boats in &now {
            for (boat, dir) in (0..boats.len()).flat_map(|b| (0..4).map(move |d| (b, d))) {
                if let Some(m) = harbour::swipe(p, boats, boat, dir).filter(|m| parking || !m.braked) {
                    if seen.insert(m.boats.clone()) {
                        next.push(m.boats);
                    }
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        now = next;
    }
    unreachable!()
}

#[test]
fn levels_are_proven_and_fair() {
    let mut slowest = (0.0_f64, 0);
    let mut by_boats: HashMap<usize, (u32, u32)> = HashMap::new();
    let mut needs = vec![];
    for n in 1..=100 {
        let t = Instant::now();
        let p = harbour::level(n);
        if t.elapsed().as_secs_f64() > slowest.0 {
            slowest = (t.elapsed().as_secs_f64(), n);
        }
        let again = harbour::level(n);
        assert!(p.boats == again.boats && p.docks == again.docks && p.cells == again.cells && p.flow == again.flow, "level {n} differs the second time");
        assert!(p.docks.iter().zip(&p.boats).all(|(d, b)| d != b), "level {n}: a boat starts at home");
        assert!(p.best >= 2, "level {n}: a lucky swipe solves it");
        assert_eq!(fewest(&p, true), Some(p.best), "level {n}: its fewest swipes");
        // from level 25 on a boat has to be parked against another to do it in the fewest
        let parked = p.boats.len() > 1 && fewest(&p, false) != Some(p.best);
        assert!(n < harbour::PARKING_FROM as u32 || p.boats.len() == 1 || parked, "level {n}: solvable in the fewest without parking a boat");
        needs.push((n, p.best, parked));
        let e = by_boats.entry(p.boats.len()).or_insert((u32::MAX, 0));
        *e = (e.0.min(p.best), e.1.max(p.best));
        // the hint walks a shortest way home
        let (mut boats, mut swipes) = (p.boats.clone(), 0);
        while let Some((boat, dir, rests)) = harbour::hint(&p, &boats) {
            let m = harbour::swipe(&p, &boats, boat, dir).expect("the hint is a real swipe");
            assert_eq!(m.boats[boat], rests);
            boats = m.boats;
            swipes += 1;
        }
        assert!(boats == p.docks && swipes == p.best, "level {n}: the hint's way");
    }
    let fewest_at = |l: [usize; 4]| l.map(|n| needs[n - 1].1);
    let parked = needs.iter().filter(|x| x.2).count();
    println!("slowest level {slowest:?}; swipes by number of boats (fewest, most): {by_boats:?}; fewest at levels 10, 30, 60, 100: {:?}; levels that need a boat parked: {parked} of {}, from 25: {} of {}", fewest_at([10, 30, 60, 100]), needs.len(), needs.iter().filter(|x| x.0 >= 25 && x.2).count(), needs.iter().filter(|x| x.0 >= 25).count());
}
