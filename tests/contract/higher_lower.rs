//! Higher or Lower against La Promo's Python (`higher_lower_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

fn puzzle_of(case: &Value) -> Value {
    ok(
        "higher_lower.make",
        json!({"seed": 1, "settings": case["settings"], "content": case["content"]}),
    )
}

#[test]
fn higher_lower_plays_match_python() {
    let mut results = std::collections::BTreeSet::new();
    let steps = replay_plays(
        "higher_lower",
        &fixture("higher_lower_play")["plays"],
        puzzle_of,
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "higher_lower.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            assert_eq!(facts["lives"], case["lives"]);
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 200, "{steps} steps");
    assert_eq!(results.len(), 3, "{results:?}");
    println!("higher_lower: {steps} moves agree with Python");
}

#[test]
fn numbers_show_as_pythons_shown_writes_them() {
    let fx = fixture("higher_lower_play");
    let cats = fx["bank"]["categories"].clone();
    let rows = fx["shown"].as_array().unwrap();
    assert!(rows.len() > 300);
    for row in rows {
        let cat = row["cat"].as_str().unwrap();
        let puzzle = ok(
            "higher_lower.make",
            json!({"seed": 1, "content": {"categories": {cat: cats[cat]}, "pairs": [{"cat": cat, "a": ["A", row["value"]], "b": ["B", 0]}]}}),
        );
        let state = ok("higher_lower.start", json!({"puzzle": puzzle}));
        let view = ok(
            "higher_lower.view",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(view["pair"]["a"]["value"], row["text"], "{row}");
    }
}

#[test]
fn pairs_made_from_the_things_are_far_enough_apart_and_spread_over_the_themes() {
    let bank = fixture("higher_lower_play")["bank"].clone();
    for (category, rounds, closeness) in [
        ("all", 15, "mixed"),
        ("lebanon", 9, "easy"),
        ("towers", 12, "hard"),
        ("years", 10, "mixed"),
        ("lb_years", 8, "easy"),
        ("distance", 7, "hard"),
        ("all", 40, "mixed"),
    ] {
        let settings = json!({"category": category, "rounds": rounds, "closeness": closeness});
        let make = |seed: u64| {
            ok(
                "higher_lower.make",
                json!({"seed": seed, "settings": settings, "content": bank}),
            )
        };
        let p = make(4);
        assert_eq!(p, make(4), "the same seed");
        assert_ne!(p["pairs"], make(5)["pairs"], "another seed");
        let pairs = p["pairs"].as_array().unwrap();
        assert_eq!(pairs.len(), rounds, "{category}");
        let mut themes = std::collections::BTreeSet::new();
        for pair in pairs {
            let cat = pair["cat"].as_str().unwrap();
            themes.insert(cat.to_string());
            let theme = &bank["categories"][cat];
            assert!(category == "all" || category == "lebanon" || cat == category);
            if category == "lebanon" {
                assert_eq!(theme["lebanon"], true);
            }
            if category == "all" {
                assert!(theme["lebanon"].is_null());
            }
            let things = bank["items"][cat].as_array().unwrap();
            for side in ["a", "b"] {
                assert!(things.contains(&pair[side]), "a thing of the theme: {pair}");
            }
            assert_ne!(pair["a"][0], pair["b"][0]);
            let (a, b) = (
                pair["a"][1].as_f64().unwrap(),
                pair["b"][1].as_f64().unwrap(),
            );
            if theme["by_years"] == true {
                assert!((a - b).abs() >= 1.0, "{pair}");
            } else {
                assert!(a.max(b) / a.min(b).max(1e-9) >= 1.05, "{pair}");
            }
        }
        if category == "all" || category == "lebanon" {
            assert!(themes.len() >= 3, "{themes:?}");
        }
    }
    for (settings, content) in [
        (json!({"rounds": 4}), bank.clone()),
        (json!({"category": "nothing"}), bank.clone()),
        (json!({}), Value::Null),
        (json!({"lives": 0}), bank.clone()),
    ] {
        assert!(
            fails(
                "higher_lower.make",
                json!({"seed": 1, "settings": settings, "content": content})
            ),
            "{settings}"
        );
    }
}

#[test]
fn the_lives_end_the_game_and_the_answer_waits_off_the_clock() {
    let case = &fixture("higher_lower_play")["plays"][0];
    let p = ok(
        "higher_lower.make",
        json!({"seed": 1, "settings": {"lives": 1, "time_per": 8}, "content": case["content"]}),
    );
    let state = ok("higher_lower.start", json!({"puzzle": p}));
    let a = &p["pairs"][0];
    let up = a["b"][1].as_f64() > a["a"][1].as_f64();
    let (s, said, finished, pause) = moved(
        "higher_lower.move",
        json!({"puzzle": p, "state": state, "move": {"index": 0, "up": up}, "elapsed_ms": 1_000}),
    )
    .unwrap();
    assert_eq!(
        (
            said["last"]["result"].clone(),
            finished,
            pause,
            said["reveal_ms"].clone()
        ),
        (json!("right"), false, 1_100, json!(1_100))
    );
    let (_, said, finished, pause) = moved(
        "higher_lower.move",
        json!({"puzzle": p, "state": s, "move": {"index": 1, "up": null}, "elapsed_ms": 9_000}),
    )
    .unwrap();
    assert_eq!(
        (said["lives"].clone(), finished, pause),
        (json!(0), true, 0)
    );
    assert_eq!(
        moved("higher_lower.move", json!({"puzzle": p, "state": state, "move": {"index": 1, "up": true}, "elapsed_ms": 1_000})).unwrap_err(),
        "wrong_pair"
    );
}
