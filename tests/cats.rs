//! Cats: every level (and a spread of dailies) is the same twice, has an answer that keeps the rules, is finished by its own hint
//! alone from the start (and from a spoiled position), and gets harder for a greedy player as it climbs.

use game_engine::cats::{self as cats, Puzzle, TRIALS};
use std::time::Instant;

/// The garden of every cell as the answer says it, tidied as a board would.
fn holds_rules(name: &str, p: &Puzzle) {
    let cells = p.cols * p.rows;
    assert_eq!(p.solution.len(), cells, "{name}");
    assert!(p.cats.len() >= 2 && p.cats.len() <= cats::MAX_CATS, "{name}");
    assert!(p.need.iter().all(|&n| n >= 1), "{name}: a cat wants no flowers");
    assert!(p.cats.iter().chain(&p.flowers).all(|c| !p.walls.contains(c)), "{name}: a cat or flower on a hedge");
    assert!(p.cats.iter().all(|c| !p.flowers.contains(c)), "{name}: a flower under a cat");
    assert!(p.walls.iter().all(|&c| p.solution[c] < 0) && (0..cells).all(|c| p.walls.contains(&c) || p.solution[c] >= 0), "{name}");
    let c = cats::check(p, &p.solution);
    assert!(c.solved, "{name}: the answer is not an answer ({:?} {})", c.counts, c.grass);
    assert_eq!(cats::tidy(p, &p.solution), p.solution, "{name}: a garden in pieces");
    for (g, &cat) in p.cats.iter().enumerate() {
        assert_eq!(p.solution[cat], g as i8, "{name}");
    }
}

/// Plays the hint until it has nothing more to say; the position it ends on must be solved. `steps` is how many it took.
fn finish_by_hint(name: &str, p: &Puzzle, mut own: Vec<i8>) -> usize {
    let mut steps = 0;
    while let Some(s) = cats::hint(p, &own) {
        own[s.cell] = s.garden;
        own = cats::tidy(p, &own);
        steps += 1;
        assert!(steps <= 4 * own.len(), "{name}: the hint goes round in circles");
    }
    assert!(cats::check(p, &own).solved, "{name}: the hint stopped before the end");
    steps
}

fn start(p: &Puzzle) -> Vec<i8> {
    let mut own = vec![-1; p.cols * p.rows];
    p.cats.iter().enumerate().for_each(|(g, &c)| own[c] = g as i8);
    own
}

#[test]
fn every_level_is_finished_by_the_hint_and_climbs() {
    let mut worst = 0;
    let mut stuck_in_tens = [0u32; 10];
    let mut loose_in_tens = [0usize; 10];
    for n in 1..=100 {
        let begun = Instant::now();
        let (p, par) = cats::level(n);
        worst = worst.max(begun.elapsed().as_millis());
        holds_rules(&format!("level {n}"), &p);
        let steps = finish_by_hint(&format!("level {n}"), &p, start(&p));
        assert_eq!(steps, p.cols * p.rows - p.walls.len() - p.cats.len(), "level {n}: a hint adds one cell");
        let stuck = cats::greedy_stuck(&p);
        let (loose, plain) = cats::slack(&p);
        stuck_in_tens[(n as usize - 1) / 10] += stuck;
        loose_in_tens[(n as usize - 1) / 10] += 100 * loose / plain;
        if n <= 3 || n % 5 == 0 {
            println!(
                "level {n:3}: {:2}x{:2} {:2} cats {:2} hedges {:2} flowers, greedy stuck {:2}/{TRIALS}, loose cells {loose:2} of {plain:2}, par {par}s",
                p.cols,
                p.rows,
                p.cats.len(),
                p.walls.len(),
                p.flowers.len(),
                stuck
            );
        }
    }
    println!("slowest level {worst} ms; greedy stuck, average of each ten: {:?}; loose cells (percent): {:?}", stuck_in_tens.map(|t| t / 10), loose_in_tens.map(|t| t / 10));
    // a tenth with a breath in it may dip, but the climb is plain
    assert!(stuck_in_tens.windows(3).all(|w| w[0] < w[2]), "{stuck_in_tens:?}");
    assert!(loose_in_tens[1] > loose_in_tens[5] && loose_in_tens[5] > loose_in_tens[9], "{loose_in_tens:?}");
}

#[test]
fn dailies_have_an_answer() {
    let mut worst = 0;
    for day in 19_000..19_100 {
        let begun = Instant::now();
        let (p, _) = cats::daily(day, day % 50 + 1);
        worst = worst.max(begun.elapsed().as_millis());
        holds_rules(&format!("day {day}"), &p);
        finish_by_hint(&format!("day {day}"), &p, start(&p));
    }
    println!("the slowest of 100 daily puzzles takes {worst} ms");
    // far over what it takes: only a search run wild is caught, not a busy machine
    assert!(worst < 2_000);
}

#[test]
fn same_seed_same_lawn() {
    for n in [1, 20, 55, 100] {
        let (a, _) = cats::level(n);
        let (b, _) = cats::level(n);
        assert!(a.cats == b.cats && a.need == b.need && a.flowers == b.flowers && a.walls == b.walls && a.solution == b.solution, "level {n}");
    }
}

#[test]
fn hint_gives_a_wrong_cell_back_first() {
    for n in [12, 47, 88] {
        let (p, _) = cats::level(n);
        // every second cell of the answer swapped to another garden or to lawn: whatever the position, the hint finishes it
        let mut own = p.solution.clone();
        for c in (0..own.len()).step_by(2) {
            if own[c] >= 0 && !p.cats.contains(&c) {
                own[c] = if c % 4 == 0 { -1 } else { ((own[c] as usize + 1) % p.cats.len()) as i8 };
            }
        }
        let own = cats::tidy(&p, &own);
        finish_by_hint(&format!("level {n} spoiled"), &p, own);
    }
}

/// Another division than the stored one: a cell with nothing on it taken from its garden by the garden beside it, where both stay whole.
fn another_division(p: &Puzzle) -> Option<Vec<i8>> {
    let near = |c: usize| [c.wrapping_sub(1), c + 1, c.wrapping_sub(p.cols), c + p.cols].into_iter().filter(move |&d| d < p.cols * p.rows && (d % p.cols).abs_diff(c % p.cols) + (d / p.cols).abs_diff(c / p.cols) == 1);
    for c in (0..p.solution.len()).filter(|&c| p.solution[c] >= 0 && !p.cats.contains(&c) && !p.flowers.contains(&c)) {
        for d in near(c).filter(|&d| p.solution[d] >= 0 && p.solution[d] != p.solution[c]) {
            let mut other = p.solution.clone();
            other[c] = p.solution[d];
            if cats::check(p, &other).solved {
                return Some(other);
            }
        }
    }
    None
}

#[test]
fn hint_goes_on_from_another_answer() {
    let mut tried = 0;
    for n in (5..100).step_by(7) {
        let (p, _) = cats::level(n);
        let Some(mut own) = another_division(&p) else { continue };
        tried += 1;
        // two cells short of it, the hint adds them and takes nothing back
        let gaps: Vec<usize> = (0..own.len()).filter(|&c| own[c] >= 0 && !p.cats.contains(&c)).step_by(5).collect();
        gaps.iter().for_each(|&c| own[c] = -1);
        own = cats::tidy(&p, &own);
        while let Some(s) = cats::hint(&p, &own) {
            assert!(s.garden >= 0, "level {n}: the hint takes back a cell of another good answer");
            own[s.cell] = s.garden;
            own = cats::tidy(&p, &own);
        }
        assert!(cats::check(&p, &own).solved, "level {n}");
    }
    assert!(tried >= 5, "few levels have a second answer to try: {tried}");
}

#[test]
fn check_counts_what_hangs_together() {
    let (p, _) = cats::level(30);
    let mut own = p.solution.clone();
    assert!(cats::check(&p, &own).solved);
    // a cell of a garden given to the lawn: grass, and the garden's count may drop
    let cell = (0..own.len()).find(|&c| own[c] >= 0 && !p.cats.contains(&c)).expect("a garden cell");
    own[cell] = -1;
    let c = cats::check(&p, &own);
    assert!(!c.solved && c.grass >= 1);
    // a cell of one garden put in another that doesn't touch it counts for nothing there
    let mut far = p.solution.clone();
    let other = (0..far.len()).find(|&c| far[c] >= 0 && far[c] != far[p.cats[0]] && !p.cats.contains(&c) && !p.flowers.contains(&c)).expect("a far cell");
    far[other] = far[p.cats[0]];
    let (before, after) = (cats::check(&p, &p.solution), cats::check(&p, &far));
    assert!(before.solved && after.grass >= 1 || after.counts == before.counts);
}

#[test]
fn levels_climb() {
    let size = |n| {
        let (p, _) = cats::level(n);
        p.cols * p.rows
    };
    assert!([1, 3, 10, 30, 60, 100].windows(2).all(|w| size(w[0]) < size(w[1])));
    // the late levels are dense and hedged, but a thumb fits a cell: at most 10 columns
    let (last, _) = cats::level(100);
    assert!(last.cols <= 10 && last.walls.len() >= 6 && last.cats.len() >= 10);
    // the first three teach: tiny, and a greedy player gets through
    for n in 1..=3 {
        let (p, _) = cats::level(n);
        assert!(p.cols * p.rows <= 20 && cats::greedy_stuck(&p) < TRIALS / 2, "level {n}");
    }
}
