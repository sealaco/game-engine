//! Keep Track: some balls light up, then every ball looks the same and moves around; tap the ones
//! that were lit. A step game served a round at a time: a round's paths are made ahead (each ball's
//! walk, simulated with walls, bounces off each other and a turn now and then, and sampled every
//! 100 ms), so everyone sees the same motion and the app only plays it back. The clock times the
//! tapping only: a round's wait (the last round's result, then its look and motion) is off it while
//! it plays and taken off when the round's picks come (`pause_ms`; `keep_track.waits` says how
//! much of it has gone by at a given clock). The same rules as La Promo's
//! `apps/api/app/games/keep_track/game.py` (tests/contract/keep_track.rs checks them against it).
//! Points (a round's, shared by its lit balls) are the caller's: `result` has each round's picks,
//! hits and time.

use crate::game::{Game, Moved, Step, int_list, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

const BOARD: f64 = 340.0; // the board's side, in board units (the app scales it)
const RADIUS: f64 = 17.0;
const STEP_MS: i64 = 20; // the simulation's step
const FRAME_MS: i64 = 100; // a path's samples, which the app plays back in between
const TURN_RATE: f64 = 0.8; // chance a second of a slight random turn
const PLACE_TRIES: usize = 10_000; // draws to place the balls apart (a few dozen do it)
const LATE_MS: i64 = 1_500; // picks sent as the clock ran out still count if they come this soon after
const REVEAL_MS: i64 = 1_400; // a round's result shows this long before the next round's look (off the clock)

/// A round: `balls` on the board, `targets` of them lit, moving at `speed` (board units a second)
/// for `seconds`.
#[derive(Deserialize, Clone)]
pub struct RoundRow {
    pub balls: usize,
    pub targets: usize,
    pub speed: i64,
    pub seconds: f64,
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The clock times the tapping only.
    pub time_limit_s: i64,
    /// How long the lit balls show, in seconds.
    pub look_s: f64,
    pub rounds: Vec<RoundRow>,
}

impl Default for Settings {
    fn default() -> Self {
        let row = |balls, targets, speed, seconds| RoundRow {
            balls,
            targets,
            speed,
            seconds,
        };
        Settings {
            time_limit_s: 90,
            look_s: 2.0,
            rounds: vec![
                row(6, 2, 70, 5.0),
                row(7, 3, 85, 5.5),
                row(8, 3, 100, 6.0),
                row(9, 4, 110, 6.5),
                row(10, 4, 125, 7.0),
            ],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Round {
    /// The lit balls.
    pub targets: Vec<usize>,
    pub speed: i64,
    pub look_ms: i64,
    pub move_ms: i64,
    /// Each ball's `[x, y]` every `frame_ms` from the start of the motion to its end.
    pub paths: Vec<Vec<[i64; 2]>>,
}

/// La Promo's content (the rounds) and the clock the picks are judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    #[serde(default = "board")]
    pub board: i64,
    #[serde(default = "radius")]
    pub radius: i64,
    #[serde(default = "frame_ms")]
    pub frame_ms: i64,
    #[serde(default = "reveal_ms")]
    pub reveal_ms: i64,
    pub rounds: Vec<Round>,
    #[serde(default = "ninety")]
    pub time_limit_s: i64,
}

fn board() -> i64 {
    BOARD as i64
}
fn radius() -> i64 {
    RADIUS as i64
}
fn frame_ms() -> i64 {
    FRAME_MS
}
fn reveal_ms() -> i64 {
    REVEAL_MS
}
fn ninety() -> i64 {
    90
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Played {
    pub picks: Vec<usize>,
    pub hits: usize,
    /// Milliseconds of play from the round's serving to its picks.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round on screen.
    pub round: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub results: Vec<Played>,
    pub finished: bool,
    /// `rounds` or `time`.
    pub end: Option<String>,
}

type Ball = [f64; 4]; // x, y, vx, vy

fn hypot(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt() // libm's `hypot` doesn't build to plain JS
}

/// Balls apart from each other, each with a direction.
fn place_balls(rng: &mut Rng, count: usize, speed: f64) -> Result<Vec<Ball>, String> {
    let mut balls: Vec<Ball> = vec![];
    for _ in 0..PLACE_TRIES {
        if balls.len() == count {
            return Ok(balls);
        }
        let x = RADIUS + rng.unit() * (BOARD - 2.0 * RADIUS);
        let y = RADIUS + rng.unit() * (BOARD - 2.0 * RADIUS);
        if balls
            .iter()
            .any(|b| hypot(b[0] - x, b[1] - y) < 2.6 * RADIUS)
        {
            continue;
        }
        let a = rng.unit() * std::f64::consts::PI * 2.0;
        balls.push([x, y, a.cos() * speed, a.sin() * speed]);
    }
    if balls.len() < count {
        return Err("the balls don't fit the board apart from each other".into());
    }
    Ok(balls)
}

/// Moves the balls by `dt` seconds: a turn now and then, the walls, then each other.
fn step_balls(balls: &mut [Ball], dt: f64, rng: &mut Rng) {
    for b in balls.iter_mut() {
        if rng.unit() < dt * TURN_RATE {
            let speed = hypot(b[2], b[3]);
            let a = b[3].atan2(b[2]) + (rng.unit() - 0.5) * 1.2;
            (b[2], b[3]) = (a.cos() * speed, a.sin() * speed);
        }
        b[0] += b[2] * dt;
        b[1] += b[3] * dt;
        if b[0] < RADIUS {
            (b[0], b[2]) = (RADIUS, b[2].abs());
        }
        if b[0] > BOARD - RADIUS {
            (b[0], b[2]) = (BOARD - RADIUS, -b[2].abs());
        }
        if b[1] < RADIUS {
            (b[1], b[3]) = (RADIUS, b[3].abs());
        }
        if b[1] > BOARD - RADIUS {
            (b[1], b[3]) = (BOARD - RADIUS, -b[3].abs());
        }
    }
    for i in 0..balls.len() {
        for j in i + 1..balls.len() {
            let (dx, dy) = (balls[j][0] - balls[i][0], balls[j][1] - balls[i][1]);
            let d = hypot(dx, dy);
            if d > 0.0 && d < 2.0 * RADIUS {
                let (nx, ny) = (dx / d, dy / d);
                let push = (2.0 * RADIUS - d) / 2.0;
                balls[i][0] -= nx * push;
                balls[i][1] -= ny * push;
                balls[j][0] += nx * push;
                balls[j][1] += ny * push;
                let rel = (balls[j][2] - balls[i][2]) * nx + (balls[j][3] - balls[i][3]) * ny;
                if rel < 0.0 {
                    balls[i][2] += rel * nx;
                    balls[i][3] += rel * ny;
                    balls[j][2] -= rel * nx;
                    balls[j][3] -= rel * ny;
                }
            }
        }
    }
}

fn clamped(v: f64) -> i64 {
    round_half_even(v).clamp(RADIUS as i64, BOARD as i64 - RADIUS as i64)
}

fn make_round(rng: &mut Rng, row: &RoundRow, look_ms: i64) -> Result<Round, String> {
    let move_ms = i64::from((row.seconds * 1000.0 + 0.5).floor() as i32);
    let mut balls = place_balls(rng, row.balls, row.speed as f64)?;
    let mut targets = rng.sample(&(0..row.balls).collect::<Vec<_>>(), row.targets);
    targets.sort_unstable();
    let mut paths: Vec<Vec<[i64; 2]>> = balls
        .iter()
        .map(|b| vec![[clamped(b[0]), clamped(b[1])]])
        .collect();
    for _ in 0..move_ms / FRAME_MS {
        for _ in 0..FRAME_MS / STEP_MS {
            step_balls(&mut balls, STEP_MS as f64 / 1000.0, rng);
        }
        for (path, b) in paths.iter_mut().zip(&balls) {
            path.push([clamped(b[0]), clamped(b[1])]);
        }
    }
    Ok(Round {
        targets,
        speed: row.speed,
        look_ms,
        move_ms,
        paths,
    })
}

impl Puzzle {
    /// A round's wait before its picks, off the clock: the last round's result (from the second
    /// round on), then its look and its motion.
    pub fn round_wait_ms(&self, index: usize) -> i64 {
        let r = &self.rounds[index];
        (if index > 0 { self.reveal_ms } else { 0 }) + r.look_ms + r.move_ms
    }

    /// The round on screen's wait gone by at `elapsed_ms`: all of it once the picks are due.
    pub fn waiting_ms(&self, s: &State, elapsed_ms: i64) -> i64 {
        if s.finished || s.round >= self.rounds.len() {
            return 0;
        }
        self.round_wait_ms(s.round)
            .min((elapsed_ms - s.shown_ms).max(0))
    }

    fn round_view(&self, index: usize, shown_ms: i64) -> Value {
        let r = &self.rounds[index];
        json!({"index": index, "balls": r.paths.len(), "targets": r.targets, "look_ms": r.look_ms,
               "move_ms": r.move_ms, "paths": r.paths, "shown_ms": shown_ms})
    }
}

pub struct KeepTrack;

impl Game for KeepTrack {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    const HAS_WAITS: bool = true;

    /// The round's look and motion (and the result before it) gone by: `keep_track.waits`.
    fn waits(p: &Puzzle, s: &State, elapsed_ms: i64) -> i64 {
        p.waiting_ms(s, elapsed_ms)
    }

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(30..=300).contains(&s.time_limit_s)
            || !(1.0..=5.0).contains(&s.look_s)
            || !(1..=10).contains(&s.rounds.len())
            || s.rounds.iter().any(|r| {
                !(3..=12).contains(&r.balls)
                    || !(1..r.balls).contains(&r.targets)
                    || !(20..=250).contains(&r.speed)
                    || !(2.0..=12.0).contains(&r.seconds)
            })
        {
            return Err("time_limit_s 30 to 300, look_s 1 to 5, 1 to 10 rounds of 3 to 12 balls with fewer lit, speed 20 to 250 and seconds 2 to 12".into());
        }
        let look_ms = i64::from((s.look_s * 1000.0 + 0.5).floor() as i32);
        let mut rng = Rng::new(seed);
        Ok(Puzzle {
            board: board(),
            radius: radius(),
            frame_ms: FRAME_MS,
            reveal_ms: REVEAL_MS,
            rounds: s
                .rounds
                .iter()
                .map(|row| make_round(&mut rng, row, look_ms))
                .collect::<Result<_, _>>()?,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.rounds.is_empty()
            && p.time_limit_s > 0
            && p.rounds.iter().all(|r| {
                let balls = r.paths.len();
                !r.targets.is_empty()
                    && r.targets.len() < balls
                    && r.targets.iter().all(|&t| t < balls)
                    && r.targets.iter().collect::<HashSet<_>>().len() == r.targets.len()
                    && r.look_ms >= 0
                    && r.move_ms >= 0
            })
            && state.is_none_or(|s| {
                (s.round < p.rounds.len() || s.finished) && s.results.len() <= p.rounds.len()
            })
    }

    /// Round 1, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            round: 0,
            shown_ms: 0,
            results: vec![],
            finished: false,
            end: None,
        }
    }

    /// The game so far and the round on screen (none at the end): its paths and lit balls. The
    /// round's wait is `look_ms` + `move_ms` (+ `reveal_ms` from the second round on).
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"board": p.board, "radius": p.radius, "frame_ms": p.frame_ms,
               "reveal_ms": p.reveal_ms, "rounds": p.rounds.len(),
               "targets": p.rounds.iter().map(|r| r.targets.len()).collect::<Vec<_>>(),
               "round": if s.finished || s.round >= p.rounds.len() { Value::Null }
                        else { p.round_view(s.round, s.shown_ms) },
               "results": s.results.iter().map(|r| json!({"hits": r.hits})).collect::<Vec<_>>(),
               "finished": s.finished, "end": s.end})
    }

    /// `{round, picks: [ball, …]}`: as many balls as the round lit, for the round on screen
    /// (another `round` is refused, `wrong_round`). The round's wait comes off the clock
    /// (`pause_ms`); the answer serves the next round (`next`). Picks more than 1.5 s past the
    /// clock aren't counted: the game is over (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(pick(p, s, mv, elapsed_ms))
    }

    /// The `rounds` and the `lit` balls of those played, the `hits` and every round's picks, hits
    /// and play time.
    fn result(p: &Puzzle, s: &State) -> Value {
        let lit: usize = p.rounds[..s.results.len()]
            .iter()
            .map(|r| r.targets.len())
            .sum();
        json!({"rounds": p.rounds.len(), "played": s.results.len(), "lit": lit,
               "hits": s.results.iter().map(|r| r.hits).sum::<usize>(),
               "results": s.results, "end": s.end})
    }

    /// Each round played: its lit balls, the picks and the hits.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rounds: Vec<Value> = p
            .rounds
            .iter()
            .zip(&s.results)
            .map(|(r, res)| json!({"targets": r.targets, "picks": res.picks, "hits": res.hits}))
            .collect();
        json!({"rounds": rounds})
    }
}

fn pick(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let asked = whole(mv.get("round"), 0, 1_000)
        .ok_or_else(|| refuse("invalid_move", "Say which round the picks are for."))?;
    if asked as usize != s.round {
        return Err(refuse("wrong_round", "That isn't the round on screen."));
    }
    let r = &p.rounds[s.round];
    let balls = r.paths.len();
    let picks = mv
        .get("picks")
        .and_then(|v| int_list(v, 0, balls as i64 - 1, balls))
        .filter(|l| l.iter().collect::<HashSet<_>>().len() == l.len())
        .ok_or_else(|| refuse("invalid_move", "Picks are the balls tapped, each once."))?;
    if picks.len() != r.targets.len() {
        return Err(refuse(
            "invalid_move",
            format!("Pick {} balls.", r.targets.len()),
        ));
    }
    // waiting isn't on the clock: the round's wait comes off it
    let off = p.waiting_ms(s, elapsed_ms);
    let clock = elapsed_ms - off;
    let limit_ms = p.time_limit_s * 1000;
    if clock > limit_ms + LATE_MS {
        let over = State {
            finished: true,
            end: Some("time".into()),
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"round": s.round, "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let picks: Vec<usize> = picks.iter().map(|&k| k as usize).collect();
    let hits = picks.iter().filter(|k| r.targets.contains(k)).count();
    let mut new = s.clone();
    new.results.push(Played {
        picks: picks.clone(),
        hits,
        ms: clock - s.shown_ms,
    });
    let end = if s.round + 1 >= p.rounds.len() {
        Some("rounds")
    } else if clock >= limit_ms {
        Some("time")
    } else {
        None
    };
    let mut said = json!({"round": s.round, "picks": picks, "targets": r.targets, "hits": hits});
    match end {
        None => {
            new.round = s.round + 1;
            new.shown_ms = clock;
            said["next"] = p.round_view(s.round + 1, clock);
        }
        Some(end) => {
            new.finished = true;
            new.end = Some(end.into());
            said["end"] = json!(end);
        }
    }
    Ok(Step {
        finished: end.is_some(),
        state: new,
        answer: said,
        pause_ms: off,
    })
}
