//! Globle against La Promo's Python (`globle_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

fn puzzle_of(case: &Value, countries: &Value) -> Value {
    let content = json!({"countries": countries, "region": case["content"]["region"], "targets": case["content"]["targets"]});
    ok(
        "globle.make",
        json!({"seed": 1, "settings": case["settings"], "content": content}),
    )
}

#[test]
fn globle_plays_match_python() {
    let fx = fixture("globle_play");
    let countries = fx["countries"].clone();
    let (mut waits, mut found) = (0, 0);
    let steps = replay_plays(
        "globle",
        &fx["plays"],
        |case| puzzle_of(case, &countries),
        &[],
        |case, puzzle, state| {
            let facts = ok("globle.result", json!({"puzzle": puzzle, "state": state}));
            assert_eq!(facts["rounds"], case["rounds"]);
            found += facts["found"].as_u64().unwrap();
            waits += case["steps"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| s["waits"].as_i64().unwrap_or(0) > 0)
                .count();
        },
    );
    assert!(
        steps > 300 && waits > 20 && found > 10,
        "{steps} steps, {waits} waits, {found} found"
    );
    println!("globle: {steps} moves agree with Python ({waits} steps with a reading to wait for)");
}

#[test]
fn days_made_from_the_countries_are_of_the_region_and_the_seed() {
    let fx = fixture("globle_play");
    let countries = fx["countries"].clone();
    for (region, rounds, familiar) in [
        ("world", 3, true),
        ("mena", 5, false),
        ("europe", 4, true),
        ("africa", 2, false),
        ("asia", 5, true),
        ("americas", 3, true),
    ] {
        let make = |seed: u64| {
            ok(
                "globle.make",
                json!({"seed": seed, "settings": {"region": region, "rounds": rounds, "familiar_only": familiar}, "content": {"countries": countries}}),
            )
        };
        let p = make(9);
        assert_eq!(p, make(9));
        assert_ne!(p["targets"], make(10)["targets"]);
        let pool = p["countries"].as_array().unwrap();
        let targets = p["targets"].as_array().unwrap();
        assert_eq!(targets.len(), rounds);
        let mut seen = std::collections::BTreeSet::new();
        for t in targets {
            let c = pool
                .iter()
                .find(|c| c["name"] == *t)
                .expect("in the region");
            assert!(!familiar || c["familiar"] == true, "{t}");
            assert!(seen.insert(t.to_string()), "each country once");
        }
        for c in pool {
            match region {
                "mena" => assert_eq!(c["mena"], true),
                "europe" => assert_eq!(c["continent"], "Europe"),
                "africa" => assert_eq!(c["continent"], "Africa"),
                "asia" => assert_eq!(c["continent"], "Asia"),
                "americas" => {
                    assert!(c["continent"] == "North America" || c["continent"] == "South America")
                }
                _ => {}
            }
        }
    }
    for (settings, content) in [
        (json!({"region": "moon"}), json!({"countries": countries})),
        (json!({"rounds": 0}), json!({"countries": countries})),
        (json!({}), json!({"countries": []})),
        (json!({}), Value::Null),
        (
            json!({}),
            json!({"countries": countries, "targets": ["Atlantis"]}),
        ),
    ] {
        assert!(
            fails(
                "globle.make",
                json!({"seed": 1, "settings": settings, "content": content})
            ),
            "{settings}"
        );
    }
}

#[test]
fn a_guess_is_found_by_any_name_it_goes_by_and_shows_its_distance_and_direction() {
    let fx = fixture("globle_play");
    let countries = fx["countries"].clone();
    let case = json!({"settings": {"region": "world", "rounds": 2, "max_guesses": 3}, "content": {"region": "world", "targets": ["Lebanon", "France"]}});
    let p = puzzle_of(&case, &countries);
    let state = ok("globle.start", json!({"puzzle": p}));
    let go = |state: &Value, mv: Value, ms: i64| {
        moved(
            "globle.move",
            json!({"puzzle": p, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    let (s, said, ..) = go(&state, json!({"round": 0, "guess": "  SYRIA "}), 1_000).unwrap();
    let g = &said["guesses"][0];
    assert_eq!(g["name"], "Syria");
    let km = g["km"].as_i64().unwrap();
    assert!((60..=120).contains(&km) && km % 10 == 0, "{km}");
    assert!(g["deg"].is_i64() && g["band"] == 0);
    assert_eq!(
        go(&s, json!({"round": 0, "guess": "syria"}), 2_000).unwrap_err(),
        "already_guessed"
    );
    assert_eq!(
        go(&s, json!({"round": 0, "guess": "Atlantis"}), 2_000).unwrap_err(),
        "unknown_country"
    );
    assert_eq!(
        go(&s, json!({"round": 1, "guess": "Egypt"}), 2_000).unwrap_err(),
        "wrong_round"
    );
    assert_eq!(
        go(&s, json!({"type": "next"}), 2_000).unwrap_err(),
        "round_not_over"
    );
    // found: the round is over, its answer reads off the clock until `next`, `waits` says how long
    let (over, said, finished, _) = go(&s, json!({"round": 0, "guess": "lebanon"}), 3_000).unwrap();
    assert_eq!(
        (
            said["round_over"].clone(),
            finished,
            over["over_ms"].clone()
        ),
        (json!(true), false, json!(3_000))
    );
    let waits = ok(
        "globle.waits",
        json!({"puzzle": p, "state": over, "elapsed_ms": 9_000}),
    );
    assert_eq!(waits, json!({"waiting_ms": 6_000, "played_ms": 3_000}));
    assert_eq!(
        go(&over, json!({"round": 0, "guess": "Egypt"}), 4_000).unwrap_err(),
        "round_over"
    );
    let (_, said, _, pause) = go(&over, json!({"type": "next"}), 9_000).unwrap();
    assert_eq!(
        (
            pause,
            said["round"].clone(),
            said["results"][0]["capital"].clone()
        ),
        (6_000, json!(1), json!("Beirut"))
    );
    // the game's clock: past it and 1.5 s the game is over, the reading doesn't count against `next`
    let limit = p["time_limit_s"].as_i64().unwrap() * 1000;
    let (_, said, finished, _) =
        go(&state, json!({"round": 0, "guess": "Egypt"}), limit + 1_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    let (_, _, finished, _) = go(&over, json!({"type": "next"}), limit + 20_000).unwrap();
    assert!(!finished, "the reading is off the clock");
}
