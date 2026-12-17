//! Arrow Escape, by La Promo's rules (CONTRACT.md; Mossgrid plays them too): a tap slides an arrow off the
//! board the way it points when nothing stands in its way, else it is blocked (a mistake). Clear every
//! arrow. The board is a square of cells, each holding an arrow (0 up, 1 right, 2 down, 3 left) or none
//! (-1); arrows are laid backwards so a clearing order always exists, then turned towards others until
//! at most `max_free_start` can be tapped at the start.
//!
//! Mossgrid's own calls (`level`, `daily`, `stars`) come after the contract's: a level's size, fill and free
//! arrows from a ramp, a seed from the level, the puzzle La Promo's `make` gives for them.

use crate::game::{arg, made};
use crate::rng::level_seed;
use serde_json::{Value, json};

pub mod contract {
    use crate::game::{Game, Moved, Step, floor, issue, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};

    /// A cell without an arrow.
    const NONE: i8 = -1;
    /// Up, right, down, left as (row, column) steps.
    const STEPS: [(isize, isize); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
    /// Boards tried before the one with the fewest free arrows is kept.
    const ATTEMPTS: usize = 60;
    /// The least time a person takes an arrow (La Promo's `MS_PER_ARROW`).
    const MS_PER_ARROW: i64 = 300;

    /// For each cell and direction, the cells from it to the edge that way, the cell left out.
    fn rays(n: usize) -> Vec<[Vec<usize>; 4]> {
        (0..n * n)
            .map(|k| {
                let (r, c) = ((k / n) as isize, (k % n) as isize);
                STEPS.map(|(dr, dc)| {
                    let mut cells = vec![];
                    let (mut y, mut x) = (r + dr, c + dc);
                    while (0..n as isize).contains(&y) && (0..n as isize).contains(&x) {
                        cells.push(y as usize * n + x as usize);
                        (y, x) = (y + dr, x + dc);
                    }
                    cells
                })
            })
            .collect()
    }

    /// Whether the arrow on `k` has no arrow between it and the edge it points at.
    fn can_leave(ray: &[[Vec<usize>; 4]], arrows: &[i8], k: usize) -> bool {
        ray[k][arrows[k] as usize]
            .iter()
            .all(|&j| arrows[j] == NONE)
    }

    /// The arrows that can be tapped off the board now, by cell.
    fn free_cells(ray: &[[Vec<usize>; 4]], arrows: &[i8]) -> Vec<usize> {
        (0..arrows.len())
            .filter(|&k| arrows[k] != NONE && can_leave(ray, arrows, k))
            .collect()
    }

    /// An order of taps (cells) that clears the board, each arrow free when its turn comes, or
    /// None when the board is stuck: an arrow waits for the arrows in its way, and a way exists
    /// exactly when no two wait for each other.
    fn clear_order(ray: &[[Vec<usize>; 4]], arrows: &[i8]) -> Option<Vec<usize>> {
        let n = arrows.len();
        let mut left = vec![0usize; n];
        let mut behind: Vec<Vec<usize>> = vec![vec![]; n];
        let mut total = 0;
        for k in 0..n {
            if arrows[k] == NONE {
                continue;
            }
            total += 1;
            for &j in &ray[k][arrows[k] as usize] {
                if arrows[j] != NONE {
                    left[k] += 1;
                    behind[j].push(k);
                }
            }
        }
        let mut ready: Vec<usize> = (0..n)
            .filter(|&k| arrows[k] != NONE && left[k] == 0)
            .collect();
        let mut order = vec![];
        while let Some(k) = ready.pop() {
            order.push(k);
            for &m in &behind[k] {
                left[m] -= 1;
                if left[m] == 0 {
                    ready.push(m);
                }
            }
        }
        (order.len() == total).then_some(order)
    }

    /// About `count` arrows, each placed where it has a clear way out past those placed before it
    /// (it leaves before them). An arrow points the way with the longest run, or one at least half
    /// as long, so the later ones land in its way.
    fn lay(rng: &mut Rng, ray: &[[Vec<usize>; 4]], n: usize, count: usize) -> Vec<i8> {
        let mut arrows = vec![NONE; n * n];
        let mut cells: Vec<usize> = (0..n * n).collect();
        rng.shuffle(&mut cells);
        let mut placed = 0;
        for _ in 0..2 {
            // a second round fills the cells the first one could not
            for &k in &cells {
                if placed >= count {
                    break;
                }
                if arrows[k] != NONE {
                    continue;
                }
                let ways: Vec<usize> = (0..4)
                    .filter(|&d| ray[k][d].iter().all(|&j| arrows[j] == NONE))
                    .collect();
                let Some(longest) = ways.iter().map(|&d| ray[k][d].len()).max() else {
                    continue;
                };
                let long: Vec<usize> = ways
                    .into_iter()
                    .filter(|&d| ray[k][d].len() * 2 >= longest)
                    .collect();
                arrows[k] = long[rng.below(long.len())] as i8;
                placed += 1;
            }
        }
        arrows
    }

    /// Turn arrows free at the start towards other arrows until at most `most` are free (or no
    /// free arrow can turn): an arrow takes the way with the most arrows in it, unless one of
    /// those waits for it, which would leave both stuck. The board stays solvable.
    fn thin(rng: &mut Rng, ray: &[[Vec<usize>; 4]], n: usize, arrows: &mut [i8], most: usize) {
        let mut behind: Vec<Vec<usize>> = vec![vec![]; n * n]; // the arrows waiting for each cell's
        for k in 0..n * n {
            if arrows[k] != NONE {
                for &j in &ray[k][arrows[k] as usize] {
                    if arrows[j] != NONE {
                        behind[j].push(k);
                    }
                }
            }
        }
        let mut free = free_cells(ray, arrows);
        rng.shuffle(&mut free);
        let mut count = free.len();
        for k in free {
            if count <= most {
                break;
            }
            let mut waiting = vec![k]; // k and every arrow that waits for it, however far
            let mut stack = vec![k];
            while let Some(x) = stack.pop() {
                for &m in &behind[x] {
                    if !waiting.contains(&m) {
                        waiting.push(m);
                        stack.push(m);
                    }
                }
            }
            let mut options: Vec<(usize, usize, f64)> = vec![];
            for d in 0..4 {
                if d == arrows[k] as usize {
                    continue;
                }
                let hits: Vec<usize> = ray[k][d]
                    .iter()
                    .copied()
                    .filter(|&j| arrows[j] != NONE)
                    .collect();
                if !hits.is_empty() && hits.iter().all(|h| !waiting.contains(h)) {
                    options.push((hits.len(), d, rng.unit()));
                }
            }
            let Some(&(_, d, _)) = options.iter().reduce(|best, o| {
                if (o.0, o.2) > (best.0, best.2) {
                    o
                } else {
                    best
                }
            }) else {
                continue;
            };
            arrows[k] = d as i8;
            for &j in &ray[k][d] {
                if arrows[j] != NONE {
                    behind[j].push(k);
                }
            }
            count -= 1;
        }
    }

    /// The arrows a day holds: `fill` of the cells, rounded (halves up), the share read as the
    /// decimal it is written as (La Promo's `Fraction(repr(fill))`).
    fn arrows_for(fill: f64, n: usize) -> usize {
        let text = format!("{fill}");
        let (whole_part, decimals) = text.split_once('.').unwrap_or((&text, ""));
        let den = 10u128.pow(decimals.len() as u32);
        let num =
            whole_part.parse::<u128>().unwrap_or(0) * den + decimals.parse::<u128>().unwrap_or(0);
        ((2 * num * (n * n) as u128 + den) / (2 * den)) as usize
    }

    /// La Promo's settings the rules read (its points, par and clock-free numbers stay with the
    /// caller).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub size: usize,
        pub fill: f64,
        pub max_free_start: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                size: 8,
                fill: 0.7,
                max_free_start: 4,
            }
        }
    }

    /// The day's board as La Promo's content has it: `arrows` a cell (0 up, 1 right, 2 down, 3
    /// left, -1 none), `count` of them, `free` at the start (`most` asked), an `order` that clears
    /// it, and `fallback` when no try got `free` down to `most`; with the clock.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub size: usize,
        pub arrows: Vec<i8>,
        pub count: usize,
        pub free: usize,
        pub most: usize,
        pub order: Vec<usize>,
        #[serde(default)]
        pub fallback: bool,
        pub time_limit_s: i64,
    }

    /// The arrows left, the blocked taps, whether it was cleared (and when, on the clock).
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub arrows: Vec<i8>,
        pub mistakes: usize,
        pub solved: bool,
        pub finished: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solved_ms: Option<i64>,
    }

    pub struct ArrowEscape;

    fn numbers(s: &State) -> Value {
        json!({"arrows": s.arrows, "mistakes": s.mistakes, "solved": s.solved, "finished": s.finished})
    }

    impl Game for ArrowEscape {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s)
                || !(5..=12).contains(&s.size)
                || !(0.4..=0.9).contains(&s.fill)
                || !(1..=10).contains(&s.max_free_start)
            {
                return Err("size 5 to 12, fill 0.4 to 0.9, max_free_start 1 to 10".into());
            }
            let n = s.size;
            let ray = rays(n);
            let mut rng = Rng::new(seed);
            let mut kept: Option<(Vec<i8>, usize)> = None;
            for _ in 0..ATTEMPTS {
                let mut arrows = lay(&mut rng, &ray, n, arrows_for(s.fill, n));
                thin(&mut rng, &ray, n, &mut arrows, s.max_free_start);
                let free = free_cells(&ray, &arrows).len();
                if free <= s.max_free_start {
                    kept = Some((arrows, free));
                    break;
                }
                if kept.as_ref().is_none_or(|k| free < k.1) {
                    kept = Some((arrows, free));
                }
            }
            let (arrows, free) = kept.ok_or("no board")?;
            let order = clear_order(&ray, &arrows).ok_or("a board built backwards clears")?;
            Ok(Day {
                size: n,
                arrows,
                count: order.len(),
                free,
                most: s.max_free_start,
                order,
                fallback: free > s.max_free_start,
                time_limit_s: s.time_limit_s,
            })
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let cells = d.size * d.size;
            let fine = |a: &Vec<i8>| a.len() == cells && a.iter().all(|&v| (NONE..4).contains(&v));
            (2..=12).contains(&d.size)
                && fine(&d.arrows)
                && d.order.iter().all(|&k| k < cells)
                && state.is_none_or(|s| fine(&s.arrows))
        }

        fn start(d: &Day) -> State {
            State {
                arrows: d.arrows.clone(),
                mistakes: 0,
                solved: false,
                finished: false,
                solved_ms: None,
            }
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(s);
            out["size"] = json!(d.size);
            out["start"] = json!(d.arrows);
            out
        }

        /// `{tap: k}` taps the arrow on cell `k`: it leaves when its way is clear, else it is a
        /// mistake (a cell with no arrow is refused). The tap that clears the last arrow ends the
        /// game on the clock (`solved_ms`); a move at or past the clock counts, then the game is
        /// over.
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
                let ray = rays(n);
                let k = whole(mv.get("tap"), 0, (n * n) as i64 - 1)
                    .map(|k| k as usize)
                    .filter(|&k| s.arrows[k] != NONE)
                    .ok_or_else(|| refuse("invalid_move", "Tap an arrow."))?;
                let escaped = can_leave(&ray, &s.arrows, k);
                let mut arrows = s.arrows.clone();
                if escaped {
                    arrows[k] = NONE;
                }
                let solved = arrows.iter().all(|&a| a == NONE);
                let late = elapsed_ms >= d.time_limit_s * 1000;
                let next = State {
                    arrows,
                    mistakes: s.mistakes + usize::from(!escaped),
                    solved,
                    finished: solved || late,
                    solved_ms: if solved {
                        Some(elapsed_ms)
                    } else {
                        s.solved_ms
                    },
                };
                Ok(Step {
                    answer: numbers(&next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved` (and when, `solved_ms`), the blocked taps (`mistakes`) and the
        /// arrows `left` of the board's `count`.
        fn result(d: &Day, s: &State) -> Value {
            json!({"solved": s.solved, "solved_ms": s.solved_ms, "mistakes": s.mistakes,
                   "left": s.arrows.iter().filter(|&&a| a != NONE).count(), "count": d.count,
                   "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"order": d.order})
        }

        /// An order of taps that clears the board, found from its arrows alone (null when it is
        /// stuck).
        fn solve(d: &Day) -> Option<Value> {
            let order = clear_order(&rays(d.size), &d.arrows);
            Some(json!({"order": order}))
        }

        /// `min_time_ms`: 300 ms an arrow.
        fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
            Some(floor(d.count as i64 * MS_PER_ARROW))
        }

        fn issues(d: &Day, _args: &Value) -> Option<Vec<Value>> {
            Some(if d.fallback {
                vec![issue(
                    "many_free",
                    "warn",
                    &format!(
                        "This day's board starts with {} free arrows, more than the {} asked.",
                        d.free, d.most
                    ),
                )]
            } else {
                vec![]
            })
        }
    }

    /// Every `arrow_escape.*` call of the contract (Mossgrid's `tap`, `level`, `daily` and `stars`
    /// are not its names and fall through).
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        serve::<ArrowEscape>(name, args)
    }
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's board, from 1: 5 × 5 with half the cells holding an arrow and up to 8 free at the start, up
/// to 10 × 10 with four in five and 2 free (La Promo's easy is 6 × 6 with 6 free, its hard 10 × 10 with 2).
fn level_row(level: u32) -> contract::Settings {
    let step = (level.clamp(1, crate::LEVELS) - 1) as usize;
    let t = step as f64 / (crate::LEVELS - 1) as f64;
    contract::Settings {
        // a clock the game never reaches: Mossgrid's screens keep their own and send no time
        time_limit_s: 900,
        size: 5 + step * 6 / 50,
        fill: (50.0 + 30.0 * t).round() / 100.0,
        max_free_start: (8.0 - 6.0 * t).round() as usize,
    }
}

/// The settings a level has and the seed it is made from (`daily`: the day's, as hard as level `like`).
fn board(settings: contract::Settings, seed: u64) -> Result<Value, String> {
    Ok(json!({"puzzle": made::<contract::ArrowEscape>(seed, &settings)?}))
}

/// Stars for a clear with `mistakes` blocked taps: 3 for none, a star off for each, one at the least. A
/// board has nothing to be fewer moves than (every arrow takes one tap) and the clock is the caller's.
pub fn stars(mistakes: usize) -> u8 {
    3usize.saturating_sub(mistakes).max(1) as u8
}

/// Every `arrow_escape.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "level" => {
            crate::level_arg(args).and_then(|n| board(level_row(n), level_seed("arrow_escape", n)))
        }
        "daily" => crate::like_arg(args).and_then(|like| {
            board(
                level_row(like),
                level_seed("arrow_escape.daily", arg(args, "day")?),
            )
        }),
        "stars" => arg(args, "mistakes").map(|m| json!(stars(m))),
        _ => return contract::call(name, args),
    })
}
