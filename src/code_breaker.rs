//! Code Breaker: a secret code of colours or digits; after each guess the player learns how many
//! symbols are right and in place, and how many are right but in the wrong place (not which
//! ones). The same rules as the server's `apps/api/app/games/code_breaker/game.py`
//! (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;

/// A random code: `length` symbols of 0..symbols, each at most once unless `repeats`.
pub fn make_secret(rng: &mut Rng, length: usize, symbols: usize, repeats: bool) -> Vec<usize> {
    if repeats {
        return (0..length).map(|_| rng.below(symbols)).collect();
    }
    let mut pool: Vec<usize> = (0..symbols).collect();
    for i in 0..length {
        let j = i + rng.below(symbols - i);
        pool.swap(i, j);
    }
    pool.truncate(length);
    pool
}

/// (right and in place, right but in the wrong place).
pub fn clue(secret: &[usize], guess: &[usize]) -> [usize; 2] {
    let exact = secret.iter().zip(guess).filter(|(s, g)| s == g).count();
    let top = secret.iter().chain(guess).max().map_or(0, |&m| m + 1);
    let (mut a, mut b) = (vec![0; top], vec![0; top]);
    secret.iter().for_each(|&s| a[s] += 1);
    guess.iter().for_each(|&g| b[g] += 1);
    let common: usize = (0..top).map(|k| a[k].min(b[k])).sum();
    [exact, common - exact]
}

/// How many codes there are.
pub fn code_space(length: usize, symbols: usize, repeats: bool) -> u64 {
    if repeats {
        (symbols as u64).pow(length as u32)
    } else {
        (0..length).map(|i| (symbols - i) as u64).product()
    }
}

/// A guess the code's rules allow: the code's length, symbols in range, no repeats unless allowed.
pub fn valid_guess(length: usize, symbols: usize, repeats: bool, guess: &[usize]) -> bool {
    guess.len() == length
        && guess.iter().all(|&g| g < symbols)
        && (repeats || (0..length).all(|i| !guess[..i].contains(&guess[i])))
}

/// Every code, in order (the first symbol changing slowest).
fn codes(length: usize, symbols: usize, repeats: bool) -> impl Iterator<Item = Vec<usize>> {
    (0..code_space(length, symbols, true)).filter_map(move |mut k| {
        let mut code = vec![0; length];
        for slot in code.iter_mut().rev() {
            *slot = (k % symbols as u64) as usize;
            k /= symbols as u64;
        }
        valid_guess(length, symbols, repeats, &code).then_some(code)
    })
}

/// How many codes still fit every clue so far.
pub fn codes_left(
    length: usize,
    symbols: usize,
    repeats: bool,
    guesses: &[Vec<usize>],
    clues: &[[usize; 2]],
) -> usize {
    codes(length, symbols, repeats)
        .filter(|c| guesses.iter().zip(clues).all(|(g, k)| clue(c, g) == *k))
        .count()
}

/// The guesses a player who always tries the first code fitting every clue makes to crack it.
pub fn solve(secret: &[usize], symbols: usize, repeats: bool) -> Vec<Vec<usize>> {
    let (mut guesses, mut clues): (Vec<Vec<usize>>, Vec<[usize; 2]>) = (vec![], vec![]);
    loop {
        let next = codes(secret.len(), symbols, repeats)
            .find(|c| guesses.iter().zip(&clues).all(|(g, k)| clue(c, g) == *k))
            .expect("the secret always fits");
        let k = clue(secret, &next);
        guesses.push(next);
        if k[0] == secret.len() {
            return guesses;
        }
        clues.push(k);
    }
}

// ---------------------------------------------------------------- levels

/// A level: crack `secret` within `max_guesses`; `par` guesses earn 3 stars.
#[derive(Serialize, Debug, PartialEq)]
pub struct Level {
    pub length: usize,
    pub symbols: usize,
    pub repeats: bool,
    pub max_guesses: usize,
    pub par: usize,
    pub secret: Vec<usize>,
}

/// A level's (length, symbols, repeats, max guesses, par), from 1: the server's easy, medium and
/// hard codes.
fn level_row(level: u32) -> (usize, usize, bool, usize, usize) {
    match level {
        0..=8 => (3, 6, false, 10, 4),
        9..=22 => (4, 6, false, 10, 5),
        23..=36 => (4, 6, true, 10, 6),
        37..=44 => (5, 7, true, 12, 7),
        _ => (5, 8, true, 12, 7),
    }
}

fn make(rng: &mut Rng, like: u32) -> Level {
    let (length, symbols, repeats, max_guesses, par) = level_row(like);
    Level {
        length,
        symbols,
        repeats,
        max_guesses,
        par,
        secret: make_secret(rng, length, symbols, repeats),
    }
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("code_breaker", level), level)
}

/// The daily code (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("code_breaker.daily", day), like)
}

/// Stars for a code cracked in `guesses`: as Tube Sort's.
pub fn stars(par: usize, guesses: usize) -> u8 {
    crate::tube_sort::stars(par, guesses)
}
