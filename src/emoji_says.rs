//! Emoji Says: emoji puzzles about Lebanese life; pick the answer. A step game, one puzzle at a
//! time: each has its own clock, its answer shows off the clock until `next`, and the 50 / 50 hint
//! takes wrong answers away. The same rules as La Promo's `apps/api/app/games/emoji_says/game.py`
//! (tests/contract/emoji_says.rs checks them against it). Points (a right pick's and its speed
//! bonus, a wrong one's cost) are the caller's: `result` has the picks and the time of each.
//!
//! `content` is the day as La Promo's `generate` builds it: `{puzzles: [{id, emoji, category,
//! difficulty, choices, answer, fifty}], relaxed}`, the choices in the day's order, `answer` the
//! right one's place and `fifty` the order the hint takes the wrong ones away in. Which puzzles
//! play on which day stays with the caller.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const FIFTY_MAX: usize = 2; // the hint takes this many wrong answers away (one fewer than the wrong ones left)

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clock_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { clock_s: 15 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub emoji: String,
    pub category: String,
    pub difficulty: String,
    pub choices: Vec<String>,
    pub answer: usize,
    pub fifty: Vec<usize>,
}

/// The day as La Promo keeps it.
#[derive(Deserialize)]
struct Day {
    puzzles: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub puzzles: Vec<Item>,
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
    /// Milliseconds from the puzzle's serving to its answer.
    pub ms: i64,
}

type State = Run<Entry>;

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.puzzles[s.at];
    let removed = s
        .hinted(s.at, "fifty", "puzzle")
        .map_or(json!([]), |h| h["removed"].clone());
    json!({"index": s.at, "category": item.category, "emoji": item.emoji, "choices": item.choices,
           "removed": removed, "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.puzzles[e.index];
    json!({"index": e.index, "result": e.result, "choice": e.choice, "correct_choice": item.answer,
           "answer": item.choices[item.answer], "ms": e.ms})
}

fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing {
        return Some(json!({"code": "between_puzzles"}));
    }
    (elapsed_ms - s.shown_ms > p.clock_s * 1000 + ITEM_GRACE_MS).then(|| json!({"code": "time_up"}))
}

pub struct EmojiSays;

impl Game for EmojiSays {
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
            puzzles: day.puzzles,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.puzzles`: each needs two or more choices, the right one's place and the wrong ones' order".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.puzzles.is_empty()
            && p.clock_s > 0
            && p.puzzles.iter().all(|i| {
                i.choices.len() >= 2
                    && i.answer < i.choices.len()
                    && i.fifty
                        .iter()
                        .all(|&w| w < i.choices.len() && w != i.answer)
            })
            && state.is_none_or(|s| {
                s.fits(p.puzzles.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.puzzles.len()
                            && e.choice
                                .is_none_or(|c| c < p.puzzles[e.index].choices.len())
                    })
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The puzzle on screen (never its answer), the answers so far and the picks right.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.puzzles.len();
        json!({"count": p.puzzles.len(), "position": s.at.min(p.puzzles.len()),
               "puzzle": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{choice: i}`, `{choice: null}` once the puzzle's own time is up (`time_left` before it);
    /// `{type: "next"}` ends the reveal, off the clock (`pause_ms`). An answer after the
    /// puzzle's time and 1.5 s is a time out (and the pause is the wait past the time).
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
               "answered": s.answers.len(), "puzzles": p.puzzles.len(), "log": s.answers})
    }

    /// Every puzzle of the day with its right answer and how the player did (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let puzzles: Vec<Value> = p
            .puzzles
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "category": item.category, "emoji": item.emoji,
                       "choices": item.choices, "correct_choice": item.answer,
                       "choice": e.and_then(|e| e.choice), "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"puzzles": puzzles})
    }

    /// `fifty`, once a puzzle, for the puzzle on screen.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "fifty",
                unavailable: s
                    .hinted(s.at, "fifty", "puzzle")
                    .map(|_| json!({"code": "used"})),
            }],
        })
    }

    /// `fifty` takes wrong answers of the puzzle on screen away: two, or one of three answers (the
    /// right one never stays alone).
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if key != "fifty" {
                return Err(refuse("no_hint", "Emoji Says has no such hint."));
            }
            let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            if let Some(lock) = hint_lock(p, s, elapsed_ms) {
                return Err(refuse(
                    "hint_locked",
                    if lock["code"] == "time_up" {
                        "This puzzle's time is up."
                    } else {
                        "Hints are for the puzzle on screen."
                    },
                ));
            }
            if s.hinted(s.at, "fifty", "puzzle").is_some() {
                return Err(refuse("used", "You've had this hint already."));
            }
            let wrong = &p.puzzles[s.at].fifty;
            let take = FIFTY_MAX.min(wrong.len().saturating_sub(1)).max(1);
            let mut removed: Vec<usize> = wrong.iter().take(take).copied().collect();
            removed.sort_unstable();
            let hint = json!({"puzzle": s.at, "removed": removed});
            Ok((s.with_hint("fifty", &hint), hint))
        })())
    }

    /// A player's own copy: the puzzles in an order of their own and each one's choices, the right
    /// answer and the 50 / 50's wrong ones keeping their places.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let first = quiz::order(&mut rng, p.puzzles.len());
        let puzzles = quiz::permuted(&p.puzzles, &first)
            .into_iter()
            .map(|mut item| {
                if item.choices.len() >= 2 {
                    let order = quiz::order(&mut rng, item.choices.len());
                    item.choices = quiz::permuted(&item.choices, &order);
                    item.answer = quiz::moved_to(item.answer, &order);
                    item.fifty = item
                        .fifty
                        .iter()
                        .map(|&w| quiz::moved_to(w, &order))
                        .collect();
                }
                item
            })
            .collect();
        Some(Puzzle {
            puzzles,
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {puzzles: [{id, emoji, answer, wrong,
    /// category}]}`): a puzzle removed, turned off or edited (bad: build the day again), and what
    /// the build gave up (warn). Without `content`, only what the build gave up.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out: Vec<Value> = p
            .relaxed
            .iter()
            .map(|code| {
                quiz::warn(
                    &format!("relaxed_{code}"),
                    match code.as_str() {
                        "level" => "The bank is short of puzzles of a difficulty for this day: it plays some of another.",
                        _ => "Some puzzles come back before the no-repeat days are over: add puzzles to the bank.",
                    },
                )
            })
            .collect();
        if let Some(now) = quiz::bank_by_id(args, "puzzles") {
            let entries: Vec<Option<bool>> = p
                .puzzles
                .iter()
                .map(|item| {
                    let found = now.get(&item.id)?;
                    let wrong: Vec<&str> = found["wrong"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let listed = |c: &String| {
                        Some(c.as_str()) == found["answer"].as_str() || wrong.contains(&c.as_str())
                    };
                    Some(
                        found["emoji"] != json!(item.emoji)
                            || found["answer"] != json!(item.choices[item.answer])
                            || !item.choices.iter().all(listed)
                            || found["category"] != json!(item.category),
                    )
                })
                .collect();
            out.extend(quiz::drift(
                &entries,
                "puzzles",
                "were removed or turned off",
            ));
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "puzzle", "Answer the puzzle first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let item = &p.puzzles[s.at];
    let Some(choice) = mv.get("choice") else {
        return Err(refuse("invalid_move", "Pick an answer."));
    };
    let picked = if choice.is_null() {
        None
    } else {
        let c = quiz::is_int(Some(choice), 0, item.choices.len() as i64 - 1)
            .ok_or_else(|| refuse("invalid_move", "Pick one of the answers."))?
            as usize;
        let removed = s.hinted(s.at, "fifty", "puzzle").map(|h| &h["removed"]);
        if removed.is_some_and(|r| r.as_array().is_some_and(|r| r.contains(&json!(c)))) {
            return Err(refuse("invalid_move", "50 / 50 took that answer away."));
        }
        Some(c)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let puzzle_ms = p.clock_s * 1000;
    if picked.is_none() {
        quiz::ensure_time_up(t, puzzle_ms)?;
    }
    let late = t > puzzle_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - puzzle_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let result = match picked {
        None => "timeout",
        _ if late => "timeout",
        Some(c) if c == item.answer => "right",
        _ => "wrong",
    };
    let entry = Entry {
        index: s.at,
        result: result.into(),
        choice: if late { None } else { picked },
        ms: t,
    };
    let new = s.answered(entry.clone(), p.puzzles.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(result == "right");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
