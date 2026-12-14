//! Tube Sort: tubes of 4 layers; pour the top colour (all its touching layers that fit) onto an
//! empty tube or the same colour, until every tube is one colour or empty. The same rules as the
//! server's `apps/api/app/games/tube_sort/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use std::collections::HashSet;

pub const CAPACITY: usize = 4;
const SPARE: usize = 2; // empty tubes dealt with the full ones
const DEALS: usize = 50; // random deals tried for a level
const DEAL_STATES: usize = 20_000; // positions the solver looks at for one deal
const LEVEL_STATES: usize = 100_000; // for all of a level's deals: then the scramble
const SCRAMBLE_STEPS: usize = 400;

/// A tube lists its layers from the bottom.
pub type Tubes = Vec<Vec<u8>>;
pub type Pour = [usize; 2];

fn top_run(tube: &[u8]) -> usize {
    let top = tube[tube.len() - 1];
    tube.iter().rev().take_while(|&&c| c == top).count()
}

/// How many layers a pour from tube `a` to tube `b` moves (0: not allowed).
pub fn pour_count(tubes: &Tubes, a: usize, b: usize) -> usize {
    pour_count_in(tubes, CAPACITY, a, b)
}

/// As `pour_count`, for tubes holding `cap` layers.
pub fn pour_count_in(tubes: &Tubes, cap: usize, a: usize, b: usize) -> usize {
    if a == b || a >= tubes.len() || b >= tubes.len() {
        return 0;
    }
    let (src, dst) = (&tubes[a], &tubes[b]);
    if src.is_empty() || dst.len() >= cap || dst.last().is_some_and(|c| Some(c) != src.last()) {
        return 0;
    }
    top_run(src).min(cap - dst.len())
}

/// The tubes after pouring `a` into `b`, or None when it isn't allowed.
pub fn pour(tubes: &Tubes, a: usize, b: usize) -> Option<Tubes> {
    pour_in(tubes, CAPACITY, a, b)
}

/// As `pour`, for tubes holding `cap` layers.
pub fn pour_in(tubes: &Tubes, cap: usize, a: usize, b: usize) -> Option<Tubes> {
    let k = pour_count_in(tubes, cap, a, b);
    if k == 0 {
        return None;
    }
    let mut out = tubes.clone();
    let at = out[a].len() - k;
    let moved = out[a].split_off(at);
    out[b].extend(moved);
    Some(out)
}

fn one_colour(tube: &[u8], cap: usize) -> bool {
    tube.len() == cap && tube.iter().all(|&c| c == tube[0])
}

pub fn is_sorted(tubes: &Tubes) -> bool {
    is_sorted_in(tubes, CAPACITY)
}

/// As `is_sorted`, for tubes holding `cap` layers.
pub fn is_sorted_in(tubes: &Tubes, cap: usize) -> bool {
    tubes.iter().all(|t| t.is_empty() || one_colour(t, cap))
}

fn key(tubes: &Tubes) -> Tubes {
    let mut k = tubes.clone();
    k.sort();
    k
}

/// The allowed pours from one position, in the server's order, walked one at a time (a
/// one-colour tube into an empty one changes nothing: left out).
struct Pours {
    tubes: Tubes,
    cap: usize,
    next: usize,
}

impl Pours {
    fn new(tubes: Tubes, cap: usize) -> Self {
        Pours {
            tubes,
            cap,
            next: 0,
        }
    }

    fn step(&mut self) -> Option<(usize, usize, Tubes)> {
        let n = self.tubes.len();
        while self.next < n * n {
            let (a, b) = (self.next / n, self.next % n);
            self.next += 1;
            let src = &self.tubes[a];
            if self.tubes[b].is_empty() && !src.is_empty() && src.iter().all(|&c| c == src[0]) {
                continue;
            }
            if let Some(after) = pour_in(&self.tubes, self.cap, a, b) {
                return Some((a, b, after));
            }
        }
        None
    }
}

/// Depth-first search with memory: the pours that sort the tubes (None if not found within
/// `budget` positions) and the positions looked at.
pub fn solve(tubes: &Tubes, budget: usize) -> (Option<Vec<Pour>>, usize) {
    solve_in(tubes, CAPACITY, budget)
}

/// As `solve`, for tubes holding `cap` layers.
pub fn solve_in(tubes: &Tubes, cap: usize, budget: usize) -> (Option<Vec<Pour>>, usize) {
    if is_sorted_in(tubes, cap) {
        return (Some(vec![]), 0);
    }
    let mut seen = HashSet::from([key(tubes)]);
    let mut used = 1;
    let mut stack = vec![Pours::new(tubes.clone(), cap)];
    let mut path: Vec<Pour> = vec![];
    while let Some(frame) = stack.last_mut() {
        let Some((a, b, after)) = frame.step() else {
            stack.pop();
            path.pop();
            continue;
        };
        if is_sorted_in(&after, cap) {
            path.push([a, b]);
            return (Some(path), used);
        }
        let k = key(&after);
        if seen.contains(&k) {
            continue;
        }
        if used >= budget {
            return (None, used);
        }
        used += 1;
        seen.insert(k);
        path.push([a, b]);
        stack.push(Pours::new(after, cap));
    }
    (None, used)
}

/// Tubes mixed by moves back from the sorted ones, each the exact undoing of a pour: the deal and
/// the pours that sort it.
fn scramble(rng: &mut Rng, colors: usize, cap: usize) -> (Tubes, Vec<Pour>) {
    let mut tubes: Tubes = (0..colors).map(|c| vec![c as u8; cap]).collect();
    tubes.extend((0..SPARE).map(|_| vec![]));
    let mut undone: Vec<Pour> = vec![];
    for _ in 0..SCRAMBLE_STEPS {
        let mut backs = vec![];
        for (b, dst) in tubes.iter().enumerate() {
            if dst.is_empty() {
                continue;
            }
            let run = top_run(dst);
            for (a, src) in tubes.iter().enumerate() {
                if a == b || src.len() >= cap || src.last() == dst.last() {
                    continue;
                }
                // `a` → `b` must pour exactly `j` back: b keeps its colour on top, or empties.
                for j in 1..=(cap - src.len()).min(run) {
                    if j < run || j == dst.len() {
                        backs.push((a, b, j));
                    }
                }
            }
        }
        if backs.is_empty() {
            break;
        }
        let (a, b, j) = backs[rng.below(backs.len())];
        let at = tubes[b].len() - j;
        let moved = tubes[b].split_off(at);
        tubes[a].extend(moved);
        undone.push([a, b]);
    }
    undone.reverse();
    (tubes, undone)
}

/// A level: a random deal of `colors` full tubes and two empty ones that the solver sorts (none
/// dealt sorted), within the budgets; else a scramble. Also returns the solver's pours.
pub fn make_level(rng: &mut Rng, colors: usize) -> (Tubes, Vec<Pour>) {
    make_level_in(rng, colors, CAPACITY)
}

/// As `make_level`, for tubes holding `cap` layers.
pub fn make_level_in(rng: &mut Rng, colors: usize, cap: usize) -> (Tubes, Vec<Pour>) {
    let mut budget = LEVEL_STATES;
    for _ in 0..DEALS {
        let mut layers: Vec<u8> = (0..colors * cap).map(|i| (i % colors) as u8).collect();
        rng.shuffle(&mut layers);
        let mut tubes: Tubes = layers.chunks(cap).map(|c| c.to_vec()).collect();
        tubes.extend((0..SPARE).map(|_| vec![]));
        if tubes.iter().any(|t| one_colour(t, cap)) {
            continue;
        }
        let (solution, used) = solve_in(&tubes, cap, DEAL_STATES.min(budget));
        if let Some(solution) = solution {
            return (tubes, solution);
        }
        budget = budget.saturating_sub(used);
        if budget == 0 {
            break;
        }
    }
    scramble(rng, colors, cap)
}

/// The tubes after these pours from the deal, or None when one isn't allowed.
pub fn replay(tubes: &Tubes, pours: &[Pour]) -> Option<Tubes> {
    pours
        .iter()
        .try_fold(tubes.clone(), |now, &[a, b]| pour(&now, a, b))
}

// ---------------------------------------------------------------- Pocket Puzzles levels

/// Colours dealt at a level (from 1): more as the levels climb, 3 to 7.
pub fn level_colors(level: u32) -> usize {
    match level {
        0..=3 => 3,
        4..=10 => 4,
        11..=20 => 5,
        21..=35 => 6,
        _ => 7,
    }
}

/// A level's deal and its par: the pours the solver used to sort it.
pub fn level(level: u32) -> (Tubes, usize) {
    let mut rng = Rng::for_level("tube_sort", level);
    let (tubes, solution) = make_level(&mut rng, level_colors(level));
    (tubes, solution.len())
}

/// The daily puzzle for a day (days since 1970): its deal and par, the same on every phone.
pub fn daily(day: u32, colors: usize) -> (Tubes, usize) {
    let mut rng = Rng::for_level("tube_sort.daily", day);
    let (tubes, solution) = make_level(&mut rng, colors.clamp(3, 7));
    (tubes, solution.len())
}

/// Stars for a level sorted in `pours`: 3 at par or better, 2 within half again, else 1.
pub fn stars(par: usize, pours: usize) -> u8 {
    if pours <= par {
        3
    } else if pours * 2 <= par * 3 {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past the budgets a level is a scramble back from the sorted tubes: never dealt sorted, and
    /// the pours it returns sort it.
    #[test]
    fn a_scramble_is_unsorted_and_its_pours_sort_it() {
        for colors in [2, 4, 7] {
            for seed in 0..10 {
                let (tubes, solution) = scramble(&mut Rng::new(seed), colors, CAPACITY);
                assert!(!is_sorted(&tubes), "colors={colors} seed={seed}");
                assert!(replay(&tubes, &solution).is_some_and(|t| is_sorted(&t)));
            }
        }
    }

    #[test]
    fn the_solver_stops_at_its_budget() {
        let (tubes, _) = make_level(&mut Rng::new(3), 6);
        assert_eq!(solve(&tubes, 2), (None, 2));
    }
}
