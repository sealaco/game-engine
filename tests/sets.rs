//! Sudoku, chess puzzles and Go: the games played as endless sets. Sudoku's answers are counted again by a plain
//! search, chess's moves against the known counts of positions, Go's search against a slow one with no short cuts.
#![cfg(feature = "mossgrid")]

use game_engine::chess::{self, Position};
use game_engine::go::{Board, Puzzle, Search, points};
use game_engine::sudoku::{self, Difficulty};
use game_engine::{call, go};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn fails(name: &str, args: Value) -> bool {
    call(&json!({"fn": name, "args": args}).to_string()).contains("\"error\"")
}

/// Solutions of a grid, two at most.
fn solutions(grid: &mut Vec<u8>) -> usize {
    let free = |grid: &[u8], k: usize| -> Vec<u8> {
        (1..=9)
            .filter(|d| {
                (0..81).all(|o| {
                    grid[o] != *d || !(o / 9 == k / 9 || o % 9 == k % 9 || (o / 27 == k / 27 && o % 9 / 3 == k % 9 / 3))
                })
            })
            .collect()
    };
    let Some((k, left)) =
        (0..81).filter(|&k| grid[k] == 0).map(|k| (k, free(grid, k))).min_by_key(|(_, left)| left.len())
    else {
        return 1;
    };
    let mut found = 0;
    for d in left {
        grid[k] = d;
        found += solutions(grid);
        grid[k] = 0;
        if found > 1 {
            break;
        }
    }
    found
}

#[test]
fn sudoku_puzzles_have_one_solution_and_their_difficulty() {
    for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard, Difficulty::Expert] {
        let (mut worst, mut all, mut given) = (Duration::ZERO, Duration::ZERO, 0);
        for number in 1..=40 {
            let start = Instant::now();
            let p = sudoku::puzzle(difficulty, number);
            all += start.elapsed();
            worst = worst.max(start.elapsed());
            given += p.givens.iter().filter(|&&v| v != 0).count();
            assert_eq!(solutions(&mut p.givens.clone()), 1, "{difficulty:?} {number}");
            assert!(sudoku::check(&p.givens, &p.solution).solved);
            assert_eq!(sudoku::grade(&p.givens, Difficulty::Expert), Some(difficulty));
        }
        println!("sudoku {difficulty:?}: {:?} each, slowest {worst:?}, {} given", all / 40, given / 40);
    }
}

#[test]
fn sudoku_calls() {
    let p = ok("sudoku.puzzle", json!({"difficulty": "hard", "number": 7}));
    assert_eq!(p, ok("sudoku.puzzle", json!({"difficulty": "hard", "number": 7})));
    assert_ne!(p, ok("sudoku.puzzle", json!({"difficulty": "hard", "number": 8})));
    let mut grid = vec![0; 81];
    (grid[0], grid[1], grid[80]) = (5, 5, 5);
    let check = ok("sudoku.check", json!({"givens": vec![0; 81], "grid": grid}));
    assert_eq!(check, json!({"conflicts": [0, 1], "solved": false}));
    assert!(fails("sudoku.puzzle", json!({"difficulty": "silly", "number": 1})));
    assert!(fails("sudoku.check", json!({"givens": [], "grid": grid})));
}

fn count(p: &Position, depth: u32) -> u64 {
    let moves = p.moves();
    if depth == 1 {
        return moves.len() as u64;
    }
    moves.into_iter().map(|m| count(&p.after(m), depth - 1)).sum()
}

/// The numbers of positions reached, as every chess program counts them (chessprogramming.org, "Perft Results").
#[test]
fn chess_moves_are_all_there_and_legal() {
    for (fen, depth, positions) in [
        ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 4, 197_281),
        ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 3, 97_862),
        ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674_624),
        ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4, 422_333),
        ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 3, 62_379),
        ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 3, 89_890),
    ] {
        assert_eq!(count(&Position::parse(fen).unwrap(), depth), positions, "{fen}");
    }
}

/// Every puzzle of the set the app ships, when it is there (`CHESS=…/chess_picked.csv`): each move legal, the
/// player's judged right, the last one solving it, and every puzzle called a mate ending in one.
#[test]
fn chess_set_can_be_played() {
    let Ok(path) = std::env::var("CHESS") else { return };
    for line in std::fs::read_to_string(path).unwrap().lines().skip(1) {
        let row: Vec<&str> = line.split(',').collect();
        let moves: Vec<String> = row[2].split(' ').map(String::from).collect();
        let last = moves.len() - 1;
        assert_eq!(last % 2, 1, "{line}");
        let puzzle = chess::Puzzle { fen: row[1].into(), moves };
        for at in (1..=last).step_by(2) {
            let told = json!(chess::play(&puzzle, at, &puzzle.moves[at]).unwrap_or_else(|e| panic!("{e}: {line}")));
            assert_eq!(told["right"], true);
            assert_eq!(told["solved"], at == last, "{line}");
            if at == last && row[4].split(' ').any(|t| t == "mate") {
                assert!(told["view"]["moves"] == json!([]) && told["view"]["check"].is_u64(), "{line}");
            }
        }
    }
}

#[test]
fn chess_calls() {
    // a back-rank mate, by the rook or the queen
    let puzzle = json!({"fen": "6k1/5ppp/8/8/8/8/r7/3RQ1K1 b - - 0 1", "moves": ["a2a3", "e1e8"]});
    let view = ok("chess.view", json!({"puzzle": puzzle, "at": 1}));
    assert_eq!(view["white"], true);
    let play = |text: &str| ok("chess.move", json!({"puzzle": puzzle, "at": 1, "move": text}));
    assert_eq!((&play("e1e8")["solved"], &play("d1d8")["solved"]), (&json!(true), &json!(true)));
    assert_eq!(play("e1e7")["right"], false);
    assert!(fails("chess.move", json!({"puzzle": puzzle, "at": 1, "move": "e1h5"})));
    assert!(fails("chess.view", json!({"puzzle": puzzle, "at": 3})));
    let start = ok("chess.start", json!({})).as_u64().unwrap();
    let rated = |won: bool| ok("chess.rated", json!({"rating": start, "played": 0, "puzzle": start, "won": won}));
    assert_eq!((rated(true), rated(false)), (json!(start + 80), json!(start - 80)));
}

fn board(rows: &[&str]) -> Board {
    let p = Puzzle { size: rows.len() as u8, stones: rows.concat(), ko: None, target: 0, left: 1 };
    let set = |c| p.stones.bytes().enumerate().filter(|&(_, s)| s == c).fold(0, |m, (k, _)| m | 1u64 << k);
    Board { size: p.size, black: set(b'b'), white: set(b'w'), ko: None }
}

#[test]
fn go_rules() {
    // two stones taken in the corner
    let b = board(&["ww.b", "bb..", "....", "...."]);
    let (next, taken) = b.play(2, true).unwrap();
    assert_eq!((taken, next.white), (0b11, 0));
    // no suicide, but a stone that takes is no suicide
    let b = board(&[".b..", "b...", "....", "...."]);
    assert!(b.play(0, false).is_none() && b.play(0, true).is_some());
    // ko: the stone just taken can't be put straight back
    let b = board(&[".bw.", "b.bw", ".bw.", "...."]);
    let (next, taken) = b.play(5, false).unwrap();
    assert_eq!((taken, next.ko), (1 << 6, Some(6)));
    assert!(next.play(6, true).is_none());
}

/// Black takes the target within `left` moves: every move of both tried, nothing skipped or remembered.
fn slow(b: Board, target: u8, left: u8) -> bool {
    left > 0
        && points(b.empty()).any(|at| {
            b.play(at, true).is_some_and(|(next, _)| {
                next.white >> target & 1 == 0 || {
                    let next = Board { ko: None, ..next };
                    slow(next, target, left - 1)
                        && points(next.empty())
                            .all(|at| next.play(at, false).is_none_or(|(n, _)| slow(n, target, left - 1)))
                }
            })
        })
}

#[test]
fn go_search_agrees_with_a_slow_one() {
    let mut seed = 1u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let (mut yes, mut asked) = (0, 0);
    while asked < 400 {
        let mut b = Board { size: 4, black: 0, white: 0, ko: None };
        for turn in 0..9 {
            if let Some((after, _)) = b.play(next(16) as u8, turn % 2 == 0) {
                b = Board { ko: None, ..after };
            }
        }
        let Some(target) = points(b.white).next() else { continue };
        for left in 1..=3 {
            let fast = Search::default().takes(b, target, left);
            assert_eq!(fast, slow(b, target, left), "{b:?} {target} {left}");
            yes += fast as u32;
            asked += 1;
        }
    }
    assert!((40..360).contains(&yes), "{yes} of {asked}");
}

#[test]
fn go_calls() {
    let puzzle = json!({"size": 4, "stones": "wwb.b...........", "target": 0, "left": 1});
    let play = |at: u8| ok("go.play", json!({"puzzle": puzzle, "at": at}));
    assert_eq!(ok("go.hint", json!({"puzzle": puzzle})), 5);
    assert_eq!((&play(5)["right"], &play(5)["solved"]), (&json!(true), &json!(true)));
    assert_eq!((&play(9)["legal"], &play(9)["right"]), (&json!(true), &json!(false)));
    assert_eq!(play(0)["legal"], false);
    assert!(fails("go.play", json!({"puzzle": {"size": 4, "stones": "", "target": 0, "left": 1}, "at": 0})));
    assert_eq!([0, 1, 2, 9].map(go::stars), [3, 2, 1, 1]);
}
