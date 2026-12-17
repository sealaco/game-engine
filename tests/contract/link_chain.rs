//! Link Chain against La Promo's Python (`link_chain.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use serde_json::{Value, json};
use std::collections::HashSet;

#[test]
fn link_chain_finds_the_same_chains_unplayable_as_python() {
    let fixture = fixture("link_chain");
    let compounds = &fixture["compounds"];
    let problems = fixture["problems"].as_array().unwrap();
    for case in problems {
        let got = ok(
            "link_chain.problems",
            json!({"words": case["words"], "compounds": compounds}),
        );
        assert_eq!(got, case["why"], "{}", case["words"]);
    }
    let bad = problems
        .iter()
        .filter(|c| !c["why"].as_array().unwrap().is_empty())
        .count();
    println!(
        "link_chain: {} chains judged as Python judges them ({bad} unplayable)",
        problems.len()
    );
}

/// `make` on a fixture's chain: the puzzle, or the reason it was refused.
fn made(case: &Value, seed: u64, compounds: &Value) -> Result<Value, String> {
    let mut content = case["content"].clone();
    content["compounds"] = compounds.clone();
    let answer: Value = serde_json::from_str(&game_engine::call(
        &json!({"fn": "link_chain.make", "args": {"seed": seed, "content": content}}).to_string(),
    ))
    .unwrap();
    match answer.get("ok") {
        Some(puzzle) => Ok(puzzle.clone()),
        None => Err(answer["error"].to_string()),
    }
}

#[test]
fn link_chain_tiles_hold_the_word_and_its_decoys() {
    let fixture = fixture("link_chain");
    let compounds = &fixture["compounds"];
    let mut count = 0;
    for case in fixture["made"].as_array().unwrap() {
        let python = &case["python"];
        let puzzle =
            made(case, 7, compounds).unwrap_or_else(|e| panic!("{e}: {}", case["content"]));
        assert_eq!(puzzle, made(case, 7, compounds).unwrap(), "the same seed");
        // what the day's row and the chain decide is La Promo's, key for key
        for key in ["words", "clues", "links", "mode", "decoys", "first_letter"] {
            assert_eq!(puzzle[key], python[key], "{key}");
        }
        let words: Vec<String> = python["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect();
        let (tiles, decoys) = (
            puzzle["tiles"].as_array().unwrap(),
            puzzle["decoy_letters"].as_array().unwrap(),
        );
        assert_eq!(tiles.len(), words.len() - 2);
        for (i, (laid, extra)) in tiles.iter().zip(decoys).enumerate() {
            count += 1;
            let word = &words[i + 1];
            let strs = |v: &Value| -> Vec<String> {
                v.as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t.as_str().unwrap().to_string())
                    .collect()
            };
            let (laid, extra) = (strs(laid), strs(extra));
            let keys = case["content"]["row"]["mode"] == "keys";
            assert_eq!(laid.len(), if keys { 0 } else { word.len() + extra.len() });
            assert_eq!(
                extra.len(),
                if keys {
                    0
                } else {
                    python["decoys"].as_u64().unwrap() as usize
                }
            );
            let mut sorted = extra.clone();
            sorted.sort();
            assert_eq!(sorted, extra, "decoys in order");
            assert_eq!(
                extra.iter().collect::<HashSet<_>>().len(),
                extra.len(),
                "decoys all different"
            );
            assert!(
                extra.iter().all(|d| !word.contains(d.as_str())),
                "decoys not in the word"
            );
            if !laid.is_empty() {
                let mut have: Vec<String> = word
                    .chars()
                    .map(String::from)
                    .chain(extra.clone())
                    .collect();
                have.sort();
                let mut got = laid.clone();
                got.sort();
                assert_eq!(got, have, "the word's letters and the decoys");
            }
        }
    }
    assert!(count > 100);
    println!("link_chain: {count} words' tiles checked");
}

#[test]
fn link_chain_refuses_a_chain_it_cannot_play() {
    let fixture = fixture("link_chain");
    let compounds = &fixture["compounds"];
    let unplayable = fixture["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            !c["why"].as_array().unwrap().is_empty() && c["words"].as_array().unwrap().len() >= 3
        })
        .unwrap();
    let links = unplayable["words"].as_array().unwrap().len() - 2;
    let case = json!({"content": {"id": "x", "words": unplayable["words"], "clues": [],
        "row": {"links": links, "mode": "keys", "decoys": 0, "first_letter": false}}});
    let err = made(&case, 1, compounds).unwrap_err();
    assert!(err.contains("can't be played"), "{err}");
    // a row that isn't this chain's
    let mut wrong_row = fixture["made"][0].clone();
    wrong_row["content"]["row"]["links"] = json!(9);
    assert!(
        made(&wrong_row, 1, compounds)
            .unwrap_err()
            .contains("links")
    );
}

#[test]
fn link_chain_plays_match_python() {
    let fixture = fixture("link_chain");
    let (mut steps, mut ended) = (0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("link_chain", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "link_chain.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts, case["facts"]);
        assert_eq!(
            ok(
                "link_chain.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        ended += usize::from(facts["done_ms"].is_number());
    }
    println!(
        "link_chain: {steps} moves agree with Python ({ended} chains finished with every word found)"
    );
}

#[test]
fn link_chain_checks_the_day_against_the_bank_like_python() {
    let fixture = fixture("link_chain");
    let compounds: Vec<Value> = fixture["compounds"].as_array().unwrap().clone();
    let (mut cases, mut seen) = (0, std::collections::BTreeSet::new());
    for play in fixture["plays"].as_array().unwrap() {
        for case in play["issues"].as_array().unwrap() {
            // the compound list as that bank had it: some pairs out, some in
            let gone = case["drop"].as_array().unwrap();
            let mut pairs: Vec<Value> = compounds
                .iter()
                .filter(|p| !gone.contains(p))
                .cloned()
                .collect();
            pairs.extend(case["add"].as_array().unwrap().iter().cloned());
            let mut day = play["puzzle"].clone();
            for (key, value) in case["patch"].as_object().unwrap() {
                day[key] = value.clone();
            }
            let got = ok(
                "link_chain.issues",
                json!({"puzzle": day, "content": {"chains": case["chains"], "compounds": pairs}}),
            );
            assert_eq!(
                got, case["issues"],
                "{}: {}",
                case["what"], play["puzzle"]["words"]
            );
            // without a bank only a Prom day with no Prom chain is told
            let alone = ok("link_chain.issues", json!({"puzzle": day}));
            let warned: Vec<Value> = case["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["code"] == "no_prom_chain")
                .cloned()
                .collect();
            assert_eq!(alone, json!(warned));
            cases += 1;
            for code in super::codes(&got) {
                seen.insert(code);
            }
        }
    }
    for code in [
        "chain_gone",
        "chain_changed",
        "chain_unplayable",
        "tiles_lay_other",
        "no_prom_chain",
    ] {
        assert!(seen.contains(code), "never saw {code}: {seen:?}");
    }
    println!("link_chain: {cases} days against the bank agree with Python ({seen:?})");
}

#[test]
fn link_chain_is_won_word_by_word_and_a_hint_changes_what_the_player_sees() {
    let fixture = fixture("link_chain");
    let case = fixture["made"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            let row = &c["content"]["row"];
            row["mode"] == "tiles"
                && row["links"].as_u64().unwrap() >= 2
                && row["decoys"].as_u64().unwrap() >= 1
                && row["first_letter"] == false
        })
        .unwrap();
    let mut content = case["content"].clone();
    content["compounds"] = fixture["compounds"].clone();
    let settings = json!({"order": "any", "passes": 1, "wrong_per_link": 2});
    let puzzle = ok(
        "link_chain.make",
        json!({"seed": 4, "settings": settings, "content": content}),
    );
    let words: Vec<String> = puzzle["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_string())
        .collect();
    let links = words.len() - 2;
    let mut state = ok("link_chain.start", json!({"puzzle": puzzle}));
    let call = |state: &Value, mv: Value, ms: i64| {
        moved(
            "link_chain.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}),
        )
    };
    let view = ok("link_chain.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        view["can_solve"],
        json!([0, links - 1]),
        "any order: the first and the last"
    );
    assert_eq!(view["words"][0]["found"], Value::Null);
    // the hint takes the decoys off the first word's tiles
    let hint = ok(
        "link_chain.hint",
        json!({"puzzle": puzzle, "state": state, "key": "remove_decoys"}),
    );
    let shorter = hint["hint"]["tiles"].as_array().unwrap().len();
    assert_eq!(shorter, words[1].len());
    state = hint["state"].clone();
    let view = ok("link_chain.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(view["words"][0]["decoys_removed"], true);
    assert_eq!(view["words"][0]["tiles"].as_array().unwrap().len(), shorter);
    let again = ok(
        "link_chain.hint",
        json!({"puzzle": puzzle, "state": state, "key": "remove_decoys"}),
    );
    assert_eq!(again["error"]["code"], "no_hint");
    // the last word first, in any order
    let last = json!({"word": links - 1, "guess": words[links].to_lowercase()});
    let (next, answer, ..) = call(&state, last, 1_000).unwrap();
    assert_eq!(answer["correct"], true);
    state = next;
    let again = json!({"word": links - 1, "guess": words[links]});
    assert_eq!(call(&state, again, 2_000).unwrap_err(), "not_open");
    // a wrong word counts and can't be sent twice; the second wrong one passes the word
    let mut wrong: String = words[1].chars().rev().collect();
    if wrong == words[1] {
        wrong = format!("{}{}", &words[1][1..], &words[1][..1]);
    }
    let (next, answer, finished, _) = call(&state, json!({"guess": wrong}), 3_000).unwrap();
    assert_eq!(answer["correct"], false);
    assert_eq!(answer["wrongs_left"], 1);
    assert!(!finished);
    state = next;
    assert_eq!(
        call(&state, json!({"guess": wrong}), 3_500).unwrap_err(),
        "already_tried"
    );
    let (passed, answer, ..) = call(&state, json!({"action": "pass", "word": 0}), 4_000).unwrap();
    assert_eq!(
        (answer["passed"].clone(), answer["answer"].clone()),
        (json!(true), json!(words[1]))
    );
    let result = ok(
        "link_chain.result",
        json!({"puzzle": puzzle, "state": passed}),
    );
    assert_eq!(
        (&result["found"], &result["wrong"], &result["passed"]),
        (&json!(1), &json!(1), &json!(1))
    );
    assert!(fails(
        "link_chain.make",
        json!({"seed": 1, "settings": {"order": "sideways"}, "content": content})
    ));
}
