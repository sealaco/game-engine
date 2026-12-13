//! Nut Sort: bolts holding stacked coloured nuts; move the top nuts of one colour (as many as fit)
//! onto an empty bolt or the same colour, until every bolt holds one colour or nothing. Tube
//! Sort's rules with taller bolts and more colours; its deal and solver.

use crate::rng::Rng;
use crate::tube_sort;

/// A bolt lists its nuts from the bottom.
pub type Bolts = Vec<Vec<u8>>;

/// The bolts after moving the top nuts of `a` onto `b`, or None when it isn't allowed.
pub fn move_nuts(bolts: &Bolts, capacity: usize, a: usize, b: usize) -> Option<Bolts> {
    tube_sort::pour_in(bolts, capacity, a, b)
}

pub fn is_sorted(bolts: &Bolts, capacity: usize) -> bool {
    tube_sort::is_sorted_in(bolts, capacity)
}

/// The moves that sort the bolts (None if not found within `budget` positions).
pub fn solve(bolts: &Bolts, capacity: usize, budget: usize) -> Option<Vec<[usize; 2]>> {
    tube_sort::solve_in(bolts, capacity, budget).0
}

/// A level's (colours, nuts per bolt), from 1: more colours, then taller bolts.
pub fn level_row(level: u32) -> (usize, usize) {
    match level {
        0..=3 => (3, 4),
        4..=8 => (4, 4),
        9..=14 => (5, 4),
        15..=20 => (6, 4),
        21..=25 => (7, 4),
        26..=31 => (6, 5),
        32..=37 => (7, 5),
        38..=44 => (8, 5),
        _ => (9, 5),
    }
}

fn make(rng: &mut Rng, like: u32) -> (Bolts, usize, usize) {
    let (colors, capacity) = level_row(like);
    let (bolts, solution) = tube_sort::make_level_in(rng, colors, capacity);
    (bolts, capacity, solution.len())
}

/// A level's bolts, nuts per bolt, and par: the moves the solver used.
pub fn level(level: u32) -> (Bolts, usize, usize) {
    make(&mut Rng::for_level("nut_sort", level), level)
}

/// The daily puzzle (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> (Bolts, usize, usize) {
    make(&mut Rng::for_level("nut_sort.daily", day), like)
}

/// Stars for a level sorted in `moves`: as Tube Sort's.
pub fn stars(par: usize, moves: usize) -> u8 {
    tube_sort::stars(par, moves)
}
