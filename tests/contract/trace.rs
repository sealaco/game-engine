//! Trace against La Promo's Python (`trace_play.json`) and on its own.

use super::{fixture, moved, ok, replay};
use game_engine::trace::{self, Puzzle, Settings};
use serde_json::{Value, json};
use std::collections::HashSet;

fn puzzle_of(v: &Value) -> Puzzle {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn trace_paths_get_their_grid_difficulty_and_times_from_the_settings_like_python() {
    let mut paths = 0;
    for case in fixture("trace_play").as_array().unwrap() {
        let settings: Settings = serde_json::from_value(case["settings"].clone()).unwrap();
        let puzzle = puzzle_of(&case["puzzle"]);
        for (i, (round, spares)) in puzzle.rounds.iter().zip(&puzzle.spares).enumerate() {
            for (v, r) in std::iter::once(round).chain(spares).enumerate() {
                paths += 1;
                let (pts, _, _) = trace::make_grid(&r.kind);
                assert_eq!(r.kind, settings.grid_at(i), "grid of path {i}");
                let lines = trace::straight_lines(&pts, &r.path);
                let loops = r.path.len() - r.path.iter().collect::<HashSet<_>>().len();
                assert_eq!(
                    r.preview_ms,
                    settings.preview_ms(i, lines),
                    "preview of path {i}"
                );
                assert_eq!(
                    r.show_ms,
                    settings.show_ms(i, lines, r.path.len() - 1),
                    "show of path {i}"
                );
                assert_eq!(
                    r.limit_ms,
                    settings.limit_ms(r.path.len(), loops),
                    "limit of path {i}"
                );
                let load = trace::path_load(&pts, &r.path);
                let want = case["loads"][i][v].as_f64().unwrap();
                assert!(
                    (load - want).abs() < 1e-9,
                    "load {load} of path {i}, Python's {want}"
                );
            }
        }
    }
    println!("trace: {paths} paths' difficulty and times agree with Python");
}

#[test]
fn trace_strokes_match_python() {
    let (mut steps, mut ends) = (0, 0);
    for case in fixture("trace_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("trace", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok("trace.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(
            (&facts["traced"], &facts["lost"], &facts["why"]),
            (&case["traced"], &case["lost"], &case["why"])
        );
        assert_eq!(
            ok("trace.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        ends += usize::from(!case["why"].is_null());
    }
    println!("trace: {steps} strokes agree with Python ({ends} runs ended by a miss)");
}

fn made(seed: u64, settings: &Value) -> Value {
    ok("trace.make", json!({"seed": seed, "settings": settings}))
}

#[test]
fn trace_runs_are_made_from_the_seed_and_every_path_can_be_traced() {
    for (seed, settings) in [
        (1u64, json!({})),
        (
            2,
            json!({"grid": "hex", "revisit": true, "hazards": 3, "lives": 4, "target": 12}),
        ),
        (
            3,
            json!({"grid": "5", "hazards": 2, "coal_ends_run": false, "turn": "mix"}),
        ),
        (
            4,
            json!({"twist_from": 2, "twist_odds": 100, "twist_max": 2, "twist_two": 100, "twist_mirror": true, "twist_back": true, "twist_ink": true, "target": 15}),
        ),
        (
            5,
            json!({"direction": "order", "grid": "3", "target": 6, "load_start": 1.0, "load_end": 20.0}),
        ),
    ] {
        let puzzle = made(seed, &settings);
        assert_eq!(puzzle, made(seed, &settings), "the same seed");
        assert_ne!(puzzle, made(seed + 1000, &settings), "another seed");
        let s: Settings = serde_json::from_value(settings.clone()).unwrap();
        let p = puzzle_of(&puzzle);
        assert_eq!(
            p.rounds.len(),
            settings["target"].as_u64().unwrap_or(20) as usize
        );
        assert_eq!(p.spares.len(), p.rounds.len());
        for (i, round) in p.rounds.iter().enumerate() {
            assert_eq!(
                p.spares[i].len(),
                p.lives - 1,
                "a spare path a life after the first"
            );
            for r in std::iter::once(round).chain(&p.spares[i]) {
                let (pts, nbrs, _) = trace::make_grid(&r.kind);
                assert_eq!(r.kind, s.grid_at(i));
                assert!(
                    r.path.len() >= 2 && r.path[0] != r.path[r.path.len() - 1],
                    "two different ends"
                );
                assert!(
                    r.path.windows(2).all(|w| nbrs[w[0]].contains(&w[1])),
                    "one step a line"
                );
                assert!(
                    r.hazards.iter().all(|h| !r.path.contains(h)),
                    "coal off the path"
                );
                assert!(r.hazards.len() <= settings["hazards"].as_u64().unwrap_or(0) as usize);
                assert!(r.path.len() <= 16 && pts.len() > r.path.len());
                // the path itself, from the end the direction allows, is the stroke that traces it
                let reverse = r.back || p.direction == "reverse";
                let forward = trace::judge(&p.direction, r, &r.path);
                assert_eq!(
                    forward,
                    if reverse { "start" } else { "done" },
                    "path {i}: {:?}",
                    r.twists
                );
                let mut backwards = r.path.clone();
                backwards.reverse();
                let from_end = trace::judge(&p.direction, r, &backwards);
                assert_eq!(
                    from_end,
                    if p.direction == "order" && !r.back {
                        "start"
                    } else {
                        "done"
                    }
                );
                // twists: none before `twist_from`, no more than `twist_max`, one turn of the board at most
                assert!(r.twists.len() <= s.twist_max);
                if i + 1 < s.twist_from.max(1) || s.twist_from == 0 {
                    assert!(
                        r.twists.is_empty(),
                        "no twists before path {}",
                        s.twist_from
                    );
                }
                assert!(
                    r.twists
                        .iter()
                        .filter(|t| ["quarter", "half", "mirror"].contains(&t.as_str()))
                        .count()
                        <= 1
                );
                assert_eq!(r.back, r.twists.iter().any(|t| t == "back"));
                assert_eq!(r.ink, r.twists.iter().any(|t| t == "ink"));
                assert_eq!(r.gap_ms, if r.twists.is_empty() { 250 } else { 1100 });
            }
        }
        // tracing every path in time wins the run, with no life lost
        let mut state = ok("trace.start", json!({"puzzle": puzzle}));
        let mut since = 0;
        for (i, r) in p.rounds.iter().enumerate() {
            let before = 250
                + r.show_ms
                + if state["waived"] == true {
                    0
                } else {
                    r.gap_ms - 250 + if r.turn.is_some() { 850 } else { 0 }
                };
            let trail = if r.back {
                r.path.iter().rev().copied().collect::<Vec<_>>()
            } else {
                r.path.clone()
            };
            let mv = json!({"round": i, "try": 0, "trail": trail});
            let (next, answer, finished, pause) = moved(
                "trace.move",
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": since + before}),
            )
            .unwrap_or_else(|e| panic!("path {i} refused: {e}"));
            assert_eq!(answer["result"], "ok", "path {i}: {answer}");
            assert_eq!(finished, i + 1 == p.rounds.len());
            assert_eq!(
                pause,
                p.rounds.get(i + 1).map_or(0, |n| n.gap_ms - 250
                    + if n.turn.is_some() { 850 } else { 0 })
            );
            since += before;
            state = next;
        }
        let facts = ok("trace.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(
            (&facts["traced"], &facts["lost"], &facts["why"]),
            (&json!(p.rounds.len()), &json!(0), &json!(null))
        );
    }
}

#[test]
fn trace_misses_cost_a_life_serve_a_spare_and_coal_or_the_last_life_ends_the_run() {
    let settings = json!({"hazards": 2, "lives": 3, "coal_ends_run": true, "target": 6});
    let puzzle = made(9, &settings);
    let p = puzzle_of(&puzzle);
    let state = ok("trace.start", json!({"puzzle": puzzle}));
    let r0 = &p.rounds[0];
    let at = 250 + r0.show_ms;
    // a lifted finger: a life lost, the spare path served, a reveal's pause
    let lifted = json!({"round": 0, "try": 0, "trail": [r0.path[0]]});
    let (one, answer, finished, pause) = moved(
        "trace.move",
        json!({"puzzle": puzzle, "state": state, "move": lifted, "elapsed_ms": at}),
    )
    .unwrap();
    assert_eq!(
        (
            answer["why"].clone(),
            answer["lives_left"].clone(),
            finished
        ),
        (json!("lifted"), json!(2), false)
    );
    assert_eq!(answer["path"], json!(r0.path));
    assert_eq!(answer["next"]["try"], 1);
    assert_eq!(answer["next"]["path"], json!(p.spares[0][0].path));
    assert_eq!(
        pause,
        1600 + (p.spares[0][0].gap_ms - 250)
            + if p.spares[0][0].turn.is_some() {
                850
            } else {
                0
            }
    );
    // the old path is no longer the one on screen
    let again = moved(
        "trace.move",
        json!({"puzzle": puzzle, "state": one, "move": lifted, "elapsed_ms": at + 5_000}),
    );
    assert_eq!(again.unwrap_err(), "not_current");
    // coal ends the run at once, whatever lives are left
    let coal = json!({"round": 0, "try": 0, "trail": [r0.hazards[0]]});
    let (over, answer, finished, _) = moved(
        "trace.move",
        json!({"puzzle": puzzle, "state": state, "move": coal, "elapsed_ms": at}),
    )
    .unwrap();
    assert_eq!(
        (
            answer["why"].clone(),
            answer["lives_left"].clone(),
            finished,
            over["why"].clone()
        ),
        (json!("hazard"), json!(3), true, json!("hazard"))
    );
    assert_eq!(
        moved(
            "trace.move",
            json!({"puzzle": puzzle, "state": over, "move": coal, "elapsed_ms": at})
        )
        .unwrap_err(),
        "game_finished"
    );
    // a stroke before the path has shown is refused, not counted
    let early = moved(
        "trace.move",
        json!({"puzzle": puzzle, "state": state, "move": lifted, "elapsed_ms": at - 251}),
    );
    assert_eq!(early.unwrap_err(), "too_early");
    // the third miss in a row is the last life
    let mut s = state;
    let mut clock = at;
    for miss in 0..3 {
        let r = if miss == 0 {
            &p.rounds[0]
        } else {
            &p.spares[0][miss - 1]
        };
        let mv = json!({"round": 0, "try": miss, "trail": [r.path[0]]});
        let (next, answer, finished, _) = moved(
            "trace.move",
            json!({"puzzle": puzzle, "state": s, "move": mv, "elapsed_ms": clock}),
        )
        .unwrap();
        assert_eq!(finished, miss == 2, "miss {miss}");
        assert_eq!(answer["lives_left"], 2 - miss);
        clock += 250 + 20_000;
        s = next;
    }
    assert_eq!(
        ok("trace.result", json!({"puzzle": puzzle, "state": s}))["lost"],
        3
    );
    assert!(fails_make(&json!({"target": 3})), "a run is 5 to 60 paths");
    assert!(fails_make(&json!({"grid": "7"})));
}

fn fails_make(settings: &Value) -> bool {
    super::fails("trace.make", json!({"seed": 1, "settings": settings}))
}
