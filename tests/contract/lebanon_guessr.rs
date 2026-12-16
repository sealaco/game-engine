//! Lebanon Guessr against La Promo's Python (`lebanon_guessr_play.json`) and on its own.

use super::{check_copy, codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn lebanon_guessr_plays_match_python() {
    let mut results = std::collections::BTreeSet::new();
    let steps = replay_plays(
        "lebanon_guessr",
        &fixture("lebanon_guessr_play")["plays"],
        |case| made("lebanon_guessr", case),
        &[],
        |_, _, state| {
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 250, "{steps} steps");
    for r in ["right", "close", "far", "timeout"] {
        assert!(results.contains(r), "{r} in {results:?}");
    }
    println!("lebanon_guessr: {steps} moves agree with Python");
}

#[test]
fn a_pin_that_earns_nothing_is_far_and_one_inside_the_full_distance_is_right() {
    let case = &fixture("lebanon_guessr_play")["plays"][0];
    let day = |points: i64, full: i64, zero: i64| {
        ok(
            "lebanon_guessr.make",
            json!({"seed": 1, "settings": {"points_photo": points, "full_km": full, "zero_km": zero}, "content": case["content"]}),
        )
    };
    let pin = |puzzle: &Value, dlat: f64| {
        let state = ok("lebanon_guessr.start", json!({"puzzle": puzzle}));
        let (lat, lng) = (
            puzzle["photos"][0]["lat"].as_f64().unwrap(),
            puzzle["photos"][0]["lng"].as_f64().unwrap(),
        );
        moved(
            "lebanon_guessr.move",
            json!({"puzzle": puzzle, "state": state, "move": {"tap": {"lat": lat + dlat, "lng": lng}}, "elapsed_ms": 1_000}),
        )
        .unwrap()
        .1
    };
    // 0.2° is about 22 km: close with points, far with none (the points round to nothing)
    assert_eq!(pin(&day(200, 1, 50), 0.2)["result"], "close");
    assert_eq!(pin(&day(0, 1, 50), 0.2)["result"], "far");
    assert_eq!(pin(&day(200, 1, 50), 0.0)["result"], "right");
    assert_eq!(pin(&day(200, 30, 50), 0.2)["result"], "right");
    assert_eq!(pin(&day(200, 1, 5), 0.2)["result"], "far");
    assert!(fails(
        "lebanon_guessr.make",
        json!({"seed": 1, "settings": {"clock_s": 0}, "content": case["content"]})
    ));
    assert!(fails(
        "lebanon_guessr.make",
        json!({"seed": 1, "content": {"photos": []}})
    ));
}

#[test]
fn days_are_checked_against_the_bank_and_a_player_has_their_own_copy() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("lebanon_guessr_play")["issues"].as_array().unwrap() {
        let puzzle = made("lebanon_guessr", case);
        let got = ok(
            "lebanon_guessr.issues",
            json!({"puzzle": puzzle, "content": case["bank"]}),
        );
        assert_eq!(got, case["issues"]);
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("photo_gone") && seen.contains("no_map_point"),
        "{seen:?}"
    );
    for case in fixture("lebanon_guessr_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
    {
        check_copy(
            "lebanon_guessr",
            &made("lebanon_guessr", case),
            "photos",
            "photo_id",
            |i| i["place"].clone(),
        );
    }
}
