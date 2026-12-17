//! Mossgrid's Arrow Escape, Light Toggle, Mirrors and Shape Fit, which it plays by La Promo's rules
//! (the contract's `make`, `start`, `move`, `result`): its 50 levels and its dailies, made from a seed
//! and La Promo's settings by `<game>.level` and `<game>.daily`. Every level is cleared from the
//! puzzle alone, the par is the true fewest (for Mirrors by trying every set of tilts), and the
//! curves climb. The rules themselves are tested against La Promo's Python in `tests/contract/`.

use game_engine::{LEVELS, call};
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
    for game in ["arrow_escape", "light_toggle", "mirrors", "shape_fit"] {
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
}
