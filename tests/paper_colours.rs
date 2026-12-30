//! Paper Colours: every level is the same twice and different from every other, takes the fewest taps it says (found again here
//! by a plain search over the public `tap`), has the obvious first tap wrong from level 25 on, and the hint leads along a
//! shortest way; a tap turns a whole group and joins its neighbours.

use game_engine::paper_colours::{self as paper, Puzzle};
use std::collections::HashSet;
use std::time::Instant;

/// Colours named in the order they first appear: the same sheet in other paper is the same.
fn canon(colours: &[u8]) -> Vec<u8> {
    let mut seen: Vec<u8> = vec![];
    colours
        .iter()
        .map(|c| {
            seen.iter().position(|s| s == c).unwrap_or_else(|| {
                seen.push(*c);
                seen.len() - 1
            }) as u8
        })
        .collect()
}

fn one_colour(c: &[u8]) -> bool {
    c.iter().all(|&x| x == c[0])
}

/// The fewest taps by breadth first over every area and colour; None when more than `room` sheets are met.
fn fewest(p: &Puzzle, room: usize) -> Option<u32> {
    let mut seen: HashSet<Vec<u8>> = HashSet::from([canon(&p.colours)]);
    let mut now = vec![p.colours.clone()];
    for depth in 0..=p.best {
        if now.iter().any(|c| one_colour(c)) {
            return Some(depth);
        }
        let mut next = vec![];
        for c in &now {
            for area in 0..c.len() {
                for colour in 0..p.palette {
                    if let Some(t) = paper::tap(&p.edges, c, p.palette, area, colour) {
                        if seen.insert(canon(&t.colours)) {
                            next.push(t.colours);
                        }
                    }
                }
            }
        }
        if seen.len() > room {
            return None;
        }
        now = next;
    }
    None
}

/// The cells of the group `area` is in.
fn group_cells(p: &Puzzle, colours: &[u8], area: usize) -> usize {
    let mut group = vec![area];
    let mut i = 0;
    while i < group.len() {
        let here = group[i] as u8;
        for e in p.edges.iter().filter(|e| e.contains(&here)) {
            let other = (e[0] + e[1] - here) as usize;
            if colours[other] == colours[area] && !group.contains(&other) {
                group.push(other);
            }
        }
        i += 1;
    }
    p.cells.iter().filter(|&&c| group.contains(&(c as usize))).count()
}

#[test]
fn levels_are_proven_unique_and_tricky() {
    let mut keys = HashSet::new();
    let (mut checked, mut slowest) = (0, (0.0_f64, 0));
    let mut firsts = vec![];
    for n in 1..=100 {
        let t = Instant::now();
        let p = paper::level(n);
        if t.elapsed().as_secs_f64() > slowest.0 {
            slowest = (t.elapsed().as_secs_f64(), n);
        }
        let again = paper::level(n);
        assert!(p.cells == again.cells && p.colours == again.colours && p.edges == again.edges, "level {n} differs the second time");
        assert!(p.best >= 2 && (2..=5).contains(&p.palette) && p.colours.len() <= paper::MAX_AREAS, "level {n}: its size");
        assert!(p.edges.iter().all(|e| p.colours[e[0] as usize] != p.colours[e[1] as usize]), "level {n}: two touching areas share a colour");
        assert!((0..p.palette).all(|c| p.colours.contains(&c)), "level {n}: a colour is unused");
        assert!(keys.insert((p.kind, p.cols, p.rows, p.cells.clone(), canon(&p.colours))), "level {n} is the same as an earlier one");
        assert_eq!(paper::fewest(&p.edges, &p.colours, p.palette), Some(p.best), "level {n}: its fewest taps");
        if let Some(found) = fewest(&p, 25_000) {
            assert_eq!(found, p.best, "level {n}: the plain search's fewest taps");
            checked += 1;
        }
        // the hint walks a shortest way
        let (mut colours, mut taps) = (p.colours.clone(), 0);
        while let Some(h) = paper::hint(&p.edges, &colours, p.palette) {
            let t = paper::tap(&p.edges, &colours, p.palette, h.area, h.colour).expect("the hint is a real tap");
            colours = t.colours;
            taps += 1;
            assert_eq!(paper::fewest(&p.edges, &colours, p.palette), Some(p.best - taps), "level {n}: the hint's tap {taps} is on a shortest way");
        }
        assert!(taps == p.best && one_colour(&colours), "level {n}: the hint's way ends with the sheet one colour");
        // from level 25 on, the tap that joins the most is not the start of a shortest way
        if n >= paper::TRICKY_FROM {
            let mut taps: Vec<(usize, usize, u8)> = vec![];
            for area in 0..p.colours.len() {
                for colour in 0..p.palette {
                    if let Some(t) = paper::tap(&p.edges, &p.colours, p.palette, area, colour) {
                        taps.push((group_cells(&p, &t.colours, area), area, colour));
                    }
                }
            }
            let most = taps.iter().map(|t| t.0).max().unwrap();
            for &(_, area, colour) in taps.iter().filter(|t| t.0 == most) {
                let after = paper::tap(&p.edges, &p.colours, p.palette, area, colour).unwrap().colours;
                assert!(1 + paper::fewest(&p.edges, &after, p.palette).unwrap() > p.best, "level {n}: the obvious tap starts a shortest way");
            }
        }
        firsts.push(p.best);
    }
    println!("slowest level {} took {:.2}s; {checked} of 100 checked by plain search", slowest.1, slowest.0);
    assert!(checked >= 50, "the plain search covered only {checked} levels");
    let mean = |a: &[u32]| a.iter().sum::<u32>() as f64 / a.len() as f64;
    assert!(mean(&firsts[..10]) < 2.5 && mean(&firsts[90..]) > 5.0, "levels get harder: {firsts:?}");
}

#[test]
fn a_tap_turns_the_whole_group_and_joins_neighbours() {
    // a chain of four areas: red, blue, red, green
    let edges = [[0, 1], [1, 2], [2, 3]];
    let t = paper::tap(&edges, &[0, 1, 0, 2], 3, 1, 0).unwrap();
    assert_eq!((t.colours.as_slice(), t.turned.as_slice(), t.solved), ([0, 0, 0, 2].as_slice(), [1].as_slice(), false));
    // the joined red area turns as one when tapped
    let t = paper::tap(&edges, &t.colours, 3, 0, 2).unwrap();
    assert!(t.solved && t.turned == [0, 1, 2]);
    // the colour it already has, a colour that isn't there, an area that isn't there
    assert!(paper::tap(&edges, &[0, 1, 0, 2], 3, 1, 1).is_none());
    assert!(paper::tap(&edges, &[0, 1, 0, 2], 3, 1, 3).is_none());
    assert!(paper::tap(&edges, &[0, 1, 0, 2], 3, 4, 0).is_none());
    // a sheet that is one colour needs nothing
    assert!(paper::hint(&edges, &[1, 1, 1, 1], 3).is_none());
    assert_eq!(paper::stars(5, 5), 3);
    assert_eq!(paper::stars(5, 7), 2);
    assert_eq!(paper::stars(5, 8), 1);
}
