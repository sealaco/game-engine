//! Word Search+ against La Promo's Python (`word_search_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay};
use game_engine::word_search::line_cells;
use serde_json::{Value, json};

#[test]
fn the_cells_of_a_line_match_python() {
    let fixture = fixture("word_search_play");
    for case in fixture["lines"].as_array().unwrap() {
        let (n, a, b) = (
            case["n"].as_u64().unwrap() as usize,
            case["a"].as_u64().unwrap() as usize,
            case["b"].as_u64().unwrap() as usize,
        );
        assert_eq!(json!(line_cells(n, a, b)), case["cells"], "{n}: {a} to {b}");
    }
}

#[test]
fn word_search_plays_match_python() {
    let fixture = fixture("word_search_play");
    let (mut steps, mut quick, mut warned) = (0, 0, 0);
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        assert_sound(puzzle);
        let (state, n) = replay("word_search", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok(
            "word_search.result",
            json!({"puzzle": puzzle, "state": state}),
        );
        assert_eq!(facts["words"], case["found"]);
        assert_eq!(
            (&facts["done_ms"], &facts["end"]),
            (&case["done_ms"], &case["end"])
        );
        assert_eq!(
            ok(
                "word_search.reveal",
                json!({"puzzle": puzzle, "state": state})
            ),
            case["reveal"]
        );
        // 1.5 s a listed word, and a word found under 400 ms after the last is quicker than a person finds it
        quick += usize::from(super::timing_matches(
            "word_search",
            puzzle,
            &state,
            &case["timing"],
        ));
        // a grid that holds fewer listed or bonus words than wanted
        let issues = ok("word_search.issues", json!({"puzzle": puzzle}));
        assert_eq!(issues, case["issues"]);
        warned += issues.as_array().unwrap().len();
    }
    assert!(quick >= 3 && warned >= 1, "quick {quick}, warned {warned}");
    println!(
        "word_search: {steps} steps agree with Python ({quick} flagged as quick, {warned} warnings)"
    );
}

/// What a grid promises: every placed word is where it says (either way round), none is inside
/// another, and the letters are A to Z.
fn assert_sound(p: &Value) {
    let n = p["size"].as_u64().unwrap() as usize;
    let grid = p["grid"].as_str().unwrap();
    assert_eq!(grid.len(), n * n);
    assert!(grid.bytes().all(|b| b.is_ascii_uppercase()));
    let placed = p["placed"].as_array().unwrap();
    for (i, w) in placed.iter().enumerate() {
        let word = w["word"].as_str().unwrap();
        let cells = line_cells(
            n,
            w["a"].as_u64().unwrap() as usize,
            w["b"].as_u64().unwrap() as usize,
        )
        .unwrap();
        assert_eq!(cells.len(), word.len());
        let text: String = cells.iter().map(|&k| grid.as_bytes()[k] as char).collect();
        assert_eq!(text, word, "{word} sits on its line");
        for other in &placed[i + 1..] {
            let o = other["word"].as_str().unwrap();
            let rev = |s: &str| s.chars().rev().collect::<String>();
            assert!(
                !(word.contains(o)
                    || o.contains(word)
                    || word.contains(&rev(o))
                    || o.contains(&rev(word))),
                "{word} and {o}"
            );
        }
    }
}

fn themes() -> Value {
    let names = ["Fruit", "Rivers", "Tools", "Birds", "Colours"];
    let words = [
        vec![
            "APPLE", "BANANA", "CHERRY", "GRAPE", "LEMON", "MANGO", "MELON", "PEACH", "PLUM",
            "PEAR", "FIG", "LIME", "OLIVE", "ORANGE",
        ],
        vec![
            "NILE", "AMAZON", "DANUBE", "RHINE", "THAMES", "SEINE", "VOLGA", "LOIRE", "CONGO",
            "NIGER", "YUKON", "ORONTES", "LITANI",
        ],
        vec![
            "HAMMER", "SAW", "DRILL", "PLIERS", "WRENCH", "CHISEL", "LEVEL", "FILE", "RULER",
            "AXE", "SPADE", "RAKE", "HOE", "TROWEL",
        ],
        vec![
            "EAGLE", "FALCON", "ROBIN", "SPARROW", "HERON", "SWAN", "OWL", "CROW", "FINCH",
            "STORK", "PARROT", "RAVEN", "DOVE",
        ],
        vec![
            "RED", "BLUE", "GREEN", "YELLOW", "PURPLE", "ORANGE", "PINK", "BROWN", "BLACK",
            "WHITE", "GREY", "TEAL", "GOLD",
        ],
    ];
    json!({"themes": names.iter().zip(words).map(|(n, w)| json!({"name": n, "words": w})).collect::<Vec<_>>()})
}

fn made(seed: u64, settings: Value, content: &Value) -> Value {
    ok(
        "word_search.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

#[test]
fn a_seed_makes_the_same_grid_from_the_themes() {
    let content = themes();
    for (seed, size, count, dirs, bonus, fill) in [
        (1, 10, 10, "all", 2, true),
        (2, 8, 6, "straight", 0, false),
        (3, 12, 11, "diagonal", 3, true),
        (4, 7, 4, "all", 1, false),
    ] {
        let settings = json!({"size": size, "count": count, "dirs": dirs, "bonus_words": bonus, "theme_fill": fill});
        let puzzle = made(seed, settings.clone(), &content);
        assert_eq!(puzzle, made(seed, settings, &content));
        assert_sound(&puzzle);
        let placed = puzzle["placed"].as_array().unwrap();
        let listed = placed.iter().filter(|w| w["bonus"] == false).count();
        assert!(listed <= count && placed.len() - listed <= bonus);
        assert!(
            listed + 2 >= count.min(8),
            "{listed} of {count} words listed"
        );
        // which ways the words run
        for w in placed {
            let n = size as i64;
            let (a, b) = (w["a"].as_i64().unwrap(), w["b"].as_i64().unwrap());
            let (dr, dc) = (b / n - a / n, b % n - a % n);
            let straight = dr == 0 || dc == 0;
            match dirs {
                "straight" => assert!(straight && dr >= 0 && dc >= 0, "forward and straight"),
                "diagonal" => assert!(dc >= 0, "never backwards along a row"),
                _ => {}
            }
        }
    }
    assert_ne!(made(1, json!({}), &content), made(2, json!({}), &content));
}

#[test]
fn word_search_finds_lines_either_way_round_and_ends_with_the_list_or_the_clock() {
    let content = themes();
    let puzzle = made(
        6,
        json!({"size": 9, "count": 5, "bonus_words": 1, "time_limit_s": 100}),
        &content,
    );
    let placed = puzzle["placed"].as_array().unwrap().clone();
    let drag = |state: &Value, a: u64, b: u64, ms: i64| {
        moved(
            "word_search.move",
            json!({"puzzle": puzzle, "state": state, "move": {"a": a, "b": b}, "elapsed_ms": ms}),
        )
    };
    let mut state = ok("word_search.start", json!({"puzzle": puzzle}));
    let view = ok(
        "word_search.view",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(view["grid"].as_array().unwrap().len(), 9);
    assert!(
        view["words"]
            .as_array()
            .unwrap()
            .windows(2)
            .all(|w| w[0].as_str() <= w[1].as_str()),
        "the list is in order"
    );
    for (mv, code) in [
        (json!({"a": 0}), "invalid_move"),
        (json!({"a": 0, "b": 81}), "invalid_move"),
        (json!({"a": -1, "b": 2}), "invalid_move"),
        (json!({"a": "0", "b": 1}), "invalid_move"),
        (json!({}), "invalid_move"),
        (json!({"a": 0, "b": 11}), "not_a_line"),
    ] {
        let got = moved(
            "word_search.move",
            json!({"puzzle": puzzle, "state": state, "move": mv}),
        );
        assert_eq!(got.unwrap_err(), code, "{mv}");
    }
    let (_, answer, ..) = drag(&state, 3, 3, 100).unwrap();
    assert_eq!(answer["result"], "miss", "one cell is not a word");
    let listed = placed.iter().filter(|w| w["bonus"] == false).count();
    for (k, w) in placed.iter().enumerate() {
        let (a, b) = (w["a"].as_u64().unwrap(), w["b"].as_u64().unwrap());
        let (a, b) = if k % 2 == 0 { (a, b) } else { (b, a) }; // backwards counts
        let (next, answer, finished, _) = drag(&state, a, b, 1_000 * (k as i64 + 1)).unwrap();
        assert_eq!(
            (answer["result"].as_str(), answer["bonus"].clone()),
            (Some("found"), w["bonus"].clone())
        );
        let got = next["found"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["bonus"] == false)
            .count();
        assert_eq!(finished, got == listed);
        state = next;
        if finished {
            break;
        }
        assert_eq!(drag(&state, a, b, 99_000).unwrap().1["result"], "already");
    }
    let facts = ok(
        "word_search.result",
        json!({"puzzle": puzzle, "state": state}),
    );
    assert_eq!(
        (facts["found"].as_u64(), facts["listed"].as_u64()),
        (Some(listed as u64), Some(listed as u64))
    );
    assert_eq!(state["end"], "all");
    assert!(facts["done_ms"].is_i64() || facts["done_ms"].is_u64());
    assert_eq!(drag(&state, 0, 1, 0).unwrap_err(), "game_finished");
    // the clock: a line in the grace counts and ends it, a later one is not counted
    let fresh = ok("word_search.start", json!({"puzzle": puzzle}));
    let (a, b) = (
        placed[0]["a"].as_u64().unwrap(),
        placed[0]["b"].as_u64().unwrap(),
    );
    let (timed, _, finished, _) = drag(&fresh, a, b, 100_000).unwrap();
    assert!(finished && timed["end"] == "time" && timed["found"].as_array().unwrap().len() == 1);
    let (over, answer, finished, _) = drag(&fresh, a, b, 101_501).unwrap();
    assert!(
        finished && answer["result"] == "time_up" && over["found"].as_array().unwrap().is_empty()
    );
    let hidden = made(
        6,
        json!({"size": 9, "count": 5, "hide_list": true}),
        &content,
    );
    let view = ok(
        "word_search.view",
        json!({"puzzle": hidden, "state": ok("word_search.start", json!({"puzzle": hidden}))}),
    );
    assert!(view["words"].is_null() && view["count"].as_u64().unwrap() >= 1);
    assert!(fails(
        "word_search.make",
        json!({"seed": 1, "settings": {"size": 6}, "content": content})
    ));
    assert!(fails(
        "word_search.make",
        json!({"seed": 1, "settings": {"dirs": "up"}, "content": content})
    ));
    assert!(fails(
        "word_search.make",
        json!({"seed": 1, "settings": {"count": 13}, "content": content})
    ));
    assert!(fails(
        "word_search.make",
        json!({"seed": 1, "content": {"themes": []}})
    ));
    assert!(fails("word_search.make", json!({"seed": 1})));
}
