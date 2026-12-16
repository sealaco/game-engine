//! Letter Cross: six letters (a six-letter word, shuffled) and a small crossword made only of words
//! those letters spell; spell them to fill it, other words of the list are bonuses. A step game:
//! each try is a move, `{type: "finish"}` ends the game. The same rules as La Promo's
//! `apps/api/app/games/letter_cross/game.py` (tests/contract/letter_cross.rs checks them against
//! it: the layout, the runs and the words each base spells). Points (the crossword's share found,
//! a bonus word's) are the caller's: `result` gives the counts.
//!
//! `content` is La Promo's word list (`letter_cross/data/words3.txt` to `words6.txt`, lower case):
//! `{words: [...]}`, the common everyday words of 3 to 6 letters. The six-letter ones are the base
//! words; the rest of the list in length order is what a base's letters spell.

use crate::game::{Game, Moved, Step, playing, py_strip, refuse};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const BUILD_TRIES: usize = 200; // base words tried for a day: a bounded search
const EXTRA_WORDS: usize = 3; // more words than the most kept are laid out first
const MIN_LETTERS: usize = 3;
const MAX_TRY: usize = 40; // the longest text a try may send

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: the game is over at it.
    pub time_limit_s: i64,
    /// Fewest crossword words.
    pub min_words: usize,
    /// Most crossword words.
    pub max_words: usize,
    /// The crossword's biggest side.
    pub max_side: usize,
    /// Points a bonus word earns, and the most the bonus words can earn: a day keeps enough other
    /// words for the most (`ceil(bonus_max / points_bonus)`).
    pub points_bonus: i64,
    pub bonus_max: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 180,
            min_words: 4,
            max_words: 6,
            max_side: 10,
            points_bonus: 20,
            bonus_max: 100,
        }
    }
}

impl Settings {
    /// The bonus words that reach `bonus_max` (a day keeps at least this many).
    pub fn bonus_words_needed(&self) -> usize {
        if self.points_bonus == 0 {
            0
        } else {
            ((self.bonus_max + self.points_bonus - 1) / self.points_bonus).max(0) as usize
        }
    }
}

#[derive(Deserialize)]
struct Content {
    words: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Slot {
    pub word: String,
    pub row: usize,
    pub col: usize,
    /// `across` or `down`.
    pub dir: String,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub base: String,
    /// The six letters as shown (the base's, shuffled).
    pub letters: Vec<String>,
    pub width: usize,
    pub height: usize,
    pub slots: Vec<Slot>,
    /// The other words the letters spell: bonuses.
    pub extra: Vec<String>,
    pub time_limit_s: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The crossword's slots found, in the order found.
    pub found: Vec<usize>,
    /// Bonus words found, in order.
    pub bonus: Vec<String>,
    /// Tries that weren't words of the list.
    pub misses: u32,
    pub finished: bool,
    /// `solved`, `finish` or `time`.
    pub end: Option<String>,
}

/// True when `word` uses only the letters of `base`, each at most as often.
pub fn spells(word: &str, base: &str) -> bool {
    let mut have: HashMap<char, i32> = HashMap::new();
    for c in base.chars() {
        *have.entry(c).or_default() += 1;
    }
    word.chars().all(|c| {
        let n = have.entry(c).or_default();
        *n -= 1;
        *n >= 0
    })
}

// ------------------------------------------------------------------ the crossword

/// A word placed in the layout: its first cell (`x` column, `y` row) and its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub word: String,
    pub x: i32,
    pub y: i32,
    pub horiz: bool,
}

#[derive(Debug, PartialEq)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    pub words: Vec<Placed>,
}

/// The layout: the first word across at the top left, then each word crossing one already placed
/// where it crosses the most, with no letter touching another's side; a word that fits nowhere is
/// left out. Positions shifted so the grid starts at (0, 0).
pub fn layout(words: &[String]) -> Grid {
    let mut cells: HashMap<(i32, i32), char> = HashMap::new();
    let mut placed: Vec<Placed> = vec![];

    fn fits(cells: &HashMap<(i32, i32), char>, w: &[char], x: i32, y: i32, horiz: bool) -> i32 {
        let (dx, dy) = if horiz { (1, 0) } else { (0, 1) };
        let len = w.len() as i32;
        if cells.contains_key(&(x - dx, y - dy))
            || cells.contains_key(&(x + dx * len, y + dy * len))
        {
            return -1;
        }
        let mut crossings = 0;
        for (i, ch) in w.iter().enumerate() {
            let (cx, cy) = (x + dx * i as i32, y + dy * i as i32);
            match cells.get(&(cx, cy)) {
                Some(there) => {
                    if there != ch {
                        return -1;
                    }
                    crossings += 1;
                }
                None => {
                    if cells.contains_key(&(cx + dy, cy + dx))
                        || cells.contains_key(&(cx - dy, cy - dx))
                    {
                        return -1;
                    }
                }
            }
        }
        crossings
    }

    fn put(
        cells: &mut HashMap<(i32, i32), char>,
        placed: &mut Vec<Placed>,
        w: &str,
        x: i32,
        y: i32,
        horiz: bool,
    ) {
        for (i, ch) in w.chars().enumerate() {
            let i = i as i32;
            cells.insert(if horiz { (x + i, y) } else { (x, y + i) }, ch);
        }
        placed.push(Placed {
            word: w.into(),
            x,
            y,
            horiz,
        });
    }

    put(&mut cells, &mut placed, &words[0], 0, 0, true);
    for w in &words[1..] {
        let wc: Vec<char> = w.chars().collect();
        let mut best: Option<(i32, i32, bool, i32)> = None;
        for p in placed.clone() {
            for (i, pch) in p.word.chars().enumerate() {
                let i = i as i32;
                let px = p.x + if p.horiz { i } else { 0 };
                let py = p.y + if p.horiz { 0 } else { i };
                for (j, ch) in wc.iter().enumerate() {
                    if *ch != pch {
                        continue;
                    }
                    let horiz = !p.horiz;
                    let j = j as i32;
                    let (x, y) = if horiz { (px - j, py) } else { (px, py - j) };
                    let c = fits(&cells, &wc, x, y, horiz);
                    if c > 0 && best.is_none_or(|b| c > b.3) {
                        best = Some((x, y, horiz, c));
                    }
                }
            }
        }
        if let Some((x, y, horiz, _)) = best {
            put(&mut cells, &mut placed, w, x, y, horiz);
        }
    }
    let min_x = cells.keys().map(|k| k.0).min().unwrap_or(0);
    let min_y = cells.keys().map(|k| k.1).min().unwrap_or(0);
    let max_x = cells.keys().map(|k| k.0).max().unwrap_or(0);
    let max_y = cells.keys().map(|k| k.1).max().unwrap_or(0);
    Grid {
        width: (max_x - min_x + 1) as usize,
        height: (max_y - min_y + 1) as usize,
        words: placed
            .into_iter()
            .map(|p| Placed {
                x: p.x - min_x,
                y: p.y - min_y,
                ..p
            })
            .collect(),
    }
}

fn word_cells(w: &Placed) -> Vec<(i32, i32)> {
    (0..w.word.chars().count() as i32)
        .map(|i| {
            if w.horiz {
                (w.x + i, w.y)
            } else {
                (w.x, w.y + i)
            }
        })
        .collect()
}

/// True when every run of 2+ letters, across and down, is one of the placed words.
pub fn runs_valid(grid: &Grid) -> bool {
    let mut cells: HashMap<(i32, i32), char> = HashMap::new();
    for w in &grid.words {
        for (cell, ch) in word_cells(w).into_iter().zip(w.word.chars()) {
            cells.insert(cell, ch);
        }
    }
    let known = |horiz: bool| -> HashSet<(i32, i32, String)> {
        grid.words
            .iter()
            .filter(|w| w.horiz == horiz)
            .map(|w| (w.x, w.y, w.word.clone()))
            .collect()
    };
    let (width, height) = (grid.width as i32, grid.height as i32);
    for horiz in [true, false] {
        let known = known(horiz);
        let (outer, inner) = if horiz {
            (height, width)
        } else {
            (width, height)
        };
        for a in 0..outer {
            let mut run = String::new();
            let mut start = 0;
            for b in 0..=inner {
                let ch = if b < inner {
                    cells.get(&if horiz { (b, a) } else { (a, b) })
                } else {
                    None
                };
                if let Some(ch) = ch {
                    if run.is_empty() {
                        start = b;
                    }
                    run.push(*ch);
                    continue;
                }
                if run.chars().count() >= 2 {
                    let key = if horiz {
                        (start, a, run.clone())
                    } else {
                        (a, start, run.clone())
                    };
                    if !known.contains(&key) {
                        return false;
                    }
                }
                run.clear();
            }
        }
    }
    true
}

/// The list's words of 3 to 6 letters in list order by length (3 first), each once.
pub fn all_words(list: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for n in 3..=6 {
        for w in list {
            if w.chars().count() == n && w.bytes().all(|b| b.is_ascii_lowercase()) && seen.insert(w)
            {
                out.push(w.clone());
            }
        }
    }
    out
}

pub struct LetterCross;

impl Game for LetterCross {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let content: Content = serde_json::from_value(content.clone())
            .map_err(|e| format!("bad `content`: {e} ({{words: [words of 3 to 6 letters]}})"))?;
        if !(30..=900).contains(&s.time_limit_s)
            || !(2..=8).contains(&s.min_words)
            || !(2..=8).contains(&s.max_words)
            || !(6..=14).contains(&s.max_side)
        {
            return Err(
                "time_limit_s is 30 to 900, min_words and max_words 2 to 8, max_side 6 to 14"
                    .into(),
            );
        }
        let all = all_words(&content.words);
        let bases: Vec<&String> = all.iter().filter(|w| w.len() == 6).collect();
        if bases.is_empty() {
            return Err("`content` has no six-letter word to build on".into());
        }
        let need_bonus = s.bonus_words_needed();
        let mut rng = Rng::new(seed);
        for _ in 0..BUILD_TRIES {
            let base = (*rng.pick(&bases)).clone();
            let spelled: Vec<&String> = all
                .iter()
                .filter(|w| w.len() >= MIN_LETTERS && spells(w, &base))
                .collect();
            if spelled.len() < s.min_words + 2 {
                continue;
            }
            let mut others: Vec<String> = spelled
                .iter()
                .filter(|w| **w != &base)
                .map(|w| (*w).clone())
                .collect();
            rng.shuffle(&mut others);
            others.sort_by(|a, b| b.len().cmp(&a.len()));
            let mut chosen = vec![base.clone()];
            chosen.extend(others.into_iter().take(s.max_words + EXTRA_WORDS));
            let grid = layout(&chosen);
            if grid.words.len() < s.min_words || grid.width > s.max_side || grid.height > s.max_side
            {
                continue;
            }
            let kept_words: Vec<String> = grid
                .words
                .iter()
                .take(s.max_words)
                .map(|w| w.word.clone())
                .collect();
            let kept = layout(&kept_words);
            if kept.words.len() != kept_words.len() || !runs_valid(&kept) {
                continue;
            }
            let extra: Vec<String> = spelled
                .iter()
                .filter(|w| !kept_words.contains(w))
                .map(|w| (*w).clone())
                .collect();
            if extra.len() < need_bonus {
                continue;
            }
            let mut letters: Vec<String> = base.chars().map(String::from).collect();
            rng.shuffle(&mut letters);
            if letters.concat() == base {
                letters.reverse();
            }
            return Ok(Puzzle {
                base,
                letters,
                width: kept.width,
                height: kept.height,
                slots: kept
                    .words
                    .iter()
                    .map(|w| Slot {
                        word: w.word.clone(),
                        row: w.y as usize,
                        col: w.x as usize,
                        dir: if w.horiz { "across" } else { "down" }.into(),
                    })
                    .collect(),
                extra,
                time_limit_s: s.time_limit_s,
            });
        }
        Err("No crossword fits these numbers today.".into())
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        p.base.len() == 6
            && p.letters.len() == 6
            && p.width > 0
            && p.height > 0
            && p.time_limit_s > 0
            && !p.slots.is_empty()
            && p.slots.iter().all(|s| {
                let len = s.word.chars().count();
                s.dir == "across" && s.col + len <= p.width && s.row < p.height
                    || s.dir == "down" && s.row + len <= p.height && s.col < p.width
            })
            && state.is_none_or(|s| {
                s.found.iter().all(|&i| i < p.slots.len())
                    && s.bonus.iter().all(|w| p.extra.contains(w))
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            found: vec![],
            bonus: vec![],
            misses: 0,
            finished: false,
            end: None,
        }
    }

    /// The letters and the crossword's shape; the found slots with their words.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"letters": p.letters, "width": p.width, "height": p.height,
               "slots": p.slots.iter().enumerate().map(|(i, x)| shape(x, i)).collect::<Vec<_>>(),
               "found": s.found.iter().map(|&i| json!({"slot": i, "word": p.slots[i].word})).collect::<Vec<_>>(),
               "bonus": s.bonus, "finished": s.finished, "end": s.end})
    }

    /// `{word: "tea"}` tries a word of the letters: `found` (its slot), `bonus`, `already` or
    /// `not_a_word`. `{type: "finish"}` ends the game. Finding the crossword's last word ends it
    /// too.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(try_word(p, s, mv, elapsed_ms))
    }

    /// The crossword's words found out of its words, the bonus words found and the tries that
    /// weren't words.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found.len(), "slots": p.slots.len(), "bonus": s.bonus.len(),
               "misses": s.misses, "end": s.end})
    }

    /// The whole crossword, each slot with its word and whether it was found; the bonus words
    /// found and how many there were.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        json!({"base": p.base, "width": p.width, "height": p.height,
               "slots": p.slots.iter().enumerate().map(|(i, x)| {
                   let mut v = shape(x, i);
                   v["word"] = json!(x.word);
                   v["found"] = json!(s.found.contains(&i));
                   v
               }).collect::<Vec<_>>(),
               "bonus": s.bonus, "bonus_words": p.extra.len()})
    }
}

/// A slot as the view shows it: where it is and how long, never its word.
fn shape(slot: &Slot, index: usize) -> Value {
    json!({"index": index, "row": slot.row, "col": slot.col, "dir": slot.dir,
           "length": slot.word.chars().count()})
}

fn try_word(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("finish") {
        let mut new = s.clone();
        new.finished = true;
        new.end = Some("finish".into());
        return Ok(Step {
            state: new,
            answer: json!({"end": "finish"}),
            finished: true,
            pause_ms: 0,
        });
    }
    let bad = || refuse("invalid_move", "Send a word made of the letters.");
    let raw = match mv.get("word").and_then(Value::as_str) {
        Some(w) if w.chars().count() <= MAX_TRY => w,
        _ => return Err(bad()),
    };
    let word = py_strip(raw).to_lowercase();
    if word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(bad());
    }
    if word.len() < MIN_LETTERS {
        return Err(refuse(
            "too_short",
            format!("Words have {MIN_LETTERS} letters at least."),
        ));
    }
    if !spells(&word, &p.base) {
        return Err(refuse(
            "not_from_letters",
            "Use each of the letters once at most.",
        ));
    }
    let mut new = s.clone();
    let mut answer = json!({"word": word});
    if let Some(index) = p.slots.iter().position(|x| x.word == word) {
        if s.found.contains(&index) {
            answer["result"] = json!("already");
        } else {
            new.found.push(index);
            answer["result"] = json!("found");
            answer["slot"] = json!(index);
        }
    } else if p.extra.contains(&word) {
        if s.bonus.contains(&word) {
            answer["result"] = json!("already");
        } else {
            new.bonus.push(word);
            answer["result"] = json!("bonus");
        }
    } else {
        new.misses += 1;
        answer["result"] = json!("not_a_word");
    }
    if new.found.len() == p.slots.len() {
        new.finished = true;
        new.end = Some("solved".into());
    } else if elapsed_ms >= p.time_limit_s * 1000 {
        // in the grace: it counts, then over
        new.finished = true;
        new.end = Some("time".into());
    }
    answer["found"] = json!(new.found.len());
    answer["bonus"] = json!(new.bonus.len());
    answer["end"] = json!(new.end);
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}
