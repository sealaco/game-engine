//! In Order: rounds of items to put in order (the oldest to the newest, the smallest to the
//! biggest). A step game: the player places every item and checks, the rules judge each round from
//! when it was served; after each round the right order shows off the clock and `next` serves the
//! next round. The same rules as La Promo's `apps/api/app/games/in_order/game.py`
//! (tests/contract/in_order.rs checks them against it). Points, the share of a round for items out
//! of place and the speed bonus are the caller's.
//!
//! `content` is the bank's sets for the day, one a round, in the order the rounds play:
//! `{sets: [{id, prompt, category, difficulty, descending, items: [{label, shown, key}]}]}`. Which
//! sets play on which day (levels by weekday, the no-repeat window) is the CRM's, not the rules'.

use crate::game::{Game, HintKind, HintKinds, Moved, Refused, Step, playing, refuse};
use crate::quiz;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ITEM_GRACE_MS: i64 = 1_500; // an answer this late after its round's time still counts: the network
const REVEAL_MAX_MS: i64 = 30_000; // the most of a pause taken off the clock in one move
const EARLY_TIMEOUT_MS: i64 = 1_000; // a time out may come this much before the round's time is up

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rounds: usize,
    pub items: usize,
    pub clock_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rounds: 2,
            items: 5,
            clock_s: 45,
        }
    }
}

#[derive(Deserialize)]
struct BankItem {
    label: String,
    shown: String,
    key: f64,
}

#[derive(Deserialize)]
struct BankSet {
    id: String,
    prompt: String,
    category: String,
    difficulty: String,
    #[serde(default)]
    descending: bool,
    items: Vec<BankItem>,
}

#[derive(Deserialize)]
struct Content {
    sets: Vec<BankSet>,
    /// What the build gave up, as La Promo's content keeps it (`level`, `repeat`): `issues` warns.
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    /// The value shown after the round ("1943").
    pub shown: String,
    /// What the order sorts by.
    pub key: f64,
}

/// A round as La Promo's content keeps it: the items in their right order, `order` (the right
/// place of each item as it is shown) and the slot the hint fills.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Round {
    pub set_id: String,
    pub prompt: String,
    pub category: String,
    pub difficulty: String,
    pub items: Vec<Item>,
    pub order: Vec<usize>,
    pub hint_slot: usize,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub rounds: Vec<Round>,
    /// A round's clock, in seconds.
    #[serde(default = "forty_five")]
    pub clock_s: i64,
    /// What the build gave up (`level`: some sets of another level, `repeat`: a set back within
    /// the no-repeat days), from the day's content.
    #[serde(default)]
    pub relaxed: Vec<String>,
}

fn forty_five() -> i64 {
    45
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Answered {
    pub index: usize,
    /// `right`, `partial` or `timeout`.
    pub result: String,
    /// The slot each item (in the right order) was put in; none for a time out.
    pub placed: Option<Vec<usize>>,
    /// Items in their place.
    pub right: usize,
    /// Milliseconds from the round's serving to its answer.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round on screen (those before it are answered).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    /// Its answer is showing (off the clock until `next`).
    pub revealing: bool,
    /// The clock when that answer came.
    pub answered_ms: Option<i64>,
    pub answers: Vec<Answered>,
    pub finished: bool,
    /// The hints given, `{key, hint}` each (a caller keeps its own keys beside them: their cost).
    #[serde(default)]
    pub hints: Vec<Value>,
}

/// The widest least gap between the numbers of `n` of the items (then the widest span, then by
/// seed among equals): the items, in the order of their numbers.
fn spread(rng: &mut Rng, items: &[BankItem], n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[a].key.total_cmp(&items[b].key));
    let mut best: Option<((f64, f64, f64), Vec<usize>)> = None;
    let mut pick: Vec<usize> = (0..n).collect();
    loop {
        let keys: Vec<f64> = pick.iter().map(|&i| items[order[i]].key).collect();
        let gap = keys
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(f64::INFINITY, f64::min);
        let merit = (gap, keys[n - 1] - keys[0], rng.unit());
        let better = best
            .as_ref()
            .is_none_or(|(m, _)| merit.partial_cmp(m) == Some(std::cmp::Ordering::Greater));
        if better {
            best = Some((merit, pick.iter().map(|&i| order[i]).collect()));
        }
        // the next combination, in lexicographic order
        let Some(i) = (0..n).rev().find(|&i| pick[i] < items.len() - n + i) else {
            break;
        };
        pick[i] += 1;
        for j in i + 1..n {
            pick[j] = pick[j - 1] + 1;
        }
    }
    best.unwrap().1
}

fn make_round(rng: &mut Rng, set: &BankSet, n: usize) -> Round {
    let picked = spread(rng, &set.items, n);
    let mut right: Vec<usize> = picked;
    right.sort_by(|&a, &b| {
        let ord = set.items[a].key.total_cmp(&set.items[b].key);
        if set.descending { ord.reverse() } else { ord }
    });
    let mut shown: Vec<usize> = (0..n).collect();
    while shown.windows(2).all(|w| w[0] < w[1]) {
        rng.shuffle(&mut shown);
    }
    Round {
        set_id: set.id.clone(),
        prompt: set.prompt.clone(),
        category: set.category.clone(),
        difficulty: set.difficulty.clone(),
        items: right
            .iter()
            .map(|&i| Item {
                label: set.items[i].label.clone(),
                shown: set.items[i].shown.clone(),
                key: set.items[i].key,
            })
            .collect(),
        order: shown,
        hint_slot: rng.below(n),
    }
}

/// The slot each item (in the right order) was put in: `order` lists the shown items by slot.
fn placed(rnd: &Round, order: &[usize]) -> Vec<usize> {
    let mut out = vec![0; order.len()];
    for (slot, &shown) in order.iter().enumerate() {
        out[rnd.order[shown]] = slot;
    }
    out
}

/// Why a hint can't be taken now: between rounds (the answer shows, or the game is over) or once
/// the round's own time is up (La Promo's `RevealSteps.hint_lock`).
fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing || s.at >= p.rounds.len() {
        return Some(json!({"code": "between_rounds"}));
    }
    (elapsed_ms - s.shown_ms > p.clock_s * 1000 + ITEM_GRACE_MS).then(|| json!({"code": "time_up"}))
}

/// The hint `place_one` given for round `at`, if any.
fn hinted(s: &State, at: usize) -> Option<&Value> {
    s.hints
        .iter()
        .find(|g| g["key"] == "place_one" && g["hint"]["round"] == json!(at))
        .map(|g| &g["hint"])
}

/// The round on screen, as the player sees it: the items shown, never their order.
fn round_view(p: &Puzzle, s: &State) -> Value {
    let rnd = &p.rounds[s.at];
    let locked = hinted(s, s.at)
        .map(|h| json!({"slot": h["slot"], "item": h["item"]}))
        .unwrap_or(Value::Null);
    json!({"index": s.at, "prompt": rnd.prompt,
           "labels": rnd.order.iter().map(|&r| &rnd.items[r].label).collect::<Vec<_>>(),
           "locked": locked, "shown_ms": s.shown_ms})
}

/// An answered round: the right order with each item's value and place.
fn answered_view(p: &Puzzle, e: &Answered) -> Value {
    let rnd = &p.rounds[e.index];
    let items: Vec<Value> = rnd
        .items
        .iter()
        .enumerate()
        .map(|(right_place, item)| {
            json!({"label": item.label, "shown": item.shown,
                   "placed": e.placed.as_ref().map(|pl| pl[right_place])})
        })
        .collect();
    json!({"index": e.index, "prompt": rnd.prompt, "result": e.result, "items": items,
           "right": e.right, "ms": e.ms})
}

pub struct InOrder;

impl Game for InOrder {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=3).contains(&s.rounds)
            || !(4..=6).contains(&s.items)
            || !(10..=300).contains(&s.clock_s)
        {
            return Err("rounds is 1 to 3, items 4 to 6, clock_s 10 to 300".into());
        }
        let content: Content = serde_json::from_value(content.clone())
            .map_err(|e| format!("bad `content`: {e} (sets: [{{id, prompt, category, difficulty, descending, items: [{{label, shown, key}}]}}])"))?;
        if content.sets.len() < s.rounds
            || content.sets[..s.rounds]
                .iter()
                .any(|b| b.items.len() < s.items)
        {
            return Err(format!(
                "`content` needs {} sets of at least {} items each",
                s.rounds, s.items
            ));
        }
        let mut rng = Rng::new(seed);
        Ok(Puzzle {
            rounds: content.sets[..s.rounds]
                .iter()
                .map(|set| make_round(&mut rng, set, s.items))
                .collect(),
            clock_s: s.clock_s,
            relaxed: content.relaxed,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let sound = |r: &Round| {
            let n = r.items.len();
            let mut seen = vec![false; n];
            n >= 2
                && r.order.len() == n
                && r.hint_slot < n
                && r.order
                    .iter()
                    .all(|&k| k < n && !std::mem::replace(&mut seen[k], true))
        };
        !p.rounds.is_empty()
            && p.rounds.iter().all(sound)
            && p.clock_s > 0
            && state.is_none_or(|s| {
                (s.at < p.rounds.len() || s.finished)
                    && s.answers.iter().all(|a| {
                        a.index < p.rounds.len()
                            && a.placed
                                .as_ref()
                                .is_none_or(|pl| pl.len() == p.rounds[a.index].items.len())
                    })
                    && s.hints.iter().all(|g| {
                        let at = |key: &str| g["hint"][key].as_u64().map(|k| k as usize);
                        at("round").and_then(|r| p.rounds.get(r)).is_some_and(|r| {
                            ["slot", "item"]
                                .iter()
                                .all(|k| at(k).is_some_and(|i| i < r.items.len()))
                        })
                    })
            })
    }

    /// The first round, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            revealing: false,
            answered_ms: None,
            answers: vec![],
            finished: false,
            hints: vec![],
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.rounds.len();
        json!({"count": p.rounds.len(), "position": s.at.min(p.rounds.len()),
               "round": if finished { Value::Null } else { round_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|a| answered_view(p, a)).collect::<Vec<_>>(),
               "finished": finished})
    }

    /// The answer `{order: [...]}`, the shown items' numbers by slot, or `{order: null}` when the
    /// round's own time ran out (not before it is up). `{type: "next"}` ends the reveal, off the
    /// clock (`pause_ms`). An answer after the round's time plus the network's grace is a time out.
    /// The answer is the round with the right order, each item's place and `right` in place.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    /// The `rounds` and `items` in all, the items `right` in their place and each round's
    /// answer: its result, items in place and milliseconds.
    fn result(p: &Puzzle, s: &State) -> Value {
        let answers: Vec<Value> = s
            .answers
            .iter()
            .map(|a| json!({"index": a.index, "result": a.result, "right": a.right, "ms": a.ms}))
            .collect();
        json!({"rounds": p.rounds.len(), "items": p.rounds.iter().map(|r| r.items.len()).sum::<usize>(),
               "right": s.answers.iter().map(|a| a.right).sum::<usize>(), "answers": answers})
    }

    /// Every round of the day: its prompt, the items in their right order with their values, where
    /// the player put each (null for a round the clock took).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rounds: Vec<Value> = p
            .rounds
            .iter()
            .enumerate()
            .map(|(i, rnd)| {
                let none = Answered {
                    index: i,
                    result: "timeout".into(),
                    placed: None,
                    right: 0,
                    ms: 0,
                };
                let mut view =
                    answered_view(p, s.answers.iter().find(|a| a.index == i).unwrap_or(&none));
                view["category"] = json!(rnd.category);
                view
            })
            .collect();
        json!({"rounds": rounds})
    }

    /// `place_one`, once a round, for the round on screen.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "place_one",
                unavailable: hinted(s, s.at).map(|_| json!({"code": "used"})),
            }],
        })
    }

    /// `place_one`: one item of the round on screen in its right slot, locked.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
        Some(give_hint(p, s, key, elapsed_ms))
    }

    /// A player's own copy: the rounds in an order of their own, each round's items shown in a new
    /// order (never the right one); the hint's slot stays the same right place.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let first = quiz::order(&mut rng, p.rounds.len());
        let rounds = quiz::permuted(&p.rounds, &first)
            .into_iter()
            .map(|mut rnd| {
                if rnd.order.len() > 1 {
                    loop {
                        rng.shuffle(&mut rnd.order);
                        if !rnd.order.windows(2).all(|w| w[0] < w[1]) {
                            break;
                        }
                    }
                }
                rnd
            })
            .collect();
        Some(Puzzle {
            rounds,
            clock_s: p.clock_s,
            relaxed: p.relaxed.clone(),
        })
    }

    /// The day's sets against the bank as it is now (`content: {sets: [{id, items: [{label, shown,
    /// key}]}]}`, the sets that are on): one removed or turned off, one edited (bad: build the day
    /// again), and what the build gave up (warn). Without `content`, only what the build gave up.
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(now) = quiz::bank_by_id(args, "sets") {
            for rnd in &p.rounds {
                let Some(found) = now.get(&rnd.set_id) else {
                    out.push(quiz::bad(
                        "set_gone",
                        format!(
                            "The set “{}” was removed or turned off: build again.",
                            rnd.prompt
                        ),
                    ));
                    continue;
                };
                let has = |item: &Item| {
                    found["items"].as_array().into_iter().flatten().any(|i| {
                        i["label"] == json!(item.label)
                            && i["shown"] == json!(item.shown)
                            && i["key"].as_f64() == Some(item.key)
                    })
                };
                if !rnd.items.iter().all(has) {
                    out.push(quiz::bad(
                        "set_changed",
                        format!("The set “{}” was edited: build the day again.", rnd.prompt),
                    ));
                }
            }
        }
        for code in &p.relaxed {
            out.push(quiz::warn(
                &format!("relaxed_{code}"),
                match code.as_str() {
                    "level" => "The bank is short of sets of a level for this day: it plays some of another.",
                    _ => "Some sets play again within the no-repeat days: add sets to the bank.",
                },
            ));
        }
        Some(out)
    }
}

fn give_hint(p: &Puzzle, s: &State, key: &str, elapsed_ms: i64) -> Result<(State, Value), Refused> {
    if key != "place_one" {
        return Err(refuse("no_hint", "In Order has no such hint."));
    }
    if let Some(lock) = hint_lock(p, s, elapsed_ms) {
        return Err(refuse(
            "hint_locked",
            if lock["code"] == "time_up" {
                "This round's time is up."
            } else {
                "A hint is for the round on screen."
            },
        ));
    }
    if hinted(s, s.at).is_some() {
        return Err(refuse("no_hint", "You've had this hint already."));
    }
    let rnd = &p.rounds[s.at];
    let slot = rnd.hint_slot;
    let hint = json!({"round": s.at, "slot": slot, "item": rnd.order.iter().position(|&r| r == slot).unwrap()});
    let mut new = s.clone();
    new.hints.push(json!({"key": key, "hint": hint}));
    Ok((new, hint))
}

/// Every item shown placed once: a list of the items' numbers 0..n-1, one per slot.
fn arrangement(value: &Value, n: usize) -> Option<Vec<usize>> {
    let list = value.as_array()?;
    if list.len() != n {
        return None;
    }
    let mut seen = vec![false; n];
    list.iter()
        .map(|v| {
            let k = v.as_i64().filter(|&k| (0..n as i64).contains(&k))? as usize;
            (!std::mem::replace(&mut seen[k], true)).then_some(k)
        })
        .collect()
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("next") {
        return next(p, s, elapsed_ms);
    }
    if s.revealing {
        return Err(refuse("invalid_move", "Go on to the next round first."));
    }
    let rnd = &p.rounds[s.at];
    let n = rnd.items.len();
    let bad = || refuse("invalid_move", "Put every item in a place.");
    let order = match mv.get("order") {
        None => return Err(bad()),
        Some(Value::Null) => None,
        Some(v) => Some(arrangement(v, n).ok_or_else(bad)?),
    };
    if let (Some(order), Some(hint)) = (&order, hinted(s, s.at)) {
        if order[hint["slot"].as_u64().unwrap() as usize] as u64 != hint["item"].as_u64().unwrap() {
            return Err(refuse(
                "invalid_move",
                "The item the hint placed stays where it is.",
            ));
        }
    }
    let t = (elapsed_ms - s.shown_ms).max(0);
    let round_ms = p.clock_s * 1000;
    if order.is_none() && t < round_ms - EARLY_TIMEOUT_MS {
        return Err(refuse("time_left", "There's still time: pick an answer."));
    }
    let late = t > round_ms + ITEM_GRACE_MS;
    let pause = if late {
        REVEAL_MAX_MS.min(t - round_ms)
    } else {
        0
    };
    let (result, place, right) = match order.filter(|_| !late) {
        None => ("timeout", None, 0),
        Some(order) => {
            let place = placed(rnd, &order);
            let right = place
                .iter()
                .enumerate()
                .filter(|&(i, &slot)| slot == i)
                .count();
            (
                if right == n { "right" } else { "partial" },
                Some(place),
                right,
            )
        }
    };
    let entry = Answered {
        index: s.at,
        result: result.into(),
        placed: place,
        right,
        ms: t,
    };
    let finished = s.at + 1 >= p.rounds.len();
    let mut new = s.clone();
    new.answers.push(entry.clone());
    new.revealing = !finished;
    new.answered_ms = (!finished).then_some(elapsed_ms - pause);
    new.finished = finished;
    if finished {
        new.at = p.rounds.len();
    }
    let mut answer = answered_view(p, &entry);
    answer["correct"] = json!(result == "right");
    answer["finished"] = json!(finished);
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: pause,
    })
}

/// The `next` move: the answer's wait is over, the next round is served.
fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if !s.revealing {
        return Err(refuse("invalid_move", "Answer the round first."));
    }
    let pause = REVEAL_MAX_MS.min((elapsed_ms - s.answered_ms.unwrap_or(0)).max(0));
    let mut new = s.clone();
    new.at += 1;
    new.shown_ms = elapsed_ms - pause;
    new.revealing = false;
    new.answered_ms = None;
    Ok(Step {
        answer: json!({"round": round_view(p, &new)}),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}
