//! Signal: numbers come one screen at a time; keep only the ones the round's rule names (a colour,
//! the ones that flash, all but a colour, or on screens of several the one a cue names), then type
//! them back in order (backwards in a hard day's last rounds). A step game served a round at a
//! time: a round is served whole (its screens show everything anyway). The clock times the typing
//! only: a round's wait (the last result, its rule card, its screens) is off it while it plays and
//! taken off when its answer comes (`pause_ms`; `signal.waits` says how much of it has gone by at
//! a given clock). The same rules as La Promo's `apps/api/app/games/signal/game.py`
//! (tests/contract/signal.rs checks them against it). Points (a round's, shared by its digits) are
//! the caller's: `result` has each round's digits right and its time.
//!
//! The settings carry the level the day plays (`level`: `easy`, `medium` or `hard`) where La
//! Promo's carry the level of each weekday: which weekday plays which is the caller's.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const COLOURS: [&str; 4] = ["blue", "orange", "green", "pink"];
const CUE_RULES: [&str; 2] = ["cue", "mix"]; // a cue above each screen says what to keep
const MULTI_RULES: [&str; 3] = ["pick", "cue", "mix"]; // several numbers a screen, one kept
const RULES: [&str; 7] = ["all", "colour", "flash", "except", "pick", "cue", "mix"];
const REVEAL_MS: i64 = 1_600; // a round's result shows this long before the next rule card (off the clock)
const MAX_DIGITS: usize = 12; // the most digits a round may ask for (the answer's slots)
const CELLS: usize = 4; // a screen of several numbers: a 2 × 2 grid
const LATE_MS: i64 = 1_500; // an answer sent as the clock ran out still counts if it comes this soon after
const FLASH_CUE_ODDS: f64 = 1.0 / 3.0; // a mixed round's screens: how often the cue is "the one that flashes"

/// A round: what to keep (`rule`) from how many `screens` (before the level's change).
#[derive(Deserialize, Clone)]
pub struct RoundRow {
    pub rule: String,
    pub screens: usize,
}

/// A level: what it does to every round of a day played at it.
#[derive(Deserialize, Clone)]
pub struct LevelRow {
    pub screens_plus: i64,
    pub screen_ms: i64,
    pub gap_ms: i64,
    pub cue_lead_ms: i64,
    pub colours: usize,
    pub on_screen: usize,
    pub two_digit_pct: i64,
    pub backwards: usize,
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The clock times the typing only.
    pub time_limit_s: i64,
    pub rule_ms: i64,
    pub rounds: Vec<RoundRow>,
    /// Easy, medium and hard, in that order.
    pub levels: Vec<LevelRow>,
    /// The level the day plays.
    pub level: String,
}

impl Default for Settings {
    fn default() -> Self {
        let round = |rule: &str, screens| RoundRow {
            rule: rule.into(),
            screens,
        };
        let level = |screens_plus,
                     screen_ms,
                     gap_ms,
                     cue_lead_ms,
                     colours,
                     on_screen,
                     two_digit_pct,
                     backwards| LevelRow {
            screens_plus,
            screen_ms,
            gap_ms,
            cue_lead_ms,
            colours,
            on_screen,
            two_digit_pct,
            backwards,
        };
        Settings {
            time_limit_s: 120,
            rule_ms: 2200,
            rounds: vec![
                round("all", 4),
                round("all", 5),
                round("colour", 7),
                round("flash", 7),
                round("except", 7),
                round("pick", 4),
                round("cue", 5),
                round("mix", 6),
            ],
            levels: vec![
                level(-1, 1200, 300, 600, 2, 2, 0, 0),
                level(0, 900, 250, 400, 3, 3, 0, 0),
                level(1, 700, 200, 150, 4, 4, 30, 1),
            ],
            level: "medium".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub n: String,
    pub colour: Option<String>,
    pub flash: bool,
    /// The cell of the 2 × 2 grid.
    pub at: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Screen {
    pub items: Vec<Item>,
    /// What to keep on this screen (cue rounds): a colour, or `flash`.
    pub cue: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Round {
    pub rule: String,
    pub colour: Option<String>,
    pub backwards: bool,
    pub screens: Vec<Screen>,
    pub screen_ms: i64,
    pub gap_ms: i64,
    pub cue_lead_ms: i64,
    /// The digits to type.
    pub answer: String,
}

/// La Promo's content (the rounds and their timing) and the clock the answers are judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub level: String,
    pub rule_ms: i64,
    #[serde(default = "reveal_ms")]
    pub reveal_ms: i64,
    pub rounds: Vec<Round>,
    #[serde(default = "two_minutes")]
    pub time_limit_s: i64,
}

fn reveal_ms() -> i64 {
    REVEAL_MS
}
fn two_minutes() -> i64 {
    120
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Typed {
    pub typed: String,
    /// Digits right in their place.
    pub right: usize,
    /// Milliseconds of play from the round's serving to its answer.
    pub ms: i64,
    /// Sent before the round's screens were over.
    pub early: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round on screen.
    pub round: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub results: Vec<Typed>,
    pub finished: bool,
    /// `rounds` or `time`.
    pub end: Option<String>,
}

// -- which numbers a round keeps

/// The numbers a screen keeps under `rule` (a cue round: its screen's cue), by cell.
fn kept_on(rule: &str, colour: Option<&str>, screen: &Screen) -> Vec<String> {
    let mut items: Vec<&Item> = screen.items.iter().collect();
    items.sort_by_key(|i| i.at);
    let (rule, colour) = if CUE_RULES.contains(&rule) {
        match screen.cue.as_deref() {
            Some("flash") => ("flash", None),
            cue => ("colour", cue),
        }
    } else {
        (rule, colour)
    };
    let keep = |f: &dyn Fn(&Item) -> bool| -> Vec<String> {
        items.iter().filter(|i| f(i)).map(|i| i.n.clone()).collect()
    };
    match rule {
        "all" => keep(&|_| true),
        "flash" => keep(&|i| i.flash),
        "except" => keep(&|i| i.colour.as_deref() != colour),
        _ => keep(&|i| i.colour.as_deref() == colour), // colour, pick
    }
}

/// The kept numbers in the order they are typed (a backwards round: last first).
fn typing_order(r: &Round) -> Vec<String> {
    let mut numbers: Vec<String> = r
        .screens
        .iter()
        .flat_map(|s| kept_on(&r.rule, r.colour.as_deref(), s))
        .collect();
    if r.backwards {
        numbers.reverse();
    }
    numbers
}

fn digits_right(typed: &str, answer: &str) -> usize {
    answer
        .bytes()
        .zip(typed.bytes())
        .filter(|(a, t)| a == t)
        .count()
}

// -- the numbers a level asks for

fn screens_of(row: &RoundRow, level: &LevelRow) -> usize {
    (row.screens as i64 + level.screens_plus).clamp(2, 12) as usize
}

/// How many numbers a round of `screens` keeps.
fn keep_count(rule: &str, screens: usize) -> usize {
    match rule {
        "colour" | "flash" => 2usize.max(screens / 2),
        "except" => screens - 1usize.max((screens + 1) / 3),
        _ => screens, // all; one a screen in pick, cue and mix
    }
}

fn two_digit_count(keep: usize, pct: i64) -> usize {
    round_half_even(keep as f64 * pct as f64 / 100.0) as usize
}

fn digits_of(row: &RoundRow, level: &LevelRow) -> usize {
    let keep = keep_count(&row.rule, screens_of(row, level));
    keep + two_digit_count(keep, level.two_digit_pct)
}

// -- making a round

/// A number of one digit (0-9) or two (10-99), not one of `avoid`.
fn number(rng: &mut Rng, two: bool, avoid: &[String]) -> String {
    loop {
        let n = if two {
            rng.between(10, 99)
        } else {
            rng.between(0, 9)
        }
        .to_string();
        if !avoid.contains(&n) {
            return n;
        }
    }
}

fn item(n: String, colour: Option<String>, at: usize, flash: bool) -> Item {
    Item {
        n,
        colour,
        flash,
        at,
    }
}

fn make_round(
    rng: &mut Rng,
    row: &RoundRow,
    level: &LevelRow,
    screens: usize,
    backwards: bool,
) -> Round {
    let palette: Vec<String> = COLOURS[..level.colours]
        .iter()
        .map(|c| c.to_string())
        .collect();
    let rule = row.rule.as_str();
    let colour = ["colour", "except", "pick"]
        .contains(&rule)
        .then(|| rng.pick(&palette).clone());
    let others: Vec<String> = palette
        .iter()
        .filter(|c| Some(*c) != colour.as_ref())
        .cloned()
        .collect();
    let keep = keep_count(rule, screens);
    let all: Vec<usize> = (0..screens).collect();
    // which screens hold a kept number, and which kept numbers have two digits
    let kept_at: Vec<usize> = match rule {
        "colour" | "flash" => rng.sample(&all, keep),
        "except" => {
            let dropped = rng.sample(&all, screens - keep);
            all.iter()
                .copied()
                .filter(|s| !dropped.contains(s))
                .collect()
        }
        _ => all.clone(),
    };
    let long_kept = rng.sample(&kept_at, two_digit_count(keep, level.two_digit_pct));
    let odds = level.two_digit_pct as f64 / 100.0;
    let mut out: Vec<Screen> = vec![];
    let mut last = String::new();
    let mut cue_before: Option<String> = None;
    for s in 0..screens {
        let kept = kept_at.contains(&s);
        let two = if kept {
            long_kept.contains(&s)
        } else {
            rng.unit() < odds
        };
        if !MULTI_RULES.contains(&rule) {
            let n = number(rng, two, std::slice::from_ref(&last));
            last = n.clone();
            let it = match rule {
                "all" => item(n, None, 0, false),
                "flash" => item(n, Some(rng.pick(&palette).clone()), 0, kept),
                // colour: kept in the colour; except: kept in any other
                "colour" => {
                    let c = if kept {
                        colour.clone().unwrap()
                    } else {
                        rng.pick(&others).clone()
                    };
                    item(n, Some(c), 0, false)
                }
                _ => {
                    let c = if kept {
                        rng.pick(&others).clone()
                    } else {
                        colour.clone().unwrap()
                    };
                    item(n, Some(c), 0, false)
                }
            };
            out.push(Screen {
                items: vec![it],
                cue: None,
            });
            continue;
        }
        // several numbers, one kept: the round's colour (pick) or the screen's cue
        let mut cue: Option<String> = None;
        if rule == "mix" && rng.unit() < FLASH_CUE_ODDS {
            cue = Some("flash".into());
        } else if CUE_RULES.contains(&rule) {
            let fresh: Vec<String> = if palette.len() > 2 {
                palette
                    .iter()
                    .filter(|c| Some(*c) != cue_before.as_ref())
                    .cloned()
                    .collect()
            } else {
                palette.clone()
            };
            cue = Some(rng.pick(&fresh).clone());
        }
        cue_before = cue.clone();
        let target = if rule == "pick" {
            colour.clone()
        } else {
            cue.clone()
        };
        let cells = rng.sample(&(0..CELLS).collect::<Vec<_>>(), level.on_screen);
        let mut numbers: Vec<String> = vec![];
        let mut items = vec![];
        for (k, &at) in cells.iter().enumerate() {
            let two_here = if k == 0 { two } else { rng.unit() < odds };
            let n = number(rng, two_here, &numbers);
            numbers.push(n.clone());
            if target.as_deref() == Some("flash") {
                items.push(item(n, Some(rng.pick(&palette).clone()), at, k == 0));
            } else {
                let rest: Vec<String> = palette
                    .iter()
                    .filter(|c| Some(*c) != target.as_ref())
                    .cloned()
                    .collect();
                let c = if k == 0 {
                    target.clone().unwrap()
                } else {
                    rng.pick(&rest).clone()
                };
                items.push(item(n, Some(c), at, false));
            }
        }
        out.push(Screen { items, cue });
    }
    let mut round = Round {
        rule: row.rule.clone(),
        colour,
        backwards,
        screens: out,
        screen_ms: level.screen_ms,
        gap_ms: level.gap_ms,
        cue_lead_ms: if CUE_RULES.contains(&rule) {
            level.cue_lead_ms
        } else {
            0
        },
        answer: String::new(),
    };
    round.answer = typing_order(&round).concat();
    round
}

impl Puzzle {
    /// A round's wait before its typing, off the clock: the last round's result (from the second
    /// round on), its rule card, then its screens.
    pub fn round_wait_ms(&self, index: usize) -> i64 {
        let r = &self.rounds[index];
        let screen = r.cue_lead_ms + r.screen_ms + r.gap_ms;
        (if index > 0 { self.reveal_ms } else { 0 })
            + self.rule_ms
            + r.screens.len() as i64 * screen
    }

    /// The round on screen's wait gone by at `elapsed_ms`: all of it once its typing is due.
    pub fn waiting_ms(&self, s: &State, elapsed_ms: i64) -> i64 {
        if s.finished || s.round >= self.rounds.len() {
            return 0;
        }
        self.round_wait_ms(s.round)
            .min((elapsed_ms - s.shown_ms).max(0))
    }

    /// A round as the app shows it: everything but its answer, and a slot per kept number.
    fn round_view(&self, index: usize, shown_ms: i64) -> Value {
        let r = &self.rounds[index];
        let mut view = json!(r);
        view.as_object_mut().unwrap().remove("answer");
        view["index"] = json!(index);
        view["slots"] = json!(typing_order(r).iter().map(|n| n.len()).collect::<Vec<_>>());
        view["shown_ms"] = json!(shown_ms);
        view
    }
}

pub struct Signal;

impl Game for Signal {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    const HAS_WAITS: bool = true;

    /// The round's rule card, screens (and the result before it) gone by: `signal.waits`.
    fn waits(p: &Puzzle, s: &State, elapsed_ms: i64) -> i64 {
        p.waiting_ms(s, elapsed_ms)
    }

    /// Answers sent before their round's screens were over (an app that waits never does).
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let early = s.map_or(0, |s| s.results.iter().filter(|r| r.early).count());
        let fast = if early == 0 {
            json!({})
        } else {
            json!({"typed_while_shown": format!("{early} round(s) answered while showing")})
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        let level_ok = |l: &LevelRow| {
            (-3..=3).contains(&l.screens_plus)
                && (300..=3000).contains(&l.screen_ms)
                && (0..=1000).contains(&l.gap_ms)
                && (0..=1500).contains(&l.cue_lead_ms)
                && (2..=4).contains(&l.colours)
                && (2..=4).contains(&l.on_screen)
                && (0..=60).contains(&l.two_digit_pct)
                && l.backwards <= 4
        };
        let name = ["easy", "medium", "hard"]
            .iter()
            .position(|n| *n == s.level);
        if !(30..=300).contains(&s.time_limit_s)
            || !(1000..=5000).contains(&s.rule_ms)
            || !(1..=12).contains(&s.rounds.len())
            || s.rounds
                .iter()
                .any(|r| !RULES.contains(&r.rule.as_str()) || !(2..=10).contains(&r.screens))
            || s.levels.len() != 3
            || !s.levels.iter().all(level_ok)
            || name.is_none()
        {
            return Err("time_limit_s 30 to 300, rule_ms 1000 to 5000, 1 to 12 rounds (rule all, colour, flash, except, pick, cue or mix; 2 to 10 screens), three levels, level easy, medium or hard".into());
        }
        let level = &s.levels[name.unwrap()];
        for (i, row) in s.rounds.iter().enumerate() {
            if digits_of(row, level) > MAX_DIGITS {
                return Err(format!(
                    "round {} asks for more than {MAX_DIGITS} digits",
                    i + 1
                ));
            }
        }
        let mut rng = Rng::new(seed);
        let count = s.rounds.len();
        let rounds = s
            .rounds
            .iter()
            .enumerate()
            .map(|(i, row)| {
                make_round(
                    &mut rng,
                    row,
                    level,
                    screens_of(row, level),
                    i + level.backwards >= count,
                )
            })
            .collect();
        Ok(Puzzle {
            level: s.level.clone(),
            rule_ms: s.rule_ms,
            reveal_ms: REVEAL_MS,
            rounds,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.rounds.is_empty()
            && p.time_limit_s > 0
            && p.rounds.iter().all(|r| {
                !r.screens.is_empty()
                    && RULES.contains(&r.rule.as_str())
                    && r.answer.bytes().all(|b| b.is_ascii_digit())
                    && r.screens
                        .iter()
                        .all(|s| s.items.iter().all(|i| i.at < CELLS))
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

    /// The game so far and the round on screen (none at the end): its rule, screens and timing,
    /// and a slot (its digits) for each number to type. The round's wait is `rule_ms` + each
    /// screen's `cue_lead_ms` + `screen_ms` + `gap_ms` (+ `reveal_ms` from the second round on).
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"level": p.level, "rule_ms": p.rule_ms, "reveal_ms": p.reveal_ms,
               "rounds": p.rounds.len(),
               "round": if s.finished || s.round >= p.rounds.len() { Value::Null }
                        else { p.round_view(s.round, s.shown_ms) },
               "results": s.results.iter().map(|r| json!({"right": r.right})).collect::<Vec<_>>(),
               "finished": s.finished, "end": s.end})
    }

    /// `{round, typed: "4719"}`: the digits typed for the round on screen (up to its answer's
    /// length: `invalid_answer`; another `round` is refused, `wrong_round`). The round's wait
    /// comes off the clock (`pause_ms`); the answer serves the next round (`next`) and says the
    /// digits `right`. An answer more than 1.5 s past the clock isn't counted: the game is over
    /// (`time_up`, its `pause_ms` the wait).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(type_back(p, s, mv, elapsed_ms))
    }

    /// The `rounds`, how many were typed back `whole`, the digits `right` in all and each round's
    /// typed digits, digits right, play time and whether it was sent `early` (before the screens
    /// were over).
    fn result(p: &Puzzle, s: &State) -> Value {
        let whole = s
            .results
            .iter()
            .enumerate()
            .filter(|(i, r)| r.right == p.rounds[*i].answer.len())
            .count();
        json!({"rounds": p.rounds.len(), "typed": s.results.len(), "whole": whole,
               "right_digits": s.results.iter().map(|r| r.right).sum::<usize>(),
               "results": s.results, "end": s.end})
    }

    /// Each round's rule, its answer and what was typed (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let rounds: Vec<Value> = p
            .rounds
            .iter()
            .enumerate()
            .map(|(i, r)| {
                json!({"rule": r.rule, "colour": r.colour, "backwards": r.backwards,
                       "answer": r.answer, "typed": s.results.get(i).map(|t| t.typed.clone()),
                       "right": s.results.get(i).map_or(0, |t| t.right)})
            })
            .collect();
        json!({"rounds": rounds})
    }
}

fn type_back(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let asked = whole(mv.get("round"), 0, 1_000)
        .ok_or_else(|| refuse("invalid_move", "Say which round the answer is for."))?;
    if asked as usize != s.round {
        return Err(refuse("wrong_round", "That isn't the round on screen."));
    }
    let answer = &p.rounds[s.round].answer;
    let typed = mv
        .get("typed")
        .and_then(Value::as_str)
        .filter(|t| t.len() <= answer.len() && t.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| {
            refuse(
                "invalid_answer",
                format!("Type up to {} digits.", answer.len()),
            )
        })?;
    let wait = p.round_wait_ms(s.round);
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
            pause_ms: off,
        });
    }
    let right = digits_right(typed, answer);
    let mut new = s.clone();
    new.results.push(Typed {
        typed: typed.into(),
        right,
        ms: clock - s.shown_ms,
        early: elapsed_ms - s.shown_ms < wait,
    });
    let end = if s.round + 1 >= p.rounds.len() {
        Some("rounds")
    } else if clock >= limit_ms {
        Some("time")
    } else {
        None
    };
    let mut said = json!({"round": s.round, "typed": typed, "answer": answer, "right": right,
                          "digits": answer.len()});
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
