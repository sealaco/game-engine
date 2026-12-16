//! Quick-Fire: multiple-choice questions, one at a time, a right answer's points plus a speed
//! bonus, a wrong one's points lost. A step game: each question has its own clock (or the whole game
//! one), the reveal between questions is off the clock until `next`. The same rules as La Promo's
//! `apps/api/app/games/daily_quiz/game.py` (tests/contract/daily_quiz.rs checks them against it).
//! Points are the caller's: `result` has the rights, the wrongs and each answer's time.
//!
//! `content` is the day as La Promo's `generate` builds it: `{assignment, count, questions: [{id,
//! category, prompt, choices, correct_index, difficulty, keep_order}], relaxed}`. **A player plays
//! their own copy of it** (`copy`, from the seed La Promo gives them): their questions in an order
//! of their own and each one's four choices too (unless `keep_order`), or, when `assignment` is
//! `own`, their own `count` questions of the day's larger set. The copy's questions carry `orig`
//! (the question's place in the day) and `perm` (their choices' places in the day's): a pick is
//! `perm[choice]` in the day's order. `start` plays a puzzle as it is, so a player's puzzle is
//! `copy`'s. Which questions play on which day stays with the caller.

use crate::game::{Game, Moved, playing, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CHOICES: usize = 4;
/// A right answer quicker than a person reads the question is flagged for review.
const FAST_RIGHT_MS: i64 = 500;
const DIFFICULTIES: [&str; 3] = ["easy", "medium", "hard"];

/// How many questions of each difficulty a game has.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Mix {
    pub easy: usize,
    pub medium: usize,
    pub hard: usize,
}

impl Default for Mix {
    fn default() -> Self {
        Mix {
            easy: 3,
            medium: 3,
            hard: 2,
        }
    }
}

impl Mix {
    fn of(&self, difficulty: &str) -> usize {
        match difficulty {
            "easy" => self.easy,
            "medium" => self.medium,
            _ => self.hard,
        }
    }

    /// The mix scaled to `size` questions by largest remainders (ties: easy first).
    fn scaled(&self, size: usize) -> [usize; 3] {
        let total = self.easy + self.medium + self.hard;
        if total == 0 {
            return [0; 3];
        }
        let mut out = [0usize; 3];
        let mut rest = [0usize; 3];
        for (i, d) in DIFFICULTIES.iter().enumerate() {
            out[i] = self.of(d) * size / total;
            rest[i] = self.of(d) * size % total;
        }
        let mut by_rest = [0usize, 1, 2];
        by_rest.sort_by_key(|&i| std::cmp::Reverse(rest[i]));
        for &i in by_rest.iter().take(size - out.iter().sum::<usize>()) {
            out[i] += 1;
        }
        out
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `per` (a clock for each question) or `total` (one for the whole game).
    pub clock_mode: String,
    /// Seconds a question (`per`) or a game (`total`).
    pub time_s: i64,
    /// Questions a player plays (of a day's set, for `own`).
    pub question_count: usize,
    pub difficulty_mix: Mix,
    pub max_per_category: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_mode: "per".into(),
            time_s: 15,
            question_count: 8,
            difficulty_mix: Mix::default(),
            max_per_category: 2,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub category: String,
    pub prompt: String,
    pub choices: Vec<String>,
    pub correct_index: usize,
    pub difficulty: String,
    #[serde(default)]
    pub keep_order: bool,
    /// In a player's copy: the question's place in the day's set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig: Option<usize>,
    /// In a player's copy: each choice's place in the day's choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perm: Option<Vec<usize>>,
}

#[derive(Deserialize)]
struct Day {
    #[serde(default = "same")]
    assignment: String,
    #[serde(default)]
    count: Option<usize>,
    questions: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

fn same() -> String {
    "same".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    /// `same` or `own`.
    pub assignment: String,
    pub count: usize,
    pub questions: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_mode: String,
    pub time_s: i64,
    pub difficulty_mix: Mix,
    pub max_per_category: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    /// The question's place in the puzzle.
    pub index: usize,
    /// `right`, `wrong` or `timeout`.
    pub result: String,
    /// The choice picked, in the order shown (null: a time out).
    pub choice: Option<usize>,
    pub ms: i64,
}

type State = Run<Entry>;

fn shown(p: &Puzzle, at: usize) -> Value {
    let q = &p.questions[at];
    json!({"prompt": q.prompt, "category": q.category, "choices": q.choices})
}

fn answered(p: &Puzzle, s: &State) -> Vec<Value> {
    s.answers
        .iter()
        .map(|e| {
            json!({"position": e.index, "result": e.result, "choice": e.choice,
                   "correct_choice": p.questions[e.index].correct_index})
        })
        .collect()
}

/// A bank question as a day keeps it, or None when it can't play (La Promo's `playable`).
fn kept(q: &Value) -> Option<Item> {
    let text = |k: &str| quiz::id_text(&q[k]);
    let choices: Vec<String> = q["choices"].as_array()?.iter().map(quiz::id_text).collect();
    let difficulty = q["difficulty"].as_str()?.to_string();
    Some(Item {
        id: text("id"),
        category: text("category"),
        prompt: text("prompt"),
        correct_index: usize::try_from(q["correct_index"].as_i64()?).ok()?,
        difficulty,
        keep_order: q["keep_order"].as_bool().unwrap_or(false)
            || q["keep_order"].as_i64().is_some_and(|n| n != 0),
        choices,
        orig: None,
        perm: None,
    })
    .filter(|i| {
        DIFFICULTIES.contains(&i.difficulty.as_str())
            && i.choices.len() == CHOICES
            && i.correct_index < CHOICES
    })
}

/// La Promo's `draw`: each difficulty's `needs` from `pool` (indexes), at most `cap` of one
/// category; the category limit and the mix are given up, in turn, when the pool is short.
fn draw(
    rng: &mut Rng,
    items: &[Item],
    pool: &[usize],
    needs: [usize; 3],
    cap: usize,
) -> Vec<usize> {
    let shuffled = |rng: &mut Rng, list: Vec<usize>| {
        let mut list = list;
        list.sort_by(|&a, &b| items[a].id.cmp(&items[b].id));
        rng.shuffle(&mut list);
        list
    };
    let by_difficulty: Vec<Vec<usize>> = DIFFICULTIES
        .iter()
        .map(|d| {
            shuffled(
                rng,
                pool.iter()
                    .copied()
                    .filter(|&i| items[i].difficulty == *d)
                    .collect(),
            )
        })
        .collect();
    let mut chosen: Vec<usize> = vec![];
    let count = |chosen: &[usize], category: &str| {
        chosen
            .iter()
            .filter(|&&i| items[i].category == category)
            .count()
    };
    let mut short = 0;
    for (d, need) in needs.iter().enumerate() {
        let mut mine = 0;
        for &i in &by_difficulty[d] {
            if mine < *need && count(&chosen, &items[i].category) < cap {
                chosen.push(i);
                mine += 1;
            }
        }
        for &i in &by_difficulty[d] {
            if mine < *need && !chosen.contains(&i) {
                chosen.push(i);
                mine += 1;
            }
        }
        short += need - mine;
    }
    if short > 0 {
        let rest = shuffled(
            rng,
            pool.iter()
                .copied()
                .filter(|i| !chosen.contains(i))
                .collect(),
        );
        chosen.extend(rest.into_iter().take(short));
    }
    chosen
}

pub struct QuickFire;

impl Game for QuickFire {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Without `count` in the content, a day plays all its questions (`same`) or
    /// `settings.question_count` of them (`own`).
    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !["per", "total"].contains(&s.clock_mode.as_str())
            || !(3..=900).contains(&s.time_s)
            || s.max_per_category == 0
        {
            return Err("clock_mode is per or total, time_s 3 to 900".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let own = day.assignment == "own";
        let p = Puzzle {
            count: day.count.unwrap_or(if own {
                s.question_count
            } else {
                day.questions.len()
            }),
            assignment: day.assignment,
            questions: day.questions,
            relaxed: day.relaxed,
            clock_mode: s.clock_mode.clone(),
            time_s: s.time_s,
            difficulty_mix: s.difficulty_mix.clone(),
            max_per_category: s.max_per_category,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.questions`: each needs four choices, the right one's place and a difficulty".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        ["same", "own"].contains(&p.assignment.as_str())
            && ["per", "total"].contains(&p.clock_mode.as_str())
            && !p.questions.is_empty()
            && p.time_s > 0
            && p.questions
                .iter()
                .all(|q| q.choices.len() == CHOICES && q.correct_index < CHOICES)
            && state.is_none_or(|s| {
                s.fits(p.questions.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.questions.len() && e.choice.is_none_or(|c| c < CHOICES)
                    })
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The question on screen (never its answer) and the answers so far (`choice` and
    /// `correct_choice` in the order shown).
    fn view(p: &Puzzle, s: &State) -> Value {
        let n = p.questions.len();
        let finished = s.finished || s.at >= n;
        json!({"count": n, "position": s.at.min(n),
               "question": if finished { Value::Null } else { shown(p, s.at) },
               "shown_at_ms": s.shown_ms, "revealing": s.revealing && !finished,
               "answered": answered(p, s), "finished": finished})
    }

    /// `{choice: i}` answers the question on screen (`{choice: null}` once its own time is up:
    /// `time_left` before it, and none with one clock for the game); `{type: "next"}` ends the
    /// reveal, off the clock (`pause_ms`), and serves the next. An answer after the question's time
    /// and 1.5 s is a time out; with one clock for the game, after it, the game's last.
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
               "answered": s.answers.len(), "questions": p.questions.len(), "log": s.answers})
    }

    /// Every question of the puzzle with its right choice and the player's (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let questions: Vec<Value> = (0..p.questions.len())
            .map(|i| {
                let e = s.answers.iter().find(|e| e.index == i);
                let mut q = shown(p, i);
                q["correct_choice"] = json!(p.questions[i].correct_index);
                q["choice"] = json!(e.and_then(|e| e.choice));
                q["result"] = json!(e.map(|e| &e.result));
                q
            })
            .collect();
        json!({"questions": questions})
    }

    /// Right answers in under 500 ms: faster than anyone reads the question (`min_time_ms` is 0).
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let quick: Vec<i64> = s.map_or(vec![], |s| {
            s.answers
                .iter()
                .filter(|e| e.result == "right" && e.ms < FAST_RIGHT_MS)
                .map(|e| e.ms)
                .collect()
        });
        let fast = match quick.iter().min() {
            None => json!({}),
            Some(least) => json!({"quick_answers": format!(
                "{} right in under {FAST_RIGHT_MS} ms (fastest {least})", quick.len())}),
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    /// A player's own copy of the day: `same`, all its questions in an order of their own;
    /// `own`, `count` of its set by the game's mix and the most of one category, in an order of
    /// their own. Each question's choices are in an order of their own too, unless `keep_order`.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let n = p.questions.len();
        let picked: Vec<usize> = if p.assignment == "same" {
            quiz::order(&mut rng, n)
        } else {
            let count = p.count.min(n);
            let pool: Vec<usize> = (0..n).collect();
            let mut mine = draw(
                &mut rng,
                &p.questions,
                &pool,
                p.difficulty_mix.scaled(count),
                p.max_per_category,
            );
            rng.shuffle(&mut mine);
            mine
        };
        let questions = picked
            .into_iter()
            .map(|orig| {
                let mut q = p.questions[orig].clone();
                let perm = if q.keep_order {
                    (0..q.choices.len()).collect()
                } else {
                    quiz::order(&mut rng, q.choices.len())
                };
                q.choices = quiz::permuted(&q.choices, &perm);
                q.correct_index = quiz::moved_to(q.correct_index, &perm);
                q.orig = Some(orig);
                q.perm = Some(perm);
                q
            })
            .collect();
        Some(Puzzle {
            questions,
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {questions: [{id, category, prompt,
    /// choices, correct_index, difficulty, keep_order}]}`): a question that can't play any more
    /// or was edited (bad: build the day again), and what the build gave up (warn).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out: Vec<Value> = p
            .relaxed
            .iter()
            .map(|code| {
                quiz::warn(
                    &format!("relaxed_{code}"),
                    match code.as_str() {
                        "category" => "The bank couldn't keep to the most questions of one category: some categories come more often today.",
                        "repeat" => "Some questions come back before the no-repeat days are over: add questions to the bank.",
                        "mix" => "The bank is short of a difficulty: today's mix of easy, medium and hard differs.",
                        _ => "The bank is short: today's set has fewer questions than the settings ask.",
                    },
                )
            })
            .collect();
        if let Some(list) = args
            .get("content")
            .and_then(|c| c.get("questions"))
            .and_then(Value::as_array)
        {
            let now: Vec<Item> = list.iter().filter_map(kept).collect();
            let entries: Vec<Option<bool>> = p
                .questions
                .iter()
                .map(|q| {
                    let found = now.iter().find(|f| f.id == q.id)?;
                    Some(found != q)
                })
                .collect();
            out.extend(quiz::drift(
                &entries,
                "questions",
                "can't play any more (switched off, or no difficulty)",
            ));
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if let Some(mut next) = s.start_move(
        mv,
        elapsed_ms,
        "question",
        "Answer the question first.",
        |r| shown(p, r.at),
    )? {
        next.answer = json!({"position": next.state.at, "question": shown(p, next.state.at),
                             "shown_at_ms": next.state.shown_ms});
        return Ok(next);
    }
    let Some(raw) = mv.get("choice") else {
        return Err(refuse("invalid_move", "Pick one of the answers."));
    };
    let total = p.clock_mode == "total";
    let timed_out = raw.is_null();
    if timed_out && total {
        return Err(refuse("invalid_move", "Pick one of the answers."));
    }
    let choice = if timed_out {
        None
    } else {
        Some(
            quiz::is_int(Some(raw), 0, CHOICES as i64 - 1)
                .ok_or_else(|| refuse("invalid_move", "Pick one of the answers."))?
                as usize,
        )
    };
    let q = &p.questions[s.at];
    let t = (elapsed_ms - s.shown_ms).max(0);
    let window = p.time_s * 1000;
    if timed_out {
        quiz::ensure_time_up(t, window)?;
    }
    let game_over = total && elapsed_ms > window + ITEM_GRACE_MS;
    let late = game_over || (!total && t > window + ITEM_GRACE_MS);
    let chosen = if timed_out || late { None } else { choice };
    let result = match chosen {
        None => "timeout",
        Some(c) if c == q.correct_index => "right",
        _ => "wrong",
    };
    let entry = Entry {
        index: s.at,
        result: result.into(),
        choice: chosen,
        ms: t,
    };
    let new = s.answered(entry, p.questions.len(), elapsed_ms, 0, game_over);
    let said = json!({"result": result, "correct": result == "right", "choice": chosen,
                      "correct_choice": q.correct_index, "finished": new.finished});
    Ok(quiz::moved(new, said, 0))
}
