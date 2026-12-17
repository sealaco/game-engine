//! The contract (CONTRACT.md) in code. A game implements `Game`; `serve::<G>` answers its calls
//! (`make`, `start`, `view`, `move`, `check`, `result`, `reveal`, `solve`, `hint`) from JSON, so
//! the parsing, the state checks and the answer shapes are written once. `src/bridges.rs` is the
//! pattern to copy.

use crate::rng::level_seed;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

/// A move the rules refuse: a code the caller can act on and a sentence for the player. It comes
/// back as `{error: {code, message}}` inside the answer: the call itself worked.
#[derive(Debug)]
pub struct Refused {
    pub code: &'static str,
    pub message: String,
    /// The state the game keeps although it refuses (Make 24 counts a wrong answer): the answer
    /// carries it as `error.state`. None for nearly every refusal.
    pub state: Option<Value>,
}

pub fn refuse(code: &'static str, message: impl Into<String>) -> Refused {
    Refused {
        code,
        message: message.into(),
        state: None,
    }
}

/// A refusal after which the caller keeps `state` (it comes back as `error.state`).
pub fn refuse_keeping(code: &'static str, message: impl Into<String>, state: Value) -> Refused {
    Refused {
        state: Some(state),
        ..refuse(code, message)
    }
}

/// The state's gate: no move once the game is over.
pub fn playing(finished: bool) -> Result<(), Refused> {
    if finished {
        Err(refuse("game_finished", "This game is over."))
    } else {
        Ok(())
    }
}

/// What an accepted move gives back.
pub struct Step<S> {
    pub state: S,
    /// What the screen needs to answer the move (never a secret the move didn't earn).
    pub answer: Value,
    pub finished: bool,
    /// Milliseconds the caller takes off the game's clock (an answer showing off the clock).
    pub pause_ms: i64,
}

pub type Moved<S> = Result<Step<S>, Refused>;

pub trait Game {
    /// La Promo's settings, by its field names; what a field leaves out takes La Promo's default.
    /// Only the fields the rules use: points, clocks of the whole game and the CRM's words stay
    /// with the caller.
    type Settings: DeserializeOwned + Default;
    /// The puzzle with its secrets: everything the rules need from `make` on, settings included.
    type Puzzle: Serialize + DeserializeOwned;
    type State: Serialize + DeserializeOwned;

    /// The puzzle from a seed, the settings and the caller's `content` (a word list, a bank of
    /// sets: whatever the engine can't hold). Same seed, same puzzle.
    fn make(seed: u64, settings: &Self::Settings, content: &Value) -> Result<Self::Puzzle, String>;
    fn start(puzzle: &Self::Puzzle) -> Self::State;
    /// What the player may see: no secrets.
    fn view(puzzle: &Self::Puzzle, state: &Self::State) -> Value;
    /// Raw facts for the caller's scoring: never points.
    fn result(puzzle: &Self::Puzzle, state: &Self::State) -> Value;
    /// The end card's data (the answers).
    fn reveal(puzzle: &Self::Puzzle, state: &Self::State) -> Value;

    /// Whether the puzzle (and state) a caller sent are well formed: indices in range, lists as
    /// long as the puzzle says. Checked before any call uses them.
    fn fits(_puzzle: &Self::Puzzle, _state: Option<&Self::State>) -> bool {
        true
    }

    /// A step game's move. `args` is the whole call, for what a game takes beside the move.
    /// None: the game has no step moves.
    fn step(
        _puzzle: &Self::Puzzle,
        _state: &Self::State,
        _mv: &Value,
        _elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<Self::State>> {
        None
    }

    /// A submit game's answers, marked item by item. None: the game has no such call.
    fn check(_puzzle: &Self::Puzzle, _answers: &Value, _args: &Value) -> Option<Value> {
        None
    }

    /// A solution and its fewest moves, where the game has a solver. None: no solver.
    fn solve(_puzzle: &Self::Puzzle) -> Option<Value> {
        None
    }

    /// A game with waits on screen that are off the clock before their move comes (`waits`).
    const HAS_WAITS: bool = false;

    /// How much of the wait on screen now has gone by at `elapsed_ms` (the clock less what the
    /// moves before took off). Read only where `HAS_WAITS`.
    fn waits(_puzzle: &Self::Puzzle, _state: &Self::State, _elapsed_ms: i64) -> i64 {
        0
    }

    /// `timing`: the least a person takes at the puzzle (`min_time_ms`, 0: no floor) and, from a
    /// finished game's `state`, what was quicker than a person plays (`fast_play`, `{kind: what
    /// was seen}`; `{}` with no state). Facts only. None: the game has neither.
    fn timing(_puzzle: &Self::Puzzle, _state: Option<&Self::State>) -> Option<Value> {
        None
    }

    /// `hints`: the game's hints and what stops them now. None: the game has no hints.
    fn hint_kinds(
        _puzzle: &Self::Puzzle,
        _state: &Self::State,
        _elapsed_ms: i64,
    ) -> Option<HintKinds> {
        None
    }

    /// `copy`: one player's own copy of the day's puzzle (their items in an order of their own),
    /// from a seed. None: the game has none (every player plays the day as it is).
    fn copy(_puzzle: &Self::Puzzle, _seed: u64) -> Option<Self::Puzzle> {
        None
    }

    /// `issues`: what is wrong with a day's puzzle now (`{code, level, message, field}` each, level
    /// `bad`, `warn` or `info`); `args` is the whole call, for what the game compares the day
    /// with. None: the game has no such checks.
    fn issues(_puzzle: &Self::Puzzle, _args: &Value) -> Option<Vec<Value>> {
        None
    }

    /// A hint's content: the state with it recorded, and what to show. What a hint costs, when it
    /// unlocks and how many are allowed are the caller's. None: the game has no hints.
    fn hint(
        _puzzle: &Self::Puzzle,
        _state: &Self::State,
        _key: &str,
        _args: &Value,
    ) -> Option<Result<(Self::State, Value), Refused>> {
        None
    }
}

/// One of a game's hints for the `hints` call: why it can't be taken whatever else (`unavailable`: a
/// `{code}`, `used` for one already taken), as La Promo's `hint_unavailable`.
pub struct HintKind {
    pub key: &'static str,
    pub unavailable: Option<Value>,
}

/// What a game says of its hints: its own lock (La Promo's `hint_lock`: `{code}`), the try being
/// played (`current_try`, 1 where a game has none), how many hints the state holds and the hints.
pub struct HintKinds {
    pub current_try: i64,
    pub lock: Option<Value>,
    pub given: usize,
    /// The hints come in order (La Promo's `hints_in_order`): while one is still to be taken, the
    /// ones after it are locked (`{code: "in_order"}`).
    pub in_order: bool,
    pub keys: Vec<HintKind>,
}

/// A call's argument, parsed.
pub fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("bad `{key}`: {e}"))
}

/// The call's `state`, when it comes with one that parses (a submit game's `check` reads the hints
/// a state holds from it).
pub fn state_arg<S: DeserializeOwned>(args: &Value) -> Option<S> {
    serde_json::from_value(args.get("state")?.clone()).ok()
}

/// A logic puzzle's tap log and the time since the start on the server's clock, as a `check` call
/// carries them (`taps` a list or left out, `since_ms` a whole number or left out).
fn tap_args(args: &Value) -> Result<(), String> {
    if args
        .get("taps")
        .is_some_and(|t| !t.is_null() && !t.is_array())
    {
        return Err("bad `taps`: a list of taps, each {t_ms, cell, value}".into());
    }
    if args
        .get("since_ms")
        .is_some_and(|t| !t.is_null() && t.as_i64().is_none())
    {
        return Err("bad `since_ms`: a whole number of milliseconds".into());
    }
    Ok(())
}

/// The call's tap log (None: none sent).
pub fn taps_of(args: &Value) -> Option<&Vec<Value>> {
    args.get("taps")?.as_array()
}

/// A tap may claim a clock this far past the server's: the app's clock is the server's figure at the
/// start plus the time since, so it runs behind by the network, never ahead (La Promo's
/// `taplog.AHEAD_MS`).
const TAPS_AHEAD_MS: i64 = 3_000;
/// The log may go back this far from one tap to the next (`taplog.BACK_MS`).
const TAPS_BACK_MS: i64 = 250;

/// Whether a tap log's times are believable `since_ms` after the game started on the server's
/// clock (La Promo's `taplog.fits_clock`): whole milliseconds, none past it (and the slack), none
/// going back. `since_ms` None: the clock isn't known, no tap is past it.
pub fn fits_clock(taps: &[Value], since_ms: Option<i64>) -> bool {
    let mut last = 0;
    for tap in taps {
        let Some(t_ms) = whole(tap.get("t_ms"), 0, 1_000_000_000) else {
            return false;
        };
        if since_ms.is_some_and(|s| t_ms > s + TAPS_AHEAD_MS) || t_ms < last - TAPS_BACK_MS {
            return false;
        }
        last = last.max(t_ms);
    }
    true
}

fn puzzle_arg<G: Game>(args: &Value) -> Result<G::Puzzle, String> {
    let puzzle: G::Puzzle = arg(args, "puzzle")?;
    if G::fits(&puzzle, None) {
        Ok(puzzle)
    } else {
        Err("bad `puzzle`: it doesn't hold together".into())
    }
}

fn both_args<G: Game>(args: &Value) -> Result<(G::Puzzle, G::State), String> {
    let puzzle: G::Puzzle = arg(args, "puzzle")?;
    let state: G::State = arg(args, "state")?;
    if G::fits(&puzzle, Some(&state)) {
        Ok((puzzle, state))
    } else {
        Err("bad `state`: it doesn't fit the puzzle".into())
    }
}

/// The game's call `name` (`make`, `view`…) on `args`; None when the game doesn't offer it.
pub fn serve<G: Game>(name: &str, args: &Value) -> Option<Result<Value, String>> {
    match name {
        "make" => Some(make::<G>(args)),
        "start" => Some(puzzle_arg::<G>(args).map(|p| json!(G::start(&p)))),
        "view" => Some(both_args::<G>(args).map(|(p, s)| G::view(&p, &s))),
        "result" => Some(both_args::<G>(args).map(|(p, s)| G::result(&p, &s))),
        "reveal" => Some(both_args::<G>(args).map(|(p, s)| G::reveal(&p, &s))),
        "move" => step::<G>(args),
        "check" => match puzzle_arg::<G>(args).and_then(|p| tap_args(args).map(|_| p)) {
            Ok(p) => G::check(&p, args.get("answers").unwrap_or(&Value::Null), args).map(Ok),
            Err(e) => Some(Err(e)),
        },
        "solve" => match puzzle_arg::<G>(args) {
            Ok(p) => G::solve(&p).map(Ok),
            Err(e) => Some(Err(e)),
        },
        "hint" => hint::<G>(args),
        "hints" => hints::<G>(args),
        "timing" => timing::<G>(args),
        "waits" => waits::<G>(args),
        "copy" => copy::<G>(args),
        "issues" => match puzzle_arg::<G>(args) {
            Ok(p) => G::issues(&p, args).map(|list| Ok(json!(list))),
            Err(e) => Some(Err(e)),
        },
        _ => None,
    }
}

/// `waits {puzzle, state, elapsed_ms}`: for a game with waits on screen that come off the clock
/// before their move does (Keep Track, Signal): `waiting_ms`, how much of the wait on screen has
/// gone by at `elapsed_ms` (the clock less what the moves before took off), and `played_ms`, the
/// clock less that wait: the time the player has been playing.
fn waits<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    if !G::HAS_WAITS {
        return None;
    }
    Some((|| {
        let (puzzle, state) = both_args::<G>(args)?;
        let elapsed_ms: i64 = arg(args, "elapsed_ms")?;
        let waiting = G::waits(&puzzle, &state, elapsed_ms).max(0);
        Ok(json!({"waiting_ms": waiting, "played_ms": (elapsed_ms - waiting).max(0)}))
    })())
}

/// `timing {puzzle, state?}`.
fn timing<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    let puzzle = match puzzle_arg::<G>(args) {
        Ok(p) => p,
        Err(e) => return Some(Err(e)),
    };
    let state = match args.get("state") {
        None | Some(Value::Null) => None,
        Some(_) => match both_args::<G>(args) {
            Ok((_, s)) => Some(s),
            Err(e) => return Some(Err(e)),
        },
    };
    G::timing(&puzzle, state.as_ref()).map(Ok)
}

/// `hints {puzzle, state, elapsed_ms?, used?, max?}`: each of the game's hints with `state`
/// (`available`, `used` or `locked`) and `why` (a `{code}`: the game's own reason, `max` when the
/// caller's most (`max`) are taken (`used`, the hints the state holds if left out), or the game's
/// lock), as La Promo's `hints.kinds`; and the game's lock and the try. Costs and when hints
/// unlock by the clock or the try (`try` says which) are the caller's.
fn hints<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    let (puzzle, state) = match both_args::<G>(args) {
        Ok(both) => both,
        Err(e) => return Some(Err(e)),
    };
    let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
    let kinds = G::hint_kinds(&puzzle, &state, elapsed_ms)?;
    let count = |key: &str| args.get(key).and_then(Value::as_u64).map(|n| n as usize);
    let (used, most) = (count("used").unwrap_or(kinds.given), count("max"));
    let full = most.is_some_and(|m| used >= m);
    let mut earlier_open = false; // in order: a hint before this one is still to be taken
    let list: Vec<Value> = kinds
        .keys
        .iter()
        .map(|k| {
            let (state, why) = match (&k.unavailable, &kinds.lock) {
                (Some(why), _) if why["code"] == "used" => ("used", why.clone()),
                (Some(why), _) => ("locked", why.clone()),
                (None, _) if full => ("locked", json!({"code": "max", "max": most})),
                (None, Some(lock)) => ("locked", lock.clone()),
                (None, None) if kinds.in_order && earlier_open => {
                    ("locked", json!({"code": "in_order"}))
                }
                (None, None) => ("available", Value::Null),
            };
            earlier_open |= state != "used";
            json!({"key": k.key, "state": state, "why": why})
        })
        .collect();
    Some(Ok(
        json!({"try": kinds.current_try, "lock": kinds.lock, "given": kinds.given, "hints": list}),
    ))
}

/// `copy {puzzle, seed}`: a player's own copy of the day's puzzle.
fn copy<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    let puzzle = match puzzle_arg::<G>(args) {
        Ok(p) => p,
        Err(e) => return Some(Err(e)),
    };
    let seed: u64 = match arg(args, "seed") {
        Ok(s) => s,
        Err(e) => return Some(Err(e)),
    };
    G::copy(&puzzle, seed).map(|c| Ok(json!(c)))
}

fn make<G: Game>(args: &Value) -> Result<Value, String> {
    let seed: u64 = arg(args, "seed")?;
    let settings: G::Settings = match args.get("settings") {
        None | Some(Value::Null) => G::Settings::default(),
        Some(s) => serde_json::from_value(s.clone()).map_err(|e| format!("bad `settings`: {e}"))?,
    };
    let content = args.get("content").unwrap_or(&Value::Null);
    G::make(seed, &settings, content).map(|p| json!(p))
}

fn step<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    let (puzzle, state) = match both_args::<G>(args) {
        Ok(both) => both,
        Err(e) => return Some(Err(e)),
    };
    let elapsed_ms = match args.get("elapsed_ms") {
        None | Some(Value::Null) => 0,
        Some(v) => match v.as_i64() {
            Some(ms) => ms,
            None => {
                return Some(Err(
                    "bad `elapsed_ms`: a whole number of milliseconds".into()
                ));
            }
        },
    };
    let mv = args.get("move").unwrap_or(&Value::Null);
    let moved = G::step(&puzzle, &state, mv, elapsed_ms, args)?;
    Some(Ok(match moved {
        Ok(s) => {
            json!({"state": s.state, "answer": s.answer, "finished": s.finished, "pause_ms": s.pause_ms})
        }
        Err(r) => {
            let mut error = json!({"code": r.code, "message": r.message});
            if let Some(state) = r.state {
                error["state"] = state;
            }
            json!({"error": error})
        }
    }))
}

fn hint<G: Game>(args: &Value) -> Option<Result<Value, String>> {
    let (puzzle, state) = match both_args::<G>(args) {
        Ok(both) => both,
        Err(e) => return Some(Err(e)),
    };
    let key: String = match arg(args, "key") {
        Ok(k) => k,
        Err(e) => return Some(Err(e)),
    };
    let given = G::hint(&puzzle, &state, &key, args)?;
    Some(Ok(match given {
        Ok((state, hint)) => json!({"state": state, "hint": hint}),
        Err(r) => json!({"error": {"code": r.code, "message": r.message}}),
    }))
}

/// Seeds a Mossgrid level or day tries before it gives up (La Promo's `make` leaves a seed empty now and
/// then: a Mirrors board that never came, a Light Toggle that lit nothing).
const SEEDS_TRIED: u64 = 20;

/// The puzzle of a Mossgrid level (or of a day, as hard as a level): `G::make` from `seed`, and from the
/// seeds after it while a seed makes none.
pub fn made<G: Game>(seed: u64, settings: &G::Settings) -> Result<G::Puzzle, String> {
    made_with::<G>(seed, settings, &Value::Null)
}

/// `made`, with the `content` the game takes beside its settings (Equation's weekday row).
pub fn made_with<G: Game>(
    seed: u64,
    settings: &G::Settings,
    content: &Value,
) -> Result<G::Puzzle, String> {
    let mut last = String::new();
    for next in 0..SEEDS_TRIED {
        match G::make(seed.wrapping_add(next), settings, content) {
            Ok(puzzle) => return Ok(puzzle),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Mossgrid's `level {level}` and `daily {day, like}` for a game that plays by the contract, as the answer
/// `{puzzle, …}`: the puzzle `make` gives from the level's seed (`daily`: the day's) with the settings and
/// content `row` gives for the level (`daily`: as hard as level `like`), and what `extra` adds beside it (what
/// clears the level, the game's clock). None for any other call.
pub fn levelled<G: Game>(
    key: &str,
    name: &str,
    args: &Value,
    row: fn(u32) -> (G::Settings, Value),
    extra: fn(u32, &G::Puzzle) -> Value,
) -> Option<Result<Value, String>> {
    let made = |level: u32, seed: u64| -> Result<Value, String> {
        let (settings, content) = row(level);
        let puzzle = made_with::<G>(seed, &settings, &content)?;
        let mut answer = extra(level, &puzzle);
        answer["puzzle"] = json!(puzzle);
        Ok(answer)
    };
    match name {
        "level" => Some(crate::level_arg(args).and_then(|n| made(n, level_seed(key, n)))),
        "daily" => Some(crate::like_arg(args).and_then(|like| {
            let day: u32 = arg(args, "day")?;
            made(like, level_seed(&format!("{key}.daily"), day))
        })),
        _ => None,
    }
}

/// One of `issues`' entries: `{code, level, message, field}` (`field` null).
pub fn issue(code: &str, level: &str, message: &str) -> Value {
    json!({"code": code, "level": level, "message": message, "field": null})
}

/// `timing`'s answer for a game that has a floor (`min_time_ms`) and no `fast_play`.
pub fn floor(min_time_ms: i64) -> Value {
    json!({"min_time_ms": min_time_ms, "fast_play": {}})
}

/// A submit game's answers as a set of cells: La Promo's `kit.int_list(kit.answers_list(…))` on a
/// board of `cells` cells, with the repeats gone (the games read them as a `set`); None when it
/// isn't such a list (a malformed list is no answer).
pub fn cell_set(answers: &Value, cells: usize) -> Option<std::collections::BTreeSet<usize>> {
    let list = int_list(answers, 0, cells as i64 - 1, cells)?;
    Some(list.into_iter().map(|k| k as usize).collect())
}

// ---------------------------------------------------------------- reading a move like La Promo's kit

/// `value` as a list of whole numbers in `lo..=hi`, at most `max_len` of them; None when it isn't
/// one (La Promo's `kit.int_list`: a number that isn't whole, a bool or a text is not a number).
pub fn int_list(value: &Value, lo: i64, hi: i64, max_len: usize) -> Option<Vec<i64>> {
    let list = value.as_array()?;
    if list.len() > max_len {
        return None;
    }
    list.iter()
        .map(|v| v.as_i64().filter(|n| (lo..=hi).contains(n)))
        .collect()
}

/// `value` as a whole number in `lo..=hi` (`kit.is_int`).
pub fn whole(value: Option<&Value>, lo: i64, hi: i64) -> Option<i64> {
    value?.as_i64().filter(|n| (lo..=hi).contains(n))
}

/// Python's `round` of a float: halves go to the even number (3.5 → 4, 2.5 → 2). Written out
/// because `f64::round_ties_even` and a cast of its result to `i64` don't build to plain JS
/// (`build-js.sh`'s wasm2js), and the answers are milliseconds: well inside an `i32`.
pub fn round_half_even(x: f64) -> i64 {
    let floor = x.floor();
    let rest = x - floor;
    let up = rest > 0.5 || (rest == 0.5 && (floor as i32) % 2 != 0);
    i64::from((if up { floor + 1.0 } else { floor }) as i32)
}

/// Python's `str.strip()`: whitespace as Python reads it (Rust's `trim` leaves \x1c to \x1f).
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c))
}
