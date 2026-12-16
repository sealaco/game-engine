//! Math Sprint: mental sums against the clock, one at a time, harder step by step. A step game:
//! each answer (or skip) is a move, and the next question comes with it; a question is timed from
//! when it was served. The same rules as La Promo's `apps/api/app/games/math_sprint/game.py`
//! (tests/contract/math_sprint.rs checks them against it). Points (a right answer's by its time
//! against its step's fast window, a wrong one's cost, the bonus for each whole second left) are
//! the caller's: `result` has each answer's time and, for a round finished before the clock, the
//! whole seconds left (`seconds_left`, a round counted as taking at least 800 ms a question).
//!
//! With `tracks_split` the puzzle holds a round for each class track (`GS`, `LS`, `ES`, `LH`),
//! `state.track` says which one a player has (`start` gives `GS`; a caller sets it to the student's
//! before the first move).

use crate::game::{Game, Moved, Step, playing, py_strip, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

const TRACKS: [&str; 4] = ["GS", "LS", "ES", "LH"];
const MIN_ANSWER_MS: i64 = 800; // the time-left bonus counts a round as taking at least this a question
const MAX_TRIES: usize = 20; // wrong answers a question takes on "retry" before it moves on
const LATE_MS: i64 = 1_500; // an answer sent as the clock ran out still counts if it comes this soon after
const DRAWS: usize = 30; // tries at a question not asked yet in the round
const MAX_DIGITS: usize = 12; // the longest answer taken
const FAST_ANSWER_MS: i64 = 300; // an answer quicker than this is flagged for review (`timing`)

const OPS: [&str; 4] = ["+", "−", "×", "÷"];

/// A difficulty step: the questions up to `to` (from the step before's end + 1), each made with
/// one of `ops`: + and − from numbers `lo` to `hi`, × factors and ÷ divisors and results from 2
/// to `mul`. A right answer within `fast_window_s` earns full points.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Level {
    pub to: usize,
    pub ops: Vec<String>,
    pub lo: i64,
    pub hi: i64,
    pub mul: i64,
    pub fast_window_s: f64,
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub question_count: usize,
    /// `next` (the next question) or `retry` (the same one again, up to 20 tries).
    pub after_wrong: String,
    pub allow_skip: bool,
    pub steps: Vec<Level>,
    pub tracks_split: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let step = |to, ops: &[&str], lo, hi, mul, fast_window_s| Level {
            to,
            ops: ops.iter().map(|o| o.to_string()).collect(),
            lo,
            hi,
            mul,
            fast_window_s,
        };
        Settings {
            time_limit_s: 120,
            question_count: 40,
            after_wrong: "next".into(),
            allow_skip: true,
            steps: vec![
                step(10, &["+", "−"], 1, 20, 5, 3.0),
                step(25, &["+", "−", "×"], 5, 50, 10, 3.0),
                step(40, &["+", "−", "×", "÷"], 10, 99, 12, 4.0),
            ],
            tracks_split: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Question {
    pub a: i64,
    pub op: String,
    pub b: i64,
    pub answer: i64,
    /// The step that made it.
    #[serde(default)]
    pub step: usize,
}

/// La Promo's content (the steps and the rounds) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub steps: Vec<Level>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracks: Option<BTreeMap<String, Vec<Question>>>,
    #[serde(default = "two_minutes")]
    pub time_limit_s: i64,
    #[serde(default = "next_")]
    pub after_wrong: String,
    #[serde(default = "yes")]
    pub allow_skip: bool,
}

fn two_minutes() -> i64 {
    120
}
fn next_() -> String {
    "next".into()
}
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Answered {
    pub index: usize,
    /// The number typed (none: a skip).
    pub given: Option<i64>,
    /// `right`, `wrong` or `skipped`.
    pub result: String,
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The class track whose round this is (none when the day isn't split).
    pub track: Option<String>,
    /// The question on screen (questions before it are over).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    /// Wrong tries at it (when the player may try again).
    pub tries: usize,
    pub log: Vec<Answered>,
    pub finished: bool,
    /// The clock when the last question was over.
    pub end_ms: Option<i64>,
}

impl Level {
    /// One question: an operation of the step's; + and − from its numbers (a ≥ b for −), × and ÷
    /// up to `mul` (÷ as (b × r) ÷ b), so every answer is a whole number, never below 0.
    fn question(&self, rng: &mut Rng) -> Question {
        let mut ops: Vec<&str> = vec![];
        for o in &self.ops {
            if !ops.contains(&o.as_str()) {
                ops.push(o);
            }
        }
        let op = if ops.is_empty() { "+" } else { *rng.pick(&ops) };
        let q = |a, b, answer| Question {
            a,
            op: op.into(),
            b,
            answer,
            step: 0,
        };
        if op == "+" || op == "−" {
            let (lo, hi) = (self.lo.min(self.hi), self.lo.max(self.hi));
            let (a, b) = (rng.between(lo, hi), rng.between(lo, hi));
            return if op == "+" {
                q(a, b, a + b)
            } else {
                let (a, b) = (a.max(b), a.min(b));
                q(a, b, a - b)
            };
        }
        if op == "×" {
            let (a, b) = (rng.between(2, self.mul), rng.between(2, self.mul));
            return q(a, b, a * b);
        }
        let (b, r) = (rng.between(2, self.mul), rng.between(2, self.mul));
        q(b * r, b, r)
    }
}

fn step_of(steps: &[Level], index: usize) -> usize {
    steps
        .iter()
        .position(|s| s.to >= index + 1)
        .unwrap_or(steps.len() - 1)
}

/// The round's questions in order, each made by its step, none asked twice while its step can
/// make another (a step too small for its questions repeats some).
fn make_round(rng: &mut Rng, s: &Settings) -> Vec<Question> {
    let mut asked: HashSet<(i64, String, i64)> = HashSet::new();
    let mut out = vec![];
    for i in 0..s.question_count {
        let step = step_of(&s.steps, i);
        let mut question = s.steps[step].question(rng);
        for _ in 1..DRAWS {
            if !asked.contains(&(question.a, question.op.clone(), question.b)) {
                break;
            }
            question = s.steps[step].question(rng);
        }
        asked.insert((question.a, question.op.clone(), question.b));
        out.push(Question { step, ..question });
    }
    out
}

/// The answer typed, as a whole number (spaces trimmed); none when it is empty (an empty answer
/// changes nothing). Anything else that isn't one is refused (`invalid_answer`).
fn given(value: Option<&Value>) -> Result<Option<i64>, crate::game::Refused> {
    let refused = || refuse("invalid_answer", "Answer with a whole number.");
    let limit = 10_i64.pow(MAX_DIGITS as u32);
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) => {
            let t = py_strip(t);
            if t.is_empty() {
                return Ok(None);
            }
            let digits = t.strip_prefix('-').unwrap_or(t);
            if t.chars().count() <= MAX_DIGITS
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
            {
                return t.parse().map(Some).map_err(|_| refused());
            }
            Err(refused())
        }
        Some(Value::Number(n)) => match n.as_i64() {
            Some(v) if v.abs() < limit => Ok(Some(v)),
            Some(_) => Err(refused()),
            None => match n.as_f64() {
                // a whole float (3.0): through its text, as a cast of it to i64 doesn't build to plain JS
                Some(f) if f.fract() == 0.0 && f.abs() < limit as f64 => {
                    format!("{f:.0}").parse().map(Some).map_err(|_| refused())
                }
                _ => Err(refused()),
            },
        },
        _ => Err(refused()),
    }
}

impl Puzzle {
    /// The player's questions: their class track's (`GS`'s for one without), else the one round.
    fn questions_of(&self, s: &State) -> &[Question] {
        match &self.tracks {
            Some(tracks) => s
                .track
                .as_ref()
                .and_then(|t| tracks.get(t))
                .filter(|q| !q.is_empty())
                .or_else(|| tracks.get(TRACKS[0]))
                .map_or(&[], Vec::as_slice),
            None => &self.questions,
        }
    }

    fn fast_s(&self, q: &Question) -> f64 {
        self.steps[q.step.min(self.steps.len() - 1)].fast_window_s
    }

    fn question_view(&self, s: &State) -> Value {
        let q = &self.questions_of(s)[s.at];
        json!({"index": s.at, "a": q.a, "op": q.op, "b": q.b, "fast_s": self.fast_s(q),
               "shown_ms": s.shown_ms})
    }

    /// The whole seconds left on the clock when a round of `count` questions ended at `end_ms`,
    /// the round taking at least 800 ms a question.
    fn seconds_left(&self, end_ms: i64, count: usize) -> i64 {
        let used = end_ms.max(count as i64 * MIN_ANSWER_MS);
        ((self.time_limit_s * 1000 - used) / 1000).max(0)
    }
}

fn counts(s: &State) -> (usize, usize, usize) {
    let of = |r: &str| s.log.iter().filter(|e| e.result == r).count();
    (of("right"), of("wrong"), of("skipped"))
}

pub struct MathSprint;

impl Game for MathSprint {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Answers (right or wrong, not skips) in under 300 ms: no one reads a sum and types its answer
    /// that fast.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let times: Vec<i64> = s.map_or(vec![], |s| {
            s.log
                .iter()
                .filter(|e| e.result != "skipped" && e.ms < FAST_ANSWER_MS)
                .map(|e| e.ms)
                .collect()
        });
        let fast = match times.iter().min() {
            None => json!({}),
            Some(least) => json!({"quick_answers": format!(
                "{} in under {FAST_ANSWER_MS} ms (fastest {least} ms)", times.len())}),
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    /// Questions that come twice in a round: a step's numbers are too few for its questions.
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        let rounds: Vec<&Vec<Question>> = match &p.tracks {
            Some(tracks) => tracks.values().collect(),
            None => vec![&p.questions],
        };
        let twice = rounds.iter().any(|qs| {
            let keys: HashSet<(i64, &str, i64)> =
                qs.iter().map(|q| (q.a, q.op.as_str(), q.b)).collect();
            keys.len() != qs.len()
        });
        Some(if twice {
            vec![json!({"code": "repeats", "level": "warn", "field": null,
                        "message": "Some questions come twice in a round: a step's numbers are too few for its questions."})]
        } else {
            vec![]
        })
    }

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(30..=900).contains(&s.time_limit_s)
            || !(5..=100).contains(&s.question_count)
            || !["next", "retry"].contains(&s.after_wrong.as_str())
            || !(1..=20).contains(&s.steps.len())
            || s.steps.iter().any(|t| {
                !(1..=100).contains(&t.to)
                    || t.ops.len() > 4
                    || t.ops.iter().any(|o| !OPS.contains(&o.as_str()))
                    || !(0..=1000).contains(&t.lo)
                    || !(1..=1000).contains(&t.hi)
                    || !(2..=20).contains(&t.mul)
                    || !(1.0..=30.0).contains(&t.fast_window_s)
            })
        {
            return Err("time_limit_s 30 to 900, question_count 5 to 100, after_wrong next or retry, 1 to 20 steps (to 1 to 100, ops of + − × ÷, lo 0 to 1000, hi 1 to 1000, mul 2 to 20, fast_window_s 1 to 30)".into());
        }
        let (questions, tracks) = if s.tracks_split {
            let by_track = TRACKS
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut rng =
                        Rng::new(seed ^ (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                    (t.to_string(), make_round(&mut rng, s))
                })
                .collect();
            (vec![], Some(by_track))
        } else {
            (make_round(&mut Rng::new(seed), s), None)
        };
        Ok(Puzzle {
            steps: s.steps.clone(),
            questions,
            tracks,
            time_limit_s: s.time_limit_s,
            after_wrong: s.after_wrong.clone(),
            allow_skip: s.allow_skip,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let sound = |qs: &[Question]| !qs.is_empty();
        !p.steps.is_empty()
            && p.time_limit_s > 0
            && match &p.tracks {
                Some(t) => !t.is_empty() && t.values().all(|q| sound(q)),
                None => sound(&p.questions),
            }
            && state.is_none_or(|s| {
                let qs = p.questions_of(s);
                (s.at < qs.len() || s.finished) && s.at <= qs.len()
            })
    }

    /// A round from its first question, served as the game starts (the clock's 0): the `GS` track's
    /// when the day is split.
    fn start(p: &Puzzle) -> State {
        let track = p.tracks.as_ref().map(|t| {
            if t.contains_key(TRACKS[0]) {
                TRACKS[0].to_string()
            } else {
                t.keys().next().unwrap().clone()
            }
        });
        State {
            track,
            at: 0,
            shown_ms: 0,
            tries: 0,
            log: vec![],
            finished: false,
            end_ms: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let qs = p.questions_of(s);
        let at = s.at.min(qs.len());
        let (right, wrong, skipped) = counts(s);
        json!({"count": qs.len(), "done": at,
               "question": if s.finished || at >= qs.len() { Value::Null } else { p.question_view(s) },
               "tries": s.tries, "right": right, "wrong": wrong, "skipped": skipped,
               "history": s.log, "track": s.track, "finished": s.finished})
    }

    /// `{index, answer}` or `{index, skip: true}` for the question on screen (another `index` is
    /// refused, `wrong_question`, so a move sent twice never answers the next). An empty answer
    /// changes nothing (`ignored`). Right, or wrong when the player goes on: the next question is
    /// served; wrong when they may try again: the same question, its clock running. An answer more
    /// than 1.5 s past the clock isn't counted: the round is over (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    /// The `right`, `wrong` and `skipped` answers, how many questions are `done` of the `count`,
    /// every answer with its time (`answers`: `given` is none for a skip) and, when every question
    /// was over before the clock, the whole `seconds_left` (else none).
    fn result(p: &Puzzle, s: &State) -> Value {
        let qs = p.questions_of(s);
        let (right, wrong, skipped) = counts(s);
        let left = (s.at >= qs.len())
            .then_some(s.end_ms)
            .flatten()
            .map(|end| p.seconds_left(end, qs.len()));
        json!({"right": right, "wrong": wrong, "skipped": skipped, "done": s.at.min(qs.len()),
               "count": qs.len(), "answers": s.log, "end_ms": s.end_ms, "seconds_left": left})
    }

    /// The questions the player was served, with their answers.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let qs = p.questions_of(s);
        let seen = qs.len().min(s.at + 1);
        let questions: Vec<Value> = qs[..seen]
            .iter()
            .enumerate()
            .map(|(i, q)| json!({"index": i, "a": q.a, "op": q.op, "b": q.b, "answer": q.answer}))
            .collect();
        json!({"questions": questions})
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let qs = p.questions_of(s);
    let index = whole(mv.get("index"), 0, 10_000)
        .ok_or_else(|| refuse("invalid_move", "Say which question you answer (its index)."))?;
    if index as usize != s.at || s.at >= qs.len() {
        return Err(refuse(
            "wrong_question",
            "That isn't the question on screen.",
        ));
    }
    let limit_ms = p.time_limit_s * 1000;
    if elapsed_ms > limit_ms + LATE_MS {
        let over = State {
            finished: true,
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"index": s.at, "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let skip = mv.get("skip") == Some(&Value::Bool(true));
    if skip && !p.allow_skip {
        return Err(refuse("no_skips", "Skipping is off today."));
    }
    let typed = if skip { None } else { given(mv.get("answer"))? };
    if typed.is_none() && !skip {
        return Ok(Step {
            state: s.clone(),
            answer: json!({"index": s.at, "ignored": true}),
            finished: false,
            pause_ms: 0,
        });
    }
    let q = &qs[s.at];
    let (result, done_with) = if skip {
        ("skipped", true)
    } else if typed == Some(q.answer) {
        ("right", true)
    } else {
        let tries = s.tries + 1;
        ("wrong", p.after_wrong == "next" || tries >= MAX_TRIES)
    };
    let entry = Answered {
        index: s.at,
        given: typed,
        result: result.into(),
        ms: (elapsed_ms - s.shown_ms).max(0),
    };
    let mut new = s.clone();
    new.log.push(entry.clone());
    if done_with {
        new.at = s.at + 1;
        new.tries = 0;
        new.shown_ms = elapsed_ms;
    } else {
        new.tries = s.tries + 1;
    }
    let all_done = new.at >= qs.len();
    if all_done {
        new.end_ms = Some(elapsed_ms);
    }
    new.finished = all_done || elapsed_ms >= limit_ms;
    let mut said = json!({"index": entry.index, "given": entry.given, "result": entry.result,
                          "ms": entry.ms});
    if done_with {
        said["answer"] = json!(q.answer);
    } else {
        said["tries"] = json!(new.tries);
    }
    if !all_done && done_with && !new.finished {
        said["question"] = p.question_view(&new);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
