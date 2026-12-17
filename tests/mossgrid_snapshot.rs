//! Mossgrid's calls must never change. This test makes the calls Mossgrid's screens make on all 32
//! of its games (`level` 1 to 50, `daily` for 30 days, `stars`, and each game's own calls: moves,
//! checks, solvers, on boards taken from those levels) and compares each answer, byte for byte,
//! with `tests/fixtures/mossgrid_snapshot.json`: the request, the answer's length and its FNV-1a
//! hash. The snapshot was recorded before any contract call was added for La Promo's games.
//!
//! Re-recorded once on purpose, on 17 Dec 2026 (engine 0.4.0), for the four games Mossgrid moved to La
//! Promo's rules (Arrow Escape, Light Toggle, Mirrors, Shape Fit): their calls are now `level`, `daily`,
//! `stars` (and `turned`, `beam`) and the contract's `start`, `move`, `result`. The other 28 games' calls
//! are the very requests and answers they were (checked against the old snapshot by request).
//!
//! Added to on 17 Dec 2026 (engine 0.5.0): the calls of the nine games that came after (Lone Tile, Triples,
//! Missing Piece, What Comes Next, Equation and Trace on La Promo's rules; Slitherlink, Nurikabe and Fillomino,
//! Mossgrid's own), at the end of the plan. The 5,772 calls before them are the very requests and answers they
//! were (checked against the old snapshot by request: the first 5,772 entries are the same).
//!
//! Re-record only on purpose: `MOSSGRID_RECORD=1 cargo test --release --test mossgrid_snapshot`
//! (a change that makes this test fail is a change of Mossgrid's answers: don't).

use game_engine::call;
use serde_json::{Value, json};

fn fnv(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// Every call made, in order: `[request, length, hash]`.
struct Rec {
    calls: Vec<Value>,
    /// The calls the engine answered with an error, by name (printed when recording).
    errors: std::collections::BTreeMap<String, usize>,
}

impl Rec {
    /// The call's `ok` (null when the engine answered an error: that answer is recorded too).
    fn ask(&mut self, name: &str, args: Value) -> Value {
        let request = json!({"fn": name, "args": args}).to_string();
        let answer = call(&request);
        self.calls
            .push(json!([request, answer.len(), fnv(&answer)]));
        let parsed: Value = serde_json::from_str(&answer).unwrap();
        if parsed.get("ok").is_none() {
            *self.errors.entry(name.to_string()).or_default() += 1;
        }
        parsed.get("ok").cloned().unwrap_or(Value::Null)
    }
}

const GAMES: [&str; 32] = [
    "arrow_escape",
    "block_fill",
    "brick_jam",
    "bridges",
    "cage_maths",
    "code_breaker",
    "dominoes",
    "futoshiki",
    "half_half",
    "hitori",
    "kakuro",
    "light_toggle",
    "light_up",
    "make_24",
    "mini_golf",
    "mirrors",
    "mosaic",
    "nonogram",
    "nut_sort",
    "pipe_pairs",
    "rectangles",
    "safe_sweep",
    "seeds",
    "shape_fit",
    "skyscrapers",
    "sprint_2048",
    "sudoku",
    "tents",
    "trail",
    "tube_sort",
    "unjam",
    "waterworks",
];

/// A few levels the own calls are made on.
const SAMPLE: [u32; 7] = [1, 5, 13, 20, 33, 41, 50];

/// The first cell of a list changed, the way a wrong answer differs from a right one.
fn bent(list: &Value, to: Value) -> Value {
    let mut out = list.clone();
    if let Some(first) = out.as_array_mut().and_then(|a| a.first_mut()) {
        *first = to;
    }
    out
}

fn plan(r: &mut Rec) {
    r.ask("levels", json!({}));
    r.ask("nothing.here", json!({}));
    for game in GAMES {
        for level in 1..=50 {
            r.ask(&format!("{game}.level"), json!({"level": level}));
        }
        r.ask(&format!("{game}.level"), json!({"level": 0}));
        r.ask(&format!("{game}.level"), json!({"level": 51}));
        for day in 0..30u32 {
            let like = 1 + (day * 7) % 50;
            let args = match game {
                "tube_sort" => json!({"day": day, "colors": 2 + day % 6}),
                "light_up" => json!({"day": day, "size": 5 + day % 4, "numbered": 0.4}),
                "bridges" | "block_fill" => json!({"day": day, "like": like}),
                _ => json!({"day": day, "like": like}),
            };
            r.ask(&format!("{game}.daily"), args);
        }
    }
    tube_sort(r);
    light_up(r);
    half_half(r);
    seeds(r);
    pipe_pairs(r);
    trail(r);
    nonogram(r);
    bridges(r);
    cage_maths(r);
    safe_sweep(r);
    sudoku(r);
    nut_sort(r);
    arrow_escape(r);
    block_fill(r);
    grids(r);
    unjam(r);
    waterworks(r);
    sprint_2048(r);
    make_24(r);
    code_breaker(r);
    mini_golf(r);
    light_toggle(r);
    mirrors(r);
    shape_fit(r);
    brick_jam(r);
    // 0.5.0
    levelled_games(r);
    new_logic(r);
    trace_judge(r);
}

fn tube_sort(r: &mut Rec) {
    for seed in [1u64, 5, 99] {
        r.ask(
            "tube_sort.deal",
            json!({"seed": seed, "colors": [2, 4, 5, 6, 7]}),
        );
    }
    r.ask("tube_sort.deal", json!({"seed": 1, "colors": []}));
    for level in SAMPLE {
        let lv = r.ask("tube_sort.level", json!({"level": level}));
        let tubes = lv["tubes"].clone();
        let solved = r.ask("tube_sort.solve", json!({"tubes": tubes, "budget": 200000}));
        r.ask("tube_sort.solve", json!({"tubes": tubes, "budget": 10}));
        let pours = solved["solution"].clone();
        let done = r.ask("tube_sort.replay", json!({"tubes": tubes, "pours": pours}));
        r.ask("tube_sort.is_sorted", json!({"tubes": tubes}));
        r.ask("tube_sort.is_sorted", json!({"tubes": done["tubes"]}));
        let empty = tubes.as_array().unwrap().len() - 1;
        r.ask(
            "tube_sort.replay",
            json!({"tubes": tubes, "pours": [[empty, 0]]}),
        );
        r.ask(
            "tube_sort.replay",
            json!({"tubes": tubes, "pours": [[0, 99]]}),
        );
        for (a, b) in [(0, 1), (1, 0), (0, empty), (empty, 0), (2, 2)] {
            r.ask(
                "tube_sort.pour",
                json!({"tubes": tubes, "from": a, "to": b}),
            );
        }
        let par = lv["par"].as_u64().unwrap();
        for pours in [par, par + 2, par * 2, par * 3] {
            r.ask("tube_sort.stars", json!({"par": par, "pours": pours}));
        }
    }
}

fn light_up(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("light_up.level", json!({"level": level}));
        let (size, cells) = (lv["size"].clone(), lv["cells"].clone());
        let whites: Vec<usize> = cells
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == json!(-1))
            .map(|(k, _)| k)
            .collect();
        let few: Vec<usize> = whites.iter().copied().step_by(3).collect();
        let many: Vec<usize> = whites.iter().copied().step_by(2).collect();
        for bulbs in [vec![], few, many, whites.clone(), vec![0, 1, 2]] {
            r.ask(
                "light_up.check",
                json!({"size": size, "cells": cells, "bulbs": bulbs}),
            );
        }
        r.ask(
            "light_up.check",
            json!({"size": 3, "cells": cells, "bulbs": []}),
        );
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 2000, par * 4000, par * 9000] {
            r.ask("light_up.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn half_half(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("half_half.level", json!({"level": level}));
        let mk = |board: Value| json!({"size": lv["size"], "board": board, "givens": lv["givens"], "signs": lv["signs"]});
        r.ask("half_half.check", mk(lv["solution"].clone()));
        r.ask("half_half.check", mk(bent(&lv["solution"], json!(1))));
        r.ask("half_half.check", mk(lv["givens"].clone()));
        r.ask("half_half.check", mk(json!([0, 1])));
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("half_half.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn seeds(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("seeds.level", json!({"level": level}));
        let mk =
            |placed: Value| json!({"size": lv["size"], "regions": lv["regions"], "seeds": placed});
        r.ask("seeds.check", mk(lv["solution"].clone()));
        r.ask("seeds.check", mk(bent(&lv["solution"], json!(0))));
        r.ask("seeds.check", mk(json!([])));
        r.ask("seeds.check", mk(json!([0, 1, 2])));
        r.ask("seeds.check", mk(json!([9999])));
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("seeds.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn pipe_pairs(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("pipe_pairs.level", json!({"level": level}));
        let (size, dots, solution) = (
            lv["size"].clone(),
            lv["dots"].clone(),
            lv["solution"].clone(),
        );
        r.ask(
            "pipe_pairs.is_filled",
            json!({"size": size, "dots": dots, "paths": solution}),
        );
        let n = dots.as_array().unwrap().len();
        r.ask(
            "pipe_pairs.is_filled",
            json!({"size": size, "dots": dots, "paths": vec![vec![0u8; 0]; n]}),
        );
        let empty = json!(vec![vec![0u8; 0]; n]);
        let first = dots[0][0].as_u64().unwrap();
        let step = lv["solution"][0][1].clone();
        let pressed = r.ask(
            "pipe_pairs.press",
            json!({"size": size, "dots": dots, "pipes": empty, "active": null, "cell": first}),
        );
        let grown = r.ask(
            "pipe_pairs.press",
            json!({"size": size, "dots": dots, "pipes": pressed["pipes"], "active": 0, "cell": step}),
        );
        r.ask(
            "pipe_pairs.press",
            json!({"size": size, "dots": dots, "pipes": grown["pipes"], "active": 0, "cell": first}),
        );
        r.ask(
            "pipe_pairs.press",
            json!({"size": size, "dots": dots, "pipes": grown["pipes"], "active": null, "cell": step}),
        );
        r.ask(
            "pipe_pairs.drag",
            json!({"size": size, "dots": dots, "pipes": pressed["pipes"], "pair": 0, "cell": solution[0][2]}),
        );
        r.ask(
            "pipe_pairs.drag",
            json!({"size": size, "dots": dots, "pipes": pressed["pipes"], "pair": 99, "cell": 0}),
        );
        r.ask(
            "pipe_pairs.press",
            json!({"size": size, "dots": dots, "pipes": [], "active": null, "cell": 0}),
        );
    }
}

fn trail(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("trail.level", json!({"level": level}));
        let (size, numbers, walls, sol) = (
            lv["size"].clone(),
            lv["numbers"].clone(),
            lv["walls"].clone(),
            lv["solution"].clone(),
        );
        r.ask(
            "trail.is_solved",
            json!({"size": size, "numbers": numbers, "walls": walls, "line": sol}),
        );
        r.ask("trail.is_solved", json!({"size": size, "numbers": numbers, "walls": walls, "line": sol.as_array().unwrap()[..5]}));
        for upto in [0usize, 1, 2, 3, 6] {
            let line: Vec<Value> = sol.as_array().unwrap()[..upto].to_vec();
            for cell in [
                sol[upto].clone(),
                sol[(upto + 3) % 20].clone(),
                json!(0),
                sol[0].clone(),
            ] {
                r.ask("trail.step", json!({"size": size, "numbers": numbers, "walls": walls, "line": line, "cell": cell}));
            }
        }
        r.ask(
            "trail.step",
            json!({"size": size, "numbers": [0], "walls": [], "line": [], "cell": 0}),
        );
    }
}

fn nonogram(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("nonogram.level", json!({"level": level}));
        let mk = |grid: Value| json!({"rows": lv["rows"], "cols": lv["cols"], "grid": grid});
        r.ask("nonogram.check", mk(lv["picture"].clone()));
        let mut off = lv["picture"].clone();
        off[0][0] = json!(1 - off[0][0].as_i64().unwrap());
        r.ask("nonogram.check", mk(off));
        let n = lv["size"].as_u64().unwrap() as usize;
        r.ask("nonogram.check", mk(json!(vec![vec![-1; n]; n])));
        r.ask("nonogram.check", mk(json!(vec![vec![0; n]; n])));
        r.ask("nonogram.check", mk(json!([[1]])));
    }
}

fn bridges(r: &mut Rec) {
    for (seed, size, islands, max_b) in [
        (1u64, 6, 8, 2),
        (2, 8, 14, 2),
        (3, 9, 20, 1),
        (u64::MAX, 7, 10, 2),
    ] {
        let b = r.ask(
            "bridges.make",
            json!({"seed": seed, "size": size, "islands": islands, "max_bridges": max_b}),
        );
        let mk = |bridges: Value| json!({"islands": b["islands"], "edges": b["edges"], "crosses": b["crosses"], "bridges": bridges});
        r.ask("bridges.check", mk(b["solution"].clone()));
        r.ask("bridges.check", mk(bent(&b["solution"], json!(2))));
        let links = b["edges"].as_array().unwrap().len();
        r.ask("bridges.check", mk(json!(vec![0; links])));
        r.ask("bridges.check", mk(json!([1])));
        for link in [0, 1, links - 1] {
            r.ask(
                "bridges.toggle",
                json!({"crosses": b["crosses"], "bridges": b["solution"], "link": link}),
            );
            r.ask(
                "bridges.toggle",
                json!({"crosses": b["crosses"], "bridges": vec![0; links], "link": link}),
            );
        }
        r.ask(
            "bridges.toggle",
            json!({"crosses": b["crosses"], "bridges": b["solution"], "link": 999}),
        );
    }
    r.ask(
        "bridges.make",
        json!({"seed": 1, "size": 99, "islands": 14, "max_bridges": 2}),
    );
}

fn cage_maths(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("cage_maths.level", json!({"level": level}));
        let mk = |grid: Value| json!({"size": lv["size"], "cages": lv["cages"], "grid": grid});
        r.ask("cage_maths.check", mk(lv["solution"].clone()));
        r.ask("cage_maths.check", mk(bent(&lv["solution"], json!(1))));
        let n = lv["size"].as_u64().unwrap() as usize;
        r.ask("cage_maths.check", mk(json!(vec![0; n * n])));
        r.ask("cage_maths.check", mk(json!([1, 2])));
    }
}

fn safe_sweep(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("safe_sweep.level", json!({"level": level}));
        let (rows, cols, mines, start) = (
            lv["rows"].clone(),
            lv["cols"].clone(),
            lv["mines"].clone(),
            lv["start"].clone(),
        );
        let first = r.ask(
            "safe_sweep.open",
            json!({"rows": rows, "cols": cols, "mines": mines, "opened": [], "cell": start}),
        );
        for cell in [0, 1, 7, 20, 30] {
            r.ask(
                "safe_sweep.open",
                json!({"rows": rows, "cols": cols, "mines": mines, "opened": first, "cell": cell}),
            );
        }
        r.ask(
            "safe_sweep.open",
            json!({"rows": rows, "cols": cols, "mines": mines, "opened": [], "cell": 9999}),
        );
    }
}

fn sudoku(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("sudoku.level", json!({"level": level}));
        let mk = |grid: Value| json!({"size": lv["size"], "box_rows": lv["box_rows"], "box_cols": lv["box_cols"], "givens": lv["givens"], "grid": grid});
        r.ask("sudoku.check", mk(lv["solution"].clone()));
        r.ask("sudoku.check", mk(bent(&lv["solution"], json!(9))));
        r.ask("sudoku.check", mk(lv["givens"].clone()));
        r.ask("sudoku.check", mk(json!([1])));
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("sudoku.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn nut_sort(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("nut_sort.level", json!({"level": level}));
        let (bolts, capacity) = (lv["bolts"].clone(), lv["capacity"].clone());
        let last = bolts.as_array().unwrap().len() - 1;
        for (a, b) in [(0, 1), (1, 0), (0, last), (last, 0), (1, 1), (0, 99)] {
            r.ask(
                "nut_sort.move",
                json!({"bolts": bolts, "capacity": capacity, "from": a, "to": b}),
            );
        }
        r.ask(
            "nut_sort.is_sorted",
            json!({"bolts": bolts, "capacity": capacity}),
        );
        let par = lv["par"].as_u64().unwrap();
        for moves in [par, par + 3, par * 2, par * 4] {
            r.ask("nut_sort.stars", json!({"par": par, "moves": moves}));
        }
    }
}

fn arrow_escape(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("arrow_escape.level", json!({"level": level}));
        let puzzle = lv["puzzle"].clone();
        let state = r.ask("arrow_escape.start", json!({"puzzle": puzzle}));
        let order = puzzle["order"].as_array().unwrap();
        // the first arrow to leave, a blocked tap (an arrow that waits), then the rest of the order
        let waiting = puzzle["arrows"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .find(|(k, a)| **a != json!(-1) && !order[..1].contains(&json!(k)));
        let mut now = state;
        if let Some((k, _)) = waiting {
            let moved = r.ask(
                "arrow_escape.move",
                json!({"puzzle": puzzle, "state": now, "move": {"tap": k}}),
            );
            now = moved["state"].clone();
        }
        for cell in order {
            let moved = r.ask(
                "arrow_escape.move",
                json!({"puzzle": puzzle, "state": now, "move": {"tap": cell}}),
            );
            now = moved["state"].clone();
        }
        r.ask(
            "arrow_escape.move",
            json!({"puzzle": puzzle, "state": now, "move": {"tap": 0}}),
        );
        r.ask(
            "arrow_escape.result",
            json!({"puzzle": puzzle, "state": now}),
        );
        r.ask("arrow_escape.view", json!({"puzzle": puzzle, "state": now}));
        for mistakes in 0..5 {
            r.ask("arrow_escape.stars", json!({"mistakes": mistakes}));
        }
    }
    r.ask("arrow_escape.stars", json!({}));
}

fn block_fill(r: &mut Rec) {
    r.ask("block_fill.pieces", json!({}));
    for seed in [1u64, 7, 123456] {
        let game = r.ask("block_fill.new_game", json!({"seed": seed}));
        for (hand, cell) in [(0, 0), (1, 20), (2, 40), (0, 63), (3, 0), (0, 99)] {
            r.ask(
                "block_fill.place",
                json!({"state": game, "hand_index": hand, "cell": cell}),
            );
        }
        r.ask("block_fill.game_over", json!({"state": game}));
    }
}

/// The games with a grid to fill or mark and a `check` of it, `stars` by seconds.
fn grids(r: &mut Rec) {
    let stars = |r: &mut Rec, game: &str, lv: &Value| {
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask(&format!("{game}.stars"), json!({"par_s": par, "ms": ms}));
        }
    };
    for level in SAMPLE {
        let lv = r.ask("kakuro.level", json!({"level": level}));
        let mk = |grid: Value| json!({"rows": lv["rows"], "cols": lv["cols"], "cells": lv["cells"], "givens": lv["givens"], "grid": grid});
        r.ask("kakuro.check", mk(lv["solution"].clone()));
        r.ask("kakuro.check", mk(lv["givens"].clone()));
        r.ask("kakuro.check", mk(bent(&lv["solution"], json!(9))));
        stars(r, "kakuro", &lv);

        let lv = r.ask("dominoes.level", json!({"level": level}));
        let mk = |placed: Value| json!({"rows": lv["rows"], "cols": lv["cols"], "numbers": lv["numbers"], "max_pip": lv["max_pip"], "placed": placed});
        r.ask("dominoes.check", mk(lv["solution"].clone()));
        r.ask("dominoes.check", mk(json!([])));
        r.ask("dominoes.check", mk(json!([[0, 1]])));
        r.ask("dominoes.check", mk(json!([[0, 2]])));
        stars(r, "dominoes", &lv);

        let lv = r.ask("futoshiki.level", json!({"level": level}));
        let mk = |grid: Value| json!({"size": lv["size"], "givens": lv["givens"], "right": lv["right"], "down": lv["down"], "grid": grid});
        r.ask("futoshiki.check", mk(lv["solution"].clone()));
        r.ask("futoshiki.check", mk(lv["givens"].clone()));
        r.ask("futoshiki.check", mk(bent(&lv["solution"], json!(9))));
        stars(r, "futoshiki", &lv);

        let lv = r.ask("skyscrapers.level", json!({"level": level}));
        let mk = |grid: Value| json!({"size": lv["size"], "top": lv["top"], "bottom": lv["bottom"], "left": lv["left"], "right": lv["right"], "givens": lv["givens"], "grid": grid});
        r.ask("skyscrapers.check", mk(lv["solution"].clone()));
        r.ask("skyscrapers.check", mk(lv["givens"].clone()));
        r.ask("skyscrapers.check", mk(bent(&lv["solution"], json!(1))));
        stars(r, "skyscrapers", &lv);

        let lv = r.ask("hitori.level", json!({"level": level}));
        let mk =
            |shaded: Value| json!({"size": lv["size"], "numbers": lv["numbers"], "shaded": shaded});
        r.ask("hitori.check", mk(lv["solution"].clone()));
        r.ask("hitori.check", mk(json!([])));
        r.ask("hitori.check", mk(json!([0, 1])));
        stars(r, "hitori", &lv);

        let lv = r.ask("rectangles.level", json!({"level": level}));
        let mk =
            |rects: Value| json!({"size": lv["size"], "numbers": lv["numbers"], "rects": rects});
        r.ask("rectangles.check", mk(lv["solution"].clone()));
        r.ask("rectangles.check", mk(json!([])));
        r.ask(
            "rectangles.check",
            mk(bent(
                &lv["solution"],
                json!({"row": 0, "col": 0, "height": 1, "width": 1}),
            )),
        );
        stars(r, "rectangles", &lv);

        let lv = r.ask("tents.level", json!({"level": level}));
        let mk = |tents: Value| json!({"size": lv["size"], "trees": lv["trees"], "row_counts": lv["row_counts"], "col_counts": lv["col_counts"], "tents": tents});
        r.ask("tents.check", mk(lv["solution"].clone()));
        r.ask("tents.check", mk(json!([])));
        r.ask("tents.check", mk(json!([0, 1, 2])));
        stars(r, "tents", &lv);

        let lv = r.ask("mosaic.level", json!({"level": level}));
        let mk = |grid: Value| json!({"size": lv["size"], "clues": lv["clues"], "grid": grid});
        r.ask("mosaic.check", mk(lv["solution"].clone()));
        r.ask("mosaic.check", mk(bent(&lv["solution"], json!(2))));
        let n = lv["size"].as_u64().unwrap() as usize;
        r.ask("mosaic.check", mk(json!(vec![0; n * n])));
        stars(r, "mosaic", &lv);
    }
}

fn unjam(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("unjam.level", json!({"level": level}));
        let (size, vehicles, walls, start) = (
            lv["size"].clone(),
            lv["vehicles"].clone(),
            lv["walls"].clone(),
            lv["start"].clone(),
        );
        let board =
            |pos: &Value| json!({"size": size, "vehicles": vehicles, "walls": walls, "pos": pos});
        let solved = r.ask("unjam.solve", board(&start));
        r.ask(
            "unjam.solve",
            json!({"size": size, "vehicles": vehicles, "walls": walls, "pos": start}),
        );
        let n = vehicles.as_array().unwrap().len();
        for v in [0, 1, n / 2, n - 1] {
            let mut args = board(&start);
            args["vehicle"] = json!(v);
            r.ask("unjam.range", args.clone());
            for to in [0, 1, 3, 5] {
                args["to"] = json!(to);
                r.ask("unjam.slide", args.clone());
            }
        }
        let slides = if solved.is_array() {
            solved.clone()
        } else {
            lv["solution"].clone()
        };
        let log: String = slides
            .as_array()
            .map(|s| {
                s.iter()
                    .map(|m| format!("{}{}", (b'a' + m[0].as_u64().unwrap() as u8) as char, m[1]))
                    .collect::<String>()
            })
            .unwrap_or_default();
        for log in [log.as_str(), "", "a1", "zz", "a1-", "a1*"] {
            r.ask("unjam.replay", json!({"size": size, "vehicles": vehicles, "walls": walls, "start": start, "log": log}));
        }
        let optimal = lv["optimal"].as_u64().unwrap();
        for moves in [optimal, optimal + 2, optimal * 2, optimal * 4] {
            r.ask("unjam.stars", json!({"optimal": optimal, "moves": moves}));
        }
    }
}

fn waterworks(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("waterworks.level", json!({"level": level}));
        let n = lv["tiles"].as_array().unwrap().len();
        let turns = json!(vec![0; n]);
        r.ask(
            "waterworks.check",
            json!({"size": lv["size"], "tiles": lv["tiles"], "turns": turns}),
        );
        r.ask("waterworks.hint", json!({"size": lv["size"], "tiles": lv["tiles"], "turns": turns, "built": lv["built"], "route": lv["route"]}));
        let right: Vec<Value> = (0..n)
            .map(|k| {
                let (tile, built) = (
                    lv["tiles"][k].as_u64().unwrap(),
                    lv["built"][k].as_u64().unwrap(),
                );
                let turn = (0..4u64).find(|&q| {
                    let rot =
                        |mask: u64, q: u64| (0..q).fold(mask, |m, _| ((m << 1) | (m >> 3)) & 15);
                    rot(tile, q) == built
                });
                json!(turn.unwrap_or(0))
            })
            .collect();
        r.ask(
            "waterworks.check",
            json!({"size": lv["size"], "tiles": lv["tiles"], "turns": right}),
        );
        r.ask("waterworks.hint", json!({"size": lv["size"], "tiles": lv["tiles"], "turns": right, "built": lv["built"], "route": lv["route"]}));
        r.ask(
            "waterworks.check",
            json!({"size": lv["size"], "tiles": [1], "turns": [0]}),
        );
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("waterworks.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn sprint_2048(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("sprint_2048.level", json!({"level": level}));
        let (size, seed, four) = (
            lv["size"].clone(),
            lv["seed"].clone(),
            lv["four_pct"].clone(),
        );
        let mut state = r.ask(
            "sprint_2048.new_game",
            json!({"size": size, "seed": seed, "four_pct": four}),
        );
        for dir in lv["solution"].as_array().unwrap().iter().take(25) {
            let name = ["up", "down", "left", "right"][dir.as_u64().unwrap() as usize];
            let played = r.ask(
                "sprint_2048.play",
                json!({"size": size, "seed": seed, "four_pct": four, "state": state, "dir": name}),
            );
            if played["state"].is_object() {
                state = played["state"].clone();
            }
        }
        r.ask("sprint_2048.play", json!({"size": size, "seed": seed, "four_pct": four, "state": state, "dir": "sideways"}));
        let par = lv["par"].as_u64().unwrap();
        for moves in [par, par + 5, par * 2, par * 4] {
            r.ask("sprint_2048.stars", json!({"par": par, "moves": moves}));
        }
    }
}

fn make_24(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("make_24.level", json!({"level": level}));
        for p in lv["puzzles"].as_array().unwrap() {
            let rules = json!({"numbers": p["numbers"], "target": lv["target"], "ops": lv["ops"], "fractions": lv["fractions"]});
            r.ask("make_24.solve", rules.clone());
            let mut args = rules.clone();
            for answer in [p["answer"].clone(), json!("1+1"), json!(""), json!("(")] {
                args["answer"] = answer;
                r.ask("make_24.check", args.clone());
            }
        }
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("make_24.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn code_breaker(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("code_breaker.level", json!({"level": level}));
        let rules =
            json!({"length": lv["length"], "symbols": lv["symbols"], "repeats": lv["repeats"]});
        let mut guesses = vec![lv["secret"].clone()];
        let mut shifted = lv["secret"].as_array().unwrap().clone();
        shifted.rotate_left(1);
        guesses.push(json!(shifted));
        guesses.push(bent(&lv["secret"], json!(0)));
        guesses.push(json!([0, 0]));
        let mut clues = vec![];
        for guess in &guesses {
            let mut args = rules.clone();
            args["secret"] = lv["secret"].clone();
            args["guess"] = guess.clone();
            clues.push(r.ask("code_breaker.clue", args));
        }
        let ok: Vec<(Value, Value)> = guesses
            .iter()
            .zip(&clues)
            .filter(|(_, c)| c.is_array())
            .map(|(g, c)| (g.clone(), c.clone()))
            .collect();
        let mut args = rules.clone();
        args["guesses"] = json!(ok.iter().map(|p| p.0.clone()).collect::<Vec<_>>());
        args["clues"] = json!(ok.iter().map(|p| p.1.clone()).collect::<Vec<_>>());
        r.ask("code_breaker.codes_left", args);
        let par = lv["par"].as_u64().unwrap();
        for g in [1, par, par + 2, par * 2] {
            r.ask("code_breaker.stars", json!({"par": par, "guesses": g}));
        }
    }
}

fn mini_golf(r: &mut Rec) {
    for seed in [1u64, 3, 8, 21] {
        for many in [false, true] {
            let made = r.ask("mini_golf.make", json!({"seed": seed, "many": many}));
            if made.is_object() {
                let hole = &made["hole"];
                r.ask("mini_golf.shot", json!({"hole": hole, "ball": hole["tee"], "angle": made["ace"]["angle"], "power": made["ace"]["power"]}));
                r.ask(
                    "mini_golf.shot",
                    json!({"hole": hole, "ball": hole["tee"], "angle": 12.5, "power": 0.4}),
                );
            }
        }
    }
    for level in SAMPLE {
        let lv = r.ask("mini_golf.level", json!({"level": level}));
        let hole = &lv["hole"];
        for (angle, power) in [
            (0.0, 0.5),
            (90.0, 0.9),
            (
                lv["ace"]["angle"].as_f64().unwrap(),
                lv["ace"]["power"].as_f64().unwrap(),
            ),
            (181.5, 0.07),
            (359.9, 1.0),
        ] {
            r.ask(
                "mini_golf.shot",
                json!({"hole": hole, "ball": hole["tee"], "angle": angle, "power": power}),
            );
        }
        r.ask(
            "mini_golf.shot",
            json!({"hole": hole, "ball": {"x": 500.0, "y": 0.5}, "angle": 1.5, "power": 0.5}),
        );
        let par = lv["par"].as_u64().unwrap();
        for shots in [1, par, par + 1, par + 3] {
            for sunk in [true, false] {
                r.ask(
                    "mini_golf.outcome",
                    json!({"shots": shots, "par": par, "sunk": sunk}),
                );
            }
            r.ask("mini_golf.stars", json!({"par": par, "shots": shots}));
        }
    }
}

fn light_toggle(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("light_toggle.level", json!({"level": level}));
        let puzzle = lv["puzzle"].clone();
        let mut now = r.ask("light_toggle.start", json!({"puzzle": puzzle}));
        let solution = puzzle["solution"].as_array().unwrap();
        // a wrong tap, taken back, the board started over, then the way out
        for mv in [
            json!({"tap": solution[0]}),
            json!({"type": "undo"}),
            json!({"type": "restart"}),
        ] {
            let moved = r.ask(
                "light_toggle.move",
                json!({"puzzle": puzzle, "state": now, "move": mv}),
            );
            now = moved["state"].clone();
        }
        r.ask(
            "light_toggle.move",
            json!({"puzzle": puzzle, "state": now, "move": {"type": "undo"}}),
        );
        for cell in solution {
            let moved = r.ask(
                "light_toggle.move",
                json!({"puzzle": puzzle, "state": now, "move": {"tap": cell}}),
            );
            now = moved["state"].clone();
        }
        r.ask(
            "light_toggle.result",
            json!({"puzzle": puzzle, "state": now}),
        );
        r.ask(
            "light_toggle.move",
            json!({"puzzle": puzzle, "state": now, "move": {"tap": 0}}),
        );
        let par = puzzle["par"].as_u64().unwrap();
        for taps in [par, par + 2, par * 2, par * 3] {
            r.ask("light_toggle.stars", json!({"par": par, "taps": taps}));
        }
    }
}

fn mirrors(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("mirrors.level", json!({"level": level}));
        let puzzle = lv["puzzle"].clone();
        for tilts in [&puzzle["start"], &puzzle["solution"]] {
            r.ask("mirrors.beam", json!({"puzzle": puzzle, "tilts": tilts}));
        }
        r.ask("mirrors.beam", json!({"puzzle": puzzle, "tilts": [2]}));
        let mut now = r.ask("mirrors.start", json!({"puzzle": puzzle}));
        // the mirrors that differ from the way in `solution`, turned one by one
        let (start, solution) = (
            puzzle["start"].as_array().unwrap(),
            puzzle["solution"].as_array().unwrap(),
        );
        for (i, cell) in puzzle["mirrors"].as_array().unwrap().iter().enumerate() {
            if start[i] != solution[i] {
                let moved = r.ask(
                    "mirrors.move",
                    json!({"puzzle": puzzle, "state": now, "move": {"turn": cell}}),
                );
                now = moved["state"].clone();
            }
        }
        r.ask("mirrors.result", json!({"puzzle": puzzle, "state": now}));
        r.ask(
            "mirrors.move",
            json!({"puzzle": puzzle, "state": now, "move": {"turn": 0}}),
        );
        let par = lv["par"].as_u64().unwrap();
        for taps in [par, par + 2, par * 2, par * 3] {
            r.ask("mirrors.stars", json!({"par": par, "taps": taps}));
        }
    }
}

fn shape_fit(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("shape_fit.level", json!({"level": level}));
        let puzzle = lv["puzzle"].clone();
        let pieces = puzzle["pieces"].as_array().unwrap();
        for turns in 0..5 {
            r.ask(
                "shape_fit.turned",
                json!({"piece": pieces[0], "turns": turns}),
            );
        }
        let mut now = r.ask("shape_fit.start", json!({"puzzle": puzzle}));
        // a piece that doesn't fit, one laid and lifted, then every piece where the cut put it
        r.ask(
            "shape_fit.move",
            json!({"puzzle": puzzle, "state": now, "move": {"place": 0, "turns": 1, "at": 0}}),
        );
        for (i, put) in puzzle["solution"].as_array().unwrap().iter().enumerate() {
            let mv = json!({"place": i, "turns": put["turns"], "at": put["at"]});
            let moved = r.ask(
                "shape_fit.move",
                json!({"puzzle": puzzle, "state": now, "move": mv}),
            );
            now = moved["state"].clone();
            if i == 0 {
                let lifted = r.ask(
                    "shape_fit.move",
                    json!({"puzzle": puzzle, "state": now, "move": {"lift": 0}}),
                );
                let again = r.ask(
                    "shape_fit.move",
                    json!({"puzzle": puzzle, "state": lifted["state"], "move": mv}),
                );
                now = again["state"].clone();
            }
        }
        r.ask("shape_fit.result", json!({"puzzle": puzzle, "state": now}));
        let par = lv["par_s"].as_u64().unwrap();
        for ms in [1000, par * 1000, par * 3000, par * 9000] {
            r.ask("shape_fit.stars", json!({"par_s": par, "ms": ms}));
        }
    }
}

fn brick_jam(r: &mut Rec) {
    for level in SAMPLE {
        let lv = r.ask("brick_jam.level", json!({"level": level}));
        let board = |out: u64| json!({"rows": lv["rows"], "cols": lv["cols"], "gates": lv["gates"], "ice": lv["ice"], "bricks": lv["bricks"], "out": out});
        let n = lv["bricks"].as_array().unwrap().len();
        for k in [0, 1, n - 1, n + 4] {
            let mut args = board(0);
            args["brick"] = json!(k);
            r.ask("brick_jam.reach", args);
        }
        for step in lv["solution"].as_array().unwrap().iter().take(6) {
            let mut args = board(0);
            args["move"] = step.clone();
            r.ask("brick_jam.slide", args);
        }
        let par = lv["par"].as_u64().unwrap();
        for moves in [par, par + 2, par * 2, par * 3] {
            r.ask("brick_jam.stars", json!({"par": par, "moves": moves}));
        }
    }
}

fn snapshot_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mossgrid_snapshot.json")
}

#[test]
fn mossgrids_answers_are_byte_for_byte_what_they_were() {
    let mut rec = Rec {
        calls: vec![],
        errors: Default::default(),
    };
    plan(&mut rec);
    assert!(rec.calls.len() > 5000, "{} calls", rec.calls.len());
    if std::env::var("MOSSGRID_RECORD").is_ok() {
        eprintln!("errors by call: {:?}", rec.errors);
        std::fs::write(snapshot_path(), serde_json::to_string(&rec.calls).unwrap()).unwrap();
        return;
    }
    let text = std::fs::read_to_string(snapshot_path())
        .expect("tests/fixtures/mossgrid_snapshot.json (record it with MOSSGRID_RECORD=1)");
    let recorded: Vec<Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(recorded.len(), rec.calls.len(), "the number of calls made");
    let wrong: Vec<String> = recorded
        .iter()
        .zip(&rec.calls)
        .filter(|(was, now)| was != now)
        .map(|(was, _)| was[0].as_str().unwrap().chars().take(160).collect())
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of Mossgrid's answers changed, the first: {}",
        wrong.len(),
        wrong[0]
    );
}

/// The six games Mossgrid plays by La Promo's rules since 0.5.0 (and four of 0.4.0's): their `level`, `daily`
/// and `stars` (the contract's own calls are tested against La Promo's Python in `tests/contract/`).
fn levelled_games(r: &mut Rec) {
    for game in [
        "lone_tile",
        "triples",
        "missing_piece",
        "what_comes_next",
        "equation",
        "trace",
    ] {
        for level in 1..=50 {
            r.ask(&format!("{game}.level"), json!({"level": level}));
        }
        r.ask(&format!("{game}.level"), json!({"level": 0}));
        r.ask(&format!("{game}.level"), json!({"level": 51}));
        for day in 0..30u32 {
            r.ask(
                &format!("{game}.daily"),
                json!({"day": day, "like": 1 + (day * 7) % 50}),
            );
        }
        r.ask(&format!("{game}.daily"), json!({"day": 5, "like": 51}));
    }
    for n in [0, 1, 2, 3, 40] {
        r.ask("lone_tile.stars", json!({"misses": n}));
        r.ask("trace.stars", json!({"lost": n}));
    }
    for (wrong, hints) in [(0, 0), (1, 0), (0, 1), (1, 1), (4, 4)] {
        r.ask("triples.stars", json!({"wrong": wrong, "hints": hints}));
    }
    for (of, right) in [(3, 3), (3, 2), (8, 8), (8, 7), (8, 6), (10, 2)] {
        r.ask(
            "missing_piece.stars",
            json!({"puzzles": of, "right": right}),
        );
        r.ask(
            "what_comes_next.stars",
            json!({"rounds": of, "right": right}),
        );
    }
    for (tries, max_tries, hints) in [
        (1, 6, 0),
        (3, 6, 0),
        (4, 6, 0),
        (6, 6, 0),
        (4, 8, 0),
        (5, 8, 0),
        (2, 6, 2),
    ] {
        r.ask(
            "equation.stars",
            json!({"tries": tries, "max_tries": max_tries, "hints": hints}),
        );
    }
}

/// Slitherlink, Nurikabe and Fillomino: `level`, `daily`, `check`, `solve` and `stars`.
fn new_logic(r: &mut Rec) {
    for game in ["slitherlink", "nurikabe", "fillomino"] {
        for level in 1..=50 {
            r.ask(&format!("{game}.level"), json!({"level": level}));
        }
        r.ask(&format!("{game}.level"), json!({"level": 0}));
        r.ask(&format!("{game}.level"), json!({"level": 51}));
        for day in 0..30u32 {
            r.ask(
                &format!("{game}.daily"),
                json!({"day": day, "like": 1 + (day * 7) % 50}),
            );
        }
        for level in SAMPLE {
            let lv = r.ask(&format!("{game}.level"), json!({"level": level}));
            let (n, solution) = (lv["size"].clone(), lv["solution"].clone());
            let cells = lv["size"].as_u64().unwrap() as usize;
            let (key, given) = match game {
                "fillomino" => ("givens", lv["givens"].clone()),
                _ => ("clues", lv["clues"].clone()),
            };
            let (drawn, empty) = match game {
                "slitherlink" => ("lines", json!([])),
                "nurikabe" => ("shaded", json!([])),
                _ => ("grid", json!(vec![0; cells * cells])),
            };
            let mk = |what: Value| json!({"size": n, key: given, drawn: what});
            r.ask(&format!("{game}.check"), mk(solution.clone()));
            r.ask(&format!("{game}.check"), mk(empty));
            let wrong = match game {
                "fillomino" => bent(&solution, json!(1)),
                _ => bent(&solution, json!(0)),
            };
            r.ask(&format!("{game}.check"), mk(wrong));
            r.ask(&format!("{game}.solve"), json!({"size": n, key: given}));
            let par = lv["par_s"].as_u64().unwrap();
            for ms in [1000, par * 1000, par * 3000, par * 9000] {
                r.ask(&format!("{game}.stars"), json!({"par_s": par, "ms": ms}));
            }
        }
        r.ask(&format!("{game}.check"), json!({"size": 3}));
        r.ask(&format!("{game}.solve"), json!({"size": 99}));
    }
}

/// `trace.judge`: strokes on a few levels' paths, from either end, partial, with a hazard, off the path.
fn trace_judge(r: &mut Rec) {
    for level in [1u32, 20, 40, 50] {
        let lv = r.ask("trace.level", json!({"level": level}));
        let puzzle = json!({"direction": lv["puzzle"]["direction"]});
        let state = r.ask("trace.start", json!({"puzzle": lv["puzzle"]}));
        let served = r.ask(
            "trace.view",
            json!({"puzzle": lv["puzzle"], "state": state}),
        )["round"]
            .clone();
        let path = served["path"].as_array().unwrap().clone();
        let mut back = path.clone();
        back.reverse();
        let hazard = served["hazards"].as_array().unwrap().first().cloned();
        let mut strokes = vec![
            path.clone(),
            back,
            path[..2].to_vec(),
            vec![path[1].clone()],
            vec![path[0].clone(), path[path.len() - 1].clone()],
            path.iter().cloned().chain([path[0].clone()]).collect(),
            vec![],
        ];
        strokes.extend(hazard.map(|h| vec![path[0].clone(), h]));
        for trail in strokes {
            r.ask(
                "trace.judge",
                json!({"puzzle": puzzle, "round": served, "trail": trail}),
            );
        }
        r.ask(
            "trace.judge",
            json!({"puzzle": {"direction": "order"}, "round": served, "trail": path}),
        );
        r.ask(
            "trace.judge",
            json!({"puzzle": {"direction": "reverse"}, "round": served, "trail": path}),
        );
    }
    r.ask(
        "trace.judge",
        json!({"puzzle": {"direction": "sideways"}, "round": {}, "trail": []}),
    );
}
