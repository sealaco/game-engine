//! This or That: pairs of activity cards; tap the one you'd rather do, then say whether a fact
//! about its field is True or False. A step game: choosing never scores (there is no wrong
//! choice), the fact is timed from when it is served, and the beats, banners and the explanation
//! are off the clock (`pause_ms`). The same rules as La Promo's
//! `apps/api/app/games/this_or_that/game.py` (tests/contract/this_or_that.rs checks them against
//! it). Points (a right fact's, its speed bonus, a wrong one's cost, the finish bonus) are the
//! caller's: `result` has the facts' times and the tallies. The end screen's picks by interest
//! type are this game's only; nothing is kept.
//!
//! `content` is the day as La Promo's `generate` builds it: `{theme, theme_name, question, types:
//! [{key, emoji, name}], per_type, short, swaps, pairs: [{left, right}]}`, each card `{id, emoji,
//! activity, type, major, themes, fact, answer, explanation}`. Which pairs play on which day (the
//! weekday's theme, the balance, the pairing) stays with the caller.

use crate::game::{Game, Moved, Step, playing, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const BEAT_MS: i64 = 650; // the picked card's type shows this long before its fact
const BANNER_MS: i64 = 900; // "Time out · pair skipped" shows this long
const QUIET_MS: i64 = 800; // with the quiz off, the picked card shows this long before the next pair

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub choose_s: i64,
    pub quiz_on: bool,
    pub quiz_s: i64,
    pub show_explanation: bool,
    /// Read only to flag a day's pair of one type (`issues`).
    pub no_same_type: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            choose_s: 8,
            quiz_on: true,
            quiz_s: 6,
            show_explanation: true,
            no_same_type: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub emoji: String,
    pub activity: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub major: String,
    #[serde(default)]
    pub themes: Vec<String>,
    pub fact: String,
    pub answer: bool,
    pub explanation: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pair {
    pub left: Card,
    pub right: Card,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Kind {
    pub key: String,
    pub emoji: String,
    pub name: String,
}

#[derive(Deserialize)]
struct Day {
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    theme_name: Option<String>,
    #[serde(default)]
    question: Option<String>,
    types: Vec<Kind>,
    #[serde(default)]
    per_type: Option<usize>,
    #[serde(default)]
    short: Vec<String>,
    #[serde(default)]
    swaps: Vec<Value>,
    pairs: Vec<Pair>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub theme: Option<String>,
    pub theme_name: Option<String>,
    pub question: Option<String>,
    pub types: Vec<Kind>,
    pub per_type: Option<usize>,
    pub short: Vec<String>,
    pub swaps: Vec<Value>,
    pub pairs: Vec<Pair>,
    pub choose_s: i64,
    pub quiz_on: bool,
    pub quiz_s: i64,
    pub show_explanation: bool,
    pub no_same_type: bool,
}

/// A pair played: the side picked and, with the fact's answer, how it went.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub pos: usize,
    pub left: String,
    pub right: String,
    /// 0 (left), 1 (right) or null (a time out: the pair is skipped).
    pub side: Option<usize>,
    pub card: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub choose_ms: i64,
    /// `skipped`, `picked` (the fact not answered yet), `right`, `wrong` or `timeout`.
    pub result: String,
    /// What was answered to the fact.
    #[serde(default)]
    pub answer: Option<bool>,
    #[serde(default)]
    pub quiz_ms: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The pair on screen.
    pub at: usize,
    /// `choose`, `quiz` (the fact on screen), `reveal` (its answer) or `done`.
    pub phase: String,
    pub shown_ms: i64,
    pub quiz_ms: Option<i64>,
    pub revealed_ms: Option<i64>,
    pub answers: Vec<Entry>,
    pub finished: bool,
}

fn card_of<'a>(p: &'a Puzzle, e: &Entry) -> &'a Card {
    let pair = &p.pairs[e.pos];
    if e.side == Some(0) {
        &pair.left
    } else {
        &pair.right
    }
}

fn type_view(p: &Puzzle, key: &str) -> Value {
    match p.types.iter().find(|t| t.key == key) {
        Some(t) => json!({"key": key, "emoji": t.emoji, "name": t.name}),
        None => json!({"key": key, "emoji": "", "name": key}),
    }
}

fn pair_view(p: &Puzzle, s: &State) -> Value {
    let pair = &p.pairs[s.at];
    let side = |c: &Card| json!({"emoji": c.emoji, "activity": c.activity});
    json!({"index": s.at, "left": side(&pair.left), "right": side(&pair.right),
           "shown_ms": s.shown_ms})
}

fn fact_view(p: &Puzzle, s: &State) -> Value {
    let e = s.answers.last().expect("a fact follows a pick");
    let card = card_of(p, e);
    json!({"index": e.pos, "side": e.side, "emoji": card.emoji, "activity": card.activity,
           "major": card.major, "type": type_view(p, &card.kind), "fact": card.fact,
           "shown_ms": s.quiz_ms.unwrap_or(0)})
}

fn result_view(p: &Puzzle, e: &Entry) -> Value {
    let card = card_of(p, e);
    json!({"index": e.pos, "result": e.result, "correct": e.result == "right",
           "answer": card.answer, "given": e.answer,
           "explanation": p.show_explanation.then_some(&card.explanation)})
}

fn served(s: &State, elapsed_ms: i64, rest: i64) -> State {
    State {
        at: s.at + 1,
        phase: "choose".into(),
        shown_ms: elapsed_ms - rest,
        quiz_ms: None,
        revealed_ms: None,
        ..s.clone()
    }
}

fn ended(s: State) -> State {
    State {
        phase: "done".into(),
        finished: true,
        quiz_ms: None,
        revealed_ms: None,
        ..s
    }
}

fn step_of(state: State, answer: Value, pause_ms: i64) -> Step<State> {
    Step {
        finished: state.finished,
        state,
        answer,
        pause_ms,
    }
}

pub struct ThisOrThat;

impl Game for ThisOrThat {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=900).contains(&s.choose_s) || !(1..=900).contains(&s.quiz_s) {
            return Err("choose_s and quiz_s are 1 to 900".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            theme: day.theme,
            theme_name: day.theme_name,
            question: day.question,
            types: day.types,
            per_type: day.per_type,
            short: day.short,
            swaps: day.swaps,
            pairs: day.pairs,
            choose_s: s.choose_s,
            quiz_on: s.quiz_on,
            quiz_s: s.quiz_s,
            show_explanation: s.show_explanation,
            no_same_type: s.no_same_type,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.pairs`: a day needs at least one pair".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.pairs.is_empty()
            && p.choose_s > 0
            && p.quiz_s > 0
            && state.is_none_or(|s| {
                ["choose", "quiz", "reveal", "done"].contains(&s.phase.as_str())
                    && (s.finished || s.at < p.pairs.len())
                    && (s.phase != "reveal" || s.at + 1 < p.pairs.len())
                    && s.at <= p.pairs.len()
                    && s.answers.len() <= p.pairs.len()
                    && s.answers
                        .iter()
                        .all(|e| e.pos < p.pairs.len() && e.side.is_none_or(|side| side < 2))
                    && (s.phase == "choose"
                        || s.phase == "done"
                        || s.answers
                            .last()
                            .is_some_and(|e| e.side.is_some() && e.pos == s.at))
            })
    }

    /// The first pair, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            phase: "choose".into(),
            shown_ms: 0,
            quiz_ms: None,
            revealed_ms: None,
            answers: vec![],
            finished: false,
        }
    }

    /// The question, the types, the pair or the fact on screen and how each pair went: never a
    /// card's type before its choice, nor the answer of a fact not yet answered.
    fn view(p: &Puzzle, s: &State) -> Value {
        let phase = if s.finished { "done" } else { s.phase.as_str() };
        let answered: Vec<Value> = s
            .answers
            .iter()
            .map(|a| json!({"index": a.pos, "result": a.result, "side": a.side, "type": a.kind}))
            .collect();
        let (mut pair, mut fact, mut result) = (Value::Null, Value::Null, Value::Null);
        match phase {
            "choose" => pair = pair_view(p, s),
            "quiz" => fact = fact_view(p, s),
            "reveal" => {
                fact = fact_view(p, s);
                result = result_view(p, s.answers.last().expect("a reveal follows an answer"));
            }
            _ => {}
        }
        json!({"count": p.pairs.len(), "position": s.at, "question": p.question,
               "theme": p.theme_name, "types": p.types, "phase": phase, "pair": pair,
               "fact": fact, "result": result, "answered": answered, "finished": phase == "done"})
    }

    /// `{type: "pick", side: 0 | 1}` chooses a card (`side: null` once the time is up: the pair is
    /// skipped; `time_left` before it); `{type: "answer", answer: true | false}` answers the fact
    /// (`null` once its time is up); `{type: "next"}` ends the explanation and serves the next
    /// pair. A choice or answer after its time and 1.5 s is a time out. `pause_ms` is what is off
    /// the clock: the beat after a pick, a banner, the late wait, the explanation.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    /// The facts right (each one's time from its serving), wrong and skipped, the pairs chosen
    /// and the ones not reached.
    fn result(p: &Puzzle, s: &State) -> Value {
        let right: Vec<i64> = s
            .answers
            .iter()
            .filter(|a| a.result == "right")
            .map(|a| a.quiz_ms.unwrap_or(0))
            .collect();
        let wrong = s
            .answers
            .iter()
            .filter(|a| {
                a.result == "wrong" || a.result == "timeout" || (p.quiz_on && a.result == "picked")
            })
            .count();
        json!({"right": right.len(), "right_ms": right, "wrong": wrong,
               "skipped": s.answers.iter().filter(|a| a.result == "skipped").count(),
               "chosen": s.answers.iter().filter(|a| a.card.is_some()).count(),
               "unplayed": p.pairs.len().saturating_sub(s.answers.len()),
               "pairs": p.pairs.len(), "log": s.answers})
    }

    /// The end screen: the picks by interest type, each pair with the card picked and its fact.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let count = |key: &str| {
            s.answers
                .iter()
                .filter(|a| a.card.is_some() && a.kind.as_deref() == Some(key))
                .count()
        };
        let most = p.types.iter().map(|t| count(&t.key)).max().unwrap_or(0);
        let short = |c: &Card| json!({"emoji": c.emoji, "activity": c.activity, "type": c.kind});
        let pairs: Vec<Value> = s
            .answers
            .iter()
            .map(|e| {
                let pair = &p.pairs[e.pos];
                let picked = e.side.map(|_| {
                    let c = card_of(p, e);
                    json!({"emoji": c.emoji, "activity": c.activity, "type": c.kind,
                           "major": c.major, "fact": c.fact, "answer": c.answer,
                           "explanation": c.explanation})
                });
                json!({"index": e.pos, "left": short(&pair.left), "right": short(&pair.right),
                       "side": e.side, "result": e.result, "picked": picked})
            })
            .collect();
        json!({"picks": p.types.iter().map(|t| json!({"key": t.key, "emoji": t.emoji,
                           "name": t.name, "count": count(&t.key)})).collect::<Vec<_>>(),
               "top": p.types.iter().filter(|t| most > 0 && count(&t.key) == most)
                           .map(|t| &t.key).collect::<Vec<_>>(),
               "chosen": s.answers.iter().filter(|a| a.card.is_some()).count(),
               "pairs": pairs})
    }

    /// The day against the cards bank as it is now (`content: {cards: [card as the bank has it,
    /// `checked` false for one not checked], types: [{key, emoji, name}]}`): a card gone, not
    /// checked or changed, or a type's words changed (bad: build the day again); then a card
    /// twice, a pair of one type (when the rule is on) and a type short of cards (warn). The
    /// pairs played within the no-repeat window are the days around: not read.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut found = vec![];
        if let Some(bank) = args
            .get("content")
            .and_then(|c| c.get("cards"))
            .and_then(Value::as_array)
        {
            let now: Vec<Card> = bank
                .iter()
                .filter(|c| c["checked"] != json!(false))
                .filter_map(|c| {
                    let mut c = c.clone();
                    c["answer"] = json!(
                        c["answer"]
                            .as_bool()
                            .unwrap_or(c["answer"].as_i64().is_some_and(|n| n != 0))
                    );
                    serde_json::from_value(c).ok()
                })
                .collect();
            let mut seen: Vec<&str> = vec![];
            for (number, pair) in p.pairs.iter().enumerate() {
                for card in [&pair.left, &pair.right] {
                    if seen.contains(&card.id.as_str()) {
                        continue;
                    }
                    seen.push(&card.id);
                    match now.iter().find(|c| c.id == card.id) {
                        None => found.push(quiz::bad(
                            "card_gone",
                            format!(
                                "“{}” (pair {}) is no longer a checked card of the bank: build the day again.",
                                card.activity,
                                number + 1
                            ),
                        )),
                        Some(c) if c != card => found.push(quiz::bad(
                            "card_changed",
                            format!(
                                "“{}” (pair {}) changed in the cards bank: build the day again to play it as it is now.",
                                card.activity,
                                number + 1
                            ),
                        )),
                        Some(_) => {}
                    }
                }
            }
        }
        if let Some(types) = args
            .get("content")
            .and_then(|c| c.get("types"))
            .and_then(|t| serde_json::from_value::<Vec<Kind>>(t.clone()).ok())
            && types != p.types
        {
            found.push(quiz::bad(
                "types_changed",
                "An interest type's name changed: build the day again so students see it.",
            ));
        }
        if found.iter().any(|i| i["level"] == "bad") {
            return Some(found);
        }
        let count = |id: &str| {
            p.pairs
                .iter()
                .flat_map(|x| [&x.left, &x.right])
                .filter(|c| c.id == id)
                .count()
        };
        let mut again: Vec<&str> = p
            .pairs
            .iter()
            .flat_map(|x| [&x.left, &x.right])
            .filter(|c| count(&c.id) > 1)
            .map(|c| c.activity.as_str())
            .collect();
        again.sort_unstable();
        again.dedup();
        if !again.is_empty() {
            found.push(quiz::warn(
                "card_twice",
                format!(
                    "{} play more than once in the day: the bank is short of checked cards.",
                    again.join(", ")
                ),
            ));
        }
        let same: Vec<String> = p
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, x)| x.left.kind == x.right.kind)
            .map(|(i, _)| (i + 1).to_string())
            .collect();
        if p.no_same_type && !same.is_empty() {
            found.push(quiz::warn(
                "same_type",
                format!(
                    "Pair {}: two cards of one type, which tells nothing about the student.",
                    same.join(", ")
                ),
            ));
        }
        if !p.short.is_empty() {
            let names: Vec<String> = p
                .short
                .iter()
                .map(|k| {
                    p.types
                        .iter()
                        .find(|t| &t.key == k)
                        .map_or(k.clone(), |t| format!("{} {}", t.emoji, t.name))
                })
                .collect();
            found.push(quiz::warn(
                "type_short",
                format!(
                    "{} {} fewer checked cards than a day needs: a card shows twice.",
                    names.join(", "),
                    if p.short.len() > 1 { "have" } else { "has" }
                ),
            ));
        }
        Some(found)
    }
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let kind = mv.get("type").and_then(Value::as_str);
    match (kind, s.phase.as_str()) {
        (Some("pick"), "choose") => return pick(p, s, mv, elapsed_ms),
        (Some("answer"), "quiz") => return answer(p, s, mv, elapsed_ms),
        (Some("next"), "reveal") => return next(p, s, elapsed_ms),
        _ => {}
    }
    if !matches!(kind, Some("pick" | "answer" | "next")) {
        return Err(refuse("invalid_move", "Tap one of the two cards."));
    }
    Err(refuse(
        "invalid_move",
        match s.phase.as_str() {
            "choose" => "Choose a card first.",
            "quiz" => "Answer the fact first.",
            "reveal" => "Go on to the next pair first.",
            _ => "This game is over.",
        },
    ))
}

fn pick(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    let ask = || refuse("invalid_move", "Tap one of the two cards.");
    let raw = mv.get("side").ok_or_else(ask)?;
    let side = if raw.is_null() {
        None
    } else {
        Some(quiz::is_int(Some(raw), 0, 1).ok_or_else(ask)? as usize)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let window = p.choose_s * 1000;
    if side.is_none() {
        quiz::ensure_time_up(t, window)?;
    }
    let late = t > window + ITEM_GRACE_MS;
    let rest = if late {
        (t - window).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let timed_out = side.is_none() || late;
    let pair = &p.pairs[s.at];
    let side = if timed_out { None } else { side };
    let card = side.map(|i| if i == 0 { &pair.left } else { &pair.right });
    let entry = Entry {
        pos: s.at,
        left: pair.left.id.clone(),
        right: pair.right.id.clone(),
        side,
        card: card.map(|c| c.id.clone()),
        kind: card.map(|c| c.kind.clone()),
        choose_ms: t.min(window + ITEM_GRACE_MS),
        result: if side.is_none() { "skipped" } else { "picked" }.into(),
        answer: None,
        quiz_ms: None,
    };
    let last = s.at + 1 >= p.pairs.len();
    let mut base = s.clone();
    base.answers.push(entry.clone());
    if timed_out {
        if last {
            return Ok(step_of(
                ended(base),
                json!({"result": "skipped", "finished": true}),
                0,
            ));
        }
        let new = served(&base, elapsed_ms, rest);
        let said = json!({"result": "skipped", "finished": false, "pair": pair_view(p, &new)});
        return Ok(step_of(new, said, rest + BANNER_MS));
    }
    let card = card.expect("a pick has its card");
    let mut picked = type_view(p, &card.kind);
    picked["side"] = json!(side);
    if p.quiz_on {
        base.phase = "quiz".into();
        base.quiz_ms = Some(elapsed_ms);
        base.revealed_ms = None;
        let said = json!({"picked": picked, "fact": fact_view(p, &base), "finished": false});
        return Ok(step_of(base, said, BEAT_MS));
    }
    if last {
        return Ok(step_of(
            ended(base),
            json!({"picked": picked, "finished": true}),
            0,
        ));
    }
    let new = served(&base, elapsed_ms, 0);
    let said = json!({"picked": picked, "finished": false, "pair": pair_view(p, &new)});
    Ok(step_of(new, said, QUIET_MS))
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    let given = match mv.get("answer") {
        Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        _ => return Err(refuse("invalid_move", "Answer True or False.")),
    };
    let mut entry = s.answers.last().expect("a fact follows a pick").clone();
    let card = card_of(p, &entry);
    let t = (elapsed_ms - s.quiz_ms.unwrap_or(0)).max(0);
    let window = p.quiz_s * 1000;
    if given.is_none() {
        quiz::ensure_time_up(t, window)?;
    }
    let late = t > window + ITEM_GRACE_MS;
    let rest = if late {
        (t - window).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let given = if late { None } else { given };
    entry.result = match given {
        None => "timeout",
        Some(g) if g == card.answer => "right",
        _ => "wrong",
    }
    .into();
    entry.answer = given;
    entry.quiz_ms = Some(t.min(window + ITEM_GRACE_MS));
    let last = s.at + 1 >= p.pairs.len();
    let mut new = s.clone();
    *new.answers.last_mut().expect("an answer") = entry.clone();
    new.phase = if last { "done" } else { "reveal" }.into();
    new.revealed_ms = (!last).then_some(elapsed_ms - rest);
    new.finished = last;
    let mut said = result_view(p, &entry);
    said["finished"] = json!(last);
    let pause = if rest > 0 && !last { rest } else { 0 };
    Ok(step_of(new, said, pause))
}

fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    let pause = (elapsed_ms - s.revealed_ms.unwrap_or(0)).clamp(0, REVEAL_MAX_MS);
    let new = served(s, elapsed_ms, pause);
    Ok(step_of(
        new.clone(),
        json!({"pair": pair_view(p, &new)}),
        pause,
    ))
}
