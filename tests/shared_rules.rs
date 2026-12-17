//! The games Mossgrid and La Promo both have must follow La Promo's rules. Mossgrid's own calls (`level`,
//! `check`, `pour`, `press`, `hint`, `play`, `open`…) either run the very functions the contract's calls run
//! (La Promo's parity fixtures prove those, `tests/contract/`), or have a judging path of their own. Each test
//! here plays Mossgrid's 50 levels both ways, through Mossgrid's call and through the contract's call on the
//! same board as a puzzle, and wants the same verdicts (right, wrong, solved, refused). `STATUS.md` lists, game by
//! game, which calls share their code and which are tested here.

use game_engine::{LEVELS, call};
use serde_json::{Value, json};

fn ask(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    answer
        .get("ok")
        .cloned()
        .unwrap_or_else(|| panic!("{fn_name}: {answer}"))
}

fn levels(game: &str) -> Vec<Value> {
    (1..=LEVELS)
        .map(|level| ask(&format!("{game}.level"), json!({"level": level})))
        .collect()
}

fn numbers(v: &Value) -> Vec<usize> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect()
}

/// A contract move: `{state, answer, finished}`, or `{error: {code, …}}` when the rules refuse it.
fn moved(game: &str, puzzle: &Value, state: &Value, mv: Value) -> Value {
    ask(
        &format!("{game}.move"),
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": 0}),
    )
}

fn refused(v: &Value) -> Option<String> {
    v.get("error")
        .map(|e| e["code"].as_str().unwrap().to_string())
}

// ---------------------------------------------------------------- Tube Sort, Light Up, Cedars, Cage Maths, Bridges

#[test]
fn tube_sort_pours_are_judged_as_the_contract_judges_them() {
    for (k, l) in levels("tube_sort").iter().enumerate() {
        let tubes = &l["tubes"];
        let colors = tubes
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|t| numbers(t))
            .max()
            .unwrap()
            + 1;
        let solution = ask(
            "tube_sort.solve",
            json!({"tubes": tubes, "budget": 200_000}),
        )["solution"]
            .clone();
        let day = json!({"levels": [{"colors": colors, "fast_s": 30, "tubes": tubes, "solution": solution}]});
        let state = ask("tube_sort.start", json!({"puzzle": day}));
        let all = solution.as_array().unwrap();
        for (pours, sorted) in [(all.clone(), true), (all[..all.len() - 1].to_vec(), false)] {
            let replay = ask("tube_sort.replay", json!({"tubes": tubes, "pours": pours}));
            let theirs = moved(
                "tube_sort",
                &day,
                &state,
                json!({"level": 0, "pours": pours}),
            );
            assert!(
                replay["bad"].is_null(),
                "level {}: the solver's pours are legal",
                k + 1
            );
            assert_eq!(replay["sorted"], sorted, "level {}", k + 1);
            assert_eq!(
                refused(&theirs),
                (!sorted).then(|| "not_sorted".to_string()),
                "level {}",
                k + 1
            );
        }
        // a pour of a tube onto itself is refused by both, as the first pour
        let bad = vec![json!([0, 0])];
        let replay = ask("tube_sort.replay", json!({"tubes": tubes, "pours": bad}));
        let theirs = moved("tube_sort", &day, &state, json!({"level": 0, "pours": bad}));
        assert_eq!(
            (replay["bad"].clone(), refused(&theirs)),
            (json!(0), Some("bad_pour".into())),
            "level {}",
            k + 1
        );
    }
}

#[test]
fn light_up_bulbs_are_judged_as_the_contract_judges_them() {
    for (k, l) in levels("light_up").iter().enumerate() {
        let (size, cells) = (&l["size"], &l["cells"]);
        let found = ask(
            "light_up.solve",
            json!({"puzzle": {"size": size, "cells": cells, "solution": []}}),
        );
        let solution = numbers(&found["solution"]);
        let puzzle = json!({"size": size, "cells": cells, "solution": solution});
        let mut boards = vec![
            (solution.clone(), true),
            (solution[1..].to_vec(), false),
            (vec![], false),
        ];
        // a bulb more, on a white cell the solution leaves dark or lit
        let white = (0..cells.as_array().unwrap().len())
            .find(|&c| cells[c] == -1 && !solution.contains(&c));
        if let Some(extra) = white {
            boards.push((solution.iter().copied().chain([extra]).collect(), false));
        }
        for (bulbs, solved) in boards {
            let mine = ask(
                "light_up.check",
                json!({"size": size, "cells": cells, "bulbs": bulbs}),
            );
            let theirs = ask(
                "light_up.check",
                json!({"puzzle": puzzle, "answers": bulbs}),
            );
            assert_eq!(
                mine["solved"],
                solved,
                "level {}: Mossgrid, bulbs {bulbs:?}",
                k + 1
            );
            assert_eq!(
                theirs["solved"],
                solved,
                "level {}: contract, bulbs {bulbs:?}",
                k + 1
            );
            assert_eq!(mine["clashes"], theirs["clashes"], "level {}", k + 1);
        }
    }
}

#[test]
fn cedars_cage_maths_and_bridges_are_judged_as_the_contract_judges_them() {
    for (k, l) in levels("seeds").iter().enumerate() {
        let day = json!({"size": l["size"], "regions": l["regions"], "given": l["given"], "shape": "simple", "fast_s": 30,
                         "auto_mark": "off", "solution": l["solution"], "unique": true, "clash_cap": 100});
        // the given seeds are planted from the start in both (a player's list holds them too)
        let (all, given) = (numbers(&l["solution"]), numbers(&l["given"]));
        let own = all.iter().position(|c| !given.contains(c)).unwrap();
        let mut missing = all.clone();
        missing.remove(own);
        let mut moved_off = all.clone();
        moved_off[own] = (moved_off[own] + 1) % (all.len() * all.len());
        for (seeds, solved) in [(all.clone(), true), (missing, false), (moved_off, false)] {
            let mine = ask(
                "seeds.check",
                json!({"size": l["size"], "regions": l["regions"], "seeds": seeds}),
            );
            let theirs = ask("crowns.check", json!({"puzzle": day, "answers": seeds}));
            assert_eq!(
                (mine["solved"].clone(), theirs["solved"].clone()),
                (json!(solved), json!(solved)),
                "seeds level {}",
                k + 1
            );
        }
    }
    for (k, l) in levels("cage_maths").iter().enumerate() {
        let day = json!({"size": l["size"], "cages": l["cages"], "solution": l["solution"], "unique": true});
        let solution = numbers(&l["solution"]);
        let mut wrong = solution.clone();
        wrong.swap(0, 1);
        let mut gap = solution.clone();
        gap[0] = 0;
        for (grid, solved) in [(solution.clone(), true), (wrong, false), (gap, false)] {
            let mine = ask(
                "cage_maths.check",
                json!({"size": l["size"], "cages": l["cages"], "grid": grid}),
            );
            let theirs = ask("cage_maths.check", json!({"puzzle": day, "answers": grid}));
            assert_eq!(
                (mine["solved"].clone(), theirs["solved"].clone()),
                (json!(solved), json!(solved)),
                "cage maths level {}",
                k + 1
            );
        }
    }
    for (k, l) in levels("bridges").iter().enumerate() {
        let day = json!({"size": l["size"], "islands": l["islands"], "edges": l["edges"], "crosses": l["crosses"],
                         "solution": l["solution"], "unique": true, "max_bridges": 2});
        let solution = numbers(&l["solution"]);
        let mut short = solution.clone();
        let at = solution.iter().position(|&b| b > 0).unwrap();
        short[at] -= 1;
        for (built, solved) in [
            (solution.clone(), true),
            (short, false),
            (vec![0; solution.len()], false),
        ] {
            let mine = ask(
                "bridges.check",
                json!({"islands": l["islands"], "edges": l["edges"], "crosses": l["crosses"], "bridges": built}),
            );
            let theirs = ask("bridges.check", json!({"puzzle": day, "answers": built}));
            assert_eq!(
                (mine["solved"].clone(), theirs["solved"].clone()),
                (json!(solved), json!(solved)),
                "bridges level {}",
                k + 1
            );
            assert_eq!(mine["legal"], theirs["legal"], "bridges level {}", k + 1);
        }
    }
}

// ---------------------------------------------------------------- Pixel Art: the clues against the picture

#[test]
fn nonogram_a_grid_is_solved_when_the_picture_is_filled_in_both() {
    for (k, l) in levels("nonogram").iter().enumerate() {
        let n = l["size"].as_u64().unwrap() as usize;
        let picture: Vec<Vec<i64>> = l["picture"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                r.as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap())
                    .collect()
            })
            .collect();
        let day = json!({"size": n, "rows": l["rows"], "cols": l["cols"], "name": null, "picture": picture, "colours": null,
                         "show_mistakes": false, "lives": 0, "auto_cross": false});
        // the clues alone fix the picture (line logic decides every square), so judging by clues or by picture is one verdict
        let by_logic = ask("pixel_art.solve", json!({"puzzle": day}));
        assert_eq!(
            by_logic["solved"],
            true,
            "level {}: the clues have one picture",
            k + 1
        );
        for r in 0..n {
            for c in 0..n {
                assert_eq!(
                    by_logic["cells"][r][c],
                    picture[r][c],
                    "level {} square {r},{c}",
                    k + 1
                );
            }
        }
        let filled: Vec<[usize; 2]> = (0..n)
            .flat_map(|r| (0..n).map(move |c| (r, c)))
            .filter(|&(r, c)| picture[r][c] == 1)
            .map(|(r, c)| [r, c])
            .collect();
        let empty: Vec<[usize; 2]> = (0..n)
            .flat_map(|r| (0..n).map(move |c| (r, c)))
            .filter(|&(r, c)| picture[r][c] == 0)
            .map(|(r, c)| [r, c])
            .collect();
        let grid = |fill: &dyn Fn(usize, usize) -> i64| -> Vec<Vec<i64>> {
            (0..n)
                .map(|r| (0..n).map(|c| fill(r, c)).collect())
                .collect()
        };
        // (the squares filled, the squares marked, solved)
        let cases: Vec<(Vec<[usize; 2]>, Vec<[usize; 2]>, bool)> = vec![
            (filled.clone(), vec![], true),
            (filled.clone(), empty.clone(), true), // crosses on the empty squares change nothing
            (filled[1..].to_vec(), vec![], false),
            (
                filled.iter().copied().chain([empty[0]]).collect(),
                vec![],
                false,
            ),
            (vec![], vec![], false),
        ];
        for (fills, marks, solved) in cases {
            let mine = ask(
                "nonogram.check",
                json!({"rows": l["rows"], "cols": l["cols"], "grid": grid(&|r, c| {
                    if fills.contains(&[r, c]) { 1 } else if marks.contains(&[r, c]) { 2 } else { 0 }
                })}),
            );
            let mut state = ask("pixel_art.start", json!({"puzzle": day}));
            for (cells, to) in [(&marks, 2), (&fills, 1)] {
                if !cells.is_empty() {
                    let step = moved(
                        "pixel_art",
                        &day,
                        &state,
                        json!({"from": 0, "to": to, "cells": cells}),
                    );
                    assert!(step.get("error").is_none(), "level {}: {step}", k + 1);
                    state = step["state"].clone();
                }
            }
            let theirs = ask("pixel_art.result", json!({"puzzle": day, "state": state}));
            assert_eq!(
                (mine["solved"].clone(), theirs["solved"].clone()),
                (json!(solved), json!(solved)),
                "level {}: {} filled, {} marked",
                k + 1,
                fills.len(),
                marks.len()
            );
        }
    }
}

// ---------------------------------------------------------------- Waterworks: the turn hint

#[test]
fn waterworks_hints_and_the_wet_tiles_are_the_contracts() {
    for (k, l) in levels("waterworks").iter().enumerate() {
        let (size, tiles) = (l["size"].as_u64().unwrap() as usize, &l["tiles"]);
        let day = json!({"size": size, "fast_s": 20, "tiles": tiles, "built": l["built"], "route": l["route"]});
        let state = ask("waterworks.start", json!({"puzzle": day}));
        let mut turns = vec![0usize; size * size];
        for step in 0..=size * size {
            let mine = ask(
                "waterworks.hint",
                json!({"size": size, "tiles": tiles, "turns": turns, "built": l["built"], "route": l["route"]}),
            );
            let theirs = ask(
                "waterworks.hint",
                json!({"puzzle": day, "state": state, "key": "turn_tile", "answer": turns}),
            );
            let solved = ask(
                "waterworks.check",
                json!({"size": size, "tiles": tiles, "turns": turns}),
            )["solved"]
                .clone();
            match mine.as_array() {
                Some(hint) => {
                    assert_eq!(
                        theirs["hint"],
                        json!({"cell": hint[0], "turns": hint[1]}),
                        "level {} step {step}",
                        k + 1
                    );
                    assert_eq!(solved, false, "level {} step {step}", k + 1);
                    turns[hint[0].as_u64().unwrap() as usize] = hint[1].as_u64().unwrap() as usize;
                }
                None => {
                    // nothing to hint: the water runs to the tap, or the route is right already; the contract refuses
                    assert_eq!(
                        refused(&theirs),
                        Some("no_hint".into()),
                        "level {} step {step}",
                        k + 1
                    );
                    break;
                }
            }
        }
        assert_eq!(
            ask(
                "waterworks.check",
                json!({"size": size, "tiles": tiles, "turns": turns})
            )["solved"],
            true,
            "level {}",
            k + 1
        );
    }
}

// ---------------------------------------------------------------- Pipe Pairs and Trail: the line a touch builds

#[test]
fn pipe_pairs_pipes_built_by_touches_are_filled_when_the_contract_says_so() {
    for (k, l) in levels("pipe_pairs").iter().enumerate() {
        let (size, dots) = (&l["size"], &l["dots"]);
        let paths: Vec<Vec<usize>> = l["solution"]
            .as_array()
            .unwrap()
            .iter()
            .map(numbers)
            .collect();
        let day =
            json!({"boards": [{"size": size, "fast_s": 10, "dots": dots, "solution": paths}]});
        let state = ask("pipe_pairs.start", json!({"puzzle": day}));
        // each pipe drawn by touches (the first cell a dot, each next cell beside the head), and by drags
        for dragging in [false, true] {
            let mut pipes = json!(vec![Vec::<usize>::new(); paths.len()]);
            for (pair, path) in paths.iter().enumerate() {
                let started = ask(
                    "pipe_pairs.press",
                    json!({"size": size, "dots": dots, "pipes": pipes, "active": null, "cell": path[0]}),
                );
                pipes = started["pipes"].clone();
                for (i, &cell) in path.iter().enumerate().skip(1) {
                    // (a touch on the last cell, the pair's other dot, starts that dot's pipe again: it takes a drag)
                    pipes = if dragging || i + 1 == path.len() {
                        ask(
                            "pipe_pairs.drag",
                            json!({"size": size, "dots": dots, "pipes": pipes, "pair": pair, "cell": cell}),
                        )
                    } else {
                        ask("pipe_pairs.press", json!({"size": size, "dots": dots, "pipes": pipes, "active": pair, "cell": cell}))["pipes"].clone()
                    };
                }
            }
            assert_eq!(
                pipes,
                json!(paths),
                "level {}: the touches draw the solution",
                k + 1
            );
            let mine = ask(
                "pipe_pairs.is_filled",
                json!({"size": size, "dots": dots, "paths": pipes}),
            );
            let theirs = moved(
                "pipe_pairs",
                &day,
                &state,
                json!({"board": 0, "paths": pipes}),
            );
            assert_eq!(
                (mine, refused(&theirs)),
                (json!(true), None),
                "level {}",
                k + 1
            );
            // the last pipe one cell short: neither says filled
            let mut short = paths.clone();
            short.last_mut().unwrap().pop();
            let mine = ask(
                "pipe_pairs.is_filled",
                json!({"size": size, "dots": dots, "paths": short}),
            );
            let theirs = moved(
                "pipe_pairs",
                &day,
                &state,
                json!({"board": 0, "paths": short}),
            );
            assert_eq!(
                (mine, refused(&theirs)),
                (json!(false), Some("not_filled".into())),
                "level {}",
                k + 1
            );
        }
    }
}

#[test]
fn trail_lines_built_by_touches_are_solved_when_the_contract_says_so() {
    for (k, l) in levels("trail").iter().enumerate() {
        let (size, numbers_, walls) = (&l["size"], &l["numbers"], &l["walls"]);
        let solution = numbers(&l["solution"]);
        let day = json!({"size": size, "numbers": numbers_, "walls": walls, "fast_s": 20, "solution": solution, "unique": true});
        let mut line: Vec<usize> = vec![];
        for (i, &cell) in solution.iter().enumerate() {
            line = numbers(&ask(
                "trail.step",
                json!({"size": size, "numbers": numbers_, "walls": walls, "line": line, "cell": cell}),
            ));
            assert_eq!(
                line,
                solution[..=i].to_vec(),
                "level {}: touch {i} extends the line",
                k + 1
            );
            let mine = ask(
                "trail.is_solved",
                json!({"size": size, "numbers": numbers_, "walls": walls, "line": line}),
            );
            let theirs = ask("trail.check", json!({"puzzle": day, "answers": line}));
            assert_eq!(
                (mine, theirs["solved"].clone()),
                (
                    json!(i + 1 == solution.len()),
                    json!(i + 1 == solution.len())
                ),
                "level {} cell {i}",
                k + 1
            );
        }
        // a step across a wall: the touch does nothing, and the line with that step is no solution
        let wall = numbers(&walls[0]);
        let at = solution.iter().position(|c| wall.contains(c)).unwrap();
        let (here, over) = (
            solution[at],
            *wall.iter().find(|&&c| c != solution[at]).unwrap(),
        );
        if !solution[..=at].contains(&over) {
            let held = numbers(&ask(
                "trail.step",
                json!({"size": size, "numbers": numbers_, "walls": walls, "line": solution[..=at], "cell": over}),
            ));
            assert_eq!(
                held,
                solution[..=at].to_vec(),
                "level {}: no step from {here} to {over}",
                k + 1
            );
            let across: Vec<usize> = solution[..=at].iter().copied().chain([over]).collect();
            assert_eq!(
                ask("trail.check", json!({"puzzle": day, "answers": across}))["solved"],
                false,
                "level {}",
                k + 1
            );
        }
    }
}

// ---------------------------------------------------------------- 2048 Sprint: the swipe

#[test]
fn sprint_2048_swipes_merge_as_the_contract_merges() {
    let dirs = ["up", "down", "left", "right"];
    for (k, l) in levels("sprint_2048").iter().enumerate() {
        let (size, seed, four_pct) = (&l["size"], &l["seed"], &l["four_pct"]);
        let day = json!({"seed": seed.to_string(), "size": size, "moves": l["moves"], "target": l["target"], "undos": 1, "four_pct": four_pct,
                         "board": l["board"], "par": {"score": 1, "bot": 1, "max": 0}, "time_limit_s": 180});
        let mut mine = ask(
            "sprint_2048.new_game",
            json!({"size": size, "seed": seed, "four_pct": four_pct}),
        );
        // Mossgrid's own game, played on the bot's swipes; from each of its boards all four swipes are tried both ways
        for (step, dir) in l["solution"]
            .as_array()
            .unwrap()
            .iter()
            .take(40)
            .enumerate()
        {
            for name in dirs {
                let ours = ask(
                    "sprint_2048.play",
                    json!({"size": size, "seed": seed, "four_pct": four_pct, "state": mine, "dir": name}),
                );
                let play = json!({"board": mine["board"], "spawns": mine["spawns"], "score": mine["score"], "used": mine["used"],
                                  "undos_left": 1, "history": [], "finished": false, "end": null});
                let theirs = moved("sprint_2048", &day, &play, json!({"dir": name}));
                assert_eq!(
                    ours["moved"],
                    theirs["answer"]["moved"],
                    "level {} step {step} {name}",
                    k + 1
                );
                if ours["moved"] == true {
                    assert_eq!(
                        ours["gained"],
                        theirs["answer"]["gained"],
                        "level {} step {step} {name}",
                        k + 1
                    );
                    assert_eq!(
                        ours["merged"],
                        theirs["answer"]["merged"],
                        "level {} step {step} {name}",
                        k + 1
                    );
                    // the boards after, but for the new tile (a 2 or a 4 on an empty cell: the rule is the same, the draw is not)
                    let (a, b) = (
                        numbers(&ours["state"]["board"]),
                        numbers(&theirs["state"]["board"]),
                    );
                    let (fa, fb) = (
                        ours["fresh"].as_u64().unwrap() as usize,
                        theirs["answer"]["fresh"].as_u64().unwrap() as usize,
                    );
                    for (cells, fresh) in [(&a, fa), (&b, fb)] {
                        assert!(
                            [2, 4].contains(&cells[fresh]),
                            "level {} step {step}: a new tile",
                            k + 1
                        );
                    }
                    let (mut a, mut b) = (a, b);
                    a[fa] = 0;
                    b[fb] = 0;
                    assert_eq!(a, b, "level {} step {step} {name}: the same merge", k + 1);
                }
            }
            mine = ask("sprint_2048.play", json!({"size": size, "seed": seed, "four_pct": four_pct, "state": mine, "dir": dirs[dir.as_u64().unwrap() as usize]}))["state"].clone();
        }
    }
}

// ---------------------------------------------------------------- Safe Sweep: what a tap opens

#[test]
fn safe_sweep_taps_open_what_the_contract_opens() {
    for (k, l) in levels("safe_sweep").iter().enumerate() {
        let (rows, cols) = (
            l["rows"].as_u64().unwrap() as usize,
            l["cols"].as_u64().unwrap() as usize,
        );
        let mines = numbers(&l["mines"]);
        let day = json!({"rows": rows, "cols": cols, "mines": mines, "start": l["start"], "time_limit_s": 480, "lives": 1, "chording": true});
        let mut state = ask("safe_sweep.start", json!({"puzzle": day}));
        let mut opened: Vec<usize> = vec![];
        let mut tap = l["start"].as_u64().unwrap() as usize;
        loop {
            let ours = numbers(&ask(
                "safe_sweep.open",
                json!({"rows": rows, "cols": cols, "mines": mines, "opened": opened, "cell": tap}),
            ));
            let theirs = moved("safe_sweep", &day, &state, json!({"open": tap}));
            assert!(theirs.get("error").is_none(), "level {}: {theirs}", k + 1);
            let mut now = numbers(&theirs["state"]["opened"]);
            now.sort();
            assert_eq!(ours, now, "level {}: after a tap on {tap}", k + 1);
            // each number the contract shows is the mines around that cell, the count the screen makes the same way
            for cell in theirs["answer"]["opened"].as_array().unwrap() {
                let at = cell[0].as_u64().unwrap() as usize;
                let near = (0..rows * cols)
                    .filter(|&o| {
                        o != at
                            && (o / cols).abs_diff(at / cols) <= 1
                            && (o % cols).abs_diff(at % cols) <= 1
                            && mines.contains(&o)
                    })
                    .count();
                assert_eq!(
                    cell[1].as_u64().unwrap() as usize,
                    near,
                    "level {}: the number on {at}",
                    k + 1
                );
            }
            state = theirs["state"].clone();
            opened = ours;
            if theirs["answer"]["won"] == true {
                break;
            }
            tap = (0..rows * cols)
                .find(|c| !mines.contains(c) && !opened.contains(c))
                .unwrap();
        }
        assert_eq!(
            opened.len(),
            rows * cols - mines.len(),
            "level {}: every safe cell",
            k + 1
        );
        // a mine is a hit in the contract (a life), where Mossgrid's open call has no verdict of its own
        let fresh = ask("safe_sweep.start", json!({"puzzle": day}));
        let hit = moved("safe_sweep", &day, &fresh, json!({"open": mines[0]}));
        assert_eq!(hit["answer"]["booms"], json!([mines[0]]), "level {}", k + 1);
    }
}
