//! Marking a guess against a hidden answer, character by character (Nerdle, Equation): the one
//! rule both share, La Promo's `common/marks.py`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Right,
    WrongSpot,
    Absent,
}

/// Marks each character of `guess` against `answer` (standard repeated-character rule): exact
/// matches first; the rest `wrong_spot` only as many times as they still appear unmatched in the
/// answer.
pub fn mark(guess: &[char], answer: &[char]) -> Vec<Mark> {
    let mut marks = vec![Mark::Absent; guess.len()];
    let mut remaining: HashMap<char, usize> = HashMap::new();
    for (i, (g, a)) in guess.iter().zip(answer).enumerate() {
        if g == a {
            marks[i] = Mark::Right;
        } else {
            *remaining.entry(*a).or_default() += 1;
        }
    }
    for (i, g) in guess.iter().enumerate() {
        if marks[i] == Mark::Absent {
            if let Some(n) = remaining.get_mut(g).filter(|n| **n > 0) {
                marks[i] = Mark::WrongSpot;
                *n -= 1;
            }
        }
    }
    marks
}
