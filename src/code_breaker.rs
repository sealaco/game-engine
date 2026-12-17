//! Code Breaker: a secret code of colours or digits; after each guess the player learns how many
//! symbols are right and in place, and how many are right but in the wrong place (not which
//! ones). The same rules as the server's `apps/api/app/games/code_breaker/game.py`
//! (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A random code: `length` symbols of 0..symbols, each at most once unless `repeats`.
pub fn make_secret(rng: &mut Rng, length: usize, symbols: usize, repeats: bool) -> Vec<usize> {
    if repeats {
        return (0..length).map(|_| rng.below(symbols)).collect();
    }
    let mut pool: Vec<usize> = (0..symbols).collect();
    for i in 0..length {
        let j = i + rng.below(symbols - i);
        pool.swap(i, j);
    }
    pool.truncate(length);
    pool
}

/// (right and in place, right but in the wrong place).
pub fn clue(secret: &[usize], guess: &[usize]) -> [usize; 2] {
    let exact = secret.iter().zip(guess).filter(|(s, g)| s == g).count();
    let top = secret.iter().chain(guess).max().map_or(0, |&m| m + 1);
    let (mut a, mut b) = (vec![0; top], vec![0; top]);
    secret.iter().for_each(|&s| a[s] += 1);
    guess.iter().for_each(|&g| b[g] += 1);
    let common: usize = (0..top).map(|k| a[k].min(b[k])).sum();
    [exact, common - exact]
}

/// How many codes there are.
pub fn code_space(length: usize, symbols: usize, repeats: bool) -> u64 {
    if repeats {
        (symbols as u64).pow(length as u32)
    } else {
        (0..length).map(|i| (symbols - i) as u64).product()
    }
}

/// A guess the code's rules allow: the code's length, symbols in range, no repeats unless allowed.
pub fn valid_guess(length: usize, symbols: usize, repeats: bool, guess: &[usize]) -> bool {
    guess.len() == length
        && guess.iter().all(|&g| g < symbols)
        && (repeats || (0..length).all(|i| !guess[..i].contains(&guess[i])))
}

/// Every code, in order (the first symbol changing slowest).
fn codes(length: usize, symbols: usize, repeats: bool) -> impl Iterator<Item = Vec<usize>> {
    (0..code_space(length, symbols, true)).filter_map(move |mut k| {
        let mut code = vec![0; length];
        for slot in code.iter_mut().rev() {
            *slot = (k % symbols as u64) as usize;
            k /= symbols as u64;
        }
        valid_guess(length, symbols, repeats, &code).then_some(code)
    })
}

/// How many codes still fit every clue so far.
pub fn codes_left(
    length: usize,
    symbols: usize,
    repeats: bool,
    guesses: &[Vec<usize>],
    clues: &[[usize; 2]],
) -> usize {
    codes(length, symbols, repeats)
        .filter(|c| guesses.iter().zip(clues).all(|(g, k)| clue(c, g) == *k))
        .count()
}

/// The guesses a player who always tries the first code fitting every clue makes to crack it.
pub fn solve(secret: &[usize], symbols: usize, repeats: bool) -> Vec<Vec<usize>> {
    let (mut guesses, mut clues): (Vec<Vec<usize>>, Vec<[usize; 2]>) = (vec![], vec![]);
    loop {
        let next = codes(secret.len(), symbols, repeats)
            .find(|c| guesses.iter().zip(&clues).all(|(g, k)| clue(c, g) == *k))
            .expect("the secret always fits");
        let k = clue(secret, &next);
        guesses.push(next);
        if k[0] == secret.len() {
            return guesses;
        }
        clues.push(k);
    }
}

// ---------------------------------------------------------------- levels

/// A level: crack `secret` within `max_guesses`; `par` guesses earn 3 stars.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub length: usize,
    pub symbols: usize,
    pub repeats: bool,
    pub max_guesses: usize,
    pub par: usize,
    pub secret: Vec<usize>,
}

/// A level's (length, symbols, repeats, max guesses, par), from 1: the server's easy, medium and
/// hard codes.
fn level_row(level: u32) -> (usize, usize, bool, usize, usize) {
    match level {
        0..=8 => (3, 6, false, 10, 4),
        9..=22 => (4, 6, false, 10, 5),
        23..=36 => (4, 6, true, 10, 6),
        37..=44 => (5, 7, true, 12, 7),
        _ => (5, 8, true, 12, 7),
    }
}

fn make(rng: &mut Rng, like: u32) -> Level {
    let (length, symbols, repeats, max_guesses, par) = level_row(like);
    Level {
        length,
        symbols,
        repeats,
        max_guesses,
        par,
        secret: make_secret(rng, length, symbols, repeats),
    }
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("code_breaker", level), level)
}

/// The daily code (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("code_breaker.daily", day), like)
}

/// Stars for a code cracked in `guesses`: as Tube Sort's.
pub fn stars(par: usize, guesses: usize) -> u8 {
    crate::tube_sort::stars(par, guesses)
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, HintKinds, Moved, Step, int_list, playing, refuse, serve};
use serde_json::{Value, json};

/// La Promo's settings the rules read (its points, screen and `par_s` stay with the caller).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub length: usize,
    pub symbols: usize,
    pub repeats: bool,
    pub max_guesses: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 360,
            length: 4,
            symbols: 6,
            repeats: false,
            max_guesses: 10,
        }
    }
}

/// The day's code as La Promo's content has it, with the clock.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub secret: Vec<usize>,
    pub length: usize,
    pub symbols: usize,
    pub repeats: bool,
    pub max_guesses: usize,
    pub time_limit_s: i64,
}

/// The guesses made and the clue each got (`[exact, near]`), whether it is over and cracked (and
/// when, on the clock).
#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub guesses: Vec<Vec<usize>>,
    pub clues: Vec<[usize; 2]>,
    pub finished: bool,
    pub won: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won_ms: Option<i64>,
}

pub struct CodeBreaker;

impl Game for CodeBreaker {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(3..=6).contains(&s.length)
            || !(6..=10).contains(&s.symbols)
            || !(6..=15).contains(&s.max_guesses)
            || !(10..=900).contains(&s.time_limit_s)
            || (!s.repeats && s.length > s.symbols)
        {
            return Err(
                "length 3 to 6, symbols 6 to 10, max_guesses 6 to 15, time_limit_s 10 to 900"
                    .into(),
            );
        }
        Ok(Day {
            secret: make_secret(&mut Rng::new(seed), s.length, s.symbols, s.repeats),
            length: s.length,
            symbols: s.symbols,
            repeats: s.repeats,
            max_guesses: s.max_guesses,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        (1..=6).contains(&d.length)
            && (2..=10).contains(&d.symbols)
            && d.max_guesses >= 1
            && valid_guess(d.length, d.symbols, true, &d.secret)
            && state.is_none_or(|s| {
                s.guesses.len() == s.clues.len()
                    && s.guesses.len() <= d.max_guesses
                    && s.guesses
                        .iter()
                        .all(|g| valid_guess(d.length, d.symbols, true, g))
            })
    }

    fn start(_d: &Day) -> State {
        State {
            guesses: vec![],
            clues: vec![],
            finished: false,
            won: false,
            won_ms: None,
        }
    }

    fn view(d: &Day, s: &State) -> Value {
        json!({"length": d.length, "symbols": d.symbols, "repeats": d.repeats,
               "max_guesses": d.max_guesses, "guesses": s.guesses, "clues": s.clues,
               "finished": s.finished, "won": s.won})
    }

    /// `{guess: [symbol, …]}`: the code's length of symbols (each once when the code has no
    /// repeats). A refused guess (`invalid_guess`, `no_repeats`) uses no try. The answer is the
    /// clue (`exact`, `near`) and the guesses left; the move at or past the clock ends the game.
    fn step(
        d: &Day,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some((|| {
            playing(s.finished)?;
            let guess = int_list(
                mv.get("guess").unwrap_or(&Value::Null),
                0,
                d.symbols as i64 - 1,
                d.length,
            )
            .filter(|g| g.len() == d.length)
            .ok_or_else(|| refuse("invalid_guess", format!("Fill all {} slots.", d.length)))?;
            let guess: Vec<usize> = guess.into_iter().map(|g| g as usize).collect();
            if !valid_guess(d.length, d.symbols, d.repeats, &guess) {
                return Err(refuse(
                    "no_repeats",
                    "Each symbol at most once: this code has no repeats.",
                ));
            }
            let [exact, near] = clue(&d.secret, &guess);
            let mut next = s.clone();
            next.guesses.push(guess);
            next.clues.push([exact, near]);
            next.won = exact == d.length;
            let late = elapsed_ms >= d.time_limit_s * 1000;
            next.finished = next.won || next.guesses.len() >= d.max_guesses || late;
            if next.won {
                next.won_ms = Some(elapsed_ms);
            }
            let answer = json!({"exact": exact, "near": near,
                "guesses_left": d.max_guesses - next.guesses.len(),
                "won": next.won, "finished": next.finished});
            Ok(Step {
                finished: next.finished,
                state: next,
                answer,
                pause_ms: 0,
            })
        })())
    }

    /// Whether it was cracked (`won`, `won_ms` on the clock) in how many `guesses` of the most,
    /// and the best guess's symbols in place (`best_exact`) of the code's `length`.
    fn result(d: &Day, s: &State) -> Value {
        json!({"won": s.won, "won_ms": s.won_ms, "guesses": s.guesses.len(),
               "max_guesses": d.max_guesses, "length": d.length,
               "best_exact": s.clues.iter().map(|c| c[0]).max().unwrap_or(0),
               "finished": s.finished})
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"secret": d.secret})
    }

    /// No hints: `hints` only says the try being played (the guesses made, plus one).
    fn hint_kinds(_d: &Day, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: s.guesses.len() as i64 + 1,
            lock: None,
            given: 0,
            in_order: false,
            keys: vec![],
        })
    }
}

/// Every `code_breaker.*` call of the contract (Mossgrid's `clue`, `codes_left`, `level`,
/// `daily` and `stars` are not its names and fall through).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<CodeBreaker>(name, args)
}
