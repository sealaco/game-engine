//! Mystery Word (La Promo's `word_of_the_day`): guess the day's hidden word in so many tries. A
//! step game: a guess is a word of the dictionary (or a word of the bank) of the day's length,
//! marked in two passes (`marks::mark`: right places first, then a wrong-place letter only as often
//! as it is left in the word); a refused guess uses no try. Hints come in order, from a try on (the
//! caller's `hints_from_try`): the topic, the emoji clue, the riddle (hidden when the word has
//! none), a letter in place (never the last missing) and six letters not in the word. The same
//! rules as La Promo's `apps/api/app/games/word_of_the_day/game.py`
//! (tests/contract/word_of_the_day.rs checks them against it). Points (the try's, a time bonus, the
//! hints, the places and letters found when not) are the caller's: `result` has the tries, the
//! clock at the find, the places ever green and the letters ever orange.
//!
//! `content` is the day as La Promo's `generate` builds it: `{word, length, max_tries, topic,
//! emoji, riddle, ready, picked}`, with the dictionary the guesses are checked in: `valid` (the
//! words of that length, lower case a-z) and `extra`, the bank's words, which also count. The
//! puzzle keeps both lists (about 8,500 words of 5 letters).

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, playing, py_strip, refuse};
use crate::marks::{Mark, mark};
use crate::quiz;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CLEARED_LETTERS: usize = 6; // letters "clear the keyboard" greys out
const NO_REPEAT_DAYS: i64 = 365;
const HINT_TEXTS: [&str; 3] = ["topic", "emoji", "riddle"];
const HINTS: [&str; 5] = ["topic", "emoji", "riddle", "place_letter", "clear_keyboard"];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A letter found in its place is filled in on the next row.
    pub keep_green: bool,
    /// The letters found but not yet placed show above the next row.
    pub show_yellow: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            keep_green: true,
            show_yellow: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub word: String,
    pub length: usize,
    pub max_tries: usize,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default)]
    pub riddle: Option<String>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub picked: bool,
    /// The dictionary: the words of `length` a guess may be, sorted.
    pub valid: Vec<String>,
    /// The bank's words, which count as guesses too.
    #[serde(default)]
    pub extra: Vec<String>,
    #[serde(default)]
    pub keep_green: bool,
    #[serde(default)]
    pub show_yellow: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    pub guesses: Vec<String>,
    pub marks: Vec<Vec<Mark>>,
    pub solved: bool,
    pub finished: bool,
    pub found_ms: Option<i64>,
    #[serde(default)]
    pub hints: Vec<Value>,
}

fn letters_only(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())
}

/// Every place any guess got right: place → letter.
fn greens(s: &State) -> Vec<(usize, char)> {
    let mut out: Vec<(usize, char)> = vec![];
    for (guess, marks) in s.guesses.iter().zip(&s.marks) {
        for (i, (c, m)) in guess.chars().zip(marks).enumerate() {
            if *m == Mark::Right && !out.iter().any(|g| g.0 == i) {
                out.push((i, c));
            }
        }
    }
    out
}

/// The letters ever orange and never green, alphabetical.
fn yellow_letters(s: &State) -> Vec<char> {
    let (mut orange, mut green) = (vec![], vec![]);
    for (guess, marks) in s.guesses.iter().zip(&s.marks) {
        for (c, m) in guess.chars().zip(marks) {
            match m {
                Mark::Right => green.push(c),
                Mark::WrongSpot => orange.push(c),
                Mark::Absent => {}
            }
        }
    }
    let mut out: Vec<char> = orange.into_iter().filter(|c| !green.contains(c)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The letters known to be in the word and not yet found in their places, alphabetical (a letter
/// twice when a guess showed it twice): "Not placed yet".
fn not_placed(s: &State) -> Vec<char> {
    let mut known = [0usize; 26];
    for (guess, marks) in s.guesses.iter().zip(&s.marks) {
        let mut row = [0usize; 26];
        for (c, m) in guess.chars().zip(marks) {
            if *m != Mark::Absent {
                row[(c as u8 - b'a') as usize] += 1;
            }
        }
        for i in 0..26 {
            known[i] = known[i].max(row[i]);
        }
    }
    for (_, c) in greens(s) {
        let i = (c as u8 - b'a') as usize;
        known[i] = known[i].saturating_sub(1);
    }
    let mut out = vec![];
    for (i, n) in known.iter().enumerate() {
        out.extend(std::iter::repeat_n((b'a' + i as u8) as char, *n));
    }
    out
}

impl Puzzle {
    fn text(&self, key: &str) -> Option<&String> {
        match key {
            "topic" => self.topic.as_ref(),
            "emoji" => self.emoji.as_ref(),
            _ => self.riddle.as_ref(),
        }
        .filter(|t| !t.is_empty())
    }

    /// The place "place a letter" fills: the first one no guess has green, never the last one
    /// missing.
    fn place(&self, s: &State) -> Option<usize> {
        let found = greens(s);
        let missing: Vec<usize> = (0..self.length)
            .filter(|i| !found.iter().any(|g| g.0 == *i))
            .collect();
        (missing.len() > 1).then(|| missing[0])
    }

    /// Up to six letters that aren't in the word and no guess has tried, the ones most words have
    /// first.
    fn clearable(&self, s: &State) -> Vec<char> {
        if self.valid.is_empty() {
            return vec![];
        }
        let mut used = [0usize; 26];
        for word in &self.valid {
            let mut seen = [false; 26];
            for b in word.bytes().filter(u8::is_ascii_lowercase) {
                seen[(b - b'a') as usize] = true;
            }
            for i in 0..26 {
                used[i] += usize::from(seen[i]);
            }
        }
        let mut order: Vec<usize> = (0..26).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(used[i]), i));
        order
            .into_iter()
            .map(|i| (b'a' + i as u8) as char)
            .filter(|c| !self.word.contains(*c) && !s.guesses.iter().any(|g| g.contains(*c)))
            .take(CLEARED_LETTERS)
            .collect()
    }

    fn hint_unavailable(&self, s: &State, key: &str) -> Option<Value> {
        if s.hints.iter().any(|h| h["key"] == key) {
            return Some(json!({"code": "used"}));
        }
        let hidden = (HINT_TEXTS.contains(&key) && self.text(key).is_none())
            || (key == "place_letter" && self.place(s).is_none())
            || (key == "clear_keyboard" && self.clearable(s).is_empty());
        hidden.then(|| json!({"code": "hidden"}))
    }

    fn is_valid(&self, guess: &str) -> bool {
        guess == self.word
            || self.valid.binary_search(&guess.to_string()).is_ok()
            || self.extra.iter().any(|w| w == guess)
    }
}

fn is_ready(topic: &Option<String>, emoji: &Option<String>, riddle: &Option<String>) -> bool {
    [topic, emoji, riddle]
        .iter()
        .all(|t| t.as_deref().is_some_and(|t| !t.trim().is_empty()))
}

pub struct MysteryWord;

impl Game for MysteryWord {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let mut p: Puzzle =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        p.valid.sort();
        p.valid.dedup();
        p.keep_green = s.keep_green;
        p.show_yellow = s.show_yellow;
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: a word of `length` letters a-z, 3 to 8 tries, and the lists' words of that length".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        letters_only(&p.word)
            && p.word.len() == p.length
            && (3..=10).contains(&p.length)
            && (3..=8).contains(&p.max_tries)
            && p.valid.iter().chain(&p.extra).all(|w| letters_only(w))
            && p.valid.windows(2).all(|w| w[0] < w[1])
            && state.is_none_or(|s| {
                s.guesses.len() == s.marks.len()
                    && s.guesses.len() <= p.max_tries
                    && s.guesses
                        .iter()
                        .all(|g| letters_only(g) && g.len() == p.length)
                    && s.marks.iter().all(|m| m.len() == p.length)
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            guesses: vec![],
            marks: vec![],
            solved: false,
            finished: false,
            found_ms: None,
            hints: vec![],
        }
    }

    /// The guesses and their marks, the tries left, the letters kept in their places and the
    /// letters still to place (as the settings show them).
    fn view(p: &Puzzle, s: &State) -> Value {
        let kept = p.keep_green.then(|| {
            let found = greens(s);
            (0..p.length)
                .map(|i| found.iter().find(|g| g.0 == i).map(|g| g.1.to_string()))
                .collect::<Vec<_>>()
        });
        json!({"length": p.length, "max_tries": p.max_tries, "guesses": s.guesses,
               "marks": s.marks, "tries_left": p.max_tries as i64 - s.guesses.len() as i64,
               "solved": s.solved, "finished": s.finished, "kept": kept,
               "not_placed": p.show_yellow.then(|| not_placed(s).iter().map(|c| c.to_string()).collect::<Vec<_>>())})
    }

    /// `{guess: word}`: `invalid_guess` for a text that isn't `length` letters,
    /// `not_in_word_list` for one that isn't a word; neither uses a try. The answer is its marks.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(guess(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"solved": s.solved, "tries": s.guesses.len(), "max_tries": p.max_tries,
               "found_ms": s.found_ms,
               "greens": greens(s).len(),
               "yellows": yellow_letters(s).len(), "hints": s.hints.len()})
    }

    fn reveal(p: &Puzzle, _s: &State) -> Value {
        json!({"word": p.word})
    }

    /// The hints, in order: each once, hidden when the word has no text for it (`place_letter`
    /// with one letter left to find, `clear_keyboard` with none to grey out).
    fn hint_kinds(p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let keys = HINTS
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
            in_order: true,
            keys,
        })
    }

    /// `topic`, `emoji`, `riddle`: the word's text (`{topic: "Food"}`); `place_letter`:
    /// `{position, letter}`; `clear_keyboard`: `{letters}`.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        _args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !HINTS.contains(&key) {
                return Err(refuse("no_hint", "Mystery Word has no such hint."));
            }
            if let Some(why) = p.hint_unavailable(s, key) {
                return Err(refuse(
                    if why["code"] == "used" {
                        "used"
                    } else {
                        "no_hint"
                    },
                    "This hint isn't available now.",
                ));
            }
            let hint = match key {
                "place_letter" => {
                    let at = p.place(s).ok_or_else(|| {
                        refuse("no_hint", "Only one letter is left: you've got this.")
                    })?;
                    json!({"position": at, "letter": p.word.chars().nth(at).map(String::from)})
                }
                "clear_keyboard" => json!({"letters": p.clearable(s).iter().map(|c| c.to_string())
                    .collect::<Vec<_>>()}),
                text => json!({ text: p.text(text) }),
            };
            let mut new = s.clone();
            new.hints.push(json!({"key": key, "hint": hint}));
            Ok((new, hint))
        })())
    }

    /// The day against the word bank as it is now (`content: {words: [{word, topic, emoji,
    /// riddle}], used: {word: "14 Dec 2026"}}`, `used` the words other days play within the
    /// year): the word no longer active or its hints changed (bad: build the day again); the word
    /// on another day, or without hints (warn; or bad when a ready word is free now and the day
    /// wasn't picked).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let Some(bank) = args
            .get("content")
            .and_then(|c| c.get("words"))
            .and_then(Value::as_array)
        else {
            return Some(vec![]);
        };
        let entries: Vec<(String, [Option<String>; 3])> = bank
            .iter()
            .filter_map(|e| {
                let word = e["word"].as_str()?;
                if word.len() != p.length || !letters_only(word) {
                    return None;
                }
                let text = |k: &str| {
                    Some(e[k].as_str().unwrap_or("").trim().to_string()).filter(|t| !t.is_empty())
                };
                Some((
                    word.to_string(),
                    [text("topic"), text("emoji"), text("riddle")],
                ))
            })
            .collect();
        let shown = p.word.to_uppercase();
        let Some((_, texts)) = entries.iter().find(|(w, _)| *w == p.word) else {
            return Some(vec![quiz::bad(
                "word_gone",
                format!("{shown} is no longer an active word of the bank: build the day again."),
            )]);
        };
        let mine = [&p.topic, &p.emoji, &p.riddle];
        if mine
            .iter()
            .zip(texts)
            .any(|(m, t)| m.as_ref().filter(|s| !s.is_empty()) != t.as_ref())
        {
            return Some(vec![quiz::bad(
                "hints_changed",
                format!(
                    "{shown}'s hints changed in the word bank: build the day again to use them."
                ),
            )]);
        }
        let used = args["content"].get("used").and_then(Value::as_object);
        let mut found = vec![];
        if let Some(day) = used.and_then(|u| u.get(&p.word)).and_then(Value::as_str) {
            found.push(quiz::warn(
                "word_repeats",
                format!("{shown} also plays on {day}, within {NO_REPEAT_DAYS} days."),
            ));
        }
        if !p.ready {
            let free = entries.iter().any(|(w, t)| {
                used.is_none_or(|u| !u.contains_key(w)) && is_ready(&t[0], &t[1], &t[2])
            });
            found.push(if p.picked {
                quiz::warn(
                    "word_not_ready",
                    format!("{shown} has hints still to write: the missing ones are hidden that day."),
                )
            } else if free {
                quiz::bad(
                    "ready_word_now",
                    "A word with its hints written can play this day now: build it again.",
                )
            } else {
                quiz::warn(
                    "no_ready_word",
                    format!("No ready word was left: the day plays {shown} without the hints it lacks. Write the topic, emoji and riddle of more words."),
                )
            });
        }
        Some(found)
    }
}

fn guess(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let guess = mv
        .get("guess")
        .and_then(Value::as_str)
        .map(|g| py_strip(g).to_lowercase())
        .unwrap_or_default();
    if guess.chars().count() != p.length || !letters_only(&guess) {
        return Err(refuse(
            "invalid_guess",
            format!("Use {} letters.", p.length),
        ));
    }
    // The day's word always counts, and the bank's words (the dictionary may have lost one).
    if !p.is_valid(&guess) {
        return Err(refuse("not_in_word_list", "Not in our word list."));
    }
    let marks = mark(
        &guess.chars().collect::<Vec<_>>(),
        &p.word.chars().collect::<Vec<_>>(),
    );
    let mut new = s.clone();
    new.guesses.push(guess);
    new.marks.push(marks.clone());
    new.solved = marks.iter().all(|m| *m == Mark::Right);
    if new.solved {
        new.found_ms = Some(elapsed_ms);
    }
    new.finished = new.solved || new.guesses.len() >= p.max_tries;
    let said = json!({"marks": marks, "tries_left": p.max_tries as i64 - new.guesses.len() as i64,
                      "solved": new.solved, "finished": new.finished});
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
