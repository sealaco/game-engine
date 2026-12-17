//! Equation against La Promo's Python (`equation_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay, strings};
use game_engine::equation::{
    check, equations, is_equation, normalized, result_of, starter_score, swapped, why_not_equation,
};
use serde_json::{Value, json};

const SHAPES_6: [&str; 4] = ["#+#", "#*#", "##-#", "##/#"];
const SHAPES_8: [&str; 10] = [
    "##+##", "##-##", "#*#+#", "#*#-#", "#+#*#", "##-#*#", "#*#*#", "###/#", "##*#", "##/#+#",
];

/// FNV-1a (64 bit) of the texts joined by newlines, in hex: what the fixture compares long lists by.
fn fnv(texts: &[String]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texts.join("\n").bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn ops_chars(ops: &str) -> Vec<char> {
    ops.chars().collect()
}

fn pool(length: usize, ops: &str) -> Vec<String> {
    let shapes: &[&str] = if length == 6 { &SHAPES_6 } else { &SHAPES_8 };
    shapes
        .iter()
        .filter(|s| {
            s.chars()
                .filter(|c| "+-*/".contains(*c))
                .all(|c| ops.contains(c))
        })
        .flat_map(|s| equations(s, length))
        .collect()
}

#[test]
fn every_hidden_equation_of_each_shape_matches_python() {
    let fixture = fixture("equation_play");
    for row in fixture["pools"].as_array().unwrap() {
        let (shape, length) = (
            row["shape"].as_str().unwrap(),
            row["length"].as_u64().unwrap() as usize,
        );
        let texts = equations(shape, length);
        assert_eq!(
            texts.len(),
            row["count"].as_u64().unwrap() as usize,
            "{shape} at {length}"
        );
        assert_eq!(fnv(&texts), row["hash"], "{shape} at {length}");
        assert_eq!(&strings(&row["first"])[..], &texts[..texts.len().min(3)]);
        assert_eq!(
            &strings(&row["last"])[..],
            &texts[texts.len().saturating_sub(3)..]
        );
    }
}

#[test]
fn which_texts_are_equations_and_why_not_match_python() {
    let fixture = fixture("equation_play");
    for row in fixture["checks"].as_array().unwrap() {
        let text = row["text"].as_str().unwrap();
        assert_eq!(normalized(text), row["norm"].as_str().unwrap(), "{text:?}");
        assert_eq!(is_equation(text), row["is"], "{text:?}");
        assert_eq!(
            why_not_equation(text),
            row["why"].as_str().unwrap(),
            "{text:?}"
        );
        assert_eq!(
            swapped(text).map(Value::from).unwrap_or(Value::Null),
            row["swapped"],
            "{text:?}"
        );
        for (ops, want) in row["check"].as_object().unwrap() {
            let got = check(&normalized(text), &ops_chars(ops))
                .map(Value::from)
                .unwrap_or(Value::Null);
            assert_eq!(got, *want, "{text:?} with {ops}");
        }
    }
    for row in fixture["scores"].as_array().unwrap() {
        assert_eq!(
            starter_score(
                row["text"].as_str().unwrap(),
                row["answer"].as_str().unwrap()
            ),
            row["score"].as_i64().unwrap()
        );
    }
}

fn settings(ops: &[&str]) -> Value {
    json!({"ops_allowed": ops})
}

#[test]
fn promo_years_pick_the_length_and_the_result_like_python() {
    let fixture = fixture("equation_play");
    for row in fixture["promos"].as_array().unwrap() {
        let ops: Vec<&str> = row["ops"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_str().unwrap())
            .collect();
        let year = row["year"].as_i64().unwrap();
        let args = json!({"seed": 7, "settings": settings(&ops),
                          "content": {"row": {"length": row["length"], "starter": false, "show_eq": false}, "promo": year}});
        let got: Value = serde_json::from_str(&game_engine::call(
            &json!({"fn": "equation.make", "args": args}).to_string(),
        ))
        .unwrap();
        if row.get("none").is_some() {
            assert!(got.get("error").is_some(), "{row}");
            continue;
        }
        let puzzle = &got["ok"];
        assert_eq!(puzzle["length"], row["got_length"], "{row}");
        assert_eq!(puzzle["promo_skipped"], row["skipped"], "{row}");
        assert_eq!(!puzzle["promo"].is_null(), !row["promo"].is_null(), "{row}");
        assert_eq!(puzzle["message"], row["message"], "{row}");
        if !puzzle["promo"].is_null() {
            assert_eq!(result_of(puzzle["equation"].as_str().unwrap()), year % 100);
        }
    }
}

#[test]
fn equation_plays_match_python() {
    let fixture = fixture("equation_play");
    let mut steps = 0;
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("equation", puzzle, case, &[], |_| false);
        steps += n;
        let facts = ok("equation.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(facts["solved"], case["solved"]);
        assert_eq!(facts["tries"], case["tries"]);
        assert_eq!(facts["given"], case["given"]);
        assert_eq!(facts["hints"], case["hints"]);
        assert_eq!(
            (&facts["greens"], &facts["yellows"]),
            (&case["greens"], &case["yellows"])
        );
        assert_eq!(
            ok("equation.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
    }
    println!("equation: {steps} steps agree with Python");
}

#[test]
fn equation_checks_the_day_against_the_teams_equations_like_python() {
    let (mut cases, mut seen) = (0, std::collections::BTreeSet::new());
    for play in fixture("equation_play")["plays"].as_array().unwrap() {
        for case in play["issues"].as_array().unwrap() {
            let mut day = play["puzzle"].clone();
            for (key, value) in case["patch"].as_object().unwrap() {
                // an id may be a number: the puzzle keeps it as text
                day[key] = match (key.ends_with("_id"), value.as_i64()) {
                    (true, Some(n)) => json!(n.to_string()),
                    _ => value.clone(),
                };
            }
            let got = ok(
                "equation.issues",
                json!({"puzzle": day, "content": {"equations": case["equations"]}}),
            );
            assert_eq!(got, case["issues"], "{}", case["patch"]);
            // without the equations only a promo no equation could make is told
            let alone: Vec<Value> = case["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["code"] == "promo_skipped")
                .cloned()
                .collect();
            assert_eq!(ok("equation.issues", json!({"puzzle": day})), json!(alone));
            cases += 1;
            for code in super::codes(&got) {
                seen.insert(code);
            }
        }
    }
    for code in ["mine_removed", "starter_removed", "promo_skipped"] {
        assert!(seen.contains(code), "never saw {code}: {seen:?}");
    }
    println!("equation: {cases} days against the team's equations agree with Python ({seen:?})");
}

fn made(seed: u64, settings: Value, content: Value) -> Value {
    ok(
        "equation.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

#[test]
fn a_seed_makes_the_same_playable_equation_and_its_first_guess() {
    for (i, (ops, length, show_eq)) in [
        (vec!["+", "-", "*", "/"], 6, false),
        (vec!["+", "-", "*", "/"], 8, true),
        (vec!["+", "-"], 6, true),
        (vec!["*", "/"], 8, false),
        (vec!["+"], 8, false),
    ]
    .into_iter()
    .enumerate()
    {
        let allowed: String = ops.concat();
        let content = json!({"row": {"length": length, "starter": true, "show_eq": show_eq}});
        for seed in 0..10u64 {
            let puzzle = made(seed, settings(&ops), content.clone());
            assert_eq!(puzzle, made(seed, settings(&ops), content.clone()));
            let eq = puzzle["equation"].as_str().unwrap();
            assert_eq!(eq.len(), length, "case {i}: {eq}");
            assert_eq!(check(eq, &ops_chars(&allowed)), None, "{eq}");
            // the first guess: another equation of the length, never the answer or its swap, "=" as
            // the answer's on the days it shows, and the best of its kind
            let starter = puzzle["starter"].as_str().unwrap();
            assert_eq!(check(starter, &ops_chars(&allowed)), None, "{starter}");
            assert!(starter != eq && Some(starter.to_string()) != swapped(eq));
            let others: Vec<String> = pool(length, &allowed)
                .into_iter()
                .filter(|t| t.as_str() != eq && Some(t.clone()) != swapped(eq))
                .collect();
            let right: Vec<&String> = others
                .iter()
                .filter(|t| (t.find('=') == eq.find('=')) == show_eq)
                .collect();
            // `=` where the day wants it, else (none has it so) any of the others
            let among: Vec<&String> = if right.is_empty() {
                others.iter().collect()
            } else {
                right
            };
            assert!(
                among.iter().any(|t| t.as_str() == starter),
                "{starter} for {eq}"
            );
            let best = among.iter().map(|t| starter_score(t, eq)).max().unwrap();
            assert_eq!(starter_score(starter, eq), best);
        }
    }
    assert_ne!(
        made(1, json!({}), json!(null)),
        made(2, json!({}), json!(null))
    );
    // no first guess where the row or the settings have none
    let none = made(1, json!({"starter_mode": "none"}), json!(null));
    assert!(none["starter"].is_null());
    assert!(
        made(
            1,
            json!({}),
            json!({"row": {"length": 8, "starter": false, "show_eq": false}})
        )["starter"]
            .is_null()
    );
}

#[test]
fn the_callers_picks_and_what_to_avoid_are_kept() {
    let puzzle = made(
        1,
        json!({}),
        json!({"equation": " 9 × 3 = 27 ", "starter": "12-3=9", "row": {"length": 6, "starter": true, "show_eq": false}}),
    );
    assert_eq!(
        (puzzle["equation"].as_str(), puzzle["starter"].as_str()),
        (Some("9*3=27"), Some("12-3=9"))
    );
    // a pick that doesn't fit the day's equation gives way to the app's
    let other = made(
        1,
        json!({}),
        json!({"equation": "9*3=27", "starter": "9*3=27", "row": {"length": 6, "starter": true, "show_eq": false}}),
    );
    assert_ne!(other["starter"], json!("9*3=27"));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "content": {"equation": "9*3=28"}})
    ));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "settings": settings(&["+"]), "content": {"equation": "9*3=27"}})
    ));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "content": {"equation": "1+1=2"}})
    ));
    // everything of a shape avoided but one: that one
    let all = equations("#*#", 6);
    let keep = all[0].clone();
    let avoid: Vec<&String> = all.iter().skip(1).collect();
    let puzzle = made(
        5,
        settings(&["*"]),
        json!({"avoid": avoid, "row": {"length": 6, "starter": false, "show_eq": false}}),
    );
    assert_eq!(puzzle["equation"], json!(keep));
    // a promo's message is the setting's, the caller's own `message` wins
    let promo = made(
        3,
        json!({"promo_message": "Class of 20{result}!"}),
        json!({"promo": 2027, "row": {"length": 6, "starter": false, "show_eq": false}}),
    );
    assert_eq!(
        (promo["promo"].as_i64(), promo["message"].as_str()),
        (Some(2027), Some("Class of 2027!"))
    );
    let own = made(
        3,
        json!({}),
        json!({"promo": 2027, "message": "Well done", "row": {"length": 6, "starter": false, "show_eq": false}}),
    );
    assert_eq!(own["message"], "Well done");
    let reveal = |state: &Value| ok("equation.reveal", json!({"puzzle": own, "state": state}));
    let state = ok("equation.start", json!({"puzzle": own}));
    assert!(
        reveal(&state).get("message").is_none(),
        "the message shows once it is found"
    );
    let (won, ..) = moved(
        "equation.move",
        json!({"puzzle": own, "state": state, "move": {"guess": own["equation"]}}),
    )
    .unwrap();
    assert_eq!(reveal(&won)["message"], "Well done");
}

#[test]
fn equation_marks_locks_hints_and_refuses() {
    let puzzle = json!({"length": 6, "max_tries": 4, "ops": ["+", "-", "*", "/"], "show_eq": false, "equation": "9*3=27",
                        "promo": null, "message": null, "starter": null, "accept_swapped": true, "keep_green": true, "show_yellow": true});
    let state = ok("equation.start", json!({"puzzle": puzzle}));
    let play = |state: &Value, text: &str| {
        moved(
            "equation.move",
            json!({"puzzle": puzzle, "state": state, "move": {"guess": text}}),
        )
    };
    for (text, code) in [
        ("9*3=2", "invalid_guess"),
        ("9*3=28", "not_an_equation"),
        ("a*3=27", "invalid_guess"),
        ("9*0=00", "not_an_equation"),
        ("9*3==7", "not_an_equation"),
        ("9*3=2?", "invalid_guess"),
    ] {
        assert_eq!(play(&state, text).unwrap_err(), code, "{text}");
    }
    let (won, answer, finished, _) = play(&state, "3*9=27").unwrap();
    assert!(
        finished && answer["solved"] == true && won["finished"] == true,
        "swapped around a ×"
    );
    let (one, answer, finished, _) = play(&state, "3*7=21").unwrap();
    assert!(!finished);
    assert_eq!(
        answer["marks"],
        json!([
            "wrong_spot",
            "right",
            "wrong_spot",
            "right",
            "right",
            "absent"
        ])
    );
    assert_eq!(answer["locks"], json!([null, "*", null, "=", "2", null]));
    assert_eq!(answer["not_placed"], json!(["3", "7"]));
    // hints: the result locks "=" and the right side; none is given twice; the app's keys are the four
    let hint = |state: &Value, key: &str| {
        ok(
            "equation.hint",
            json!({"puzzle": puzzle, "state": state, "key": key}),
        )
    };
    let got = hint(&one, "result");
    assert_eq!(got["hint"], json!({"eq": 3, "result": "27"}));
    let view = ok(
        "equation.view",
        json!({"puzzle": puzzle, "state": got["state"]}),
    );
    assert_eq!(view["locks"], json!([null, "*", null, "=", "2", "7"]));
    assert!(hint(&got["state"], "result").get("error").is_some());
    assert_eq!(hint(&one, "operation")["hint"], json!({"ops": ["*"]}));
    assert!(
        hint(&one, "eq_spot").get("error").is_some(),
        "the = is already in its place"
    );
    assert!(hint(&one, "nothing").get("error").is_some());
    assert_eq!(
        hint(&one, "place_char")["hint"],
        json!({"position": 0, "char": "9"})
    );
    // the last missing character is yours to find
    let mut nearly = one.clone();
    nearly["guesses"] = json!(["9*3=28"]);
    nearly["marks"] = json!([["right", "right", "right", "right", "right", "absent"]]);
    nearly["hints_seen"] = json!([0]);
    assert!(hint(&nearly, "place_char").get("error").is_some());
    // "=" shown from the start leaves no `eq_spot`, and a first guess is a row played
    let shown = json!({"length": 6, "max_tries": 4, "ops": ["+", "-", "*", "/"], "show_eq": true, "equation": "9*3=27", "promo": null, "message": null,
                       "starter": "4*8=32", "accept_swapped": false, "keep_green": false, "show_yellow": false});
    let state = ok("equation.start", json!({"puzzle": shown}));
    assert_eq!(state["given"], 1);
    let view = ok("equation.view", json!({"puzzle": shown, "state": state}));
    assert_eq!(
        (&view["given_rows"], &view["locks"], &view["not_placed"]),
        (
            &json!(1),
            &json!([null, null, null, "=", null, null]),
            &json!([])
        )
    );
    assert!(
        ok(
            "equation.hint",
            json!({"puzzle": shown, "state": state, "key": "eq_spot"})
        )
        .get("error")
        .is_some()
    );
    let (_, answer, ..) = moved(
        "equation.move",
        json!({"puzzle": shown, "state": state, "move": {"guess": "3*9=27"}}),
    )
    .unwrap();
    assert_eq!(
        answer["solved"], false,
        "no swapped answers when the settings say so"
    );
    // calls the engine turns down
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "settings": {"tries": 2}})
    ));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "settings": {"ops_allowed": []}})
    ));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "settings": {"ops_allowed": ["%"]}})
    ));
    assert!(fails(
        "equation.make",
        json!({"seed": 1, "content": {"row": {"length": 7}}})
    ));
    assert!(fails(
        "equation.view",
        json!({"puzzle": puzzle, "state": {"guesses": ["9*3=27"], "marks": [], "hints_seen": [], "given": 0, "solved": false, "finished": false}})
    ));
}
