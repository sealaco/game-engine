//! Memory Lane (La Promo's Chimp Test): remember where the tiles are, then tap them in order. Tiles
//! show on the grid; the first tap (or, by the settings, a set time) hides the others. Each level
//! has one tile more; a wrong tap costs a life and brings the same level back with a new layout, or
//! one level back. A step game: a batch of taps on the layout on screen is a move, `next` serves
//! the next layout (the time the level's end showed comes off the clock: `pause_ms`). The same
//! rules as La Promo's `apps/api/app/games/chimp_test/game.py` (tests/contract/chimp_test.rs checks
//! them against it). Points (a tile each, the no-life-lost bonus, wrong taps and hints) and
//! `fast_play` are the caller's: `result` has the levels cleared, the lives lost and each layout's
//! times.
//!
//! `content` is optional: `{mode, words, end}`. `mode` is what the tiles show: `num` (1 to n, the
//! default), `down` (n to 1) or `word` (the letters of `words`' word of the level's length, which
//! the caller picks from: `[{word, meaning}]`; a level with no such word shows numbers). Which
//! mode a weekday plays, which word was used least lately and the day's end message (`end`, as in
//! La Promo's content) are the caller's.

use crate::game::{
    Game, HintKind, HintKinds, Moved, Refused, Step, int_list, playing, refuse, round_half_even,
    whole,
};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const PEEK_MS: i64 = 1_000; // "Peek" shows the tiles again this long
const BETWEEN_MAX_MS: i64 = 10_000; // a level's end shows off the clock, up to this long, until "next"
const MAX_TAPS: usize = 200; // taps in one batch
// Flagged for review (`timing`), the score standing: the server sees taps in batches, so it reads the
// mean gap after the first tap and the time from serving to the first.
const FAST_GAP_MS: i64 = 100; // a cleared layout's taps after the first came this close on average …
const FAST_GAP_TAPS: i64 = 5; // … for at least this many taps …
const FAST_GAP_LAYOUTS: usize = 2; // … in at least this many layouts of the game
const NO_LOOK_MS: i64 = 300; // a layout cleared with its first tap this soon after it was served …
const NO_LOOK_TILES: usize = 5; // … when it had at least this many tiles …
const NO_LOOK_LAYOUTS: usize = 3; // … in at least this many layouts of the game

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub start_tiles: usize,
    pub max_tiles: usize,
    pub lives: usize,
    /// `same` (the level again) or `back` (one level back).
    pub after_wrong: String,
    pub grid_cols: usize,
    pub grid_rows: usize,
    /// `tap` (the tiles hide at the first tap) or `timer` (after a look, or the first tap).
    pub hide_mode: String,
    pub look_s_per_tile: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 180,
            start_tiles: 4,
            max_tiles: 15,
            lives: 3,
            after_wrong: "same".into(),
            grid_cols: 5,
            grid_rows: 7,
            hide_mode: "tap".into(),
            look_s_per_tile: 0.6,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Level {
    pub tiles: usize,
    pub word: Option<String>,
    pub meaning: Option<String>,
    /// A layout a life: the cells of the tiles, tile 1 first.
    pub layouts: Vec<Vec<usize>>,
    /// How long the tiles show when they hide after a set time (the engine's).
    #[serde(default)]
    pub look_ms: Option<i64>,
}

/// La Promo's content (the levels and the day's end) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub cols: usize,
    pub rows: usize,
    pub mode: String,
    pub levels: Vec<Level>,
    #[serde(default)]
    pub end: Value,
    #[serde(default = "three_minutes")]
    pub time_limit_s: i64,
    #[serde(default = "three")]
    pub lives: usize,
    #[serde(default = "same")]
    pub after_wrong: String,
    #[serde(default = "tap")]
    pub hide_mode: String,
}

fn three_minutes() -> i64 {
    180
}
fn three() -> usize {
    3
}
fn same() -> String {
    "same".into()
}
fn tap() -> String {
    "tap".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Between {
    /// `cleared` or `wrong`.
    pub result: String,
    pub level: usize,
    /// The wrong cell.
    pub cell: Option<usize>,
    /// The level `next` serves.
    pub next: usize,
    pub at_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Layout {
    pub level: usize,
    pub layout: usize,
    pub result: String,
    pub ms: i64,
    pub tiles: usize,
    /// From serving to the first right tap.
    pub look_ms: Option<i64>,
    /// The taps after the first batch, and their mean gap.
    pub gap_taps: i64,
    pub gap_ms: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The level on screen (or next, between two levels).
    pub level: usize,
    /// Which of its layouts.
    pub layout: usize,
    /// Layouts of each level served so far.
    pub served: Vec<usize>,
    /// The clock when the layout was served.
    pub shown_ms: i64,
    /// The tiles tapped right on it (their places in the tap order).
    pub taken: Vec<usize>,
    /// Levels cleared: the first ones, each counted once.
    pub cleared: usize,
    pub lives_lost: usize,
    pub wrong_taps: usize,
    pub between: Option<Between>,
    pub first_tap_ms: Option<i64>,
    pub first_tap_n: usize,
    pub log: Vec<Layout>,
    pub finished: bool,
    /// `cleared`, `lives` or `time`.
    pub end: Option<String>,
    /// The hints given, `{key, hint}` each (a caller keeps its own keys beside them: their cost).
    #[serde(default)]
    pub hints: Vec<Value>,
}

/// What each tile shows, in tap order: the word's letters, a countdown or the numbers 1 to n.
fn labels_of(mode: &str, tiles: usize, word: Option<&str>) -> Vec<String> {
    if let Some(w) = word {
        return w.chars().map(String::from).collect();
    }
    if mode == "down" {
        (1..=tiles).rev().map(|n| n.to_string()).collect()
    } else {
        (1..=tiles).map(|n| n.to_string()).collect()
    }
}

impl Puzzle {
    fn labels(&self, level: usize) -> Vec<String> {
        let l = &self.levels[level];
        labels_of(&self.mode, l.tiles, l.word.as_deref())
    }

    fn cells(&self, level: usize, layout: usize) -> &[usize] {
        let layouts = &self.levels[level].layouts;
        &layouts[layout % layouts.len()]
    }

    /// The layout on screen, as the app shows it.
    fn layout_view(&self, s: &State) -> Value {
        let l = &self.levels[s.level];
        json!({"level": s.level, "layout": s.layout, "tiles": l.tiles,
               "cells": self.cells(s.level, s.layout), "labels": self.labels(s.level),
               "word": l.word, "shown_ms": s.shown_ms,
               "look_ms": if self.hide_mode == "timer" { json!(l.look_ms) } else { Value::Null }})
    }
}

pub struct MemoryLane;

impl Game for MemoryLane {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Taps quicker than a person plays, from the cleared layouts: two or more with five or more
    /// taps after the first at a mean gap under 100 ms (`fast_taps`), three or more of five
    /// tiles or more whose first tap came under 300 ms after they were served (`no_look`).
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let cleared: Vec<&Layout> = s.map_or(vec![], |s| {
            s.log.iter().filter(|e| e.result == "cleared").collect()
        });
        let gaps: Vec<i64> = cleared
            .iter()
            .filter(|e| e.gap_taps >= FAST_GAP_TAPS)
            .filter_map(|e| e.gap_ms.filter(|&g| g < FAST_GAP_MS))
            .collect();
        let looks: Vec<i64> = cleared
            .iter()
            .filter(|e| e.tiles >= NO_LOOK_TILES)
            .filter_map(|e| e.look_ms.filter(|&l| l < NO_LOOK_MS))
            .collect();
        let mut fast = json!({});
        if gaps.len() >= FAST_GAP_LAYOUTS {
            fast["fast_taps"] = json!(format!(
                "{} layouts with taps under {FAST_GAP_MS} ms apart on average (fastest {} ms)",
                gaps.len(),
                gaps.iter().min().unwrap()
            ));
        }
        if looks.len() >= NO_LOOK_LAYOUTS {
            fast["no_look"] = json!(format!(
                "{} layouts of {NO_LOOK_TILES}+ tiles tapped within {NO_LOOK_MS} ms of being served (quickest {} ms)",
                looks.len(),
                looks.iter().min().unwrap()
            ));
        }
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    /// `peek` and `next_tile`: the game's lock (no level on screen, tiles still showing), and each
    /// hint may be taken again and again.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys: ["peek", "next_tile"]
                .map(|key| HintKind {
                    key,
                    unavailable: None,
                })
                .into(),
        })
    }

    /// The day checked against the words as they are now (`content`: `{words: [{word, meaning}]}`,
    /// and `end`, the end message built now, to compare the day's with): a word gone, a meaning or
    /// the end message changed (bad: build the day again); a level of a word day with no word of
    /// its length (warn).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let now = &args["content"];
        let bank: Vec<(&str, Option<&str>)> = now["words"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| {
                Some((
                    w["word"].as_str()?,
                    w["meaning"].as_str().filter(|m| !m.is_empty()),
                ))
            })
            .collect();
        let known = |word: &str| bank.iter().rev().find(|w| w.0 == word);
        let of_length = |n: usize| bank.iter().any(|w| w.0.chars().count() == n);
        let issue = |code: &str, level: &str, message: String| json!({"code": code, "level": level, "message": message, "field": null});
        let listed = |ns: &[usize]| {
            ns.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut found = vec![];
        let gone: Vec<&str> = p
            .levels
            .iter()
            .filter_map(|l| l.word.as_deref())
            .filter(|w| known(w).is_none())
            .collect();
        if !gone.is_empty() {
            found.push(issue(
                "word_gone",
                "bad",
                format!(
                    "{}: no longer in the Promo words. Build the day again.",
                    gone.join(", ")
                ),
            ));
        }
        let numbers: Vec<usize> = p
            .levels
            .iter()
            .filter(|l| p.mode == "word" && l.word.is_none())
            .map(|l| l.tiles)
            .collect();
        let now_there: Vec<usize> = numbers.iter().copied().filter(|&n| of_length(n)).collect();
        if !now_there.is_empty() {
            found.push(issue(
                "word_added",
                "bad",
                format!(
                    "There are Promo words with {} letters now: build the day again.",
                    listed(&now_there)
                ),
            ));
        }
        if !numbers.is_empty() && now_there.len() < numbers.len() {
            let still: Vec<usize> = numbers
                .iter()
                .copied()
                .filter(|n| !now_there.contains(n))
                .collect();
            found.push(issue(
                "no_word",
                "warn",
                format!(
                    "No Promo word with {} letters: those levels show numbers.",
                    listed(&still)
                ),
            ));
        }
        if p.end["kind"] == "word" {
            let changed: Vec<&str> = p
                .levels
                .iter()
                .filter_map(|l| l.word.as_deref().map(|w| (w, l)))
                .filter(|(w, l)| known(w).is_some_and(|k| k.1 != l.meaning.as_deref()))
                .map(|(w, _)| w)
                .collect();
            if !changed.is_empty() {
                found.push(issue(
                    "meaning_changed",
                    "bad",
                    format!(
                        "The meaning of {} changed: build the day again.",
                        changed.join(", ")
                    ),
                ));
            }
        }
        if now.get("end").is_some_and(|end| *end != p.end) {
            found.push(issue(
                "end_changed",
                "bad",
                "The events changed the end message: build the day again.".into(),
            ));
        }
        Some(found)
    }

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let cells = s.grid_cols * s.grid_rows;
        if !(30..=900).contains(&s.time_limit_s)
            || !(3..=10).contains(&s.start_tiles)
            || !(5..=30).contains(&s.max_tiles)
            || !(1..=5).contains(&s.lives)
            || !["same", "back"].contains(&s.after_wrong.as_str())
            || !(4..=8).contains(&s.grid_cols)
            || !(4..=10).contains(&s.grid_rows)
            || !["tap", "timer"].contains(&s.hide_mode.as_str())
            || !(0.2..=3.0).contains(&s.look_s_per_tile)
        {
            return Err("time_limit_s 30 to 900, start_tiles 3 to 10, max_tiles 5 to 30, lives 1 to 5, after_wrong same or back, grid_cols 4 to 8, grid_rows 4 to 10, hide_mode tap or timer, look_s_per_tile 0.2 to 3".into());
        }
        if s.start_tiles > s.max_tiles || s.max_tiles > cells {
            return Err("the first level needs no more tiles than the last, and the grid must hold the last".into());
        }
        let mode = content["mode"].as_str().unwrap_or("num");
        if !["num", "word", "down"].contains(&mode) {
            return Err("content.mode is num, word or down".into());
        }
        let words: Vec<(String, Option<String>)> = if mode == "word" {
            content["words"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|w| {
                    let word = w["word"].as_str().filter(|t| !t.is_empty())?;
                    let meaning = w["meaning"].as_str().filter(|t| !t.is_empty());
                    Some((word.to_string(), meaning.map(String::from)))
                })
                .collect()
        } else {
            vec![]
        };
        let mut rng = Rng::new(seed);
        let grid: Vec<usize> = (0..cells).collect();
        let levels = (s.start_tiles..=s.max_tiles)
            .map(|tiles| {
                let fitting: Vec<&(String, Option<String>)> = words
                    .iter()
                    .filter(|w| w.0.chars().count() == tiles)
                    .collect();
                let pick = (!fitting.is_empty()).then(|| fitting[rng.below(fitting.len())]);
                Level {
                    tiles,
                    word: pick.map(|w| w.0.clone()),
                    meaning: pick.and_then(|w| w.1.clone()),
                    layouts: (0..s.lives).map(|_| rng.sample(&grid, tiles)).collect(),
                    look_ms: (s.hide_mode == "timer").then(|| {
                        // tiles × the look time, halves up
                        let ms = s.look_s_per_tile * 1000.0 * tiles as f64 + 0.5 + 1e-7;
                        i64::from(ms.floor() as i32)
                    }),
                }
            })
            .collect();
        Ok(Puzzle {
            cols: s.grid_cols,
            rows: s.grid_rows,
            mode: mode.into(),
            levels,
            end: content.get("end").cloned().unwrap_or(Value::Null),
            time_limit_s: s.time_limit_s,
            lives: s.lives,
            after_wrong: s.after_wrong.clone(),
            hide_mode: s.hide_mode.clone(),
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let cells = p.cols * p.rows;
        let n = p.levels.len();
        n > 0
            && cells > 0
            && p.lives >= 1
            && p.time_limit_s > 0
            && p.levels.iter().all(|l| {
                l.tiles >= 1
                    && !l.layouts.is_empty()
                    && l.layouts
                        .iter()
                        .all(|c| c.len() == l.tiles && c.iter().all(|&k| k < cells))
                    && l.word.as_ref().is_none_or(|w| w.chars().count() == l.tiles)
            })
            && state.is_none_or(|s| {
                s.level < n
                    && s.served.len() == n
                    && s.cleared <= n
                    && s.taken.iter().all(|&t| t < p.levels[s.level].tiles)
                    && (s.taken.len() < p.levels[s.level].tiles
                        || s.between.is_some()
                        || s.finished)
                    && s.between.as_ref().is_none_or(|b| b.next < n && b.level < n)
                    && s.log.iter().all(|e| e.level < n)
            })
    }

    /// The game from level 1, its first layout served as the game starts (the clock's 0).
    fn start(p: &Puzzle) -> State {
        let mut served = vec![0; p.levels.len()];
        served[0] = 1;
        State {
            level: 0,
            layout: 0,
            served,
            shown_ms: 0,
            taken: vec![],
            cleared: 0,
            lives_lost: 0,
            wrong_taps: 0,
            between: None,
            first_tap_ms: None,
            first_tap_n: 0,
            log: vec![],
            finished: false,
            end: None,
            hints: vec![],
        }
    }

    /// The game so far, with the layout on screen (none between two levels and at the end: a
    /// level's layout is sent when it starts, never before).
    fn view(p: &Puzzle, s: &State) -> Value {
        let on_screen = !s.finished && s.between.is_none();
        let shown = if on_screen {
            p.layout_view(s)
        } else {
            json!({})
        };
        json!({"cols": p.cols, "rows": p.rows, "mode": p.mode,
               "levels": p.levels.iter().map(|l| l.tiles).collect::<Vec<_>>(),
               "lives": p.lives, "lives_left": p.lives.saturating_sub(s.lives_lost),
               "level": s.level, "layout": s.layout, "tiles": p.levels[s.level].tiles,
               "cells": shown.get("cells"), "labels": shown.get("labels"), "word": shown.get("word"),
               "shown_ms": shown.get("shown_ms"), "look_ms": shown.get("look_ms"),
               "taken": if on_screen { s.taken.clone() } else { vec![] },
               "hidden": !s.taken.is_empty() && on_screen,
               "between": s.between.as_ref().map(|b| json!({"result": b.result, "level": b.level, "cell": b.cell, "next": b.next})),
               "cleared": s.cleared, "lives_lost": s.lives_lost, "wrong_taps": s.wrong_taps,
               "finished": s.finished, "end": s.end})
    }

    /// `{type: "taps", level, layout, taps: [cell, …]}`: the taps on the layout on screen since
    /// the last batch (`level` and `layout` name it, so a batch sent twice never lands on the next:
    /// `wrong_level`). `{type: "next"}` serves the next layout, off the clock (`pause_ms`, up to
    /// 10 s). The answer to taps says each tap's `results` (`right`, `wrong`, `ignored`) and the
    /// layout's `result` (`playing`, `cleared` or `wrong`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The levels `cleared` (and the `tiles` of those levels), the `lives_lost`, the `wrong_taps`,
    /// how it `end`ed and each layout's times (`log`).
    fn result(p: &Puzzle, s: &State) -> Value {
        let done = s.cleared.min(p.levels.len());
        json!({"cleared": done, "levels": p.levels.len(),
               "tiles": p.levels[..done].iter().map(|l| l.tiles).sum::<usize>(),
               "all_cleared": done == p.levels.len(),
               "lives_lost": s.lives_lost, "wrong_taps": s.wrong_taps, "end": s.end,
               "log": s.log, "hints": s.hints.len()})
    }

    /// The end card: the levels cleared, the tiles reached, the words spelled and the day's
    /// message (the countdown, or what the longest word spelled means).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let done = &p.levels[..s.cleared.min(p.levels.len())];
        let message = match p.end["kind"].as_str() {
            Some("count") => {
                json!({"kind": "count", "text": p.end["text"], "event": p.end["event"], "days": p.end["days"]})
            }
            Some("word") => done
                .iter()
                .rev()
                .find(|l| l.word.is_some() && l.meaning.is_some())
                .map_or(
                    Value::Null,
                    |l| json!({"kind": "word", "word": l.word, "meaning": l.meaning}),
                ),
            _ => Value::Null,
        };
        json!({"cleared": done.len(), "levels": p.levels.len(),
               "reached": done.last().map_or(0, |l| l.tiles), "lives_lost": s.lives_lost,
               "words": done.iter().filter_map(|l| l.word.clone()).collect::<Vec<_>>(),
               "message": message})
    }

    /// For the layout on screen once its tiles are hidden (`elapsed_ms` says when, for a layout
    /// that hides after a look): `peek` shows the tiles still to tap again for 1,000 ms,
    /// `next_tile` gives the next tile. `{level, layout}` may name the layout (another is refused,
    /// `not_current`). A hint may be taken again and again; how many, and their cost, are the
    /// caller's.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some(give_hint(p, s, key, args))
    }
}

/// Why no hint can be given now, if so: hints help with hidden tiles only (none between two
/// levels, nor while the tiles still show).
fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.between.is_some() {
        return Some(json!({"code": "no_level"}));
    }
    let look = p.levels[s.level].look_ms.unwrap_or(0);
    let hidden = !s.taken.is_empty() || (p.hide_mode == "timer" && elapsed_ms >= s.shown_ms + look);
    (!hidden).then(|| json!({"code": "tiles_showing"}))
}

fn give_hint(p: &Puzzle, s: &State, key: &str, args: &Value) -> Result<(State, Value), Refused> {
    if key != "peek" && key != "next_tile" {
        return Err(refuse("no_hint", "Memory Lane has no such hint."));
    }
    let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
    if let Some(lock) = hint_lock(p, s, elapsed_ms) {
        return Err(refuse(
            "hint_locked",
            if lock["code"] == "no_level" {
                "No level is on screen."
            } else {
                "The tiles are still showing."
            },
        ));
    }
    let (asked_level, asked_layout) = (args.get("level"), args.get("layout"));
    let named = |v: Option<&Value>| v.is_some_and(|v| !v.is_null());
    if (named(asked_level) || named(asked_layout))
        && (asked_level != Some(&json!(s.level)) || asked_layout != Some(&json!(s.layout)))
    {
        return Err(refuse("not_current", "That level is over."));
    }
    let cells = p.cells(s.level, s.layout);
    let labels = p.labels(s.level);
    let left: Vec<usize> = (0..cells.len()).filter(|i| !s.taken.contains(i)).collect();
    let hint = if key == "peek" {
        json!({"level": s.level, "layout": s.layout,
               "cells": left.iter().map(|&i| cells[i]).collect::<Vec<_>>(), "ms": PEEK_MS})
    } else {
        let needed = &labels[s.taken.len()];
        let Some(tile) = left.iter().copied().find(|&i| labels[i] == *needed) else {
            return Err(refuse("no_hint", "No tile is left to show."));
        };
        json!({"level": s.level, "layout": s.layout, "cell": cells[tile], "label": needed})
    };
    let mut new = s.clone();
    new.hints.push(json!({"key": key, "hint": hint}));
    Ok((new, hint))
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    match mv.get("type").and_then(Value::as_str) {
        Some("next") => return next(p, s, elapsed_ms),
        Some("taps") => {}
        _ => return Err(refuse("invalid_move", "Send taps, or next.")),
    }
    if s.between.is_some() {
        return Err(refuse(
            "level_over",
            "This level is over: go on to the next one.",
        ));
    }
    let (level, layout) = (
        whole(mv.get("level"), 0, 1_000),
        whole(mv.get("layout"), 0, 1_000),
    );
    let (Some(level), Some(layout)) = (level, layout) else {
        return Err(refuse("invalid_move", "Say which level the taps are for."));
    };
    if (level as usize, layout as usize) != (s.level, s.layout) {
        return Err(refuse(
            "wrong_level",
            "Those taps aren't for the level on screen.",
        ));
    }
    let cells = (p.cols * p.rows) as i64;
    let taps = mv
        .get("taps")
        .and_then(|t| int_list(t, 0, cells - 1, MAX_TAPS))
        .ok_or_else(|| refuse("invalid_move", "Taps are a list of the grid's cells."))?;
    Ok(replay(p, s, &taps, elapsed_ms))
}

/// The batch's taps in order: a tapped tile or an empty cell before the first right tap is
/// ignored; the next label counts (on word days, any tile with the next letter); anything else is
/// wrong and ends the layout, as does its last tile; later taps are left out.
fn replay(p: &Puzzle, s: &State, taps: &[i64], elapsed_ms: i64) -> Step<State> {
    let mut new = s.clone();
    let cells = p.cells(s.level, s.layout);
    let labels = p.labels(s.level);
    let mut results: Vec<&str> = vec![];
    let mut outcome: Option<&str> = None;
    let mut wrong_cell: Option<usize> = None;
    for &tap in taps {
        let cell = tap as usize;
        let tile = cells.iter().position(|&c| c == cell);
        match tile {
            Some(t) if new.taken.contains(&t) => results.push("ignored"),
            Some(t) if labels[t] == labels[new.taken.len()] => {
                new.taken.push(t);
                results.push("right");
                if new.taken.len() == cells.len() {
                    outcome = Some("cleared");
                    break;
                }
            }
            None if new.taken.is_empty() => results.push("ignored"),
            _ => {
                results.push("wrong");
                (outcome, wrong_cell) = (Some("wrong"), Some(cell));
                break;
            }
        }
    }
    if !new.taken.is_empty() && new.first_tap_ms.is_none() {
        (new.first_tap_ms, new.first_tap_n) = (Some(elapsed_ms), new.taken.len());
    }
    if let Some(outcome) = outcome {
        end_layout(p, &mut new, outcome, wrong_cell, elapsed_ms);
    }
    if !new.finished && elapsed_ms >= p.time_limit_s * 1000 {
        // in the grace: then it's over
        new.finished = true;
        new.end = Some("time".into());
        new.between = None;
    }
    let mut answer = json!({"level": s.level, "layout": s.layout, "results": results,
                            "tapped": new.taken.len(), "tiles": cells.len(),
                            "result": outcome.unwrap_or("playing"),
                            "lives_left": p.lives.saturating_sub(new.lives_lost),
                            "cleared": new.cleared});
    if let Some(cell) = wrong_cell {
        answer["cell"] = json!(cell);
    }
    if let Some(b) = &new.between {
        answer["next_level"] = json!(b.next);
    }
    if new.finished {
        answer["end"] = json!(new.end);
    }
    Step {
        finished: new.finished,
        state: new,
        answer,
        pause_ms: 0,
    }
}

/// The layout on screen is over (cleared, or a wrong tap): the levels cleared and the lives, then
/// the game's end, or what `next` serves.
fn end_layout(p: &Puzzle, new: &mut State, outcome: &str, cell: Option<usize>, elapsed_ms: i64) {
    let index = new.level;
    let cleared = outcome == "cleared";
    let tiles = if cleared { new.taken.len() } else { 0 };
    let after_first = tiles as i64 - new.first_tap_n as i64;
    new.log.push(Layout {
        level: index,
        layout: new.layout,
        result: outcome.into(),
        ms: (elapsed_ms - new.shown_ms).max(0),
        tiles,
        look_ms: new.first_tap_ms.map(|f| (f - new.shown_ms).max(0)),
        gap_taps: after_first.max(0),
        gap_ms: match new.first_tap_ms {
            Some(f) if after_first >= 1 => Some(round_half_even(
                (elapsed_ms - f) as f64 / after_first as f64,
            )),
            _ => None,
        },
    });
    let after;
    if cleared {
        new.cleared = new.cleared.max(index + 1);
        if index + 1 == p.levels.len() {
            new.finished = true;
            new.end = Some("cleared".into());
            return;
        }
        after = index + 1;
    } else {
        new.lives_lost += 1;
        new.wrong_taps += 1;
        if new.lives_lost >= p.lives {
            new.finished = true;
            new.end = Some("lives".into());
            return;
        }
        // "one level back" on level 1: level 1 again, with a new layout
        after = if p.after_wrong == "same" {
            index
        } else {
            index.saturating_sub(1)
        };
    }
    new.between = Some(Between {
        result: outcome.into(),
        level: index,
        cell,
        next: after,
        at_ms: elapsed_ms,
    });
}

fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    let Some(between) = &s.between else {
        return Err(refuse("invalid_move", "Finish this level first."));
    };
    let pause = BETWEEN_MAX_MS.min((elapsed_ms - between.at_ms).max(0));
    let clock = elapsed_ms - pause;
    let mut new = s.clone();
    new.between = None;
    if clock >= p.time_limit_s * 1000 {
        new.finished = true;
        new.end = Some("time".into());
        return Ok(Step {
            state: new,
            answer: json!({"end": "time"}),
            finished: true,
            pause_ms: 0,
        });
    }
    let index = between.next;
    new.level = index;
    new.layout = s.served[index];
    new.taken = vec![];
    new.shown_ms = clock;
    new.first_tap_ms = None;
    new.first_tap_n = 0;
    new.served[index] += 1;
    Ok(Step {
        answer: p.layout_view(&new),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}
