//! Unjam, Waterworks, 2048 Sprint, Make 24, Code Breaker and Mini Golf (their rules checked
//! against Python in parity.rs): every level made and won by its solution, a broken one failing,
//! the same every time, and the JSON calls.

use games_engine::{
    LEVELS, call, code_breaker, make_24, mini_golf, sprint_2048, unjam, waterworks,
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

/// Every level made, the slowest time printed.
fn timed<T>(game: &str, limit_ms: u64, make: impl Fn(u32) -> T, each: impl Fn(u32, T)) {
    let mut worst = (Duration::ZERO, 0);
    for level in 1..=LEVELS {
        let start = Instant::now();
        let made = make(level);
        worst = worst.max((start.elapsed(), level));
        each(level, made);
    }
    println!("{game}: slowest level {} in {:?}", worst.1, worst.0);
    assert!(
        worst.0 < Duration::from_millis(limit_ms),
        "{game} level {} took {:?}",
        worst.1,
        worst.0
    );
}

#[test]
fn unjam_levels_are_won_in_the_fewest_moves() {
    timed("unjam", 2000, unjam::level, |level, b| {
        let (n, vs, walls) = (b.size, &b.vehicles, &b.walls);
        let fewest = unjam::solve(n, vs, walls, &b.start, 1_000_000).expect("a way out");
        assert_eq!(fewest.len(), b.optimal, "level {level}");
        assert!(
            !b.fallback && b.optimal >= 3,
            "level {level}: {} moves",
            b.optimal
        );
        let played =
            unjam::replay(n, vs, walls, &b.start, &unjam::encode(&b.solution), true).unwrap();
        assert!(played.out && played.moves == b.optimal, "level {level}");
        let short = unjam::encode(&b.solution[..b.optimal - 1]);
        assert!(
            !unjam::replay(n, vs, walls, &b.start, &short, true)
                .unwrap()
                .out
        );
    });
    let hardest: Vec<usize> = [10, 25, 40, 50].map(|l| unjam::level(l).optimal).to_vec();
    println!("unjam fewest moves at levels 10, 25, 40, 50: {hardest:?}");
    assert!(unjam::level(1).optimal <= 6 && unjam::level(50).optimal >= 12);
    assert_eq!(unjam::level(9), unjam::level(9));
    assert_eq!(unjam::daily(20_000, 20), unjam::daily(20_000, 20));
    assert_ne!(
        unjam::daily(20_000, 20).start,
        unjam::daily(20_001, 20).start
    );
}

#[test]
fn unjam_json() {
    let b = ok("unjam.level", json!({"level": 3}));
    let board = json!({"size": b["size"], "vehicles": b["vehicles"], "walls": b["walls"]});
    let with = |extra: Value| {
        let mut a = board.clone();
        a.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        a
    };
    let log: String = b["solution"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| format!("{}{}", (b'a' + s[0].as_u64().unwrap() as u8) as char, s[1]))
        .collect();
    let played = ok(
        "unjam.replay",
        with(json!({"start": b["start"], "log": log})),
    );
    assert_eq!(played["out"], true);
    assert_eq!(played["moves"], b["optimal"]);
    assert_eq!(
        ok(
            "unjam.replay",
            with(json!({"start": b["start"], "log": "-"}))
        ),
        Value::Null
    );
    let first = &b["solution"][0];
    let after = ok(
        "unjam.slide",
        with(json!({"pos": b["start"], "vehicle": first[0], "to": first[1]})),
    );
    assert_eq!(after[first[0].as_u64().unwrap() as usize], first[1]);
    let range = ok(
        "unjam.range",
        with(json!({"pos": b["start"], "vehicle": 0})),
    );
    assert!(range[0].as_u64() <= range[1].as_u64());
    let fewest = ok("unjam.solve", with(json!({"pos": b["start"]})));
    assert_eq!(
        fewest.as_array().unwrap().len() as u64,
        b["optimal"].as_u64().unwrap()
    );
    assert_eq!(ok("unjam.stars", json!({"optimal": 5, "moves": 5})), 3);
    assert!(fails(
        "unjam.range",
        with(json!({"pos": b["start"], "vehicle": 99}))
    ));
    assert!(fails(
        "unjam.slide",
        with(json!({"pos": [0], "vehicle": 0, "to": 1}))
    ));
    assert!(fails(
        "unjam.solve",
        json!({"size": 9, "vehicles": [{"across": true, "len": 2, "line": 2}], "walls": [], "pos": [0]})
    ));
    assert!(fails(
        "unjam.solve",
        json!({"size": 6, "vehicles": [{"across": false, "len": 2, "line": 2}], "walls": [], "pos": [0]})
    ));
    assert!(fails("unjam.level", json!({"level": 51})));
}

#[test]
fn waterworks_levels_are_solved_as_built() {
    timed("waterworks", 300, waterworks::level, |level, (b, _)| {
        let n = b.size * b.size;
        assert!(
            !waterworks::check(b.size, &b.tiles, &vec![0; n]).solved,
            "level {level}"
        );
        let turns: Vec<usize> = (0..n)
            .map(|k| waterworks::right_turns(b.tiles[k], b.built[k]).unwrap())
            .collect();
        assert!(
            waterworks::check(b.size, &b.tiles, &turns).solved,
            "level {level}"
        );
        assert_eq!(waterworks::hint(&b, &turns), None);
        let [cell, quarters] = waterworks::hint(&b, &vec![0; n]).unwrap();
        assert_eq!(
            cell, b.route[0],
            "level {level}: the first hint is the tank's tile"
        );
        assert_eq!(waterworks::rotate(b.tiles[cell], quarters), b.built[cell]);
        let mut broken = turns.clone();
        broken[0] = 0; // the tank's tile starts dry
        assert!(
            !waterworks::check(b.size, &b.tiles, &broken).solved,
            "level {level} broken"
        );
    });
    assert_eq!(waterworks::level(1).0.size, 5);
    assert_eq!(waterworks::level(50).0.size, 8);
    assert_eq!(waterworks::level(7), waterworks::level(7));
    assert_eq!(waterworks::daily(20_000, 30), waterworks::daily(20_000, 30));
}

#[test]
fn waterworks_json() {
    let b = ok("waterworks.level", json!({"level": 2}));
    let n = b["tiles"].as_array().unwrap().len();
    let args = json!({"size": b["size"], "tiles": b["tiles"], "turns": vec![0; n]});
    assert_eq!(ok("waterworks.check", args.clone())["solved"], false);
    let mut hint_args = args.clone();
    hint_args["built"] = b["built"].clone();
    hint_args["route"] = b["route"].clone();
    assert_eq!(ok("waterworks.hint", hint_args)[0], b["route"][0]);
    let check = ok(
        "waterworks.check",
        json!({"size": 2, "tiles": [10, 12, 0, 3], "turns": [0, 0, 0, 0]}),
    );
    assert_eq!(check, json!({"wet": [0, 1, 3], "solved": true}));
    assert!(fails(
        "waterworks.check",
        json!({"size": 2, "tiles": [10, 12, 0], "turns": [0, 0, 0]})
    ));
    assert!(fails(
        "waterworks.check",
        json!({"size": 2, "tiles": [10, 12, 0, 16], "turns": [0, 0, 0, 0]})
    ));
    assert_eq!(
        ok("waterworks.stars", json!({"par_s": 20, "ms": 50_000})),
        1
    );
}

#[test]
fn sprint_2048_levels_are_won_by_the_bot() {
    timed("sprint_2048", 300, sprint_2048::level, |level, l| {
        let mut state = sprint_2048::new_game(l.size, l.seed, l.four_pct);
        assert_eq!(state.board, l.board);
        for (i, &d) in l.solution.iter().enumerate() {
            let has = state.board.iter().any(|&v| v >= l.target);
            assert!(
                !has,
                "level {level}: the target before the bot's last move ({i})"
            );
            let played = sprint_2048::play(l.size, l.seed, l.four_pct, &state, d);
            assert!(played.moved);
            state = played.state;
        }
        assert!(state.board.iter().any(|&v| v >= l.target), "level {level}");
        assert!(
            l.par == l.solution.len() && l.par <= l.moves,
            "level {level}"
        );
    });
    let targets: Vec<(u32, usize)> = [1, 10, 20, 35, 50]
        .map(|l| {
            let x = sprint_2048::level(l);
            (x.target, x.par)
        })
        .to_vec();
    println!("2048 (target, bot moves) at levels 1, 10, 20, 35, 50: {targets:?}");
    assert_eq!(sprint_2048::level(50).target, 512);
    assert_eq!(sprint_2048::level(4), sprint_2048::level(4));
    // the same tiles whatever came before: a new tile depends on the seed and its number only
    let a = sprint_2048::spawn(&[0; 16], 9, 5, 10);
    assert_eq!(a, sprint_2048::spawn(&[0; 16], 9, 5, 10));
    assert_ne!(a, sprint_2048::spawn(&[0; 16], 9, 6, 10));
}

#[test]
fn sprint_2048_json() {
    let l = ok("sprint_2048.level", json!({"level": 1}));
    let game = json!({"size": l["size"], "seed": l["seed"], "four_pct": l["four_pct"]});
    let state = ok("sprint_2048.new_game", game.clone());
    assert_eq!(state["board"], l["board"]);
    let mut args = game.clone();
    args["state"] = state;
    args["dir"] = json!(sprint_2048::DIRS[l["solution"][0].as_u64().unwrap() as usize]);
    let played = ok("sprint_2048.play", args.clone());
    assert_eq!(played["moved"], true);
    assert_eq!(played["state"]["used"], 1);
    args["dir"] = json!("sideways");
    assert!(fails("sprint_2048.play", args.clone()));
    args["dir"] = json!("up");
    args["state"]["board"] = json!(vec![3; 16]);
    assert!(fails("sprint_2048.play", args));
    let stuck = ok(
        "sprint_2048.play",
        json!({"size": 2, "seed": 1, "four_pct": 10, "dir": "left",
               "state": {"board": [2, 4, 4, 2], "spawns": 2, "score": 0, "used": 0}}),
    );
    assert_eq!(
        (stuck["moved"].clone(), stuck["can_move"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(ok("sprint_2048.stars", json!({"par": 40, "moves": 61})), 1);
}

#[test]
fn make_24_levels_have_answers() {
    timed("make_24", 300, make_24::level, |level, l| {
        assert_eq!(l.puzzles.len(), 5, "level {level}");
        let rules = make_24::Rules::of(l.target, &l.ops, l.fractions);
        let mut solver = make_24::Solver::new(rules);
        for p in &l.puzzles {
            let found = solver.solve(&p.numbers).unwrap();
            assert_eq!(
                (found.ways, &found.answer),
                (p.ways, &p.answer),
                "level {level}"
            );
            assert_eq!(make_24::difficulty(p.ways), p.difficulty);
            let steps = make_24::check(&p.answer, &p.numbers, &rules).unwrap();
            assert_eq!(steps.last().unwrap().result, make_24::Q::int(24));
            let broken = p.answer.replacen(['+', '*'], "-", 1);
            assert!(broken == p.answer || make_24::check(&broken, &p.numbers, &rules).is_err());
        }
    });
    let hard = make_24::level(50)
        .puzzles
        .iter()
        .filter(|p| p.difficulty == "hard")
        .count();
    assert!(
        hard >= 3
            && make_24::level(1)
                .puzzles
                .iter()
                .all(|p| p.difficulty == "easy")
    );
    assert_eq!(make_24::level(20), make_24::level(20));
    assert_eq!(make_24::daily(20_000, 20), make_24::daily(20_000, 20));
}

#[test]
fn make_24_json() {
    let rules = json!({"target": 24, "ops": ["+", "-", "*", "/"], "fractions": false});
    let mut args = rules.clone();
    args["numbers"] = json!([3, 3, 8, 8]);
    assert_eq!(ok("make_24.solve", args.clone()), Value::Null);
    args["fractions"] = json!(true);
    assert_eq!(
        ok("make_24.solve", args.clone()),
        json!({"ways": 1, "answer": "8/(3-8/3)", "last": 8})
    );
    args["answer"] = json!("8 / (3 - 8/3)");
    let check = ok("make_24.check", args.clone());
    assert_eq!(check["solved"], true);
    assert_eq!(
        check["steps"][0],
        json!({"a": 8, "op": "/", "b": 3, "result": "8/3"})
    );
    args["fractions"] = json!(false);
    let check = ok("make_24.check", args.clone());
    assert_eq!(
        (check["solved"].clone(), check["code"].clone()),
        (json!(false), json!("fraction_step"))
    );
    args["numbers"] = json!([1, 2, 3, 400]);
    assert!(fails("make_24.check", args.clone()));
    args["numbers"] = json!([3, 3, 8, 8]);
    args["ops"] = json!(["^"]);
    assert!(fails("make_24.solve", args));
    assert_eq!(ok("make_24.stars", json!({"par_s": 60, "ms": 60_000})), 3);
}

#[test]
fn code_breaker_levels_are_cracked() {
    timed("code_breaker", 300, code_breaker::level, |level, l| {
        let (len, sym, rep) = (l.length, l.symbols, l.repeats);
        assert!(
            code_breaker::valid_guess(len, sym, rep, &l.secret),
            "level {level}"
        );
        let guesses = code_breaker::solve(&l.secret, sym, rep);
        assert!(
            guesses.len() <= l.max_guesses,
            "level {level}: {} guesses",
            guesses.len()
        );
        assert_eq!(guesses.last(), Some(&l.secret));
        let clues: Vec<[usize; 2]> = guesses
            .iter()
            .map(|g| code_breaker::clue(&l.secret, g))
            .collect();
        assert_eq!(clues.last(), Some(&[len, 0]));
        let n = guesses.len() - 1;
        assert!(code_breaker::codes_left(len, sym, rep, &guesses[..n], &clues[..n]) >= 1);
        assert_eq!(code_breaker::codes_left(len, sym, rep, &guesses, &clues), 1);
        let mut broken = l.secret.clone();
        broken.swap(0, len - 1);
        broken[0] = (broken[0] + 1) % sym;
        assert_ne!(
            code_breaker::clue(&l.secret, &broken)[0],
            len,
            "level {level}"
        );
    });
    assert_eq!(code_breaker::level(3), code_breaker::level(3));
    assert_eq!(
        code_breaker::daily(20_000, 30),
        code_breaker::daily(20_000, 30)
    );
}

#[test]
fn code_breaker_json() {
    let rules = json!({"length": 4, "symbols": 6, "repeats": false});
    let mut args = rules.clone();
    args["secret"] = json!([0, 1, 2, 3]);
    args["guess"] = json!([3, 1, 4, 5]);
    assert_eq!(ok("code_breaker.clue", args.clone()), json!([1, 1]));
    args["guess"] = json!([1, 1, 2, 3]);
    assert!(fails("code_breaker.clue", args.clone()));
    args["guess"] = json!([1, 2, 3]);
    assert!(fails("code_breaker.clue", args.clone()));
    args["guess"] = json!([1, 2, 3, 6]);
    assert!(fails("code_breaker.clue", args));
    let mut left = rules.clone();
    left["guesses"] = json!([[0, 1, 2, 3]]);
    left["clues"] = json!([[4, 0]]);
    assert_eq!(ok("code_breaker.codes_left", left.clone()), 1);
    left["clues"] = json!([]);
    assert!(fails("code_breaker.codes_left", left));
    assert_eq!(ok("code_breaker.stars", json!({"par": 5, "guesses": 7})), 2);
}

#[test]
fn mini_golf_levels_have_an_ace() {
    timed("mini_golf", 5000, mini_golf::level, |level, l| {
        let (tenths, pct) = mini_golf::shot_of(l.ace.angle, l.ace.power);
        let ace = mini_golf::roll(&l.hole, l.hole.tee.x, l.hole.tee.y, tenths, pct);
        assert!(ace.sunk, "level {level}");
        let (tee, cup) = (l.hole.tee, l.hole.cup);
        assert_eq!((ace.x, ace.y), (cup.x, cup.y));
        let away = mini_golf::roll(&l.hole, tee.x, tee.y, (tenths + 1800) % 3600, pct);
        assert!(!away.sunk, "level {level}: aimed away");
    });
    assert_eq!(mini_golf::level(5), mini_golf::level(5));
    assert_eq!(mini_golf::daily(20_000, 20), mini_golf::daily(20_000, 20));
    assert_eq!(mini_golf::outcome(2, 3, true), "birdie");
    assert_eq!(mini_golf::outcome(6, 3, true), "over");
}

#[test]
fn mini_golf_json() {
    let l = ok("mini_golf.level", json!({"level": 1}));
    let shot = ok(
        "mini_golf.shot",
        json!({"hole": l["hole"], "ball": l["hole"]["tee"], "angle": l["ace"]["angle"], "power": l["ace"]["power"]}),
    );
    assert_eq!(shot["sunk"], true);
    assert_eq!(shot["x"], l["hole"]["cup"]["x"]);
    let soft = ok(
        "mini_golf.shot",
        json!({"hole": l["hole"], "ball": l["hole"]["tee"], "angle": -90.04, "power": 0.0}),
    );
    assert_eq!(
        (soft["angle"].clone(), soft["power"].clone()),
        (json!(270.0), json!(0.05))
    );
    assert!(fails(
        "mini_golf.shot",
        json!({"hole": l["hole"], "ball": {"x": -5, "y": 3}, "angle": 0, "power": 1})
    ));
    assert!(fails(
        "mini_golf.shot",
        json!({"hole": {"tee": {"x": 1}}, "ball": {"x": 5, "y": 3}, "angle": 0, "power": 1})
    ));
    assert_eq!(
        ok(
            "mini_golf.outcome",
            json!({"shots": 1, "par": 3, "sunk": true})
        ),
        "ace"
    );
    assert_eq!(ok("mini_golf.stars", json!({"par": 3, "shots": 4})), 2);
}
