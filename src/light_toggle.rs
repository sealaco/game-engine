//! Light Toggle: a square of lights, some on. A tap flips a light and the ones beside it (up,
//! down, left, right); turn every light off. Boards are made by tapping an all-off board, so a way
//! back always exists. Taps commute and a tap twice undoes itself, so the fewest taps come from
//! linear algebra over GF(2). Boards are at most 11 × 11 (a board fits in a u128).

use crate::rng::Rng;

pub const MAX_SIZE: usize = 11;
const MIN_PAR: usize = 3; // fewer taps than this is too easy a board
const DEALS: usize = 200; // boards tried before taking the hardest seen

/// The lights a tap on `cell` flips, as a bit set.
fn flips(n: usize, cell: usize) -> u128 {
    let (r, c) = (cell / n, cell % n);
    let mut m = 1u128 << cell;
    if r > 0 {
        m |= 1 << (cell - n);
    }
    if r + 1 < n {
        m |= 1 << (cell + n);
    }
    if c > 0 {
        m |= 1 << (cell - 1);
    }
    if c + 1 < n {
        m |= 1 << (cell + 1);
    }
    m
}

/// The lights after a tap on `cell`.
pub fn tap(n: usize, lights: &[bool], cell: usize) -> Vec<bool> {
    let m = flips(n, cell);
    lights
        .iter()
        .enumerate()
        .map(|(k, &on)| on ^ (m >> k & 1 == 1))
        .collect()
}

pub fn is_off(lights: &[bool]) -> bool {
    lights.iter().all(|&on| !on)
}

/// The fewest taps that turn every light off (cells, in order), or None when no taps do. A
/// solution is a set of cells x with A·x = lights over GF(2): the shortest is one solution mixed
/// with the best combination of the null space (at most 8 dimensions up to 11 × 11).
pub fn solve(n: usize, lights: &[bool]) -> Option<Vec<usize>> {
    let cells = n * n;
    // Row i of [A | b]: the taps that flip light i (A is symmetric), and whether it is on.
    let mut rows: Vec<(u128, bool)> = (0..cells).map(|i| (flips(n, i), lights[i])).collect();
    let mut pivots = vec![];
    for col in 0..cells {
        let r = pivots.len();
        let Some(p) = (r..cells).find(|&i| rows[i].0 >> col & 1 == 1) else {
            continue;
        };
        rows.swap(r, p);
        let (bits, on) = rows[r];
        for (i, row) in rows.iter_mut().enumerate() {
            if i != r && row.0 >> col & 1 == 1 {
                row.0 ^= bits;
                row.1 ^= on;
            }
        }
        pivots.push(col);
    }
    if rows[pivots.len()..].iter().any(|&(_, on)| on) {
        return None;
    }
    let base = pivots
        .iter()
        .enumerate()
        .filter(|&(i, _)| rows[i].1)
        .fold(0u128, |x, (_, &col)| x | 1 << col);
    // One null-space vector per free column: it, and each pivot its row has a 1 under it.
    let kernel: Vec<u128> = (0..cells)
        .filter(|c| !pivots.contains(c))
        .map(|f| {
            pivots
                .iter()
                .enumerate()
                .filter(|&(i, _)| rows[i].0 >> f & 1 == 1)
                .fold(1u128 << f, |v, (_, &col)| v | 1 << col)
        })
        .collect();
    let best = (0..1u32 << kernel.len())
        .map(|mix| {
            kernel
                .iter()
                .enumerate()
                .filter(|&(j, _)| mix >> j & 1 == 1)
                .fold(base, |x, (_, v)| x ^ v)
        })
        .min_by_key(|x| x.count_ones())
        .unwrap_or(base);
    Some((0..cells).filter(|&k| best >> k & 1 == 1).collect())
}

/// A board from `taps` distinct random taps on an all-off board, and the fewest taps that clear
/// it. Boards that clear in under 3 taps (or are already off) are dealt again; the hardest is
/// kept if none passes.
pub fn make_board(rng: &mut Rng, n: usize, taps: usize) -> (Vec<bool>, Vec<usize>) {
    let mut kept: Option<(Vec<bool>, Vec<usize>)> = None;
    for _ in 0..DEALS {
        let mut cells: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut cells);
        let lights = cells[..taps.min(n * n)]
            .iter()
            .fold(vec![false; n * n], |l, &k| tap(n, &l, k));
        let best = solve(n, &lights).expect("made by taps");
        if best.len() >= MIN_PAR {
            return (lights, best);
        }
        if kept.as_ref().is_none_or(|k| best.len() > k.1.len()) {
            kept = Some((lights, best));
        }
    }
    kept.unwrap()
}

// ---------------------------------------------------------------- levels

/// A level's (side, random taps), from 1: 4 × 4 with 3 taps up to 7 × 7 with 12.
fn level_row(level: u32) -> (usize, usize) {
    let (size, t, _) = crate::ramp(level, &[(10, 4, 0), (25, 5, 0), (40, 6, 0), (50, 7, 0)]);
    let (lo, hi) = match size {
        4 => (3, 5),
        5 => (5, 7),
        6 => (7, 9),
        _ => (9, 12),
    };
    (size, lo + ((hi - lo) as f64 * t).round() as usize)
}

/// A level's side, lights and fewest taps.
pub fn level(level: u32) -> (usize, Vec<bool>, Vec<usize>) {
    let (n, taps) = level_row(level);
    let (lights, best) = make_board(&mut Rng::for_level("light_toggle", level), n, taps);
    (n, lights, best)
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (usize, Vec<bool>, Vec<usize>) {
    let (n, taps) = level_row(like);
    let (lights, best) = make_board(&mut Rng::for_level("light_toggle.daily", day), n, taps);
    (n, lights, best)
}

/// Stars for a board cleared in `taps`: as Tube Sort's (3 at par or better, 2 within half again).
pub fn stars(par: usize, taps: usize) -> u8 {
    crate::tube_sort::stars(par, taps)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Light Toggle. It was built apart from Mossgrid's: its boards (distinct taps on a dark
// board, 60 tries), its fewest-taps tie-break (the lowest set) and its state (undo and restart)
// are La Promo's; the engine's own board and rules above are Mossgrid's and stay as they are.)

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

    /// Every `light_toggle.*` call: the contract's, and Mossgrid's own `solve` (a size and lights,
    /// no puzzle).
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        if name == "solve" && args.get("puzzle").is_none() {
            return None;
        }
        serve::<LightToggle>(name, args)
    }
}
