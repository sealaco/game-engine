//! Bubble Shooter's 50 levels (src/bubbles.rs, src/bubbles/levels.rs): the pictures are well drawn, the computer clears each
//! one in the shots given (and its log replays to the same end), every new kind of bubble does what it says, and a level is
//! the same everywhere. `the_numbers` (ignored) is the longer search that found each level's fewest shots.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, Run, TICK_MS, input_at, run_to};
use game_engine::bubbles::levels::LEVELS;
use game_engine::bubbles::{BOMB, Bubbles, CHICK, FROZEN, RAINBOW, STONE, Settings, State, plan};
use game_engine::call;
use serde_json::{Value, json};
use std::collections::HashSet;

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("bubbles.make", json!({"seed": seed, "settings": settings}))
}

fn level(n: usize) -> Value {
    make(1, json!({"level": n}))
}

fn on(puzzle: &Value, state: &Value, mv: Value, ms: i64) -> Value {
    ok("bubbles.move", json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": ms}))["state"].clone()
}

/// A shot straight up from the shooter, and a swap of its two bubbles.
const UP: i64 = 500 + 700 * 10_000;
const SWAP: i64 = 500 + 1_300 * 10_000;

/// The places' kinds as the letters of the levels' pictures say (see `levels.rs`): `.`, colour letters and so on.
fn picture(rows: &[&str]) -> Vec<Vec<Option<usize>>> {
    let kind = |c: char| match c {
        '#' => Some(STONE),
        '*' => Some(BOMB),
        '@' => Some(RAINBOW),
        'c' => Some(CHICK),
        c => "rygbvk".find(c).or_else(|| "RYGBVK".find(c).map(|k| FROZEN + k)),
    };
    rows.iter().map(|r| r.chars().filter(|&c| c != ' ').map(kind).collect()).collect()
}

/// What the picture of `rows` holds, as letters again (the rows that are left, empty ones at the end dropped).
fn letters(rows: &Value) -> Vec<String> {
    let mut list: Vec<String> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|k| match k.as_u64() {
                    None => '.',
                    Some(k) if k < 6 => "rygbvk".chars().nth(k as usize).unwrap(),
                    Some(k) if k as usize >= FROZEN => "RYGBVK".chars().nth(k as usize - FROZEN).unwrap(),
                    Some(k) if k as usize == STONE => '#',
                    Some(k) if k as usize == BOMB => '*',
                    Some(k) if k as usize == RAINBOW => '@',
                    Some(_) => 'c',
                })
                .collect()
        })
        .collect();
    while list.last().is_some_and(|r| r.chars().all(|c| c == '.')) {
        list.pop();
    }
    list
}

/// A level's play with `rows` as its picture and `now` in the shooter, `still` of its chicks yet to free (when it has chicks), a
/// shot straight up from it played to its end.
fn shot_into(n: usize, rows: &[&str], now: usize, still: i64) -> Value {
    let puzzle = level(n);
    let mut state = ok("bubbles.start", json!({"puzzle": puzzle}));
    state["game"]["rows"] = json!(picture(rows));
    state["game"]["now"] = json!(now);
    state["game"]["freed"] = json!(puzzle["chicks"].as_i64().unwrap_or(0) - still);
    let state = on(&puzzle, &state, json!(UP), 1_010);
    assert_eq!(state["game"]["used"], 1);
    on(&puzzle, &state, json!(null), 4_000)
}

/// The special kinds a picture holds, for the table.
fn kinds(rows: &Value) -> String {
    let all: Vec<u64> = rows.as_array().unwrap().iter().flat_map(|r| r.as_array().unwrap()).filter_map(Value::as_u64).collect();
    let has = |f: &dyn Fn(u64) -> bool| all.iter().any(|&k| f(k));
    let colours: HashSet<u64> = all.iter().filter(|&&k| k < 6 || k as usize >= FROZEN).map(|&k| k % FROZEN as u64).collect();
    let mut names = vec![format!("{}c", colours.len())];
    for (name, there) in [
        ("stone", has(&|k| k as usize == STONE)),
        ("frozen", has(&|k| k as usize >= FROZEN)),
        ("bomb", has(&|k| k as usize == BOMB)),
        ("rainbow", has(&|k| k as usize == RAINBOW)),
        ("chick", has(&|k| k as usize == CHICK)),
    ] {
        if there {
            names.push(name.into());
        }
    }
    names.join(" ")
}

#[test]
fn the_pictures_are_well_drawn() {
    assert_eq!(LEVELS.len(), 50);
    for n in 1..=LEVELS.len() {
        let puzzle = level(n);
        // `view` refuses a state that does not fit the puzzle: every row has its places
        let state = ok("bubbles.start", json!({"puzzle": puzzle}));
        ok("bubbles.view", json!({"puzzle": puzzle, "state": state}));
        let rows = state["game"]["rows"].as_array().unwrap();
        assert!(rows.len() <= 10, "level {n}: it must leave room under it");
        let at = |r: i64, c: i64| r >= 0 && c >= 0 && rows.get(r as usize).and_then(|v| v.get(c as usize)).is_some_and(|v| !v.is_null());
        let beside = |r: i64, c: i64| {
            let lean = if r % 2 == 1 { 0 } else { -1 };
            [(r, c - 1), (r, c + 1), (r - 1, c + lean), (r - 1, c + lean + 1), (r + 1, c + lean), (r + 1, c + lean + 1)].into_iter().filter(|&(a, b)| at(a, b)).collect::<Vec<_>>()
        };
        // all hang from the first row, and no stone is in it (a stone always hangs from bubbles)
        let mut seen: Vec<(i64, i64)> = (0..10).filter(|&c| at(0, c)).map(|c| (0, c)).collect();
        let mut stack = seen.clone();
        while let Some((r, c)) = stack.pop() {
            for q in beside(r, c) {
                if !seen.contains(&q) {
                    seen.push(q);
                    stack.push(q);
                }
            }
        }
        let count = rows.iter().flat_map(|r| r.as_array().unwrap()).filter(|k| !k.is_null()).count();
        assert_eq!(seen.len(), count, "level {n}: something hangs from nothing");
        assert!(rows[0].as_array().unwrap().iter().all(|k| k.as_u64() != Some(STONE as u64)), "level {n}: a stone in the first row");
        // the puzzle says what the level asks, and the endless game's puzzle says nothing of levels
        assert_eq!((puzzle["level"].as_u64(), puzzle["shots"].as_i64().unwrap() > 0, puzzle["stars"].as_array().unwrap().len()), (Some(n as u64), true, 2));
        assert_eq!(puzzle["chicks"].as_i64().unwrap_or(0) as usize, rows.iter().flat_map(|r| r.as_array().unwrap()).filter(|k| k.as_u64() == Some(CHICK as u64)).count());
        let [three, two] = [puzzle["stars"][0].as_i64().unwrap(), puzzle["stars"][1].as_i64().unwrap()];
        assert!(three < two && two < puzzle["shots"].as_i64().unwrap(), "level {n}: the stars and the shots must be in order");
    }
    let endless = make(7, json!({}));
    assert!(["level", "shots", "stars", "chicks"].iter().all(|k| endless.get(k).is_none()));
    // a level is the same everywhere: the seed is not read
    assert_eq!(make(1, json!({"level": 12})), make(99, json!({"level": 12})));
    assert_eq!(ok("bubbles.start", json!({"puzzle": make(1, json!({"level": 12}))})), ok("bubbles.start", json!({"puzzle": make(99, json!({"level": 12}))})));
    // a level that is not there is the last one, and an endless game may last many days
    assert_eq!(make(1, json!({"level": 51}))["level"], 50);
    assert_eq!(make(1, json!({"play_s": 90_000}))["play_s"], 90_000);
    assert_eq!(make(1, json!({"play_s": 900_000}))["play_s"], 100_000);
}

/// The computer clears every level in the shots given, and the log it makes replays to the same end.
#[test]
fn the_computer_clears_every_level() {
    println!("level  bot  three  two  allowed  kinds");
    let mut failed = vec![];
    for n in 1..=LEVELS.len() {
        let puzzle = level(n);
        let start = ok("bubbles.start", json!({"puzzle": puzzle}));
        let solved = ok("bubbles.solve", json!({"puzzle": puzzle}));
        let (used, allowed) = (solved["result"]["used"].as_i64().unwrap(), puzzle["shots"].as_i64().unwrap());
        println!("{n:5} {used:4} {:6} {:4} {allowed:8}  {}", puzzle["stars"][0], puzzle["stars"][1], kinds(&start["game"]["rows"]));
        if solved["result"]["ended"] != "clear" || used > allowed {
            failed.push(format!("level {n}: {} after {used} of {allowed} shots", solved["result"]["ended"]));
        }
        let checked = ok("bubbles.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
        assert_eq!(checked["result"], solved["result"], "level {n}");
        assert_eq!(checked["bad_log"], Value::Null, "level {n}");
        if puzzle["chicks"].as_i64().unwrap_or(0) != 0 && solved["result"]["ended"] == "clear" {
            assert_eq!(checked["state"]["game"]["freed"], puzzle["chicks"], "level {n}");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A shot that touches a bomb blows up itself, the bomb and all around it; a bomb in the blast goes off too, and a stone is
/// no shelter. The shot goes straight up the middle (where a short row's fourth place is), so each scene leaves that way free.
#[test]
fn a_bomb_blows_up_all_around_it() {
    let after = shot_into(1, &["...g*yg...", "...b.b..."], 0, 0);
    assert_eq!(letters(&after["game"]["rows"]), ["......g...", ".....b..."]);
    let gone = after["game"]["gone"].as_array().unwrap();
    assert_eq!((gone.len(), gone.iter().filter(|b| b["blast"] == true).count()), (5, 5));
    assert!(gone.iter().all(|b| b["fell"] == false));
    let after = shot_into(1, &["...yyyy...", "...b.*b..", "......*...", "......#.."], 0, 0);
    assert_eq!(letters(&after["game"]["rows"]), ["...yy.....", "...b....."]);
    assert_eq!(after["game"]["gone"].as_array().unwrap().len(), 7);
    // a bomb that is not touched stays, and the shot only sticks
    let after = shot_into(1, &["...gyyg...", "..*......"], 0, 0);
    assert_eq!(letters(&after["game"]["rows"]), ["...gyyg...", "..*.r...."]);
}

/// A burst thaws the ice beside it, frees a chick beside it (it counts, and the last one clears the level), and what hangs from
/// nothing falls, a stone too. A rainbow bubble is any colour; ice takes no part in a burst.
#[test]
fn ice_thaws_chicks_are_freed_and_stones_fall() {
    let rows = ["...Grrc...", ".....#k.."];
    let chicks = level(20)["chicks"].as_i64().unwrap();
    assert!(chicks > 1);
    let after = shot_into(20, &rows, 0, chicks);
    assert_eq!(letters(&after["game"]["rows"]), ["...g......"]);
    assert_eq!(after["game"]["freed"], 1);
    assert_eq!(after["game"]["thawed"].as_array().unwrap().len(), 1);
    assert_eq!(after["game"]["thawed"][0][2], 2, "it thaws into its own colour");
    let gone: Vec<(u64, bool)> = after["game"]["gone"].as_array().unwrap().iter().map(|b| (b["c"].as_u64().unwrap(), b["fell"].as_bool().unwrap())).collect();
    assert_eq!(gone.iter().filter(|g| g.1).count(), 2, "the stone and the pink one fall: {gone:?}");
    assert!(gone.contains(&(CHICK as u64, false)));
    assert_eq!(after["ended"], Value::Null, "the others are still in");
    // the last chick clears the level, whatever else stays
    let after = shot_into(20, &rows, 0, 1);
    assert_eq!((after["ended"].clone(), after["game"]["freed"].clone()), (json!("clear"), json!(chicks)));
    // a chick that falls is freed too
    let after = shot_into(20, &["...rrr....", "..y......", "...c......"], 0, 1);
    assert_eq!(after["ended"], "clear");
    assert!(after["game"]["gone"].as_array().unwrap().iter().any(|b| b["c"] == CHICK && b["fell"] == true));
    // a rainbow bubble is any colour; ice does not burst, and nothing thaws when nothing bursts
    let after = shot_into(1, &["...r@y....", ".....b..."], 0, 0);
    assert_eq!(letters(&after["game"]["rows"]), [".....y....", ".....b..."]);
    let after = shot_into(1, &["...GGy...."], 2, 0);
    assert_eq!(letters(&after["game"]["rows"]), ["...GGy....", "....g...."]);
    assert!(after["game"]["thawed"].as_array().unwrap().is_empty());
}

/// A level's picture stays as it is (no rows come), shots are as many as allowed and then none, a swap is free, and the shooter
/// only gets the colours still up there.
#[test]
fn a_level_has_no_new_rows_and_a_number_of_shots() {
    let puzzle = level(1);
    let shots = puzzle["shots"].as_i64().unwrap();
    let mut state = ok("bubbles.start", json!({"puzzle": puzzle}));
    let swapped = on(&puzzle, &state, json!(SWAP), 1_010);
    assert_eq!((swapped["game"]["used"].clone(), swapped["game"]["now"].clone(), swapped["game"]["next"].clone()), (json!(0), state["game"]["next"].clone(), state["game"]["now"].clone()));
    let up: HashSet<u64> = state["game"]["rows"].as_array().unwrap().iter().flat_map(|r| r.as_array().unwrap()).filter_map(Value::as_u64).collect();
    assert!(up.contains(&state["game"]["now"].as_u64().unwrap()) && up.contains(&state["game"]["next"].as_u64().unwrap()));
    let mut ms = 1_010;
    for i in 0..shots + 5 {
        state = on(&puzzle, &state, json!(i * 85 % 1_000 + 700 * 10_000), ms);
        ms += 1_500;
        state = on(&puzzle, &state, json!(null), ms);
        if state["ended"] != Value::Null {
            break;
        }
        assert_eq!((state["game"]["pushed"].clone(), state["game"]["turn"].clone()), (json!(0), json!(0)), "a level's rows never move");
    }
    assert!(state["ended"] != Value::Null, "after {shots} shots it is over");
    assert!(state["game"]["used"].as_i64().unwrap() <= shots, "no shot past the last");
    if state["ended"] == "out" {
        assert_eq!(state["game"]["used"], shots);
    }
}

/// The fewest shots a beam search of that `width` finds to clear `start`, and the computer's own play (`bot`, as `solve` plays),
/// with the shots it used: none when it did not clear it.
fn fewest(p: &game_engine::bubbles::Puzzle, start: State, width: usize) -> (Option<usize>, Option<i64>) {
    let mut run = Run { tick: 0, ended: None, game: start.clone() };
    while run.ended.is_none() && run.tick < 200_000 {
        if run.ms() > 0 {
            if let Some(value) = Bubbles::bot(p, &run.game, run.ms()) {
                let at = run.tick * TICK_MS;
                input_at::<Bubbles>(p, &mut run, value, at);
            }
        }
        let next = (run.tick + 1) * TICK_MS;
        run_to::<Bubbles>(p, &mut run, next);
    }
    let bot = (run.ended.as_deref() == Some("clear")).then_some(run.game.used);
    if bot.is_none() {
        println!("  the computer ended {:?} after {} shots", run.ended, run.game.used);
    }
    let (_, grade, shots) = plan(p, &start, 0, 5, width, 45);
    ((grade == 0).then_some(shots), bot)
}

/// The fewest shots the longer search finds for each level, and what the numbers should be:
/// `BEAM=60 LEVEL=7 cargo test --profile fast-test --test bubbles_levels the_numbers -- --ignored --nocapture`.
/// `PICTURES=<file>`: a list of pictures (lists of rows, as in `levels.rs`) to try instead, before they are made levels.
#[test]
#[ignore]
fn the_numbers() {
    let width: usize = std::env::var("BEAM").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let only: Option<usize> = std::env::var("LEVEL").ok().and_then(|v| v.parse().ok());
    let tried: Option<Vec<Vec<String>>> = std::env::var("PICTURES").ok().map(|file| serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap());
    for n in (1..=tried.as_ref().map_or(LEVELS.len(), Vec::len)).filter(|&n| only.is_none_or(|o| o == n)) {
        let mut p = Bubbles::make(0, &Settings { level: if tried.is_some() { 1 } else { n as i64 }, ..Settings::default() });
        p.shots = 99;
        let mut start = Bubbles::start(&p);
        if let Some(pictures) = &tried {
            // a picture to try is played as level 1 is dealt: the colours it has to shoot
            let rows = picture(&pictures[n - 1].iter().map(String::as_str).collect::<Vec<_>>());
            p.chicks = rows.iter().flatten().flatten().filter(|&&k| k == CHICK).count() as i64;
            let colours: Vec<usize> = (0..6).filter(|c| rows.iter().flatten().flatten().any(|&k| k % FROZEN == *c)).collect();
            (start.now, start.next) = (colours[0], colours[colours.len() - 1]);
            start.rows = rows;
        }
        let (best, bot) = fewest(&p, start, width);
        println!("level {n} best {best:?} bot {bot:?}");
    }
}
