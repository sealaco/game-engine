//! Go / No-Go against La Promo's Python (`go_no_go_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn go_no_go_plays_match_python() {
    let (mut steps, mut quick) = (0, 0);
    for case in fixture("go_no_go_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("go_no_go", puzzle, case, &["penalty"], |_| false);
        steps += n;
        let facts = ok("go_no_go.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(facts["end"], case["end"]);
        for (key, count) in case["tallies"].as_object().unwrap() {
            assert_eq!(facts[key], *count, "{key}");
        }
        assert_eq!(
            ok("go_no_go.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        let timing = ok("go_no_go.timing", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(timing, case["timing"]);
        quick += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(quick >= 2, "plays quicker than a person: {quick}");
    println!("go_no_go: {steps} moves agree with Python ({quick} plays flagged as too quick)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok("go_no_go.make", json!({"seed": seed, "settings": settings}))
}

fn round_half_up(x: f64) -> usize {
    (x + 0.5).floor() as usize
}

fn is_go(shape: &Value) -> bool {
    shape["shape"] == "circle" && shape["color"] == "green"
}

#[test]
fn trials_have_the_asked_share_of_no_gos_and_pairs_and_start_with_a_lone_green_circle() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"trials": 10, "nogo_share": 60, "double_share": 80, "decoys": "easy"}),
        ),
        (
            3,
            json!({"trials": 60, "nogo_share": 10, "double_share": 0, "decoys": "tricky", "random_pos": false}),
        ),
        (
            4,
            json!({"trials": 25, "nogo_share": 35, "double_share": 50, "min_delay": 2000, "max_delay": 800}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let trials = puzzle["trials"].as_array().unwrap();
        let get = |key: &str, default: u64| settings[key].as_u64().unwrap_or(default);
        let count = get("trials", 30) as usize;
        assert_eq!(trials.len(), count);
        let nogo = round_half_up((get("nogo_share", 30) * count as u64) as f64 / 100.0);
        assert_eq!(trials.iter().filter(|t| t["go"] == false).count(), nogo);
        let doubles = round_half_up((get("double_share", 40) * count as u64) as f64 / 100.0);
        let go = count - nogo;
        let mut with_go = (go - 1).min(round_half_up(doubles as f64 / 2.0));
        let without = nogo.min(doubles - with_go);
        with_go = (go - 1).min(doubles - without);
        let pairs = |want_go: bool| {
            trials
                .iter()
                .filter(|t| {
                    t["shapes"].as_array().unwrap().len() == 2 && (t["go"] == true) == want_go
                })
                .count()
        };
        assert_eq!((pairs(true), pairs(false)), (with_go, without));
        assert!(
            trials[0]["go"] == true
                && trials[0]["shapes"].as_array().unwrap().len() == 1
                && is_go(&trials[0]["shapes"][0])
        );
        let (lo, hi) = (
            get("min_delay", 600) as i64,
            get("max_delay", 2000).max(get("min_delay", 600)) as i64,
        );
        let decoys: &[(&str, &str)] = match settings["decoys"].as_str().unwrap_or("shapes") {
            "easy" => &[("circle", "red")],
            "shapes" => &[
                ("circle", "red"),
                ("square", "green"),
                ("triangle", "green"),
                ("square", "red"),
            ],
            _ => &[
                ("circle", "red"),
                ("square", "green"),
                ("triangle", "green"),
                ("circle", "teal"),
                ("circle", "lime"),
                ("circle", "blue"),
            ],
        };
        for t in trials {
            assert!((lo..=hi).contains(&t["delay"].as_i64().unwrap()));
            let shapes = t["shapes"].as_array().unwrap();
            let greens = shapes.iter().filter(|s| is_go(s)).count();
            assert_eq!(
                greens,
                usize::from(t["go"] == true),
                "a go has its circle once, a no-go none: {t}"
            );
            for s in shapes.iter().filter(|s| !is_go(s)) {
                assert!(
                    decoys.contains(&(s["shape"].as_str().unwrap(), s["color"].as_str().unwrap())),
                    "{s}"
                );
            }
            let at: Vec<(f64, f64)> = shapes
                .iter()
                .map(|s| (s["x"].as_f64().unwrap(), s["y"].as_f64().unwrap()))
                .collect();
            if settings["random_pos"] == false {
                assert_eq!(
                    at,
                    if at.len() == 1 {
                        vec![(0.5, 0.5)]
                    } else {
                        vec![(0.1, 0.5), (0.9, 0.5)]
                    }
                );
            } else {
                assert!(
                    at.iter()
                        .all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
                );
                if at.len() == 2 {
                    assert!(
                        (at[0].0 - at[1].0).abs() >= 0.6 || (at[0].1 - at[1].1).abs() >= 0.6,
                        "{at:?} sit apart"
                    );
                }
            }
        }
        if decoys.len() > 1 {
            assert!(
                trials
                    .iter()
                    .any(|t| t["shapes"].as_array().unwrap().len() == 2 && t["go"] == false)
                    || get("double_share", 40) == 0
            );
        }
    }
    for bad in [
        json!({"trials": 9}),
        json!({"nogo_share": 70}),
        json!({"min_delay": 100}),
        json!({"decoys": "none"}),
        json!({"display_ms": 100}),
    ] {
        assert!(
            fails("go_no_go.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

fn shape(kind: &str, color: &str) -> Value {
    json!({"shape": kind, "color": color, "x": 0.5, "y": 0.5})
}

/// Three trials: a go, a no-go and a pair; shapes 700 ms.
fn small() -> Value {
    json!({"trials": [
             {"go": true, "shapes": [shape("circle", "green")], "delay": 800},
             {"go": false, "shapes": [shape("circle", "red")], "delay": 600},
             {"go": true, "shapes": [shape("square", "green"), shape("circle", "green")], "delay": 700}],
           "time_limit_s": 60, "display_ms": 700, "decoys": "shapes", "random_pos": true})
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "go_no_go.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

fn tap(index: u64, target: Value) -> Value {
    json!({"index": index, "action": "tap", "target": target})
}

#[test]
fn a_trial_is_served_then_its_shape_shows_after_the_lead_and_the_wait() {
    let puzzle = small();
    let state = ok("go_no_go.start", json!({"puzzle": puzzle}));
    assert_eq!(
        play(&puzzle, &state, json!({"index": 0, "action": "tap"}), 100).unwrap_err(),
        "not_ready"
    );
    assert_eq!(
        play(&puzzle, &state, json!({"index": 1, "action": "ready"}), 100).unwrap_err(),
        "wrong_trial"
    );
    assert_eq!(
        play(&puzzle, &state, json!({"index": 0, "action": "dance"}), 100).unwrap_err(),
        "invalid_move"
    );
    let (served, said, ..) =
        play(&puzzle, &state, json!({"index": 0, "action": "ready"}), 100).unwrap();
    assert_eq!(
        (said["result"].clone(), said["lead_ms"].clone()),
        (json!("ready"), json!(1_400))
    );
    // the shape shows at 100 + 1,400 + 800 = 2,300: a tap before 100 ms after it is early
    for (ms, result) in [(2_000, "early"), (2_399, "early"), (2_400, "hit")] {
        let (next, said, finished, pause) = play(&puzzle, &served, tap(0, json!(0)), ms).unwrap();
        assert_eq!(
            (said["result"].clone(), finished, pause),
            (json!(result), false, 0),
            "{ms}"
        );
        if result == "early" {
            assert_eq!(said["lead_ms"], json!(500));
            // served again from now, with the shorter lead
            let facts = ok("go_no_go.result", json!({"puzzle": puzzle, "state": next}));
            assert_eq!(
                (facts["early"].clone(), facts["hits"].clone()),
                (json!(1), json!(0))
            );
        } else {
            assert_eq!(said["next"]["index"], json!(1));
            assert_eq!(said["next"]["delay"], json!(600));
            assert_eq!(said["lead_ms"], json!(500));
        }
    }
    // starting a trial again after its shape could have shown counts as an early tap
    let (again, ..) = play(
        &puzzle,
        &served,
        json!({"index": 0, "action": "ready"}),
        2_300,
    )
    .unwrap();
    assert_eq!(
        ok("go_no_go.result", json!({"puzzle": puzzle, "state": again}))["early"],
        json!(1)
    );
    let (again, ..) = play(
        &puzzle,
        &served,
        json!({"index": 0, "action": "ready"}),
        2_299,
    )
    .unwrap();
    assert_eq!(
        ok("go_no_go.result", json!({"puzzle": puzzle, "state": again}))["early"],
        json!(0)
    );
}

#[test]
fn a_tap_counts_on_the_green_circle_in_time_and_the_phones_reaction_is_kept_within_reason() {
    let puzzle = small();
    let state = ok("go_no_go.start", json!({"puzzle": puzzle}));
    let (served, ..) = play(&puzzle, &state, json!({"index": 0, "action": "ready"}), 0).unwrap();
    // the shape shows at 2,200; it stays 700 ms and its grace is 1.5 s
    let result_of = |mv: Value, ms: i64| -> (String, Value) {
        let (next, said, ..) = play(&puzzle, &served, mv, ms).unwrap();
        let log = ok("go_no_go.result", json!({"puzzle": puzzle, "state": next}))["log"][0].clone();
        (said["result"].as_str().unwrap().to_string(), log)
    };
    assert_eq!(result_of(tap(0, json!(0)), 2_900).0, "hit");
    assert_eq!(result_of(tap(0, json!(0)), 2_200 + 700 + 1_500).0, "hit");
    assert_eq!(result_of(tap(0, json!(0)), 2_200 + 700 + 1_501).0, "miss");
    assert_eq!(
        result_of(tap(0, json!(null)), 2_500).0,
        "commission",
        "beside the shapes"
    );
    assert_eq!(
        result_of(tap(0, json!(1)), 2_500).0,
        "commission",
        "no such shape"
    );
    assert_eq!(result_of(tap(0, json!(true)), 2_500).0, "commission");
    assert_eq!(
        result_of(json!({"index": 0, "action": "tap"}), 2_500).0,
        "hit",
        "no target: on the circle when the trial has one"
    );
    // a reaction from the phone counts when it is between 100 ms and what the server saw
    for (rt, used) in [
        (json!(250), 250),
        (json!(100), 100),
        (json!(99), 500),
        (json!(501), 500),
        (json!(true), 500),
        (json!(1.5), 500),
        (json!("250"), 500),
    ] {
        let mut mv = tap(0, json!(0));
        mv["rt"] = rt.clone();
        let (result, log) = result_of(mv, 2_700);
        assert_eq!(
            (
                result.as_str(),
                log[3].as_i64().unwrap(),
                log[2].as_i64().unwrap()
            ),
            ("hit", used, 500),
            "{rt}"
        );
    }
    // a tap that isn't a hit keeps the server's reaction
    let mut mv = tap(0, json!(null));
    mv["rt"] = json!(250);
    assert_eq!(result_of(mv, 2_700).1[3], json!(500));
}

#[test]
fn holding_back_is_right_only_once_the_shape_is_gone() {
    let puzzle = small();
    let state = ok("go_no_go.start", json!({"puzzle": puzzle}));
    let (served, ..) = play(&puzzle, &state, json!({"index": 0, "action": "ready"}), 0).unwrap();
    let (at_one, ..) = play(&puzzle, &served, tap(0, json!(0)), 2_500).unwrap();
    // trial 1 is a no-go: served at 2,500, shows at 2,500 + 500 + 600 = 3,600 for 700 ms
    let hold = |ms: i64| play(&puzzle, &at_one, json!({"index": 1, "action": "hold"}), ms);
    assert_eq!(hold(3_600).unwrap_err(), "too_soon");
    assert_eq!(hold(4_249).unwrap_err(), "too_soon");
    let (_, said, ..) = hold(4_250).unwrap();
    assert_eq!(said["result"], json!("stop"));
    // a tap on a no-go is a false tap; a hold on a go is a miss
    let (_, said, ..) = play(&puzzle, &at_one, tap(1, json!(0)), 3_800).unwrap();
    assert_eq!(said["result"], json!("commission"));
    let (_, said, finished, _) = play(
        &puzzle,
        &at_one,
        json!({"index": 1, "action": "early"}),
        3_000,
    )
    .unwrap();
    assert_eq!((said["result"].clone(), finished), (json!("early"), false));
}

#[test]
fn the_pairs_green_circle_is_the_one_to_tap_and_the_streaks_end_on_a_miss() {
    let puzzle = small();
    let mut state = ok("go_no_go.start", json!({"puzzle": puzzle}));
    let mut clock = 0;
    let serve = |state: &mut Value, at: u64, clock: &mut i64| {
        *state = play(
            &puzzle,
            state,
            json!({"index": at, "action": "ready"}),
            *clock,
        )
        .unwrap()
        .0;
    };
    serve(&mut state, 0, &mut clock);
    clock += 1_400 + 800 + 300;
    state = play(&puzzle, &state, tap(0, json!(0)), clock).unwrap().0;
    // trial 1: held back right
    clock += 500 + 600 + 700;
    state = play(
        &puzzle,
        &state,
        json!({"index": 1, "action": "hold"}),
        clock,
    )
    .unwrap()
    .0;
    let view = ok("go_no_go.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(view["streak"], json!(2));
    // trial 2: the square is green but only the circle counts: tapping it is a false tap and ends the game
    clock += 500 + 700 + 200;
    let (over, said, finished, _) = play(&puzzle, &state, tap(2, json!(0)), clock).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["end"].clone(),
            finished,
            said["streak"].clone()
        ),
        (json!("commission"), json!("trials"), true, json!(0))
    );
    assert_eq!(said["next"], json!(null));
    let facts = ok("go_no_go.result", json!({"puzzle": puzzle, "state": over}));
    assert_eq!(
        (
            facts["best_streak"].clone(),
            facts["runs"].clone(),
            facts["hit_rts"].clone(),
            facts["go_trials"].clone()
        ),
        (json!(2), json!([2]), json!([300]), json!(2))
    );
    let reveal = ok("go_no_go.reveal", json!({"puzzle": puzzle, "state": over}));
    assert_eq!(
        (reveal["avg_rt"].clone(), reveal["nogo_trials"].clone()),
        (json!(300), json!(1))
    );
    // the clock: after the time and its grace the game is over
    let (late, said, finished, _) = play(&puzzle, &state, tap(2, json!(1)), 61_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    assert_eq!(late["end"], json!("time"));
}

#[test]
fn ten_hits_at_a_median_reaction_under_150_ms_are_flagged() {
    // twelve go trials of 800 ms wait, played by serving each and tapping the circle `rt` ms after it shows
    let go_trial = json!({"go": true, "shapes": [shape("circle", "green")], "delay": 800});
    let puzzle = json!({"trials": vec![go_trial; 12], "time_limit_s": 300, "display_ms": 700, "decoys": "shapes", "random_pos": true});
    let played = |rts: &[i64]| -> Value {
        let mut state = ok("go_no_go.start", json!({"puzzle": puzzle}));
        let mut clock = 0;
        for (at, rt) in rts.iter().enumerate() {
            state = play(
                &puzzle,
                &state,
                json!({"index": at, "action": "ready"}),
                clock,
            )
            .unwrap()
            .0;
            clock += state["lead_ms"].as_i64().unwrap() + 800 + rt;
            state = play(&puzzle, &state, tap(at as u64, json!(0)), clock)
                .unwrap()
                .0;
        }
        ok("go_no_go.timing", json!({"puzzle": puzzle, "state": state}))["fast_play"].clone()
    };
    let rts = |median: i64| -> Vec<i64> {
        (0..12)
            .map(|k| if k < 6 { median - 40 + k } else { median + 40 })
            .collect()
    };
    // six reactions well below, six 40 ms over the median asked for: the one at index 6 decides
    assert_eq!(
        played(&rts(149)),
        json!({}),
        "the median is the one at 6 of 12, 189 ms"
    );
    assert_eq!(
        played(&vec![120; 12]),
        json!({"quick_taps": "12 hits, median reaction 120 ms"})
    );
    assert_eq!(
        played(&vec![149; 10]),
        json!({"quick_taps": "10 hits, median reaction 149 ms"})
    );
    assert_eq!(
        played(&vec![150; 12]),
        json!({}),
        "a median of 150 ms is not quicker"
    );
    assert_eq!(
        played(&vec![120; 9]),
        json!({}),
        "nine hits are too few to tell"
    );
}
