//! Ballpark: estimate a number, the closer the more points. A step game, one number at a time:
//! each has its own clock, its answer and a fact show off the clock until `next`. How close a
//! guess is (how many times off, and its share of the points: all of it for the exact number, none
//! from `zero_at` times off) is La Promo's, to the rounding; the points themselves are the
//! caller's. The same rules as La Promo's `apps/api/app/games/ballpark/game.py`
//! (tests/contract/ballpark.rs checks them against it).
//!
//! `content` is the day as La Promo's `generate` builds it: `{numbers: [{id, question, answer,
//! unit, fact, category, difficulty}], relaxed}`, every field text and `answer` a number above 0
//! with 2 decimals at most. Which numbers play on which day stays with the caller.

use crate::arith::Frac;
use crate::game::{Game, Moved, py_strip, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Digits a guess may have before the point.
const GUESS_DIGITS: usize = 14;
/// The biggest guess, in hundredths: 10^14 less 0.01.
const GUESS_MAX: i64 = 10_000_000_000_000_000 - 1;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clock_s: i64,
    /// How many times off earns nothing.
    pub zero_at: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_s: 20,
            zero_at: 3.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub question: String,
    pub answer: String,
    pub unit: String,
    pub fact: String,
    pub category: String,
    pub difficulty: String,
}

#[derive(Deserialize)]
struct Day {
    numbers: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub numbers: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_s: i64,
    pub zero_at: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `spot` (all the points' share: the exact number), `close`, `far` or `timeout`.
    pub result: String,
    /// What was guessed, as text (no trailing zeros).
    pub guess: Option<String>,
    /// `exact`, `high` or `low`.
    pub direction: Option<String>,
    /// How many times off, to two decimals.
    pub times: Option<f64>,
    /// The share of the points the guess earns, in percent.
    pub share: i64,
    pub ms: i64,
}

type State = Run<Entry>;

/// A number above 0 as text (up to 14 digits and 2 decimals, no sign, exponent or separators), in
/// hundredths.
fn parse_text(text: &str) -> Option<i64> {
    let value = py_strip(text);
    let (whole, decimals) = value.split_once('.').unwrap_or((value, ""));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || whole.len() > GUESS_DIGITS {
        return None;
    }
    if value.contains('.') && !(digits(decimals) && decimals.len() <= 2) {
        return None;
    }
    let cents = match decimals.len() {
        0 => 0,
        1 => decimals.parse::<i64>().ok()? * 10,
        _ => decimals.parse::<i64>().ok()?,
    };
    Some(whole.parse::<i64>().ok()?.checked_mul(100)? + cents).filter(|&h| 0 < h && h <= GUESS_MAX)
}

/// A guess as the app sends it: a whole number or text.
fn parse_guess(raw: &Value) -> Option<i64> {
    match raw {
        Value::String(s) => parse_text(s),
        Value::Number(n) if n.is_i64() || n.is_u64() => parse_text(&n.to_string()),
        _ => None,
    }
}

/// A number as the bank and the days keep it: no trailing zeros ("8848.86").
fn number_text(hundredths: i64) -> String {
    let (whole, cents) = (hundredths / 100, hundredths % 100);
    match cents {
        0 => whole.to_string(),
        c if c % 10 == 0 => format!("{whole}.{}", c / 10),
        c => format!("{whole}.{c:02}"),
    }
}

/// Python's `Fraction(x).limit_denominator(10**6)` for a float in (0, 1] whose denominator is a
/// power of two up to 2^62 (what `1 - ln(t) / ln(z)` is); None for a smaller number.
fn limit_denominator(x: f64) -> Option<Frac> {
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = (bits & ((1u64 << 52) - 1)) as i128;
    let (m, e) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1i128 << 52), exp - 1075)
    };
    if m == 0 {
        return Some(Frac::int(0));
    }
    let tz = (m.trailing_zeros() as i32).min(-e.min(0));
    let (mut n, mut d) = if e >= 0 {
        (m << e, 1i128)
    } else {
        if -e - tz > 62 {
            return None;
        }
        (m >> tz, 1i128 << (-e - tz))
    };
    const MAX: i128 = 1_000_000;
    if d <= MAX {
        return Some(Frac::new(n, d));
    }
    let den = d;
    let (mut p0, mut q0, mut p1, mut q1) = (0i128, 1i128, 1i128, 0i128);
    loop {
        let a = n.div_euclid(d);
        let q2 = q0 + a * q1;
        if q2 > MAX {
            break;
        }
        (p0, q0, p1, q1) = (p1, q1, p0 + a * p1, q2);
        (n, d) = (d, n - a * d);
    }
    let k = (MAX - q0) / q1;
    Some(if 2 * d * (q0 + k * q1) <= den {
        Frac::new(p1, q1)
    } else {
        Frac::new(p0 + k * p1, q0 + k * q1)
    })
}

/// How many times `zero_at` reads as: its shortest decimal text as a fraction.
fn zero_frac(zero_at: f64) -> Frac {
    let text = format!("{zero_at}");
    let (whole, decimals) = text.split_once('.').unwrap_or((&text, ""));
    let n: i128 = format!("{whole}{decimals}").parse().unwrap_or(3);
    Frac::new(n, 10i128.pow(decimals.len() as u32))
}

/// The share of the points a guess `times` (big ÷ small) off earns, as La Promo's `share`.
fn share(big: i64, small: i64, zero_at: f64) -> Frac {
    if big <= small {
        return Frac::int(1);
    }
    let zero = zero_frac(zero_at);
    if i128::from(big) * zero.d >= zero.n * i128::from(small) {
        return Frac::int(0);
    }
    let left = 1.0 - (big as f64 / small as f64).ln() / zero_at.ln();
    if left <= 0.0 {
        return Frac::int(0);
    }
    limit_denominator(left).unwrap_or(Frac::int(0))
}

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.numbers[s.at];
    json!({"index": s.at, "question": item.question, "unit": item.unit,
           "category": item.category, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.numbers[e.index];
    json!({"index": e.index, "result": e.result, "guess": e.guess, "direction": e.direction,
           "times": e.times, "share": e.share, "question": item.question, "answer": item.answer,
           "unit": item.unit, "fact": item.fact, "ms": e.ms})
}

pub struct Ballpark;

impl Game for Ballpark {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=900).contains(&s.clock_s) || !(s.zero_at > 1.0 && s.zero_at <= 1000.0) {
            return Err("clock_s is 1 to 900, zero_at above 1 and at most 1000".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            numbers: day.numbers,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
            zero_at: s.zero_at,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err(
                "bad `content.numbers`: each answer is a number above 0 with 2 decimals at most"
                    .into(),
            )
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.numbers.is_empty()
            && p.clock_s > 0
            && p.zero_at > 1.0
            && p.zero_at.is_finite()
            && p.numbers.iter().all(|i| parse_text(&i.answer).is_some())
            && state.is_none_or(|s| {
                s.fits(p.numbers.len()) && s.answers.iter().all(|e| e.index < p.numbers.len())
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The number on screen (never its answer), the answers so far and the guesses spot on.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.numbers.len();
        json!({"count": p.numbers.len(), "position": s.at.min(p.numbers.len()),
               "number": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "spot").count(),
               "finished": finished})
    }

    /// `{guess: "1234.5"}` (a whole number or text: above 0, 2 decimals at most, `invalid_guess`
    /// otherwise), `{guess: null}` once the number's own time is up (`time_left` before it);
    /// `{type: "next"}` ends the reveal, off the clock (`pause_ms`). An answer after the number's
    /// time and 1.5 s is a time out (and the pause is the wait past the time).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        let count = |r: &str| s.answers.iter().filter(|e| e.result == r).count();
        json!({"spot": count("spot"), "close": count("close"), "far": count("far"),
               "timeouts": count("timeout"), "answered": s.answers.len(),
               "numbers": p.numbers.len(), "log": s.answers})
    }

    /// Every number of the day with its answer and fact, and how the player did (null: not
    /// reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let numbers: Vec<Value> = p
            .numbers
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "question": item.question, "answer": item.answer,
                       "unit": item.unit, "fact": item.fact, "category": item.category,
                       "guess": e.and_then(|e| e.guess.clone()),
                       "direction": e.and_then(|e| e.direction.clone()),
                       "times": e.and_then(|e| e.times), "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"numbers": numbers})
    }

    /// A player's own copy: the numbers in an order of their own.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let order = quiz::order(&mut Rng::new(seed), p.numbers.len());
        Some(Puzzle {
            numbers: quiz::permuted(&p.numbers, &order),
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {numbers: [{id, question, answer, unit,
    /// fact, category, difficulty}]}`, each field as text): a number removed or edited (bad: build
    /// the day again), and what the build gave up (warn).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out: Vec<Value> = p
            .relaxed
            .iter()
            .map(|code| {
                quiz::warn(
                    &format!("relaxed_{code}"),
                    match code.as_str() {
                        "level" => "The bank is short of numbers of a level for this day: it plays some of another.",
                        _ => "Some numbers play again within the no-repeat days: add numbers to the bank.",
                    },
                )
            })
            .collect();
        if let Some(now) = quiz::bank_by_id(args, "numbers") {
            for item in &p.numbers {
                match now.get(&item.id) {
                    None => out.push(quiz::bad(
                        "number_gone",
                        format!(
                            "“{}” was removed or turned off: build the day again.",
                            item.question
                        ),
                    )),
                    Some(found) => {
                        let text = |k: &str| quiz::id_text(&found[k]);
                        let same = text("question") == item.question
                            && text("answer") == item.answer
                            && text("unit") == item.unit
                            && text("fact") == item.fact
                            && text("category") == item.category
                            && text("difficulty") == item.difficulty;
                        if !same {
                            out.push(quiz::bad(
                                "number_changed",
                                format!("“{}” was edited: build the day again.", item.question),
                            ));
                        }
                    }
                }
            }
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "number", "Answer the number first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let Some(raw) = mv.get("guess") else {
        return Err(refuse("invalid_move", "Type a number."));
    };
    let guess = if raw.is_null() {
        None
    } else {
        Some(parse_guess(raw).ok_or_else(|| {
            refuse(
                "invalid_guess",
                "Type a number above 0, with 2 decimals at most.",
            )
        })?)
    };
    let item = &p.numbers[s.at];
    let t = (elapsed_ms - s.shown_ms).max(0);
    let number_ms = p.clock_s * 1000;
    if guess.is_none() {
        quiz::ensure_time_up(t, number_ms)?;
    }
    let late = t > number_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - number_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let mut entry = Entry {
        index: s.at,
        result: "timeout".into(),
        guess: None,
        direction: None,
        times: None,
        share: 0,
        ms: t,
    };
    if let (Some(g), false) = (guess, late) {
        let a = parse_text(&item.answer).unwrap_or(1);
        let (big, small) = (g.max(a), g.min(a));
        let shared = share(big, small, p.zero_at);
        entry.result = if shared == Frac::int(1) {
            "spot"
        } else if shared.n > 0 {
            "close"
        } else {
            "far"
        }
        .into();
        entry.guess = Some(number_text(g));
        entry.direction = Some(
            if g == a {
                "exact"
            } else if g > a {
                "high"
            } else {
                "low"
            }
            .into(),
        );
        // the times off to two decimals: floor(100 big / small + 1/2) hundredths
        let hundredths = (200 * i128::from(big) + i128::from(small)) / (2 * i128::from(small));
        entry.times = Some(hundredths as f64 / 100.0);
        entry.share = quiz::round_half_up(Frac::new(100 * shared.n, shared.d));
    }
    let new = s.answered(entry.clone(), p.numbers.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(entry.result == "spot");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
