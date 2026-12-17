//! Lone Tile: a scattered board of coloured shapes where every tile has a twin (same shape, same
//! colour) but one; tap the one without a pair. A step game: each tap is a move, a right one
//! serves the next round (one pair bigger). The same rules as La Promo's
//! `apps/api/app/games/lone_tile/game.py` (tests/contract/lone_tile.rs checks them against it).
//! Points (by the time of a right tap, the cost of a wrong one) are the caller's.

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SHAPES: [&str; 7] = [
    "circle", "square", "triangle", "diamond", "star", "hex", "plus",
];
const COLORS: [&str; 6] = ["lime", "pink", "cyan", "sunny", "lilac", "orange"];
/// A right tap's flash before the next round, off the clock.
const FOUND_MS: i64 = 350;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rounds: usize,
    /// The first round's pairs: one more pair each round.
    pub first_pairs: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rounds: 10,
            first_pairs: 4,
        }
    }
}

/// A tile, turned (degrees) and sized (% of its cell) on its own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tile {
    pub shape: String,
    pub color: String,
    pub turn: i64,
    pub size: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Round {
    pub tiles: Vec<Tile>,
    /// The tile without a twin.
    pub lone: usize,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub rounds: Vec<Round>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Tap {
    pub round: usize,
    pub tile: usize,
    pub right: bool,
    /// Milliseconds since its round was served.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round on screen (those before it are found).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub taps: Vec<Tap>,
    pub finished: bool,
}

/// A square turned 45° is a diamond and tiles turn up to 40°: a square and a diamond of one colour
/// could pass for twins, so a board never holds both (shapes by their place in `SHAPES`).
const LOOKALIKES: [usize; 2] = [1, 3];

/// `count` different glyphs (shape, colour), never two look-alikes of one colour. The most a board
/// asks (27) is well under what there are (36).
fn glyphs(rng: &mut Rng, count: usize) -> Vec<(usize, usize)> {
    let mut pool: Vec<(usize, usize)> = (0..SHAPES.len())
        .flat_map(|s| (0..COLORS.len()).map(move |c| (s, c)))
        .collect();
    rng.shuffle(&mut pool);
    let mut picked: Vec<(usize, usize)> = vec![];
    for (shape, color) in pool {
        let clash = LOOKALIKES.contains(&shape)
            && picked
                .iter()
                .any(|&(s, c)| c == color && LOOKALIKES.contains(&s) && s != shape);
        if !clash {
            picked.push((shape, color));
            if picked.len() == count {
                break;
            }
        }
    }
    picked
}

/// A board of `pairs` glyphs twice each and one alone, shuffled, each tile turned and sized on its
/// own.
fn make_round(rng: &mut Rng, pairs: usize) -> Round {
    let glyphs = glyphs(rng, pairs + 1);
    let lone = glyphs[pairs];
    let mut tiles: Vec<(usize, usize)> = glyphs[..pairs].iter().flat_map(|&g| [g, g]).collect();
    tiles.push(lone);
    rng.shuffle(&mut tiles);
    let at = tiles.iter().position(|&t| t == lone).unwrap();
    let tiles = tiles
        .into_iter()
        .map(|(s, c)| Tile {
            shape: SHAPES[s].into(),
            color: COLORS[c].into(),
            turn: rng.between(-40, 40),
            size: rng.between(75, 110),
        })
        .collect();
    Round { tiles, lone: at }
}

/// The board on screen and its wrong taps so far: never which tile is alone.
fn round_view(p: &Puzzle, s: &State) -> Value {
    if s.finished || s.at >= p.rounds.len() {
        return Value::Null;
    }
    let wrong: Vec<usize> = s
        .taps
        .iter()
        .filter(|t| t.round == s.at && !t.right)
        .map(|t| t.tile)
        .collect();
    json!({"index": s.at, "tiles": p.rounds[s.at].tiles, "wrong": wrong, "shown_ms": s.shown_ms})
}

pub struct LoneTile;

impl Game for LoneTile {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(3..=15).contains(&s.rounds) || !(2..=12).contains(&s.first_pairs) {
            return Err("rounds is 3 to 15, first_pairs 2 to 12".into());
        }
        let mut rng = Rng::new(seed);
        Ok(Puzzle {
            rounds: (0..s.rounds)
                .map(|n| make_round(&mut rng, s.first_pairs + n))
                .collect(),
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.rounds.is_empty()
            && p.rounds.iter().all(|r| r.lone < r.tiles.len())
            && state.is_none_or(|s| {
                s.at <= p.rounds.len()
                    && s.taps
                        .iter()
                        .all(|t| t.round < p.rounds.len() && t.tile < p.rounds[t.round].tiles.len())
            })
    }

    /// The first round, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            taps: vec![],
            finished: false,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let board = round_view(p, s);
        json!({"count": p.rounds.len(), "position": s.at.min(p.rounds.len()),
               "misses": s.taps.iter().filter(|t| !t.right).count(), "finished": board.is_null(),
               "round": board})
    }

    /// A tap `{round, tile}`. A right one serves the next round after a moment off the clock
    /// (`pause_ms`), and the last one ends the game; a wrong one only counts. The answer: the tap
    /// with its `ms` since the round was served, `lone` (the tile alone, once found), `next` (the
    /// next round on screen).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(tap(p, s, mv, elapsed_ms))
    }

    /// The `rounds`, how many were `found`, the `misses` and every tap (for the caller's points).
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"rounds": p.rounds.len(), "found": s.taps.iter().filter(|t| t.right).count(),
               "misses": s.taps.iter().filter(|t| !t.right).count(), "taps": s.taps})
    }

    /// Every round: its board's size, the lone tile, whether it was found and the wrong taps.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rounds: Vec<Value> = p
            .rounds
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mine: Vec<&Tap> = s.taps.iter().filter(|t| t.round == i).collect();
                let lone = &r.tiles[r.lone];
                json!({"index": i, "tiles": r.tiles.len(),
                       "lone": {"shape": lone.shape, "color": lone.color},
                       "found": mine.iter().any(|t| t.right),
                       "misses": mine.iter().filter(|t| !t.right).count()})
            })
            .collect();
        json!({"rounds": rounds})
    }
}

fn tap(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("round"), 0, p.rounds.len() as i64 - 1);
    if index != Some(s.at as i64) {
        return Err(refuse(
            "invalid_move",
            "That round isn't the one on screen.",
        ));
    }
    let board = &p.rounds[s.at];
    let tile = whole(mv.get("tile"), 0, board.tiles.len() as i64 - 1)
        .ok_or_else(|| refuse("invalid_move", "Tap one of the tiles."))? as usize;
    let ms = (elapsed_ms - s.shown_ms).max(0);
    let right = tile == board.lone;
    let finished = right && s.at + 1 >= p.rounds.len();
    let pause_ms = if right && !finished { FOUND_MS } else { 0 };
    let entry = Tap {
        round: s.at,
        tile,
        right,
        ms,
    };
    let mut new = s.clone();
    new.taps.push(entry.clone());
    new.finished = finished;
    if right {
        // The pause is taken off the clock: the next round's time starts as it shows.
        new.at = s.at + 1;
        new.shown_ms = elapsed_ms;
    }
    let next = if right {
        round_view(p, &new)
    } else {
        Value::Null
    };
    Ok(Step {
        answer: json!({"round": s.at, "tile": tile, "right": right, "ms": ms,
                       "lone": if right { json!(board.lone) } else { Value::Null },
                       "finished": finished, "reveal_ms": pause_ms, "next": next}),
        state: new,
        finished,
        pause_ms,
    })
}

// ---------------------------------------------------------------- Mossgrid's levels

/// La Promo's clock for the game, in seconds (the caller's: the rules hold no clock).
const TIME_LIMIT_S: i64 = 180;

/// A level's rounds and first pair count, from 1: 3 rounds from 2 pairs (boards of 5, 7 and 9 tiles) up to
/// 10 rounds from 6 pairs (La Promo's hard: the last board holds 31). La Promo's easy starts from 2 pairs,
/// its default from 4 over 10 rounds.
pub fn level_settings(level: u32) -> Settings {
    let t = crate::climb(level);
    Settings {
        rounds: 3 + (7.0 * t).round() as usize,
        first_pairs: 2 + (4.0 * t).round() as usize,
    }
}

/// Stars for a clear with `misses` wrong taps (`result.misses`): 3 for none, a star off for each, one at the
/// least. Every tap is a pick among the tiles, and the clock is La Promo's (a level is lost when it runs
/// out), so the stars are for care.
pub fn stars(misses: usize) -> u8 {
    crate::arrow_escape::stars(misses)
}

/// Every `lone_tile.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<LoneTile>(
        "lone_tile",
        name,
        args,
        |level| (level_settings(level), Value::Null),
        |_, _| json!({"time_limit_s": TIME_LIMIT_S}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(crate::game::arg(args, "misses").map(|m| json!(stars(m)))),
        _ => crate::game::serve::<LoneTile>(name, args),
    }
}
