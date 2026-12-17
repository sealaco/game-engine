//! Mossgrid's Arrow Escape, Light Toggle, Mirrors and Shape Fit (since 0.4.0) and Lone Tile, Triples,
//! Missing Piece, What Comes Next, Equation and Trace (since 0.5.0), which it plays by La Promo's rules
//! (the contract's `make`, `start`, `move`, `result`): its 50 levels and its dailies, made from a seed
//! and La Promo's settings by `<game>.level` and `<game>.daily`. Every level is cleared from the
//! puzzle alone, the par is the true fewest (for Mirrors by trying every set of tilts), the settings
//! stay in La Promo's ranges and the curves climb. The rules themselves are tested against La Promo's
//! Python in `tests/contract/`.

use game_engine::{
    LEVELS, call, equation, lone_tile, missing_piece, trace, triples, what_comes_next,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::{Duration, Instant};

fn ask(fn_name: &str, args: Value) -> Result<Value, String> {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    match answer.get("ok") {
        Some(ok) => Ok(ok.clone()),
        None => Err(answer["error"].to_string()),
    }
}

fn ok(fn_name: &str, args: Value) -> Value {
    ask(fn_name, args.clone()).unwrap_or_else(|e| panic!("{fn_name} {args}: {e}"))
}

fn fails(fn_name: &str, args: Value) -> bool {
    ask(fn_name, args).is_err()
}

/// A move's new state (the move must be accepted).
fn play(game: &str, puzzle: &Value, state: &Value, mv: Value) -> Value {
    let moved = ok(
        &format!("{game}.move"),
        json!({"puzzle": puzzle, "state": state, "move": mv}),
    );
    assert!(moved.get("error").is_none(), "{game} {mv}: {moved}");
    moved["state"].clone()
}

/// Every level of a game (the slowest time printed), as `{puzzle, …}`.
fn levels(game: &str) -> Vec<Value> {
    let mut worst = (Duration::ZERO, 0);
    let all: Vec<Value> = (1..=LEVELS)
        .map(|level| {
            let start = Instant::now();
            let made = ok(&format!("{game}.level"), json!({"level": level}));
            worst = worst.max((start.elapsed(), level));
            assert_eq!(made, ok(&format!("{game}.level"), json!({"level": level})));
            made
        })
        .collect();
    println!("{game}: slowest level {} in {:?}", worst.1, worst.0);
    all
}

fn number(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn climbs(game: &str, what: &str, values: &[usize], up: bool) {
    assert!(
        values
            .windows(2)
            .all(|w| if up { w[0] <= w[1] } else { w[0] >= w[1] }),
        "{game}: {what} {values:?}"
    );
    let (first, last) = (values[0], values[values.len() - 1]);
    assert!(
        if up { first < last } else { first > last },
        "{game}: {what} {values:?}"
    );
}

#[test]
fn arrow_escape_levels_clear_in_their_order() {
    let all = levels("arrow_escape");
    let puzzles: Vec<&Value> = all.iter().map(|l| &l["puzzle"]).collect();
    for (k, p) in puzzles.iter().enumerate() {
        let level = k + 1;
        assert_eq!(
            p["fallback"], false,
            "level {level}: more arrows free at the start than asked"
        );
        assert!(number(&p["free"]) <= number(&p["most"]), "level {level}");
        // clear it in the order, no mistake, and every tap before it was a blocked one
        let mut state = ok("arrow_escape.start", json!({"puzzle": p}));
        let order = p["order"].as_array().unwrap();
        assert_eq!(order.len(), number(&p["count"]), "level {level}");
        // an arrow with another in its way: its tap is blocked
        let n = number(&p["size"]);
        let arrows: Vec<i64> = p["arrows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_i64().unwrap())
            .collect();
        let waiting = (0..n * n)
            .find(|&k| {
                let (dr, dc) = [(-1i64, 0i64), (0, 1), (1, 0), (0, -1)][arrows[k].max(0) as usize];
                let (mut r, mut c) = ((k / n) as i64 + dr, (k % n) as i64 + dc);
                let mut hit = false;
                while arrows[k] != -1 && (0..n as i64).contains(&r) && (0..n as i64).contains(&c) {
                    hit |= arrows[r as usize * n + c as usize] != -1;
                    (r, c) = (r + dr, c + dc);
                }
                hit
            })
            .expect("an arrow that waits");
        let blocked = ok(
            "arrow_escape.move",
            json!({"puzzle": p, "state": state, "move": {"tap": waiting}}),
        );
        assert_eq!(blocked["answer"]["mistakes"], 1, "level {level}");
        assert_eq!(blocked["state"]["arrows"], state["arrows"], "level {level}");
        for cell in order {
            state = play("arrow_escape", p, &state, json!({"tap": cell}));
        }
        let facts = ok("arrow_escape.result", json!({"puzzle": p, "state": state}));
        assert_eq!(
            (facts["solved"].clone(), facts["mistakes"].clone()),
            (json!(true), json!(0))
        );
    }
    let sizes: Vec<usize> = puzzles.iter().map(|p| number(&p["size"])).collect();
    climbs("arrow_escape", "size", &sizes, true);
    assert_eq!((sizes[0], sizes[49]), (5, 10));
    let most: Vec<usize> = puzzles.iter().map(|p| number(&p["most"])).collect();
    climbs("arrow_escape", "free at the start", &most, false);
    assert!(number(&puzzles[49]["count"]) > 4 * number(&puzzles[0]["count"]));
    // a tap on an empty cell is refused, as La Promo's is
    let p = puzzles[0];
    let empty = p["arrows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|a| *a == -1)
        .unwrap();
    let state = ok("arrow_escape.start", json!({"puzzle": p}));
    let refused = ok(
        "arrow_escape.move",
        json!({"puzzle": p, "state": state, "move": {"tap": empty}}),
    );
    assert_eq!(refused["error"]["code"], "invalid_move");
}

#[test]
fn light_toggle_levels_clear_in_par() {
    let all = levels("light_toggle");
    let puzzles: Vec<&Value> = all.iter().map(|l| &l["puzzle"]).collect();
    for (k, p) in puzzles.iter().enumerate() {
        let level = k + 1;
        let (n, par) = (number(&p["size"]), number(&p["par"]));
        assert_eq!(p["fallback"], false, "level {level}");
        assert!(par >= 3, "level {level}: par {par}");
        let solution = p["solution"].as_array().unwrap();
        assert_eq!(solution.len(), par, "level {level}");
        // the par is the fewest: every set of fewer taps leaves a light on (boards to 4 × 4)
        if n <= 4 {
            let lights: Vec<u8> = p["lights"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            let fewest = (0u32..1 << (n * n))
                .filter(|set| {
                    let mut now = lights.clone();
                    for k in (0..n * n).filter(|k| set >> k & 1 == 1) {
                        let (r, c) = (k / n, k % n);
                        for (y, x) in [
                            (r, c),
                            (r.wrapping_sub(1), c),
                            (r + 1, c),
                            (r, c.wrapping_sub(1)),
                            (r, c + 1),
                        ] {
                            if y < n && x < n {
                                now[y * n + x] ^= 1;
                            }
                        }
                    }
                    now.iter().all(|&v| v == 0)
                })
                .map(|set| set.count_ones() as usize)
                .min();
            assert_eq!(fewest, Some(par), "level {level}");
        }
        let mut state = ok("light_toggle.start", json!({"puzzle": p}));
        for cell in solution {
            state = play("light_toggle", p, &state, json!({"tap": cell}));
        }
        let facts = ok("light_toggle.result", json!({"puzzle": p, "state": state}));
        assert_eq!(facts["solved"], true, "level {level}");
        assert_eq!(number(&facts["taps"]), par, "level {level}");
    }
    let sizes: Vec<usize> = puzzles.iter().map(|p| number(&p["size"])).collect();
    climbs("light_toggle", "size", &sizes, true);
    assert_eq!((sizes[0], sizes[49]), (3, 7));
    let pars: Vec<usize> = puzzles.iter().map(|p| number(&p["par"])).collect();
    assert!(pars[0] <= 4 && pars[49] >= 12, "{pars:?}");
    // undo takes the last tap back, a restart brings the start back; neither takes a tap off the count
    let p = puzzles[9];
    let mut state = ok("light_toggle.start", json!({"puzzle": p}));
    state = play("light_toggle", p, &state, json!({"tap": 0}));
    state = play("light_toggle", p, &state, json!({"tap": 1}));
    state = play("light_toggle", p, &state, json!({"type": "undo"}));
    assert_eq!(state["taps"], 2);
    state = play("light_toggle", p, &state, json!({"type": "restart"}));
    assert_eq!(
        (state["lights"].clone(), state["taps"].clone()),
        (p["lights"].clone(), json!(2))
    );
}

/// Whether the beam lights every target with these tilts: written out again here, from the rules in
/// CONTRACT.md ("/" swaps up and right, down and left; "\" up and left, down and right).
fn lights_all(p: &Value, tilts: &[u8]) -> bool {
    let n = number(&p["size"]);
    let (laser, mut dir) = (number(&p["laser"]), number(&p["dir"]));
    let cells =
        |key: &str| -> Vec<usize> { p[key].as_array().unwrap().iter().map(number).collect() };
    let (walls, mirrors, targets) = (cells("walls"), cells("mirrors"), cells("targets"));
    let (mut at, mut seen) = (laser, HashSet::new());
    for _ in 0..4 * n * n + 4 {
        let (r, c) = (at / n, at % n);
        let next = match dir {
            0 => (r > 0).then(|| at - n),
            1 => (c + 1 < n).then(|| at + 1),
            2 => (r + 1 < n).then(|| at + n),
            _ => (c > 0).then(|| at - 1),
        };
        let Some(k) = next else { break };
        if walls.contains(&k) || k == laser {
            break;
        }
        seen.insert(k);
        at = k;
        if let Some(i) = mirrors.iter().position(|&m| m == k) {
            dir = if tilts[i] == 0 { dir ^ 1 } else { 3 - dir };
        }
    }
    targets.iter().all(|t| seen.contains(t))
}

#[test]
fn mirrors_levels_have_their_par() {
    let all = levels("mirrors");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let tilts = |key: &str| -> Vec<u8> {
            p[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect()
        };
        let (start, solution) = (tilts("start"), tilts("solution"));
        let known = start.iter().zip(&solution).filter(|(a, b)| a != b).count();
        let par = number(&l["par"]);
        assert!(
            (2..=known).contains(&par),
            "level {level}: par {par}, known {known}"
        );
        assert!(!lights_all(p, &start), "level {level} starts solved");
        // the par is the fewest turns: no set of mirrors turned fewer times lights every target
        let m = start.len();
        assert!(m <= 18, "level {level}: {m} mirrors");
        let fewest = (0u32..1 << m)
            .filter_map(|set| {
                let tilts: Vec<u8> = (0..m).map(|i| start[i] ^ (set >> i & 1) as u8).collect();
                lights_all(p, &tilts).then(|| set.count_ones() as usize)
            })
            .min();
        assert_eq!(fewest, Some(par), "level {level}");
        // turn them: the game says solved after exactly the par's taps, and the beam's way is the puzzle's
        let mut state = ok("mirrors.start", json!({"puzzle": p}));
        for (i, cell) in p["mirrors"].as_array().unwrap().iter().enumerate() {
            if start[i] != solution[i] {
                state = play("mirrors", p, &state, json!({"turn": cell}));
            }
        }
        assert_eq!(state["solved"], true, "level {level}");
        assert_eq!(number(&state["taps"]), known, "level {level}");
        let beam = ok("mirrors.beam", json!({"puzzle": p, "tilts": solution}));
        assert_eq!(beam["path"][0], p["laser"], "level {level}");
        assert_eq!(
            beam["path"].as_array().unwrap()[1..],
            p["path"].as_array().unwrap()[..],
            "level {level}"
        );
        assert_eq!(beam["hit"], p["targets"], "level {level}");
        let off = ok("mirrors.beam", json!({"puzzle": p, "tilts": start}));
        assert!(
            off["hit"].as_array().unwrap().len() < p["targets"].as_array().unwrap().len(),
            "level {level}"
        );
    }
    let side = |k: usize| number(&all[k]["puzzle"]["size"]);
    assert_eq!((side(0), side(49)), (5, 9));
    let sizes: Vec<usize> = (0..50).map(side).collect();
    climbs("mirrors", "size", &sizes, true);
    let targets: Vec<usize> = all
        .iter()
        .map(|l| l["puzzle"]["targets"].as_array().unwrap().len())
        .collect();
    climbs("mirrors", "targets", &targets, true);
    assert_eq!((targets[0], targets[49]), (1, 3));
    let turns: Vec<usize> = all.iter().map(|l| number(&l["puzzle"]["turns"])).collect();
    climbs("mirrors", "mirrors on the way", &turns, true);
    assert!(fails(
        "mirrors.beam",
        json!({"puzzle": all[0]["puzzle"], "tilts": [2]})
    ));
}

#[test]
fn shape_fit_levels_fill_with_their_pieces() {
    let all = levels("shape_fit");
    let mut counts = vec![];
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let pieces = p["pieces"].as_array().unwrap();
        counts.push(pieces.len());
        assert!(
            pieces
                .iter()
                .all(|q| (3..=5).contains(&q.as_array().unwrap().len())),
            "level {level}"
        );
        let area = p["shape"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|&&ref v| *v == 1)
            .count();
        assert_eq!(
            area,
            pieces
                .iter()
                .map(|q| q.as_array().unwrap().len())
                .sum::<usize>(),
            "level {level}"
        );
        // every piece where the cut put it fills the shape; a piece laid on another doesn't fit, one
        // lifted is in the tray again
        let mut state = ok("shape_fit.start", json!({"puzzle": p}));
        for (i, put) in p["solution"].as_array().unwrap().iter().enumerate() {
            let mv = json!({"place": i, "turns": put["turns"], "at": put["at"]});
            state = play("shape_fit", p, &state, mv.clone());
            if i == 0 {
                let second = &p["solution"][1];
                let on_first = json!({"place": 1, "turns": second["turns"], "at": put["at"]});
                let refused = ok(
                    "shape_fit.move",
                    json!({"puzzle": p, "state": state, "move": on_first}),
                );
                assert_eq!(refused["error"]["code"], "no_fit", "level {level}");
                let lifted = play("shape_fit", p, &state, json!({"lift": 0}));
                assert_eq!(lifted["placed"][0], Value::Null, "level {level}");
                state = play("shape_fit", p, &lifted, mv);
            }
        }
        let facts = ok("shape_fit.result", json!({"puzzle": p, "state": state}));
        assert_eq!(facts["solved"], true, "level {level}");
        assert_eq!(number(&facts["area"]), area, "level {level}");
    }
    climbs("shape_fit", "pieces", &counts, true);
    assert_eq!((counts[0], counts[49]), (3, 8));
    let pars: Vec<usize> = all.iter().map(|l| number(&l["par_s"])).collect();
    climbs("shape_fit", "par seconds", &pars, true);
    // a piece turned and put back to the tray's way
    assert_eq!(
        ok(
            "shape_fit.turned",
            json!({"piece": [[0, 0], [0, 1]], "turns": 1})
        ),
        json!([[0, 0], [1, 0]])
    );
    assert_eq!(
        ok(
            "shape_fit.turned",
            json!({"piece": [[0, 0], [0, 1], [1, 0]], "turns": 4})
        ),
        json!([[0, 0], [0, 1], [1, 0]])
    );
    assert!(fails(
        "shape_fit.turned",
        json!({"piece": [[0, 25]], "turns": 1})
    ));
}

#[test]
fn every_day_has_a_board() {
    for game in [
        "arrow_escape",
        "light_toggle",
        "mirrors",
        "shape_fit",
        "lone_tile",
        "triples",
        "missing_piece",
        "what_comes_next",
        "equation",
        "trace",
    ] {
        let mut boards = HashSet::new();
        for day in 20_000..20_300u32 {
            for like in [1u32, 17, 33, 50] {
                let made = ok(&format!("{game}.daily"), json!({"day": day, "like": like}));
                if like == 33 {
                    boards.insert(made["puzzle"].to_string());
                }
            }
        }
        assert!(
            boards.len() > 250,
            "{game}: {} different boards in 300 days",
            boards.len()
        );
        let day = |d: u32| ok(&format!("{game}.daily"), json!({"day": d, "like": 25}));
        assert_eq!(day(20_000), day(20_000), "{game}");
        assert!(fails(
            &format!("{game}.daily"),
            json!({"day": 20_000, "like": 51})
        ));
        assert!(fails(&format!("{game}.level"), json!({"level": 0})));
        assert!(fails(&format!("{game}.level"), json!({"level": 51})));
    }
}

#[test]
fn stars_follow_each_games_fact() {
    // Arrow Escape: a star off for each blocked tap, one at the least
    for (mistakes, stars) in [(0, 3), (1, 2), (2, 1), (3, 1), (40, 1)] {
        assert_eq!(
            ok("arrow_escape.stars", json!({"mistakes": mistakes})),
            stars
        );
    }
    assert!(fails("arrow_escape.stars", json!({})));
    // Light Toggle and Mirrors: taps against the fewest, as Tube Sort's pours (3 at par, 2 within half again)
    for game in ["light_toggle", "mirrors"] {
        for (taps, stars) in [(4, 3), (5, 2), (6, 2), (7, 1)] {
            assert_eq!(
                ok(&format!("{game}.stars"), json!({"par": 4, "taps": taps})),
                stars,
                "{game}"
            );
        }
    }
    // Shape Fit: the time against the par (3 within it, 2 within twice it)
    for (ms, stars) in [(60_000, 3), (60_001, 2), (120_000, 2), (120_001, 1)] {
        assert_eq!(ok("shape_fit.stars", json!({"par_s": 60, "ms": ms})), stars);
    }
    // Lone Tile (misses), Trace (lives lost): a star off for each, one at the least
    for (game, key) in [("lone_tile", "misses"), ("trace", "lost")] {
        for (n, stars) in [(0, 3), (1, 2), (2, 1), (3, 1), (40, 1)] {
            assert_eq!(
                ok(&format!("{game}.stars"), json!({key: n})),
                stars,
                "{game}"
            );
        }
        assert!(fails(&format!("{game}.stars"), json!({})));
    }
    // Triples: the wrong picks and the hints taken together
    for (wrong, hints, stars) in [(0, 0, 3), (1, 0, 2), (0, 1, 2), (1, 1, 1), (5, 5, 1)] {
        assert_eq!(
            ok("triples.stars", json!({"wrong": wrong, "hints": hints})),
            stars
        );
    }
    // Missing Piece and What Comes Next: the puzzles not right
    for (game, key) in [("missing_piece", "puzzles"), ("what_comes_next", "rounds")] {
        for (of, right, stars) in [(8, 8, 3), (8, 7, 2), (8, 6, 1), (8, 2, 1), (3, 3, 3)] {
            assert_eq!(
                ok(&format!("{game}.stars"), json!({key: of, "right": right})),
                stars,
                "{game}"
            );
        }
    }
    // Equation: the try it was found on, of the tries there are, less a star a hint
    for (tries, max, hints, stars) in [
        (1, 6, 0, 3),
        (3, 6, 0, 3),
        (4, 6, 0, 2),
        (5, 6, 0, 2),
        (6, 6, 0, 1),
        (4, 8, 0, 3),
        (5, 8, 0, 2),
        (8, 8, 0, 1),
        (2, 6, 1, 2),
        (2, 6, 2, 1),
        (5, 6, 1, 1),
    ] {
        assert_eq!(
            ok(
                "equation.stars",
                json!({"tries": tries, "max_tries": max, "hints": hints})
            ),
            stars,
            "found on {tries} of {max} with {hints} hints"
        );
    }
}

// ---------------------------------------------------------------- Lone Tile, Triples, Missing Piece, What
// Comes Next, Equation and Trace

/// A setting inside La Promo's range for it (its `settings.py`).
fn between(game: &str, what: &str, v: usize, lo: usize, hi: usize) {
    assert!(
        (lo..=hi).contains(&v),
        "{game}: {what} {v} is not {lo} to {hi}"
    );
}

#[test]
fn the_six_games_settings_stay_in_la_promos_ranges_and_climb() {
    let (mut tiles, mut pieces, mut matrices, mut runs) = (vec![], vec![], vec![], vec![]);
    for level in 1..=LEVELS {
        let s = lone_tile::level_settings(level);
        between("lone_tile", "rounds", s.rounds, 3, 15);
        between("lone_tile", "first_pairs", s.first_pairs, 2, 12);
        tiles.push((s.rounds, s.first_pairs));
        let s = triples::level_settings(level);
        assert!([3, 4].contains(&s.features) && [9, 12, 15].contains(&s.table));
        assert_eq!(s.time_limit_s, 120, "La Promo's clock");
        assert!(s.hint_button);
        let s = missing_piece::level_settings(level);
        between("missing_piece", "puzzles", s.puzzles, 3, 12);
        between("missing_piece", "options", s.options, 3, 6);
        pieces.push((s.puzzles, s.options));
        let s = what_comes_next::level_settings(level);
        between("what_comes_next", "rounds", s.rounds, 3, 30);
        between("what_comes_next", "rules", s.rules, 1, 3);
        between("what_comes_next", "options", s.options, 3, 8);
        between("what_comes_next", "intruder_pct", s.intruder_pct, 0, 100);
        assert_eq!((s.time_limit_s, s.round_s), (300, 40), "La Promo's clocks");
        assert_eq!(s.intruder_pct % 5, 0);
        matrices.push((s.rounds, s.rules, s.options, s.intruder_pct));
        let (s, row) = equation::level_settings(level);
        between("equation", "tries", s.tries, 3, 8);
        assert!(row.length == 6 || row.length == 8);
        assert!(
            s.ops_allowed
                .iter()
                .all(|o| ["+", "-", "*", "/"].contains(&o.as_str()))
        );
        assert!(s.ops_allowed.contains(&"+".to_string()));
        let t = trace::level_settings(level);
        between("trace", "target", t.target, 5, 60);
        between("trace", "lives", t.lives, 1, 5);
        between("trace", "hazards", t.hazards, 0, 5);
        for (what, v) in [
            ("grid_4_from", t.grid_4_from),
            ("grid_5_from", t.grid_5_from),
            ("hex_from", t.hex_from),
            ("stretch_paths", t.stretch_paths),
            ("twist_from", t.twist_from),
        ] {
            between("trace", what, v, 0, 60);
        }
        for (what, v) in [("load_start", t.load_start), ("load_end", t.load_end)] {
            assert!(
                (1.0..=20.0).contains(&v) && v * 2.0 == (v * 2.0).round(),
                "trace {what} {v}"
            );
        }
        assert!(
            (0.0..=6.0).contains(&t.stretch_step)
                && t.stretch_step * 2.0 == (t.stretch_step * 2.0).round()
        );
        assert!(t.load_start <= t.load_end, "level {level}");
        between(
            "trace",
            "preview_base_ms",
            t.preview_base_ms as usize,
            0,
            3000,
        );
        assert_eq!(t.preview_base_ms % 50, 0);
        for (what, v) in [
            ("preview_per_line_ms", t.preview_per_line_ms),
            ("preview_per_line_end_ms", t.preview_per_line_end_ms),
        ] {
            between("trace", what, v as usize, 150, 1500);
            assert_eq!(v % 10, 0, "trace {what}");
        }
        between("trace", "twist_odds", t.twist_odds as usize, 0, 100);
        between("trace", "twist_two", t.twist_two as usize, 0, 100);
        assert_eq!((t.twist_odds % 5, t.twist_two % 5), (0, 0));
        between("trace", "twist_max", t.twist_max, 0, 2);
        // each bigger grid comes at a later path (La Promo's `grid_steps`)
        let steps: Vec<usize> = [t.grid_4_from, t.grid_5_from, t.hex_from]
            .into_iter()
            .filter(|&a| a > 0)
            .collect();
        assert!(
            steps.windows(2).all(|w| w[0] < w[1]),
            "level {level}: {steps:?}"
        );
        assert!(t.stretch_paths <= t.target, "level {level}");
        // a run at a good pace fits La Promo's 127 s clock with the room its CRM asks for (`run_s`, `ROOM`)
        let run_s = trace_run_s(&t);
        assert!(run_s <= 108, "level {level}: a run takes {run_s} s");
        runs.push((t.target, t.load_start, t.load_end, run_s));
    }
    // the way up: nothing gets easier from one level to the next
    let up = |what: &str, v: Vec<usize>| climbs("six", what, &v, true);
    up("lone tile rounds", tiles.iter().map(|t| t.0).collect());
    up("lone tile pairs", tiles.iter().map(|t| t.1).collect());
    up(
        "missing piece puzzles",
        pieces.iter().map(|t| t.0).collect(),
    );
    up(
        "missing piece options",
        pieces.iter().map(|t| t.1).collect(),
    );
    up(
        "what comes next rounds",
        matrices.iter().map(|t| t.0).collect(),
    );
    up(
        "what comes next rules",
        matrices.iter().map(|t| t.1).collect(),
    );
    up(
        "what comes next options",
        matrices.iter().map(|t| t.2).collect(),
    );
    up(
        "what comes next intruders",
        matrices.iter().map(|t| t.3).collect(),
    );
    up("trace paths", runs.iter().map(|t| t.0).collect());
    // (the seconds a run takes at a good pace follow the paths and their loads, which round: a dip of 2 s or so)
    let secs: Vec<i64> = runs.iter().map(|t| t.3).collect();
    assert!(
        secs.windows(2).all(|w| w[1] >= w[0] - 2) && secs[49] > 2 * secs[0],
        "trace runs: {secs:?}"
    );
    assert!(
        runs.windows(2)
            .all(|w| w[0].1 <= w[1].1 && w[0].2 <= w[1].2),
        "trace loads climb"
    );
    assert_eq!(tiles[0], (3, 2));
    assert_eq!(tiles[49], (10, 6));
    assert_eq!(pieces[0], (3, 3));
    assert_eq!(pieces[49], (10, 6));
    assert_eq!(matrices[0], (3, 1, 3, 0));
    assert_eq!(matrices[49], (8, 3, 8, 40));
    // Triples: more triples on the table first, then fewer, then four features
    let stage = |l| triples::level_settings(l);
    assert_eq!(
        (stage(1).features, stage(1).table, stage(1).show_count),
        (3, 15, true)
    );
    assert_eq!(
        (stage(50).features, stage(50).table, stage(50).show_count),
        (4, 9, false)
    );
    let hard = |l| {
        let s = stage(l);
        (s.features, 100 - s.table)
    };
    assert!(
        (2..=LEVELS).all(|l| hard(l - 1) <= hard(l)),
        "triples: tables never get easier"
    );
    let goals: Vec<usize> = (1..=LEVELS).map(triples::goal).collect();
    climbs("triples", "goal", &goals, true);
    assert_eq!((goals[0], goals[49]), (4, 8));
    // Equation: the row, the operations and the tries
    let rows: Vec<(usize, bool, bool)> = (1..=LEVELS)
        .map(|l| {
            let r = equation::level_settings(l).1;
            (r.length, !r.starter, !r.show_eq)
        })
        .collect();
    let pill = |r: &(usize, bool, bool)| {
        (if r.0 == 8 { 20 } else { 0 }) + if r.1 { 10 } else { 0 } + if r.2 { 8 } else { 0 }
    };
    assert!(
        rows.windows(2).all(|w| pill(&w[0]) <= pill(&w[1])),
        "equation rows: {rows:?}"
    );
    assert_eq!(
        (pill(&rows[0]), pill(&rows[49])),
        (0, 38),
        "from La Promo's Monday to its Sunday"
    );
    let ops: Vec<usize> = (1..=LEVELS)
        .map(|l| equation::level_settings(l).0.ops_allowed.len())
        .collect();
    climbs("equation", "operations", &ops, true);
    assert_eq!((ops[0], ops[49]), (2, 4));
    let tries: Vec<usize> = (1..=LEVELS)
        .map(|l| equation::level_settings(l).0.tries)
        .collect();
    climbs("equation", "tries (fewer)", &tries, false);
    assert_eq!((tries[0], tries[49]), (8, 6));
}

/// La Promo's `Settings.run_s` for Trace (`apps/api/app/games/trace/settings.py`): a whole run at a good
/// pace, in seconds.
fn trace_run_s(s: &trace::Settings) -> i64 {
    let round_ms = |index: usize| -> i64 {
        let load = s.load_at(index);
        let loops = if s.revisit {
            0.3 * (load - 4.0).max(0.0)
        } else {
            0.0
        };
        let rest = load - 1.5 * loops;
        let kind = s.grid_at(index);
        let most = match kind {
            "3" => 8.0,
            "4" => 12.0,
            "5" => 14.0,
            _ => 16.0,
        };
        let dots = f64::min(most, 1.3 * rest + 0.7 + loops);
        let lines = ((0.85 * rest + 0.2).round() as i64).max(1) as usize;
        let steps = dots.round() as usize - 1;
        let show = match s.preview.as_str() {
            "whole" => s.preview_ms(index, lines),
            "draw" => (steps.max(1) as i64 - 1) * s.step_ms + s.preview_ms(index, lines),
            _ => steps.max(1) as i64 * s.step_ms,
        };
        (if index > 0 { 300 } else { 0 })
            + 250
            + show
            + 600
            + (250.0 * dots + 1000.0 * loops).round() as i64
    };
    ((0..s.target).map(round_ms).sum::<i64>() as f64 / 1000.0).round() as i64
}

/// The `result` of a game played to its end, after every move in `moves`.
fn played(game: &str, puzzle: &Value, moves: &[(Value, i64)]) -> (Value, Value) {
    let mut state = ok(&format!("{game}.start"), json!({"puzzle": puzzle}));
    for (mv, at) in moves {
        state = play_at(game, puzzle, &state, mv.clone(), *at);
    }
    let facts = ok(
        &format!("{game}.result"),
        json!({"puzzle": puzzle, "state": state}),
    );
    (state, facts)
}

fn play_at(game: &str, puzzle: &Value, state: &Value, mv: Value, at: i64) -> Value {
    let moved = ok(
        &format!("{game}.move"),
        json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": at}),
    );
    assert!(moved.get("error").is_none(), "{game} {mv}: {moved}");
    moved["state"].clone()
}

#[test]
fn lone_tile_levels_clear_with_no_miss() {
    let all = levels("lone_tile");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let s = lone_tile::level_settings(level as u32);
        let rounds = p["rounds"].as_array().unwrap();
        assert_eq!(rounds.len(), s.rounds, "level {level}");
        assert_eq!(l["time_limit_s"], 180);
        for (i, r) in rounds.iter().enumerate() {
            assert_eq!(
                r["tiles"].as_array().unwrap().len(),
                2 * (s.first_pairs + i) + 1,
                "level {level} round {i}"
            );
        }
        let taps: Vec<(Value, i64)> = rounds
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    json!({"round": i, "tile": r["lone"]}),
                    1500 * (i as i64 + 1),
                )
            })
            .collect();
        let (state, facts) = played("lone_tile", p, &taps);
        assert_eq!(
            (
                state["finished"].clone(),
                facts["found"].clone(),
                facts["misses"].clone()
            ),
            (json!(true), json!(s.rounds), json!(0)),
            "level {level}"
        );
    }
}

#[test]
fn triples_levels_have_a_triple_to_find_until_the_goal() {
    let all = levels("triples");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let s = triples::level_settings(level as u32);
        let goal = number(&l["goal"]);
        assert_eq!(goal, triples::goal(level as u32));
        assert_eq!(
            (
                number(&p["features"]),
                number(&p["base"]),
                p["show_count"].clone()
            ),
            (s.features, s.table, json!(s.show_count)),
            "level {level}"
        );
        assert_eq!(
            (number(&p["time_limit_s"]), number(&l["time_limit_s"])),
            (120, 120)
        );
        let mut state = ok("triples.start", json!({"puzzle": p}));
        for n in 0..goal {
            let table: Vec<usize> =
                ok("triples.view", json!({"puzzle": p, "state": state}))["table"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(number)
                    .collect();
            let (cards, features) = (table.len(), number(&p["features"]));
            let digit = |card: usize, f: usize| card / 3usize.pow(f as u32) % 3;
            let slots = (0..cards)
                .flat_map(|a| {
                    (a + 1..cards).flat_map(move |b| (b + 1..cards).map(move |c| [a, b, c]))
                })
                .find(|s| {
                    (0..features)
                        .all(|f| s.iter().map(|&i| digit(table[i], f)).sum::<usize>() % 3 == 0)
                })
                .unwrap_or_else(|| panic!("level {level}: a table with no triple"));
            state = play_at(
                "triples",
                p,
                &state,
                json!({"type": "pick", "slots": slots}),
                4000 * (n as i64 + 1),
            );
        }
        let facts = ok("triples.result", json!({"puzzle": p, "state": state}));
        assert_eq!(
            (
                number(&facts["found"]),
                number(&facts["wrong"]),
                number(&facts["hints"])
            ),
            (goal, 0, 0),
            "level {level}"
        );
    }
    let tables: Vec<usize> = all.iter().map(|l| number(&l["puzzle"]["base"])).collect();
    assert_eq!((tables[0], tables[49]), (15, 9));
}

#[test]
fn missing_piece_levels_clear_with_every_pick_right() {
    let all = levels("missing_piece");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let s = missing_piece::level_settings(level as u32);
        let pieces = p["puzzles"].as_array().unwrap();
        assert_eq!(pieces.len(), s.puzzles, "level {level}");
        assert_eq!(
            (number(&l["need"]), l["time_limit_s"].clone()),
            (missing_piece::need(s.puzzles), json!(240))
        );
        assert!(
            number(&l["need"]) < s.puzzles && number(&l["need"]) * 2 > s.puzzles,
            "level {level}: need {}",
            l["need"]
        );
        assert!(
            pieces
                .iter()
                .all(|x| x["options"].as_array().unwrap().len() == s.options),
            "level {level}"
        );
        let picks: Vec<(Value, i64)> = pieces
            .iter()
            .enumerate()
            .map(|(i, x)| {
                (
                    json!({"index": i, "choice": x["answer"]}),
                    2000 * (i as i64 + 1),
                )
            })
            .collect();
        let (state, facts) = played("missing_piece", p, &picks);
        assert_eq!(
            (
                state["finished"].clone(),
                number(&facts["right"]),
                number(&facts["puzzles"])
            ),
            (json!(true), s.puzzles, s.puzzles),
            "level {level}"
        );
    }
}

#[test]
fn what_comes_next_levels_clear_with_every_answer_right() {
    let all = levels("what_comes_next");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let s = what_comes_next::level_settings(level as u32);
        let matrices = p["puzzles"].as_array().unwrap();
        assert_eq!(matrices.len(), s.rounds, "level {level}");
        let intruders = matrices.iter().filter(|m| m["kind"] == "intruder").count();
        assert_eq!(intruders, s.intruder_rounds(), "level {level}");
        assert_ne!(
            matrices[0]["kind"], "intruder",
            "the first puzzle is never an intruder"
        );
        assert_eq!(
            (
                number(&l["need"]),
                number(&p["time_limit_s"]),
                number(&p["round_s"])
            ),
            (what_comes_next::need(s.rounds), 300, 40)
        );
        for m in matrices {
            if m["kind"] == "complete" {
                assert_eq!(
                    m["options"].as_array().unwrap().len(),
                    s.options,
                    "level {level}"
                );
            }
            assert_eq!(
                m["rules"].as_array().unwrap().len(),
                s.rules,
                "level {level}"
            );
        }
        let mut state = ok("what_comes_next.start", json!({"puzzle": p}));
        let mut clock = 0;
        for (i, m) in matrices.iter().enumerate() {
            let pick = if m["kind"] == "complete" {
                json!({"index": i, "choice": m["answer"]})
            } else {
                json!({"index": i, "cell": m["cell"]})
            };
            state = play_at("what_comes_next", p, &state, pick, clock + 3000);
            if i + 1 < matrices.len() {
                state = play_at(
                    "what_comes_next",
                    p,
                    &state,
                    json!({"type": "next"}),
                    clock + 3500,
                );
                clock += 3000;
            }
        }
        let facts = ok(
            "what_comes_next.result",
            json!({"puzzle": p, "state": state}),
        );
        assert_eq!(
            (
                state["finished"].clone(),
                number(&facts["right"]),
                facts["end"].clone()
            ),
            (json!(true), s.rounds, json!("done")),
            "level {level}"
        );
    }
}

#[test]
fn equation_levels_are_made_alone_and_found_in_one_try() {
    let all = levels("equation");
    let mut lengths = vec![];
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let (s, row) = equation::level_settings(level as u32);
        assert_eq!(l["time_limit_s"], 240);
        assert_eq!(
            (
                number(&p["max_tries"]),
                number(&p["length"]),
                p["show_eq"].clone(),
                p["starter"].is_string()
            ),
            (s.tries, row.length, json!(row.show_eq), row.starter),
            "level {level}"
        );
        let text = p["equation"].as_str().unwrap();
        assert_eq!(text.len(), row.length, "level {level}");
        assert!(
            equation::check(text, &['+', '-', '*', '/']).is_none(),
            "level {level}: {text}"
        );
        let ops: Vec<char> = s
            .ops_allowed
            .iter()
            .map(|o| o.chars().next().unwrap())
            .collect();
        assert!(
            equation::check(text, &ops).is_none(),
            "level {level}: {text} uses an operation that is off"
        );
        assert_ne!(
            p["starter"].as_str(),
            Some(text),
            "the first guess is never the answer"
        );
        let (state, facts) = played("equation", p, &[(json!({"guess": text}), 5000)]);
        assert_eq!(
            (state["solved"].clone(), facts["solved"].clone()),
            (json!(true), json!(true)),
            "level {level}"
        );
        assert_eq!(
            number(&facts["tries"]),
            1 + number(&facts["given"]),
            "level {level}"
        );
        lengths.push(row.length);
    }
    assert_eq!((lengths[0], lengths[49]), (6, 8));
    // `make` with no `content` at all draws the day's equation itself
    let alone = ok("equation.make", json!({"seed": 7, "settings": {}}));
    assert_eq!(alone["length"], 6);
    assert!(equation::is_equation(alone["equation"].as_str().unwrap()));
    assert_eq!(
        alone,
        ok(
            "equation.make",
            json!({"seed": 7, "settings": {}, "content": null})
        )
    );
    assert_eq!(alone, ok("equation.make", json!({"seed": 7})));
    assert_ne!(
        alone["equation"],
        ok("equation.make", json!({"seed": 8}))["equation"]
    );
    let eight = ok(
        "equation.make",
        json!({"seed": 7, "content": {"row": {"length": 8, "starter": false, "show_eq": true}}}),
    );
    assert_eq!(
        (
            eight["length"].clone(),
            eight["starter"].clone(),
            eight["show_eq"].clone()
        ),
        (json!(8), json!(null), json!(true))
    );
}

#[test]
fn trace_levels_trace_to_the_end() {
    let all = levels("trace");
    for (k, l) in all.iter().enumerate() {
        let (level, p) = (k + 1, &l["puzzle"]);
        let s = trace::level_settings(level as u32);
        let rounds = p["rounds"].as_array().unwrap();
        assert_eq!(
            (rounds.len(), l["time_limit_s"].clone(), p["lives"].clone()),
            (s.target, json!(127), json!(3)),
            "level {level}"
        );
        assert!(
            p["spares"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| x.as_array().unwrap().len() == 2),
            "a spare path for each life after the first"
        );
        for (i, r) in rounds.iter().enumerate() {
            assert_eq!(r["kind"], s.grid_at(i), "level {level} path {i}");
            if s.hazards == 0 {
                assert!(r["hazards"].as_array().unwrap().is_empty());
            }
        }
        let mut state = ok("trace.start", json!({"puzzle": p}));
        let mut since = 0;
        for (i, r) in rounds.iter().enumerate() {
            let before = 250
                + number(&r["show_ms"]) as i64
                + if state["waived"] == true {
                    0
                } else {
                    number(&r["gap_ms"]) as i64 - 250 + if r["turn"].is_null() { 0 } else { 850 }
                };
            let mut trail: Vec<Value> = r["path"].as_array().unwrap().clone();
            if r["back"] == true {
                trail.reverse();
            }
            state = play_at(
                "trace",
                p,
                &state,
                json!({"round": i, "try": 0, "trail": trail}),
                since + before,
            );
            since += before;
        }
        let facts = ok("trace.result", json!({"puzzle": p, "state": state}));
        assert_eq!(
            (
                number(&facts["traced"]),
                number(&facts["lost"]),
                state["finished"].clone()
            ),
            (s.target, 0, json!(true)),
            "level {level}"
        );
    }
    let paths: Vec<usize> = all
        .iter()
        .map(|l| l["puzzle"]["rounds"].as_array().unwrap().len())
        .collect();
    assert_eq!((paths[0], paths[49]), (5, 12));
    let grids = |l: &Value| -> Vec<String> {
        l["puzzle"]["rounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["kind"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(
        grids(&all[0]).iter().all(|g| g == "3"),
        "the first level stays on the 3 × 3 grid"
    );
    assert!(
        grids(&all[49]).contains(&"hex".to_string()),
        "the last reaches the hexagon"
    );
}

#[test]
fn the_six_games_levels_are_the_same_every_time_and_differ_between_games_and_days() {
    for game in [
        "lone_tile",
        "triples",
        "missing_piece",
        "what_comes_next",
        "equation",
        "trace",
    ] {
        let a = ok(&format!("{game}.level"), json!({"level": 20}));
        assert_eq!(
            a,
            ok(&format!("{game}.level"), json!({"level": 20})),
            "{game}"
        );
        assert_ne!(
            a["puzzle"],
            ok(&format!("{game}.level"), json!({"level": 21}))["puzzle"],
            "{game}"
        );
        let d =
            |day: u32, like: u32| ok(&format!("{game}.daily"), json!({"day": day, "like": like}));
        assert_eq!(d(20_000, 20), d(20_000, 20), "{game}");
        assert_ne!(d(20_000, 20)["puzzle"], d(20_001, 20)["puzzle"], "{game}");
        assert!(
            fails(&format!("{game}.daily"), json!({"day": 20_000})),
            "{game}: no `like`"
        );
        assert!(
            fails(&format!("{game}.daily"), json!({"like": 20})),
            "{game}: no `day`"
        );
    }
}

/// `trace.judge` is the rules' own verdict on a stroke so far (what `trace.move` judges a stroke by), for the screen to
/// ask as the finger reaches each dot: from both ends unless the direction or a `back` twist says one.
#[test]
fn trace_judge_says_how_a_stroke_stands() {
    let judge = |direction: &str, round: &Value, trail: &[Value]| -> String {
        ok(
            "trace.judge",
            json!({"puzzle": {"direction": direction}, "round": round, "trail": trail}),
        )
        .as_str()
        .unwrap()
        .to_string()
    };
    let mut hazards_seen = 0;
    for level in [1, 8, 20, 29, 36, 44, 50] {
        let puzzle = ok("trace.level", json!({"level": level}))["puzzle"].clone();
        let state = ok("trace.start", json!({"puzzle": puzzle}));
        let round = ok("trace.view", json!({"puzzle": puzzle, "state": state}))["round"].clone();
        let path = round["path"].as_array().unwrap().clone();
        let (first, last) = (path[0].clone(), path[path.len() - 1].clone());
        let mut back_path = path.clone();
        back_path.reverse();
        for direction in ["either", "order", "reverse"] {
            let from = if round["back"] == true {
                "reverse"
            } else {
                direction
            };
            let (first_ok, last_ok) = (from != "reverse", from != "order");
            let want = |ok: bool| if ok { "done" } else { "start" };
            assert_eq!(
                judge(direction, &round, &path),
                want(first_ok),
                "level {level} {direction}: the path itself"
            );
            assert_eq!(
                judge(direction, &round, &back_path),
                want(last_ok),
                "level {level} {direction}: the path backwards"
            );
            if first_ok {
                // a stroke so far, the path and a dot too many, a line left out
                assert_eq!(
                    judge(direction, &round, &path[..2]),
                    if path.len() > 2 { "lifted" } else { "done" },
                    "level {level} {direction}"
                );
                let longer: Vec<Value> = path.iter().cloned().chain([first.clone()]).collect();
                assert_eq!(
                    judge(direction, &round, &longer),
                    "extra",
                    "level {level} {direction}"
                );
                assert_eq!(
                    judge(direction, &round, &path[..1]),
                    "lifted",
                    "level {level} {direction}: a finger on the first dot"
                );
                if path.len() > 3
                    && round["hazards"].as_array().unwrap().is_empty()
                    && !path[2..].contains(&first)
                {
                    let jump = [first.clone(), path[2].clone()];
                    let is_line = path.windows(2).any(|w| {
                        (w[0] == jump[0] && w[1] == jump[1]) || (w[0] == jump[1] && w[1] == jump[0])
                    });
                    assert_eq!(
                        judge(direction, &round, &jump),
                        if is_line { "lifted" } else { "wrong" },
                        "level {level} {direction}: a line skipped"
                    );
                }
            }
            // off the ends allowed: the second dot, which is neither end
            if path.len() > 3
                && path[1] != first
                && path[1] != last
                && !round["hazards"].as_array().unwrap().contains(&path[1])
            {
                assert_eq!(
                    judge(direction, &round, &path[1..2]),
                    "start",
                    "level {level} {direction}"
                );
            }
            for hazard in round["hazards"].as_array().unwrap() {
                hazards_seen += 1;
                assert_eq!(
                    judge(direction, &round, std::slice::from_ref(hazard)),
                    "hazard",
                    "level {level} {direction}"
                );
                assert_eq!(
                    judge(
                        direction,
                        &round,
                        &[
                            if first_ok {
                                first.clone()
                            } else {
                                last.clone()
                            },
                            hazard.clone()
                        ]
                    ),
                    "hazard",
                    "level {level} {direction}"
                );
            }
        }
        assert_eq!(
            judge("either", &round, &[]),
            "lifted",
            "level {level}: no dot yet"
        );
    }
    assert!(hazards_seen > 0, "a level with coal was tried");
    // the same verdict as the run's own `move`: a stroke lifted early is a miss with that reason
    let puzzle = ok("trace.level", json!({"level": 1}))["puzzle"].clone();
    let state = ok("trace.start", json!({"puzzle": puzzle}));
    let round = ok("trace.view", json!({"puzzle": puzzle, "state": state}))["round"].clone();
    let partial = round["path"].as_array().unwrap()[..2].to_vec();
    let before = 250 + number(&round["show_ms"]) as i64;
    let miss = ok(
        "trace.move",
        json!({"puzzle": puzzle, "state": state, "move": {"round": 0, "try": 0, "trail": partial}, "elapsed_ms": before}),
    );
    assert_eq!(miss["answer"]["why"], judge("either", &round, &partial));
    // a round that isn't a path of its grid, a direction nobody knows
    assert!(fails(
        "trace.judge",
        json!({"puzzle": {"direction": "either"}, "round": {}, "trail": []})
    ));
    assert!(fails(
        "trace.judge",
        json!({"puzzle": {"direction": "sideways"}, "round": round, "trail": []})
    ));
    let mut off = round.clone();
    off["path"] = json!([0, 99]);
    assert!(fails(
        "trace.judge",
        json!({"puzzle": {}, "round": off, "trail": []})
    ));
    // the whole puzzle may be sent, or none (`either`)
    assert_eq!(
        ok(
            "trace.judge",
            json!({"puzzle": puzzle, "round": round, "trail": round["path"]})
        ),
        "done"
    );
    assert_eq!(
        ok(
            "trace.judge",
            json!({"round": round, "trail": round["path"]})
        ),
        "done"
    );
}

/// Mossgrid's Safe Sweep boards play by La Promo's rules (since 0.5.1): the board is the day with
/// `lives` 2, so the third mine ends it and opening every safe cell clears it.
#[test]
fn safe_sweep_boards_play_by_la_promos_lives() {
    for level in [1, 25, 50] {
        let b = ok("safe_sweep.level", json!({"level": level}));
        let mines: Vec<usize> = b["mines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| number(m))
            .collect();
        let n = number(&b["rows"]) * number(&b["cols"]);
        let day = json!({"rows": b["rows"], "cols": b["cols"], "asked": mines.len(), "mines": mines,
            "start": b["start"], "time_limit_s": 900, "lives": 2, "chording": true});
        let start = ok("safe_sweep.start", json!({"puzzle": day}));

        let mut state = start.clone();
        for (k, &m) in mines.iter().take(3).enumerate() {
            let a = ok(
                "safe_sweep.move",
                json!({"puzzle": day, "state": state, "move": {"open": m}}),
            );
            state = a["state"].clone();
            assert_eq!(
                a["finished"],
                json!(k == 2),
                "level {level}: mine {}",
                k + 1
            );
            assert_eq!(state["won"], json!(false));
        }

        let mut state = start;
        for k in (0..n).filter(|k| !mines.contains(k)) {
            if state["opened"].as_array().unwrap().contains(&json!(k)) {
                continue;
            }
            state = play("safe_sweep", &day, &state, json!({"open": k}));
        }
        assert_eq!(
            (state["finished"].clone(), state["won"].clone()),
            (json!(true), json!(true)),
            "level {level}"
        );
    }
}
