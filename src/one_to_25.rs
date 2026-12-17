//! 1 to 25 (a Schulte table): the numbers are scattered on a grid and tapped in order, 1, 2, 3 to
//! the last. A submit game: the app sends the cells it tapped, and the rules replay them: a tap on
//! the next number moves on, any other is a mistake. The same rules as La Promo's
//! `apps/api/app/games/one_to_25/game.py` (tests/contract/one_to_25.rs checks them against it).
//! Time and points (a mistake's seconds, the par) are the caller's.

use crate::game::{Game, floor, int_list};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_TAPS: usize = 1_000; // cells in one submit
const MS_PER_TAP: i64 = 200; // the least a person takes per number (`timing`)
const TINTS: usize = 5; // the colours a coloured grid mixes

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub shuffle_on_tap: bool,
    pub colors: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 5,
            shuffle_on_tap: false,
            colors: false,
        }
    }
}

/// La Promo's content as it is: `layouts[k][cell]` is the number on that cell once `k` numbers are
/// found (one layout, or a new one after every right tap when the numbers shuffle).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    pub shuffle: bool,
    pub layouts: Vec<Vec<usize>>,
    pub tints: Option<Vec<usize>>,
}

/// What the player has handed in: the cells tapped, in order (anything else counts as no taps).
#[derive(Serialize, Deserialize)]
pub struct State {
    pub answers: Value,
}

impl Puzzle {
    fn numbers(&self) -> usize {
        self.size * self.size
    }

    /// The cells in the answers, or none when they aren't a list of cells of the grid.
    fn taps(&self, answers: &Value) -> Vec<usize> {
        int_list(answers, 0, self.numbers() as i64 - 1, MAX_TAPS)
            .map_or(vec![], |t| t.iter().map(|&c| c as usize).collect())
    }

    fn layout(&self, found: usize) -> &[usize] {
        &self.layouts[found.min(self.layouts.len() - 1)]
    }

    /// The taps against the grid, tap by tap: whether each found the next number, the numbers
    /// found in order and the mistakes. Taps after the last number are left out (`None`).
    pub fn replay(&self, taps: &[usize]) -> (Vec<Option<bool>>, usize, usize) {
        let (mut found, mut mistakes) = (0, 0);
        let marks = taps
            .iter()
            .map(|&cell| {
                if found == self.numbers() {
                    return None;
                }
                let right = self.layout(found)[cell] == found + 1;
                if right {
                    found += 1;
                } else {
                    mistakes += 1;
                }
                Some(right)
            })
            .collect();
        (marks, found, mistakes)
    }

    /// The cells that solve the grid, in order.
    pub fn solution(&self) -> Vec<usize> {
        (0..self.numbers())
            .map(|k| self.layout(k).iter().position(|&n| n == k + 1).unwrap())
            .collect()
    }
}

pub struct OneTo25;

fn facts(p: &Puzzle, answers: &Value) -> Value {
    let (_, found, mistakes) = p.replay(&p.taps(answers));
    json!({"numbers": p.numbers(), "found": found, "mistakes": mistakes,
           "solved": found == p.numbers()})
}

impl Game for OneTo25 {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(3..=7).contains(&s.size) {
            return Err("size is 3 to 7".into());
        }
        let count = s.size * s.size;
        let mut rng = Rng::new(seed);
        let layouts = (0..if s.shuffle_on_tap { count } else { 1 })
            .map(|_| {
                let mut order: Vec<usize> = (1..=count).collect();
                rng.shuffle(&mut order);
                order
            })
            .collect();
        let tints = s
            .colors
            .then(|| (0..count).map(|_| rng.below(TINTS)).collect());
        Ok(Puzzle {
            size: s.size,
            shuffle: s.shuffle_on_tap,
            layouts,
            tints,
        })
    }

    fn fits(p: &Puzzle, _state: Option<&State>) -> bool {
        let count = p.numbers();
        (1..=10).contains(&p.size)
            && !p.layouts.is_empty()
            && p.layouts.iter().all(|l| {
                let mut seen = vec![false; count + 1];
                l.len() == count
                    && l.iter().all(|&n| {
                        (1..=count).contains(&n) && !std::mem::replace(&mut seen[n], true)
                    })
            })
            && p.tints.as_ref().is_none_or(|t| t.len() == count)
    }

    fn start(_p: &Puzzle) -> State {
        State { answers: json!([]) }
    }

    /// The grid: nothing in it is secret.
    fn view(p: &Puzzle, _s: &State) -> Value {
        json!({"size": p.size, "shuffle": p.shuffle, "layouts": p.layouts, "tints": p.tints})
    }

    /// Every tap marked `right`, `wrong` or `left_out` (after the last number), and the facts
    /// `result` gives. `valid`: the answers are a list of the grid's cells (else they count as
    /// no taps).
    fn check(p: &Puzzle, answers: &Value, _args: &Value) -> Option<Value> {
        let valid = int_list(answers, 0, p.numbers() as i64 - 1, MAX_TAPS).is_some();
        let (marks, ..) = p.replay(&p.taps(answers));
        let mut out = facts(p, answers);
        out["valid"] = json!(valid);
        out["taps"] = json!(
            marks
                .iter()
                .map(|m| match m {
                    Some(true) => "right",
                    Some(false) => "wrong",
                    None => "left_out",
                })
                .collect::<Vec<_>>()
        );
        Some(out)
    }

    /// `numbers` on the grid, `found` in order, `mistakes` (taps on another number), `solved`.
    fn result(p: &Puzzle, s: &State) -> Value {
        facts(p, &s.answers)
    }

    /// Nothing is secret, nothing to reveal.
    fn reveal(_p: &Puzzle, _s: &State) -> Value {
        Value::Null
    }

    /// A solve is never quicker than 200 ms a number.
    fn timing(p: &Puzzle, _s: Option<&State>) -> Option<Value> {
        Some(floor(p.numbers() as i64 * MS_PER_TAP))
    }

    /// The cells that solve the grid, in order; the fewest taps are one a number.
    fn solve(p: &Puzzle) -> Option<Value> {
        Some(json!({"solution": p.solution(), "moves": p.numbers()}))
    }
}
