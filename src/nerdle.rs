//! Nerdle: find the hidden equation, such as 12+35=47, in so many tries. Every guess must be a true
//! equation of the same length (× and ÷ before + and −, the right side one number); each character
//! is marked green (right spot), yellow (elsewhere) or grey (not in it). A step game: each guess is
//! a move; a refused guess uses no try. The same rules as La Promo's
//! `apps/api/app/games/nerdle/game.py` (tests/contract/nerdle.rs checks them against it). Points
//! (found: by the tries left; not found: by the best row's greens) are the caller's.
//!
//! No `content`: the equation is made from the seed.

use crate::arith::Frac;
use crate::game::{Game, HintKinds, Moved, Step, issue, playing, py_strip, refuse};
use crate::marks::{Mark, mark};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ATTEMPTS: usize = 50_000; // random equations tried before the fallback

/// The plain equation of each length, when no random one comes out.
fn fallback(length: usize) -> &'static str {
    match length {
        5 => "1+2=3",
        6 => "12-3=9",
        7 => "12+3=15",
        9 => "123-45=78",
        10 => "123+45=168",
        _ => "12+35=47",
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: a guess at or after it is the last.
    pub time_limit_s: i64,
    /// Characters, `=` included.
    pub length: usize,
    /// Tries.
    pub guesses: usize,
    /// The operators the answer may use: `+-`, `+-*` or `+-*/`.
    pub ops: String,
    /// 35+12=47 wins when the answer is 12+35=47.
    pub commutative: bool,
    /// Green tiles stay in place in later guesses.
    pub hard_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 300,
            length: 8,
            guesses: 6,
            ops: "+-*/".into(),
            commutative: true,
            hard_mode: false,
        }
    }
}

// ---------------------------------------------------------------- the arithmetic

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tok {
    Num(i128),
    Op(char),
}

/// Numbers and operators, alternating from a number; None when malformed or a number has a
/// leading zero.
pub fn tokens(expr: &str) -> Option<Vec<Tok>> {
    let b = expr.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let mut want_number = true;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if !want_number || (i - start > 1 && b[start] == b'0') {
                return None;
            }
            out.push(Tok::Num(expr[start..i].parse().ok()?));
        } else if matches!(b[i], b'+' | b'-' | b'*' | b'/') {
            if want_number {
                return None;
            }
            out.push(Tok::Op(b[i] as char));
            i += 1;
        } else {
            return None;
        }
        want_number = !want_number;
    }
    (!want_number).then_some(out)
}

/// The exact value, × and ÷ first; None on a division by zero (or, `whole_steps`, one that isn't
/// exact).
pub fn evaluate(tk: &[Tok], whole_steps: bool) -> Option<Frac> {
    let num = |t: &Tok| match t {
        Tok::Num(n) => *n,
        Tok::Op(_) => 0,
    };
    let mut total = Frac::int(0);
    let mut term = Frac::int(num(&tk[0]));
    let mut sign = 1;
    for i in (1..tk.len()).step_by(2) {
        let (op, b) = (tk[i], num(&tk[i + 1]));
        match op {
            Tok::Op('*') => term = term.mul(Frac::int(b)),
            Tok::Op('/') => {
                term = term.div(Frac::int(b))?;
                if whole_steps && term.d != 1 {
                    return None;
                }
            }
            _ => {
                total = total.add(Frac::int(sign).mul(term));
                sign = if op == Tok::Op('+') { 1 } else { -1 };
                term = Frac::int(b);
            }
        }
    }
    Some(total.add(Frac::int(sign).mul(term)))
}

/// `0` followed by a digit, at the start or after a non-digit (`(^|\D)0\d`).
fn leading_zero(text: &str) -> bool {
    let b = text.as_bytes();
    (0..b.len().saturating_sub(1)).any(|i| {
        b[i] == b'0' && b[i + 1].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_digit())
    })
}

/// Why a guess isn't a true equation, or None when it is.
pub fn why_not(guess: &str) -> Option<&'static str> {
    if guess.matches('=').count() != 1 {
        return Some("Use exactly one =.");
    }
    let (left, right) = guess.split_once('=')?;
    if right.is_empty() || !right.bytes().all(|b| b.is_ascii_digit()) {
        return Some("The right side must be a number.");
    }
    if right.len() > 1 && right.starts_with('0') {
        return Some("No leading zeros.");
    }
    let Some(tk) = tokens(left) else {
        return Some(if leading_zero(left) {
            "No leading zeros."
        } else {
            "That is not an equation."
        });
    };
    if tk.len() < 3 {
        return Some("Use at least one operator.");
    }
    let Some(value) = evaluate(&tk, false) else {
        return Some("Division by zero.");
    };
    if value != Frac::int(right.parse().ok()?) {
        return Some("The sides are not equal.");
    }
    None
}

/// The same text for rearrangements that keep the value (12+35=47, 35+12=47).
pub fn canonical(eq: &str) -> String {
    let Some((left, right)) = eq.split_once('=') else {
        return eq.into();
    };
    let Some(tk) = tokens(left) else {
        return eq.into();
    };
    let show = |t: &Tok| match t {
        Tok::Num(n) => n.to_string(),
        Tok::Op(c) => c.to_string(),
    };
    let mut terms: Vec<String> = vec![];
    let mut factors = vec![format!("*{}", show(&tk[0]))];
    let mut sign = '+';
    let join = |factors: &mut Vec<String>| {
        factors.sort();
        factors.concat()
    };
    for i in (1..tk.len()).step_by(2) {
        let Tok::Op(op) = tk[i] else { continue };
        if op == '*' || op == '/' {
            factors.push(format!("{op}{}", show(&tk[i + 1])));
        } else {
            terms.push(format!("{sign}{}", join(&mut factors)));
            sign = op;
            factors = vec![format!("*{}", show(&tk[i + 1]))];
        }
    }
    terms.push(format!("{sign}{}", join(&mut factors)));
    terms.sort();
    format!("{}={right}", terms.join("|"))
}

/// A random true equation of `length` characters using only `ops` (whole steps, no ×1, ÷1, a−a or
/// a÷a): the equation and whether it is the fallback.
pub fn make_equation(rng: &mut Rng, length: usize, ops: &str) -> (String, bool) {
    let op_chars: Vec<char> = ops.chars().collect();
    let has_md = ops.contains('*') || ops.contains('/');
    for _ in 0..ATTEMPTS {
        let right_len = rng.between(1, 1.max(3.min(length as i64 - 4))) as usize;
        let left_len = length - 1 - right_len;
        let most = left_len.div_ceil(2);
        if most < 2 {
            continue;
        }
        let k = rng.between(2, most.min(4) as i64) as usize;
        let mut digits = left_len as i64 - (k as i64 - 1);
        let mut sizes = vec![];
        for i in 0..k {
            let rest = (k - i - 1) as i64;
            let size = if i == k - 1 {
                digits
            } else {
                rng.between(1, 1.max(3.min(digits - rest)))
            };
            sizes.push(size);
            digits -= size;
        }
        if sizes.iter().any(|&s| !(1..=3).contains(&s)) {
            continue;
        }
        let mut tk: Vec<Tok> = vec![];
        for (i, &size) in sizes.iter().enumerate() {
            if i > 0 {
                tk.push(Tok::Op(*rng.pick(&op_chars)));
            }
            tk.push(Tok::Num(if size == 1 {
                rng.between(1, 9)
            } else {
                rng.between(10i64.pow(size as u32 - 1), 10i64.pow(size as u32) - 1)
            } as i128));
        }
        let trivial = (1..tk.len()).step_by(2).any(|i| {
            let (Tok::Op(op), Tok::Num(a), Tok::Num(b)) = (tk[i], tk[i - 1], tk[i + 1]) else {
                return false;
            };
            ((op == '*' || op == '/') && (a == 1 || b == 1)) || ((op == '-' || op == '/') && a == b)
        });
        if trivial {
            continue;
        }
        let Some(value) = evaluate(&tk, true) else {
            continue;
        };
        if value.d != 1 || value.n < 0 {
            continue;
        }
        let left: String = tk
            .iter()
            .map(|t| match t {
                Tok::Num(n) => n.to_string(),
                Tok::Op(c) => c.to_string(),
            })
            .collect();
        let eq = format!("{left}={}", value.n);
        if eq.len() != length {
            continue;
        }
        // with × or ÷ on, most answers use one
        if has_md && !eq.contains('*') && !eq.contains('/') && rng.unit() < 0.6 {
            continue;
        }
        return (eq, false);
    }
    (fallback(length).into(), true)
}

// ---------------------------------------------------------------- the game

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub equation: String,
    pub length: usize,
    pub max_tries: usize,
    /// No random equation came out: this is the plain one.
    pub fallback: bool,
    pub hard_mode: bool,
    pub commutative: bool,
    pub time_limit_s: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub guesses: Vec<String>,
    pub marks: Vec<Vec<Mark>>,
    pub solved: bool,
    pub finished: bool,
}

/// The places the green marks found with the character in each, in the order they were found.
fn greens(s: &State) -> Vec<(usize, char)> {
    let mut out: Vec<(usize, char)> = vec![];
    for (guess, marks) in s.guesses.iter().zip(&s.marks) {
        for (i, (ch, m)) in guess.chars().zip(marks).enumerate() {
            if *m == Mark::Right {
                match out.iter_mut().find(|(at, _)| *at == i) {
                    Some(found) => found.1 = ch,
                    None => out.push((i, ch)),
                }
            }
        }
    }
    out
}

pub struct Nerdle;

impl Game for Nerdle {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(5..=10).contains(&s.length)
            || !(3..=10).contains(&s.guesses)
            || !["+-", "+-*", "+-*/"].contains(&s.ops.as_str())
        {
            return Err(
                "time_limit_s is 10 to 900, length 5 to 10, guesses 3 to 10, ops +-, +-* or +-*/"
                    .into(),
            );
        }
        let (equation, fallback) = make_equation(&mut Rng::new(seed), s.length, &s.ops);
        Ok(Puzzle {
            equation,
            length: s.length,
            max_tries: s.guesses,
            fallback,
            hard_mode: s.hard_mode,
            commutative: s.commutative,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        p.equation.is_ascii()
            && p.equation.len() == p.length
            && p.max_tries > 0
            && state.is_none_or(|s| {
                s.guesses.len() <= p.max_tries
                    && s.guesses.len() == s.marks.len()
                    && s.guesses
                        .iter()
                        .zip(&s.marks)
                        .all(|(g, m)| g.chars().count() == p.length && m.len() == p.length)
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            guesses: vec![],
            marks: vec![],
            solved: false,
            finished: false,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let locks = p.hard_mode.then(|| {
            let g = greens(s);
            (0..p.length)
                .map(|i| {
                    g.iter()
                        .find(|(at, _)| *at == i)
                        .map(|(_, ch)| ch.to_string())
                })
                .collect::<Vec<_>>()
        });
        json!({"length": p.length, "max_tries": p.max_tries, "guesses": s.guesses,
               "marks": s.marks, "tries_left": p.max_tries.saturating_sub(s.guesses.len()),
               "solved": s.solved, "finished": s.finished, "locks": locks, "given_rows": 0})
    }

    /// `{guess: "12+35=47"}`: a true equation of the day's length. A refused guess uses no try; a
    /// rearranged answer wins when the settings take them.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(guess(p, s, mv, elapsed_ms))
    }

    /// Whether it was found, the tries used and the most greens in one row.
    fn result(_p: &Puzzle, s: &State) -> Value {
        let greens = s
            .marks
            .iter()
            .map(|row| row.iter().filter(|m| **m == Mark::Right).count())
            .max()
            .unwrap_or(0);
        json!({"solved": s.solved, "tries": s.guesses.len(), "greens": greens})
    }

    fn reveal(p: &Puzzle, _s: &State) -> Value {
        json!({"equation": p.equation})
    }

    /// No hints: `hints` only says the try being played (the guesses made, plus one).
    fn hint_kinds(_p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: s.guesses.len() as i64 + 1,
            lock: None,
            given: 0,
            in_order: false,
            keys: vec![],
        })
    }

    /// A day that plays the plain equation because no random one came out.
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        Some(if p.fallback {
            vec![issue(
                "fallback",
                "warn",
                "No random equation came out: this day plays a plain one.",
            )]
        } else {
            vec![]
        })
    }
}

fn guess(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let raw = mv.get("guess").and_then(Value::as_str);
    let text = raw.map_or("", py_strip);
    if text.chars().count() != p.length
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-*/=".contains(&b))
    {
        return Err(refuse(
            "invalid_guess",
            format!("Use all {} characters.", p.length),
        ));
    }
    if let Some(problem) = why_not(text) {
        return Err(refuse("not_an_equation", problem));
    }
    if p.hard_mode {
        for (i, ch) in greens(s) {
            if text.as_bytes()[i] as char != ch {
                return Err(refuse(
                    "not_an_equation",
                    format!("Hard mode: keep {ch} in box {}.", i + 1),
                ));
            }
        }
    }
    let won = text == p.equation || (p.commutative && canonical(text) == canonical(&p.equation));
    let marks = if won {
        vec![Mark::Right; p.length]
    } else {
        let (g, a): (Vec<char>, Vec<char>) = (text.chars().collect(), p.equation.chars().collect());
        mark(&g, &a)
    };
    let mut new = s.clone();
    new.guesses.push(text.into());
    new.marks.push(marks.clone());
    new.solved = won;
    // in the grace after the clock a guess counts, then the game is over
    let late = elapsed_ms >= p.time_limit_s * 1000;
    new.finished = won || new.guesses.len() >= p.max_tries || late;
    let answer = json!({"marks": marks, "tries_left": p.max_tries.saturating_sub(new.guesses.len()),
                        "solved": won, "rearranged": won && text != p.equation, "finished": new.finished});
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}
