//! Anagram Rush: a word's letters come scrambled; spell a word that uses all of them before the
//! clock runs out, as many words as possible. A step game: each guess (or skip) is a move; the
//! next word comes with the answer. The same rules as La Promo's
//! `apps/api/app/games/anagram_rush/game.py` (tests/contract/anagram_rush.rs checks them against
//! it). Points (1,000 × the letters against the pace, less the hints) are the caller's: `result`
//! has the letters and the words.
//!
//! `content` is the word lists, lower case a-z: `{answers: {"5": [...]}, valid: {"5": [...]}}`, by
//! the words' length: the everyday words a day draws from, and every word a guess may be. The
//! puzzle keeps, with each deck word, the words of `valid` that spell with its letters (`anagrams`):
//! the only ones a guess can be, so the lists themselves stay out of it.

use crate::game::{
    Game, HintKind, HintKinds, Moved, Refused, Step, playing, py_strip, refuse, whole,
};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const DECK: usize = 40; // words of each length a day holds: more than anyone solves in a run
const DRAWS: usize = 120; // the lengths drawn ahead for a run within a range
const SHUFFLES: usize = 40; // tries at a scramble that spells no word
const LATE_MS: i64 = 1_500; // a guess sent as the clock ran out still counts if it comes this soon after

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub min_len: usize,
    pub max_len: usize,
    /// A growing run: the shortest length, one letter more every 2 words solved.
    pub increasing: bool,
    /// Seconds a skip puts on the clock.
    pub skip_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 90,
            min_len: 5,
            max_len: 6,
            increasing: false,
            skip_s: 3,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub word: String,
    pub tiles: Vec<String>,
    /// The words of the dictionary that spell with these letters, besides the word.
    #[serde(default)]
    pub anagrams: Vec<String>,
}

/// La Promo's content (the decks and the lengths drawn) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub decks: BTreeMap<String, Vec<Entry>>,
    pub draws: Vec<usize>,
    #[serde(default = "ninety")]
    pub time_limit_s: i64,
    #[serde(default = "five")]
    pub min_len: usize,
    #[serde(default = "six")]
    pub max_len: usize,
    #[serde(default)]
    pub increasing: bool,
    #[serde(default = "three")]
    pub skip_s: i64,
}

fn ninety() -> i64 {
    90
}
fn five() -> usize {
    5
}
fn six() -> usize {
    6
}
fn three() -> i64 {
    3
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Done {
    pub index: usize,
    pub word: String,
    /// `solved` or `skipped`.
    pub result: String,
    pub guess: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The word on screen (those before it are over).
    pub at: usize,
    /// The words drawn so far of each length.
    pub taken: BTreeMap<String, usize>,
    pub solved: usize,
    pub letters: usize,
    pub log: Vec<Done>,
    pub finished: bool,
    /// The word on screen: its length and its place in that length's deck.
    pub word: [usize; 2],
    /// The `at` it was drawn for (the run's last word is still `word` once the clock ran out).
    pub word_at: usize,
    /// The hints given, `{key, hint}` each (a caller keeps its own keys beside them: their cost).
    #[serde(default)]
    pub hints: Vec<Value>,
}

fn same_letters(a: &str, b: &str) -> bool {
    let sorted = |t: &str| {
        let mut c: Vec<char> = t.chars().collect();
        c.sort_unstable();
        c
    };
    sorted(a) == sorted(b)
}

impl Puzzle {
    fn lengths(&self) -> (usize, usize) {
        (
            self.min_len.min(self.max_len),
            self.min_len.max(self.max_len),
        )
    }

    /// A growing run's next length, or the day's draw.
    fn length_for(&self, solved: usize, drawn: usize) -> usize {
        let (low, high) = self.lengths();
        if self.increasing {
            high.min(low + solved / 2)
        } else {
            drawn
        }
    }

    fn current(&self, s: &State) -> &Entry {
        &self.decks[&s.word[0].to_string()][s.word[1]]
    }
}

/// `s` with the next word drawn, at `s.at`.
fn draw(p: &Puzzle, s: &State) -> State {
    let drawn = p.draws[s.at % p.draws.len()];
    let n = p.length_for(s.solved, drawn);
    let deck = p
        .decks
        .get(&n.to_string())
        .unwrap_or_else(|| p.decks.values().next().unwrap());
    let n = deck[0].word.chars().count();
    let mut taken = s.taken.clone();
    let pos = taken.get(&n.to_string()).copied().unwrap_or(0);
    taken.insert(n.to_string(), pos + 1);
    State {
        taken,
        word: [n, pos % deck.len()],
        word_at: s.at,
        ..s.clone()
    }
}

/// The first letter given for the word on screen, if any.
fn first_given(s: &State) -> Option<&str> {
    s.hints
        .iter()
        .find(|h| h["hint"]["index"] == json!(s.at))
        .and_then(|h| h["hint"]["letter"].as_str())
}

fn word_view(p: &Puzzle, s: &State) -> Value {
    let cur = p.current(s);
    json!({"index": s.at, "length": cur.word.chars().count(), "tiles": cur.tiles,
           "first": first_given(s)})
}

pub struct AnagramRush;

impl Game for AnagramRush {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// `first_letter`: not once the run is over, nor twice for a word.
    fn hint_kinds(_p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let unavailable = if s.finished {
            Some(json!({"code": "no_word"}))
        } else if first_given(s).is_some() {
            Some(json!({"code": "used"}))
        } else {
            None
        };
        Some(HintKinds {
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "first_letter",
                unavailable,
            }],
        })
    }

    /// A deck a length (no word twice in a day) and the lengths drawn for a run within the range.
    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(30..=300).contains(&s.time_limit_s)
            || !(4..=8).contains(&s.min_len)
            || !(4..=8).contains(&s.max_len)
            || !(0..=15).contains(&s.skip_s)
        {
            return Err(
                "time_limit_s is 30 to 300, min_len and max_len 4 to 8, skip_s 0 to 15".into(),
            );
        }
        let lists = |key: &str, n: usize| -> Vec<String> {
            content[key][n.to_string()]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|w| w.len() == n && w.bytes().all(|b| b.is_ascii_lowercase()))
                .map(String::from)
                .collect()
        };
        let (low, high) = (s.min_len.min(s.max_len), s.min_len.max(s.max_len));
        let mut rng = Rng::new(seed);
        let mut decks = BTreeMap::new();
        for n in low..=high {
            let answers = lists("answers", n);
            if answers.is_empty() {
                return Err(format!(
                    "content.answers needs everyday words of {n} letters (lower case a-z)"
                ));
            }
            // every word a guess may be: the list, and the everyday words too
            let dictionary: BTreeSet<String> = lists("valid", n)
                .into_iter()
                .chain(answers.iter().cloned())
                .collect();
            let words = rng.sample(&answers, DECK.min(answers.len()));
            let mut entries = vec![];
            for word in words {
                let mut tiles: Vec<char> = word.chars().collect();
                for _ in 0..SHUFFLES {
                    rng.shuffle(&mut tiles);
                    if !dictionary.contains(&tiles.iter().collect::<String>()) {
                        break;
                    }
                }
                let anagrams = dictionary
                    .iter()
                    .filter(|w| **w != word && same_letters(w, &word))
                    .cloned()
                    .collect();
                entries.push(Entry {
                    tiles: tiles.iter().map(char::to_string).collect(),
                    word,
                    anagrams,
                });
            }
            decks.insert(n.to_string(), entries);
        }
        let draws = (0..DRAWS)
            .map(|_| rng.between(low as i64, high as i64) as usize)
            .collect();
        Ok(Puzzle {
            decks,
            draws,
            time_limit_s: s.time_limit_s,
            min_len: s.min_len,
            max_len: s.max_len,
            increasing: s.increasing,
            skip_s: s.skip_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.draws.is_empty()
            && !p.decks.is_empty()
            && p.time_limit_s > 0
            && p.skip_s >= 0
            && p.decks.iter().all(|(k, deck)| {
                !deck.is_empty()
                    && deck.iter().all(|e| {
                        k.parse::<usize>() == Ok(e.word.chars().count())
                            && e.tiles.len() == e.word.chars().count()
                    })
            })
            && state.is_none_or(|s| {
                p.decks
                    .get(&s.word[0].to_string())
                    .is_some_and(|d| s.word[1] < d.len())
                    && s.log.len() == s.at
            })
    }

    fn start(p: &Puzzle) -> State {
        draw(
            p,
            &State {
                at: 0,
                taken: BTreeMap::new(),
                solved: 0,
                letters: 0,
                log: vec![],
                finished: false,
                word: [0, 0],
                word_at: 0,
                hints: vec![],
            },
        )
    }

    /// The word on screen (its tiles, and the first letter if it was hinted) and the tallies.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"word": if s.finished { Value::Null } else { word_view(p, s) },
               "solved": s.solved,
               "skipped": s.log.iter().filter(|e| e.result == "skipped").count(),
               "letters": s.letters, "finished": s.finished})
    }

    /// `{index, guess}` or `{index, skip: true}` for the word on screen (another `index` is
    /// refused, `not_current`). A guess must use every letter once (`not_the_letters`) and be a
    /// word (`not_a_word`: refused, it costs nothing). Right: its letters count and the next word
    /// comes; a skip shows the word, the next one comes and `skip_s` seconds go on the clock
    /// (`pause_ms` is negative). A move more than 1.5 s past the clock ends the run (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The `solved` and `skipped` words, the `letters` solved, every word's end and the hints given.
    fn result(_p: &Puzzle, s: &State) -> Value {
        json!({"solved": s.solved,
               "skipped": s.log.iter().filter(|e| e.result == "skipped").count(),
               "letters": s.letters, "words": s.log, "hints": s.hints.len()})
    }

    /// Every word of the run with its answer: solved (and the word given), skipped, or the one on
    /// screen when the clock ran out (`open`).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let mut words: Vec<Value> = s
            .log
            .iter()
            .map(|e| json!({"word": e.word, "result": e.result, "guess": e.guess}))
            .collect();
        if s.word_at == s.at {
            words.push(json!({"word": p.current(s).word, "result": "open", "guess": null}));
        }
        json!({"words": words})
    }

    /// `first_letter`: the first letter of the word on screen (`{index}` may name it: an older
    /// word is refused), once a word. How many a run may take and what each costs are the caller's.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some(give_hint(p, s, key, args))
    }
}

fn give_hint(p: &Puzzle, s: &State, key: &str, args: &Value) -> Result<(State, Value), Refused> {
    if key != "first_letter" {
        return Err(refuse("no_hint", "Anagram Rush has no such hint."));
    }
    if s.finished {
        return Err(refuse("no_hint", "There is no word on screen."));
    }
    if first_given(s).is_some() {
        return Err(refuse("no_hint", "You've had this hint already."));
    }
    if args
        .get("index")
        .is_some_and(|v| !v.is_null() && *v != json!(s.at))
    {
        return Err(refuse("not_current", "That word is over."));
    }
    let letter = p.current(s).word.chars().next().unwrap().to_string();
    let hint = json!({"index": s.at, "letter": letter});
    let mut new = s.clone();
    new.hints.push(json!({"key": key, "hint": hint}));
    Ok((new, hint))
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("index"), 0, 100_000)
        .ok_or_else(|| refuse("invalid_move", "Say which word you answer (its index)."))?;
    if index as usize != s.at {
        return Err(refuse("not_current", "That isn't the word on screen."));
    }
    if elapsed_ms > p.time_limit_s * 1000 + LATE_MS {
        let over = State {
            finished: true,
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"index": index, "time_up": true, "letters": s.letters}),
            finished: true,
            pause_ms: 0,
        });
    }
    let word = p.current(s);
    if mv.get("skip") == Some(&Value::Bool(true)) {
        return Ok(ended(p, s, elapsed_ms, "skipped", word, None));
    }
    let guess = mv
        .get("guess")
        .and_then(Value::as_str)
        .map(|g| py_strip(g).to_lowercase())
        .unwrap_or_default();
    let n = word.word.chars().count();
    if guess.chars().count() != n || !guess.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(refuse("invalid_move", format!("Use all {n} letters.")));
    }
    if !same_letters(&guess, &word.word) {
        return Err(refuse("not_the_letters", "Use each of the letters once."));
    }
    if guess != word.word && !word.anagrams.contains(&guess) {
        return Err(refuse("not_a_word", "Not in our word list."));
    }
    Ok(ended(p, s, elapsed_ms, "solved", word, Some(guess)))
}

/// The word ends (solved or skipped) and the next one is drawn; a skip's seconds go on the clock,
/// and when they reach its end the run is over.
fn ended(
    p: &Puzzle,
    s: &State,
    elapsed_ms: i64,
    result: &str,
    word: &Entry,
    guess: Option<String>,
) -> Step<State> {
    let solved = result == "solved";
    let letters = if solved { word.word.chars().count() } else { 0 };
    let mut new = State {
        at: s.at + 1,
        solved: s.solved + usize::from(solved),
        letters: s.letters + letters,
        ..s.clone()
    };
    new.log.push(Done {
        index: s.at,
        word: word.word.clone(),
        result: result.into(),
        guess: guess.clone(),
    });
    let penalty = if solved { 0 } else { p.skip_s * 1000 };
    let over = elapsed_ms + penalty >= p.time_limit_s * 1000;
    let new = if over {
        State {
            finished: true,
            ..new
        }
    } else {
        draw(p, &new)
    };
    let mut answer = json!({"result": result, "answer": word.word, "letters": new.letters,
                            "next": if over { Value::Null } else { word_view(p, &new) }});
    if let Some(g) = guess {
        answer["guess"] = json!(g);
    }
    Step {
        state: new,
        answer,
        finished: over,
        pause_ms: -penalty,
    }
}
