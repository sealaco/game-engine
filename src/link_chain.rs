//! Link Chain: a chain of words, each making one word with the next (CROSS + WIND = crosswind); the
//! first and the last are shown, the player finds the ones between. A step game: each guess, pass
//! or hint is a move on one word. Only the stored word is right: a chain where another word fits
//! never plays, and a word's tiles never lay another word that fits. The same rules as La Promo's
//! `apps/api/app/games/link_chain/{game,chains}.py` (tests/contract/link_chain.rs checks them
//! against it). Points (words, the time bonus, wrong words, passes, hints) are the caller's.
//!
//! `content` is what the CRM's bank gives for the day: `{id, words, clues, compounds, row}`: the
//! chain (its words upper case, and a clue for each word to find, or null), the compound word list
//! as pairs (`[["cross", "wind"], …]`: the rules need it to refuse a chain another word fits) and the day's
//! `row` of the weekday table (`{links, mode: "tiles" | "keys", decoys, first_letter}`). Which
//! chain plays on which day (pins, the week's no-repeat, the least recently used) is the CRM's;
//! when its tiles can't be made safe `make` says so and the caller picks another chain.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, arg, issue, playing, refuse};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

const DECOY_LETTERS: &str = "ABCDEFGHIKLMNOPRSTUWY"; // the decoy tiles' letters: common ones
const TILE_TRIES: usize = 30; // decoy draws tried for a word's tiles, and shuffles of them
const MAX_WRONG: usize = 20; // wrong words a link takes when the CRM sets no limit
const FOUND: &str = "found";
const PASSED: &str = "passed"; // given up with the Pass button
const AUTO: &str = "auto"; // passed by the game after its wrong words

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `top` (the words in order) or `any` (the first and the last one still to find).
    pub order: String,
    pub show_compound: bool,
    pub passes: usize,
    /// Wrong words a link takes before the game passes it (0: no limit but a script's).
    pub wrong_per_link: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            order: "top".into(),
            show_compound: true,
            passes: 1,
            wrong_per_link: 3,
        }
    }
}

// ---------------------------------------------------------------- the compound words

/// The compound word list as links between words (upper case).
pub struct Compounds {
    after: HashMap<String, BTreeSet<String>>,
    before: HashMap<String, BTreeSet<String>>,
}

impl Compounds {
    pub fn of(pairs: &[[String; 2]]) -> Compounds {
        let mut c = Compounds {
            after: HashMap::new(),
            before: HashMap::new(),
        };
        for [first, second] in pairs {
            let (a, b) = (first.to_uppercase(), second.to_uppercase());
            c.after.entry(a.clone()).or_default().insert(b.clone());
            c.before.entry(b).or_default().insert(a);
        }
        c
    }

    fn known(&self, first: &str, second: &str) -> bool {
        self.after.get(first).is_some_and(|s| s.contains(second))
    }

    /// The words of `length` letters that make a compound with both `before` (after it) and
    /// `after` (before it).
    fn between(&self, before: &str, after: &str, length: usize) -> BTreeSet<String> {
        let ahead = self.before.get(after);
        self.after
            .get(before)
            .into_iter()
            .flatten()
            .filter(|w| w.len() == length && ahead.is_some_and(|s| s.contains(*w)))
            .cloned()
            .collect()
    }

    /// The words of `length` letters that make a compound with `before` or with `after`: what a
    /// player who knows one of them may try.
    fn next_to(&self, before: &str, after: &str, length: usize) -> BTreeSet<String> {
        self.after
            .get(before)
            .into_iter()
            .flatten()
            .chain(self.before.get(after).into_iter().flatten())
            .filter(|w| w.len() == length)
            .cloned()
            .collect()
    }
}

/// The compound two words make, as players read it: `crosswind`.
pub fn joined(first: &str, second: &str) -> String {
    format!("{first}{second}").to_lowercase()
}

/// What makes a chain impossible: fewer than 3 words or more than 8, a word that isn't 2 to 6
/// letters A–Z.
pub fn word_errors(words: &[String]) -> Vec<&'static str> {
    let mut errors = vec![];
    if words.len() < 3 {
        errors.push("At least 3 words: a first word, one or more links, a last word.");
    } else if words.len() > 8 {
        errors.push("At most 8 words: a first word, up to 6 links, a last word.");
    }
    if words
        .iter()
        .any(|w| w.is_empty() || !w.bytes().all(|b| b.is_ascii_uppercase()))
    {
        errors.push("Use the letters A to Z only.");
    } else if words.iter().any(|w| !(2..=6).contains(&w.len())) {
        errors.push("Each word: 2 to 6 letters.");
    }
    errors
}

/// Why `words` can't be played with this compound list: pairs not in it, and links another word of
/// its length could replace (only the stored word is right).
pub fn chain_problems(words: &[String], c: &Compounds) -> Vec<String> {
    let mut problems = vec![];
    let unknown: Vec<String> = words
        .windows(2)
        .filter(|w| !c.known(&w[0], &w[1]))
        .map(|w| joined(&w[0], &w[1]))
        .collect();
    if !unknown.is_empty() {
        let (them, are) = if unknown.len() == 1 {
            ("it", "it is")
        } else {
            ("them", "they are")
        };
        problems.push(format!(
            "Not in our word list: {}. Check the spelling, or add {them} to the word list if {are} real.",
            unknown.join(", ")
        ));
    }
    for i in 1..words.len() - 1 {
        let mut others = c.between(&words[i - 1], &words[i + 1], words[i].len());
        others.remove(&words[i]);
        if !others.is_empty() {
            let list: Vec<&str> = others.iter().map(String::as_str).collect();
            problems.push(format!(
                "{} also fits between {} and {}: only one word may.",
                list.join(", "),
                words[i - 1],
                words[i + 1]
            ));
        }
    }
    problems
}

/// The other words a player could try for the link `index` (1 to len − 2): of its length, making a
/// compound with the word before it or after it.
fn rivals(words: &[String], index: usize, c: &Compounds) -> Vec<String> {
    let mut others = c.next_to(&words[index - 1], &words[index + 1], words[index].len());
    others.remove(&words[index]);
    others.into_iter().collect()
}

// ---------------------------------------------------------------- letter tiles

/// Whether `word` can be laid with `tiles`, each tile used once.
pub fn spells(word: &str, tiles: &[String]) -> bool {
    let mut left: Vec<&str> = tiles.iter().map(String::as_str).collect();
    word.chars().all(|c| {
        let mut buf = [0u8; 4];
        let c: &str = c.encode_utf8(&mut buf);
        left.iter()
            .position(|t| *t == c)
            .map(|i| left.swap_remove(i))
            .is_some()
    })
}

/// A word's tiles and its decoys: its letters and `decoys` letters not in it, all different,
/// shuffled, not the word in order when that can be helped; never letters that could also lay one
/// of `others`. None when no draw can.
fn make_tiles(
    rng: &mut Rng,
    word: &str,
    decoys: usize,
    others: &[String],
) -> Option<(Vec<String>, Vec<String>)> {
    let pool: Vec<char> = DECOY_LETTERS
        .chars()
        .filter(|c| !word.contains(*c))
        .collect();
    if decoys > pool.len() {
        return None;
    }
    for _ in 0..if decoys > 0 { TILE_TRIES } else { 1 } {
        let mut extra = rng.sample(&pool, decoys);
        let mut tiles: Vec<String> = word
            .chars()
            .chain(extra.iter().copied())
            .map(String::from)
            .collect();
        if others
            .iter()
            .filter(|o| *o != word)
            .any(|o| spells(o, &tiles))
        {
            continue;
        }
        for _ in 0..TILE_TRIES {
            rng.shuffle(&mut tiles);
            if !tiles.concat().contains(word) {
                break;
            }
        }
        extra.sort();
        return Some((tiles, extra.into_iter().map(String::from).collect()));
    }
    None
}

/// `tiles` with each of `decoys` taken away once ("Remove decoys"), in their order.
fn without(tiles: &[String], decoys: &[String]) -> Vec<String> {
    let mut left: Vec<&String> = decoys.iter().collect();
    tiles
        .iter()
        .filter(|t| match left.iter().position(|d| d == t) {
            Some(i) => {
                left.remove(i);
                false
            }
            None => true,
        })
        .cloned()
        .collect()
}

// ---------------------------------------------------------------- the puzzle and its play

#[derive(Deserialize)]
struct Row {
    links: usize,
    mode: String,
    #[serde(default)]
    decoys: usize,
    #[serde(default)]
    first_letter: bool,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    id: String,
    words: Vec<String>,
    #[serde(default)]
    clues: Vec<Option<String>>,
    compounds: Vec<[String; 2]>,
    row: Row,
    /// The chain's tag in the bank (`prom` for a Prom chain) and whether the day wants one.
    #[serde(default)]
    tag: String,
    #[serde(default)]
    prom_day: bool,
}

/// La Promo's content (the chain, the day's row, the tiles) and the rules the play follows.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    #[serde(default)]
    pub chain_id: String,
    /// The chain's tag in the bank (`prom` for a Prom chain) and whether the day wants one.
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub prom_day: bool,
    pub words: Vec<String>,
    #[serde(default)]
    pub clues: Vec<Option<String>>,
    /// Words to find.
    pub links: usize,
    /// `tiles` or `keys`.
    pub mode: String,
    /// Decoy tiles a word gets (none on keyboard days).
    pub decoys: usize,
    /// Each word's first letter shows.
    pub first_letter: bool,
    pub tiles: Vec<Vec<String>>,
    pub decoy_letters: Vec<Vec<String>>,
    #[serde(default = "top")]
    pub order: String,
    #[serde(default = "yes")]
    pub show_compound: bool,
    #[serde(default = "one")]
    pub passes: usize,
    #[serde(default = "three")]
    pub wrong_per_link: usize,
}

fn top() -> String {
    "top".into()
}

fn yes() -> bool {
    true
}

fn one() -> usize {
    1
}

fn three() -> usize {
    3
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// Each word to find: `found`, `passed`, `auto` (passed by the game) or none yet.
    pub outcomes: Vec<Option<String>>,
    /// Wrong words sent for each.
    pub wrong: Vec<usize>,
    /// Those words, each counted once.
    pub tried: Vec<Vec<String>>,
    /// Pass used.
    pub passes: usize,
    /// The clock when the last word was found, every word found.
    pub done_ms: Option<i64>,
    pub finished: bool,
    /// The hints given, `{key, hint}` each (a caller keeps its own keys beside them: their cost).
    #[serde(default)]
    pub hints: Vec<Value>,
}

/// The hint `key` given for word `word` (0 the first to find), if any.
fn hint_of<'a>(s: &'a State, word: usize, key: &str) -> Option<&'a Value> {
    s.hints
        .iter()
        .rev()
        .find(|g| g["key"] == key && g["hint"]["word"] == json!(word))
        .map(|g| &g["hint"])
}

/// The words still to find (not found nor passed), top to bottom.
fn open(s: &State) -> Vec<usize> {
    (0..s.outcomes.len())
        .filter(|&i| s.outcomes[i].is_none())
        .collect()
}

/// The words that can be found now: the first one still to find (top to bottom), and with "any
/// order" also the last one (next to the last word).
fn can_solve(p: &Puzzle, s: &State) -> Vec<usize> {
    let left = open(s);
    match (left.first(), left.last()) {
        (Some(&first), Some(&last)) if p.order == "any" && last != first => vec![first, last],
        (Some(&first), _) => vec![first],
        _ => vec![],
    }
}

/// Each word to find as the player sees it: the word once found or passed, else none.
fn shown(p: &Puzzle, s: &State) -> Vec<Option<String>> {
    (0..p.links)
        .map(|i| s.outcomes[i].is_some().then(|| p.words[i + 1].clone()))
        .collect()
}

/// A word's tiles as they are now: without its decoys after "Remove decoys".
fn tiles_now(p: &Puzzle, s: &State, i: usize) -> Vec<String> {
    if hint_of(s, i, "remove_decoys").is_some() {
        without(&p.tiles[i], &p.decoy_letters[i])
    } else {
        p.tiles[i].clone()
    }
}

/// A word's first letter when it shows (the day's setting, or the hint), else none.
fn first_shown(p: &Puzzle, s: &State, i: usize) -> Option<String> {
    (p.first_letter || hint_of(s, i, "first_letter").is_some())
        .then(|| p.words[i + 1][..1].to_string())
}

fn clue(p: &Puzzle, i: usize) -> Option<&String> {
    p.clues
        .get(i)
        .and_then(Option::as_ref)
        .filter(|c| !c.is_empty())
}

/// Each pair's compound once both words show (given, found or passed), else none.
fn joined_words(p: &Puzzle, s: &State) -> Vec<Option<String>> {
    let found = shown(p, s);
    let all: Vec<Option<&String>> = std::iter::once(Some(&p.words[0]))
        .chain(found.iter().map(Option::as_ref))
        .chain([Some(&p.words[p.words.len() - 1])])
        .collect();
    all.windows(2).map(|w| Some(joined(w[0]?, w[1]?))).collect()
}

fn compound_view(p: &Puzzle, s: &State) -> Value {
    if p.show_compound {
        json!(joined_words(p, s))
    } else {
        Value::Null
    }
}

/// Where the chain stands after a move: `word` is the one the move was for.
fn progress(p: &Puzzle, s: &State, index: usize) -> Value {
    let left = open(s);
    json!({"word": index, "found": shown(p, s), "joined": compound_view(p, s),
           "open": left.first(), "can_solve": can_solve(p, s), "wrong": s.wrong.iter().sum::<usize>(),
           "passes_left": p.passes.saturating_sub(s.passes), "finished": s.finished})
}

pub struct LinkChain;

impl Game for LinkChain {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !["top", "any"].contains(&s.order.as_str()) || s.passes > 5 || s.wrong_per_link > 10 {
            return Err("order is top or any, passes 0 to 5, wrong_per_link 0 to 10".into());
        }
        let c: Content = serde_json::from_value(content.clone()).map_err(|e| {
            format!("bad `content`: {e} ({{id, words, clues, compounds: [[first, second]], row: {{links, mode, decoys, first_letter}}}})")
        })?;
        let words = c.words;
        if let Some(why) = word_errors(&words).first() {
            return Err(format!("the chain can't be played: {why}"));
        }
        if c.row.links != words.len() - 2
            || !["tiles", "keys"].contains(&c.row.mode.as_str())
            || c.row.decoys > 6
        {
            return Err(format!(
                "the day's row needs {} links, mode tiles or keys, decoys 0 to 6",
                words.len() - 2
            ));
        }
        let compounds = Compounds::of(&c.compounds);
        if let Some(why) = chain_problems(&words, &compounds).first() {
            return Err(format!("the chain can't be played: {why}"));
        }
        let decoys = if c.row.mode == "keys" {
            0
        } else {
            c.row.decoys
        };
        let mut rng = Rng::new(seed);
        let (mut tiles, mut decoy_letters) = (vec![], vec![]);
        for i in 1..words.len() - 1 {
            if c.row.mode == "keys" {
                tiles.push(vec![]);
                decoy_letters.push(vec![]);
                continue;
            }
            let made = make_tiles(&mut rng, &words[i], decoys, &rivals(&words, i, &compounds))
                .ok_or("its tiles would also lay another word that fits: pick another chain")?;
            tiles.push(made.0);
            decoy_letters.push(made.1);
        }
        Ok(Puzzle {
            chain_id: c.id,
            tag: c.tag,
            prom_day: c.prom_day,
            clues: (0..c.row.links)
                .map(|i| c.clues.get(i).cloned().flatten().filter(|x| !x.is_empty()))
                .collect(),
            words,
            links: c.row.links,
            mode: c.row.mode,
            decoys,
            first_letter: c.row.first_letter,
            tiles,
            decoy_letters,
            order: s.order.clone(),
            show_compound: s.show_compound,
            passes: s.passes,
            wrong_per_link: s.wrong_per_link,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        (1..=6).contains(&p.links)
            && p.words.len() == p.links + 2
            && p.words.iter().all(|w| !w.is_empty() && w.is_ascii())
            && p.tiles.len() == p.links
            && p.decoy_letters.len() == p.links
            && ["tiles", "keys"].contains(&p.mode.as_str())
            && ["top", "any"].contains(&p.order.as_str())
            && state.is_none_or(|s| {
                s.outcomes.len() == p.links
                    && s.wrong.len() == p.links
                    && s.tried.len() == p.links
                    && s.hints.iter().all(|g| {
                        g["hint"]["word"]
                            .as_u64()
                            .is_some_and(|w| (w as usize) < p.links)
                    })
            })
    }

    fn start(p: &Puzzle) -> State {
        State {
            outcomes: vec![None; p.links],
            wrong: vec![0; p.links],
            tried: vec![vec![]; p.links],
            passes: 0,
            done_ms: None,
            finished: false,
            hints: vec![],
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let found = shown(p, s);
        let words: Vec<Value> = (0..p.links)
            .map(|i| {
                let outcome = s.outcomes[i].as_deref();
                let hinted_clue = hint_of(s, i, "clue").map(|h| h["clue"].clone());
                json!({"length": p.words[i + 1].len(), "tiles": tiles_now(p, s, i),
                       "first_letter": first_shown(p, s, i), "clue": hinted_clue.unwrap_or(Value::Null),
                       "has_clue": clue(p, i).is_some(),
                       "decoys_removed": hint_of(s, i, "remove_decoys").is_some(),
                       "found": found[i], "passed": outcome == Some(PASSED) || outcome == Some(AUTO),
                       "auto_passed": outcome == Some(AUTO), "wrong": s.wrong[i]})
            })
            .collect();
        let left = open(s);
        json!({"first": p.words[0], "last": p.words[p.words.len() - 1], "words": words,
               "joined": compound_view(p, s), "open": left.first(), "can_solve": can_solve(p, s),
               "wrong": s.wrong.iter().sum::<usize>(), "passes_left": p.passes.saturating_sub(s.passes),
               "finished": s.finished, "links": p.links, "mode": p.mode})
    }

    /// `{word?, guess}` (`word`: 0 for the first to find, by default the first one still to find;
    /// only the words that can be found now), or `{word?, action: "pass"}`. A guess is refused
    /// (`invalid_guess`, `already_tried`) when it isn't the word's length, off the tiles, off the
    /// first letter shown or sent before; a wrong one counts, and the game passes the word after
    /// `wrong_per_link`. The answer says whether it was `correct` and where the chain stands.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    /// The `links`, the words `found`, the `wrong` words, the `passes` used, when the chain was
    /// finished with every word found (`done_ms`) and the hints given.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"links": p.links, "found": s.outcomes.iter().filter(|o| o.as_deref() == Some(FOUND)).count(),
               "passed": s.outcomes.iter().filter(|o| o.as_deref() == Some(PASSED)).count(),
               "auto_passed": s.outcomes.iter().filter(|o| o.as_deref() == Some(AUTO)).count(),
               "wrong": s.wrong.iter().sum::<usize>(), "passes": s.passes, "done_ms": s.done_ms,
               "hints": s.hints.len()})
    }

    fn reveal(p: &Puzzle, _s: &State) -> Value {
        json!({"chain": p.words, "joined": p.words.windows(2).map(|w| joined(&w[0], &w[1])).collect::<Vec<_>>()})
    }

    /// The hints a day offers, once a word: one that doesn't apply is left out (`first_letter` on a
    /// day that shows it, `remove_decoys` on a keyboard day or one without decoys, `clue` when no
    /// word that can be found now has one); one given for every word that can be found is `used`.
    fn hint_kinds(p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let can = can_solve(p, s);
        let keys = ["first_letter", "remove_decoys", "clue"]
            .into_iter()
            .filter_map(|key| {
                let words: Vec<usize> = match key {
                    "first_letter" if p.first_letter => vec![],
                    "remove_decoys" if p.mode == "keys" || p.decoys == 0 => vec![],
                    "clue" => can
                        .iter()
                        .copied()
                        .filter(|&i| clue(p, i).is_some())
                        .collect(),
                    _ => can.clone(),
                };
                (!words.is_empty()).then(|| HintKind {
                    key,
                    unavailable: words
                        .iter()
                        .all(|&i| hint_of(s, i, key).is_some())
                        .then(|| json!({"code": "used"})),
                })
            })
            .collect();
        Some(HintKinds {
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys,
        })
    }

    /// The day's chain against the bank as it is now (`content: {chains: [{id, words}], compounds:
    /// [[first, second]]}`): gone from it or changed (bad), no longer playable with the compound
    /// list, or its tiles now also laying another word that fits (bad: build the day again); a Prom
    /// day with no Prom chain (warn). Not read: the chain pinned to the day and the chain's
    /// repeats within a week (the days around the day). Without `content`, only the Prom day.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(bank) = args.get("content") {
            let chain = bank["chains"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| crate::quiz::id_text(&c["id"]) == p.chain_id);
            match chain {
                None => out.push(crate::quiz::bad(
                    "chain_gone",
                    "This day's chain was removed from the bank or turned off.",
                )),
                Some(c) if c["words"] != json!(p.words) => out.push(crate::quiz::bad(
                    "chain_changed",
                    "This day's chain was changed in the bank.",
                )),
                _ => {}
            }
            if let Ok(pairs) = serde_json::from_value::<Vec<[String; 2]>>(bank["compounds"].clone())
            {
                let compounds = Compounds::of(&pairs);
                if let Some(why) = chain_problems(&p.words, &compounds).first() {
                    out.push(crate::quiz::bad(
                        "chain_unplayable",
                        format!("This day's chain can't be played: {why}"),
                    ));
                } else if (0..p.links).any(|i| {
                    !p.tiles[i].is_empty()
                        && rivals(&p.words, i + 1, &compounds)
                            .iter()
                            .any(|other| spells(other, &p.tiles[i]))
                }) {
                    out.push(crate::quiz::bad(
                        "tiles_lay_other",
                        "A word's tiles now also lay another word that fits.",
                    ));
                }
            }
        }
        if p.prom_day && p.tag != "prom" {
            out.push(issue(
                "no_prom_chain",
                "warn",
                &format!(
                    "No Prom chain with {} missing words: this Prom day plays another chain.",
                    p.links
                ),
            ));
        }
        Some(out)
    }

    /// For the word `word` (by default the first one still to find), once a word: `first_letter`
    /// in its place; `remove_decoys` (its tiles without them); `clue`.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some(give_hint(p, s, key, args))
    }
}

/// The word a move or a hint is for, by default the first one still to find; refused when it
/// can't be found now.
fn word_of(p: &Puzzle, s: &State, request: &Value) -> Result<usize, Refused> {
    let can = can_solve(p, s);
    if can.is_empty() {
        return Err(refuse(
            "game_finished",
            "Every word of the chain is settled.",
        ));
    }
    let Some(asked) = request.get("word").filter(|w| !w.is_null()) else {
        return Ok(can[0]);
    };
    let index = asked
        .as_i64()
        .filter(|&i| (0..p.links as i64).contains(&i))
        .ok_or_else(|| refuse("invalid_move", "Say which word."))? as usize;
    if !can.contains(&index) {
        let where_ = if p.order == "any" {
            "next to a word you know"
        } else {
            "in order"
        };
        return Err(refuse("not_open", format!("Find the words {where_}.")));
    }
    Ok(index)
}

/// A word found or passed: it shows, and the words next to it can be found.
fn settled(
    p: &Puzzle,
    mut new: State,
    index: usize,
    outcome: &str,
    elapsed_ms: i64,
    mut out: Value,
) -> Moved<State> {
    new.outcomes[index] = Some(outcome.into());
    if open(&new).is_empty() {
        new.finished = true;
        if new.outcomes.iter().all(|o| o.as_deref() == Some(FOUND)) {
            new.done_ms = Some(elapsed_ms);
        }
    }
    for (k, v) in progress(p, &new, index).as_object().unwrap() {
        out[k] = v.clone();
    }
    if outcome != FOUND {
        out["answer"] = json!(p.words[index + 1]);
        out["auto_passed"] = json!(outcome == AUTO);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: out,
        pause_ms: 0,
    })
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = word_of(p, s, mv)?;
    let word = &p.words[index + 1];
    let action = mv.get("action").filter(|a| !a.is_null());
    if action == Some(&json!("pass")) {
        if p.passes <= s.passes {
            return Err(refuse("no_passes", "You have no passes left."));
        }
        let mut new = s.clone();
        new.passes += 1;
        return settled(p, new, index, PASSED, elapsed_ms, json!({"passed": true}));
    }
    if action.is_some_and(|a| a != "guess") {
        return Err(refuse("invalid_move", "Send a word, or pass."));
    }
    let guess = mv
        .get("guess")
        .and_then(Value::as_str)
        .map_or(String::new(), |g| g.trim().to_uppercase());
    if guess.chars().count() != word.len() || !guess.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(refuse(
            "invalid_guess",
            format!("Use {} letters.", word.len()),
        ));
    }
    if p.mode == "tiles" && !spells(&guess, &tiles_now(p, s, index)) {
        return Err(refuse("invalid_guess", "Use the letters on the tiles."));
    }
    if let Some(first) = first_shown(p, s, index).filter(|f| !guess.starts_with(f.as_str())) {
        return Err(refuse(
            "invalid_guess",
            format!("Keep the first letter, {first}."),
        ));
    }
    if s.tried[index].contains(&guess) {
        return Err(refuse("already_tried", "You tried this word already."));
    }
    if &guess == word {
        return settled(
            p,
            s.clone(),
            index,
            FOUND,
            elapsed_ms,
            json!({"correct": true}),
        );
    }
    let mut new = s.clone();
    new.wrong[index] += 1;
    new.tried[index].push(guess);
    let wrongs = new.wrong[index];
    let mut out = json!({"correct": false});
    if wrongs
        >= if p.wrong_per_link > 0 {
            p.wrong_per_link
        } else {
            MAX_WRONG
        }
    {
        return settled(p, new, index, AUTO, elapsed_ms, out);
    }
    out["wrongs_left"] = if p.wrong_per_link > 0 {
        json!(p.wrong_per_link - wrongs)
    } else {
        Value::Null
    };
    for (k, v) in progress(p, &new, index).as_object().unwrap() {
        out[k] = v.clone();
    }
    Ok(Step {
        state: new,
        answer: out,
        finished: false,
        pause_ms: 0,
    })
}

fn give_hint(p: &Puzzle, s: &State, key: &str, args: &Value) -> Result<(State, Value), Refused> {
    if !["first_letter", "remove_decoys", "clue"].contains(&key) {
        return Err(refuse("no_hint", "Link Chain has no such hint."));
    }
    playing(s.finished)?;
    let index = word_of(p, s, args)?;
    if hint_of(s, index, key).is_some() {
        return Err(refuse("no_hint", "You've had this hint for this word."));
    }
    let word = &p.words[index + 1];
    let hint = match key {
        "first_letter" => {
            if p.first_letter {
                return Err(refuse("no_hint", "The first letter shows already."));
            }
            json!({"word": index, "letter": &word[..1]})
        }
        "remove_decoys" => {
            if p.mode == "keys" || p.decoys == 0 {
                return Err(refuse("no_hint", "This word has no decoy tiles."));
            }
            let decoys = &p.decoy_letters[index];
            json!({"word": index, "tiles": without(&p.tiles[index], decoys), "removed": decoys})
        }
        _ => {
            let text = clue(p, index).ok_or_else(|| refuse("no_hint", "This word has no clue."))?;
            json!({"word": index, "clue": text})
        }
    };
    let mut new = s.clone();
    new.hints.push(json!({"key": key, "hint": hint}));
    Ok((new, hint))
}

/// Every `link_chain.*` call: the contract's, and `problems` (what a chain would need fixing to
/// play, for the bank's own checks).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    match name {
        "problems" => Some(problems(args)),
        _ => crate::game::serve::<LinkChain>(name, args),
    }
}

/// `{words, compounds}`: the reasons the chain can't be played with this compound list (none: it
/// can). The words are as the bank keeps them: upper case, A to Z.
fn problems(args: &Value) -> Result<Value, String> {
    let words: Vec<String> = arg(args, "words")?;
    let pairs: Vec<[String; 2]> = arg(args, "compounds")?;
    let mut why: Vec<String> = word_errors(&words).iter().map(|e| e.to_string()).collect();
    if why.is_empty() {
        why = chain_problems(&words, &Compounds::of(&pairs));
    }
    Ok(json!(why))
}
