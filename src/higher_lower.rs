//! Higher or Lower: A shows its number; is B's higher or lower? A step game, one pair at a time,
//! each with its own clock (none with `time_per` 0); a wrong answer or none in time costs a life
//! and the game ends with the pairs or the lives. The answer shows for a moment off the clock.
//! The same rules as La Promo's `apps/api/app/games/higher_lower/game.py`
//! (tests/contract/higher_lower.rs checks them against it). Points (1,000 ÷ the pairs for each
//! right answer) are the caller's: `result` has the rights and the lives left.
//!
//! `content` is the themes and their things, which stay La Promo's: `{categories: {<theme>:
//! {label, question, up, down, format, by_years, lebanon}}, items: {<theme>: [[name, number]]}}`
//! (a theme of distances is the caller's to work out), the engine makes the pairs from the seed
//! and `settings.category` (a theme, `all` or `lebanon`), `rounds` and `closeness`; or the day as
//! La Promo's `generate` builds it, `{categories, pairs: [{cat, a: [name, number], b: [name,
//! number]}]}`. `format` is `year`, `area`, `people` or a text with `{v}` for the number.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even};
use crate::quiz::{self, ITEM_GRACE_MS};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const MIN_RATIO: f64 = 1.05; // two things closer than this (or the same year) are never a pair: data rounds
const REVEAL_RIGHT_MS: i64 = 1_100; // the answer shows this long off the clock
const REVEAL_WRONG_MS: i64 = 1_900;
const TRIES: usize = 60; // pairs drawn for each round before the best is kept

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A theme's key, `all` (the world themes) or `lebanon` (the Lebanon ones).
    pub category: String,
    pub rounds: usize,
    pub lives: i64,
    /// Seconds a pair; 0: no clock a pair.
    pub time_per: i64,
    pub show_numbers: bool,
    /// `easy` (far-apart pairs), `mixed` or `hard` (close ones).
    pub closeness: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            category: "all".into(),
            rounds: 15,
            lives: 3,
            time_per: 8,
            show_numbers: true,
            closeness: "mixed".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Theme {
    pub label: String,
    pub question: String,
    pub up: String,
    pub down: String,
    pub format: String,
    #[serde(default)]
    pub by_years: bool,
    #[serde(default)]
    pub lebanon: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pair {
    pub cat: String,
    pub a: (String, f64),
    pub b: (String, f64),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub pairs: Vec<Pair>,
    pub categories: Map<String, Value>,
    pub lives: i64,
    pub time_per: i64,
    pub show_numbers: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// The answer: higher (true) or lower (false); null for a time out.
    pub up: Option<bool>,
    /// `right`, `wrong` or `timeout`.
    pub result: String,
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    pub at: usize,
    pub shown_ms: i64,
    pub lives: i64,
    pub answers: Vec<Entry>,
    pub finished: bool,
}

/// A number with commas between thousands.
fn thousands(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Python's `f"{value:g}"` for a number under 1,000,000 (six significant digits, no trailing zeros).
fn g_format(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let sci = format!("{:.5e}", value.abs());
    let exp: i32 = sci
        .split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0);
    let decimals = (5 - exp).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// A number as the student reads it ("828 m", "about 9.60 million km²", "2007").
fn shown(theme: &Theme, value: f64) -> String {
    let whole = || thousands(round_half_even(value));
    match theme.format.as_str() {
        "year" => round_half_even(value).to_string(),
        "area" if value >= 1e6 => format!("about {:.2} million km²", value / 1e6),
        "area" => format!("about {} km²", whole()),
        "people" if value >= 1000.0 => format!("about {:.2} billion people", value / 1000.0),
        "people" => format!("about {} million people", g_format(value)),
        other => other.replace("{v}", &whole()),
    }
}

impl Puzzle {
    fn theme(&self, key: &str) -> Theme {
        serde_json::from_value(self.categories[key].clone()).expect("a theme the puzzle holds")
    }

    fn pair_view(&self, s: &State) -> Value {
        if s.finished || s.at >= self.pairs.len() {
            return Value::Null;
        }
        let p = &self.pairs[s.at];
        let theme = self.theme(&p.cat);
        json!({"index": s.at, "theme": theme.label,
               "question": theme.question.replace("{a}", &p.a.0).replace("{b}", &p.b.0),
               "up": theme.up, "down": theme.down,
               "a": {"name": p.a.0, "value": self.show_numbers.then(|| shown(&theme, p.a.1))},
               "b": {"name": p.b.0}, "shown_ms": s.shown_ms})
    }

    fn answered_view(&self, e: &Entry) -> Value {
        let p = &self.pairs[e.index];
        let theme = self.theme(&p.cat);
        json!({"index": e.index, "result": e.result, "up": e.up, "correct_up": p.b.1 > p.a.1,
               "a_value": self.show_numbers.then(|| shown(&theme, p.a.1)),
               "b_value": self.show_numbers.then(|| shown(&theme, p.b.1))})
    }

    fn played(&self, s: &State) -> Value {
        let pair = self.pair_view(s);
        json!({"count": self.pairs.len(), "position": s.at.min(self.pairs.len()),
               "lives": s.lives, "max_lives": self.lives,
               "right": s.answers.iter().filter(|a| a.result == "right").count(),
               "finished": pair.is_null(), "pair": pair,
               "last": s.answers.last().map(|e| self.answered_view(e))})
    }
}

/// How far apart two numbers are: years by difference, the rest by ratio.
fn gap(years: bool, a: f64, b: f64) -> f64 {
    if years {
        (a - b).abs()
    } else {
        a.max(b) / f64::max(1e-9, a.min(b))
    }
}

fn fits_closeness(years: bool, a: f64, b: f64, closeness: &str) -> bool {
    let g = gap(years, a, b);
    if g < if years { 1.0 } else { MIN_RATIO } {
        return false;
    }
    match closeness {
        "easy" => g >= if years { 12.0 } else { 1.8 },
        "hard" => g <= if years { 5.0 } else { 1.35 },
        _ => true,
    }
}

/// `n` pairs, each theme in turn, the things used least first.
fn make_pairs(
    rng: &mut Rng,
    themes: &Map<String, Value>,
    items: &Map<String, Value>,
    category: &str,
    n: usize,
    closeness: &str,
) -> Result<Vec<Pair>, String> {
    let keys: Vec<String> = match category {
        "all" | "lebanon" => themes
            .iter()
            .filter(|(_, t)| t["lebanon"].as_bool().unwrap_or(false) == (category == "lebanon"))
            .map(|(k, _)| k.clone())
            .collect(),
        key => vec![key.to_string()],
    };
    let mut keys: Vec<String> = keys.into_iter().filter(|k| items.contains_key(k)).collect();
    keys.sort();
    if keys.is_empty() {
        return Err(format!(
            "`content.items` has no theme for category {category}"
        ));
    }
    rng.shuffle(&mut keys);
    let thing =
        |v: &Value| -> Option<(String, f64)> { Some((v[0].as_str()?.to_string(), v[1].as_f64()?)) };
    let mut used: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let mut out = vec![];
    for i in 0..n {
        let theme = &keys[i % keys.len()];
        let years = themes[theme]["by_years"].as_bool().unwrap_or(false);
        let mine: Vec<(String, f64)> = items[theme]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(thing)
            .collect();
        if mine.len() < 2 {
            continue;
        }
        let mut best: Option<((String, f64), (String, f64))> = None;
        let mut best_cost = i64::MAX;
        for _ in 0..TRIES {
            let two = rng.sample(&mine, 2);
            let (a, b) = (two[0].clone(), two[1].clone());
            if gap(years, a.1, b.1) < if years { 1.0 } else { MIN_RATIO } {
                continue;
            }
            let mut cost =
                used.get(&a.0).copied().unwrap_or(0) + used.get(&b.0).copied().unwrap_or(0);
            cost += if fits_closeness(years, a.1, b.1, closeness) {
                0
            } else {
                10
            };
            if best.is_none() || cost < best_cost {
                best = Some((a, b));
                best_cost = cost;
                if cost == 0 {
                    break;
                }
            }
        }
        let Some((a, b)) = best else { continue };
        *used.entry(a.0.clone()).or_default() += 1;
        *used.entry(b.0.clone()).or_default() += 1;
        out.push(Pair {
            cat: theme.clone(),
            a,
            b,
        });
    }
    Ok(out)
}

pub struct HigherLower;

impl Game for HigherLower {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(5..=40).contains(&s.rounds)
            || !(1..=5).contains(&s.lives)
            || !(0..=20).contains(&s.time_per)
            || !["easy", "mixed", "hard"].contains(&s.closeness.as_str())
        {
            return Err(
                "rounds is 5 to 40, lives 1 to 5, time_per 0 to 20, closeness easy, mixed or hard"
                    .into(),
            );
        }
        let themes = content["categories"]
            .as_object()
            .ok_or("bad `content`: `categories` is needed")?;
        let pairs: Vec<Pair> = if content.get("pairs").is_some() {
            serde_json::from_value(content["pairs"].clone())
                .map_err(|e| format!("bad `content.pairs`: {e}"))?
        } else {
            let items = content["items"]
                .as_object()
                .ok_or("bad `content`: `pairs` or `items` is needed")?;
            make_pairs(
                &mut Rng::new(seed),
                themes,
                items,
                &s.category,
                s.rounds,
                &s.closeness,
            )?
        };
        let used: Map<String, Value> = themes
            .iter()
            .filter(|(k, _)| pairs.iter().any(|p| &p.cat == *k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let p = Puzzle {
            pairs,
            categories: used,
            lives: s.lives,
            time_per: s.time_per,
            show_numbers: s.show_numbers,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: pairs of two things of a theme `categories` has".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.pairs.is_empty()
            && p.lives > 0
            && p.pairs.iter().all(|x| {
                p.categories
                    .get(&x.cat)
                    .is_some_and(|t| serde_json::from_value::<Theme>(t.clone()).is_ok())
            })
            && state.is_none_or(|s| {
                s.at <= p.pairs.len()
                    && (s.finished || s.at < p.pairs.len())
                    && s.answers.len() <= p.pairs.len()
                    && s.answers.iter().all(|e| e.index < p.pairs.len())
            })
    }

    fn start(p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            lives: p.lives,
            answers: vec![],
            finished: false,
        }
    }

    /// The pair on screen (A's number when the numbers show, never B's), the lives, the last
    /// answer.
    fn view(p: &Puzzle, s: &State) -> Value {
        p.played(s)
    }

    /// `{index, up: true | false}` for the pair on screen; `up: null` once its time is up
    /// (`time_left` before it; none with no clock a pair). An answer after the pair's time and
    /// 1.5 s is a time out. The answer shows off the clock (`pause_ms`, `reveal_ms` in the answer)
    /// and the next pair comes with it.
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
        json!({"right": count("right"), "wrong": count("wrong"), "timeouts": count("timeout"),
               "answered": s.answers.len(), "pairs": p.pairs.len(), "lives": s.lives,
               "log": s.answers})
    }

    /// Every pair with both numbers and the player's result (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let pairs: Vec<Value> = p
            .pairs
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let theme = p.theme(&x.cat);
                json!({"a": x.a.0, "a_value": shown(&theme, x.a.1), "b": x.b.0,
                       "b_value": shown(&theme, x.b.1),
                       "result": s.answers.iter().find(|e| e.index == i).map(|e| &e.result)})
            })
            .collect();
        json!({"pairs": pairs})
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let n = p.pairs.len() as i64;
    if quiz::is_int(mv.get("index"), 0, n - 1) != Some(s.at as i64) {
        return Err(refuse("wrong_pair", "That pair isn't the one on screen."));
    }
    let up = match mv.get("up") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        _ => return Err(refuse("invalid_move", "Answer higher or lower.")),
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let pair_ms = p.time_per * 1000;
    if up.is_none() {
        if pair_ms == 0 {
            return Err(refuse("invalid_move", "Answer higher or lower."));
        }
        quiz::ensure_time_up(t, pair_ms)?;
    }
    let late = pair_ms > 0 && t > pair_ms + ITEM_GRACE_MS;
    let pair = &p.pairs[s.at];
    let result = match up {
        Some(u) if !late => {
            if u == (pair.b.1 > pair.a.1) {
                "right"
            } else {
                "wrong"
            }
        }
        _ => "timeout",
    };
    let lives = s.lives - i64::from(result != "right");
    let mut answers = s.answers.clone();
    answers.push(Entry {
        index: s.at,
        up: if late { None } else { up },
        result: result.into(),
        ms: t,
    });
    let finished = lives <= 0 || s.at + 1 >= p.pairs.len();
    let pause = if finished {
        0
    } else if result == "right" {
        REVEAL_RIGHT_MS
    } else {
        REVEAL_WRONG_MS
    };
    let new = State {
        at: s.at + 1,
        shown_ms: elapsed_ms,
        lives,
        answers,
        finished,
    };
    let mut said = p.played(&new);
    said["reveal_ms"] = json!(pause);
    Ok(Step {
        state: new,
        answer: said,
        finished,
        pause_ms: pause,
    })
}
