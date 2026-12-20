//! Jumpy (src/jumpy.rs): the platforms, springs and coins laid from the seed, the bounce, the steering
//! (its speeding up, its coasting and the wrap), the landing, the spring, the coins, the sliding and
//! crumbling platforms, the fall, and the computer's climb. What every arcade game shares (the replay,
//! the clock, the live calls) is in `arcade.rs`.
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

/// The engine's own puzzle with these platforms and no coins in place of its (the first, at the
/// bottom, is the whole field wide in the engine's: here it is whatever is given).
fn with_plats(plats: Value) -> Value {
    with_world(plats, json!([]))
}

fn with_world(plats: Value, coins: Value) -> Value {
    let mut puzzle = make(1, json!({}));
    puzzle["plats"] = plats;
    puzzle["coins"] = coins;
    puzzle
}

fn plat_json(x: i64, y: i64, w: i64, kind: i64) -> Value {
    json!({"x": x, "y": y, "w": w, "kind": kind, "amp": 0, "speed": 0, "phase": 0, "spring": null})
}

fn spring_json(x: i64, y: i64, w: i64, at: i64) -> Value {
    let mut pl = plat_json(x, y, w, 0);
    pl["spring"] = json!(at);
    pl
}

#[test]
fn the_platforms_climb_in_order_with_a_level_always_in_reach_of_the_one_below() {
    let (mut sliding, mut crumbling, mut springs, mut count) = (0, 0, 0, 0);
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
        assert!(int(plats.last().unwrap(), "y") >= 60 * 500 + 2 * 1_600);
        for pl in &plats[1..] {
            let (x, y, w, kind) = (int(pl, "x"), int(pl, "y"), int(pl, "w"), int(pl, "kind"));
            count += 1;
            // wide at first, narrower as they climb
            assert!(
                (w - (270 - y / 80).max(130)).abs() <= 1,
                "seed {seed}: a platform {w} wide at {y}"
            );
            assert!(
                x - w / 2 >= 0 && x + w / 2 <= 1_000,
                "seed {seed}: platform at {x}, {w} wide"
            );
            // the first screen is easy: solid platforms and wide
            if y < 1_600 {
                assert!(
                    kind == 0 && w >= 250,
                    "seed {seed}: kind {kind}, {w} wide at {y}"
                );
            }
            if let Some(at) = pl["spring"].as_i64() {
                springs += 1;
                assert!(
                    kind != 2 && y >= 600,
                    "seed {seed}: a spring on kind {kind} at {y}"
                );
                assert!(
                    at.abs() <= w / 2 - 25,
                    "seed {seed}: a spring {at} across a {w} platform"
                );
            }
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
                    assert!((100..=600).contains(&speed) && (0..4 * amp).contains(&phase));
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
    // springs on about one platform in ten (from a height)
    assert!(
        springs * 100 > count * 5 && springs * 100 < count * 12,
        "{springs} springs on {count} platforms"
    );
}

#[test]
fn the_coins_float_between_the_platforms_clear_of_them_and_over_each_spring() {
    let (mut coins, mut columns, mut rows) = (0, 0, 0);
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        let plats = puzzle["plats"].as_array().unwrap();
        let list = puzzle["coins"].as_array().unwrap();
        // the same coins from the same seed, in order of height
        assert_eq!(make(seed, json!({}))["coins"], puzzle["coins"]);
        assert!(list.windows(2).all(|w| int(&w[0], "y") <= int(&w[1], "y")));
        for coin in list {
            let (x, y) = (int(coin, "x"), int(coin, "y"));
            coins += 1;
            assert!(
                (60..=940).contains(&x) && y >= 45,
                "seed {seed}: a coin at {x}, {y}"
            );
            // no platform through it (a platform is 30 units thick, a coin 56 across)
            for pl in plats {
                let (px, py, w, amp) = (int(pl, "x"), int(pl, "y"), int(pl, "w"), int(pl, "amp"));
                if py >= y - 28 && py - 30 <= y + 28 {
                    assert!(
                        (x - px).abs() >= w / 2 + amp,
                        "seed {seed}: a coin at {x}, {y} in a platform at {px}, {py}"
                    );
                }
            }
        }
        // a row of three: two coins 90 across at a height
        rows += list
            .iter()
            .filter(|c| {
                list.iter()
                    .any(|d| int(d, "y") == int(c, "y") && int(d, "x") == int(c, "x") + 90)
            })
            .count();
        // a column over a spring: its first coin 250 above the spring's top
        for pl in plats.iter().filter(|pl| pl["spring"].is_number()) {
            let (sx, sy) = (int(pl, "x") + int(pl, "spring"), int(pl, "y") + 30 + 250);
            if list.iter().any(|c| int(c, "x") == sx && int(c, "y") == sy) {
                columns += 1;
            }
        }
    }
    // a few dozen coins a play, a number of rows, and most springs with their column
    assert!(
        coins > 40 * 40 && rows > 40,
        "{coins} coins, {rows} in rows"
    );
    assert!(columns > 40 * 4, "{columns} columns");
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
        spring: None,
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
fn the_bounce_goes_357_units_up() {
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
}

#[test]
fn a_hold_speeds_the_player_up_to_the_top_speed_and_letting_go_coasts_to_a_stop_and_it_wraps() {
    let puzzle = make(2, json!({}));
    // right: the speed goes up 37 a tick (600 a second's 1/16) to 600, 5 thousandths a tick for each
    // unit a second: 100 ticks of it are 55,432 of speed, 277 units
    let state = checked(&puzzle, &[(1_005, 2)], 1_505)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "x"), int(&state, "vx"), int(&state, "dir")),
        (777_160, 600, 2)
    );
    // let go after 20 ticks and it coasts to a stop in 40 more (15 a tick off the speed): 19,132 of
    // speed in all, 95 units
    let state = checked(&puzzle, &[(1_005, 2), (1_105, 0)], 1_505)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "x"), int(&state, "vx"), int(&state, "dir")),
        (595_660, 0, 0)
    );
    // holding the other side brakes quicker than coasting: after 20 ticks right, 20 ticks left
    let coast = checked(&puzzle, &[(1_005, 2), (1_105, 0)], 1_305)["state"]["game"].clone();
    let brake = checked(&puzzle, &[(1_005, 2), (1_105, 1)], 1_305)["state"]["game"].clone();
    assert!(int(&brake, "vx") < int(&coast, "vx") && int(&brake, "x") < int(&coast, "x"));
    // off the left side it comes back on the right: 500 - 877 = -377
    let state = checked(&puzzle, &[(1_005, 1)], 2_505)["state"]["game"].clone();
    assert_eq!((int(&state, "x"), int(&state, "vx")), (622_840, -600));
    // an input the game doesn't know changes nothing
    let state = checked(&puzzle, &[(1_005, 7), (1_100, -1)], 1_505)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "x"), int(&state, "vx"), int(&state, "dir")),
        (500_000, 0, 0)
    );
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
    assert_eq!(int(&state["game"], "last"), 1);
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
    assert_eq!(int(&later["game"], "springs"), 0);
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
fn a_spring_bounces_the_player_about_900_units_up_when_landed_on_its_coil() {
    let base = plat_json(500, 0, 1_000, 0);
    // a spring in the middle of a platform 150 up: its top is 30 above the platform's, the player lands
    // on that and goes up 897 units from there, 1,077 up in all
    let sprung = with_plats(json!([base, spring_json(500, 150, 200, 0)]));
    let state = checked(&sprung, &[], 4_000)["state"].clone();
    assert_eq!(int(&state["game"], "best"), 1_077_750);
    assert_eq!(
        (int(&state["game"], "springs"), int(&state["game"], "last")),
        (1, 1)
    );
    assert_eq!(played(&sprung, &[], 4_000)["height"], 10);
    // a spring off to the side of a platform wide enough to land beside it is not landed on: the
    // platform bounces it as any does
    let beside = with_plats(json!([base, spring_json(500, 150, 300, 100)]));
    let state = checked(&beside, &[], 3_500)["state"].clone();
    assert_eq!(int(&state["game"], "best"), 507_000);
    assert_eq!(int(&state["game"], "springs"), 0);
    // a few units off its middle still lands on it
    let off = with_plats(json!([base, spring_json(500, 150, 300, 50)]));
    let state = checked(&off, &[], 4_000)["state"].clone();
    assert_eq!(int(&state["game"], "springs"), 1);
}

#[test]
fn touching_a_coin_takes_it_once_and_the_distance_goes_the_short_way_round_the_field() {
    let base = plat_json(500, 0, 1_000, 0);
    // a coin straight above the start, in the bounce's way up (and down): taken once
    let above = with_world(json!([base]), json!([{"x": 500, "y": 250}]));
    let r = played(&above, &[], 3_000);
    assert_eq!(r["coins"], 1, "{r}");
    let state = checked(&above, &[], 3_000)["state"]["game"].clone();
    assert_eq!(
        (int(&state, "coins"), state["taken"].clone()),
        (1, json!([0]))
    );
    // one 100 across is out of touch (70 at most from the player's middle)
    let beside = with_world(json!([base]), json!([{"x": 600, "y": 250}]));
    assert_eq!(played(&beside, &[], 3_000)["coins"], 0);
    // one 60 across is in touch
    let near = with_world(json!([base]), json!([{"x": 560, "y": 250}]));
    assert_eq!(played(&near, &[], 3_000)["coins"], 1);
    // a player at 990 takes a coin at 10 (20 across, round the back), and one at 500 is not
    let round = with_world(
        json!([base]),
        json!([{"x": 10, "y": 100}, {"x": 500, "y": 100}]),
    );
    let mut state = ok("jumpy.start", json!({"puzzle": round}));
    state["game"]["x"] = json!(990_000);
    let out = ok(
        "jumpy.move",
        json!({"puzzle": round, "state": state, "move": null, "elapsed_ms": 1_400}),
    );
    assert_eq!(out["state"]["game"]["taken"], json!([0]));
}

#[test]
fn a_player_with_nothing_to_land_on_falls_off_the_bottom() {
    // one platform, far to the side: it falls out of the screen's bottom 200 units under the start,
    // out of sight when its top is under it
    let puzzle = with_plats(json!([plat_json(100, 150, 100, 0)]));
    let r = played(&puzzle, &[], 20_000);
    assert_eq!(r["ended"], "fall", "{r}");
    assert_eq!(r["height"], 3);
    assert!((1_300..=1_500).contains(&int(&r, "ms")), "{r}");
}

#[test]
fn the_screen_eases_up_after_the_player_and_never_goes_down() {
    let base = plat_json(500, 0, 1_000, 0);
    // one spring: the player climbs 1,077 units, the screen follows it to about 800 under it
    let sprung = with_plats(json!([base, spring_json(500, 150, 200, 0)]));
    let mut cams = Vec::new();
    for end in (1_200..=4_000).step_by(100) {
        let g = checked(&sprung, &[], end)["state"]["game"].clone();
        cams.push((int(&g, "cam"), int(&g, "y")));
    }
    assert!(cams.windows(2).all(|w| w[0].0 <= w[1].0), "{cams:?}");
    // at the top of the climb the screen is just under 800 below the player, never over it
    let (cam, y) = *cams.iter().max_by_key(|c| c.1).unwrap();
    assert!(
        (y - 800_000 - 30_000..=y - 800_000).contains(&cam),
        "{cams:?}"
    );
    // and while it climbs fast the screen is behind: easing after it
    assert!(
        cams.iter().any(|&(cam, y)| y - 800_000 - cam > 40_000),
        "{cams:?}"
    );
}

#[test]
fn the_computer_climbs_the_whole_play_and_its_log_replays_to_the_same_end() {
    let (mut heights, mut coins, mut springs) = (Vec::new(), Vec::new(), 0);
    for seed in 1..=10 {
        let puzzle = make(seed, json!({}));
        let solved = ok("jumpy.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("jumpy.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "height") >= 140, "seed {seed}: {r}");
        assert!(int(r, "coins") >= 25, "seed {seed}: {r}");
        assert!(taps.len() < 1_000, "seed {seed}: {} inputs", taps.len());
        heights.push(int(r, "height"));
        coins.push(int(r, "coins"));
        springs += int(&back["state"]["game"], "springs");
    }
    println!("heights {heights:?}, coins {coins:?}, springs {springs}");
    // the springs are used (a few in each play)
    assert!(springs >= 30, "{springs} springs in 10 plays");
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
fn a_puzzle_from_before_the_springs_and_coins_still_opens() {
    // the platforms with no spring and a puzzle with no coins: as one made earlier was stored
    let mut puzzle = make(3, json!({}));
    puzzle.as_object_mut().unwrap().remove("coins");
    for pl in puzzle["plats"].as_array_mut().unwrap() {
        pl.as_object_mut().unwrap().remove("spring");
    }
    let r = played(&puzzle, &[], 5_000);
    assert_eq!(r["coins"], 0, "{r}");
}

#[test]
fn settings_out_of_range_are_held_to_what_plays() {
    let held = make(1, json!({"steer": 1, "play_s": 1}));
    assert_eq!((int(&held, "steer"), int(&held, "play_s")), (300, 10));
    // platforms enough for the play's length, at a climb of 500 a second at the most, and a screen more
    let last = |p: &Value| int(p["plats"].as_array().unwrap().last().unwrap(), "y");
    assert!(last(&held) >= 10 * 500 + 3_200 && last(&held) < 10 * 500 + 3_200 + 320);
    let long = make(1, json!({"steer": 5_000, "play_s": 999}));
    assert_eq!((int(&long, "steer"), int(&long, "play_s")), (900, 120));
    assert!(last(&long) >= 120 * 500 + 3_200);
    // the default
    assert_eq!(int(&make(1, json!({})), "steer"), 600);
}
