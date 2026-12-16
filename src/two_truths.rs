//! Two Truths and a Lie: three statements, tap the false one. A step game, one round at a time: each
//! has its own clock, its answer (the lie and why) shows off the clock until `next`, and the hint
//! marks a true statement. The same rules as La Promo's
//! `apps/api/app/games/two_truths/game.py` (tests/contract/two_truths.rs checks them against it).
//! Points (a right pick's and its speed bonus, a wrong one's cost) are the caller's: `result` has
//! the picks and the time of each.
//!
//! `content` is the day as La Promo's `generate` builds it: `{rounds: [{id, category, difficulty,
//! statements, lie, truth_hint, why, source}], relaxed}`, the statements in the day's order, `lie`
//! its place and `truth_hint` the true one the hint marks. Which rounds play on which day stays
//! with the caller.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clock_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { clock_s: 25 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub category: String,
    pub difficulty: String,
    pub statements: Vec<String>,
    pub lie: usize,
    pub truth_hint: usize,
    pub why: String,
    #[serde(default)]
    pub source: Option<String>,
}

/// The day as La Promo keeps it.
#[derive(Deserialize)]
struct Day {
    rounds: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub rounds: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_s: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `right`, `wrong` or `timeout`.
    pub result: String,
    pub choice: Option<usize>,
    /// Milliseconds from the round's serving to its answer.
    pub ms: i64,
}

type State = Run<Entry>;

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.rounds[s.at];
    let truth = s
        .hinted(s.at, "one_truth", "round")
        .map_or(Value::Null, |h| h["truth"].clone());
    json!({"index": s.at, "category": item.category, "statements": item.statements,
           "truth": truth, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.rounds[e.index];
    json!({"index": e.index, "result": e.result, "choice": e.choice, "correct_choice": item.lie,
           "why": item.why, "source": item.source, "ms": e.ms})
}

fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing {
        return Some(json!({"code": "between_rounds"}));
    }
    (elapsed_ms - s.shown_ms > p.clock_s * 1000 + ITEM_GRACE_MS).then(|| json!({"code": "time_up"}))
}

pub struct TwoTruths;

impl Game for TwoTruths {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=900).contains(&s.clock_s) {
            return Err("clock_s is 1 to 900".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            rounds: day.rounds,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.rounds`: each needs statements (two or more), the lie's place and a true statement for the hint".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.rounds.is_empty()
            && p.clock_s > 0
            && p.rounds.iter().all(|i| {
                i.statements.len() >= 2
                    && i.lie < i.statements.len()
                    && i.truth_hint < i.statements.len()
            })
            && state.is_none_or(|s| {
                s.fits(p.rounds.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.rounds.len()
                            && e.choice
                                .is_none_or(|c| c < p.rounds[e.index].statements.len())
                    })
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The round on screen (never the lie), the answers so far and the picks right.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.rounds.len();
        json!({"count": p.rounds.len(), "position": s.at.min(p.rounds.len()),
               "round": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{choice: i}` (the statement thought false), `{choice: null}` once the round's own time is
    /// up (`time_left` before it); `{type: "next"}` ends the reveal, off the clock (`pause_ms`). An
    /// answer after the round's time and 1.5 s is a time out (and the pause is the wait past the
    /// time).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        let count = |r: &str| s.answers.iter().filter(|e| e.result == r).count();
        json!({"right": count("right"), "wrong": count("wrong"), "timeouts": count("timeout"),
               "answered": s.answers.len(), "rounds": p.rounds.len(), "log": s.answers})
    }

    /// Every round of the day with its lie and why, and how the player did (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rounds: Vec<Value> = p
            .rounds
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "category": item.category, "statements": item.statements,
                       "correct_choice": item.lie, "why": item.why, "source": item.source,
                       "choice": e.and_then(|e| e.choice), "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"rounds": rounds})
    }

    /// `one_truth`, once a round, for the round on screen.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "one_truth",
                unavailable: s
                    .hinted(s.at, "one_truth", "round")
                    .map(|_| json!({"code": "used"})),
            }],
        })
    }

    /// `one_truth` marks a true statement of the round on screen.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if key != "one_truth" {
                return Err(refuse("no_hint", "Two Truths and a Lie has no such hint."));
            }
            let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            if let Some(lock) = hint_lock(p, s, elapsed_ms) {
                return Err(refuse(
                    "hint_locked",
                    if lock["code"] == "time_up" {
                        "This round's time is up."
                    } else {
                        "Hints are for the round on screen."
                    },
                ));
            }
            if s.hinted(s.at, "one_truth", "round").is_some() {
                return Err(refuse("used", "You've had this hint already."));
            }
            let hint = json!({"round": s.at, "truth": p.rounds[s.at].truth_hint});
            Ok((s.with_hint("one_truth", &hint), hint))
        })())
    }

    /// A player's own copy: the rounds in an order of their own and each one's statements, the lie
    /// and the hint's true statement keeping their places.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let first = quiz::order(&mut rng, p.rounds.len());
        let rounds = quiz::permuted(&p.rounds, &first)
            .into_iter()
            .map(|mut item| {
                if item.statements.len() >= 2 {
                    let order = quiz::order(&mut rng, item.statements.len());
                    item.statements = quiz::permuted(&item.statements, &order);
                    item.lie = quiz::moved_to(item.lie, &order);
                    item.truth_hint = quiz::moved_to(item.truth_hint, &order);
                }
                item
            })
            .collect();
        Some(Puzzle {
            rounds,
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {rounds: [{id, truth_1, truth_2, lie, why,
    /// category}]}`): a round removed, turned off or edited (bad: build the day again), and what
    /// the build gave up (warn). Without `content`, only what the build gave up.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out: Vec<Value> = p
            .relaxed
            .iter()
            .map(|code| {
                quiz::warn(
                    &format!("relaxed_{code}"),
                    match code.as_str() {
                        "level" => "The bank is short of rounds of a difficulty for this day: it plays some of another.",
                        _ => "Some rounds come back before the no-repeat days are over: add rounds to the bank.",
                    },
                )
            })
            .collect();
        if let Some(now) = quiz::bank_by_id(args, "rounds") {
            let entries: Vec<Option<bool>> = p
                .rounds
                .iter()
                .map(|item| {
                    let found = now.get(&item.id)?;
                    let text = |key: &str| found[key].as_str().unwrap_or("").to_string();
                    let mut then = item.statements.clone();
                    let mut bank = vec![text("truth_1"), text("truth_2"), text("lie")];
                    then.sort();
                    bank.sort();
                    Some(
                        then != bank
                            || item.statements[item.lie] != text("lie")
                            || (item.why.as_str(), item.category.as_str())
                                != (text("why").as_str(), text("category").as_str()),
                    )
                })
                .collect();
            out.extend(quiz::drift(
                &entries,
                "rounds",
                "were removed or turned off",
            ));
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "round", "Answer the round first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let item = &p.rounds[s.at];
    let Some(choice) = mv.get("choice") else {
        return Err(refuse(
            "invalid_move",
            "Pick the statement you think is false.",
        ));
    };
    let picked = if choice.is_null() {
        None
    } else {
        let c = quiz::is_int(Some(choice), 0, item.statements.len() as i64 - 1)
            .ok_or_else(|| refuse("invalid_move", "Pick one of the statements."))?
            as usize;
        let truth = s.hinted(s.at, "one_truth", "round").map(|h| &h["truth"]);
        if truth == Some(&json!(c)) {
            return Err(refuse(
                "invalid_move",
                "The hint marked that statement as true.",
            ));
        }
        Some(c)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let round_ms = p.clock_s * 1000;
    if picked.is_none() {
        quiz::ensure_time_up(t, round_ms)?;
    }
    let late = t > round_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - round_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let result = match picked {
        None => "timeout",
        _ if late => "timeout",
        Some(c) if c == item.lie => "right",
        _ => "wrong",
    };
    let entry = Entry {
        index: s.at,
        result: result.into(),
        choice: if late { None } else { picked },
        ms: t,
    };
    let new = s.answered(entry.clone(), p.rounds.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(result == "right");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
