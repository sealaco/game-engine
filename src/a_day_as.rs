//! A Day As…: live one work day of a real job, one situation at a time, and pick the best move. A
//! step game: an intro (`begin`), then each situation has its clock and its reveal ("In real
//! life…") shows off the clock until `next`; the hints (a colleague rules out a "Not quite"
//! option, a pro's tip) are for the situation on screen. The same rules as La Promo's
//! `apps/api/app/games/a_day_as/game.py` (tests/contract/a_day_as.rs checks them against it).
//! Points (the tiers', the speed bonus, the perfect day's) are the caller's: `result` has the tiers
//! and the time of each answer.
//!
//! `content` is the day as La Promo's `generate` builds it: `{story, situations, tomorrow, rule,
//! source, linked, ready, fits, picked}`. Which story plays on which day stays with the caller.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, playing, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Lebanon's universities, by the code the CRM ticks.
const UNIVERSITIES: [(&str, &str); 10] = [
    ("AUB", "American University of Beirut"),
    ("AUST", "American University of Science and Technology"),
    ("BAU", "Beirut Arab University"),
    ("LAU", "Lebanese American University"),
    ("LIU", "Lebanese International University"),
    ("LU", "Lebanese University"),
    ("NDU", "Notre Dame University–Louaize"),
    ("UOB", "University of Balamand"),
    ("USEK", "Holy Spirit University of Kaslik"),
    ("USJ", "Université Saint-Joseph"),
];
const FIELDS: [(&str, &str); 10] = [
    ("health", "Health"),
    ("engineering", "Engineering"),
    ("business", "Business"),
    ("law", "Law"),
    ("arts_design", "Arts & Design"),
    ("computing", "Computing"),
    ("education", "Education"),
    ("hospitality", "Hospitality"),
    ("science", "Science"),
    ("media", "Media"),
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub seconds: i64,
    pub show_real_life: bool,
    pub intro_screen: bool,
    pub end_numbers: bool,
    pub end_majors: bool,
    pub end_teaser: bool,
    /// Situations and options a day shows (the day's `situations` are made with these: they
    /// are read only to check a day against its story, `issues`).
    pub situations: usize,
    pub options: usize,
    pub ready_explanations: bool,
    pub link_major: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            seconds: 20,
            show_real_life: true,
            intro_screen: true,
            end_numbers: true,
            end_majors: true,
            end_teaser: true,
            situations: 5,
            options: 3,
            ready_explanations: true,
            link_major: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Major {
    pub slug: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Story {
    pub slug: String,
    pub job: String,
    pub emoji: String,
    pub field: String,
    pub level: String,
    pub difficulty: String,
    pub interests: Vec<String>,
    pub majors: Vec<Major>,
    pub teaser: Option<String>,
    pub intro: String,
    pub years: Option<String>,
    #[serde(rename = "where")]
    pub place: Option<String>,
    pub skill: Option<String>,
    pub universities: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Opt {
    pub text: String,
    /// `best`, `ok` or `not_quite`.
    pub tier: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Situation {
    pub time: String,
    pub text: String,
    pub tip: Option<String>,
    pub options: Vec<Opt>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub story: Story,
    pub situations: Vec<Situation>,
    #[serde(default)]
    pub tomorrow: Option<Value>,
    #[serde(default)]
    pub rule: Option<Value>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub linked: Option<Value>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub picked: bool,
    pub seconds: i64,
    pub show_real_life: bool,
    pub intro_screen: bool,
    pub end_numbers: bool,
    pub end_majors: bool,
    pub end_teaser: bool,
    pub situations_wanted: usize,
    pub options_wanted: usize,
    pub ready_explanations: bool,
    pub link_major: bool,
}

#[derive(Deserialize)]
struct Day {
    story: Story,
    situations: Vec<Situation>,
    #[serde(default)]
    tomorrow: Option<Value>,
    #[serde(default)]
    rule: Option<Value>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    linked: Option<Value>,
    #[serde(default)]
    ready: bool,
    #[serde(default)]
    picked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `best`, `ok`, `not_quite` or `timeout`.
    pub result: String,
    pub choice: Option<usize>,
    pub ms: i64,
}

type State = Run<Entry>;

fn best_index(options: &[Opt]) -> usize {
    options.iter().position(|o| o.tier == "best").unwrap_or(0)
}

fn item_view(p: &Puzzle, s: &State) -> Value {
    let sit = &p.situations[s.at];
    let removed = s
        .hinted(s.at, "colleague", "situation")
        .map_or(json!([]), |h| json!([h["removed"]]));
    let tip = s
        .hinted(s.at, "tip", "situation")
        .map_or(Value::Null, |h| h["tip"].clone());
    json!({"index": s.at, "time": sit.time, "text": sit.text,
           "options": sit.options.iter().map(|o| &o.text).collect::<Vec<_>>(),
           "removed": removed, "tip": tip, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let options = &p.situations[e.index].options;
    let best = best_index(options);
    let picked = e.choice.map(|c| &options[c]);
    json!({"index": e.index, "result": e.result, "choice": e.choice, "best_choice": best,
           "ms": e.ms,
           "why": picked.filter(|_| p.show_real_life).map(|o| &o.why),
           "best_why": (p.show_real_life && e.result != "best").then(|| &options[best].why)})
}

fn perfect(p: &Puzzle, s: &State) -> bool {
    s.answers.len() == p.situations.len() && s.answers.iter().all(|e| e.result == "best")
}

fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing || s.intro {
        return Some(json!({"code": "between"}));
    }
    (elapsed_ms - s.shown_ms > p.seconds * 1000 + ITEM_GRACE_MS).then(|| json!({"code": "time_up"}))
}

/// The option a colleague would rule out on the situation on screen: the first "Not quite" one.
fn removable(p: &Puzzle, s: &State) -> Option<usize> {
    p.situations[s.at]
        .options
        .iter()
        .position(|o| o.tier == "not_quite")
}

/// Why a hint can't be given on the situation on screen whatever the clock says (None: it can).
fn hint_unavailable(p: &Puzzle, s: &State, key: &str) -> Option<Value> {
    if s.at >= p.situations.len() {
        return Some(json!({"code": "between"}));
    }
    if s.hinted(s.at, key, "situation").is_some() {
        return Some(json!({"code": "used"}));
    }
    if key == "tip" && p.situations[s.at].tip.as_deref().is_none_or(str::is_empty) {
        return Some(json!({"code": "hidden"}));
    }
    if key == "colleague" && removable(p, s).is_none() {
        return Some(json!({"code": "none_left"}));
    }
    None
}

pub struct ADayAs;

impl Game for ADayAs {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=300).contains(&s.seconds) {
            return Err("seconds is 1 to 300".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            story: day.story,
            situations: day.situations,
            tomorrow: day.tomorrow,
            rule: day.rule,
            source: day.source,
            linked: day.linked,
            ready: day.ready,
            picked: day.picked,
            seconds: s.seconds,
            show_real_life: s.show_real_life,
            intro_screen: s.intro_screen,
            end_numbers: s.end_numbers,
            end_majors: s.end_majors,
            end_teaser: s.end_teaser,
            situations_wanted: s.situations,
            options_wanted: s.options,
            ready_explanations: s.ready_explanations,
            link_major: s.link_major,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.situations`: each needs two or more options".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.situations.is_empty()
            && p.seconds > 0
            && p.situations.iter().all(|x| x.options.len() >= 2)
            && state.is_none_or(|s| {
                s.fits(p.situations.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.situations.len()
                            && e.choice
                                .is_none_or(|c| c < p.situations[e.index].options.len())
                    })
            })
    }

    /// The first situation, served after the intro (when the settings show one).
    fn start(p: &Puzzle) -> State {
        let mut s = Run::new();
        s.intro = p.intro_screen;
        s
    }

    /// The job, its situations' times, the situation on screen (its options as written, never
    /// their tiers) and the answers so far, each with the Best option and, with "In real life…"
    /// on, why.
    fn view(p: &Puzzle, s: &State) -> Value {
        let n = p.situations.len();
        let finished = s.finished || s.at >= n;
        let intro = s.intro && !finished;
        json!({"job": {"name": p.story.job, "emoji": p.story.emoji, "interests": p.story.interests,
                       "intro": p.intro_screen.then_some(&p.story.intro)},
               "count": n, "times": p.situations.iter().map(|x| &x.time).collect::<Vec<_>>(),
               "seconds": p.seconds, "position": s.at.min(n), "intro": intro,
               "situation": if finished || intro { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "finished": finished})
    }

    /// `{choice: i}` answers (`{choice: null}` once the situation's time is up: `time_left`
    /// before it); `{type: "begin"}` ends the intro and `{type: "next"}` a reveal, both off the
    /// clock (`pause_ms`). An answer after the situation's time and 1.5 s is a time out (and the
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
        let count = |r: &str| s.answers.iter().filter(|e| e.result == r).count();
        json!({"best": count("best"), "ok": count("ok"), "not_quite": count("not_quite"),
               "timeouts": count("timeout"), "perfect": perfect(p, s),
               "answered": s.answers.len(), "situations": p.situations.len(), "log": s.answers})
    }

    /// The end screen: the situations with the result, the job's facts, its majors and tomorrow's
    /// teaser as the settings show them.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let situations: Vec<Value> = p
            .situations
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"time": x.time, "text": x.text, "result": e.map(|e| &e.result)})
            })
            .collect();
        let st = &p.story;
        let numbers = p.end_numbers.then(|| {
            let mut codes = st.universities.clone();
            codes.sort();
            let universities: Vec<Value> = codes
                .iter()
                .map(|c| {
                    let name = UNIVERSITIES
                        .iter()
                        .find(|u| u.0 == c)
                        .map_or(c.as_str(), |u| u.1);
                    json!({"code": c, "name": name})
                })
                .collect();
            json!({"years": st.years, "where": st.place, "skill": st.skill,
                   "universities": universities})
        });
        let tomorrow = p
            .tomorrow
            .as_ref()
            .and_then(|t| t["teaser"].as_str())
            .filter(|t| p.end_teaser && !t.is_empty());
        json!({"job": {"name": st.job, "emoji": st.emoji}, "situations": situations,
               "best": s.answers.iter().filter(|e| e.result == "best").count(),
               "perfect": perfect(p, s), "numbers": numbers,
               "majors": p.end_majors.then_some(&st.majors), "tomorrow": tomorrow})
    }

    /// `colleague` (rules out a "Not quite" option) and `tip` (the pro's tip), once a situation
    /// each, for the situation on screen.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        let keys = ["colleague", "tip"]
            .into_iter()
            .filter_map(|key| {
                let why = hint_unavailable(p, s, key);
                (why.as_ref().is_none_or(|w| w["code"] != "hidden")).then_some(HintKind {
                    key,
                    unavailable: why,
                })
            })
            .collect();
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys,
        })
    }

    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if key != "colleague" && key != "tip" {
                return Err(refuse("no_hint", "A Day As… has no such hint."));
            }
            let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            if hint_lock(p, s, elapsed_ms).is_some() {
                return Err(refuse(
                    "hint_locked",
                    "Hints are for the situation on screen.",
                ));
            }
            if let Some(why) = hint_unavailable(p, s, key) {
                return Err(refuse(
                    if why["code"] == "used" {
                        "used"
                    } else {
                        "no_hint"
                    },
                    "This hint isn't available now.",
                ));
            }
            let hint = if key == "colleague" {
                let removed = removable(p, s)
                    .ok_or_else(|| refuse("no_hint", "No option left to rule out."))?;
                json!({"situation": s.at, "removed": removed})
            } else {
                let tip = p.situations[s.at].tip.clone().filter(|t| !t.is_empty());
                let tip = tip.ok_or_else(|| refuse("no_hint", "This situation has no tip."))?;
                json!({"situation": s.at, "tip": tip})
            };
            Ok((s.with_hint(key, &hint), hint))
        })())
    }

    /// The day against the stories bank as it is now (`content: {stories: [story as the bank
    /// has it, its `majors` slugs and its `situations` inside], majors: {slug: name}, mystery:
    /// {slug} or null}`): the story gone or changed (bad: build the day again), not ready, off
    /// the weekday's rule, off the mystery's link (warn). Without `content`, nothing is compared.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let Some(bank) = args.get("content").filter(|c| c.get("stories").is_some()) else {
            return Some(vec![]);
        };
        let job = &p.story.job;
        let Some(now) = bank["stories"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["slug"] == json!(p.story.slug)))
        else {
            return Some(vec![quiz::bad(
                "story_gone",
                format!("{job} is no longer in the stories bank: build the day again."),
            )]);
        };
        let names = &bank["majors"];
        let kept = json!({
            "slug": now["slug"], "job": now["job"], "emoji": now["emoji"], "field": now["field"],
            "level": now["level"], "difficulty": now["difficulty"],
            "interests": now["interests"].as_array().cloned().unwrap_or_default(),
            "majors": now["majors"].as_array().into_iter().flatten()
                .filter_map(|m| names.get(m.as_str()?).map(|n| json!({"slug": m, "name": n})))
                .collect::<Vec<_>>(),
            "teaser": now.get("teaser").cloned().unwrap_or(Value::Null),
            "intro": now["intro"],
            "years": now.get("years").cloned().unwrap_or(Value::Null),
            "where": now.get("where").cloned().unwrap_or(Value::Null),
            "skill": now.get("skill").cloned().unwrap_or(Value::Null),
            "universities": now.get("universities").and_then(Value::as_array).cloned().unwrap_or_default(),
        });
        let situations: Vec<Value> = now["situations"]
            .as_array()
            .into_iter()
            .flatten()
            .take(p.situations_wanted)
            .map(|x| {
                let options = shown_options(
                    x["options"].as_array().map_or(&[][..], Vec::as_slice),
                    p.options_wanted,
                );
                json!({"time": x["time"], "text": x["text"],
                       "tip": x.get("tip").cloned().unwrap_or(Value::Null),
                       "options": options.iter().map(|o| json!({"text": o["text"], "tier": o["tier"], "why": o["why"]})).collect::<Vec<_>>()})
            })
            .collect();
        if json!(p.story) != kept || json!(p.situations) != json!(situations) {
            return Some(vec![quiz::bad(
                "story_changed",
                format!(
                    "{job} changed in the stories bank: build the day again to play it as it is now."
                ),
            )]);
        }
        let mut out = vec![];
        let lacks = missing(now, p, names);
        if !lacks.is_empty() {
            let text: Vec<&str> = lacks
                .iter()
                .map(|m| match *m {
                    "intro" => "no intro",
                    "interests" => "no interest type",
                    "majors" => "no major of Guess the Major",
                    "situations" => "its situations are incomplete",
                    _ => "an option has no explanation",
                })
                .collect();
            let message = format!(
                "{job} is not ready ({}): fix it or swap it.",
                text.join(", ")
            );
            out.push(if p.picked {
                quiz::warn("not_ready", message)
            } else {
                quiz::bad("not_ready", message)
            });
        }
        let rule = p
            .rule
            .clone()
            .unwrap_or(json!({"level": "well_known", "difficulty": "easy"}));
        let field = rule["field"].as_str().unwrap_or("any");
        let fits = (field == "any" || json!(field) == now["field"])
            && rule["level"] == now["level"]
            && rule["difficulty"] == now["difficulty"];
        if p.source.as_deref() == Some("weekday") && !fits {
            let name = |v: &Value, list: &[(&str, &str)]| {
                let key = v.as_str().unwrap_or("");
                list.iter()
                    .find(|x| x.0 == key)
                    .map_or(key.to_string(), |x| x.1.to_string())
            };
            let levels = [("well_known", "Well known"), ("less_known", "Less known")];
            let hardness = [("easy", "Easy"), ("medium", "Medium"), ("hard", "Hard")];
            let mut rule_text = format!(
                "{}, {}",
                name(&rule["level"], &levels),
                name(&rule["difficulty"], &hardness)
            );
            if field != "any" {
                rule_text += &format!(", {}", name(&json!(field), &FIELDS));
            }
            out.push(quiz::warn(
                "not_the_rule",
                format!("{job} doesn't fit the day's rule ({rule_text})."),
            ));
        }
        let mystery = bank["mystery"]["slug"].as_str();
        let linked = p.linked.as_ref().and_then(|l| l["slug"].as_str());
        if p.link_major && linked != mystery {
            out.push(quiz::warn(
                "link_changed",
                "Guess the Major's mystery for the day before is not the one this day follows: build it again to follow it.",
            ));
        }
        Some(out)
    }
}

/// The options a situation shows, in their stored order: all of them, or with `count` 2 the Best
/// option and the first other one (La Promo's `shown_options`).
fn shown_options(options: &[Value], count: usize) -> Vec<Value> {
    if count >= options.len() {
        return options.to_vec();
    }
    let best = options
        .iter()
        .position(|o| o["tier"] == "best")
        .unwrap_or(0);
    let other = (0..options.len()).find(|&i| i != best).unwrap_or(best);
    let mut keep = vec![best, other];
    keep.sort_unstable();
    keep.dedup();
    keep.into_iter()
        .take(count.max(1))
        .map(|i| options[i].clone())
        .collect()
}

fn blank(v: &Value) -> bool {
    v.as_str().is_none_or(|s| s.trim().is_empty())
}

/// What a bank story misses to be a day (La Promo's `bank.missing`): empty, it is ready.
fn missing(story: &Value, p: &Puzzle, names: &Value) -> Vec<&'static str> {
    let mut out = vec![];
    if blank(&story["intro"]) {
        out.push("intro");
    }
    if story["interests"].as_array().is_none_or(Vec::is_empty) {
        out.push("interests");
    }
    let known = story["majors"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|m| m.as_str().is_some_and(|m| names.get(m).is_some()));
    if !known {
        out.push("majors");
    }
    let played: Vec<&Value> = story["situations"]
        .as_array()
        .into_iter()
        .flatten()
        .take(p.situations_wanted)
        .collect();
    let (mut text, mut time, mut options, mut best, mut why) = (false, false, false, false, false);
    for x in &played {
        text |= blank(&x["text"]);
        time |= !x["time"].as_str().is_some_and(time_ok);
        let list = x["options"].as_array().map_or(&[][..], Vec::as_slice);
        options |= list.len() != 3 || list.iter().any(|o| blank(&o["text"]));
        best |= list.iter().filter(|o| o["tier"] == "best").count() != 1;
        why |= list.iter().any(|o| blank(&o["why"]));
    }
    let times: Vec<&str> = played
        .iter()
        .map(|x| x["time"].as_str().unwrap_or(""))
        .collect();
    if played.len() < p.situations_wanted
        || text
        || time
        || options
        || best
        || !times.windows(2).all(|w| w[0] < w[1])
    {
        out.push("situations");
    }
    if p.ready_explanations && why {
        out.push("explanations");
    }
    out
}

/// `HH:MM`.
fn time_ok(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[3].is_ascii_digit()
        && b[4].is_ascii_digit()
        && (b[0] < b'2' || (b[0] == b'2' && b[1] < b'4'))
        && b[3] < b'6'
}

fn begin(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if !s.intro {
        return Err(refuse("invalid_move", "Your day has begun."));
    }
    let pause = elapsed_ms.clamp(0, REVEAL_MAX_MS);
    let mut new = s.clone();
    new.intro = false;
    new.shown_ms = elapsed_ms - pause;
    Ok(quiz::moved(
        new.clone(),
        json!({"situation": item_view(p, &new)}),
        pause,
    ))
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("begin") {
        return begin(p, s, elapsed_ms);
    }
    if let Some(next) = s.start_move(
        mv,
        elapsed_ms,
        "situation",
        "Answer the situation first.",
        |r| item_view(p, r),
    )? {
        return Ok(next);
    }
    if s.intro {
        return Err(refuse("invalid_move", "Start your day first."));
    }
    let Some(raw) = mv.get("choice") else {
        return Err(refuse("invalid_move", "Pick one of the options."));
    };
    let options = &p.situations[s.at].options;
    let picked = if raw.is_null() {
        None
    } else {
        let c = quiz::is_int(Some(raw), 0, options.len() as i64 - 1)
            .ok_or_else(|| refuse("invalid_move", "Pick one of the options."))?
            as usize;
        let removed = s
            .hinted(s.at, "colleague", "situation")
            .map(|h| &h["removed"]);
        if removed == Some(&json!(c)) {
            return Err(refuse(
                "invalid_move",
                "Your colleague ruled that option out.",
            ));
        }
        Some(c)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let limit_ms = p.seconds * 1000;
    if picked.is_none() {
        quiz::ensure_time_up(t, limit_ms)?;
    }
    let late = t > limit_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - limit_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let (result, choice) = match picked {
        Some(c) if !late => (options[c].tier.clone(), Some(c)),
        _ => ("timeout".to_string(), None),
    };
    let entry = Entry {
        index: s.at,
        result,
        choice,
        ms: t,
    };
    let new = s.answered(entry.clone(), p.situations.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(entry.result == "best");
    said["perfect"] = json!(new.finished && perfect(p, &new));
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
