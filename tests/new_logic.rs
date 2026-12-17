//! Slitherlink, Nurikabe and Fillomino, Mossgrid's own (no Python original): every level and a spread of
//! dailies made, with exactly one solution (the engine's solver says so, and for the small boards a second
//! solver, written here from the rules alone, counts every solution by brute force), the solution passing the
//! check and wrong drawings failing it, and the JSON calls. Each test prints how long its boards take to make.

use game_engine::{LEVELS, call, fillomino, nurikabe, slitherlink};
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

/// Every level made, the slowest time printed for a look (not asserted: it depends on the machine's load).
fn timed<T>(game: &str, make: impl Fn(u32) -> T, mut each: impl FnMut(u32, T)) {
    let mut worst = (Duration::ZERO, 0);
    for level in 1..=LEVELS {
        let start = Instant::now();
        let made = make(level);
        worst = worst.max((start.elapsed(), level));
        each(level, made);
    }
    println!("{game}: slowest level {} in {:?}", worst.1, worst.0);
}

/// Days spread over the year, each as hard as a level in turn.
fn dailies<T>(game: &str, make: impl Fn(u32, u32) -> T, each: impl Fn(u32, u32, T)) {
    let mut worst = (Duration::ZERO, 0, 0);
    for day in (19_000..19_000 + 120).map(|d| d * 3) {
        for like in [1, 8, 15, 25, 33, 41, 50] {
            let like = (like + day) % LEVELS + 1;
            let start = Instant::now();
            let made = make(day, like);
            worst = worst.max((start.elapsed(), day, like));
            each(day, like, made);
        }
    }
    println!(
        "{game}: slowest daily (day {}, like {}) in {:?}",
        worst.1, worst.2, worst.0
    );
}

fn number(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn climbs(what: &str, values: &[usize]) {
    assert!(values.windows(2).all(|w| w[0] <= w[1]), "{what} {values:?}");
    assert!(values[0] < values[values.len() - 1], "{what} {values:?}");
}

// ---------------------------------------------------------------- Slitherlink

/// Every loop that fits the numbers, by brute force over every set of cells the loop could hold: the loop's
/// cells must be one piece, with no hole and no cell touching the rest by a corner only. Boards to 5 × 5.
fn slither_loops(n: usize, clues: &[Option<u8>]) -> Vec<Vec<usize>> {
    let cells = n * n;
    let sides_in = |mask: u32, k: usize| -> u8 {
        let (r, c) = (k / n, k % n);
        let inside = mask >> k & 1;
        let other = |dr: isize, dc: isize| -> u32 {
            let (y, x) = (r as isize + dr, c as isize + dc);
            if y < 0 || x < 0 || y >= n as isize || x >= n as isize {
                0
            } else {
                mask >> (y as usize * n + x as usize) & 1
            }
        };
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .iter()
            .filter(|&&(dr, dc)| other(dr, dc) != inside)
            .count() as u8
    };
    let numbered: Vec<usize> = (0..cells).filter(|&k| clues[k].is_some()).collect();
    let mut found = vec![];
    for mask in 1u32..1 << cells {
        if !numbered
            .iter()
            .all(|&k| sides_in(mask, k) == clues[k].unwrap())
        {
            continue;
        }
        // the lines of its edge, as pairs of dots
        let w = n + 1;
        let mut dots = vec![0u8; w * w];
        let mut lines: Vec<(usize, usize)> = vec![];
        let has = |r: isize, c: isize| {
            r >= 0
                && c >= 0
                && r < n as isize
                && c < n as isize
                && mask >> (r as usize * n + c as usize) & 1 == 1
        };
        for r in 0..=n as isize {
            for c in 0..n as isize {
                if has(r - 1, c) != has(r, c) {
                    lines.push((r as usize * w + c as usize, r as usize * w + c as usize + 1));
                }
            }
        }
        for r in 0..n as isize {
            for c in 0..=n as isize {
                if has(r, c - 1) != has(r, c) {
                    lines.push((
                        r as usize * w + c as usize,
                        (r as usize + 1) * w + c as usize,
                    ));
                }
            }
        }
        lines.iter().for_each(|&(a, b)| {
            dots[a] += 1;
            dots[b] += 1;
        });
        if dots.iter().any(|&d| d != 0 && d != 2) {
            continue;
        }
        // one loop: walking from a dot along its lines reaches every line
        let mut seen = vec![false; lines.len()];
        let mut stack = vec![lines[0].0];
        let mut reached = 0;
        while let Some(d) = stack.pop() {
            for (i, &(a, b)) in lines.iter().enumerate() {
                if !seen[i] && (a == d || b == d) {
                    seen[i] = true;
                    reached += 1;
                    stack.push(if a == d { b } else { a });
                }
            }
        }
        if reached == lines.len() {
            found.push((0..cells).filter(|&k| mask >> k & 1 == 1).collect());
        }
    }
    found
}

/// The cells inside a loop given by its lines: those a line of the board's left edge's row separates from the
/// outside, found by counting the vertical lines to a cell's left in its row (the loop is crossed an odd number
/// of times from outside).
fn inside_of(n: usize, lines: &[usize]) -> Vec<usize> {
    let across = (n + 1) * n;
    (0..n * n)
        .filter(|&k| {
            let (r, c) = (k / n, k % n);
            (0..=c)
                .filter(|&x| lines.contains(&(across + r * (n + 1) + x)))
                .count()
                % 2
                == 1
        })
        .collect()
}

fn slither_ok(level: u32, p: &slitherlink::Puzzle) {
    let n = p.size;
    let (found, done) = slitherlink::solve(n, &p.clues, 2, 5_000_000);
    assert!(
        done && found.len() == 1 && found[0] == p.solution,
        "{level}: one loop"
    );
    assert!(p.clues.iter().flatten().all(|&c| c <= 3), "{level}");
    let c = slitherlink::check(n, &p.clues, &p.solution);
    assert!(
        c.solved && c.closed && c.over.is_empty() && c.short.is_empty() && c.branches.is_empty(),
        "{level}"
    );
    // a line gone leaves the loop open; the numbers alone are not what makes it solved
    let mut open = p.solution.clone();
    open.pop();
    let c = slitherlink::check(n, &p.clues, &open);
    assert!(!c.solved && !c.closed, "{level}: open");
    // a line more makes a branch or a loop with more than a number allows
    let extra = (0..2 * n * (n + 1))
        .find(|e| !p.solution.contains(e))
        .unwrap();
    let mut more = p.solution.clone();
    more.push(extra);
    assert!(
        !slitherlink::check(n, &p.clues, &more).solved,
        "{level}: more"
    );
}

#[test]
fn slitherlink_levels_have_one_loop() {
    let mut sizes = vec![];
    timed("slitherlink", slitherlink::level, |level, (p, par)| {
        slither_ok(level, &p);
        sizes.push(p.size);
        assert_eq!(par as usize, p.size * p.size * 5);
        assert_eq!(
            slitherlink::level(level).0.solution,
            p.solution,
            "same level, same board"
        );
    });
    climbs("slitherlink size", &sizes);
    assert_eq!((sizes[0], sizes[49]), (4, 8));
    let share = |level: u32| {
        let p = slitherlink::level(level).0;
        p.clues.iter().flatten().count() as f64 / (p.size * p.size) as f64
    };
    assert!(
        share(1) > share(50),
        "numbers thin out: {} against {}",
        share(1),
        share(50)
    );
}

#[test]
fn slitherlink_dailies_have_one_loop() {
    dailies("slitherlink", slitherlink::daily, |day, like, (p, _)| {
        slither_ok(day * 100 + like, &p)
    });
    assert_eq!(
        slitherlink::daily(20_000, 25).0.solution,
        slitherlink::daily(20_000, 25).0.solution
    );
    assert_ne!(
        slitherlink::daily(20_000, 25).0.solution,
        slitherlink::daily(20_001, 25).0.solution
    );
}

#[test]
fn slitherlink_small_boards_have_one_loop_by_brute_force() {
    let mut boards = 0;
    for level in 1..=LEVELS {
        let p = slitherlink::level(level).0;
        if p.size > 5 {
            continue;
        }
        let loops = slither_loops(p.size, &p.clues);
        assert_eq!(loops.len(), 1, "level {level}: {loops:?}");
        assert_eq!(loops[0], inside_of(p.size, &p.solution), "level {level}");
        boards += 1;
    }
    for day in [19_000u32, 19_001, 19_002, 19_003, 19_004, 19_005] {
        let p = slitherlink::daily(day, 1 + day % 13).0;
        assert_eq!(slither_loops(p.size, &p.clues).len(), 1, "day {day}");
        boards += 1;
    }
    assert!(boards >= 21);
    // the brute force sees what the solver does: a board with its numbers thinned has more loops
    let p = slitherlink::level(10).0;
    let thin: Vec<Option<u8>> = p
        .clues
        .iter()
        .enumerate()
        .map(|(k, c)| if k % 4 == 0 { *c } else { None })
        .collect();
    let (found, _) = slitherlink::solve(p.size, &thin, 3, 1_000_000);
    assert_eq!(
        found.len().min(3),
        slither_loops(p.size, &thin).len().min(3)
    );
    assert!(found.len() > 1);
}

#[test]
fn slitherlink_rules() {
    let p = slitherlink::level(8).0; // 5 × 5
    let n = p.size;
    // a loop of its own that ignores the numbers: closed, but not solved
    let thin: Vec<Option<u8>> = p
        .clues
        .iter()
        .enumerate()
        .map(|(k, c)| if k == 0 { *c } else { None })
        .collect();
    let (found, _) = slitherlink::solve(n, &thin, 4, 1_000_000);
    let other = found.iter().find(|f| **f != p.solution).unwrap();
    let c = slitherlink::check(n, &p.clues, other);
    assert!(c.closed && !c.solved && (!c.over.is_empty() || !c.short.is_empty()));
    // two loops apart, a loop with a branch, nothing drawn
    let across = (n + 1) * n;
    let corner = |k: usize| {
        let (r, c) = (k / n, k % n);
        [
            r * n + c,
            (r + 1) * n + c,
            across + r * (n + 1) + c,
            across + r * (n + 1) + c + 1,
        ]
    };
    let two: Vec<usize> = corner(0).into_iter().chain(corner(n * n - 1)).collect();
    assert!(
        !slitherlink::check(n, &p.clues, &two).closed,
        "two loops apart"
    );
    assert!(
        slitherlink::check(n, &[None; 25], &corner(0)).closed,
        "one square"
    );
    let none = slitherlink::check(n, &p.clues, &[]);
    assert!(!none.closed && !none.solved && none.over.is_empty());
    // a line drawn twice counts once
    let mut twice = p.solution.clone();
    twice.extend(p.solution.iter().copied());
    assert!(slitherlink::check(n, &p.clues, &twice).solved);
    // a dot with three lines (on a 2 × 2 board the lines 0, 1 and 7 meet at the top middle dot, 1)
    assert_eq!(
        slitherlink::check(2, &[None; 4], &[0, 1, 7]).branches,
        vec![1]
    );
    assert!(
        slitherlink::check(2, &[None; 4], &[0, 1, 6])
            .branches
            .is_empty()
    );
}

#[test]
fn slitherlink_json() {
    let level = ok("slitherlink.level", json!({"level": 12}));
    assert_eq!(level["size"], 5);
    assert_eq!(level["clues"].as_array().unwrap().len(), 25);
    let args = |lines: &Value| json!({"size": 5, "clues": level["clues"], "lines": lines});
    let solved = ok("slitherlink.check", args(&level["solution"]));
    assert_eq!(solved["solved"], true);
    assert_eq!(solved["closed"], true);
    let few = ok("slitherlink.check", args(&json!([0, 1])));
    assert_eq!(
        (few["solved"].clone(), few["closed"].clone()),
        (json!(false), json!(false))
    );
    let answer = ok(
        "slitherlink.solve",
        json!({"size": 5, "clues": level["clues"]}),
    );
    assert_eq!(
        answer,
        json!({"count": 1, "solution": level["solution"], "done": true})
    );
    let blank = ok(
        "slitherlink.solve",
        json!({"size": 3, "clues": vec![Value::Null; 9]}),
    );
    assert_eq!(blank["count"], 2, "an empty 3 × 3 board has many loops");
    assert!(
        fails("slitherlink.check", args(&json!([60]))),
        "a line past the board"
    );
    assert!(fails(
        "slitherlink.check",
        json!({"size": 5, "clues": vec![Value::Null; 24], "lines": []})
    ));
    assert!(fails(
        "slitherlink.check",
        json!({"size": 2, "clues": [4, null, null, null], "lines": []})
    ));
    assert!(fails("slitherlink.level", json!({"level": 0})));
    assert!(fails("slitherlink.level", json!({"level": 51})));
    assert!(fails("slitherlink.daily", json!({"day": 5, "like": 51})));
    assert_eq!(
        ok("slitherlink.stars", json!({"par_s": 100, "ms": 100_000})),
        3
    );
    assert_eq!(
        ok("slitherlink.stars", json!({"par_s": 100, "ms": 200_000})),
        2
    );
    assert_eq!(
        ok("slitherlink.stars", json!({"par_s": 100, "ms": 200_001})),
        1
    );
}

// ---------------------------------------------------------------- Nurikabe

/// Every shading that fits the numbers, by brute force over every choice of the shaded cells (as many as the
/// board holds beyond the numbers' sum). Boards to 5 × 5.
fn nurikabe_shadings(n: usize, clues: &[Option<u8>]) -> Vec<Vec<usize>> {
    let cells = n * n;
    let white: usize = clues.iter().flatten().map(|&c| c as usize).sum();
    assert!(white < cells);
    let shaded_count = cells - white;
    let mut found = vec![];
    let mut mask: u32 = (1 << shaded_count) - 1;
    let beside = |k: usize| -> Vec<usize> {
        let (r, c) = (k / n, k % n);
        let mut out = vec![];
        if r > 0 {
            out.push(k - n);
        }
        if r + 1 < n {
            out.push(k + n);
        }
        if c > 0 {
            out.push(k - 1);
        }
        if c + 1 < n {
            out.push(k + 1);
        }
        out
    };
    while mask < 1 << cells {
        let shaded = |k: usize| mask >> k & 1 == 1;
        let pool = (0..cells).any(|k| {
            k / n + 1 < n
                && k % n + 1 < n
                && [k, k + 1, k + n, k + n + 1].iter().all(|&o| shaded(o))
        });
        if !pool {
            // each group of unshaded cells holds one number, as many cells as it says; the shaded ones are one group
            let group = |start: usize, want: bool| -> Vec<usize> {
                let mut seen = vec![start];
                let mut i = 0;
                while i < seen.len() {
                    for o in beside(seen[i]) {
                        if shaded(o) == want && !seen.contains(&o) {
                            seen.push(o);
                        }
                    }
                    i += 1;
                }
                seen
            };
            let mut done = vec![false; cells];
            let mut fine = true;
            for k in (0..cells).filter(|&k| !shaded(k)) {
                if done[k] {
                    continue;
                }
                let g = group(k, false);
                g.iter().for_each(|&o| done[o] = true);
                let numbers: Vec<u8> = g.iter().filter_map(|&o| clues[o]).collect();
                fine &= numbers.len() == 1 && numbers[0] as usize == g.len();
                if !fine {
                    break;
                }
            }
            if fine {
                let first = (0..cells).find(|&k| shaded(k)).unwrap();
                if group(first, true).len() == shaded_count {
                    found.push((0..cells).filter(|&k| shaded(k)).collect());
                }
            }
        }
        // the next choice of as many cells (Gosper's hack)
        let low = mask & mask.wrapping_neg();
        let ripple = mask + low;
        mask = (((ripple ^ mask) >> 2) / low) | ripple;
    }
    found
}

fn nurikabe_ok(level: u32, p: &nurikabe::Puzzle) {
    let n = p.size;
    let (found, done) = nurikabe::solve(n, &p.clues, 2, 5_000_000);
    let shaded: Vec<Vec<usize>> = found
        .iter()
        .map(|v| (0..v.len()).filter(|&k| v[k] == 2).collect())
        .collect();
    assert!(
        done && shaded.len() == 1 && shaded[0] == p.solution,
        "{level}: one shading"
    );
    let c = nurikabe::check(n, &p.clues, &p.solution);
    assert!(
        c.solved && c.wrong.is_empty() && c.pools.is_empty() && c.cut_off.is_empty(),
        "{level}"
    );
    let white = n * n - p.solution.len();
    assert_eq!(
        white,
        p.clues.iter().flatten().map(|&c| c as usize).sum::<usize>(),
        "{level}: the numbers add up to the white cells"
    );
    // one more cell shaded, or one fewer, is not solved
    let mut more = p.solution.clone();
    more.push((0..n * n).find(|k| !p.solution.contains(k)).unwrap());
    assert!(
        !nurikabe::check(n, &p.clues, &more).solved,
        "{level}: one more shaded"
    );
    assert!(
        !nurikabe::check(n, &p.clues, &p.solution[1..]).solved,
        "{level}: one fewer"
    );
}

#[test]
fn nurikabe_levels_have_one_shading() {
    let mut sizes = vec![];
    timed("nurikabe", nurikabe::level, |level, (p, par)| {
        nurikabe_ok(level, &p);
        sizes.push(p.size);
        assert_eq!(par as usize, p.size * p.size * 4);
        assert!(p.clues.iter().flatten().count() >= 4, "level {level}");
    });
    climbs("nurikabe size", &sizes);
    assert_eq!((sizes[0], sizes[49]), (5, 8));
    assert_eq!(
        nurikabe::level(30).0.solution,
        nurikabe::level(30).0.solution
    );
}

#[test]
fn nurikabe_dailies_have_one_shading() {
    dailies("nurikabe", nurikabe::daily, |day, like, (p, _)| {
        nurikabe_ok(day * 100 + like, &p)
    });
    assert_ne!(
        nurikabe::daily(20_000, 25).0.solution,
        nurikabe::daily(20_001, 25).0.solution
    );
}

#[test]
fn nurikabe_small_boards_have_one_shading_by_brute_force() {
    let mut boards = 0;
    for level in 1..=LEVELS {
        let p = nurikabe::level(level).0;
        if p.size > 5 {
            continue;
        }
        assert_eq!(
            nurikabe_shadings(p.size, &p.clues),
            vec![p.solution.clone()],
            "level {level}"
        );
        boards += 1;
    }
    for day in 19_000u32..19_008 {
        let p = nurikabe::daily(day, 1 + day % 10).0;
        assert_eq!(
            nurikabe_shadings(p.size, &p.clues),
            vec![p.solution.clone()],
            "day {day}"
        );
        boards += 1;
    }
    assert!(boards >= 18);
    // the brute force sees what the solver does: a number taken away lets another shading in
    let p = nurikabe::level(3).0;
    let mut loose = p.clues.clone();
    let first = loose.iter().position(|c| c.is_some()).unwrap();
    loose[first] = None;
    let white: usize = loose.iter().flatten().map(|&c| c as usize).sum();
    if white < p.size * p.size {
        let (found, _) = nurikabe::solve(p.size, &loose, 3, 1_000_000);
        assert_eq!(
            found.len().min(3),
            nurikabe_shadings(p.size, &loose).len().min(3)
        );
    }
}

#[test]
fn nurikabe_rules() {
    let p = nurikabe::level(6).0;
    let n = p.size;
    let c = nurikabe::check(n, &p.clues, &[]);
    assert!(
        !c.solved && !c.wrong.is_empty() && c.pools.is_empty(),
        "nothing shaded: one big island"
    );
    // everything shaded: pools and no islands
    let all: Vec<usize> = (0..n * n).collect();
    let c = nurikabe::check(n, &p.clues, &all);
    assert!(!c.solved && c.pools.len() == n * n);
    // a sea cut in two: shade a row across and the cells of the solution on both sides
    let mut cut = p.solution.clone();
    cut.retain(|&k| k / n != 2);
    cut.extend((0..n).map(|c| 2 * n + c));
    let c = nurikabe::check(n, &p.clues, &cut);
    assert!(!c.solved);
    // an island holding two numbers or too many cells is wrong
    let c = nurikabe::check(n, &p.clues, &p.solution[..p.solution.len() / 2]);
    assert!(!c.solved && !c.wrong.is_empty());
    // a hand-made board: 4 × 4, one number
    let mut clues = vec![None; 16];
    clues[0] = Some(1);
    let sea: Vec<usize> = (1..16).collect();
    let c = nurikabe::check(4, &clues, &sea);
    assert!(!c.solved, "a 2 × 2 of sea");
    assert!(c.pools.contains(&5) && !c.pools.contains(&0));
}

#[test]
fn nurikabe_json() {
    let level = ok("nurikabe.level", json!({"level": 8}));
    assert_eq!(level["size"], 5);
    let args = |shaded: &Value| json!({"size": 5, "clues": level["clues"], "shaded": shaded});
    let solved = ok("nurikabe.check", args(&level["solution"]));
    assert_eq!(
        solved,
        json!({"wrong": [], "pools": [], "cut_off": [], "solved": true})
    );
    assert_eq!(ok("nurikabe.check", args(&json!([])))["solved"], false);
    let answer = ok(
        "nurikabe.solve",
        json!({"size": 5, "clues": level["clues"]}),
    );
    assert_eq!(
        answer,
        json!({"count": 1, "solution": level["solution"], "done": true})
    );
    let day = ok("nurikabe.daily", json!({"day": 20_000, "like": 40}));
    assert_eq!(day["size"], 8);
    assert!(fails("nurikabe.check", args(&json!([25]))));
    assert!(fails(
        "nurikabe.check",
        json!({"size": 5, "clues": vec![Value::Null; 3], "shaded": []})
    ));
    assert!(fails("nurikabe.level", json!({"level": 0})));
    assert!(fails("nurikabe.daily", json!({"day": 5, "like": 0})));
    assert_eq!(
        ok("nurikabe.stars", json!({"par_s": 100, "ms": 100_000})),
        3
    );
    assert_eq!(
        ok("nurikabe.stars", json!({"par_s": 100, "ms": 100_001})),
        2
    );
}

// ---------------------------------------------------------------- Fillomino

/// Every filling that fits the givens, by brute force: numbers 1 to 9 a cell in turn, a group of equal numbers
/// never more cells than its number and, once nothing open lies beside it, exactly that many.
fn fillomino_fillings(n: usize, givens: &[u8], limit: usize) -> Vec<Vec<u8>> {
    fn groups_fine(n: usize, grid: &[u8]) -> bool {
        let mut seen = vec![false; n * n];
        for start in (0..n * n).filter(|&k| grid[k] != 0) {
            if seen[start] {
                continue;
            }
            let v = grid[start];
            let (mut stack, mut size, mut open) = (vec![start], 0, false);
            seen[start] = true;
            while let Some(k) = stack.pop() {
                size += 1;
                let (r, c) = (k / n, k % n);
                let mut near = vec![];
                if r > 0 {
                    near.push(k - n);
                }
                if r + 1 < n {
                    near.push(k + n);
                }
                if c > 0 {
                    near.push(k - 1);
                }
                if c + 1 < n {
                    near.push(k + 1);
                }
                for o in near {
                    if grid[o] == 0 {
                        open = true;
                    } else if grid[o] == v && !seen[o] {
                        seen[o] = true;
                        stack.push(o);
                    }
                }
            }
            if size > v as usize || (!open && size != v as usize) {
                return false;
            }
        }
        true
    }
    fn go(
        n: usize,
        givens: &[u8],
        grid: &mut Vec<u8>,
        at: usize,
        limit: usize,
        found: &mut Vec<Vec<u8>>,
    ) {
        if found.len() >= limit {
            return;
        }
        if at == n * n {
            found.push(grid.clone());
            return;
        }
        let values: Vec<u8> = if givens[at] != 0 {
            vec![givens[at]]
        } else {
            (1..=9).collect()
        };
        for v in values {
            grid[at] = v;
            if groups_fine(n, grid) {
                go(n, givens, grid, at + 1, limit, found);
            }
        }
        grid[at] = 0;
    }
    let mut found = vec![];
    go(n, givens, &mut vec![0; n * n], 0, limit, &mut found);
    found
}

fn fillomino_ok(level: u32, p: &fillomino::Puzzle) {
    let n = p.size;
    let (found, done) = fillomino::solve(n, &p.givens, 2, 5_000_000);
    assert!(
        done && found.len() == 1 && found[0] == p.solution,
        "{level}: one filling"
    );
    assert!(
        p.givens
            .iter()
            .zip(&p.solution)
            .all(|(&g, &s)| g == 0 || g == s),
        "{level}: the givens are the solution's"
    );
    assert!(p.solution.iter().all(|&v| (1..=9).contains(&v)), "{level}");
    let c = fillomino::check(n, &p.givens, &p.solution);
    assert!(c.solved && c.wrong.is_empty(), "{level}");
    // a number changed (to one that can't make a region of its size) or taken out is not solved
    let k = (0..n * n).find(|&k| p.givens[k] == 0).unwrap_or(0);
    let mut bent = p.solution.clone();
    bent[k] = if bent[k] == 9 { 8 } else { bent[k] + 1 };
    assert!(
        !fillomino::check(n, &p.givens, &bent).solved,
        "{level}: bent"
    );
    let mut gap = p.solution.clone();
    gap[k] = 0;
    assert!(!fillomino::check(n, &p.givens, &gap).solved, "{level}: gap");
}

#[test]
fn fillomino_levels_have_one_filling() {
    let mut sizes = vec![];
    timed("fillomino", fillomino::level, |level, (p, par)| {
        fillomino_ok(level, &p);
        sizes.push(p.size);
        assert_eq!(par as usize, p.size * p.size * 4);
    });
    climbs("fillomino size", &sizes);
    assert_eq!((sizes[0], sizes[49]), (4, 9));
    let share = |level: u32| {
        let p = fillomino::level(level).0;
        p.givens.iter().filter(|&&g| g != 0).count() as f64 / (p.size * p.size) as f64
    };
    assert!(
        share(1) > share(50),
        "numbers thin out: {} against {}",
        share(1),
        share(50)
    );
    assert_eq!(
        fillomino::level(30).0.solution,
        fillomino::level(30).0.solution
    );
}

#[test]
fn fillomino_dailies_have_one_filling() {
    dailies("fillomino", fillomino::daily, |day, like, (p, _)| {
        fillomino_ok(day * 100 + like, &p)
    });
    assert_ne!(
        fillomino::daily(20_000, 25).0.solution,
        fillomino::daily(20_001, 25).0.solution
    );
}

#[test]
fn fillomino_small_boards_have_one_filling_by_brute_force() {
    let mut boards = 0;
    for level in 1..=LEVELS {
        let p = fillomino::level(level).0;
        if p.size > 5 {
            continue;
        }
        let all = fillomino_fillings(p.size, &p.givens, 3);
        assert_eq!(all, vec![p.solution.clone()], "level {level}");
        boards += 1;
    }
    for day in 19_000u32..19_008 {
        let p = fillomino::daily(day, 1 + day % 14).0;
        assert_eq!(
            fillomino_fillings(p.size, &p.givens, 3),
            vec![p.solution.clone()],
            "day {day}"
        );
        boards += 1;
    }
    assert!(boards >= 20);
    // the brute force sees what the solver does: a given taken away can let another filling in
    let p = fillomino::level(10).0;
    let mut loose = vec![0u8; p.size * p.size];
    loose[0] = p.solution[0];
    let (found, _) = fillomino::solve(p.size, &loose, 3, 1_000_000);
    assert_eq!(found.len(), fillomino_fillings(p.size, &loose, 3).len());
    assert_eq!(found.len(), 3);
}

#[test]
fn fillomino_rules() {
    let p = fillomino::level(4).0; // 4 × 4
    let n = p.size;
    // a region bigger than its number: every cell a 1
    let ones = vec![1u8; n * n];
    let c = fillomino::check(n, &p.givens, &ones);
    assert!(!c.solved && c.wrong.len() == n * n);
    // not yet filled: nothing wrong, not solved
    let c = fillomino::check(n, &p.givens, &vec![0; n * n]);
    assert!(!c.solved && c.wrong.is_empty());
    // the solution's numbers, one given changed: wrong there
    let g = (0..n * n).find(|&k| p.givens[k] != 0).unwrap();
    let mut off = p.solution.clone();
    off[g] = if off[g] == 1 { 2 } else { off[g] - 1 };
    let c = fillomino::check(n, &p.givens, &off);
    assert!(!c.solved && c.wrong.contains(&g));
    // two regions of one size side by side are one region: too big
    let c = fillomino::check(2, &[0; 4], &[2, 2, 2, 2]);
    assert_eq!((c.solved, c.wrong.len()), (false, 4));
    let c = fillomino::check(2, &[0; 4], &[2, 2, 1, 1]);
    assert!(!c.solved && c.wrong == vec![2, 3], "two 1s side by side");
    assert!(fillomino::check(2, &[0; 4], &[2, 2, 1, 3]).wrong.is_empty());
    // a hand-made board: 2 × 2 of 4s, and 3 over 1 2 beside it
    assert!(fillomino::check(2, &[4, 0, 0, 0], &[4, 4, 4, 4]).solved);
    assert!(
        fillomino::check(2, &[0, 0, 0, 0], &[1, 2, 3, 2])
            .wrong
            .is_empty()
    );
    assert!(
        !fillomino::check(2, &[0, 0, 0, 0], &[1, 2, 3, 2]).solved,
        "the 3 has one cell, the 2s are apart"
    );
}

#[test]
fn fillomino_json() {
    let level = ok("fillomino.level", json!({"level": 20}));
    assert_eq!(level["size"], 6);
    let args = |grid: &Value| json!({"size": 6, "givens": level["givens"], "grid": grid});
    let solved = ok("fillomino.check", args(&level["solution"]));
    assert_eq!(solved, json!({"wrong": [], "solved": true}));
    assert_eq!(
        ok("fillomino.check", args(&json!(vec![0; 36])))["solved"],
        false
    );
    let answer = ok(
        "fillomino.solve",
        json!({"size": 6, "givens": level["givens"]}),
    );
    assert_eq!(
        answer,
        json!({"count": 1, "solution": level["solution"], "done": true})
    );
    let day = ok("fillomino.daily", json!({"day": 20_000, "like": 50}));
    assert_eq!(day["size"], 9);
    assert!(
        fails("fillomino.check", args(&json!(vec![10; 36]))),
        "numbers are 1 to 9"
    );
    assert!(fails("fillomino.check", args(&json!([0, 1]))));
    assert!(fails(
        "fillomino.solve",
        json!({"size": 6, "givens": vec![0; 3]})
    ));
    assert!(fails("fillomino.level", json!({"level": 51})));
    assert!(fails("fillomino.daily", json!({"day": 5})));
    assert_eq!(
        ok("fillomino.stars", json!({"par_s": 100, "ms": 100_000})),
        3
    );
    assert_eq!(
        ok("fillomino.stars", json!({"par_s": 100, "ms": 200_001})),
        1
    );
}
