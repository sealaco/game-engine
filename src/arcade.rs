//! The arcade games (Tower Stack, Knife Throw, Time's Up, Snake, Brick Breaker, Zig Zag, Lane Rush,
//! Rope Jump, Ramp Roll, Magnet Mess, Piano, Ninja Chop, Keep Up, Tilt Lab, Rhythm, Sword Balance,
//! Trampbox, Slot Sprint, Jumpy, Marble Run, Sky Crane, Fruit Jar, Night Train, Bubble Shooter, Timber, Pinball, Garden Golf, Gem Mine, Soft Landing): played live on the phone a tick at a time, and
//! replayed from the start on the server from the inputs' log. The game runs on a fixed tick (`TICK_MS`)
//! and in whole numbers only (no floats: a phone's WebAssembly and the server's Python wheel agree to the
//! unit), so the same log always ends the same way.
//!
//! Each game's calls (`<game>.<call>`):
//! - `make {seed, settings}`: the puzzle (the settings, clamped to what plays, and the seed; what a game
//!   lays out ahead, such as Zig Zag's path). Nothing in it is secret.
//! - `start {puzzle}`: the state at the clock's 0, `{tick, ended, game}` (`game` the game's own). The
//!   first `READY_MS` are "get ready": nothing moves.
//! - `move {puzzle, state, move, elapsed_ms}`: the game run on to `elapsed_ms` (the game's clock), then
//!   the input `move` (a whole number, the game's own: a tap, a direction, the paddle's place; null for
//!   none: the screen's frames) → `{state, answer: {}, finished, pause_ms: 0}`; once the game is over,
//!   the refusal `game_finished`.
//! - `check {puzzle, taps, since_ms?}`: the log replayed from the start → `{state, result, bad_log}`.
//!   The log is La Promo's tap log, `{t_ms, cell, value}` each: `cell` 0 an input (`value` as `move`'s),
//!   `cell` 1 the end (the phone stopped the game there). `since_ms`, the time since the start on the
//!   server's clock, caps the replay (an input past it and the slack is left out: `bad_log` `clock`).
//! - `result` and `reveal {puzzle, state}`: the facts the caller scores (never points), with `ended`.
//! - `solve {puzzle}`: a computer's play, `{taps, result}`: a log that plays the day well (the tests'
//!   perfect play, the CRM's sample).
//! - `view {puzzle, state}`: the state, which holds no secret.
//! - `open {puzzle}`: a live game, its puzzle and state kept here between frames → `{live, state}`; then
//!   `arcade.step {live, move, elapsed_ms}` (as `move`, but nothing crosses but the clock and the input) →
//!   `{state, finished}`, and `arcade.close {live}`. The quickest way to play a frame at a time.

use crate::game::{arg, refuse, whole};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// One tick of play: the rules move this often.
pub const TICK_MS: i64 = 5;
/// "Get ready": the clock's first ms, before anything moves.
pub const READY_MS: i64 = 1_000;
/// A logged input may claim a clock this far past the server's (the network's share).
const AHEAD_MS: i64 = 3_000;
/// The most inputs a log holds (La Promo's tap log).
pub const MAX_LOG: usize = 1_500;

/// One arcade game's rules. `ms` is the play's clock: 0 when "get ready" ends, a multiple of
/// `TICK_MS`.
pub trait Arcade {
    type Settings: DeserializeOwned + Default;
    type Puzzle: Serialize + DeserializeOwned + Send + 'static;
    type State: Serialize + DeserializeOwned + Clone + Send + 'static;

    fn make(seed: u64, settings: &Self::Settings) -> Self::Puzzle;
    /// How long the play lasts at most (after "get ready").
    fn play_ms(puzzle: &Self::Puzzle) -> i64;
    fn start(puzzle: &Self::Puzzle) -> Self::State;
    /// One tick; `Some(why)` ends the game.
    fn tick(puzzle: &Self::Puzzle, state: &mut Self::State, ms: i64) -> Option<&'static str>;
    /// An input (a number the game doesn't know changes nothing); `Some(why)` ends the game.
    fn input(puzzle: &Self::Puzzle, state: &mut Self::State, value: i64, ms: i64)
    -> Option<&'static str>;
    /// The facts the caller scores.
    fn facts(puzzle: &Self::Puzzle, state: &Self::State) -> Value;
    /// The computer's input at this tick, if any (`solve`).
    fn bot(_puzzle: &Self::Puzzle, _state: &Self::State, _ms: i64) -> Option<i64> {
        None
    }
    /// Whether a state sent by a caller fits the puzzle (no index past a list's end).
    fn fits(_puzzle: &Self::Puzzle, _state: &Self::State) -> bool {
        true
    }
}

/// A game's state with the clock: the ticks run since the clock's 0, why it ended and the game's own.
#[derive(Serialize, Deserialize)]
pub struct Run<S> {
    pub tick: i64,
    /// `time` (the play's length ran out), `stopped` (the log's end) or the game's own; None while it runs.
    pub ended: Option<String>,
    pub game: S,
}

impl<S> Run<S> {
    /// The play's clock at this tick (negative while "get ready" lasts).
    pub fn ms(&self) -> i64 {
        self.tick * TICK_MS - READY_MS
    }
}

/// The game run on to the clock's `to_ms` (never back), or to its end.
pub fn run_to<G: Arcade>(puzzle: &G::Puzzle, run: &mut Run<G::State>, to_ms: i64) {
    let last = (READY_MS + G::play_ms(puzzle)) / TICK_MS;
    let target = (to_ms.max(0) / TICK_MS).min(last);
    while run.ended.is_none() && run.tick < target {
        run.tick += 1;
        let ms = run.ms();
        if ms > 0 {
            if let Some(why) = G::tick(puzzle, &mut run.game, ms) {
                run.ended = Some(why.into());
            }
        }
    }
    if run.ended.is_none() && run.tick >= last {
        run.ended = Some("time".into());
    }
}

/// An input at the clock's `at_ms`: the game run on to then, the input taken (none in "get ready").
pub fn input_at<G: Arcade>(puzzle: &G::Puzzle, run: &mut Run<G::State>, value: i64, at_ms: i64) {
    run_to::<G>(puzzle, run, at_ms);
    let ms = run.ms();
    if run.ended.is_none() && ms > 0 {
        if let Some(why) = G::input(puzzle, &mut run.game, value, ms) {
            run.ended = Some(why.into());
        }
    }
}

/// A new play's state.
pub fn begin<G: Arcade>(puzzle: &G::Puzzle) -> Run<G::State> {
    Run {
        tick: 0,
        ended: None,
        game: G::start(puzzle),
    }
}

/// The log replayed from the start: the state at its end and what was wrong with it (`clock`: an input
/// past the server's clock or going back, left out or taken now; `no_log`: none sent).
pub fn replay<G: Arcade>(
    puzzle: &G::Puzzle,
    taps: Option<&Vec<Value>>,
    since_ms: Option<i64>,
) -> (Run<G::State>, Option<&'static str>) {
    let mut run = begin::<G>(puzzle);
    let cap = since_ms.map(|s| s + AHEAD_MS);
    let mut bad = None;
    let mut stop = cap;
    let Some(taps) = taps else {
        run_to::<G>(puzzle, &mut run, stop.unwrap_or(i64::MAX));
        return (run, Some("no_log"));
    };
    let mut last = 0;
    for tap in taps.iter().take(MAX_LOG) {
        let (Some(t_ms), Some(cell)) = (
            whole(tap.get("t_ms"), 0, 3_600_000),
            whole(tap.get("cell"), 0, 1),
        ) else {
            continue;
        };
        if cap.is_some_and(|c| t_ms > c) {
            bad = Some("clock");
            break;
        }
        if t_ms < last {
            bad = Some("clock");
        }
        last = last.max(t_ms);
        if cell == 1 {
            stop = Some(stop.map_or(t_ms, |s| s.min(t_ms)));
            break;
        }
        let value = tap.get("value").and_then(Value::as_i64).unwrap_or(-1);
        input_at::<G>(puzzle, &mut run, value, last);
    }
    run_to::<G>(puzzle, &mut run, stop.unwrap_or(i64::MAX));
    if run.ended.is_none() {
        run.ended = Some("stopped".into());
    }
    (run, bad)
}

/// The computer plays the day: its log and how it ended.
pub fn solve<G: Arcade>(puzzle: &G::Puzzle) -> Value {
    let mut run = begin::<G>(puzzle);
    let mut taps = Vec::new();
    let last = (READY_MS + G::play_ms(puzzle)) / TICK_MS;
    while run.ended.is_none() && run.tick < last {
        let ms = run.ms();
        if ms > 0 && taps.len() < MAX_LOG {
            if let Some(value) = G::bot(puzzle, &run.game, ms) {
                let t_ms = run.tick * TICK_MS;
                input_at::<G>(puzzle, &mut run, value, t_ms);
                taps.push(json!({"t_ms": t_ms, "cell": 0, "value": value}));
            }
        }
        let next_ms = (run.tick + 1) * TICK_MS;
        run_to::<G>(puzzle, &mut run, next_ms);
    }
    json!({"taps": taps, "result": facts::<G>(puzzle, &run)})
}

fn facts<G: Arcade>(puzzle: &G::Puzzle, run: &Run<G::State>) -> Value {
    let mut facts = G::facts(puzzle, &run.game);
    facts["ended"] = json!(run.ended);
    facts["ms"] = json!(run.ms().max(0));
    facts
}

fn both<G: Arcade>(args: &Value) -> Result<(G::Puzzle, Run<G::State>), String> {
    let puzzle: G::Puzzle = arg(args, "puzzle")?;
    let run: Run<G::State> = arg(args, "state")?;
    if run.tick < 0 || !G::fits(&puzzle, &run.game) {
        return Err("bad `state`: it doesn't fit the puzzle".into());
    }
    Ok((puzzle, run))
}

/// The game's call `name`; None when it has no such call.
pub fn serve<G: Arcade + 'static>(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "make" => (|| {
            let seed: u64 = arg(args, "seed")?;
            let settings: G::Settings = match args.get("settings") {
                None | Some(Value::Null) => G::Settings::default(),
                Some(_) => arg(args, "settings")?,
            };
            Ok(json!(G::make(seed, &settings)))
        })(),
        "start" => arg::<G::Puzzle>(args, "puzzle").map(|p| json!(begin::<G>(&p))),
        "open" => open::<G>(args),
        "solve" => arg::<G::Puzzle>(args, "puzzle").map(|p| solve::<G>(&p)),
        "view" => both::<G>(args).map(|(_, run)| json!(run)),
        "result" | "reveal" => both::<G>(args).map(|(p, run)| facts::<G>(&p, &run)),
        "move" => (|| {
            let (puzzle, mut run) = both::<G>(args)?;
            let elapsed_ms: i64 = arg(args, "elapsed_ms")?;
            if run.ended.is_some() {
                let no = refuse("game_finished", "This game is over.");
                return Ok(json!({"error": {"code": no.code, "message": no.message}}));
            }
            match args.get("move") {
                None | Some(Value::Null) => run_to::<G>(&puzzle, &mut run, elapsed_ms),
                Some(mv) => {
                    let value = mv
                        .as_i64()
                        .ok_or("bad `move`: a whole number, or null for none")?;
                    input_at::<G>(&puzzle, &mut run, value, elapsed_ms);
                }
            }
            let finished = run.ended.is_some();
            Ok(json!({"state": run, "answer": {}, "finished": finished, "pause_ms": 0}))
        })(),
        "check" => (|| {
            let puzzle: G::Puzzle = arg(args, "puzzle")?;
            let since_ms = match args.get("since_ms") {
                None | Some(Value::Null) => None,
                Some(_) => Some(arg::<i64>(args, "since_ms")?),
            };
            let taps = match args.get("taps") {
                None | Some(Value::Null) => None,
                Some(Value::Array(list)) => Some(list),
                Some(_) => return Err("bad `taps`: a list of {t_ms, cell, value}".into()),
            };
            let (run, bad) = replay::<G>(&puzzle, taps, since_ms);
            Ok(json!({"result": facts::<G>(&puzzle, &run), "state": run, "bad_log": bad}))
        })(),
        _ => return None,
    })
}

// ---------------------------------------------------------------- live games

/// The most live games open at once: opening one more closes the oldest (a screen that never closed its own).
const MOST_LIVE: usize = 16;

/// A game played live: its puzzle and state stay here between frames.
trait Live: Send {
    fn step(&mut self, input: Option<i64>, elapsed_ms: i64) -> Value;
}

struct Playing<G: Arcade> {
    puzzle: G::Puzzle,
    run: Run<G::State>,
}

impl<G: Arcade> Live for Playing<G>
where
    G::Puzzle: Send,
    G::State: Send,
{
    fn step(&mut self, input: Option<i64>, elapsed_ms: i64) -> Value {
        if self.run.ended.is_none() {
            match input {
                None => run_to::<G>(&self.puzzle, &mut self.run, elapsed_ms),
                Some(value) => input_at::<G>(&self.puzzle, &mut self.run, value, elapsed_ms),
            }
        }
        json!({"state": self.run, "finished": self.run.ended.is_some()})
    }
}

/// The live games by their number, and the last number given.
static LIVE: Mutex<(u32, BTreeMap<u32, Box<dyn Live>>)> = Mutex::new((0, BTreeMap::new()));

fn open<G: Arcade + 'static>(args: &Value) -> Result<Value, String>
where
    G::Puzzle: Send + 'static,
    G::State: Send + 'static,
{
    // a play left before goes on from its `state`
    let (puzzle, run) = match args.get("state") {
        None | Some(Value::Null) => {
            let puzzle: G::Puzzle = arg(args, "puzzle")?;
            let run = begin::<G>(&puzzle);
            (puzzle, run)
        }
        Some(_) => both::<G>(args)?,
    };
    let state = json!(run);
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.0 = live.0.wrapping_add(1);
    let number = live.0;
    while live.1.len() >= MOST_LIVE {
        let oldest = *live.1.keys().next().expect("a live game");
        live.1.remove(&oldest);
    }
    live.1.insert(number, Box::new(Playing::<G> { puzzle, run }));
    Ok(json!({"live": number, "state": state}))
}

/// `arcade.step {live, move, elapsed_ms}` and `arcade.close {live}`.
pub fn live_call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    let number = || arg::<u32>(args, "live");
    Some(match name {
        "step" => (|| {
            let number = number()?;
            let elapsed_ms: i64 = arg(args, "elapsed_ms")?;
            let input = match args.get("move") {
                None | Some(Value::Null) => None,
                Some(mv) => Some(mv.as_i64().ok_or("bad `move`: a whole number, or null for none")?),
            };
            let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
            let game = live.1.get_mut(&number).ok_or("no such live game (closed?)")?;
            Ok(game.step(input, elapsed_ms))
        })(),
        "close" => number().map(|n| {
            LIVE.lock().unwrap_or_else(|e| e.into_inner()).1.remove(&n);
            json!({})
        }),
        _ => return None,
    })
}

/// A number held to `lo..=hi`.
pub fn held(n: i64, lo: i64, hi: i64) -> i64 {
    n.clamp(lo, hi)
}

/// The whole square root (the largest r with r * r <= n).
pub fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// The direction (dx, dy) scaled to `speed`: whole numbers, rounded toward zero.
pub fn aim(dx: i64, dy: i64, speed: i64) -> (i64, i64) {
    let len = isqrt(dx * dx + dy * dy).max(1);
    (dx * speed / len, dy * speed / len)
}

/// A seed for one part of a game (a log, an apple, a wall): the same everywhere.
pub fn part_seed(seed: u64, part: &str, n: u64) -> u64 {
    crate::rng::level_seed(part, (n % u32::MAX as u64) as u32) ^ seed.rotate_left(17)
}
