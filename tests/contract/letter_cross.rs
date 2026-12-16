//! Letter Cross against La Promo's Python (`letter_cross_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay, strings};
use game_engine::letter_cross::{Grid, Placed, all_words, layout, runs_valid, spells};
use serde_json::{Value, json};
use std::collections::HashMap;

fn grid_of(value: &Value) -> Grid {
    Grid {
        width: value["width"].as_u64().unwrap() as usize,
        height: value["height"].as_u64().unwrap() as usize,
        words: value["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| Placed {
                word: w["word"].as_str().unwrap().into(),
                x: w["x"].as_i64().unwrap() as i32,
                y: w["y"].as_i64().unwrap() as i32,
                horiz: w["horiz"].as_bool().unwrap(),
            })
            .collect(),
    }
}

#[test]
fn the_layout_the_runs_and_the_words_a_base_spells_match_python() {
    let fixture = fixture("letter_cross_play");
    for case in fixture["layouts"].as_array().unwrap() {
        let got = layout(&strings(&case["words"]));
        let want = grid_of(&case["grid"]);
        assert_eq!(got, want, "{}", case["words"]);
        assert_eq!(runs_valid(&got), case["runs_valid"], "{}", case["words"]);
    }
    let sample = strings(&fixture["sample"]);
    let all = all_words(&sample);
    for case in fixture["spelled"].as_array().unwrap() {
        let base = case["base"].as_str().unwrap();
        let got: Vec<&String> = all
            .iter()
            .filter(|w| w.len() >= 3 && spells(w, base))
            .collect();
        assert_eq!(json!(got), case["words"], "{base}");
    }
}

#[test]
fn letter_cross_plays_match_python() {
    let fixture = fixture("letter_cross_play");
    let mut steps = 0;
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        assert!(runs_valid(&crossword_of(puzzle)));
        let (state, n) = replay("letter_cross", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "letter_cross.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(
            facts["found"].as_u64().unwrap() as usize,
            case["found"].as_array().unwrap().len()
        );
        assert_eq!(
            facts["bonus"].as_u64().unwrap() as usize,
            case["bonus"].as_array().unwrap().len()
        );
        assert_eq!(
            (&facts["misses"], &facts["end"]),
            (&case["misses"], &case["end"])
        );
        assert_eq!(
            ok(
                "letter_cross.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!("letter_cross: {steps} steps agree with Python");
}

/// The crossword a puzzle's slots lay out.
fn crossword_of(puzzle: &Value) -> Grid {
    Grid {
        width: puzzle["width"].as_u64().unwrap() as usize,
        height: puzzle["height"].as_u64().unwrap() as usize,
        words: puzzle["slots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Placed {
                word: s["word"].as_str().unwrap().into(),
                x: s["col"].as_i64().unwrap() as i32,
                y: s["row"].as_i64().unwrap() as i32,
                horiz: s["dir"] == "across",
            })
            .collect(),
    }
}

/// A list of made-up words (La Promo's stay in La Promo): six-letter bases and what their letters spell.
fn words() -> Value {
    let mut out: Vec<String> = vec![];
    let mut x: u64 = 12345;
    let mut next = move |n: usize| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((x >> 33) as usize) % n
    };
    for b in ["planet", "master", "stripe", "castle", "garden", "motion"] {
        out.push(b.to_string());
        let letters: Vec<char> = b.chars().collect();
        for _ in 0..70 {
            let len = 3 + next(3);
            let mut pool = letters.clone();
            let word: String = (0..len)
                .map(|_| pool.swap_remove(next(pool.len())))
                .collect();
            if !out.contains(&word) {
                out.push(word);
            }
        }
    }
    json!({"words": out})
}

fn made(seed: u64, settings: Value, content: &Value) -> Value {
    ok(
        "letter_cross.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

fn assert_sound(
    p: &Value,
    content: &Value,
    min_words: usize,
    max_words: usize,
    max_side: usize,
    bonus_needed: usize,
) {
    let list = strings(&content["words"]);
    let base = p["base"].as_str().unwrap();
    assert!(list.iter().any(|w| w == base) && base.len() == 6);
    let letters = strings(&p["letters"]);
    let mut sorted_letters = letters.clone();
    sorted_letters.sort();
    let mut sorted_base: Vec<String> = base.chars().map(String::from).collect();
    sorted_base.sort();
    assert_eq!(sorted_letters, sorted_base, "the letters are the base's");
    assert_ne!(letters.concat(), base, "shuffled");
    let grid = crossword_of(p);
    assert!(grid.width <= max_side && grid.height <= max_side);
    assert!(
        (min_words..=max_words).contains(&grid.words.len()),
        "{} words",
        grid.words.len()
    );
    assert!(
        runs_valid(&grid),
        "every run of letters is one of the words"
    );
    // the slots lay out as the layout does, and cross where they share a letter
    assert_eq!(
        layout(
            &grid
                .words
                .iter()
                .map(|w| w.word.clone())
                .collect::<Vec<_>>()
        )
        .words
        .len(),
        grid.words.len()
    );
    let mut cells: HashMap<(i32, i32), char> = HashMap::new();
    for w in &grid.words {
        assert!(list.contains(&w.word) && spells(&w.word, base));
        for (i, ch) in w.word.chars().enumerate() {
            let at = if w.horiz {
                (w.x + i as i32, w.y)
            } else {
                (w.x, w.y + i as i32)
            };
            assert_eq!(
                *cells.entry(at).or_insert(ch),
                ch,
                "words cross on one letter"
            );
        }
    }
    let extra = strings(&p["extra"]);
    assert!(extra.len() >= bonus_needed);
    for w in &extra {
        assert!(list.contains(w) && spells(w, base) && w.len() >= 3);
        assert!(!grid.words.iter().any(|s| &s.word == w));
    }
    // every word the letters spell is a slot or a bonus
    let in_all = all_words(&list)
        .into_iter()
        .filter(|w| w.len() >= 3 && spells(w, base))
        .count();
    assert_eq!(
        in_all,
        grid.words.len() + extra.len(),
        "the slots and the bonus words are the words the base spells"
    );
}

#[test]
fn a_seed_makes_the_same_crossword_from_the_words() {
    let content = words();
    for (seed, min_words, max_words, side) in [
        (1, 2, 4, 8),
        (2, 3, 5, 9),
        (3, 2, 6, 10),
        (4, 4, 6, 12),
        (5, 3, 3, 7),
    ] {
        let settings = json!({"min_words": min_words, "max_words": max_words, "max_side": side});
        match ok_or_none(
            "letter_cross.make",
            json!({"seed": seed, "settings": settings, "content": content}),
        ) {
            Some(puzzle) => {
                assert_eq!(puzzle, made(seed, settings, &content));
                assert_sound(&puzzle, &content, min_words, max_words, side, 5);
            }
            None => {
                println!("letter_cross: no crossword for {min_words}-{max_words} words in {side}")
            }
        }
    }
    let made_some = (1..8).filter_map(|s| ok_or_none("letter_cross.make", json!({"seed": s, "settings": {"min_words": 2, "max_words": 5}, "content": content}))).count();
    assert!(made_some >= 5, "{made_some} of 7 seeds made a crossword");
}

fn ok_or_none(name: &str, args: Value) -> Option<Value> {
    let got: Value = serde_json::from_str(&game_engine::call(
        &json!({"fn": name, "args": args}).to_string(),
    ))
    .unwrap();
    got.get("ok").cloned()
}

#[test]
fn letter_cross_is_played_word_by_word_to_the_last_slot() {
    let content = words();
    let puzzle = (1..30)
        .find_map(|s| ok_or_none("letter_cross.make", json!({"seed": s, "settings": {"min_words": 2, "max_words": 4, "time_limit_s": 60}, "content": content})))
        .expect("a crossword");
    let play = |state: &Value, mv: Value, ms: i64| {
        moved(
            "letter_cross.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    let mut state = ok("letter_cross.start", json!({"puzzle": puzzle}));
    let view = ok(
        "letter_cross.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert!(
        view["slots"][0].get("word").is_none(),
        "the view never shows a word"
    );
    let base = puzzle["base"].as_str().unwrap();
    for (mv, code) in [
        (json!({"word": "ab"}), "too_short"),
        (json!({"word": "zzzz"}), "not_from_letters"),
        (json!({"word": ""}), "invalid_move"),
        (json!({"word": "a1c"}), "invalid_move"),
        (json!({"word": 5}), "invalid_move"),
        (json!({"word": "x".repeat(41)}), "invalid_move"),
        (json!({}), "invalid_move"),
        (json!(null), "invalid_move"),
    ] {
        assert_eq!(play(&state, mv.clone(), 100).unwrap_err(), code, "{mv}");
    }
    let (miss, answer, ..) = play(
        &state,
        json!({"word": base.chars().rev().take(3).collect::<String>()}),
        100,
    )
    .unwrap();
    assert!(["not_a_word", "bonus", "found"].contains(&answer["result"].as_str().unwrap()));
    assert_eq!(
        miss["misses"].as_u64().unwrap(),
        u64::from(answer["result"] == "not_a_word")
    );
    let slots: Vec<String> = puzzle["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["word"].as_str().unwrap().to_string())
        .collect();
    for (i, word) in slots.iter().enumerate() {
        let (next, answer, finished, _) = play(
            &state,
            json!({"word": format!(" {} ", word.to_uppercase())}),
            1_000,
        )
        .unwrap();
        assert_eq!(
            (answer["result"].as_str(), answer["slot"].clone()),
            (Some("found"), json!(i))
        );
        assert_eq!(finished, i + 1 == slots.len());
        let again = play(&next, json!({"word": word}), 2_000);
        if !finished {
            assert_eq!(again.unwrap().1["result"], "already");
        }
        state = next;
    }
    assert_eq!(state["end"], "solved");
    assert_eq!(
        play(&state, json!({"type": "finish"}), 3_000).unwrap_err(),
        "game_finished"
    );
    let facts = ok(
        "letter_cross.result",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(
        (facts["found"].as_u64(), facts["slots"].as_u64()),
        (Some(slots.len() as u64), Some(slots.len() as u64))
    );
    // finishing, and the clock
    let fresh = ok("letter_cross.start", json!({"puzzle": puzzle}));
    let (done, answer, finished, _) = play(&fresh, json!({"type": "finish"}), 500).unwrap();
    assert!(finished && answer["end"] == "finish" && done["end"] == "finish");
    let (timed, _, finished, _) = play(&fresh, json!({"word": slots[0]}), 60_000).unwrap();
    assert!(finished && timed["end"] == "time" && timed["found"] == json!([0]));
    assert!(fails(
        "letter_cross.make",
        json!({"seed": 1, "settings": {"max_side": 5}, "content": content})
    ));
    assert!(fails(
        "letter_cross.make",
        json!({"seed": 1, "content": {"words": ["abc"]}})
    ));
    assert!(fails("letter_cross.make", json!({"seed": 1})));
}
