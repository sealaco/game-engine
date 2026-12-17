//! Waffle: a 5 × 5 or 7 × 7 grid of crossing words (every other row and column is a word) with its
//! letters swapped around; swap two tiles at a time to put the words back, within a swap budget. A
//! step game: each swap is a move, `{type: "give_up"}` ends it. The scramble is checked with an
//! exact fewest-swaps solver. The same rules as La Promo's `apps/api/app/games/waffle/game.py`
//! (tests/contract/waffle.rs checks them against it: `min_swaps`, `swap_plan`, the tiles' marks).
//! Points (solving, the spare swaps, the speed against the par, the tiles put right when not
//! solved) are the caller's: `result` gives the facts, and `ended_ms` the time of the end.
//!
//! `content` is La Promo's word list for the size (`waffle/data/words5.txt`, `words7.txt`, lower
//! case): `{words: [...]}`; only the words of the puzzle's size are used.

use crate::game::{Game, Moved, Step, floor, int_list, playing, refuse};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

const MS_PER_SWAP: i64 = 600; // the least a person takes per swap of the fewest (`timing`)
const GRID_TRIES: usize = 200; // words picked for a grid before it gives up
const GRID_BUDGET: i64 = 4000; // steps of one try
const SCRAMBLE_TRIES: usize = 300; // scrambles drawn for the fewest swaps wanted
const PUZZLE_TRIES: usize = 8; // grids built before the day has no waffle

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 5 or 7: tiles a side.
    pub size: usize,
    /// `light`, `medium` or `full`: how scrambled.
    pub strength: String,
    /// Swaps allowed on top of the fewest possible.
    pub extra_swaps: usize,
    /// Off: only green tiles show.
    pub show_yellow: bool,
    /// Off: a green tile can be swapped away (and wastes a swap).
    pub lock_greens: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 5,
            strength: "full".into(),
            extra_swaps: 8,
            show_yellow: true,
            lock_greens: true,
        }
    }
}

impl Settings {
    /// The fewest swaps the scramble needs.
    pub fn fewest(&self) -> Option<usize> {
        Some(match (self.size, self.strength.as_str()) {
            (5, "light") => 6,
            (5, "medium") => 8,
            (5, "full") => 10,
            (7, "light") => 12,
            (7, "medium") => 16,
            (7, "full") => 20,
            _ => return None,
        })
    }
}

#[derive(Deserialize)]
struct Content {
    words: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub n: usize,
    /// The words of rows 0, 2, 4….
    pub rows: Vec<String>,
    /// The words of columns 0, 2, 4….
    pub cols: Vec<String>,
    /// The tiles' letters when solved, row by row (`cells_of`).
    pub solution: Vec<char>,
    /// The scramble.
    pub start: Vec<char>,
    /// The fewest swaps from `start` to `solution`.
    pub optimal: usize,
    /// A shortest list of swaps `[i, j]`.
    pub plan: Vec<[usize; 2]>,
    pub extra_swaps: usize,
    pub show_yellow: bool,
    pub lock_greens: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub letters: Vec<char>,
    pub used: usize,
    pub finished: bool,
    pub solved: bool,
    /// The clock when the game ended (solved, out of swaps or gave up).
    #[serde(default)]
    pub ended_ms: Option<i64>,
}

/// The letter tiles of an `n × n` waffle, row by row.
pub fn cells_of(n: usize) -> Vec<(usize, usize)> {
    (0..n)
        .flat_map(|r| (0..n).map(move |c| (r, c)))
        .filter(|(r, c)| r % 2 == 0 || c % 2 == 0)
        .collect()
}

/// The tiles of each word: the rows 0, 2, 4…, then the columns 0, 2, 4….
pub fn lines_of(n: usize) -> Vec<Vec<usize>> {
    let cells = cells_of(n);
    let rows = (0..n).step_by(2).map(|k| {
        cells
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r == k)
            .map(|(i, _)| i)
            .collect()
    });
    let cols = (0..n).step_by(2).map(|k| {
        cells
            .iter()
            .enumerate()
            .filter(|(_, (_, c))| *c == k)
            .map(|(i, _)| i)
            .collect()
    });
    rows.chain(cols).collect()
}

struct Words {
    pool: Vec<String>,
    /// Words by the letters at their even places, from the first one on ("c", "cr", "cra"…).
    prefixes: HashMap<String, Vec<usize>>,
}

impl Words {
    fn new(list: &[String], n: usize) -> Words {
        let pool: Vec<String> = list
            .iter()
            .filter(|w| w.len() == n && w.bytes().all(|b| b.is_ascii_lowercase()))
            .cloned()
            .collect();
        let mut prefixes: HashMap<String, Vec<usize>> = HashMap::new();
        for (k, word) in pool.iter().enumerate() {
            let mut key = String::new();
            for i in (0..n).step_by(2) {
                key.push(word.as_bytes()[i] as char);
                prefixes.entry(key.clone()).or_default().push(k);
            }
        }
        Words { pool, prefixes }
    }
}

/// Word number `slot` (V0, H0, V1, H1…) of the grid, and the ones after it.
fn place(
    rng: &mut Rng,
    w: &Words,
    n: usize,
    rows: &mut Vec<String>,
    cols: &mut Vec<String>,
    slot: usize,
    budget: &mut i64,
) -> bool {
    let count = n.div_ceil(2);
    if slot == 2 * count {
        return true;
    }
    *budget -= 1;
    if *budget < 0 {
        return false;
    }
    let (k, vertical) = (slot >> 1, slot % 2 == 0);
    let key: String = if vertical {
        (0..k).map(|i| rows[i].as_bytes()[2 * k] as char).collect()
    } else {
        (0..=k).map(|j| cols[j].as_bytes()[2 * k] as char).collect()
    };
    let options: Vec<usize> = if key.is_empty() {
        (0..w.pool.len()).collect()
    } else {
        w.prefixes.get(&key).cloned().unwrap_or_default()
    };
    if options.is_empty() {
        return false;
    }
    let start = (rng.unit() * options.len() as f64) as usize;
    for t in 0..options.len().min(40) {
        let word = &w.pool[options[(start + t * 7919) % options.len()]];
        if rows.contains(word) || cols.contains(word) {
            continue;
        }
        if vertical {
            cols.push(word.clone());
        } else {
            rows.push(word.clone());
        }
        if place(rng, w, n, rows, cols, slot + 1, budget) {
            return true;
        }
        if vertical {
            cols.pop();
        } else {
            rows.pop();
        }
    }
    false
}

/// Rows `H[i]` (row 2i) and columns `V[j]` (column 2j) of words with `H[i][2j] == V[j][2i]`,
/// placed V0, H0, V1, H1… so each one needs a prefix the others fixed.
fn build_grid(rng: &mut Rng, w: &Words, n: usize) -> Option<(Vec<String>, Vec<String>)> {
    for _ in 0..GRID_TRIES {
        let (mut rows, mut cols) = (vec![], vec![]);
        if place(rng, w, n, &mut rows, &mut cols, 0, &mut GRID_BUDGET.clone()) {
            return Some((rows, cols));
        }
    }
    None
}

// ---------------------------------------------------------------- the fewest swaps

struct Cycles {
    size: usize,
    graph: Vec<i32>,
    memo: HashMap<Vec<i32>, i32>,
}

impl Cycles {
    /// The most cycles the graph's edges split into.
    fn most(&mut self) -> i32 {
        let size = self.size;
        let Some(start) = (0..self.graph.len())
            .find(|&i| self.graph[i] > 0)
            .map(|i| i / size)
        else {
            return 0;
        };
        if let Some(&m) = self.memo.get(&self.graph) {
            return m;
        }
        let mut best = 0;
        let mut on_path = vec![false; size];
        on_path[start] = true;
        self.walk(start, start, &mut on_path, &mut best);
        self.memo.insert(self.graph.clone(), best);
        best
    }

    fn walk(&mut self, start: usize, v: usize, on_path: &mut Vec<bool>, best: &mut i32) {
        let size = self.size;
        for w in 0..size {
            if self.graph[v * size + w] == 0 {
                continue;
            }
            if w == start {
                self.graph[v * size + w] -= 1;
                *best = (*best).max(1 + self.most());
                self.graph[v * size + w] += 1;
            } else if !on_path[w] {
                on_path[w] = true;
                self.graph[v * size + w] -= 1;
                self.walk(start, w, on_path, best);
                self.graph[v * size + w] += 1;
                on_path[w] = false;
            }
        }
    }
}

/// The fewest swaps that turn `cur` into `goal` (tiles with one letter are interchangeable): the
/// wrong tiles make a graph of letter to letter, and each cycle of `k` tiles in its best split
/// takes `k - 1` swaps.
pub fn min_swaps(cur: &[char], goal: &[char]) -> usize {
    let mut count: HashMap<(char, char), i32> = HashMap::new();
    let mut edges = 0;
    for (&have, &want) in cur.iter().zip(goal) {
        if have != want {
            *count.entry((have, want)).or_default() += 1;
            edges += 1;
        }
    }
    let mut cycles = 0;
    let keys: Vec<((char, char), i32)> = count.iter().map(|(k, v)| (*k, *v)).collect();
    for ((a, b), value) in keys {
        // two-tile cycles first: part of a best split
        if a < b && count.contains_key(&(b, a)) {
            let both = value.min(count[&(b, a)]);
            cycles += both;
            *count.get_mut(&(a, b)).unwrap() = value - both;
            *count.get_mut(&(b, a)).unwrap() -= both;
        }
    }
    let mut letters: Vec<char> = count.keys().flat_map(|(a, b)| [*a, *b]).collect();
    letters.sort_unstable();
    letters.dedup();
    let size = letters.len();
    let at = |c: char| letters.iter().position(|&l| l == c).unwrap();
    let mut graph = vec![0; size * size];
    for (&(a, b), &value) in &count {
        if value > 0 {
            graph[at(a) * size + at(b)] += value;
        }
    }
    let mut c = Cycles {
        size,
        graph,
        memo: HashMap::new(),
    };
    (edges - cycles - c.most()) as usize
}

/// A shortest list of swaps `[i, j]` from `cur` to `goal`: each puts a tile right.
pub fn swap_plan(cur: &[char], goal: &[char]) -> Vec<[usize; 2]> {
    let mut cur = cur.to_vec();
    let mut left = min_swaps(&cur, goal);
    let mut plan = vec![];
    while left > 0 {
        let mut found = false;
        'search: for (i, &want) in goal.iter().enumerate() {
            if cur[i] == want {
                continue;
            }
            for j in 0..cur.len() {
                if cur[j] != want || cur[j] == goal[j] {
                    continue;
                }
                cur.swap(i, j);
                if min_swaps(&cur, goal) == left - 1 {
                    plan.push([i, j]);
                    left -= 1;
                    found = true;
                    break 'search;
                }
                cur.swap(i, j);
            }
        }
        if !found {
            break; // never: a best split always has a swap that puts a tile right
        }
    }
    plan
}

/// Each tile's mark: `g` in its place, `y` in its row or column's word elsewhere (a letter once
/// for each time the word has it, left over from the greens), else `.`.
pub fn colours(cur: &[char], solution: &[char], lines: &[Vec<usize>]) -> Vec<char> {
    let mut out: Vec<char> = cur
        .iter()
        .zip(solution)
        .map(|(c, s)| if c == s { 'g' } else { '.' })
        .collect();
    let mut yellow = vec![];
    for line in lines {
        let mut left: HashMap<char, i32> = HashMap::new();
        for &i in line {
            if out[i] != 'g' {
                *left.entry(solution[i]).or_default() += 1;
            }
        }
        for &i in line {
            if out[i] == 'g' {
                continue;
            }
            if let Some(n) = left.get_mut(&cur[i]).filter(|n| **n > 0) {
                *n -= 1;
                yellow.push(i);
            }
        }
    }
    for i in yellow {
        out[i] = 'y';
    }
    out
}

/// A grid of words and a scramble of `swaps` fewest swaps (the nearest it found), or None.
fn make_puzzle(
    rng: &mut Rng,
    w: &Words,
    n: usize,
    swaps: usize,
) -> Option<(Vec<String>, Vec<String>, Vec<char>, Vec<char>, usize)> {
    let (rows, cols) = build_grid(rng, w, n)?;
    let cells = cells_of(n);
    let solution: Vec<char> = cells
        .iter()
        .map(|&(r, c)| {
            if r % 2 == 0 {
                rows[r / 2].as_bytes()[c] as char
            } else {
                cols[c / 2].as_bytes()[r] as char
            }
        })
        .collect();
    let lines = lines_of(n);
    let total = cells.len();
    let mut best_start: Option<Vec<char>> = None;
    let mut best_opt: i64 = -1;
    for _ in 0..SCRAMBLE_TRIES {
        // cycles of 2-4 tiles whose (length - 1) add up to `swaps`
        let mut cur = solution.clone();
        let mut free: Vec<usize> = (0..total).collect();
        let (mut need, mut ok) = (swaps, true);
        while need > 0 && ok {
            let length = (need + 1).min(2 + (rng.unit() * 3.0) as usize);
            let mut cycle: Vec<usize> = vec![];
            for _guard in 0..200 {
                if cycle.len() >= length || free.is_empty() {
                    break;
                }
                let k = (rng.unit() * free.len() as f64) as usize;
                let p = free[k];
                if !cycle.is_empty() && solution[p] == solution[*cycle.last().unwrap()] {
                    continue;
                }
                if cycle.len() == length - 1 && solution[p] == solution[cycle[0]] {
                    continue;
                }
                cycle.push(p);
                free.remove(k);
            }
            if cycle.len() < length {
                ok = false;
            } else {
                for i in 0..length {
                    cur[cycle[(i + 1) % length]] = solution[cycle[i]];
                }
                need -= length - 1;
            }
        }
        if !ok
            || lines
                .iter()
                .any(|line| line.iter().all(|&i| cur[i] == solution[i]))
        {
            continue;
        }
        let opt = min_swaps(&cur, &solution) as i64;
        if opt > best_opt {
            best_opt = opt;
            best_start = Some(cur);
        }
        if opt == swaps as i64 {
            break;
        }
    }
    best_start.map(|start| (rows, cols, solution, start, best_opt as usize))
}

fn marks(p: &Puzzle, letters: &[char]) -> String {
    colours(letters, &p.solution, &lines_of(p.n))
        .into_iter()
        .map(|m| if m == 'g' || p.show_yellow { m } else { '.' })
        .collect()
}

fn budget(p: &Puzzle) -> usize {
    p.optimal + p.extra_swaps
}

fn board(p: &Puzzle, s: &State) -> Value {
    json!({"letters": s.letters, "marks": marks(p, &s.letters), "used": s.used, "budget": budget(p)})
}

pub struct Waffle;

impl Game for Waffle {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let content: Content = serde_json::from_value(content.clone()).map_err(|e| {
            format!("bad `content`: {e} ({{words: [words of the size's letters]}})")
        })?;
        let Some(fewest) = s.fewest() else {
            return Err("size is 5 or 7, strength light, medium or full".into());
        };
        if s.extra_swaps > 15 {
            return Err("extra_swaps is 0 to 15".into());
        }
        let words = Words::new(&content.words, s.size);
        if words.pool.is_empty() {
            return Err(format!("`content` has no word of {} letters", s.size));
        }
        let mut rng = Rng::new(seed);
        for _ in 0..PUZZLE_TRIES {
            if let Some((rows, cols, solution, start, optimal)) =
                make_puzzle(&mut rng, &words, s.size, fewest)
            {
                let plan = swap_plan(&start, &solution);
                return Ok(Puzzle {
                    n: s.size,
                    rows,
                    cols,
                    solution,
                    start,
                    optimal,
                    plan,
                    extra_swaps: s.extra_swaps,
                    show_yellow: s.show_yellow,
                    lock_greens: s.lock_greens,
                });
            }
        }
        Err("No waffle could be built.".into())
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let tiles = cells_of(p.n.max(1)).len();
        (p.n == 5 || p.n == 7)
            && p.solution.len() == tiles
            && p.start.len() == tiles
            && p.rows.len() == p.n.div_ceil(2)
            && p.cols.len() == p.n.div_ceil(2)
            && p.plan.iter().all(|[i, j]| *i < tiles && *j < tiles)
            && state.is_none_or(|s| s.letters.len() == tiles)
    }

    fn start(p: &Puzzle) -> State {
        State {
            letters: p.start.clone(),
            used: 0,
            finished: false,
            solved: false,
            ended_ms: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"n": p.n, "letters": s.letters, "marks": marks(p, &s.letters), "used": s.used,
               "budget": budget(p), "optimal": p.optimal, "finished": s.finished})
    }

    /// `{swap: [i, j]}`: two tiles swapped (`same_letter` and, when the puzzle locks the greens,
    /// `locked` are refused and cost nothing); `{type: "give_up"}` ends the game.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(swap(p, s, mv, elapsed_ms))
    }

    /// Solved or not, the swaps used out of the budget and the fewest, the wrong tiles at the
    /// start and now, and the clock when it ended.
    fn result(p: &Puzzle, s: &State) -> Value {
        let wrong = |letters: &[char]| {
            letters
                .iter()
                .zip(&p.solution)
                .filter(|(a, b)| a != b)
                .count()
        };
        json!({"solved": s.solved, "finished": s.finished, "used": s.used, "budget": budget(p),
               "optimal": p.optimal, "wrong_at_start": wrong(&p.start),
               "wrong_now": wrong(&s.letters), "ended_ms": s.ended_ms})
    }

    fn reveal(p: &Puzzle, _s: &State) -> Value {
        json!({"rows": p.rows, "cols": p.cols, "solution": p.solution})
    }

    /// A solve is never quicker than 600 ms a swap of the fewest.
    fn timing(p: &Puzzle, _s: Option<&State>) -> Option<Value> {
        Some(floor(p.optimal as i64 * MS_PER_SWAP))
    }

    /// A shortest list of swaps from the scramble to the solution, and how many.
    fn solve(p: &Puzzle) -> Option<Value> {
        let plan = swap_plan(&p.start, &p.solution);
        Some(json!({"moves": plan.len(), "plan": plan}))
    }
}

fn end(p: &Puzzle, s: &State, why: &str, elapsed_ms: i64) -> Moved<State> {
    let mut new = s.clone();
    new.finished = true;
    new.solved = why == "solved";
    new.ended_ms = Some(elapsed_ms);
    let mut answer = board(p, &new);
    answer["result"] = json!(why);
    Ok(Step {
        state: new,
        answer,
        finished: true,
        pause_ms: 0,
    })
}

fn swap(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("give_up") {
        return end(p, s, "gave_up", elapsed_ms);
    }
    let pair = mv
        .get("swap")
        .and_then(|v| int_list(v, 0, s.letters.len() as i64 - 1, 2))
        .filter(|l| l.len() == 2 && l[0] != l[1]);
    let Some(pair) = pair else {
        return Err(refuse("invalid_move", "Send the two tiles to swap."));
    };
    let (i, j) = (pair[0] as usize, pair[1] as usize);
    let mut letters = s.letters.clone();
    if letters[i] == letters[j] {
        return Err(refuse("same_letter", "Those tiles hold the same letter."));
    }
    if p.lock_greens {
        let green = colours(&letters, &p.solution, &lines_of(p.n));
        if green[i] == 'g' || green[j] == 'g' {
            return Err(refuse("locked", "That tile is already right."));
        }
    }
    letters.swap(i, j);
    let mut new = s.clone();
    new.letters = letters;
    new.used += 1;
    if new.letters == p.solution {
        return end(p, &new, "solved", elapsed_ms);
    }
    if new.used >= budget(p) {
        return end(p, &new, "out_of_swaps", elapsed_ms);
    }
    let mut answer = board(p, &new);
    answer["result"] = json!("swapped");
    Ok(Step {
        state: new,
        answer,
        finished: false,
        pause_ms: 0,
    })
}
