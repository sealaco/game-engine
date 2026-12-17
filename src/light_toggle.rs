//! Light Toggle, by La Promo's rules (CONTRACT.md; Mossgrid plays them too): a square of lights, some on.
//! A tap flips a light and the ones beside it (up, down, left, right); turn every light off. A board is
//! lit by `taps` distinct taps on a dark one, so a way back always exists; its par is the fewest taps
//! that clear it, found by Gaussian elimination over GF(2) (taps commute, and a tap twice undoes itself).
//! Undo and restart are moves of the game; every tap is counted, undone or not.
//!
//! Mossgrid's own calls (`level`, `daily`, `stars`) come after the contract's: a level's size and taps
//! from a ramp, a seed from the level, the puzzle La Promo's `make` gives for them.

use crate::game::{arg, made};
use crate::rng::level_seed;
use serde_json::{Value, json};

pub mod contract {
    use crate::game::{Game, Moved, Step, issue, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};

    /// A board solved in fewer taps is too easy.
    const MIN_PAR: usize = 3;
    /// Boards tried before the one with the highest par is kept.
    const ATTEMPTS: usize = 60;
    /// Taps an undo can go back.
    const HISTORY: usize = 50;

    /// The lights a tap on `k` flips, as bits: itself and its four neighbours.
    fn press_mask(n: usize, k: usize) -> u64 {
        let (r, c) = (k / n, k % n);
        let mut mask = 1u64 << k;
        if r > 0 {
            mask |= 1 << (k - n);
        }
        if r + 1 < n {
            mask |= 1 << (k + n);
        }
        if c > 0 {
            mask |= 1 << (k - 1);
        }
        if c + 1 < n {
            mask |= 1 << (k + 1);
        }
        mask
    }

    /// The board after a tap on `k`.
    fn flip(lights: &[u8], n: usize, k: usize) -> Vec<u8> {
        let mask = press_mask(n, k);
        lights
            .iter()
            .enumerate()
            .map(|(i, &v)| v ^ (mask >> i & 1) as u8)
            .collect()
    }

    /// The fewest cells to tap to turn every light off (the lowest such set when several tie), or
    /// None when no taps do: Gaussian elimination over GF(2), then every mix of the free taps.
    fn fewest_taps(n: usize, lights: &[u8]) -> Option<Vec<usize>> {
        let cells = n * n;
        let mut rows: Vec<(u64, u8)> = (0..cells).map(|i| (press_mask(n, i), lights[i])).collect();
        let mut pivots: Vec<(usize, u64, u8)> = vec![]; // (column, mask, value), reduced
        for col in 0..cells {
            let bit = 1u64 << col;
            let Some(at) = rows.iter().position(|(m, _)| m & bit != 0) else {
                continue;
            };
            let (mask, value) = rows.remove(at);
            for row in rows.iter_mut() {
                if row.0 & bit != 0 {
                    *row = (row.0 ^ mask, row.1 ^ value);
                }
            }
            for p in pivots.iter_mut() {
                if p.1 & bit != 0 {
                    *p = (p.0, p.1 ^ mask, p.2 ^ value);
                }
            }
            pivots.push((col, mask, value));
        }
        if rows.iter().any(|&(_, v)| v != 0) {
            return None;
        }
        let base: u64 = pivots
            .iter()
            .filter(|p| p.2 != 0)
            .fold(0, |x, p| x | 1 << p.0);
        let taken: Vec<usize> = pivots.iter().map(|p| p.0).collect();
        let free: Vec<u64> = (0..cells)
            .filter(|f| !taken.contains(f))
            .map(|f| {
                pivots
                    .iter()
                    .filter(|p| p.1 >> f & 1 == 1)
                    .fold(1u64 << f, |v, p| v | 1 << p.0)
            })
            .collect();
        let mut best = base;
        for pick in 1..1u64 << free.len() {
            let mut x = base;
            for (j, vector) in free.iter().enumerate() {
                if pick >> j & 1 == 1 {
                    x ^= vector;
                }
            }
            if (x.count_ones(), x) < (best.count_ones(), best) {
                best = x;
            }
        }
        Some((0..cells).filter(|&k| best >> k & 1 == 1).collect())
    }

    /// La Promo's settings the rules read (its points and `par` clock numbers stay with the
    /// caller).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub size: usize,
        pub taps: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                size: 5,
                taps: 6,
            }
        }
    }

    /// The day's board as La Promo's content has it (`lights` 1 on, `par` the fewest taps,
    /// `solution` them, `fallback` when no try had a par of 3), `taps` the board was lit by, and the
    /// clock.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub size: usize,
        pub lights: Vec<u8>,
        pub par: usize,
        pub solution: Vec<usize>,
        #[serde(default)]
        pub fallback: bool,
        #[serde(default)]
        pub taps: Option<usize>,
        pub time_limit_s: i64,
    }

    /// The lights, the taps made (every one, undone or not), the taps since the start or a restart
    /// (`trail`, for undo), and whether it was solved.
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub lights: Vec<u8>,
        pub taps: usize,
        pub trail: Vec<usize>,
        pub solved: bool,
        pub finished: bool,
    }

    pub struct LightToggle;

    fn numbers(s: &State) -> Value {
        json!({"lights": s.lights, "taps": s.taps, "trail": s.trail, "solved": s.solved,
               "finished": s.finished})
    }

    impl Game for LightToggle {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s)
                || !(3..=7).contains(&s.size)
                || !(3..=20).contains(&s.taps)
            {
                return Err("size 3 to 7, taps 3 to 20".into());
            }
            let n = s.size;
            let mut rng = Rng::new(seed);
            let mut kept: Option<(Vec<u8>, Vec<usize>)> = None;
            for _ in 0..ATTEMPTS {
                let mut lights = vec![0u8; n * n];
                let all: Vec<usize> = (0..n * n).collect();
                for k in rng.sample(&all, s.taps.min(n * n - 1)) {
                    lights = flip(&lights, n, k);
                }
                if lights.iter().all(|&v| v == 0) {
                    continue;
                }
                let solution = fewest_taps(n, &lights).ok_or("lit by taps: those taps undo it")?;
                if solution.len() >= MIN_PAR {
                    kept = Some((lights, solution));
                    break;
                }
                if kept.as_ref().is_none_or(|k| solution.len() > k.1.len()) {
                    kept = Some((lights, solution));
                }
            }
            let (lights, solution) = kept.ok_or("No board with a light on came from this seed.")?;
            Ok(Day {
                size: n,
                par: solution.len(),
                fallback: solution.len() < MIN_PAR,
                lights,
                solution,
                taps: Some(s.taps),
                time_limit_s: s.time_limit_s,
            })
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let cells = d.size * d.size;
            let lights = |l: &Vec<u8>| l.len() == cells && l.iter().all(|&v| v <= 1);
            (2..=7).contains(&d.size)
                && lights(&d.lights)
                && d.solution.iter().all(|&k| k < cells)
                && state.is_none_or(|s| lights(&s.lights) && s.trail.iter().all(|&k| k < cells))
        }

        fn start(d: &Day) -> State {
            State {
                lights: d.lights.clone(),
                taps: 0,
                trail: vec![],
                solved: false,
                finished: false,
            }
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(s);
            out["size"] = json!(d.size);
            out["par"] = json!(d.par);
            out["start"] = json!(d.lights);
            out
        }

        /// `{tap: k}` flips light `k` and its neighbours; `{type: "undo"}` takes the last tap back
        /// and `{type: "restart"}` brings the start back (neither takes a tap off the count). A
        /// move at or past the clock counts, then the game is over.
        fn step(
            d: &Day,
            s: &State,
            mv: &Value,
            elapsed_ms: i64,
            _args: &Value,
        ) -> Option<Moved<State>> {
            Some((|| {
                playing(s.finished)?;
                let n = d.size;
                let mut next = s.clone();
                match mv.get("type").and_then(Value::as_str) {
                    Some("undo") => {
                        let last = next
                            .trail
                            .pop()
                            .ok_or_else(|| refuse("no_undo", "There is no tap to take back."))?;
                        next.lights = flip(&s.lights, n, last);
                    }
                    Some("restart") => {
                        next.lights = d.lights.clone();
                        next.trail = vec![];
                    }
                    _ => {
                        let k = whole(mv.get("tap"), 0, (n * n) as i64 - 1)
                            .ok_or_else(|| refuse("invalid_move", "Tap a light."))?
                            as usize;
                        next.lights = flip(&s.lights, n, k);
                        next.taps += 1;
                        next.trail.push(k);
                        if next.trail.len() > HISTORY {
                            next.trail.remove(0);
                        }
                    }
                }
                next.solved = next.lights.iter().all(|&v| v == 0);
                next.finished = next.solved || elapsed_ms >= d.time_limit_s * 1000;
                Ok(Step {
                    answer: numbers(&next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved`, the `taps` made against the board's `par`, and the lights on
        /// at the start (`lit`) and now (`lit_now`).
        fn result(d: &Day, s: &State) -> Value {
            let lit = |l: &[u8]| l.iter().map(|&v| usize::from(v)).sum::<usize>();
            json!({"solved": s.solved, "taps": s.taps, "par": d.par, "lit": lit(&d.lights),
                   "lit_now": lit(&s.lights), "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"solution": d.solution, "par": d.par})
        }

        /// The fewest taps found from the lights alone (the lowest set when several tie).
        fn solve(d: &Day) -> Option<Value> {
            let found = fewest_taps(d.size, &d.lights);
            Some(json!({"solution": found, "par": found.as_ref().map(Vec::len)}))
        }

        fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
            Some(if d.fallback {
                vec![issue(
                    "easy_board",
                    "warn",
                    &format!("This day's board takes only {} taps.", d.par),
                )]
            } else {
                vec![]
            })
        }
    }

    /// Every `light_toggle.*` call of the contract.
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        serve::<LightToggle>(name, args)
    }
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's board, from 1: 3 × 3 lit by 3 taps up to 7 × 7 lit by 13 (La Promo's easy is 4 × 4 lit by 4,
/// its hard 6 × 6 lit by 9). A size lasts about ten levels, its taps growing across them.
fn level_row(level: u32) -> contract::Settings {
    let (size, t, _) = crate::ramp(
        level,
        &[(8, 3, 0), (18, 4, 0), (30, 5, 0), (40, 6, 0), (50, 7, 0)],
    );
    let (lo, hi) = match size {
        3 => (3, 5),
        4 => (4, 7),
        5 => (6, 9),
        6 => (8, 11),
        _ => (10, 13),
    };
    contract::Settings {
        // a clock the game never reaches: Mossgrid's screens keep their own and send no time
        time_limit_s: 900,
        size,
        taps: lo + ((hi - lo) as f64 * t).round() as usize,
    }
}

fn board(settings: contract::Settings, seed: u64) -> Result<Value, String> {
    Ok(json!({"puzzle": made::<contract::LightToggle>(seed, &settings)?}))
}

/// Stars for a board cleared in `taps`: as Tube Sort's (3 at par or better, 2 within half again).
pub fn stars(par: usize, taps: usize) -> u8 {
    crate::tube_sort::stars(par, taps)
}

/// Every `light_toggle.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "level" => {
            crate::level_arg(args).and_then(|n| board(level_row(n), level_seed("light_toggle", n)))
        }
        "daily" => crate::like_arg(args).and_then(|like| {
            board(
                level_row(like),
                level_seed("light_toggle.daily", arg(args, "day")?),
            )
        }),
        "stars" => arg(args, "par").and_then(|par| Ok(json!(stars(par, arg(args, "taps")?)))),
        _ => return contract::call(name, args),
    })
}
