//! Triples (the card game Set): three cards make a triple when, for every feature, the three are
//! all the same or all different. A card is a number from 0 to 80, its features the base-3 digits:
//! shape, colour, number and (with four features) fill. A step game: each pick of three cards is a
//! move. The same rules as La Promo's `apps/api/app/games/triples/game.py`
//! (tests/contract/triples.rs checks them against it). Points are the caller's.
//!
//! The deck is reshuffled when it runs out (from the seed, with the engine's own random numbers:
//! the order after a reshuffle is not La Promo's).

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LATE_MS: i64 = 1_500; // a pick sent as the clock ran out still counts if it comes this soon after
const FAST_PICK_MS: i64 = 500; // a triple found this soon after the last is flagged (`timing`) …
const FAST_PICKS: usize = 3; // … when it happens this many times in a game
const FEATURES: [&str; 4] = ["shape", "colour", "number", "fill"];
const MAX_HINTS: usize = 2; // a hint lights one card of a triple, then a second: no more on a table

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub features: usize,
    pub table: usize,
    pub hint_button: bool,
    pub show_count: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 120,
            features: 3,
            table: 9,
            hint_button: true,
            show_count: false,
        }
    }
}

/// La Promo's content (`seed` as text: a 64-bit number loses digits in a browser) and the day's
/// rules: hints, the triples' count, the clock.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub seed: String,
    pub features: usize,
    /// The cards on the table (more are dealt while there is no triple).
    pub base: usize,
    pub deck: Vec<usize>,
    #[serde(default = "yes")]
    pub hint_button: bool,
    #[serde(default)]
    pub show_count: bool,
    #[serde(default = "two_minutes")]
    pub time_limit_s: i64,
}

fn yes() -> bool {
    true
}

fn two_minutes() -> i64 {
    120
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub table: Vec<usize>,
    pub deck: Vec<usize>,
    pub reshuffles: u32,
    pub found: usize,
    pub wrong: usize,
    /// Hints taken.
    pub hints: usize,
    /// Hints taken on this table: the cards of its first triple lit.
    pub hint_level: usize,
    /// The clock at each find.
    pub at_ms: Vec<i64>,
    pub finished: bool,
    pub end: Option<String>,
}

fn feat(card: usize, f: usize) -> usize {
    card / 3usize.pow(f as u32) % 3
}

/// The card that makes a triple with `a` and `b`.
fn third(a: usize, b: usize, nf: usize) -> usize {
    (0..nf)
        .map(|f| ((6 - feat(a, f) - feat(b, f)) % 3) * 3usize.pow(f as u32))
        .sum()
}

fn is_triple(a: usize, b: usize, c: usize, nf: usize) -> bool {
    (0..nf).all(|f| (feat(a, f) + feat(b, f) + feat(c, f)) % 3 == 0)
}

/// Every triple on the table, as its three slots in order.
pub fn find_triples(table: &[usize], nf: usize) -> Vec<[usize; 3]> {
    let mut at = vec![usize::MAX; 3usize.pow(nf as u32)];
    for (i, &card) in table.iter().enumerate() {
        at[card] = i;
    }
    let mut found = vec![];
    for i in 0..table.len() {
        for j in i + 1..table.len() {
            let k = at[third(table[i], table[j], nf)];
            if k != usize::MAX && k > j {
                found.push([i, j, k]);
            }
        }
    }
    found
}

/// The next card of the deck, which is made again (from the seed) when it runs out.
fn draw(p: &Puzzle, st: &mut State) -> usize {
    if st.deck.is_empty() {
        let mut rest: Vec<usize> = (0..3usize.pow(p.features as u32))
            .filter(|c| !st.table.contains(c))
            .collect();
        Rng::for_level(&p.seed, st.reshuffles).shuffle(&mut rest);
        st.deck = rest;
        st.reshuffles += 1;
    }
    st.deck.pop().unwrap()
}

/// The classic rule: while the table holds no triple, deal three more cards.
fn ensure_triple(p: &Puzzle, st: &mut State) {
    let cap = if p.features == 3 { 12 } else { 21 };
    while find_triples(&st.table, p.features).is_empty() && st.table.len() < cap {
        for _ in 0..3 {
            let card = draw(p, st);
            st.table.push(card);
        }
    }
    if find_triples(&st.table, p.features).is_empty() {
        // not reachable by the rule; keeps the game going
        let want = third(st.table[0], st.table[1], p.features);
        st.deck.retain(|&c| c != want);
        st.table[2] = want;
    }
}

/// The cards of the table's first triple a hint has lit.
fn lit(p: &Puzzle, s: &State) -> Vec<usize> {
    if s.hint_level == 0 {
        return vec![];
    }
    find_triples(&s.table, p.features)[0][..s.hint_level].to_vec()
}

fn count(p: &Puzzle, table: &[usize]) -> Value {
    if p.show_count {
        json!(find_triples(table, p.features).len())
    } else {
        Value::Null
    }
}

pub struct Triples;

impl Game for Triples {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(10..=900).contains(&s.time_limit_s)
            || ![3, 4].contains(&s.features)
            || ![9, 12, 15].contains(&s.table)
        {
            return Err("time_limit_s 10 to 900, features 3 or 4, table 9, 12 or 15".into());
        }
        let mut deck: Vec<usize> = (0..3usize.pow(s.features as u32)).collect();
        Rng::for_level(&format!("{seed}:deck"), 0).shuffle(&mut deck);
        Ok(Puzzle {
            seed: seed.to_string(),
            features: s.features,
            base: s.table,
            deck,
            hint_button: s.hint_button,
            show_count: s.show_count,
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let cards = 3usize.pow(p.features as u32);
        let mut seen = vec![false; cards];
        (p.features == 3 || p.features == 4)
            && p.deck.len() == cards
            && p.deck
                .iter()
                .all(|&c| c < cards && !std::mem::replace(&mut seen[c], true))
            && (3..=15).contains(&p.base)
            && state.is_none_or(|s| {
                s.table.len() >= 3
                    && s.table.iter().chain(&s.deck).all(|&c| c < cards)
                    && s.hint_level <= MAX_HINTS
                    && s.hint_level <= find_triples(&s.table, p.features).len()
            })
    }

    fn start(p: &Puzzle) -> State {
        let mut st = State {
            table: vec![],
            deck: p.deck.clone(),
            reshuffles: 0,
            found: 0,
            wrong: 0,
            hints: 0,
            hint_level: 0,
            at_ms: vec![],
            finished: false,
            end: None,
        };
        let table: Vec<usize> = (0..p.base).map(|_| draw(p, &mut st)).collect();
        st.table = table;
        ensure_triple(p, &mut st);
        st
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"features": p.features, "base": p.base, "table": s.table, "deck_left": s.deck.len(),
               "found": s.found, "wrong": s.wrong, "hints": s.hints, "lit": lit(p, s),
               "count": count(p, &s.table), "finished": s.finished})
    }

    /// `{type: "pick", slots: [a, b, c]}`: three cards of the table (a found triple's cards are
    /// replaced, or taken away when extra cards were out). `{type: "hint"}`: one card of a triple,
    /// then a second. A move more than 1.5 s past the clock isn't counted: the game is over
    /// (`time_up`). The answer says the `result` (`found`, `wrong` with the `feature` that
    /// fails, `hint`), the new table and the counts.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    /// `found` triples, `wrong` picks, `hints` taken and the clock at each find.
    fn result(_p: &Puzzle, s: &State) -> Value {
        json!({"found": s.found, "wrong": s.wrong, "hints": s.hints, "picks": s.found + s.wrong,
               "at_ms": s.at_ms, "end": s.end})
    }

    fn reveal(_p: &Puzzle, s: &State) -> Value {
        let gaps: Vec<i64> = std::iter::once(&0)
            .chain(&s.at_ms)
            .zip(&s.at_ms)
            .map(|(a, b)| b - a)
            .collect();
        json!({"found": s.found, "wrong": s.wrong, "hints": s.hints,
               "fastest_ms": gaps.iter().min(),
               "average_ms": (!gaps.is_empty())
                   .then(|| round_half_even(gaps.iter().sum::<i64>() as f64 / gaps.len() as f64))})
    }

    /// No floor. `fast_play`: three triples or more found under 500 ms after the last (the first
    /// after the start).
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let mut fast = json!({});
        if let Some(s) = s {
            let quick = std::iter::once(&0)
                .chain(&s.at_ms)
                .zip(&s.at_ms)
                .filter(|(a, b)| *b - **a < FAST_PICK_MS)
                .count();
            if quick >= FAST_PICKS {
                fast["quick_triples"] = json!(format!(
                    "{quick} triples under {FAST_PICK_MS} ms after the last"
                ));
            }
        }
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let kind = mv.get("type").and_then(Value::as_str).unwrap_or("");
    if kind != "pick" && kind != "hint" {
        return Err(refuse(
            "invalid_move",
            "Pick three cards, or ask for a hint.",
        ));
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
            answer: json!({"time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let mut new = s.clone();
    let mut answer = if kind == "hint" {
        if !p.hint_button {
            return Err(refuse("no_hints", "Hints are off today."));
        }
        if s.hint_level >= MAX_HINTS {
            return Err(refuse("no_hint", "No more hints on this table."));
        }
        new.hint_level += 1;
        new.hints += 1;
        json!({"result": "hint", "lit": lit(p, &new)})
    } else {
        let slots = pick(mv, s.table.len())?;
        let cards = slots.map(|k| s.table[k]);
        let mut sorted = slots;
        sorted.sort();
        if is_triple(cards[0], cards[1], cards[2], p.features) {
            take(p, &mut new, &sorted);
            new.found += 1;
            new.at_ms.push(elapsed_ms);
            json!({"result": "found", "slots": sorted, "table": new.table})
        } else {
            new.wrong += 1;
            let failing = (0..p.features)
                .find(|&f| cards.iter().map(|&c| feat(c, f)).sum::<usize>() % 3 != 0)
                .unwrap();
            json!({"result": "wrong", "slots": sorted, "feature": FEATURES[failing]})
        }
    };
    if elapsed_ms >= limit_ms {
        (new.finished, new.end) = (true, Some("time".into()));
    }
    answer["found"] = json!(new.found);
    answer["wrong"] = json!(new.wrong);
    answer["hints"] = json!(new.hints);
    answer["lit"] = json!(lit(p, &new));
    answer["deck_left"] = json!(new.deck.len());
    if p.show_count {
        answer["count"] = count(p, &new.table);
    }
    if new.finished {
        answer["end"] = json!(new.end);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer,
        pause_ms: 0,
    })
}

/// Three different slots of the table.
fn pick(mv: &Value, cards: usize) -> Result<[usize; 3], crate::game::Refused> {
    let slots: Option<Vec<usize>> = mv.get("slots").and_then(Value::as_array).and_then(|l| {
        l.iter()
            .map(|v| whole(Some(v), 0, cards as i64 - 1).map(|k| k as usize))
            .collect()
    });
    match slots.as_deref() {
        Some(&[a, b, c]) if a != b && a != c && b != c => Ok([a, b, c]),
        _ => Err(refuse(
            "invalid_move",
            "Pick three different cards of the table.",
        )),
    }
}

/// A triple is found: its cards are replaced from the deck, or taken away when the table holds
/// extra cards; then the table is dealt up until it holds a triple.
fn take(p: &Puzzle, st: &mut State, slots: &[usize; 3]) {
    if st.table.len() > p.base {
        st.table = st
            .table
            .iter()
            .enumerate()
            .filter(|(i, _)| !slots.contains(i))
            .map(|(_, &c)| c)
            .collect();
    } else {
        for &k in slots {
            st.table[k] = draw(p, st);
        }
    }
    st.hint_level = 0;
    ensure_triple(p, st);
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's cards, from 1, by the triples a table holds (the more it holds the sooner one is found):
/// three features on 15, 12 and 9 cards, then four features on 15, 12 and 9 (La Promo's easy is 3 on 12 with
/// the count shown, its hard 4 on 12; the clock stays La Promo's 120 s).
/// (last level, features, cards on the table, the count of triples shown)
const STAGES: [(u32, usize, usize, bool); 7] = [
    (7, 3, 15, true),
    (15, 3, 12, true),
    (23, 3, 12, false),
    (31, 3, 9, false),
    (38, 4, 15, false),
    (45, 4, 12, false),
    (50, 4, 9, false),
];

pub fn level_settings(level: u32) -> Settings {
    let &(_, features, table, show_count) = STAGES
        .iter()
        .find(|s| level <= s.0)
        .unwrap_or(&STAGES[STAGES.len() - 1]);
    Settings {
        features,
        table,
        show_count,
        ..Settings::default()
    }
}

/// The triples a level asks for within the clock: 4 at the first level up to 8 (one in 15 s, La Promo's hard
/// par is 14 s) at the last.
pub fn goal(level: u32) -> usize {
    4 + (4.0 * crate::climb(level)).round() as usize
}

/// Stars for a clear with `wrong` picks and `hints` taken (`result.wrong`, `result.hints`): 3 for neither, a
/// star off for each, one at the least. La Promo charges a hint more than a wrong pick.
pub fn stars(wrong: usize, hints: usize) -> u8 {
    crate::arrow_escape::stars(wrong + hints)
}

/// Every `triples.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<Triples>(
        "triples",
        name,
        args,
        |level| (level_settings(level), Value::Null),
        |level, _| json!({"goal": goal(level), "time_limit_s": level_settings(level).time_limit_s}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(
            crate::game::arg(args, "wrong")
                .and_then(|w| Ok(json!(stars(w, crate::game::arg(args, "hints")?)))),
        ),
        _ => crate::game::serve::<Triples>(name, args),
    }
}
