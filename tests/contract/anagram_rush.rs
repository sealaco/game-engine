//! Anagram Rush against La Promo's Python (`anagram_rush_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay, strings};
use serde_json::{Value, json};

#[test]
fn anagram_rush_plays_match_python() {
    let (mut steps, mut hints_seen) = (0, 0);
    for case in fixture("anagram_rush_play")["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("anagram_rush", puzzle, case, &["target_letters"], |_| false);
        steps += n;
        hints_seen += case["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s.get("hints_now").is_some())
            .count();
        let facts = ok(
            "anagram_rush.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["words"], case["log"]);
        assert_eq!(facts["solved"], case["solved"]);
        assert_eq!(facts["letters"], case["letters"]);
        assert_eq!(facts["hints"], case["hints"]);
        assert_eq!(
            ok(
                "anagram_rush.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
    }
    println!(
        "anagram_rush: {steps} moves agree with Python ({hints_seen} times the hints' state too)"
    );
}

fn made(seed: u64, settings: Value) -> Value {
    ok(
        "anagram_rush.make",
        json!({"seed": seed, "settings": settings, "content": fixture("anagram_rush_play")["bank"]}),
    )
}

fn sorted(word: &str) -> Vec<char> {
    let mut c: Vec<char> = word.chars().collect();
    c.sort_unstable();
    c
}

#[test]
fn decks_hold_each_length_scrambled_so_they_spell_no_word() {
    let bank = &fixture("anagram_rush_play")["bank"];
    let (mut tiles_total, mut spelling) = (0, 0);
    for (seed, settings) in [
        (1u64, json!({})),
        (2, json!({"min_len": 4, "max_len": 8, "time_limit_s": 300})),
        (
            3,
            json!({"min_len": 8, "max_len": 6, "increasing": true, "skip_s": 0}),
        ),
        (
            4,
            json!({"min_len": 7, "max_len": 7, "time_limit_s": 30, "skip_s": 15}),
        ),
    ] {
        let puzzle = made(seed, settings.clone());
        assert_eq!(puzzle, made(seed, settings.clone()), "the same seed");
        let lo = settings["min_len"].as_u64().unwrap_or(5);
        let hi = settings["max_len"].as_u64().unwrap_or(6);
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let decks = puzzle["decks"].as_object().unwrap();
        assert_eq!(
            decks.keys().cloned().collect::<Vec<_>>(),
            (lo..=hi).map(|n| n.to_string()).collect::<Vec<_>>()
        );
        for (n, deck) in decks {
            let answers = strings(&bank["answers"][n]);
            let valid = strings(&bank["valid"][n]);
            let deck = deck.as_array().unwrap();
            assert_eq!(deck.len(), answers.len().min(40));
            let mut seen = vec![];
            for entry in deck {
                let word = entry["word"].as_str().unwrap();
                assert!(answers.iter().any(|a| a == word) && !seen.contains(&word));
                seen.push(word);
                let tiles = strings(&entry["tiles"]).concat();
                assert_eq!(
                    sorted(&tiles),
                    sorted(word),
                    "the tiles are the word's letters"
                );
                tiles_total += 1;
                spelling += usize::from(valid.contains(&tiles));
                // a guess can be the word or one of its anagrams in the list, nothing else
                let near: Vec<String> = valid
                    .iter()
                    .filter(|w| w.as_str() != word && sorted(w) == sorted(word))
                    .cloned()
                    .collect();
                let mut got = strings(&entry["anagrams"]);
                got.sort();
                assert_eq!(got, near, "{word}'s anagrams");
            }
        }
        let draws = puzzle["draws"].as_array().unwrap();
        assert_eq!(draws.len(), 120);
        assert!(
            draws
                .iter()
                .all(|d| (lo..=hi).contains(&d.as_u64().unwrap()))
        );
    }
    assert!(
        spelling * 50 <= tiles_total,
        "{spelling} of {tiles_total} tiles spell a word"
    );
}

#[test]
fn a_deck_needs_everyday_words_of_each_length() {
    let content = json!({"answers": {"5": ["table", "chair"]}, "valid": {"5": ["table", "chair"]}});
    for (settings, content) in [
        (json!({"min_len": 5, "max_len": 6}), content.clone()),
        (json!({"min_len": 5, "max_len": 5}), json!(null)),
        (json!({"min_len": 3}), content.clone()),
        (json!({"time_limit_s": 5}), content.clone()),
    ] {
        assert!(fails(
            "anagram_rush.make",
            json!({"seed": 1, "settings": settings, "content": content})
        ));
    }
    let one = ok(
        "anagram_rush.make",
        json!({"seed": 1, "settings": {"min_len": 5, "max_len": 5}, "content": content}),
    );
    assert_eq!(one["decks"]["5"].as_array().unwrap().len(), 2);
}

/// A puzzle with known words: `table` and `bleat`/`ablet` as its anagrams, `chair` after it.
fn small() -> Value {
    json!({"decks": {"5": [
              {"word": "table", "tiles": ["b", "e", "t", "l", "a"], "anagrams": ["bleat"]},
              {"word": "chair", "tiles": ["h", "a", "r", "i", "c"], "anagrams": []}]},
           "draws": [5], "time_limit_s": 60, "min_len": 5, "max_len": 5, "increasing": false, "skip_s": 4})
}

#[test]
fn a_word_ends_with_its_guess_or_a_skip_that_puts_time_on_the_clock() {
    let puzzle = small();
    let state = ok("anagram_rush.start", json!({"puzzle": puzzle}));
    let call = |state: &Value, mv: Value, ms: i64| {
        moved(
            "anagram_rush.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    let view = ok(
        "anagram_rush.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(view["word"]["tiles"], json!(["b", "e", "t", "l", "a"]));
    assert_eq!(view["word"]["first"], json!(null));
    // refused: nothing is spent
    for (mv, code) in [
        (json!({"index": 0, "guess": "tabel"}), "not_a_word"),
        (json!({"index": 0, "guess": "tables"}), "invalid_move"),
        (json!({"index": 0, "guess": "tablz"}), "not_the_letters"),
        (json!({"index": 1, "guess": "table"}), "not_current"),
        (json!({"index": 0}), "invalid_move"),
        (json!({"guess": "table"}), "invalid_move"),
    ] {
        assert_eq!(call(&state, mv, 5_000).unwrap_err(), code);
    }
    // a word of the list that isn't the deck's counts, in any case and with spaces
    let (next, said, finished, pause) =
        call(&state, json!({"index": 0, "guess": " BLEAT "}), 5_000).unwrap();
    assert_eq!(
        (
            said["result"].clone(),
            said["letters"].clone(),
            finished,
            pause
        ),
        (json!("solved"), json!(5), false, 0)
    );
    assert_eq!(said["next"]["tiles"], json!(["h", "a", "r", "i", "c"]));
    // a skip shows the word and puts its seconds on the clock
    let (skipped, said, finished, pause) =
        call(&next, json!({"index": 1, "skip": true}), 9_000).unwrap();
    assert_eq!(
        (said["answer"].clone(), finished, pause),
        (json!("chair"), false, -4_000)
    );
    // the deck came round: the first word again
    assert_eq!(said["next"]["tiles"], json!(["b", "e", "t", "l", "a"]));
    let facts = ok(
        "anagram_rush.result",
        json!({"puzzle": puzzle, "state": skipped}),
    );
    assert_eq!(
        (
            facts["solved"].clone(),
            facts["skipped"].clone(),
            facts["letters"].clone()
        ),
        (json!(1), json!(1), json!(5))
    );
}

#[test]
fn the_clock_ends_a_run_at_its_time_a_skip_and_the_grace() {
    let puzzle = small();
    let state = ok("anagram_rush.start", json!({"puzzle": puzzle}));
    let call = |mv: Value, ms: i64| {
        moved(
            "anagram_rush.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    // a skip whose seconds reach the clock's end ends the run (60 s, a skip is 4 s)
    for (ms, over) in [(55_999, false), (56_000, true)] {
        let (_, said, finished, pause) = call(json!({"index": 0, "skip": true}), ms).unwrap();
        assert_eq!(
            (finished, pause, said["next"].is_null()),
            (over, -4_000, over)
        );
    }
    // a guess at the end of the clock and 1.5 s of grace counts, and it is the last; later is not counted
    let (_, said, finished, _) = call(json!({"index": 0, "guess": "table"}), 61_500).unwrap();
    assert_eq!(
        (said["result"].clone(), finished, said["next"].is_null()),
        (json!("solved"), true, true)
    );
    let (late, said, finished, _) = call(json!({"index": 0, "guess": "table"}), 61_501).unwrap();
    assert_eq!((said["time_up"].clone(), finished), (json!(true), true));
    assert_eq!(
        moved("anagram_rush.move", json!({"puzzle": puzzle, "state": late, "move": {"index": 0, "skip": true}, "elapsed_ms": 62_000})).unwrap_err(),
        "game_finished"
    );
    // the word on screen when the clock ran out is the reveal's last
    let reveal = ok(
        "anagram_rush.reveal",
        json!({"puzzle": puzzle, "state": late}),
    );
    assert_eq!(
        reveal["words"],
        json!([{"word": "table", "result": "open", "guess": null}])
    );
}

#[test]
fn the_first_letter_once_a_word_and_a_growing_run_gets_longer() {
    let puzzle = small();
    let state = ok("anagram_rush.start", json!({"puzzle": puzzle}));
    let hint = |state: &Value, extra: Value| {
        let mut args = json!({"puzzle": puzzle, "state": state, "key": "first_letter"});
        for (k, v) in extra.as_object().unwrap() {
            args[k] = v.clone();
        }
        ok("anagram_rush.hint", args)
    };
    assert!(hint(&state, json!({"index": 1}))["error"].is_object());
    assert!(
        ok(
            "anagram_rush.hint",
            json!({"puzzle": puzzle, "state": state, "key": "peek"})
        )["error"]
            .is_object()
    );
    let given = hint(&state, json!({"index": 0}));
    assert_eq!(given["hint"], json!({"index": 0, "letter": "t"}));
    assert!(
        hint(&given["state"], json!({}))["error"].is_object(),
        "once a word"
    );
    let view = ok(
        "anagram_rush.view",
        json!({"puzzle": puzzle, "state": given["state"]}),
    );
    assert_eq!(view["word"]["first"], json!("t"));
    // growing: the shortest length, one letter more every 2 words solved
    let mut grow = small();
    let word = |w: &str| json!({"word": w, "tiles": w.chars().rev().map(String::from).collect::<Vec<_>>(), "anagrams": []});
    grow["decks"] =
        json!({"4": [word("park"), word("moon")], "5": [word("table")], "6": [word("planet")]});
    grow["min_len"] = json!(4);
    grow["max_len"] = json!(6);
    grow["increasing"] = json!(true);
    let mut state = ok("anagram_rush.start", json!({"puzzle": grow}));
    let mut lengths = vec![];
    for (at, guess) in [(0, "park"), (1, "moon"), (2, "table"), (3, "table")] {
        let view = ok("anagram_rush.view", json!({"puzzle": grow, "state": state}));
        lengths.push(view["word"]["length"].as_u64().unwrap());
        let (next, ..) = moved(
            "anagram_rush.move",
            json!({"puzzle": grow, "state": state, "move": {"index": at, "guess": guess}, "elapsed_ms": 1_000 * (at + 1)}),
        )
        .unwrap();
        state = next;
    }
    assert_eq!(lengths, [4, 4, 5, 5]);
}

#[test]
fn the_hints_call_says_what_stops_the_first_letter() {
    let puzzle = small();
    let state = ok("anagram_rush.start", json!({"puzzle": puzzle}));
    let kinds = |state: &Value, extra: Value| {
        let mut args = json!({"puzzle": puzzle, "state": state, "elapsed_ms": 1_000});
        for (k, v) in extra.as_object().unwrap() {
            args[k] = v.clone();
        }
        ok("anagram_rush.hints", args)
    };
    let first = kinds(&state, json!({}));
    assert_eq!(
        first["hints"],
        json!([{"key": "first_letter", "state": "available", "why": null}])
    );
    assert_eq!(
        (
            first["try"].clone(),
            first["lock"].clone(),
            first["given"].clone()
        ),
        (json!(1), json!(null), json!(0))
    );
    // the caller's most: none left once that many are taken
    assert_eq!(
        kinds(&state, json!({"max": 0}))["hints"][0],
        json!({"key": "first_letter", "state": "locked", "why": {"code": "max", "max": 0}})
    );
    assert_eq!(
        kinds(&state, json!({"max": 3, "used": 3}))["hints"][0]["why"],
        json!({"code": "max", "max": 3})
    );
    assert_eq!(
        kinds(&state, json!({"max": 3, "used": 2}))["hints"][0]["state"],
        json!("available")
    );
    // taken for this word: used; a new word, available again
    let given = ok(
        "anagram_rush.hint",
        json!({"puzzle": puzzle, "state": state, "key": "first_letter"}),
    );
    let taken = kinds(&given["state"], json!({}));
    assert_eq!(
        (
            taken["hints"][0]["state"].clone(),
            taken["hints"][0]["why"].clone(),
            taken["given"].clone()
        ),
        (json!("used"), json!({"code": "used"}), json!(1))
    );
    let (next, ..) = moved("anagram_rush.move", json!({"puzzle": puzzle, "state": given["state"], "move": {"index": 0, "skip": true}, "elapsed_ms": 1_000})).unwrap();
    assert_eq!(
        kinds(&next, json!({}))["hints"][0]["state"],
        json!("available")
    );
    // the run is over: no word to give a letter of
    let (over, ..) = moved("anagram_rush.move", json!({"puzzle": puzzle, "state": state, "move": {"index": 0, "skip": true}, "elapsed_ms": 56_000})).unwrap();
    assert_eq!(
        kinds(&over, json!({}))["hints"][0],
        json!({"key": "first_letter", "state": "locked", "why": {"code": "no_word"}})
    );
    // La Promo's anagram game has no other call of this kind
    for call in [
        "anagram_rush.timing",
        "anagram_rush.copy",
        "anagram_rush.issues",
        "anagram_rush.waits",
    ] {
        assert!(
            fails(
                call,
                json!({"puzzle": puzzle, "state": state, "seed": 1, "elapsed_ms": 0})
            ),
            "{call}"
        );
    }
}
