//! Lighthouses: every level is the same twice, has exactly one answer (found by search, not by the logic that made it), logic finishes
//! it within its grade, and the hint leads to the answer.

use game_engine::lighthouses::{self as lh, Puzzle};
use std::time::Instant;

fn good(level: u32, p: &Puzzle) {
    let name = format!("level {level}");
    assert_eq!(lh::solutions(p, 2), vec![p.solution.clone()], "{name}: not exactly one answer");
    let c = |dirs: &[u8]| lh::check(p.w, p.h, &p.rocks, &p.towers, &p.ships, &p.houses, dirs);
    assert!(c(&p.solution).solved, "{name}");
    assert!(!c(&p.start).solved && p.start.iter().zip(&p.solution).all(|(a, b)| a != b), "{name}: starts solved or half right");
    assert!(p.grade <= lh::MAX_GRADE, "{name}");
    // nothing stands on a rock, a lighthouse or another thing
    let mut spots: Vec<usize> = [&p.rocks, &p.towers, &p.ships, &p.houses].into_iter().flatten().copied().collect();
    let n = spots.len();
    spots.sort_unstable();
    spots.dedup();
    assert_eq!(spots.len(), n, "{name}: two things in one cell");
    assert!(spots.iter().all(|&s| s < p.w * p.h), "{name}");
    // the hint, taken again and again, settles every lighthouse in at most that many steps
    let mut dirs = p.start.clone();
    for _ in 0..p.towers.len() {
        match lh::hint(p, &dirs) {
            Some(fix) => {
                assert!(!fix.cells.is_empty(), "{name}: a hint with no reason");
                assert_eq!(fix.dir, p.solution[fix.tower], "{name}: the hint is wrong");
                dirs[fix.tower] = fix.dir;
            }
            None => break,
        }
    }
    assert_eq!(dirs, p.solution, "{name}: the hint did not finish");
}

#[test]
fn levels_are_one_answer_by_logic() {
    let clock = Instant::now();
    let mut grades = [0usize; 2];
    let (mut alone, mut all) = (0, 0);
    for level in 1..=100 {
        let (p, par_s) = lh::level(level);
        let (again, _) = lh::level(level);
        assert_eq!((&p.rocks, &p.towers, &p.ships, &p.houses, &p.solution, &p.start), (&again.rocks, &again.towers, &again.ships, &again.houses, &again.solution, &again.start), "level {level} changes");
        assert!(par_s > 0);
        good(level, &p);
        grades[p.grade as usize] += 1;
        if level >= 30 {
            alone += lh::lone(&p);
            all += p.towers.len();
        }
    }
    println!("grades 0/1: {grades:?}, one clue settles {alone} of {all} lighthouses from level 30, {:?}", clock.elapsed());
    // the thinking: past the first levels, lighthouses are settled by clues put together, hardly ever by a ship only they can reach
    assert!(alone * 5 < all, "{alone} of {all} lighthouses are settled by one clue");
    assert!(grades[0] > 20 && grades[1] > 40, "easy levels and ones that need the dearer rule: {grades:?}");
}

#[test]
fn a_beam_stops_at_rocks_and_lighthouses() {
    // 5 × 1: lighthouse at 0, rock at 3, lighthouse at 4
    let c = lh::check(5, 1, &[3], &[0, 4], &[1, 2], &[], &[2, 6]);
    assert_eq!(c.beams, vec![vec![1, 2], vec![]]);
    assert!(c.solved);
    // a house in the beam's way spoils it
    let c = lh::check(5, 1, &[3], &[0, 4], &[1], &[2], &[2, 6]);
    assert!(!c.solved && c.houses_lit == vec![true]);
}
