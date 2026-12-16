//! Color Clash (a Stroop test): a colour word printed in an ink; an INK card asks for the ink, a
//! WORD card for the word. As many right answers as the clock allows. A step game: each answer is a
//! move; the cards hold no secret (the answer is on them), so `view` sends the card on screen and
//! the next few and a phone shows the next at once, but each answer is still a move the rules judge
//! and time. A wrong answer may take 2 s off the clock (`penalty_ms`, in the state: the game's
//! own clock, not a `pause_ms`), and a card answered after its own time (the speed-up) is `slow`.
//! The same rules as La Promo's `apps/api/app/games/color_clash/game.py`
//! (tests/contract/color_clash.rs checks them against it). Points (right answers less the penalty,
//! times the accuracy, against the pace) and `fast_play` are the caller's: `result` has the
//! rights, the wrongs, the slow ones and the clock of each answer.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const PENALTY_MS: i64 = 2_000; // a wrong answer's time off the clock
const CARDS_PER_SECOND: i64 = 4; // the day's cards: more than anyone answers in the time
const AHEAD: usize = 3; // cards the phone holds past the one on screen
const FAST_ANSWERS: usize = 30; // flagged for review (`timing`): this many answers or more at this mean
const FAST_GAP_MS: f64 = 250.0; // gap or less is quicker than a person reads and taps for long
const LATE_MS: i64 = 1_500; // an answer sent as the clock (or a card's time) ran out still counts this soon

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    /// Colours (and buttons) in play.
    pub colors: usize,
    /// `ink`, `word` or `switch`.
    pub rule: String,
    /// `swatch`, `names` or `tricky`.
    pub buttons: String,
    /// Share of cards whose word and ink agree, in %.
    pub congruent: u32,
    /// `off`, `gentle` or `steep`.
    pub speed_up: String,
    pub shuffle_buttons: bool,
    /// `none`, `time`, `points` or `both`: what a wrong answer costs.
    pub penalty: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 60,
            colors: 4,
            rule: "ink".into(),
            buttons: "names".into(),
            congruent: 25,
            speed_up: "off".into(),
            shuffle_buttons: false,
            penalty: "time".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Card {
    pub word: usize,
    pub ink: usize,
    /// `ink` or `word`.
    pub rule: String,
    /// The buttons' order (a colour each).
    pub order: Vec<usize>,
    /// The ink of each button's label (tricky buttons).
    pub label_ink: Vec<usize>,
}

impl Card {
    /// The right answer: the ink, or the word.
    pub fn answer(&self) -> usize {
        if self.rule == "ink" {
            self.ink
        } else {
            self.word
        }
    }
}

/// La Promo's content (the cards) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub cards: Vec<Card>,
    #[serde(default = "sixty")]
    pub time_limit_s: i64,
    #[serde(default = "four")]
    pub colors: usize,
    #[serde(default = "ink")]
    pub rule: String,
    #[serde(default = "names")]
    pub buttons: String,
    #[serde(default = "off")]
    pub speed_up: String,
    #[serde(default = "time")]
    pub penalty: String,
}

fn sixty() -> i64 {
    60
}
fn four() -> usize {
    4
}
fn ink() -> String {
    "ink".into()
}
fn names() -> String {
    "names".into()
}
fn off() -> String {
    "off".into()
}
fn time() -> String {
    "time".into()
}

impl Puzzle {
    /// A wrong answer takes `PENALTY_MS` off the clock (the penalty `time` or `both`).
    fn time_penalty(&self) -> bool {
        self.penalty == "time" || self.penalty == "both"
    }

    /// A card's own time with the speed-up: shorter with each card answered.
    fn card_limit_ms(&self, answered: usize) -> Option<i64> {
        let n = answered.min(10_000) as i32;
        match self.speed_up.as_str() {
            "gentle" => Some(round_half_even(
                1000.0 * f64::max(1.3, 3.2 * 0.975_f64.powi(n)),
            )),
            "steep" => Some(round_half_even(
                1000.0 * f64::max(0.9, 2.6 * 0.95_f64.powi(n)),
            )),
            _ => None,
        }
    }

    fn card(&self, index: usize) -> Value {
        match self.cards.get(index) {
            None => Value::Null,
            Some(c) => json!({"index": index, "word": c.word, "ink": c.ink, "rule": c.rule,
                              "order": c.order, "label_ink": c.label_ink,
                              "limit_ms": self.card_limit_ms(index)}),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The card on screen (the ones before it are answered).
    pub at: usize,
    pub right: usize,
    pub wrong: usize,
    /// Answers that came too late for their card (counted wrong too).
    pub timeouts: usize,
    pub streak: usize,
    pub best_streak: usize,
    /// Time taken off the clock by wrong answers.
    pub penalty_ms: i64,
    /// The clock at the last answer: when the card on screen came.
    pub last_ms: i64,
    /// Each answer: [the clock, 1 right | 0 wrong].
    pub log: Vec<[i64; 2]>,
    pub finished: bool,
    /// `cards` or `time`.
    pub end: Option<String>,
}

fn make_cards(rng: &mut Rng, s: &Settings, count: usize) -> Vec<Card> {
    let k = s.colors;
    let mut cards: Vec<Card> = vec![];
    for _ in 0..count {
        let rule = if s.rule == "switch" {
            (*rng.pick(&["ink", "word"])).to_string()
        } else {
            s.rule.clone()
        };
        let (mut word, mut ink) = (0, 0);
        for _ in 0..12 {
            // never the same card twice in a row
            word = rng.below(k);
            ink = if rng.unit() * 100.0 < f64::from(s.congruent) {
                word
            } else {
                (word + rng.between(1, k as i64 - 1) as usize) % k
            };
            if cards.last().is_none_or(|p| (p.word, p.ink) != (word, ink)) {
                break;
            }
        }
        let order: Vec<usize> = if s.shuffle_buttons {
            let mut o: Vec<usize> = (0..k).collect();
            rng.shuffle(&mut o);
            o
        } else {
            cards.last().map_or((0..k).collect(), |p| p.order.clone())
        };
        let label_ink = order
            .iter()
            .map(|c| (c + rng.between(1, k as i64 - 1) as usize) % k)
            .collect();
        cards.push(Card {
            word,
            ink,
            rule,
            order,
            label_ink,
        });
    }
    cards
}

pub struct ColorClash;

impl Game for ColorClash {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Thirty answers or more at a mean gap under 250 ms: quicker than a person reads and taps for
    /// long.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let times: Vec<i64> = s.map_or(vec![], |s| s.log.iter().map(|e| e[0]).collect());
        let mut fast = json!({});
        if times.len() >= FAST_ANSWERS {
            let gap = (times[times.len() - 1] - times[0]) as f64 / (times.len() - 1) as f64;
            if gap < FAST_GAP_MS {
                fast = json!({"quick_answers": format!("{} answers {} ms apart on average", times.len(), round_half_even(gap))});
            }
        }
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(30..=120).contains(&s.time_limit_s)
            || !(3..=6).contains(&s.colors)
            || !["ink", "word", "switch"].contains(&s.rule.as_str())
            || !["swatch", "names", "tricky"].contains(&s.buttons.as_str())
            || s.congruent > 80
            || !["off", "gentle", "steep"].contains(&s.speed_up.as_str())
            || !["none", "time", "points", "both"].contains(&s.penalty.as_str())
        {
            return Err("time_limit_s 30 to 120, colors 3 to 6, rule ink, word or switch, buttons swatch, names or tricky, congruent 0 to 80, speed_up off, gentle or steep, penalty none, time, points or both".into());
        }
        let count = (s.time_limit_s * CARDS_PER_SECOND) as usize;
        Ok(Puzzle {
            cards: make_cards(&mut Rng::new(seed), s, count),
            time_limit_s: s.time_limit_s,
            colors: s.colors,
            rule: s.rule.clone(),
            buttons: s.buttons.clone(),
            speed_up: s.speed_up.clone(),
            penalty: s.penalty.clone(),
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.cards.is_empty()
            && (3..=6).contains(&p.colors)
            && p.time_limit_s > 0
            && p.cards.iter().all(|c| {
                c.word < p.colors
                    && c.ink < p.colors
                    && (c.rule == "ink" || c.rule == "word")
                    && c.order.len() == p.colors
                    && c.label_ink.len() == p.colors
                    && c.order.iter().chain(&c.label_ink).all(|&k| k < p.colors)
            })
            && state.is_none_or(|s| s.at < p.cards.len() || s.finished && s.at <= p.cards.len())
    }

    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            right: 0,
            wrong: 0,
            timeouts: 0,
            streak: 0,
            best_streak: 0,
            penalty_ms: 0,
            last_ms: 0,
            log: vec![],
            finished: false,
            end: None,
        }
    }

    /// The card on screen and the next three (nothing on them is secret), and the tallies.
    fn view(p: &Puzzle, s: &State) -> Value {
        let cards: Vec<Value> = (s.at..s.at + 1 + AHEAD)
            .map(|i| p.card(i))
            .filter(|c| !c.is_null())
            .collect();
        json!({"colors": p.colors, "rule": p.rule, "buttons": p.buttons,
               "cost_ms": if p.time_penalty() { PENALTY_MS } else { 0 },
               "at": s.at, "cards": cards, "right": s.right, "wrong": s.wrong, "streak": s.streak,
               "best_streak": s.best_streak, "timeouts": s.timeouts, "taken_ms": s.penalty_ms,
               "finished": s.finished})
    }

    /// `{index, answer}` for the card on screen: `answer` is a colour's number, or null when the
    /// card's own time ran out. Another `index` is refused (`wrong_card`), so a move sent twice
    /// never answers the next. `{index, action: "ready"}` starts the card's own time from now (a
    /// game opened again). The answer says `right`, `slow` (late for its card) or `wrong`, the
    /// colour that was right and the card to add to the phone's hand (`next`). An answer more than
    /// 1.5 s past the clock (less the penalty) isn't counted: the game is over (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The `right`, `wrong` and `timeouts` counts, the `best_streak`, the `penalty_ms` taken off
    /// the clock, how it `end`ed and each answer's clock (`log`: `[ms, 1 right | 0 wrong]`).
    fn result(_p: &Puzzle, s: &State) -> Value {
        json!({"right": s.right, "wrong": s.wrong, "answers": s.right + s.wrong,
               "timeouts": s.timeouts, "best_streak": s.best_streak, "penalty_ms": s.penalty_ms,
               "end": s.end, "log": s.log})
    }

    fn reveal(_p: &Puzzle, s: &State) -> Value {
        json!({"right": s.right, "wrong": s.wrong, "timeouts": s.timeouts,
               "best_streak": s.best_streak, "penalty_ms": s.penalty_ms})
    }
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("index"), 0, 100_000)
        .ok_or_else(|| refuse("invalid_move", "Say which card you answer (its index)."))?;
    if index as usize != s.at {
        return Err(refuse("wrong_card", "That isn't the card on screen."));
    }
    if mv.get("action").and_then(Value::as_str) == Some("ready") {
        // a game opened again (a reload, a return): the card on screen starts its own time now
        let new = State {
            last_ms: elapsed_ms,
            ..s.clone()
        };
        return Ok(Step {
            state: new,
            answer: json!({"index": s.at, "ready": true}),
            finished: false,
            pause_ms: 0,
        });
    }
    let answer = match mv.get("answer") {
        None | Some(Value::Null) => None,
        v => Some(
            whole(v, 0, p.colors as i64 - 1)
                .ok_or_else(|| refuse("invalid_move", "Answer one of the colours in play."))?
                as usize,
        ),
    };
    let clock_ms = p.time_limit_s * 1000 - s.penalty_ms;
    if elapsed_ms > clock_ms + LATE_MS {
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
    let too_slow = answer.is_none()
        || p.card_limit_ms(s.at)
            .is_some_and(|limit| elapsed_ms - s.last_ms > limit + LATE_MS);
    let right = !too_slow && answer == Some(p.cards[s.at].answer());
    let streak = if right { s.streak + 1 } else { 0 };
    let penalty_ms = s.penalty_ms
        + if right || !p.time_penalty() {
            0
        } else {
            PENALTY_MS
        };
    let mut new = State {
        at: s.at + 1,
        right: s.right + usize::from(right),
        wrong: s.wrong + usize::from(!right),
        timeouts: s.timeouts + usize::from(too_slow),
        streak,
        best_streak: s.best_streak.max(streak),
        penalty_ms,
        last_ms: elapsed_ms,
        ..s.clone()
    };
    new.log.push([elapsed_ms, i64::from(right)]);
    let end = if s.at + 1 >= p.cards.len() {
        Some("cards")
    } else if elapsed_ms >= p.time_limit_s * 1000 - penalty_ms {
        Some("time")
    } else {
        None
    };
    new.finished = end.is_some();
    new.end = end.map(String::from);
    let mut said = json!({"index": s.at,
                          "result": if right { "right" } else if too_slow { "slow" } else { "wrong" },
                          "answer": p.cards[s.at].answer(), "penalty_ms": penalty_ms,
                          "right": new.right, "wrong": new.wrong, "next": p.card(s.at + 1 + AHEAD)});
    if let Some(end) = end {
        said["end"] = json!(end);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
