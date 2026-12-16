//! Guess the Year: read an event, slide to the year it happened, lock it in; the closer, the more
//! points. A step game, one event at a time: each has its own clock (none when `clock_s` is 0), the
//! year and a line about it show off the clock until `next`. How far off a year was (`off`) and
//! whether it was within `full_years` (`full`) are La Promo's; the points (their curve by the
//! years off or the event's age) are the caller's. The same rules as La Promo's
//! `apps/api/app/games/guess_the_year/game.py` (tests/contract/guess_the_year.rs checks them
//! against it).
//!
//! `content` is the day as La Promo's `generate` builds it: `{lo, hi, events: [{id, category,
//! year, text, fun, difficulty}], relaxed}`, `lo` and `hi` the slider's years. Which events play
//! on which day stays with the caller.

use crate::game::{Game, Moved, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Seconds an event; 0: no clock an event.
    pub clock_s: i64,
    /// An answer within this many years is full points.
    pub full_years: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_s: 20,
            full_years: 1,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub category: String,
    pub year: i64,
    pub text: String,
    pub fun: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub lo: i64,
    pub hi: i64,
    pub events: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_s: i64,
    pub full_years: i64,
}

#[derive(Deserialize)]
struct Day {
    lo: i64,
    hi: i64,
    events: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `answered` or `timeout`.
    pub result: String,
    pub year: Option<i64>,
    /// Years from the right one (also for a timeout: what the slider was on).
    pub off: i64,
    pub ms: i64,
}

type State = Run<Entry>;

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.events[s.at];
    json!({"index": s.at, "category": item.category, "text": item.text, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.events[e.index];
    json!({"index": e.index, "result": e.result, "year": e.year, "correct_year": item.year,
           "fun": item.fun, "off": e.off,
           "full": e.result == "answered" && e.off <= p.full_years.max(0)})
}

pub struct GuessTheYear;

impl Game for GuessTheYear {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(0..=900).contains(&s.clock_s) || !(0..=100).contains(&s.full_years) {
            return Err("clock_s is 0 to 900, full_years 0 to 100".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            lo: day.lo,
            hi: day.hi,
            events: day.events,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
            full_years: s.full_years,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: events and the slider's years `lo` to `hi`".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.events.is_empty()
            && p.lo <= p.hi
            && p.clock_s >= 0
            && state.is_none_or(|s| {
                s.fits(p.events.len()) && s.answers.iter().all(|e| e.index < p.events.len())
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The event on screen (never its year), the answers so far.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.events.len();
        json!({"count": p.events.len(), "position": s.at.min(p.events.len()),
               "lo": p.lo, "hi": p.hi,
               "event": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "finished": finished})
    }

    /// `{index, year}` locks a year in for the event on screen (the app sends the slider's year
    /// when the event's time runs out); `{type: "next"}` ends the reveal, off the clock
    /// (`pause_ms`). An answer after the event's time and 1.5 s scores nothing (`timeout`, and the
    /// pause is the wait past the time).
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
        let answered = s.answers.iter().filter(|e| e.result == "answered");
        let full = answered
            .clone()
            .filter(|e| e.off <= p.full_years.max(0))
            .count();
        json!({"answered": answered.count(), "full": full,
               "timeouts": s.answers.iter().filter(|e| e.result == "timeout").count(),
               "events": p.events.len(), "log": s.answers})
    }

    /// Every event of the day with its year and line, the player's year (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let events: Vec<Value> = p
            .events
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "category": item.category, "text": item.text,
                       "correct_year": item.year, "fun": item.fun,
                       "year": e.and_then(|e| e.year), "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"events": events})
    }

    /// The day against the bank as it is now (`content: {events: [{id, category, year, text, fun,
    /// difficulty}]}`): an event removed or edited (bad: build the day again), and a repeat within
    /// the no-repeat days (warn).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if p.relaxed.iter().any(|c| c == "repeat") {
            out.push(quiz::warn(
                "relaxed_repeat",
                "Some events come back before the no-repeat days are over: add events.",
            ));
        }
        if let Some(now) = quiz::bank_by_id(args, "events") {
            let entries: Vec<Option<bool>> = p
                .events
                .iter()
                .map(|item| {
                    let found = now.get(&item.id)?;
                    let text = |k: &str| quiz::id_text(&found[k]);
                    let difficulty = match found["difficulty"].as_str() {
                        Some(d) if !d.is_empty() => d.to_string(),
                        _ => "medium".to_string(),
                    };
                    Some(
                        text("category") != item.category
                            || found["year"].as_i64() != Some(item.year)
                            || text("text") != item.text
                            || text("fun") != item.fun
                            || item.difficulty.as_ref().is_some_and(|d| *d != difficulty),
                    )
                })
                .collect();
            out.extend(quiz::drift(
                &entries,
                "events",
                "were removed or turned off",
            ));
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "event", "Lock a year in first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let n = p.events.len() as i64;
    if quiz::is_int(mv.get("index"), 0, n - 1) != Some(s.at as i64) {
        return Err(refuse("wrong_event", "That isn't the event on screen."));
    }
    let year = quiz::is_int(mv.get("year"), p.lo, p.hi)
        .ok_or_else(|| refuse("invalid_move", "Pick a year on the slider."))?;
    let t = (elapsed_ms - s.shown_ms).max(0);
    let event_ms = p.clock_s * 1000;
    let late = event_ms > 0 && t > event_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - event_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let entry = Entry {
        index: s.at,
        result: if late { "timeout" } else { "answered" }.into(),
        year: (!late).then_some(year),
        off: (year - p.events[s.at].year).abs(),
        ms: t,
    };
    let new = s.answered(entry.clone(), p.events.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
