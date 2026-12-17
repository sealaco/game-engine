//! Flip Arrows against La Promo's Python (`flip_arrows_play.json`) and on its own.

use super::{fixture, moved, ok, replay, timing_matches};
use serde_json::{Value, json};

#[test]
fn flip_arrows_plays_match_python() {
    let (mut steps, mut ends, mut quick) = (0, 0, 0);
    for case in fixture("flip_arrows_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        // the points end a game at 1,000: that is the caller's, the engine goes on
        let top = |rec: &Value| rec["response"]["end"] == "top";
        let (state, n) = replay("flip_arrows", puzzle, case, &["arrows"], top);
        steps += n;
        if case["end"] != "top" {
            let facts = ok(
                "flip_arrows.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(facts["end"], case["end"]);
            ends += 1;
            let reveal = ok(
                "flip_arrows.reveal",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(reveal, case["reveal"]);
            // forty answers or more at a mean gap under 200 ms are quicker than a person plays
            quick += usize::from(timing_matches(
                "flip_arrows",
                puzzle,
                &state,
                &case["timing"],
            ));
        }
    }
    assert!(quick >= 6, "quick play flagged: {quick}");
    println!(
        "flip_arrows: {steps} moves agree with Python ({ends} games to their end, {quick} flagged as quick)"
    );
}

#[test]
fn flip_arrows_makes_arrows_for_the_clock_and_a_perfect_run_ends_on_the_last() {
    for (seed, limit, yellow) in [(1u64, 20, 0), (2, 40, 35), (3, 120, 80)] {
        let settings = json!({"time_limit_s": limit, "yellow_pct": yellow});
        let puzzle = ok(
            "flip_arrows.make",
            json!({"seed": seed, "settings": settings}),
        );
        assert_eq!(
            puzzle,
            ok(
                "flip_arrows.make",
                json!({"seed": seed, "settings": settings})
            )
        );
        let arrows = puzzle["arrows"].as_array().unwrap();
        assert_eq!(arrows.len(), limit * 5);
        let yellows = arrows.iter().filter(|a| a["yellow"] == true).count() as f64;
        let share = yellows / arrows.len() as f64 * 100.0;
        assert!(
            (share - yellow as f64).abs() < 12.0,
            "{share}% yellow of {yellow}%"
        );
        let mut state = ok("flip_arrows.start", json!({"puzzle": puzzle}));
        for (i, a) in arrows.iter().enumerate() {
            let dir = a["dir"].as_str().unwrap();
            let way = match (dir, a["yellow"] == true) {
                ("up", false) | ("down", true) => "up",
                ("down", false) | ("up", true) => "down",
                ("left", false) | ("right", true) => "left",
                _ => "right",
            };
            let (next, answer, finished, _) = moved(
                "flip_arrows.move",
                json!({"puzzle": puzzle, "state": state, "move": {"index": i, "answer": way}, "elapsed_ms": 100 * i}),
            )
            .unwrap();
            assert_eq!(answer["result"], "right");
            assert_eq!(finished, i + 1 == arrows.len(), "arrow {i}");
            state = next;
        }
        let facts = ok(
            "flip_arrows.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (&facts["right"], &facts["wrong"], &facts["end"]),
            (&json!(arrows.len()), &json!(0), &json!("arrows"))
        );
        assert_eq!(facts["best_streak"], arrows.len());
    }
}
