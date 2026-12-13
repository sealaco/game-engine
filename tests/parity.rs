//! The engine against the server's Python rules: fixtures written by tests/make_fixtures.py from
//! `apps/api/app/games`, replayed here. The deals and boards themselves differ (each side has its
//! own random generator); the rules on a given deal or board must not.

use games_engine::{
    bridges, cage_maths, call, code_breaker, half_half, light_up, make_24, mini_golf, nonogram,
    pipe_pairs, safe_sweep, seeds, sprint_2048, trail, tube_sort, unjam, waterworks,
};
use serde_json::{Value, json};

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn fixture_value(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn parse<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn tube_sort_matches_python() {
    for case in fixture("tube_sort") {
        let tubes: tube_sort::Tubes = parse(&case["tubes"]);
        let (solution, used) = tube_sort::solve(&tubes, 20_000);
        assert_eq!(
            solution,
            parse::<Option<Vec<[usize; 2]>>>(&case["solution"]),
            "solution of {tubes:?}"
        );
        assert_eq!(
            used,
            parse::<usize>(&case["used"]),
            "positions for {tubes:?}"
        );
        let mut now = tubes;
        for p in case["pours"].as_array().unwrap() {
            let (a, b) = (parse(&p["a"]), parse(&p["b"]));
            assert_eq!(
                tube_sort::pour_count(&now, a, b),
                parse::<usize>(&p["count"])
            );
            let after = tube_sort::pour(&now, a, b);
            assert_eq!(after, parse::<Option<tube_sort::Tubes>>(&p["after"]));
            if let Some(after) = after {
                now = after;
            }
        }
        assert_eq!(tube_sort::is_sorted(&now), parse::<bool>(&case["sorted"]));
    }
}

#[test]
fn light_up_matches_python() {
    for case in fixture("light_up") {
        let n: usize = parse(&case["size"]);
        for (cells, count) in [
            (&case["cells"], &case["count"]),
            (&case["bare"], &case["bare_count"]),
        ] {
            let cells: Vec<i8> = parse(cells);
            let (c, complete, first) = light_up::count_solutions(n, &cells, 2);
            assert_eq!(
                (c, complete),
                (parse(&count[0]), parse(&count[1])),
                "count on {cells:?}"
            );
            assert_eq!(
                first,
                parse::<Option<Vec<usize>>>(&count[2]),
                "first on {cells:?}"
            );
        }
        let cells: Vec<i8> = parse(&case["cells"]);
        for check in case["checks"].as_array().unwrap() {
            let bulbs: Vec<usize> = parse(&check["bulbs"]);
            assert_eq!(
                light_up::is_solved(n, &cells, &bulbs),
                parse::<bool>(&check["solved"])
            );
        }
    }
}

#[test]
fn every_level_deals_and_can_be_won() {
    for level in 1..=games_engine::LEVELS {
        let (tubes, par) = tube_sort::level(level);
        let (solution, _) = tube_sort::solve(&tubes, 1_000_000);
        assert!(
            !tube_sort::is_sorted(&tubes) && par > 0,
            "tube level {level}"
        );
        assert!(solution.is_some(), "tube level {level} has a way out");

        let (board, _) = light_up::level(level);
        assert!(
            light_up::is_solved(board.size, &board.cells, &board.bulbs),
            "light level {level}"
        );
        let (count, complete, _) = light_up::count_solutions(board.size, &board.cells, 2);
        assert!(
            complete && count == 1 || board.fallback,
            "light level {level} has one solution"
        );
    }
}

#[test]
fn levels_are_the_same_every_time() {
    assert_eq!(tube_sort::level(7), tube_sort::level(7));
    assert_eq!(light_up::level(7).0.cells, light_up::level(7).0.cells);
}

#[test]
fn dailies_are_fixed_per_day() {
    assert_eq!(tube_sort::daily(20_000, 5), tube_sort::daily(20_000, 5));
    assert_ne!(tube_sort::daily(20_000, 5).0, tube_sort::daily(20_001, 5).0);
    let (board, _) = light_up::daily(20_000, 7, 0.5);
    assert!(light_up::is_solved(board.size, &board.cells, &board.bulbs));
}

#[test]
fn json_calls() {
    let pour = call(r#"{"fn":"tube_sort.pour","args":{"tubes":[[0,1],[1],[]],"from":0,"to":1}}"#);
    assert_eq!(pour, r#"{"ok":[[0],[1,1],[]]}"#);
    assert_eq!(
        call(r#"{"fn":"tube_sort.pour","args":{"tubes":[[0],[1]],"from":0,"to":1}}"#),
        r#"{"ok":null}"#
    );
    assert!(call(r#"{"fn":"tube_sort.level","args":{"level":0}}"#).contains("error"));
    assert!(call(r#"{"fn":"nope"}"#).contains("no function"));
    let check =
        call(r#"{"fn":"light_up.check","args":{"size":2,"cells":[-1,-1,-1,5],"bulbs":[0]}}"#);
    assert_eq!(
        check,
        r#"{"ok":{"clashes":[],"lit":[0,1,2],"over":[],"solved":true}}"#
    );
}

fn board(v: &Value) -> Vec<i8> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_i64().map_or(-1, |n| n as i8))
        .collect()
}

fn hh_signs(v: &Value) -> Vec<half_half::Sign> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| half_half::Sign {
            a: parse(&s[0]),
            b: parse(&s[1]),
            same: s[2] == "=",
        })
        .collect()
}

#[test]
fn half_half_matches_python() {
    let all = &fixture_value("half_half");
    for size in [4usize, 6, 8] {
        let want: Vec<u32> = parse(&all["valid"][size.to_string()]);
        assert_eq!(half_half::valid_lines(size), want, "valid lines of {size}");
    }
    for case in all["cases"].as_array().unwrap() {
        let size: usize = parse(&case["size"]);
        let signs = hh_signs(&case["signs"]);
        let givens = board(&case["givens"]);
        let mut logic = half_half::Logic::new(size, &signs);
        let solved = logic.solve(&givens);
        let want = case["solve"].as_array().map(|_| board(&case["solve"]));
        assert_eq!(solved, want, "logic on {givens:?}");
        assert_eq!(
            logic.checks,
            parse::<usize>(&case["checks"]),
            "lines looked at"
        );
        let noisy = board(&case["noisy"]);
        let breaks: Vec<bool> = parse(&case["breaks"]);
        for (k, &b) in breaks.iter().enumerate() {
            assert_eq!(
                half_half::breaks_rule(&noisy, size, k, &signs),
                b,
                "cell {k} of {noisy:?}"
            );
        }
        let flags: Vec<bool> = parse(&case["solved"]);
        let boards = [board(&case["solution"]), board(&case["flipped"]), noisy];
        for (b, want) in boards.iter().zip(flags) {
            assert_eq!(half_half::is_solved(size, &givens, &signs, b), want);
        }
    }
}

#[test]
fn half_half_levels_have_one_solution() {
    for level in [1, 15, 25, 35, 50] {
        let (p, _) = half_half::level(level);
        let mut logic = half_half::Logic::new(p.size, &p.signs);
        assert_eq!(
            logic.solve(&p.givens),
            Some(p.solution.clone()),
            "level {level}"
        );
        assert!(half_half::is_solved(
            p.size,
            &p.givens,
            &p.signs,
            &p.solution
        ));
    }
}

#[test]
fn seeds_match_python() {
    for case in fixture("seeds") {
        let size: usize = parse(&case["size"]);
        for (regions, want) in [
            (&case["regions"], &case["solutions"]),
            (&case["loose"], &case["loose_solutions"]),
        ] {
            let regions: Vec<usize> = parse(regions);
            assert_eq!(
                seeds::solutions(size, &regions, 4),
                parse::<Vec<Vec<usize>>>(want),
                "solutions of {regions:?}"
            );
        }
        let regions: Vec<usize> = parse(&case["regions"]);
        for pick in case["picks"].as_array().unwrap() {
            let s: Vec<usize> = parse(&pick["seeds"]);
            let breaks: Vec<bool> = parse(&pick["breaks"]);
            for (&cell, &b) in s.iter().zip(&breaks) {
                assert_eq!(seeds::breaks_rule(size, &regions, &s, cell), b);
            }
            assert_eq!(
                seeds::is_solved(size, &regions, &s),
                parse::<bool>(&pick["solved"])
            );
        }
        let thin: f64 = parse(&case["thinness"]);
        assert!(
            (seeds::thinness(size, &regions) - thin).abs() < 1e-9,
            "thinness"
        );
    }
}

#[test]
fn seeds_levels_have_one_solution() {
    for level in [1, 12, 20, 30, 38, 44, 50] {
        let (p, _) = seeds::level(level);
        assert_eq!(
            seeds::solutions(p.size, &p.regions, 2),
            vec![p.solution.clone()],
            "level {level}"
        );
    }
}

#[test]
fn pipe_pairs_match_python() {
    for case in fixture("pipe_pairs") {
        let size: usize = parse(&case["size"]);
        let dots: Vec<[usize; 2]> = parse(&case["dots"]);
        for t in case["tries"].as_array().unwrap() {
            let paths: Vec<Vec<usize>> = parse(&t["paths"]);
            assert_eq!(
                pipe_pairs::is_filled(size, &dots, &paths),
                parse::<bool>(&t["filled"]),
                "{paths:?}"
            );
        }
    }
}

#[test]
fn pipe_pairs_levels_are_filled() {
    for level in 1..=games_engine::LEVELS {
        let (b, _) = pipe_pairs::level(level);
        assert!(
            pipe_pairs::is_filled(b.size, &b.dots, &b.solution),
            "level {level}"
        );
        assert!(b.solution.iter().all(|p| p.len() >= 3) && (4..=9).contains(&b.dots.len()));
    }
}

#[test]
fn pipe_drawing() {
    // A 3 × 3 board: pair 0 joins 0 and 2, pair 1 joins 6 and 8.
    let dots = [[0, 2], [6, 8]];
    let empty: pipe_pairs::Pipes = vec![vec![], vec![]];
    let (pipes, active) = pipe_pairs::press(3, &dots, &empty, None, 0);
    assert_eq!((pipes.clone(), active), (vec![vec![0], vec![]], Some(0)));
    let pipes = pipe_pairs::drag(3, &dots, &pipes, 0, 1);
    let pipes = pipe_pairs::drag(3, &dots, &pipes, 0, 2);
    assert!(pipe_pairs::is_joined(&dots, &pipes, 0));
    // A joined pipe stops; a step back cuts it.
    assert_eq!(pipe_pairs::drag(3, &dots, &pipes, 0, 5), pipes);
    assert_eq!(
        pipe_pairs::drag(3, &dots, &pipes, 0, 1),
        vec![vec![0, 1], vec![]]
    );
    // A diagonal drag goes round a corner; another pair's dot blocks.
    let (p, _) = pipe_pairs::press(3, &dots, &empty, None, 6);
    assert_eq!(
        pipe_pairs::drag(3, &dots, &p, 1, 4),
        vec![vec![], vec![6, 7, 4]]
    );
    assert_eq!(
        pipe_pairs::drag(3, &dots, &p, 1, 7),
        vec![vec![], vec![6, 7]]
    );
    let blocked = pipe_pairs::drag(3, &dots, &vec![vec![], vec![6, 3]], 1, 0);
    assert_eq!(blocked, vec![vec![], vec![6, 3]]);
}

#[test]
fn trail_matches_python() {
    for case in fixture("trail") {
        let size: usize = parse(&case["size"]);
        for s in case["searches"].as_array().unwrap() {
            let numbers: Vec<usize> = parse(&s["numbers"]);
            let walls: Vec<[usize; 2]> = parse(&s["walls"]);
            let search = trail::Search::new(size, &numbers, &walls, 8, 100_000);
            assert_eq!(
                search.count,
                parse::<Option<usize>>(&s["count"]),
                "count for {numbers:?}"
            );
            assert_eq!(
                search.states,
                parse::<usize>(&s["states"]),
                "states for {numbers:?}"
            );
            if search.count.is_some() {
                assert_eq!(search.lines(None, 8), parse::<Vec<Vec<usize>>>(&s["lines"]));
            }
        }
        let numbers: Vec<usize> = parse(&case["numbers"]);
        let walls: Vec<[usize; 2]> = parse(&case["walls"]);
        for t in case["tries"].as_array().unwrap() {
            let line: Vec<usize> = parse(&t["line"]);
            assert_eq!(
                trail::numbers_reached(size, &numbers, &walls, &line),
                parse::<usize>(&t["reached"]),
                "{line:?}"
            );
            assert_eq!(
                trail::is_solved(size, &numbers, &walls, &line),
                parse::<bool>(&t["solved"])
            );
        }
    }
}

#[test]
fn trail_levels_have_one_solution() {
    for level in [1, 10, 20, 28, 36, 43, 50] {
        let (p, _) = trail::level(level);
        assert_eq!(
            trail::solve(p.size, &p.numbers, &p.walls, 2),
            Some(vec![p.solution.clone()]),
            "level {level}"
        );
        assert!(trail::is_solved(p.size, &p.numbers, &p.walls, &p.solution));
    }
}

#[test]
fn nonogram_matches_python() {
    let all = fixture_value("nonogram");
    for l in all["lines"].as_array().unwrap() {
        let line: Vec<i8> = parse(&l["line"]);
        let clue: Vec<usize> = parse(&l["clue"]);
        assert_eq!(
            nonogram::solve_line(&line, &clue),
            parse::<Option<Vec<i8>>>(&l["out"]),
            "{line:?} {clue:?}"
        );
    }
    for p in all["pictures"].as_array().unwrap() {
        let picture: Vec<Vec<i8>> = parse(&p["picture"]);
        let (rows, cols) = nonogram::clues(&picture);
        assert_eq!(
            (rows.clone(), cols.clone()),
            (parse(&p["rows"]), parse(&p["cols"]))
        );
        let (cells, solved) = nonogram::line_solve(&rows, &cols);
        assert_eq!(solved, parse::<bool>(&p["solved"]));
        assert_eq!(cells, parse::<Vec<Vec<i8>>>(&p["cells"]));
    }
}

#[test]
fn nonogram_levels_solve_by_logic() {
    for level in [1, 15, 25, 38, 50] {
        let (p, _) = nonogram::level(level);
        let (cells, solved) = nonogram::line_solve(&p.rows, &p.cols);
        assert!(solved && cells == p.picture, "level {level}");
        assert!(nonogram::check(&p.rows, &p.cols, &p.picture).solved);
    }
}

#[test]
fn bridges_match_python() {
    for case in fixture("bridges") {
        let size: usize = parse(&case["size"]);
        let islands: Vec<[usize; 3]> = parse(&case["islands"]);
        let pts: Vec<(usize, usize)> = islands.iter().map(|i| (i[0], i[1])).collect();
        let (edges, crosses) = bridges::build_edges(size, size, &pts);
        let want_edges: Vec<[usize; 2]> = parse(&case["edges"]);
        assert_eq!(
            edges.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>(),
            want_edges
        );
        assert_eq!(crosses, parse::<Vec<Vec<usize>>>(&case["crosses"]));
        let needs: Vec<usize> = islands.iter().map(|i| i[2]).collect();
        for (needs, want) in [
            (needs, &case["count"]),
            (parse(&case["loose"]), &case["loose_count"]),
        ] {
            let (c, complete, first) = bridges::count_solutions(&needs, &edges, &crosses, 2, 2);
            assert_eq!(
                (c, complete),
                (parse(&want[0]), parse(&want[1])),
                "count for {needs:?}"
            );
            assert_eq!(first, parse::<Option<Vec<usize>>>(&want[2]));
        }
        let pairs: Vec<[usize; 2]> = parse(&case["pairs"]);
        for t in case["tries"].as_array().unwrap() {
            let b: Vec<usize> = parse(&t["bridges"]);
            assert_eq!(
                bridges::is_solved(&islands, &want_edges, &pairs, &b),
                parse::<bool>(&t["solved"])
            );
        }
    }
}

#[test]
fn bridges_levels_have_one_solution() {
    for level in [1, 15, 25, 38, 50] {
        let (b, _) = bridges::level(level);
        let pts: Vec<(usize, usize)> = b.islands.iter().map(|i| (i[0], i[1])).collect();
        let (edges, crosses) = bridges::build_edges(b.size, b.size, &pts);
        let needs: Vec<usize> = b.islands.iter().map(|i| i[2]).collect();
        let (count, complete, first) = bridges::count_solutions(&needs, &edges, &crosses, 2, 2);
        assert!(
            complete && count == 1 && first == Some(b.solution.clone()),
            "level {level}"
        );
        assert!(bridges::is_solved(
            &b.islands,
            &b.edges,
            &b.crosses,
            &b.solution
        ));
    }
}

#[test]
fn cage_maths_match_python() {
    for case in fixture("cage_maths") {
        let n: usize = parse(&case["size"]);
        let cages: Vec<cage_maths::Cage> = parse(&case["cages"]);
        let tuples: Vec<Vec<Vec<u8>>> = parse(&case["tuples"]);
        for (c, want) in cages.iter().zip(&tuples) {
            assert_eq!(&cage_maths::tuples(n, c), want, "tuples of {c:?}");
        }
        let (found, complete) = cage_maths::solve(n, &cages, 2, 4000);
        assert_eq!(
            (found, complete),
            (parse(&case["solve"][0]), parse(&case["solve"][1]))
        );
        let rough: Vec<cage_maths::Cage> = parse(&case["rough"]);
        let (found, complete) = cage_maths::solve(n, &rough, 5, 300_000);
        assert_eq!(
            (found, complete),
            (
                parse(&case["rough_solve"][0]),
                parse(&case["rough_solve"][1])
            ),
            "rough"
        );
        for t in case["tries"].as_array().unwrap() {
            let g: Vec<u8> = parse(&t["grid"]);
            assert_eq!(
                cage_maths::is_solved(n, &cages, &g),
                parse::<bool>(&t["solved"])
            );
        }
    }
}

#[test]
fn cage_maths_levels_have_one_solution() {
    for level in [1, 12, 20, 33, 45, 50] {
        let (p, _) = cage_maths::level(level);
        let (found, complete) = cage_maths::solve(p.size, &p.cages, 2, 300_000);
        assert!(
            complete && found == vec![p.solution.clone()],
            "level {level}"
        );
    }
}

#[test]
fn safe_sweep_matches_python() {
    for case in fixture("safe_sweep") {
        let (rows, cols): (usize, usize) = (parse(&case["rows"]), parse(&case["cols"]));
        let start: usize = parse(&case["start"]);
        for s in case["solves"].as_array().unwrap() {
            let list: Vec<usize> = parse(&s["mines"]);
            let mut mines = vec![false; rows * cols];
            list.iter().for_each(|&m| mines[m] = true);
            let (opened, flagged) = safe_sweep::logic_solve(rows, cols, &mines, start);
            let on = |v: &[bool]| (0..v.len()).filter(|&k| v[k]).collect::<Vec<_>>();
            assert_eq!(
                on(&opened),
                parse::<Vec<usize>>(&s["opened"]),
                "opened, mines {list:?}"
            );
            assert_eq!(on(&flagged), parse::<Vec<usize>>(&s["flagged"]), "flagged");
        }
    }
}

#[test]
fn safe_sweep_levels_clear_by_logic() {
    for level in [1, 12, 25, 36, 50] {
        let (b, _) = safe_sweep::level(level);
        let mut mines = vec![false; b.rows * b.cols];
        b.mines.iter().for_each(|&m| mines[m] = true);
        let (opened, _) = safe_sweep::logic_solve(b.rows, b.cols, &mines, b.start);
        assert_eq!(
            opened.iter().filter(|&&o| o).count(),
            b.rows * b.cols - b.mines.len(),
            "level {level}"
        );
        assert!(b.mines.len() >= 5, "level {level} keeps its mines");
    }
}

fn vehicles(v: &Value) -> Vec<unjam::Vehicle> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|t| unjam::Vehicle {
            across: t[0].as_bool().unwrap_or_else(|| t[0] == 1),
            len: parse(&t[1]),
            line: parse(&t[2]),
        })
        .collect()
}

#[test]
fn unjam_matches_python() {
    for case in fixture("unjam") {
        let n: usize = parse(&case["size"]);
        let walls: Vec<usize> = parse(&case["walls"]);
        for c in case["clusters"].as_array().unwrap() {
            let vs = vehicles(&c["vehicles"]);
            let start: Vec<usize> = parse(&c["start"]);
            let cluster = unjam::Cluster::new(n, &vs, &start, &walls, parse(&c["cap"]));
            let what = format!("{vs:?} from {start:?}");
            assert_eq!(cluster.size, parse::<usize>(&c["size"]), "size of {what}");
            assert_eq!(cluster.big, parse::<bool>(&c["big"]), "big {what}");
            assert_eq!(
                cluster.max_dist,
                parse::<i32>(&c["max_dist"]),
                "hardest of {what}"
            );
            if !cluster.big {
                assert_eq!(cluster.dist(0), parse::<i32>(&c["dist"]), "dist of {what}");
                let path = (cluster.dist(0) >= 0).then(|| cluster.path(0));
                assert_eq!(
                    path,
                    parse::<Option<Vec<[usize; 2]>>>(&c["path"]),
                    "path of {what}"
                );
            }
        }
        let vs = vehicles(&case["vehicles"]);
        let start: Vec<usize> = parse(&case["start"]);
        let grid = unjam::occupied(n, &vs, &start, &walls);
        for (i, r) in case["ranges"].as_array().unwrap().iter().enumerate() {
            let (lo, hi) = unjam::slide_range(n, &vs, &start, i, &grid);
            assert_eq!([lo, hi], parse::<[usize; 2]>(r), "range of {i}");
        }
        let solution = unjam::solve(n, &vs, &walls, &start, 1_000_000).unwrap();
        assert_eq!(solution.len(), parse::<usize>(&case["optimal"]));
        for r in case["replays"].as_array().unwrap() {
            let log: String = parse(&r["log"]);
            let got = unjam::replay(n, &vs, &walls, &start, &log, parse(&r["undo"]))
                .map(|p| (p.out, p.moves));
            assert_eq!(got, parse::<Option<(bool, usize)>>(&r["out"]), "log {log}");
        }
    }
}

#[test]
fn waterworks_matches_python() {
    for case in fixture("waterworks") {
        let size: usize = parse(&case["size"]);
        if let Some(rot) = case["rotations"].as_array() {
            for (m, row) in rot.iter().enumerate() {
                let want: Vec<u8> = parse(row);
                assert_eq!(
                    (0..6)
                        .map(|k| waterworks::rotate(m as u8, k))
                        .collect::<Vec<_>>(),
                    want
                );
            }
        }
        let (tiles, built): (Vec<u8>, Vec<u8>) = (parse(&case["tiles"]), parse(&case["built"]));
        let right: Vec<usize> = parse(&case["right"]);
        for k in 0..tiles.len() {
            assert_eq!(waterworks::right_turns(tiles[k], built[k]), Some(right[k]));
        }
        for b in case["boards"].as_array().unwrap() {
            let masks: Vec<u8> = parse(&b["masks"]);
            assert_eq!(
                waterworks::wet_tiles(size, &masks),
                parse::<Vec<usize>>(&b["wet"]),
                "{masks:?}"
            );
            assert_eq!(
                waterworks::is_solved(size, &masks),
                parse::<bool>(&b["solved"])
            );
        }
    }
}

#[test]
fn sprint_2048_matches_python() {
    let all = fixture_value("sprint_2048");
    for case in all["swipes"].as_array().unwrap() {
        let n: usize = parse(&case["size"]);
        let board: Vec<u32> = parse(&case["board"]);
        // serde_json reads floats to within an ulp
        let value = sprint_2048::value(&board, n);
        assert!(
            (value - parse::<f64>(&case["value"])).abs() < 1e-9,
            "{board:?}"
        );
        assert_eq!(
            sprint_2048::can_move(&board, n),
            parse::<bool>(&case["can_move"])
        );
        for (d, name) in sprint_2048::DIRS.iter().enumerate() {
            let s = sprint_2048::swipe(&board, n, d);
            let want: (Vec<u32>, u32, bool, Vec<usize>) = parse(&case["swipes"][name]);
            assert_eq!(
                (s.board, s.gained, s.moved, s.merged),
                want,
                "{name} on {board:?}"
            );
        }
    }
    for game in all["games"].as_array().unwrap() {
        // The bot on the server's tiles: each swipe it picks, then the tile the server added.
        let n: usize = parse(&game["size"]);
        let mut board: Vec<u32> = parse(&game["start"]);
        let mut score = 0;
        for step in game["steps"].as_array().unwrap() {
            let (_, s) = sprint_2048::bot_move(&board, n).expect("the bot moves");
            assert_eq!(
                s.board,
                parse::<Vec<u32>>(&step["before"]),
                "the bot's swipe"
            );
            score += s.gained;
            board = parse(&step["after"]);
        }
        assert_eq!(score, parse::<u32>(&game["score"]));
        assert_eq!(*board.iter().max().unwrap(), parse::<u32>(&game["max"]));
    }
}

#[test]
fn make_24_matches_python() {
    let all = fixture_value("make_24");
    for case in all["sets"].as_array().unwrap() {
        let numbers: Vec<i64> = parse(&case["numbers"]);
        let ops: Vec<char> = parse(&case["ops"]);
        let rules = make_24::Rules::of(parse(&case["target"]), &ops, parse(&case["fractions"]));
        let got = make_24::Solver::new(rules)
            .solve(&numbers)
            .map(|s| json!([s.ways, s.answer, s.last]));
        assert_eq!(
            got.unwrap_or(Value::Null),
            case["solved"],
            "{numbers:?} by {rules:?}"
        );
    }
    for case in all["answers"].as_array().unwrap() {
        let numbers: Vec<i64> = parse(&case["numbers"]);
        let ops: Vec<char> = parse::<String>(&case["ops"]).chars().collect();
        let rules = make_24::Rules::of(24, &ops, parse(&case["fractions"]));
        let answer: String = parse(&case["answer"]);
        match make_24::check(&answer, &numbers, &rules) {
            Ok(steps) => {
                let steps: Vec<Value> = steps
                    .iter()
                    .map(|s| json!([s.a, s.op.to_string(), s.b, s.result]))
                    .collect();
                assert_eq!(json!(steps), case["steps"], "{answer}");
            }
            Err(e) => {
                assert_eq!(
                    (json!(e.code), json!(e.message)),
                    (case["code"].clone(), case["message"].clone()),
                    "{answer}"
                );
            }
        }
    }
}

#[test]
fn code_breaker_matches_python() {
    for case in fixture("code_breaker") {
        let secret: Vec<usize> = parse(&case["secret"]);
        let guess: Vec<usize> = parse(&case["guess"]);
        assert_eq!(
            code_breaker::clue(&secret, &guess),
            parse::<[usize; 2]>(&case["clue"])
        );
        assert_eq!(
            code_breaker::clue(&secret, &secret),
            parse::<[usize; 2]>(&case["self"])
        );
        let (length, symbols, repeats) = (
            parse(&case["length"]),
            parse(&case["symbols"]),
            parse(&case["repeats"]),
        );
        assert_eq!(
            code_breaker::code_space(length, symbols, repeats),
            parse::<u64>(&case["space"])
        );
        assert!(code_breaker::valid_guess(length, symbols, repeats, &secret));
    }
}

#[test]
fn mini_golf_matches_python() {
    for case in fixture("mini_golf") {
        let hole: mini_golf::Hole = parse(&case["hole"]);
        for r in case["rolls"].as_array().unwrap() {
            let (x, y): (f64, f64) = (parse(&r["x"]), parse(&r["y"]));
            let roll = mini_golf::roll(&hole, x, y, parse(&r["angle"]), parse(&r["power"]));
            let what = format!("shot {} at {} from ({x}, {y})", r["angle"], r["power"]);
            assert_eq!([roll.x, roll.y], parse::<[f64; 2]>(&r["to"]), "{what}");
            assert_eq!(roll.sunk, parse::<bool>(&r["sunk"]), "{what}");
            assert_eq!(roll.steps, parse::<u32>(&r["steps"]), "{what}");
            assert!(
                (roll.closest - parse::<f64>(&r["closest"])).abs() < 1e-9,
                "{what}"
            );
            assert_eq!(roll.path, parse::<Vec<[f64; 2]>>(&r["path"]), "{what}");
        }
        if parse(&case["searched"]) {
            let ace =
                mini_golf::find_ace(&hole).map(|a| json!({"angle": a.angle, "power": a.power}));
            assert_eq!(ace.unwrap_or(Value::Null), case["ace"], "ace of {hole:?}");
        }
    }
}
