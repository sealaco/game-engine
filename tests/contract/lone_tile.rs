//! Lone Tile against La Promo's Python (`lone_tile_play.json`) and on its own.

use super::{fixture, moved, ok, replay};
use serde_json::json;
use std::collections::HashMap;

#[test]
fn lone_tile_plays_match_python() {
    let mut steps = 0;
    for case in fixture("lone_tile_play").as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("lone_tile", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "lone_tile.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["taps"], case["taps"]);
        assert_eq!(facts["rounds"], puzzle["rounds"].as_array().unwrap().len());
        assert_eq!(
            ok(
                "lone_tile.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!("lone_tile: {steps} moves agree with Python");
}

#[test]
fn lone_tile_boards_have_one_tile_without_a_twin_and_grow() {
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"rounds": 15, "first_pairs": 12})),
        (3, json!({"rounds": 3, "first_pairs": 2})),
    ] {
        let made = || {
            ok(
                "lone_tile.make",
                json!({"seed": seed, "settings": settings}),
            )
        };
        let puzzle = made();
        assert_eq!(puzzle, made());
        let first = settings["first_pairs"].as_u64().unwrap_or(4) as usize;
        for (n, round) in puzzle["rounds"].as_array().unwrap().iter().enumerate() {
            let tiles = round["tiles"].as_array().unwrap();
            assert_eq!(tiles.len(), 2 * (first + n) + 1, "one more pair each round");
            let mut count: HashMap<(String, String), usize> = HashMap::new();
            for t in tiles {
                *count
                    .entry((t["shape"].to_string(), t["color"].to_string()))
                    .or_default() += 1;
                assert!((-40..=40).contains(&t["turn"].as_i64().unwrap()));
                assert!((75..=110).contains(&t["size"].as_i64().unwrap()));
            }
            // a square and a diamond of one colour could pass for twins: never both on a board
            for colour in ["lime", "pink", "cyan", "sunny", "lilac", "orange"] {
                let of = |shape: &str| {
                    tiles
                        .iter()
                        .any(|t| t["shape"] == shape && t["color"] == colour)
                };
                assert!(
                    !(of("square") && of("diamond")),
                    "round {n}: {colour} square and diamond"
                );
            }
            let lone = &tiles[round["lone"].as_u64().unwrap() as usize];
            assert_eq!(
                count[&(lone["shape"].to_string(), lone["color"].to_string())],
                1
            );
            assert_eq!(
                count.values().filter(|&&c| c == 1).count(),
                1,
                "only one tile alone"
            );
            assert!(count.values().all(|&c| c <= 2));
        }
        // finding every lone tile finishes the game with no misses
        let mut state = ok("lone_tile.start", json!({"puzzle": puzzle}));
        let rounds = puzzle["rounds"].as_array().unwrap();
        for (i, round) in rounds.iter().enumerate() {
            let mv = json!({"round": i, "tile": round["lone"]});
            let (next, answer, finished, pause) = moved(
                "lone_tile.move",
                json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": 1000 * (i + 1)}),
            )
            .unwrap();
            assert_eq!(answer["right"], true);
            assert_eq!(
                (finished, pause),
                (
                    i + 1 == rounds.len(),
                    if i + 1 == rounds.len() { 0 } else { 350 }
                )
            );
            assert_eq!(answer["next"].is_null(), finished);
            state = next;
        }
        let facts = ok(
            "lone_tile.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            (&facts["found"], &facts["misses"]),
            (&json!(rounds.len()), &json!(0))
        );
        let again = moved(
            "lone_tile.move",
            json!({"puzzle": puzzle, "state": state, "move": {"round": 0, "tile": 0}}),
        );
        assert_eq!(again.unwrap_err(), "game_finished");
    }
}
