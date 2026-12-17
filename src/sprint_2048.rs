//! 2048 Sprint: slide and merge tiles to build the target tile within a limited number of moves.
//! A new tile comes after each move from the game's seed and the number of tiles so far (the
//! same tiles for everyone; an undo brings back the same one). The same slide, merge and bot
//! rules as the server's `apps/api/app/games/sprint_2048/game.py` (tests/parity.rs checks them).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const DIRS: [&str; 4] = ["up", "down", "left", "right"];
const BOT_MOVES: usize = 3000; // the bot's game for a level, at most

/// A row slid toward index 0, equal neighbours merged once: (the row, points, merged places).
pub fn slide(row: &[u32]) -> (Vec<u32>, u32, Vec<usize>) {
    let tiles: Vec<u32> = row.iter().copied().filter(|&v| v != 0).collect();
    let (mut out, mut merged, mut gained, mut i) = (vec![], vec![], 0, 0);
    while i < tiles.len() {
        if i + 1 < tiles.len() && tiles[i] == tiles[i + 1] {
            out.push(tiles[i] * 2);
            gained += tiles[i] * 2;
            merged.push(out.len() - 1);
            i += 2;
        } else {
            out.push(tiles[i]);
            i += 1;
        }
    }
    out.resize(row.len(), 0);
    (out, gained, merged)
}

/// The cells of each line in the direction of travel (the first is where tiles pile up).
fn lines(n: usize, dir: usize) -> Vec<Vec<usize>> {
    (0..n)
        .map(|a| {
            (0..n)
                .map(|b| match dir {
                    2 => a * n + b,
                    3 => a * n + (n - 1 - b),
                    0 => b * n + a,
                    _ => (n - 1 - b) * n + a,
                })
                .collect()
        })
        .collect()
}

/// The index of a direction's name.
pub fn dir_index(dir: &str) -> Option<usize> {
    DIRS.iter().position(|&d| d == dir)
}

/// A swipe's outcome: the board, points gained, whether anything moved, the merged cells.
#[derive(Serialize, Debug, PartialEq)]
pub struct Swipe {
    pub board: Vec<u32>,
    pub gained: u32,
    pub moved: bool,
    pub merged: Vec<usize>,
}

/// The board after a swipe (`dir` an index into `DIRS`).
pub fn swipe(board: &[u32], n: usize, dir: usize) -> Swipe {
    let mut out = board.to_vec();
    let (mut gained, mut merged) = (0, vec![]);
    for line in lines(n, dir) {
        let (row, points, places) = slide(&line.iter().map(|&i| board[i]).collect::<Vec<_>>());
        for (j, &cell) in line.iter().enumerate() {
            out[cell] = row[j];
        }
        merged.extend(places.iter().map(|&j| line[j]));
        gained += points;
    }
    Swipe {
        moved: out != board,
        board: out,
        gained,
        merged,
    }
}

pub fn can_move(board: &[u32], n: usize) -> bool {
    (0..4).any(|d| swipe(board, n, d).moved)
}

/// The `k`-th new tile of a game: it depends only on the seed and `k`. (board, its cell; None
/// when the board is full).
pub fn spawn(board: &[u32], seed: u32, k: u32, four_pct: u32) -> (Vec<u32>, Option<usize>) {
    let empty: Vec<usize> = (0..board.len()).filter(|&i| board[i] == 0).collect();
    if empty.is_empty() {
        return (board.to_vec(), None);
    }
    let mut rng = Rng::new(((seed as u64) << 32 | k as u64).wrapping_mul(0x2545_f491_4f6c_dd1d));
    let at = empty[rng.below(empty.len())];
    let mut out = board.to_vec();
    out[at] = if rng.unit() * 100.0 < four_pct as f64 {
        4
    } else {
        2
    };
    (out, Some(at))
}

pub fn start_board(n: usize, seed: u32, four_pct: u32) -> Vec<u32> {
    let (board, _) = spawn(&vec![0; n * n], seed, 0, four_pct);
    spawn(&board, seed, 1, four_pct).0
}

fn log2(v: u32) -> f64 {
    (v.max(1) as f64).log2()
}

/// The bot's liking of a board: empty cells, big tiles in a corner, smooth monotone lines.
pub fn value(b: &[u32], n: usize) -> f64 {
    let mut mono = 0.0;
    let mut pair = |x: u32, y: u32| {
        mono += if x >= y { log2(x) } else { -log2(y) * 1.5 };
    };
    for r in 0..n {
        for c in 0..n - 1 {
            pair(b[r * n + c], b[r * n + c + 1]);
        }
    }
    for c in 0..n {
        for r in 0..n - 1 {
            pair(b[r * n + c], b[(r + 1) * n + c]);
        }
    }
    let top = *b.iter().max().unwrap();
    let corner = if b[0] == top { log2(top) * 6.0 } else { 0.0 };
    b.iter().filter(|&&v| v == 0).count() as f64 * 12.0 + mono * 1.2 + corner
}

/// The greedy one-ply bot's swipe: the direction, and the swipe; None when nothing moves.
pub fn bot_move(board: &[u32], n: usize) -> Option<(usize, Swipe)> {
    let mut best: Option<(f64, usize, Swipe)> = None;
    for d in 0..4 {
        let s = swipe(board, n, d);
        if s.moved {
            let v = value(&s.board, n) + s.gained as f64 * 0.1;
            if best.as_ref().is_none_or(|b| v > b.0) {
                best = Some((v, d, s));
            }
        }
    }
    best.map(|(_, d, s)| (d, s))
}

/// A game in play.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct State {
    pub board: Vec<u32>,
    /// New tiles made so far (the next one's number).
    pub spawns: u32,
    /// Merge points.
    pub score: u32,
    /// Moves made.
    pub used: u32,
}

/// What a swipe answers.
#[derive(Serialize, Debug)]
pub struct Played {
    pub state: State,
    pub moved: bool,
    pub gained: u32,
    pub merged: Vec<usize>,
    /// The new tile's cell (None: nothing moved).
    pub fresh: Option<usize>,
    /// A move is left on the board.
    pub can_move: bool,
}

/// The game after a swipe: the merge, then the next new tile. A swipe that moves nothing is not
/// a move.
pub fn play(n: usize, seed: u32, four_pct: u32, state: &State, dir: usize) -> Played {
    let s = swipe(&state.board, n, dir);
    if !s.moved {
        return Played {
            state: state.clone(),
            moved: false,
            gained: 0,
            merged: vec![],
            fresh: None,
            can_move: can_move(&state.board, n),
        };
    }
    let (board, fresh) = spawn(&s.board, seed, state.spawns, four_pct);
    Played {
        can_move: can_move(&board, n),
        state: State {
            board,
            spawns: state.spawns + 1,
            score: state.score + s.gained,
            used: state.used + 1,
        },
        moved: true,
        gained: s.gained,
        merged: s.merged,
        fresh,
    }
}

/// The game at its start.
pub fn new_game(n: usize, seed: u32, four_pct: u32) -> State {
    State {
        board: start_board(n, seed, four_pct),
        spawns: 2,
        score: 0,
        used: 0,
    }
}

/// The bot's game: its swipes until it builds `target` (None: stuck first, or past `most`).
pub fn bot_to_target(
    n: usize,
    seed: u32,
    four_pct: u32,
    target: u32,
    most: usize,
) -> Option<(Vec<usize>, State)> {
    let mut state = new_game(n, seed, four_pct);
    let mut dirs = vec![];
    while dirs.len() < most {
        let (d, _) = bot_move(&state.board, n)?;
        state = play(n, seed, four_pct, &state, d).state;
        dirs.push(d);
        if state.board.iter().any(|&v| v >= target) {
            return Some((dirs, state));
        }
    }
    None
}

// ---------------------------------------------------------------- levels

/// A level: build `target` within `moves` from `seed`; `par` is the bot's moves to the target.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub size: usize,
    pub seed: u32,
    pub four_pct: u32,
    pub target: u32,
    pub moves: usize,
    pub par: usize,
    pub board: Vec<u32>,
    /// The bot's swipes (indexes into `DIRS`): they build the target in `par` moves.
    pub solution: Vec<usize>,
}

/// A level's (size, target, moves allowed as a share of the bot's, in percent). The bot builds
/// 512 on about a seed in four, 1024 on one in a hundred: the last levels allow fewer moves.
fn level_row(level: u32) -> (usize, u32, usize) {
    match level {
        0..=5 => (4, 64, 200),
        6..=15 => (4, 128, 175),
        16..=28 => (4, 256, 150),
        29..=40 => (4, 512, 140),
        _ => (4, 512, 115),
    }
}

/// Seeds drawn until the bot builds the target on one.
fn make(rng: &mut Rng, like: u32) -> Level {
    let (size, target, slack) = level_row(like);
    let four_pct = 10;
    (0..)
        .find_map(|_| {
            let seed = rng.next_u64() as u32;
            let (dirs, _) = bot_to_target(size, seed, four_pct, target, BOT_MOVES)?;
            Some(Level {
                size,
                seed,
                four_pct,
                target,
                moves: dirs.len() * slack / 100,
                par: dirs.len(),
                board: start_board(size, seed, four_pct),
                solution: dirs,
            })
        })
        .unwrap()
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("sprint_2048", level), level)
}

/// The daily game (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("sprint_2048.daily", day), like)
}

/// Stars for a target built in `moves`: as Tube Sort's, against the bot's moves.
pub fn stars(par: usize, moves: usize) -> u8 {
    crate::tube_sort::stars(par, moves)
}

// ---------------------------------------------------------------- the contract's calls

use crate::game::{Game, Moved, Step, playing, refuse, serve};
use crate::pyrandom::{Random, seed_for};
use serde_json::{Value, json};

/// A swipe sent as the clock ran out still counts if it comes this soon after (La Promo's
/// `LATE_MS`).
const LATE_MS: i64 = 1_500;
/// Moves an undo can go back.
const HISTORY: usize = 10;

/// The `k`-th new tile of a game, drawn as La Promo's Python draws it (`random.Random` seeded by
/// `seed_for(seed, "spawn", k)`), so a game recorded in Python replays tile for tile: it depends
/// only on the seed and `k`. (The board, the new tile's cell; None when the board is full.)
fn spawn_py(board: &[u32], seed: u64, k: u32, four_pct: u32) -> (Vec<u32>, Option<usize>) {
    let empty: Vec<usize> = (0..board.len()).filter(|&i| board[i] == 0).collect();
    if empty.is_empty() {
        return (board.to_vec(), None);
    }
    let mut rng = Random::new(seed_for(&format!("{seed}:spawn:{k}")));
    let at = empty[rng.below(empty.len())];
    let mut out = board.to_vec();
    out[at] = if rng.random() * 100.0 < f64::from(four_pct) {
        4
    } else {
        2
    };
    (out, Some(at))
}

fn start_board_py(n: usize, seed: u64, four_pct: u32) -> Vec<u32> {
    let (board, _) = spawn_py(&vec![0; n * n], seed, 0, four_pct);
    spawn_py(&board, seed, 1, four_pct).0
}

/// La Promo's par: the greedy one-ply bot's game on the day's tiles, `moves` moves at most: its
/// merge points and its best tile.
fn bot_play_py(n: usize, seed: u64, four_pct: u32, moves: usize) -> (u32, u32) {
    let mut board = start_board_py(n, seed, four_pct);
    let (mut spawns, mut score) = (2, 0);
    for _ in 0..moves {
        let Some((_, s)) = bot_move(&board, n) else {
            break;
        };
        score += s.gained;
        board = spawn_py(&s.board, seed, spawns, four_pct).0;
        spawns += 1;
    }
    (score, board.iter().copied().max().unwrap_or(0))
}

/// La Promo's settings the rules read (its points and clock-free numbers stay with the caller;
/// `par_pct` makes the par's score).
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub moves: u32,
    pub undos: u32,
    pub size: usize,
    pub four_chance_pct: u32,
    pub target: u32,
    pub par_pct: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 180,
            moves: 150,
            undos: 1,
            size: 4,
            four_chance_pct: 10,
            target: 128,
            par_pct: 70,
        }
    }
}

/// The par: the bot's merge points (`bot`), the share of them that scores full (`score`) and its
/// best tile (`max`).
#[derive(Serialize, Deserialize, Clone)]
pub struct Par {
    pub score: u32,
    pub bot: u32,
    pub max: u32,
}

/// The day as La Promo's content has it (`seed` as text: a 64-bit number loses digits in a
/// browser), with the clock.
#[derive(Serialize, Deserialize)]
pub struct Day {
    pub seed: String,
    pub size: usize,
    pub moves: u32,
    pub target: u32,
    pub undos: u32,
    pub four_pct: u32,
    pub board: Vec<u32>,
    pub par: Par,
    pub time_limit_s: i64,
}

impl Day {
    fn seed(&self) -> u64 {
        self.seed.parse().unwrap_or(0)
    }
}

/// A move's start, kept for an undo.
#[derive(Serialize, Deserialize, Clone)]
pub struct Snapshot {
    pub board: Vec<u32>,
    pub spawns: u32,
    pub score: u32,
    pub used: u32,
}

/// The board, the tiles made so far (`spawns`), the merge points (`score`), the moves made
/// (`used`), the undos left and the last moves for them, and how it ended (`end`: moves, stuck,
/// time or stopped).
#[derive(Serialize, Deserialize, Clone)]
pub struct Play {
    pub board: Vec<u32>,
    pub spawns: u32,
    pub score: u32,
    pub used: u32,
    pub undos_left: u32,
    pub history: Vec<Snapshot>,
    pub finished: bool,
    pub end: Option<String>,
}

impl Play {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            board: self.board.clone(),
            spawns: self.spawns,
            score: self.score,
            used: self.used,
        }
    }

    /// The board and its numbers: what a move answers and the view holds.
    fn numbers(&self) -> Value {
        json!({"board": self.board, "score": self.score, "used": self.used,
               "undos_left": self.undos_left,
               "can_undo": !self.history.is_empty() && self.undos_left > 0,
               "end": self.end})
    }
}

pub struct Sprint;

fn merged(mut answer: Value, extra: Value) -> Value {
    for (k, v) in extra.as_object().into_iter().flatten() {
        answer[k] = v.clone();
    }
    answer
}

impl Game for Sprint {
    type Settings = Settings;
    type Puzzle = Day;
    type State = Play;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(30..=400).contains(&s.moves)
            || s.undos > 5
            || !(3..=6).contains(&s.size)
            || s.four_chance_pct > 50
            || ![64, 128, 256, 512, 1024].contains(&s.target)
            || !(20..=150).contains(&s.par_pct)
        {
            return Err("moves 30 to 400, undos 0 to 5, size 3 to 6, four_chance_pct 0 to 50, target 64 to 1024, par_pct 20 to 150, time_limit_s 10 to 900".into());
        }
        let (bot, best) = bot_play_py(s.size, seed, s.four_chance_pct, s.moves as usize);
        Ok(Day {
            seed: seed.to_string(),
            size: s.size,
            moves: s.moves,
            target: s.target,
            undos: s.undos,
            four_pct: s.four_chance_pct,
            board: start_board_py(s.size, seed, s.four_chance_pct),
            par: Par {
                score: (bot * s.par_pct / 100).max(1),
                bot,
                max: best,
            },
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(d: &Day, state: Option<&Play>) -> bool {
        let cells = d.size * d.size;
        let tile = |v: &u32| *v == 0 || (v.is_power_of_two() && *v <= 1 << 24);
        (3..=6).contains(&d.size)
            && d.seed.parse::<u64>().is_ok()
            && d.board.len() == cells
            && d.board.iter().all(tile)
            && d.four_pct <= 100
            && state.is_none_or(|s| {
                s.board.len() == cells
                    && s.board.iter().all(tile)
                    && s.history.len() <= HISTORY
                    && s.history
                        .iter()
                        .all(|h| h.board.len() == cells && h.board.iter().all(tile))
            })
    }

    fn start(d: &Day) -> Play {
        Play {
            board: d.board.clone(),
            spawns: 2,
            score: 0,
            used: 0,
            undos_left: d.undos,
            history: vec![],
            finished: false,
            end: None,
        }
    }

    fn view(d: &Day, s: &Play) -> Value {
        merged(
            json!({"size": d.size, "moves": d.moves, "target": d.target, "par": d.par,
                   "finished": s.finished}),
            s.numbers(),
        )
    }

    /// `{dir: "left"}` swipes; `{type: "undo"}` takes the last move back (the same tile comes
    /// again); `{type: "stop"}` ends the game. A swipe that moves nothing is not a move. Past the
    /// clock and 1.5 s a move isn't taken: the game is over (`time_up`).
    fn step(d: &Day, s: &Play, mv: &Value, elapsed_ms: i64, _args: &Value) -> Option<Moved<Play>> {
        Some((|| {
            playing(s.finished)?;
            let limit_ms = d.time_limit_s * 1000;
            let over_time = || {
                let over = Play {
                    finished: true,
                    end: Some("time".into()),
                    ..s.clone()
                };
                Ok(Step {
                    answer: merged(json!({"time_up": true}), over.numbers()),
                    state: over,
                    finished: true,
                    pause_ms: 0,
                })
            };
            if elapsed_ms > limit_ms + LATE_MS {
                return over_time();
            }
            match mv.get("type").and_then(Value::as_str) {
                Some("stop") => {
                    let done = Play {
                        finished: true,
                        end: Some("stopped".into()),
                        ..s.clone()
                    };
                    return Ok(Step {
                        answer: done.numbers(),
                        state: done,
                        finished: true,
                        pause_ms: 0,
                    });
                }
                Some("undo") => {
                    if elapsed_ms >= limit_ms {
                        return over_time(); // the grace is for a last swipe, not for an undo
                    }
                    if s.undos_left == 0 {
                        return Err(refuse("no_undo", "No undos left."));
                    }
                    let Some((last, rest)) = s.history.split_last() else {
                        return Err(refuse("no_undo", "There is no move to take back."));
                    };
                    let back = Play {
                        board: last.board.clone(),
                        spawns: last.spawns,
                        score: last.score,
                        used: last.used,
                        undos_left: s.undos_left - 1,
                        history: rest.to_vec(),
                        ..s.clone()
                    };
                    return Ok(Step {
                        answer: merged(
                            json!({"moved": true, "undone": true, "fresh": -1, "merged": []}),
                            back.numbers(),
                        ),
                        state: back,
                        finished: false,
                        pause_ms: 0,
                    });
                }
                _ => {}
            }
            let dir = mv
                .get("dir")
                .and_then(Value::as_str)
                .and_then(dir_index)
                .ok_or_else(|| refuse("invalid_move", "Swipe up, down, left or right."))?;
            let swiped = swipe(&s.board, d.size, dir);
            if !swiped.moved {
                return Ok(Step {
                    answer: merged(json!({"moved": false}), s.numbers()),
                    state: s.clone(),
                    finished: false,
                    pause_ms: 0,
                });
            }
            let (grown, fresh) = spawn_py(&swiped.board, d.seed(), s.spawns, d.four_pct);
            let mut history = s.history.clone();
            history.push(s.snapshot());
            if history.len() > HISTORY {
                history.remove(0);
            }
            let mut next = Play {
                board: grown,
                spawns: s.spawns + 1,
                score: s.score + swiped.gained,
                used: s.used + 1,
                history,
                ..s.clone()
            };
            let end = if next.used >= d.moves {
                Some("moves")
            } else if !can_move(&next.board, d.size) {
                Some("stuck")
            } else if elapsed_ms >= limit_ms {
                Some("time") // in the grace: it counts, then over
            } else {
                None
            };
            if let Some(end) = end {
                next.finished = true;
                next.end = Some(end.into());
            }
            Ok(Step {
                answer: merged(
                    json!({"moved": true, "gained": swiped.gained,
                           "fresh": fresh.map_or(-1, |k| k as i64), "merged": swiped.merged}),
                    next.numbers(),
                ),
                finished: next.finished,
                state: next,
                pause_ms: 0,
            })
        })())
    }

    /// The best tile on the board (`best`) against the `target` and the merge points (`merge`)
    /// against the par's, the moves `used` of the most, and how it ended.
    fn result(d: &Day, s: &Play) -> Value {
        let best = s.board.iter().copied().max().unwrap_or(0);
        json!({"best": best, "target": d.target, "reached": best >= d.target,
               "merge": s.score, "par_score": d.par.score, "used": s.used, "moves": d.moves,
               "end": s.end, "finished": s.finished})
    }

    fn reveal(d: &Day, s: &Play) -> Value {
        json!({"par": d.par, "target": d.target,
               "best": s.board.iter().copied().max().unwrap_or(0),
               "score": s.score, "used": s.used})
    }
}

/// Every `sprint_2048.*` call of the contract (Mossgrid's `new_game`, `play`, `level`, `daily` and
/// `stars` are not its names and fall through).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    serve::<Sprint>(name, args)
}
