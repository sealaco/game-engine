//! Pin It against La Promo's Python (`pin_it_play.json`) and on its own.

use super::{codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn pin_it_plays_match_python() {
    let (mut hints, mut results) = (0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "pin_it",
        &fixture("pin_it_play")["plays"],
        |case| made("pin_it", case),
        &[],
        |_, _, state| {
            hints += state["hints"].as_array().unwrap().len();
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
        },
    );
    assert!(steps > 300 && hints >= 8, "{steps} steps, {hints} hints");
    for r in ["right", "close", "far", "timeout"] {
        assert!(results.contains(r), "{r} in {results:?}");
    }
    println!("pin_it: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn a_taps_points_decide_close_from_far_and_the_region_hint_names_the_governorate() {
    let case = &fixture("pin_it_play")["plays"][0];
    let day = |settings: Value| {
        ok(
            "pin_it.make",
            json!({"seed": 1, "settings": settings, "content": case["content"]}),
        )
    };
    let tap = |puzzle: &Value, dlat: f64, ms: i64| {
        let state = ok("pin_it.start", json!({"puzzle": puzzle}));
        let (lat, lng) = (
            puzzle["places"][0]["lat"].as_f64().unwrap(),
            puzzle["places"][0]["lng"].as_f64().unwrap(),
        );
        moved(
            "pin_it.move",
            json!({"puzzle": puzzle, "state": state, "move": {"tap": {"lat": lat + dlat, "lng": lng}}, "elapsed_ms": ms}),
        )
        .unwrap()
        .1
    };
    let p = day(
        json!({"clock_s": 15, "distance_points": 160, "speed_bonus_max": 40, "speed_full_s": 3, "full_km": 3, "zero_km": 40}),
    );
    assert_eq!(tap(&p, 0.0, 1_000)["result"], "right");
    assert_eq!(tap(&p, 0.15, 1_000)["result"], "close");
    assert_eq!(tap(&p, 0.6, 1_000)["result"], "far");
    // no distance points and no speed bonus: a tap near it earns nothing
    let none =
        day(json!({"distance_points": 0, "speed_bonus_max": 0, "full_km": 1, "zero_km": 40}));
    assert_eq!(tap(&none, 0.15, 1_000)["result"], "far");
    let state = ok("pin_it.start", json!({"puzzle": p}));
    let given = ok(
        "pin_it.hint",
        json!({"puzzle": p, "state": state, "key": "region", "elapsed_ms": 500}),
    );
    assert_eq!(given["hint"]["governorate"], p["places"][0]["governorate"]);
    assert!(
        given["hint"]["name"]
            .as_str()
            .unwrap()
            .chars()
            .next()
            .unwrap()
            .is_uppercase()
    );
    assert!(
        ok(
            "pin_it.hint",
            json!({"puzzle": p, "state": given["state"], "key": "region", "elapsed_ms": 500})
        )["error"]
            .is_object()
    );
    assert!(
        fails("pin_it.copy", json!({"puzzle": p, "seed": 1})),
        "Pin It plays the day as it is"
    );
    assert!(fails(
        "pin_it.make",
        json!({"seed": 1, "settings": {"clock_s": 0}, "content": case["content"]})
    ));
}

#[test]
fn days_are_checked_against_the_bank() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("pin_it_play")["issues"].as_array().unwrap() {
        let puzzle = made("pin_it", case);
        let got = ok(
            "pin_it.issues",
            json!({"puzzle": puzzle, "content": case["bank"]}),
        );
        assert_eq!(got, case["issues"]);
        seen.extend(codes(&got));
    }
    assert!(
        seen.contains("place_gone") && seen.contains("no_map_point"),
        "{seen:?}"
    );
}
