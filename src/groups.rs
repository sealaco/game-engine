//! Study Groups: a grid of words hides groups of four; find them. A step game: pick four words and
//! submit; the right four lock in as a group, a wrong four is a mistake ("one away" when the
//! settings say so), the same four again is refused for free (or a mistake again). The mistakes
//! allowed, or the last group found, end the game. A group's name and words leave the engine only
//! once found, every group and its fact at the end. Hints: a group's name, one of its words, a red
//! herring. The same rules as La Promo's `apps/api/app/games/groups/game.py`
//! (tests/contract/groups.rs checks them against it). Points (the groups by their level, a clean
//! game, a time bonus, the mistakes, the hints) are the caller's: `result` has the groups found
//! in order, the mistakes and the clock at the last group.
//!
//! `content` is the day as La Promo's `generate` builds it: `{puzzle_id, tag, theme, theme2,
//! wanted_theme, groups: [{name, level, words, tiles, fact, kind}], red_herrings: [{word,
//! looks_like}], tiles}`, the groups the day plays (the easiest first) and `tiles` the words
//! shuffled, each group's `tiles` their places among them; without `tiles` the engine shuffles
//! the words by the seed. Which puzzle plays on which day stays with the caller.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, int_list, playing, refuse};
use crate::quiz;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const GROUP_SIZE: usize = 4;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mistakes_allowed: i64,
    /// "One away…" when 3 of the 4 are one group's (still a mistake).
    pub one_away: bool,
    /// The same four again is refused, free (off: a mistake again).
    pub repeat_free: bool,
    pub level_colours: bool,
    /// "Did you know?" with each group's fact at the end.
    pub show_facts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mistakes_allowed: 4,
            one_away: false,
            repeat_free: true,
            level_colours: true,
            show_facts: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Group {
    pub name: String,
    pub level: i64,
    pub words: Vec<String>,
    /// The places of its words among the tiles.
    #[serde(default)]
    pub tiles: Vec<usize>,
    #[serde(default)]
    pub fact: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Herring {
    pub word: String,
    pub looks_like: i64,
}

#[derive(Deserialize)]
struct Day {
    groups: Vec<Group>,
    #[serde(default)]
    tiles: Option<Vec<String>>,
    #[serde(default)]
    red_herrings: Vec<Herring>,
    #[serde(default)]
    puzzle_id: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    theme2: Option<String>,
    #[serde(default)]
    wanted_theme: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub groups: Vec<Group>,
    pub tiles: Vec<String>,
    pub red_herrings: Vec<Herring>,
    pub puzzle_id: Option<String>,
    pub theme: Option<String>,
    pub theme2: Option<String>,
    /// The theme a track's mix drew, when the day was made for a track (`themed`).
    pub wanted_theme: Option<String>,
    pub themed: bool,
    pub mistakes_allowed: i64,
    pub one_away: bool,
    pub repeat_free: bool,
    pub level_colours: bool,
    pub show_facts: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The groups found (their places in the puzzle's groups), in the order found.
    pub found: Vec<usize>,
    /// Every four tried (their tiles, sorted), for a repeat.
    pub guesses: Vec<Vec<usize>>,
    pub mistakes: i64,
    /// The clock when the last group was found.
    pub done_ms: Option<i64>,
    pub finished: bool,
    /// The hints given, `{key, hint}` each.
    #[serde(default)]
    pub hints: Vec<Value>,
}

impl Puzzle {
    fn left(&self, s: &State) -> Vec<usize> {
        (0..self.groups.len())
            .filter(|g| !s.found.contains(g))
            .collect()
    }

    /// The red herrings still on the board misleading: neither their word's group nor the group
    /// they seem to fit is found.
    fn herrings_left(&self, s: &State) -> Vec<&Herring> {
        let found: Vec<i64> = s.found.iter().map(|&g| self.groups[g].level).collect();
        let level_of = |word: &str| {
            self.groups
                .iter()
                .find(|g| g.words.iter().any(|w| w == word))
                .map(|g| g.level)
        };
        self.red_herrings
            .iter()
            .filter(|h| {
                level_of(&h.word).is_none_or(|l| !found.contains(&l))
                    && !found.contains(&h.looks_like)
            })
            .collect()
    }

    fn hinted<'a>(&self, s: &'a State, key: &str) -> Vec<&'a Value> {
        s.hints
            .iter()
            .filter(|h| h["key"] == key)
            .map(|h| &h["hint"])
            .collect()
    }

    fn shown(&self, g: usize) -> Value {
        let group = &self.groups[g];
        json!({"name": group.name, "level": group.level, "words": group.words, "tiles": group.tiles})
    }

    /// Why a hint can't be given whatever the clock says (None: it can).
    fn hint_unavailable(&self, s: &State, key: &str) -> Option<Value> {
        if s.hints.iter().any(|h| h["key"] == key) {
            return Some(json!({"code": "used"}));
        }
        if self.left(s).len() < 2 || (key == "herring" && self.herrings_left(s).is_empty()) {
            return Some(json!({"code": "hidden"}));
        }
        None
    }
}

pub struct StudyGroups;

impl Game for StudyGroups {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=8).contains(&s.mistakes_allowed) {
            return Err("mistakes_allowed is 1 to 8".into());
        }
        let mut day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let tiles = match day.tiles.take() {
            Some(tiles) => tiles,
            None => {
                let mut tiles: Vec<String> =
                    day.groups.iter().flat_map(|g| g.words.clone()).collect();
                Rng::new(seed).shuffle(&mut tiles);
                for g in day.groups.iter_mut() {
                    let mut places: Vec<usize> = g
                        .words
                        .iter()
                        .filter_map(|w| tiles.iter().position(|t| t == w))
                        .collect();
                    places.sort_unstable();
                    g.tiles = places;
                }
                tiles
            }
        };
        let p = Puzzle {
            themed: content.get("wanted_theme").is_some(),
            groups: day.groups,
            tiles,
            red_herrings: day.red_herrings,
            puzzle_id: day.puzzle_id,
            theme: day.theme,
            theme2: day.theme2,
            wanted_theme: day.wanted_theme,
            mistakes_allowed: s.mistakes_allowed,
            one_away: s.one_away,
            repeat_free: s.repeat_free,
            level_colours: s.level_colours,
            show_facts: s.show_facts,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: groups of four words, each word one of the tiles, and red herrings that are tiles".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let n = p.tiles.len();
        let mut all: Vec<usize> = p.groups.iter().flat_map(|g| g.tiles.clone()).collect();
        all.sort_unstable();
        all.dedup();
        !p.groups.is_empty()
            && p.mistakes_allowed > 0
            && n == p.groups.len() * GROUP_SIZE
            && p.groups
                .iter()
                .all(|g| g.tiles.len() == GROUP_SIZE && g.tiles.iter().all(|&t| t < n))
            && all.len() == n
            && p.red_herrings.iter().all(|h| p.tiles.contains(&h.word))
            && state.is_none_or(|s| {
                s.found.iter().all(|&g| g < p.groups.len())
                    && s.guesses.iter().all(|g| g.iter().all(|&t| t < n))
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            found: vec![],
            guesses: vec![],
            mistakes: 0,
            done_ms: None,
            finished: false,
            hints: vec![],
        }
    }

    /// The tiles, the groups found so far (name, level and tiles), the mistakes left and what the
    /// hints showed: never the groups not found.
    fn view(p: &Puzzle, s: &State) -> Value {
        let topics: Vec<Value> = p
            .hinted(s, "topic")
            .into_iter()
            .filter(|h| h.get("level").is_some() && h.get("name").is_some())
            .map(|h| json!({"level": h["level"], "name": h["name"]}))
            .collect();
        let tile_of = |key: &str| -> Vec<Value> {
            p.hinted(s, key)
                .into_iter()
                .filter_map(|h| h.get("tile").cloned())
                .collect()
        };
        json!({"tiles": p.tiles, "groups": p.groups.len(),
               "found": s.found.iter().map(|&g| json!({"name": p.groups[g].name,
                        "level": p.groups[g].level, "tiles": p.groups[g].tiles})).collect::<Vec<_>>(),
               "mistakes_left": (p.mistakes_allowed - s.mistakes).max(0),
               "max_mistakes": p.mistakes_allowed, "level_colours": p.level_colours,
               "topics": topics, "highlighted": tile_of("word"), "removed": tile_of("herring"),
               "finished": s.finished})
    }

    /// `{tiles: [four different tiles]}`: the right four lock in as a group, a wrong four is a
    /// mistake; the same four again is refused (`already_guessed`, free) unless the settings make
    /// it a mistake again. Tiles of a group found already are refused (`invalid_tiles`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(submit(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found.len(), "groups": p.groups.len(),
               "levels": s.found.iter().map(|&g| p.groups[g].level).collect::<Vec<_>>(),
               "mistakes": s.mistakes, "done_ms": s.done_ms, "hints": s.hints.len(),
               "solved": s.found.len() == p.groups.len()})
    }

    /// Every group, the easiest first, whether the player found it, and its fact when the
    /// settings show them.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let groups: Vec<Value> = (0..p.groups.len())
            .map(|g| {
                let mut out = p.shown(g);
                out["found"] = json!(s.found.contains(&g));
                out["fact"] = json!(p.show_facts.then_some(&p.groups[g].fact));
                out
            })
            .collect();
        json!({"groups": groups})
    }

    /// `topic`, `word` and `herring`, each once. None while only one group is left; the red
    /// herring only while one is left misleading.
    fn hint_kinds(p: &Puzzle, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        let keys = ["topic", "word", "herring"]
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
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys,
        })
    }

    /// `topic` names the easiest group left; `word` gives one of its words the player hasn't
    /// selected (`selected`: the tiles picked; not a red herring when it has another;
    /// `group_selected` when they're all picked, the hint not spent); `herring` a word that
    /// seems to fit another group but doesn't, one not picked first.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !["topic", "word", "herring"].contains(&key) {
                return Err(refuse("no_hint", "Study Groups has no such hint."));
            }
            if p.hint_unavailable(s, key).is_some() {
                return Err(refuse("no_hint", "This hint isn't available now."));
            }
            let left = p.left(s);
            let group = &p.groups[left[0]];
            let selected: Vec<usize> = args
                .get("selected")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_u64)
                        .map(|t| t as usize)
                        .collect()
                })
                .unwrap_or_default();
            let hint = match key {
                "topic" => json!({"level": group.level, "name": group.name}),
                "word" => {
                    let mut sorted = group.tiles.clone();
                    sorted.sort_unstable();
                    let places: Vec<usize> = sorted
                        .into_iter()
                        .filter(|t| !selected.contains(t))
                        .collect();
                    if places.is_empty() {
                        return Err(refuse(
                            "group_selected",
                            "You've picked this group's words: submit them!",
                        ));
                    }
                    let tile = places
                        .iter()
                        .copied()
                        .find(|&t| !p.red_herrings.iter().any(|h| h.word == p.tiles[t]))
                        .unwrap_or(places[0]);
                    json!({"level": group.level, "tile": tile, "word": p.tiles[tile]})
                }
                _ => {
                    let places: Vec<usize> = p
                        .herrings_left(s)
                        .iter()
                        .filter_map(|h| p.tiles.iter().position(|t| *t == h.word))
                        .collect();
                    let tile = places
                        .iter()
                        .copied()
                        .find(|t| !selected.contains(t))
                        .or(places.first().copied())
                        .ok_or_else(|| refuse("no_hint", "No red herring is left."))?;
                    json!({"tile": tile, "word": p.tiles[tile]})
                }
            };
            let mut new = s.clone();
            new.hints.push(json!({"key": key, "hint": hint}));
            Ok((new, hint))
        })())
    }

    /// The day's puzzle against the bank as it is now (`content: {puzzle: {groups: [{name, level,
    /// words, fact, kind}], herrings: [{word, looks_like}], theme, theme2} or null}`): gone or
    /// changed (bad: build the day again); for a track's day, a puzzle with no theme, or another
    /// than the one the mix drew. What the weekday's row, the pins and the edition ask is the
    /// calendar's: not read.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(content) = args.get("content").filter(|c| c.get("puzzle").is_some()) {
            let bank = &content["puzzle"];
            if bank.is_null() {
                out.push(quiz::bad(
                    "puzzle_gone",
                    "This day's puzzle was removed from the bank or turned off.",
                ));
            } else if changed(p, bank) {
                out.push(quiz::bad(
                    "puzzle_changed",
                    "This day's puzzle was changed in the bank.",
                ));
            }
        }
        if p.themed && p.theme.is_none() {
            out.push(quiz::warn(
                "no_theme",
                "This puzzle has no theme yet: give it one in the Puzzles tab so it goes to the tracks it fits.",
            ));
        } else if let (true, Some(drawn)) = (p.themed, &p.wanted_theme)
            && p.theme.as_ref() != Some(drawn)
        {
            out.push(quiz::info(
                "other_theme",
                format!(
                    "The track's mix drew {drawn}: no {drawn} puzzle was free, so this one is {}. Add {drawn} puzzles.",
                    p.theme.as_deref().unwrap_or("None")
                ),
            ));
        }
        Some(out)
    }
}

/// The bank's puzzle against what the day kept of it (La Promo's `_changed`).
fn changed(p: &Puzzle, bank: &Value) -> bool {
    let count = p.groups.len();
    let mut groups: Vec<&Value> = bank["groups"].as_array().into_iter().flatten().collect();
    groups.sort_by_key(|g| g["level"].as_i64().unwrap_or(0));
    let played: Vec<&Value> = groups.iter().take(count).copied().collect();
    let now: Vec<(Value, Value, Value, Value)> = played
        .iter()
        .map(|g| {
            (
                g["name"].clone(),
                g["level"].clone(),
                g["words"].clone(),
                g.get("fact").cloned().unwrap_or(Value::Null),
            )
        })
        .collect();
    let then: Vec<(Value, Value, Value, Value)> = p
        .groups
        .iter()
        .map(|g| (json!(g.name), json!(g.level), json!(g.words), json!(g.fact)))
        .collect();
    let levels: Vec<&Value> = played.iter().map(|g| &g["level"]).collect();
    let owner = |word: &Value| {
        groups
            .iter()
            .find(|g| g["words"].as_array().is_some_and(|w| w.contains(word)))
            .map(|g| &g["level"])
    };
    let herrings: Vec<Value> = bank["herrings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|h| {
            owner(&h["word"]).is_some_and(|l| levels.contains(&l))
                && levels.contains(&&h["looks_like"])
        })
        .map(|h| json!({"word": h["word"], "looks_like": h["looks_like"]}))
        .collect();
    let then_herrings: Vec<Value> = p
        .red_herrings
        .iter()
        .map(|h| json!({"word": h.word, "looks_like": h.looks_like}))
        .collect();
    let themes = p.themed
        && (bank.get("theme").cloned().unwrap_or(Value::Null) != json!(p.theme)
            || bank.get("theme2").cloned().unwrap_or(Value::Null) != json!(p.theme2));
    now != then || herrings != then_herrings || themes
}

fn submit(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let count = p.tiles.len() as i64;
    let picked = mv
        .get("tiles")
        .and_then(|t| int_list(t, 0, count - 1, GROUP_SIZE))
        .filter(|l| {
            let mut d = l.clone();
            d.sort_unstable();
            d.dedup();
            d.len() == GROUP_SIZE
        })
        .ok_or_else(|| refuse("invalid_tiles", "Pick four different words."))?;
    let done: Vec<usize> = s
        .found
        .iter()
        .flat_map(|&g| p.groups[g].tiles.clone())
        .collect();
    if picked.iter().any(|&t| done.contains(&(t as usize))) {
        return Err(refuse(
            "invalid_tiles",
            "Pick words that aren't in a group yet.",
        ));
    }
    let mut guess: Vec<usize> = picked.iter().map(|&t| t as usize).collect();
    guess.sort_unstable();
    let repeat = s.guesses.contains(&guess);
    if repeat && p.repeat_free {
        return Err(refuse("already_guessed", "You already tried that."));
    }
    // the group most of the four belong to, and how many do
    let mut tally: Vec<(usize, usize)> = vec![];
    for t in &guess {
        let g = p
            .groups
            .iter()
            .position(|g| g.tiles.contains(t))
            .unwrap_or(0);
        match tally.iter_mut().find(|(grp, _)| *grp == g) {
            Some(entry) => entry.1 += 1,
            None => tally.push((g, 1)),
        }
    }
    let (g, together) = tally
        .iter()
        .copied()
        .fold((0, 0), |best, e| if e.1 > best.1 { e } else { best });
    let correct = together == GROUP_SIZE;
    let mut new = s.clone();
    if !repeat {
        new.guesses.push(guess);
    }
    if correct {
        new.found.push(g);
    } else {
        new.mistakes += 1;
    }
    let every = new.found.len() == p.groups.len();
    if every {
        new.done_ms = Some(elapsed_ms);
    }
    new.finished = every || new.mistakes >= p.mistakes_allowed;
    let said = json!({"correct": correct, "group": correct.then(|| p.shown(g)),
                      "one_away": !correct && p.one_away && together == GROUP_SIZE - 1,
                      "repeat": repeat, "mistakes_left": (p.mistakes_allowed - new.mistakes).max(0),
                      "found": new.found.len(), "finished": new.finished});
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
