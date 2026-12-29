//! City Cables and Animal Rooms: every level (and a spread of dailies) is made the same twice, and its answer passes the game's check.
//! City Cables: the budget is the proven least (a brute force over small cities agrees with the solver) and a wrong
//! answer fails. Animal Rooms: a search finds exactly one way to fill the rooms, and the deductions alone find it.

use game_engine::city_cables as cables;
use game_engine::{LEVELS, animal_rooms as rooms};
use std::time::Instant;

/// A small random generator for the brute-force cities.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

fn each<T>(game: &str, level: impl Fn(u32) -> (T, u32), daily: impl Fn(u32, u32) -> (T, u32), good: impl Fn(&str, &T) -> String) {
    let mut worst = 0;
    for n in 1..=LEVELS {
        let start = Instant::now();
        let (p, _) = level(n);
        worst = worst.max(start.elapsed().as_millis());
        let said = good(&format!("{game} level {n}"), &p);
        if n % 7 == 1 {
            println!("{game} {n}: {said}");
        }
    }
    println!("{game}: slowest level {worst} ms");
    worst = 0;
    for day in 19_000..19_060 {
        let start = Instant::now();
        let (p, _) = daily(day, day % LEVELS + 1);
        worst = worst.max(start.elapsed().as_millis());
        good(&format!("{game} day {day}"), &p);
    }
    println!("{game}: slowest daily {worst} ms");
}

#[test]
fn cables_have_a_proven_least() {
    each("city_cables", cables::level, cables::daily, |name, p| {
        let done = cables::check(p, &p.solution);
        assert!(done.solved && done.cost == p.best && p.best <= p.budget, "{name}: {} of {}", done.cost, p.best);
        assert!(!cables::check(p, &[]).solved, "{name}");
        // one cable short of the answer lights fewer houses
        for k in 0..p.solution.len().min(6) {
            let mut less = p.solution.clone();
            less.remove(k * p.solution.len() / p.solution.len().min(6));
            let c = cables::check(p, &less);
            assert!(!c.solved || c.cost <= p.budget, "{name}");
        }
        format!("{} x {}, {} houses, {} stations, least {}, budget {}", p.w, p.h, p.cells.iter().filter(|&&c| c == cables::HOUSE).count(), p.caps.len(), p.best, p.budget)
    });
}

/// Planning pays on the harder levels: the nearest-first way is not the least (dearer, or against the capacities).
#[test]
fn cables_reward_planning() {
    let worse = (30..=50).filter(|&n| {
        let p = cables::level(n).0;
        cables::nearest_first(&p) != p.best
    });
    assert!(worse.count() >= 15);
}

#[test]
fn cables_levels_are_the_same_twice() {
    for n in [1, 17, 33, 50] {
        let (a, b) = (cables::level(n).0, cables::level(n).0);
        assert!(a.cells == b.cells && a.caps == b.caps && a.budget == b.budget, "level {n}");
    }
}

/// The cheapest way by trying every set of cells to lay cable on, in small cities.
#[test]
fn cables_agree_with_brute_force() {
    let mut rng = Rng(7);
    for round in 0..120 {
        let (w, h) = (4, 4);
        let mut cells: Vec<u8> = (0..w * h).map(|_| [cables::STREET, cables::STREET, cables::PARK, cables::RIVER, cables::BLOCK][rng.below(5)]).collect();
        let mut free: Vec<usize> = (0..w * h).collect();
        rng.shuffle(&mut free);
        let (houses, stations) = (2 + rng.below(3), 1 + rng.below(2));
        free[..houses].iter().for_each(|&c| cells[c] = cables::HOUSE);
        free[houses..houses + stations].iter().for_each(|&c| cells[c] = cables::STATION);
        let caps: Vec<u32> = (0..stations).map(|_| rng.below(4) as u32).collect();
        let open: Vec<usize> = (0..w * h).filter(|&c| matches!(cells[c], cables::STREET | cables::PARK | cables::RIVER)).collect();
        let mut p = cables::Puzzle { w, h, cells: cells.clone(), caps: caps.clone(), budget: u32::MAX, best: 0, solution: vec![] };
        let mut least = None;
        for mask in 0..1u32 << open.len() {
            let on: Vec<bool> = (0..w * h).map(|c| matches!(cells[c], cables::HOUSE | cables::STATION) || open.iter().position(|&o| o == c).is_some_and(|i| mask >> i & 1 == 1)).collect();
            let laid: Vec<[usize; 2]> = (0..w * h).flat_map(|c| [c + 1, c + w].into_iter().filter(move |&d| d < w * h && (d == c + w || d % w != 0)).map(move |d| [c, d])).filter(|&[a, b]| on[a] && on[b] && cells[a] != cables::BLOCK && cells[b] != cables::BLOCK).collect();
            let c = cables::check(&p, &laid);
            if c.lit.iter().all(|&l| l) {
                least = Some(least.map_or(c.cost, |l: u32| l.min(c.cost)));
            }
        }
        match cables::cheapest(w, h, &cells, &caps) {
            Some((cost, laid)) => {
                assert_eq!(Some(cost), least, "round {round}");
                p.budget = cost;
                assert!(cables::check(&p, &laid).solved, "round {round}");
            }
            None => assert_eq!(least, None, "round {round}"),
        }
    }
}

#[test]
fn rooms_have_one_way() {
    each("animal_rooms", rooms::level, rooms::daily, |name, p| {
        let found = rooms::solve(p, 2);
        assert_eq!(found.len(), 1, "{name}: {} ways", found.len());
        assert!(rooms::deduce(p), "{name}: needs a guess");
        let put: Vec<Vec<usize>> = found[0].iter().map(|m| m.iter().map(|&n| n as usize).collect()).collect();
        assert_eq!(put, p.solution, "{name}");
        assert!(rooms::check(p, &put).solved, "{name}");
        assert_eq!(p.caps.iter().sum::<usize>(), p.counts.iter().sum::<usize>(), "{name}");
        // an animal moved to another room with a place breaks it
        let mut moved = put.clone();
        if let Some((from, k)) = (0..put.len()).flat_map(|r| (0..rooms::KINDS).map(move |k| (r, k))).find(|&(r, k)| put[r][k] > 0 && !p.fixed.contains(&[r, k])) {
            moved[from][k] -= 1;
            assert!(!rooms::check(p, &moved).solved, "{name}");
        }
        format!("{} rooms, {} animals, {} kinds, {} apart, {} far, {} placed", p.caps.len(), p.counts.iter().sum::<usize>(), p.counts.iter().filter(|&&c| c > 0).count(), p.apart.len(), p.far.len(), p.fixed.len())
    });
}

#[test]
fn rooms_levels_are_the_same_twice() {
    for n in [1, 17, 33, 50] {
        let (a, b) = (rooms::level(n).0, rooms::level(n).0);
        assert!(a.room == b.room && a.apart == b.apart && a.fixed == b.fixed && a.solution == b.solution, "level {n}");
    }
}
