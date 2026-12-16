//! N-Back against La Promo's Python (`n_back_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn n_back_plays_match_python() {
    let mut steps = 0;
    for case in fixture("n_back_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("n_back", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok("n_back.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["log"], case["log"]);
        assert_eq!(facts["end"], case["end"]);
        for channel in facts["channels"].as_array().unwrap() {
            let t = &case["tally"][channel["channel"].as_str().unwrap()];
            assert_eq!(
                (
                    &channel["hits"],
                    &channel["misses"],
                    &channel["false_alarms"],
                    &channel["correct_rejections"]
                ),
                (&t["hits"], &t["misses"], &t["fa"], &t["cr"])
            );
        }
        assert_eq!(
            ok("n_back.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
    }
    println!("n_back: {steps} moves agree with Python");
}

fn made(seed: u64, settings: Value) -> Value {
    ok("n_back.make", json!({"seed": seed, "settings": settings}))
}

#[test]
fn each_stream_has_exactly_the_asked_matches_and_lures_repeat_a_neighbour() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"n": 2, "trials": 40, "match_share": 50, "stimuli": "dual", "lures": true}),
        ),
        (
            3,
            json!({"n": 4, "trials": 10, "match_share": 15, "stimuli": "letter"}),
        ),
        (
            4,
            json!({"n": 3, "trials": 25, "match_share": 33, "interval": 1500, "show_ms": 1500, "lures": true}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let (n, trials) = (
            settings["n"].as_u64().unwrap_or(1) as usize,
            settings["trials"].as_u64().unwrap_or(20) as usize,
        );
        let share = settings["match_share"].as_u64().unwrap_or(30) as usize;
        let matches = ((share * trials * 2 + 100) / 200).max(1);
        let streams: [Vec<Value>; 2] =
            ["pos", "let"].map(|c| puzzle[c].as_array().unwrap().clone());
        for stream in &streams {
            assert_eq!(stream.len(), n + trials);
            let found = (n..n + trials)
                .filter(|&i| stream[i] == stream[i - n])
                .count();
            assert_eq!(found, matches, "{} matches at {share}% of {trials}", found);
        }
        assert!(
            streams[0]
                .iter()
                .all(|c| [0, 1, 2, 3, 5, 6, 7, 8].contains(&(c.as_u64().unwrap())))
        );
        assert!(
            streams[1]
                .iter()
                .all(|l| ["C", "H", "K", "L", "Q", "R", "S", "T"].contains(&l.as_str().unwrap()))
        );
        let interval = settings["interval"].as_i64().unwrap_or(2500);
        assert_eq!(
            puzzle["show_ms"],
            json!(
                settings["show_ms"]
                    .as_i64()
                    .unwrap_or(800)
                    .min(interval - 150)
            )
        );
        assert_eq!(
            puzzle["stimuli"],
            json!(settings["stimuli"].as_str().unwrap_or("position"))
        );
        if settings["lures"] == true {
            // among the non-matches, a good share repeat the stimulus n-1 or n+1 back
            let lures = (n..n + trials)
                .filter(|&i| streams[0][i] != streams[0][i - n])
                .filter(|&i| {
                    [i + 1 - n, i - n - 1]
                        .iter()
                        .any(|&j| j < i && streams[0][j] == streams[0][i])
                })
                .count();
            assert!(lures > 0, "{lures} lures");
        }
    }
    for bad in [
        json!({"n": 5}),
        json!({"trials": 9}),
        json!({"interval": 1000}),
        json!({"match_share": 60}),
        json!({"stimuli": "sound"}),
        json!({"show_ms": 100}),
    ] {
        assert!(
            fails("n_back.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

/// One channel, n = 1, four trials: squares 0 0 1 1 2 (matches at the second and fourth), a
/// 2,500 ms interval, a 60 s clock.
fn small(stimuli: &str) -> Value {
    json!({"pos": [0, 0, 1, 1, 2], "let": ["C", "C", "H", "K", "K"], "n": 1, "trials": 4, "interval": 2500,
           "show_ms": 800, "stimuli": stimuli, "feedback": true, "time_limit_s": 60})
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "n_back.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

#[test]
fn a_trial_ends_after_its_interval_and_its_presses_are_judged_on_each_channel() {
    let puzzle = small("dual");
    let state = ok("n_back.start", json!({"puzzle": puzzle}));
    let view = ok("n_back.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        (
            view["stim"].clone(),
            view["recent"].clone(),
            view["total"].clone(),
            view["show_ms"].clone()
        ),
        (
            json!({"index": 0, "pos": 0, "let": "C"}),
            json!([]),
            json!(5),
            json!(800)
        )
    );
    assert_eq!(
        play(
            &puzzle,
            &state,
            json!({"index": 0, "pos": false, "let": false}),
            5_000
        )
        .unwrap_err(),
        "not_ready"
    );
    assert_eq!(
        play(&puzzle, &state, json!({"index": 1, "action": "ready"}), 0).unwrap_err(),
        "wrong_trial"
    );
    let (served, said, ..) = play(
        &puzzle,
        &state,
        json!({"index": 0, "action": "ready"}),
        1_000,
    )
    .unwrap();
    assert_eq!(said, json!({"index": 0, "lead_ms": 2_100}));
    // 1,000 + 2,100 + 2,500 = 5,600 less 50 ms of slack
    for (ms, code) in [(5_000, "too_soon"), (5_549, "too_soon"), (5_550, "")] {
        let got = play(&puzzle, &served, json!({"index": 0, "pos": true}), ms);
        match got {
            Err(e) => assert_eq!((e.as_str(), ms < 5_550), (code, true), "{ms}"),
            Ok((next, said, finished, _)) => {
                // the first n trials only to remember: no verdict
                assert_eq!(
                    (
                        said["verdicts"].clone(),
                        said["next"]["index"].clone(),
                        finished
                    ),
                    (json!({}), json!(1), false),
                    "{ms}"
                );
                let view = ok("n_back.view", json!({"puzzle": puzzle, "state": next}));
                assert_eq!(view["recent"], json!([{"index": 0, "pos": 0, "let": "C"}]));
            }
        }
    }
    let (s1, ..) = play(&puzzle, &served, json!({"index": 0}), 5_600).unwrap();
    // trial 1 matches on both channels (the lead is gone: it is served at 5,600): caught on one only
    let (s2, said, ..) = play(
        &puzzle,
        &s1,
        json!({"index": 1, "pos": true, "let": false}),
        5_600 + 2_500,
    )
    .unwrap();
    assert_eq!(said["verdicts"], json!({"pos": "hits", "let": "misses"}));
    // trial 2 matches on none: a false alarm and a correct rejection
    let (s3, said, ..) = play(
        &puzzle,
        &s2,
        json!({"index": 2, "pos": true, "let": false}),
        8_100 + 2_500,
    )
    .unwrap();
    assert_eq!(said["verdicts"], json!({"pos": "fa", "let": "cr"}));
    let facts = ok("n_back.result", json!({"puzzle": puzzle, "state": s3}));
    let pos = &facts["channels"][0];
    assert_eq!(
        (
            pos["channel"].clone(),
            pos["hits"].clone(),
            pos["false_alarms"].clone(),
            pos["matches"].clone(),
            pos["non_matches"].clone()
        ),
        (json!("pos"), json!(1), json!(1), json!(2), json!(2))
    );
    assert_eq!(facts["channels"][1]["correct_rejections"], json!(1));
    // a press that isn't a boolean is refused
    for pressed in [
        json!({"pos": "yes"}),
        json!({"let": 1}),
        json!({"pos": null}),
    ] {
        let mut mv = json!({"index": 3});
        for (k, v) in pressed.as_object().unwrap() {
            mv[k] = v.clone();
        }
        assert_eq!(play(&puzzle, &s3, mv, 20_000).unwrap_err(), "invalid_move");
    }
    // the last stimulus ends the game
    let (s4, ..) = play(
        &puzzle,
        &s3,
        json!({"index": 3, "pos": true, "let": false}),
        13_200,
    )
    .unwrap();
    let (done, said, finished, _) = play(
        &puzzle,
        &s4,
        json!({"index": 4, "pos": false, "let": true}),
        13_200 + 2_500,
    )
    .unwrap();
    assert_eq!(
        (said["end"].clone(), said["next"].clone(), finished),
        (json!("trials"), json!(null), true)
    );
    assert_eq!(
        play(&puzzle, &done, json!({"index": 5}), 20_000).unwrap_err(),
        "game_finished"
    );
}

#[test]
fn one_channel_only_and_the_clock() {
    let puzzle = small("letter");
    let state = ok("n_back.start", json!({"puzzle": puzzle}));
    let view = ok("n_back.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(view["stim"], json!({"index": 0, "let": "C"}));
    let (served, ..) = play(&puzzle, &state, json!({"index": 0, "action": "ready"}), 0).unwrap();
    let (s1, ..) = play(&puzzle, &served, json!({"index": 0}), 4_600).unwrap();
    let (_, said, ..) = play(
        &puzzle,
        &s1,
        json!({"index": 1, "let": true, "pos": true}),
        4_600 + 2_450,
    )
    .unwrap();
    assert_eq!(
        said["verdicts"],
        json!({"let": "hits"}),
        "the position isn't judged"
    );
    // the clock: the end of a trial at the limit is the last; later than its grace is not counted
    let (_, said, finished, _) = play(&puzzle, &s1, json!({"index": 1}), 60_000).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    let (_, said, finished, _) = play(&puzzle, &s1, json!({"index": 1}), 61_500).unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    let (_, said, finished, _) = play(&puzzle, &s1, json!({"index": 1}), 61_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    let (_, said, _, _) = play(&puzzle, &s1, json!({"index": 1}), 59_999).unwrap();
    assert!(said.get("end").is_none());
    // `ready` again starts the stimulus's interval again, with the shorter lead
    let (again, ..) = play(&puzzle, &s1, json!({"index": 1, "action": "ready"}), 10_000).unwrap();
    assert!(play(&puzzle, &again, json!({"index": 1}), 12_000).is_err());
    assert!(play(&puzzle, &again, json!({"index": 1}), 14_600).is_ok());
}

#[test]
fn nothing_beyond_play_here() {
    let puzzle = small("dual");
    let state = ok("n_back.start", json!({"puzzle": puzzle}));
    for call in [
        "n_back.timing",
        "n_back.hints",
        "n_back.waits",
        "n_back.copy",
        "n_back.issues",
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
