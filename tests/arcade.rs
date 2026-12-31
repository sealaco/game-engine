//! The arcade games (src/arcade.rs): a phone's play, frame by frame, and the server's replay of its
//! log end in the very same state; the computer's play (`solve`) replays to its own result and plays
//! each game well; the server's clock caps a log; and each game's own rules.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

const GAMES: [&str; 19] = [
    "tower_stack",
    "knife_throw",
    "times_up",
    "snake",
    "brick_breaker",
    "zig_zag",
    "lane_rush",
    "rope_jump",
    "piano",
    "ninja_chop",
    "ramp_roll",
    "magnet_mess",
    "keep_up",
    "tilt_lab",
    "sword_balance",
    "trampbox",
    "rhythm",
    "slot_sprint",
    "jumpy",
];

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn fails(fn_name: &str, args: Value) -> bool {
    call(&json!({"fn": fn_name, "args": args}).to_string()).contains("\"error\"")
}

fn make(game: &str, seed: u64) -> Value {
    ok(&format!("{game}.make"), json!({"seed": seed, "settings": {}}))
}

/// The tests' own dice (SplitMix64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

/// An input a player might make, and how often (in % of frames).
fn input(game: &str, dice: &mut Dice) -> Option<i64> {
    let (chance, values) = match game {
        "snake" => (8, 4),
        "brick_breaker" => (30, 251),
        "zig_zag" => (4, 1),
        "ramp_roll" => (30, 1_000),
        "sword_balance" | "trampbox" => (30, 1_000),
        // a place in the field (10,000 × 12,000 units), already as x + y * 10,000
        "magnet_mess" => (30, 10_000 * 12_000),
        "lane_rush" => (8, 2),
        "piano" => (6, 1_000 * 1_600),
        "ninja_chop" => (20, 1_000 * 1_600),
        "keep_up" => (10, 1_000 * 1_600),
        // a tilt: tx and ty each -100 to 100
        "tilt_lab" => (30, 201 * 201),
        "rhythm" => (3, 1_000 * 1_600),
        // the finger down (1) or up (0); none, left or right
        "slot_sprint" => (8, 2),
        "jumpy" => (8, 3),
        _ => (3, 1),
    };
    (dice.below(100) < chance).then(|| {
        let mut value = dice.below(values) as i64;
        if game == "piano" || game == "ninja_chop" || game == "rhythm" {
            // a place in the field (1,000 × 1,600 units), as x + y * 10,000
            value = value % 1_000 + value / 1_000 * 10_000;
        }
        if game == "keep_up" {
            // a tap in the field (1,000 × 1,600 units), as x + y * 10,000
            value = value % 1_000 + value / 1_000 * 10_000;
        }
        if game == "tilt_lab" {
            // the tilt as (tx + 100) + (ty + 100) * 1,000
            value = value % 201 + value / 201 * 1_000;
        }
        // Ninja Chop's strokes start with a negative point
        if game == "ninja_chop" && dice.below(4) == 0 { -value - 1 } else { value }
    })
}

/// A phone's play: a frame every 16 or 17 ms, inputs now and then, until the game ends or
/// `until_ms`; the log (ended where the phone stopped) and the last state.
fn play_like_a_phone(game: &str, puzzle: &Value, seed: u64, until_ms: i64) -> (Vec<Value>, Value) {
    let mut state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
    let (mut log, mut dice, mut t) = (Vec::new(), Dice(seed), 0);
    loop {
        let next = t + 16 + dice.below(2) as i64;
        if next > until_ms {
            // the phone stops here: the replay ends the game there
            log.push(json!({"t_ms": t, "cell": 1, "value": 0}));
            state["ended"] = json!("stopped");
            return (log, state);
        }
        t = next;
        let mv = input(game, &mut dice);
        let out = ok(
            &format!("{game}.move"),
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
        );
        state = out["state"].clone();
        if let Some(value) = mv {
            log.push(json!({"t_ms": t, "cell": 0, "value": value}));
        }
        if out["finished"] == true {
            return (log, state);
        }
    }
}

#[test]
fn a_phones_play_and_the_servers_replay_end_the_same() {
    for game in GAMES {
        for seed in 1..=3 {
            let puzzle = make(game, seed);
            for until in [7_000, 70_000] {
                let (log, state) = play_like_a_phone(game, &puzzle, seed * 31 + until as u64, until);
                let checked = ok(&format!("{game}.check"), json!({"puzzle": puzzle, "taps": log}));
                assert_eq!(checked["state"], state, "{game} seed {seed} until {until}");
                assert_eq!(checked["bad_log"], Value::Null);
                let facts = ok(&format!("{game}.result"), json!({"puzzle": puzzle, "state": state}));
                assert_eq!(checked["result"], facts);
            }
        }
    }
}

#[test]
fn the_computer_plays_each_game_well_and_its_log_replays_to_its_result() {
    for game in GAMES {
        for seed in 1..=4 {
            let puzzle = make(game, seed);
            let solved = ok(&format!("{game}.solve"), json!({"puzzle": puzzle}));
            let taps = solved["taps"].as_array().unwrap();
            assert!(taps.len() <= 1_500, "{game}: {} inputs", taps.len());
            let checked = ok(&format!("{game}.check"), json!({"puzzle": puzzle, "taps": taps}));
            assert_eq!(checked["result"], solved["result"], "{game} seed {seed}");
            let r = &solved["result"];
            println!("{game} seed {seed}: {r} ({} inputs)", taps.len());
            match game {
                "tower_stack" => assert!(r["floors"].as_i64().unwrap() >= 40, "{r}"),
                "knife_throw" => assert!(r["knives"].as_i64().unwrap() >= 50, "{r}"),
                "times_up" => assert!(r["offs"].as_array().unwrap().iter().all(|o| o == 0), "{r}"),
                "snake" => assert!(r["apples"].as_i64().unwrap() >= 30, "{r}"),
                "brick_breaker" => assert!(r["bricks"].as_i64().unwrap() >= 30, "{r}"),
                "zig_zag" => assert!(r["tiles"].as_i64().unwrap() >= 250, "{r}"),
                "ramp_roll" => assert!(r["metres"].as_i64().unwrap() >= 900, "{r}"),
                // held the whole minute, steady for nearly all of it
                "sword_balance" => assert!(r["tenths"].as_i64().unwrap() >= 590 && r["steady"].as_i64().unwrap() >= 52, "{r}"),
                "trampbox" => assert!(r["bounces"].as_i64().unwrap() >= 90, "{r}"),
                "magnet_mess" => assert!(r["nuts"].as_i64().unwrap() >= 17, "{r}"),
                "lane_rush" => assert!(r["metres"].as_i64().unwrap() >= 1_500, "{r}"),
                "rope_jump" => assert!(r["jumps"].as_i64().unwrap() >= 60, "{r}"),
                "piano" => assert!(r["tiles"].as_i64().unwrap() >= 60, "{r}"),
                "ninja_chop" => assert!(r["fruits"].as_i64().unwrap() >= 90, "{r}"),
                "keep_up" => assert!(r["kicks"].as_i64().unwrap() >= 45 && r["stars"].as_i64().unwrap() >= 30, "{r}"),
                // goals through the mazes with no hole, and a few gems on the way
                "tilt_lab" => assert!(r["goals"].as_i64().unwrap() >= 12 && r["falls"].as_i64().unwrap() == 0 && r["gems"].as_i64().unwrap() >= 3, "{r}"),
                "rhythm" => assert!(r["points"].as_i64().unwrap() >= 690, "{r}"),
                // the laps done with no crash and every bend clean (4 a lap at least), well inside the minute
                "slot_sprint" => {
                    assert_eq!((&r["laps"], &r["crashes"], &r["ended"]), (&json!(2), &json!(0), &json!("done")), "{r}");
                    assert!(r["finish_ms"].as_i64().unwrap() <= 22_000, "{r}");
                    assert!(r["clean"].as_i64().unwrap() >= 8, "{r}");
                }
                // metres climbed, springs used, and the coins on the way
                "jumpy" => assert!(r["height"].as_i64().unwrap() >= 140 && r["coins"].as_i64().unwrap() >= 25, "{r}"),
                _ => unreachable!(),
            }
            if game != "times_up" && game != "slot_sprint" {
                assert_eq!(r["ended"], "time", "{game} seed {seed}: {r}");
            }
        }
    }
}

#[test]
fn the_servers_clock_caps_a_log() {
    let puzzle = make("zig_zag", 5);
    let solved = ok("zig_zag.solve", json!({"puzzle": puzzle}));
    let whole = ok("zig_zag.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
    // 10 s on the server's clock: the inputs past 13 s are left out, the game ends there
    let capped = ok(
        "zig_zag.check",
        json!({"puzzle": puzzle, "taps": solved["taps"], "since_ms": 10_000}),
    );
    assert_eq!(capped["bad_log"], "clock");
    assert!(capped["result"]["tiles"].as_i64() < whole["result"]["tiles"].as_i64());
    assert!(capped["result"]["ms"].as_i64().unwrap() <= 13_000 - 1_000);
    // a log within the clock is no bad log; none sent: `no_log`, the game played with no input
    let fine = ok(
        "zig_zag.check",
        json!({"puzzle": puzzle, "taps": solved["taps"], "since_ms": 70_000}),
    );
    assert_eq!(fine["bad_log"], Value::Null);
    assert_eq!(fine["result"], whole["result"]);
    let none = ok("zig_zag.check", json!({"puzzle": puzzle}));
    assert_eq!(none["bad_log"], "no_log");
    assert_eq!(none["result"]["ended"], "fall");
}

#[test]
fn nothing_moves_while_get_ready_lasts_and_a_finished_game_takes_no_move() {
    let puzzle = make("snake", 2);
    let start = ok("snake.start", json!({"puzzle": puzzle}));
    let ready = ok(
        "snake.move",
        json!({"puzzle": puzzle, "state": start, "move": 0, "elapsed_ms": 1_000}),
    );
    assert_eq!(ready["state"]["game"]["body"], start["game"]["body"]);
    assert_eq!(ready["state"]["game"]["queue"], json!([]));
    // straight on, it meets the wall
    let ended = ok(
        "snake.move",
        json!({"puzzle": puzzle, "state": start, "move": null, "elapsed_ms": 60_000}),
    );
    assert_eq!(ended["finished"], true);
    assert_eq!(ended["state"]["ended"], "wall");
    let after = ok(
        "snake.move",
        json!({"puzzle": puzzle, "state": ended["state"], "move": 1, "elapsed_ms": 60_100}),
    );
    assert_eq!(after["error"]["code"], "game_finished");
}

#[test]
fn a_quick_snake_turns_the_moment_it_is_swiped() {
    let turned_by = |quick: bool| {
        let puzzle = ok("snake.make", json!({"seed": 1, "settings": {"quick": quick}}));
        let mut state = ok("snake.start", json!({"puzzle": puzzle}));
        let head = state["game"]["body"][0].as_i64().unwrap();
        // 20 ms into the play, long before the first step (150 ms): up
        for (value, at) in [(json!(0), 1_020), (Value::Null, 1_030)] {
            let step = json!({"puzzle": puzzle, "state": state, "move": value, "elapsed_ms": at});
            state = ok("snake.move", step)["state"].clone();
        }
        head - state["game"]["body"][0].as_i64().unwrap()
    };
    assert_eq!(turned_by(true), 15);
    assert_eq!(turned_by(false), 0);
    assert!(make("snake", 1).get("quick").is_none());
}

#[test]
fn the_calls_refuse_what_doesnt_fit() {
    let puzzle = make("snake", 1);
    let mut state = ok("snake.start", json!({"puzzle": puzzle}));
    state["game"]["body"] = json!([99_999]);
    assert!(fails("snake.move", json!({"puzzle": puzzle, "state": state, "move": 1, "elapsed_ms": 2_000})));
    assert!(fails("snake.check", json!({"puzzle": puzzle, "taps": 3})));
    assert!(fails("snake.make", json!({"settings": {}})));
    let start = ok("snake.start", json!({"puzzle": puzzle}));
    assert!(fails("snake.move", json!({"puzzle": puzzle, "state": start, "move": "up", "elapsed_ms": 2_000})));
    // settings out of range are held to what plays
    let wide = ok("snake.make", json!({"seed": 1, "settings": {"size": 500}}));
    assert_eq!(wide["size"], 30);
}

#[test]
fn each_day_is_its_own_and_the_same_seed_the_same_day() {
    for game in GAMES {
        assert_eq!(make(game, 7), make(game, 7));
        assert_ne!(make(game, 7), make(game, 8));
    }
}

/// A play of `inputs` (`(t_ms, value)`), its facts.
fn played(game: &str, puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok(&format!("{game}.check"), json!({"puzzle": puzzle, "taps": taps}))["result"].clone()
}

#[test]
fn tower_stack_cuts_what_hangs_over_and_a_miss_ends_it() {
    let puzzle = make("tower_stack", 3);
    let start = ok("tower_stack.start", json!({"puzzle": puzzle}));
    let base = start["game"]["floors"][0].clone();
    // the first tick the block is off the base by more than its width: a drop there misses
    let mut state = start.clone();
    let mut t = 1_000;
    loop {
        t += 5;
        state = ok("tower_stack.move", json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}))["state"].clone();
        let off = (state["game"]["block"]["x"].as_i64().unwrap() - base["x"].as_i64().unwrap()).abs();
        if off > base["w"].as_i64().unwrap() {
            break;
        }
    }
    let missed = played("tower_stack", &puzzle, &[(t, 0)], t + 100);
    assert_eq!(missed["ended"], "miss");
    assert_eq!(missed["floors"], 0);
    // a drop half over: the floor is what overlapped
    let mut state = start.clone();
    let mut t = 1_000;
    let mut dropped = None;
    while dropped.is_none() {
        t += 5;
        state = ok("tower_stack.move", json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": t}))["state"].clone();
        let off = (state["game"]["block"]["x"].as_i64().unwrap() - base["x"].as_i64().unwrap()).abs();
        if (100_000..200_000).contains(&off) {
            let out = ok("tower_stack.move", json!({"puzzle": puzzle, "state": state, "move": 0, "elapsed_ms": t}));
            dropped = Some((off, out["state"].clone()));
        }
    }
    let (off, after) = dropped.unwrap();
    let after = &after["game"];
    assert_eq!(after["floors"][1]["w"].as_i64().unwrap(), base["w"].as_i64().unwrap() - off);
    assert_eq!(after["cut"]["w"].as_i64().unwrap(), off);
    assert_eq!(after["block"]["w"], after["floors"][1]["w"]);
}

#[test]
fn knife_throw_two_knives_in_one_place_clash() {
    let puzzle = make("knife_throw", 4);
    // the first log spins steadily: two throws a full turn apart land in the same place
    let turn_ms = 360_000 / (puzzle["speed"].as_i64().unwrap() * 5) * 5;
    let r = played("knife_throw", &puzzle, &[(2_000, 0), (2_000 + turn_ms, 0)], 2_000 + turn_ms + 500);
    assert_eq!(r["ended"], "clash");
    assert_eq!(r["knives"], 1);
}

#[test]
fn times_up_a_tap_on_the_line_is_off_by_nothing_and_none_is_a_miss() {
    let puzzle = make("times_up", 2);
    let line = 1_000 + puzzle["lead_ms"].as_i64().unwrap() + puzzle["rounds"][0]["fill_ms"].as_i64().unwrap();
    let r = played("times_up", &puzzle, &[(line - 40, 0)], line + 500);
    assert_eq!(r["offs"], json!([-40]));
    let r = played("times_up", &puzzle, &[(1_000 + 100, 0)], line + 2_000);
    assert_eq!(r["offs"], json!([null]), "a tap before the bar starts is no tap");
}

#[test]
fn snake_ignores_a_turn_back_and_two_turns_wait_their_turn() {
    let puzzle = make("snake", 6);
    let start = ok("snake.start", json!({"puzzle": puzzle}));
    let at = |state: &Value, mv: Value, t: i64| {
        ok("snake.move", json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}))["state"].clone()
    };
    let s = at(&start, json!(3), 1_010); // left: back the way it goes
    assert_eq!(s["game"]["queue"], json!([]));
    let s = at(&s, json!(0), 1_015);
    let s = at(&s, json!(1), 1_020); // up, then right
    let s = at(&s, json!(2), 1_025); // a third: no room
    assert_eq!(s["game"]["queue"], json!([0, 1]));
}

#[test]
fn brick_breaker_untouched_loses_every_ball() {
    let puzzle = make("brick_breaker", 1);
    let r = played("brick_breaker", &puzzle, &[], 60_000);
    assert_eq!(r["ended"], "out");
    assert_eq!(r["lives"], 0);
}

#[test]
fn zig_zag_without_a_turn_falls_off_the_first_corner() {
    let puzzle = make("zig_zag", 9);
    let r = played("zig_zag", &puzzle, &[], 60_000);
    assert_eq!(r["ended"], "fall");
    assert_eq!(r["tiles"], 5);
}

#[test]
fn a_live_game_plays_as_the_moves_do_and_closes() {
    for game in GAMES {
        let puzzle = make(game, 11);
        let opened = ok(&format!("{game}.open"), json!({"puzzle": puzzle}));
        let mut live = opened["live"].clone();
        let mut state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
        assert_eq!(opened["state"], state);
        let (mut dice, mut t, mut steps) = (Dice(77), 0, 0);
        loop {
            steps += 1;
            // left and opened again from its state, it goes on as if it had not been
            if steps == 300 {
                ok("arcade.close", json!({"live": live}));
                let again = ok(&format!("{game}.open"), json!({"puzzle": puzzle, "state": state}));
                assert_eq!(again["state"], state);
                live = again["live"].clone();
            }
            t += 16 + dice.below(2) as i64;
            let mv = input(game, &mut dice);
            let by_moves = ok(
                &format!("{game}.move"),
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
            );
            let by_live = ok("arcade.step", json!({"live": live, "move": mv, "elapsed_ms": t}));
            assert_eq!(by_live["state"], by_moves["state"], "{game} at {t}");
            assert_eq!(by_live["finished"], by_moves["finished"]);
            state = by_moves["state"].clone();
            if by_moves["finished"] == true || t > 70_000 {
                break;
            }
        }
        ok("arcade.close", json!({"live": live}));
        assert!(fails("arcade.step", json!({"live": live, "elapsed_ms": t})));
    }
    // Opening too many closes the oldest (here, not in a test of its own: the live games are one list for all)
    let puzzle = make("zig_zag", 1);
    let first = ok("zig_zag.open", json!({"puzzle": puzzle}))["live"].clone();
    for _ in 0..16 {
        ok("zig_zag.open", json!({"puzzle": puzzle}));
    }
    assert!(fails("arcade.step", json!({"live": first, "elapsed_ms": 10})));
}
