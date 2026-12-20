//! Jumpy (src/jumpy.rs): the platforms laid from the seed, the bounce, the steering and the wrap,
//! the landing, the sliding and crumbling platforms, the fall, and the computer's climb. What every
//! arcade game shares (the replay, the clock, the live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use game_engine::jumpy::{Plat, plat_x};
use serde_json::{Value, json};

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("jumpy.make", json!({"seed": seed, "settings": settings}))
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("jumpy.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn played(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["result"].clone()
}

/// The engine's own puzzle with these platforms in place of its (the first, at the bottom, is the
/// whole field wide in the engine's: here it is whatever is given).
fn with_plats(plats: Value) -> Value {
    let mut puzzle = make(1, json!({}));
    puzzle["plats"] = plats;
    puzzle
}

fn plat_json(x: i64, y: i64, w: i64, kind: i64) -> Value {
    json!({"x": x, "y": y, "w": w, "kind": kind, "amp": 0, "speed": 0, "phase": 0})
}

#[test]
fn the_platforms_climb_in_order_with_a_level_always_in_reach_of_the_one_below() {
    let (mut sliding, mut crumbling) = (0, 0);
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        let plats = puzzle["plats"].as_array().unwrap();
        // the first is the whole field, so the start is safe
        assert_eq!(
            (
                int(&plats[0], "x"),
                int(&plats[0], "y"),
                int(&plats[0], "w"),
                int(&plats[0], "kind")
            ),
            (500, 0, 1_000, 0)
        );
        // in order of height, each no more than 300 above the last (a bounce goes 357 up), up past the
        // highest the play can reach and a screen more
        for pair in plats.windows(2) {
            let gap = int(&pair[1], "y") - int(&pair[0], "y");
            assert!((0..=300).contains(&gap), "seed {seed}: a gap of {gap}");
        }
        assert!(int(plats.last().unwrap(), "y") >= 60 * 400 + 2 * 1_600);
        for pl in &plats[1..] {
            let (x, y, w, kind) = (int(pl, "x"), int(pl, "y"), int(pl, "w"), int(pl, "kind"));
            assert!((110..=180).contains(&w), "seed {seed}: a platform {w} wide");
            assert!(
                x - w / 2 >= 0 && x + w / 2 <= 1_000,
                "seed {seed}: platform at {x}, {w} wide"
            );
            match kind {
                0 => assert_eq!(int(pl, "amp"), 0),
                1 => {
                    sliding += 1;
                    let (amp, speed, phase) = (int(pl, "amp"), int(pl, "speed"), int(pl, "phase"));
                    assert!(y >= 1_500, "seed {seed}: a sliding platform at {y}");
                    assert!(
                        amp >= 50 && x - amp >= w / 2 && x + amp <= 1_000 - w / 2,
                        "seed {seed}"
                    );
                    assert!((100..=500).contains(&speed) && (0..4 * amp).contains(&phase));
                }
                2 => {
                    crumbling += 1;
                    assert!(y >= 3_000, "seed {seed}: a crumbling platform at {y}");
                    assert_eq!(int(pl, "amp"), 0);
                }
                _ => panic!("seed {seed}: kind {kind}"),
            }
        }
    }
    assert!(
        sliding > 40 && crumbling > 40,
        "{sliding} sliding, {crumbling} crumbling in 40 seeds"
    );
}

#[test]
fn a_sliding_platform_goes_to_and_fro_within_its_reach() {
    // 100 either side of 500, 100 units a second: a turn takes 4 s, from the left end at the start
    let pl = Plat {
        x: 500,
        y: 100,
        w: 160,
        kind: 1,
        amp: 100,
        speed: 100,
        phase: 0,
    };
    let at = |ms| plat_x(&pl, ms);
    assert_eq!(
        [0, 1_000, 2_000, 3_000, 4_000].map(at),
        [400, 500, 600, 500, 400]
    );
    assert_eq!([500, 1_500, 2_500, 3_500].map(at), [450, 550, 550, 450]);
    // the phase starts it part of the way along
    let late = Plat {
        phase: 100,
        ..pl.clone()
    };
    assert_eq!(
        [0, 1_000, 2_000].map(|ms| plat_x(&late, ms)),
        [500, 600, 500]
    );
    // a still platform stays
    let still = Plat {
        amp: 0,
        speed: 300,
        ..pl
    };
    assert_eq!(
        [0, 777, 50_000].map(|ms| plat_x(&still, ms)),
        [500, 500, 500]
    );
}

#[test]
fn the_bounce_goes_357_units_up_and_a_hold_steers_the_player_and_it_wraps() {
    let puzzle = make(2, json!({}));
    // 120 ticks up from the first (the clock's 1,005): the speed is 1,200 down to 0, 357 units up
    let state = checked(&puzzle, &[], 1_600)["state"]["game"].clone();
    assert_eq!(
        (
            int(&state, "y"),
            int(&state, "vy"),
            int(&state, "best"),
            int(&state, "x")
        ),
        (357_000, 0, 357_000, 500_000)
    );
    assert_eq!(played(&puzzle, &[], 1_600)["height"], 3);
    // right: 2.5 units a tick (500 a second): 100 ticks, 250 units
    let state = checked(&puzzle, &[(1_005, 2)], 1_505)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "dir")), (750_000, 2));
    // let go and it stops where it is
    let state = checked(&puzzle, &[(1_005, 2), (1_105, 0)], 1_505)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "dir")), (550_000, 0));
    // off the left side it comes back on the right: 500 - 750 = -250
    let state = checked(&puzzle, &[(1_005, 1)], 2_505)["state"]["game"].clone();
    assert_eq!(int(&state, "x"), 750_000);
    // an input the game doesn't know changes nothing
    let state = checked(&puzzle, &[(1_005, 7), (1_100, -1)], 1_505)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "dir")), (500_000, 0));
}

#[test]
fn a_player_left_alone_bounces_on_the_spot_and_climbs_nowhere_much() {
    for seed in 1..=6 {
        let puzzle = make(seed, json!({}));
        let alone = checked(&puzzle, &[], 70_000);
        assert_eq!(alone["state"]["game"]["x"], 500_000, "seed {seed}");
        let r = &alone["result"];
        assert!(
            matches!(r["ended"].as_str(), Some("time" | "fall")),
            "seed {seed}: {r}"
        );
        assert!(int(r, "height") < 50, "seed {seed}: {r}");
    }
}

#[test]
fn it_lands_coming_down_and_bounces_again_and_a_crumbling_platform_goes_after_one_bounce() {
    let base = plat_json(500, 0, 1_000, 0);
    // a solid platform 150 up: landed on from above (the first descent lands at the 211th tick), the
    // next bounce goes 357 above it: 507 units, 5 metres, and it stays
    let solid = with_plats(json!([base, plat_json(500, 150, 200, 0)]));
    let state = checked(&solid, &[], 3_500)["state"].clone();
    assert_eq!(
        (int(&state["game"], "best"), state["game"]["gone"].clone()),
        (507_000, json!([]))
    );
    // a crumbling one bounces the player once too, and then it is gone: the next fall goes through it
    // to the first platform
    let crumbling = with_plats(json!([base, plat_json(500, 150, 200, 2)]));
    let state = checked(&crumbling, &[], 3_500)["state"].clone();
    assert_eq!(
        (int(&state["game"], "best"), state["game"]["gone"].clone()),
        (507_000, json!([1]))
    );
    // the height later: the player has come down through the gap to the first platform and goes up
    // again from it, no higher than the first bounce
    let later = checked(&crumbling, &[], 12_000)["state"].clone();
    assert_eq!(int(&later["game"], "best"), 507_000);
    assert!(int(&later["game"], "y") <= 507_000);
}

#[test]
fn a_platform_that_slides_is_landed_on_where_it_is_then() {
    let base = plat_json(500, 0, 1_000, 0);
    // 150 up, 100 units wide (85 either side of its middle counts, with the player's foot), sliding
    // 100 either side of 500 at 100 units a second. The player lands on it at about 1,055 ms into the
    // play: from the left end (400) it is at 505 then, and 100 units further on, at 595.
    let sliding = |phase| {
        let mut pl = plat_json(500, 150, 100, 1);
        pl["amp"] = json!(100);
        pl["speed"] = json!(100);
        pl["phase"] = json!(phase);
        with_plats(json!([base, pl]))
    };
    // the end of the clock, 340 ticks in: the bounce from the platform is at its top, the other from the
    // first platform not yet at its second landing
    let under = played(&sliding(0), &[], 2_700);
    assert_eq!(under["height"], 5, "{under}");
    let past = played(&sliding(100), &[], 2_700);
    assert_eq!(past["height"], 3, "{past}");
}

#[test]
fn a_player_with_nothing_to_land_on_falls_off_the_bottom() {
    // one platform, far to the side: it falls through the bottom of the screen 200 units under the start
    let puzzle = with_plats(json!([plat_json(100, 150, 100, 0)]));
    let r = played(&puzzle, &[], 20_000);
    assert_eq!(r["ended"], "fall", "{r}");
    assert_eq!(r["height"], 3);
    assert!((1_200..=1_500).contains(&int(&r, "ms")), "{r}");
}

#[test]
fn the_computer_climbs_the_whole_play_and_its_log_replays_to_the_same_end() {
    for seed in 1..=10 {
        let puzzle = make(seed, json!({}));
        let solved = ok("jumpy.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("jumpy.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "height") >= 60, "seed {seed}: {r}");
        assert!(taps.len() < 1_000, "seed {seed}: {} inputs", taps.len());
    }
}

#[test]
fn a_phones_frames_of_the_computers_climb_and_the_servers_replay_end_the_same() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let solved = ok("jumpy.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        // a frame every 16 or 17 ms: each input of the climb goes in at the first frame after its time
        // (a little late, so the player may miss a platform: the replay must say the same either way)
        let mut state = ok("jumpy.start", json!({"puzzle": puzzle}));
        let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
        loop {
            t += 16 + t / 16 % 2;
            let mv = taps
                .get(next)
                .filter(|tap| int(tap, "t_ms") <= t)
                .map(|tap| int(tap, "value"));
            next += usize::from(mv.is_some());
            let out = ok(
                "jumpy.move",
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
            );
            state = out["state"].clone();
            if let Some(value) = mv {
                log.push(json!({"t_ms": t, "cell": 0, "value": value}));
            }
            if out["finished"] == true {
                break;
            }
        }
        let back = ok("jumpy.check", json!({"puzzle": puzzle, "taps": log}));
        assert_eq!(back["state"], state, "seed {seed}");
        assert_eq!(back["bad_log"], Value::Null);
    }
}

#[test]
fn settings_out_of_range_are_held_to_what_plays() {
    let held = make(1, json!({"steer": 1, "play_s": 1}));
    assert_eq!((int(&held, "steer"), int(&held, "play_s")), (300, 10));
    // platforms enough for the play's length, at a climb of 400 a second at the most, and a screen more
    let last = |p: &Value| int(p["plats"].as_array().unwrap().last().unwrap(), "y");
    assert!(last(&held) >= 10 * 400 + 3_200 && last(&held) < 10 * 400 + 3_200 + 400);
    let long = make(1, json!({"steer": 5_000, "play_s": 999}));
    assert_eq!((int(&long, "steer"), int(&long, "play_s")), (900, 120));
    assert!(last(&long) >= 120 * 400 + 3_200);
}
