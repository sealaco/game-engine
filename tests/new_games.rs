//! The games with no Python original: every level made, solvable (one solution where the game
//! says so), its solution passing the check and a broken one failing, and the JSON calls.

use game_engine::{
    LEVELS, arrow_escape, block_fill, brick_jam, call, dominoes, futoshiki, hitori, kakuro,
    light_toggle, mirrors, mosaic, nut_sort, rectangles, shape_fit, skyscrapers, sudoku, tents,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn fails(fn_name: &str, args: Value) -> bool {
    call(&json!({"fn": fn_name, "args": args}).to_string()).contains("\"error\"")
}

/// Every level made, the slowest time printed for a look. Not asserted: wall time depends on the
/// machine's load; the makers' own search budgets keep them fast.
fn timed<T>(game: &str, make: impl Fn(u32) -> T, each: impl Fn(u32, T)) {
    let mut worst = (Duration::ZERO, 0);
    for level in 1..=LEVELS {
        let start = Instant::now();
        let made = make(level);
        worst = worst.max((start.elapsed(), level));
        each(level, made);
    }
    println!("{game}: slowest level {} in {:?}", worst.1, worst.0);
}

#[test]
fn sudoku_levels_have_one_solution() {
    timed("sudoku", sudoku::level, |level, (p, _)| {
        let (n, br, bc) = (p.size, p.box_rows, p.box_cols);
        let (count, first) = sudoku::count_solutions(n, br, bc, &p.givens, 2);
        assert!(
            count == 1 && first == Some(p.solution.clone()),
            "level {level}"
        );
        let given = p.givens.iter().filter(|&&v| v != 0).count();
        assert!(
            if n == 9 {
                (22..=40).contains(&given)
            } else {
                given <= 20
            },
            "level {level}: {given}"
        );
        assert!(sudoku::check(n, br, bc, &p.givens, &p.solution).solved);
        let mut broken = p.solution.clone();
        let k = (0..n * n).find(|&k| p.givens[k] == 0).unwrap();
        let o = (0..n * n)
            .find(|&o| o / n == k / n && p.givens[o] == 0 && o != k)
            .unwrap_or(k + 1);
        broken.swap(k, o);
        let c = sudoku::check(n, br, bc, &p.givens, &broken);
        assert!(!c.solved && !c.conflicts.is_empty(), "level {level} broken");
    });
    assert_eq!(sudoku::level(7).0.givens, sudoku::level(7).0.givens);
    assert_eq!(sudoku::level(1).0.size, 6);
    assert_eq!(sudoku::level(50).0.size, 9);
}

#[test]
fn sudoku_json() {
    let p = ok("sudoku.level", json!({"level": 12}));
    assert_eq!(p["size"], 9);
    let check = ok(
        "sudoku.check",
        json!({"size": 4, "box_rows": 2, "box_cols": 2, "givens": vec![0; 16],
               "grid": [1,1,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0]}),
    );
    assert_eq!(check, json!({"conflicts": [0, 1], "solved": false}));
    assert!(fails(
        "sudoku.check",
        json!({"size": 9, "box_rows": 2, "box_cols": 3, "givens": [], "grid": []})
    ));
    assert!(fails(
        "sudoku.check",
        json!({"size": 4, "box_rows": 2, "box_cols": 2, "givens": vec![0; 16], "grid": vec![5; 16]})
    ));
    assert!(fails("sudoku.daily", json!({"day": 20000, "like": 0})));
    assert_eq!(
        ok("sudoku.daily", json!({"day": 20000, "like": 30})),
        ok("sudoku.daily", json!({"day": 20000, "like": 30}))
    );
}

#[test]
fn nut_sort_levels_can_be_won() {
    timed("nut_sort", nut_sort::level, |level, (bolts, cap, par)| {
        let solution = nut_sort::solve(&bolts, cap, 1_000_000).expect("a way out");
        assert!(
            !nut_sort::is_sorted(&bolts, cap) && par > 0,
            "level {level}"
        );
        let end = solution
            .iter()
            .try_fold(bolts.clone(), |b, &[x, y]| {
                nut_sort::move_nuts(&b, cap, x, y)
            })
            .unwrap();
        assert!(nut_sort::is_sorted(&end, cap), "level {level}");
        let colors = bolts.iter().flatten().max().unwrap() + 1;
        assert_eq!(
            bolts.len(),
            colors as usize + 2,
            "level {level}: two empty bolts"
        );
    });
    assert_eq!(nut_sort::level(7), nut_sort::level(7));
    assert_eq!(nut_sort::level(50).1, 5);
}

#[test]
fn nut_sort_json() {
    let moved = ok(
        "nut_sort.move",
        json!({"bolts": [[0, 1, 1], [1], []], "capacity": 5, "from": 0, "to": 1}),
    );
    assert_eq!(moved, json!([[0], [1, 1, 1], []]));
    assert_eq!(
        ok(
            "nut_sort.move",
            json!({"bolts": [[0], [1]], "capacity": 5, "from": 0, "to": 1})
        ),
        Value::Null
    );
    assert_eq!(
        ok(
            "nut_sort.is_sorted",
            json!({"bolts": [vec![0; 5], []], "capacity": 5})
        ),
        json!(true)
    );
    assert_eq!(
        ok(
            "nut_sort.is_sorted",
            json!({"bolts": [vec![0; 4], []], "capacity": 5})
        ),
        json!(false)
    );
    assert!(fails(
        "nut_sort.move",
        json!({"bolts": [vec![0; 6], []], "capacity": 5, "from": 0, "to": 1})
    ));
    assert_eq!(
        ok("nut_sort.stars", json!({"par": 10, "moves": 10})),
        json!(3)
    );
}

#[test]
fn arrow_escape_levels_clear() {
    timed("arrow_escape", arrow_escape::level, |level, (b, _)| {
        let order = arrow_escape::clear_order(b.rows, b.cols, &b.arrows).expect("clearable");
        let mut left = b.arrows.clone();
        for cell in order {
            let tap = arrow_escape::tap(b.rows, b.cols, &left, cell).unwrap();
            assert!(tap.escaped, "level {level}");
            left = tap.arrows;
        }
        assert!(left.is_empty());
        assert!(
            b.arrows.len() * 2 >= b.rows * b.cols,
            "level {level} is half full at least"
        );
        // Not every arrow is free at the start: some wait for others.
        let blocked = b
            .arrows
            .iter()
            .filter(|a| {
                !arrow_escape::tap(b.rows, b.cols, &b.arrows, a.cell)
                    .unwrap()
                    .escaped
            })
            .count();
        assert!(blocked > 0, "level {level}");
    });
    assert_eq!(arrow_escape::level(7), arrow_escape::level(7));
    assert_eq!(arrow_escape::level(1).0.rows, 5);
    assert_eq!(arrow_escape::level(50).0.rows, 10);
}

#[test]
fn arrow_escape_json() {
    let arrows = json!([{"cell": 0, "dir": "right"}, {"cell": 1, "dir": "left"}, {"cell": 3, "dir": "down"}]);
    let blocked = ok(
        "arrow_escape.tap",
        json!({"rows": 2, "cols": 2, "arrows": arrows, "cell": 0}),
    );
    assert_eq!(blocked["escaped"], false);
    assert_eq!(blocked["arrows"], arrows);
    let out = ok(
        "arrow_escape.tap",
        json!({"rows": 2, "cols": 2, "arrows": arrows, "cell": 3}),
    );
    assert_eq!(
        out,
        json!({"arrows": [{"cell": 0, "dir": "right"}, {"cell": 1, "dir": "left"}], "escaped": true})
    );
    assert!(fails(
        "arrow_escape.tap",
        json!({"rows": 2, "cols": 2, "arrows": arrows, "cell": 2})
    ));
    assert!(fails(
        "arrow_escape.tap",
        json!({"rows": 2, "cols": 2, "arrows": [{"cell": 9, "dir": "up"}], "cell": 9})
    ));
    assert!(fails(
        "arrow_escape.tap",
        json!({"rows": 2, "cols": 2, "arrows": [{"cell": 0, "dir": "sideways"}], "cell": 0})
    ));
}

#[test]
fn block_fill_levels_can_be_won() {
    timed("block_fill", block_fill::level, |level, (seed, target)| {
        assert!(
            block_fill::bot_reaches(seed, target),
            "level {level}: target {target}"
        );
    });
    assert_eq!(block_fill::level(7), block_fill::level(7));
    assert_ne!(block_fill::level(7).0, block_fill::level(8).0);
}

#[test]
fn block_fill_rules() {
    let mut state = block_fill::new_game(5);
    assert_eq!(state, block_fill::new_game(5));
    assert_eq!((state.hand.len(), state.next_index, state.score), (3, 3, 0));
    // A full row but one square clears with a monomino: 1 square + 10 for the line.
    state.board = vec![0; 64];
    (0..7).for_each(|c| state.board[c] = 1);
    state.hand = vec![Some(0), Some(0), None];
    let after = block_fill::place(&state, 0, 7).unwrap();
    assert_eq!(after.board, vec![0; 64]);
    assert_eq!(after.score, 11);
    assert_eq!(after.hand, vec![None, Some(0), None]);
    let refilled = block_fill::place(&after, 1, 0).unwrap();
    assert_eq!(
        (refilled.next_index, refilled.hand.iter().flatten().count()),
        (6, 3)
    );
    assert!(block_fill::place(&after, 0, 0).is_err(), "an empty slot");
    let mut full = state.clone();
    full.board = vec![1; 64];
    full.board[0] = 0;
    full.hand = vec![Some(1), Some(9), None];
    assert!(block_fill::game_over(&full));
    assert!(block_fill::place(&full, 0, 0).is_err(), "no room");
    full.hand[2] = Some(0);
    assert!(!block_fill::game_over(&full));
}

#[test]
fn block_fill_json() {
    let pieces = ok("block_fill.pieces", json!({}));
    assert_eq!(pieces[0], json!([[0, 0]]));
    let state = ok("block_fill.new_game", json!({"seed": 42}));
    assert_eq!(state["seed"], 42);
    let placed = ok(
        "block_fill.place",
        json!({"state": state.clone(), "hand_index": 0, "cell": 0}),
    );
    assert!(placed["score"].as_u64().unwrap() > 0);
    assert_eq!(
        ok("block_fill.game_over", json!({"state": state.clone()})),
        json!(false)
    );
    let mut bad = state.clone();
    bad["board"] = json!(vec![0; 10]);
    assert!(fails(
        "block_fill.place",
        json!({"state": bad, "hand_index": 0, "cell": 0})
    ));
    assert!(fails(
        "block_fill.place",
        json!({"state": state, "hand_index": 0, "cell": 64})
    ));
    let level = ok("block_fill.level", json!({"level": 3}));
    assert_eq!(level["target"], block_fill::target(3));
    assert!(fails("block_fill.level", json!({"level": 51})));
}

fn black(cells: &[kakuro::Cell]) -> Vec<bool> {
    cells.iter().map(|c| c.black).collect()
}

#[test]
fn kakuro_levels_have_one_solution() {
    timed("kakuro", kakuro::level, |level, (p, _)| {
        let b = black(&p.cells);
        let sum = |run: &kakuro::Run| {
            let c = &p.cells[run.clue];
            (if run.across { c.across } else { c.down }).unwrap() as usize
        };
        let (found, done) = kakuro::solve(p.rows, p.cols, &b, &sum, &p.givens, 2, 10_000_000);
        assert!(done && found == vec![p.solution.clone()], "level {level}");
        let runs = kakuro::runs(p.rows, p.cols, &b);
        assert!(
            runs.iter().all(|r| (2..=9).contains(&r.cells.len())),
            "level {level} runs"
        );
        assert!(kakuro::check(p.rows, p.cols, &p.cells, &p.givens, &p.solution).solved);
        let mut broken = p.solution.clone();
        let k = (0..broken.len())
            .find(|&k| !b[k] && p.givens[k] == 0)
            .unwrap();
        broken[k] = broken[k] % 9 + 1;
        let c = kakuro::check(p.rows, p.cols, &p.cells, &p.givens, &broken);
        assert!(
            !c.solved && !c.wrong_runs.is_empty(),
            "level {level} broken"
        );
    });
    let given: usize = (1..=LEVELS)
        .map(|l| {
            kakuro::level(l)
                .0
                .givens
                .iter()
                .filter(|&&v| v != 0)
                .count()
        })
        .sum();
    println!("kakuro: {given} cells given over all levels");
    assert_eq!(kakuro::level(7).0.solution, kakuro::level(7).0.solution);
}

#[test]
fn kakuro_json() {
    let p = ok("kakuro.level", json!({"level": 1}));
    assert_eq!(p["rows"], 6);
    assert_eq!(p["cells"][0], json!({"black": true}));
    // A 3 × 3: clues 3 across and 4 down... on two white cells per run.
    let cells = json!([
        {"black": true}, {"black": true, "down": 4}, {"black": true, "down": 6},
        {"black": true, "across": 3}, {"black": false}, {"black": false},
        {"black": true, "across": 7}, {"black": false}, {"black": false},
    ]);
    let good = ok(
        "kakuro.check",
        json!({"rows": 3, "cols": 3, "cells": cells, "givens": vec![0; 9], "grid": [0,0,0, 0,1,2, 0,3,4]}),
    );
    assert_eq!(
        good,
        json!({"wrong_runs": [], "repeats": [], "solved": true})
    );
    let bad = ok(
        "kakuro.check",
        json!({"rows": 3, "cols": 3, "cells": cells, "givens": vec![0; 9], "grid": [0,0,0, 0,2,2, 0,3,4]}),
    );
    assert_eq!(bad["repeats"], json!([4, 5]));
    assert!(
        bad["wrong_runs"]
            .as_array()
            .unwrap()
            .contains(&json!({"clue": 3, "across": true}))
    );
    assert!(fails(
        "kakuro.check",
        json!({"rows": 3, "cols": 3, "cells": cells, "givens": vec![0; 9], "grid": vec![0; 8]})
    ));
    assert!(fails(
        "kakuro.check",
        json!({"rows": 3, "cols": 3, "cells": cells, "givens": vec![0; 9], "grid": vec![10; 9]})
    ));
}

#[test]
fn dominoes_levels_have_one_solution() {
    timed("dominoes", dominoes::level, |level, (p, _)| {
        let (found, done) = dominoes::solve(p.rows, p.cols, &p.numbers, p.max_pip, 2, 10_000_000);
        let mut only = found.first().cloned().unwrap_or_default();
        only.sort();
        assert!(
            done && found.len() == 1 && only == p.solution,
            "level {level}"
        );
        let tiles = (p.max_pip as usize + 1) * (p.max_pip as usize + 2) / 2;
        assert_eq!(p.solution.len(), tiles);
        assert!(
            p.solution
                .iter()
                .all(|&d| dominoes::is_domino(p.rows, p.cols, d))
        );
        assert!(dominoes::check(p.rows, p.cols, &p.numbers, p.max_pip, &p.solution).solved);
        let mut broken = p.solution.clone();
        broken.pop();
        assert!(!dominoes::check(p.rows, p.cols, &p.numbers, p.max_pip, &broken).solved);
        broken.push(p.solution[0]);
        let c = dominoes::check(p.rows, p.cols, &p.numbers, p.max_pip, &broken);
        assert!(!c.solved && !c.overlaps.is_empty() && !c.duplicates.is_empty());
    });
    assert_eq!(dominoes::level(7).0.numbers, dominoes::level(7).0.numbers);
    assert_eq!(dominoes::level(50).0.max_pip, 6);
}

#[test]
fn dominoes_json() {
    let p = ok("dominoes.level", json!({"level": 1}));
    assert_eq!(
        (p["rows"].as_u64(), p["max_pip"].as_u64()),
        (Some(5), Some(3))
    );
    // 1 × 4: [0|1] [0|1] uses one pair twice.
    let c = ok(
        "dominoes.check",
        json!({"rows": 1, "cols": 4, "numbers": [0,1,1,0], "max_pip": 1, "placed": [[0,1],[2,3]]}),
    );
    assert_eq!(
        c,
        json!({"duplicates": [0, 1], "overlaps": [], "solved": false})
    );
    assert!(fails(
        "dominoes.check",
        json!({"rows": 1, "cols": 4, "numbers": [0,1,1,0], "max_pip": 1, "placed": [[0,2]]})
    ));
    assert!(fails(
        "dominoes.check",
        json!({"rows": 1, "cols": 4, "numbers": [0,1,1,5], "max_pip": 1, "placed": []})
    ));
    let d = ok("dominoes.daily", json!({"day": 20000, "like": 40}));
    assert_eq!(d["max_pip"], 6);
}

#[test]
fn dailies_are_fixed_per_day() {
    let games = [
        "sudoku",
        "nut_sort",
        "arrow_escape",
        "block_fill",
        "kakuro",
        "dominoes",
        "futoshiki",
        "skyscrapers",
        "hitori",
        "rectangles",
        "tents",
        "mosaic",
        "light_toggle",
        "mirrors",
        "shape_fit",
        "brick_jam",
    ];
    for game in games {
        let day = |d: u32| ok(&format!("{game}.daily"), json!({"day": d, "like": 25}));
        assert_eq!(day(20_000), day(20_000), "{game}");
        assert_ne!(day(20_000), day(20_001), "{game}");
        assert!(fails(
            &format!("{game}.daily"),
            json!({"day": 20_000, "like": 51})
        ));
        assert!(fails(&format!("{game}.level"), json!({"level": 0})));
        assert!(fails(&format!("{game}.level"), json!({})));
    }
}

const BIG: usize = 50_000_000; // solver steps for the tests: enough to finish

/// Some dailies of each size, checked like the levels.
fn dailies<T>(make: impl Fn(u32, u32) -> T, each: impl Fn(u32, T)) {
    for (day, like) in [
        (20_000, 1),
        (20_001, 15),
        (20_002, 30),
        (20_003, 45),
        (20_004, 50),
    ] {
        each(like, make(day, like));
    }
}

fn futoshiki_ok(level: u32, (p, _): (futoshiki::Puzzle, u32)) {
    let n = p.size;
    let (found, done) = futoshiki::solve(n, &p.givens, &p.right, &p.down, 2, BIG);
    assert!(done && found == vec![p.solution.clone()], "level {level}");
    assert!(futoshiki::check(n, &p.givens, &p.right, &p.down, &p.solution).solved);
    let mut broken = p.solution.clone();
    let k = (0..n * n).find(|&k| p.givens[k] == 0).unwrap();
    broken[k] = broken[k] % n as u8 + 1;
    let c = futoshiki::check(n, &p.givens, &p.right, &p.down, &broken);
    assert!(!c.solved && !c.conflicts.is_empty(), "level {level} broken");
}

#[test]
fn futoshiki_levels_have_one_solution() {
    timed("futoshiki", futoshiki::level, futoshiki_ok);
    dailies(futoshiki::daily, futoshiki_ok);
    let signs = |l: u32| {
        let p = futoshiki::level(l).0;
        p.right.iter().chain(&p.down).filter(|&&s| s != 0).count()
    };
    assert!(signs(1) > signs(8), "fewer signs as levels climb");
    assert_eq!(futoshiki::level(7).0.right, futoshiki::level(7).0.right);
    assert_eq!(
        (futoshiki::level(1).0.size, futoshiki::level(50).0.size),
        (4, 7)
    );
}

#[test]
fn futoshiki_json() {
    let p = ok("futoshiki.level", json!({"level": 1}));
    assert_eq!(p["size"], 4);
    // 2 × 2: 1 < 2 across the top, but 2 then 1.
    let c = ok(
        "futoshiki.check",
        json!({"size": 2, "givens": [0,0,0,0], "right": [1,0,0,0], "down": [0,0,0,0], "grid": [2,1,2,0]}),
    );
    assert_eq!(
        c,
        json!({"conflicts": [0, 2], "broken": [0, 1], "solved": false})
    );
    let good = ok(
        "futoshiki.check",
        json!({"size": 2, "givens": [1,0,0,0], "right": [1,0,0,0], "down": [1,0,0,0], "grid": [1,2,2,1]}),
    );
    assert_eq!(good["solved"], true);
    assert!(fails(
        "futoshiki.check",
        json!({"size": 2, "givens": [0,0,0,0], "right": [3,0,0,0], "down": [0,0,0,0], "grid": [0,0,0,0]})
    ));
    assert!(fails(
        "futoshiki.check",
        json!({"size": 2, "givens": [0,0,0], "right": [0,0,0,0], "down": [0,0,0,0], "grid": [0,0,0,0]})
    ));
    assert!(fails(
        "futoshiki.check",
        json!({"size": 2, "givens": [0,0,0,0], "right": [0,0,0,0], "down": [0,0,0,0], "grid": [3,0,0,0]})
    ));
    assert!(fails("futoshiki.check", json!({"size": 0})));
    assert_eq!(
        ok("futoshiki.stars", json!({"par_s": 60, "ms": 60_000})),
        json!(3)
    );
}

fn skyscrapers_ok(level: u32, (p, _): (skyscrapers::Puzzle, u32)) {
    let n = p.size;
    let (found, done) = skyscrapers::solve(&p, 2, BIG);
    assert!(done && found == vec![p.solution.clone()], "level {level}");
    assert!(skyscrapers::check(&p, &p.solution).solved);
    let mut broken = p.solution.clone();
    let k = (0..n * n).find(|&k| p.givens[k] == 0).unwrap();
    broken[k] = broken[k] % n as u8 + 1;
    let c = skyscrapers::check(&p, &broken);
    assert!(!c.solved && !c.conflicts.is_empty(), "level {level} broken");
}

#[test]
fn skyscrapers_levels_have_one_solution() {
    timed("skyscrapers", skyscrapers::level, skyscrapers_ok);
    dailies(skyscrapers::daily, skyscrapers_ok);
    let clues = |l: u32| {
        let p = skyscrapers::level(l).0;
        [&p.top, &p.bottom, &p.left, &p.right]
            .iter()
            .flat_map(|e| e.iter())
            .filter(|&&v| v != 0)
            .count()
    };
    assert!(clues(1) > clues(10), "fewer clues as levels climb");
    assert_eq!(skyscrapers::level(7).0.top, skyscrapers::level(7).0.top);
    assert_eq!(
        (skyscrapers::level(1).0.size, skyscrapers::level(50).0.size),
        (4, 6)
    );
}

#[test]
fn skyscrapers_json() {
    let p = ok("skyscrapers.level", json!({"level": 1}));
    assert_eq!(p["size"], 4);
    // 2 × 2 [[1, 2], [2, 1]]: two seen from the left of the top row, one from the bottom of column 0.
    let board = json!({"size": 2, "top": [0,0], "bottom": [1,0], "left": [2,0], "right": [0,0], "givens": [0,0,0,0]});
    let mut args = board.clone();
    args["grid"] = json!([1, 2, 2, 1]);
    assert_eq!(
        ok("skyscrapers.check", args.clone()),
        json!({"conflicts": [], "wrong_clues": [], "solved": true})
    );
    args["grid"] = json!([2, 1, 1, 2]);
    assert_eq!(
        ok("skyscrapers.check", args.clone())["wrong_clues"],
        json!([{"side": "bottom", "index": 0}, {"side": "left", "index": 0}])
    );
    args["grid"] = json!([1, 1, 0, 0]);
    assert_eq!(
        ok("skyscrapers.check", args.clone())["conflicts"],
        json!([0, 1])
    );
    args["top"] = json!([0]);
    assert!(fails("skyscrapers.check", args));
    assert!(fails("skyscrapers.level", json!({"level": 51})));
}

fn hitori_ok(level: u32, (p, _): (hitori::Puzzle, u32)) {
    let n = p.size;
    let (found, done) = hitori::solve(n, &p.numbers, 2, BIG);
    let shaded: Vec<Vec<usize>> = found
        .iter()
        .map(|s| (0..n * n).filter(|&k| s[k] == 2).collect())
        .collect();
    assert!(done && shaded == vec![p.solution.clone()], "level {level}");
    assert!(p.numbers.iter().all(|&v| (1..=n as u8).contains(&v)));
    assert!(hitori::check(n, &p.numbers, &p.solution).solved);
    let c = hitori::check(n, &p.numbers, &p.solution[1..]);
    assert!(!c.solved && !c.repeats.is_empty(), "level {level} broken");
}

#[test]
fn hitori_levels_have_one_solution() {
    timed("hitori", hitori::level, hitori_ok);
    dailies(hitori::daily, hitori_ok);
    assert_eq!(hitori::level(7).0.numbers, hitori::level(7).0.numbers);
    assert_eq!((hitori::level(1).0.size, hitori::level(50).0.size), (5, 9));
}

#[test]
fn hitori_json() {
    let p = ok("hitori.level", json!({"level": 1}));
    assert_eq!(p["size"], 5);
    // 3 × 3 with two 1s in the top row and two in the right column.
    let numbers = json!([1, 1, 2, 2, 3, 1, 3, 2, 1]);
    let c = ok(
        "hitori.check",
        json!({"size": 3, "numbers": numbers, "shaded": [0, 1]}),
    );
    assert_eq!(c["touching"], json!([0, 1]));
    let c = ok(
        "hitori.check",
        json!({"size": 3, "numbers": numbers, "shaded": [1, 3]}),
    );
    assert_eq!(c["cut_off"], json!([0]));
    let c = ok(
        "hitori.check",
        json!({"size": 3, "numbers": numbers, "shaded": [0, 8]}),
    );
    assert_eq!(
        c,
        json!({"repeats": [], "touching": [], "cut_off": [], "solved": true})
    );
    let c = ok(
        "hitori.check",
        json!({"size": 3, "numbers": numbers, "shaded": []}),
    );
    assert_eq!(c["repeats"], json!([0, 1, 5, 8]));
    assert!(fails(
        "hitori.check",
        json!({"size": 3, "numbers": numbers, "shaded": [9]})
    ));
    assert!(fails(
        "hitori.check",
        json!({"size": 3, "numbers": [1], "shaded": []})
    ));
}

fn rectangles_ok(level: u32, (p, _): (rectangles::Puzzle, u32)) {
    let n = p.size;
    let (found, done) = rectangles::solve(n, &p.numbers, 2, BIG);
    assert!(done && found == vec![p.solution.clone()], "level {level}");
    assert!(rectangles::check(n, &p.numbers, &p.solution).solved);
    let mut broken = p.solution.clone();
    broken.pop();
    assert!(!rectangles::check(n, &p.numbers, &broken).solved);
    broken.push(p.solution[0]);
    let c = rectangles::check(n, &p.numbers, &broken);
    assert!(!c.solved && !c.overlaps.is_empty(), "level {level} broken");
}

#[test]
fn rectangles_levels_have_one_solution() {
    timed("rectangles", rectangles::level, rectangles_ok);
    dailies(rectangles::daily, rectangles_ok);
    assert_eq!(
        rectangles::level(7).0.numbers,
        rectangles::level(7).0.numbers
    );
    assert_eq!(
        (rectangles::level(1).0.size, rectangles::level(50).0.size),
        (5, 10)
    );
}

#[test]
fn rectangles_json() {
    let p = ok("rectangles.level", json!({"level": 1}));
    assert_eq!(p["size"], 5);
    assert!(p["solution"][0]["height"].is_u64());
    // 2 × 2 holding a 2 in each row.
    let numbers = json!([2, 0, 0, 2]);
    let row = |r: usize| json!({"row": r, "col": 0, "height": 1, "width": 2});
    let c = ok(
        "rectangles.check",
        json!({"size": 2, "numbers": numbers, "rects": [row(0), row(1)]}),
    );
    assert_eq!(c, json!({"wrong": [], "overlaps": [], "solved": true}));
    let all = json!({"row": 0, "col": 0, "height": 2, "width": 2});
    let c = ok(
        "rectangles.check",
        json!({"size": 2, "numbers": numbers, "rects": [all, row(1)]}),
    );
    assert_eq!(
        c,
        json!({"wrong": [0], "overlaps": [0, 1], "solved": false})
    );
    let off = json!({"row": 1, "col": 1, "height": 1, "width": 2});
    assert!(fails(
        "rectangles.check",
        json!({"size": 2, "numbers": numbers, "rects": [off]})
    ));
    assert!(fails(
        "rectangles.check",
        json!({"size": 12, "numbers": vec![0; 144], "rects": []})
    ));
}

fn tents_ok(level: u32, (p, _): (tents::Puzzle, u32)) {
    let (found, done) = tents::solve(&p, 2, BIG);
    assert!(done && found == vec![p.solution.clone()], "level {level}");
    assert_eq!(p.trees.len(), p.solution.len());
    assert!(tents::check(&p, &p.solution).solved);
    let c = tents::check(&p, &p.solution[1..]);
    assert!(!c.solved, "level {level} broken");
}

#[test]
fn tents_levels_have_one_solution() {
    timed("tents", tents::level, tents_ok);
    dailies(tents::daily, tents_ok);
    assert_eq!(tents::level(7).0.trees, tents::level(7).0.trees);
    assert_eq!((tents::level(1).0.size, tents::level(50).0.size), (6, 10));
}

#[test]
fn tents_json() {
    let p = ok("tents.level", json!({"level": 1}));
    assert_eq!(p["size"], 6);
    // 3 × 3: trees on 0 and 8.
    let board =
        json!({"size": 3, "trees": [0, 8], "row_counts": [1, 0, 1], "col_counts": [0, 2, 0]});
    let mut args = board.clone();
    args["tents"] = json!([1, 7]);
    assert_eq!(
        ok("tents.check", args.clone()),
        json!({"touching": [], "lonely": [], "rows_over": [], "cols_over": [], "solved": true})
    );
    args["tents"] = json!([1, 5]);
    let c = ok("tents.check", args.clone());
    assert_eq!(
        (c["touching"].clone(), c["solved"].clone()),
        (json!([1, 5]), json!(false))
    );
    args["tents"] = json!([4, 2]);
    let c = ok("tents.check", args.clone());
    assert_eq!(
        (
            c["lonely"].clone(),
            c["rows_over"].clone(),
            c["cols_over"].clone()
        ),
        (json!([2, 4]), json!([1]), json!([2]))
    );
    args["tents"] = json!([9]);
    assert!(fails("tents.check", args));
}

fn mosaic_ok(level: u32, (p, _): (mosaic::Puzzle, u32)) {
    let n = p.size;
    let (found, done) = mosaic::solve(n, &p.clues, 2, BIG);
    let pictures: Vec<Vec<bool>> = found
        .iter()
        .map(|s| s.iter().map(|&v| v == 1).collect())
        .collect();
    assert!(
        done && pictures == vec![p.solution.clone()],
        "level {level}"
    );
    let grid: Vec<u8> = p.solution.iter().map(|&f| if f { 1 } else { 2 }).collect();
    assert!(mosaic::check(n, &p.clues, &grid).solved);
    let only_filled: Vec<u8> = p.solution.iter().map(|&f| f as u8).collect();
    assert!(mosaic::check(n, &p.clues, &only_filled).solved);
    let mut broken = grid.clone();
    let k = (0..n * n).find(|&k| p.clues[k].is_some()).unwrap();
    broken[k] = 3 - broken[k];
    assert!(
        !mosaic::check(n, &p.clues, &broken).solved,
        "level {level} broken"
    );
}

#[test]
fn mosaic_levels_have_one_solution() {
    timed("mosaic", mosaic::level, mosaic_ok);
    dailies(mosaic::daily, mosaic_ok);
    let shown = |l: u32| mosaic::level(l).0.clues.iter().flatten().count();
    assert!(shown(1) > shown(7), "fewer numbers as levels climb");
    assert_eq!(mosaic::level(7).0.clues, mosaic::level(7).0.clues);
    assert_eq!((mosaic::level(1).0.size, mosaic::level(50).0.size), (6, 10));
}

#[test]
fn mosaic_json() {
    let p = ok("mosaic.level", json!({"level": 1}));
    assert_eq!(p["size"], 6);
    assert!(p["clues"].as_array().unwrap().iter().any(|v| v.is_null()));
    // 2 × 2 with a 4 and a 1.
    let clues = json!([4, null, null, 1]);
    let c = ok(
        "mosaic.check",
        json!({"size": 2, "clues": clues, "grid": [1, 1, 1, 1]}),
    );
    assert_eq!(c, json!({"wrong": [3], "solved": false}));
    let c = ok(
        "mosaic.check",
        json!({"size": 2, "clues": clues, "grid": [1, 2, 0, 0]}),
    );
    assert_eq!(c, json!({"wrong": [0], "solved": false}));
    assert!(fails(
        "mosaic.check",
        json!({"size": 2, "clues": [10, null, null, null], "grid": [0, 0, 0, 0]})
    ));
    assert!(fails(
        "mosaic.check",
        json!({"size": 2, "clues": clues, "grid": [3, 0, 0, 0]})
    ));
}

// ---------------------------------------------------------------- Light Toggle

/// The lights after tapping `taps` in turn.
fn toggled(n: usize, lights: &[bool], taps: &[usize]) -> Vec<bool> {
    taps.iter()
        .fold(lights.to_vec(), |l, &k| light_toggle::tap(n, &l, k))
}

/// The fewest taps by trying every set of cells (small boards only).
fn fewest_taps(n: usize, lights: &[bool]) -> usize {
    (0u32..1 << (n * n))
        .filter(|set| {
            let taps: Vec<usize> = (0..n * n).filter(|k| set >> k & 1 == 1).collect();
            light_toggle::is_off(&toggled(n, lights, &taps))
        })
        .map(|set| set.count_ones() as usize)
        .min()
        .unwrap()
}

fn toggle_ok(level: u32, (n, lights, best): (usize, Vec<bool>, Vec<usize>)) {
    assert!(!light_toggle::is_off(&lights), "level {level} starts off");
    assert!(best.len() >= 3, "level {level}: par {}", best.len());
    assert!(
        light_toggle::is_off(&toggled(n, &lights, &best)),
        "level {level}"
    );
    assert_eq!(light_toggle::solve(n, &lights), Some(best), "level {level}");
}

#[test]
fn light_toggle_levels_clear_in_par() {
    timed("light_toggle", light_toggle::level, toggle_ok);
    for day in 20_000..20_200 {
        let like = 1 + day % LEVELS;
        toggle_ok(like, light_toggle::daily(day, like));
    }
    // 4 × 4 boards have other ways out (the null space): the par is still the fewest.
    for level in 1..=10 {
        let (n, lights, best) = light_toggle::level(level);
        assert_eq!(
            (n, fewest_taps(n, &lights)),
            (4, best.len()),
            "level {level}"
        );
    }
    assert_eq!(light_toggle::level(7), light_toggle::level(7));
    assert_ne!(light_toggle::level(7).1, light_toggle::level(8).1);
    let size = |l: u32| light_toggle::level(l).0;
    assert_eq!((size(1), size(11), size(26), size(50)), (4, 5, 6, 7));
}

#[test]
fn light_toggle_solves_every_size() {
    let mut seed = 7u64;
    for n in 1..=light_toggle::MAX_SIZE {
        for _ in 0..30 {
            let taps: Vec<usize> = (0..n * n)
                .filter(|_| {
                    seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                    seed >> 61 == 0
                })
                .collect();
            let lights = toggled(n, &vec![false; n * n], &taps);
            let best = light_toggle::solve(n, &lights).expect("made by taps");
            assert!(
                best.len() <= taps.len(),
                "{n}: {} > {}",
                best.len(),
                taps.len()
            );
            assert!(light_toggle::is_off(&toggled(n, &lights, &best)), "{n}");
        }
    }
    // 2 × 2: one light on is cleared by the three taps that flip it alone.
    assert_eq!(
        light_toggle::solve(2, &[true, false, false, false]),
        Some(vec![0, 1, 2])
    );
    // 4 × 4 has a null space: some boards no taps clear, and the solver says so.
    for k in 0..16 {
        let mut lone = vec![false; 16];
        lone[k] = true;
        let clears = (0u32..1 << 16).any(|set| {
            let taps: Vec<usize> = (0..16).filter(|i| set >> i & 1 == 1).collect();
            light_toggle::is_off(&toggled(4, &lone, &taps))
        });
        assert_eq!(light_toggle::solve(4, &lone).is_some(), clears, "light {k}");
    }
}

#[test]
fn light_toggle_rules() {
    // 3 × 3: the middle flips itself and four, a corner itself and two.
    let off = vec![false; 9];
    let mid = light_toggle::tap(3, &off, 4);
    assert_eq!(
        mid,
        vec![false, true, false, true, true, true, false, true, false]
    );
    let corner = light_toggle::tap(3, &off, 0);
    assert_eq!(
        corner,
        vec![true, true, false, true, false, false, false, false, false]
    );
    assert_eq!(
        light_toggle::tap(3, &corner, 0),
        off,
        "a tap twice undoes itself"
    );
    assert_eq!(light_toggle::stars(5, 5), 3);
    assert_eq!(light_toggle::stars(5, 7), 2);
    assert_eq!(light_toggle::stars(5, 8), 1);
}

#[test]
fn light_toggle_json() {
    let l = ok("light_toggle.level", json!({"level": 1}));
    assert_eq!(l["size"], 4);
    assert_eq!(l["par"], l["solution"].as_array().unwrap().len());
    let t = ok(
        "light_toggle.tap",
        json!({"size": 2, "lights": [true, true, true, false], "cell": 0}),
    );
    assert_eq!(
        t,
        json!({"lights": [false, false, false, false], "solved": true})
    );
    let s = ok(
        "light_toggle.solve",
        json!({"size": 2, "lights": [true, true, true, false]}),
    );
    assert_eq!(s, json!([0]));
    assert!(fails(
        "light_toggle.tap",
        json!({"size": 2, "lights": [true], "cell": 0})
    ));
    assert!(fails(
        "light_toggle.tap",
        json!({"size": 2, "lights": [true, true, true, true], "cell": 4})
    ));
    assert!(fails(
        "light_toggle.solve",
        json!({"size": 12, "lights": vec![false; 144]})
    ));
    assert_eq!(ok("light_toggle.stars", json!({"par": 4, "taps": 4})), 3);
}

// ---------------------------------------------------------------- Mirrors

/// The fewest turns by trying every set of slants (boards of few mirrors only).
fn fewest_turns(b: &mirrors::Board, start: &[u8]) -> usize {
    (0u32..1 << start.len())
        .filter_map(|set| {
            let slants: Vec<u8> = (0..start.len()).map(|i| (set >> i & 1) as u8).collect();
            mirrors::beam(b, &slants)
                .solved
                .then(|| mirrors::turns_between(start, &slants))
        })
        .min()
        .unwrap()
}

fn mirrors_ok(level: u32, l: mirrors::Level) {
    let b = &l.board;
    let n = b.size;
    let par = mirrors::turns_between(&l.start, &l.solution);
    assert!(
        !mirrors::beam(b, &l.start).solved,
        "level {level} starts solved"
    );
    assert!(par >= 2, "level {level}: par {par}");
    let end = mirrors::beam(b, &l.solution);
    assert!(end.solved, "level {level}");
    let met = end.path.iter().filter(|k| b.mirrors.contains(k)).count();
    assert!(met >= 3, "level {level}: the beam meets {met} mirrors");
    assert_eq!(
        mirrors::solve(b, &l.start).map(|s| mirrors::turns_between(&l.start, &s)),
        Some(par),
        "level {level}"
    );
    // The laser sits on an edge cell (not a corner), shooting into the board.
    let (r, c) = (b.laser.cell / n, b.laser.cell % n);
    let edge = [r == 0, r == n - 1, c == 0, c == n - 1];
    assert_eq!(edge.iter().filter(|&&e| e).count(), 1, "level {level}");
    let into = match b.laser.dir {
        arrow_escape::Dir::Down => r == 0,
        arrow_escape::Dir::Up => r == n - 1,
        arrow_escape::Dir::Right => c == 0,
        arrow_escape::Dir::Left => c == n - 1,
    };
    assert!(into, "level {level}");
    // Nothing shares a cell.
    let mut all: Vec<usize> = b
        .targets
        .iter()
        .chain(&b.walls)
        .chain(&b.mirrors)
        .copied()
        .collect();
    all.push(b.laser.cell);
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count, "level {level}");
}

#[test]
fn mirrors_levels_have_a_way() {
    timed("mirrors", mirrors::level, mirrors_ok);
    for day in 20_000..20_200 {
        let like = 1 + day % LEVELS;
        mirrors_ok(like, mirrors::daily(day, like));
    }
    // The search's par is the fewest turns.
    for level in (1..=LEVELS).step_by(4) {
        let l = mirrors::level(level);
        assert_eq!(
            fewest_turns(&l.board, &l.start),
            mirrors::turns_between(&l.start, &l.solution),
            "level {level}"
        );
    }
    assert_eq!(mirrors::level(7), mirrors::level(7));
    let shape = |l: u32| {
        let b = mirrors::level(l).board;
        (b.size, b.targets.len())
    };
    assert_eq!((shape(1), shape(20), shape(50)), ((6, 1), (7, 2), (8, 3)));
}

#[test]
fn mirrors_rules() {
    use arrow_escape::Dir;
    // 3 × 3: the laser left of the middle, a mirror in the middle, a target above it.
    let b = mirrors::Board {
        size: 3,
        laser: mirrors::Laser {
            cell: 3,
            dir: Dir::Right,
        },
        targets: vec![1],
        walls: vec![],
        mirrors: vec![4],
    };
    let up = mirrors::beam(&b, &[0]);
    assert_eq!(
        (up.path.clone(), up.out, up.hit.clone(), up.solved),
        (vec![3, 4, 1], Dir::Up, vec![1], true)
    );
    let down = mirrors::beam(&b, &[1]);
    assert_eq!(
        (down.path, down.out, down.solved),
        (vec![3, 4, 7], Dir::Down, false)
    );
    assert_eq!(mirrors::solve(&b, &[1]), Some(vec![0]));
    // A wall stops the beam before it.
    let walled = mirrors::Board {
        walls: vec![4],
        mirrors: vec![],
        ..b.clone()
    };
    let stop = mirrors::beam(&walled, &[]);
    assert_eq!((stop.path, stop.out), (vec![3], Dir::Right));
    assert_eq!(mirrors::solve(&walled, &[]), None);
    // Each slant turns every way.
    for (dir, slash, back) in [
        (Dir::Right, Dir::Up, Dir::Down),
        (Dir::Left, Dir::Down, Dir::Up),
        (Dir::Up, Dir::Right, Dir::Left),
        (Dir::Down, Dir::Left, Dir::Right),
    ] {
        assert_eq!(
            (mirrors::reflect(dir, 0), mirrors::reflect(dir, 1)),
            (slash, back)
        );
    }
    assert_eq!(mirrors::stars(4, 6), 2);
}

#[test]
fn mirrors_json() {
    let l = ok("mirrors.level", json!({"level": 1}));
    assert_eq!(l["size"], 6);
    assert!(l["laser"]["dir"].is_string());
    let board = json!({"size": 3, "laser": {"cell": 3, "dir": "right"}, "targets": [1], "walls": [], "mirrors": [4]});
    let mut args = board.clone();
    args["slants"] = json!([0]);
    assert_eq!(
        ok("mirrors.beam", args.clone()),
        json!({"path": [3, 4, 1], "out": "up", "hit": [1], "solved": true})
    );
    args["slants"] = json!([1]);
    assert_eq!(ok("mirrors.solve", args.clone()), json!([0]));
    args["slants"] = json!([2]);
    assert!(fails("mirrors.beam", args.clone()));
    args["slants"] = json!([]);
    assert!(fails("mirrors.beam", args.clone()));
    args["slants"] = json!([0]);
    args["laser"]["cell"] = json!(9);
    assert!(fails("mirrors.beam", args));
    assert_eq!(ok("mirrors.stars", json!({"par": 3, "taps": 3})), 3);
}

// ---------------------------------------------------------------- Shape Fit

fn connected(cells: &[usize], cols: usize) -> bool {
    let mut seen = vec![cells[0]];
    let mut todo = vec![cells[0]];
    while let Some(k) = todo.pop() {
        for &o in cells {
            let near = (k / cols).abs_diff(o / cols) + (k % cols).abs_diff(o % cols) == 1;
            if near && !seen.contains(&o) {
                seen.push(o);
                todo.push(o);
            }
        }
    }
    seen.len() == cells.len()
}

fn shape_ok(level: u32, (p, _): (shape_fit::Puzzle, u32)) {
    let squares: usize = p.pieces.iter().map(Vec::len).sum();
    assert_eq!(squares, p.shape.len(), "level {level}");
    assert!((20..=30).contains(&p.shape.len()), "level {level}");
    assert!(
        p.pieces.iter().all(|piece| (3..=5).contains(&piece.len())),
        "level {level}"
    );
    assert!(
        connected(&p.shape, p.cols),
        "level {level}: shape in one piece"
    );
    // Lay the cut back down, piece by piece: it fills the shape exactly.
    let mut placed = vec![None; p.pieces.len()];
    assert!(!shape_fit::check(&p, &placed).solved);
    for (i, &spot) in p.solution.iter().enumerate() {
        placed = shape_fit::place(&p, &placed, i, spot).expect("the cut fits");
        let cells: Vec<usize> = shape_fit::turned(&p.pieces[i], spot.turns)
            .iter()
            .map(|&[r, c]| spot.cell + r * p.cols + c)
            .collect();
        assert!(
            connected(&cells, p.cols),
            "level {level}: piece {i} in one piece"
        );
    }
    let c = shape_fit::check(&p, &placed);
    assert!(c.solved && c.covered == p.shape, "level {level}");
    // Every piece placed again on top of another fails.
    let first = p.solution[0];
    assert!(shape_fit::place(&p, &placed, 1, first).is_none() || p.solution[1] == first);
}

#[test]
fn shape_fit_levels_fill() {
    timed("shape_fit", shape_fit::level, shape_ok);
    for day in 20_000..20_200 {
        let like = 1 + day % LEVELS;
        shape_ok(like, shape_fit::daily(day, like));
    }
    assert_eq!(shape_fit::level(7), shape_fit::level(7));
    assert_ne!(shape_fit::level(7).0, shape_fit::level(8).0);
    let count = |l: u32| shape_fit::level(l).0.pieces.len();
    assert_eq!((count(1), count(20), count(50)), (4, 6, 8));
}

#[test]
fn shape_fit_rules() {
    let l = vec![[0, 0], [1, 0], [2, 0], [2, 1]];
    assert_eq!(
        shape_fit::turned(&l, 1),
        vec![[0, 0], [0, 1], [0, 2], [1, 0]]
    );
    assert_eq!(
        shape_fit::turned(&l, 2),
        vec![[0, 0], [0, 1], [1, 1], [2, 1]]
    );
    assert_eq!(shape_fit::turned(&l, 4), l);
    // A 2 × 3 shape filled by two L-trominoes.
    let p = shape_fit::Puzzle {
        rows: 2,
        cols: 3,
        shape: vec![0, 1, 2, 3, 4, 5],
        pieces: vec![vec![[0, 0], [1, 0], [1, 1]], vec![[0, 0], [1, 0], [1, 1]]],
        solution: vec![],
    };
    let spot = |turns, cell| shape_fit::Spot { turns, cell };
    let one = shape_fit::place(&p, &[None, None], 0, spot(0, 0)).unwrap();
    assert!(
        shape_fit::place(&p, &one, 1, spot(0, 0)).is_none(),
        "overlap"
    );
    assert!(
        shape_fit::place(&p, &one, 1, spot(0, 2)).is_none(),
        "off the board"
    );
    let moved = shape_fit::place(&p, &one, 0, spot(0, 1)).unwrap();
    assert_eq!(moved, vec![Some(spot(0, 1)), None], "a piece moves");
    let two = shape_fit::place(&p, &one, 1, spot(2, 1)).unwrap();
    let c = shape_fit::check(&p, &two);
    assert!(c.solved && c.covered == vec![0, 1, 2, 3, 4, 5]);
    // Outside the shape.
    let holed = shape_fit::Puzzle {
        shape: vec![0, 1, 3, 4, 5],
        ..p
    };
    assert!(shape_fit::place(&holed, &[None, None], 1, spot(2, 1)).is_none());
}

#[test]
fn shape_fit_json() {
    let l = ok("shape_fit.level", json!({"level": 1}));
    assert_eq!(l["pieces"].as_array().unwrap().len(), 4);
    assert!(l["solution"][0]["turns"].is_u64());
    let board = json!({"rows": 2, "cols": 3, "shape": [0, 1, 2, 3, 4, 5],
                       "pieces": [[[0, 0], [1, 0], [1, 1]], [[0, 0], [1, 0], [1, 1]]]});
    let mut args = board.clone();
    args["placed"] = json!([{"turns": 0, "cell": 0}, null]);
    args["piece"] = json!(1);
    args["spot"] = json!({"turns": 2, "cell": 1});
    assert_eq!(
        ok("shape_fit.place", args.clone()),
        json!([{"turns": 0, "cell": 0}, {"turns": 2, "cell": 1}])
    );
    args["spot"] = json!({"turns": 0, "cell": 0});
    assert_eq!(ok("shape_fit.place", args.clone()), json!(null));
    args["spot"] = json!({"turns": 0, "cell": 6});
    assert!(fails("shape_fit.place", args.clone()));
    args["piece"] = json!(2);
    assert!(fails("shape_fit.place", args));
    let mut check = board.clone();
    check["placed"] = json!([{"turns": 0, "cell": 0}, {"turns": 2, "cell": 1}]);
    assert_eq!(
        ok("shape_fit.check", check.clone()),
        json!({"covered": [0, 1, 2, 3, 4, 5], "solved": true})
    );
    check["placed"] = json!([null]);
    assert!(fails("shape_fit.check", check));
    assert_eq!(
        ok(
            "shape_fit.turned",
            json!({"piece": [[0, 0], [0, 1]], "turns": 1})
        ),
        json!([[0, 0], [1, 0]])
    );
}

// ---------------------------------------------------------------- Brick Jam

use arrow_escape::Dir;
use brick_jam::{Axis, Board, Brick, Gate, Ice, Move};
use std::collections::{HashSet, VecDeque};

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

fn jam_board(l: &brick_jam::Level) -> Board {
    Board {
        rows: l.rows,
        cols: l.cols,
        gates: l.gates.clone(),
        ice: l.ice.clone(),
    }
}

fn jam_to(brick: usize, to: usize) -> Move {
    Move::To { brick, to }
}

fn jam_out(brick: usize, out: usize) -> Move {
    Move::Out { brick, out }
}

/// The moves played from the start: the board clears on the last one, never before.
fn clears(b: &Board, bricks: &[Brick], moves: &[Move]) -> bool {
    let (mut xs, mut out) = (bricks.to_vec(), 0);
    for (k, &mv) in moves.iter().enumerate() {
        let Some(s) = brick_jam::slide(b, &xs, out, mv) else {
            return false;
        };
        if s.won != (k + 1 == moves.len()) {
            return false;
        }
        (xs, out) = (s.bricks, s.out);
    }
    xs.iter().all(|x| x.gone)
}

/// Every move from a board: each place a brick can be dragged to, and each it can leave from.
fn jam_moves(b: &Board, xs: &[Brick], out: u32) -> Vec<Move> {
    (0..xs.len())
        .filter_map(|i| brick_jam::reach(b, xs, out, i).map(|r| (i, r)))
        .flat_map(|(i, r)| {
            let to = r.to.into_iter().map(move |k| jam_to(i, k));
            to.chain(r.out.into_iter().map(move |k| jam_out(i, k)))
        })
        .collect()
}

/// Where brick `i` can go, worked out here cell by cell (not with the engine's bits): the places
/// it gets to a step at a time and the places it can leave from, as `reach` gives them.
fn reach_by_cells(b: &Board, xs: &[Brick], out: u32, i: usize) -> (Vec<usize>, Vec<usize>) {
    let x = &xs[i];
    let mut wall = vec![false; b.rows * b.cols];
    for (j, y) in xs.iter().enumerate() {
        if j != i && !y.gone {
            for r in y.r..y.r + y.h {
                for c in y.c..y.c + y.w {
                    wall[r * b.cols + c] = true;
                }
            }
        }
    }
    for ice in b.ice.iter().filter(|ice| ice.melt > out) {
        for r in ice.r..ice.r + ice.h {
            for c in ice.c..ice.c + ice.w {
                wall[r * b.cols + c] = true;
            }
        }
    }
    let fits = |r: usize, c: usize| {
        r + x.h <= b.rows
            && c + x.w <= b.cols
            && (r..r + x.h).all(|y| (c..c + x.w).all(|z| !wall[y * b.cols + z]))
    };
    let ways: &[(isize, isize, Dir)] = &[
        (-1, 0, Dir::Up),
        (1, 0, Dir::Down),
        (0, -1, Dir::Left),
        (0, 1, Dir::Right),
    ];
    let may = |d: Dir| match x.arrow {
        None => true,
        Some(Axis::Across) => matches!(d, Dir::Left | Dir::Right),
        Some(Axis::Down) => matches!(d, Dir::Up | Dir::Down),
    };
    let mut seen = HashSet::from([(x.r, x.c)]);
    let mut queue = VecDeque::from([(x.r, x.c)]);
    while let Some((r, c)) = queue.pop_front() {
        for &(dr, dc, d) in ways {
            let (nr, nc) = (r as isize + dr, c as isize + dc);
            if may(d)
                && nr >= 0
                && nc >= 0
                && fits(nr as usize, nc as usize)
                && seen.insert((nr as usize, nc as usize))
            {
                queue.push_back((nr as usize, nc as usize));
            }
        }
    }
    let color = x.top.unwrap_or(x.color);
    let leaves = |r: usize, c: usize| {
        DIRS.into_iter().any(|d| {
            let against = match d {
                Dir::Up => r == 0,
                Dir::Down => r + x.h == b.rows,
                Dir::Left => c == 0,
                Dir::Right => c + x.w == b.cols,
            };
            let (lo, hi) = if matches!(d, Dir::Left | Dir::Right) {
                (r, r + x.h)
            } else {
                (c, c + x.w)
            };
            let first = b
                .gates
                .iter()
                .find(|g| g.side == d && g.at <= lo && hi <= g.at + g.len);
            may(d) && against && first.is_some_and(|g| g.color == color && g.frozen <= out)
        })
    };
    let mut places: Vec<_> = seen.into_iter().collect();
    places.sort();
    let to = places
        .iter()
        .filter(|&&p| p != (x.r, x.c))
        .map(|&(r, c)| r * b.cols + c)
        .collect();
    let exits = places
        .iter()
        .filter(|&&(r, c)| leaves(r, c))
        .map(|&(r, c)| r * b.cols + c)
        .collect();
    (to, exits)
}

/// The fewest moves by a plain search over every move (no shortcuts), or None: no way, or more
/// than `cap` boards.
fn fewest_moves(b: &Board, bricks: &[Brick], cap: usize) -> Option<usize> {
    let key = |xs: &[Brick]| -> Vec<u8> {
        xs.iter()
            .map(|x| {
                if x.gone {
                    255
                } else {
                    (x.r * 8 + x.c) as u8 | if x.top.is_some() { 64 } else { 0 }
                }
            })
            .collect()
    };
    let mut seen = HashSet::from([key(bricks)]);
    let mut now = vec![(bricks.to_vec(), 0u32)];
    for depth in 0.. {
        if now.iter().any(|(xs, _)| xs.iter().all(|x| x.gone)) {
            return Some(depth);
        }
        let mut next = vec![];
        for (xs, out) in &now {
            for mv in jam_moves(b, xs, *out) {
                let s = brick_jam::slide(b, xs, *out, mv).unwrap();
                if seen.insert(key(&s.bricks)) {
                    next.push((s.bricks, s.out));
                }
            }
        }
        if next.is_empty() || seen.len() > cap {
            return None;
        }
        now = next;
    }
    None
}

fn jam_ok(level: u32, l: brick_jam::Level) -> usize {
    let b = jam_board(&l);
    assert!(brick_jam::valid(&b, &l.bricks, 0), "level {level}");
    assert_eq!(l.par, l.solution.len(), "level {level}");
    assert!(clears(&b, &l.bricks, &l.solution), "level {level}");
    let layers = brick_jam::layers(&l.bricks) as usize;
    assert!(l.par >= layers, "level {level}");
    // The solver again from the start finds the same fewest.
    let again = brick_jam::solve(&b, &l.bricks, 0, brick_jam::CAP).unwrap();
    assert_eq!(again.len(), l.par, "level {level}");
    l.par - layers
}

#[test]
fn brick_jam_levels_clear_in_par() {
    let extras = std::sync::Mutex::new(vec![]);
    timed("brick_jam", brick_jam::level, |level, l| {
        let s = brick_jam::level_row(level);
        let count = [
            l.bricks.iter().filter(|x| x.arrow.is_some()).count(),
            l.gates.iter().filter(|g| g.frozen > 0).count(),
            l.ice.len(),
            l.bricks.iter().filter(|x| x.top.is_some()).count(),
        ];
        // Each new kind of thing from its first level on, and never before.
        for (k, first) in [9, 17, 25, 35].into_iter().enumerate() {
            assert_eq!(count[k] > 0, level >= first, "level {level}: {count:?}");
        }
        assert_eq!((l.rows, l.cols), (s.rows, s.cols), "level {level}");
        assert!(l.bricks.len() >= s.bricks, "level {level}");
        let extra = jam_ok(level, l);
        // From level 2 on, no board clears by just dragging each brick out.
        assert!(level == 1 || extra >= 1, "level {level}");
        extras.lock().unwrap().push(extra);
    });
    println!(
        "brick_jam: moves beyond one per layer, levels 1 to 50: {:?}",
        extras.lock().unwrap()
    );
    assert_eq!(brick_jam::level(7), brick_jam::level(7));
    assert_ne!(brick_jam::level(7), brick_jam::level(8));
    let (first, last) = (brick_jam::level(1), brick_jam::level(50));
    assert_eq!((first.rows, first.cols, first.bricks.len()), (4, 4, 3));
    assert_eq!((last.rows, last.cols), (8, 8));
    assert!(last.bricks.len() >= 15 && last.par >= 20);
}

#[test]
fn brick_jam_dailies_clear_in_par() {
    let mut worst = (Duration::ZERO, 0);
    for day in 20_000..20_200 {
        let like = 1 + day % LEVELS;
        let start = Instant::now();
        let l = brick_jam::daily(day, like);
        worst = worst.max((start.elapsed(), like));
        jam_ok(like, l);
    }
    println!(
        "brick_jam: slowest daily (like {}) in {:?}",
        worst.1, worst.0
    );
}

/// The search's fewest moves match a plain search's: on the small levels, and on random small
/// boards with every kind of thing (where both may also find no way). Where a brick can go matches
/// a cell-by-cell walk on those boards too.
#[test]
fn brick_jam_par_is_the_fewest() {
    for level in 1..=4 {
        let l = brick_jam::level(level);
        assert_eq!(
            fewest_moves(&jam_board(&l), &l.bricks, 3_000_000),
            Some(l.par),
            "level {level}"
        );
    }
    // Small dailies, most needing a brick moved aside.
    let mut aside = 0;
    for day in 0..30 {
        let l = brick_jam::daily(day, 1 + day % 3);
        assert_eq!(
            fewest_moves(&jam_board(&l), &l.bricks, 3_000_000),
            Some(l.par),
            "day {day}"
        );
        aside += (l.par > brick_jam::layers(&l.bricks) as usize) as usize;
    }
    assert!(aside >= 15, "{aside}");
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let (mut solved, mut stuck) = (0, 0);
    for _ in 0..600 {
        let (rows, cols) = (3 + below(2), 3 + below(3));
        let mut gates: Vec<Gate> = vec![];
        for _ in 0..2 + below(3) {
            let side = DIRS[below(4)];
            let long = if matches!(side, Dir::Left | Dir::Right) {
                rows
            } else {
                cols
            };
            let len = 1 + below(long.min(3));
            let at = below(long - len + 1);
            if gates
                .iter()
                .all(|g| g.side != side || at >= g.at + g.len || g.at >= at + len)
            {
                let frozen = if below(4) == 0 {
                    1 + below(2) as u32
                } else {
                    0
                };
                gates.push(Gate {
                    side,
                    at,
                    len,
                    color: below(3) as u8,
                    frozen,
                });
            }
        }
        let mut bricks: Vec<Brick> = vec![];
        let mut ice: Vec<Ice> = vec![];
        let mut taken = vec![false; rows * cols];
        let put = |r: usize, c: usize, h: usize, w: usize, taken: &mut Vec<bool>| {
            let cells: Vec<usize> = (r..r + h)
                .flat_map(|y| (c..c + w).map(move |x| y * cols + x))
                .collect();
            let ok = r + h <= rows && c + w <= cols && cells.iter().all(|&k| !taken[k]);
            if ok {
                cells.iter().for_each(|&k| taken[k] = true);
            }
            ok
        };
        for _ in 0..2 + below(4) {
            let (h, w) = [(1, 1), (1, 2), (2, 1), (2, 2)][below(4)];
            let (r, c) = (below(rows), below(cols));
            if put(r, c, h, w, &mut taken) {
                // Mostly colours with a gate (else most boards have no way out).
                let pick = |k: usize| {
                    if gates.is_empty() || k == 0 {
                        (k % 3) as u8
                    } else {
                        gates[k % gates.len()].color
                    }
                };
                let color = pick(below(6));
                let top = (below(4) == 0)
                    .then(|| pick(below(6)))
                    .filter(|&t| t != color);
                let arrow = [None, None, Some(Axis::Across), Some(Axis::Down)][below(4)];
                bricks.push(Brick {
                    r,
                    c,
                    h,
                    w,
                    color,
                    top,
                    arrow,
                    gone: false,
                });
            }
        }
        for _ in 0..below(3) {
            let (r, c) = (below(rows), below(cols));
            if put(r, c, 1, 1, &mut taken) {
                ice.push(Ice {
                    r,
                    c,
                    h: 1,
                    w: 1,
                    melt: 1 + below(2) as u32,
                });
            }
        }
        let b = Board {
            rows,
            cols,
            gates,
            ice,
        };
        for (i, out) in (0..bricks.len()).flat_map(|i| [(i, 0), (i, 1)]) {
            let r = brick_jam::reach(&b, &bricks, out, i).unwrap();
            assert_eq!(
                (r.to, r.out),
                reach_by_cells(&b, &bricks, out, i),
                "{b:?} {bricks:?} brick {i} out {out}"
            );
        }
        let fewest = fewest_moves(&b, &bricks, 2_000_000);
        let found = brick_jam::solve(&b, &bricks, 0, 1_000_000);
        assert_eq!(found.as_ref().map(|m| m.len()), fewest, "{b:?} {bricks:?}");
        if let Some(way) = found {
            assert!(clears(&b, &bricks, &way) || bricks.is_empty());
            solved += 1;
        } else {
            stuck += 1;
        }
    }
    println!("brick_jam: {solved} random boards solved in the fewest moves, {stuck} with no way");
    assert!(solved > 120 && stuck > 20);
}

fn brick(r: usize, c: usize, h: usize, w: usize, color: u8) -> Brick {
    Brick {
        r,
        c,
        h,
        w,
        color,
        top: None,
        arrow: None,
        gone: false,
    }
}

fn gate(side: Dir, at: usize, len: usize, color: u8, frozen: u32) -> Gate {
    Gate {
        side,
        at,
        len,
        color,
        frozen,
    }
}

#[test]
fn brick_jam_rules() {
    // 4 × 4, places row × 4 + column: a red (0) gate on the right over rows 0..2, a blue (1) gate
    // on top over column 0. Red 0 (1 × 2), blue 1 and blue 2 (2 × 1):
    //   0 0 . .
    //   . . 2 .
    //   1 . 2 .
    //   1 . . .
    let mut b = Board {
        rows: 4,
        cols: 4,
        gates: vec![gate(Dir::Right, 0, 2, 0, 0), gate(Dir::Up, 0, 1, 1, 0)],
        ice: vec![],
    };
    let xs = vec![
        brick(0, 0, 1, 2, 0),
        brick(2, 0, 2, 1, 1),
        brick(1, 2, 2, 1, 1),
    ];
    let r = brick_jam::reach(&b, &xs, 0, 0).unwrap();
    assert_eq!(
        (r.to, r.out),
        (vec![1, 2, 4], vec![2]),
        "row 3 is cut off; out only where it meets the red gate"
    );
    // One drag goes anywhere it can get to, or out from where it meets its gate; nowhere else.
    let s = brick_jam::slide(&b, &xs, 0, jam_to(0, 2)).unwrap();
    assert_eq!((s.bricks[0].c, s.exited, s.out), (2, false, 0));
    let s = brick_jam::slide(&b, &xs, 0, jam_out(0, 2)).unwrap();
    assert_eq!(
        (s.bricks[0].gone, s.bricks[0].c, s.exited, s.out, s.won),
        (true, 2, true, 1, false)
    );
    for no in [
        jam_to(0, 0),
        jam_out(0, 0),
        jam_to(0, 13),
        jam_out(0, 1),
        jam_to(0, 3),
        jam_to(0, 16),
        jam_to(3, 1),
    ] {
        assert!(brick_jam::slide(&b, &xs, 0, no).is_none(), "{no:?}");
    }
    // Round a corner in one drag: blue 1 up and across.
    let r = brick_jam::reach(&b, &xs, 0, 1).unwrap();
    assert_eq!((r.to, r.out), (vec![4, 5, 9], vec![]));
    let s = brick_jam::slide(&b, &xs, 0, jam_to(1, 5)).unwrap();
    assert_eq!((s.bricks[1].r, s.bricks[1].c, s.exited), (1, 1, false));
    // With red out, blue 2 gets round to the blue gate (up, then left) and out in one drag.
    let mut later = xs.clone();
    later[0].gone = true;
    assert_eq!(brick_jam::reach(&b, &later, 1, 2).unwrap().out, vec![0]);
    let s = brick_jam::slide(&b, &later, 1, jam_out(2, 0)).unwrap();
    assert_eq!((s.bricks[2].gone, s.out), (true, 2));

    // Arrow bricks move along their arrow only.
    let mut arrow = later.clone();
    arrow[2].arrow = Some(Axis::Down);
    let r = brick_jam::reach(&b, &arrow, 1, 2).unwrap();
    assert_eq!((r.to, r.out), (vec![2, 10], vec![]));
    let mut arrow = xs.clone();
    arrow[0].arrow = Some(Axis::Across);
    let r = brick_jam::reach(&b, &arrow, 0, 0).unwrap();
    assert_eq!((r.to, r.out), (vec![1, 2], vec![2]));
    arrow[0].arrow = Some(Axis::Down);
    let r = brick_jam::reach(&b, &arrow, 0, 0).unwrap();
    assert_eq!((r.to, r.out), (vec![4], vec![]));

    // A frozen gate is a wall until its count of layers is out.
    b.gates[0].frozen = 1;
    assert!(brick_jam::slide(&b, &xs, 0, jam_out(0, 2)).is_none());
    assert!(brick_jam::slide(&b, &xs, 1, jam_out(0, 2)).unwrap().exited);
    b.gates[0].frozen = 0;

    // Ice blocks until its count is out, then melts.
    b.ice = vec![Ice {
        r: 0,
        c: 3,
        h: 1,
        w: 1,
        melt: 2,
    }];
    assert!(
        !brick_jam::valid(&b, &[brick(0, 3, 1, 1, 0)], 0),
        "a brick on standing ice"
    );
    assert!(
        brick_jam::valid(&b, &[brick(0, 3, 1, 1, 0)], 2),
        "the ice has melted"
    );
    let r = brick_jam::reach(&b, &xs, 0, 0).unwrap();
    assert_eq!((r.to, r.out), (vec![1, 4], vec![]));
    assert_eq!(brick_jam::reach(&b, &xs, 2, 0).unwrap().out, vec![2]);
    b.ice.clear();

    // A stacked brick: blue on red, alone. Its top leaves through the blue gate and the red stays
    // where it left from; then red needs the red gate.
    let mut stack = vec![brick(2, 0, 1, 1, 0)];
    stack[0].top = Some(1);
    assert!(
        brick_jam::slide(&b, &stack, 0, jam_out(0, 3)).is_none(),
        "blue on top: the red gate is shut to it"
    );
    let s = brick_jam::slide(&b, &stack, 0, jam_out(0, 0)).unwrap();
    let x = &s.bricks[0];
    assert_eq!(
        (x.r, x.c, x.top, x.gone, s.out, s.exited, s.won),
        (0, 0, None, false, 1, true, false)
    );
    assert!(
        brick_jam::slide(&b, &s.bricks, s.out, jam_out(0, 0)).is_none(),
        "red can't use the blue gate"
    );
    assert_eq!(
        brick_jam::reach(&b, &s.bricks, s.out, 0).unwrap().out,
        vec![3, 7]
    );
    let s = brick_jam::slide(&b, &s.bricks, s.out, jam_out(0, 7)).unwrap();
    assert_eq!((s.bricks[0].gone, s.out, s.won), (true, 2, true));
    assert_eq!(brick_jam::layers(&stack), 2);
    assert!(
        brick_jam::slide(&b, &s.bricks, s.out, jam_to(0, 1)).is_none(),
        "gone"
    );

    // The solver: two moves for the stack's two layers here.
    let way = brick_jam::solve(&b, &stack, 0, 1000).unwrap();
    assert_eq!(way, vec![jam_out(0, 0), jam_out(0, 3)]);
    // No way out: a red brick that may only move up and down.
    let mut stuck = vec![brick(3, 3, 1, 1, 0)];
    stuck[0].arrow = Some(Axis::Down);
    assert_eq!(brick_jam::solve(&b, &stuck, 0, 1000), None);
    // Blue and red each in the other's way along a lane: blue steps into the side pocket first.
    //   . B R .    red gate on the left of row 0, blue gate on its right;
    //   . I I I    ice under the rest (it outlasts the board).
    let lane = Board {
        rows: 2,
        cols: 4,
        gates: vec![gate(Dir::Left, 0, 1, 0, 0), gate(Dir::Right, 0, 1, 1, 0)],
        ice: vec![Ice {
            r: 1,
            c: 1,
            h: 1,
            w: 3,
            melt: 9,
        }],
    };
    let pair = vec![brick(0, 1, 1, 1, 1), brick(0, 2, 1, 1, 0)];
    let way = brick_jam::solve(&lane, &pair, 0, 1000).unwrap();
    assert_eq!(way, vec![jam_to(0, 4), jam_out(1, 0), jam_out(0, 3)]);
    assert_eq!(fewest_moves(&lane, &pair, 1000), Some(3));
    assert_eq!(brick_jam::stars(10, 10), 3);
    assert_eq!(brick_jam::stars(10, 15), 2);
    assert_eq!(brick_jam::stars(10, 16), 1);
}

#[test]
fn brick_jam_json() {
    let l = ok("brick_jam.level", json!({"level": 30}));
    assert_eq!(l, serde_json::to_value(brick_jam::level(30)).unwrap());
    assert!(l["solution"][0].get("brick").is_some());
    let board = json!({"rows": 4, "cols": 4, "gates": [{"side": "right", "at": 0, "len": 2, "color": 0}], "ice": [{"r": 3, "c": 3, "h": 1, "w": 1, "melt": 1}]});
    let with = |extra: Value| {
        let mut a = board.clone();
        a.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        a
    };
    let bricks = json!([{"r": 0, "c": 0, "h": 1, "w": 2, "color": 0}, {"r": 1, "c": 0, "h": 1, "w": 1, "color": 1, "top": 2, "arrow": "down"}]);
    let reach = ok(
        "brick_jam.reach",
        with(json!({"bricks": bricks, "out": 0, "brick": 0})),
    );
    assert_eq!(
        reach,
        json!({"to": [1, 2, 5, 6, 8, 9, 10, 12, 13], "out": [2, 6]})
    );
    let reach = ok(
        "brick_jam.reach",
        with(json!({"bricks": bricks, "out": 0, "brick": 1})),
    );
    assert_eq!(reach, json!({"to": [8, 12], "out": []}));
    let out = ok(
        "brick_jam.slide",
        with(json!({"bricks": bricks, "out": 0, "move": {"brick": 0, "out": 6}})),
    );
    assert_eq!(out["exited"], true);
    assert_eq!(out["out"], 1);
    assert_eq!(
        out["bricks"][0],
        json!({"r": 1, "c": 2, "h": 1, "w": 2, "color": 0, "gone": true})
    );
    assert_eq!(out["bricks"][1], bricks[1]);
    let moved = ok(
        "brick_jam.slide",
        with(json!({"bricks": bricks, "out": 0, "move": {"brick": 0, "to": 13}})),
    );
    assert_eq!(
        (
            &moved["bricks"][0]["r"],
            &moved["bricks"][0]["c"],
            &moved["exited"]
        ),
        (&json!(3), &json!(1), &json!(false))
    );
    for no in [
        json!({"brick": 1, "to": 1}),
        json!({"brick": 0, "to": 0}),
        json!({"brick": 0, "out": 0}),
        json!({"brick": 0, "to": 14}),
    ] {
        let got = ok(
            "brick_jam.slide",
            with(json!({"bricks": bricks, "out": 0, "move": no})),
        );
        assert_eq!(got, Value::Null, "{no}");
    }
    assert_eq!(ok("brick_jam.stars", json!({"par": 8, "moves": 12})), 2);

    let slide = |bricks: Value, mv: Value| {
        fails(
            "brick_jam.slide",
            with(json!({"bricks": bricks, "out": 0, "move": mv})),
        )
    };
    let right = json!({"brick": 0, "to": 1});
    assert!(
        slide(
            json!([{"r": 3, "c": 3, "h": 1, "w": 2, "color": 0}]),
            right.clone()
        ),
        "off the board"
    );
    assert!(
        slide(
            json!([{"r": 3, "c": 3, "h": 1, "w": 1, "color": 0}]),
            right.clone()
        ),
        "on the ice"
    );
    assert!(
        slide(
            json!([{"r": 0, "c": 0, "h": 2, "w": 2, "color": 0}, {"r": 1, "c": 1, "h": 1, "w": 1, "color": 1}]),
            right.clone()
        ),
        "overlapping"
    );
    assert!(
        slide(
            json!([{"r": 0, "c": 0, "h": 1, "w": 1, "color": 9}]),
            right.clone()
        ),
        "no colour 9"
    );
    assert!(slide(
        json!([{"r": 0, "c": 0, "h": 1, "w": 1, "color": 0, "arrow": "sideways"}]),
        right.clone()
    ));
    assert!(
        slide(
            json!([{"r": 0, "c": 0, "h": 1, "w": 1, "color": 0}]),
            json!({"brick": 0, "dir": "right", "steps": 1})
        ),
        "a move the old way"
    );
    assert!(
        slide(
            json!([{"r": 0, "c": 0, "h": 0, "w": 1, "color": 0}]),
            right.clone()
        ),
        "no size"
    );
    assert!(fails(
        "brick_jam.reach",
        with(json!({"bricks": bricks, "out": 0, "brick": 5}))
    ));
    assert!(fails(
        "brick_jam.reach",
        json!({"rows": 9, "cols": 4, "gates": [], "ice": [], "bricks": [], "out": 0, "brick": 0})
    ));
    assert!(fails(
        "brick_jam.reach",
        json!({"rows": 4, "cols": 4, "gates": [{"side": "up", "at": 3, "len": 2, "color": 0}], "ice": [], "bricks": bricks, "out": 0, "brick": 0})
    ));
    assert!(
        fails(
            "brick_jam.slide",
            with(json!({"bricks": bricks, "move": right}))
        ),
        "no out"
    );
}

/// La Promo's Brick Jam (the reference) and this one agree on every case of its cases file
/// (`brickJam.cases.json` there): where a brick can go, and every move. Ways 0 up, 1 right, 2 down,
/// 3 left; a brick's place its top-left cell (row × cols + column), -1 once out; `layers` 2 for a
/// stacked brick; a brick's `color` its top's, `under` the bottom's (-1: none); `axis` 0 any, 1 ↕,
/// 2 ↔. A refused move is null here, or an error when it isn't a move at all.
#[test]
fn brick_jam_agrees_with_la_promo() {
    let cases: Value = serde_json::from_str(include_str!("fixtures/brick_jam_cases.json")).unwrap();
    let p = &cases["puzzle"];
    let n = |v: &Value| v.as_u64().unwrap() as usize;
    let way = |v: &Value| ["up", "right", "down", "left"][n(v)];
    let cols = n(&p["cols"]);
    let gates: Vec<Value> = p["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| json!({"side": way(&g["side"]), "at": g["at"], "len": g["span"], "color": g["color"], "frozen": g["opens"]}))
        .collect();
    let ice: Vec<Value> = p["ice"]
        .as_array()
        .unwrap()
        .iter()
        .map(
            |i| json!({"r": i["row"], "c": i["col"], "h": i["h"], "w": i["w"], "melt": i["melts"]}),
        )
        .collect();
    let bricks = p["bricks"].as_array().unwrap();
    let total: usize = bricks
        .iter()
        .map(|b| 1 + (b["under"].as_i64() != Some(-1)) as usize)
        .sum();
    // Their board (places and layers) as this engine's call, with the bricks and count out.
    let ours = |at: &Value, layers: &Value| -> (Vec<Value>, usize) {
        let mut left = 0;
        let list = bricks
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let (k, l) = (at[i].as_i64().unwrap(), n(&layers[i]));
                left += l;
                let place = if k < 0 { n(&b["row"]) * cols + n(&b["col"]) } else { k as usize };
                let under = b["under"].as_i64().unwrap();
                let mut x = json!({"r": place / cols, "c": place % cols, "h": b["h"], "w": b["w"],
                                   "color": if under >= 0 { json!(under) } else { b["color"].clone() }, "gone": l == 0});
                if under >= 0 && l == 2 {
                    x["top"] = b["color"].clone();
                }
                match n(&b["axis"]) {
                    1 => x["arrow"] = json!("down"),
                    2 => x["arrow"] = json!("across"),
                    _ => {}
                }
                x
            })
            .collect();
        (list, total - left)
    };
    let args = |d: &Value, extra: Value| {
        let (list, out) = ours(&d["at"], &d["layers"]);
        let mut a = json!({"rows": p["rows"], "cols": cols, "gates": gates, "ice": ice, "bricks": list, "out": out});
        a.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        a
    };
    let places = cases["places"].as_array().unwrap();
    for d in places {
        let about = d["about"].as_str().unwrap();
        let reach = ok("brick_jam.reach", args(d, json!({"brick": d["brick"]})));
        let here = n(&d["at"][n(&d["brick"])]);
        let mut all: Vec<usize> = reach["to"].as_array().unwrap().iter().map(n).collect();
        all.push(here);
        all.sort();
        assert_eq!(json!(all), d["places"], "{about}");
        assert_eq!(reach["out"], d["exits"], "{about}");
    }
    let moves = cases["moves"].as_array().unwrap();
    assert!(places.len() >= 3 && moves.len() >= 20);
    for d in moves {
        let about = d["about"].as_str().unwrap();
        let answer: Value = serde_json::from_str(&call(
            &json!({"fn": "brick_jam.slide", "args": args(d, json!({"move": d["move"]}))})
                .to_string(),
        ))
        .unwrap();
        let want = &d["after"];
        if want.is_null() {
            assert!(
                answer.get("error").is_some() || answer["ok"].is_null(),
                "{about}: {answer}"
            );
            continue;
        }
        let got = &answer["ok"];
        let (expect, out) = ours(&want["at"], &want["layers"]);
        assert_eq!(got["out"], json!(out), "{about}");
        for (i, (x, e)) in got["bricks"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&expect)
            .enumerate()
        {
            let gone = e["gone"] == json!(true);
            assert_eq!(x.get("gone").is_some(), gone, "{about}: brick {i}");
            assert_eq!(x.get("top"), e.get("top"), "{about}: brick {i}");
            if !gone {
                assert_eq!((&x["r"], &x["c"]), (&e["r"], &e["c"]), "{about}: brick {i}");
            }
        }
    }
}
