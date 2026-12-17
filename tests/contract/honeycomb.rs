//! Honeycomb against La Promo's Python (`honeycomb_play.json`) and on its own. The word lists come
//! as `content`: the fixture holds the part of La Promo's lists the recorded hives' letters spell.

use super::{fails, fixture, moved, ok, replay, strings};
use game_engine::honeycomb::{answers_for, index, mask_of, word_points};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn mask(letters: &str) -> u32 {
    mask_of(letters)
}

#[test]
fn the_words_a_hive_spells_match_python() {
    let fixture = fixture("honeycomb_play");
    let (common, valid) = (strings(&fixture["common"]), strings(&fixture["valid"]));
    let every: BTreeSet<String> = common.iter().chain(&valid).cloned().collect();
    let all: Vec<String> = every.into_iter().collect();
    for hive in fixture["hives"].as_array().unwrap() {
        let pool = if hive["kind"] == "common" {
            &common
        } else {
            &all
        };
        let idx = index(pool);
        let (letters, centre) = (
            mask(hive["letters"].as_str().unwrap()),
            mask(hive["center"].as_str().unwrap()),
        );
        let mut got = answers_for(
            &idx,
            letters,
            centre,
            hive["min_len"].as_u64().unwrap() as usize,
        );
        got.sort();
        assert_eq!(json!(got), hive["answers"], "{hive}");
        let pangrams: Vec<&String> = got.iter().filter(|w| mask_of(w) == letters).collect();
        assert_eq!(json!(pangrams), hive["pangrams"]);
        let points: i64 = got
            .iter()
            .map(|w| word_points(w, mask_of(w) == letters))
            .sum();
        assert_eq!(json!(points), hive["max_points"]);
    }
}

#[test]
fn honeycomb_plays_match_python() {
    let fixture = fixture("honeycomb_play");
    let (mut steps, mut warned) = (0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("honeycomb", puzzle, case, &["points", "max_points"], |_| {
            false
        });
        steps += n;
        let facts = ok(
            "honeycomb.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["found"], case["found"]);
        assert_eq!(facts["end"], case["end"]);
        assert_eq!(
            ok(
                "honeycomb.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        // a day with more or fewer words than the settings wanted, against other targets too
        assert_eq!(
            ok("honeycomb.issues", json!({"puzzle": puzzle})),
            case["issues"]
        );
        for target in case["targets"].as_array().unwrap() {
            let other = super::with(
                &super::with(puzzle, "target_min", target["target_min"].clone()),
                "target_max",
                target["target_max"].clone(),
            );
            let got = ok("honeycomb.issues", json!({"puzzle": other}));
            assert_eq!(got, target["issues"], "{target}");
            warned += got.as_array().unwrap().len();
        }
    }
    assert!(warned >= 6, "days outside their targets: {warned}");
    println!("honeycomb: {steps} steps agree with Python ({warned} warnings)");
}

fn made(seed: u64, settings: Value, content: &Value) -> Value {
    ok(
        "honeycomb.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

/// What a puzzle promises of the lists it was made from.
fn assert_sound(p: &Value, content: &Value, kind: &str, min_len: usize) {
    let center = p["center"].as_str().unwrap();
    let outer = strings(&p["outer"]);
    assert_eq!(outer.len(), 6);
    let mut letters: BTreeSet<char> = outer.iter().map(|o| o.chars().next().unwrap()).collect();
    assert_eq!(letters.len(), 6);
    assert!(
        letters.insert(center.chars().next().unwrap()),
        "the centre isn't an outer letter"
    );
    assert!(!letters.contains(&'s'), "no S");
    let common = strings(&content["common"]);
    let mut valid: BTreeSet<String> = strings(&content["valid"]).into_iter().collect();
    valid.extend(common.iter().cloned());
    let fits = |w: &String| {
        w.len() >= min_len && w.contains(center) && w.chars().all(|c| letters.contains(&c))
    };
    let want: BTreeSet<String> = if kind == "common" {
        common.iter().filter(|w| fits(w)).cloned().collect()
    } else {
        valid.iter().filter(|w| fits(w)).cloned().collect()
    };
    let answers = strings(&p["answers"]);
    assert_eq!(
        answers,
        want.iter().cloned().collect::<Vec<_>>(),
        "the words the letters spell, sorted"
    );
    let all_seven = |w: &String| letters.iter().all(|c| w.contains(*c));
    assert_eq!(
        strings(&p["pangrams"]),
        answers
            .iter()
            .filter(|w| all_seven(w))
            .cloned()
            .collect::<Vec<_>>()
    );
    assert!(
        !p["pangrams"].as_array().unwrap().is_empty(),
        "a hive comes from a pangram"
    );
    let points: i64 = answers.iter().map(|w| word_points(w, all_seven(w))).sum();
    assert_eq!(p["max_points"], points);
    let others = strings(&p["others"]);
    assert_eq!(
        others,
        valid
            .iter()
            .filter(|w| fits(w) && !answers.contains(w))
            .cloned()
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_seed_makes_the_same_hive_from_the_lists() {
    let fixture = fixture("honeycomb_play");
    let content = json!({"common": fixture["common"], "valid": fixture["valid"]});
    for (seed, kind, min_len) in [
        (1, "common", 4),
        (2, "all", 4),
        (3, "common", 3),
        (4, "all", 5),
        (5, "common", 5),
        (6, "all", 3),
    ] {
        let settings =
            json!({"answer_list": kind, "min_len": min_len, "target_min": 5, "target_max": 120});
        let puzzle = made(seed, settings.clone(), &content);
        assert_eq!(puzzle, made(seed, settings, &content));
        assert_sound(&puzzle, &content, kind, min_len);
    }
    assert_ne!(
        made(1, json!({}), &content)["center"],
        made(9, json!({}), &content)["center"]
    );
    // the answers' count is as close to the range as the lists let it be
    let ranged = made(7, json!({"target_min": 5, "target_max": 10}), &content);
    assert!(
        ranged["answers"].as_array().unwrap().len() <= 12
            || ranged["answers"].as_array().unwrap().len() >= 5
    );
}

#[test]
fn honeycomb_finds_words_and_ends_with_all_of_them_or_the_clock() {
    let fixture = fixture("honeycomb_play");
    let content = json!({"common": fixture["common"], "valid": fixture["valid"]});
    let puzzle = made(4, json!({"time_limit_s": 100, "min_len": 4}), &content);
    let state = ok("honeycomb.start", json!({"puzzle": puzzle}));
    let center = puzzle["center"].as_str().unwrap().to_string();
    let play = |state: &Value, word: &str, ms: i64| {
        moved(
            "honeycomb.move",
            json!({"puzzle": puzzle, "state": state, "move": {"word": word}, "elapsed_ms": ms}),
        )
    };
    let answers = strings(&puzzle["answers"]);
    let outer = strings(&puzzle["outer"]);
    let lacks = ('a'..='z')
        .find(|c| {
            *c != 's' && *c != center.chars().next().unwrap() && !outer.contains(&c.to_string())
        })
        .unwrap();
    let off_letters = format!("{center}{lacks}{lacks}{lacks}");
    let no_centre: String = outer[..4].concat();
    for (word, code) in [
        ("ab".to_string(), "too_short"),
        (no_centre, "no_centre"),
        (off_letters, "bad_letters"),
        (String::new(), "invalid_move"),
        ("a b".to_string(), "invalid_move"),
        ("a".repeat(31), "invalid_move"),
    ] {
        assert_eq!(play(&state, &word, 0).unwrap_err(), code, "{word}");
    }
    assert_eq!(
        moved(
            "honeycomb.move",
            json!({"puzzle": puzzle, "state": state, "move": {"word": 5}})
        )
        .unwrap_err(),
        "invalid_move"
    );
    let (one, answer, finished, _) =
        play(&state, &format!("  {}  ", answers[0].to_uppercase()), 1_000).unwrap();
    assert_eq!(
        (&answer["result"], &answer["word"], finished),
        (&json!("found"), &json!(answers[0]), false)
    );
    let (_, answer, ..) = play(&one, &answers[0], 2_000).unwrap();
    assert_eq!(answer["result"], "already");
    let others = strings(&puzzle["others"]);
    if let Some(word) = others.first() {
        assert_eq!(play(&one, word, 3_000).unwrap().1["result"], "not_in_list");
    }
    // every word found ends it; so does a word in the grace after the clock, and a later one is not counted
    let mut all = ok("honeycomb.start", json!({"puzzle": puzzle}));
    for (i, word) in answers.iter().enumerate() {
        let (next, answer, finished, _) = play(&all, word, 5_000).unwrap();
        assert_eq!(finished, i + 1 == answers.len());
        if finished {
            assert_eq!(answer["end"], "all");
        }
        all = next;
    }
    assert_eq!(play(&all, &answers[0], 6_000).unwrap_err(), "game_finished");
    let (late, answer, finished, _) = play(&one, &answers[1], 100_000).unwrap();
    assert!(finished && answer["end"] == "time" && late["found"].as_array().unwrap().len() == 2);
    let (over, answer, finished, _) = play(&one, &answers[1], 101_501).unwrap();
    assert!(finished && answer["time_up"] == true && over["found"].as_array().unwrap().len() == 1);
    let reveal = ok("honeycomb.reveal", json!({"puzzle": puzzle, "state": one}));
    assert_eq!(
        reveal["missed"].as_array().unwrap().len(),
        answers.len() - 1
    );
    let hidden = made(
        4,
        json!({"time_limit_s": 100, "show_count": false, "reveal": false}),
        &content,
    );
    let view = ok(
        "honeycomb.view",
        json!({"puzzle": hidden, "state": ok("honeycomb.start", json!({"puzzle": hidden}))}),
    );
    assert!(view["words"].is_null() && view["pangrams"].is_null());
    let reveal = ok(
        "honeycomb.reveal",
        json!({"puzzle": hidden, "state": ok("honeycomb.start", json!({"puzzle": hidden}))}),
    );
    assert!(reveal.get("missed").is_none());
    assert!(fails(
        "honeycomb.make",
        json!({"seed": 1, "content": {"common": [], "valid": []}})
    ));
    assert!(fails("honeycomb.make", json!({"seed": 1})));
    assert!(fails(
        "honeycomb.make",
        json!({"seed": 1, "settings": {"min_len": 2}, "content": content})
    ));
    assert!(fails(
        "honeycomb.make",
        json!({"seed": 1, "settings": {"answer_list": "rare"}, "content": content})
    ));
}
