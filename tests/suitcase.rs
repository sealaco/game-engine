//! Suitcase: every level has a packing that keeps the rules, the simple players fail at it as the level asks, a level
//! is the same twice, the hint's steps (from nothing, and after a wrong one) always lead to a full case.

use game_engine::suitcase::{self as sc, Put, Refusal};

#[test]
fn levels_are_packed_and_hard_for_the_simple_players() {
    for n in 1..=100 {
        let (p, _) = sc::level(n);
        let c = sc::check(&p, &p.solution);
        assert!(c.valid && c.solved, "level {n}: the made packing doesn't hold");
        if n > 3 {
            let found = sc::players(&p, u64::from(n));
            assert!(!found.biggest && !found.tray, "level {n}: a simple player packs it");
            assert!(found.random <= if n < 20 { 0.7 } else { 0.4 }, "level {n}: random drops pack it {}", found.random);
        }
    }
}

#[test]
fn a_level_is_the_same_twice() {
    for n in [1, 30, 100] {
        let (a, b) = (sc::level(n).0, sc::level(n).0);
        assert_eq!((a.w, a.h, &a.things, &a.solution), (b.w, b.h, &b.things, &b.solution), "level {n}");
    }
}

#[test]
fn the_rules_refuse_what_they_should() {
    // a 2 wide, 3 tall case with a teapot (2x2, fragile), a book (2x1, turns) and a vase (1x3, fragile, upright)
    let p = sc::Puzzle { w: 2, h: 3, things: vec![1, 4, 9], solution: vec![] };
    assert_eq!(sc::drop(&p, &[], 0, 0, 1), Err(Refusal::Beside));
    assert_eq!(sc::drop(&p, &[], 1, 1, 0), Err(Refusal::Turn));
    assert_eq!(sc::drop(&p, &[], 0, 0, 0), Ok(2));
    let book = [Put { thing: 0, turn: 0, x: 0, y: 2 }];
    assert_eq!(sc::drop(&p, &book, 0, 0, 0), Err(Refusal::Placed));
    // the teapot lands on the book; nothing may then go on the teapot
    let teapot = [book[0], Put { thing: 2, turn: 0, x: 0, y: 0 }];
    assert!(sc::check(&p, &teapot).valid);
    assert_eq!(sc::check(&p, &teapot).free, vec![false, true]);
    assert_eq!(sc::drop(&p, &[Put { thing: 2, turn: 0, x: 0, y: 0 }], 1, 0, 0), Err(Refusal::Lid));
    // a vase tall as the case fills a column; a thing dropped on the teapot rests on something fragile
    let tall = sc::Puzzle { w: 2, h: 4, things: vec![9, 1], solution: vec![] };
    let low = [Put { thing: 0, turn: 0, x: 0, y: 2 }];
    assert_eq!(sc::drop(&tall, &low, 1, 0, 0), Err(Refusal::Fragile));
}

#[test]
fn the_hint_leads_to_a_full_case_and_takes_back_a_wrong_move() {
    for n in [2, 12, 30, 60, 100] {
        let (p, _) = sc::level(n);
        let mut puts: Vec<Put> = vec![];
        // a wrong first move when there is one: a thing dropped as far left as it goes
        let wrong = (0..p.things.len()).find_map(|t| (0..p.w).find_map(|x| sc::drop(&p, &[], t, 0, x).ok().map(|y| Put { thing: t, turn: 0, x, y })).filter(|put| !p.solution.contains(put)));
        if let Some(put) = wrong {
            puts.push(put);
        }
        for _ in 0..=p.things.len() {
            let h = sc::hint(&p, &puts);
            if let Some(next) = h.next {
                assert_eq!(sc::drop(&p, &puts, next.thing, next.turn, next.x), Ok(next.y), "level {n}: the hint can't be dropped");
                puts.push(next);
            } else if let Some(t) = h.take {
                puts.retain(|u| u.thing != t);
            } else {
                break;
            }
        }
        assert!(sc::check(&p, &puts).solved, "level {n}: following the hint didn't pack the case");
    }
}
