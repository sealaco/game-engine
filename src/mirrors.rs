//! Mirrors, by La Promo's rules (CONTRACT.md; Mossgrid plays them too): a laser on an edge cell shoots into
//! the board. Each mirror is "/" or "\" and a tap turns it to the other. The beam runs straight, turns 90°
//! off every mirror it meets and stops at a wall or the board's edge; pass it through every target. A board
//! is laid from a beam path (its turns become the mirrors, the targets sit after the first bend), then the
//! mirrors are tilted at random, so a way always exists.
//!
//! La Promo's puzzle holds one way (`solution`) and no par; Mossgrid's own calls follow the contract's: a
//! level's size, targets and mirrors from a ramp, a seed from the level, and the par, the fewest taps from
//! the start (`fewest_turns`, a search along the beam: the way in `solution` may take more).

use crate::game::{arg, made};
use crate::rng::level_seed;
use serde_json::{Value, json};

pub mod contract {
    use crate::game::{Game, Moved, Step, floor, issue, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};

    /// Up, right, down, left as (row, column) steps.
    const STEPS: [(isize, isize); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
    const SLASH: u8 = 0;
    const BACKSLASH: u8 = 1;
    /// Ways tried (fewer turns as they fail) before the day is left empty.
    const ATTEMPTS: usize = 400;
    /// Random tilts tried for a start that lights no target, with mirrors to turn.
    const STARTS: usize = 60;
    /// The least time a person takes a mirror on the path (La Promo's `MS_PER_MIRROR`).
    const MS_PER_MIRROR: i64 = 400;

    /// The beam's direction after a mirror: "/" swaps up and right, down and left; "\" swaps up
    /// and left, down and right.
    fn bounce(d: usize, tilt: u8) -> usize {
        if tilt == SLASH { d ^ 1 } else { 3 - d }
    }

    /// The cell one step on in direction `d`, None off the board.
    fn step(n: usize, k: usize, d: usize) -> Option<usize> {
        let (r, c) = ((k / n) as isize + STEPS[d].0, (k % n) as isize + STEPS[d].1);
        ((0..n as isize).contains(&r) && (0..n as isize).contains(&c))
            .then(|| r as usize * n + c as usize)
    }

    /// The cells the beam passes, in order, from the laser until a wall, the laser or the edge, and the
    /// way it goes at the end.
    fn trace_out(
        n: usize,
        laser: usize,
        mut d: usize,
        walls: &BTreeSet<usize>,
        tilts: &BTreeMap<usize, u8>,
    ) -> (Vec<usize>, usize) {
        let mut at = laser;
        let mut out = vec![];
        for _ in 0..4 * n * n + 4 {
            // each cell at most once in each direction
            let Some(k) = step(n, at, d) else { break };
            if walls.contains(&k) || k == laser {
                break;
            }
            out.push(k);
            at = k;
            if let Some(&t) = tilts.get(&k) {
                d = bounce(d, t);
            }
        }
        (out, d)
    }

    /// The cells the beam passes, in order, from the laser until a wall, the laser or the edge.
    fn trace(
        n: usize,
        laser: usize,
        d: usize,
        walls: &BTreeSet<usize>,
        tilts: &BTreeMap<usize, u8>,
    ) -> Vec<usize> {
        trace_out(n, laser, d, walls, tilts).0
    }

    /// Beam steps one search for the fewest turns may take.
    const SEARCH_STEPS: usize = 2_000_000;

    /// What a cell is to the beam.
    #[derive(Clone, Copy, PartialEq)]
    enum Spot {
        Open,
        /// A wall or the laser: the beam stops before it.
        Stop,
        Mirror(usize),
    }

    /// Follows the beam; at each mirror met for the first time it tries the mirror as it is, then turned,
    /// and drops any branch already turning as many as the best found.
    struct Search<'a> {
        n: usize,
        spots: Vec<Spot>,
        /// Each cell's target bit.
        bits: Vec<u32>,
        all: u32,
        start: &'a [u8],
        set: Vec<Option<u8>>,
        best: Option<usize>,
        steps: usize,
    }

    impl Search<'_> {
        fn go(&mut self, mut cell: usize, mut dir: usize, mut hit: u32, turned: usize) {
            loop {
                if self.best.is_some_and(|t| turned >= t) || self.steps > SEARCH_STEPS {
                    return;
                }
                if hit == self.all {
                    self.best = Some(turned);
                    return;
                }
                self.steps += 1;
                let Some(next) = step(self.n, cell, dir) else {
                    return;
                };
                match self.spots[next] {
                    Spot::Stop => return,
                    Spot::Open => {}
                    Spot::Mirror(i) => match self.set[i] {
                        Some(t) => dir = bounce(dir, t),
                        None => {
                            let now = self.start[i];
                            for (t, cost) in [(now, 0), (1 - now, 1)] {
                                self.set[i] = Some(t);
                                self.go(next, bounce(dir, t), hit | self.bits[next], turned + cost);
                            }
                            self.set[i] = None;
                            return;
                        }
                    },
                }
                cell = next;
                hit |= self.bits[cell];
            }
        }
    }

    /// The fewest mirrors to turn from `start` for the beam to pass every target (the fewest taps: a tap
    /// turns one mirror), or None when the search runs out of steps first.
    pub fn fewest_turns(d: &Day, start: &[u8]) -> Option<usize> {
        let mut spots = vec![Spot::Open; d.size * d.size];
        d.mirrors
            .iter()
            .enumerate()
            .for_each(|(i, &k)| spots[k] = Spot::Mirror(i));
        d.walls
            .iter()
            .chain([&d.laser])
            .for_each(|&k| spots[k] = Spot::Stop);
        let mut bits = vec![0u32; d.size * d.size];
        let mut aimed: Vec<usize> = d.targets.clone();
        aimed.sort();
        aimed.dedup();
        aimed
            .iter()
            .enumerate()
            .for_each(|(i, &k)| bits[k] |= 1 << i);
        let mut search = Search {
            n: d.size,
            spots,
            all: (1u32 << aimed.len()) - 1,
            start,
            set: vec![None; start.len()],
            best: None,
            steps: 0,
            bits,
        };
        let at_laser = search.bits[d.laser];
        search.go(d.laser, d.dir, at_laser, 0);
        search.best
    }

    /// The beam with the mirrors at `tilts`, as the screen draws it: the cells it crosses from the laser's,
    /// its way at the end (0 up, 1 right, 2 down, 3 left: off the board or into a wall) and the targets it
    /// passes.
    fn beam(d: &Day, tilts: &[u8]) -> Value {
        let walls: BTreeSet<usize> = d.walls.iter().copied().collect();
        let map: BTreeMap<usize, u8> = d
            .mirrors
            .iter()
            .copied()
            .zip(tilts.iter().copied())
            .collect();
        let (crossed, out) = trace_out(d.size, d.laser, d.dir, &walls, &map);
        let path: Vec<usize> = std::iter::once(d.laser).chain(crossed).collect();
        let hit: Vec<usize> = d
            .targets
            .iter()
            .copied()
            .filter(|t| path.contains(t))
            .collect();
        json!({"path": path, "out": out, "hit": hit})
    }

    /// The cells ahead of `k` going `d` until a stop (false) or the edge (true).
    fn run(n: usize, mut k: usize, d: usize, stops: &BTreeSet<usize>) -> (Vec<usize>, bool) {
        let mut out = vec![];
        loop {
            let Some(next) = step(n, k, d) else {
                return (out, true);
            };
            if stops.contains(&next) {
                return (out, false);
            }
            out.push(next);
            k = next;
        }
    }

    type Laid = (usize, usize, Vec<usize>, Vec<(usize, u8)>);

    /// A random way for the beam: (the laser, its direction, the cells in order, the mirrors on it
    /// with their tilts, in the order the beam meets them). It may cross itself, never on a
    /// mirror; it ends at the edge.
    fn lay_path(rng: &mut Rng, n: usize, turns: usize) -> Option<Laid> {
        let i = 1 + rng.below(n - 2);
        let (r, c, d0) = [(0, i, 2), (i, n - 1, 3), (n - 1, i, 0), (i, 0, 1)][rng.below(4)];
        let laser = r * n + c;
        let (mut k, mut d) = (laser, d0);
        let mut path: Vec<usize> = vec![];
        let mut bends: Vec<(usize, u8)> = vec![];
        let stops = |bends: &[(usize, u8)]| -> BTreeSet<usize> {
            std::iter::once(laser)
                .chain(bends.iter().map(|b| b.0))
                .collect()
        };
        for t in 0..=turns {
            let (ahead, edge) = run(n, k, d, &stops(&bends));
            if t == turns {
                return edge.then(|| (laser, d0, [path, ahead].concat(), bends));
            }
            let seen: BTreeSet<usize> = path.iter().copied().collect();
            let mut choices: Vec<(usize, usize)> = vec![];
            for (j, &cell) in ahead.iter().enumerate() {
                if seen.contains(&cell) || !(j > 0 || ahead.len() == 1) {
                    continue;
                }
                for nd in [(d + 1) % 4, (d + 3) % 4] {
                    if !run(n, cell, nd, &stops(&bends)).0.is_empty() {
                        choices.push((j, nd));
                    }
                }
            }
            if choices.is_empty() {
                return None;
            }
            let (j, nd) = choices[rng.below(choices.len())];
            k = ahead[j];
            path.extend_from_slice(&ahead[..=j]);
            bends.push((k, if d ^ 1 == nd { SLASH } else { BACKSLASH }));
            d = nd;
        }
        None
    }

    /// The path's mirrors a start has turned the wrong way, at least: never a one-tap board.
    fn min_wrong(turns: usize) -> usize {
        2.max(turns.div_ceil(2))
    }

    /// A board made by La Promo's rules; Err when none came.
    struct Made {
        laser: usize,
        dir: usize,
        walls: Vec<usize>,
        targets: Vec<usize>,
        mirrors: Vec<usize>,
        start: Vec<u8>,
        solution: Vec<u8>,
        path: Vec<usize>,
        turns: usize,
    }

    fn make_board(
        rng: &mut Rng,
        n: usize,
        targets: usize,
        turns: usize,
        decoys: usize,
        walls: usize,
    ) -> Option<Made> {
        for attempt in 0..ATTEMPTS {
            let want = 2.max(turns.saturating_sub(attempt / 50)); // a crowded board gets fewer turns
            let Some((laser, d, path, bends)) = lay_path(rng, n, want) else {
                continue;
            };
            let mut order: Vec<usize> = vec![];
            for &k in &path {
                if !order.contains(&k) {
                    order.push(k);
                }
            }
            if path.len() < n + want {
                continue; // too short to be a puzzle
            }
            let is_bend = |k: usize| bends.iter().any(|b| b.0 == k);
            let marks: Vec<usize> = bends
                .iter()
                .map(|b| order.iter().position(|&k| k == b.0).unwrap())
                .collect();
            let after_first: Vec<usize> = order[marks[0] + 1..]
                .iter()
                .copied()
                .filter(|&k| !is_bend(k))
                .collect();
            let tail: Vec<usize> = order[marks[marks.len() - 1] + 1..].to_vec();
            if tail.is_empty() || after_first.len() < targets {
                continue;
            }
            let mut aims = vec![tail[rng.below(tail.len())]];
            let rest: Vec<usize> = after_first
                .iter()
                .copied()
                .filter(|&k| k != aims[0])
                .collect();
            aims.extend(rng.sample(&rest, targets - 1));
            let on_path: BTreeSet<usize> = path.iter().copied().collect();
            let mut free: Vec<usize> = (0..n * n)
                .filter(|&k| k != laser && !on_path.contains(&k))
                .collect();
            rng.shuffle(&mut free);
            let blocks: BTreeSet<usize> = free.iter().skip(decoys).take(walls).copied().collect();
            let mirrors: Vec<usize> = bends
                .iter()
                .map(|b| b.0)
                .chain(free.iter().take(decoys).copied())
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .collect();
            let bend_of = |k: usize| bends.iter().find(|b| b.0 == k).map(|b| b.1);
            let aimed: BTreeSet<usize> = aims.iter().copied().collect();
            let mut start = vec![];
            let mut found = false;
            for _ in 0..STARTS {
                start = mirrors.iter().map(|_| rng.below(2) as u8).collect();
                let tilts: BTreeMap<usize, u8> =
                    mirrors.iter().copied().zip(start.iter().copied()).collect();
                let beam: BTreeSet<usize> =
                    trace(n, laser, d, &blocks, &tilts).into_iter().collect();
                let wrong = mirrors
                    .iter()
                    .zip(&start)
                    .filter(|&(&k, &t)| bend_of(k).unwrap_or(t) != t)
                    .count();
                if wrong >= min_wrong(bends.len()) && beam.is_disjoint(&aimed) {
                    found = true;
                    break;
                }
            }
            if !found {
                continue;
            }
            let solution: Vec<u8> = mirrors
                .iter()
                .zip(&start)
                .map(|(&k, &t)| bend_of(k).unwrap_or(t))
                .collect();
            let tilts: BTreeMap<usize, u8> = mirrors
                .iter()
                .copied()
                .zip(solution.iter().copied())
                .collect();
            if trace(n, laser, d, &blocks, &tilts) != path {
                continue;
            }
            let mut targets_sorted = aims;
            targets_sorted.sort();
            return Some(Made {
                laser,
                dir: d,
                walls: blocks.into_iter().collect(),
                targets: targets_sorted,
                mirrors,
                start,
                solution,
                path,
                turns: bends.len(),
            });
        }
        None
    }

    /// La Promo's settings the rules read (its points and `par_s` stay with the caller).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub size: usize,
        pub targets: usize,
        pub turns: usize,
        pub decoys: usize,
        pub walls: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                size: 7,
                targets: 2,
                turns: 4,
                decoys: 4,
                walls: 3,
            }
        }
    }

    /// The day's board as La Promo's content has it (`laser` a cell, `dir` 0 up, 1 right, 2 down,
    /// 3 left; `start` and `solution` a tilt for each mirror, 0 "/" and 1 "\"; `path` the beam's
    /// way when solved; `turns` the mirrors on it; `asked` the turns the settings asked for), with
    /// the clock.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub size: usize,
        pub laser: usize,
        pub dir: usize,
        pub walls: Vec<usize>,
        pub targets: Vec<usize>,
        pub mirrors: Vec<usize>,
        pub start: Vec<u8>,
        pub solution: Vec<u8>,
        pub path: Vec<usize>,
        pub turns: usize,
        #[serde(default)]
        pub asked: usize,
        pub time_limit_s: i64,
    }

    /// Each mirror's tilt now, the taps made, whether it was solved (and when, on the clock).
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub tilts: Vec<u8>,
        pub taps: usize,
        pub solved: bool,
        pub finished: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solved_ms: Option<i64>,
    }

    pub struct Mirrors;

    /// The targets the beam passes with these tilts.
    fn lit_targets(d: &Day, tilts: &[u8]) -> Vec<usize> {
        let walls: BTreeSet<usize> = d.walls.iter().copied().collect();
        let map: BTreeMap<usize, u8> = d
            .mirrors
            .iter()
            .copied()
            .zip(tilts.iter().copied())
            .collect();
        let beam: BTreeSet<usize> = trace(d.size, d.laser, d.dir, &walls, &map)
            .into_iter()
            .collect();
        let mut lit: Vec<usize> = d
            .targets
            .iter()
            .copied()
            .filter(|t| beam.contains(t))
            .collect();
        lit.sort();
        lit.dedup();
        lit
    }

    fn numbers(d: &Day, s: &State) -> Value {
        json!({"tilts": s.tilts, "lit": lit_targets(d, &s.tilts), "solved": s.solved,
               "finished": s.finished})
    }

    impl Game for Mirrors {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s)
                || !(5..=9).contains(&s.size)
                || !(1..=3).contains(&s.targets)
                || !(2..=10).contains(&s.turns)
                || s.decoys > 12
                || s.walls > 12
            {
                return Err(
                    "size 5 to 9, targets 1 to 3, turns 2 to 10, decoys and walls 0 to 12".into(),
                );
            }
            let m = make_board(
                &mut Rng::new(seed),
                s.size,
                s.targets,
                s.turns,
                s.decoys,
                s.walls,
            )
            .ok_or("No mirror board came from this seed: try fewer mirrors or walls.")?;
            Ok(Day {
                size: s.size,
                laser: m.laser,
                dir: m.dir,
                walls: m.walls,
                targets: m.targets,
                mirrors: m.mirrors,
                start: m.start,
                solution: m.solution,
                path: m.path,
                turns: m.turns,
                asked: s.turns,
                time_limit_s: s.time_limit_s,
            })
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let cells = d.size * d.size;
            (3..=12).contains(&d.size)
                && d.laser < cells
                && d.dir < 4
                && d.walls
                    .iter()
                    .chain(&d.targets)
                    .chain(&d.mirrors)
                    .chain(&d.path)
                    .all(|&k| k < cells)
                && d.start.len() == d.mirrors.len()
                && d.solution.len() == d.mirrors.len()
                && d.start.iter().chain(&d.solution).all(|&t| t <= 1)
                && state.is_none_or(|s| {
                    s.tilts.len() == d.mirrors.len() && s.tilts.iter().all(|&t| t <= 1)
                })
        }

        fn start(d: &Day) -> State {
            State {
                tilts: d.start.clone(),
                taps: 0,
                solved: false,
                finished: false,
                solved_ms: None,
            }
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(d, s);
            for (key, value) in [
                ("size", json!(d.size)),
                ("laser", json!(d.laser)),
                ("dir", json!(d.dir)),
                ("walls", json!(d.walls)),
                ("targets", json!(d.targets)),
                ("mirrors", json!(d.mirrors)),
            ] {
                out[key] = value;
            }
            out
        }

        /// `{turn: k}` turns the mirror on cell `k` the other way. Every target lit ends the game
        /// on the clock (`solved_ms`); a move at or past the clock counts, then the game is over.
        fn step(
            d: &Day,
            s: &State,
            mv: &Value,
            elapsed_ms: i64,
            _args: &Value,
        ) -> Option<Moved<State>> {
            Some((|| {
                playing(s.finished)?;
                let at = whole(mv.get("turn"), 0, (d.size * d.size) as i64 - 1)
                    .and_then(|k| d.mirrors.iter().position(|&m| m == k as usize))
                    .ok_or_else(|| refuse("invalid_move", "Tap a mirror."))?;
                let mut tilts = s.tilts.clone();
                tilts[at] ^= 1;
                let solved = lit_targets(d, &tilts).len() == d.targets.len();
                let next = State {
                    tilts,
                    taps: s.taps + 1,
                    solved,
                    finished: solved || elapsed_ms >= d.time_limit_s * 1000,
                    solved_ms: if solved {
                        Some(elapsed_ms)
                    } else {
                        s.solved_ms
                    },
                };
                Ok(Step {
                    answer: numbers(d, &next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved` (and when, `solved_ms`), the `taps` made and the targets `lit`
        /// of the board's `targets`.
        fn result(d: &Day, s: &State) -> Value {
            json!({"solved": s.solved, "solved_ms": s.solved_ms, "taps": s.taps,
                   "lit": lit_targets(d, &s.tilts).len(), "targets": d.targets.len(),
                   "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"solution": d.solution})
        }

        /// `min_time_ms`: 400 ms a mirror the beam turns on.
        fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
            Some(floor(d.turns as i64 * MS_PER_MIRROR))
        }

        fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
            Some(if d.turns >= d.asked {
                vec![]
            } else {
                vec![issue(
                    "fewer_turns",
                    "warn",
                    &format!(
                        "The beam turns on {} mirrors, not {}: it fits.",
                        d.turns, d.asked
                    ),
                )]
            })
        }
    }

    /// Every `mirrors.*` call of the contract.
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        serve::<Mirrors>(name, args)
    }

    /// `beam {puzzle, tilts}`: the beam for any tilts of the puzzle's mirrors (Mossgrid draws it).
    pub fn beam_call(args: &Value) -> Result<Value, String> {
        let d: Day = crate::game::arg(args, "puzzle")?;
        let tilts: Vec<u8> = crate::game::arg(args, "tilts")?;
        let state = State {
            tilts,
            taps: 0,
            solved: false,
            finished: false,
            solved_ms: None,
        };
        if !Mirrors::fits(&d, Some(&state)) {
            return Err("bad `tilts`: a tilt (0 or 1) for each mirror".into());
        }
        Ok(beam(&d, &state.tilts))
    }
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's board, from 1: 5 × 5 with one target and two mirrors on the beam's way, up to 9 × 9 with three
/// targets and eight (La Promo's easy is 6 × 6 with one target and three turns, its hard 8 × 8 with three
/// targets and six).
fn level_row(level: u32) -> contract::Settings {
    let t = (level.clamp(1, crate::LEVELS) - 1) as f64 / (crate::LEVELS - 1) as f64;
    let at = |lo: f64, hi: f64| (lo + (hi - lo) * t).round() as usize;
    contract::Settings {
        // a clock the game never reaches: Mossgrid's screens keep their own and send no time
        time_limit_s: 900,
        size: at(5.0, 9.0),
        targets: 1 + usize::from(t >= 0.33) + usize::from(t >= 0.66),
        turns: at(2.0, 8.0),
        decoys: at(1.0, 8.0),
        walls: at(1.0, 5.0),
    }
}

/// The puzzle of a level, and its par: the fewest taps from the start (a way is known at `solution`).
fn board(settings: contract::Settings, seed: u64) -> Result<Value, String> {
    let d = made::<contract::Mirrors>(seed, &settings)?;
    let known = d
        .start
        .iter()
        .zip(&d.solution)
        .filter(|(a, b)| a != b)
        .count();
    let par = contract::fewest_turns(&d, &d.start).map_or(known, |found| found.min(known));
    Ok(json!({"puzzle": d, "par": par}))
}

/// Stars for a board solved in `taps`: as Tube Sort's (3 at par or better, 2 within half again).
pub fn stars(par: usize, taps: usize) -> u8 {
    crate::tube_sort::stars(par, taps)
}

/// Every `mirrors.*` call: Mossgrid's `level`, `daily`, `beam` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "level" => {
            crate::level_arg(args).and_then(|n| board(level_row(n), level_seed("mirrors", n)))
        }
        "daily" => crate::like_arg(args).and_then(|like| {
            board(
                level_row(like),
                level_seed("mirrors.daily", arg(args, "day")?),
            )
        }),
        "beam" => contract::beam_call(args),
        "stars" => arg(args, "par").and_then(|par| Ok(json!(stars(par, arg(args, "taps")?)))),
        _ => return contract::call(name, args),
    })
}
