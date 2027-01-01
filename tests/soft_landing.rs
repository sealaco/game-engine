//! Soft Landing (src/soft_landing.rs, its levels, its endless world and the computer's pilot): each level is well made and won by the computer,
//! the endless game never makes a part that can't be flown, the same log ends the same way, and every rule does what it says.
//! `the_numbers` and `how_far` (ignored) print how players of three kinds fare; `dump` writes the flights for the maps (puzzle-data).
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, READY_MS, Run, TICK_MS, begin, input_at, run_to, serve};
use game_engine::soft_landing::*;
use serde_json::{Value, json};
use std::collections::VecDeque;

type G = SoftLanding;

fn make(settings: Value, seed: u64) -> Puzzle {
    G::make(seed, &serde_json::from_value(settings).unwrap())
}

fn level(n: i64) -> Puzzle {
    make(json!({"level": n}), 1)
}

fn ok(name: &str, args: Value) -> Value {
    serve::<G>(name, &args).unwrap().unwrap()
}

/// The play run on one tick.
fn pass(p: &Puzzle, run: &mut Run<State>) {
    let to = (run.tick + 1) * TICK_MS;
    run_to::<G>(p, run, to);
}

/// The play run on `ms`.
fn wait(p: &Puzzle, run: &mut Run<State>, ms: i64) {
    let to = run.tick * TICK_MS + ms;
    run_to::<G>(p, run, to);
}

fn hold(p: &Puzzle, run: &mut Run<State>, keys: i64) {
    let now = run.tick * TICK_MS;
    input_at::<G>(p, run, keys, now);
}

/// The computer's flight, `most_s` seconds at the most; `seen` after each tick.
fn fly(p: &Puzzle, most_s: i64, mut seen: impl FnMut(&Run<State>)) -> Run<State> {
    let mut run = begin::<G>(p);
    while run.ended.is_none() && run.ms() < most_s * 1_000 {
        let ms = run.ms();
        if ms > 0 {
            if let Some(keys) = G::bot(p, &run.game, ms) {
                hold(p, &mut run, keys);
            }
        }
        pass(p, &mut run);
        seen(&run);
    }
    run
}

/// A small world to try one rule in: flat ground at 100, a start pad at 100 and a flag at 500, and what `change` adds.
fn world(change: impl FnOnce(&mut Part)) -> Puzzle {
    let pad = |x: i64, kind: i64| Pad { x, y: 100 + PAD_UP, half: 60, kind, ..Pad::default() };
    let mut part = Part { wide: 1_000, tall: 900, ground: vec![[0, 100], [1_000, 100]], pads: vec![pad(100, PLAIN), pad(500, GOAL)], ..Part::default() };
    change(&mut part);
    Puzzle { play_s: 600, lives: 3, tank: 2_000, level: 1, stars: Some([10, 20]), part: Some(part), ..Puzzle::default() }
}

/// A play begun, the ship in the air at (`x`, `y`) units with this speed (units a second) and tilt (degrees).
fn aloft(p: &Puzzle, at: [i64; 2], v: [i64; 2], turn: i64) -> Run<State> {
    let mut run = begin::<G>(p);
    run_to::<G>(p, &mut run, READY_MS + TICK_MS);
    let g = &mut run.game;
    (g.x, g.y, g.vx, g.vy, g.turn, g.on) = (at[0] * FINE, at[1] * FINE, v[0] * 1_000, v[1] * 1_000, turn * 1_000, -1);
    run
}

/// How high the ship's middle is as it stands on a pad of `world`.
const STANDS: i64 = 100 + PAD_UP + FOOT;

/// Every part's pads stand on flat ground (a moving one hangs clear of it), and what it holds is inside it.
fn well_made(part: &Part, name: &str) {
    assert!(part.ground.windows(2).all(|w| w[0][0] <= w[1][0]), "{name}: the ground goes back");
    assert_eq!([part.ground[0][0], part.ground.last().unwrap()[0]], [part.x0, part.x0 + part.wide], "{name}: the ground's ends");
    for pad in &part.pads {
        let under = |x: i64| {
            let ground = pilot::under(&part.ground, x).unwrap();
            let tops = part.rocks.iter().flat_map(|rock| (0..rock.len()).map(move |i| [rock[i], rock[(i + 1) % rock.len()]]));
            let island = tops.filter(|[a, b]| a[1] == b[1] && a[0].min(b[0]) <= x && x <= a[0].max(b[0]) && a[1] <= pad.y).map(|[a, _]| a[1]).max();
            island.map_or(ground, |top| top.max(ground))
        };
        for x in [pad.x - pad.half, pad.x, pad.x + pad.half] {
            let gap = pad.y - under(x);
            if pad.every > 0 {
                assert!(gap - pad.dy > 30, "{name}: the pad at {} sinks into the ground", pad.x);
            } else {
                assert_eq!(gap, PAD_UP, "{name}: the pad at {} doesn't stand on the ground at {x}", pad.x);
            }
        }
        // no pad moves quicker than a person can follow
        assert!(pad.every == 0 || (pad.dx.abs() + pad.dy.abs()) * 6_283 / pad.every < 50, "{name}: the pad at {} is too quick", pad.x);
        assert!(pad.half >= 40, "{name}: no room on the pad at {}", pad.x);
    }
    for drop in &part.drops {
        // it leaves the way open longer than it takes to fly through
        let busy = SHAKE_MS + isqrt(2 * (drop.top - drop.bottom) * 1_000_000 / ROCK_PULL);
        assert!(drop.every - busy > 2_000, "{name}: the rock at {} leaves no time", drop.x);
    }
}

fn isqrt(n: i64) -> i64 {
    (n as f64).sqrt() as i64
}

#[test]
fn the_levels_are_well_made() {
    assert_eq!(LEVELS, 50);
    for n in 1..=50 {
        let p = level(n);
        let part = p.part.as_ref().unwrap();
        well_made(part, &format!("level {n}"));
        assert_eq!(part.pads.iter().filter(|pad| pad.kind == GOAL).count(), 1, "level {n}");
        assert!(part.gates.iter().all(|gate| gate.every > 0) || part.pads.iter().any(|pad| pad.kind == BUTTON), "level {n}: nothing opens its gate");
        let [three, two] = p.stars.unwrap();
        assert!(0 < three && three < two, "level {n}");
        // the seed is not read, and no two levels are the same
        assert_eq!(json!(make(json!({"level": n}), 99).part), json!(p.part));
        assert!(n == 1 || json!(level(n - 1).part) != json!(p.part));
    }
}

/// The computer wins every level with its three stars and no ship lost, and the log of it ends the same way again.
#[test]
fn every_level_is_won() {
    for n in 1..=50 {
        let p = level(n);
        let solved = ok("solve", json!({"puzzle": p}));
        let result = &solved["result"];
        assert_eq!(result["ended"], "clear", "level {n}: {result}");
        assert!(result["used"].as_i64().unwrap() <= p.stars.unwrap()[0], "level {n}: {result}");
        let checked = ok("check", json!({"puzzle": p, "taps": solved["taps"]}));
        assert_eq!(&checked["result"], result, "level {n}");
        assert_eq!(checked["state"]["game"]["lives"], 3, "level {n}");
        assert_eq!(checked["bad_log"], Value::Null);
    }
}

/// The endless world goes on for ever with every part well made and joined to the one before; the computer flies far into it.
#[test]
fn the_endless_world_can_be_flown() {
    for seed in 1..=4 {
        let p = make(json!({}), seed);
        let mut last: Option<Part> = None;
        let run = fly(&p, 400, |run| {
            let newest = run.game.parts.last().unwrap();
            if last.as_ref().is_none_or(|l| l.n < newest.n) {
                well_made(newest, &format!("seed {seed}, part {}", newest.n));
                if let Some(l) = last.as_ref().filter(|l| l.n + 1 == newest.n) {
                    assert_eq!(l.ground.last(), newest.ground.first(), "seed {seed}, part {}", newest.n);
                }
                last = Some(newest.clone());
            }
        });
        assert!(run.game.landed >= 15, "seed {seed}: {} landings, {:?}", run.game.landed, run.ended);
        assert!(run.game.parts.len() < 8, "the parts behind are let go");
    }
}

/// A play left and taken up again goes on as if it had never stopped.
#[test]
fn a_kept_play_goes_on() {
    let p = make(json!({}), 4);
    let half = fly(&p, 30, |_| {});
    let mut run: Run<State> = serde_json::from_value(json!(half)).unwrap();
    let mut whole = half;
    for _ in 0..1_000 {
        pass(&p, &mut whole);
        pass(&p, &mut run);
    }
    assert_eq!(json!(whole), json!(run));
}

#[test]
fn a_landing_is_soft_rough_or_a_crash() {
    let p = world(|_| {});
    let end = |v: [i64; 2], turn: i64| {
        let mut run = aloft(&p, [500, STANDS + 2], v, turn);
        wait(&p, &mut run, 1_200);
        (run.game.lives, run.game.soft, run.game.used)
    };
    assert_eq!(end([0, -30], 0), (3, true, 0));
    assert_eq!(end([0, -80], 0), (3, false, 10), "a rough one costs 10");
    for (v, turn) in [([0, -140], 0), ([90, -30], 0), ([0, -30], 40)] {
        let (lives, _, used) = end(v, turn);
        assert_eq!((lives, used), (2, 50), "{v:?} {turn}");
    }
}

#[test]
fn off_a_pad_it_crashes_and_a_slow_touch_of_a_wall_bumps() {
    let p = world(|part| {
        part.roof = vec![[0, 900], [600, 900], [640, 500], [1_000, 500]];
        part.rocks = vec![vec![[300, 200], [340, 200], [340, 700], [300, 700]]];
    });
    let mut run = aloft(&p, [250, 160], [0, -20], 0);
    wait(&p, &mut run, 1_500);
    assert_eq!(run.game.lives, 2, "the ground beside a pad");
    for (at, v) in [([260, 600], [50, 0]), ([800, 470], [0, 50])] {
        let mut run = aloft(&p, at, v, 0);
        wait(&p, &mut run, 600);
        assert_eq!((run.game.lives, run.game.bump_ms > 0), (3, true), "a slow touch at {at:?}");
        assert!(run.game.vx * v[0] + run.game.vy * v[1] < 0, "it goes back");
    }
    let mut run = aloft(&p, [240, 600], [120, 0], 0);
    wait(&p, &mut run, 600);
    assert_eq!(run.game.lives, 2, "a wall met fast");
}

#[test]
fn it_waits_for_the_first_key_and_a_held_engine_lets_it_land() {
    let p = level(1);
    let mut run = begin::<G>(&p);
    run_to::<G>(&p, &mut run, 20_000);
    assert!(run.game.asleep && run.game.vy == 0, "nothing falls before a key");
    hold(&p, &mut run, ENGINE);
    assert!(!run.game.asleep);
    // the engine still held at the touchdown does nothing until it is let go
    let p = world(|_| {});
    let mut run = aloft(&p, [100, STANDS + 3], [0, -40], 0);
    hold(&p, &mut run, ENGINE);
    wait(&p, &mut run, 400);
    assert_eq!((run.game.on, run.game.burns), (0, false));
    hold(&p, &mut run, 0);
    hold(&p, &mut run, ENGINE);
    wait(&p, &mut run, 300);
    assert!(run.game.on < 0 && run.game.vy > 0);
}

#[test]
fn let_go_it_stands_up_and_held_it_never_rolls_over() {
    let p = world(|_| {});
    let mut run = aloft(&p, [500, 800], [0, 0], 0);
    hold(&p, &mut run, RIGHT);
    wait(&p, &mut run, 1_000);
    assert_eq!(run.game.turn, LEAN);
    hold(&p, &mut run, 0);
    wait(&p, &mut run, 2_000);
    assert!(run.game.turn.abs() < 6_000, "{}", run.game.turn);
    hold(&p, &mut run, LEFT);
    wait(&p, &mut run, 200);
    assert!(run.game.turn < 0);
}

#[test]
fn ice_lets_the_ship_slide() {
    let slid = |ice: i64| {
        let p = world(|part| part.pads[1].ice = ice);
        let mut run = aloft(&p, [470, STANDS + 2], [45, -20], 0);
        wait(&p, &mut run, 500);
        run.game.x / FINE - 470
    };
    assert!(slid(1) > 15 && slid(0) < 9, "{} {}", slid(1), slid(0));
}

#[test]
fn the_flag_waits_for_the_friends() {
    let p = world(|part| part.pads.push(Pad { x: 800, y: 100 + PAD_UP, half: 60, kind: FRIEND, ..Pad::default() }));
    let mut run = aloft(&p, [500, STANDS + 2], [0, -20], 0);
    wait(&p, &mut run, 3_000);
    assert!(!run.game.won && run.ended.is_none(), "the friend still waits");
    let p_at = |run: &mut Run<State>, x: i64| {
        let g = &mut run.game;
        (g.x, g.y, g.vy, g.on, g.rest) = (x * FINE, (STANDS + 2) * FINE, -20_000, -1, 0);
    };
    p_at(&mut run, 800);
    wait(&p, &mut run, 1_000);
    assert_eq!(run.game.aboard, [2]);
    p_at(&mut run, 500);
    wait(&p, &mut run, 3_000);
    assert_eq!(run.ended.as_deref(), Some("clear"));
}

#[test]
fn the_button_opens_the_gate() {
    let p = world(|part| {
        part.pads.push(Pad { x: 800, y: 100 + PAD_UP, half: 60, kind: BUTTON, ..Pad::default() });
        part.gates.push(Gate { x: 300, y: 100, w: 30, h: 400, every: 0, phase: 0 });
    });
    let through = |run: &mut Run<State>| {
        let g = &mut run.game;
        (g.x, g.y, g.vx, g.vy, g.on, g.lives) = (240 * FINE, 300 * FINE, 120_000, 20_000, -1, 3);
        wait(&p, run, 900);
        run.game.lives == 3 && run.game.x > 320 * FINE
    };
    assert!(!through(&mut aloft(&p, [500, 800], [0, 0], 0)), "shut");
    let mut run = aloft(&p, [800, STANDS + 2], [0, -20], 0);
    wait(&p, &mut run, 2_000);
    assert!(run.game.open_ms > 0 && through(&mut run), "open");
}

#[test]
fn a_gate_of_its_own_opens_and_shuts_in_turn() {
    let gate = Gate { x: 300, y: 100, w: 30, h: 400, every: 8_000, phase: 0 };
    assert_eq!([0, 3_900, 5_000, 7_200, 7_990].map(|ms| gate_open(&gate, -1, ms) / 100), [0, 0, 10, 10, 0]);
}

#[test]
fn a_falling_rock_breaks_the_ship_after_its_warning() {
    let drop = Drop { x: 300, top: 800, bottom: 100, every: 6_000, phase: 0 };
    assert!(rock_at(&drop, SHAKE_MS - 5).is_none() && rock_at(&drop, SHAKE_MS + 100).is_some() && rock_at(&drop, 5_900).is_none());
    let p = world(|part| part.drops.push(drop.clone()));
    let mut run = aloft(&p, [300, 700], [0, 0], 0);
    wait(&p, &mut run, SHAKE_MS);
    assert_eq!(run.game.lives, 3, "it only shakes");
    run.game.vy = 0;
    wait(&p, &mut run, 2_000);
    assert_eq!(run.game.lives, 2);
}

#[test]
fn the_wind_and_the_fans_push() {
    let drift = |change: fn(&mut Part)| {
        let p = world(change);
        let mut run = aloft(&p, [500, 700], [0, 0], 0);
        wait(&p, &mut run, 800);
        (run.game.vx, run.game.vy)
    };
    let still = drift(|_| {});
    assert!(drift(|part| part.wind = -20).0 < still.0 - 10_000);
    let fan = |part: &mut Part| part.fans.push(Fan { x: 500, y: 100, w: 100, h: 750, ax: 0, ay: 60 });
    assert!(drift(fan).1 > still.1 + 40_000);
}

#[test]
fn a_moving_pad_carries_the_ship() {
    let p = world(|part| part.pads.push(Pad { x: 750, y: 300, half: 60, kind: PLAIN, dx: 100, every: 14_000, ..Pad::default() }));
    let at = |run: &Run<State>| pad_at(&p.part.as_ref().unwrap().pads[2], run.ms()).0;
    let mut run = aloft(&p, [750, 300 + FOOT + 2], [45, -20], 0);
    wait(&p, &mut run, 800);
    let off = run.game.x / 1_000 - at(&run);
    wait(&p, &mut run, 5_000);
    assert_eq!(run.game.on, 2);
    assert!((run.game.x / 1_000 - at(&run) - off).abs() < 100);
}

#[test]
fn fuel_burns_and_comes_back() {
    let p = world(|part| {
        part.cans = vec![[500, 600]];
        part.pads.push(Pad { x: 800, y: 100 + PAD_UP, half: 60, kind: FUEL, ..Pad::default() });
    });
    let mut run = aloft(&p, [300, 600], [0, 0], 0);
    hold(&p, &mut run, ENGINE);
    wait(&p, &mut run, 1_000);
    assert_eq!((run.game.fuel, run.game.used), (1_800, 10));
    hold(&p, &mut run, 0);
    (run.game.x, run.game.y, run.game.fuel) = (500 * FINE, 600 * FINE, 100);
    wait(&p, &mut run, 50);
    assert_eq!((run.game.fuel, run.game.cans.len()), (1_000, 1), "the can");
    let mut run = aloft(&p, [800, STANDS + 2], [0, -20], 0);
    run.game.fuel = 10;
    wait(&p, &mut run, 1_000);
    assert_eq!(run.game.fuel, p.tank, "the pad");
}

#[test]
fn with_no_fuel_on_a_pad_the_ship_is_lost_and_the_last_ends_it() {
    let p = world(|_| {});
    let mut run = begin::<G>(&p);
    run.game.fuel = 0;
    wait(&p, &mut run, READY_MS + 2_000);
    assert_eq!((run.game.lives, run.game.fuel, run.game.used), (2, p.tank, 50));
    (run.game.fuel, run.game.lives) = (0, 1);
    wait(&p, &mut run, 2_000);
    assert_eq!(run.ended.as_deref(), Some("out"));
}

/// The endless game's points: the smaller the pad the more, 10 more for a soft landing, and five of those in a row give a ship back.
#[test]
fn small_pads_and_soft_landings_give_more() {
    let pad = |half: i64| Pad { half, ..Pad::default() };
    assert_eq!([80, 50, 40].map(|half| worth(&pad(half))), [10, 20, 30]);
    let p = make(json!({}), 3);
    let mut run = begin::<G>(&p);
    run.game.lives = 2;
    let run = {
        while run.game.landed < 5 && run.ended.is_none() {
            let ms = run.ms();
            if ms > 0 {
                if let Some(keys) = G::bot(&p, &run.game, ms) {
                    hold(&p, &mut run, keys);
                }
            }
            pass(&p, &mut run);
        }
        run
    };
    assert_eq!((run.game.streak, run.game.lives, run.game.saved), (5, 3, 1));
    assert!(run.game.points >= 100);
}

/// A player: how late he sees (ms), how often he changes his fingers (ms), and how often (%) he misses a change.
struct Hand {
    late: i64,
    every: i64,
    slip: u64,
}
const GOOD: Hand = Hand { late: 100, every: 60, slip: 0 };
const AVERAGE: Hand = Hand { late: 180, every: 120, slip: 8 };
const SLOPPY: Hand = Hand { late: 260, every: 200, slip: 22 };

/// The computer's keys through such a player's hands: what it would do with what he saw a moment ago, carried on by its speed.
fn played(p: &Puzzle, hand: &Hand, seed: u64, most_s: i64) -> State {
    let mut run = begin::<G>(p);
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut past = VecDeque::new();
    while run.ended.is_none() && run.ms() < most_s * 1_000 {
        let ms = run.ms();
        past.push_back(run.game.clone());
        if past.len() as i64 > hand.late / TICK_MS {
            past.pop_front();
        }
        if ms > 0 && ms % hand.every == 0 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            if rng % 100 >= hand.slip {
                let mut seen = past[0].clone();
                if seen.on < 0 && run.game.on < 0 {
                    (seen.x, seen.y) = (seen.x + seen.vx * hand.late, seen.y + seen.vy * hand.late);
                    (seen.turn, seen.spin) = (run.game.turn, run.game.spin);
                }
                seen.keys = run.game.keys;
                let keys = pilot::keys(p, &seen, ms);
                if keys != run.game.keys {
                    hold(p, &mut run, keys);
                }
            }
        }
        pass(p, &mut run);
    }
    run.game
}

#[test]
#[ignore]
fn the_numbers() {
    println!("level  tank  stars     computer | average: won 3star 2star ships | sloppy: won 2star ships");
    for n in 1..=50 {
        let p = level(n);
        let [three, two] = p.stars.unwrap();
        let runs = |hand: &Hand| (1..=4).map(|seed| played(&p, hand, seed * 7 + n as u64, 150)).collect::<Vec<_>>();
        let pct = |list: &[State], most: i64| list.iter().filter(|g| g.won && g.used <= most).count() * 100 / list.len();
        let ships = |list: &[State]| list.iter().map(|g| 3 - g.lives).sum::<i64>() as f64 / list.len() as f64;
        let (a, b) = (runs(&AVERAGE), runs(&SLOPPY));
        println!(
            "{n:5} {:5}  {three:3}/{two:3} {:8}  | {:10}% {:4}% {:4}% {:5.1} | {:10}% {:4}% {:5.1}",
            p.tank / 20,
            fly(&p, 150, |_| {}).game.used,
            pct(&a, 9_999),
            pct(&a, three),
            pct(&a, two),
            ships(&a),
            pct(&b, 9_999),
            pct(&b, two),
            ships(&b)
        );
    }
}

/// How far a good, an average and a sloppy player get in the endless game.
#[test]
#[ignore]
fn how_far() {
    for (name, hand) in [("good", GOOD), ("average", AVERAGE), ("sloppy", SLOPPY)] {
        let mut ends: Vec<(i64, i64)> = (1..=8).map(|seed| played(&make(json!({}), seed), &hand, seed + 40, 1_200)).map(|g| (g.landed, g.points)).collect();
        ends.sort();
        println!("{name}: landings and points {ends:?}");
    }
}

/// The computer's flights, for the maps and the plays on a page (puzzle-data/browser-tests/soft_landing): each level's puzzle, log and
/// line, and one of the endless game first.
#[test]
#[ignore]
fn dump() {
    let all: Vec<Value> = (0..=50)
        .map(|n| {
            let p = if n == 0 { make(json!({"play_s": 80}), 7) } else { level(n) };
            let mut trace = vec![];
            let run = fly(&p, 150, |run| {
                if run.tick % 20 == 0 {
                    trace.push([run.game.x / FINE, run.game.y / FINE]);
                }
            });
            json!({"puzzle": p, "taps": ok("solve", json!({"puzzle": p}))["taps"], "trace": trace, "ended": run.ended, "used": run.game.used})
        })
        .collect();
    std::fs::write("/tmp/sl_dump.json", json!(all).to_string()).unwrap();
    // the endless game in the air over every third part, far past what a log holds
    let mut moments = vec![];
    fly(&make(json!({}), 3), 900, |run| {
        let part = run.game.parts.iter().find(|part| (part.x0..part.x0 + part.wide).contains(&(run.game.x / FINE)));
        if run.game.on < 0 && run.game.wait == 0 && part.is_some_and(|part| part.n > 3 * moments.len() as i64 && run.game.x / FINE > part.x0 + 260) {
            moments.push(json!(run));
        }
    });
    std::fs::write("/tmp/sl_moments.json", json!(moments).to_string()).unwrap();
}
