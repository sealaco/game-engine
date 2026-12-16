//! Spot the Difference: an emoji grid and a copy with a few changes; tap the changes in the copy.
//! A step game: a tap on a change not found yet finds it, any other tap is wrong, and the clock
//! ends the game (a tap up to 1.5 s late still counts). The grids are made from the seed (a
//! different emoji, a missing one, one turned or mirrored, one in another colour; look-alike emoji
//! when `hard`) with the engine's own random numbers; the rules on a grid are La Promo's
//! `apps/api/app/games/spot_difference/game.py` (tests/contract/spot_difference.rs checks them
//! against it). Points (700 by the share found, up to 300 for speed, each wrong tap costing) are
//! the caller's: `result` has the finds, the wrong taps and each find's time.
//!
//! No `content` is needed; or the grids as La Promo's `generate` builds them, `{size, top, bottom,
//! diffs: [{at, kind}]}`, each item `{e, rot, flip}`.

use crate::game::{Game, Moved, Step, playing, refuse};
use crate::quiz;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LATE_MS: i64 = 1_500; // a tap sent as the clock ran out still counts if it comes this soon after
const FAST_TAP_MS: i64 = 150; // a change tapped this soon after the last is flagged for review (`timing`)
const FAST_TAPS: usize = 3; // ... when it happens this many times in a game

/// The emoji a grid is made of.
const POOL: &str = "🍎🍌🍇🍉🍓🍒🍍🥕🌽🍄🌵🌻🌙⭐⚡🔥💧🎈🎁🎲🎸🚗🚲🚀⚓🔑🔔📚⏰💡🐶🐱🐭🐰🦊🐻🐼🐸🐵🐔🐧🐢🐙🦋🐝🐞🍕🍩⚽🏀🎩👑💎🌈🐟🐌🦒🐘👟🔨";

/// The same object in other colours.
const FAMILIES: [&[&str]; 5] = [
    &["❤️", "🧡", "💛", "💚", "💙", "💜"],
    &["🔴", "🟠", "🟡", "🟢", "🔵", "🟣"],
    &["🟥", "🟧", "🟨", "🟩", "🟦", "🟪"],
    &["📕", "📗", "📘", "📙"],
    &["🍎", "🍏"],
];

/// Clearly not symmetric: a turn or a mirror shows.
const TURNABLE: &str = "🚗🚀🐟🐌🔑🎸🍌🦒🐘👟🔨🐢🐧🦊🐔🐰🌵🍄⏰🔔⚓🚲";
const FLIPPABLE: &str = "🚗🐟🐌🦒🐘👟🔨🐢🦊🐔🚲🎸";

/// Hard mode: near-identical sets.
const SIMILAR: [&[&str]; 7] = [
    &["😀", "😃", "😄", "😁", "😆", "😊", "🙂", "😉"],
    &["🕐", "🕑", "🕒", "🕓", "🕔", "🕕", "🕖", "🕗"],
    &["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"],
    &["😺", "😸", "😹", "😻", "😼", "😽"],
    &["🌲", "🌳", "🌴", "🎄"],
    &["🙈", "🙉", "🙊", "🐵"],
    &["🐶", "🐺", "🦊", "🐱", "🐯", "🦁"],
];

const EXAMPLES: [(&str, &str); 4] = [
    ("swap", "a different emoji"),
    ("missing", "a missing emoji"),
    ("rotate", "a turned or mirrored emoji"),
    ("recolour", "a new colour"),
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock in seconds.
    pub time_limit_s: i64,
    /// Cells a side.
    pub size: usize,
    /// Changes to find (never more than half the cells).
    pub diffs: usize,
    pub missing: bool,
    pub rotated: bool,
    pub recoloured: bool,
    /// Look-alike emoji: faces, clocks, moons.
    pub hard: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 60,
            size: 6,
            diffs: 5,
            missing: true,
            rotated: true,
            recoloured: true,
            hard: false,
        }
    }
}

/// A cell: an emoji ("" when missing), turned by `rot` degrees and perhaps mirrored.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub e: String,
    pub rot: i64,
    pub flip: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Diff {
    pub at: usize,
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub size: usize,
    pub top: Vec<Item>,
    pub bottom: Vec<Item>,
    pub diffs: Vec<Diff>,
    pub time_limit_s: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The changes found, as cells in the order found.
    pub found: Vec<usize>,
    pub wrong: usize,
    /// The clock at each find.
    pub at_ms: Vec<i64>,
    /// The clock when the last change was found.
    pub end_ms: Option<i64>,
    pub finished: bool,
    /// `all` or `time`.
    pub end: Option<String>,
}

fn item(e: &str, rot: i64, flip: bool) -> Item {
    Item {
        e: e.into(),
        rot,
        flip,
    }
}

fn chars(text: &str) -> Vec<String> {
    text.chars().map(String::from).collect()
}

/// `top` and `bottom` (`n` × `n` items each) and the `diffs`.
fn make_grids(
    rng: &mut Rng,
    n: usize,
    diffs: usize,
    kinds: &[&str],
    hard: bool,
) -> (Vec<Item>, Vec<Item>, Vec<Diff>) {
    let cells = n * n;
    let groups: Vec<&[&str]> = if hard {
        rng.sample(&SIMILAR, 3)
    } else {
        vec![]
    };
    let pool: Vec<String> = if hard {
        groups
            .iter()
            .flat_map(|g| g.iter().map(|s| s.to_string()))
            .collect()
    } else {
        chars(POOL)
    };
    let (turnable, flippable) = (chars(TURNABLE), chars(FLIPPABLE));
    let mut top: Vec<Item> = vec![];
    for i in 0..cells {
        let mut e = rng.pick(&pool).clone();
        for _ in 0..8 {
            let left = if i % n != 0 {
                top[i - 1].e.as_str()
            } else {
                ""
            };
            let up = if i >= n { top[i - n].e.as_str() } else { "" };
            if e != left && e != up {
                break;
            }
            e = rng.pick(&pool).clone();
        }
        top.push(item(&e, 0, false));
    }
    // Decoys: colour-family and turnable emoji elsewhere too, so the ones that change don't show.
    let decoy = if hard { 0.1 } else { 0.06 };
    for slot in top.iter_mut() {
        if kinds.contains(&"recolour") && rng.unit() < decoy {
            let family = *rng.pick(&FAMILIES);
            *slot = item(rng.pick(family), 0, false);
        } else if kinds.contains(&"rotate") && rng.unit() < decoy {
            *slot = item(rng.pick(&turnable), 0, false);
        }
    }
    let mut bottom = top.clone();
    let count = diffs.min(cells / 2).max(1);
    let all: Vec<usize> = (0..cells).collect();
    let spots = rng.sample(&all, count);
    let kinds: Vec<&str> = if kinds.is_empty() {
        vec!["swap"]
    } else {
        kinds.to_vec()
    };
    let mut found = vec![];
    for (k, &at) in spots.iter().enumerate() {
        // Cycle through the kinds so each one switched on shows up.
        let kind = if k < kinds.len() {
            kinds[(k + rng.below(kinds.len())) % kinds.len()]
        } else {
            *rng.pick(&kinds)
        };
        let orig = top[at].e.clone();
        match kind {
            "missing" => bottom[at] = item("", 0, false),
            "rotate" => {
                if !turnable.contains(&orig) {
                    top[at] = item(rng.pick(&turnable), 0, false);
                }
                let e = top[at].e.clone();
                bottom[at] = if flippable.contains(&e) && rng.unit() < 0.4 {
                    item(&e, 0, true)
                } else {
                    item(&e, *rng.pick(&[90, 180, 270]), false)
                };
            }
            "recolour" => {
                let family: &[&str] = match FAMILIES.iter().find(|f| f.contains(&orig.as_str())) {
                    Some(f) => f,
                    None => {
                        let f = *rng.pick(&FAMILIES);
                        top[at] = item(rng.pick(f), 0, false);
                        f
                    }
                };
                let others: Vec<&&str> = family.iter().filter(|x| **x != top[at].e).collect();
                bottom[at] = item(rng.pick(&others), 0, false);
            }
            _ => {
                let group = if hard {
                    groups.iter().find(|g| g.contains(&orig.as_str()))
                } else {
                    None
                };
                let from: Vec<String> = match group {
                    Some(g) => g.iter().map(|s| s.to_string()).collect(),
                    None => pool.clone(),
                };
                let others: Vec<&String> = from.iter().filter(|x| **x != orig).collect();
                bottom[at] = item(rng.pick(&others), 0, false);
            }
        }
        found.push(Diff {
            at,
            kind: kind.into(),
        });
    }
    (top, bottom, found)
}

pub struct SpotDifference;

impl Game for SpotDifference {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(4..=8).contains(&s.size)
            || !(1..=12).contains(&s.diffs)
        {
            return Err("time_limit_s is 10 to 900, size 4 to 8, diffs 1 to 12".into());
        }
        let p = if content.get("top").is_some() {
            let mut p: Puzzle = serde_json::from_value(json!({
                "size": content["size"], "top": content["top"], "bottom": content["bottom"],
                "diffs": content["diffs"], "time_limit_s": s.time_limit_s,
            }))
            .map_err(|e| format!("bad `content`: {e}"))?;
            p.time_limit_s = s.time_limit_s;
            p
        } else {
            let kinds: Vec<&str> = std::iter::once("swap")
                .chain(s.missing.then_some("missing"))
                .chain(s.rotated.then_some("rotate"))
                .chain(s.recoloured.then_some("recolour"))
                .collect();
            let (top, bottom, diffs) =
                make_grids(&mut Rng::new(seed), s.size, s.diffs, &kinds, s.hard);
            Puzzle {
                size: s.size,
                top,
                bottom,
                diffs,
                time_limit_s: s.time_limit_s,
            }
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: two grids of size × size items and changes inside them".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let cells = p.size * p.size;
        (1..=64).contains(&p.size)
            && p.top.len() == cells
            && p.bottom.len() == cells
            && p.diffs.iter().all(|d| d.at < cells)
            && p.time_limit_s > 0
            && state.is_none_or(|s| {
                s.found.iter().all(|&c| c < cells) && s.at_ms.len() == s.found.len()
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            found: vec![],
            wrong: 0,
            at_ms: vec![],
            end_ms: None,
            finished: false,
            end: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"size": p.size, "top": p.top, "bottom": p.bottom, "total": p.diffs.len(),
               "found": s.found, "wrong": s.wrong, "finished": s.finished})
    }

    /// `{tap: cell}` on the copy. A change not found yet is found; anything else is a wrong tap (a
    /// change found already changes nothing: `again`). A tap after the clock and 1.5 s isn't
    /// counted: the game is over (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(tap(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found.len(), "total": p.diffs.len(), "wrong": s.wrong, "end": s.end,
               "end_ms": s.end_ms, "at_ms": s.at_ms})
    }

    /// After the end: every change, found or missed.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        json!({"diffs": p.diffs.iter().map(|d| json!({"at": d.at, "kind": d.kind,
                          "found": s.found.contains(&d.at)})).collect::<Vec<_>>(),
               "found": s.found.len(), "total": p.diffs.len(), "wrong": s.wrong,
               "examples": EXAMPLES.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()})
    }

    /// Finds under 150 ms after the last, three times in a game: faster than anyone taps
    /// (`min_time_ms` is 0).
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let gaps = s.map_or(0, |s| {
            let mut last = 0;
            let mut quick = 0;
            for &t in &s.at_ms {
                quick += usize::from(t - last < FAST_TAP_MS);
                last = t;
            }
            quick
        });
        let fast = if gaps < FAST_TAPS {
            json!({})
        } else {
            json!({"quick_taps": format!("{gaps} finds under {FAST_TAP_MS} ms after the last")})
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    /// A change that doesn't show in the copy (bad grids: build the day again).
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        let real = p.top.iter().zip(&p.bottom).filter(|(a, b)| a != b).count();
        Some(if real == p.diffs.len() {
            vec![]
        } else {
            vec![quiz::warn(
                "diffs_off",
                "A change doesn't show in the copy: build the day again.",
            )]
        })
    }
}

fn tap(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let limit_ms = p.time_limit_s * 1000;
    let cells = (p.size * p.size) as i64;
    let cell = quiz::is_int(mv.get("tap"), 0, cells - 1)
        .ok_or_else(|| refuse("invalid_move", "Tap one of the copy's cells."))?
        as usize;
    if elapsed_ms > limit_ms + LATE_MS {
        let over = State {
            finished: true,
            end: Some("time".into()),
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    if s.found.contains(&cell) {
        let said = json!({"result": "again", "cell": cell, "found": s.found.len(),
                          "wrong": s.wrong});
        return Ok(Step {
            state: s.clone(),
            answer: said,
            finished: false,
            pause_ms: 0,
        });
    }
    let mut new = s.clone();
    let mut said = match p.diffs.iter().find(|d| d.at == cell) {
        Some(d) => {
            new.found.push(cell);
            new.at_ms.push(elapsed_ms);
            if new.found.len() == p.diffs.len() {
                new.finished = true;
                new.end = Some("all".into());
                new.end_ms = Some(elapsed_ms);
            }
            json!({"result": "hit", "cell": cell, "kind": d.kind})
        }
        None => {
            new.wrong += 1;
            json!({"result": "wrong", "cell": cell})
        }
    };
    if !new.finished && elapsed_ms >= limit_ms {
        new.finished = true;
        new.end = Some("time".into());
    }
    said["found"] = json!(new.found.len());
    said["wrong"] = json!(new.wrong);
    if new.finished {
        said["end"] = json!(new.end);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
