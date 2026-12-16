//! N-Back: a square lights up on a 3 × 3 grid (and/or a letter shows); press "match" when it is the
//! same as n steps back. A step game: one stimulus at a time, never one ahead; the phone sends each
//! trial's presses at the end of its interval (the rules refuse an end sooner than the interval on
//! the clock), they are judged and the next is served. The same rules as La Promo's
//! `apps/api/app/games/n_back/game.py` (tests/contract/n_back.rs checks them against it). Points
//! (per channel the share of matches caught less the share of false alarms) are the caller's:
//! `result` has each channel's hits, misses, false alarms and correct rejections.
//!
//! The puzzle's `show_ms` is how long a stimulus stays (La Promo's `shown_ms()`: the setting, never
//! the whole interval).

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

const CELLS: [usize; 8] = [0, 1, 2, 3, 5, 6, 7, 8]; // the 8 outer squares; the centre holds the letter
const LETTERS: [&str; 8] = ["C", "H", "K", "L", "Q", "R", "S", "T"];
const READY_MS: i64 = 2_100; // "3, 2, 1" before the first trial (and a resumed one)
const LATE_MS: i64 = 1_500; // a trial's end sent as the clock ran out still counts this soon after
const EARLY_SLACK_MS: i64 = 50; // the server's clock rounding for "the interval is over"
const CHANNELS: [&str; 2] = ["pos", "let"];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    /// Steps back: 1 is the one before.
    pub n: usize,
    /// Scored trials (the first n only to remember).
    pub trials: usize,
    /// Time between two stimuli, in ms.
    pub interval: i64,
    /// How long each stimulus stays, in ms.
    pub show_ms: i64,
    /// `position`, `letter` or `dual`.
    pub stimuli: String,
    /// Share of trials that match, per channel, in %.
    pub match_share: i64,
    /// Non-matches often repeat n-1 or n+1 back.
    pub lures: bool,
    pub feedback: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 90,
            n: 1,
            trials: 20,
            interval: 2500,
            show_ms: 800,
            stimuli: "position".into(),
            match_share: 30,
            lures: false,
            feedback: true,
        }
    }
}

/// La Promo's content (the two streams: the squares and the letters) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub pos: Vec<usize>,
    #[serde(rename = "let")]
    pub letters: Vec<String>,
    #[serde(default = "one")]
    pub n: usize,
    #[serde(default = "twenty")]
    pub trials: usize,
    #[serde(default = "interval")]
    pub interval: i64,
    /// How long a stimulus stays.
    #[serde(default = "show")]
    pub show_ms: i64,
    #[serde(default = "position")]
    pub stimuli: String,
    #[serde(default = "yes")]
    pub feedback: bool,
    #[serde(default = "ninety")]
    pub time_limit_s: i64,
}

fn one() -> usize {
    1
}
fn twenty() -> usize {
    20
}
fn interval() -> i64 {
    2500
}
fn show() -> i64 {
    800
}
fn position() -> String {
    "position".into()
}
fn yes() -> bool {
    true
}
fn ninety() -> i64 {
    90
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Tally {
    pub hits: usize,
    pub misses: usize,
    /// False alarms.
    pub fa: usize,
    /// Correct rejections.
    pub cr: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The stimulus on screen.
    pub at: usize,
    /// The clock when it was served (none: `ready` serves it).
    pub served_at: Option<i64>,
    pub lead_ms: i64,
    pub tally: BTreeMap<String, Tally>,
    /// Each trial's end: [the clock, pos pressed, let pressed].
    pub log: Vec<(i64, bool, bool)>,
    pub finished: bool,
    /// `trials` or `time`.
    pub end: Option<String>,
}

/// A stream with exactly `matches` n-back matches; non-matches may be lures.
fn stream<T: Clone + PartialEq>(
    rng: &mut Rng,
    values: &[T],
    n: usize,
    trials: usize,
    matches: usize,
    lures: bool,
) -> Vec<T> {
    let hit: HashSet<usize> = rng
        .sample(&(0..trials).collect::<Vec<_>>(), matches)
        .into_iter()
        .collect();
    let mut out: Vec<T> = vec![];
    for i in 0..n + trials {
        if i < n {
            out.push(rng.pick(values).clone());
            continue;
        }
        let back = out[i - n].clone();
        if hit.contains(&(i - n)) {
            out.push(back);
            continue;
        }
        let near: Vec<T> = [i as i64 - n as i64 + 1, i as i64 - n as i64 - 1]
            .iter()
            .filter(|&&j| 0 <= j && (j as usize) < i && out[j as usize] != back)
            .map(|&j| out[j as usize].clone())
            .collect();
        if lures && !near.is_empty() && rng.unit() < 0.5 {
            out.push(rng.pick(&near).clone());
        } else {
            let others: Vec<T> = values.iter().filter(|v| **v != back).cloned().collect();
            out.push(rng.pick(&others).clone());
        }
    }
    out
}

impl Puzzle {
    fn total(&self) -> usize {
        self.n + self.trials
    }

    fn channels(&self) -> &'static [&'static str] {
        match self.stimuli.as_str() {
            "position" => &["pos"],
            "letter" => &["let"],
            _ => &["pos", "let"],
        }
    }

    fn is_match(&self, channel: &str, i: usize) -> bool {
        i >= self.n
            && if channel == "pos" {
                self.pos[i] == self.pos[i - self.n]
            } else {
                self.letters[i] == self.letters[i - self.n]
            }
    }

    /// Matches the whole stream has on a channel (also those not reached).
    fn matches(&self, channel: &str) -> usize {
        (0..self.total())
            .filter(|&i| self.is_match(channel, i))
            .count()
    }

    fn stim(&self, i: usize) -> Value {
        if i >= self.pos.len() {
            return Value::Null;
        }
        let mut out = json!({"index": i});
        let on = self.channels();
        if on.contains(&"pos") {
            out["pos"] = json!(self.pos[i]);
        }
        if on.contains(&"let") {
            out["let"] = json!(self.letters[i]);
        }
        out
    }

    fn channel_facts(&self, s: &State) -> Vec<Value> {
        self.channels()
            .iter()
            .map(|&c| {
                let t = s.tally.get(c).cloned().unwrap_or_default();
                let matches = self.matches(c);
                json!({"channel": c, "hits": t.hits, "misses": t.misses, "false_alarms": t.fa,
                       "correct_rejections": t.cr, "matches": matches,
                       "non_matches": self.trials - matches})
            })
            .collect()
    }
}

pub struct NBack;

impl Game for NBack {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(30..=300).contains(&s.time_limit_s)
            || !(1..=4).contains(&s.n)
            || !(10..=40).contains(&s.trials)
            || !(1500..=4000).contains(&s.interval)
            || !(300..=1500).contains(&s.show_ms)
            || !["position", "letter", "dual"].contains(&s.stimuli.as_str())
            || !(15..=50).contains(&s.match_share)
        {
            return Err("time_limit_s 30 to 300, n 1 to 4, trials 10 to 40, interval 1500 to 4000, show_ms 300 to 1500, stimuli position, letter or dual, match_share 15 to 50".into());
        }
        let mut rng = Rng::new(seed);
        // matches a channel, halves up
        let matches = (((2 * s.match_share * s.trials as i64 + 100) / 200) as usize).max(1);
        let pos = stream(&mut rng, &CELLS, s.n, s.trials, matches, s.lures);
        let letters = stream(
            &mut rng,
            &LETTERS.map(String::from),
            s.n,
            s.trials,
            matches,
            s.lures,
        );
        Ok(Puzzle {
            pos,
            letters,
            n: s.n,
            trials: s.trials,
            interval: s.interval,
            show_ms: s.show_ms.min(s.interval - 150),
            stimuli: s.stimuli.clone(),
            feedback: s.feedback,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        p.n >= 1
            && p.trials >= 1
            && p.pos.len() == p.total()
            && p.letters.len() == p.total()
            && p.interval > 0
            && p.time_limit_s > 0
            && ["position", "letter", "dual"].contains(&p.stimuli.as_str())
            && state.is_none_or(|s| {
                (s.at < p.total() || s.finished && s.at <= p.total())
                    && p.channels().iter().all(|c| s.tally.contains_key(*c))
            })
    }

    fn start(p: &Puzzle) -> State {
        State {
            at: 0,
            served_at: None,
            lead_ms: READY_MS,
            tally: p
                .channels()
                .iter()
                .map(|c| (c.to_string(), Tally::default()))
                .collect(),
            log: vec![],
            finished: false,
            end: None,
        }
    }

    /// The stimulus on screen and the n before it (already shown); none after it.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"n": p.n, "trials": p.trials, "interval": p.interval, "show_ms": p.show_ms,
               "stimuli": p.stimuli, "feedback": p.feedback, "total": p.total(), "at": s.at,
               "stim": if s.finished { Value::Null } else { p.stim(s.at) },
               "recent": (s.at.saturating_sub(p.n)..s.at).map(|i| p.stim(i)).collect::<Vec<_>>(),
               "ready_ms": READY_MS,
               "hits": s.tally.values().map(|t| t.hits).sum::<usize>(),
               "false_alarms": s.tally.values().map(|t| t.fa).sum::<usize>(),
               "finished": s.finished})
    }

    /// `{index, action: "ready"}` (re)starts the stimulus on screen (the first one, a resumed
    /// one); `{index, pos: bool, let: bool}` ends it with its presses, once its interval is over
    /// (`too_soon`). The answer says each channel's verdict (`hits`, `misses`, `fa`, `cr`: none for
    /// the first n) and serves the next stimulus.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(press(p, s, mv, elapsed_ms))
    }

    /// Per channel: the `hits`, `misses`, `false_alarms` and `correct_rejections` so far, the
    /// `matches` the whole stream has (also those not reached) and its `non_matches`; and each
    /// trial's end (`log`: `[clock, pos pressed, let pressed]`).
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"n": p.n, "trials": p.trials, "answered": s.log.len(),
               "channels": p.channel_facts(s), "end": s.end, "log": s.log})
    }

    fn reveal(p: &Puzzle, s: &State) -> Value {
        let channels: Vec<Value> = p
            .channel_facts(s)
            .into_iter()
            .map(|c| {
                json!({"channel": c["channel"], "hits": c["hits"], "matches": c["matches"],
                            "false_alarms": c["false_alarms"], "non_matches": c["non_matches"]})
            })
            .collect();
        json!({"n": p.n, "channels": channels})
    }
}

fn press(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("index"), 0, 10_000)
        .ok_or_else(|| refuse("invalid_move", "Say which stimulus this is (its index)."))?;
    if index as usize != s.at {
        return Err(refuse("wrong_trial", "That isn't the stimulus on screen."));
    }
    if elapsed_ms > p.time_limit_s * 1000 + LATE_MS {
        let over = State {
            finished: true,
            end: Some("time".into()),
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"index": s.at, "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    if mv.get("action").and_then(Value::as_str) == Some("ready") {
        let new = State {
            served_at: Some(elapsed_ms),
            lead_ms: READY_MS,
            ..s.clone()
        };
        return Ok(Step {
            state: new,
            answer: json!({"index": s.at, "lead_ms": READY_MS}),
            finished: false,
            pause_ms: 0,
        });
    }
    let mut pressed = [false; 2];
    for (k, c) in CHANNELS.iter().enumerate() {
        pressed[k] = match mv.get(*c) {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(refuse(
                    "invalid_move",
                    "Send pos and let, each true or false.",
                ));
            }
        };
    }
    let served = s
        .served_at
        .ok_or_else(|| refuse("not_ready", "Start the trial first."))?;
    if elapsed_ms < served + s.lead_ms + p.interval - EARLY_SLACK_MS {
        return Err(refuse("too_soon", "This stimulus's time isn't over yet."));
    }
    let mut tally = s.tally.clone();
    let mut verdicts = serde_json::Map::new();
    if s.at >= p.n {
        for &c in p.channels() {
            let did = pressed[CHANNELS.iter().position(|x| *x == c).unwrap()];
            let t = tally.get_mut(c).unwrap();
            let key = match (p.is_match(c, s.at), did) {
                (true, true) => {
                    t.hits += 1;
                    "hits"
                }
                (true, false) => {
                    t.misses += 1;
                    "misses"
                }
                (false, true) => {
                    t.fa += 1;
                    "fa"
                }
                (false, false) => {
                    t.cr += 1;
                    "cr"
                }
            };
            verdicts.insert(c.into(), json!(key));
        }
    }
    let end = if s.at + 1 >= p.total() {
        Some("trials")
    } else if elapsed_ms >= p.time_limit_s * 1000 {
        Some("time")
    } else {
        None
    };
    let mut new = State {
        at: s.at + 1,
        served_at: if end.is_some() {
            None
        } else {
            Some(elapsed_ms)
        },
        lead_ms: 0,
        tally,
        finished: end.is_some(),
        end: end.map(String::from),
        ..s.clone()
    };
    new.log.push((elapsed_ms, pressed[0], pressed[1]));
    let mut said = json!({"index": s.at, "verdicts": verdicts,
                          "next": if end.is_some() { Value::Null } else { p.stim(s.at + 1) }});
    if let Some(end) = end {
        said["end"] = json!(end);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
