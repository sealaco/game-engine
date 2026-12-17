//! Waterworks: a square of pipe tiles; turn them a quarter at a time until the water runs from the
//! tank (west of the top-left tile) to the tap (east of the bottom-right one). A tile is a bit
//! mask of its openings (N 1, E 2, S 4, W 8). The same rules as the server's
//! `apps/api/app/games/waterworks/game.py` (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const N: u8 = 1;
pub const E: u8 = 2;
pub const S: u8 = 4;
pub const W: u8 = 8;
/// Each side: its bit, the bit of the side facing it on the next tile, and the step to that tile.
const SIDES: [(u8, u8, isize, isize); 4] =
    [(N, S, -1, 0), (E, W, 0, 1), (S, N, 1, 0), (W, E, 0, -1)];
const MAX_OPENINGS: u32 = 3; // a cross can't be turned wrong: the build avoids it
const TREES: usize = 50; // trees tried for one without a cross before taking any

/// `mask` turned `quarters` quarters clockwise.
pub fn rotate(mask: u8, quarters: usize) -> u8 {
    (0..quarters % 4).fold(mask, |m, _| ((m << 1) | (m >> 3)) & 15)
}

/// The tiles the water reaches (sorted): it enters the top-left tile from the west and passes
/// between two tiles only where both sides are open.
pub fn wet_tiles(size: usize, masks: &[u8]) -> Vec<usize> {
    let mut wet = vec![false; masks.len()];
    if masks[0] & W == 0 {
        return vec![];
    }
    wet[0] = true;
    let mut todo = vec![0];
    while let Some(cell) = todo.pop() {
        let (row, col) = ((cell / size) as isize, (cell % size) as isize);
        for (bit, facing, dr, dc) in SIDES {
            let (r, c) = (row + dr, col + dc);
            if masks[cell] & bit != 0
                && (0..size as isize).contains(&r)
                && (0..size as isize).contains(&c)
            {
                let other = r as usize * size + c as usize;
                if !wet[other] && masks[other] & facing != 0 {
                    wet[other] = true;
                    todo.push(other);
                }
            }
        }
    }
    (0..masks.len()).filter(|&k| wet[k]).collect()
}

/// The water reaches the bottom-right tile and leaves it to the east, to the tap.
pub fn is_solved(size: usize, masks: &[u8]) -> bool {
    let last = size * size - 1;
    masks[last] & E != 0 && wet_tiles(size, masks).contains(&last)
}

/// The fewest quarters that turn `start` into `built`; None when no turn does.
pub fn right_turns(start: u8, built: u8) -> Option<usize> {
    (0..4).find(|&k| rotate(start, k) == built)
}

/// Each tile turned its quarters.
pub fn masks_of(tiles: &[u8], turns: &[usize]) -> Vec<u8> {
    tiles
        .iter()
        .zip(turns)
        .map(|(&m, &k)| rotate(m, k))
        .collect()
}

// ---------------------------------------------------------------- the build

fn toward(size: usize, cell: usize, other: usize) -> u8 {
    if other + size == cell {
        N
    } else if other == cell + size {
        S
    } else if other + 1 == cell {
        W
    } else {
        E
    }
}

fn neighbours(size: usize, cell: usize) -> Vec<usize> {
    let (r, c) = (cell / size, cell % size);
    let mut out = vec![];
    if r > 0 {
        out.push(cell - size);
    }
    if c > 0 {
        out.push(cell - 1);
    }
    if c + 1 < size {
        out.push(cell + 1);
    }
    if r + 1 < size {
        out.push(cell + size);
    }
    out
}

/// A random depth-first spanning tree from the top-left tile with at most `most` openings a tile
/// (the tank and the tap count): each tile's mask and its parent; None if it got stuck.
fn tree(rng: &mut Rng, size: usize, most: u32) -> Option<(Vec<u8>, Vec<usize>)> {
    let cells = size * size;
    let (mut masks, mut parent) = (vec![0u8; cells], vec![usize::MAX; cells]);
    masks[0] |= W;
    masks[cells - 1] |= E;
    let mut seen = vec![false; cells];
    seen[0] = true;
    let (mut count, mut stack) = (1, vec![0]);
    while let Some(&cell) = stack.last() {
        let near: Vec<usize> = neighbours(size, cell)
            .into_iter()
            .filter(|&o| !seen[o] && masks[cell].count_ones() < most)
            .collect();
        if near.is_empty() {
            stack.pop();
            continue;
        }
        let other = near[rng.below(near.len())];
        masks[cell] |= toward(size, cell, other);
        masks[other] |= toward(size, other, cell);
        parent[other] = cell;
        seen[other] = true;
        count += 1;
        stack.push(other);
    }
    (count == cells).then_some((masks, parent))
}

/// A board: the start tiles, the tiles as built (solved), the route from the tank's tile to the
/// tap's.
#[derive(Serialize, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    pub tiles: Vec<u8>,
    pub built: Vec<u8>,
    pub route: Vec<usize>,
}

/// The tree's tiles turned 1 to 3 quarters away from the built ones, so none starts right (a
/// cross can't be) and the tank's tile starts dry.
pub fn make_board(rng: &mut Rng, size: usize) -> Board {
    let (built, parent) = (0..TREES)
        .find_map(|_| tree(rng, size, MAX_OPENINGS))
        .or_else(|| tree(rng, size, 4))
        .expect("a tree with crosses allowed always spans");
    let mut route = vec![size * size - 1];
    while *route.last().unwrap() != 0 {
        route.push(parent[*route.last().unwrap()]);
    }
    route.reverse();
    let tiles = built
        .iter()
        .enumerate()
        .map(|(cell, &mask)| {
            let turns: Vec<usize> = (1..4)
                .filter(|&k| rotate(mask, k) != mask && (cell != 0 || rotate(mask, k) & W == 0))
                .collect();
            if turns.is_empty() {
                mask
            } else {
                rotate(mask, turns[rng.below(turns.len())])
            }
        })
        .collect();
    Board {
        size,
        tiles,
        built,
        route,
    }
}

/// What the screen shows: the wet tiles and whether the water reaches the tap.
#[derive(Serialize)]
pub struct Check {
    pub wet: Vec<usize>,
    pub solved: bool,
}

/// The board with each tile turned `turns` quarters from the start.
pub fn check(size: usize, tiles: &[u8], turns: &[usize]) -> Check {
    let masks = masks_of(tiles, turns);
    Check {
        wet: wet_tiles(size, &masks),
        solved: is_solved(size, &masks),
    }
}

/// The "Turn a tile" hint: the first tile of the route, from the tank, not as built, with the
/// turns from the start that set it right; None when solved or the route is right already.
pub fn hint(b: &Board, turns: &[usize]) -> Option<[usize; 2]> {
    let masks = masks_of(&b.tiles, turns);
    if is_solved(b.size, &masks) {
        return None;
    }
    let cell = *b.route.iter().find(|&&c| masks[c] != b.built[c])?;
    Some([cell, right_turns(b.tiles[cell], b.built[cell])?])
}

// ---------------------------------------------------------------- levels

/// A level's (size, par seconds), from 1: the server's week, smallest first.
fn level_row(level: u32) -> (usize, u32) {
    match level {
        0..=8 => (5, 20),
        9..=22 => (6, 35),
        23..=38 => (7, 50),
        _ => (8, 70),
    }
}

pub fn level(level: u32) -> (Board, u32) {
    let (size, par) = level_row(level);
    (
        make_board(&mut Rng::for_level("waterworks", level), size),
        par,
    )
}

/// The daily board (days since 1970) as big as level `like`'s.
pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (size, par) = level_row(like);
    (
        make_board(&mut Rng::for_level("waterworks.daily", day), size),
        par,
    )
}

/// Stars for a solve in `ms`: as Half & Half's.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{
    Game, HintKind, HintKinds, Refused, fits_clock, floor, int_list, refuse, serve, state_arg,
    taps_of, whole,
};
use serde_json::{Value, json};

/// The least time a person takes a tile (La Promo's `MS_PER_TILE`).
const MS_PER_TILE: i64 = 150;

/// A weekday's puzzle row: the grid's side and the seconds for the full speed bonus (which row
/// plays on which day is the caller's).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub fast_s: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 5,
            fast_s: 20,
        }
    }
}

/// The day's board as La Promo's content has it: the start tiles, the tiles as built and the
/// route.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub size: usize,
    pub fast_s: u32,
    pub tiles: Vec<u8>,
    pub built: Vec<u8>,
    pub route: Vec<usize>,
}

/// Each tile's turns from the start (what the taps leave, the hinted tiles set right), why the
/// tap log is no proof (`bad_log`: `no_log` or `clock`), and the hints given (`{key, hint}`).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct State {
    pub turns: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bad_log: Option<String>,
    #[serde(default)]
    pub hints: Vec<Value>,
}

pub struct Waterworks;

/// The tiles the "Turn a tile" hints set right and locked: cell → its turns.
fn hinted(s: &State) -> std::collections::BTreeMap<usize, usize> {
    s.hints
        .iter()
        .filter_map(|h| {
            let hint = &h["hint"];
            Some((
                whole(hint.get("cell"), 0, 1023)? as usize,
                whole(hint.get("turns"), 0, 3)? as usize,
            ))
        })
        .collect()
}

/// Each tile's turns from the start: the taps replayed (the state's), the hinted tiles set right.
fn turns_of(d: &Day, s: &State) -> Vec<usize> {
    let cells = d.tiles.len();
    let mut turns = if s.turns.len() == cells && s.turns.iter().all(|&t| t <= 3) {
        s.turns.clone()
    } else {
        vec![0; cells]
    };
    for (cell, quarters) in hinted(s) {
        if cell < cells {
            turns[cell] = quarters;
        }
    }
    turns
}

/// The tiles as the taps leave them: each tap turns its tile a quarter (a log that is no proof
/// leaves the state alone).
fn take_moves(d: &Day, s: &State, taps: &[Value]) -> State {
    if s.bad_log.is_some() {
        return s.clone();
    }
    let cells = d.tiles.len();
    let mut turns = vec![0; cells];
    for tap in taps {
        if let Some(cell) = whole(tap.get("cell"), 0, cells as i64 - 1) {
            turns[cell as usize] = (turns[cell as usize] + 1) % 4;
        }
    }
    State { turns, ..s.clone() }
}

/// A missing log, or one whose times don't fit the clock, is no proof of the board: the tiles go
/// back to the start (never a refusal).
fn check_moves(d: &Day, s: &State, taps: Option<&[Value]>, since_ms: Option<i64>) -> State {
    if s.bad_log.is_some() {
        return s.clone();
    }
    let why = match taps {
        None => Some("no_log"),
        Some(t) if fits_clock(t, since_ms) => None,
        Some(_) => Some("clock"),
    };
    match why {
        None => s.clone(),
        Some(why) => State {
            bad_log: Some(why.into()),
            turns: vec![0; d.tiles.len()],
            ..s.clone()
        },
    }
}

/// What the board makes of the puzzle: `solved` (the water runs to the tap), the route tiles the
/// water `reached` of the route's `route` tiles, the tiles it `wet`s, and the tap log's
/// `bad_log`.
fn judge(d: &Day, s: &State) -> Value {
    let masks = masks_of(&d.tiles, &turns_of(d, s));
    let wet = wet_tiles(d.size, &masks);
    json!({"solved": is_solved(d.size, &masks),
           "reached": d.route.iter().filter(|c| wet.contains(c)).count(),
           "route": d.route.len(), "wet": wet, "bad_log": s.bad_log, "hints": s.hints.len()})
}

impl Game for Waterworks {
    type Settings = Settings;
    type Puzzle = Day;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(5..=8).contains(&s.size) || !(5..=600).contains(&s.fast_s) {
            return Err("size 5 to 8, fast_s 5 to 600".into());
        }
        let b = make_board(&mut Rng::new(seed), s.size);
        Ok(Day {
            size: b.size,
            fast_s: s.fast_s,
            tiles: b.tiles,
            built: b.built,
            route: b.route,
        })
    }

    fn fits(d: &Day, state: Option<&State>) -> bool {
        let cells = d.size * d.size;
        (2..=12).contains(&d.size)
            && d.tiles.len() == cells
            && d.built.len() == cells
            && d.tiles.iter().chain(&d.built).all(|&m| m < 16)
            && !d.route.is_empty()
            && d.route.iter().all(|&c| c < cells)
            && state.is_none_or(|s| s.turns.len() == cells && s.turns.iter().all(|&t| t <= 3))
    }

    fn start(d: &Day) -> State {
        State {
            turns: vec![0; d.tiles.len()],
            bad_log: None,
            hints: vec![],
        }
    }

    fn view(d: &Day, _s: &State) -> Value {
        json!({"size": d.size, "tiles": d.tiles})
    }

    /// The board a save or submit makes, as La Promo reads it: the tap log (`taps`, each
    /// `{t_ms, cell}`) is replayed from the start board and the answers are not read (the board
    /// can't be faked); a log that is missing (`no_log`) or whose times don't fit the clock
    /// (`clock`, with `since_ms`) is no proof: the tiles go back to the start and `bad_log` says
    /// why. The hints given come in `state`. The answer is `solved`, the route tiles the water
    /// `reached` and the tiles it `wet`s, and the `state` after the log (for `result`).
    fn check(d: &Day, _answers: &Value, args: &Value) -> Option<Value> {
        let before = state_arg::<State>(args).unwrap_or_else(|| Self::start(d));
        let taps = taps_of(args);
        let read = match taps {
            Some(t) => take_moves(d, &before, t),
            None => before,
        };
        let since_ms = args.get("since_ms").and_then(Value::as_i64);
        let after = check_moves(d, &read, taps.map(Vec::as_slice), since_ms);
        let mut out = judge(d, &after);
        out["state"] = json!(after);
        Some(out)
    }

    fn result(d: &Day, s: &State) -> Value {
        judge(d, s)
    }

    fn reveal(d: &Day, _s: &State) -> Value {
        json!({"built": d.built, "route": d.route})
    }

    /// The turns that put every tile as built (each tile's fewest quarters from its start).
    fn solve(d: &Day) -> Option<Value> {
        let turns: Vec<Option<usize>> = d
            .tiles
            .iter()
            .zip(&d.built)
            .map(|(&t, &b)| right_turns(t, b))
            .collect();
        Some(json!({"turns": turns}))
    }

    fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
        Some(floor((d.size * d.size) as i64 * MS_PER_TILE))
    }

    /// `turn_tile` may be taken again and again (up to the caller's most).
    fn hint_kinds(_d: &Day, s: &State, _elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: None,
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "turn_tile",
                unavailable: None,
            }],
        })
    }

    /// `turn_tile`, asked with `{answer: each tile's turns so far}`: the first tile of the route,
    /// from the tank, that isn't as built, with the turns that set it right.
    fn hint(
        d: &Day,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if key != "turn_tile" {
                return Err(refuse("no_hint", "Waterworks has no such hint."));
            }
            let cells = d.tiles.len();
            let mut asked: Vec<usize> =
                int_list(args.get("answer").unwrap_or(&Value::Null), 0, 3, cells)
                    .filter(|l| l.len() == cells)
                    .map(|l| l.into_iter().map(|t| t as usize).collect())
                    .ok_or_else(|| {
                        refuse(
                            "invalid_board",
                            "Send each tile's turns so far, as the game's answer.",
                        )
                    })?;
            for (cell, quarters) in hinted(s) {
                if cell < cells {
                    asked[cell] = quarters;
                }
            }
            let masks = masks_of(&d.tiles, &asked);
            if is_solved(d.size, &masks) {
                return Err(refuse("no_hint", "The water runs to the tap already."));
            }
            let cell = d
                .route
                .iter()
                .copied()
                .find(|&c| masks[c] != d.built[c])
                .ok_or_else(|| refuse("no_hint", "Every tile of the route is right already."))?;
            let turns = right_turns(d.tiles[cell], d.built[cell])
                .ok_or_else(|| refuse("no_hint", "That tile can't be set right."))?;
            let hint = json!({"cell": cell, "turns": turns});
            let mut next = s.clone();
            next.hints.push(json!({"key": key, "hint": hint}));
            Ok((next, hint))
        })())
    }
}

/// Every `waterworks.*` call: the contract's, and Mossgrid's own `check` (a size, tiles and turns,
/// no puzzle) and `hint` (a board and its turns).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if matches!(name, "check" | "hint") && args.get("puzzle").is_none() {
        return None;
    }
    serve::<Waterworks>(name, args)
}
