//! Odd One Out: a grid of identical tiles but one (a colour shade, a look-alike letter or emoji, a
//! turned arrow). Each find makes the next grid bigger and the difference smaller. A step game: each
//! tap is a move on the round on screen. The same rules as La Promo's
//! `apps/api/app/games/odd_one_out/game.py` (tests/contract/odd_one_out.rs checks them against
//! it). Points (a find's, a wrong tap's cost) are the caller's.
//!
//! No `content`: every round is made from the puzzle's `seed` and the round's number, so a game
//! has no end of rounds to hold. The rounds' random draws are the engine's own: the same seed
//! makes the same rounds here, not La Promo's.

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LATE_MS: i64 = 1_500; // a tap sent as the clock ran out still counts if it comes this soon after
const FAST_FIND_MS: i64 = 250; // a find quicker than this is flagged (`timing`) …
const FAST_FINDS: usize = 3; // … when it happens at least this many times in a game
const KINDS: [&str; 4] = ["colour", "glyph", "emoji", "rotation"];

/// Look-alike pairs, the easiest tier first.
const GLYPHS: [&[(&str, &str)]; 3] = [
    &[
        ("E", "F"),
        ("M", "N"),
        ("b", "d"),
        ("p", "q"),
        ("K", "X"),
        ("3", "8"),
    ],
    &[
        ("O", "Q"),
        ("P", "R"),
        ("C", "G"),
        ("V", "U"),
        ("6", "9"),
        ("B", "E"),
    ],
    &[
        ("O", "0"),
        ("l", "I"),
        ("rn", "m"),
        ("vv", "w"),
        ("B", "8"),
        ("S", "5"),
        ("Z", "2"),
    ],
];
const EMOJIS: [&[(&str, &str)]; 3] = [
    &[
        ("🍎", "🍏"),
        ("🐶", "🐱"),
        ("🌞", "🌝"),
        ("🚗", "🚕"),
        ("❤️", "💜"),
    ],
    &[
        ("😀", "😃"),
        ("🙂", "😊"),
        ("😐", "😑"),
        ("🕐", "🕑"),
        ("🌑", "🌚"),
        ("⭐", "🌟"),
    ],
    &[
        ("😄", "😁"),
        ("😗", "😙"),
        ("😮", "😯"),
        ("🕐", "🕜"),
        ("😟", "🙁"),
        ("😶", "😐"),
    ],
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: the game is over a little after it.
    pub time_limit_s: i64,
    /// Tiles a side at level 1.
    pub start_grid: usize,
    /// The grid stops growing here.
    pub max_grid: usize,
    /// `mixed`, `colour`, `glyph`, `emoji` or `rotation`.
    pub kind: String,
    /// `gentle`, `normal` or `steep`.
    pub curve: String,
    /// A wrong tap makes the next grid a level easier.
    pub step_back: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 60,
            start_grid: 3,
            max_grid: 7,
            kind: "mixed".into(),
            curve: "normal".into(),
            step_back: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct First {
    pub n: usize,
    pub kind: String,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    /// The seed as text (a 64-bit number loses digits in a browser).
    pub seed: String,
    pub first: First,
    pub time_limit_s: i64,
    pub start_grid: usize,
    pub max_grid: usize,
    pub kind: String,
    pub curve: String,
    pub step_back: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round on screen (its number: its seed).
    pub serial: u64,
    /// Its level.
    pub level: u32,
    /// The level the next round builds on (a wrong tap lowers it, step back).
    pub base: u32,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub found: u32,
    pub wrong: u32,
    pub max_level: u32,
    pub max_grid: usize,
    /// Each find's time.
    pub took_ms: Vec<i64>,
    pub finished: bool,
    /// `time` once the clock is out.
    pub end: Option<String>,
}

/// One round as the screen draws it, and where its odd tile is.
pub struct Round {
    pub n: usize,
    pub kind: &'static str,
    pub odd: usize,
    pub cells: Vec<Value>,
}

/// (finds a grid grows by one, the share the difference shrinks each level)
fn curve(name: &str) -> (u32, f64) {
    match name {
        "gentle" => (4, 0.045),
        "steep" => (2, 0.09),
        _ => (3, 0.065),
    }
}

/// A float rounded to one decimal, as Python's `round(x, 1)` gives it.
fn tenth(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

/// One round of `level` (from 0): `n` × `n` tiles, `cells` as the screen draws them (a colour, a
/// text or an angle by `kind`), the odd tile's place `odd`.
pub fn make_round(rng: &mut Rng, p: &Puzzle, level: u32) -> Round {
    let (per_grow, shrink) = curve(&p.curve);
    let n = p
        .start_grid
        .max(p.max_grid)
        .min(p.start_grid + (level / per_grow) as usize);
    let strength = (1.0 - f64::from(level) * shrink).max(0.04);
    let kind = if p.kind == "mixed" {
        *rng.pick(&KINDS)
    } else {
        KINDS
            .iter()
            .copied()
            .find(|k| *k == p.kind)
            .unwrap_or("colour")
    };
    let odd = rng.below(n * n);
    let tier = if strength > 0.66 {
        0
    } else if strength > 0.33 {
        1
    } else {
        2
    };
    let sign = |rng: &mut Rng| if rng.below(2) == 0 { 1.0 } else { -1.0 };
    let (base, other): (Value, Value) = match kind {
        "colour" => {
            let (hue, sat, light) = (
                rng.between(0, 359),
                rng.between(55, 80),
                rng.between(42, 58),
            );
            let delta = (2.0 + 20.0 * strength) * sign(rng);
            (
                json!(format!("hsl({hue}, {sat}%, {light}%)")),
                json!(format!("hsl({hue}, {sat}%, {:.1}%)", light as f64 + delta)),
            )
        }
        "rotation" => {
            let angle = rng.between(0, 359);
            let turned = tenth(angle as f64 + (5.0 + 55.0 * strength) * sign(rng));
            (json!(angle), json!(turned))
        }
        _ => {
            let pairs = if kind == "glyph" {
                GLYPHS[tier]
            } else {
                EMOJIS[tier]
            };
            let (a, b) = *rng.pick(pairs);
            if rng.unit() < 0.5 {
                (json!(a), json!(b))
            } else {
                (json!(b), json!(a))
            }
        }
    };
    let cells = (0..n * n)
        .map(|i| {
            if i == odd {
                other.clone()
            } else {
                base.clone()
            }
        })
        .collect();
    Round {
        n,
        kind,
        odd,
        cells,
    }
}

/// The round on screen: made from the puzzle's seed and the round's number.
pub fn round_of(p: &Puzzle, serial: u64, level: u32) -> Round {
    let seed: u64 = p.seed.parse().unwrap_or(0);
    let mut mix = Rng::new(seed ^ serial.wrapping_add(1).wrapping_mul(0xd6e8_feb8_6659_fd93));
    let mut rng = Rng::new(mix.next_u64());
    make_round(&mut rng, p, level)
}

fn round_view(p: &Puzzle, s: &State) -> Value {
    let r = round_of(p, s.serial, s.level);
    json!({"serial": s.serial, "n": r.n, "kind": r.kind, "cells": r.cells})
}

pub struct OddOneOut;

impl Game for OddOneOut {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(2..=5).contains(&s.start_grid)
            || !(4..=9).contains(&s.max_grid)
            || !["mixed", "colour", "glyph", "emoji", "rotation"].contains(&s.kind.as_str())
            || !["gentle", "normal", "steep"].contains(&s.curve.as_str())
        {
            return Err("time_limit_s is 10 to 900, start_grid 2 to 5, max_grid 4 to 9, kind mixed/colour/glyph/emoji/rotation, curve gentle/normal/steep".into());
        }
        let mut p = Puzzle {
            seed: seed.to_string(),
            first: First {
                n: 0,
                kind: String::new(),
            },
            time_limit_s: s.time_limit_s,
            start_grid: s.start_grid,
            max_grid: s.max_grid,
            kind: s.kind.clone(),
            curve: s.curve.clone(),
            step_back: s.step_back,
        };
        let first = round_of(&p, 0, 0);
        p.first = First {
            n: first.n,
            kind: first.kind.into(),
        };
        Ok(p)
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        p.seed.parse::<u64>().is_ok()
            && p.time_limit_s > 0
            && (2..=9).contains(&p.start_grid)
            && (2..=9).contains(&p.max_grid)
            && ["mixed", "colour", "glyph", "emoji", "rotation"].contains(&p.kind.as_str())
            && ["gentle", "normal", "steep"].contains(&p.curve.as_str())
            && state.is_none_or(|s| s.took_ms.len() == s.found as usize)
    }

    fn start(p: &Puzzle) -> State {
        State {
            serial: 0,
            level: 0,
            base: 0,
            shown_ms: 0,
            found: 0,
            wrong: 0,
            max_level: 0,
            max_grid: p.start_grid,
            took_ms: vec![],
            finished: false,
            end: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"round": if s.finished { Value::Null } else { round_view(p, s) },
               "level": s.level + 1, "found": s.found, "wrong": s.wrong, "finished": s.finished})
    }

    /// A tap `{serial: k, tap: cell}` on the round on screen (`serial` names it, so a tap sent
    /// twice never lands on the next round). A tap after the clock plus the network's grace isn't
    /// counted: the game is over.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(tap(p, s, mv, elapsed_ms))
    }

    /// The finds and wrong taps, each find's time, the highest level and the biggest grid.
    fn result(_p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found, "wrong": s.wrong, "took_ms": s.took_ms,
               "level": s.max_level + 1, "max_grid": s.max_grid, "end": s.end})
    }

    fn reveal(_p: &Puzzle, s: &State) -> Value {
        let times = &s.took_ms;
        let sum: i64 = times.iter().sum();
        json!({"found": s.found, "wrong": s.wrong, "level": s.max_level + 1, "max_grid": s.max_grid,
               "fastest_ms": times.iter().min(),
               "average_ms": (!times.is_empty()).then(|| crate::game::round_half_even(sum as f64 / times.len() as f64))})
    }

    /// No floor. `fast_play`: three finds or more under 250 ms.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let mut fast = json!({});
        let quick: Vec<i64> = s.map_or(vec![], |s| {
            s.took_ms
                .iter()
                .copied()
                .filter(|&t| t < FAST_FIND_MS)
                .collect()
        });
        if quick.len() >= FAST_FINDS {
            fast["quick_finds"] = json!(format!(
                "{} finds under {FAST_FIND_MS} ms (fastest {} ms)",
                quick.len(),
                quick.iter().min().unwrap()
            ));
        }
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }
}

fn tap(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let limit_ms = p.time_limit_s * 1000;
    let (serial, cell) = (
        whole(mv.get("serial"), 0, 100_000),
        whole(mv.get("tap"), 0, 80),
    );
    let (Some(serial), Some(cell)) = (serial, cell) else {
        return Err(refuse(
            "invalid_move",
            "Say which round and which tile you tap.",
        ));
    };
    if elapsed_ms > limit_ms + LATE_MS {
        let mut over = s.clone();
        over.finished = true;
        over.end = Some("time".into());
        return Ok(Step {
            state: over,
            answer: json!({"time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    if serial as u64 != s.serial {
        return Err(refuse("wrong_round", "That isn't the round on screen."));
    }
    let rnd = round_of(p, s.serial, s.level);
    if cell as usize >= rnd.n * rnd.n {
        return Err(refuse("invalid_move", "There is no such tile."));
    }
    let mut new = s.clone();
    let mut answer;
    if cell as usize == rnd.odd {
        let took = (elapsed_ms - s.shown_ms).max(0);
        let level = s.base + 1;
        new.serial = s.serial + 1;
        new.level = level;
        new.base = level;
        new.shown_ms = elapsed_ms;
        new.found += 1;
        new.took_ms.push(took);
        new.max_level = s.max_level.max(level);
        new.max_grid = s.max_grid.max(round_of(p, new.serial, new.level).n);
        answer = json!({"result": "right", "took_ms": took});
    } else {
        new.wrong += 1;
        if p.step_back {
            new.base = s.base.saturating_sub(1);
        }
        answer = json!({"result": "wrong", "cell": cell});
    }
    if elapsed_ms >= limit_ms {
        new.finished = true;
        new.end = Some("time".into());
    }
    answer["found"] = json!(new.found);
    answer["wrong"] = json!(new.wrong);
    if !new.finished && answer["result"] == "right" {
        answer["round"] = round_view(p, &new);
    }
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}
