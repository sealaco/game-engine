//! Number Chain: a start number, then operations flash one by one; type where the chain ends. A step
//! game: the caller asks for each chain (`next`), the rules time it from then and judge the answer;
//! no answer is taken before the flash is over. The same rules as La Promo's
//! `apps/api/app/games/number_chain/game.py` (tests/contract/number_chain.rs checks them against
//! it). A chain's points are the caller's.

use crate::game::{Game, Moved, Refused, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const START_WAIT_MS: i64 = 700; // a blank before the chain's first number
const BLANK_MS: i64 = 150; // a blank between two flashes
const BETWEEN_MAX_MS: i64 = 15_000; // a chain's answer shows off the clock, up to this long, until "next"
const EARLY_MS: i64 = 1_000; // an answer may come this much before the flash is over (the clocks differ)
const MAX_DIGITS: usize = 6;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub rounds: usize,
    /// The first chain's steps.
    pub steps: usize,
    /// One more step each round.
    pub grow: bool,
    pub max_number: i64,
    /// `+-`, `+-*` or `+-*/`.
    pub ops: String,
    pub step_ms: i64,
    pub show_chain: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 180,
            rounds: 5,
            steps: 3,
            grow: true,
            max_number: 60,
            ops: "+-*".into(),
            step_ms: 2200,
            show_chain: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Op {
    pub op: String,
    pub k: i64,
    pub value: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Chain {
    pub start: i64,
    pub steps: Vec<Op>,
    pub answer: i64,
}

/// La Promo's content, and the game's clock (the answers are judged against it).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub chains: Vec<Chain>,
    pub step_ms: i64,
    pub show_chain: bool,
    #[serde(default = "three_minutes")]
    pub time_limit_s: i64,
}

fn three_minutes() -> i64 {
    180
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Answered {
    pub chain: usize,
    pub given: i64,
    pub right: bool,
    pub value: i64,
    /// Milliseconds from the chain's serving to its answer.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The chain on screen, or the next one to serve.
    pub at: usize,
    /// Chain `at` was served and isn't answered yet.
    pub showing: bool,
    pub shown_ms: Option<i64>,
    /// The clock when the last chain was answered.
    pub answered_ms: Option<i64>,
    pub log: Vec<Answered>,
    pub finished: bool,
    /// `done` (every chain answered) or `time`.
    pub end: Option<String>,
}

/// A start number and `length` steps, every running total a whole number from 1 to `top`; an
/// operation never twice in a row while another is possible.
fn make_chain(rng: &mut Rng, length: usize, top: i64, ops: &str) -> Chain {
    let add_max = 5.max(round_half_even(top as f64 * 0.3));
    let mut cur = rng.between(2, 3.max(top / 3));
    let start = cur;
    let mut steps = vec![];
    let mut prev = "";
    for _ in 0..length {
        let mut options: Vec<(&str, i64)> = vec![];
        if ops.contains('+') && cur < top {
            options.push(("+", rng.between(1, add_max.min(top - cur))));
        }
        if ops.contains('-') && cur > 1 {
            options.push(("−", rng.between(1, add_max.min(cur - 1))));
        }
        if ops.contains('*') && cur * 2 <= top {
            options.push(("×", rng.between(2, 9.min(top / cur))));
        }
        if ops.contains('/') {
            let divisors: Vec<i64> = (2..10).filter(|d| cur % d == 0).collect();
            if !divisors.is_empty() {
                options.push(("÷", *rng.pick(&divisors)));
            }
        }
        let fresh: Vec<(&str, i64)> = options.iter().copied().filter(|o| o.0 != prev).collect();
        let pool = if fresh.is_empty() { &options } else { &fresh };
        let (op, k) = if pool.is_empty() {
            ("+", 1)
        } else {
            *rng.pick(pool)
        };
        cur = match op {
            "+" => cur + k,
            "−" => cur - k,
            "×" => cur * k,
            _ => cur / k,
        };
        steps.push(Op {
            op: op.into(),
            k,
            value: cur,
        });
        prev = op;
    }
    Chain {
        start,
        steps,
        answer: cur,
    }
}

impl Puzzle {
    /// How long a chain of `steps` steps flashes: a blank, its start number, then each step after
    /// a blank.
    pub fn flash_ms(&self, steps: usize) -> i64 {
        START_WAIT_MS + self.step_ms + steps as i64 * (BLANK_MS + self.step_ms)
    }
}

/// The answer typed, as a whole number from 0 (digits only).
fn given(value: Option<&Value>) -> Result<i64, Refused> {
    let said = match value {
        Some(Value::Number(n)) => n
            .as_i64()
            .filter(|&v| (0..10_i64.pow(MAX_DIGITS as u32)).contains(&v)),
        Some(Value::String(t)) => {
            let t = t.trim();
            (!t.is_empty() && t.len() <= MAX_DIGITS && t.bytes().all(|b| b.is_ascii_digit()))
                .then(|| t.parse().unwrap())
        }
        _ => None,
    };
    said.ok_or_else(|| {
        refuse(
            "invalid_answer",
            format!("Type a whole number of up to {MAX_DIGITS} digits."),
        )
    })
}

pub struct NumberChain;

impl Game for NumberChain {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || !(1..=10).contains(&s.rounds)
            || !(2..=12).contains(&s.steps)
            || !(20..=500).contains(&s.max_number)
            || !(500..=4000).contains(&s.step_ms)
            || !["+-", "+-*", "+-*/"].contains(&s.ops.as_str())
        {
            return Err("time_limit_s 10 to 900, rounds 1 to 10, steps 2 to 12, max_number 20 to 500, step_ms 500 to 4000, ops +-, +-* or +-*/".into());
        }
        let mut rng = Rng::new(seed);
        Ok(Puzzle {
            chains: (0..s.rounds)
                .map(|r| {
                    let length = s.steps + if s.grow { r } else { 0 };
                    make_chain(&mut rng, length, s.max_number, &s.ops)
                })
                .collect(),
            step_ms: s.step_ms,
            show_chain: s.show_chain,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.chains.is_empty()
            && state.is_none_or(|s| {
                (s.at < p.chains.len() || s.finished && !s.showing)
                    && s.log.iter().all(|a| a.chain < p.chains.len())
            })
    }

    /// No chain served yet: the caller asks for the first with `next` as the game opens.
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            showing: false,
            shown_ms: None,
            answered_ms: None,
            log: vec![],
            finished: false,
            end: None,
        }
    }

    /// The game so far. A chain on screen comes without its steps: a resumed game goes on to its
    /// answer (they show only in `next`'s answer, for the flash).
    fn view(p: &Puzzle, s: &State) -> Value {
        let showing = s.showing && !s.finished;
        let answers: Vec<Value> = s
            .log
            .iter()
            .map(
                |e| json!({"chain": e.chain, "given": e.given, "right": e.right, "value": e.value}),
            )
            .collect();
        json!({"chains": p.chains.iter().map(|c| c.steps.len()).collect::<Vec<_>>(),
               "at": s.at,
               "chain": if showing { json!({"index": s.at, "steps": p.chains[s.at].steps.len()}) } else { Value::Null },
               "answers": answers, "step_ms": p.step_ms, "finished": s.finished, "end": s.end})
    }

    /// `{type: "next"}` serves the next chain, with its steps (the time its answer showed comes off
    /// the clock: `pause_ms`). `{chain: i, answer: "42"}` answers the chain on screen (`i` names
    /// it, so a move sent twice never answers the next); the answer says whether it was `right`.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The `chains`, their `lengths` in steps, how many are `right` and every answer.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"chains": p.chains.len(), "lengths": p.chains.iter().map(|c| c.steps.len()).collect::<Vec<_>>(),
               "right": s.log.iter().filter(|e| e.right).count(), "answers": s.log, "end": s.end})
    }

    /// The chains the player saw, with their answers and what they typed (null: not answered). A
    /// chain never served stays hidden: it is a classmate's to play.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let on_screen = if s.showing { s.at as i64 } else { -1 };
        let chains: Vec<Value> = p
            .chains
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let typed = s.log.iter().find(|e| e.chain == i);
                if typed.is_none() && i as i64 != on_screen {
                    return json!({"reached": false});
                }
                json!({"start": c.start, "steps": c.steps, "answer": c.answer,
                       "given": typed.map(|e| e.given), "right": typed.is_some_and(|e| e.right),
                       "reached": typed.is_some()})
            })
            .collect();
        json!({"chains": chains})
    }
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("next") {
        return next(p, s, elapsed_ms);
    }
    if !s.showing {
        return Err(refuse("no_chain", "Ask for the next chain first."));
    }
    let index = whole(mv.get("chain"), 0, 1_000).ok_or_else(|| {
        refuse(
            "invalid_move",
            "Say which chain you answer, and what you typed.",
        )
    })?;
    if index as usize != s.at {
        return Err(refuse("wrong_chain", "That isn't the chain on screen."));
    }
    let chain = &p.chains[s.at];
    let said = given(mv.get("answer"))?;
    let took = (elapsed_ms - s.shown_ms.unwrap_or(0)).max(0);
    if took < p.flash_ms(chain.steps.len()) - EARLY_MS {
        return Err(refuse(
            "too_early",
            "Wait until the chain has finished showing.",
        ));
    }
    let right = said == chain.answer;
    let mut new = s.clone();
    new.log.push(Answered {
        chain: s.at,
        given: said,
        right,
        value: chain.answer,
        ms: took,
    });
    new.at = s.at + 1;
    new.showing = false;
    new.shown_ms = None;
    new.answered_ms = Some(elapsed_ms);
    if new.at >= p.chains.len() {
        (new.finished, new.end) = (true, Some("done".into()));
    } else if elapsed_ms >= p.time_limit_s * 1000 {
        // in the grace: it counts, then over
        (new.finished, new.end) = (true, Some("time".into()));
    }
    let mut answer = json!({"chain": s.at, "given": said, "right": right, "value": chain.answer,
                            "end": new.end});
    if p.show_chain {
        answer["start"] = json!(chain.start);
        answer["steps"] = json!(chain.steps);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer,
        pause_ms: 0,
    })
}

fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if s.showing {
        return Err(refuse(
            "chain_on_screen",
            "Answer the chain on screen first.",
        ));
    }
    let pause = s
        .answered_ms
        .map_or(0, |a| BETWEEN_MAX_MS.min((elapsed_ms - a).max(0)));
    let clock = elapsed_ms - pause;
    let mut new = s.clone();
    if clock >= p.time_limit_s * 1000 {
        (new.finished, new.end) = (true, Some("time".into()));
        return Ok(Step {
            state: new,
            answer: json!({"end": "time"}),
            finished: true,
            pause_ms: pause,
        });
    }
    (new.showing, new.shown_ms) = (true, Some(clock));
    let chain = &p.chains[s.at];
    let ops: Vec<Value> = chain
        .steps
        .iter()
        .map(|x| json!({"op": x.op, "k": x.k}))
        .collect();
    Ok(Step {
        answer: json!({"chain": {"index": s.at, "start": chain.start, "ops": ops,
                                 "steps": chain.steps.len(), "step_ms": p.step_ms,
                                 "wait_ms": START_WAIT_MS, "blank_ms": BLANK_MS,
                                 "flash_ms": p.flash_ms(chain.steps.len()), "shown_ms": clock}}),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}
