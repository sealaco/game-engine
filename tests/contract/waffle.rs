//! Waffle against La Promo's Python (`waffle_play.json`) and on its own.

use super::{fails, fixture, moved, ok, replay, timing_matches};
use game_engine::waffle::{cells_of, colours, lines_of, min_swaps, swap_plan};
use serde_json::{Value, json};

fn chars(value: &Value) -> Vec<char> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().chars().next().unwrap())
        .collect()
}

#[test]
fn the_fewest_swaps_a_plan_and_the_marks_match_python() {
    let fixture = fixture("waffle_play");
    for n in [5usize, 7] {
        let cells: Vec<Vec<usize>> = cells_of(n).iter().map(|&(r, c)| vec![r, c]).collect();
        assert_eq!(json!(cells), fixture["cells"][n.to_string()]);
        assert_eq!(json!(lines_of(n)), fixture["lines"][n.to_string()]);
    }
    for case in fixture["swaps"].as_array().unwrap() {
        let (cur, goal) = (chars(&case["cur"]), chars(&case["goal"]));
        assert_eq!(
            min_swaps(&cur, &goal),
            case["min"].as_u64().unwrap() as usize,
            "{cur:?} to {goal:?}"
        );
        let plan = swap_plan(&cur, &goal);
        assert_eq!(json!(plan), case["plan"], "{cur:?} to {goal:?}");
        assert_eq!(plan.len(), min_swaps(&cur, &goal));
    }
    for case in fixture["marks"].as_array().unwrap() {
        let (cur, solution) = (chars(&case["cur"]), chars(&case["solution"]));
        let got: Vec<char> = colours(
            &cur,
            &solution,
            &lines_of(case["n"].as_u64().unwrap() as usize),
        );
        assert_eq!(
            json!(got.iter().map(char::to_string).collect::<Vec<_>>()),
            case["colours"]
        );
    }
}

#[test]
fn waffle_plays_match_python() {
    let fixture = fixture("waffle_play");
    let mut steps = 0;
    for case in fixture["plays"].as_array().unwrap() {
        let puzzle = &case["puzzle"];
        let (state, n) = replay("waffle", puzzle, case, &[], |_| false);
        steps += n;
        assert!(!timing_matches("waffle", puzzle, &state, &case["timing"]));
        let facts = ok("waffle.result", json!({"puzzle": puzzle, "state": state}));
        assert_eq!(
            (&facts["solved"], &facts["used"], &facts["ended_ms"]),
            (&case["solved"], &case["used"], &case["ended_ms"])
        );
        assert_eq!(state["letters"], case["letters"]);
        assert_eq!(
            ok("waffle.reveal", json!({"puzzle": puzzle, "state": state})),
            case["reveal"]
        );
        let found = ok("waffle.solve", json!({"puzzle": puzzle}));
        assert_eq!(
            found["plan"], puzzle["plan"],
            "the solver finds Python's plan"
        );
    }
    println!("waffle: {steps} steps agree with Python");
}

/// Made-up words over five letters (La Promo's lists stay in La Promo): enough of them for crossing grids.
fn words(len: usize, count: usize) -> Value {
    let mut x: u64 = 99 + len as u64;
    let mut out: Vec<String> = vec![];
    while out.len() < count {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut y = x >> 20;
        let word: String = (0..len)
            .map(|_| {
                let c = (b'a' + (y % 5) as u8) as char;
                y /= 5;
                c
            })
            .collect();
        if !out.contains(&word) {
            out.push(word);
        }
    }
    json!({"words": out})
}

fn made(seed: u64, settings: Value, content: &Value) -> Value {
    ok(
        "waffle.make",
        json!({"seed": seed, "settings": settings, "content": content}),
    )
}

/// What a waffle promises: crossing words of the list, a scramble that is the fewest swaps it says,
/// no word already right in it, and a plan that solves it.
fn assert_sound(p: &Value, list: &[String], fewest: usize) {
    let n = p["n"].as_u64().unwrap() as usize;
    let (rows, cols) = (super::strings(&p["rows"]), super::strings(&p["cols"]));
    for w in rows.iter().chain(&cols) {
        assert!(list.contains(w), "{w} is a word of the list");
    }
    let mut seen = rows.clone();
    seen.extend(cols.clone());
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), rows.len() + cols.len(), "no word twice");
    let (solution, start) = (chars(&p["solution"]), chars(&p["start"]));
    for (k, &(r, c)) in cells_of(n).iter().enumerate() {
        let want = if r % 2 == 0 {
            rows[r / 2].as_bytes()[c]
        } else {
            cols[c / 2].as_bytes()[r]
        } as char;
        assert_eq!(solution[k], want, "tile {k}");
    }
    let (mut a, mut b) = (start.clone(), solution.clone());
    a.sort();
    b.sort();
    assert_eq!(a, b, "the scramble holds the same letters");
    assert!(
        lines_of(n)
            .iter()
            .all(|line| !line.iter().all(|&i| start[i] == solution[i])),
        "no word already right"
    );
    let optimal = p["optimal"].as_u64().unwrap() as usize;
    assert_eq!(min_swaps(&start, &solution), optimal);
    assert!(
        optimal <= fewest && optimal + 3 >= fewest,
        "{optimal} swaps for {fewest}"
    );
    let mut cur = start;
    for pair in p["plan"].as_array().unwrap() {
        cur.swap(
            pair[0].as_u64().unwrap() as usize,
            pair[1].as_u64().unwrap() as usize,
        );
    }
    assert_eq!(cur, solution);
    assert_eq!(p["plan"].as_array().unwrap().len(), optimal);
}

#[test]
fn a_seed_makes_the_same_waffle_from_the_words() {
    let five = words(5, 2600);
    let list: Vec<String> = super::strings(&five["words"]);
    for (seed, strength, fewest) in [
        (1, "light", 6),
        (2, "medium", 8),
        (3, "full", 10),
        (4, "full", 10),
    ] {
        let settings = json!({"size": 5, "strength": strength});
        let puzzle = made(seed, settings.clone(), &five);
        assert_eq!(puzzle, made(seed, settings, &five));
        assert_sound(&puzzle, &list, fewest);
    }
    assert_ne!(made(1, json!({}), &five), made(2, json!({}), &five));
    let seven = words(7, 9000);
    let puzzle = made(5, json!({"size": 7, "strength": "light"}), &seven);
    assert_sound(&puzzle, &super::strings(&seven["words"]), 12);
    // the settings' flags travel with the puzzle
    let flags = made(
        1,
        json!({"extra_swaps": 3, "show_yellow": false, "lock_greens": false}),
        &five,
    );
    assert_eq!(
        (
            &flags["extra_swaps"],
            &flags["show_yellow"],
            &flags["lock_greens"]
        ),
        (&json!(3), &json!(false), &json!(false))
    );
    assert!(fails(
        "waffle.make",
        json!({"seed": 1, "settings": {"size": 6}, "content": five})
    ));
    assert!(fails(
        "waffle.make",
        json!({"seed": 1, "settings": {"strength": "mild"}, "content": five})
    ));
    assert!(fails(
        "waffle.make",
        json!({"seed": 1, "settings": {"extra_swaps": 16}, "content": five})
    ));
    assert!(fails(
        "waffle.make",
        json!({"seed": 1, "content": {"words": ["abcde"]}})
    ));
    assert!(fails(
        "waffle.make",
        json!({"seed": 1, "content": {"words": ["abc"]}})
    ));
}

#[test]
fn waffle_is_swapped_back_within_the_budget() {
    let five = words(5, 2600);
    let puzzle = made(8, json!({"extra_swaps": 2}), &five);
    let swap = |state: &Value, a: u64, b: u64, ms: i64| {
        moved(
            "waffle.move",
            json!({"puzzle": puzzle, "state": state, "move": {"swap": [a, b]}, "elapsed_ms": ms}),
        )
    };
    let mut state = ok("waffle.start", json!({"puzzle": puzzle}));
    let view = ok("waffle.view", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        (&view["budget"], &view["used"]),
        (&json!(puzzle["optimal"].as_u64().unwrap() + 2), &json!(0))
    );
    assert!(view.get("solution").is_none());
    for (mv, code) in [
        (json!({"swap": [0]}), "invalid_move"),
        (json!({"swap": [0, 0]}), "invalid_move"),
        (json!({"swap": [0, 99]}), "invalid_move"),
        (json!({"swap": "ab"}), "invalid_move"),
        (json!({"swap": [true, 1]}), "invalid_move"),
        (json!({}), "invalid_move"),
        (json!(null), "invalid_move"),
    ] {
        let got = moved(
            "waffle.move",
            json!({"puzzle": puzzle, "state": state, "move": mv}),
        );
        assert_eq!(got.unwrap_err(), code, "{mv}");
    }
    // the plan's swaps solve it, and the last one ends the game
    let plan: Vec<(u64, u64)> = puzzle["plan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_u64().unwrap(), p[1].as_u64().unwrap()))
        .collect();
    for (k, &(a, b)) in plan.iter().enumerate() {
        let (next, answer, finished, _) = swap(&state, a, b, 1_000 * (k as i64 + 1)).unwrap();
        assert_eq!(finished, k + 1 == plan.len());
        assert_eq!(
            answer["result"],
            if finished { "solved" } else { "swapped" }
        );
        state = next;
    }
    let facts = ok("waffle.result", json!({"puzzle": puzzle, "state": state}));
    assert_eq!(
        (&facts["solved"], &facts["used"], &facts["wrong_now"]),
        (&json!(true), &json!(plan.len()), &json!(0))
    );
    assert_eq!(facts["ended_ms"], 1_000 * plan.len() as i64);
    assert_eq!(swap(&state, 0, 1, 99_000).unwrap_err(), "game_finished");
    // a swap of two tiles that hold the same letter, or of a tile that is right, costs nothing
    let fresh = ok("waffle.start", json!({"puzzle": puzzle}));
    let letters = chars(&fresh["letters"]);
    let solution = chars(&puzzle["solution"]);
    let same = (0..letters.len())
        .flat_map(|i| (i + 1..letters.len()).map(move |j| (i, j)))
        .find(|&(i, j)| letters[i] == letters[j]);
    if let Some((i, j)) = same {
        assert_eq!(
            swap(&fresh, i as u64, j as u64, 0).unwrap_err(),
            "same_letter"
        );
    }
    let green = (0..letters.len())
        .find(|&i| letters[i] == solution[i])
        .unwrap();
    let other = (0..letters.len())
        .find(|&j| letters[j] != letters[green])
        .unwrap();
    assert_eq!(
        swap(&fresh, green as u64, other as u64, 0).unwrap_err(),
        "locked"
    );
    // the last swap of the budget ends it, solved or not
    let budget = view["budget"].as_u64().unwrap();
    let mut near = fresh.clone();
    near["used"] = json!(budget - 1);
    let (i, j) = (0..letters.len())
        .flat_map(|i| (0..letters.len()).map(move |j| (i, j)))
        .find(|&(i, j)| {
            i < j
                && letters[i] != letters[j]
                && letters[i] != solution[i]
                && letters[j] != solution[j]
                && letters[i] != solution[j]
                && letters[j] != solution[i]
        })
        .expect("two wrong tiles that don't put each other right");
    let (spent, answer, finished, _) = swap(&near, i as u64, j as u64, 5_000).unwrap();
    assert!(
        finished
            && answer["result"] == "out_of_swaps"
            && spent["solved"] == false
            && spent["used"] == budget
    );
    assert_eq!(answer["budget"], budget);
    let (gave, answer, finished, _) = moved(
        "waffle.move",
        json!({"puzzle": puzzle, "state": fresh, "move": {"type": "give_up"}, "elapsed_ms": 7_000}),
    )
    .unwrap();
    assert!(
        finished
            && answer["result"] == "gave_up"
            && gave["ended_ms"] == 7_000
            && gave["solved"] == false
    );
}
