//! Every La Promo game's hooks against the calls the engine offers (CONTRACT.md, "Beyond play").
//! `tests/fixtures/hooks.json` (from `hooks()` in tests/make_fixtures.py) lists, for each of La
//! Promo's 66 games, what its Python overrides of `DailyGame`'s hooks; this test asks the engine
//! (with a puzzle and a state of the game's own fixture) which calls it offers, and wants the two
//! to say the same: a hook with no call is a gap, a call with no hook is more than La Promo has.
//! `cargo test --release --test contract hooks -- --nocapture` prints the table STATUS.md holds.

use super::fixture;
use game_engine::call;
use serde_json::{Value, json};

/// Calls the engine offers where La Promo's Python has no such hook, on purpose: Quick-Fire's student
/// order is made in `new_state` there (by `seed_for(salt, day, profile)`), and `copy` is it here.
const ALSO: [(&str, &str); 1] = [("daily_quiz", "copy")];

/// The calls the table is about, each with the Python hooks that ask for it.
const CALLS: [&str; 8] = [
    "timing", "hints", "hint", "waits", "copy", "issues", "ask", "taps",
];

/// Whether the engine offers `name` for these arguments (anything but "no function").
fn offered(name: &str, args: &Value) -> bool {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    !answer["error"]
        .as_str()
        .is_some_and(|e| e.starts_with("no function"))
}

/// A call's `ok`, or the answer as text when it failed.
fn tried(name: &str, args: Value) -> Result<Value, String> {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    answer.get("ok").cloned().ok_or_else(|| answer.to_string())
}

/// A puzzle of the game from its own fixture (the engine's, as the contract tests replay it).
fn puzzle_of(game: &str) -> Result<Value, String> {
    let file = match game {
        "in_order" | "liftoff" | "link_chain" => game.to_string(),
        _ => format!("{game}_play"),
    };
    let data = fixture(&file);
    let first = data.get("plays").unwrap_or(&data)[0].clone();
    if first.get("puzzle").is_some() {
        return Ok(first["puzzle"].clone());
    }
    let mut content = first["content"].clone();
    match game {
        // the games whose day is made with a list the fixture keeps beside its plays
        "globle" => {
            content = json!({"countries": data["countries"], "region": content["region"], "targets": content["targets"]});
        }
        "word_of_the_day" => {
            let key = content["length_key"].as_str().unwrap().to_string();
            content["valid"] = data["dictionary"][key.as_str()].clone();
        }
        _ => {}
    }
    let settings = first.get("settings").cloned().unwrap_or(json!({}));
    tried(
        &format!("{game}.make"),
        json!({"seed": 7, "settings": settings, "content": content}),
    )
}

fn has(hooks: &[&str], names: &[&str]) -> bool {
    names.iter().any(|n| hooks.contains(n))
}

#[test]
fn every_hook_la_promo_overrides_has_its_call_and_no_call_is_offered_without_one() {
    let hooks = fixture("hooks");
    let games = hooks["games"].as_object().unwrap();
    assert_eq!(games.len(), 66, "La Promo's games");
    let mut rows = vec![];
    let mut gaps = vec![];
    for (game, row) in games {
        let python: Vec<&str> = row["hooks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_str().unwrap())
            .collect();
        let keys = !row["hint_keys"].as_array().unwrap().is_empty();
        // what La Promo's hooks ask the engine for. A hint's lock and its unavailable reasons only
        // matter where the game has hints (a game of La Promo's `RevealSteps` inherits `hint_lock`
        // with no hint to lock); a game that tells the try (`current_try`) has `hints` for it.
        let wanted = [
            has(&python, &["min_time_ms", "fast_play"]),
            keys || python.contains(&"current_try"),
            python.contains(&"give_hint"),
            row["has_waits"] == true,
            python.contains(&"play_copy"),
            python.contains(&"content_issues"),
            python.contains(&"judge_ask"),
            has(&python, &["take_moves", "check_moves"]),
        ];
        let started = puzzle_of(game).and_then(|puzzle| {
            let state = tried(&format!("{game}.start"), json!({"puzzle": puzzle}))?;
            Ok((puzzle, state))
        });
        let (puzzle, state) = match started {
            Ok(both) => both,
            Err(why) => {
                gaps.push(format!("{game}: no puzzle to ask with: {why}"));
                continue;
            }
        };
        let step = json!({"puzzle": puzzle, "state": state});
        let probes = [
            ("timing", step.clone()),
            ("hints", step.clone()),
            (
                "hint",
                json!({"puzzle": puzzle, "state": state, "key": "x"}),
            ),
            (
                "waits",
                json!({"puzzle": puzzle, "state": state, "elapsed_ms": 0}),
            ),
            ("copy", json!({"puzzle": puzzle, "seed": 1})),
            ("issues", json!({"puzzle": puzzle})),
            (
                "ask",
                json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 0}),
            ),
            ("taps", json!({"puzzle": puzzle, "answers": null})),
        ];
        let mut cells = vec![];
        for (i, (call_name, args)) in probes.iter().enumerate() {
            // a tap log is read by `check` (a submit game's), never a call of its own
            let name = if *call_name == "taps" {
                "check"
            } else {
                call_name
            };
            let there = offered(&format!("{game}.{name}"), args);
            let cell = match (wanted[i], there) {
                (true, true) => "✓",
                (false, false) => "–",
                (true, false) => {
                    gaps.push(format!("{game}: {call_name} is wanted and not offered"));
                    "✗"
                }
                // a submit game's `check` is its play, not a tap log
                (false, true) if *call_name == "taps" => "–",
                (false, true) if ALSO.contains(&(game.as_str(), *call_name)) => "✓*",
                (false, true) => {
                    gaps.push(format!("{game}: {call_name} is offered and no hook asks"));
                    "+"
                }
            };
            cells.push(cell);
        }
        rows.push((game.clone(), python.join(", "), cells));
    }
    println!("| Game | La Promo overrides | {} |", CALLS.join(" | "));
    println!("| --- | --- | {} |", vec!["---"; CALLS.len()].join(" | "));
    for (game, python, cells) in &rows {
        println!("| {game} | {python} | {} |", cells.join(" | "));
    }
    println!(
        "\n`✓*`: there is no such hook in La Promo's Python, on purpose (daily_quiz: `copy` makes the student's order that `new_state` makes there)."
    );
    assert!(gaps.is_empty(), "gaps:\n{}", gaps.join("\n"));
}
