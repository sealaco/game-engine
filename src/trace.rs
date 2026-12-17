//! Trace: a path joins some dots, then hides; swipe its lines in one stroke before the tracing
//! time runs out. A step game served one path at a time: a wrong dot, a lifted finger or the time
//! costs a life and serves another path made for the same place; coal (red dots) ends the run, as
//! does the last life. The same rules as La Promo's `apps/api/app/games/trace/game.py`
//! (tests/contract/trace.rs checks them against it). The score (a share of 1,000 for the paths
//! traced, the perfect-run bonus, a life's cost) is the caller's.
//!
//! A stroke may draw the path's lines in any order from an end. The rules time each path from when
//! it was served (never sooner than the path took to show, never later than the tracing time); a
//! twist's warning, the board turning and a miss's reveal are taken off the clock (`pause_ms`).

use crate::game::{Game, Moved, Step, int_list, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

const LATE_SLACK_MS: i64 = 2_500; // the app's tracing clock starts after the server's answer reached it
const EARLY_SLACK_MS: i64 = 250; // the least a path takes to show, less this, before a stroke can end
const MAX_TRAIL: usize = 40;
const WALKS: usize = 120; // walks tried for a path
const ENOUGH_NEAR: usize = 8; // walks near its difficulty to pick from
const LOAD_BAND: f64 = 0.5; // how near counts
const STRAIGHT_ODDS: [f64; 4] = [0.0, 0.25, 0.5, 0.75]; // a walk's odds of going straight on
const HEX_R: i64 = 3;
const HEX_STEPS: [(i64, i64); 6] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)];
const ROTATIONS: [&str; 3] = ["quarter", "half", "mirror"]; // a path's twists never turn the board twice
const LOOP_LOAD: f64 = 1.5; // what a loop adds to a path's difficulty
const GAP_MS: i64 = 250; // the pause before a path shows
const TWIST_GAP_MS: i64 = 1100; // the pause before a twisted path shows: its warning
const FAIL_MS: i64 = 1600; // a miss's reveal (the path it was) before the next path
const TURN_MS: i64 = 850; // the board turning, and the pause after it

fn max_dots(kind: &str) -> usize {
    match kind {
        "3" => 8,
        "4" => 12,
        "5" => 14,
        _ => 16,
    }
}

/// La Promo's settings that make the paths and judge the strokes (the points and the screen's
/// own switches are the caller's).
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub target: usize,
    /// `grow`, `3`, `4`, `5` or `hex`.
    pub grid: String,
    pub grid_4_from: usize,
    pub grid_5_from: usize,
    pub hex_from: usize,
    /// `either`, `order` or `reverse`.
    pub direction: String,
    pub revisit: bool,
    pub hazards: usize,
    pub coal_ends_run: bool,
    pub coal_near: bool,
    pub lives: usize,
    pub load_start: f64,
    pub load_end: f64,
    pub stretch_paths: usize,
    pub stretch_step: f64,
    /// `whole`, `draw` or `flash`.
    pub preview: String,
    pub preview_base_ms: i64,
    pub preview_per_line_ms: i64,
    pub preview_per_line_end_ms: i64,
    pub step_ms: i64,
    /// `none`, `quarter`, `half`, `mirror` or `mix`.
    pub turn: String,
    pub trace_base_s: i64,
    pub trace_per_dot_ms: i64,
    pub trace_per_loop_ms: i64,
    pub twist_from: usize,
    pub twist_odds: u32,
    pub twist_max: usize,
    pub twist_two: u32,
    pub twist_quarter: bool,
    pub twist_half: bool,
    pub twist_mirror: bool,
    pub twist_back: bool,
    pub twist_ink: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            target: 20,
            grid: "grow".into(),
            grid_4_from: 4,
            grid_5_from: 10,
            hex_from: 0,
            direction: "either".into(),
            revisit: false,
            hazards: 0,
            coal_ends_run: true,
            coal_near: true,
            lives: 3,
            load_start: 2.5,
            load_end: 6.5,
            stretch_paths: 6,
            stretch_step: 1.5,
            preview: "whole".into(),
            preview_base_ms: 400,
            preview_per_line_ms: 400,
            preview_per_line_end_ms: 350,
            step_ms: 300,
            turn: "none".into(),
            trace_base_s: 2,
            trace_per_dot_ms: 500,
            trace_per_loop_ms: 1500,
            twist_from: 15,
            twist_odds: 50,
            twist_max: 1,
            twist_two: 0,
            twist_quarter: true,
            twist_half: true,
            twist_mirror: false,
            twist_back: false,
            twist_ink: false,
        }
    }
}

impl Settings {
    fn valid(&self) -> bool {
        let loads =
            (1.0..=20.0).contains(&self.load_start) && (1.0..=20.0).contains(&self.load_end);
        (5..=60).contains(&self.target)
            && ["grow", "3", "4", "5", "hex"].contains(&self.grid.as_str())
            && self.grid_4_from <= 60
            && self.grid_5_from <= 60
            && self.hex_from <= 60
            && ["either", "order", "reverse"].contains(&self.direction.as_str())
            && self.hazards <= 5
            && (1..=5).contains(&self.lives)
            && loads
            && self.stretch_paths <= 60
            && (0.0..=6.0).contains(&self.stretch_step)
            && ["whole", "draw", "flash"].contains(&self.preview.as_str())
            && (0..=3000).contains(&self.preview_base_ms)
            && (150..=1500).contains(&self.preview_per_line_ms)
            && (150..=1500).contains(&self.preview_per_line_end_ms)
            && (100..=800).contains(&self.step_ms)
            && ["none", "quarter", "half", "mirror", "mix"].contains(&self.turn.as_str())
            && (1..=10).contains(&self.trace_base_s)
            && (150..=1500).contains(&self.trace_per_dot_ms)
            && (0..=5000).contains(&self.trace_per_loop_ms)
            && self.twist_from <= 60
            && self.twist_odds <= 100
            && self.twist_max <= 2
            && self.twist_two <= 100
    }

    fn twist_pool(&self) -> Vec<&'static str> {
        [
            ("quarter", self.twist_quarter),
            ("half", self.twist_half),
            ("mirror", self.twist_mirror),
            ("back", self.twist_back),
            ("ink", self.twist_ink),
        ]
        .into_iter()
        .filter_map(|(t, on)| on.then_some(t))
        .collect()
    }

    /// Whether path `index` may get twists.
    fn twists_at(&self, index: usize) -> bool {
        self.twist_from > 0
            && index + 1 >= self.twist_from
            && self.twist_max > 0
            && self.twist_odds > 0
            && !self.twist_pool().is_empty()
    }

    /// How far into the run path `index` (0 the first) is: 0 to 1.
    fn share(&self, index: usize) -> f64 {
        (index as f64 / (self.target as i64 - 1).max(1) as f64).min(1.0)
    }

    /// The grid of path `index`: a growing run moves up at each step's path number.
    pub fn grid_at(&self, index: usize) -> &str {
        if self.grid != "grow" {
            return &self.grid;
        }
        let number = index + 1;
        [
            ("3", 1),
            ("4", self.grid_4_from),
            ("5", self.grid_5_from),
            ("hex", self.hex_from),
        ]
        .into_iter()
        .filter(|&(_, at)| at > 0 && number >= at)
        .map(|(kind, _)| kind)
        .last()
        .unwrap()
    }

    /// The difficulty path `index` is made for.
    pub fn load_at(&self, index: usize) -> f64 {
        let load = self.load_start + (self.load_end - self.load_start) * self.share(index);
        let stretch = index as i64 >= self.target as i64 - self.stretch_paths as i64;
        load + if stretch { self.stretch_step } else { 0.0 }
    }

    /// How long a path of `lines` straight lines shows whole.
    pub fn preview_ms(&self, index: usize, lines: usize) -> i64 {
        let (a, b) = (
            self.preview_per_line_ms as f64,
            self.preview_per_line_end_ms as f64,
        );
        let per = a + (b - a) * self.share(index);
        round_half_even(self.preview_base_ms as f64 + per * lines.max(1) as f64)
    }

    /// How long a path shows (the screen's clock for it): `steps` is its dot-to-dot lines.
    pub fn show_ms(&self, index: usize, lines: usize, steps: usize) -> i64 {
        match self.preview.as_str() {
            "whole" => self.preview_ms(index, lines),
            "draw" => (steps.max(1) as i64 - 1) * self.step_ms + self.preview_ms(index, lines),
            _ => steps.max(1) as i64 * self.step_ms,
        }
    }

    pub fn limit_ms(&self, dots: usize, loops: usize) -> i64 {
        self.trace_base_s * 1000
            + self.trace_per_dot_ms * dots as i64
            + self.trace_per_loop_ms * loops as i64
    }
}

type Grid = (Vec<(f64, f64)>, Vec<Vec<usize>>, i64);

/// The dots of a grid (3, 4, 5: squares; hex: 37 dots), the dots one step from each, and the angle
/// of a quarter turn (90°, 60° on the hexagon).
pub fn make_grid(kind: &str) -> Grid {
    if kind == "hex" {
        let cells: Vec<(i64, i64)> = (-HEX_R..=HEX_R)
            .flat_map(|r| (-HEX_R..=HEX_R).map(move |q| (q, r)))
            .filter(|&(q, r)| (q + r).abs() <= HEX_R)
            .collect();
        let at = |cell: (i64, i64)| cells.iter().position(|&c| c == cell);
        let pts = cells
            .iter()
            .map(|&(q, r)| (q as f64 + r as f64 / 2.0, r as f64 * 3f64.sqrt() / 2.0))
            .collect();
        let nbrs = cells
            .iter()
            .map(|&(q, r)| {
                HEX_STEPS
                    .iter()
                    .filter_map(|&(dq, dr)| at((q + dq, r + dr)))
                    .collect()
            })
            .collect();
        return (pts, nbrs, 60);
    }
    let n: i64 = kind.parse().unwrap();
    let mut pts = vec![];
    let mut nbrs = vec![];
    for r in 0..n {
        for c in 0..n {
            pts.push((c as f64, r as f64));
            let mut near = vec![];
            for dr in -1..=1 {
                for dc in -1..=1 {
                    if (dr != 0 || dc != 0)
                        && (0..n).contains(&(r + dr))
                        && (0..n).contains(&(c + dc))
                    {
                        near.push(((r + dr) * n + c + dc) as usize);
                    }
                }
            }
            nbrs.push(near);
        }
    }
    (pts, nbrs, 90)
}

/// How many dots a grid has: 9, 16 or 25 for the squares, 37 for the hexagon (what `make_grid(kind).0.len()` is).
fn dot_count(kind: &str) -> usize {
    match kind {
        "hex" => 37,
        n => n.parse::<usize>().map_or(0, |n| n * n),
    }
}

fn edge(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// The dot-to-dot lines a path draws (a path never draws one twice).
fn path_lines(path: &[usize]) -> HashSet<(usize, usize)> {
    path.windows(2).map(|w| edge(w[0], w[1])).collect()
}

type Pt = (f64, f64);

fn side(p: Pt, q: Pt, r: Pt) -> f64 {
    (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
}

/// Lines of the path that cross between dots (two diagonals of a square).
fn crossings(pts: &[Pt], path: &[usize]) -> usize {
    let segs: Vec<(Pt, Pt)> = path.windows(2).map(|w| (pts[w[0]], pts[w[1]])).collect();
    let mut count = 0;
    for (i, &(p1, p2)) in segs.iter().enumerate() {
        for &(p3, p4) in segs.iter().skip(i + 2) {
            if side(p3, p4, p1) * side(p3, p4, p2) < -1e-9
                && side(p1, p2, p3) * side(p1, p2, p4) < -1e-9
            {
                count += 1;
            }
        }
    }
    count
}

/// The straight lines a path is made of: one, plus one at each turn.
pub fn straight_lines(pts: &[Pt], path: &[usize]) -> usize {
    let mut lines = 1;
    for w in path.windows(3) {
        let u = (pts[w[1]].0 - pts[w[0]].0, pts[w[1]].1 - pts[w[0]].1);
        let v = (pts[w[2]].0 - pts[w[1]].0, pts[w[2]].1 - pts[w[1]].1);
        if (u.0 * v.1 - u.1 * v.0).abs() > 1e-9 || u.0 * v.0 + u.1 * v.1 < 0.0 {
            lines += 1;
        }
    }
    lines
}

fn distinct(path: &[usize]) -> usize {
    let mut dots = path.to_vec();
    dots.sort_unstable();
    dots.dedup();
    dots.len()
}

/// How hard a path is to keep in mind: its straight lines, a quarter for each further dot along
/// them, half for each crossing and `LOOP_LOAD` for each dot it comes back through.
pub fn path_load(pts: &[Pt], path: &[usize]) -> f64 {
    let (lines, longer, loops) = load_parts(pts, path);
    exact_load(pts, path, lines, longer, loops)
}

/// The straight lines, the further dots along them and the dots come back through.
fn load_parts(pts: &[Pt], path: &[usize]) -> (usize, usize, usize) {
    let lines = straight_lines(pts, path);
    (lines, path.len() - 1 - lines, path.len() - distinct(path))
}

fn exact_load(pts: &[Pt], path: &[usize], lines: usize, longer: usize, loops: usize) -> f64 {
    lines as f64
        + 0.25 * longer as f64
        + 0.5 * crossings(pts, path) as f64
        + LOOP_LOAD * loops as f64
}

/// One random walk of up to `length` dots, going straight on with `straight` odds; with `revisit`
/// it may come back through a dot (never along the same line twice).
fn walk(
    rng: &mut Rng,
    pts: &[Pt],
    nbrs: &[Vec<usize>],
    length: usize,
    revisit: bool,
    straight: f64,
) -> Vec<usize> {
    let mut path = vec![rng.below(nbrs.len())];
    let mut seen = vec![false; nbrs.len()];
    seen[path[0]] = true;
    let mut used: Vec<(usize, usize)> = Vec::with_capacity(length);
    // (a dot has at most 8 dots one step from it)
    let (mut options, mut back) = ([0usize; 8], [0usize; 8]);
    while path.len() < length {
        let at = path[path.len() - 1];
        let prev = (path.len() > 1).then(|| path[path.len() - 2]);
        let mut count = 0;
        for &j in &nbrs[at] {
            let open = if revisit {
                Some(j) != prev && !used.contains(&edge(at, j))
            } else {
                !seen[j]
            };
            if open {
                options[count] = j;
                count += 1;
            }
        }
        if count == 0 {
            break;
        }
        let options = &options[..count];
        let on = prev.and_then(|prev| {
            let ahead = (
                pts[at].0 + (pts[at].0 - pts[prev].0),
                pts[at].1 + (pts[at].1 - pts[prev].1),
            );
            options.iter().copied().find(|&j| {
                let (dx, dy) = (pts[j].0 - ahead.0, pts[j].1 - ahead.1);
                dx * dx + dy * dy < 1e-12
            })
        });
        let mut backs = 0;
        if revisit {
            for &j in options.iter().filter(|&&j| seen[j]) {
                back[backs] = j;
                backs += 1;
            }
        }
        let next = if let Some(on) = on.filter(|_| rng.unit() < straight) {
            on
        } else if backs > 0 && rng.unit() < 0.35 {
            *rng.pick(&back[..backs])
        } else {
            *rng.pick(options)
        };
        used.push(edge(at, next));
        seen[next] = true;
        path.push(next);
    }
    path
}

/// A path made for difficulty `load`: among many walks, one of those within `LOAD_BAND` of it (the
/// closest when none is). Its two ends are different dots, so a stroke's start is one of them,
/// and it leaves `room` dots of the grid off it (for the red dots).
fn make_path(
    rng: &mut Rng,
    pts: &[Pt],
    nbrs: &[Vec<usize>],
    cap: usize,
    load: f64,
    revisit: bool,
    room: usize,
) -> Vec<usize> {
    let low = 2.max(cap.min((load * 0.6) as usize + 1));
    let high = low.max(cap.min((load * 1.6) as usize + 2));
    let mut near: Vec<Vec<usize>> = vec![];
    let mut best: Option<(f64, Vec<usize>)> = None;
    for _ in 0..WALKS {
        let length = rng.between(low as i64, high as i64) as usize;
        let straight = *rng.pick(&STRAIGHT_ODDS);
        let path = walk(rng, pts, nbrs, length, revisit, straight);
        if path.len() != length
            || path[0] == path[path.len() - 1]
            || distinct(&path) > pts.len() - room
        {
            continue;
        }
        let (lines, longer, loops) = load_parts(pts, &path);
        // crossings only add to the load: a path already too hard to be near, and no nearer than the best so
        // far, is left unmeasured (the same walks are kept as without this)
        let least = lines as f64 + 0.25 * longer as f64 + LOOP_LOAD * loops as f64 - load;
        if least > LOAD_BAND + 1e-9 && best.as_ref().is_some_and(|b| least - 1e-9 >= b.0) {
            continue;
        }
        let off = (exact_load(pts, &path, lines, longer, loops) - load).abs();
        if off <= LOAD_BAND {
            near.push(path.clone());
            if near.len() >= ENOUGH_NEAR {
                break;
            }
        }
        if best.as_ref().is_none_or(|b| off < b.0) {
            best = Some((off, path));
        }
    }
    if !near.is_empty() {
        return rng.pick(&near).clone();
    }
    if let Some((_, path)) = best {
        return path;
    }
    let first = rng.below(nbrs.len());
    vec![first, nbrs[first][0]]
}

/// Path `index`'s twists: none, or one or two of the pool (one board turn at most).
fn roll_twists(s: &Settings, rng: &mut Rng, index: usize) -> Vec<String> {
    if !s.twists_at(index) || rng.unit() * 100.0 >= f64::from(s.twist_odds) {
        return vec![];
    }
    let want = if s.twist_max >= 2 && rng.unit() * 100.0 < f64::from(s.twist_two) {
        2
    } else {
        1
    };
    let mut left = s.twist_pool();
    let mut out: Vec<String> = vec![];
    while out.len() < want && !left.is_empty() {
        let twist = left.remove(rng.below(left.len()));
        if ROTATIONS.contains(&twist) && out.iter().any(|t| ROTATIONS.contains(&t.as_str())) {
            continue;
        }
        out.push(twist.into());
    }
    out
}

/// How a board turns for a path: degrees and whether it is mirrored.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Turn {
    pub deg: i64,
    pub mirror: bool,
}

fn spin(name: &str, quarter: i64, sign: i64) -> Turn {
    match name {
        "quarter" => Turn {
            deg: sign * quarter,
            mirror: false,
        },
        "half" => Turn {
            deg: 180,
            mirror: false,
        },
        _ => Turn {
            deg: 0,
            mirror: true,
        },
    }
}

/// A path as La Promo's content keeps it: its grid, its dots in order, the red dots, how the board
/// turns, its twists and the times (ms) the screen and the rules go by.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Round {
    pub kind: String,
    pub path: Vec<usize>,
    pub hazards: Vec<usize>,
    pub turn: Option<Turn>,
    pub twists: Vec<String>,
    pub back: bool,
    pub ink: bool,
    pub gap_ms: i64,
    pub preview_ms: i64,
    pub show_ms: i64,
    pub limit_ms: i64,
}

/// Round `index` of the run; `variant` 1, 2…: the path served there after a miss, made for the
/// same difficulty.
fn make_round(s: &Settings, seed: u64, index: usize, variant: usize, grid: &Grid) -> Round {
    let mut rng = Rng::new(
        seed.wrapping_mul(977)
            .wrapping_add(index as u64 * 131 + 7 + variant as u64 * 7919),
    );
    let kind = s.grid_at(index).to_string();
    let (pts, nbrs, quarter) = (&grid.0, &grid.1, grid.2);
    let room = if s.hazards > 0 { s.hazards + 1 } else { 0 };
    let path = make_path(
        &mut rng,
        pts,
        nbrs,
        max_dots(&kind),
        s.load_at(index),
        s.revisit,
        room,
    );
    let on: HashSet<usize> = path.iter().copied().collect();
    let mut free: Vec<usize> = (0..pts.len()).filter(|i| !on.contains(i)).collect();
    if s.coal_near {
        // where a slip off the path lands
        let near: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&i| nbrs[i].iter().any(|j| on.contains(j)))
            .collect();
        if near.len() > s.hazards {
            free = near;
        }
    }
    rng.shuffle(&mut free);
    let take = s.hazards.min(free.len().saturating_sub(1));
    let mut hazards: Vec<usize> = free[..take].to_vec();
    hazards.sort();
    let twists = roll_twists(s, &mut rng, index);
    let rotation = twists.iter().find(|t| ROTATIONS.contains(&t.as_str()));
    let turn = if let Some(rotation) = rotation {
        let sign = if rotation == "quarter" {
            *rng.pick(&[1, -1])
        } else {
            1
        };
        Some(spin(rotation, quarter, sign))
    } else if s.turn != "none" {
        let name = if s.turn == "mix" {
            *rng.pick(&ROTATIONS)
        } else {
            s.turn.as_str()
        };
        let sign = if name == "quarter" && s.turn == "mix" {
            *rng.pick(&[1, -1])
        } else {
            1
        };
        Some(spin(name, quarter, sign))
    } else {
        None
    };
    let lines = straight_lines(pts, &path);
    let loops = path.len() - distinct(&path);
    Round {
        kind,
        hazards,
        turn,
        back: twists.iter().any(|t| t == "back"),
        ink: twists.iter().any(|t| t == "ink"),
        gap_ms: if twists.is_empty() {
            GAP_MS
        } else {
            TWIST_GAP_MS
        },
        preview_ms: s.preview_ms(index, lines),
        show_ms: s.show_ms(index, lines, path.len() - 1),
        limit_ms: s.limit_ms(path.len(), loops),
        twists,
        path,
    }
}

/// The run's paths, the paths served after a miss in each place (one a life), and the rules a
/// stroke is judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub rounds: Vec<Round>,
    pub spares: Vec<Vec<Round>>,
    #[serde(default = "either")]
    pub direction: String,
    #[serde(default = "three")]
    pub lives: usize,
    #[serde(default = "yes")]
    pub coal_ends_run: bool,
}

fn either() -> String {
    "either".into()
}

fn three() -> usize {
    3
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The path on screen (the ones before it are traced).
    pub at: usize,
    /// The misses on this path's place so far.
    pub tries: usize,
    /// Lives lost.
    pub lost: usize,
    /// The clock when the path was served.
    pub since_ms: i64,
    /// The path on screen's wait is already off the clock (a move served it).
    pub waived: bool,
    /// Paths traced.
    pub traced: usize,
    pub finished: bool,
    /// Why the run ended: `hazard`, `start`, `wrong`, `lifted`, `extra` or `time`.
    pub why: Option<String>,
}

impl Puzzle {
    /// The path served at `index` after `tries` misses there (None: past the run).
    fn round(&self, index: usize, tries: usize) -> Option<&Round> {
        if index >= self.rounds.len() {
            return None;
        }
        if tries == 0 {
            return Some(&self.rounds[index]);
        }
        self.spares.get(index).and_then(|here| here.get(tries - 1))
    }

    /// A path as the player sees it: the path it shows, its dots, its twists and its times.
    fn served(&self, index: usize, tries: usize) -> Value {
        match self.round(index, tries) {
            None => Value::Null,
            Some(r) => {
                let mut v = json!(r);
                v["index"] = json!(index);
                v["try"] = json!(tries);
                v
            }
        }
    }
}

/// A path's time off the clock before its stroke: its twist's warning and the board turning.
fn wait_ms(r: &Round) -> i64 {
    r.gap_ms - GAP_MS + if r.turn.is_some() { TURN_MS } else { 0 }
}

/// How a stroke ends: `done` (every line of the path drawn once, from an end allowed, in any order:
/// a loop may be gone round either way), `hazard`, `start` (off the ends allowed), `wrong` (along
/// no line left), `lifted` (lines left) or `extra` (dots after the last line).
pub fn judge(direction: &str, r: &Round, trail: &[usize]) -> &'static str {
    let path = &r.path;
    let direction = if r.back { "reverse" } else { direction };
    let starts: Vec<usize> = match direction {
        "order" => vec![path[0]],
        "reverse" => vec![path[path.len() - 1]],
        _ => vec![path[0], path[path.len() - 1]],
    };
    let mut left = path_lines(path);
    for (k, &dot) in trail.iter().enumerate() {
        if r.hazards.contains(&dot) {
            return "hazard";
        }
        if k == 0 {
            if !starts.contains(&dot) {
                return "start";
            }
            continue;
        }
        if !left.remove(&edge(trail[k - 1], dot)) {
            return "wrong";
        }
        if left.is_empty() {
            return if k == trail.len() - 1 {
                "done"
            } else {
                "extra"
            };
        }
    }
    "lifted"
}

/// Whether a round is a path of its grid: a known grid, two dots at least, every dot (and coal) on it.
pub fn round_fits(r: &Round) -> bool {
    ["3", "4", "5", "hex"].contains(&r.kind.as_str()) && {
        let dots = dot_count(&r.kind);
        r.path.len() >= 2 && r.path.iter().chain(&r.hazards).all(|&d| d < dots)
    }
}

pub struct Trace;

impl Game for Trace {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !s.valid() {
            return Err("a setting is out of its range (see La Promo's Trace settings)".into());
        }
        // the grids the run uses, built once
        let grids: Vec<(&str, Grid)> = ["3", "4", "5", "hex"]
            .into_iter()
            .filter(|k| (0..s.target).any(|i| s.grid_at(i) == *k))
            .map(|k| (k, make_grid(k)))
            .collect();
        let grid_at = |i: usize| &grids.iter().find(|g| g.0 == s.grid_at(i)).unwrap().1;
        Ok(Puzzle {
            rounds: (0..s.target)
                .map(|i| make_round(s, seed, i, 0, grid_at(i)))
                .collect(),
            spares: (0..s.target)
                .map(|i| {
                    (1..s.lives)
                        .map(|v| make_round(s, seed, i, v, grid_at(i)))
                        .collect()
                })
                .collect(),
            direction: s.direction.clone(),
            lives: s.lives,
            coal_ends_run: s.coal_ends_run,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.rounds.is_empty()
            && ["either", "order", "reverse"].contains(&p.direction.as_str())
            && p.rounds
                .iter()
                .chain(p.spares.iter().flatten())
                .all(round_fits)
            && state.is_none_or(|s| s.at < p.rounds.len() || s.finished)
    }

    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            tries: 0,
            lost: 0,
            since_ms: 0,
            waived: false,
            traced: 0,
            finished: false,
            why: None,
        }
    }

    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"target": p.rounds.len(), "traced": s.traced, "lives": p.lives, "lost": s.lost,
               "round": if s.finished { Value::Null } else { p.served(s.at, s.tries) },
               "finished": s.finished})
    }

    /// `{round: i, try: t, trail: [dot, …]}`: the stroke of the path on screen (the dots it passed,
    /// in order, ended by its last dot, a wrong one, a lifted finger or the time). Refused when it
    /// comes before the path has shown (`too_early`) or isn't the path on screen (`not_current`).
    /// The next path's wait (and a miss's reveal) comes off the clock (`pause_ms`). The answer is
    /// `{result: "ok", traced, next}` or `{result: "fail", why, path, lives_left, next}`.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(stroke(p, s, mv, elapsed_ms))
    }

    /// The `rounds` (the run's target), the paths `traced`, the lives `lost` and why the run `why`
    /// ended.
    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"rounds": p.rounds.len(), "traced": s.traced, "lost": s.lost, "why": s.why,
               "lives": p.lives})
    }

    fn reveal(_p: &Puzzle, s: &State) -> Value {
        json!({"why": s.why, "lost": s.lost})
    }
}

/// The pause, preview, and (unless already off the clock) the warning and turn.
fn before_ms(r: &Round, waived: bool) -> i64 {
    GAP_MS + r.show_ms + if waived { 0 } else { wait_ms(r) }
}

fn stroke(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let asked = whole(mv.get("round"), 0, p.rounds.len() as i64 - 1)
        .ok_or_else(|| refuse("invalid_move", "Send the round and its dots."))?;
    let asked_try = mv.get("try").map_or(Some(s.tries as i64), Value::as_i64);
    let round = p.round(s.at, s.tries);
    let Some(round) = round.filter(|_| asked == s.at as i64 && asked_try == Some(s.tries as i64))
    else {
        return Err(refuse("not_current", "That isn't the path on screen."));
    };
    let dots = dot_count(&round.kind) as i64;
    let trail: Vec<usize> = int_list(
        mv.get("trail").unwrap_or(&Value::Null),
        0,
        dots - 1,
        MAX_TRAIL,
    )
    .ok_or_else(|| refuse("invalid_move", "Send the dots of the stroke."))?
    .iter()
    .map(|&d| d as usize)
    .collect();
    let taken = elapsed_ms - s.since_ms;
    let before = before_ms(round, s.waived);
    if taken < before - EARLY_SLACK_MS {
        return Err(refuse("too_early", "The path is still showing."));
    }
    let mut verdict = judge(&p.direction, round, &trail);
    if taken > before + round.limit_ms + LATE_SLACK_MS {
        verdict = "time";
    }
    if verdict != "done" {
        return Ok(missed(p, s, round, verdict, elapsed_ms));
    }
    let traced = s.traced + 1;
    let over = s.at + 1 >= p.rounds.len();
    let next = p.round(s.at + 1, 0);
    let new = State {
        at: s.at + 1,
        tries: 0,
        since_ms: elapsed_ms,
        waived: next.is_some(),
        traced,
        finished: over,
        ..s.clone()
    };
    Ok(Step {
        answer: json!({"result": "ok", "traced": traced, "next": p.served(s.at + 1, 0)}),
        state: new,
        finished: over,
        pause_ms: next.map_or(0, wait_ms),
    })
}

/// A miss: a life lost and another path for the same place, or the end of the run (coal, the last
/// life).
fn missed(p: &Puzzle, s: &State, round: &Round, why: &str, elapsed_ms: i64) -> Step<State> {
    let coal = why == "hazard" && p.coal_ends_run;
    let lost = s.lost + usize::from(!coal);
    let tries = s.tries + 1;
    let next = if coal || lost >= p.lives {
        None
    } else {
        p.round(s.at, tries)
    };
    let answer = json!({"result": "fail", "why": why, "traced": s.traced, "path": round.path,
                        "lives_left": p.lives.saturating_sub(lost),
                        "next": if next.is_some() { p.served(s.at, tries) } else { Value::Null }});
    match next {
        None => Step {
            state: State {
                lost,
                finished: true,
                why: Some(why.into()),
                ..s.clone()
            },
            answer,
            finished: true,
            pause_ms: 0,
        },
        Some(next) => Step {
            state: State {
                tries,
                lost,
                since_ms: elapsed_ms,
                waived: true,
                ..s.clone()
            },
            answer,
            finished: false,
            pause_ms: FAIL_MS + wait_ms(next),
        },
    }
}

// ---------------------------------------------------------------- Mossgrid's levels

/// La Promo's clock for a run, in seconds (the caller's: the rules hold no clock).
const TIME_LIMIT_S: i64 = 127;

/// A level's run, from 1: 5 paths on the 3 × 3 grid, as gentle as La Promo's easy (loads from 2.5 to 3), up to
/// 12 paths (La Promo's default is 20: every path is made with two spares, so more cost more to make on a phone) on La Promo's hard (loads from 3.5 to 6.5 with a final stretch of 8, the
/// bigger grids early, loops, coal, twists and the hexagon). Every number is between La Promo's easy and
/// hard, on its own steps (loads and stretch by 0.5, previews by 50 and 10 ms, odds by 5), and a run fits the
/// clock at a good pace (`tests/mossgrid_levels.rs`).
pub fn level_settings(level: u32) -> Settings {
    let t = crate::climb(level);
    let at = |lo: f64, hi: f64| lo + (hi - lo) * t;
    let stepped = |x: f64, step: f64| (x / step).round() * step;
    // from `from` on the share of the way between `from` and 1
    let late = |from: f64| ((t - from) / (1.0 - from)).max(0.0);
    let target = at(5.0, 12.0).round() as usize;
    Settings {
        target,
        grid_4_from: at(6.0, 1.0).round() as usize,
        grid_5_from: at(10.0, 3.0).round() as usize,
        hex_from: if t >= 0.6 {
            (9.0 - 2.0 * late(0.6)).round() as usize
        } else {
            0
        },
        revisit: t >= 0.6,
        hazards: if t < 0.4 {
            0
        } else if t < 0.8 {
            1
        } else {
            2
        },
        load_start: stepped(at(2.5, 3.5), 0.5),
        load_end: stepped(at(3.0, 6.5), 0.5),
        stretch_paths: (at(2.0, 8.0).round() as usize).min(target / 2),
        stretch_step: stepped(at(1.0, 2.5), 0.5),
        preview_base_ms: stepped(at(500.0, 250.0), 50.0) as u32 as i64,
        preview_per_line_ms: stepped(at(500.0, 320.0), 10.0) as u32 as i64,
        preview_per_line_end_ms: stepped(at(450.0, 270.0), 10.0) as u32 as i64,
        twist_from: if t < 0.5 {
            0
        } else {
            (15.0 - 12.0 * late(0.5)).round() as usize
        },
        twist_odds: stepped(at(50.0, 60.0), 5.0) as u32,
        twist_max: if t < 0.8 { 1 } else { 2 },
        twist_two: if t < 0.8 {
            0
        } else {
            stepped(35.0 * late(0.8), 5.0) as u32
        },
        twist_mirror: t >= 0.7,
        twist_back: t >= 0.8,
        twist_ink: t >= 0.9,
        ..Settings::default()
    }
}

/// Stars for a run cleared with `lost` lives lost (`result.lost`): 3 for none, a star off for each, one at
/// the least (La Promo gives three lives, so a third lost ends the run).
pub fn stars(lost: usize) -> u8 {
    crate::arrow_escape::stars(lost)
}

/// Every `trace.*` call: Mossgrid's `level`, `daily` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    if let Some(made) = crate::game::levelled::<Trace>(
        "trace",
        name,
        args,
        |level| (level_settings(level), Value::Null),
        |_, _| json!({"time_limit_s": TIME_LIMIT_S}),
    ) {
        return Some(made);
    }
    match name {
        "stars" => Some(crate::game::arg(args, "lost").map(|l| json!(stars(l)))),
        _ => crate::game::serve::<Trace>(name, args),
    }
}
