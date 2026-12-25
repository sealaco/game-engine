//! Makes Mossgrid's Go puzzles: `cargo run --profile fast-test --example make_go -- 300 3600 > go.json`, that many for
//! each of 2 to 5 moves (and 10 of one move, to learn on), or as many as an hour finds. Positions come from random play; a puzzle is a white chain
//! Black takes in exactly that many moves with one first move that works, cleared of every stone it doesn't need.

use game_engine::go::{Board, Puzzle, Search, points};
use std::collections::HashSet;

const SIZE: u8 = 7;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as u32
    }
}

fn position(rng: &mut Rng) -> Board {
    let mut b = Board { size: SIZE, black: 0, white: 0, ko: None };
    let stones = 8 + rng.below(18);
    for turn in 0..stones {
        // beside a stone, straight or slanted, as in a fight
        let all = b.black | b.white;
        let near = b.beside(all) | b.beside(b.beside(all));
        let spots: Vec<u8> = points(if all == 0 { b.all() } else { near & b.empty() }).collect();
        if spots.is_empty() {
            break;
        }
        let at = spots[rng.below(spots.len() as u32) as usize];
        if let Some((next, _)) = b.play(at, turn % 2 == 0) {
            b = next;
        }
    }
    Board { ko: None, ..b }
}

/// The first moves that work, when `left` moves are the fewest and just one does.
fn only(b: Board, target: u8, left: u8) -> Option<u8> {
    let mut search = Search::default();
    if left > 1 && search.takes(b, target, left - 1) || !search.takes(b, target, left) {
        return None;
    }
    let mut works = points(b.empty()).filter(|&at| search.works(b, target, left, at));
    let first = works.next()?;
    works.next().is_none().then_some(first)
}

/// Every chain still has a liberty (taking stones away never leaves one without, but be sure).
fn sound(b: Board) -> bool {
    points(b.black | b.white).all(|k| b.liberties(b.chain(k)) != 0)
}

fn cleared(mut b: Board, target: u8, left: u8, rng: &mut Rng) -> (Board, u8) {
    let mut target = target;
    loop {
        let mut stones: Vec<u8> = points(b.black | b.white).collect();
        for i in (1..stones.len()).rev() {
            stones.swap(i, rng.below(i as u32 + 1) as usize);
        }
        let less = stones.into_iter().filter(|&k| k != target).find_map(|k| {
            let next = Board { black: b.black & !(1 << k), white: b.white & !(1 << k), ..b };
            (sound(next) && only(next, target, left).is_some()).then_some(next)
        });
        match less {
            Some(next) => b = next,
            None => break,
        }
    }
    target = points(b.chain(target)).next().unwrap();
    (b, target)
}

/// The same for a board turned or mirrored any way.
fn shape(b: Board, target: u8) -> (u64, u64, u64) {
    let n = SIZE;
    let turn = |set: u64, way: u8| {
        points(set).fold(0u64, |m, k| {
            let (mut r, mut c) = (k / n, k % n);
            if way & 1 != 0 { r = n - 1 - r }
            if way & 2 != 0 { c = n - 1 - c }
            if way & 4 != 0 { (r, c) = (c, r) }
            m | 1 << (r * n + c)
        })
    };
    (0..8).map(|w| (turn(b.black, w), turn(b.white, w), turn(b.chain(target), w))).min().unwrap()
}

/// How a first move works, so that every kind gets its share.
fn kind(b: Board, target: u8, first: u8) -> usize {
    let (after, taken) = b.play(first, true).unwrap();
    let own = after.liberties(after.chain(first)).count_ones();
    if taken != 0 {
        0 // takes stones around first
    } else if own == 1 {
        1 // gives a stone away (throw-in, snapback)
    } else if b.liberties(b.chain(target)) >> first & 1 == 0 {
        2 // from a distance (a net)
    } else {
        3 // from beside (ladders, squeezes)
    }
}

fn main() {
    let want: usize = std::env::args().nth(1).map_or(20, |n| n.parse().unwrap());
    let seconds: u64 = std::env::args().nth(2).map_or(60, |n| n.parse().unwrap());
    let start = std::time::Instant::now();
    let mut rng = Rng(20261225);
    let mut seen = HashSet::new();
    let mut sets: Vec<[Vec<(u32, Puzzle)>; 4]> = (0..6).map(|_| Default::default()).collect();
    let room = |sets: &Vec<[Vec<(u32, Puzzle)>; 4]>, left: usize| {
        let most = if left == 1 { 10 } else { want };
        sets[left].iter().map(Vec::len).sum::<usize>() < most
    };
    let mut tries = 0u64;
    while (1..=5).any(|l| room(&sets, l)) && start.elapsed().as_secs() < seconds {
        tries += 1;
        let b = position(&mut rng);
        // the longest ones take by far the most time to find: every fourth try looks for them
        let deepest = if tries % 4 == 0 { 5 } else { 4 };
        let mut left = b.white;
        while left != 0 {
            let target = left.trailing_zeros() as u8;
            left &= !b.chain(target);
            if b.liberties(b.chain(target)).count_ones() > 4 {
                continue;
            }
            let Some(moves) = Search::default().fewest(b, target, deepest) else { continue };
            if !room(&sets, moves as usize) || only(b, target, moves).is_none() {
                continue;
            }
            let (b, target) = cleared(b, target, moves, &mut rng);
            let first = only(b, target, moves).unwrap();
            let kind = kind(b, target, first);
            let most = if moves == 1 { 10 } else { want * 2 / 5 };
            if sets[moves as usize][kind].len() >= most || !seen.insert(shape(b, target)) {
                continue;
            }
            // harder: more stones, and more moves that look right (beside or near the target)
            let around = b.beside(b.chain(target));
            let near = (around | b.beside(around)) & b.empty();
            let hard = near.count_ones() + (b.black | b.white).count_ones() * 2;
            sets[moves as usize][kind].push((hard, Puzzle::of(b, target, moves)));
        }
        if tries % 2_000 == 0 {
            let sizes: Vec<_> = sets[1..].iter().map(|s| s.each_ref().map(Vec::len)).collect();
            eprintln!("{tries}: {sizes:?}");
        }
    }
    let list = |left: usize| {
        let mut all: Vec<_> = sets[left].iter().flatten().collect();
        all.sort_by_key(|(hard, _)| *hard);
        all.into_iter().map(|(_, p)| serde_json::json!([p.stones, p.target, p.left])).collect::<Vec<_>>()
    };
    let easy: Vec<_> = list(1).into_iter().chain(list(2)).collect();
    println!("{}", serde_json::json!({"easy": easy, "medium": list(3), "hard": list(4), "expert": list(5)}));
}
