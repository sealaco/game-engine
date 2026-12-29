//! Night Train: a train runs on a town's rails, `COLS` × `ROWS` junctions with a block of track between each two. A
//! swipe sets the way it takes at the next junction; with none it goes on, and where the rails end it turns by itself.
//! Passengers wait on the blocks, each in the colour of the station they want: running past picks one up, in a car of
//! their own behind the engine; at the station of that colour all of its passengers get off, and the more at once the
//! more points. A passenger left waiting too long, or the engine hitting its own cars (those from there on are lost),
//! costs a life. It goes faster, and more passengers and colours come, as they are brought home.
//! Places are in thousandths of a cell, a block `BLOCK` long.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const COLS: i64 = 4;
pub const ROWS: i64 = 5;
pub const BLOCK: i64 = 3_000;
/// From one car's middle to the next, and from the engine's to a car it has hit.
pub const CAR: i64 = 820;
const HIT: i64 = 430;
/// The most cars behind the engine, and the most passengers waiting.
const MOST_CARS: usize = 12;
const MOST_WAIT: usize = 6;
/// The stations open at first; the next open at so many brought home.
const OPEN: usize = 3;
const MORE: [i64; 2] = [10, 28];
/// After a crash the engine can't crash again for so long (ticks).
const SAFE: i64 = 200;
/// Up, right, down, left.
const WAYS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest a play lasts (s).
    pub play_s: i64,
    pub lives: i64,
    /// Its speed at first and at most (thousandths of a cell a second), and what each passenger brought home adds.
    pub speed: i64,
    pub faster: i64,
    pub max_speed: i64,
    /// How long a passenger waits at first and at least (ms), and how much less for each brought home.
    pub wait_ms: i64,
    pub sooner_ms: i64,
    pub min_wait_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { play_s: 3_600, lives: 3, speed: 3_400, faster: 35, max_speed: 6_400, wait_ms: 34_000, sooner_ms: 220, min_wait_ms: 17_000 }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub x: i64,
    pub y: i64,
    pub c: usize,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub lives: i64,
    pub speed: i64,
    pub faster: i64,
    pub max_speed: i64,
    pub wait_ms: i64,
    pub sooner_ms: i64,
    pub min_wait_ms: i64,
    /// The five stations, in the order they open.
    pub stations: Vec<Station>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Waiting {
    pub id: i64,
    pub x: i64,
    pub y: i64,
    pub c: usize,
    /// Ticks left, of how many.
    pub left: i64,
    pub of: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Car {
    pub id: i64,
    pub c: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The engine, the way it goes (`WAYS`) and the one it takes at the next junction.
    pub x: i64,
    pub y: i64,
    pub way: usize,
    pub turn: Option<usize>,
    /// The junctions it turned at, the last first.
    pub bends: Vec<[i64; 2]>,
    pub cars: Vec<Car>,
    pub waiting: Vec<Waiting>,
    /// Stations open.
    pub open: usize,
    pub lives: i64,
    pub points: i64,
    pub home: i64,
    /// The most brought home at once.
    pub best: i64,
    /// Ticks before the next passenger comes, and before it can crash again.
    pub next: i64,
    pub safe: i64,
    pub made: i64,
    /// What a last arrival brought: how many, where (the station), the play's ms.
    pub got: i64,
    pub got_at: usize,
    pub got_ms: i64,
    /// The last life lost: where, why (`late`, `crash`), the play's ms.
    pub lost: [i64; 2],
    pub lost_why: String,
    pub lost_ms: i64,
}

pub struct NightTrain;

const RIGHT: i64 = (COLS - 1) * BLOCK;
const BOTTOM: i64 = (ROWS - 1) * BLOCK;

/// The middle of every block of track; `edge`: those round the town only.
fn blocks(edge: bool) -> Vec<(i64, i64)> {
    let across = (0..ROWS).flat_map(|r| (0..COLS - 1).map(move |c| (c * BLOCK + BLOCK / 2, r * BLOCK)));
    let down = (0..ROWS - 1).flat_map(|r| (0..COLS).map(move |c| (c * BLOCK, r * BLOCK + BLOCK / 2)));
    across.chain(down).filter(|&(x, y)| !edge || x == 0 || y == 0 || x == RIGHT || y == BOTTOM).collect()
}

fn inside(x: i64, y: i64, way: usize) -> bool {
    let (dx, dy) = WAYS[way];
    (0..=RIGHT).contains(&(x + dx)) && (0..=BOTTOM).contains(&(y + dy))
}

/// The way taken at the junction (`x`, `y`): the one asked for, else straight on, else round toward the longer side.
fn choose(x: i64, y: i64, way: usize, turn: Option<usize>) -> usize {
    let can = |w: &usize| *w != (way + 2) % 4 && inside(x, y, *w);
    turn.filter(can).or(Some(way).filter(can)).unwrap_or_else(|| {
        let sides = [(way + 1) % 4, (way + 3) % 4];
        let room = |w: usize| match w {
            0 => y,
            1 => RIGHT - x,
            2 => BOTTOM - y,
            _ => x,
        };
        if room(sides[0]) >= room(sides[1]) { sides[0] } else { sides[1] }
    })
}

/// The place `far` behind the engine along its track.
fn behind(g: &State, far: i64) -> (i64, i64) {
    let (mut x, mut y, mut left) = (g.x, g.y, far);
    for &[bx, by] in &g.bends {
        let long = (bx - x).abs() + (by - y).abs();
        if long >= left {
            return (x + (bx - x).signum() * left, y + (by - y).signum() * left);
        }
        (x, y, left) = (bx, by, left - long);
    }
    (x, y)
}

fn pace(p: &Puzzle, g: &State) -> i64 {
    (p.speed + p.faster * g.home).min(p.max_speed) * TICK_MS / 1_000
}

/// Another passenger, on a block with nobody, no station, and the engine not about to run past.
fn come(p: &Puzzle, g: &mut State) {
    let mut rng = Rng::new(part_seed(p.seed, "night_train.passenger", g.made as u64));
    let free: Vec<(i64, i64)> = blocks(false)
        .into_iter()
        .filter(|&(x, y)| {
            !p.stations.iter().any(|s| (s.x, s.y) == (x, y))
                && !g.waiting.iter().any(|w| (w.x, w.y) == (x, y))
                && (x - g.x).abs() + (y - g.y).abs() > BLOCK
        })
        .collect();
    let &(x, y) = rng.pick(&free);
    let of = (p.wait_ms - p.sooner_ms * g.home).max(p.min_wait_ms) / TICK_MS;
    g.waiting.push(Waiting { id: g.made, x, y, c: rng.below(g.open), left: of, of });
    g.made += 1;
}

fn lose(g: &mut State, at: (i64, i64), why: &str, ms: i64) {
    g.lives -= 1;
    (g.lost, g.lost_why, g.lost_ms) = ([at.0, at.1], why.into(), ms);
}

impl Arcade for NightTrain {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let mut rng = Rng::new(part_seed(seed, "night_train.stations", 0));
        // round the edge, never on two blocks beside each other
        let stations = loop {
            let mut spots = blocks(true);
            rng.shuffle(&mut spots);
            let mut chosen: Vec<(i64, i64)> = vec![];
            for (x, y) in spots {
                if chosen.len() < OPEN + MORE.len() && chosen.iter().all(|&(a, b)| (a - x).abs() + (b - y).abs() > BLOCK) {
                    chosen.push((x, y));
                }
            }
            if chosen.len() == OPEN + MORE.len() {
                break chosen.into_iter().enumerate().map(|(c, (x, y))| Station { x, y, c }).collect();
            }
        };
        let speed = held(s.speed, 1_000, 12_000);
        let least = held(s.min_wait_ms, 3_000, 120_000);
        Puzzle {
            seed,
            play_s: held(s.play_s, 10, 3_600),
            lives: held(s.lives, 1, 9),
            speed,
            faster: held(s.faster, 0, 1_000),
            max_speed: held(s.max_speed, speed, 12_000),
            wait_ms: held(s.wait_ms, least, 120_000),
            sooner_ms: held(s.sooner_ms, 0, 5_000),
            min_wait_ms: least,
            stations,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        let mut g = State {
            x: BLOCK,
            y: 2 * BLOCK,
            way: 1,
            turn: None,
            bends: vec![[0, 2 * BLOCK]],
            cars: vec![],
            waiting: vec![],
            open: OPEN,
            lives: p.lives,
            points: 0,
            home: 0,
            best: 0,
            next: 600,
            safe: 0,
            made: 0,
            got: 0,
            got_at: 0,
            got_ms: -1,
            lost: [0, 0],
            lost_why: String::new(),
            lost_ms: -1,
        };
        come(p, &mut g);
        come(p, &mut g);
        g
    }

    fn tick(p: &Puzzle, g: &mut State, ms: i64) -> Option<&'static str> {
        g.safe = (g.safe - 1).max(0);
        let mut left = pace(p, g);
        while left > 0 {
            if g.x % BLOCK == 0 && g.y % BLOCK == 0 {
                let way = choose(g.x, g.y, g.way, g.turn);
                if way != g.way {
                    g.bends.insert(0, [g.x, g.y]);
                    g.way = way;
                }
                g.turn = None;
            }
            // to the next junction or the middle of a block, whichever is first
            let (dx, dy) = WAYS[g.way];
            let along = if dx != 0 { g.x } else { g.y };
            let half = BLOCK / 2;
            let to = if dx + dy > 0 { half - along % half } else if along % half == 0 { half } else { along % half };
            let step = to.min(left);
            (g.x, g.y, left) = (g.x + dx * step, g.y + dy * step, left - step);
            if step == to {
                if g.cars.len() < MOST_CARS {
                    if let Some(i) = g.waiting.iter().position(|w| (w.x, w.y) == (g.x, g.y)) {
                        let w = g.waiting.remove(i);
                        g.cars.push(Car { id: w.id, c: w.c });
                    }
                }
                if let Some(s) = p.stations[..g.open].iter().find(|s| (s.x, s.y) == (g.x, g.y)) {
                    let before = g.cars.len();
                    g.cars.retain(|car| car.c != s.c);
                    let off = (before - g.cars.len()) as i64;
                    if off > 0 {
                        g.home += off;
                        g.points += off * (off + 1) / 2;
                        g.best = g.best.max(off);
                        (g.got, g.got_at, g.got_ms) = (off, s.c, ms);
                        g.open = OPEN + MORE.iter().filter(|&&n| g.home >= n).count();
                    }
                }
            }
        }
        // the bends past the longest train are forgotten
        let mut long = 0;
        let (mut x, mut y) = (g.x, g.y);
        let keep = g.bends.iter().take_while(|b| {
            let within = long < (MOST_CARS as i64 + 2) * CAR;
            long += (b[0] - x).abs() + (b[1] - y).abs();
            (x, y) = (b[0], b[1]);
            within
        });
        let keep = keep.count();
        g.bends.truncate(keep);

        if g.safe == 0 {
            let hit = (1..g.cars.len()).find(|&i| {
                let (x, y) = behind(g, (i as i64 + 1) * CAR);
                (x - g.x).abs() + (y - g.y).abs() < HIT
            });
            if let Some(i) = hit {
                g.cars.truncate(i);
                g.safe = SAFE;
                lose(g, (g.x, g.y), "crash", ms);
            }
        }
        for w in &mut g.waiting {
            w.left -= 1;
        }
        while let Some(i) = g.waiting.iter().position(|w| w.left <= 0) {
            let w = g.waiting.remove(i);
            lose(g, (w.x, w.y), "late", ms);
        }
        if g.lives <= 0 {
            g.lives = 0;
            return Some("lives");
        }
        g.next -= 1;
        if g.next <= 0 || g.waiting.is_empty() {
            if g.waiting.len() < MOST_WAIT {
                come(p, g);
            }
            g.next = (1_000 - 9 * g.home).max(480);
        }
        None
    }

    fn input(_p: &Puzzle, g: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if (0..4).contains(&value) && value as usize != (g.way + 2) % 4 {
            g.turn = Some(value as usize).filter(|&w| w != g.way);
        }
        None
    }

    /// The nearest thing worth going to (a station wanted aboard, a passenger), by the first junction's best way round
    /// its own cars.
    fn bot(p: &Puzzle, g: &State, _ms: i64) -> Option<i64> {
        let (dx, dy) = WAYS[g.way];
        let snap = |v: i64, d: i64| if d > 0 { (v / BLOCK + 1) * BLOCK } else if d < 0 { (v - 1).div_euclid(BLOCK) * BLOCK } else { v };
        let (jx, jy) = (snap(g.x, dx), snap(g.y, dy));
        let far = (jx - g.x).abs() + (jy - g.y).abs();
        if far > 300 || g.turn.is_some() {
            return None;
        }
        let aboard = |c: usize| g.cars.iter().filter(|car| car.c == c).count();
        let mut goals: Vec<(i64, i64, i64)> = p.stations[..g.open].iter().filter(|s| aboard(s.c) > 0).map(|s| (s.x, s.y, 2_000 * aboard(s.c) as i64)).collect();
        if g.cars.len() < 6 {
            goals.extend(g.waiting.iter().map(|w| (w.x, w.y, (4_000 - w.left) * 2)));
        }
        let cars: Vec<(i64, i64)> = (0..g.cars.len()).map(|i| behind(g, (i as i64 + 1) * CAR)).collect();
        let score = |w: usize| {
            let (wx, wy) = WAYS[w];
            let (nx, ny) = (jx + wx * BLOCK, jy + wy * BLOCK);
            let blocked = cars.iter().any(|&(x, y)| x >= jx.min(nx) - 400 && x <= jx.max(nx) + 400 && y >= jy.min(ny) - 400 && y <= jy.max(ny) + 400 && (x - g.x).abs() + (y - g.y).abs() > 2 * CAR);
            let mid = (jx + wx * BLOCK / 2, jy + wy * BLOCK / 2);
            let near = goals.iter().map(|&(x, y, worth)| (x - mid.0).abs() + (y - mid.1).abs() - worth).min().unwrap_or(0);
            near + if blocked { 50_000 } else { 0 }
        };
        let best = (0..4).filter(|&w| w != (g.way + 2) % 4 && inside(jx, jy, w)).min_by_key(|&w| score(w))?;
        (best != choose(jx, jy, g.way, None)).then_some(best as i64)
    }

    fn facts(_p: &Puzzle, g: &State) -> Value {
        json!({"points": g.points, "home": g.home, "best": g.best})
    }

    fn fits(p: &Puzzle, g: &State) -> bool {
        g.way < 4 && g.turn.is_none_or(|w| w < 4) && g.open <= p.stations.len() && (0..=RIGHT).contains(&g.x) && (0..=BOTTOM).contains(&g.y) && (g.x % BLOCK == 0 || g.y % BLOCK == 0)
    }
}
