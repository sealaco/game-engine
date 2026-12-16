//! Guess the Place against La Promo's Python (`guess_place_play.json`) and on its own.

use super::{check_copy, codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn guess_place_plays_match_python() {
    let (mut hints, mut results, mut maps, mut loads) =
        (0, std::collections::BTreeSet::new(), 0, 0);
    let steps = replay_plays(
        "guess_place",
        &fixture("guess_place_play")["plays"],
        |case| made("guess_place", case),
        &[],
        |case, puzzle, state| {
            hints += state["hints"].as_array().unwrap().len();
            maps += usize::from(puzzle["answer"] == "map");
            loads += usize::from(state["loaded"] == true);
            for e in state["answers"].as_array().unwrap() {
                results.insert(e["result"].as_str().unwrap().to_string());
            }
            assert_eq!(case["content"]["answer"], puzzle["answer"]);
        },
    );
    assert!(
        steps > 350 && hints >= 8 && maps >= 4,
        "{steps} steps, {hints} hints, {maps} map days"
    );
    for r in ["right", "wrong", "timeout", "close", "far"] {
        assert!(results.contains(r), "{r} in {results:?}");
    }
    println!("guess_place: {steps} moves agree with Python ({hints} hints, {maps} map days)");
}

#[test]
fn a_photos_load_comes_off_the_clock_once() {
    let case = fixture("guess_place_play")["plays"][0].clone();
    let puzzle = made("guess_place", &case);
    let state = ok("guess_place.start", json!({"puzzle": puzzle}));
    let shown = |state: &Value, mv: Value, ms: i64| {
        moved(
            "guess_place.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
        .unwrap()
    };
    let (s, said, _, wait) = shown(&state, json!({"type": "shown", "index": 0}), 3_000);
    assert_eq!(
        (wait, said["photo"]["loaded"].clone(), s["loaded"].clone()),
        (3_000, json!(true), json!(true))
    );
    // never more than 5 s, once a photo, none for another photo
    let (_, _, _, again) = shown(&s, json!({"type": "shown", "index": 0}), 4_000);
    assert_eq!(again, 0);
    let (_, _, _, other) = shown(&state, json!({"type": "shown", "index": 1}), 4_000);
    assert_eq!(other, 0);
    let (_, _, _, slow) = shown(&state, json!({"type": "shown"}), 20_000);
    assert_eq!(slow, 5_000);
}

#[test]
fn a_tap_is_judged_by_its_distance_in_tenths_of_a_km() {
    let case = fixture("guess_place_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["content"]["answer"] == "map")
        .unwrap()
        .clone();
    let puzzle = made("guess_place", &case);
    let state = ok("guess_place.start", json!({"puzzle": puzzle}));
    let (lat, lng) = (
        puzzle["photos"][0]["lat"].as_f64().unwrap(),
        puzzle["photos"][0]["lng"].as_f64().unwrap(),
    );
    let tap = |dlat: f64| {
        moved(
            "guess_place.move",
            json!({"puzzle": puzzle, "state": state, "move": {"tap": {"lat": lat + dlat, "lng": lng}}, "elapsed_ms": 2_000}),
        )
        .unwrap()
        .1
    };
    let on_it = tap(0.0);
    assert_eq!(
        (on_it["km"].clone(), on_it["result"].clone()),
        (json!(0.0), json!("right"))
    );
    let far = tap(10.0);
    assert!(far["km"].as_f64().unwrap() > 1_000.0 && far["result"] == "far");
    // a degree of latitude is about 111.2 km, to a tenth
    assert!((tap(1.0)["km"].as_f64().unwrap() - 111.2).abs() < 0.3);
    for bad in [
        json!({"lat": 91, "lng": 0}),
        json!({"lat": 1}),
        json!("x"),
        json!(true),
    ] {
        let got = moved(
            "guess_place.move",
            json!({"puzzle": puzzle, "state": state, "move": {"tap": bad}, "elapsed_ms": 2_000}),
        );
        assert_eq!(got.unwrap_err(), "invalid_tap");
    }
}

#[test]
fn days_are_checked_against_the_bank_and_a_player_has_their_own_copy() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("guess_place_play")["issues"].as_array().unwrap() {
        let puzzle = made("guess_place", case);
        let got = ok(
            "guess_place.issues",
            json!({"puzzle": puzzle, "content": case["bank"]}),
        );
        assert_eq!(got, case["issues"]);
        seen.extend(codes(&got));
    }
    assert!(seen.contains("photo_gone"), "{seen:?}");
    let pointed = |item: &Value| {
        let choices = item["choices"].as_array().unwrap();
        if choices.is_empty() {
            return Value::Null;
        }
        let text = |k: &Value| choices[k.as_u64().unwrap() as usize].to_string();
        let mut fifty: Vec<String> = item["fifty"].as_array().unwrap().iter().map(text).collect();
        fifty.sort();
        json!([text(&item["answer"]), fifty])
    };
    for case in fixture("guess_place_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .take(8)
    {
        check_copy(
            "guess_place",
            &made("guess_place", case),
            "photos",
            "photo_id",
            pointed,
        );
    }
    let case = &fixture("guess_place_play")["plays"][0];
    assert!(fails(
        "guess_place.make",
        json!({"seed": 1, "settings": {"clock": "sometimes"}, "content": case["content"]})
    ));
}
