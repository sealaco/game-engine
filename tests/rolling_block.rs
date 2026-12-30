//! Rolling Block: the tipping rules on a small floor, and every level: the same twice, a fewest of moves found again here by a
//! plain search over the public `step`, ideas brought in on their levels, and the hint leading home along a shortest way.

use game_engine::rolling_block::{self as rb, Fall, Puzzle, State};
use std::collections::HashSet;
use std::time::Instant;

/// A floor from rows of letters: `.` stone, `#` gap, `w` weak, `o` the hole, `S` the start (stone), `p` a soft plate and `h`
/// a heavy one of group 0, `b` a bridge tile of group 0 (down at the start).
fn floor(rows: &[&str]) -> Puzzle {
    let (cols, n) = (rows[0].len(), rows.len() * rows[0].len());
    let mut p = Puzzle { cols, rows: rows.len(), cells: vec![rb::GAP; n], group: vec![0; n], start: 0, goal: 0, up: 0, best: 0 };
    for (c, ch) in rows.concat().chars().enumerate() {
        p.cells[c] = match ch {
            '#' => rb::GAP,
            'w' => rb::WEAK,
            'o' => rb::GOAL,
            'p' => rb::SOFT,
            'h' => rb::HEAVY,
            'b' => rb::BRIDGE,
            _ => rb::STONE,
        };
        match ch {
            'S' => p.start = c,
            'o' => p.goal = c,
            _ => {}
        }
    }
    p
}

fn at(s: &State) -> (i32, i32, u8) {
    (s.x, s.y, s.o)
}

#[test]
fn tipping_falling_weak_tiles_and_plates() {
    let p = floor(&["S....o", "......"]);
    let s = p.first();
    // standing, a tip right lies over two tiles; tipping on lies it up again two tiles further
    let lying = rb::step(&p, &s, 1);
    assert_eq!((at(&lying.to), lying.fall), ((1, 0, rb::LIE_X), None));
    let up = rb::step(&p, &lying.to, 1);
    assert_eq!(at(&up.to), (3, 0, rb::STAND));
    // lying across, it rolls sideways one tile, still lying
    assert_eq!(at(&rb::step(&p, &lying.to, 2).to), (1, 1, rb::LIE_X));
    // off the edge it falls, and the step says where it tried to lie
    let off = rb::step(&p, &s, 0);
    assert_eq!(off.fall, Some(Fall::Off));
    assert_eq!(at(&off.to), (0, -2, rb::LIE_Y));
    // a weak tile holds a lying block, not a standing one
    let w = floor(&["S..w", "...."]);
    assert_eq!(rb::step(&w, &rb::step(&w, &w.first(), 1).to, 1).fall, Some(Fall::Weak));
    assert_eq!(rb::step(&w, &w.first(), 1).fall, None);
    // a plate raises the bridge when the block lies on it; a heavy one only when it stands
    let b = floor(&["Sp.b", "...."]);
    let on = rb::step(&b, &b.first(), 1);
    assert_eq!(on.to.mask, 1);
    assert_eq!(rb::step(&b, &b.first(), 0).fall, Some(Fall::Off));
    let h = floor(&["Sh.b", "...."]);
    assert_eq!(rb::step(&h, &h.first(), 1).to.mask, 0);
    let stood = rb::step(&h, &State { x: 1, y: 0, o: rb::LIE_X, mask: 0 }, 1);
    assert_eq!(at(&stood.to), (3, 0, rb::STAND));
    // upright in the hole is the win
    assert!(rb::step(&p, &State { x: 3, y: 0, o: rb::LIE_X, mask: 0 }, 1).solved);
    // lying across the hole is not the win, and the hole holds a lying block
    let over = rb::step(&p, &State { x: 3, y: 0, o: rb::STAND, mask: 0 }, 1);
    assert_eq!((at(&over.to), over.fall, over.solved), ((4, 0, rb::LIE_X), None, false));
}

/// The fewest moves to stand in the hole, by a breadth-first search that only uses `step`.
fn fewest(p: &Puzzle) -> Option<u32> {
    let mut seen = HashSet::from([(p.first().x, p.first().y, p.first().o, p.first().mask)]);
    let mut now = vec![p.first()];
    for depth in 0.. {
        let mut next = vec![];
        for s in &now {
            for dir in 0..4 {
                let m = rb::step(p, s, dir);
                if m.solved {
                    return Some(depth + 1);
                }
                if m.fall.is_none() && seen.insert((m.to.x, m.to.y, m.to.o, m.to.mask)) {
                    next.push(m.to);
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
fn levels_are_proven_and_bring_ideas_in_on_their_levels() {
    let mut slowest = (0.0_f64, 0);
    let mut pars = vec![];
    for n in 1..=100 {
        let t = Instant::now();
        let p = rb::level(n);
        if t.elapsed().as_secs_f64() > slowest.0 {
            slowest = (t.elapsed().as_secs_f64(), n);
        }
        let again = rb::level(n);
        assert!(p.cells == again.cells && p.group == again.group && p.start == again.start && p.goal == again.goal && p.up == again.up, "level {n} differs the second time");
        assert!(p.best >= 3, "level {n}: {} moves", p.best);
        assert_eq!(fewest(&p), Some(p.best), "level {n}: its fewest moves");
        let has = |k: u8| p.cells.contains(&k);
        // an idea comes in on its level (and none before)
        let plates = |g: u8| p.cells.iter().zip(&p.group).any(|(c, &k)| [rb::SOFT, rb::HEAVY].contains(c) && k == g);
        assert!(n >= 15 || !has(rb::WEAK), "level {n}: weak tiles too early");
        assert!(n >= 35 || !plates(0), "level {n}: plates too early");
        assert!(n >= 60 || !has(rb::HEAVY), "level {n}: heavy plate too early");
        assert!(n >= 80 || !plates(1), "level {n}: a second group too early");
        assert!(n != 15 || has(rb::WEAK), "level 15 brings weak tiles in");
        assert!(n != 35 || plates(0), "level 35 brings plates in");
        assert!(n != 60 || has(rb::HEAVY), "level 60 brings the heavy plate in");
        assert!(n != 80 || plates(1), "level 80 brings a second group in");
        if [15, 35, 60, 80].contains(&n) {
            assert!(p.best <= 7, "level {n} brings an idea in with {} moves", p.best);
        }
        // the hint walks a shortest way home
        let (mut s, mut moves) = (p.first(), 0);
        while let Some(dir) = rb::hint(&p, &s) {
            let m = rb::step(&p, &s, dir);
            assert!(m.fall.is_none(), "level {n}: the hint falls");
            s = m.to;
            moves += 1;
            if m.solved {
                break;
            }
        }
        assert_eq!(moves, p.best, "level {n}: the hint's way");
        pars.push(p.best);
    }
    println!("slowest level {slowest:?}; fewest moves by level: {pars:?}");
}
