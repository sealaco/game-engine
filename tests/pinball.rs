//! Pinball (src/pinball.rs): the ball stays on the table whatever is done, never sinks into a wall or a flipper, never
//! rests for long, and the same inputs always end the same way.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, Run, TICK_MS, begin, input_at, replay, run_to, solve};
use game_engine::pinball::{BALL, Pinball, Puzzle, State, W, clearance};
use serde_json::json;

/// A small random generator for the tests' inputs.
struct Rng(u64);

impl Rng {
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + ((self.0 >> 33) % (hi - lo + 1) as u64) as i64
    }
}

fn puzzle(seed: u64) -> Puzzle {
    Pinball::make(seed, &Default::default())
}

fn at(run: &Run<State>) -> (i64, i64) {
    (run.game.ball.x / 65_536, run.game.ball.y / 65_536)
}

/// A pull of the plunger as long as `ticks`, then let go; the play on for `after` ms.
fn plunge(p: &Puzzle, ticks: i64, after: i64) -> Run<State> {
    let mut run = begin::<Pinball>(p);
    input_at::<Pinball>(p, &mut run, 0, 1_005);
    input_at::<Pinball>(p, &mut run, 1, 1_010);
    run_to::<Pinball>(p, &mut run, 1_010 + ticks * TICK_MS);
    input_at::<Pinball>(p, &mut run, 0, 1_010 + ticks * TICK_MS);
    run_to::<Pinball>(p, &mut run, 1_010 + ticks * TICK_MS + after);
    run
}

#[test]
fn a_full_pull_puts_the_ball_in_play_and_a_short_one_brings_it_back() {
    for seed in 1..4 {
        let p = puzzle(seed);
        let mut top = i64::MAX;
        let mut run = begin::<Pinball>(&p);
        input_at::<Pinball>(&p, &mut run, 1, 1_010);
        run_to::<Pinball>(&p, &mut run, 2_000);
        input_at::<Pinball>(&p, &mut run, 0, 2_000);
        for ms in (2_005..9_000).step_by(5) {
            run_to::<Pinball>(&p, &mut run, ms);
            top = top.min(at(&run).1);
        }
        println!("seed {seed}: full pull, the ball reached y {top}, now at {:?}, {} points", at(&run), run.game.points);
        assert!(top < 400, "seed {seed}: it never got to the top");
        assert!(at(&run).0 < 915 || run.game.plunger, "seed {seed}: it stays in the lane");
        // a tap: the ball comes back to the plunger and waits
        let run = plunge(&p, 1, 8_000);
        assert!(run.game.plunger, "a tap: the ball is back on the plunger at {:?}", at(&run));
        assert_eq!(run.game.balls, 3, "a tap that fell back costs no ball");
    }
}

/// Inputs at random, for minutes: the ball is on the table all the time, at no more than its radius into anything, and
/// never moves faster than allowed.
#[test]
fn nothing_the_player_does_puts_the_ball_through_a_wall() {
    for seed in 1..9 {
        let p = puzzle(seed);
        let mut rng = Rng(seed * 77);
        let mut run = begin::<Pinball>(&p);
        let mut ms = 1_000;
        let mut deepest = 0;
        let mut balls = p.balls;
        while run.ended.is_none() && ms < 900_000 {
            let mask = rng.between(0, 3);
            input_at::<Pinball>(&p, &mut run, mask, ms + 5);
            let next = ms + rng.between(20, 400);
            while ms < next && run.ended.is_none() {
                ms += TICK_MS;
                run_to::<Pinball>(&p, &mut run, ms);
                let (x, y) = at(&run);
                if !run.game.plunger {
                    assert!((-60..W + 60).contains(&x) && y > -80, "seed {seed}: the ball is off the table at {x},{y}");
                    // a ball that drained is a new one next tick
                    if y < 1_900 {
                        let clear = clearance(&p, &run.game);
                        deepest = deepest.min(clear);
                        assert!(clear > -BALL / 2, "seed {seed}: the ball is {clear} units into something at {x},{y}");
                    }
                }
                assert!(run.game.ball.vx.abs() < 20_000_000 && run.game.ball.vy.abs() < 20_000_000);
                assert!(run.game.still <= 500, "seed {seed}: the ball sat still for {} ticks", run.game.still);
                balls = balls.min(run.game.balls);
            }
        }
        println!("seed {seed}: {} s, {} points, {} kicks, deepest {deepest}, balls {balls}", ms / 1_000, run.game.points, run.game.kicks);
    }
}

#[test]
fn the_flippers_hold_the_ball_and_a_ball_left_alone_is_kicked() {
    // both flippers held up the whole play: nothing is ever stuck for long
    let p = puzzle(3);
    let mut run = begin::<Pinball>(&p);
    input_at::<Pinball>(&p, &mut run, 1, 1_010);
    run_to::<Pinball>(&p, &mut run, 2_000);
    input_at::<Pinball>(&p, &mut run, 0, 2_000);
    let mut longest = 0;
    for ms in (2_005..600_000).step_by(5) {
        if run.ended.is_some() {
            break;
        }
        if ms == 12_000 {
            input_at::<Pinball>(&p, &mut run, 3, ms);
        }
        run_to::<Pinball>(&p, &mut run, ms);
        longest = longest.max(run.game.still);
    }
    println!("flippers up: {} kicks, longest rest {longest} ticks, ended {:?}", run.game.kicks, run.ended);
    assert!(longest <= 500);
}

#[test]
fn the_computers_play_scores_and_replays_to_the_same_end() {
    for seed in 1..4 {
        let p = Pinball::make(seed, &serde_json::from_value(json!({"play_s": 600})).unwrap());
        let solved = solve::<Pinball>(&p);
        assert_eq!(solved, solve::<Pinball>(&p), "seed {seed}: the same play twice differs");
        println!("seed {seed}: {} taps {}", solved["taps"].as_array().unwrap().len(), solved["result"]);
        assert!(solved["result"]["points"].as_i64().unwrap() > 1_000, "the computer's play scores nothing");
        // the log it made, played again by the server, gives the same game
        let taps = solved["taps"].as_array().unwrap();
        let (run, bad) = replay::<Pinball>(&p, Some(taps), None);
        assert_eq!(bad, None);
        assert_eq!(json!(run.game.points), solved["result"]["points"], "seed {seed}: the log replays to another score");
    }
}

#[test]
fn the_last_ball_lost_ends_the_game() {
    // one ball, the computer playing it: when it drains for good the game is over
    let p = Pinball::make(5, &serde_json::from_value(json!({"balls": 1, "play_s": 1_200})).unwrap());
    let solved = solve::<Pinball>(&p);
    println!("one ball: {}", solved["result"]);
    assert_eq!(solved["result"]["ended"], "out");
    assert_eq!(solved["result"]["balls"], 0);
}

/// A flipper sends the ball by its own movement: the further out along it the ball is hit, the faster it goes, and the
/// place it is hit at turns its way.
#[test]
fn where_the_flipper_hits_the_ball_decides_how_it_goes() {
    use game_engine::pinball::{FLIPPER_LEN, FLIPPERS};
    let p = puzzle(2);
    let mut leaving = Vec::new();
    for along in [30, 70, 110, 140] {
        let mut run = begin::<Pinball>(&p);
        // the ball laid on the resting left flipper, `along` units from its pivot
        let (c, s) = (cos28(), sin28());
        let [px, py] = FLIPPERS[0];
        run.game.plunger = false;
        run.game.ball.x = (px * 65_536) + along * c * 65_536 / 1_000 + 0;
        run.game.ball.y = (py * 65_536) + along * s * 65_536 / 1_000 - 56 * 65_536;
        run.game.ball.vx = 0;
        run.game.ball.vy = 0;
        let ms0 = 1_000;
        // let it settle onto the flipper, then flip
        run_to::<Pinball>(&p, &mut run, ms0 + 5);
        input_at::<Pinball>(&p, &mut run, 1, ms0 + 10);
        let start = at(&run);
        run_to::<Pinball>(&p, &mut run, ms0 + 10 + 40);
        // units a second
        let (vx, vy) = (run.game.ball.vx * 1_600 / 65_536, run.game.ball.vy * 1_600 / 65_536);
        println!("hit {along} of {FLIPPER_LEN} out (ball at {start:?}): leaves at {vx},{vy} a step, now {:?}", at(&run));
        leaving.push((vx, vy));
    }
    let speed = |v: (i64, i64)| v.0 * v.0 + v.1 * v.1;
    assert!(speed(leaving[3]) > speed(leaving[0]) * 3 / 2, "the tip is not faster than the root: {leaving:?}");
    assert!(leaving.iter().any(|v| (v.0 - leaving[0].0).abs() > 150), "the ball goes the same way wherever it is hit: {leaving:?}");
}

fn cos28() -> i64 {
    883
}

fn sin28() -> i64 {
    469
}

/// Draws the table and the computer's first 40 s of play to /tmp/pinball.svg (`PINBALL_SVG=1`): to look at.
#[test]
fn draw_the_table() {
    if std::env::var("PINBALL_SVG").is_err() {
        return;
    }
    let p = puzzle(1);
    let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} {}' width='500' height='950'><rect width='100%' height='100%' fill='#222'/>", p.w, p.h);
    let line = |a: [i64; 4], w: i64, c: &str| format!("<line x1='{}' y1='{}' x2='{}' y2='{}' stroke='{c}' stroke-width='{w}' stroke-linecap='round'/>", a[0], a[1], a[2], a[3]);
    for w in &p.walls {
        svg += &line(*w, 4, "#ccc");
    }
    for w in &p.gates {
        svg += &line(*w, 4, "#8f8");
    }
    for w in &p.slings {
        svg += &line(*w, 18, "#f55");
    }
    for w in &p.bricks {
        svg += &line(*w, 30, "#c83");
    }
    for b in p.bumpers.iter().chain(&p.rollovers) {
        svg += &format!("<circle cx='{}' cy='{}' r='{}' fill='#59f' opacity='.7'/>", b[0], b[1], b[2]);
    }
    let mut run = begin::<Pinball>(&p);
    let mut path = String::new();
    let mut ms = 1_000;
    while run.ended.is_none() && ms < 40_000 {
        if let Some(v) = Pinball::bot(&p, &run.game, ms) {
            input_at::<Pinball>(&p, &mut run, v, ms);
        }
        ms += TICK_MS;
        run_to::<Pinball>(&p, &mut run, ms);
        if ms % 15 == 0 {
            let (x, y) = at(&run);
            path += &format!("{x},{y} ");
        }
    }
    svg += &format!("<polyline points='{path}' fill='none' stroke='#ff0' stroke-width='3' opacity='.8'/>");
    for side in 0..2 {
        let [px, py] = game_engine::pinball::FLIPPERS[side];
        svg += &format!("<circle cx='{px}' cy='{py}' r='26' fill='#fff'/>");
    }
    std::fs::write("/tmp/pinball.svg", svg + "</svg>").unwrap();
}

/// The ball's way after a full pull, every 40 ms (`PINBALL_TRACE=1`): to look at.
#[test]
fn trace_a_launch() {
    if std::env::var("PINBALL_TRACE").is_err() {
        return;
    }
    let p = puzzle(1);
    let mut run = begin::<Pinball>(&p);
    input_at::<Pinball>(&p, &mut run, 1, 1_010);
    run_to::<Pinball>(&p, &mut run, 2_000);
    input_at::<Pinball>(&p, &mut run, 0, 2_000);
    for ms in (2_005..6_000).step_by(5) {
        run_to::<Pinball>(&p, &mut run, ms);
        if ms % 40 == 0 {
            println!("{ms}: {:?} v {},{} plunger {}", at(&run), run.game.ball.vx / 65_536, run.game.ball.vy / 65_536, run.game.plunger);
        }
    }
}
