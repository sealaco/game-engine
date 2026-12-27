//! Snake: steer the snake to the apples; each one makes it longer and a little faster. It dies on
//! the wall or its own body. A swipe turns it at its next step, or at once when the puzzle is `quick`
//! (its next step comes with the swipe); two swipes wait their turn, and one
//! back the way it goes (or the way it already goes) is left out. Each apple lands on a free cell
//! the seed picks. Cells are numbered row by row.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Up, right, down, left.
const STEPS: [(i64, i64); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
/// Turns that wait for the next steps.
const QUEUE: usize = 2;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// Cells a side.
    pub size: i64,
    pub length: i64,
    /// A step's time at the start (ms), less `faster_ms` an apple, down to `min_step_ms`.
    pub step_ms: i64,
    pub faster_ms: i64,
    pub min_step_ms: i64,
    /// A swipe makes the next step come at once.
    pub quick: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            size: 15,
            length: 3,
            step_ms: 150,
            faster_ms: 3,
            min_step_ms: 80,
            quick: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub size: i64,
    pub length: i64,
    pub step_ms: i64,
    pub faster_ms: i64,
    pub min_step_ms: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quick: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The snake's cells, its head first.
    pub body: Vec<i64>,
    /// Its heading: 0 up, 1 right, 2 down, 3 left.
    pub dir: u8,
    /// Turns waiting for the next steps.
    pub queue: Vec<u8>,
    pub apple: i64,
    pub apples: i64,
    /// When the next step comes (the play's ms).
    pub next_ms: i64,
}

pub struct Snake;

fn step_ms(p: &Puzzle, apples: i64) -> i64 {
    (p.step_ms - p.faster_ms * apples).max(p.min_step_ms)
}

/// A free cell for apple `n`, from the seed; None when the board is full.
fn place_apple(p: &Puzzle, body: &[i64], n: i64) -> Option<i64> {
    let cells = p.size * p.size;
    let free = cells - body.len() as i64;
    if free <= 0 {
        return None;
    }
    let mut rng = Rng::new(part_seed(p.seed, "snake.apple", n as u64));
    let mut pick = rng.below(free as usize) as i64;
    let mut taken = vec![false; cells as usize];
    for &c in body {
        taken[c as usize] = true;
    }
    for c in 0..cells {
        if !taken[c as usize] {
            if pick == 0 {
                return Some(c);
            }
            pick -= 1;
        }
    }
    None
}

/// The cells next to `cell`, with their heading.
fn next_to(size: i64, cell: i64) -> impl Iterator<Item = (u8, i64)> {
    STEPS.iter().enumerate().filter_map(move |(d, &(dr, dc))| {
        let (r, c) = (cell / size + dr, cell % size + dc);
        (r >= 0 && c >= 0 && r < size && c < size).then_some((d as u8, r * size + c))
    })
}

/// The shortest way from `from` to `to` around the `blocked` cells (`to` excluded), its cells after
/// `from`; None when there is none.
fn way(size: i64, blocked: &[bool], from: i64, to: i64) -> Option<Vec<i64>> {
    let cells = (size * size) as usize;
    let mut came = vec![-1i64; cells];
    let mut queue = std::collections::VecDeque::from([from]);
    came[from as usize] = from;
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut path = vec![at];
            let mut c = at;
            while came[c as usize] != from {
                c = came[c as usize];
                path.push(c);
            }
            path.reverse();
            return Some(path);
        }
        for (_, n) in next_to(size, at) {
            if came[n as usize] < 0 && (n == to || !blocked[n as usize]) {
                came[n as usize] = at;
                queue.push_back(n);
            }
        }
    }
    None
}

/// The cells a body covers, its tail left free (it moves on).
fn covered(size: i64, body: &[i64]) -> Vec<bool> {
    let mut blocked = vec![false; (size * size) as usize];
    for &c in &body[..body.len() - 1] {
        blocked[c as usize] = true;
    }
    blocked
}

/// Whether the snake `body` could still reach its own tail.
fn tail_in_reach(size: i64, body: &[i64]) -> bool {
    body.len() < 3 || way(size, &covered(size, body), body[0], *body.last().expect("a tail")).is_some()
}

/// The body after a move to `cell` (`eats`: it grows).
fn moved(body: &[i64], cell: i64, eats: bool) -> Vec<i64> {
    let mut next = Vec::with_capacity(body.len() + 1);
    next.push(cell);
    next.extend_from_slice(&body[..body.len() - usize::from(!eats)]);
    next
}

/// The computer's heading for the next step.
fn plan(p: &Puzzle, s: &State) -> Option<u8> {
    let size = p.size;
    let head = s.body[0];
    if let Some(path) = way(size, &covered(size, &s.body), head, s.apple) {
        let mut body = s.body.clone();
        for &c in &path {
            body = moved(&body, c, c == s.apple);
        }
        if tail_in_reach(size, &body) {
            return next_to(size, head).find(|&(_, c)| c == path[0]).map(|(d, _)| d);
        }
    }
    let (ar, ac) = (s.apple / size, s.apple % size);
    let safe: Vec<(u8, i64)> = next_to(size, head)
        .filter(|&(_, c)| !s.body[..s.body.len() - 1].contains(&c))
        .collect();
    let far = |c: i64| (c / size - ar).abs() + (c % size - ac).abs();
    safe.iter()
        .filter(|&&(_, c)| tail_in_reach(size, &moved(&s.body, c, c == s.apple)))
        .max_by_key(|&&(_, c)| far(c))
        .or(safe.first())
        .map(|&(d, _)| d)
}

impl Arcade for Snake {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let size = held(s.size, 6, 30);
        let step = held(s.step_ms, 40, 1_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            size,
            length: held(s.length, 1, size / 2),
            step_ms: step,
            faster_ms: held(s.faster_ms, 0, 50),
            min_step_ms: held(s.min_step_ms, 20, step),
            quick: s.quick,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let row = p.size / 2;
        // heading right from the left side, its tail at column 1
        let body: Vec<i64> = (0..p.length).map(|k| row * p.size + p.length - k).collect();
        let apple = place_apple(p, &body, 0).unwrap_or(0);
        State {
            body,
            dir: 1,
            queue: Vec::new(),
            apple,
            apples: 0,
            next_ms: step_ms(p, 0),
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        if ms < s.next_ms {
            return None;
        }
        s.next_ms += step_ms(p, s.apples);
        if !s.queue.is_empty() {
            s.dir = s.queue.remove(0);
        }
        let head = s.body[0];
        let (dr, dc) = STEPS[s.dir as usize];
        let (r, c) = (head / p.size + dr, head % p.size + dc);
        if r < 0 || c < 0 || r >= p.size || c >= p.size {
            return Some("wall");
        }
        let cell = r * p.size + c;
        let eats = cell == s.apple;
        if !eats {
            s.body.pop();
        }
        if s.body.contains(&cell) {
            return Some("self");
        }
        s.body.insert(0, cell);
        if eats {
            s.apples += 1;
            match place_apple(p, &s.body, s.apples) {
                Some(next) => s.apple = next,
                None => return Some("full"),
            }
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        if !(0..4).contains(&value) || s.queue.len() >= QUEUE {
            return None;
        }
        let to = value as u8;
        let last = s.queue.last().copied().unwrap_or(s.dir);
        if to != last && to != (last + 2) % 4 {
            s.queue.push(to);
            if p.quick {
                s.next_ms = s.next_ms.min(ms);
            }
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // just before a step: the way to the apple if the snake can still reach its tail after,
        // else the safe way furthest from the apple that keeps its tail in reach
        if !s.queue.is_empty() || ms + TICK_MS < s.next_ms {
            return None;
        }
        let want = plan(p, s)?;
        (want != s.dir).then_some(want as i64)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"apples": s.apples, "length": s.body.len()})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        let cells = p.size * p.size;
        !s.body.is_empty()
            && s.body.iter().all(|&c| (0..cells).contains(&c))
            && (0..cells).contains(&s.apple)
            && s.dir < 4
            && s.queue.iter().all(|&d| d < 4)
    }
}
