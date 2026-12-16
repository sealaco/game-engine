//! Keep Track against La Promo's Python (`keep_track_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn keep_track_plays_match_python() {
    let mut steps = 0;
    for case in fixture("keep_track_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("keep_track", puzzle, case, &["points_round"], |_| false);
        steps += n;
        let facts = ok(
            "keep_track.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["results"], case["results"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok(
                "keep_track.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!("keep_track: {steps} moves agree with Python");
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "keep_track.make",
        json!({"seed": seed, "settings": settings}),
    )
}

fn pairs(path: &Value) -> Vec<(i64, i64)> {
    path.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
        .collect()
}

#[test]
fn rounds_have_balls_apart_at_the_start_a_path_a_frame_and_targets_among_them() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"look_s": 1, "time_limit_s": 30, "rounds": [{"balls": 12, "targets": 11, "speed": 250, "seconds": 12}]}),
        ),
        (
            3,
            json!({"rounds": [{"balls": 3, "targets": 1, "speed": 20, "seconds": 2}, {"balls": 5, "targets": 2, "speed": 100, "seconds": 3.5}]}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        assert_eq!(
            (
                puzzle["board"].clone(),
                puzzle["radius"].clone(),
                puzzle["frame_ms"].clone(),
                puzzle["reveal_ms"].clone()
            ),
            (json!(340), json!(17), json!(100), json!(1400))
        );
        let rows = settings["rounds"].as_array().cloned().unwrap_or_else(|| {
            vec![
                json!({"balls": 6, "targets": 2, "speed": 70, "seconds": 5}),
                json!({"balls": 7, "targets": 3, "speed": 85, "seconds": 5.5}),
                json!({"balls": 8, "targets": 3, "speed": 100, "seconds": 6}),
                json!({"balls": 9, "targets": 4, "speed": 110, "seconds": 6.5}),
                json!({"balls": 10, "targets": 4, "speed": 125, "seconds": 7}),
            ]
        });
        let rounds = puzzle["rounds"].as_array().unwrap();
        assert_eq!(rounds.len(), rows.len());
        for (round, row) in rounds.iter().zip(&rows) {
            let move_ms = (row["seconds"].as_f64().unwrap() * 1000.0) as i64;
            assert_eq!(round["move_ms"], json!(move_ms));
            assert_eq!(
                round["look_ms"],
                json!((settings["look_s"].as_f64().unwrap_or(2.0) * 1000.0) as i64)
            );
            assert_eq!(round["speed"], row["speed"]);
            let paths = round["paths"].as_array().unwrap();
            assert_eq!(paths.len() as u64, row["balls"].as_u64().unwrap());
            let targets: Vec<u64> = round["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_u64().unwrap())
                .collect();
            assert_eq!(targets.len() as u64, row["targets"].as_u64().unwrap());
            assert!(
                targets.windows(2).all(|w| w[0] < w[1])
                    && targets.iter().all(|&t| (t as usize) < paths.len()),
                "sorted, each ball once"
            );
            let walks: Vec<Vec<(i64, i64)>> = paths.iter().map(pairs).collect();
            for walk in &walks {
                assert_eq!(
                    walk.len() as i64,
                    move_ms / 100 + 1,
                    "a point every 100 ms, from the start"
                );
                assert!(
                    walk.iter()
                        .all(|&(x, y)| (17..=323).contains(&x) && (17..=323).contains(&y))
                );
            }
            for (i, a) in walks.iter().enumerate() {
                for b in &walks[i + 1..] {
                    let d = (((a[0].0 - b[0].0).pow(2) + (a[0].1 - b[0].1).pow(2)) as f64).sqrt();
                    assert!(d >= 2.6 * 17.0 - 1.5, "balls start {d} apart");
                }
            }
            // a ball never leaps: a frame is 100 ms (plus a push from another ball)
            let top = row["speed"].as_f64().unwrap() * 0.1 * 1.01 + 40.0;
            for walk in &walks {
                assert!(walk.windows(2).all(|w| {
                    (((w[1].0 - w[0].0).pow(2) + (w[1].1 - w[0].1).pow(2)) as f64).sqrt() <= top
                }));
            }
        }
    }
    for bad in [
        json!({"rounds": [{"balls": 5, "targets": 5, "speed": 70, "seconds": 5}]}),
        json!({"rounds": [{"balls": 13, "targets": 2, "speed": 70, "seconds": 5}]}),
        json!({"rounds": []}),
        json!({"look_s": 0.5}),
        json!({"time_limit_s": 10}),
    ] {
        assert!(
            fails("keep_track.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

/// Two rounds: a look of 1,000 ms and motion of 2,000 ms (3,000 ms of wait; 4,400 ms for the
/// second with the result before it). Four balls, the first two lit in round one, the last in two.
fn small() -> Value {
    let path = |x: i64| json!([[x, 40], [x, 60], [x, 80]]);
    let round = |targets: Value| {
        json!({"targets": targets, "speed": 50, "look_ms": 1000, "move_ms": 2000,
                                         "paths": [path(30), path(90), path(150), path(210)]})
    };
    json!({"board": 340, "radius": 17, "frame_ms": 100, "reveal_ms": 1400, "time_limit_s": 30,
           "rounds": [round(json!([0, 1])), round(json!([3]))]})
}

fn pick(
    puzzle: &Value,
    state: &Value,
    round: u64,
    picks: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "keep_track.move",
        json!({"puzzle": puzzle, "state": state, "move": {"round": round, "picks": picks}, "elapsed_ms": ms}),
    )
}

fn waiting(puzzle: &Value, state: &Value, ms: i64) -> Value {
    ok(
        "keep_track.waits",
        json!({"puzzle": puzzle, "state": state, "elapsed_ms": ms}),
    )
}

#[test]
fn the_waits_come_off_the_clock_and_waiting_says_how_much_has_gone_by() {
    let puzzle = small();
    let state = ok("keep_track.start", json!({"puzzle": puzzle}));
    // round one's wait: its look and its motion
    assert_eq!(
        waiting(&puzzle, &state, 0),
        json!({"waiting_ms": 0, "played_ms": 0})
    );
    assert_eq!(
        waiting(&puzzle, &state, 1_200),
        json!({"waiting_ms": 1_200, "played_ms": 0})
    );
    assert_eq!(
        waiting(&puzzle, &state, 3_000),
        json!({"waiting_ms": 3_000, "played_ms": 0})
    );
    assert_eq!(
        waiting(&puzzle, &state, 9_000),
        json!({"waiting_ms": 3_000, "played_ms": 6_000})
    );
    // picks before the wait is over take off what had gone by, picks after it the whole wait
    let (s1, said, finished, pause) = pick(&puzzle, &state, 0, json!([1, 0]), 9_000).unwrap();
    assert_eq!(
        (
            said["hits"].clone(),
            finished,
            pause,
            said["next"]["shown_ms"].clone()
        ),
        (json!(2), false, 3_000, json!(6_000))
    );
    let (_, _, _, pause) = pick(&puzzle, &state, 0, json!([1, 0]), 1_500).unwrap();
    assert_eq!(pause, 1_500);
    // round two's wait starts when it was served (6,000): the result, the look and the motion
    assert_eq!(
        waiting(&puzzle, &s1, 6_000),
        json!({"waiting_ms": 0, "played_ms": 6_000})
    );
    assert_eq!(
        waiting(&puzzle, &s1, 20_000),
        json!({"waiting_ms": 4_400, "played_ms": 15_600})
    );
    let (done, said, finished, pause) = pick(&puzzle, &s1, 1, json!([2]), 20_000).unwrap();
    assert_eq!(
        (said["hits"].clone(), said["end"].clone(), finished, pause),
        (json!(0), json!("rounds"), true, 4_400)
    );
    assert_eq!(
        waiting(&puzzle, &done, 30_000),
        json!({"waiting_ms": 0, "played_ms": 30_000})
    );
    let facts = ok(
        "keep_track.result",
        json!({"puzzle": puzzle, "state": done}),
    );
    assert_eq!(
        (facts["lit"].clone(), facts["hits"].clone()),
        (json!(3), json!(2))
    );
    assert_eq!(
        facts["results"],
        json!([{"picks": [1, 0], "hits": 2, "ms": 6_000}, {"picks": [2], "hits": 0, "ms": 9_600}])
    );
    assert_eq!(
        ok(
            "keep_track.reveal",
            json!({"puzzle": puzzle, "state": done})
        )["rounds"][1],
        json!({"targets": [3], "picks": [2], "hits": 0})
    );
    // the view of a round on screen shows its paths and lit balls, with the clock it was served at
    let view = ok("keep_track.view", json!({"puzzle": puzzle, "state": s1}));
    assert_eq!(
        (
            view["round"]["index"].clone(),
            view["round"]["targets"].clone(),
            view["round"]["shown_ms"].clone(),
            view["results"].clone()
        ),
        (json!(1), json!([3]), json!(6_000), json!([{"hits": 2}]))
    );
    assert!(
        fails("keep_track.waits", json!({"puzzle": puzzle, "state": s1})),
        "it needs the clock"
    );
}

#[test]
fn picks_are_the_lit_balls_count_each_once_and_for_the_round_on_screen() {
    let puzzle = small();
    let state = ok("keep_track.start", json!({"puzzle": puzzle}));
    for (round, picks, code) in [
        (0, json!([0]), "invalid_move"),
        (0, json!([0, 1, 2]), "invalid_move"),
        (0, json!([1, 1]), "invalid_move"),
        (0, json!([0, 4]), "invalid_move"),
        (0, json!([0, -1]), "invalid_move"),
        (0, json!("01"), "invalid_move"),
        (0, json!([0, true]), "invalid_move"),
        (1, json!([3]), "wrong_round"),
    ] {
        assert_eq!(
            pick(&puzzle, &state, round, picks.clone(), 5_000).unwrap_err(),
            code,
            "{picks}"
        );
    }
    for bad in [
        json!({}),
        json!({"round": "0", "picks": [0, 1]}),
        json!({"round": 0}),
    ] {
        let got = moved(
            "keep_track.move",
            json!({"puzzle": puzzle, "state": state, "move": bad, "elapsed_ms": 5_000}),
        );
        assert_eq!(got.unwrap_err(), "invalid_move", "{bad}");
    }
    // wrong picks score nothing but count
    let (_, said, ..) = pick(&puzzle, &state, 0, json!([2, 3]), 5_000).unwrap();
    assert_eq!(
        (said["hits"].clone(), said["targets"].clone()),
        (json!(0), json!([0, 1]))
    );
}

#[test]
fn the_tapping_clock_ends_the_game_with_its_grace() {
    let puzzle = small();
    let state = ok("keep_track.start", json!({"puzzle": puzzle}));
    // the clock is the elapsed time less the wait: 30 s of play, and 1.5 s of grace, after the 3 s of wait
    let (_, said, finished, _) = pick(&puzzle, &state, 0, json!([0, 1]), 3_000 + 31_500).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    let (over, said, finished, pause) =
        pick(&puzzle, &state, 0, json!([0, 1]), 3_000 + 31_501).unwrap();
    assert_eq!(
        (said["time_up"].clone(), finished, pause),
        (json!(true), true, 0)
    );
    assert_eq!(
        pick(&puzzle, &over, 0, json!([0, 1]), 40_000).unwrap_err(),
        "game_finished"
    );
    let (_, said, finished, _) = pick(&puzzle, &state, 0, json!([0, 1]), 3_000 + 29_999).unwrap();
    assert_eq!((said.get("end").is_some(), finished), (false, false));
    let (_, said, finished, _) = pick(&puzzle, &state, 0, json!([0, 1]), 3_000 + 30_000).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
}

#[test]
fn a_game_with_waits_offers_no_timing_or_hints() {
    let puzzle = small();
    let state = ok("keep_track.start", json!({"puzzle": puzzle}));
    for call in [
        "keep_track.timing",
        "keep_track.hints",
        "keep_track.copy",
        "keep_track.issues",
        "keep_track.waiting",
    ] {
        assert!(
            fails(
                call,
                json!({"puzzle": puzzle, "state": state, "seed": 1, "elapsed_ms": 0})
            ),
            "{call}"
        );
    }
}
