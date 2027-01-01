//! Garden Golf (src/garden_golf.rs): a bot that simulates the engine finds a sink within each endless hole's par and each
//! level's stars, on many seeds; the same log ends the same way; the ball never leaves the fairway; water and the strokes' budget;
//! each new obstacle does what it says. The levels' fewest strokes are found by the bot (`golf_levels`, ignored: long) and kept as
//! lines in `garden_golf/lines.rs`, which the tests replay.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, TICK_MS};
use game_engine::garden_golf::{self as gg, CELL, COLS, GardenGolf as G, Hole, Puzzle, ROWS, State, FP, LEVELS, W};
use serde_json::{Value, json};

#[path = "garden_golf/lines.rs"]
mod lines;

const PLACE: i64 = 10_000;

/// A small seeded stream of numbers for the random putts.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}
/// Where a pull begins on the screen.
const BASE: (f64, f64) = (300.0, 540.0);

fn puzzle(seed: u64) -> Puzzle {
    G::make(seed, &Default::default())
}

fn level(n: i64) -> Puzzle {
    G::make(1, &serde_json::from_value(json!({"level": n})).unwrap())
}

/// Level `n` as the tests play it: the engine's own, or (`GOLF_LEVELS_FILE`, from `puzzle-data/golf-levels/levels.py json`) the drawing being worked on.
fn level_state(n: i64) -> (Puzzle, State) {
    let p = level(n);
    let mut g = G::start(&p);
    if let Ok(file) = std::env::var("GOLF_LEVELS_FILE") {
        let all: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let hole: Hole = serde_json::from_value(all[n.to_string()].clone()).unwrap();
        g.ball = [hole.tee[0] * FP, hole.tee[1] * FP];
        g.spot = g.ball;
        g.holes[0] = hole;
    }
    (p, g)
}

/// A putt as the screen sends it: the ticks waited, where the finger goes down and where it comes up.
type Move = (i64, i64, i64, i64, i64);

/// The putt at `angle` (radians, 0 is right, the ball goes this way) with `power` (0..1 of a full pull), after waiting.
fn aim(angle: f64, power: f64, wait: i64) -> Move {
    let len = power * 240.0;
    let (dx, dy) = (angle.cos() * len, angle.sin() * len);
    let (fx, fy) = ((BASE.0 - dx / 2.0) as i64, (BASE.1 - dy / 2.0) as i64);
    (wait, fx, fy, (fx as f64 - dx).round() as i64, (fy as f64 - dy).round() as i64)
}

fn putt(p: &Puzzle, g: &mut State, ms: &mut i64, (wait, fx, fy, ux, uy): Move) {
    for _ in 0..wait {
        *ms += TICK_MS;
        G::tick(p, g, *ms);
    }
    G::input(p, g, -(fx + fy * PLACE) - 1, *ms);
    G::input(p, g, ux + uy * PLACE, *ms);
}

/// Ticks until the ball rests (or a hole is sunk, or the game ends): true if a hole was sunk.
fn settle(p: &Puzzle, g: &mut State, ms: &mut i64) -> bool {
    let sunk = g.holes_sunk;
    for _ in 0..3_000 {
        *ms += TICK_MS;
        if G::tick(p, g, *ms).is_some() || g.holes_sunk > sunk {
            break;
        }
        if g.resting() {
            break;
        }
    }
    g.holes_sunk > sunk
}

/// How many steps of the way to the cup each cell is (None: a wall or water); a tunnel's mouths are one cell.
fn way(h: &Hole) -> Vec<Vec<Option<i64>>> {
    let at = |c: i64, r: i64| h.rows[r as usize].as_bytes()[c as usize];
    let ok = |c: i64, r: i64| c >= 0 && r >= 0 && c < COLS as i64 && r < ROWS as i64 && !b"hfr~".contains(&at(c, r));
    let mut d = vec![vec![None; COLS]; ROWS];
    let start = (h.cup[0].div_euclid(CELL), (h.cup[1] - h.y0).div_euclid(CELL));
    d[start.1 as usize][start.0 as usize] = Some(0);
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some((c, r)) = queue.pop_front() {
        let here = d[r as usize][c as usize].unwrap();
        let mut next: Vec<(i64, i64)> = [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().map(|&(dc, dr)| (c + dc, r + dr)).collect();
        if (b'1'..=b'6').contains(&at(c, r)) {
            for (rr, row) in h.rows.iter().enumerate() {
                for (cc, b) in row.bytes().enumerate() {
                    if b == at(c, r) {
                        next.push((cc as i64, rr as i64));
                    }
                }
            }
        }
        for (a, b) in next {
            if ok(a, b) && d[b as usize][a as usize].is_none() {
                d[b as usize][a as usize] = Some(here + 1);
                queue.push_back((a, b));
            }
        }
    }
    d
}

fn env(name: &str, default: i64) -> i64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

/// The bot: a beam search over putts, each tried by playing it on a copy. The putts it needed to sink `start`'s hole, within `depth`.
fn bot(p: &Puzzle, start: State, ms0: i64, depth: i64) -> Option<Vec<Move>> {
    let h = start.hole().clone();
    let steps = way(&h);
    let moving = !h.movers.is_empty();
    let slowest = h.movers.iter().map(|m| m.period).max().unwrap_or(0);
    let waits: Vec<i64> = if moving { (0..=slowest / 50).map(|i| i * 50).collect() } else { vec![0] };
    let sweep = env("GOLF_ANGLES", if moving { 24 } else { 48 });
    let width = env("GOLF_BEAM", 8) as usize;
    let mut beam = vec![(start, ms0, vec![])];
    for _ in 1..=depth {
        let mut next: Vec<(f64, State, i64, Vec<Move>)> = vec![];
        for (g, ms, line) in &beam {
            let here = g.at_units();
            let mut angles: Vec<f64> = (0..sweep).map(|i| i as f64 * std::f64::consts::TAU / sweep as f64).collect();
            // towards the cup, and towards places along the way to it
            let mut at = ((here[0]).div_euclid(CELL), (here[1] - h.y0).div_euclid(CELL));
            let mut aim_at = vec![(h.cup[0] as f64, h.cup[1] as f64)];
            for i in 0..14 {
                let Some(me) = steps.get(at.1 as usize).and_then(|r| r.get(at.0 as usize)).copied().flatten() else { break };
                let best = [(0, 1), (0, -1), (1, 0), (-1, 0)]
                    .iter()
                    .filter_map(|&(dc, dr)| {
                        let (a, b) = (at.0 + dc, at.1 + dr);
                        steps.get(b as usize)?.get(a as usize).copied().flatten().map(|s| (s, (a, b)))
                    })
                    .min();
                let Some((s, to)) = best else { break };
                if s >= me {
                    break;
                }
                at = to;
                if i % 2 == 1 || (b'1'..=b'6').contains(&h.rows[at.1 as usize].as_bytes()[at.0 as usize]) {
                    aim_at.push((at.0 as f64 * CELL as f64 + 20.0, (h.y0 + at.1 * CELL) as f64 + 20.0));
                }
            }
            for (x, y) in aim_at {
                let to = (y - here[1] as f64).atan2(x - here[0] as f64);
                angles.extend([to, to - 0.02, to + 0.02, to - 0.05, to + 0.05]);
            }
            for &a in &angles {
                for k in 1..=14 {
                    for &wait in &waits {
                        let (mut t, mut m, mv) = (g.clone(), *ms, aim(a, k as f64 / 14.0, wait));
                        putt(p, &mut t, &mut m, mv);
                        if t.putts == g.putts {
                            continue;
                        }
                        let mut line = line.clone();
                        line.push(mv);
                        if settle(p, &mut t, &mut m) {
                            return Some(line);
                        }
                        let (x, y) = (t.at_units()[0], t.at_units()[1]);
                        let cell = steps[(y - h.y0).div_euclid(CELL).clamp(0, ROWS as i64 - 1) as usize][x.div_euclid(CELL).clamp(0, COLS as i64 - 1) as usize];
                        let dist = cell.unwrap_or(99) as f64 * CELL as f64 + (((x - h.cup[0]).pow(2) + (y - h.cup[1]).pow(2)) as f64).sqrt() * 0.2;
                        next.push((dist, t, m, line));
                    }
                }
            }
        }
        next.sort_by(|a, b| a.0.total_cmp(&b.0));
        // the best few that are not the same place
        let mut kept = vec![];
        for (_, t, m, line) in next {
            let at = t.at_units();
            if kept.iter().all(|(k, _, _): &(State, i64, Vec<Move>)| {
                let o = k.at_units();
                (o[0] - at[0]).abs() + (o[1] - at[1]).abs() > 24
            }) {
                kept.push((t, m, line));
            }
            if kept.len() >= width {
                break;
            }
        }
        beam = kept.into_iter().map(|(t, m, l)| (t, m, l)).collect();
    }
    None
}

/// The putts the bot needs to sink endless hole `n`.
fn hole_bot(p: &Puzzle, n: i64, ms0: i64, depth: i64) -> Option<i64> {
    bot(p, gg::at_hole(p, n), ms0, depth).map(|line| line.len() as i64)
}

fn seeds() -> u64 {
    env("GOLF_SEEDS", 1) as u64
}

fn holes() -> i64 {
    env("GOLF_HOLES", 10)
}

#[test]
fn the_bot_sinks_every_hole_within_its_par() {
    let mut by_par = std::collections::BTreeMap::new();
    for seed in 1..=seeds() {
        let p = puzzle(seed);
        for n in 0..holes() {
            let par = hole_par(&p, n);
            for (i, phase) in [0, 1_003, 2_711].iter().enumerate() {
                if i > 0 && gg::at_hole(&p, n).hole().movers.is_empty() {
                    continue;
                }
                let used = hole_bot(&p, n, 1_000 + phase, par);
                println!("seed {seed} hole {n} phase {phase}: par {par} bot {used:?}");
                let used = used.unwrap_or_else(|| panic!("seed {seed} hole {n} phase {phase}: no sink within par {par}"));
                *by_par.entry((par, used)).or_insert(0) += 1;
            }
        }
    }
    println!("(par, bot): count {by_par:?}");
}

fn hole_par(p: &Puzzle, n: i64) -> i64 {
    gg::at_hole(p, n).hole().par
}

#[test]
fn the_course_is_the_same_everywhere_and_holes_join() {
    for seed in [1, 2, 99] {
        for n in 0..80 {
            let (a, b) = (gg::hole(seed, n), gg::hole(seed, n));
            assert_eq!(json!(a), json!(b));
            let next = gg::hole(seed, n + 1);
            assert_eq!(next.y0 + ROWS as i64 * CELL, a.y0 - gg::GAP, "hole {n}: the next one starts one path above");
            assert!(a.par >= 2);
            assert!(a.rows.iter().all(|r| r.len() == COLS));
            assert!(a.movers.len() < 4);
            // the tee and the cup are on open ground, and each tunnel has its two mouths
            for at in [a.tee, a.cup] {
                let z = gg::zone(&a, at[0] * FP, at[1] * FP);
                assert!(!b"hfr~".contains(&z), "hole {n}: {at:?} on {}", z as char);
            }
            for digit in b'1'..=b'6' {
                let count = a.rows.iter().flat_map(|r| r.bytes()).filter(|&b| b == digit).count();
                assert!(count == 0 || count == 2, "hole {n}: tunnel {} has {count} mouths", digit as char);
            }
        }
    }
}

#[test]
fn the_ball_stays_on_the_fairway_and_the_same_log_ends_the_same_way() {
    for seed in 1..=4u64 {
        let p = puzzle(seed);
        for n in [0, 5, 8, 10, 12, 14, 16, 18, 20, 22, 25, 31, 40] {
            let mut rng = Rng::new(seed * 100 + n as u64);
            let mut g = gg::at_hole(&p, n);
            let mut ms = 1_000;
            for _ in 0..25 {
                g.strokes = 10;
                let (a, pw) = (rng.below(628) as f64 / 100.0, 0.2 + rng.below(80) as f64 / 100.0);
                putt(&p, &mut g, &mut ms, aim(a, pw, 0));
                for _ in 0..3_000 {
                    ms += TICK_MS;
                    G::tick(&p, &mut g, ms);
                    let (x, y) = (g.ball[0] / FP, g.ball[1] / FP);
                    let h = g.hole();
                    let z = gg::zone(h, g.ball[0], g.ball[1]);
                    let (col, row) = (x.div_euclid(CELL), (y - h.y0).div_euclid(CELL));
                    assert!(col >= 0 && col < COLS as i64 && row >= 0 && row < ROWS as i64 && !b"hfr".contains(&z), "seed {seed} hole {n}: ball in a wall at {x},{y}");
                    assert!((0..W).contains(&x));
                    if g.resting() {
                        break;
                    }
                }
                assert!(g.resting(), "seed {seed} hole {n}: the ball rolls for ever");
                if g.hole().n != n {
                    g = gg::at_hole(&p, n);
                }
            }
            // the same putts again give the same end
            let play = || {
                let mut h = gg::at_hole(&p, n);
                let mut m = 1_000;
                let mut rng = Rng::new(seed * 100 + n as u64);
                for _ in 0..25 {
                    h.strokes = 10;
                    let (a, pw) = (rng.below(628) as f64 / 100.0, 0.2 + rng.below(80) as f64 / 100.0);
                    putt(&p, &mut h, &mut m, aim(a, pw, 0));
                    for _ in 0..3_000 {
                        m += TICK_MS;
                        G::tick(&p, &mut h, m);
                        if h.resting() {
                            break;
                        }
                    }
                    if h.hole().n != n {
                        h = gg::at_hole(&p, n);
                    }
                }
                json!(h)
            };
            assert_eq!(play(), play());
        }
    }
}

#[test]
fn water_gives_the_ball_back_and_costs_a_stroke() {
    for seed in 1..40 {
        for n in 4..30 {
            let h = gg::hole(seed, n);
            let Some(r) = h.rows.iter().position(|r| r.contains('~')) else { continue };
            let c = h.rows[r].find('~').unwrap() as i64;
            let p = puzzle(seed);
            let mut g = gg::at_hole(&p, n);
            let (x, y) = (c * CELL + 20, h.y0 + r as i64 * CELL + 20);
            // a ball let go on the water
            g.spot = g.ball;
            let spot = g.spot;
            g.ball = [x * FP, (y + 70) * FP];
            g.vel = [0, -6_000];
            g.strokes = 5;
            g.used = 1;
            let mut ms = 1_000;
            let mut drowned = false;
            for _ in 0..400 {
                ms += TICK_MS;
                G::tick(&p, &mut g, ms);
                if g.splash_ms >= 0 {
                    drowned = true;
                    break;
                }
            }
            if !drowned {
                continue;
            }
            assert_eq!(g.ball, spot, "back to the last spot");
            assert_eq!((g.strokes, g.used), (4, 2), "a stroke lost");
            assert!(g.resting());
            return;
        }
    }
    panic!("no pond met");
}

#[test]
fn the_strokes_budget_ends_the_game_and_a_sunk_hole_gives_back() {
    let p = G::make(7, &serde_json::from_value(json!({"strokes": 2})).unwrap());
    let mut g = G::start(&p);
    let mut ms = 1_000;
    let mut why = None;
    for _ in 0..2 {
        putt(&p, &mut g, &mut ms, aim(0.0, 0.3, 0));
        for _ in 0..2_000 {
            ms += TICK_MS;
            why = G::tick(&p, &mut g, ms);
            if why.is_some() || g.resting() {
                break;
            }
        }
    }
    assert_eq!(g.strokes, 0);
    assert_eq!(why, Some("out"));
    // sink hole 0 in the fewest putts the bot finds: strokes come back
    let p = puzzle(3);
    let mut g = gg::at_hole(&p, 0);
    let par = g.hole().par;
    let cup = g.hole().cup;
    g.ball = [cup[0] * FP, (cup[1] + 100) * FP];
    g.vel = [0, -3_000];
    g.used = 1;
    g.strokes = 3;
    let mut ms = 1_000;
    for _ in 0..800 {
        ms += TICK_MS;
        G::tick(&p, &mut g, ms);
    }
    assert_eq!(g.holes_sunk, 1);
    assert_eq!(g.strokes, (3 + gg::refund(par, 1, 0)).min(gg::MOST));
    assert_eq!(g.hole().n, 1);
}

#[test]
fn the_calls_make_start_move_and_check_agree() {
    let call = |name: &str, args: Value| -> Value {
        let a: Value = serde_json::from_str(&game_engine::call(&json!({"fn": name, "args": args}).to_string())).unwrap();
        assert!(a.get("ok").is_some(), "{name}: {a}");
        a["ok"].clone()
    };
    let puzzle = call("garden_golf.make", json!({"seed": 5, "settings": {}}));
    assert!(puzzle.get("level").is_none() && puzzle.get("stars").is_none(), "the endless course has no level");
    let taps = json!([
        {"t_ms": 1_100, "cell": 0, "value": -(300 + 540 * PLACE) - 1},
        {"t_ms": 1_200, "cell": 0, "value": 300 + 640 * PLACE}
    ]);
    let checked = call("garden_golf.check", json!({"puzzle": puzzle, "taps": taps}));
    let again = call("garden_golf.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked, again);
    assert_eq!(checked["result"]["putts"], 1);
    // a play may be many days long
    let long = call("garden_golf.make", json!({"seed": 5, "settings": {"play_s": 1_000_000}}));
    assert_eq!(long["play_s"], 100_000);
}

/// Not a check: the states of a few holes as JSON (`GOLF_DUMP=file cargo test dump -- --ignored`), for looking at the screen's drawing.
#[test]
#[ignore]
fn dump_states_for_the_screen() {
    let Ok(file) = std::env::var("GOLF_DUMP") else { return };
    let p = puzzle(5);
    let states: Vec<State> = [0, 5, 6, 12, 18, 24, 30, 33].iter().map(|&n| gg::at_hole(&p, n)).collect();
    let levels: Vec<Value> = (1..=LEVELS as i64).map(|n| json!({"puzzle": level(n), "state": G::start(&level(n))})).collect();
    std::fs::write(file, json!({"puzzle": p, "states": states, "levels": levels}).to_string()).unwrap();
}

// ------------------------------------------------------------------------------------------------ the new obstacles

/// A hole of grass inside hedges, with `marks` (row, col, letter) on it, and the ball at (row, col) going `vel` (fixed point).
fn lab(marks: &[(usize, usize, u8)], at: (i64, i64), vel: [i64; 2]) -> (Puzzle, State) {
    let p = puzzle(1);
    let mut g = gg::at_hole(&p, 0);
    let mut rows: Vec<Vec<u8>> = (0..ROWS).map(|r| (0..COLS).map(|c| if r == 0 || c == 0 || r == ROWS - 1 || c == COLS - 1 { b'h' } else { b'.' }).collect()).collect();
    for &(r, c, ch) in marks {
        rows[r][c] = ch;
    }
    let h = &mut g.holes[0];
    h.rows = rows.into_iter().map(|r| String::from_utf8(r).unwrap()).collect();
    h.movers.clear();
    // the cup is out of the way, in a corner
    h.cup = [CELL + CELL / 2, h.y0 + CELL + CELL / 2];
    g.ball = [(at.1 * CELL + CELL / 2) * FP, (h.y0 + at.0 * CELL + CELL / 2) * FP];
    g.vel = vel;
    (p, g)
}

/// Runs `ticks`: the state after, and the clock.
fn run(p: &Puzzle, g: &mut State, ticks: i64) {
    for i in 1..=ticks {
        G::tick(p, g, 1_000 + i * TICK_MS);
    }
}

fn speed(g: &State) -> i64 {
    ((g.vel[0] * g.vel[0] + g.vel[1] * g.vel[1]) as f64).sqrt() as i64
}

#[test]
fn ice_hardly_slows_a_ball() {
    let rolled = |ch: u8| {
        let marks: Vec<_> = (1..ROWS - 1).flat_map(|r| (1..COLS - 1).map(move |c| (r, c, ch))).collect();
        let (p, mut g) = lab(&marks, (22, 7), [0, -1_500]);
        run(&p, &mut g, 3_000);
        (g.ball[1] / FP - (g.hole().y0 + 22 * CELL + CELL / 2)).abs()
    };
    let (ice, grass) = (rolled(b'i'), rolled(b'.'));
    assert!(ice > 2 * grass, "ice {ice} against grass {grass}");
}

#[test]
fn a_booster_pushes_a_rolling_ball_up_to_a_speed_and_leaves_a_resting_one() {
    let marks: Vec<_> = (6..=18).map(|r| (r, 7, b'^')).collect();
    let (p, mut g) = lab(&marks, (19, 7), [0, -2_000]);
    let mut top = 0;
    for i in 1..=600 {
        G::tick(&p, &mut g, 1_000 + i * TICK_MS);
        top = top.max(speed(&g));
    }
    assert!(top > 3_500 && top <= 5_200, "a booster brings the ball to about 5000, not {top}");
    let (p, mut g) = lab(&marks, (12, 7), [0, 0]);
    let at = g.ball;
    run(&p, &mut g, 200);
    assert_eq!(g.ball, at, "a ball at rest stays on a booster");
    // against a wall it still comes to rest
    let marks: Vec<_> = (2..=6).map(|r| (r, 7, b'^')).collect();
    let (p, mut g) = lab(&marks, (14, 7), [0, -6_000]);
    run(&p, &mut g, 2_600);
    assert!(g.resting(), "a ball pushed into a wall must stop");
}

#[test]
fn a_slope_bends_a_rolling_ball_and_leaves_a_resting_one() {
    let marks: Vec<_> = (6..=18).flat_map(|r| (1..COLS - 1).map(move |c| (r, c, b'E'))).collect();
    let (p, mut g) = lab(&marks, (22, 3), [0, -3_000]);
    let from = g.ball[0] / FP;
    run(&p, &mut g, 400);
    assert!(g.ball[0] / FP > from + 20, "pushed east: {} from {from}", g.ball[0] / FP);
    let (p, mut g) = lab(&marks, (12, 3), [0, 0]);
    let at = g.ball;
    run(&p, &mut g, 200);
    assert_eq!(g.ball, at);
    // a slope against a wall stops too
    let marks: Vec<_> = (1..ROWS - 1).flat_map(|r| (1..COLS - 1).map(move |c| (r, c, b'N'))).collect();
    let (p, mut g) = lab(&marks, (14, 7), [0, -3_000]);
    run(&p, &mut g, 2_600);
    assert!(g.resting(), "a ball on a slope must stop");
}

#[test]
fn a_bumper_knocks_the_ball_away_faster_than_it_came() {
    let (p, mut g) = lab(&[(10, 7, b'o')], (14, 7), [0, -3_000]);
    let mut came = 0;
    for i in 1..=400 {
        G::tick(&p, &mut g, 1_000 + i * TICK_MS);
        if g.vel[1] > 0 {
            assert!(speed(&g) > came * 125 / 100, "knocked away at {} from {came}", speed(&g));
            return;
        }
        came = speed(&g);
    }
    panic!("the ball never came back");
}

#[test]
fn a_tunnel_takes_the_ball_to_its_other_mouth_at_the_same_speed() {
    let (p, mut g) = lab(&[(16, 7, b'1'), (6, 3, b'1')], (18, 7), [0, -3_000]);
    let h = g.hole().clone();
    let mut warped = false;
    for i in 1..=2_000 {
        G::tick(&p, &mut g, 1_000 + i * TICK_MS);
        let (x, y) = (g.ball[0] / FP, g.ball[1] / FP - h.y0);
        if !warped && x < 4 * CELL {
            warped = true;
            // out of the other mouth, still going up, not far slower than it went in
            assert!((y - 6 * CELL).abs() < 60 && g.vel[1] < -2_000, "came out at {x},{y} going {:?}", g.vel);
        }
        if g.resting() {
            break;
        }
    }
    assert!(warped && g.resting());
    assert!(g.ball[1] / FP - h.y0 < 6 * CELL, "the ball went on up from the mouth, it didn't go back in");
}

// ------------------------------------------------------------------------------------------------ the levels

#[test]
fn the_levels_are_well_formed() {
    assert_eq!(lines::LINES.len(), LEVELS);
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let g = G::start(&p);
        let h = g.hole();
        assert_eq!((p.level, g.holes.len(), g.at), (n, 1, 0), "a level is one hole");
        let stars = p.stars.expect("a level has stars");
        assert!(stars[0] >= 1 && stars[1] > stars[0] && p.strokes >= stars[1] + 1, "level {n}: {stars:?} of {}", p.strokes);
        assert_eq!(h.par, stars[0]);
        assert_eq!(g.strokes, p.strokes);
        assert_eq!(h.rows.len(), ROWS);
        assert!(h.rows.iter().all(|r| r.len() == COLS && r.bytes().all(|b| b".hfrsp~=i^v<>NSWEo123456".contains(&b))), "level {n}: a letter that is no cell");
        for at in [h.tee, h.cup] {
            let z = gg::zone(h, at[0] * FP, at[1] * FP);
            assert!(!b"hfr~".contains(&z), "level {n}: {at:?} on {}", z as char);
        }
        for digit in b'1'..=b'6' {
            let count = h.rows.iter().flat_map(|r| r.bytes()).filter(|&b| b == digit).count();
            assert!(count == 0 || count == 2, "level {n}: tunnel {} has {count} mouths", digit as char);
        }
        assert!(h.movers.len() < 6);
        // the same everywhere, and the seed is not read
        assert_eq!(json!(g), json!(G::start(&G::make(99, &serde_json::from_value(json!({"level": n})).unwrap()))));
    }
    // a level out of range is the endless course
    assert_eq!(G::make(1, &serde_json::from_value(json!({"level": 0})).unwrap()).level, 0);
    assert_eq!(G::make(1, &serde_json::from_value(json!({"level": 51})).unwrap()).level, LEVELS as i64);
}

/// A level played by `line` (the ticks it waited and where the finger went), from the clock's 5: the state after, the log the screen
/// would have sent (the clock at each input, with "get ready" before it) and how it ended.
fn play_line(p: &Puzzle, mut g: State, line: &[Move]) -> (State, Vec<Value>, Option<&'static str>) {
    let (mut ms, mut taps, mut why) = (0, vec![], None);
    for &(wait, fx, fy, ux, uy) in line {
        for _ in 0..wait {
            ms += TICK_MS;
            why = G::tick(p, &mut g, ms).or(why);
        }
        // the game takes no input at the clock's 0: the whole log goes one tick later, which changes nothing where nothing moves
        let at = ms + TICK_MS + 1_000;
        taps.push(json!({"t_ms": at, "cell": 0, "value": -(fx + fy * PLACE) - 1}));
        taps.push(json!({"t_ms": at, "cell": 0, "value": ux + uy * PLACE}));
        putt(p, &mut g, &mut ms, (0, fx, fy, ux, uy));
        for _ in 0..3_000 {
            ms += TICK_MS;
            why = G::tick(p, &mut g, ms).or(why);
            if why.is_some() || g.resting() {
                break;
            }
        }
    }
    (g, taps, why)
}

#[test]
fn every_level_is_won_by_the_bots_line_within_its_stars() {
    let mut table = vec![];
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let (g, _, why) = play_line(&p, G::start(&p), lines::LINES[n as usize - 1]);
        assert_eq!(why, Some("sunk"), "level {n}: the line does not sink it");
        let stars = p.stars.unwrap();
        let best = g.used;
        assert_eq!(stars[0], best + 1, "level {n}: three stars are the computer's fewest strokes ({best}) and one more");
        assert!(stars[1] >= stars[0] + 1 && p.strokes >= best + 3, "level {n}: {stars:?} of {}", p.strokes);
        table.push((n, best, stars, p.strokes));
    }
    println!("level, fewest, three and two stars, allowed: {table:?}");
    // it gets harder: each five levels need more strokes than the five before
    let mean = |from: usize| table[from..from + 5].iter().map(|t| t.1).sum::<i64>();
    for from in [0, 5, 10, 15, 20] {
        assert!(mean(from) <= mean(from + 5), "levels {} to {} are harder than the next five", from + 1, from + 5);
    }
    // the last twenty have a breath now and then (a level of one or two strokes), so they rise by tens
    let tens = |from: usize| table[from..from + 10].iter().map(|t| t.1).sum::<i64>();
    assert!(tens(30) < tens(40), "levels 31 to 40 are harder than the last ten");
}

#[test]
fn a_level_ends_sunk_when_the_cup_takes_the_ball_and_out_when_the_strokes_are_gone() {
    let call = |name: &str, args: Value| -> Value {
        let a: Value = serde_json::from_str(&game_engine::call(&json!({"fn": name, "args": args}).to_string())).unwrap();
        assert!(a.get("ok").is_some(), "{name}: {a}");
        a["ok"].clone()
    };
    for n in [1, 9, 12, 29, 34, 37] {
        let made = call("garden_golf.make", json!({"seed": 77, "settings": {"level": n}}));
        assert_eq!(made["level"], n);
        assert_eq!((&made["strokes"], &made["stars"]), (&json!(level(n).strokes), &json!(level(n).stars)), "the seed is not read");
        let (_, taps, _) = play_line(&level(n), G::start(&level(n)), lines::LINES[n as usize - 1]);
        let checked = call("garden_golf.check", json!({"puzzle": made, "taps": taps}));
        assert_eq!(checked["state"]["ended"], "sunk", "level {n}");
        assert_eq!(checked["result"]["holes"], 1);
        assert_eq!(checked["result"]["used"], level(n).stars.unwrap()[0] - 1);
        assert_eq!(checked["bad_log"], Value::Null);
    }
    // short putts that go nowhere use the strokes up
    let p = level(1);
    let mut g = G::start(&p);
    let mut ms = 0;
    let mut why = None;
    for _ in 0..p.strokes {
        putt(&p, &mut g, &mut ms, aim(std::f64::consts::PI, 0.12, 0));
        for _ in 0..2_000 {
            ms += TICK_MS;
            why = G::tick(&p, &mut g, ms);
            if why.is_some() || g.resting() {
                break;
            }
        }
    }
    assert_eq!((why, g.strokes, g.used), (Some("out"), 0, p.strokes));
}

/// Not a check: the bot's fewest putts on the levels (`GOLF_LEVELS=1,5-8`, default all; `GOLF_DEPTH`, `GOLF_BEAM`, `GOLF_ANGLES`) and the table
/// of them; each line goes to `/tmp/golf_lines/<level>.txt` for `puzzle-data/golf-levels/lines.py` to put into `garden_golf/lines.rs` and the numbers.
/// `cargo test --profile fast-test --test garden_golf golf_levels -- --ignored --nocapture`
#[test]
#[ignore]
fn golf_levels() {
    let want = std::env::var("GOLF_LEVELS").unwrap_or_else(|_| format!("1-{LEVELS}"));
    let mut ids = vec![];
    for part in want.split(',') {
        let (a, b) = part.split_once('-').map_or((part, part), |x| x);
        ids.extend(a.parse::<i64>().unwrap()..=b.parse::<i64>().unwrap());
    }
    std::fs::create_dir_all("/tmp/golf_lines").unwrap();
    for n in ids {
        let (p, start) = level_state(n);
        let h = start.hole().clone();
        let found = bot(&p, start.clone(), 0, env("GOLF_DEPTH", 8));
        let parts = {
            let count = |set: &str| h.rows.iter().flat_map(|r| r.bytes()).filter(|b| set.as_bytes().contains(b)).count();
            let names = [("sand", "s"), ("water", "~"), ("ice", "i"), ("boost", "^v<>"), ("slope", "NSWE"), ("bump", "o"), ("tunnel", "123456")];
            let mut v: Vec<String> = names.iter().filter(|(_, s)| count(s) > 0).map(|(n, s)| format!("{n} {}", count(s))).collect();
            for (k, name) in [(0, "mill"), (1, "gate"), (2, "barrow")] {
                let c = h.movers.iter().filter(|m| m.k == k).count();
                if c > 0 {
                    v.push(format!("{name} {c}"));
                }
            }
            v.join(", ")
        };
        match found {
            Some(line) => {
                if std::env::var("GOLF_TRACE").is_ok() {
                    for i in 1..=line.len() {
                        let (g, _, _) = play_line(&p, start.clone(), &line[..i]);
                        let at = g.at_units();
                        println!("  after putt {i}: ball at col {} row {} ({:?})", at[0].div_euclid(CELL), (at[1] - h.y0).div_euclid(CELL), line[i - 1]);
                    }
                }
                let (g, _, why) = play_line(&p, start, &line);
                println!("level {n}: fewest {} (used {}) three {} two {} allowed {} parts: {parts}", line.len(), g.used, g.used + 1, g.used + 2 + i64::from(n >= 13), g.used + 4 + i64::from(n >= 13));
                assert_eq!(why, Some("sunk"));
                std::fs::write(format!("/tmp/golf_lines/{n}.txt"), format!("{} {:?}\n", g.used, line)).unwrap();
            }
            None => println!("level {n}: NOT FOUND in {} putts. parts: {parts}", env("GOLF_DEPTH", 8)),
        }
    }
}

// ------------------------------------------------------------------------------------------------ the endless course's numbers

/// The holes a player of a skill gets through, on the budget alone: `used(par, n)` putts a hole, the course's own pars and refunds.
fn holes_before_out(seed: u64, used: &dyn Fn(i64, i64) -> i64) -> i64 {
    let mut strokes = gg::START;
    for n in 0..500 {
        let par = gg::hole(seed, n).par;
        let used = used(par, n);
        if strokes < used {
            return n;
        }
        strokes = (strokes - used + gg::refund(par, used, n)).min(gg::MOST);
    }
    500
}

#[test]
fn a_perfect_player_lasts_dozens_of_holes_and_a_fair_one_about_ten() {
    let mean = |used: &dyn Fn(i64, i64) -> i64| (1..=20).map(|seed| holes_before_out(seed, used)).sum::<i64>() as f64 / 20.0;
    // the bot's own counts: one putt a hole, a second where something moves or the way bends
    let perfect = mean(&|_, n| 1 + i64::from(n % 3 == 0));
    // a fair player: par, and a stroke over every other hole
    let fair = mean(&|par, n| par + i64::from(n % 2 == 0));
    let steady = mean(&|par, n| par + i64::from(n % 3 == 0));
    println!("holes before the strokes run out: perfect {perfect}, steady {steady}, fair {fair}");
    assert!((25.0..60.0).contains(&perfect), "perfect {perfect}");
    assert!((8.0..15.0).contains(&fair), "fair {fair}");
    assert!(steady > fair && steady < perfect);
}

/// Not a check: the numbers of the endless course (`GOLF_SEEDS=3 GOLF_HOLES=40 cargo test golf_numbers -- --ignored --nocapture`): the bot's
/// fewest putts on each hole, and how many holes a perfect, a good and a sloppy player get through on them, strokes and refunds as the course gives.
#[test]
#[ignore]
fn golf_numbers() {
    let (mut sums, count) = ([0.0; 3], seeds());
    for seed in 1..=count {
        let p = puzzle(seed);
        let bests: Vec<i64> = (0..holes()).map(|n| hole_bot(&p, n, 0, 6).unwrap_or(7)).collect();
        let pars: Vec<i64> = (0..holes()).map(|n| hole_par(&p, n)).collect();
        println!("seed {seed}: best {bests:?}\n         par  {pars:?}");
        let players: [&dyn Fn(i64, i64) -> i64; 3] = [&|b, _| b, &|b, n| b + i64::from(n % 3 == 0), &|b, n| b + 1 + i64::from(n % 2 == 0)];
        let mut lasted = [0; 3];
        for (i, play) in players.iter().enumerate() {
            let mut strokes = gg::START;
            lasted[i] = 500;
            for n in 0..500 {
                let (hole, best) = (gg::hole(seed, n), bests.get(n as usize).copied().unwrap_or(bests[bests.len() - 1]));
                let used = play(best, n);
                if strokes < used {
                    lasted[i] = n;
                    break;
                }
                strokes = (strokes - used + gg::refund(hole.par, used, n)).min(gg::MOST);
            }
            sums[i] += lasted[i] as f64 / count as f64;
        }
        println!("         holes reached: perfect {}, good {}, sloppy {}", lasted[0], lasted[1], lasted[2]);
    }
    println!("mean over {count} seeds: perfect {:.1}, good {:.1}, sloppy {:.1}", sums[0], sums[1], sums[2]);
}
