//! What the quiz and content games share (CONTRACT.md): the state of the games that serve one item
//! at a time and show its answer off the clock (La Promo's `common/steps.py`, `RevealSteps`), the
//! hint records, a map tap and its distance, an issue's JSON, and the shuffles of a player's own
//! copy. The games themselves are `src/<game>.rs`.

// A build without the `promo` feature holds only Equation's few calls of it.
#![cfg_attr(not(feature = "promo"), allow(dead_code))]

use crate::arith::Frac;
use crate::game::{Refused, Step, playing, refuse};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The most of a pause taken off the clock in one move.
pub const REVEAL_MAX_MS: i64 = 30_000;
/// An answer this late after its item's time still counts: the network.
pub const ITEM_GRACE_MS: i64 = 1_500;
/// A time out may come this much before the item's time is up (the app's countdown starts later).
pub const EARLY_TIMEOUT_MS: i64 = 1_000;
/// The most of a photo's loading taken off the clock.
pub const LOAD_MAX_MS: i64 = 5_000;

/// La Promo's `kit.ensure_time_up`: a time out (the move with no answer) only once the item's time
/// is nearly up.
pub fn ensure_time_up(t_ms: i64, window_ms: i64) -> Result<(), Refused> {
    if t_ms < window_ms - EARLY_TIMEOUT_MS {
        Err(refuse("time_left", "There's still time: pick an answer."))
    } else {
        Ok(())
    }
}

/// `value` as a whole number in `lo..=hi`, and not a bool (`kit.is_int`).
pub fn is_int(value: Option<&Value>, lo: i64, hi: i64) -> Option<i64> {
    value?.as_i64().filter(|n| (lo..=hi).contains(n))
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The state of a game of items served one by one: `at` is the item on screen (those before it are
/// answered), `shown_ms` the clock when it was served, `revealing` that its answer shows (off the
/// clock until `next`), `answers` one entry per item answered, `hints` the hints given (`{key,
/// hint}`: a caller keeps its own keys beside them, their cost). `plays` (Sound Guess's listens),
/// `loaded` (a photo that is on screen) and `intro` (A Day As…'s intro) are for the games that
/// have them.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Run<E> {
    pub at: usize,
    pub shown_ms: i64,
    pub revealing: bool,
    pub answered_ms: Option<i64>,
    pub answers: Vec<E>,
    pub finished: bool,
    #[serde(default)]
    pub hints: Vec<Value>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plays: i64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub loaded: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub intro: bool,
}

impl<E: Clone> Run<E> {
    /// The first item, served as the game starts (the clock's 0).
    pub fn new() -> Self {
        Run {
            at: 0,
            shown_ms: 0,
            revealing: false,
            answered_ms: None,
            answers: vec![],
            finished: false,
            hints: vec![],
            plays: 0,
            loaded: false,
            intro: false,
        }
    }

    /// Whether the run can be read against `count` items: the item on screen exists (or the game
    /// is over), a reveal has an item after it and there are no more answers than items.
    pub fn fits(&self, count: usize) -> bool {
        self.at <= count
            && (self.finished || self.at < count)
            && (!self.revealing || self.at + 1 < count)
            && self.answers.len() <= count
    }

    /// The hint `key` given for item `index` (the hint records the item under `item`).
    pub fn hinted(&self, index: usize, key: &str, item: &str) -> Option<&Value> {
        self.hints
            .iter()
            .find(|h| h["key"] == key && h["hint"][item] == json!(index))
            .map(|h| &h["hint"])
    }

    /// A move's start: the game still on (`game_finished`), `next` served (the answer's wait off
    /// the clock is its `pause_ms`), no answer while one shows. `Some` is the `next` move's step;
    /// None: the move goes on to be an answer. `unanswered` is what `next` says with no answer
    /// showing; `view` is the new item's.
    pub fn start_move(
        &self,
        mv: &Value,
        elapsed_ms: i64,
        item: &str,
        unanswered: &str,
        view: impl Fn(&Run<E>) -> Value,
    ) -> Result<Option<Step<Run<E>>>, Refused> {
        playing(self.finished)?;
        if mv.get("type").and_then(Value::as_str) == Some("next") {
            if !self.revealing {
                return Err(refuse("invalid_move", unanswered));
            }
            let pause = (elapsed_ms - self.answered_ms.unwrap_or(0)).clamp(0, REVEAL_MAX_MS);
            let mut new = self.clone();
            new.at += 1;
            new.shown_ms = elapsed_ms - pause;
            new.revealing = false;
            new.answered_ms = None;
            new.plays = 0;
            new.loaded = false;
            return Ok(Some(Step {
                answer: json!({ item: view(&new) }),
                state: new,
                finished: false,
                pause_ms: pause,
            }));
        }
        if self.revealing {
            return Err(refuse(
                "invalid_move",
                format!("Go on to the next {item} first."),
            ));
        }
        Ok(None)
    }

    /// The state after the answer `entry` to one of `count` items: its answer shows, off the
    /// clock, unless it was the last or the game's clock ran out (`over`): the game is over.
    pub fn answered(
        &self,
        entry: E,
        count: usize,
        elapsed_ms: i64,
        pause: i64,
        over: bool,
    ) -> Run<E> {
        let finished = over || self.at + 1 >= count;
        let mut new = self.clone();
        new.answers.push(entry);
        new.revealing = !finished;
        new.answered_ms = (!finished).then_some(elapsed_ms - pause);
        new.finished = finished;
        if finished {
            new.at = count;
        }
        new
    }

    /// A photo says it is on screen (`{type: "shown", index}`): the wait since it was served comes
    /// off the game's clock (`LOAD_MAX_MS` at most), so it starts now. Once a photo, before its
    /// answer; a repeat, a late one or one for another item changes nothing. `view` is the item's.
    pub fn shown(
        &self,
        mv: &Value,
        elapsed_ms: i64,
        view: impl Fn(&Run<E>) -> Value,
    ) -> Step<Run<E>> {
        let stale = mv
            .get("index")
            .is_some_and(|v| !v.is_null() && *v != json!(self.at));
        if stale || self.loaded || self.revealing {
            return Step {
                answer: json!({"photo": view(self)}),
                state: self.clone(),
                finished: false,
                pause_ms: 0,
            };
        }
        let wait = (elapsed_ms - self.shown_ms).clamp(0, LOAD_MAX_MS);
        let mut new = self.clone();
        new.loaded = true;
        Step {
            answer: json!({"photo": view(&new)}),
            state: new,
            finished: false,
            pause_ms: wait,
        }
    }

    /// A hint recorded.
    pub fn with_hint(&self, key: &str, hint: &Value) -> Run<E> {
        let mut new = self.clone();
        new.hints.push(json!({"key": key, "hint": hint}));
        new
    }
}

impl<E: Clone> Default for Run<E> {
    fn default() -> Self {
        Run::new()
    }
}

/// The step an answer makes: `pause` is the wait taken off the clock (a late answer's time).
pub fn moved<E>(new: Run<E>, answer: Value, pause: i64) -> Step<Run<E>> {
    Step {
        finished: new.finished,
        state: new,
        answer,
        pause_ms: pause.max(0),
    }
}

// ---------------------------------------------------------------- issues

/// An issue as the contract lists it: `{code, level, message, field}`.
pub fn issue(code: &str, level: &str, message: impl Into<String>) -> Value {
    json!({"code": code, "level": level, "message": message.into(), "field": null})
}

pub fn bad(code: &str, message: impl Into<String>) -> Value {
    issue(code, "bad", message)
}

pub fn warn(code: &str, message: impl Into<String>) -> Value {
    issue(code, "warn", message)
}

pub fn info(code: &str, message: impl Into<String>) -> Value {
    issue(code, "info", message)
}

/// A built day's entries against the bank as it is now (La Promo's `drift_issues`): how many are
/// gone (`<noun>_off`) and how many were edited since (`<noun>_changed`); both mean build the day
/// again. `edited` is None for an entry the bank no longer has.
pub fn drift(entries: &[Option<bool>], noun: &str, gone: &str) -> Vec<Value> {
    let off = entries.iter().filter(|e| e.is_none()).count();
    let changed = entries.iter().filter(|e| **e == Some(true)).count();
    let mut out = vec![];
    if off > 0 {
        out.push(bad(
            &format!("{noun}_off"),
            format!("{off} of this day's {noun} {gone}: build the day again."),
        ));
    }
    if changed > 0 {
        out.push(bad(
            &format!("{noun}_changed"),
            format!("{changed} of this day's {noun} were edited since it was built: build the day again."),
        ));
    }
    out
}

/// The bank's list under `key` in the call's `content`, by id: None when the call sent no such
/// list (the day is then not compared with a bank).
pub fn bank_by_id<'a>(args: &'a Value, key: &str) -> Option<Map<String, Value>> {
    let list = args.get("content")?.get(key)?.as_array()?;
    let mut by_id = Map::new();
    for entry in list {
        let id = match &entry["id"] {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        by_id.insert(id, entry.clone());
    }
    Some(by_id)
}

/// An entry's id as text (a bank may send numbers).
pub fn id_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------- a player's own copy

/// The order a list of `n` is shuffled into.
pub fn order(rng: &mut Rng, n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    order
}

/// `items` in `order`.
pub fn permuted<T: Clone>(items: &[T], order: &[usize]) -> Vec<T> {
    order.iter().map(|&i| items[i].clone()).collect()
}

/// Where the item that was at `old` is after `order`.
pub fn moved_to(old: usize, order: &[usize]) -> usize {
    order.iter().position(|&o| o == old).unwrap_or(old)
}

// ---------------------------------------------------------------- the map

/// The Earth's mean radius in km, as Guess the Place's haversine reads it.
const EARTH_KM: f64 = 6371.0088;

/// A map tap `{lat, lng}`: both numbers in range (never a bool, a text, or beyond the globe).
pub fn parse_tap(value: &Value) -> Option<(f64, f64)> {
    let part = |key: &str, lo: f64, hi: f64| {
        let n = value.get(key)?.as_f64()?;
        (n.is_finite() && (lo..=hi).contains(&n)).then_some(n)
    };
    Some((part("lat", -90.0, 90.0)?, part("lng", -180.0, 180.0)?))
}

/// The distance between two (lat, lng) points in km (the haversine formula).
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let deg = std::f64::consts::PI / 180.0;
    let (lat1, lng1, lat2, lng2) = (a.0 * deg, a.1 * deg, b.0 * deg, b.1 * deg);
    let (s_lat, s_lng) = (((lat2 - lat1) / 2.0).sin(), ((lng2 - lng1) / 2.0).sin());
    let h = s_lat * s_lat + lat1.cos() * lat2.cos() * s_lng * s_lng;
    2.0 * EARTH_KM * h.sqrt().min(1.0).asin()
}

/// Python's `round_half_up(Fraction(x) * 10)` for a float `x` (0 up to a few thousand), exactly: no
/// float arithmetic past reading the number's bits.
pub fn tenths(x: f64) -> i64 {
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = (bits & ((1u64 << 52) - 1)) as i128;
    let (m, e) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1i128 << 52), exp - 1075)
    };
    if e >= 0 {
        return 0; // not a distance on Earth
    }
    let k = (-e) as u32;
    if k >= 100 {
        return 0;
    }
    // floor(10x + 1/2) = floor((20 m + 2^k) / 2^(k + 1))
    ((20 * m + (1i128 << k)) >> (k + 1)) as i64
}

/// `floor(x + 1/2)` of a fraction (La Promo's `round_half_up`).
pub fn round_half_up(x: Frac) -> i64 {
    (2 * x.n + x.d).div_euclid(2 * x.d) as i64
}

/// `a <= b` for fractions.
pub fn le(a: Frac, b: Frac) -> bool {
    a.n * b.d <= b.n * a.d
}

/// La Promo's `even_bonus`: all of `max` within `fast`, none from `end` on (both in ms, as
/// fractions), evenly less between, rounded with halves up.
pub fn even_bonus(t_ms: i64, fast: Frac, end: Frac, max: i64) -> i64 {
    let t = Frac::int(i128::from(t_ms));
    if le(t, fast) {
        return max;
    }
    if le(end, t) {
        return 0;
    }
    let share = Frac::int(i128::from(max)).mul(end.sub(t));
    share.div(end.sub(fast)).map_or(0, round_half_up)
}

/// How much of the points a tap `tenths` of a km (a tenth each) from the place earns: all within
/// `full` km, none from `zero` km or when `zero` doesn't pass `full`, evenly less between.
pub fn map_share(tenths: i64, full: i64, zero: i64) -> Frac {
    if tenths <= full * 10 {
        return Frac::int(1);
    }
    if tenths >= zero * 10 || zero <= full {
        return Frac::int(0);
    }
    Frac::new((zero * 10 - tenths) as i128, (10 * (zero - full)) as i128)
}
