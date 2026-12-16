//! Number Recall: a contact card shows a phone number for a few seconds, then hides; type it back.
//! A step game: the caller asks for each card (`next`), which is served with its number; the look
//! is on the clock, the answer shown between two cards is off it (`pause_ms`). The same rules as
//! La Promo's `apps/api/app/games/number_recall/game.py` (tests/contract/number_recall.rs checks
//! them against it). Points (a card's, shared by its digits) are the caller's: `result` has each
//! card's digits right and its time.
//!
//! `content` is optional: `{first, last, roles}`, the names and trades the contacts are made of
//! (a made-up list is used when it is left out).

use crate::game::{Game, Moved, Step, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const FIRST: [&str; 12] = [
    "Maya", "Karim", "Lea", "Omar", "Tala", "Jad", "Rana", "Elie", "Nadia", "Fadi", "Yara", "Sami",
];
const LAST: [&str; 10] = [
    "Haddad", "Khoury", "Saad", "Nassar", "Aoun", "Rizk", "Fares", "Daher", "Haber", "Saleh",
];
const ROLE: [&str; 10] = [
    "Bakery",
    "Taxi",
    "Tutor · Maths",
    "Plumber",
    "Dentist",
    "Florist",
    "Bike repair",
    "Print shop",
    "Pharmacy",
    "Gym coach",
];
const BETWEEN_MAX_MS: i64 = 10_000; // a card's answer shows off the clock, up to this long, until "next"
const NAME_DRAWS: usize = 20; // tries at a contact not on another card of the day

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    /// The digits of each card.
    pub cards: Vec<usize>,
    /// A card shows for base + digits × per digit seconds.
    pub show_s_base: f64,
    pub show_s_per_digit: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 150,
            cards: vec![5, 6, 6, 7, 7, 8, 8, 9],
            show_s_base: 1.2,
            show_s_per_digit: 0.45,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub role: String,
    pub number: String,
    /// How long the card shows, in ms (the engine's: from the settings and the digits).
    #[serde(default)]
    pub show_ms: i64,
}

/// La Promo's content (the cards) and the clock the answers are judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub cards: Vec<Card>,
    #[serde(default = "a_hundred_fifty")]
    pub time_limit_s: i64,
}

fn a_hundred_fifty() -> i64 {
    150
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Typed {
    pub card: usize,
    pub typed: String,
    pub number: String,
    /// Digits right in their place.
    pub right: usize,
    /// Milliseconds from the card's serving to its answer.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The card on screen, or the next one to serve.
    pub at: usize,
    /// Card `at` was served and isn't answered yet.
    pub showing: bool,
    pub shown_ms: Option<i64>,
    /// The clock when the last card was answered.
    pub answered_ms: Option<i64>,
    pub log: Vec<Typed>,
    pub finished: bool,
    /// `done` or `time`.
    pub end: Option<String>,
}

fn digits_right(typed: &str, number: &str) -> usize {
    number
        .bytes()
        .zip(typed.bytes())
        .filter(|(n, t)| n == t)
        .count()
}

fn words(content: &Value, key: &str, default: &[&str]) -> Vec<String> {
    let given: Vec<String> = content[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w.as_str().filter(|t| !t.is_empty()).map(String::from))
        .collect();
    if given.is_empty() {
        default.iter().map(|w| w.to_string()).collect()
    } else {
        given
    }
}

impl Puzzle {
    /// The card on screen; its number only as it is served (the `next` answer).
    fn card_view(&self, s: &State, number: bool) -> Value {
        let c = &self.cards[s.at];
        let mut out = json!({"index": s.at, "name": c.name, "role": c.role,
                             "digits": c.number.len(), "shown_ms": s.shown_ms, "show_ms": c.show_ms});
        if number {
            out["number"] = json!(c.number);
        }
        out
    }
}

pub struct NumberRecall;

impl Game for NumberRecall {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Answers that came while the card still showed (an app that hides it never sends one).
    fn timing(p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let early = s.map_or(0, |s| {
            s.log
                .iter()
                .filter(|e| e.ms < p.cards[e.card].show_ms)
                .count()
        });
        let fast = if early == 0 {
            json!({})
        } else {
            json!({"typed_while_shown": format!("{early} card(s) answered before their look ended")})
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(30..=900).contains(&s.time_limit_s)
            || !(1..=20).contains(&s.cards.len())
            || s.cards.iter().any(|d| !(3..=12).contains(d))
            || !(0.0..=10.0).contains(&s.show_s_base)
            || !(0.0..=2.0).contains(&s.show_s_per_digit)
        {
            return Err("time_limit_s 30 to 900, 1 to 20 cards of 3 to 12 digits, show_s_base 0 to 10, show_s_per_digit 0 to 2".into());
        }
        let (first, last, roles) = (
            words(content, "first", &FIRST),
            words(content, "last", &LAST),
            words(content, "roles", &ROLE),
        );
        let mut rng = Rng::new(seed);
        let mut cards: Vec<Card> = vec![];
        for &digits in &s.cards {
            let mut card = None;
            for _ in 0..NAME_DRAWS {
                let mut number = rng.between(1, 9).to_string();
                for _ in 1..digits {
                    number += &rng.between(0, 9).to_string();
                }
                let made = Card {
                    name: format!("{} {}", rng.pick(&first), rng.pick(&last)),
                    role: rng.pick(&roles).clone(),
                    number,
                    // a look of base + digits × per digit, halves up
                    show_ms: i64::from(
                        ((s.show_s_base * 1000.0 + digits as f64 * s.show_s_per_digit * 1000.0)
                            + 0.5
                            + 1e-7)
                            .floor() as i32,
                    ),
                };
                let fresh = cards.iter().all(|c| c.name != made.name);
                card = Some(made);
                if fresh {
                    break;
                }
            }
            cards.push(card.unwrap());
        }
        Ok(Puzzle {
            cards,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.cards.is_empty()
            && p.time_limit_s > 0
            && p.cards
                .iter()
                .all(|c| !c.number.is_empty() && c.number.bytes().all(|b| b.is_ascii_digit()))
            && state.is_none_or(|s| {
                (s.at < p.cards.len() || s.finished && !s.showing)
                    && s.log.iter().all(|e| e.card < p.cards.len())
                    && (s.shown_ms.is_some() || !s.showing)
            })
    }

    /// No card served yet: the caller asks for the first with `next` as the game opens.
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

    /// The game so far. The card on screen comes without its number: a resumed game goes on to
    /// typing it back (the number shows only in `next`'s answer, for its look).
    fn view(p: &Puzzle, s: &State) -> Value {
        let showing = s.showing && !s.finished;
        json!({"cards": p.cards.iter().map(|c| c.number.len()).collect::<Vec<_>>(), "at": s.at,
               "card": if showing { p.card_view(s, false) } else { Value::Null },
               "answers": s.log.iter().map(|e| json!({"card": e.card, "typed": e.typed,
                              "number": e.number, "right": e.right})).collect::<Vec<_>>(),
               "finished": s.finished, "end": s.end})
    }

    /// `{type: "next"}` serves the next card, with its number (the time its answer showed comes
    /// off the clock: `pause_ms`). `{card: i, typed: "0123"}` answers the card on screen (`i`
    /// names it, so a move sent twice never answers the next); the answer says the digits `right`.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The `cards`, how many were typed back `whole`, the digits `right` in all and every answer
    /// with its time.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"cards": p.cards.len(), "typed": s.log.len(),
               "whole": s.log.iter().filter(|e| e.right == e.number.len()).count(),
               "right_digits": s.log.iter().map(|e| e.right).sum::<usize>(),
               "answers": s.log, "end": s.end})
    }

    /// Every card of the day with its number, and what the player typed (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let cards: Vec<Value> = p
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let typed = s.log.iter().find(|e| e.card == i);
                json!({"name": c.name, "role": c.role, "number": c.number,
                       "typed": typed.map(|e| e.typed.clone()), "right": typed.map_or(0, |e| e.right)})
            })
            .collect();
        json!({"cards": cards})
    }
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("next") {
        return next(p, s, elapsed_ms);
    }
    if !s.showing {
        return Err(refuse("no_card", "Ask for the next card first."));
    }
    let index = whole(mv.get("card"), 0, 1_000).ok_or_else(|| {
        refuse(
            "invalid_move",
            "Say which card you answer, and what you typed.",
        )
    })?;
    if index as usize != s.at {
        return Err(refuse("wrong_card", "That isn't the card on screen."));
    }
    let number = &p.cards[s.at].number;
    let typed = mv
        .get("typed")
        .and_then(Value::as_str)
        .filter(|t| t.len() <= number.len() && t.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| {
            refuse(
                "invalid_answer",
                format!("Type up to {} digits.", number.len()),
            )
        })?;
    let right = digits_right(typed, number);
    let mut new = s.clone();
    new.log.push(Typed {
        card: s.at,
        typed: typed.into(),
        number: number.clone(),
        right,
        ms: (elapsed_ms - s.shown_ms.unwrap_or(0)).max(0),
    });
    new.at = s.at + 1;
    new.showing = false;
    new.shown_ms = None;
    new.answered_ms = Some(elapsed_ms);
    if new.at >= p.cards.len() {
        (new.finished, new.end) = (true, Some("done".into()));
    } else if elapsed_ms >= p.time_limit_s * 1000 {
        // in the grace: it counts, then over
        (new.finished, new.end) = (true, Some("time".into()));
    }
    Ok(Step {
        answer: json!({"card": s.at, "typed": typed, "number": number, "right": right,
                       "digits": number.len(), "end": new.end}),
        finished: new.finished,
        state: new,
        pause_ms: 0,
    })
}

fn next(p: &Puzzle, s: &State, elapsed_ms: i64) -> Moved<State> {
    if s.showing {
        return Err(refuse(
            "card_on_screen",
            "Type the number on the card first.",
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
    Ok(Step {
        answer: json!({"card": p.card_view(&new, true)}),
        state: new,
        finished: false,
        pause_ms: pause,
    })
}
