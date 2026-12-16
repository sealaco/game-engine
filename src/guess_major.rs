//! Guess the Major: find the day's mystery university major in so many tries. A step game: a guess
//! is a major of the day's list (an unknown or repeated one is refused without using a try); each
//! gets a row of clue boxes, green the same, orange close, grey not, an arrow when the mystery's
//! number is higher or lower. Hints: the typical day, a famous graduate, the first job, the first
//! letter. The same rules as La Promo's `apps/api/app/games/guess_major/game.py`
//! (tests/contract/guess_major.rs checks them against it). Points (the try's, a time bonus, the
//! hints, the boxes of the best guess when not found) are the caller's: `result` has the tries,
//! the clock at the find and each row's greens and oranges.
//!
//! `content` is the day as La Promo's `generate` builds it: `{mystery: {slug, name, faculty,
//! level, years, math, main_place, other_places, creativity, people, interests, subjects,
//! typical_day, jobs, famous_graduate}, majors: [{slug, name, faculty, years, math, main_place,
//! other_places, creativity, people}] (every major a player may guess, by name), rule, theme,
//! ready, fits, picked}`. Which major plays on which day stays with the caller.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, playing, refuse};
use crate::quiz;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Faculties close enough for an orange Faculty box (both ways).
const RELATED: [(&str, &str); 12] = [
    ("engineering", "computing"),
    ("engineering", "sciences"),
    ("engineering", "arts_design"),
    ("computing", "sciences"),
    ("sciences", "health"),
    ("sciences", "agriculture"),
    ("health", "agriculture"),
    ("agriculture", "hospitality"),
    ("business", "hospitality"),
    ("business", "social_law"),
    ("social_law", "education"),
    ("education", "arts_design"),
];
const CLUE_KEYS: [&str; 6] = ["faculty", "years", "math", "place", "creativity", "people"];
const NUMBERS: [&str; 4] = ["years", "math", "creativity", "people"];
const HINT_KEYS: [&str; 4] = ["day", "famous", "job", "letter"];

fn related(a: &str, b: &str) -> bool {
    RELATED
        .iter()
        .any(|&(x, y)| (x, y) == (a, b) || (y, x) == (a, b))
}

/// A clue box that is on: when it is orange (a related faculty, a shared place) or how close a
/// number is.
#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default)]
pub struct Clue {
    pub on: bool,
    /// The Faculty box: `related` or `never`; the place box: `shares` or `never`.
    pub orange: String,
    pub close_within: i64,
}

impl Default for Clue {
    fn default() -> Self {
        Clue {
            on: true,
            orange: "related".into(),
            close_within: 1,
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default)]
pub struct Row {
    pub key: String,
    pub on: bool,
}

impl Default for Row {
    fn default() -> Self {
        Row {
            key: String::new(),
            on: true,
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tries: usize,
    pub clue_faculty: Clue,
    pub clue_years: Clue,
    pub clue_math: Clue,
    pub clue_place: Clue,
    pub clue_creativity: Clue,
    pub clue_people: Clue,
    /// What the "Discover this major" card shows.
    pub disc_subjects: bool,
    pub disc_jobs: bool,
    /// The hints students get (read only to check a day, `issues`).
    pub hints: Vec<Row>,
}

impl Default for Settings {
    fn default() -> Self {
        let place = Clue {
            orange: "shares".into(),
            ..Clue::default()
        };
        Settings {
            tries: 8,
            clue_faculty: Clue::default(),
            clue_years: Clue::default(),
            clue_math: Clue::default(),
            clue_place: place,
            clue_creativity: Clue::default(),
            clue_people: Clue::default(),
            disc_subjects: true,
            disc_jobs: true,
            hints: ["day", "famous", "job"]
                .iter()
                .map(|k| Row {
                    key: k.to_string(),
                    on: true,
                })
                .chain([Row {
                    key: "letter".into(),
                    on: false,
                }])
                .collect(),
        }
    }
}

/// A clue box as the puzzle keeps it: its key, when it is orange and how close a number may be.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Box_ {
    pub key: String,
    pub orange: bool,
    pub close_within: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Guessable {
    pub slug: String,
    pub name: String,
    pub faculty: String,
    #[serde(default)]
    pub years: Option<i64>,
    #[serde(default)]
    pub math: Option<i64>,
    pub main_place: String,
    #[serde(default)]
    pub other_places: Vec<String>,
    #[serde(default)]
    pub creativity: Option<i64>,
    #[serde(default)]
    pub people: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    /// What the day keeps of its mystery (the bank's fields).
    pub mystery: Value,
    pub majors: Vec<Guessable>,
    pub rule: Option<Value>,
    pub theme: Option<String>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub fits: bool,
    #[serde(default)]
    pub picked: bool,
    pub tries: usize,
    pub clues: Vec<Box_>,
    pub disc_subjects: bool,
    pub disc_jobs: bool,
    pub hints_on: Vec<String>,
}

#[derive(Deserialize)]
struct Day {
    mystery: Value,
    majors: Vec<Guessable>,
    #[serde(default)]
    rule: Option<Value>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    ready: bool,
    #[serde(default)]
    fits: bool,
    #[serde(default)]
    picked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The majors guessed, by slug.
    pub guesses: Vec<String>,
    pub found: bool,
    pub found_ms: Option<i64>,
    pub finished: bool,
    #[serde(default)]
    pub hints: Vec<Value>,
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64()
}

fn blank(v: &Value) -> bool {
    v.as_str().is_none_or(|s| s.trim().is_empty())
}

/// The mystery as a guess's boxes read it.
fn guessable_of(m: &Value) -> Option<Guessable> {
    serde_json::from_value(m.clone()).ok()
}

/// One box of a guess's row: the guess's value, its mark (`same` green, `close` orange, `no`
/// grey) and, on a number, whether the mystery's is higher (`up`) or lower (`down`).
fn boxed(clue: &Box_, guess: &Guessable, mystery: &Guessable) -> Value {
    match clue.key.as_str() {
        "faculty" => {
            let close = clue.orange && related(&guess.faculty, &mystery.faculty);
            let mark = if guess.faculty == mystery.faculty {
                "same"
            } else if close {
                "close"
            } else {
                "no"
            };
            json!({"key": "faculty", "value": guess.faculty, "mark": mark, "arrow": null})
        }
        "place" => {
            let mut mine = vec![&guess.main_place];
            mine.extend(&guess.other_places);
            let mut theirs = vec![&mystery.main_place];
            theirs.extend(&mystery.other_places);
            let shares = clue.orange && mine.iter().any(|p| theirs.contains(p));
            let mark = if guess.main_place == mystery.main_place {
                "same"
            } else if shares {
                "close"
            } else {
                "no"
            };
            json!({"key": "place", "value": guess.main_place, "mark": mark, "arrow": null})
        }
        key => {
            let get = |g: &Guessable| match key {
                "years" => g.years,
                "math" => g.math,
                "creativity" => g.creativity,
                _ => g.people,
            };
            let (Some(n), Some(theirs)) = (get(guess), get(mystery)) else {
                return json!({"key": key, "value": get(guess), "mark": "no", "arrow": null});
            };
            let gap = theirs - n;
            let mark = if gap == 0 {
                "same"
            } else if gap.abs() <= clue.close_within {
                "close"
            } else {
                "no"
            };
            let arrow = match gap {
                0 => Value::Null,
                g if g > 0 => json!("up"),
                _ => json!("down"),
            };
            json!({"key": key, "value": n, "mark": mark, "arrow": arrow})
        }
    }
}

/// A text as it is matched: any case, spaces collapsed.
fn text_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl Puzzle {
    fn mystery(&self) -> Guessable {
        guessable_of(&self.mystery).expect("a mystery the puzzle holds")
    }

    fn boxes(&self, guess: &Guessable) -> Vec<Value> {
        let mystery = self.mystery();
        self.clues
            .iter()
            .map(|c| boxed(c, guess, &mystery))
            .collect()
    }

    fn row(&self, n: usize, guess: &Guessable) -> Value {
        json!({"major": {"slug": guess.slug, "name": guess.name}, "try": n,
               "boxes": self.boxes(guess)})
    }

    /// The major a guess names: its name (any case) or its slug.
    fn find(&self, text: &Value) -> Option<&Guessable> {
        let text = text
            .as_str()
            .filter(|t| !t.trim().is_empty() && t.chars().count() <= 200)?;
        let wanted = text_key(text);
        self.majors
            .iter()
            .find(|m| text_key(&m.name) == wanted)
            .or_else(|| self.majors.iter().find(|m| m.slug == text.trim()))
    }

    fn rows(&self, s: &State) -> Vec<Value> {
        s.guesses
            .iter()
            .enumerate()
            .filter_map(|(n, slug)| {
                let guess = self.majors.iter().find(|m| m.slug == *slug)?;
                Some(self.row(n + 1, guess))
            })
            .collect()
    }

    /// The text a hint gives (None: the day's major has none, the hint is hidden).
    fn hint_text(&self, key: &str) -> Option<String> {
        match key {
            "job" => self.mystery["jobs"]
                .as_array()
                .and_then(|j| j.first())
                .and_then(Value::as_str)
                .map(String::from),
            "day" | "famous" => {
                let field = if key == "day" {
                    "typical_day"
                } else {
                    "famous_graduate"
                };
                self.mystery[field]
                    .as_str()
                    .filter(|t| !t.trim().is_empty())
                    .map(String::from)
            }
            _ => None,
        }
    }

    fn hint_unavailable(&self, s: &State, key: &str) -> Option<Value> {
        if s.hints.iter().any(|h| h["key"] == key) {
            return Some(json!({"code": "used"}));
        }
        (key != "letter" && self.hint_text(key).is_none()).then(|| json!({"code": "hidden"}))
    }
}

pub struct GuessMajor;

impl Game for GuessMajor {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(3..=8).contains(&s.tries) {
            return Err("tries is 3 to 8".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let clue = |key: &str, c: &Clue, orange: &str| {
            c.on.then(|| Box_ {
                key: key.into(),
                orange: c.orange == orange,
                close_within: c.close_within,
            })
        };
        let clues: Vec<Box_> = [
            clue("faculty", &s.clue_faculty, "related"),
            clue("years", &s.clue_years, ""),
            clue("math", &s.clue_math, ""),
            clue("place", &s.clue_place, "shares"),
            clue("creativity", &s.clue_creativity, ""),
            clue("people", &s.clue_people, ""),
        ]
        .into_iter()
        .flatten()
        .collect();
        let p = Puzzle {
            mystery: day.mystery,
            majors: day.majors,
            rule: day.rule,
            theme: day.theme,
            ready: day.ready,
            fits: day.fits,
            picked: day.picked,
            tries: s.tries,
            clues,
            disc_subjects: s.disc_subjects,
            disc_jobs: s.disc_jobs,
            hints_on: s
                .hints
                .iter()
                .filter(|h| h.on)
                .map(|h| h.key.clone())
                .collect(),
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: a mystery with a slug, a name and its clues, and the majors to guess from".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        guessable_of(&p.mystery).is_some()
            && p.mystery["slug"].is_string()
            && !p.majors.is_empty()
            && p.tries > 0
            && p.clues.iter().all(|c| CLUE_KEYS.contains(&c.key.as_str()))
            && state.is_none_or(|s| s.guesses.len() <= p.tries)
    }

    fn start(_p: &Puzzle) -> State {
        State {
            guesses: vec![],
            found: false,
            found_ms: None,
            finished: false,
            hints: vec![],
        }
    }

    /// The majors to guess from (name and faculty: the search), the rows so far (oldest first),
    /// the tries left: never the mystery.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"majors": p.majors.iter().map(|m| json!({"slug": m.slug, "name": m.name,
                         "faculty": m.faculty})).collect::<Vec<_>>(),
               "max_tries": p.tries, "clues": p.clues.iter().map(|c| &c.key).collect::<Vec<_>>(),
               "rows": p.rows(s), "tries_left": p.tries as i64 - s.guesses.len() as i64,
               "found": s.found, "finished": s.finished})
    }

    /// `{guess: name or slug}`: a major of the list (`not_a_major`; one guessed already is
    /// `already_guessed`, no try used). The answer is the new `row`.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(guess(p, s, mv, elapsed_ms))
    }

    /// The tries, whether the mystery was found and when, and the greens and oranges of each row.
    fn result(p: &Puzzle, s: &State) -> Value {
        let rows: Vec<Value> = p
            .rows(s)
            .iter()
            .map(|r| {
                let marks: Vec<&str> = r["boxes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|b| b["mark"].as_str())
                    .collect();
                json!({"greens": marks.iter().filter(|m| **m == "same").count(),
                       "oranges": marks.iter().filter(|m| **m == "close").count()})
            })
            .collect();
        json!({"found": s.found, "tries": s.guesses.len(), "max_tries": p.tries,
               "found_ms": s.found_ms, "rows": rows, "hints": s.hints.len()})
    }

    /// The "Discover this major" card, as far as the settings show it.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let m = &p.mystery;
        let subjects: Vec<&Value> = m["subjects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| !blank(v))
            .collect();
        let card = json!({"slug": m["slug"], "name": m["name"], "faculty": m["faculty"],
                          "years": m["years"],
                          "interests": m["interests"].as_array().cloned().unwrap_or_default(),
                          "typical_day": m["typical_day"], "famous_graduate": m["famous_graduate"],
                          "subjects": p.disc_subjects.then_some(subjects),
                          "jobs": p.disc_jobs.then(|| m["jobs"].as_array().cloned().unwrap_or_default()),
                          "universities": null});
        json!({"major": card, "found": s.found})
    }

    /// `day`, `famous`, `job` and `letter`, each once; the first three are hidden when the day's
    /// major has no text for them. From which try they unlock is the caller's (`try`).
    fn hint_kinds(p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let keys = HINT_KEYS
            .into_iter()
            .filter_map(|key| {
                let why = p.hint_unavailable(s, key);
                why.as_ref()
                    .is_none_or(|w| w["code"] != "hidden")
                    .then_some(HintKind {
                        key,
                        unavailable: why,
                    })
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

    /// `day`: `{day: the typical day}`; `famous`: `{famous: a graduate}`; `job`: `{job: the first
    /// job}`; `letter`: `{letter: "M"}`.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        _args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !HINT_KEYS.contains(&key) {
                return Err(refuse("no_hint", "Guess the Major has no such hint."));
            }
            if p.hint_unavailable(s, key).is_some() {
                return Err(refuse("no_hint", "This hint isn't available now."));
            }
            let hint = if key == "letter" {
                let name = p.mystery["name"].as_str().unwrap_or("");
                json!({"letter": name.chars().next().map(|c| c.to_uppercase().to_string())
                    .unwrap_or_default()})
            } else {
                let text = p
                    .hint_text(key)
                    .ok_or_else(|| refuse("no_hint", "This major has no such hint."))?;
                json!({ key: text })
            };
            let mut new = s.clone();
            new.hints.push(json!({"key": key, "hint": hint}));
            Ok((new, hint))
        })())
    }

    /// The day against the majors bank as it is now (`content: {majors: [major as the bank has
    /// it]}`): the mystery gone or changed, or the list of majors changed (bad: build the day
    /// again); the mystery not ready, off the weekday's rule, with no famous graduate or job for a
    /// hint that is on, or with a twin that would show every box green (warn). The mystery played
    /// within the no-repeat window is the days around: not read.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let Some(bank) = args
            .get("content")
            .and_then(|c| c.get("majors"))
            .and_then(Value::as_array)
        else {
            return Some(vec![]);
        };
        let name = p.mystery["name"].as_str().unwrap_or("").to_string();
        let slug = &p.mystery["slug"];
        let Some(now) = bank.iter().find(|m| m["slug"] == *slug) else {
            return Some(vec![quiz::bad(
                "major_gone",
                format!("{name} is no longer in the majors bank: build the day again."),
            )]);
        };
        let mystery = p.mystery.as_object()?;
        if mystery
            .iter()
            .any(|(k, v)| now.get(k).unwrap_or(&Value::Null) != v)
        {
            return Some(vec![quiz::bad(
                "major_changed",
                format!(
                    "{name} changed in the majors bank: build the day again to play it as it is now."
                ),
            )]);
        }
        let mut listed: Vec<&Value> = bank.iter().collect();
        listed.sort_by_key(|m| {
            (
                text_key(m["name"].as_str().unwrap_or("")),
                m["slug"].as_str().unwrap_or("").to_string(),
            )
        });
        let now_list: Vec<Option<Guessable>> = listed.iter().map(|m| guessable_of(m)).collect();
        let day_list: Vec<Option<Guessable>> = p.majors.iter().cloned().map(Some).collect();
        let same = |a: &Option<Guessable>, b: &Option<Guessable>| match (a, b) {
            (Some(a), Some(b)) => json!(a) == json!(b),
            _ => false,
        };
        if now_list.len() != day_list.len()
            || !now_list.iter().zip(&day_list).all(|(a, b)| same(a, b))
        {
            return Some(vec![quiz::bad(
                "bank_changed",
                "The majors bank changed since this day was built: build it again so students can guess every major as it is now.",
            )]);
        }
        let mut out = vec![];
        let lacks = missing(&p.mystery);
        if !lacks.is_empty() {
            let text: Vec<&str> = lacks
                .iter()
                .map(|m| match *m {
                    "clues" => "a clue field",
                    "subjects" => "3 subjects",
                    _ => "the typical day",
                })
                .collect();
            out.push(quiz::warn(
                "not_ready",
                format!(
                    "{name} misses data ({}): swap it or fix it in Majors.",
                    text.join(", ")
                ),
            ));
        }
        let rule = p
            .rule
            .clone()
            .unwrap_or(json!({"level": "mixed", "faculty": "any"}));
        let level = rule["level"].as_str().unwrap_or("mixed");
        let faculty = rule["faculty"].as_str().unwrap_or("any");
        let fits = (level == "mixed" || p.mystery["level"] == json!(level))
            && (faculty == "any" || p.mystery["faculty"] == json!(faculty));
        if !fits {
            let levels = |l: &str| match l {
                "popular" => "Popular",
                "less_known" => "Less known",
                _ => "Mixed",
            };
            let extra = if faculty == "any" {
                String::new()
            } else {
                format!(", {}", faculty_name(faculty))
            };
            out.push(quiz::warn(
                "not_the_rule",
                format!(
                    "{name} doesn't fit the day's rule ({}{extra}).",
                    levels(level)
                ),
            ));
        }
        let on = |k: &str| p.hints_on.iter().any(|h| h == k);
        if on("famous") && blank(&p.mystery["famous_graduate"]) {
            out.push(quiz::warn(
                "no_famous",
                format!("{name} has no famous graduate: that hint is hidden that day."),
            ));
        }
        if on("job") && p.mystery["jobs"].as_array().is_none_or(Vec::is_empty) {
            out.push(quiz::warn(
                "no_job",
                format!("{name} has no job: that hint is hidden that day."),
            ));
        }
        if let Some(mine) = guessable_of(&p.mystery) {
            let twins: Vec<String> = listed
                .iter()
                .filter(|m| m["slug"] != *slug && missing(m).iter().all(|x| *x != "clues"))
                .filter_map(|m| guessable_of(m))
                .filter(|o| p.clues.iter().all(|c| boxed(c, o, &mine)["mark"] == "same"))
                .map(|o| o.name)
                .collect();
            if !twins.is_empty() {
                out.push(quiz::warn(
                    "twin",
                    format!(
                        "{}: the same clues as {name}, so a guess of it shows every box green.",
                        twins.join(", ")
                    ),
                ));
            }
        }
        Some(out)
    }
}

fn faculty_name(key: &str) -> &str {
    match key {
        "engineering" => "Engineering",
        "health" => "Health",
        "business" => "Business",
        "arts_design" => "Arts & Design",
        "sciences" => "Sciences",
        "computing" => "Computing",
        "social_law" => "Social sciences & Law",
        "education" => "Education",
        "hospitality" => "Hospitality & Tourism",
        "agriculture" => "Agriculture & Food",
        other => other,
    }
}

/// What a major misses to be the mystery (empty: it is ready): a clue field, its 3 subjects, its
/// typical day.
fn missing(major: &Value) -> Vec<&'static str> {
    let mut out = vec![];
    if NUMBERS.iter().any(|k| number(&major[k]).is_none())
        || blank(&major["faculty"])
        || blank(&major["main_place"])
    {
        out.push("clues");
    }
    let subjects = major["subjects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| !blank(v))
        .count();
    if subjects < 3 {
        out.push("subjects");
    }
    if blank(&major["typical_day"]) {
        out.push("typical_day");
    }
    out
}

fn guess(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let Some(guess) = mv.get("guess").and_then(|g| p.find(g)) else {
        return Err(refuse("not_a_major", "Not in the list of majors."));
    };
    if s.guesses.contains(&guess.slug) {
        return Err(refuse("already_guessed", "Already guessed."));
    }
    let mut new = s.clone();
    new.guesses.push(guess.slug.clone());
    new.found = guess.slug == p.mystery["slug"].as_str().unwrap_or("");
    if new.found {
        new.found_ms = Some(elapsed_ms);
    }
    new.finished = new.found || new.guesses.len() >= p.tries;
    let said = json!({"row": p.row(new.guesses.len(), guess),
                      "tries_left": p.tries as i64 - new.guesses.len() as i64,
                      "found": new.found, "finished": new.finished});
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
