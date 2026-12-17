//! Equation: find the day's hidden equation, 6 or 8 characters such as `9*3=27`. Every guess must
//! be a true equation (a refused one uses no try) with only the day's operations, and is marked
//! symbol by symbol (`marks::mark`). A step game: each guess, hint is a move. The same rules as La
//! Promo's `apps/api/app/games/equation/{game,shapes}.py` and `common/arith.py`
//! (tests/contract/equation.rs checks them against it). Points (the try's, the time bonus, the
//! hints' cost, the not-found places) are the caller's: `result` gives the facts they come from.
//!
//! `content` is optional, all of it: `{row, equation, starter, avoid, promo, message}`.
//! - `row`: the weekday's row of La Promo's table, `{length: 6 | 8, starter, show_eq}` (default:
//!   Wednesday's, `{6, true, false}`);
//! - `equation`: the day's equation when the caller picks it (a pin, the team's own); it must be
//!   playable with the day's operations. Without it the engine draws one;
//! - `starter`: the first guess the caller picks (the team's own), used when the day plays one and
//!   it fits the equation; else the engine picks the best one;
//! - `avoid`: equations not to draw (those played within 60 days);
//! - `promo`: the season's promo year: the drawn equation makes its last two digits (6 characters,
//!   8 when fewer than 3 six-character ones exist);
//! - `message`: shown by `reveal` once found (a promo day's message is made from the settings'
//!   `promo_message`);
//! - `mine_id`, `starter_id`, `picked`: where the day's equation and first guess came from (the
//!   ids of the team's own equations they are, and whether the CRM picked the day's): what
//!   `issues` checks against the team's equations as they are now.

use crate::arith::Frac;
use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, playing, refuse, whole};
use crate::marks::{Mark, mark};
use crate::quiz;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const OPS: [char; 4] = ['+', '-', '*', '/'];
const PROMO_MIN: usize = 3; // a promo day with fewer equations of its length making the promo plays 8 characters
const DEFAULT_PROMO_MESSAGE: &str = "🎓 {result}: that's your promo! Class of 20{result}.";

/// The left sides of hidden equations (`#` is a digit), by length. The day's shape is drawn first,
/// evenly: among all 8-character equations nearly two in three would be `##+##` or `##-##`.
fn shapes(length: usize) -> &'static [&'static str] {
    match length {
        6 => &["#+#", "#*#", "##-#", "##/#"],
        8 => &[
            "##+##", "##-##", "#*#+#", "#*#-#", "#+#*#", "##-#*#", "#*#*#", "###/#", "##*#",
            "##/#+#",
        ],
        _ => &[],
    }
}

/// How the app writes an operation.
pub fn symbol(op: char) -> char {
    match op {
        '-' => '−',
        '*' => '×',
        '/' => '÷',
        c => c,
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Tries.
    pub tries: usize,
    pub ops_allowed: Vec<String>,
    /// The same numbers around a single + or ×, the other way round, win too.
    pub accept_swapped: bool,
    /// `given` (the days that have a first guess play it) or `none`.
    pub starter_mode: String,
    /// Greens stay locked in the next row.
    pub keep_green: bool,
    /// The characters found in the wrong spot show as "not placed yet".
    pub show_yellow: bool,
    pub promo_message: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            tries: 6,
            ops_allowed: OPS.iter().map(|c| c.to_string()).collect(),
            accept_swapped: true,
            starter_mode: "given".into(),
            keep_green: true,
            show_yellow: true,
            promo_message: DEFAULT_PROMO_MESSAGE.into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
pub struct Row {
    pub length: usize,
    pub starter: bool,
    pub show_eq: bool,
}

impl Default for Row {
    fn default() -> Self {
        Row {
            length: 6,
            starter: true,
            show_eq: false,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Content {
    row: Row,
    equation: Option<String>,
    starter: Option<String>,
    avoid: Vec<String>,
    promo: Option<i64>,
    message: Option<String>,
    mine_id: Option<Value>,
    starter_id: Option<Value>,
    picked: bool,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub length: usize,
    pub max_tries: usize,
    pub ops: Vec<String>,
    pub show_eq: bool,
    pub equation: String,
    /// The promo year, when the equation makes its last two digits.
    pub promo: Option<i64>,
    /// What shows when the equation is found.
    pub message: Option<String>,
    /// The first guess played for the student (their try 1), on the days that have one.
    pub starter: Option<String>,
    pub accept_swapped: bool,
    pub keep_green: bool,
    pub show_yellow: bool,
    /// The team's equation the day plays (its id), the team's equation the first guess is, and
    /// whether the CRM picked the day's: what `issues` compares with the team's equations now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub picked: bool,
    /// The promo year of a promo day no equation of the day's length and operations could make.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_skipped: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub guesses: Vec<String>,
    pub marks: Vec<Vec<Mark>>,
    /// The hints given before each row (the not-found places read them).
    pub hints_seen: Vec<usize>,
    /// Rows played for the student (the first guess).
    pub given: usize,
    pub solved: bool,
    pub finished: bool,
    /// The hints given, `{key, hint}` each (a caller keeps its own keys beside them: cost, clock).
    #[serde(default)]
    pub hints: Vec<Value>,
}

// ---------------------------------------------------------------- the arithmetic

enum Tok {
    Num(String),
    Op(char),
}

/// `text` as numbers and signs (no parentheses), or None for any other character.
fn tokenize(text: &str) -> Option<Vec<Tok>> {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            out.push(Tok::Num(text[start..i].into()));
        } else if matches!(b[i], b'+' | b'-' | b'*' | b'/') {
            out.push(Tok::Op(b[i] as char));
            i += 1;
        } else {
            return None;
        }
    }
    Some(out)
}

enum ArithError {
    Zero,
    Malformed,
}

/// The exact value of tokens `number (sign number)*`, × and ÷ first, left to right.
fn evaluate(tokens: &[Tok]) -> Result<Frac, ArithError> {
    let mut terms: Vec<(i32, Frac)> = vec![];
    let mut sign = 1;
    let mut term: Option<Frac> = None;
    let mut want_number = true;
    let mut pending: Option<char> = None;
    for t in tokens {
        match (t, want_number) {
            (Tok::Num(n), true) => {
                let v = Frac::int(n.parse().map_err(|_| ArithError::Malformed)?);
                term = Some(match (term, pending) {
                    (Some(a), Some('*')) => a.mul(v),
                    (Some(a), Some('/')) => a.div(v).ok_or(ArithError::Zero)?,
                    _ => v,
                });
                want_number = false;
            }
            (Tok::Op(op), false) => {
                if *op == '+' || *op == '-' {
                    terms.push((sign, term.take().ok_or(ArithError::Malformed)?));
                    sign = if *op == '+' { 1 } else { -1 };
                }
                pending = Some(*op);
                want_number = true;
            }
            _ => return Err(ArithError::Malformed),
        }
    }
    if want_number {
        return Err(ArithError::Malformed);
    }
    terms.push((sign, term.ok_or(ArithError::Malformed)?));
    Ok(terms.into_iter().fold(Frac::int(0), |acc, (s, t)| {
        acc.add(Frac::int(i128::from(s)).mul(t))
    }))
}

fn leading_zero(t: &Tok) -> bool {
    matches!(t, Tok::Num(n) if n.len() > 1 && n.starts_with('0'))
}

fn is_op(t: &Tok) -> bool {
    matches!(t, Tok::Op(_))
}

/// True for a true equation by Equation's rules: numbers joined by at least one of `+ - * /`,
/// then `=` and one whole number; no parentheses, no minus in front, no number starting with 0
/// except 0 itself; both sides exactly equal (`7/2*2=7` is fine).
pub fn is_equation(text: &str) -> bool {
    let (left, right) = text.split_once('=').unwrap_or((text, ""));
    let (Some(l), Some(r)) = (tokenize(left), tokenize(right)) else {
        return false;
    };
    r.len() == 1
        && l.iter().any(is_op)
        && !l.iter().chain(&r).any(leading_zero)
        && matches!((evaluate(&l), evaluate(&r)), (Ok(a), Ok(b)) if a == b)
}

/// A fraction as Python's `f"{float(x):g}"` writes it.
fn general(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let sci = format!("{:.5e}", v);
    let exp: i32 = sci
        .split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let (mantissa, _) = sci.split_once('e').unwrap_or((&sci, ""));
        let mantissa = if mantissa.contains('.') {
            mantissa.trim_end_matches('0').trim_end_matches('.')
        } else {
            mantissa
        };
        return format!(
            "{mantissa}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        );
    }
    let fixed = format!("{:.*}", (5 - exp).max(0) as usize, v);
    if fixed.contains('.') {
        fixed.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        fixed
    }
}

/// Why `text` isn't a true equation by Equation's rules, in a few words a player can act on.
pub fn why_not_equation(text: &str) -> String {
    if text.matches('=').count() != 1 {
        return if text.contains('=') {
            "Use one = sign."
        } else {
            "An equation needs an = sign."
        }
        .into();
    }
    let (left, right) = text.split_once('=').unwrap_or((text, ""));
    let (Some(l), Some(r)) = (tokenize(left), tokenize(right)) else {
        return "Use digits and + - * / only.".into();
    };
    if !l.iter().any(is_op) {
        return "Put a sign (+ - * /) before the =.".into();
    }
    let Some(Tok::Num(shown_right)) = r.first().filter(|_| r.len() == 1) else {
        return "Put one whole number after the =.".into();
    };
    if l.iter().chain(&r).any(leading_zero) {
        return "No number may start with 0.".into();
    }
    let value = match evaluate(&l) {
        Ok(v) => v,
        Err(ArithError::Zero) => return "You can't divide by 0.".into(),
        Err(ArithError::Malformed) => return "Check the signs.".into(),
    };
    let shown = if value.d == 1 {
        value.n.to_string()
    } else {
        general(value.to_f64())
    };
    format!("{left} is {shown}, not {shown_right}.")
}

// ---------------------------------------------------------------- the equations

/// The operations of an equation's left side (or of a shape).
fn ops_of(text: &str) -> BTreeSet<char> {
    text.split('=')
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| OPS.contains(c))
        .collect()
}

/// The result of an equation: its right side.
pub fn result_of(text: &str) -> i64 {
    text.split_once('=')
        .and_then(|(_, r)| r.parse().ok())
        .unwrap_or(0)
}

/// The value of a left side (`*` and `/` first), or None for a ×1, a ÷1 or an inexact ÷.
fn value_of(numbers: &[i64], ops: &[char]) -> Option<i64> {
    let mut terms = vec![numbers[0]];
    for (i, &op) in ops.iter().enumerate() {
        let n = numbers[i + 1];
        let last = *terms.last()?;
        if op == '+' || op == '-' {
            terms.push(if op == '+' { n } else { -n });
        } else if n == 1 || (op == '*' && numbers[i] == 1) || (op == '/' && last % n != 0) {
            return None;
        } else if op == '*' {
            *terms.last_mut()? *= n;
        } else {
            *terms.last_mut()? /= n;
        }
    }
    Some(terms.iter().sum())
}

/// Every hidden equation of `length` characters whose left side has `shape`, in order. No operand
/// is 0, no ×1 or ÷1, every division is exact, and each one is a valid guess (a result below 0
/// isn't).
pub fn equations(shape: &str, length: usize) -> Vec<String> {
    let widths: Vec<u32> = shape
        .split(|c| OPS.contains(&c))
        .map(|part| part.len() as u32)
        .collect();
    let ops: Vec<char> = shape.chars().filter(|c| OPS.contains(c)).collect();
    let mut found = vec![];
    let mut numbers: Vec<i64> = widths.iter().map(|&w| 10i64.pow(w - 1)).collect();
    loop {
        if let Some(value) = value_of(&numbers, &ops).filter(|v| *v >= 0) {
            let mut text = numbers[0].to_string();
            for (op, n) in ops.iter().zip(&numbers[1..]) {
                text.push(*op);
                text.push_str(&n.to_string());
            }
            text.push('=');
            text.push_str(&value.to_string());
            if text.len() == length {
                found.push(text);
            }
        }
        // the next operands, the last one moving fastest
        let mut at = numbers.len();
        loop {
            if at == 0 {
                return found;
            }
            at -= 1;
            if numbers[at] + 1 < 10i64.pow(widths[at]) {
                numbers[at] += 1;
                break;
            }
            numbers[at] = 10i64.pow(widths[at] - 1);
        }
    }
}

/// The shapes of `length` that use only `ops`.
fn shapes_for(length: usize, ops: &[char]) -> Vec<&'static str> {
    shapes(length)
        .iter()
        .copied()
        .filter(|s| ops_of(s).iter().all(|o| ops.contains(o)))
        .collect()
}

/// Memoised `equations`, for one call.
struct Pools(HashMap<(&'static str, usize), Vec<String>>);

impl Pools {
    fn of(&mut self, shape: &'static str, length: usize) -> &Vec<String> {
        self.0
            .entry((shape, length))
            .or_insert_with(|| equations(shape, length))
    }

    /// Every hidden equation of `length` with only `ops` (the first guesses' pool too).
    fn pool(&mut self, length: usize, ops: &[char]) -> Vec<String> {
        shapes_for(length, ops)
            .into_iter()
            .flat_map(|s| self.of(s, length).clone())
            .collect()
    }

    /// Every hidden equation of `length` with only `ops`, as `pool` has it, without copying them.
    fn pool_refs(&mut self, length: usize, ops: &[char]) -> Vec<&String> {
        let shapes = shapes_for(length, ops);
        for &shape in &shapes {
            self.of(shape, length);
        }
        let pools = &self.0;
        shapes
            .into_iter()
            .flat_map(|s| pools[&(s, length)].iter())
            .collect()
    }

    /// The hidden equations of `length` with only `ops` that make `result`.
    fn promo(&mut self, length: usize, ops: &[char], result: i64) -> Vec<String> {
        self.pool(length, ops)
            .into_iter()
            .filter(|t| result_of(t) == result)
            .collect()
    }
}

/// `4+3=7` for `3+4=7`: the same numbers around a single + or ×, the other way round (None for
/// any other equation, or one that reads the same both ways).
pub fn swapped(text: &str) -> Option<String> {
    let (left, c) = text.split_once('=')?;
    let at = left.find(['+', '*'])?;
    let (a, rest) = (&left[..at], &left[at + 1..]);
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !(all_digits(a) && all_digits(rest) && all_digits(c)) {
        return None;
    }
    let other = format!("{rest}{}{a}={c}", &left[at..=at]);
    (other != text).then_some(other)
}

/// An equation as typed (`9 × 3 = 27`), as the game keeps it: `9*3=27`.
pub fn normalized(text: &str) -> String {
    text.chars()
        // Python's `str.split()` drops \x1c to \x1f too
        .filter(|c| !c.is_whitespace() && !('\x1c'..='\x1f').contains(c))
        .map(|c| match c {
            '×' | 'x' | 'X' => '*',
            '÷' => '/',
            '−' => '-',
            c => c,
        })
        .collect()
}

fn guess_chars(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-*/=".contains(&b))
}

/// Why `text` can't be one of the day's equations (6 or 8 characters, true, only `ops`), or None
/// when it can.
pub fn check(text: &str, ops: &[char]) -> Option<String> {
    if !(text.len() == 6 || text.len() == 8) || !guess_chars(text) {
        return Some("Use 6 or 8 characters: digits and + - * / =.".into());
    }
    if let Some(off) = ops_of(text).into_iter().find(|o| !ops.contains(o)) {
        return Some(format!("{} is off.", symbol(off)));
    }
    if !is_equation(text) {
        return Some(why_not_equation(text));
    }
    None
}

/// How good a first guess is: 2 × its different characters − 3 × those it shares with the answer
/// (`=` aside). Many clues, few of them given away.
pub fn starter_score(text: &str, answer: &str) -> i64 {
    let mine: BTreeSet<char> = text.chars().collect();
    let shared = mine
        .iter()
        .filter(|c| **c != '=' && answer.contains(**c))
        .count();
    2 * mine.len() as i64 - 3 * shared as i64
}

/// The first guesses `texts` may give on the day: of the answer's length, never the answer (nor
/// its swapped order), with `=` where the answer's is on days that show it (it is locked there)
/// and elsewhere on days that don't. Not `strict`: any of the others when none places `=` so.
fn starters<'a>(
    answer: &str,
    show_eq: bool,
    texts: &[&'a String],
    strict: bool,
) -> Vec<&'a String> {
    let eq_at = answer.find('=');
    let swap = swapped(answer);
    let ok: Vec<&String> = texts
        .iter()
        .copied()
        .filter(|t| t.len() == answer.len() && t.as_str() != answer && Some(*t) != swap.as_ref())
        .collect();
    let right: Vec<&String> = ok
        .iter()
        .copied()
        .filter(|t| (t.find('=') == eq_at) == show_eq)
        .collect();
    if strict || !right.is_empty() {
        right
    } else {
        ok
    }
}

// ---------------------------------------------------------------- what a hint places

/// The characters a hint put in their place: `=` (where `=` goes), `=` and the result (the
/// result), one character (place a character).
fn placed(hint: &Value) -> BTreeMap<usize, char> {
    let mut out = BTreeMap::new();
    if let (Some(result), Some(eq)) = (hint["result"].as_str(), whole(hint.get("eq"), 0, 15)) {
        let eq = eq as usize;
        out.insert(eq, '=');
        for (i, ch) in result.chars().enumerate() {
            out.insert(eq + 1 + i, ch);
        }
    } else if let (Some(ch), Some(at)) = (
        hint["char"].as_str().and_then(|c| c.chars().next()),
        whole(hint.get("position"), 0, 15),
    ) {
        out.insert(at as usize, ch);
    } else if let Some(at) = whole(hint.get("position"), 0, 15) {
        out.insert(at as usize, '=');
    }
    out
}

fn hint_values(s: &State) -> Vec<&Value> {
    s.hints.iter().map(|h| &h["hint"]).collect()
}

fn answer_chars(p: &Puzzle) -> Vec<char> {
    p.equation.chars().collect()
}

fn eq_at(p: &Puzzle) -> usize {
    p.equation.find('=').unwrap_or(0)
}

/// The places known (the answer's character there): `=` shown, every green of a row, what the
/// hints placed.
fn known(p: &Puzzle, s: &State) -> BTreeMap<usize, char> {
    let answer = answer_chars(p);
    let mut out = BTreeMap::new();
    if p.show_eq {
        out.insert(eq_at(p), '=');
    }
    for marks in &s.marks {
        for (i, m) in marks.iter().enumerate() {
            if *m == Mark::Right {
                out.insert(i, answer[i]);
            }
        }
    }
    for h in hint_values(s) {
        out.extend(placed(h));
    }
    out
}

/// The next row's locked boxes: `=` on the days that show it, the greens kept (when the settings
/// keep them), what the hints placed. Typing fills the other boxes.
fn locks(p: &Puzzle, s: &State) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = vec![None; p.equation.len()];
    if p.show_eq {
        out[eq_at(p)] = Some("=".into());
    }
    if p.keep_green {
        for (guess, marks) in s.guesses.iter().zip(&s.marks) {
            for (i, (ch, m)) in guess.chars().zip(marks).enumerate() {
                if *m == Mark::Right {
                    out[i] = Some(ch.to_string());
                }
            }
        }
    }
    for h in hint_values(s) {
        for (i, ch) in placed(h) {
            if i < out.len() {
                out[i] = Some(ch.to_string());
            }
        }
    }
    out
}

/// The "not placed yet" chips (when the settings show them): the characters found in the wrong
/// spot, and the operations a hint named, not yet in their place.
fn not_placed(p: &Puzzle, s: &State) -> Vec<String> {
    if !p.show_yellow {
        return vec![];
    }
    let placed_chars: BTreeSet<char> = known(p, s).into_values().collect();
    let mut out: Vec<char> = vec![];
    for (guess, marks) in s.guesses.iter().zip(&s.marks) {
        for (ch, m) in guess.chars().zip(marks) {
            if *m == Mark::WrongSpot && !placed_chars.contains(&ch) && !out.contains(&ch) {
                out.push(ch);
            }
        }
    }
    for h in hint_values(s) {
        for op in h["ops"].as_array().into_iter().flatten() {
            if let Some(op) = op.as_str().and_then(|o| o.chars().next()) {
                if !placed_chars.contains(&op) && !out.contains(&op) {
                    out.push(op);
                }
            }
        }
    }
    out.into_iter().map(String::from).collect()
}

/// Not found: the places the player's own rows found first (green), and the characters found
/// first in the wrong spot and never in place (yellow). What was given before (hints, the first
/// guess, `=` shown) doesn't count.
fn missed(p: &Puzzle, s: &State) -> (usize, usize) {
    let answer = answer_chars(p);
    let given_hints = hint_values(s);
    let mut known_at: BTreeSet<usize> = BTreeSet::new();
    let mut known_chars: BTreeSet<char> = BTreeSet::new();
    if p.show_eq {
        known_at.insert(eq_at(p));
        known_chars.insert('=');
    }
    let mut greens: BTreeSet<usize> = BTreeSet::new();
    let mut yellows: BTreeSet<char> = BTreeSet::new();
    let mut taken = 0;
    for (row, (guess, marks)) in s.guesses.iter().zip(&s.marks).enumerate() {
        let before = s.hints_seen.get(row).copied().unwrap_or(given_hints.len());
        let upto = before.min(given_hints.len());
        for hint in given_hints.iter().take(upto).skip(taken) {
            for (i, ch) in placed(hint) {
                known_at.insert(i);
                known_chars.insert(ch);
            }
            for op in hint["ops"].as_array().into_iter().flatten() {
                if let Some(c) = op.as_str().and_then(|o| o.chars().next()) {
                    known_chars.insert(c);
                }
            }
        }
        taken = taken.max(before);
        let own = row >= s.given;
        for (i, (ch, m)) in guess.chars().zip(marks).enumerate() {
            match m {
                Mark::Right => {
                    if own && !known_at.contains(&i) {
                        greens.insert(i);
                    }
                    known_at.insert(i);
                    known_chars.insert(ch);
                }
                Mark::WrongSpot => {
                    if own && !known_chars.contains(&ch) {
                        yellows.insert(ch);
                    }
                    known_chars.insert(ch);
                }
                Mark::Absent => {}
            }
        }
    }
    let found_green: BTreeSet<char> = greens.iter().map(|&i| answer[i]).collect();
    (greens.len(), yellows.difference(&found_green).count())
}

// ---------------------------------------------------------------- the game

pub struct Equation;

impl Game for Equation {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let content: Content = if content.is_null() {
            Content::default()
        } else {
            serde_json::from_value(content.clone()).map_err(|e| {
                format!("bad `content`: {e} ({{row, equation, starter, avoid, promo, message}})")
            })?
        };
        if !(3..=8).contains(&s.tries) {
            return Err("tries is 3 to 8".into());
        }
        let ops: Vec<char> = OPS
            .iter()
            .copied()
            .filter(|o| s.ops_allowed.iter().any(|a| a.chars().eq([*o])))
            .collect();
        if ops.is_empty()
            || s.ops_allowed
                .iter()
                .any(|a| a.chars().count() != 1 || !OPS.contains(&a.chars().next().unwrap_or(' ')))
        {
            return Err("ops_allowed: one or more of + - * /".into());
        }
        if !["given", "none"].contains(&s.starter_mode.as_str()) {
            return Err("starter_mode is given or none".into());
        }
        let row = content.row;
        if row.length != 6 && row.length != 8 {
            return Err("row.length is 6 or 8".into());
        }
        let mut rng = Rng::new(seed);
        let mut pools = Pools(HashMap::new());
        let (equation, promo_skipped) = match &content.equation {
            Some(pick) => {
                let text = normalized(pick);
                if let Some(why) = check(&text, &ops) {
                    return Err(why);
                }
                (text, None)
            }
            None => draw(
                &mut rng,
                &mut pools,
                &ops,
                row.length,
                content.promo,
                &content.avoid,
            )?,
        };
        let promo = content
            .promo
            .filter(|y| result_of(&equation) == y.rem_euclid(100));
        let message = content
            .message
            .clone()
            .filter(|m| !m.is_empty())
            .or_else(|| {
                let year = promo?;
                let text = s
                    .promo_message
                    .replace("{result}", &format!("{:02}", year.rem_euclid(100)));
                let text = text.trim();
                (!text.is_empty()).then(|| text.to_string())
            });
        let starter = (row.starter && s.starter_mode == "given")
            .then(|| {
                pick_starter(
                    &mut rng,
                    &mut pools,
                    &ops,
                    &equation,
                    row.show_eq,
                    &content.starter,
                )
            })
            .flatten();
        Ok(Puzzle {
            length: equation.len(),
            max_tries: s.tries,
            ops: ops.iter().map(char::to_string).collect(),
            show_eq: row.show_eq,
            equation,
            promo,
            message,
            starter,
            accept_swapped: s.accept_swapped,
            keep_green: s.keep_green,
            show_yellow: s.show_yellow,
            mine_id: content.mine_id.as_ref().map(quiz::id_text),
            starter_id: content.starter_id.as_ref().map(quiz::id_text),
            picked: content.picked,
            promo_skipped,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let ops: Vec<char> = p.ops.iter().filter_map(|o| o.chars().next()).collect();
        (p.length == 6 || p.length == 8)
            && p.equation.len() == p.length
            && p.max_tries > 0
            && check(&p.equation, &OPS).is_none()
            && !ops.is_empty()
            && state.is_none_or(|s| {
                s.guesses.len() <= p.max_tries
                    && s.guesses.len() == s.marks.len()
                    && s.guesses.len() == s.hints_seen.len()
                    && s.given <= s.guesses.len()
                    && s.guesses
                        .iter()
                        .zip(&s.marks)
                        .all(|(g, m)| g.len() == p.length && m.len() == p.length)
            })
    }

    /// The first guess, on the days that have one, is the player's try 1, played.
    fn start(p: &Puzzle) -> State {
        let mut s = State {
            guesses: vec![],
            marks: vec![],
            hints_seen: vec![],
            given: 0,
            solved: false,
            finished: false,
            hints: vec![],
        };
        if let Some(starter) = &p.starter {
            let (g, a): (Vec<char>, Vec<char>) = (starter.chars().collect(), answer_chars(p));
            s.guesses.push(starter.clone());
            s.marks.push(mark(&g, &a));
            s.hints_seen.push(0);
            s.given = 1;
        }
        s
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"length": p.length, "max_tries": p.max_tries, "ops": p.ops, "guesses": s.guesses,
               "marks": s.marks, "given_rows": s.given,
               "tries_left": p.max_tries.saturating_sub(s.guesses.len()),
               "locks": locks(p, s), "not_placed": not_placed(p, s),
               "solved": s.solved, "finished": s.finished})
    }

    /// `{guess: "9*3=27"}` (typed as the player does: `9 × 3 = 27`). A refused guess uses no try.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        _elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(guess(p, s, mv))
    }

    /// The facts the points come from: found (and on which try), the places and characters found
    /// in the player's own rows (not found), the hints given.
    fn result(p: &Puzzle, s: &State) -> Value {
        let (greens, yellows) = missed(p, s);
        json!({"solved": s.solved, "tries": s.guesses.len(), "given": s.given,
               "hints": s.hints.iter().map(|h| h["key"].clone()).collect::<Vec<_>>(),
               "greens": greens, "yellows": yellows})
    }

    fn reveal(p: &Puzzle, s: &State) -> Value {
        let mut out = json!({"equation": p.equation});
        if s.solved {
            if let Some(m) = &p.message {
                out["message"] = json!(m);
            }
        }
        out
    }

    /// The hints, once a game: `eq_spot` is left out on a day that shows `=` and locked (`known`)
    /// once `=` is in its place, `place_char` locked (`last_char`) when one character is missing.
    /// The try being played is the guesses made, plus one.
    fn hint_kinds(p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let known_now = known(p, s);
        let missing = (0..p.equation.len())
            .filter(|i| !known_now.contains_key(i))
            .count();
        let keys = ["eq_spot", "operation", "result", "place_char"]
            .into_iter()
            .filter_map(|key| {
                let unavailable = if s.hints.iter().any(|h| h["key"] == json!(key)) {
                    Some(json!({"code": "used"}))
                } else if key == "eq_spot" && p.show_eq {
                    return None; // "=" shows from the start: the hint is hidden
                } else if key == "eq_spot" && known_now.contains_key(&eq_at(p)) {
                    Some(json!({"code": "known"}))
                } else if key == "place_char" && missing <= 1 {
                    Some(json!({"code": "last_char"}))
                } else {
                    None
                };
                Some(HintKind { key, unavailable })
            })
            .collect();
        Some(HintKinds {
            current_try: s.guesses.len() as i64 + 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys,
        })
    }

    /// The day against the team's equations as they are now (`content: {equations: [{id}]}`): the
    /// day's equation or first guess one of them that was removed (bad: build the day again), and
    /// a promo day that no equation could make (warn). Not read: a team equation pinned to the day
    /// (the days around the day). Without `content`, only the promo day.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let shown = |text: &str| {
            format!(
                "“{}”",
                text.chars()
                    .map(|c| if "+-*/".contains(c) { symbol(c) } else { c })
                    .collect::<String>()
            )
        };
        let mut out = vec![];
        if let Some(bank) = quiz::bank_by_id(args, "equations") {
            if p.mine_id.as_ref().is_some_and(|id| !bank.contains_key(id)) && !p.picked {
                out.push(quiz::bad(
                    "mine_removed",
                    format!(
                        "{} was removed from your equations: build the day again.",
                        shown(&p.equation)
                    ),
                ));
            }
            if p.starter_id
                .as_ref()
                .is_some_and(|id| !bank.contains_key(id))
            {
                out.push(quiz::bad(
                    "starter_removed",
                    format!(
                        "The first guess {} was removed from your equations: build the day again.",
                        shown(p.starter.as_deref().unwrap_or(""))
                    ),
                ));
            }
        }
        if let Some(year) = p.promo_skipped {
            out.push(quiz::warn(
                "promo_skipped",
                format!(
                    "No equation of these operations makes {} (the {year} promo): this promo day plays any result.",
                    year.rem_euclid(100)
                ),
            ));
        }
        Some(out)
    }

    /// `eq_spot` (where `=` goes), `operation` (the operations, left to right), `result` (the
    /// right side) and `place_char` (the first missing character from the left, never the last).
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        _args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some(give_hint(p, s, key))
    }
}

/// The day's equation by the rules: one making the promo on a promo day, else any, never one of
/// `avoid` while others remain.
fn draw(
    rng: &mut Rng,
    pools: &mut Pools,
    ops: &[char],
    row_length: usize,
    promo: Option<i64>,
    avoid: &[String],
) -> Result<(String, Option<i64>), String> {
    let mut length = row_length;
    let mut result: Option<i64> = None;
    let mut skipped = None; // a promo day no equation could make
    if let Some(year) = promo {
        let r = year.rem_euclid(100);
        if length == 6 && pools.promo(6, ops, r).len() < PROMO_MIN {
            length = 8;
        }
        if !pools.promo(length, ops, r).is_empty() {
            result = Some(r);
        } else {
            skipped = Some(year);
        }
    }
    let shapes = shapes_for(length, ops);
    for &shape in &shapes {
        pools.of(shape, length);
    }
    let mut by_shape: Vec<(&'static str, Vec<&String>)> = vec![];
    for shape in shapes {
        let texts: Vec<&String> = pools.0[&(shape, length)]
            .iter()
            .filter(|t| result.is_none_or(|r| result_of(t) == r))
            .collect();
        if !texts.is_empty() {
            by_shape.push((shape, texts));
        }
    }
    if by_shape.is_empty() {
        return Err(format!(
            "No {length}-character equation with these operations."
        ));
    }
    let fresh: Vec<(&'static str, Vec<&String>)> = by_shape
        .iter()
        .filter_map(|(shape, texts)| {
            let kept: Vec<&String> = texts
                .iter()
                .copied()
                .filter(|t| !avoid.contains(*t))
                .collect();
            (!kept.is_empty()).then_some((*shape, kept))
        })
        .collect();
    let mut choices = if fresh.is_empty() { by_shape } else { fresh };
    choices.sort_by_key(|(shape, _)| *shape);
    let (_, texts) = &choices[rng.below(choices.len())];
    Ok((texts[rng.below(texts.len())].clone(), skipped))
}

/// The caller's first guess when it fits the day's equation, else the best one the app has: many
/// clues, few given away (ties by seed).
fn pick_starter(
    rng: &mut Rng,
    pools: &mut Pools,
    ops: &[char],
    answer: &str,
    show_eq: bool,
    wanted: &Option<String>,
) -> Option<String> {
    if let Some(text) = wanted {
        let text = normalized(text);
        if check(&text, ops).is_none() && !starters(answer, show_eq, &[&text], true).is_empty() {
            return Some(text);
        }
    }
    let pool = pools.pool_refs(answer.len(), ops);
    let candidates = starters(answer, show_eq, &pool, false);
    let scored: Vec<(i64, &String)> = candidates
        .into_iter()
        .map(|t| (starter_score(t, answer), t))
        .collect();
    let best = scored.iter().map(|s| s.0).max()?;
    let mut top: Vec<&String> = scored.iter().filter(|s| s.0 == best).map(|s| s.1).collect();
    top.sort();
    Some(top[rng.below(top.len())].clone())
}

fn guess(p: &Puzzle, s: &State, mv: &Value) -> Moved<State> {
    playing(s.finished)?;
    let text = mv
        .get("guess")
        .and_then(Value::as_str)
        .map_or(String::new(), normalized);
    if text.chars().count() != p.length || !guess_chars(&text) {
        return Err(refuse(
            "invalid_guess",
            format!("Use {} characters: digits and + - * / =.", p.length),
        ));
    }
    let ops: Vec<char> = p.ops.iter().filter_map(|o| o.chars().next()).collect();
    if let Some(off) = OPS
        .iter()
        .find(|o| ops_of(&text).contains(o) && !ops.contains(o))
    {
        return Err(refuse(
            "op_off",
            format!("{} is off today: use the other signs.", symbol(*off)),
        ));
    }
    if !is_equation(&text) {
        return Err(refuse("not_an_equation", why_not_equation(&text)));
    }
    let found =
        text == p.equation || (p.accept_swapped && swapped(&p.equation).is_some_and(|w| w == text));
    let marks = if found {
        vec![Mark::Right; p.length]
    } else {
        let (g, a): (Vec<char>, Vec<char>) = (text.chars().collect(), answer_chars(p));
        mark(&g, &a)
    };
    let mut new = s.clone();
    new.guesses.push(text);
    new.marks.push(marks.clone());
    new.hints_seen.push(s.hints.len());
    new.solved = found;
    new.finished = found || new.guesses.len() >= p.max_tries;
    let answer = json!({"marks": marks,
        "tries_left": p.max_tries.saturating_sub(new.guesses.len()),
        "locks": locks(p, &new), "not_placed": not_placed(p, &new),
        "solved": new.solved, "finished": new.finished});
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}

fn give_hint(p: &Puzzle, s: &State, key: &str) -> Result<(State, Value), Refused> {
    if !["eq_spot", "operation", "result", "place_char"].contains(&key) {
        return Err(refuse("no_hint", "Equation has no such hint."));
    }
    if s.hints.iter().any(|h| h["key"] == json!(key)) {
        return Err(refuse("no_hint", "You've had this hint already."));
    }
    let at = eq_at(p);
    let known_now = known(p, s);
    let hint = match key {
        "eq_spot" => {
            if p.show_eq {
                return Err(refuse("no_hint", "The = shows from the start."));
            }
            if known_now.contains_key(&at) {
                return Err(refuse("no_hint", "The = is already in its place."));
            }
            json!({"position": at})
        }
        "operation" => {
            json!({"ops": p.equation[..at].chars().filter(|c| OPS.contains(c)).map(String::from).collect::<Vec<_>>()})
        }
        "result" => json!({"eq": at, "result": &p.equation[at + 1..]}),
        _ => {
            let missing: Vec<usize> = (0..p.equation.len())
                .filter(|i| !known_now.contains_key(i))
                .collect();
            if missing.len() <= 1 {
                return Err(refuse(
                    "no_hint",
                    "Only the last character is missing: it's yours to find.",
                ));
            }
            let first = missing[0];
            json!({"position": first, "char": p.equation[first..=first].to_string()})
        }
    };
    let mut new = s.clone();
    new.hints.push(json!({"key": key, "hint": hint}));
    Ok((new, hint))
}

// ---------------------------------------------------------------- Mossgrid's levels

/// La Promo's clock for the game, in seconds (the caller's: the rules hold no clock).
const TIME_LIMIT_S: i64 = 240;

/// The weekday rows of La Promo's table, easiest first (its CRM difficulty pill: 0, 8, 18, 20, 28, 38
/// tenths): 6 characters with a first guess played and `=` shown, with `=` hidden, with no first guess, then
/// the same three for 8 characters. (last level, row)
const ROWS: [(u32, Row); 6] = [
    (
        8,
        Row {
            length: 6,
            starter: true,
            show_eq: true,
        },
    ),
    (
        17,
        Row {
            length: 6,
            starter: true,
            show_eq: false,
        },
    ),
    (
        26,
        Row {
            length: 6,
            starter: false,
            show_eq: false,
        },
    ),
    (
        34,
        Row {
            length: 8,
            starter: true,
            show_eq: true,
        },
    ),
    (
        42,
        Row {
            length: 8,
            starter: true,
            show_eq: false,
        },
    ),
    (
        50,
        Row {
            length: 8,
            starter: false,
            show_eq: false,
        },
    ),
];

/// A level's settings and weekday row, from 1: tries from 8 down to La Promo's 6, the operations + −, then
/// + − ×, then all four (La Promo's default), and the row of ROWS. `make` draws the equation itself.
pub fn level_settings(level: u32) -> (Settings, Row) {
    let row = ROWS.iter().find(|r| level <= r.0).unwrap_or(&ROWS[5]).1;
    let ops: &[&str] = match level {
        0..=10 => &["+", "-"],
        11..=25 => &["+", "-", "*"],
        _ => &["+", "-", "*", "/"],
    };
    let settings = Settings {
        tries: 8 - (2.0 * crate::climb(level)).round() as usize,
        ops_allowed: ops.iter().map(|o| o.to_string()).collect(),
        ..Settings::default()
    };
    (settings, row)
}

/// Stars for a find on try `tries` of `max_tries` (`result.tries`, the puzzle's `max_tries`) with `hints`
/// taken (`result.hints`, a list): 3 within the first half of the tries, 2 with a try to spare, 1 on the last;
/// a star off for each hint, one at the least. The first guess played for the student is try 1.
pub fn stars(tries: usize, max_tries: usize, hints: usize) -> u8 {
    let found: usize = if 2 * tries <= max_tries + 1 {
        3
    } else if tries < max_tries {
        2
    } else {
        1
    };
    found.saturating_sub(hints).max(1) as u8
}

/// Every `equation.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<Equation>(
        "equation",
        name,
        args,
        |level| {
            let (settings, row) = level_settings(level);
            (settings, json!({"row": row}))
        },
        |_, _| json!({"time_limit_s": TIME_LIMIT_S}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(crate::game::arg(args, "tries").and_then(|tries| {
            Ok(json!(stars(
                tries,
                crate::game::arg(args, "max_tries")?,
                crate::game::arg(args, "hints")?
            )))
        })),
        _ => crate::game::serve::<Equation>(name, args),
    }
}
