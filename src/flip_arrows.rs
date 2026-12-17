//! Flip Arrows: go the way a white arrow points, the opposite way for a yellow one, as many as the
//! clock allows. A step game: each answer is a move. The same rules as La Promo's
//! `apps/api/app/games/flip_arrows/game.py` (tests/contract/flip_arrows.rs checks them against it).
//! Points are the caller's, and so is the end at 1,000: a game it ends that way is over though the
//! engine's `finished` says no.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DIRS: [&str; 4] = ["up", "right", "down", "left"];
const ARROWS_PER_SECOND: usize = 5; // the day's arrows: more than anyone answers in the time
const LATE_MS: i64 = 1_500; // an answer sent as the clock ran out still counts if it comes this soon after
const FAST_ANSWERS: usize = 40; // answers a game needs to be read for speed (`timing`) …
const FAST_GAP_MS: i64 = 200; // … and a mean gap under this between them is quicker than a person plays

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: usize,
    pub yellow_pct: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 40,
            yellow_pct: 35,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Arrow {
    pub dir: String,
    pub yellow: bool,
}

/// La Promo's content (the arrows) and the clock the answers are judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub arrows: Vec<Arrow>,
    #[serde(default = "forty")]
    pub time_limit_s: i64,
}

fn forty() -> i64 {
    40
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The arrow on screen (the ones before it are answered).
    pub at: usize,
    pub streak: usize,
    pub best_streak: usize,
    pub right: usize,
    pub wrong: usize,
    /// Each answer: [the clock, 1 right | 0 wrong].
    pub log: Vec<[i64; 2]>,
    pub finished: bool,
    /// `arrows` (the last one answered) or `time`.
    pub end: Option<String>,
}

fn opposite(dir: &str) -> &'static str {
    match dir {
        "up" => "down",
        "down" => "up",
        "left" => "right",
        _ => "left",
    }
}

/// The right answer: the arrow's way, the opposite one for a yellow arrow.
pub fn expected(a: &Arrow) -> &str {
    if a.yellow { opposite(&a.dir) } else { &a.dir }
}

pub struct FlipArrows;

impl Game for FlipArrows {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// The arrows: a direction (fewer repeats in a row) and its colour.
    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(20..=120).contains(&s.time_limit_s) || s.yellow_pct > 80 {
            return Err("time_limit_s is 20 to 120, yellow_pct 0 to 80".into());
        }
        let mut rng = Rng::new(seed);
        let mut previous = "";
        let arrows = (0..s.time_limit_s * ARROWS_PER_SECOND)
            .map(|_| {
                let mut dir = *rng.pick(&DIRS);
                while dir == previous && rng.unit() < 0.5 {
                    dir = *rng.pick(&DIRS);
                }
                previous = dir;
                Arrow {
                    dir: dir.to_string(),
                    yellow: rng.unit() * 100.0 < f64::from(s.yellow_pct),
                }
            })
            .collect();
        Ok(Puzzle {
            arrows,
            time_limit_s: s.time_limit_s as i64,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.arrows.is_empty()
            && p.arrows.iter().all(|a| DIRS.contains(&a.dir.as_str()))
            && p.time_limit_s > 0
            && state.is_none_or(|s| s.at < p.arrows.len() || s.finished)
    }

    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            streak: 0,
            best_streak: 0,
            right: 0,
            wrong: 0,
            log: vec![],
            finished: false,
            end: None,
        }
    }

    /// The whole sequence (nothing in it is secret) and the game so far.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"arrows": p.arrows, "at": s.at, "streak": s.streak, "right": s.right,
               "wrong": s.wrong, "finished": s.finished, "end": s.end})
    }

    /// `{index, answer}`: `answer` is `up`, `right`, `down` or `left`, for the arrow on screen
    /// (another `index` is refused, `wrong_arrow`, so a move sent twice never answers the next).
    /// An answer more than 1.5 s past the clock isn't counted: the game is over (`time_up`). The
    /// answer says `right` or `wrong` and the `streak` after it.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    /// `right` and `wrong` answers, the `best_streak` and how it `end`ed.
    fn result(_p: &Puzzle, s: &State) -> Value {
        json!({"right": s.right, "wrong": s.wrong, "answers": s.right + s.wrong,
               "best_streak": s.best_streak, "end": s.end, "log": s.log})
    }

    fn reveal(_p: &Puzzle, s: &State) -> Value {
        json!({"right": s.right, "wrong": s.wrong, "best_streak": s.best_streak})
    }

    /// No floor. `fast_play`: 40 answers or more whose mean gap is under 200 ms.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let mut fast = json!({});
        if let Some(s) = s.filter(|s| s.log.len() >= FAST_ANSWERS) {
            let gaps = (s.log.len() - 1) as i64;
            let span = s.log[s.log.len() - 1][0] - s.log[0][0];
            if span < FAST_GAP_MS * gaps {
                fast["quick_answers"] = json!(format!(
                    "{} answers {} ms apart on average",
                    s.log.len(),
                    round_half_even(span as f64 / gaps as f64)
                ));
            }
        }
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("index"), 0, 100_000)
        .ok_or_else(|| refuse("invalid_move", "Say which arrow you answer (its index)."))?;
    if index as usize != s.at {
        return Err(refuse("wrong_arrow", "That isn't the arrow on screen."));
    }
    let given = mv.get("answer").and_then(Value::as_str).unwrap_or("");
    if !DIRS.contains(&given) {
        return Err(refuse("invalid_move", "Answer up, right, down or left."));
    }
    let limit_ms = p.time_limit_s * 1000;
    if elapsed_ms > limit_ms + LATE_MS {
        let over = State {
            finished: true,
            end: Some("time".into()),
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"index": s.at, "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let right = given == expected(&p.arrows[s.at]);
    let streak = if right { s.streak + 1 } else { 0 };
    let end = if s.at + 1 >= p.arrows.len() {
        Some("arrows")
    } else if elapsed_ms >= limit_ms {
        Some("time")
    } else {
        None
    };
    let mut log = s.log.clone();
    log.push([elapsed_ms, i64::from(right)]);
    let state = State {
        at: s.at + 1,
        streak,
        best_streak: s.best_streak.max(streak),
        right: s.right + usize::from(right),
        wrong: s.wrong + usize::from(!right),
        log,
        finished: end.is_some(),
        end: end.map(String::from),
    };
    let mut said =
        json!({"index": s.at, "result": if right { "right" } else { "wrong" }, "streak": streak});
    if let Some(end) = &state.end {
        said["end"] = json!(end);
    }
    Ok(Step {
        finished: state.finished,
        state,
        answer: said,
        pause_ms: 0,
    })
}
