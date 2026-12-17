//! Bridges (Hashi): join the islands with straight bridges (across or down, one or two between a
//! pair) so each island has as many as its number, no two bridges cross, and every island is linked
//! to all the others. The same rules as the server's `apps/api/app/games/bridges/game.py`
//! (tests/parity.rs and tests/contract/bridges.rs check them against it).
//!
//! The pattern for a game's calls (CONTRACT.md): `Settings` (La Promo's field names), `Board` the
//! puzzle, `State`, and `impl Game for Bridges` with the contract's calls; `call` serves them.
//! La Promo plays Bridges as a *submit* game (the app sends the bridges on each link: `check`,
//! `result`); Mossgrid plays it tap by tap (`move`): the state is the same either way, `answers`.

use crate::game::{
    Game, Moved, Refused, Step, arg, floor, int_list, issue, playing, refuse, serve,
};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ATTEMPTS: usize = 40;
const MS_PER_ISLAND: i64 = 600; // the least a person takes per island (`timing`)
const MAX_NODES: usize = 20_000;
const DIRS: [(isize, isize); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

pub type Island = (usize, usize); // (row, col)
pub type Edge = (usize, usize); // a left of or above b, in sight of each other

/// The links two islands in sight of each other could have, and for each the links it crosses.
pub fn build_edges(rows: usize, cols: usize, islands: &[Island]) -> (Vec<Edge>, Vec<Vec<usize>>) {
    let mut at = vec![usize::MAX; rows * cols];
    for (i, &(r, c)) in islands.iter().enumerate() {
        at[r * cols + c] = i;
    }
    let mut edges = vec![];
    for (i, &(r0, c0)) in islands.iter().enumerate() {
        for &(dr, dc) in &DIRS[..2] {
            let (mut r, mut c) = (r0 + dr as usize, c0 + dc as usize);
            while r < rows && c < cols {
                let j = at[r * cols + c];
                if j != usize::MAX {
                    edges.push((i, j));
                    break;
                }
                r += dr as usize;
                c += dc as usize;
            }
        }
    }
    let mut crosses = vec![vec![]; edges.len()];
    for x in 0..edges.len() {
        let (a, b) = edges[x];
        for y in x + 1..edges.len() {
            let f = edges[y];
            let ex = islands[a].0 == islands[b].0;
            let fx = islands[f.0].0 == islands[f.1].0;
            if ex == fx {
                continue;
            }
            let (h, v) = if ex { ((a, b), f) } else { (f, (a, b)) };
            let (hr, vc) = (islands[h.0].0, islands[v.0].1);
            if islands[v.0].0 < hr
                && hr < islands[v.1].0
                && islands[h.0].1 < vc
                && vc < islands[h.1].1
            {
                crosses[x].push(y);
                crosses[y].push(x);
            }
        }
    }
    (edges, crosses)
}

struct Solver<'a> {
    needs: &'a [usize],
    edges: &'a [Edge],
    crosses: &'a [Vec<usize>],
    inc: Vec<Vec<usize>>,
    limit: usize,
    count: usize,
    first: Option<Vec<usize>>,
    nodes: usize,
    complete: bool,
}

impl Solver<'_> {
    fn propagate(&self, lo: &mut [i32], hi: &mut [i32]) -> bool {
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..self.needs.len() {
                let mut s_lo: i32 = self.inc[i].iter().map(|&e| lo[e]).sum();
                let mut s_hi: i32 = self.inc[i].iter().map(|&e| hi[e]).sum();
                let need = self.needs[i] as i32;
                if s_lo > need || s_hi < need {
                    return false;
                }
                for &e in &self.inc[i] {
                    let least = need - (s_hi - hi[e]);
                    let most = need - (s_lo - lo[e]);
                    if least > lo[e] {
                        s_lo += least - lo[e];
                        lo[e] = least;
                        changed = true;
                    }
                    if most < hi[e] {
                        s_hi -= hi[e] - most;
                        hi[e] = most;
                        changed = true;
                    }
                    if lo[e] > hi[e] {
                        return false;
                    }
                }
            }
            for e in 0..self.edges.len() {
                if lo[e] > 0 {
                    for &f in &self.crosses[e] {
                        if hi[f] > 0 {
                            if lo[f] > 0 {
                                return false;
                            }
                            hi[f] = 0;
                            changed = true;
                        }
                    }
                }
            }
        }
        true
    }

    fn closed_off(&self, lo: &[i32], hi: &[i32]) -> bool {
        let n = self.needs.len();
        let mut comp = vec![usize::MAX; n];
        for s in 0..n {
            if comp[s] != usize::MAX {
                continue;
            }
            comp[s] = s;
            let (mut stack, mut size, mut open) = (vec![s], 0, false);
            while let Some(i) = stack.pop() {
                size += 1;
                for &e in &self.inc[i] {
                    if lo[e] != hi[e] {
                        open = true;
                    }
                    if hi[e] > 0 {
                        let (a, b) = self.edges[e];
                        let j = if a == i { b } else { a };
                        if comp[j] == usize::MAX {
                            comp[j] = s;
                            stack.push(j);
                        }
                    }
                }
            }
            if !open && size < n {
                return true;
            }
        }
        false
    }

    fn search(&mut self, mut lo: Vec<i32>, mut hi: Vec<i32>) {
        if self.count >= self.limit || !self.complete {
            return;
        }
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            self.complete = false;
            return;
        }
        if !self.propagate(&mut lo, &mut hi) || self.closed_off(&lo, &hi) {
            return;
        }
        let mut pick: Option<usize> = None;
        for e in 0..self.edges.len() {
            if lo[e] != hi[e] && pick.is_none_or(|p| hi[e] - lo[e] < hi[p] - lo[p]) {
                pick = Some(e);
            }
        }
        let Some(pick) = pick else {
            self.count += 1;
            if self.first.is_none() {
                self.first = Some(lo.iter().map(|&v| v as usize).collect());
            }
            return;
        };
        for v in (lo[pick]..=hi[pick]).rev() {
            let (mut lo2, mut hi2) = (lo.clone(), hi.clone());
            lo2[pick] = v;
            hi2[pick] = v;
            self.search(lo2, hi2);
        }
    }
}

/// Solutions up to `limit` (bridges per link): (count, complete, the first one).
pub fn count_solutions(
    needs: &[usize],
    edges: &[Edge],
    crosses: &[Vec<usize>],
    max_b: usize,
    limit: usize,
) -> (usize, bool, Option<Vec<usize>>) {
    let mut inc = vec![vec![]; needs.len()];
    for (e, &(a, b)) in edges.iter().enumerate() {
        inc[a].push(e);
        inc[b].push(e);
    }
    let mut s = Solver {
        needs,
        edges,
        crosses,
        inc,
        limit,
        count: 0,
        first: None,
        nodes: 0,
        complete: true,
    };
    let hi = edges
        .iter()
        .map(|&(a, b)| max_b.min(needs[a]).min(needs[b]) as i32)
        .collect();
    s.search(vec![0; edges.len()], hi);
    (s.count, s.complete, s.first)
}

fn attempt(
    rng: &mut Rng,
    rows: usize,
    cols: usize,
    want: usize,
    max_b: usize,
) -> (Vec<Island>, Vec<Edge>, Vec<Vec<usize>>, Vec<usize>) {
    const WATER: i32 = -1;
    const BRIDGE: i32 = -2;
    let mut grid = vec![WATER; rows * cols];
    let mut pts: Vec<Island> = vec![];
    let mut links: Vec<(usize, usize, usize)> = vec![];
    let inside =
        |r: isize, c: isize| r >= 0 && c >= 0 && (r as usize) < rows && (c as usize) < cols;
    let first = (rng.below(rows), rng.below(cols));
    grid[first.0 * cols + first.1] = 0;
    pts.push(first);
    let max_len = 3.max((rows.max(cols) as f64 / 2.0).round() as usize);
    for _ in 0..want * 40 {
        if pts.len() >= want {
            break;
        }
        let from = rng.below(pts.len());
        let (dr, dc) = DIRS[rng.below(4)];
        let length = 2 + rng.below(max_len - 1);
        let (r, c) = (pts[from].0 as isize, pts[from].1 as isize);
        let (tr, tc) = (r + dr * length as isize, c + dc * length as isize);
        if !inside(tr, tc) || grid[tr as usize * cols + tc as usize] != WATER {
            continue;
        }
        let near_island = DIRS.iter().any(|&(a, b)| {
            inside(tr + a, tc + b) && grid[(tr + a) as usize * cols + (tc + b) as usize] >= 0
        });
        if near_island
            || (1..length).any(|k| {
                grid[(r + dr * k as isize) as usize * cols + (c + dc * k as isize) as usize]
                    != WATER
            })
        {
            continue;
        }
        for k in 1..length {
            grid[(r + dr * k as isize) as usize * cols + (c + dc * k as isize) as usize] = BRIDGE;
        }
        grid[tr as usize * cols + tc as usize] = pts.len() as i32;
        pts.push((tr as usize, tc as usize));
        let double = max_b == 2 && rng.unit() < 0.45;
        links.push((from, pts.len() - 1, if double { 2 } else { 1 }));
    }
    let (edges, crosses) = build_edges(rows, cols, &pts);
    let mut count = vec![0; edges.len()];
    for (a, b, k) in links {
        let i = edges
            .iter()
            .position(|&e| e == (a, b) || e == (b, a))
            .unwrap();
        count[i] = k;
    }
    for (i, &(a, b)) in edges.iter().enumerate() {
        if count[i] > 0 || rng.unit() > 0.35 {
            continue;
        }
        let ((ar, ac), (br, bc)) = (pts[a], pts[b]);
        let (dr, dc) = (
            (br > ar) as isize - (br < ar) as isize,
            (bc > ac) as isize - (bc < ac) as isize,
        );
        let mut path = vec![];
        let (mut r, mut c) = (ar as isize + dr, ac as isize + dc);
        while (r, c) != (br as isize, bc as isize) {
            path.push(r as usize * cols + c as usize);
            r += dr;
            c += dc;
        }
        if path.iter().any(|&k| grid[k] != WATER) {
            continue;
        }
        path.iter().for_each(|&k| grid[k] = BRIDGE);
        count[i] = if max_b == 2 && rng.unit() < 0.4 { 2 } else { 1 };
    }
    (pts, edges, crosses, count)
}

/// A board: islands (row, col, number), the links that can be built, the pairs of links that
/// cross, and the solution (bridges per link); `unique` is false when no network tried had one
/// solution (the one with the most islands is kept).
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Board {
    pub size: usize,
    pub islands: Vec<[usize; 3]>,
    pub edges: Vec<[usize; 2]>,
    pub crosses: Vec<[usize; 2]>,
    pub solution: Vec<usize>,
    #[serde(default = "yes")]
    pub unique: bool,
    /// Bridges a pair may share (La Promo's content leaves it out: the settings had it).
    #[serde(default = "two")]
    pub max_bridges: usize,
}

fn yes() -> bool {
    true
}

fn two() -> usize {
    2
}

pub fn make_board(rng: &mut Rng, size: usize, islands: usize, max_b: usize) -> Board {
    let want = 4.max(islands.min(size * size * 10 / 32));
    let mut best: Option<(
        Vec<Island>,
        Vec<Edge>,
        Vec<Vec<usize>>,
        Vec<usize>,
        Vec<usize>,
    )> = None;
    let mut unique = false;
    for _ in 0..ATTEMPTS {
        let (pts, edges, crosses, count) = attempt(rng, size, size, want, max_b);
        let mut needs = vec![0; pts.len()];
        for (&(a, b), &k) in edges.iter().zip(&count) {
            needs[a] += k;
            needs[b] += k;
        }
        let (found, complete, _) = count_solutions(&needs, &edges, &crosses, max_b, 2);
        let one = complete && found == 1;
        if one || best.as_ref().is_none_or(|b| pts.len() > b.0.len()) {
            best = Some((pts, edges, crosses, count, needs));
        }
        if one {
            unique = true;
            break;
        }
    }
    let (pts, edges, crosses, count, needs) = best.unwrap();
    let mut pairs: Vec<[usize; 2]> = crosses
        .iter()
        .enumerate()
        .flat_map(|(x, ys)| ys.iter().filter(move |&&y| x < y).map(move |&y| [x, y]))
        .collect();
    pairs.sort();
    Board {
        size,
        islands: pts
            .iter()
            .enumerate()
            .map(|(i, &(r, c))| [r, c, needs[i]])
            .collect(),
        edges: edges.iter().map(|&(a, b)| [a, b]).collect(),
        crosses: pairs,
        solution: count,
        unique,
        max_bridges: max_b,
    }
}

// ---------------------------------------------------------------- the rules

/// Bridges at each island (its links' counts summed).
fn sums(islands: usize, edges: &[[usize; 2]], bridges: &[usize]) -> Vec<usize> {
    let mut s = vec![0; islands];
    for (e, &k) in edges.iter().zip(bridges) {
        s[e[0]] += k;
        s[e[1]] += k;
    }
    s
}

fn connected(islands: usize, edges: &[[usize; 2]], bridges: &[usize]) -> bool {
    let mut seen = vec![false; islands];
    seen[0] = true;
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        for (e, &k) in edges.iter().zip(bridges) {
            if k > 0 && e.contains(&i) {
                let j = if e[0] == i { e[1] } else { e[0] };
                if !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    seen.iter().all(|&s| s)
}

/// Each island's number met, no crossing bridges, every island linked to every other.
pub fn is_solved(
    islands: &[[usize; 3]],
    edges: &[[usize; 2]],
    crosses: &[[usize; 2]],
    bridges: &[usize],
) -> bool {
    let met = sums(islands.len(), edges, bridges)
        .iter()
        .zip(islands)
        .all(|(&s, i)| s == i[2]);
    is_legal(crosses, bridges) && met && connected(islands.len(), edges, bridges)
}

/// No two built bridges cross.
fn is_legal(crosses: &[[usize; 2]], bridges: &[usize]) -> bool {
    !crosses
        .iter()
        .any(|&[x, y]| bridges[x] > 0 && bridges[y] > 0)
}

/// What the screen shows: islands with exactly their number, islands over it, whether no two
/// built bridges cross, and whether solved.
#[derive(Serialize)]
pub struct Check {
    pub done: Vec<usize>,
    pub over: Vec<usize>,
    pub legal: bool,
    pub solved: bool,
}

pub fn check(
    islands: &[[usize; 3]],
    edges: &[[usize; 2]],
    crosses: &[[usize; 2]],
    bridges: &[usize],
) -> Check {
    let s = sums(islands.len(), edges, bridges);
    Check {
        done: (0..islands.len())
            .filter(|&i| s[i] == islands[i][2])
            .collect(),
        over: (0..islands.len())
            .filter(|&i| s[i] > islands[i][2])
            .collect(),
        legal: is_legal(crosses, bridges),
        solved: is_solved(islands, edges, crosses, bridges),
    }
}

/// A tap on a link: its bridges go 0 → 1 → 2 → 0 (up to `max_b`); a link that would cross a built
/// bridge stays as it is.
pub fn toggle(crosses: &[[usize; 2]], bridges: &[usize], link: usize, max_b: usize) -> Vec<usize> {
    let mut out = bridges.to_vec();
    let blocked = crosses
        .iter()
        .any(|&[x, y]| (x == link && bridges[y] > 0) || (y == link && bridges[x] > 0));
    if !blocked || bridges[link] > 0 {
        out[link] = (bridges[link] + 1) % (max_b + 1);
    }
    out
}

// ---------------------------------------------------------------- levels

/// A level's (board size, islands, par seconds), from 1; two bridges a pair at most.
fn level_row(level: u32) -> (usize, usize, u32) {
    match level {
        0..=10 => (6, 8, 45),
        11..=20 => (7, 11, 70),
        21..=32 => (8, 15, 100),
        33..=42 => (9, 20, 140),
        _ => (10, 26, 180),
    }
}

pub fn level(level: u32) -> (Board, u32) {
    let (size, islands, par) = level_row(level);
    (
        make_board(&mut Rng::for_level("bridges", level), size, islands, 2),
        par,
    )
}

pub fn daily(day: u32, like: u32) -> (Board, u32) {
    let (size, islands, par) = level_row(like);
    (
        make_board(&mut Rng::for_level("bridges.daily", day), size, islands, 2),
        par,
    )
}

// ---------------------------------------------------------------- the contract's calls

/// La Promo's settings that make a board.
#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: usize,
    pub islands: usize,
    pub max_bridges: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            size: 8,
            islands: 14,
            max_bridges: 2,
        }
    }
}

/// The play: the bridges on each link (the answers a submit sends) and the taps made.
#[derive(Serialize, Deserialize)]
pub struct State {
    pub answers: Vec<usize>,
    pub moves: usize,
}

pub struct Bridges;

/// The links' bridges as a well-formed answer: one per link, none above what a pair may share
/// (what the server's `_bridges` accepts).
fn well_formed(b: &Board, answers: &Value) -> Option<Vec<usize>> {
    let list = int_list(answers, 0, b.max_bridges as i64, b.edges.len())?;
    (list.len() == b.edges.len()).then(|| list.iter().map(|&k| k as usize).collect())
}

fn marks(b: &Board, built: &[usize]) -> Value {
    json!(check(&b.islands, &b.edges, &b.crosses, built))
}

impl Game for Bridges {
    type Settings = Settings;
    type Puzzle = Board;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Board, String> {
        if !(4..=12).contains(&s.size)
            || !(1..=40).contains(&s.islands)
            || !(1..=2).contains(&s.max_bridges)
        {
            return Err("size 4 to 12, islands 1 to 40, max_bridges 1 or 2".into());
        }
        Ok(make_board(
            &mut Rng::new(seed),
            s.size,
            s.islands,
            s.max_bridges,
        ))
    }

    fn fits(b: &Board, state: Option<&State>) -> bool {
        let (n, m) = (b.islands.len(), b.edges.len());
        n > 0
            && (1..=2).contains(&b.max_bridges)
            && b.edges.iter().flatten().all(|&i| i < n)
            && b.crosses.iter().flatten().all(|&e| e < m)
            && state.is_none_or(|s| {
                s.answers.len() == m && s.answers.iter().all(|&k| k <= b.max_bridges)
            })
    }

    fn start(b: &Board) -> State {
        State {
            answers: vec![0; b.edges.len()],
            moves: 0,
        }
    }

    /// What Python's `public_view` sends, and the bridges built.
    fn view(b: &Board, s: &State) -> Value {
        json!({"size": b.size, "islands": b.islands, "edges": b.edges, "crosses": b.crosses,
               "answers": s.answers})
    }

    /// A tap on link `{link}`: its bridges go 0 → 1 → … → `max_bridges` → 0. A link a built bridge
    /// crosses can't take its first. The answer is `check`'s: the islands done and over, whether
    /// no bridges cross, whether solved.
    fn step(
        b: &Board,
        s: &State,
        mv: &Value,
        _elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(tap(b, s, mv))
    }

    /// Python's `score` inputs: whether the answers are a board of this puzzle's links, and the
    /// marks (`check`'s) with the islands' numbers.
    fn check(b: &Board, answers: &Value, _args: &Value) -> Option<Value> {
        Some(match well_formed(b, answers) {
            Some(built) => {
                let mut out = marks(b, &built);
                out["valid"] = json!(true);
                out
            }
            None => {
                json!({"valid": false, "done": [], "over": [], "legal": false, "solved": false})
            }
        })
    }

    /// `valid` (a board of the puzzle's links), `built` (bridges in all), `legal`, `solved`,
    /// `islands` and the `islands_done` with exactly their number, and the `moves` tapped.
    fn result(b: &Board, s: &State) -> Value {
        let marks = marks(b, &s.answers);
        json!({"valid": true, "built": s.answers.iter().sum::<usize>(), "legal": marks["legal"],
               "solved": marks["solved"], "islands": b.islands.len(),
               "islands_done": marks["done"].as_array().map_or(0, Vec::len), "moves": s.moves})
    }

    fn reveal(b: &Board, _s: &State) -> Value {
        json!({"solution": b.solution})
    }

    /// A solve is never quicker than 600 ms an island.
    fn timing(b: &Board, _s: Option<&State>) -> Option<Value> {
        Some(floor(b.islands.len() as i64 * MS_PER_ISLAND))
    }

    /// A board that may have more than one solution (`unique` false).
    fn issues(b: &Board, _args: &Value) -> Option<Vec<Value>> {
        Some(if b.unique {
            vec![]
        } else {
            vec![issue(
                "not_unique",
                "warn",
                "This day's board may have more than one solution.",
            )]
        })
    }

    /// A solution found from the islands' numbers alone, the taps it takes (the par: one a
    /// bridge) and whether it is the only one (a search that ran out says no).
    fn solve(b: &Board) -> Option<Value> {
        let needs: Vec<usize> = b.islands.iter().map(|i| i[2]).collect();
        let edges: Vec<Edge> = b.edges.iter().map(|&[x, y]| (x, y)).collect();
        let mut crosses = vec![vec![]; edges.len()];
        for &[x, y] in &b.crosses {
            crosses[x].push(y);
            crosses[y].push(x);
        }
        let (found, complete, first) = count_solutions(&needs, &edges, &crosses, b.max_bridges, 2);
        let moves = first.as_ref().map(|s| s.iter().sum::<usize>());
        Some(json!({"solution": first, "moves": moves, "unique": complete && found == 1}))
    }
}

fn tap(b: &Board, s: &State, mv: &Value) -> Moved<State> {
    playing(is_solved(&b.islands, &b.edges, &b.crosses, &s.answers))?;
    let link = mv
        .get("link")
        .and_then(Value::as_u64)
        .map(|k| k as usize)
        .filter(|&k| k < b.edges.len())
        .ok_or_else(|| refuse("invalid_move", "Tap one of the links."))?;
    let answers = toggle(&b.crosses, &s.answers, link, b.max_bridges);
    if answers == s.answers {
        return Err(blocked());
    }
    let solved = is_solved(&b.islands, &b.edges, &b.crosses, &answers);
    Ok(Step {
        answer: marks(b, &answers),
        state: State {
            answers,
            moves: s.moves + 1,
        },
        finished: solved,
        pause_ms: 0,
    })
}

fn blocked() -> Refused {
    refuse("blocked", "A bridge already crosses that link.")
}

/// Every `bridges.*` call: the contract's, and the older ones Mossgrid's screens use (`level`,
/// `daily`, `toggle`, and the flat forms of `make` and `check`).
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "level" => crate::level_arg(args).map(|n| board_json(level(n))),
        "daily" => arg(args, "day").and_then(|day| Ok(board_json(daily(day, arg(args, "like")?)))),
        "make" if args.get("settings").is_none() => {
            return serve::<Bridges>("make", &json!({"seed": args.get("seed"), "settings": args}));
        }
        "toggle" => toggle_call(args),
        "check" if args.get("puzzle").is_none() => flat_check(args),
        _ => return serve::<Bridges>(name, args),
    })
}

fn board_json((b, par_s): (Board, u32)) -> Value {
    json!({"size": b.size, "islands": b.islands, "edges": b.edges, "crosses": b.crosses,
           "solution": b.solution, "par_s": par_s})
}

fn toggle_call(args: &Value) -> Result<Value, String> {
    let crosses: Vec<[usize; 2]> = arg(args, "crosses")?;
    let built: Vec<usize> = arg(args, "bridges")?;
    let link: usize = arg(args, "link")?;
    if link >= built.len() || crosses.iter().flatten().any(|&e| e >= built.len()) {
        return Err("no such link".into());
    }
    Ok(json!(toggle(&crosses, &built, link, 2)))
}

/// `check` with the islands, links and crosses beside the bridges, not wrapped in a puzzle.
fn flat_check(args: &Value) -> Result<Value, String> {
    let islands: Vec<[usize; 3]> = arg(args, "islands")?;
    let edges: Vec<[usize; 2]> = arg(args, "edges")?;
    let crosses: Vec<[usize; 2]> = arg(args, "crosses")?;
    let built: Vec<usize> = arg(args, "bridges")?;
    if built.len() != edges.len()
        || edges.iter().flatten().any(|&i| i >= islands.len())
        || crosses.iter().flatten().any(|&e| e >= built.len())
        || islands.is_empty()
    {
        return Err("one count per link".into());
    }
    Ok(json!(check(&islands, &edges, &crosses, &built)))
}
