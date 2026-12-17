//! Missing Piece: a 3 × 3 grid of tiles whose shape, colour and count each follow a rule over the
//! rows, the columns or a diagonal; the bottom-right tile is missing: pick it among a few. A step
//! game: each pick is a move; the answer shows off the clock (`pause_ms`) and the next puzzle plays.
//! The same rules as La Promo's `apps/api/app/games/missing_piece/game.py`
//! (tests/contract/missing_piece.rs checks them against it). Points (a right pick's, the speed
//! bonus by the time `ms` of each answer) are the caller's.
//!
//! No `content`: the puzzles are made from the seed.

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SHAPES: [&str; 6] = ["circle", "square", "triangle", "diamond", "star", "hex"];
const COLORS: [&str; 6] = ["lime", "pink", "cyan", "sunny", "lilac", "orange"];
const COUNTS: [i64; 3] = [1, 2, 3];
/// How long the answer shows after a pick, off the clock (the app waits as long).
const REVEAL_RIGHT_MS: i64 = 500;
const REVEAL_WRONG_MS: i64 = 1_200;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Puzzles in a game.
    pub puzzles: usize,
    /// Tiles to pick from.
    pub options: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            puzzles: 8,
            options: 5,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tile {
    pub shape: String,
    pub color: String,
    pub count: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rules {
    pub shape: String,
    pub color: String,
    pub count: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Piece {
    pub rules: Rules,
    /// The eight tiles shown, row by row.
    pub grid: Vec<Tile>,
    pub options: Vec<Tile>,
    /// The option that completes the grid.
    pub answer: usize,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub puzzles: Vec<Piece>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Answered {
    pub index: usize,
    pub choice: usize,
    /// `right` or `wrong`.
    pub result: String,
    /// Milliseconds from the puzzle's serving to the pick.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The puzzle on screen (those before it are answered).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub answers: Vec<Answered>,
    pub finished: bool,
}

// ---------------------------------------------------------------- the puzzles

/// Which of an attribute's three values the cell at row `r`, column `c` takes.
fn rule(name: &str, r: usize, c: usize) -> usize {
    match name {
        "row" => r,
        "col" => c,
        "diag" => (r + c) % 3,
        "anti" => (r + 2 * c) % 3,
        _ => 0, // same
    }
}

/// A puzzle's rules by its place in the day: the first three keep one attribute the same.
fn rules_for(rng: &mut Rng, n: usize) -> [&'static str; 3] {
    let varied: &[&str] = if n < 2 {
        &["row", "col"]
    } else if n < 5 {
        &["row", "col", "diag"]
    } else {
        &["diag", "anti", "row", "col"]
    };
    let still = (n < 3).then(|| rng.below(3));
    let mut out = ["same"; 3];
    for (a, name) in out.iter_mut().enumerate() {
        if still != Some(a) {
            *name = rng.pick(varied);
        }
    }
    out
}

/// Tiles as the value numbers of their three attributes.
type Pick = [usize; 3];

/// `n` different tiles of the puzzle's values close to each other: a tile and others with one or
/// two things changed.
fn options_of(rng: &mut Rng, vals: &[[usize; 3]; 3], n: usize) -> Vec<Pick> {
    let centre: Pick = std::array::from_fn(|a| vals[a][rng.below(3)]);
    let mut options = vec![centre];
    while options.len() < n {
        let mut tile = centre;
        let how_many = if rng.unit() < 0.7 { 1 } else { 2 };
        let changed = rng.sample(&[0usize, 1, 2], how_many);
        for a in changed {
            let others: Vec<usize> = vals[a]
                .iter()
                .copied()
                .filter(|&v| v != centre[a])
                .collect();
            tile[a] = *rng.pick(&others);
        }
        if !options.contains(&tile) {
            options.push(tile);
        }
    }
    rng.shuffle(&mut options);
    options
}

fn tile_of(pick: Pick) -> Tile {
    Tile {
        shape: SHAPES[pick[0]].into(),
        color: COLORS[pick[1]].into(),
        count: COUNTS[pick[2]],
    }
}

/// Puzzle `n` (0-based) of a day: its rules, the 8 tiles shown, the options and the answer's
/// place among them. The options come first and the answer is any one of them, the grid then made
/// to end on it: the options alone never tell which is right.
fn make_piece(rng: &mut Rng, n: usize, option_count: usize) -> Piece {
    let rules = rules_for(rng, n);
    // each attribute's three values, in a random order (indices into SHAPES, COLORS, COUNTS)
    let mut vals = [[0usize; 3]; 3];
    for (a, v) in vals.iter_mut().enumerate() {
        let pool: Vec<usize> = (0..if a == 2 { 3 } else { 6 }).collect();
        v.copy_from_slice(&rng.sample(&pool, 3));
    }
    let options = options_of(rng, &vals, option_count);
    let answer = rng.below(option_count);
    for a in 0..3 {
        // the answer's value goes where the rule reads the bottom-right cell's
        let at = rule(rules[a], 2, 2);
        let was = vals[a]
            .iter()
            .position(|&v| v == options[answer][a])
            .unwrap();
        vals[a].swap(at, was);
    }
    let cells: Vec<Tile> = (0..8)
        .map(|k| {
            let (r, c) = (k / 3, k % 3);
            tile_of(std::array::from_fn(|a| vals[a][rule(rules[a], r, c)]))
        })
        .collect();
    Piece {
        rules: Rules {
            shape: rules[0].into(),
            color: rules[1].into(),
            count: rules[2].into(),
        },
        grid: cells,
        options: options.iter().map(|&p| tile_of(p)).collect(),
        answer,
    }
}

// ---------------------------------------------------------------- play

/// The puzzle on screen: its 8 tiles and the options, never which one is right.
fn puzzle_view(p: &Puzzle, s: &State) -> Value {
    if s.finished || s.at >= p.puzzles.len() {
        return Value::Null;
    }
    let piece = &p.puzzles[s.at];
    json!({"index": s.at, "grid": piece.grid, "options": piece.options, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, a: &Answered) -> Value {
    json!({"index": a.index, "result": a.result, "choice": a.choice,
           "correct_choice": p.puzzles[a.index].answer, "ms": a.ms})
}

pub struct MissingPiece;

impl Game for MissingPiece {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(3..=12).contains(&s.puzzles) || !(3..=6).contains(&s.options) {
            return Err("puzzles is 3 to 12, options 3 to 6".into());
        }
        let mut rng = Rng::new(seed);
        Ok(Puzzle {
            puzzles: (0..s.puzzles)
                .map(|n| make_piece(&mut rng, n, s.options))
                .collect(),
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.puzzles.is_empty()
            && p.puzzles
                .iter()
                .all(|x| x.grid.len() == 8 && x.options.len() >= 2 && x.answer < x.options.len())
            && state.is_none_or(|s| {
                s.at <= p.puzzles.len()
                    && s.answers.iter().all(|a| {
                        a.index < p.puzzles.len() && a.choice < p.puzzles[a.index].options.len()
                    })
            })
    }

    /// The first puzzle, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            answers: vec![],
            finished: false,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let puzzle = puzzle_view(p, s);
        json!({"count": p.puzzles.len(), "position": s.at.min(p.puzzles.len()),
               "puzzle": puzzle,
               "answered": s.answers.iter().map(|a| answered_view(p, a)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|a| a.result == "right").count(),
               "finished": puzzle.is_null()})
    }

    /// A pick `{index: puzzle, choice: option}`. The answer shows off the clock (`pause_ms`) and
    /// the next puzzle comes with it; the last pick ends the game.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(pick(p, s, mv, elapsed_ms))
    }

    /// The picks as they came: puzzle, choice, right or wrong and milliseconds.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"puzzles": p.puzzles.len(),
               "right": s.answers.iter().filter(|a| a.result == "right").count(),
               "answers": s.answers.iter().map(|a| json!({"index": a.index, "choice": a.choice,
                   "result": a.result, "ms": a.ms})).collect::<Vec<_>>()})
    }

    /// Every puzzle of the day: its tiles, options and answer, the pick (null for a puzzle not
    /// reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let out: Vec<Value> = p
            .puzzles
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let done = s.answers.iter().find(|a| a.index == i);
                json!({"index": i, "grid": x.grid, "options": x.options, "correct_choice": x.answer,
                       "choice": done.map(|a| a.choice), "result": done.map(|a| a.result.clone())})
            })
            .collect();
        json!({"puzzles": out})
    }
}

fn pick(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let last = p.puzzles.len() - 1;
    let at = s.at;
    let index = whole(mv.get("index"), 0, last as i64);
    if index != Some(at as i64) {
        return Err(refuse(
            "invalid_move",
            "That puzzle isn't the one on screen.",
        ));
    }
    let piece = &p.puzzles[at];
    let Some(choice) = whole(mv.get("choice"), 0, piece.options.len() as i64 - 1) else {
        return Err(refuse("invalid_move", "Pick one of the tiles."));
    };
    let choice = choice as usize;
    let t = (elapsed_ms - s.shown_ms).max(0);
    let right = choice == piece.answer;
    let entry = Answered {
        index: at,
        choice,
        result: if right { "right" } else { "wrong" }.into(),
        ms: t,
    };
    let finished = at >= last;
    let pause = if finished {
        0
    } else if right {
        REVEAL_RIGHT_MS
    } else {
        REVEAL_WRONG_MS
    };
    let mut new = s.clone();
    new.at = at + 1;
    // the pause is taken off the clock by the caller: the next puzzle's time starts as it shows
    new.shown_ms = elapsed_ms;
    new.answers.push(entry.clone());
    new.finished = finished;
    let mut answer = answered_view(p, &entry);
    answer["correct"] = json!(right);
    answer["finished"] = json!(finished);
    answer["reveal_ms"] = json!(pause);
    answer["puzzle"] = puzzle_view(p, &new);
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: pause,
    })
}

// ---------------------------------------------------------------- Mossgrid's levels

/// La Promo's clock for the game, in seconds (the caller's: the rules hold no clock).
const TIME_LIMIT_S: i64 = 240;

/// A level's puzzles and options, from 1: 3 puzzles of 3 tiles to pick from up to 10 puzzles of 6 (La Promo's
/// easy has 3 options, its hard 6, its default 8 puzzles of 5). The rules climb with the puzzle's place in
/// the game (the first three keep one thing the same), so a longer game meets the harder ones.
pub fn level_settings(level: u32) -> Settings {
    let t = crate::climb(level);
    Settings {
        puzzles: 3 + (7.0 * t).round() as usize,
        options: 3 + (3.0 * t).round() as usize,
    }
}

/// The right picks that clear a game of `puzzles`: three in five, rounded up.
pub fn need(puzzles: usize) -> usize {
    (puzzles * 3).div_ceil(5)
}

/// Stars for a clear with `right` of `puzzles` picked right (`result.right`, `result.puzzles`): 3 for none
/// wrong, a star off for each wrong pick, one at the least. A wrong pick moves on (no second try), so the
/// level asks `need` right ones.
pub fn stars(puzzles: usize, right: usize) -> u8 {
    crate::arrow_escape::stars(puzzles.saturating_sub(right))
}

/// Every `missing_piece.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<MissingPiece>(
        "missing_piece",
        name,
        args,
        |level| (level_settings(level), Value::Null),
        |_, p| json!({"need": need(p.puzzles.len()), "time_limit_s": TIME_LIMIT_S}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(
            crate::game::arg(args, "puzzles")
                .and_then(|n| Ok(json!(stars(n, crate::game::arg(args, "right")?)))),
        ),
        _ => crate::game::serve::<MissingPiece>(name, args),
    }
}
