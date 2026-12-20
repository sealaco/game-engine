//! Tilt Lab: a wooden labyrinth seen from above. The phone's tilt pushes the ball, the board's friction
//! slows it, and the walls (the frame's and the maze's) bounce it back at half its speed. Holes sit
//! about the board: one the ball's middle comes within `HOLE_R` of sends it back to the start. The goal
//! scores and brings a new board with more holes and more walls; gems lying about the board score a
//! bonus when the ball rolls over them.
//! A board is five cells across and seven down. A maze of walls on the cells' edges (a depth first
//! search from the seed, then some walls knocked through, fewer on each board) joins the start (the
//! ball's, in the bottom row) and the goal (in the top row) by a way of cells. Holes lie in the way's
//! turns (the corner the ball overshoots into), at the side of its straights, or in cells off it; the
//! middle of a way's cell is never in one, so the computer's line along the middles is a safe path.
//! The board is 1,000 × 1,400 units; the ball's place is in thousandths of a unit and its way in
//! thousandths a tick. The input is the tilt, `(tx + 100) + (ty + 100) * 1_000`, `tx` and `ty` each -100
//! to 100 (100,100 is level): the ball is pushed toward +x (right) and +y (down).

use crate::arcade::{Arcade, TICK_MS, aim, held, isqrt, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A cell of the board (units), the cells across and down, and the board's size.
pub const CELL: i64 = 200;
pub const COLS: i64 = 5;
pub const ROWS: i64 = 7;
pub const W: i64 = COLS * CELL;
pub const H: i64 = ROWS * CELL;
/// The ball's radius, a hole's, the goal's and a gem's (units): the ball falls, scores or takes the gem
/// when its middle is that near.
pub const BALL_R: i64 = 30;
pub const HOLE_R: i64 = 44;
pub const GOAL_R: i64 = 56;
pub const GEM_R: i64 = 40;
/// A wall's thickness (units); the frame is as thick, half of it in the board.
pub const WALL: i64 = 14;
/// The input's number: `(tx + 100) + (ty + 100) * TILT`.
pub const TILT: i64 = 1_000;
/// A hole in a turn or at a side lies this far off its cell's middle (units); a hole in a cell off the
/// way, at most this far off it in each direction.
const POCKET: i64 = 52;
const JITTER: i64 = 30;
/// Gems lie this far off their cell's middle at most.
const GEM_JITTER: i64 = 25;
/// Each tick the ball keeps this share of its speed.
const KEEPS: (i64, i64) = (24, 25);
/// A hit this fast (thousandths of a unit a tick) counts as a bump.
const BUMP: i64 = 700;
/// The directions: up, right, down, left, as a cell step.
const DIRS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const CELLS: usize = (COLS * ROWS) as usize;

/// The computer sets the tilt this often (ticks); its cruising speed (thousandths of a unit a tick), the
/// least it slows to for a turn, how quickly it slows (a speed for each unit short of the turn), how hard
/// it steers back to its line (a speed for each unit off it) and the most of that.
const DECIDE: i64 = 10;
const CRUISE: i64 = 2_800;
const SLOWEST: i64 = 600;
const BRAKE: i64 = 40;
const STEER: i64 = 18;
const SIDEWAYS: i64 = 1_500;
/// The push of the tilt over its feedback: the tilt that holds a speed, and a tenth of what the speed
/// is short by over a tenth of what a full tilt gives.
const FEEDBACK: i64 = 10;
/// The computer keeps out of a cell with a hole this near its middle, and keeps this far (at most
/// `MOST_PUSH` off its line) from a hole near the line.
const BLOCK: i64 = 48;
const CLEAR: i64 = 85;
const MOST_PUSH: i64 = 40;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// What a full tilt pushes the ball by (thousandths of a unit a tick squared).
    pub accel: i64,
    /// The holes on the first board, and how many more each board has.
    pub holes: i64,
    pub more: i64,
    /// The walls knocked through on the first board (the maze's openings: the fewer, the more walls),
    /// and how many fewer each board after has.
    pub open: i64,
    pub tighten: i64,
    /// The gems on each board.
    pub gems: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            accel: 150,
            holes: 2,
            more: 1,
            open: 10,
            tighten: 2,
            gems: 3,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The board's size, in units.
    pub w: i64,
    pub h: i64,
    pub accel: i64,
    pub holes: i64,
    pub more: i64,
    pub open: i64,
    pub tighten: i64,
    pub gems: i64,
}

/// A board: the middle of each cell of the way from the start (the ball's, the first) to the goal (the
/// last), the holes' middles, the walls as boxes `[x0, y0, x1, y1]` (units) and the gems still to take
/// (units).
#[derive(Serialize, Deserialize, Clone)]
pub struct Board {
    pub path: Vec<[i64; 2]>,
    pub holes: Vec<[i64; 2]>,
    pub walls: Vec<[i64; 4]>,
    pub gems: Vec<[i64; 2]>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The ball's place and its way (thousandths of a unit, and a tick's).
    pub x: i64,
    pub y: i64,
    pub vx: i64,
    pub vy: i64,
    /// The tilt now (-100 to 100 each).
    pub tx: i64,
    pub ty: i64,
    pub board: Board,
    pub goals: i64,
    pub falls: i64,
    /// Gems taken, over all the boards.
    pub gems: i64,
    /// Hard hits on a wall, over all the boards (a bump).
    pub bumps: i64,
}

pub struct TiltLab;

/// Whether the ball at (`x`, `y`) (thousandths of a unit) is within `r` units of the middle `c`.
fn near(x: i64, y: i64, c: [i64; 2], r: i64) -> bool {
    (x - c[0] * 1_000).pow(2) + (y - c[1] * 1_000).pow(2) < (r * 1_000).pow(2)
}

/// A place and its speed held between `lo` and `hi`: the frame sends the ball back at half the speed.
/// Returns how fast it hit (0 if it didn't).
fn bounce(at: &mut i64, v: &mut i64, lo: i64, hi: i64) -> i64 {
    if *at < lo {
        let hit = (-*v).max(0);
        *at = 2 * lo - *at;
        *v = v.abs() / 2;
        hit
    } else if *at > hi {
        let hit = (*v).max(0);
        *at = 2 * hi - *at;
        *v = -(v.abs() / 2);
        hit
    } else {
        0
    }
}

/// The ball (its place and way, thousandths) against a wall box `[x0, y0, x1, y1]` (units): where it
/// is within `BALL_R` of the box, it is put back out along the line from the box's nearest point, and
/// the speed it had into the wall comes back at half. A corner of the box turns the ball as a round
/// post would. Returns how fast it hit (0 if it didn't).
fn off_wall(x: &mut i64, y: &mut i64, vx: &mut i64, vy: &mut i64, wall: &[i64; 4]) -> i64 {
    let r = BALL_R * 1_000;
    let [x0, y0, x1, y1] = wall.map(|n| n * 1_000);
    let (cx, cy) = ((*x).clamp(x0, x1), (*y).clamp(y0, y1));
    let (dx, dy) = (*x - cx, *y - cy);
    if dx * dx + dy * dy >= r * r {
        return 0;
    }
    if dx == 0 && dy == 0 {
        // the ball's middle is inside the box (a very quick ball): out by its nearest side
        let sides = [
            (*x - x0, -1, 0),
            (x1 - *x, 1, 0),
            (*y - y0, 0, -1),
            (y1 - *y, 0, 1),
        ];
        let (depth, nx, ny) = sides
            .into_iter()
            .min_by_key(|side| side.0)
            .expect("four sides");
        *x += nx * (depth + r);
        *y += ny * (depth + r);
        let into = *vx * nx + *vy * ny;
        if into < 0 {
            *vx -= 3 * into * nx / 2;
            *vy -= 3 * into * ny / 2;
            return -into;
        }
        return 0;
    }
    let dist = isqrt(dx * dx + dy * dy);
    *x = cx + dx * r / dist;
    *y = cy + dy * r / dist;
    // the speed along the way out, times `dist`: negative while the ball goes into the wall
    let along = *vx * dx + *vy * dy;
    if along >= 0 {
        return 0;
    }
    *vx -= 3 * along * dx / (2 * dist * dist);
    *vy -= 3 * along * dy / (2 * dist * dist);
    -along / dist
}

/// The ball back on its board's start, at rest.
fn at_start(s: &mut State) {
    let [x, y] = s.board.path[0];
    (s.x, s.y, s.vx, s.vy) = (x * 1_000, y * 1_000, 0, 0);
}

/// The middle of the cell column or row `n` (units).
fn middle(n: i64) -> i64 {
    n * CELL + CELL / 2
}

fn inside(c: i64, r: i64) -> bool {
    (0..COLS).contains(&c) && (0..ROWS).contains(&r)
}

fn at(c: i64, r: i64) -> usize {
    (c * ROWS + r) as usize
}

/// Which edges between cells are open: `east[at(c, r)]` joins (c, r) to (c + 1, r), `south[at(c, r)]`
/// joins (c, r) to (c, r + 1).
struct Maze {
    east: Vec<bool>,
    south: Vec<bool>,
}

impl Maze {
    /// Whether one can go from (c, r) in direction `d` (0 up, 1 right, 2 down, 3 left).
    fn open(&self, c: i64, r: i64, d: usize) -> bool {
        let (dc, dr) = DIRS[d];
        if !inside(c, r) || !inside(c + dc, r + dr) {
            return false;
        }
        match d {
            1 => self.east[at(c, r)],
            3 => self.east[at(c - 1, r)],
            2 => self.south[at(c, r)],
            _ => self.south[at(c, r - 1)],
        }
    }

    fn knock(&mut self, c: i64, r: i64, d: usize) {
        match d {
            1 => self.east[at(c, r)] = true,
            3 => self.east[at(c - 1, r)] = true,
            2 => self.south[at(c, r)] = true,
            _ => self.south[at(c, r - 1)] = true,
        }
    }
}

/// Whether a wall of `board` stands across the edge from (c, r) in direction `d` (or the frame does).
fn walled(board: &Board, c: i64, r: i64, d: usize) -> bool {
    let (dc, dr) = DIRS[d];
    if !inside(c, r) || !inside(c + dc, r + dr) {
        return true;
    }
    // the middle of the edge: in the box of the wall that closes it
    let (px, py) = (middle(c) + dc * CELL / 2, middle(r) + dr * CELL / 2);
    board
        .walls
        .iter()
        .any(|w| w[0] <= px && px <= w[2] && w[1] <= py && py <= w[3])
}

impl TiltLab {
    /// Board `k`: a maze, the way through it and the holes and gems about it.
    fn lay(p: &Puzzle, k: i64) -> Board {
        let mut rng = Rng::new(part_seed(p.seed, "tilt_lab.board", k as u64));
        let mut maze = Maze {
            east: vec![false; CELLS],
            south: vec![false; CELLS],
        };
        // a maze with one way between any two cells: a depth first search over the cells
        let first = (rng.between(0, COLS - 1), rng.between(0, ROWS - 1));
        let mut seen = vec![false; CELLS];
        seen[at(first.0, first.1)] = true;
        let mut stack = vec![first];
        while let Some(&(c, r)) = stack.last() {
            let ways: Vec<usize> = (0..4)
                .filter(|&d| {
                    let (n_c, n_r) = (c + DIRS[d].0, r + DIRS[d].1);
                    inside(n_c, n_r) && !seen[at(n_c, n_r)]
                })
                .collect();
            if ways.is_empty() {
                stack.pop();
                continue;
            }
            let d = ways[rng.below(ways.len())];
            maze.knock(c, r, d);
            let next = (c + DIRS[d].0, r + DIRS[d].1);
            seen[at(next.0, next.1)] = true;
            stack.push(next);
        }
        // fewer walls on the first boards: some of the rest knocked through
        let mut closed = Vec::new();
        for c in 0..COLS {
            for r in 0..ROWS {
                if c + 1 < COLS && !maze.east[at(c, r)] {
                    closed.push((c, r, 1));
                }
                if r + 1 < ROWS && !maze.south[at(c, r)] {
                    closed.push((c, r, 2));
                }
            }
        }
        rng.shuffle(&mut closed);
        let knocked = (p.open - p.tighten * k).max(0) as usize;
        for &(c, r, d) in closed.iter().take(knocked) {
            maze.knock(c, r, d);
        }
        let start = (rng.between(0, COLS - 1), ROWS - 1);
        let goal = (rng.between(0, COLS - 1), 0);

        // the shortest way from the start to the goal (a breadth first search)
        let mut from: Vec<Option<(i64, i64)>> = vec![None; CELLS];
        from[at(start.0, start.1)] = Some(start);
        let mut queue = vec![start];
        let mut head = 0;
        while head < queue.len() && from[at(goal.0, goal.1)].is_none() {
            let (c, r) = queue[head];
            head += 1;
            for d in 0..4 {
                let next = (c + DIRS[d].0, r + DIRS[d].1);
                if maze.open(c, r, d) && from[at(next.0, next.1)].is_none() {
                    from[at(next.0, next.1)] = Some((c, r));
                    queue.push(next);
                }
            }
        }
        let mut cells = vec![goal];
        while *cells.last().expect("a cell") != start {
            let last = *cells.last().expect("a cell");
            cells.push(from[at(last.0, last.1)].expect("a maze joins every cell"));
        }
        cells.reverse();

        // the walls: each run of closed edges along a line is one box, sticking out half a wall's
        // thickness at each end so that the lines meet
        let half = WALL / 2;
        let mut walls = Vec::new();
        for r in 1..ROWS {
            let mut c = 0;
            while c < COLS {
                if maze.south[at(c, r - 1)] {
                    c += 1;
                    continue;
                }
                let begin = c;
                while c < COLS && !maze.south[at(c, r - 1)] {
                    c += 1;
                }
                walls.push([
                    begin * CELL - half,
                    r * CELL - half,
                    c * CELL + half,
                    r * CELL + half,
                ]);
            }
        }
        for c in 1..COLS {
            let mut r = 0;
            while r < ROWS {
                if maze.east[at(c - 1, r)] {
                    r += 1;
                    continue;
                }
                let begin = r;
                while r < ROWS && !maze.east[at(c - 1, r)] {
                    r += 1;
                }
                walls.push([
                    c * CELL - half,
                    begin * CELL - half,
                    c * CELL + half,
                    r * CELL + half,
                ]);
            }
        }

        // the places for holes: the corner of each turn of the way that the ball overshoots into, the
        // side of each straight (the side with a wall if there is one), and the cells off the way
        let mut turns = Vec::new();
        let mut sides = Vec::new();
        for i in 1..cells.len() - 1 {
            let (c, r) = cells[i];
            let back = (cells[i - 1].0 - c, cells[i - 1].1 - r);
            let on = (cells[i + 1].0 - c, cells[i + 1].1 - r);
            let (cx, cy) = (middle(c), middle(r));
            if back.0 + on.0 != 0 || back.1 + on.1 != 0 {
                turns.push([cx - (back.0 + on.0) * POCKET, cy - (back.1 + on.1) * POCKET]);
            } else {
                let across: [usize; 2] = if back.0 == 0 { [1, 3] } else { [2, 0] };
                let walled_sides: Vec<usize> = across
                    .iter()
                    .copied()
                    .filter(|&d| !maze.open(c, r, d))
                    .collect();
                let pool = if walled_sides.is_empty() {
                    &across[..]
                } else {
                    &walled_sides[..]
                };
                let d = pool[rng.below(pool.len())];
                sides.push([cx + DIRS[d].0 * POCKET, cy + DIRS[d].1 * POCKET]);
            }
        }
        let mut offs = Vec::new();
        for c in 0..COLS {
            for r in 0..ROWS {
                if !cells.contains(&(c, r)) {
                    offs.push([
                        middle(c) + rng.between(-JITTER, JITTER),
                        middle(r) + rng.between(-JITTER, JITTER),
                    ]);
                }
            }
        }
        rng.shuffle(&mut turns);
        rng.shuffle(&mut sides);
        rng.shuffle(&mut offs);
        // holes: a turn, a side, a turn, an off one, over again; what is left of one kind goes to the rest
        let wanted = (p.holes + p.more * k).max(0) as usize;
        let mut pools = [turns, sides, offs];
        let mut holes = Vec::new();
        for kind in [0usize, 1, 0, 2].into_iter().cycle() {
            if holes.len() >= wanted || pools.iter().all(|pool| pool.is_empty()) {
                break;
            }
            if let Some(hole) = pools[kind].pop() {
                holes.push(hole);
            }
        }

        // gems in cells with no hole, and not the start's or the goal's
        let mut free: Vec<(i64, i64)> = (0..COLS)
            .flat_map(|c| (0..ROWS).map(move |r| (c, r)))
            .filter(|&cell| {
                cell != start
                    && cell != goal
                    && !holes.iter().any(|h| (h[0] / CELL, h[1] / CELL) == cell)
            })
            .collect();
        rng.shuffle(&mut free);
        let gems = free
            .iter()
            .take(p.gems as usize)
            .map(|&(c, r)| {
                [
                    middle(c) + rng.between(-GEM_JITTER, GEM_JITTER),
                    middle(r) + rng.between(-GEM_JITTER, GEM_JITTER),
                ]
            })
            .collect();
        Board {
            path: cells.iter().map(|&(c, r)| [middle(c), middle(r)]).collect(),
            holes,
            walls,
            gems,
        }
    }
}

/// The input that sets the tilt to bring the ball's way (thousandths a tick) to (`wx`, `wy`): the tilt
/// that holds that speed, and a push toward it from the speed it has. None if the tilt is already that.
fn tilted(p: &Puzzle, s: &State, wx: i64, wy: i64) -> Option<i64> {
    let tilt = |want: i64, v: i64| {
        ((want * 1_000 / (24 * p.accel) + (want - v) * 1_000 / (p.accel * FEEDBACK)) / 10)
            .clamp(-100, 100)
    };
    let (tx, ty) = (tilt(wx, s.vx), tilt(wy, s.vy));
    ((tx, ty) != (s.tx, s.ty)).then_some((tx + 100) + (ty + 100) * TILT)
}

impl Arcade for TiltLab {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 300),
            w: W,
            h: H,
            accel: held(s.accel, 40, 400),
            holes: held(s.holes, 0, 20),
            more: held(s.more, 0, 10),
            open: held(s.open, 0, 30),
            tighten: held(s.tighten, 0, 10),
            gems: held(s.gems, 0, 10),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let board = Self::lay(p, 0);
        let [x, y] = board.path[0];
        State {
            x: x * 1_000,
            y: y * 1_000,
            vx: 0,
            vy: 0,
            tx: 0,
            ty: 0,
            board,
            goals: 0,
            falls: 0,
            gems: 0,
            bumps: 0,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        // the tilt pushes the ball, the board's friction slows it
        s.vx = (s.vx + s.tx * p.accel / 100) * KEEPS.0 / KEEPS.1;
        s.vy = (s.vy + s.ty * p.accel / 100) * KEEPS.0 / KEEPS.1;
        s.x += s.vx;
        s.y += s.vy;
        // the frame and the maze's walls bounce it (the walls twice over: a corner can ask for two)
        let margin = (WALL / 2 + BALL_R) * 1_000;
        let mut hit = bounce(&mut s.x, &mut s.vx, margin, p.w * 1_000 - margin);
        hit = hit.max(bounce(&mut s.y, &mut s.vy, margin, p.h * 1_000 - margin));
        for _ in 0..2 {
            for wall in &s.board.walls {
                hit = hit.max(off_wall(&mut s.x, &mut s.y, &mut s.vx, &mut s.vy, wall));
            }
        }
        if hit >= BUMP {
            s.bumps += 1;
        }
        let (x, y) = (s.x, s.y);
        let before = s.board.gems.len();
        s.board.gems.retain(|&gem| !near(x, y, gem, GEM_R));
        s.gems += (before - s.board.gems.len()) as i64;
        let goal = s.board.path[s.board.path.len() - 1];
        if near(s.x, s.y, goal, GOAL_R) {
            s.goals += 1;
            s.board = Self::lay(p, s.goals);
            at_start(s);
        } else if s.board.holes.iter().any(|&h| near(s.x, s.y, h, HOLE_R)) {
            s.falls += 1;
            at_start(s);
        }
        None
    }

    fn input(_p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value >= 0 {
            s.tx = (value % TILT - 100).clamp(-100, 100);
            s.ty = (value / TILT - 100).clamp(-100, 100);
        }
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // every so often: the shortest way from the cell the ball is in to the goal's (round the cells
        // with a hole in their middle), then the tilt that rolls it along the straight run of cells it
        // is on, along their middles (a little off a hole), slowing for the turn at the run's end
        if (ms / TICK_MS) % DECIDE != 0 {
            return None;
        }
        let board = &s.board;
        let goal = *board.path.last()?;
        let goal_cell = (goal[0] / CELL, goal[1] / CELL);
        let (x, y) = (s.x / 1_000, s.y / 1_000);
        let here = ((x / CELL).clamp(0, COLS - 1), (y / CELL).clamp(0, ROWS - 1));
        let blocked = |c: i64, r: i64| {
            board.holes.iter().any(|h| {
                (h[0] / CELL, h[1] / CELL) == (c, r)
                    && (h[0] - middle(c)).pow(2) + (h[1] - middle(r)).pow(2) < BLOCK * BLOCK
            })
        };
        let mut from: Vec<Option<(i64, i64)>> = vec![None; CELLS];
        from[at(here.0, here.1)] = Some(here);
        let mut queue = vec![here];
        let mut head = 0;
        while head < queue.len() && from[at(goal_cell.0, goal_cell.1)].is_none() {
            let (c, r) = queue[head];
            head += 1;
            for d in 0..4 {
                if walled(board, c, r, d) {
                    continue;
                }
                let next = (c + DIRS[d].0, r + DIRS[d].1);
                if from[at(next.0, next.1)].is_none()
                    && (next == goal_cell || !blocked(next.0, next.1))
                {
                    from[at(next.0, next.1)] = Some((c, r));
                    queue.push(next);
                }
            }
        }
        let mut route = vec![goal_cell];
        while *route.last()? != here {
            let last = *route.last()?;
            route.push(from[at(last.0, last.1)]?);
        }
        route.reverse();
        if route.len() < 2 {
            // in the goal's cell: straight at its middle
            let (wx, wy) = aim(goal[0] * 1_000 - s.x, goal[1] * 1_000 - s.y, CRUISE);
            return tilted(p, s, wx, wy);
        }
        let step = |a: (i64, i64), b: (i64, i64)| (b.0 - a.0, b.1 - a.1);
        let dir = step(route[0], route[1]);
        let mut end = 1;
        while end + 1 < route.len() && step(route[end], route[end + 1]) == dir {
            end += 1;
        }
        // a cell's mark: its middle, moved off the holes near it
        let mark = |cell: (i64, i64)| {
            let (cx, cy) = (middle(cell.0), middle(cell.1));
            let (mut mx, mut my) = (cx, cy);
            for h in &board.holes {
                let (dx, dy) = (cx - h[0], cy - h[1]);
                let d = isqrt(dx * dx + dy * dy);
                if d > 0 && d < CLEAR {
                    let push = (CLEAR - d).min(MOST_PUSH);
                    mx += dx * push / d;
                    my += dy * push / d;
                }
            }
            (mx, my)
        };
        let last = route[end];
        let target = if last == goal_cell {
            (goal[0], goal[1])
        } else {
            mark(last)
        };
        let along = (target.0 - x) * dir.0 + (target.1 - y) * dir.1;
        // across the run: toward this cell's mark, bending to the next cell's as the ball leaves it
        let (m0, m1) = (mark(route[0]), mark(route[1]));
        let past = ((x - middle(route[0].0)) * dir.0 + (y - middle(route[0].1)) * dir.1).max(0);
        let bend = (past * 2_000 / CELL).min(1_000);
        let line = (
            m0.0 + (m1.0 - m0.0) * bend / 1_000,
            m0.1 + (m1.1 - m0.1) * bend / 1_000,
        );
        let (fx, fy) = (line.0 - x, line.1 - y);
        let on = fx * dir.0 + fy * dir.1;
        let side = |off: i64| (off * STEER).clamp(-SIDEWAYS, SIDEWAYS);
        let speed = if last == goal_cell {
            CRUISE
        } else if along > 0 {
            CRUISE.min(SLOWEST + BRAKE * along)
        } else {
            BRAKE * along
        };
        tilted(
            p,
            s,
            dir.0 * speed + side(fx - on * dir.0),
            dir.1 * speed + side(fy - on * dir.1),
        )
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"goals": s.goals, "falls": s.falls, "gems": s.gems})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        let on_board = |pt: &[i64; 2]| (0..=p.w).contains(&pt[0]) && (0..=p.h).contains(&pt[1]);
        (2..=CELLS).contains(&s.board.path.len())
            && s.board.path.iter().all(on_board)
            && s.board.holes.len() <= 64
            && s.board.holes.iter().all(on_board)
            && s.board.walls.len() <= 80
            && s.board.walls.iter().all(|w| {
                w[0] <= w[2]
                    && w[1] <= w[3]
                    && (-WALL..=p.w + WALL).contains(&w[0])
                    && (-WALL..=p.w + WALL).contains(&w[2])
                    && (-WALL..=p.h + WALL).contains(&w[1])
                    && (-WALL..=p.h + WALL).contains(&w[3])
            })
            && s.board.gems.len() <= 16
            && s.board.gems.iter().all(on_board)
            && s.goals >= 0
            && s.falls >= 0
            && s.gems >= 0
            && s.bumps >= 0
            && s.tx.abs() <= 100
            && s.ty.abs() <= 100
            && (0..=p.w * 1_000).contains(&s.x)
            && (0..=p.h * 1_000).contains(&s.y)
            && s.vx.abs() <= 100_000
            && s.vy.abs() <= 100_000
    }
}
