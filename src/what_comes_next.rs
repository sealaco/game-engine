//! What Comes Next: find the rule in a 3 × 3 matrix of figures, then complete it or (the game's
//! twist) spot the figure that breaks it. A step game: one puzzle at a time, each answer timed from
//! when the puzzle was served; the rule shows after the answer, off the clock, until `next`. The
//! same rules as La Promo's `apps/api/app/games/what_comes_next/{game,matrix}.py`
//! (tests/contract/what_comes_next.rs checks them against it). Points (a right answer's share by
//! the time left, a wrong one's cost) are the caller's.
//!
//! No `content`: the matrices are made from the seed. A figure is its features (count, size,
//! shape, colour, fill and direction `rot`), each a small whole number; the rules' sentences are
//! the matrices' own text, as La Promo keeps them in its content.

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ATTRS: [&str; 6] = ["count", "size", "shape", "colour", "fill", "rot"];
const SHAPE_NAMES: [&str; 8] = [
    "circle",
    "triangle",
    "square",
    "pentagon",
    "hexagon",
    "star",
    "arrow",
    "half-disc",
];
const COLOUR_NAMES: [&str; 5] = ["lime", "cyan", "pink", "amber", "violet"];
const SIZE_NAMES: [&str; 3] = ["small", "medium", "large"];
const FILL_NAMES: [&str; 3] = ["solid", "outline", "faint"];
const ROT_NAMES: [&str; 4] = ["up", "right", "down", "left"];
/// The shapes whose four quarter turns all look different.
const TURNABLE: [i64; 3] = [1, 6, 7];
const LABEL: [&str; 6] = [
    "Number of shapes",
    "Size",
    "Shape",
    "Colour",
    "Fill",
    "Direction",
];
const ATTEMPTS: usize = 50; // tries at a puzzle before the plain one
const INTRUDER_TRIES: usize = 30; // tries at an intruder before the rule picks another feature

const BETWEEN_MAX_MS: i64 = 15_000; // an answer and its rule show off the clock, up to this long, until "next"
const LATE_MS: i64 = 1_500; // an answer sent as a puzzle's time ran out still counts if it comes this soon
const FAST_MS: i64 = 800; // an answer quicker than this is flagged (`timing`): no one reads a matrix that fast
const EARLY_TIMEOUT_MS: i64 = 1_000; // a time out may come this much before the puzzle's time is up

fn domain(a: usize) -> &'static [i64] {
    match a {
        0 => &[1, 2, 3, 4],
        1 | 4 => &[0, 1, 2],
        2 => &[0, 1, 2, 3, 4, 5],
        3 => &[0, 1, 2, 3, 4],
        _ => &[0, 1, 2, 3],
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: the game is over a little after it.
    pub time_limit_s: i64,
    /// Puzzles in one game.
    pub rounds: usize,
    /// Seconds for one puzzle.
    pub round_s: i64,
    /// Features that change along the rows.
    pub rules: usize,
    /// Figures to pick from.
    pub options: usize,
    /// Share of the puzzles that are spot the intruder.
    pub intruder_pct: usize,
    /// The rule, after each answer.
    pub show_rule: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 300,
            rounds: 8,
            round_s: 40,
            rules: 2,
            options: 6,
            intruder_pct: 25,
            show_rule: true,
        }
    }
}

impl Settings {
    /// Puzzles of the game that are spot the intruder (the first is never one).
    pub fn intruder_rounds(&self) -> usize {
        (self.rounds - 1).min((self.rounds * self.intruder_pct * 2 + 100) / 200)
    }
}

/// A figure: its features, each a small whole number.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Fig {
    pub count: i64,
    pub size: i64,
    pub shape: i64,
    pub colour: i64,
    pub fill: i64,
    pub rot: i64,
}

impl Fig {
    fn get(&self, a: usize) -> i64 {
        [
            self.count,
            self.size,
            self.shape,
            self.colour,
            self.fill,
            self.rot,
        ][a]
    }

    fn set(&mut self, a: usize, v: i64) {
        match a {
            0 => self.count = v,
            1 => self.size = v,
            2 => self.shape = v,
            3 => self.colour = v,
            4 => self.fill = v,
            _ => self.rot = v,
        }
    }
}

pub type Grid = [[i64; 3]; 3];
pub type Figs = [[Fig; 3]; 3];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RuleText {
    pub attr: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
}

/// What the intruder gets wrong: the feature, its right value and the value it shows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fix {
    pub attr: String,
    pub was: i64,
    pub now: i64,
}

/// A puzzle as La Promo's content keeps it: `complete` (the last figure is missing: `options` and
/// the `answer` among them) or `intruder` (the figure at `cell` breaks the rule: `fix`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Matrix {
    pub kind: String,
    pub grid: Figs,
    pub rules: Vec<RuleText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Fig>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub puzzles: Vec<Matrix>,
    pub round_s: i64,
    pub show_rule: bool,
    pub time_limit_s: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub index: usize,
    /// `right`, `wrong` or `timeout`.
    pub outcome: String,
    /// The option or cell picked (none for a time out).
    pub choice: Option<i64>,
    /// Milliseconds from the puzzle's serving to its answer (at most its time).
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The puzzle on screen, or just answered.
    pub at: usize,
    /// `ask`, or `reveal` (answered, waiting for `next`).
    pub phase: String,
    /// The clock when the puzzle was served.
    pub shown_ms: i64,
    pub answered_ms: Option<i64>,
    pub log: Vec<Entry>,
    pub finished: bool,
    /// `done` or `time`.
    pub end: Option<String>,
}

// ------------------------------------------------------------------ the rules

/// Whether a 3 × 3 grid of one feature follows a row rule: every row constant, every row stepping
/// by the same step, or every row holding the same three values.
pub fn row_rule_holds(g: &Grid, cyclic: bool) -> bool {
    if g.iter().all(|r| r[0] == r[1] && r[1] == r[2]) {
        return true;
    }
    let md = |x: i64| if cyclic { x.rem_euclid(4) } else { x };
    let step = md(g[0][1] - g[0][0]);
    if step != 0
        && g.iter()
            .all(|r| md(r[1] - r[0]) == step && md(r[2] - r[1]) == step)
    {
        return true;
    }
    let sorted = |r: &[i64; 3]| {
        let mut v = *r;
        v.sort_unstable();
        v
    };
    let first = sorted(&g[0]);
    g.iter()
        .all(|r| r[0] != r[1] && r[0] != r[2] && r[1] != r[2] && sorted(r) == first)
}

fn attr_grid(grid: &Figs, a: usize) -> Grid {
    std::array::from_fn(|r| std::array::from_fn(|c| grid[r][c].get(a)))
}

/// Whether every feature follows a row rule with `last` in the bottom-right place.
pub fn fig_consistent(grid: &Figs, last: &Fig) -> bool {
    (0..6).all(|a| {
        let mut g = attr_grid(grid, a);
        g[2][2] = last.get(a);
        row_rule_holds(&g, a == 5)
    })
}

/// The cells (0..9, as bits) of a feature's grid that some other value in their place would make
/// follow a row rule.
pub fn fixers(grid: &Grid, a: usize) -> u16 {
    let dom: Vec<i64> = if a == 2 {
        let mut d = domain(2).to_vec();
        d.extend([6, 7]);
        d
    } else {
        domain(a).to_vec()
    };
    let mut g = *grid;
    let mut out = 0u16;
    for k in 0..9 {
        let (r, c) = (k / 3, k % 3);
        let held = g[r][c];
        for &v in &dom {
            if v == held {
                continue;
            }
            g[r][c] = v;
            if row_rule_holds(&g, a == 5) {
                out |= 1 << k;
            }
            g[r][c] = held;
        }
    }
    out
}

// ------------------------------------------------------------------ making matrices

fn ri(rng: &mut Rng, n: usize) -> usize {
    rng.below(n)
}

fn prog_grid(rng: &mut Rng, a: usize) -> Option<(Grid, String)> {
    let step: i64 = if rng.unit() < 0.5 { 1 } else { -1 };
    if a == 5 {
        let g = std::array::from_fn(|_| {
            let base = ri(rng, 4) as i64;
            std::array::from_fn(|c| (base + step * c as i64).rem_euclid(4))
        });
        let way = if step > 0 {
            "clockwise"
        } else {
            "anticlockwise"
        };
        return Some((
            g,
            format!("Direction: turns a quarter turn {way} at each step"),
        ));
    }
    let dom: &[i64] = if a == 2 { &[1, 2, 3, 4] } else { domain(a) };
    let bases: Vec<i64> = dom
        .iter()
        .copied()
        .filter(|b| dom.contains(&(b + 2 * step)))
        .collect();
    if bases.is_empty() {
        return None;
    }
    let g = std::array::from_fn(|_| {
        let b = *rng.pick(&bases);
        [b, b + step, b + 2 * step]
    });
    let text = match a {
        0 => format!(
            "Number of shapes: {} at each step",
            if step > 0 { "one more" } else { "one fewer" }
        ),
        1 => format!(
            "Size: {} at each step",
            if step > 0 { "grows" } else { "shrinks" }
        ),
        2 => format!(
            "Shape: {} at each step",
            if step > 0 {
                "one more side"
            } else {
                "one side fewer"
            }
        ),
        _ => format!("{}: steps along", LABEL[a]),
    };
    Some((g, text))
}

fn dist_grid(rng: &mut Rng, a: usize, dom: &[i64], shift: usize) -> (Grid, String) {
    let mut vals = dom.to_vec();
    rng.shuffle(&mut vals);
    let g = std::array::from_fn(|r| std::array::from_fn(|c| vals[(c + r * shift) % 3]));
    (
        g,
        format!("{}: each row has one of each of the same three", LABEL[a]),
    )
}

fn fixed(rng: &mut Rng, a: usize, rot_rule: bool) -> i64 {
    match a {
        5 => 0,
        2 if rot_rule => *rng.pick(&TURNABLE),
        _ => *rng.pick(domain(a)),
    }
}

struct Complete {
    grid: Figs,
    answer: usize,
    options: Vec<Fig>,
    rules: Vec<RuleText>,
}

fn try_complete(rng: &mut Rng, rules: usize, n_options: usize) -> Option<Complete> {
    let k = rules.clamp(1, 3);
    let mut all: Vec<usize> = (0..6).collect();
    rng.shuffle(&mut all);
    let mut chosen: Vec<usize> = all[..k].to_vec();
    if chosen.contains(&5) && chosen.contains(&2) {
        chosen.retain(|&a| a != 2);
    }
    while chosen.len() < k {
        let open: Vec<usize> = (0..6)
            .filter(|a| !chosen.contains(a) && *a != 2 && *a != 5)
            .collect();
        chosen.push(*rng.pick(&open));
    }
    let rot_rule = chosen.contains(&5);
    let mut grids: [Grid; 6] = [[[0; 3]; 3]; 6];
    let mut texts = vec![];
    let mut shift = if rng.unit() < 0.5 { 1 } else { 2 };
    for a in 0..6 {
        if chosen.contains(&a) {
            let can_prog = [0, 1, 5, 2].contains(&a);
            let use_prog = can_prog && rng.unit() < 0.55;
            let dom: &[i64] = if a == 2 && rot_rule {
                &TURNABLE
            } else {
                domain(a)
            };
            let made = if use_prog {
                prog_grid(rng, a)
            } else {
                Some(dist_grid(rng, a, dom, shift))
            };
            if !use_prog {
                shift = 3 - shift;
            }
            let (g, text) = made?;
            grids[a] = g;
            texts.push(RuleText {
                attr: ATTRS[a].into(),
                kind: if use_prog { "prog" } else { "dist" }.into(),
                text,
            });
        } else {
            let v = fixed(rng, a, rot_rule);
            grids[a] = [[v; 3]; 3];
        }
    }
    let grid: Figs = std::array::from_fn(|r| {
        std::array::from_fn(|c| Fig {
            count: grids[0][r][c],
            size: grids[1][r][c],
            shape: grids[2][r][c],
            colour: grids[3][r][c],
            fill: grids[4][r][c],
            rot: grids[5][r][c],
        })
    });
    let correct = grid[2][2];
    if !fig_consistent(&grid, &correct) {
        return None;
    }
    let n_opt = n_options.clamp(3, 8);
    let bits = (0..).find(|b| (1usize << b) >= n_opt).unwrap();
    let flat: Vec<&Fig> = grid.iter().flatten().collect();
    let turnable =
        TURNABLE.contains(&correct.shape) && flat.iter().all(|f| TURNABLE.contains(&f.shape));
    let mut pool = chosen.clone();
    rng.shuffle(&mut pool);
    let mut rest: Vec<usize> = (0..6)
        .filter(|a| !chosen.contains(a) && (*a != 5 || turnable))
        .collect();
    rng.shuffle(&mut rest);
    pool.extend(rest);
    let change = &pool[..bits];
    let mut alt = vec![];
    for &a in change {
        let dom: &[i64] = if a == 2 && turnable {
            &TURNABLE
        } else {
            domain(a)
        };
        let cands: Vec<i64> = dom
            .iter()
            .copied()
            .filter(|&v| v != correct.get(a))
            .collect();
        let near: Vec<i64> = cands
            .iter()
            .copied()
            .filter(|&v| flat.iter().any(|f| f.get(a) == v))
            .collect();
        alt.push(*rng.pick(if near.is_empty() { &cands } else { &near }));
    }
    let mut masks: Vec<usize> = (1..1usize << bits).collect();
    rng.shuffle(&mut masks);
    masks.truncate(n_opt - 1);
    let wrong: Vec<Fig> = masks
        .iter()
        .map(|&m| {
            let mut fig = correct;
            for (i, &a) in change.iter().enumerate() {
                if m & (1 << i) != 0 {
                    fig.set(a, alt[i]);
                }
            }
            fig
        })
        .collect();
    if wrong.iter().any(|f| fig_consistent(&grid, f)) {
        return None;
    }
    let answer = ri(rng, n_opt);
    let mut options = wrong;
    options.insert(answer, correct);
    Some(Complete {
        grid,
        answer,
        options,
        rules: texts,
    })
}

/// An always-valid puzzle: the count steps up along every row, everything else is fixed.
fn plain_complete(n_options: usize) -> Complete {
    let grid: Figs = std::array::from_fn(|_| {
        std::array::from_fn(|c| Fig {
            count: c as i64 + 1,
            size: 1,
            shape: 0,
            colour: 0,
            fill: 0,
            rot: 0,
        })
    });
    let correct = grid[2][2];
    let mut options = vec![correct];
    options.extend([2, 1, 4].map(|count| Fig { count, ..correct }));
    options.truncate(n_options.clamp(3, 4));
    Complete {
        grid,
        answer: 0,
        options,
        rules: vec![RuleText {
            attr: "count".into(),
            kind: "prog".into(),
            text: "Number of shapes: one more at each step".into(),
        }],
    }
}

/// A puzzle where the last figure is missing: the options are balanced (each changed feature is
/// wrong in half of them) and exactly one makes every feature follow a row rule.
pub fn make_complete(rng: &mut Rng, rules: usize, n_options: usize) -> Matrix {
    let found = (0..ATTEMPTS)
        .find_map(|_| try_complete(rng, rules, n_options))
        .unwrap_or_else(|| plain_complete(n_options));
    Matrix {
        kind: "complete".into(),
        grid: found.grid,
        rules: found.rules,
        answer: Some(found.answer),
        options: Some(found.options),
        cell: None,
        fix: None,
    }
}

/// A full matrix with one figure that breaks one feature's rule, and only that figure's change
/// could mend it (a row of the same three with a repeat could be mended in two places: refused).
pub fn make_intruder(rng: &mut Rng, rules: usize) -> Matrix {
    for _ in 0..ATTEMPTS {
        let Some(base) = try_complete(rng, rules, 3) else {
            continue;
        };
        let grid = base.grid;
        let flat: Vec<&Fig> = grid.iter().flatten().collect();
        let turnable = flat.iter().all(|f| TURNABLE.contains(&f.shape));
        let cell = ri(rng, 9);
        let features: Vec<usize> = (0..6).filter(|&a| a != 5 || turnable).collect();
        for _ in 0..INTRUDER_TRIES {
            let a = *rng.pick(&features);
            let (r, c) = (cell / 3, cell % 3);
            let was = grid[r][c].get(a);
            let mut dom = domain(a).to_vec();
            if a == 2 {
                dom.extend([6, 7]);
                if flat.iter().any(|f| f.rot != 0) {
                    dom = TURNABLE.to_vec();
                }
            }
            let values: Vec<i64> = dom.into_iter().filter(|&v| v != was).collect();
            if values.is_empty() {
                continue;
            }
            let v = *rng.pick(&values);
            let mut g = attr_grid(&grid, a);
            g[r][c] = v;
            if row_rule_holds(&g, a == 5) || fixers(&g, a) != 1 << cell {
                continue;
            }
            let mut shown = grid;
            shown[r][c].set(a, v);
            return Matrix {
                kind: "intruder".into(),
                grid: shown,
                rules: base.rules,
                answer: None,
                options: None,
                cell: Some(cell),
                fix: Some(Fix {
                    attr: ATTRS[a].into(),
                    was,
                    now: v,
                }),
            };
        }
    }
    // plain: the count steps up along every row, the centre figure has the wrong count
    let plain = plain_complete(3);
    let mut shown = plain.grid;
    shown[1][1].count = 4;
    Matrix {
        kind: "intruder".into(),
        grid: shown,
        rules: plain.rules,
        answer: None,
        options: None,
        cell: Some(4),
        fix: Some(Fix {
            attr: "count".into(),
            was: 2,
            now: 4,
        }),
    }
}

fn value_name(a: &str, v: i64) -> String {
    let names: &[&str] = match a {
        "size" => &SIZE_NAMES,
        "shape" => &SHAPE_NAMES,
        "colour" => &COLOUR_NAMES,
        "fill" => &FILL_NAMES,
        "rot" => &ROT_NAMES,
        _ => return v.to_string(),
    };
    names.get(v as usize).map_or(v.to_string(), |n| (*n).into())
}

/// "Colour should be pink, not lime": what the intruder gets wrong.
pub fn fix_text(fix: &Fix) -> String {
    let label = ATTRS
        .iter()
        .position(|a| *a == fix.attr)
        .map_or("", |i| LABEL[i]);
    format!(
        "{label} should be {}, not {}",
        value_name(&fix.attr, fix.was),
        value_name(&fix.attr, fix.now)
    )
}

// ------------------------------------------------------------------ play

fn flat(grid: &Figs) -> Vec<Fig> {
    grid.iter().flatten().copied().collect()
}

/// The puzzle on screen, without its answer.
fn served(p: &Puzzle, s: &State) -> Value {
    let m = &p.puzzles[s.at];
    let mut grid: Vec<Value> = flat(&m.grid).iter().map(|f| json!(f)).collect();
    let mut out = json!({"index": s.at, "kind": m.kind, "round_ms": p.round_s * 1000,
                         "shown_ms": s.shown_ms});
    if m.kind == "complete" {
        grid[8] = Value::Null;
        out["options"] = json!(m.options);
    }
    out["grid"] = json!(grid);
    out
}

/// An answer's outcome and, once given, what the puzzle was.
fn verdict(p: &Puzzle, e: &Entry) -> Value {
    let m = &p.puzzles[e.index];
    let mut out =
        json!({"index": e.index, "kind": m.kind, "outcome": e.outcome, "choice": e.choice});
    if m.kind == "complete" {
        let answer = m.answer.unwrap_or(0);
        out["answer"] = json!(answer);
        out["figure"] = json!(m.options.as_ref().map(|o| o[answer]));
    } else {
        out["answer"] = json!(m.cell);
    }
    if p.show_rule {
        out["rules"] = json!(m.rules.iter().map(|r| &r.text).collect::<Vec<_>>());
        if m.kind == "intruder" {
            out["fix"] = json!(m.fix.as_ref().map(fix_text));
        }
    }
    out
}

pub struct WhatComesNext;

impl Game for WhatComesNext {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(3..=30).contains(&s.rounds)
            || !(5..=120).contains(&s.round_s)
            || !(1..=3).contains(&s.rules)
            || !(3..=8).contains(&s.options)
            || s.intruder_pct > 100
        {
            return Err("time_limit_s is 10 to 900, rounds 3 to 30, round_s 5 to 120, rules 1 to 3, options 3 to 8, intruder_pct 0 to 100".into());
        }
        let mut rng = Rng::new(seed);
        let mut spots: Vec<usize> = (1..s.rounds).collect();
        rng.shuffle(&mut spots);
        spots.truncate(s.intruder_rounds());
        let puzzles = (0..s.rounds)
            .map(|r| {
                if spots.contains(&r) {
                    make_intruder(&mut rng, s.rules)
                } else {
                    make_complete(&mut rng, s.rules, s.options)
                }
            })
            .collect();
        Ok(Puzzle {
            puzzles,
            round_s: s.round_s,
            show_rule: s.show_rule,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.puzzles.is_empty()
            && p.round_s > 0
            && p.puzzles.iter().all(|m| match m.kind.as_str() {
                "complete" => m
                    .options
                    .as_ref()
                    .is_some_and(|o| o.len() >= 2 && m.answer.is_some_and(|a| a < o.len())),
                "intruder" => m.cell.is_some_and(|c| c < 9) && m.fix.is_some(),
                _ => false,
            })
            && state.is_none_or(|s| {
                s.at < p.puzzles.len()
                    && (s.phase == "ask" || s.phase == "reveal")
                    && s.log.iter().all(|e| e.index < p.puzzles.len())
                    && (s.phase == "ask" || s.log.last().is_some_and(|e| e.index == s.at))
            })
    }

    /// The first puzzle is on screen as the game opens (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            phase: "ask".into(),
            shown_ms: 0,
            answered_ms: None,
            log: vec![],
            finished: false,
            end: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let asking = s.phase == "ask" && !s.finished;
        let showing = s.phase == "reveal" && !s.finished;
        json!({"rounds": p.puzzles.len(), "at": s.at,
               "puzzle": if asking { served(p, s) } else { Value::Null },
               "verdict": if showing { s.log.last().map(|e| verdict(p, e)).unwrap_or(Value::Null) } else { Value::Null },
               "history": s.log.iter().map(|e| json!({"index": e.index, "outcome": e.outcome})).collect::<Vec<_>>(),
               "finished": s.finished, "end": s.end})
    }

    /// `{index, choice: k}` picks option `k` of a complete puzzle, `{index, cell: c}` taps cell
    /// `c` of an intruder puzzle, and either with null is the time out (the puzzle's time must be
    /// up). `{type: "next"}` serves the next puzzle after an answer, the time its answer showed
    /// coming off the clock (`pause_ms`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    /// The puzzles right and each answer: its outcome, what was picked and milliseconds.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"rounds": p.puzzles.len(),
               "right": s.log.iter().filter(|e| e.outcome == "right").count(),
               "log": s.log.iter().map(|e| json!({"index": e.index, "outcome": e.outcome,
                   "choice": e.choice, "ms": e.ms})).collect::<Vec<_>>(),
               "end": s.end})
    }

    /// The puzzles the player reached, whole, with their rules and what was picked.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let seen = p.puzzles.len().min(s.at + 1);
        let out: Vec<Value> = p.puzzles[..seen]
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let done = s.log.iter().find(|e| e.index == i);
                let mut item = json!({"kind": m.kind, "grid": flat(&m.grid),
                    "rules": m.rules.iter().map(|r| &r.text).collect::<Vec<_>>(),
                    "outcome": done.map(|e| e.outcome.clone()), "choice": done.and_then(|e| e.choice)});
                if m.kind == "complete" {
                    item["answer"] = json!(m.answer);
                    item["options"] = json!(m.options);
                } else {
                    item["answer"] = json!(m.cell);
                    item["fix"] = json!(m.fix.as_ref().map(fix_text));
                }
                item
            })
            .collect();
        json!({"puzzles": out})
    }

    /// No floor. `fast_play`: an answer (not a time out) under 800 ms.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let quick = s.map_or(0, |s| {
            s.log
                .iter()
                .filter(|e| e.outcome != "timeout" && e.ms < FAST_MS)
                .count()
        });
        let fast = if quick > 0 {
            json!({"quick_answers": format!("{quick} in under {FAST_MS} ms")})
        } else {
            json!({})
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("next") {
        return next(p, s, elapsed_ms);
    }
    if s.phase != "ask" {
        return Err(refuse("answered", "Go on to the next puzzle first."));
    }
    let Some(index) = whole(mv.get("index"), 0, 1_000) else {
        return Err(refuse(
            "invalid_move",
            "Say which puzzle you answer, and what you picked.",
        ));
    };
    if index as usize != s.at {
        return Err(refuse("wrong_puzzle", "That isn't the puzzle on screen."));
    }
    let m = &p.puzzles[s.at];
    let (field, top) = if m.kind == "complete" {
        ("choice", m.options.as_ref().map_or(0, Vec::len))
    } else {
        ("cell", 9)
    };
    let Some(picked) = mv.get(field) else {
        return Err(refuse("invalid_move", format!("Answer with a {field}.")));
    };
    let round_ms = p.round_s * 1000;
    let took = (elapsed_ms - s.shown_ms).max(0);
    let (outcome, choice) = if picked.is_null() {
        if took < round_ms - EARLY_TIMEOUT_MS {
            return Err(refuse("time_left", "There's still time: pick an answer."));
        }
        ("timeout", None)
    } else {
        let Some(k) = whole(Some(picked), 0, top as i64 - 1) else {
            return Err(refuse(
                "invalid_answer",
                format!("Pick one of the {top} {field}s."),
            ));
        };
        if took > round_ms + LATE_MS {
            ("timeout", Some(k))
        } else {
            let right = if field == "choice" {
                m.answer.map(|a| a as i64)
            } else {
                m.cell.map(|c| c as i64)
            } == Some(k);
            (if right { "right" } else { "wrong" }, Some(k))
        }
    };
    let entry = Entry {
        index: s.at,
        outcome: outcome.into(),
        choice,
        ms: took.min(round_ms),
    };
    let mut new = s.clone();
    new.log.push(entry.clone());
    new.phase = "reveal".into();
    new.answered_ms = Some(elapsed_ms);
    if s.at + 1 >= p.puzzles.len() {
        new.finished = true;
        new.end = Some("done".into());
    } else if elapsed_ms >= p.time_limit_s * 1000 {
        new.finished = true;
        new.end = Some("time".into());
    }
    let mut answer = verdict(p, &entry);
    answer["end"] = json!(new.end);
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}

/// The `next` move: the answer's wait is over, the next puzzle is served.
fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if s.phase != "reveal" {
        return Err(refuse(
            "puzzle_on_screen",
            "Answer the puzzle on screen first.",
        ));
    }
    let pause = BETWEEN_MAX_MS.min((elapsed_ms - s.answered_ms.unwrap_or(0)).max(0));
    let clock = elapsed_ms - pause;
    let mut new = s.clone();
    if clock >= p.time_limit_s * 1000 {
        new.finished = true;
        new.end = Some("time".into());
        return Ok(Step {
            state: new,
            answer: json!({"end": "time"}),
            finished: true,
            pause_ms: pause,
        });
    }
    new.at += 1;
    new.phase = "ask".into();
    new.shown_ms = clock;
    new.answered_ms = None;
    Ok(Step {
        answer: json!({"puzzle": served(p, &new)}),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's puzzles, from 1: 3 puzzles with one rule, 3 figures to pick from and no intruder, up to 8 with
/// three rules, 8 figures and 40 in 100 of them spot the intruder (La Promo's hard: three rules, 8 figures,
/// 40; its default is 8 puzzles of two rules with 6 figures). The clocks stay La Promo's (300 s, 40 s a puzzle).
pub fn level_settings(level: u32) -> Settings {
    let t = crate::climb(level);
    Settings {
        rounds: 3 + (5.0 * t).round() as usize,
        rules: 1 + (2.999 * t) as usize,
        options: 3 + (5.0 * t).round() as usize,
        intruder_pct: 5 * (8.0 * t).round() as usize,
        ..Settings::default()
    }
}

/// The right answers that clear a game of `rounds`: three in five, rounded up.
pub fn need(rounds: usize) -> usize {
    (rounds * 3).div_ceil(5)
}

/// Stars for a clear with `right` of `rounds` puzzles right (`result.right`, `result.rounds`): 3 for none
/// wrong, a star off for each wrong answer or time out, one at the least.
pub fn stars(rounds: usize, right: usize) -> u8 {
    crate::arrow_escape::stars(rounds.saturating_sub(right))
}

/// Every `what_comes_next.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<WhatComesNext>(
        "what_comes_next",
        name,
        args,
        |level| (level_settings(level), Value::Null),
        |_, p| json!({"need": need(p.puzzles.len()), "time_limit_s": p.time_limit_s}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(
            crate::game::arg(args, "rounds")
                .and_then(|n| Ok(json!(stars(n, crate::game::arg(args, "right")?)))),
        ),
        _ => crate::game::serve::<WhatComesNext>(name, args),
    }
}
