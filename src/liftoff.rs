//! Liftoff: name one answer to each of the day's prompts ("Name a country in Africa"); the rarer the
//! answer, the higher the kite rises. A step game, one prompt at a time, each with its own clock
//! (plus the network's grace). An answer on the prompt's list is its tier, from the answer everyone
//! gives (balloon) to the day's gem (space); one off the list goes to the caller's judge (the AI
//! judge: `ask` gives the question, the verdict comes back into `move`): right, it is the tier the
//! judge gives, never the gem's; wrong or not judged, nothing. The same rules as La Promo's
//! `apps/api/app/games/liftoff/{game,answers}.py` (tests/contract/liftoff.rs checks them against
//! it). The tiers' points, the score and the kite's height are the caller's.
//!
//! `content` is the day's prompts: `{prompts: [{id, category, en, fr, answers: [{en, fr: [..],
//! aka: [..], tier}]}]}`, as La Promo's `prompts.json` has them. Which day plays which block is
//! the caller's (the list is a megabyte: only the day's prompts come in).
//!
//! The typed answer is matched to a name as La Promo's `norm` does: lower case, accents folded the
//! way Unicode's NFKD does for Latin letters (Latin-1, Latin Extended-A, -B and Additional,
//! ligatures, full-width forms; other compatibility characters are dropped), punctuation and
//! spaces gone, a leading article gone.

use crate::game::{Game, Moved, Refused, Step, playing, refuse, serve};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

const ITEM_GRACE_MS: i64 = 1_500; // an answer this late after its prompt's time still counts: the network
const REVEAL_MAX_MS: i64 = 30_000; // the most of a pause taken off the clock in one move
const EARLY_TIMEOUT_MS: i64 = 1_000; // a time out may come this much before the prompt's time is up
const MAX_ANSWER: usize = 60; // characters a typed answer may have
const FUZZY_MIN: usize = 6; // a name this long or longer may be matched one letter off
/// The tiers the judge may give an answer off the list: never the gem (`space`).
const JUDGE_TIERS: [&str; 5] = ["balloon", "paper_plane", "jet", "stratosphere", "satellite"];
const ARTICLES: [&str; 11] = [
    "the", "a", "an", "le", "la", "les", "l", "un", "une", "el", "al",
];

/// Accented Latin letters (and the like) as NFKD and "ignore what isn't ASCII" make them.
const FOLD: [(&str, &str); 50] = [
    ("\u{a0}¨¯´¸：；＜＝＞？＠［＼］＾＿｀", " "),
    ("０", "0"),
    ("¹１", "1"),
    ("½", "12"),
    ("¼", "14"),
    ("²２", "2"),
    ("³３", "3"),
    ("¾", "34"),
    ("４", "4"),
    ("５", "5"),
    ("６", "6"),
    ("７", "7"),
    ("８", "8"),
    ("９", "9"),
    ("ªàáâãäåāăąǎǟǡǻȁȃȧḁẚạảấầẩẫậắằẳẵặａ", "a"),
    ("ḃḅḇｂ", "b"),
    ("çćĉċčḉｃ", "c"),
    ("ďḋḍḏḑḓｄ", "d"),
    ("ǆǳ", "dz"),
    ("èéêëēĕėęěȅȇȩḕḗḙḛḝẹẻẽếềểễệｅ", "e"),
    ("ḟｆ", "f"),
    ("ﬀ", "ff"),
    ("ﬃ", "ffi"),
    ("ﬄ", "ffl"),
    ("ﬁ", "fi"),
    ("ﬂ", "fl"),
    ("ĝğġģǧǵḡｇ", "g"),
    ("ĥȟḣḥḧḩḫẖｈ", "h"),
    ("ìíîïĩīĭįǐȉȋḭḯỉịｉ", "i"),
    ("ĳ", "ij"),
    ("ĵǰｊ", "j"),
    ("ķǩḱḳḵｋ", "k"),
    ("ĺļľŀḷḹḻḽｌ", "l"),
    ("ǉ", "lj"),
    ("ḿṁṃｍ", "m"),
    ("ñńņňŉǹṅṇṉṋｎ", "n"),
    ("ǌ", "nj"),
    ("ºòóôõöōŏőơǒǫǭȍȏȫȭȯȱṍṏṑṓọỏốồổỗộớờởỡợｏ", "o"),
    ("ṕṗｐ", "p"),
    ("ｑ", "q"),
    ("ŕŗřȑȓṙṛṝṟｒ", "r"),
    ("śŝşšſșṡṣṥṧṩẛｓ", "s"),
    ("ﬅﬆ", "st"),
    ("ţťțṫṭṯṱẗｔ", "t"),
    ("ùúûüũūŭůűųưǔǖǘǚǜȕȗṳṵṷṹṻụủứừửữựｕ", "u"),
    ("ṽṿｖ", "v"),
    ("ŵẁẃẅẇẉẘｗ", "w"),
    ("ẋẍｘ", "x"),
    ("ýÿŷȳẏẙỳỵỷỹｙ", "y"),
    ("źżžẑẓẕｚ", "z"),
];

pub(crate) fn fold(c: char) -> &'static str {
    FOLD.iter()
        .find(|(chars, _)| chars.contains(c))
        .map_or("", |&(_, to)| to)
}

/// The key a name is found by: lower case, no accents, punctuation or spaces, no article.
pub fn norm(text: &str) -> String {
    let mut plain = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii() {
            plain.push(c);
        } else {
            plain.push_str(fold(c));
        }
    }
    let mut words: Vec<&str> = plain
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() > 1 && ARTICLES.contains(&words[0]) {
        words.remove(0);
    }
    words.concat()
}

/// One letter off: one added, dropped, changed, or two side by side swapped.
fn near(a: &[u8], b: &[u8]) -> bool {
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return a == b;
    }
    if a.len() == b.len() {
        let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        if diff.len() == 1 {
            return true;
        }
        let i = diff[0];
        return diff.len() == 2 && diff[1] == i + 1 && a[i] == b[i + 1] && a[i + 1] == b[i];
    }
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let i = (0..short.len())
        .find(|&k| short[k] != long[k])
        .unwrap_or(short.len());
    short[i..] == long[i + 1..]
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Answer {
    pub en: String,
    #[serde(default)]
    pub fr: Vec<String>,
    /// Other spellings.
    #[serde(default)]
    pub aka: Vec<String>,
    /// `balloon`, `paper_plane`, `jet`, `stratosphere`, `satellite` or `space` (the gem).
    pub tier: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Prompt {
    pub id: String,
    pub category: String,
    pub en: String,
    pub fr: String,
    pub answers: Vec<Answer>,
}

/// The index of the listed answer `typed` names: by name (English, French, other spellings), a
/// plural's s too; then a near spelling (one letter off) when only one answer is that near.
pub fn find(prompt: &Prompt, typed: &str) -> Option<usize> {
    let mut names: HashMap<String, usize> = HashMap::new();
    for (i, a) in prompt.answers.iter().enumerate() {
        for name in std::iter::once(&a.en).chain(&a.fr).chain(&a.aka) {
            names.entry(norm(name)).or_insert(i);
        }
    }
    names.remove("");
    let key = norm(typed);
    if key.is_empty() {
        return None;
    }
    let mut tries = vec![key.clone(), format!("{key}s")];
    if let Some(stem) = key.strip_suffix("es") {
        tries.push(stem.into());
    }
    if let Some(stem) = key.strip_suffix('s') {
        tries.push(stem.into());
    }
    if let Some(&i) = tries.iter().find_map(|k| names.get(k)) {
        return Some(i);
    }
    if key.len() < FUZZY_MIN {
        return None;
    }
    let mut close: Vec<usize> = names
        .iter()
        .filter(|(name, _)| name.len() >= FUZZY_MIN - 1 && near(key.as_bytes(), name.as_bytes()))
        .map(|(_, &i)| i)
        .collect();
    close.sort();
    close.dedup();
    (close.len() == 1).then(|| close[0])
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rounds: usize,
    pub clock_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rounds: 7,
            clock_s: 20,
        }
    }
}

#[derive(Deserialize)]
struct Content {
    prompts: Vec<Prompt>,
}

/// The day's prompts (answers and all) and a prompt's clock.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub prompts: Vec<Prompt>,
    pub clock_s: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Answered {
    pub index: usize,
    /// What was typed (null for a time out).
    pub typed: Option<String>,
    /// Milliseconds from the prompt's serving to its answer.
    pub ms: i64,
    /// `listed`, `judged`, `wrong`, `unchecked` (the judge couldn't say) or `timeout`; missing for
    /// a time out the player asked for (it is `timeout` as well).
    pub result: String,
    /// The answer it counted as.
    pub answer: Option<String>,
    pub tier: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The prompt on screen (those before it are answered).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    /// Its answer is showing (off the clock until `next`).
    pub revealing: bool,
    /// The clock when that answer came.
    pub answered_ms: Option<i64>,
    pub answers: Vec<Answered>,
    pub finished: bool,
}

/// An answer's names to show: English, and French when it has one.
fn named(a: &Answer) -> Value {
    json!({"en": a.en, "fr": a.fr.first().unwrap_or(&a.en)})
}

fn gem(p: &Prompt) -> Value {
    named(p.answers.iter().find(|a| a.tier == "space").unwrap())
}

/// The prompt on screen: never its answers.
fn item_view(p: &Puzzle, s: &State) -> Value {
    let prompt = &p.prompts[s.at];
    json!({"index": s.at, "category": prompt.category, "en": prompt.en, "fr": prompt.fr, "shown_ms": s.shown_ms})
}

/// An answered prompt: what was typed, the answer it counted as (and its French name), its tier,
/// and the prompt's gem.
fn answered_view(p: &Puzzle, e: &Answered) -> Value {
    let prompt = &p.prompts[e.index];
    let listed = e.answer.as_deref().and_then(|a| find(prompt, a));
    let answer_fr = match listed {
        Some(i) => named(&prompt.answers[i])["fr"].clone(),
        None => json!(e.answer),
    };
    json!({"index": e.index, "result": e.result, "typed": e.typed, "answer": e.answer,
           "answer_fr": answer_fr, "tier": e.tier, "gem": gem(prompt)})
}

pub struct Liftoff;

impl Game for Liftoff {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// The day's first `rounds` prompts of `content`; nothing is random.
    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(3..=10).contains(&s.rounds) || !(10..=60).contains(&s.clock_s) {
            return Err("rounds is 3 to 10, clock_s 10 to 60".into());
        }
        let content: Content = serde_json::from_value(content.clone())
            .map_err(|e| format!("bad `content`: {e} (prompts: [{{id, category, en, fr, answers: [{{en, fr, aka, tier}}]}}])"))?;
        if content.prompts.len() < s.rounds {
            return Err(format!("`content` needs {} prompts", s.rounds));
        }
        let puzzle = Puzzle {
            prompts: content.prompts[..s.rounds].to_vec(),
            clock_s: s.clock_s,
        };
        if Self::fits(&puzzle, None) {
            Ok(puzzle)
        } else {
            Err("each prompt needs answers, one of them the gem (tier `space`)".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.prompts.is_empty()
            && p.clock_s > 0
            && p.prompts
                .iter()
                .all(|x| x.answers.iter().any(|a| a.tier == "space"))
            && state.is_none_or(|s| {
                (s.at < p.prompts.len() || s.finished)
                    && s.answers.iter().all(|a| a.index < p.prompts.len())
            })
    }

    /// The first prompt, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            revealing: false,
            answered_ms: None,
            answers: vec![],
            finished: false,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let n = p.prompts.len();
        let finished = s.finished || s.at >= n;
        json!({"count": n, "position": s.at.min(n),
               "prompt": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|a| answered_view(p, a)).collect::<Vec<_>>(),
               "finished": finished})
    }

    /// `{index, answer: "text"}` answers the prompt on screen; `{index, timeout: true}` when its
    /// time ran out (not before it is up); `{type: "next"}` ends the reveal, off the clock
    /// (`pause_ms`). An answer off the prompt's list takes the call's `verdict` (`{valid, tier,
    /// matched}`, from the judge `ask` named; none: the answer is `unchecked`). An answer after
    /// the prompt's time plus the network's grace is a time out.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(
            p,
            s,
            mv,
            elapsed_ms,
            args.get("verdict").unwrap_or(&Value::Null),
        ))
    }

    /// The `prompts`, how many answers are `right` (listed or judged) and every answer: its
    /// result, tier and milliseconds.
    fn result(p: &Puzzle, s: &State) -> Value {
        let answers: Vec<Value> = s
            .answers
            .iter()
            .map(|a| json!({"index": a.index, "result": a.result, "tier": a.tier, "ms": a.ms}))
            .collect();
        json!({"prompts": p.prompts.len(), "answers": answers,
               "right": s.answers.iter().filter(|a| a.result == "listed" || a.result == "judged").count()})
    }

    /// Every prompt of the day: what was answered, its tier, and the gem.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rows: Vec<Value> = p
            .prompts
            .iter()
            .enumerate()
            .map(|(i, prompt)| {
                let view = s
                    .answers
                    .iter()
                    .find(|a| a.index == i)
                    .map(|a| answered_view(p, a));
                let of = |key: &str| view.as_ref().map_or(Value::Null, |v| v[key].clone());
                json!({"index": i, "en": prompt.en, "fr": prompt.fr, "result": of("result"),
                       "typed": of("typed"), "answer": of("answer"), "answer_fr": of("answer_fr"),
                       "tier": of("tier"), "gem": gem(prompt)})
            })
            .collect();
        json!({"prompts": rows})
    }

    /// The day's prompts against the list as it is now (`content: {prompts: [{id}]}`): the ones no
    /// longer on it (bad). Without `content` the day is not compared with a list.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let Some(now) = crate::quiz::bank_by_id(args, "prompts") else {
            return Some(vec![]);
        };
        let gone: Vec<&str> = p
            .prompts
            .iter()
            .map(|x| x.id.as_str())
            .filter(|id| !now.contains_key(*id))
            .collect();
        Some(if gone.is_empty() {
            vec![]
        } else {
            vec![crate::quiz::bad(
                "prompt_gone",
                format!("Prompts no longer on the list: {}.", gone.join(", ")),
            )]
        })
    }
}

/// The answer the move types for the prompt on screen: None for a time out (refused otherwise).
fn typed(s: &State, mv: &Value) -> Result<Option<String>, Refused> {
    if mv.get("index").and_then(Value::as_i64) != Some(s.at as i64) {
        return Err(refuse("wrong_prompt", "That isn't the prompt on screen."));
    }
    if mv.get("timeout") == Some(&json!(true)) {
        return Ok(None);
    }
    let text = mv
        .get("answer")
        .and_then(Value::as_str)
        .map_or(String::new(), |t| {
            t.split_whitespace().collect::<Vec<_>>().join(" ")
        });
    if norm(&text).is_empty() || text.chars().count() > MAX_ANSWER {
        return Err(refuse("invalid_move", "Type an answer."));
    }
    Ok(Some(text))
}

/// What an answer counts as: on the list (its tier), else the judge's verdict (never the gem's
/// tier), wrong, or `unchecked` when the judge couldn't say. `(result, answer, tier)`.
fn judged(
    prompt: &Prompt,
    text: &str,
    verdict: &Value,
) -> (&'static str, Option<String>, Option<String>) {
    if let Some(i) = find(prompt, text) {
        let a = &prompt.answers[i];
        return ("listed", Some(a.en.clone()), Some(a.tier.clone()));
    }
    if verdict.is_null() {
        return ("unchecked", None, None);
    }
    if verdict["valid"] != json!(true) {
        return ("wrong", None, None);
    }
    let matched = verdict["matched"].as_str().and_then(|m| find(prompt, m));
    if let Some(i) = matched {
        let a = &prompt.answers[i];
        let tier = if JUDGE_TIERS.contains(&a.tier.as_str()) {
            a.tier.as_str()
        } else {
            "satellite"
        };
        return ("judged", Some(a.en.clone()), Some(tier.into()));
    }
    let tier = verdict["tier"]
        .as_str()
        .filter(|t| JUDGE_TIERS.contains(t))
        .unwrap_or("jet");
    ("judged", Some(text.into()), Some(tier.into()))
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64, verdict: &Value) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("next") {
        return next(p, s, elapsed_ms);
    }
    if s.revealing {
        return Err(refuse("invalid_move", "Go on to the next prompt first."));
    }
    let said = typed(s, mv)?;
    let t = (elapsed_ms - s.shown_ms).max(0);
    let window = p.clock_s * 1000;
    let late = t > window + ITEM_GRACE_MS;
    if said.is_none() && t < window - EARLY_TIMEOUT_MS {
        return Err(refuse("time_left", "There's still time: pick an answer."));
    }
    let (result, answer, tier) = match said.as_deref().filter(|_| !late) {
        None => ("timeout", None, None),
        Some(text) => judged(&p.prompts[s.at], text, verdict),
    };
    let entry = Answered {
        index: s.at,
        typed: said,
        ms: t,
        result: result.into(),
        answer,
        tier,
    };
    let pause = if late {
        REVEAL_MAX_MS.min(t - window)
    } else {
        0
    };
    let finished = s.at + 1 >= p.prompts.len();
    let mut new = s.clone();
    new.answers.push(entry.clone());
    new.revealing = !finished;
    new.answered_ms = (!finished).then_some(elapsed_ms - pause);
    new.finished = finished;
    if finished {
        new.at = p.prompts.len();
    }
    let mut answer = answered_view(p, &entry);
    answer["finished"] = json!(finished);
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: pause,
    })
}

/// The `next` move: the answer's wait is over, the next prompt is served.
fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if !s.revealing {
        return Err(refuse("invalid_move", "Answer the prompt first."));
    }
    let pause = REVEAL_MAX_MS.min((elapsed_ms - s.answered_ms.unwrap_or(0)).max(0));
    let mut new = s.clone();
    new.at += 1;
    new.shown_ms = elapsed_ms - pause;
    new.revealing = false;
    new.answered_ms = None;
    Ok(Step {
        answer: json!({"prompt": item_view(p, &new)}),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}

/// The question for the judge when a move's answer isn't on the prompt's list: `{game, item,
/// answer, typed, question, known, tiers}`; null for a move that needs none.
fn ask(args: &Value) -> Result<Value, String> {
    let puzzle: Puzzle = crate::game::arg(args, "puzzle")?;
    let state: State = crate::game::arg(args, "state")?;
    if !Liftoff::fits(&puzzle, Some(&state)) {
        return Err("bad `state`: it doesn't fit the puzzle".into());
    }
    let mv = args.get("move").unwrap_or(&Value::Null);
    if state.finished || state.revealing || mv.get("type").is_some_and(|t| !t.is_null()) {
        return Ok(Value::Null);
    }
    let Ok(Some(text)) = typed(&state, mv) else {
        return Ok(Value::Null);
    };
    let prompt = &puzzle.prompts[state.at];
    if find(prompt, &text).is_some() {
        return Ok(Value::Null);
    }
    Ok(
        json!({"game": "liftoff", "item": prompt.id, "answer": norm(&text), "typed": text,
              "question": prompt.en,
              "known": prompt.answers.iter().map(|a| json!([a.en, a.tier])).collect::<Vec<_>>(),
              "tiers": JUDGE_TIERS}),
    )
}

/// Every `liftoff.*` call: the contract's and `ask`.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    match name {
        "ask" => Some(ask(args)),
        _ => serve::<Liftoff>(name, args),
    }
}
