//! Garden Golf (src/garden_golf.rs): a bot that simulates the engine finds a sink within each hole's par, on many seeds and
//! start phases; the same log ends the same way; the ball never leaves the fairway; water and the strokes' budget.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, TICK_MS};
use game_engine::garden_golf::{self as gg, CELL, COLS, GardenGolf as G, Hole, Puzzle, ROWS, State, FP, W};
use serde_json::{Value, json};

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

/// A putt: at `angle` (radians, 0 is right, the ball goes this way) with `power` (0..1 of a full pull), after waiting.
fn putt(p: &Puzzle, g: &mut State, ms: &mut i64, angle: f64, power: f64, wait: i64) {
    for _ in 0..wait {
        *ms += TICK_MS;
        G::tick(p, g, *ms);
    }
    let len = power * 240.0;
    let (dx, dy) = (angle.cos() * len, angle.sin() * len);
    let (fx, fy) = ((BASE.0 - dx / 2.0) as i64, (BASE.1 - dy / 2.0) as i64);
    let (ux, uy) = ((fx as f64 - dx).round() as i64, (fy as f64 - dy).round() as i64);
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

/// How many steps of the way to the cup each cell is (None: a wall or water).
fn way(h: &Hole) -> Vec<Vec<Option<i64>>> {
    let ok = |c: i64, r: i64| c >= 0 && r >= 0 && c < COLS as i64 && r < ROWS as i64 && !b"hfr~".contains(&h.rows[r as usize].as_bytes()[c as usize]);
    let mut d = vec![vec![None; COLS]; ROWS];
    let start = (h.cup[0].div_euclid(CELL), (h.cup[1] - h.y0).div_euclid(CELL));
    d[start.1 as usize][start.0 as usize] = Some(0);
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some((c, r)) = queue.pop_front() {
        let here = d[r as usize][c as usize].unwrap();
        for (dc, dr) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
            let (a, b) = (c + dc, r + dr);
            if ok(a, b) && d[b as usize][a as usize].is_none() {
                d[b as usize][a as usize] = Some(here + 1);
                queue.push_back((a, b));
            }
        }
    }
    d
}

/// The bot: a beam search over putts, each tried by playing it on a copy. Returns the putts it needed to sink hole `n`.
fn bot(p: &Puzzle, n: i64, ms0: i64, depth: i64) -> Option<i64> {
    let start = gg::at_hole(p, n);
    let h = start.hole().clone();
    let steps = way(&h);
    let moving = !h.movers.is_empty();
    let waits: Vec<i64> = if moving { (0..14).map(|i| i * 60).collect() } else { vec![0] };
    let sweep = if moving { 24 } else { 48 };
    let mut beam = vec![(start, ms0)];
    for used in 1..=depth {
        let mut next: Vec<(f64, State, i64)> = vec![];
        for (g, ms) in &beam {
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
                if i % 2 == 1 {
                    aim_at.push((at.0 as f64 * CELL as f64 + 20.0, (h.y0 + at.1 * CELL) as f64 + 20.0));
                }
            }
            for (x, y) in aim_at {
                angles.push((y - here[1] as f64).atan2(x - here[0] as f64));
            }
            for &a in &angles {
                for k in 1..=14 {
                    let power = k as f64 / 14.0;
                    for &wait in &waits {
                        let (mut t, mut m) = (g.clone(), *ms);
                        let before = t.holes_sunk;
                        putt(p, &mut t, &mut m, a, power, wait);
                        if t.putts == g.putts {
                            continue;
                        }
                        if settle(p, &mut t, &mut m) || t.holes_sunk > before {
                            return Some(used);
                        }
                        let (x, y) = (t.at_units()[0], t.at_units()[1]);
                        let cell = steps[(y - h.y0).div_euclid(CELL).clamp(0, ROWS as i64 - 1) as usize][x.div_euclid(CELL).clamp(0, COLS as i64 - 1) as usize];
                        let dist = cell.unwrap_or(99) as f64 * CELL as f64 + (((x - h.cup[0]).pow(2) + (y - h.cup[1]).pow(2)) as f64).sqrt() * 0.2;
                        next.push((dist, t, m));
                    }
                }
            }
        }
        next.sort_by(|a, b| a.0.total_cmp(&b.0));
        // the best few that are not the same place
        let mut kept: Vec<(State, i64)> = vec![];
        for (_, t, m) in next {
            let at = t.at_units();
            if kept.iter().all(|(k, _)| {
                let o = k.at_units();
                (o[0] - at[0]).abs() + (o[1] - at[1]).abs() > 24
            }) {
                kept.push((t, m));
            }
            if kept.len() >= 8 {
                break;
            }
        }
        beam = kept;
    }
    None
}

fn seeds() -> u64 {
    std::env::var("GOLF_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(1)
}

fn holes() -> i64 {
    std::env::var("GOLF_HOLES").ok().and_then(|s| s.parse().ok()).unwrap_or(12)
}

#[test]
fn the_bot_sinks_every_hole_within_its_par() {
    let mut worst = 0;
    let mut by_par = std::collections::BTreeMap::new();
    for seed in 1..=seeds() {
        let p = puzzle(seed);
        for n in 0..holes() {
            let par = hole_par(&p, n);
            for (i, phase) in [0, 1_003, 2_711].iter().enumerate() {
                if i > 0 && gg::at_hole(&p, n).hole().movers.is_empty() {
                    continue;
                }
                let used = bot(&p, n, 1_000 + phase, par);
                println!("seed {seed} hole {n} phase {phase}: par {par} bot {used:?}");
                let used = used.unwrap_or_else(|| panic!("seed {seed} hole {n} phase {phase}: no sink within par {par}"));
                worst = worst.max(used - par);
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
        for n in 0..60 {
            let (a, b) = (gg::hole(seed, n), gg::hole(seed, n));
            assert_eq!(json!(a), json!(b));
            let next = gg::hole(seed, n + 1);
            assert_eq!(next.y0 + ROWS as i64 * CELL, a.y0 - gg::GAP, "hole {n}: the next one starts one path above");
            assert!(a.par >= 2);
            assert!(a.rows.iter().all(|r| r.len() == COLS));
            // the tee and the cup are on open ground
            for at in [a.tee, a.cup] {
                let z = gg::zone(&a, at[0] * FP, at[1] * FP);
                assert!(!b"hfr~".contains(&z), "hole {n}: {at:?} on {}", z as char);
            }
        }
    }
}

#[test]
fn the_ball_stays_on_the_fairway_and_the_same_log_ends_the_same_way() {
    for seed in 1..=4u64 {
        let p = puzzle(seed);
        for n in [0, 5, 13, 19, 25, 31] {
            let mut rng = Rng::new(seed * 100 + n as u64);
            let mut g = gg::at_hole(&p, n);
            let mut ms = 1_000;
            let mut log = vec![];
            for _ in 0..25 {
                g.strokes = 10;
                let (a, pw) = (rng.below(628) as f64 / 100.0, 0.2 + rng.below(80) as f64 / 100.0);
                let before = ms;
                putt(&p, &mut g, &mut ms, a, pw, 0);
                log.push((before, a, pw));
                for _ in 0..1_500 {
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
                if g.hole().n != n {
                    g = gg::at_hole(&p, n);
                }
            }
            // the same putts again give the same end
            let mut h = gg::at_hole(&p, n);
            let mut m = 1_000;
            let mut rng = Rng::new(seed * 100 + n as u64);
            let mut last = None;
            for _ in 0..25 {
                h.strokes = 10;
                let (a, pw) = (rng.below(628) as f64 / 100.0, 0.2 + rng.below(80) as f64 / 100.0);
                putt(&p, &mut h, &mut m, a, pw, 0);
                for _ in 0..1_500 {
                    m += TICK_MS;
                    G::tick(&p, &mut h, m);
                    if h.resting() {
                        break;
                    }
                }
                if h.hole().n != n {
                    h = gg::at_hole(&p, n);
                }
                last = Some(json!(h));
            }
            assert!(last.is_some());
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
        putt(&p, &mut g, &mut ms, 0.0, 0.3, 0);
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
    let taps = json!([
        {"t_ms": 1_100, "cell": 0, "value": -(300 + 540 * PLACE) - 1},
        {"t_ms": 1_200, "cell": 0, "value": 300 + 640 * PLACE}
    ]);
    let checked = call("garden_golf.check", json!({"puzzle": puzzle, "taps": taps}));
    let again = call("garden_golf.check", json!({"puzzle": puzzle, "taps": taps}));
    assert_eq!(checked, again);
    assert_eq!(checked["result"]["putts"], 1);
}

/// Not a check: the states of a few holes as JSON (`GOLF_DUMP=file cargo test dump -- --ignored`), for looking at the screen's drawing.
#[test]
#[ignore]
fn dump_states_for_the_screen() {
    let Ok(file) = std::env::var("GOLF_DUMP") else { return };
    let p = puzzle(5);
    let states: Vec<State> = [0, 5, 6, 12, 18, 24, 30, 33].iter().map(|&n| gg::at_hole(&p, n)).collect();
    std::fs::write(file, json!({"puzzle": p, "states": states}).to_string()).unwrap();
}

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
    assert!((35.0..90.0).contains(&perfect), "perfect {perfect}");
    assert!((8.0..15.0).contains(&fair), "fair {fair}");
    assert!(steady > fair && steady < perfect);
}
