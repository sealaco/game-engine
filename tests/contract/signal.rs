//! Signal against La Promo's Python (`signal_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};

#[test]
fn signal_plays_match_python() {
    let (mut steps, mut early) = (0, 0);
    for case in fixture("signal_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("signal", puzzle, case, &["points_round"], |_| false);
        steps += n;
        let facts = ok("signal.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["results"], case["results"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok("signal.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        let timing = ok("signal.timing", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(timing, case["timing"]);
        early += usize::from(!timing["fast_play"].as_object().unwrap().is_empty());
    }
    assert!(
        early >= 3,
        "plays that answered while the screens showed: {early}"
    );
    println!("signal: {steps} moves agree with Python ({early} plays answered early)");
}

fn made(seed: u64, settings: Value) -> Value {
    ok("signal.make", json!({"seed": seed, "settings": settings}))
}

fn rows(list: &[(&str, u64)]) -> Value {
    json!(
        list.iter()
            .map(|(rule, screens)| json!({"rule": rule, "screens": screens}))
            .collect::<Vec<_>>()
    )
}

/// The numbers a screen keeps under the round's rule, worked out again from what the screen shows.
fn kept(round: &Value, screen: &Value) -> Vec<String> {
    let mut items: Vec<&Value> = screen["items"].as_array().unwrap().iter().collect();
    items.sort_by_key(|i| i["at"].as_u64().unwrap());
    let (mut rule, mut colour) = (round["rule"].as_str().unwrap(), round["colour"].as_str());
    if rule == "cue" || rule == "mix" {
        (rule, colour) = if screen["cue"] == "flash" {
            ("flash", None)
        } else {
            ("colour", screen["cue"].as_str())
        };
    }
    items
        .into_iter()
        .filter(|i| match rule {
            "all" => true,
            "flash" => i["flash"] == true,
            "except" => i["colour"].as_str() != colour,
            _ => i["colour"].as_str() == colour,
        })
        .map(|i| i["n"].as_str().unwrap().to_string())
        .collect()
}

fn answer_of(round: &Value) -> String {
    let mut numbers: Vec<String> = round["screens"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| kept(round, s))
        .collect();
    if round["backwards"] == true {
        numbers.reverse();
    }
    numbers.concat()
}

#[test]
fn rounds_keep_what_their_rule_names_and_the_level_sets_the_pace() {
    let every = rows(&[
        ("all", 4),
        ("colour", 7),
        ("flash", 7),
        ("except", 7),
        ("pick", 4),
        ("cue", 5),
        ("mix", 6),
    ]);
    let mut seen = std::collections::BTreeSet::new();
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"level": "easy", "rounds": every})),
        (
            3,
            json!({"level": "medium", "rounds": every, "rule_ms": 3000}),
        ),
        (
            4,
            json!({"level": "hard", "rounds": rows(&[("all", 6), ("colour", 6), ("flash", 5), ("except", 5), ("pick", 4), ("cue", 4), ("mix", 5)])}),
        ),
        (
            5,
            json!({"level": "hard", "rounds": rows(&[("mix", 7), ("cue", 2), ("all", 2)]), "time_limit_s": 30}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let level = settings["level"].as_str().unwrap_or("medium");
        assert_eq!(puzzle["level"], json!(level));
        assert_eq!(
            (puzzle["reveal_ms"].clone(), puzzle["rule_ms"].clone()),
            (
                json!(1_600),
                json!(settings["rule_ms"].as_i64().unwrap_or(2_200))
            )
        );
        let (screen_ms, gap, lead, colours, on_screen, two, back, plus) = match level {
            "easy" => (1_200, 300, 600, 2, 2, 0, 0, -1),
            "medium" => (900, 250, 400, 3, 3, 0, 0, 0),
            _ => (700, 200, 150, 4, 4, 30, 1, 1),
        };
        let palette = ["blue", "orange", "green", "pink"];
        let wanted = settings["rounds"].as_array().cloned().unwrap_or_else(|| {
            rows(&[
                ("all", 4),
                ("all", 5),
                ("colour", 7),
                ("flash", 7),
                ("except", 7),
                ("pick", 4),
                ("cue", 5),
                ("mix", 6),
            ])
            .as_array()
            .unwrap()
            .clone()
        });
        let rounds = puzzle["rounds"].as_array().unwrap();
        assert_eq!(rounds.len(), wanted.len());
        for (i, (round, row)) in rounds.iter().zip(&wanted).enumerate() {
            let rule = row["rule"].as_str().unwrap();
            assert_eq!(round["rule"], row["rule"]);
            seen.insert(rule.to_string());
            let screens = round["screens"].as_array().unwrap();
            let want = (row["screens"].as_i64().unwrap() + plus).clamp(2, 12) as usize;
            assert_eq!(screens.len(), want, "{rule} screens");
            assert_eq!(
                (
                    round["screen_ms"].clone(),
                    round["gap_ms"].clone(),
                    round["cue_lead_ms"].clone()
                ),
                (
                    json!(screen_ms),
                    json!(gap),
                    json!(if rule == "cue" || rule == "mix" {
                        lead
                    } else {
                        0
                    })
                )
            );
            assert_eq!(
                round["backwards"],
                json!(i + back >= rounds.len()),
                "the last {back} rounds go backwards"
            );
            assert_eq!(
                round["colour"].is_string(),
                ["colour", "except", "pick"].contains(&rule)
            );
            for screen in screens {
                let items = screen["items"].as_array().unwrap();
                let multi = ["pick", "cue", "mix"].contains(&rule);
                assert_eq!(items.len(), if multi { on_screen } else { 1 });
                assert_eq!(screen["cue"].is_string(), rule == "cue" || rule == "mix");
                let cells: std::collections::BTreeSet<u64> =
                    items.iter().map(|i| i["at"].as_u64().unwrap()).collect();
                assert_eq!(cells.len(), items.len(), "each number in its own cell");
                let mut numbers: Vec<&str> =
                    items.iter().map(|i| i["n"].as_str().unwrap()).collect();
                numbers.sort_unstable();
                numbers.dedup();
                assert_eq!(numbers.len(), items.len(), "no number twice on a screen");
                for it in items {
                    assert!(
                        it["n"].as_str().unwrap().len() <= 2
                            && (two > 0 || it["n"].as_str().unwrap().len() == 1)
                    );
                    assert!(
                        it["colour"].is_null() == (rule == "all")
                            && it["colour"]
                                .as_str()
                                .is_none_or(|c| palette[..colours].contains(&c))
                    );
                }
                if multi {
                    assert_eq!(kept(round, screen).len(), 1, "one kept a screen: {screen}");
                }
            }
            assert_eq!(
                round["answer"],
                json!(answer_of(round)),
                "{rule} round {i}: {round}"
            );
            assert!(round["answer"].as_str().unwrap().len() <= 12);
            if rule == "flash" {
                assert!(
                    screens
                        .iter()
                        .filter(|s| s["items"][0]["flash"] == true)
                        .count()
                        >= 2
                );
            }
            // the view hides the answer and gives a slot a number
            let state = ok("signal.start", json!({"puzzle": puzzle}));
            let mut here = state.clone();
            here["round"] = json!(i);
            let view = ok("signal.view", json!({"puzzle": puzzle, "state": here}))["round"].clone();
            assert!(view.get("answer").is_none());
            assert_eq!(
                view["slots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s.as_u64().unwrap())
                    .sum::<u64>(),
                round["answer"].as_str().unwrap().len() as u64
            );
        }
    }
    assert_eq!(seen.len(), 7, "every rule: {seen:?}");
    for bad in [
        json!({"level": "expert"}),
        json!({"rounds": rows(&[("keep", 4)])}),
        json!({"rounds": rows(&[("all", 1)])}),
        json!({"rounds": []}),
        json!({"rule_ms": 500}),
        json!({"rounds": rows(&[("all", 10)]), "level": "hard"}),
    ] {
        assert!(
            fails("signal.make", json!({"seed": 1, "settings": bad})),
            "{bad}"
        );
    }
}

/// Two rounds. Round one keeps the blue numbers of its three screens ("12" and "7": answer "127");
/// a rule card of 1,000 ms and screens of 500 + 100 ms make its wait 1,000 + 3 × 600 = 2,800 ms.
/// Round two (backwards, two screens, all numbers: "48" then "3") waits 1,600 more for the result:
/// 3,800 ms.
fn small() -> Value {
    let item = |n: &str, colour: &str| json!({"n": n, "colour": colour, "flash": false, "at": 0});
    let round = |rule: &str, colour: Value, back: bool, screens: Vec<Value>, answer: &str| {
        json!({"rule": rule, "colour": colour, "backwards": back, "screens": screens, "screen_ms": 500, "gap_ms": 100,
               "cue_lead_ms": 0, "answer": answer})
    };
    json!({"level": "medium", "rule_ms": 1000, "reveal_ms": 1600, "time_limit_s": 30,
           "rounds": [round("colour", json!("blue"), false, vec![json!({"items": [item("12", "blue")], "cue": null}), json!({"items": [item("5", "pink")], "cue": null}), json!({"items": [item("7", "blue")], "cue": null})], "127"),
                      round("all", json!(null), true, vec![json!({"items": [item("3", "green")], "cue": null}), json!({"items": [item("48", "green")], "cue": null})], "483")]})
}

fn play(
    puzzle: &Value,
    state: &Value,
    mv: Value,
    ms: i64,
) -> Result<(Value, Value, bool, i64), String> {
    moved(
        "signal.move",
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
    )
}

fn waiting(puzzle: &Value, state: &Value, ms: i64) -> Value {
    ok(
        "signal.waits",
        json!({"puzzle": puzzle, "state": state, "elapsed_ms": ms}),
    )
}

#[test]
fn the_rounds_wait_comes_off_the_clock_and_typing_is_judged_by_digits_in_place() {
    let puzzle = small();
    let state = ok("signal.start", json!({"puzzle": puzzle}));
    let view = ok("signal.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        (
            view["round"]["slots"].clone(),
            view["round"]["shown_ms"].clone(),
            view["rounds"].clone()
        ),
        (json!([2, 1]), json!(0), json!(2))
    );
    assert_eq!(
        waiting(&puzzle, &state, 1_000),
        json!({"waiting_ms": 1_000, "played_ms": 0})
    );
    assert_eq!(
        waiting(&puzzle, &state, 2_800),
        json!({"waiting_ms": 2_800, "played_ms": 0})
    );
    assert_eq!(
        waiting(&puzzle, &state, 5_000),
        json!({"waiting_ms": 2_800, "played_ms": 2_200})
    );
    for bad in [
        json!({"round": 0, "typed": "1273"}),
        json!({"round": 0, "typed": "12a"}),
        json!({"round": 0, "typed": 127}),
        json!({"round": 0, "typed": null}),
        json!({"round": 0, "typed": "١٢٧"}),
    ] {
        assert_eq!(
            play(&puzzle, &state, bad, 5_000).unwrap_err(),
            "invalid_answer"
        );
    }
    assert_eq!(
        play(&puzzle, &state, json!({"round": 1, "typed": "483"}), 5_000).unwrap_err(),
        "wrong_round"
    );
    assert_eq!(
        play(&puzzle, &state, json!({"typed": "1"}), 5_000).unwrap_err(),
        "invalid_move"
    );
    for (typed, right) in [
        ("127", 3),
        ("12", 2),
        ("", 0),
        ("172", 1),
        ("128", 2),
        ("027", 2),
    ] {
        let (_, said, ..) =
            play(&puzzle, &state, json!({"round": 0, "typed": typed}), 5_000).unwrap();
        assert_eq!(
            (
                said["right"].clone(),
                said["answer"].clone(),
                said["digits"].clone()
            ),
            (json!(right), json!("127"), json!(3)),
            "{typed}"
        );
    }
    // typed at 5,000: the 2,800 ms wait is off the clock, so it took 2,200 ms from when it could start
    let (s1, said, finished, pause) =
        play(&puzzle, &state, json!({"round": 0, "typed": "127"}), 5_000).unwrap();
    assert_eq!(
        (
            finished,
            pause,
            said["next"]["index"].clone(),
            said["next"]["shown_ms"].clone()
        ),
        (false, 2_800, json!(1), json!(2_200))
    );
    assert!(
        said["next"].get("answer").is_none(),
        "the next round's answer stays hidden"
    );
    assert_eq!(said["next"]["slots"], json!([2, 1]));
    // round two waits from when it was served (2,200 on the clock): the result, its rule card, its screens
    assert_eq!(
        waiting(&puzzle, &s1, 2_200),
        json!({"waiting_ms": 0, "played_ms": 2_200})
    );
    assert_eq!(
        waiting(&puzzle, &s1, 3_400),
        json!({"waiting_ms": 1_200, "played_ms": 2_200})
    );
    assert_eq!(
        waiting(&puzzle, &s1, 9_000),
        json!({"waiting_ms": 3_800, "played_ms": 5_200})
    );
    // typed 500 ms in, before the screens were over: 500 ms off, and it says it was early
    let (early, ..) = play(&puzzle, &state, json!({"round": 0, "typed": "127"}), 500).unwrap();
    let facts = ok("signal.result", json!({"puzzle": puzzle, "state": early}));
    assert_eq!(
        facts["results"],
        json!([{"typed": "127", "right": 3, "ms": 0, "early": true}])
    );
    let (done, said, finished, pause) =
        play(&puzzle, &s1, json!({"round": 1, "typed": "483"}), 9_000).unwrap();
    assert_eq!(
        (said["end"].clone(), finished, pause),
        (json!("rounds"), true, 3_800)
    );
    let facts = ok("signal.result", json!({"puzzle": puzzle, "state": done}));
    assert_eq!(
        (facts["whole"].clone(), facts["right_digits"].clone()),
        (json!(2), json!(6))
    );
    assert_eq!(
        facts["results"],
        json!([{"typed": "127", "right": 3, "ms": 2_200, "early": false}, {"typed": "483", "right": 3, "ms": 3_000, "early": false}])
    );
    let reveal = ok("signal.reveal", json!({"puzzle": puzzle, "state": s1}));
    assert_eq!(
        reveal["rounds"][1],
        json!({"rule": "all", "colour": null, "backwards": true, "answer": "483", "typed": null, "right": 0})
    );
}

#[test]
fn the_typing_clock_ends_the_game_with_its_grace() {
    let puzzle = small();
    let state = ok("signal.start", json!({"puzzle": puzzle}));
    // the clock is the elapsed time less the 2,800 ms wait: 30 s of typing and 1.5 s of grace
    let (_, said, finished, pause) = play(
        &puzzle,
        &state,
        json!({"round": 0, "typed": "127"}),
        2_800 + 30_000,
    )
    .unwrap();
    assert_eq!(
        (said["end"].clone(), finished, pause),
        (json!("time"), true, 2_800)
    );
    let (_, said, finished, _) = play(
        &puzzle,
        &state,
        json!({"round": 0, "typed": "127"}),
        2_800 + 31_500,
    )
    .unwrap();
    assert_eq!((said["end"].clone(), finished), (json!("time"), true));
    let (over, said, finished, pause) = play(
        &puzzle,
        &state,
        json!({"round": 0, "typed": "127"}),
        2_800 + 31_501,
    )
    .unwrap();
    assert_eq!(
        (said["time_up"].clone(), finished, pause),
        (json!(true), true, 2_800),
        "the wait is off the clock even then"
    );
    assert_eq!(
        play(&puzzle, &over, json!({"round": 0, "typed": "1"}), 40_000).unwrap_err(),
        "game_finished"
    );
    let (_, said, finished, _) = play(
        &puzzle,
        &state,
        json!({"round": 0, "typed": "127"}),
        2_800 + 29_999,
    )
    .unwrap();
    assert_eq!((said.get("end").is_some(), finished), (false, false));
}

#[test]
fn an_answer_before_the_screens_are_over_is_flagged_and_other_calls_are_not_offered() {
    let puzzle = small();
    let state = ok("signal.start", json!({"puzzle": puzzle}));
    let timing = |state: &Value| ok("signal.timing", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(timing(&state), json!({"min_time_ms": 0, "fast_play": {}}));
    let (early, ..) = play(&puzzle, &state, json!({"round": 0, "typed": "127"}), 2_799).unwrap();
    assert_eq!(
        timing(&early)["fast_play"],
        json!({"typed_while_shown": "1 round(s) answered while showing"})
    );
    let (on_time, ..) = play(&puzzle, &state, json!({"round": 0, "typed": "127"}), 2_800).unwrap();
    assert_eq!(timing(&on_time)["fast_play"], json!({}));
    for call in [
        "signal.hints",
        "signal.copy",
        "signal.issues",
        "signal.waiting",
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
