//! Pixel Art's contract calls against La Promo's Python (`pixel_art_play.json`) and on their own.

use super::{fails, fixture, ok, replay_plays};
use serde_json::json;

#[test]
fn pixel_art_plays_match_python() {
    let steps = replay_plays(
        "pixel_art",
        &fixture("pixel_art_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |case, puzzle, state| {
            let facts = ok(
                "pixel_art.result",
                json!({"puzzle": puzzle, "state": state}),
            );
            for (key, want) in case["result"].as_object().unwrap() {
                assert_eq!(facts[key], *want, "{key}");
            }
            let start = ok("pixel_art.start", json!({"puzzle": puzzle}));
            let timing = ok(
                "pixel_art.timing",
                json!({"puzzle": puzzle, "state": start}),
            );
            assert_eq!(timing, case["timing"]);
            let solved = ok("pixel_art.solve", json!({"puzzle": puzzle}));
            assert_eq!(solved["cells"], case["solve"]["cells"]);
            assert_eq!(solved["solved"], case["solve"]["solved"]);
        },
    );
    assert!(steps > 150, "{steps} strokes");
    println!("pixel_art: {steps} moves agree with Python");
}

#[test]
fn pictures_made_from_a_seed_are_solved_by_filling_them() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"size": 5, "show_mistakes": false})),
        (3, json!({"size": 15, "lives": 0, "auto_cross": false})),
    ] {
        let ask = json!({"seed": seed, "settings": settings});
        let puzzle = ok("pixel_art.make", ask.clone());
        assert_eq!(puzzle, ok("pixel_art.make", ask));
        let n = puzzle["size"].as_u64().unwrap() as usize;
        let cells: Vec<_> = (0..n)
            .flat_map(|r| (0..n).map(move |c| (r, c)))
            .filter(|&(r, c)| puzzle["picture"][r][c] == 1)
            .map(|(r, c)| json!([r, c]))
            .collect();
        let state = ok("pixel_art.start", json!({"puzzle": puzzle}));
        let got = ok(
            "pixel_art.move",
            json!({"puzzle": puzzle, "state": state, "move": {"from": 0, "to": 1, "cells": cells}, "elapsed_ms": 9000}),
        );
        assert_eq!(got["answer"]["result"], "solved");
        assert_eq!(got["finished"], true);
    }
    assert!(fails(
        "pixel_art.make",
        json!({"seed": 1, "settings": {"size": 7}})
    ));
}

#[test]
fn an_icon_comes_from_the_icons_the_caller_gives() {
    let fx = fixture("pixel_art_play");
    for size in [5, 10, 15] {
        let puzzle = ok(
            "pixel_art.make",
            json!({"seed": 9, "settings": {"size": size, "source": "icons"}, "content": fx["icons"]}),
        );
        let named = puzzle["name"].as_str().unwrap();
        let icon = fx["icons"]["icons"][size.to_string()]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == named)
            .unwrap();
        let rows: Vec<&str> = icon["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                assert_eq!(puzzle["picture"][r][c], i32::from(ch != '.'));
                assert_eq!(puzzle["colours"][r][c].is_null(), ch == '.');
            }
        }
    }
    assert!(fails(
        "pixel_art.make",
        json!({"seed": 1, "settings": {"size": 5, "source": "icons"}})
    ));
}
