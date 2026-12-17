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

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, Moved, Step, int_list, playing, refuse, serve};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One level of the day: its colours (a full tube each and two empty ones) and the seconds it
/// earns all its points within.
#[derive(Deserialize, Clone)]
pub struct Row {
    pub colors: usize,
    pub fast_s: u32,
}

/// La Promo's settings that make a day (its points and clock stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub levels: Vec<Row>,
}

impl Default for Settings {
    fn default() -> Self {
        let row = |colors, fast_s| Row { colors, fast_s };
        Settings {
            levels: vec![row(4, 20), row(5, 30), row(6, 40)],
        }
    }
}

/// A level of the day, as La Promo's content has it.
#[derive(Serialize, Deserialize)]
pub struct DayLevel {
    pub colors: usize,
    pub fast_s: u32,
    pub tubes: Tubes,
    pub solution: Vec<Pour>,
}

/// The day: its levels, played one after the other.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub levels: Vec<DayLevel>,
}

/// A level sorted: where it was, and the milliseconds from when it was served.
#[derive(Serialize, Deserialize, Clone)]
pub struct Done {
    pub level: usize,
    pub ms: i64,
}

/// The level on screen, when it was served and the levels sorted.
#[derive(Serialize, Deserialize)]
pub struct State {
    pub level: usize,
    pub since_ms: i64,
    pub done: Vec<Done>,
    pub finished: bool,
}

pub struct TubeSort;

/// The level at `index` as the app sees it (no solution), None past the last.
fn served(day: &Day, index: usize) -> Option<Value> {
    day.levels
        .get(index)
        .map(|l| json!({"level": index, "tubes": l.tubes}))
}

const MAX_POURS: usize = 1_000;

/// The pours of a move: `[from, to]` each, at most 1,000 (La Promo's `_pour_list`).
fn pour_list(value: Option<&Value>, tubes: usize) -> Option<Vec<Pour>> {
    let list = value?.as_array()?;
    if list.len() > MAX_POURS || tubes == 0 {
        return None;
    }
    list.iter()
        .map(|p| {
            let pair = int_list(p, 0, tubes as i64 - 1, 2)?;
            (pair.len() == 2).then(|| [pair[0] as usize, pair[1] as usize])
        })
        .collect()
}

impl Game for TubeSort {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if s.levels.is_empty()
            || s.levels.len() > 5
            || s.levels
                .iter()
                .any(|r| !(2..=7).contains(&r.colors) || !(1..=600).contains(&r.fast_s))
        {
            return Err("1 to 5 levels of 2 to 7 colours, each with 1 to 600 seconds".into());
        }
        let mut rng = Rng::new(seed);
        let levels = s
            .levels
            .iter()
            .map(|r| {
                let (tubes, solution) = make_level(&mut rng, r.colors);
                DayLevel {
                    colors: r.colors,
                    fast_s: r.fast_s,
                    tubes,
                    solution,
                }
            })
            .collect();
        Ok(Day { levels })
    }

    fn fits(day: &Day, state: Option<&State>) -> bool {
        !day.levels.is_empty()
            && day.levels.iter().all(|l| {
                !l.tubes.is_empty()
                    && l.tubes.len() <= 12
                    && l.tubes.iter().all(|t| t.len() <= CAPACITY)
                    && l.solution.iter().flatten().all(|&t| t < l.tubes.len())
            })
            && state.is_none_or(|s| {
                s.level <= day.levels.len()
                    && s.finished == (s.level >= day.levels.len())
                    && s.done.len() == s.level
                    && s.done.iter().enumerate().all(|(i, d)| d.level == i)
            })
    }

    fn start(_day: &Day) -> State {
        State {
            level: 0,
            since_ms: 0,
            done: vec![],
            finished: false,
        }
    }

    /// Python's `public_view`: the level on screen, the levels sorted (their times, not points).
    fn view(day: &Day, s: &State) -> Value {
        let on = if s.finished {
            None
        } else {
            served(day, s.level)
        };
        json!({"levels": day.levels.len(), "capacity": CAPACITY,
               "level": on.as_ref().map(|l| l["level"].clone()),
               "tubes": on.as_ref().map(|l| l["tubes"].clone()),
               "results": s.done, "finished": s.finished})
    }

    /// `{level, pours: [[from, to], …]}`: the level on screen sorted by these pours from its deal.
    /// Refused: `invalid_move`, `not_current` (another level), `bad_pour` (the nth isn't allowed),
    /// `not_sorted`. The answer is the level's time and the next level.
    fn step(
        day: &Day,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some((|| {
            playing(s.finished)?;
            let index = s.level;
            let asked = crate::game::whole(mv.get("level"), 0, day.levels.len() as i64 - 1)
                .ok_or_else(|| refuse("invalid_move", "Send the level and its pours."))?;
            if asked as usize != index {
                return Err(refuse("not_current", "That level isn't the one on screen."));
            }
            let mut tubes = day.levels[index].tubes.clone();
            let pours = pour_list(mv.get("pours"), tubes.len()).ok_or_else(|| {
                refuse(
                    "invalid_move",
                    format!("Send at most {MAX_POURS} pours, as [from, to]."),
                )
            })?;
            for (n, &[a, b]) in pours.iter().enumerate() {
                tubes = pour(&tubes, a, b)
                    .ok_or_else(|| refuse("bad_pour", format!("Pour {} isn't allowed.", n + 1)))?;
            }
            if !is_sorted(&tubes) {
                return Err(refuse("not_sorted", "Every tube must hold one colour."));
            }
            let done = Done {
                level: index,
                ms: (elapsed_ms - s.since_ms).max(0),
            };
            let next = State {
                level: index + 1,
                since_ms: elapsed_ms,
                done: s.done.iter().cloned().chain([done.clone()]).collect(),
                finished: index + 1 >= day.levels.len(),
            };
            Ok(Step {
                answer: json!({"result": "sorted", "level": index, "ms": done.ms,
                               "next": served(day, index + 1)}),
                finished: next.finished,
                state: next,
                pause_ms: 0,
            })
        })())
    }

    /// The levels sorted and each one's time (La Promo's points come from these).
    fn result(day: &Day, s: &State) -> Value {
        json!({"sorted": s.done.len(), "levels": day.levels.len(), "done": s.done})
    }

    fn reveal(day: &Day, _s: &State) -> Value {
        json!({"levels": day.levels.iter()
            .map(|l| json!({"tubes": l.tubes, "solution": l.solution})).collect::<Vec<_>>()})
    }

    /// Each level solved from its tubes by the solver (the level's `solution` as La Promo built it
    /// is in `reveal`): the pours and how many, or null when the solver's budget runs out.
    fn solve(day: &Day) -> Option<Value> {
        let levels: Vec<Value> = day
            .levels
            .iter()
            .map(|l| {
                let (found, used) = solve(&l.tubes, SOLVE_BUDGET);
                json!({"solution": found, "moves": found.as_ref().map(Vec::len), "positions": used})
            })
            .collect();
        Some(json!({ "levels": levels }))
    }
}

/// Positions the `solve` call's search may look at, a level each.
const SOLVE_BUDGET: usize = 200_000;

/// Every `tube_sort.*` call: the contract's, and the older ones Mossgrid's screens use (`solve`
/// of a bare set of tubes among them).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if name == "solve" && args.get("puzzle").is_none() {
        return None;
    }
    serve::<TubeSort>(name, args)
}
