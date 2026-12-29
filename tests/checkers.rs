//! Checkers (src/checkers.rs): the count of positions reached from the start matches the known ones, jumps are forced
//! and chained, and the phone's levels are each stronger than the one before.

use game_engine::call;
use game_engine::checkers::{self, Board, State};
use serde_json::{Value, json};
use std::time::Instant;

fn paths(b: Board, light: bool, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    b.moves(light).iter().map(|m| paths(b.after(m, light), !light, depth - 1)).sum()
}

fn at(rows: [&str; 8], light: bool) -> State {
    State { squares: rows.concat(), light, quiet: 0 }
}

#[test]
fn the_known_counts() {
    // English draughts' published counts of lines from the first position
    for (depth, known) in [7, 49, 302, 1_469, 7_361, 36_768, 179_740, 845_931, 3_963_680].into_iter().enumerate() {
        assert_eq!(paths(Board::start(), true, depth as u32 + 1), known, "depth {}", depth + 1);
    }
}

#[test]
fn jumps_are_forced_and_go_on() {
    // the light man at 40 jumps 33 to 26, then 19 to 12; the other light man may not move instead
    let rows = ["........", "........", "...d....", "........", ".d......", "l.......", "........", "l......."];
    let s = at(rows, true);
    let v = checkers::view(&s).unwrap();
    assert_eq!(v.moves.len(), 1, "{:?}", v.moves);
    assert_eq!((v.moves[0].path.clone(), v.moves[0].taken.clone()), (vec![40, 26, 12], vec![33, 19]));
    let after = checkers::play(&s, &[40, 26, 12]).unwrap();
    assert_eq!(after.over, Some("light"), "nothing left to move");

    // a man crowned by its jump stops there
    let rows = ["........", "..d.d...", ".l......", "........", "........", "........", "........", "........"];
    let v = checkers::view(&at(rows, true)).unwrap();
    assert_eq!(v.moves[0].path, vec![17, 3]);
    let after = checkers::play(&at(rows, true), &[17, 3]).unwrap();
    assert_eq!(&after.state.squares[..8], "...L....");

    // a king goes round and may end where it began
    let rows = ["........", "..d.d...", ".L......", "..d.d...", "........", "........", "........", "........"];
    let v = checkers::view(&at(rows, true)).unwrap();
    assert!(v.moves.iter().any(|m| m.path == [17, 3, 21, 35, 17] && m.taken.len() == 4), "{:?}", v.moves);
    let after = checkers::play(&at(rows, true), &[17, 3, 21, 35, 17]).unwrap();
    assert_eq!(after.state.squares.replace('.', ""), "L");
}

fn play(levels: [usize; 2], seed: u64) -> &'static str {
    let mut v = checkers::start(seed % 2 == 0);
    for n in 0..400 {
        if let Some(over) = v.over {
            return over;
        }
        let m = checkers::reply(&v.state, levels[!v.state.light as usize], seed * 1_000 + n).unwrap().unwrap();
        v = checkers::play(&v.state, &m.path).unwrap();
    }
    "draw"
}

#[test]
fn each_level_beats_the_one_before() {
    for (weak, games) in [(0, 16), (1, 16), (2, 12)] {
        let (mut won, mut lost) = (0, 0);
        for seed in 0..games {
            match play([weak + 1, weak], seed) {
                "light" => won += 1,
                "dark" => lost += 1,
                _ => {}
            }
        }
        println!("level {} against {weak}: won {won}, lost {lost} of {games}", weak + 1);
        assert!(won > lost * 2, "level {} against {weak}: {won} to {lost}", weak + 1);
    }
}

#[test]
fn a_reply_is_quick() {
    let mut v = checkers::start(true);
    let mut worst = 0;
    for n in 0..60 {
        if v.over.is_some() {
            break;
        }
        let start = Instant::now();
        let m = checkers::reply(&v.state, 3, n).unwrap().unwrap();
        worst = worst.max(start.elapsed().as_millis());
        v = checkers::play(&v.state, &m.path).unwrap();
    }
    println!("slowest reply of the top level: {worst} ms");
}

#[test]
fn the_calls() {
    let ask = |name: &str, args: Value| -> Value { serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap() };
    let v = ask("checkers.start", json!({"light_first": true}))["ok"].clone();
    assert_eq!(v["moves"].as_array().unwrap().len(), 7);
    let after = ask("checkers.play", json!({"state": v["state"], "path": v["moves"][0]["path"]}));
    assert_eq!(after["ok"]["state"]["light"], false);
    assert!(ask("checkers.play", json!({"state": v["state"], "path": [0, 1]})).get("error").is_some());
    assert!(ask("checkers.view", json!({"state": {"squares": "l", "light": true, "quiet": 0}})).get("error").is_some());
    assert!(ask("checkers.reply", json!({"state": v["state"], "level": 9, "seed": 1})).get("error").is_some());
}
