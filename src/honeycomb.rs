//! Honeycomb (Spelling Bee): make words from 7 letters, always using the centre one. A step game:
//! each try is a move, checked against the puzzle's words; the game ends with its clock, when every
//! word is found, or never by the player (La Promo's page ends it with the clock). The same rules as
//! La Promo's `apps/api/app/games/honeycomb/{game,words}.py` (tests/contract/honeycomb.rs checks
//! them against it). Points (1 a word up to 4 letters, then 1 a letter, a pangram +7, and the share
//! that earns 1,000) are the caller's: `result` gives the words found, the puzzle its `pangrams`
//! and `max_points`.
//!
//! `content` is the English word lists, as La Promo's `honeycomb/data` holds them, lower case a-z:
//! `{common: [...], valid: [...]}`. `common` is the everyday words (the puzzles' and, with
//! `answer_list: "common"`, the answers'), `valid` every word a try may be; the words a school
//! wouldn't show are left out of both by the caller. A puzzle is made from the seed: a seven-letter
//! set from a common pangram (no S), a centre letter, the words they spell.

use crate::game::{Game, Moved, Step, issue, playing, py_strip, refuse};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

const LATE_MS: i64 = 1_500; // a word sent as the clock ran out still counts if it comes this soon after
const MAX_TRY: usize = 30; // the longest text a try may send
const TRIES: usize = 600; // letter sets looked at for the answers' count
const S_BIT: u32 = 1 << (b's' - b'a');

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: the game is over a little after it.
    pub time_limit_s: i64,
    /// Shortest word, in letters.
    pub min_len: usize,
    /// `common` (everyday words) or `all` (rarer words count too).
    pub answer_list: String,
    /// Fewest words in a puzzle.
    pub target_min: usize,
    /// Most words in a puzzle.
    pub target_max: usize,
    /// Words found out of how many, and the pangrams, show.
    pub show_count: bool,
    /// The words missed show at the end.
    pub reveal: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 300,
            min_len: 4,
            answer_list: "common".into(),
            target_min: 20,
            target_max: 45,
            show_count: true,
            reveal: true,
        }
    }
}

#[derive(Deserialize)]
struct Content {
    common: Vec<String>,
    valid: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub center: String,
    pub outer: Vec<String>,
    /// The words the letters spell (with the centre, at least `min_len` letters), sorted.
    pub answers: Vec<String>,
    pub pangrams: Vec<String>,
    pub max_points: i64,
    pub min_len: usize,
    /// Words of the valid list the letters spell that aren't answers (a word, but not of this
    /// puzzle's list).
    pub others: Vec<String>,
    pub time_limit_s: i64,
    pub show_count: bool,
    pub reveal: bool,
    /// The fewest and most words the settings wanted (`issues` says when the day is outside).
    #[serde(default = "target_min")]
    pub target_min: usize,
    #[serde(default = "target_max")]
    pub target_max: usize,
}

fn target_min() -> usize {
    20
}

fn target_max() -> usize {
    45
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub found: Vec<String>,
    pub finished: bool,
    /// `all` (every word found) or `time`.
    pub end: Option<String>,
}

pub fn mask_of(word: &str) -> u32 {
    word.bytes().fold(0, |m, b| m | 1 << (b - b'a'))
}

pub fn word_points(word: &str, pangram: bool) -> i64 {
    (if word.len() <= 4 {
        1
    } else {
        word.len() as i64
    }) + if pangram { 7 } else { 0 }
}

fn plain(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())
}

/// The words of a list by their set of letters: three letters or more, seven different at most,
/// no S.
pub fn index(pool: &[String]) -> HashMap<u32, Vec<&str>> {
    let mut out: HashMap<u32, Vec<&str>> = HashMap::new();
    for w in pool {
        if !plain(w) {
            continue;
        }
        let m = mask_of(w);
        if w.len() >= 3 && m & S_BIT == 0 && m.count_ones() <= 7 {
            out.entry(m).or_default().push(w);
        }
    }
    out
}

/// The words of the list made only of `letters` (a mask) and holding the `centre` bit.
pub fn answers_for(
    idx: &HashMap<u32, Vec<&str>>,
    letters: u32,
    centre: u32,
    min_len: usize,
) -> Vec<String> {
    let mut out = vec![];
    let mut sub = letters;
    while sub != 0 {
        if sub & centre != 0 {
            out.extend(
                idx.get(&sub)
                    .into_iter()
                    .flatten()
                    .filter(|w| w.len() >= min_len)
                    .map(|w| w.to_string()),
            );
        }
        sub = (sub - 1) & letters;
    }
    out
}

pub struct Honeycomb;

impl Game for Honeycomb {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let content: Content = serde_json::from_value(content.clone())
            .map_err(|e| format!("bad `content`: {e} ({{common: [words], valid: [words]}})"))?;
        if !(10..=900).contains(&s.time_limit_s)
            || !(3..=5).contains(&s.min_len)
            || !["common", "all"].contains(&s.answer_list.as_str())
            || !(5..=120).contains(&s.target_min)
            || !(10..=150).contains(&s.target_max)
        {
            return Err("time_limit_s is 10 to 900, min_len 3 to 5, answer_list common or all, target_min 5 to 120, target_max 10 to 150".into());
        }
        // the words of a list that can be played: lower case a-z
        let common: Vec<String> = content
            .common
            .iter()
            .filter(|w| plain(w))
            .cloned()
            .collect();
        let valid: BTreeSet<&String> = content
            .valid
            .iter()
            .chain(&content.common)
            .filter(|w| plain(w))
            .collect();
        let pool: Vec<String> = if s.answer_list == "common" {
            common.clone()
        } else {
            valid.iter().map(|w| (*w).clone()).collect()
        };
        let idx = index(&pool);
        let mut sets: Vec<u32> = vec![];
        for w in &common {
            let m = mask_of(w);
            if w.len() >= 7 && m.count_ones() == 7 && m & S_BIT == 0 && !sets.contains(&m) {
                sets.push(m);
            }
        }
        if sets.is_empty() {
            return Err("No word makes a seven-letter set.".into());
        }
        let (lo, hi) = (
            s.target_min.min(s.target_max),
            s.target_min.max(s.target_max),
        );
        let mut rng = Rng::new(seed);
        let mut best: Option<(usize, u32, u32)> = None; // (distance, letters, centre)
        for _ in 0..TRIES {
            let letters = sets[rng.below(sets.len())];
            let bits: Vec<u32> = (0..26)
                .map(|b| 1 << b)
                .filter(|b| letters & b != 0)
                .collect();
            let start = rng.below(7);
            for k in 0..7 {
                let centre = bits[(start + k) % 7];
                let n = answers_for(&idx, letters, centre, s.min_len).len();
                let dist = if n < lo {
                    lo - n
                } else if n > hi {
                    n - hi
                } else {
                    0
                };
                if best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, letters, centre));
                }
                if dist == 0 {
                    break;
                }
            }
            if best.is_some_and(|b| b.0 == 0) {
                break;
            }
        }
        let (_, letters, centre) = best.ok_or("No letter set came out.")?;
        let mut found = answers_for(&idx, letters, centre, s.min_len);
        found.sort();
        let mut outer: Vec<String> = (0..26u8)
            .filter(|b| letters & (1 << b) != 0 && (1u32 << b) != centre)
            .map(|b| ((b'a' + b) as char).to_string())
            .collect();
        rng.shuffle(&mut outer);
        let pangrams: Vec<String> = found
            .iter()
            .filter(|w| mask_of(w) == letters)
            .cloned()
            .collect();
        let max_points = found
            .iter()
            .map(|w| word_points(w, mask_of(w) == letters))
            .sum();
        let others: Vec<String> = valid
            .iter()
            .filter(|w| {
                let m = mask_of(w);
                w.len() >= s.min_len
                    && m & centre != 0
                    && m & !letters == 0
                    && found.binary_search(w).is_err()
            })
            .map(|w| (*w).clone())
            .collect();
        Ok(Puzzle {
            center: ((b'a' + centre.trailing_zeros() as u8) as char).to_string(),
            outer,
            answers: found,
            pangrams,
            max_points,
            min_len: s.min_len,
            others,
            time_limit_s: s.time_limit_s,
            show_count: s.show_count,
            reveal: s.reveal,
            target_min: s.target_min,
            target_max: s.target_max,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let letter = |w: &String| w.len() == 1 && plain(w);
        letter(&p.center)
            && p.outer.len() == 6
            && p.outer.iter().all(letter)
            && p.time_limit_s > 0
            && p.answers.iter().all(|w| plain(w))
            && p.pangrams.iter().all(|w| p.answers.contains(w))
            && state.is_none_or(|s| s.found.iter().all(|w| p.answers.contains(w)))
    }

    fn start(_p: &Puzzle) -> State {
        State {
            found: vec![],
            finished: false,
            end: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"center": p.center, "outer": p.outer, "min_len": p.min_len, "found": s.found,
               "words": p.show_count.then_some(p.answers.len()),
               "pangrams": p.show_count.then_some(p.pangrams.len()),
               "finished": s.finished})
    }

    /// `{word: "bee"}`: `found`, `already`, `not_in_list` (a word, but not one of this puzzle's
    /// list) or `not_a_word`; a word too short, without the centre letter or with other letters is
    /// refused. After the clock plus the network's grace the game is over.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(try_word(p, s, mv, elapsed_ms))
    }

    /// The words found, how many there are and the pangrams found.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found, "words": p.answers.len(), "pangrams": p.pangrams.len(),
               "pangrams_found": s.found.iter().filter(|w| p.pangrams.contains(w)).count(),
               "end": s.end})
    }

    /// The words missed and the pangrams (when the puzzle's settings show them).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let mut out = json!({"center": p.center, "outer": p.outer, "words": p.answers.len(),
            "pangrams": p.pangrams.len(),
            "pangrams_found": s.found.iter().filter(|w| p.pangrams.contains(w)).count()});
        if p.reveal {
            out["pangram_words"] = json!(p.pangrams);
            out["missed"] = json!(
                p.answers
                    .iter()
                    .filter(|w| !s.found.contains(w))
                    .collect::<Vec<_>>()
            );
        }
        out
    }

    /// A day with more or fewer words than the settings want (no letter set came closer).
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        let (lo, hi) = (
            p.target_min.min(p.target_max),
            p.target_min.max(p.target_max),
        );
        let words = p.answers.len();
        Some(if (lo..=hi).contains(&words) {
            vec![]
        } else {
            vec![issue(
                "answers_count",
                "warn",
                &format!(
                    "This day has {words} words, outside {lo} to {hi}: no letter set came out closer."
                ),
            )]
        })
    }
}

fn try_word(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let limit_ms = p.time_limit_s * 1000;
    if elapsed_ms > limit_ms + LATE_MS {
        let mut over = s.clone();
        over.finished = true;
        over.end = Some("time".into());
        return Ok(Step {
            state: over,
            answer: json!({"end": "time", "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let raw = match mv.get("word").and_then(Value::as_str) {
        Some(w) if w.chars().count() <= MAX_TRY => w,
        _ => return Err(refuse("invalid_move", "Send a word.")),
    };
    let word = py_strip(raw).to_lowercase();
    if !plain(&word) {
        return Err(refuse("invalid_move", "Send a word of letters."));
    }
    if word.len() < p.min_len {
        return Err(refuse(
            "too_short",
            format!("Words have {} letters at least.", p.min_len),
        ));
    }
    if !word.contains(&p.center) {
        return Err(refuse("no_centre", "Every word uses the centre letter."));
    }
    if !word
        .chars()
        .all(|c| p.center.starts_with(c) || p.outer.iter().any(|o| o.starts_with(c)))
    {
        return Err(refuse("bad_letters", "Use only the seven letters."));
    }
    let mut new = s.clone();
    let mut answer = json!({"word": word});
    if s.found.contains(&word) {
        answer["result"] = json!("already");
    } else if p.answers.contains(&word) {
        let pangram = p.pangrams.contains(&word);
        new.found.push(word);
        answer["result"] = json!("found");
        answer["pangram"] = json!(pangram);
    } else {
        answer["result"] = json!(if p.others.contains(&word) {
            "not_in_list"
        } else {
            "not_a_word"
        });
    }
    if new.found.len() == p.answers.len() {
        new.finished = true;
        new.end = Some("all".into());
    } else if elapsed_ms >= limit_ms {
        // in the grace: it counts, then over
        new.finished = true;
        new.end = Some("time".into());
    }
    answer["found"] = json!(new.found.len());
    answer["end"] = json!(new.end);
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}
