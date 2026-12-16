//! Sound Guess against La Promo's Python (`sound_guess_play.json`) and on its own.

use super::{assert_within, check_copy, fails, fixture, moved, ok, replay_plays};
use serde_json::{Value, json};

#[test]
fn sound_guess_plays_match_python() {
    let mut listens = 0;
    let steps = replay_plays(
        "sound_guess",
        &fixture("sound_guess_play")["plays"],
        |case| case["puzzle"].clone(),
        &[],
        |_, _, state| {
            listens += state["answers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["plays"].as_i64().unwrap())
                .sum::<i64>();
        },
    );
    assert!(
        steps > 400 && listens > 40,
        "{steps} steps, {listens} listens"
    );
    println!("sound_guess: {steps} moves agree with Python ({listens} listens)");
}

#[test]
fn a_day_made_from_content_is_the_day_and_one_made_from_the_sounds_is_sound() {
    let fx = fixture("sound_guess_play");
    for case in fx["plays"].as_array().unwrap() {
        let p = &case["puzzle"];
        let made = ok(
            "sound_guess.make",
            json!({"seed": 3, "settings": {"replays": p["listens"].as_i64().unwrap() - 1}, "content": {"sounds": p["sounds"]}}),
        );
        assert_within(&made, p);
    }
    let bank = fx["bank"].clone();
    let names: Vec<&str> = bank
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["answer"].as_str().unwrap())
        .collect();
    let make = |seed: u64, sounds: usize, choices: usize| {
        ok(
            "sound_guess.make",
            json!({"seed": seed, "settings": {"sounds": sounds, "choices": choices, "replays": 1}, "content": {"bank": bank}}),
        )
    };
    let mut keys = std::collections::BTreeSet::new();
    for (seed, sounds, choices) in [(1, 5, 4), (2, 3, 3), (3, 10, 4), (4, 7, 3), (5, 5, 4)] {
        let p = make(seed, sounds, choices);
        assert_eq!(p, make(seed, sounds, choices), "the same seed");
        assert_eq!(p["listens"], 2);
        let list = p["sounds"].as_array().unwrap();
        assert_eq!(list.len(), sounds);
        let mut mine = std::collections::BTreeSet::new();
        for item in list {
            let choices_ = item["choices"].as_array().unwrap();
            assert_eq!(choices_.len(), choices);
            let right = choices_[item["answer"].as_u64().unwrap() as usize]
                .as_str()
                .unwrap();
            let sound = bank
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["key"] == item["key"])
                .unwrap();
            assert_eq!(
                (sound["answer"].as_str().unwrap(), &sound["clip"]),
                (right, &item["clip"])
            );
            assert!(
                choices_
                    .iter()
                    .all(|c| names.contains(&c.as_str().unwrap()))
            );
            let mut sorted: Vec<&str> = choices_.iter().map(|c| c.as_str().unwrap()).collect();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), choices, "different names");
            assert!(
                mine.insert(item["key"].as_str().unwrap().to_string()),
                "each sound once"
            );
        }
        keys.insert(
            list.iter()
                .map(|i| i["key"].to_string())
                .collect::<String>(),
        );
    }
    assert!(keys.len() > 2, "the seed picks the sounds");
    for (settings, content) in [
        (
            json!({"sounds": 10}),
            json!({"bank": bank.as_array().unwrap()[..4]}),
        ),
        (json!({"sounds": 2}), json!({"bank": bank})),
        (json!({"choices": 5}), json!({"bank": bank})),
        (json!({}), Value::Null),
    ] {
        assert!(fails(
            "sound_guess.make",
            json!({"seed": 1, "settings": settings, "content": content})
        ));
    }
}

#[test]
fn listens_are_counted_and_the_next_sound_starts_with_none() {
    let day = fixture("sound_guess_play")["plays"][0]["puzzle"].clone();
    let listens = day["listens"].as_i64().unwrap();
    let mut state = ok("sound_guess.start", json!({"puzzle": day}));
    for n in 1..=listens {
        let (s, said, ..) = moved(
            "sound_guess.move",
            json!({"puzzle": day, "state": state, "move": {"type": "play", "index": 0}, "elapsed_ms": 100}),
        )
        .unwrap();
        assert_eq!(
            (said["plays"].clone(), said["plays_left"].clone()),
            (json!(n), json!(listens - n))
        );
        state = s;
    }
    let play = json!({"puzzle": day, "state": state, "move": {"type": "play", "index": 0}, "elapsed_ms": 100});
    assert_eq!(moved("sound_guess.move", play).unwrap_err(), "no_replays");
    let wrong = json!({"puzzle": day, "state": state, "move": {"type": "play", "index": 1}, "elapsed_ms": 100});
    assert_eq!(moved("sound_guess.move", wrong).unwrap_err(), "wrong_sound");
    let right = day["sounds"][0]["answer"].clone();
    let (s, said, ..) = moved(
        "sound_guess.move",
        json!({"puzzle": day, "state": state, "move": {"index": 0, "choice": right}, "elapsed_ms": 5_000}),
    )
    .unwrap();
    assert_eq!(
        (said["result"].clone(), said["plays"].clone()),
        (json!("right"), json!(listens))
    );
    let (_, said, _, pause) = moved(
        "sound_guess.move",
        json!({"puzzle": day, "state": s, "move": {"type": "next"}, "elapsed_ms": 9_000}),
    )
    .unwrap();
    assert_eq!((said["sound"]["plays"].clone(), pause), (json!(0), 4_000));
}

#[test]
fn a_player_has_their_own_copy_and_a_sound_without_a_recording_is_noted() {
    for case in fixture("sound_guess_play")["plays"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
    {
        check_copy("sound_guess", &case["puzzle"], "sounds", "key", |i| {
            i["choices"][i["answer"].as_u64().unwrap() as usize].clone()
        });
    }
    for case in fixture("sound_guess_play")["issues"].as_array().unwrap() {
        assert_eq!(
            ok("sound_guess.issues", json!({"puzzle": case["puzzle"]})),
            case["issues"]
        );
    }
}
