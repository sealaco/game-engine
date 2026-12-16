//! Study Groups against La Promo's Python (`groups_play.json`) and on its own.

use super::{codes, fails, fixture, made, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn groups_plays_match_python() {
    let (mut hints, mut solved, mut one_away, mut kinds) =
        (0, 0, 0, std::collections::BTreeSet::new());
    let steps = replay_plays(
        "groups",
        &fixture("groups_play")["plays"],
        |case| made("groups", case),
        &[],
        |case, puzzle, state| {
            let facts = ok("groups.result", json!({"puzzle": puzzle, "state": state}));
            let want = &case["result"];
            assert_eq!(facts["levels"], want["found"]);
            for key in ["mistakes", "done_ms", "hints"] {
                assert_eq!(facts[key], want[key], "{key}");
            }
            hints += state["hints"].as_array().unwrap().len();
            solved += usize::from(facts["solved"] == true);
            for rec in case["steps"].as_array().unwrap() {
                one_away += usize::from(rec["response"]["one_away"] == true);
                if let Some(k) = rec.get("hint") {
                    kinds.insert(k.as_str().unwrap().to_string());
                }
            }
        },
    );
    assert!(
        steps > 250 && hints >= 8 && solved >= 2,
        "{steps} steps, {hints} hints, {solved} solved"
    );
    assert!(
        one_away >= 1 && kinds.len() >= 3,
        "{one_away} one away, {kinds:?}"
    );
    println!("groups: {steps} moves agree with Python ({hints} hints)");
}

#[test]
fn a_day_without_tiles_gets_them_shuffled_from_the_seed() {
    let case = &fixture("groups_play")["plays"][0];
    let groups: Vec<Value> = case["content"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| json!({"name": g["name"], "level": g["level"], "words": g["words"], "fact": g["fact"]}))
        .collect();
    let make = |seed: u64| {
        ok(
            "groups.make",
            json!({"seed": seed, "content": {"groups": groups, "red_herrings": case["content"]["red_herrings"]}}),
        )
    };
    let p = make(4);
    assert_eq!(p, make(4));
    assert_ne!(p["tiles"], make(5)["tiles"]);
    for g in p["groups"].as_array().unwrap() {
        let words: Vec<&Value> = g["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| &p["tiles"][t.as_u64().unwrap() as usize])
            .collect();
        let mut a: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let mut b: Vec<String> = g["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.to_string())
            .collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }
    for content in [
        Value::Null,
        json!({"groups": []}),
        json!({"groups": [{"name": "x", "level": 1, "words": ["A", "B", "C"]}]}),
    ] {
        assert!(
            fails("groups.make", json!({"seed": 1, "content": content})),
            "{content}"
        );
    }
}

#[test]
fn a_submit_is_refused_or_counted_as_la_promos_rules_say() {
    let case = &fixture("groups_play")["plays"][0];
    let p = ok(
        "groups.make",
        json!({"seed": 1, "settings": {"mistakes_allowed": 8, "repeat_free": true}, "content": case["content"]}),
    );
    let state = ok("groups.start", json!({"puzzle": p}));
    let go = |state: &Value, tiles: Value| {
        moved(
            "groups.move",
            json!({"puzzle": p, "state": state, "move": {"tiles": tiles}, "elapsed_ms": 1_000}),
        )
    };
    let first = p["groups"][0]["tiles"].clone();
    let (s, said, ..) = go(&state, first.clone()).unwrap();
    assert_eq!(
        (said["correct"].clone(), said["found"].clone()),
        (json!(true), json!(1))
    );
    assert!(said["group"]["name"].is_string());
    // words of a group found, fewer or more than four, the same tile twice: not a try
    for bad in [
        first.clone(),
        json!([0, 1, 2]),
        json!([0, 1, 2, 3, 4]),
        json!([0, 0, 1, 2]),
        json!("0123"),
        json!([-1, 1, 2, 3]),
    ] {
        assert_eq!(go(&s, bad).unwrap_err(), "invalid_tiles");
    }
    // a wrong four is a mistake; the same wrong four again is refused (or a mistake again)
    let other = p["groups"][1]["tiles"].as_array().unwrap().clone();
    let wrong = json!([other[0], other[1], other[2], p["groups"][2]["tiles"][0]]);
    let (s2, said, ..) = go(&s, wrong.clone()).unwrap();
    assert_eq!(
        (said["correct"].clone(), s2["mistakes"].clone()),
        (json!(false), json!(1))
    );
    assert_eq!(go(&s2, wrong).unwrap_err(), "already_guessed");
}

#[test]
fn days_are_checked_against_the_puzzle_as_it_is_now() {
    let mut seen = std::collections::BTreeSet::new();
    for case in fixture("groups_play")["issues"].as_array().unwrap() {
        let p = made("groups", case);
        let got = ok(
            "groups.issues",
            json!({"puzzle": p, "content": case["bank"]}),
        );
        assert_eq!(got, case["issues"]);
        seen.extend(codes(&got));
    }
    for code in ["puzzle_gone", "puzzle_changed"] {
        assert!(seen.contains(code), "{code} in {seen:?}");
    }
}
