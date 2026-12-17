//! Word Search+: find the themed words hidden in a grid of letters. Words run across and down, and
//! (by the settings) on the diagonals and backwards; the gaps are random letters or decoys made of
//! the words' own. The list of words shows, or only its theme and size (the hard way). A few bonus
//! words of the theme are hidden too and aren't listed. A step game: each line the player drags
//! (`{a, b}`, the cells it runs between) is a move. The same rules as La Promo's
//! `apps/api/app/games/word_search/game.py` (tests/contract/word_search.rs checks them against
//! it). Points (700 for the listed words, up to 300 for speed when all are found, a bonus word's)
//! and `fast_play` are the caller's: `result` gives each word's time and when the list was done.
//!
//! `content` is La Promo's themes (`word_search/data/themes.json`): `{themes: [{name, words}]}`,
//! the words in upper case A-Z.

use crate::game::{Game, Moved, Step, issue, playing, refuse, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const LATE_MS: i64 = 1_500; // a line sent as the clock ran out still counts if it comes this soon after
const MS_PER_WORD: i64 = 1_500; // the least a person takes to find a listed word (`timing`)
const FAST_MS: i64 = 400; // a word found this soon after the last (or the start) is flagged (`timing`)
const FILL: &[u8] = b"ABCDEFGHIJKLMNOPRSTUVWY"; // filler letters (no Q, X, Z: they would stand out)
const THEME_TRIES: usize = 8; // themes tried for a grid that holds the whole list
const TRIES: usize = 150; // random places tried for a word before every place is scanned

fn dirs(name: &str) -> &'static [(i32, i32)] {
    match name {
        "straight" => &[(0, 1), (1, 0)],
        "diagonal" => &[(0, 1), (1, 0), (1, 1), (-1, 1)],
        _ => &[
            (0, 1),
            (1, 0),
            (1, 1),
            (-1, 1),
            (0, -1),
            (-1, 0),
            (-1, -1),
            (1, -1),
        ],
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The game's clock, in seconds: the game is over a little after it.
    pub time_limit_s: i64,
    /// Cells a side.
    pub size: usize,
    /// Words in the list.
    pub count: usize,
    /// `straight`, `diagonal` or `all` (backwards too).
    pub dirs: String,
    /// Themed words hidden in the grid, not in the list.
    pub bonus_words: usize,
    /// The gaps filled with the words' own letters (decoys).
    pub theme_fill: bool,
    /// Only the theme and the count show.
    pub hide_list: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 240,
            size: 10,
            count: 10,
            dirs: "all".into(),
            bonus_words: 2,
            theme_fill: true,
            hide_list: false,
        }
    }
}

#[derive(Deserialize)]
struct Theme {
    name: String,
    words: Vec<String>,
}

#[derive(Deserialize)]
struct Content {
    themes: Vec<Theme>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Placed {
    pub word: String,
    /// The cell its first letter is in (row × size + column) and its last.
    pub a: usize,
    pub b: usize,
    pub bonus: bool,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub size: usize,
    /// The letters, row by row.
    pub grid: String,
    pub placed: Vec<Placed>,
    pub theme: String,
    /// Words the list was meant to have (fewer when they didn't fit).
    pub count: usize,
    pub hide_list: bool,
    pub time_limit_s: i64,
    /// Bonus words the settings wanted hidden (`issues` says when fewer fit).
    #[serde(default = "two")]
    pub bonus_words: usize,
}

fn two() -> usize {
    2
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Found {
    pub word: String,
    pub a: usize,
    pub b: usize,
    pub bonus: bool,
    /// Milliseconds since the last word found (or the start).
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    pub found: Vec<Found>,
    pub last_ms: i64,
    /// The clock when the whole list was found.
    pub done_ms: Option<i64>,
    pub finished: bool,
    /// `all` or `time`.
    pub end: Option<String>,
}

/// A word inside another (MOLE in MOLECULE), either way round, would be found twice.
fn clash(a: &str, b: &str) -> bool {
    let rev = |s: &str| s.chars().rev().collect::<String>();
    a.contains(b) || b.contains(a) || b.contains(&rev(a)) || a.contains(&rev(b))
}

/// The cells of the straight or diagonal line from cell `a` to cell `b`, or None.
pub fn line_cells(n: usize, a: usize, b: usize) -> Option<Vec<usize>> {
    let (r1, c1, r2, c2) = (
        (a / n) as i32,
        (a % n) as i32,
        (b / n) as i32,
        (b % n) as i32,
    );
    let (dr, dc) = (r2 - r1, c2 - c1);
    if dr != 0 && dc != 0 && dr.abs() != dc.abs() {
        return None;
    }
    let (step_r, step_c) = (dr.signum(), dc.signum());
    let length = dr.abs().max(dc.abs()) + 1;
    Some(
        (0..length)
            .map(|k| ((r1 + step_r * k) * n as i32 + c1 + step_c * k) as usize)
            .collect(),
    )
}

/// A grid of the theme's words: `count` listed and up to `bonus_words` hidden ones, every one
/// placed (a word that finds no place is swapped for another of the theme).
fn make_grid(rng: &mut Rng, s: &Settings, theme: &Theme) -> Puzzle {
    let n = s.size;
    let mut pool: Vec<&String> = theme.words.iter().filter(|w| w.len() <= n).collect();
    rng.shuffle(&mut pool);
    let mut fit: Vec<&String> = vec![];
    for w in pool {
        if !fit.iter().any(|x| clash(x, w)) {
            fit.push(w);
        }
    }
    let mut want: Vec<&String> = fit.iter().take(s.count).copied().collect();
    want.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut spare: Vec<&String> = fit.iter().skip(s.count).copied().collect();
    let mut grid = vec![0u8; n * n];
    let mut placed: Vec<Placed> = vec![];
    let ways = dirs(&s.dirs);

    // how many of the word's letters are already there, or None when it doesn't fit
    let fits = |grid: &[u8], word: &str, r: i32, c: i32, dr: i32, dc: i32| -> Option<usize> {
        let len = word.len() as i32;
        let (er, ec) = (r + dr * (len - 1), c + dc * (len - 1));
        if !(0..n as i32).contains(&er) || !(0..n as i32).contains(&ec) {
            return None;
        }
        let mut cross = 0;
        for (k, ch) in word.bytes().enumerate() {
            let cur = grid[((r + dr * k as i32) * n as i32 + c + dc * k as i32) as usize];
            if cur == ch {
                cross += 1;
            } else if cur != 0 {
                return None;
            }
        }
        (cross != word.len()).then_some(cross)
    };

    // the word where it crosses the most letters among random tries, else the first place that
    // fits; false when it fits nowhere
    let put = |rng: &mut Rng,
               grid: &mut Vec<u8>,
               placed: &mut Vec<Placed>,
               word: &str,
               bonus: bool|
     -> bool {
        let mut best: Option<(usize, i32, i32, i32, i32)> = None;
        for _ in 0..TRIES {
            let (dr, dc) = ways[rng.below(ways.len())];
            let (r, c) = (rng.below(n) as i32, rng.below(n) as i32);
            let Some(cross) = fits(grid, word, r, c, dr, dc) else {
                continue;
            };
            if best.is_none_or(|b| cross > b.0) {
                best = Some((cross, r, c, dr, dc));
                if cross >= 1 && rng.unit() < 0.5 {
                    break;
                }
            }
        }
        if best.is_none() {
            let off = rng.below(n * n);
            'scan: for step in 0..n * n {
                let at = (step + off) % (n * n);
                let (r, c) = ((at / n) as i32, (at % n) as i32);
                for &(dr, dc) in ways {
                    if let Some(cross) = fits(grid, word, r, c, dr, dc) {
                        best = Some((cross, r, c, dr, dc));
                        break 'scan;
                    }
                }
            }
        }
        let Some((_, r, c, dr, dc)) = best else {
            return false;
        };
        for (k, ch) in word.bytes().enumerate() {
            grid[((r + dr * k as i32) * n as i32 + c + dc * k as i32) as usize] = ch;
        }
        let end = word.len() as i32 - 1;
        placed.push(Placed {
            word: word.into(),
            a: (r * n as i32 + c) as usize,
            b: ((r + dr * end) * n as i32 + c + dc * end) as usize,
            bonus,
        });
        true
    };

    let mut queue: std::collections::VecDeque<&String> = want.into_iter().collect();
    while let Some(word) = queue.pop_front() {
        if !put(rng, &mut grid, &mut placed, word, false) && !spare.is_empty() {
            queue.push_back(spare.remove(0));
        }
    }
    let mut hidden = 0;
    while !spare.is_empty() && hidden < s.bonus_words {
        let word = spare.remove(0);
        if put(rng, &mut grid, &mut placed, word, true) {
            hidden += 1;
        }
    }
    let letters: Vec<u8> = placed.iter().flat_map(|p| p.word.bytes()).collect();
    for ch in grid.iter_mut() {
        if *ch == 0 {
            *ch = if s.theme_fill && !letters.is_empty() {
                letters[rng.below(letters.len())]
            } else {
                FILL[rng.below(FILL.len())]
            };
        }
    }
    Puzzle {
        size: n,
        grid: String::from_utf8_lossy(&grid).into_owned(),
        placed,
        theme: theme.name.clone(),
        count: s.count,
        hide_list: s.hide_list,
        time_limit_s: s.time_limit_s,
        bonus_words: s.bonus_words,
    }
}

fn listed(p: &Puzzle) -> impl Iterator<Item = &Placed> {
    p.placed.iter().filter(|x| !x.bonus)
}

pub struct WordSearch;

impl Game for WordSearch {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        let content: Content = serde_json::from_value(content.clone())
            .map_err(|e| format!("bad `content`: {e} ({{themes: [{{name, words}}]}})"))?;
        if !(10..=900).contains(&s.time_limit_s)
            || !(7..=12).contains(&s.size)
            || !(4..=12).contains(&s.count)
            || s.bonus_words > 3
            || !["straight", "diagonal", "all"].contains(&s.dirs.as_str())
        {
            return Err("time_limit_s is 10 to 900, size 7 to 12, count 4 to 12, bonus_words 0 to 3, dirs straight, diagonal or all".into());
        }
        let mut rng = Rng::new(seed);
        let mut pool: Vec<&Theme> = content.themes.iter().collect();
        rng.shuffle(&mut pool);
        let mut best: Option<Puzzle> = None;
        let mut best_has = (-1i64, -1i64);
        for theme in pool.into_iter().take(THEME_TRIES) {
            let puzzle = make_grid(&mut rng, s, theme);
            let on_list = listed(&puzzle).count() as i64;
            let has = (on_list, puzzle.placed.len() as i64 - on_list);
            if has > best_has {
                best_has = has;
                best = Some(puzzle);
            }
            if has >= (s.count as i64, s.bonus_words as i64) {
                break;
            }
        }
        best.ok_or_else(|| "No theme has words that fit the grid.".into())
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let cells = p.size * p.size;
        (7..=12).contains(&p.size)
            && p.grid.len() == cells
            && p.grid.is_ascii()
            && p.time_limit_s > 0
            && p.placed
                .iter()
                .all(|x| x.a < cells && x.b < cells && !x.word.is_empty())
            && state.is_none_or(|s| s.found.iter().all(|f| f.a < cells && f.b < cells))
    }

    fn start(_p: &Puzzle) -> State {
        State {
            found: vec![],
            last_ms: 0,
            done_ms: None,
            finished: false,
            end: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        let n = p.size;
        let mut words: Vec<&String> = listed(p).map(|x| &x.word).collect();
        words.sort();
        json!({"size": n,
               "grid": (0..n).map(|r| &p.grid[r * n..(r + 1) * n]).collect::<Vec<_>>(),
               "theme": p.theme, "count": words.len(),
               "words": if p.hide_list { Value::Null } else { json!(words) },
               "bonus_total": p.placed.len() - words.len(),
               "found": s.found.iter().map(|f| json!({"word": f.word, "a": f.a, "b": f.b, "bonus": f.bonus})).collect::<Vec<_>>(),
               "finished": s.finished})
    }

    /// `{a: cell, b: cell}`: the line of cells from `a` to `b`. `found` when it spells a word of
    /// the grid (listed or bonus) in either direction, `already` for one found before, `miss`
    /// otherwise. A line that isn't straight or diagonal is refused.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(drag(p, s, mv, elapsed_ms))
    }

    /// The listed words found out of the list, the bonus words found, each word's time and the
    /// clock when the list was done.
    fn result(p: &Puzzle, s: &State) -> Value {
        let got = s.found.iter().filter(|f| !f.bonus).count();
        json!({"listed": listed(p).count(), "found": got, "bonus_found": s.found.len() - got,
               "words": s.found.iter().map(|f| json!({"word": f.word, "bonus": f.bonus, "ms": f.ms})).collect::<Vec<_>>(),
               "done_ms": s.done_ms, "end": s.end})
    }

    /// Every word with where it runs and whether it was found.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        json!({"theme": p.theme,
               "words": p.placed.iter().map(|x| json!({"word": x.word, "a": x.a, "b": x.b,
                   "bonus": x.bonus, "found": s.found.iter().any(|f| f.word == x.word)})).collect::<Vec<_>>()})
    }

    /// The least a person takes: 1.5 s a listed word. `fast_play`: words found under 400 ms after
    /// the last one (or the start).
    fn timing(p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let quick: Vec<i64> = s.map_or(vec![], |s| {
            s.found
                .iter()
                .map(|f| f.ms)
                .filter(|&ms| ms < FAST_MS)
                .collect()
        });
        let fast = match quick.iter().min() {
            None => json!({}),
            Some(fastest) => json!({"quick_finds": format!(
                "{} in under {FAST_MS} ms (fastest {fastest} ms)", quick.len())}),
        };
        Some(json!({"min_time_ms": listed(p).count() as i64 * MS_PER_WORD, "fast_play": fast}))
    }

    /// A grid that holds fewer listed words than the day meant (`short_list`) or fewer bonus
    /// words than the settings want (`short_bonus`).
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        let on_list = listed(p).count();
        let bonus = p.placed.len() - on_list;
        let mut out = vec![];
        if on_list < p.count {
            out.push(issue(
                "short_list",
                "warn",
                &format!(
                    "Only {on_list} of {} words fit this day's grid ({}): a bigger grid or fewer words.",
                    p.count, p.theme
                ),
            ));
        }
        if bonus < p.bonus_words {
            out.push(issue(
                "short_bonus",
                "warn",
                &format!("Only {bonus} bonus words fit this day's grid."),
            ));
        }
        Some(out)
    }
}

fn drag(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let limit_ms = p.time_limit_s * 1000;
    if elapsed_ms > limit_ms + LATE_MS {
        let mut over = s.clone();
        over.finished = true;
        over.end = Some("time".into());
        return Ok(Step {
            state: over,
            answer: json!({"result": "time_up", "end": "time"}),
            finished: true,
            pause_ms: 0,
        });
    }
    let n = p.size;
    let max = (n * n) as i64 - 1;
    let (Some(a), Some(b)) = (whole(mv.get("a"), 0, max), whole(mv.get("b"), 0, max)) else {
        return Err(refuse(
            "invalid_move",
            "Send the cells the line runs between.",
        ));
    };
    let (a, b) = (a as usize, b as usize);
    let Some(cells) = line_cells(n, a, b) else {
        return Err(refuse("not_a_line", "Pick a straight or diagonal line."));
    };
    let text: String = cells
        .iter()
        .map(|&k| p.grid.as_bytes()[k] as char)
        .collect();
    let back: String = text.chars().rev().collect();
    let word = p.placed.iter().find(|x| x.word == text || x.word == back);
    let mut new = s.clone();
    let mut answer = json!({"a": a, "b": b});
    match word {
        Some(w) if cells.len() >= 2 => {
            if s.found.iter().any(|f| f.word == w.word) {
                answer["result"] = json!("already");
                answer["word"] = json!(w.word);
            } else {
                new.found.push(Found {
                    word: w.word.clone(),
                    a,
                    b,
                    bonus: w.bonus,
                    ms: (elapsed_ms - s.last_ms).max(0),
                });
                new.last_ms = elapsed_ms;
                answer["result"] = json!("found");
                answer["word"] = json!(w.word);
                answer["bonus"] = json!(w.bonus);
            }
        }
        _ => answer["result"] = json!("miss"),
    }
    let on_list = listed(p).count();
    let got = new.found.iter().filter(|f| !f.bonus).count();
    if got == on_list {
        new.done_ms = Some(s.done_ms.unwrap_or(elapsed_ms));
        new.finished = true;
        new.end = Some("all".into());
    } else if elapsed_ms >= limit_ms {
        // in the grace: it counts, then over
        new.finished = true;
        new.end = Some("time".into());
    }
    answer["found"] = json!(got);
    answer["bonus_found"] = json!(new.found.len() - got);
    answer["end"] = json!(new.end);
    let finished = new.finished;
    Ok(Step {
        state: new,
        answer,
        finished,
        pause_ms: 0,
    })
}
