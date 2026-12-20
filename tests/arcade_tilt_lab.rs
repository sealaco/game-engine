//! Tilt Lab (src/tilt_lab.rs): the mazes the seed lays, the tilt's push and the friction, the frame and the
//! walls, a hole, a gem, the goal and the computer's play. What every arcade game shares (the replay, the
//! clock, the live calls) is in `arcade.rs`.
#![cfg(feature = "arcade")]

use game_engine::call;
use serde_json::{Value, json};

/// A cell of the board and the grid's size, the ball's radius, a hole's, a wall's thickness (units).
const CELL: i64 = 200;
const COLS: i64 = 5;
const ROWS: i64 = 7;
const BALL_R: i64 = 30;
const HOLE_R: i64 = 44;
const WALL: i64 = 14;

fn ok(fn_name: &str, args: Value) -> Value {
    let answer: Value =
        serde_json::from_str(&call(&json!({"fn": fn_name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{fn_name}: {answer}");
    answer["ok"].clone()
}

fn make(seed: u64, settings: Value) -> Value {
    ok("tilt_lab.make", json!({"seed": seed, "settings": settings}))
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}

/// The tilt as the input: `(tx + 100) + (ty + 100) * 1,000`.
fn tilt(tx: i64, ty: i64) -> i64 {
    (tx + 100) + (ty + 100) * 1_000
}

/// A play of `inputs` (`(t_ms, value)`, the clock's ms: "get ready" lasts the first 1,000), stopped at
/// `end_ms`: what the replay gives, with its state.
fn checked(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    let mut taps: Vec<Value> = inputs
        .iter()
        .map(|&(t, v)| json!({"t_ms": t, "cell": 0, "value": v}))
        .collect();
    taps.push(json!({"t_ms": end_ms, "cell": 1, "value": 0}));
    ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": taps}))
}

fn state_at(puzzle: &Value, inputs: &[(i64, i64)], end_ms: i64) -> Value {
    checked(puzzle, inputs, end_ms)["state"]["game"].clone()
}

/// A list of places `[x, y]` as pairs.
fn places(v: &Value) -> Vec<(i64, i64)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
        .collect()
}

/// A board's walls as boxes `[x0, y0, x1, y1]`.
fn boxes(board: &Value) -> Vec<[i64; 4]> {
    board["walls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| [0, 1, 2, 3].map(|i| w[i].as_i64().unwrap()))
        .collect()
}

/// Whether a wall's box holds the point (`x`, `y`) (units).
fn in_a_wall(walls: &[[i64; 4]], x: i64, y: i64) -> bool {
    walls
        .iter()
        .any(|w| w[0] <= x && x <= w[2] && w[1] <= y && y <= w[3])
}

/// The cell edges the walls close: a box is a run of edges `CELL` each, plus the thickness.
fn closed_edges(walls: &[[i64; 4]]) -> i64 {
    walls
        .iter()
        .map(|w| ((w[2] - w[0]).max(w[3] - w[1]) - WALL) / CELL)
        .sum()
}

/// The state at the clock's 0.
fn first_state(puzzle: &Value) -> Value {
    ok("tilt_lab.start", json!({"puzzle": puzzle}))
}

/// The game part of `state` (made by hand) run on to the play's first tick.
fn one_tick(puzzle: &Value, state: &Value) -> Value {
    let out = ok(
        "tilt_lab.move",
        json!({"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 1_005}),
    );
    out["state"]["game"].clone()
}

/// The state with its ball set at (`x`, `y`) units, at rest.
fn ball_at(state: &Value, x: i64, y: i64) -> Value {
    let mut state = state.clone();
    state["game"]["x"] = json!(x * 1_000);
    state["game"]["y"] = json!(y * 1_000);
    state["game"]["vx"] = json!(0);
    state["game"]["vy"] = json!(0);
    state
}

#[test]
fn each_board_is_a_maze_with_a_way_from_the_bottom_row_to_the_top_through_no_wall_and_no_hole_in_a_middle()
 {
    for seed in 1..=40 {
        let puzzle = make(seed, json!({}));
        assert_eq!(
            (int(&puzzle, "w"), int(&puzzle, "h")),
            (COLS * CELL, ROWS * CELL)
        );
        let start = first_state(&puzzle);
        let game = &start["game"];
        let board = &game["board"];
        let path = places(&board["path"]);
        let holes = places(&board["holes"]);
        let walls = boxes(board);
        // from the bottom row to the top, each step to the next cell over, through no wall
        assert_eq!(path[0].1, (ROWS - 1) * CELL + CELL / 2, "seed {seed}");
        assert_eq!(path[path.len() - 1].1, CELL / 2, "seed {seed}");
        for pair in path.windows(2) {
            let step = (pair[1].0 - pair[0].0).abs() + (pair[1].1 - pair[0].1).abs();
            assert_eq!(step, CELL, "seed {seed}: {pair:?}");
            let (mx, my) = ((pair[0].0 + pair[1].0) / 2, (pair[0].1 + pair[1].1) / 2);
            assert!(
                !in_a_wall(&walls, mx, my),
                "seed {seed}: a wall across {pair:?}"
            );
        }
        let mut cells = path.clone();
        cells.sort();
        cells.dedup();
        assert_eq!(
            cells.len(),
            path.len(),
            "seed {seed}: the way crosses itself"
        );
        // the ball starts on the way's first cell, at rest
        assert_eq!(
            (
                int(game, "x"),
                int(game, "y"),
                int(game, "vx"),
                int(game, "vy")
            ),
            (path[0].0 * 1_000, path[0].1 * 1_000, 0, 0)
        );
        // the walls are boxes in the board; the first board has 14 closed edges of the 24 a maze closes
        for w in &walls {
            assert!(w[0] <= w[2] && w[1] <= w[3]);
            assert!(w[0] >= -WALL && w[2] <= COLS * CELL + WALL);
            assert!(w[1] >= -WALL && w[3] <= ROWS * CELL + WALL);
        }
        assert_eq!(closed_edges(&walls), 14, "seed {seed}");
        // two holes on the first board, in the field, clear of the walls, and none in the middle of a
        // cell of the way (a hole beside it is 52 off the middle, or more)
        assert_eq!(holes.len(), 2, "seed {seed}");
        for h in &holes {
            assert!((0..=COLS * CELL).contains(&h.0) && (0..=ROWS * CELL).contains(&h.1));
            for c in &path {
                let d2 = (h.0 - c.0).pow(2) + (h.1 - c.1).pow(2);
                assert!(
                    d2 >= 50 * 50,
                    "seed {seed}: hole {h:?} in the middle of {c:?}"
                );
            }
            let touches = walls.iter().any(|w| {
                let (cx, cy) = (h.0.clamp(w[0], w[2]), h.1.clamp(w[1], w[3]));
                (h.0 - cx).pow(2) + (h.1 - cy).pow(2) < 35 * 35
            });
            assert!(!touches, "seed {seed}: hole {h:?} in a wall");
        }
        // three gems, each in a cell with no hole, and not the start's or the goal's
        let gems = places(&board["gems"]);
        assert_eq!(gems.len(), 3, "seed {seed}");
        let cell_of = |p: &(i64, i64)| (p.0 / CELL, p.1 / CELL);
        for g in &gems {
            assert!(
                !holes.iter().any(|h| cell_of(h) == cell_of(g)),
                "seed {seed}"
            );
            assert!(
                cell_of(g) != cell_of(&path[0]) && cell_of(g) != cell_of(&path[path.len() - 1]),
                "seed {seed}"
            );
        }
    }
}

#[test]
fn each_board_after_has_two_more_walls_to_a_maze_with_a_way_of_its_own_and_one_more_hole() {
    let puzzle = make(3, json!({}));
    let mut state = first_state(&puzzle);
    let mut seen = Vec::new();
    for (n, t) in (0..8).zip((1_005..).step_by(5)) {
        let board = state["game"]["board"].clone();
        let (walls, holes) = (boxes(&board), places(&board["holes"]));
        // the walls: 14, and 2 more each board to the maze with the most (24); the holes: 2, and 1 more
        assert_eq!(closed_edges(&walls), 14 + (2 * n).min(10), "board {n}");
        assert_eq!(holes.len() as i64, 2 + n, "board {n}");
        seen.push(board["path"].to_string());
        // on to the next: the ball set on the goal
        let path = places(&board["path"]);
        let (gx, gy) = path[path.len() - 1];
        state = ok(
            "tilt_lab.move",
            json!({"puzzle": puzzle, "state": ball_at(&state, gx, gy), "move": null, "elapsed_ms": t}),
        )["state"]
            .clone();
        assert_eq!(int(&state["game"], "goals"), n + 1);
    }
    // each board is its own
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 8);
}

#[test]
fn the_tilt_pushes_the_ball_and_the_friction_slows_it() {
    let puzzle = make(3, json!({}));
    let start = first_state(&puzzle)["game"].clone();
    let (x0, y0) = (int(&start, "x"), int(&start, "y"));
    // a full tilt right pushes 150 a tick squared; each tick the ball keeps 24/25 of its speed: 144, 282 and
    // 414 after three ticks (the first input is at the clock's 1,005, after the play's first tick)
    let state = state_at(&puzzle, &[(1_005, tilt(100, 0))], 1_020);
    assert_eq!(
        (
            int(&state, "x"),
            int(&state, "y"),
            int(&state, "vx"),
            int(&state, "vy")
        ),
        (x0 + 144 + 282 + 414, y0, 414, 0)
    );
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (100, 0));
    // level again: it only slows
    let state = state_at(
        &puzzle,
        &[(1_005, tilt(100, 0)), (1_020, tilt(0, 0))],
        1_025,
    );
    assert_eq!(
        (int(&state, "x"), int(&state, "vx")),
        (x0 + 144 + 282 + 414 + 397, 397)
    );
    // down is +y, up -y
    let state = state_at(&puzzle, &[(1_005, tilt(0, 100))], 1_020);
    assert_eq!((int(&state, "y"), int(&state, "vy")), (y0 + 840, 414));
    let state = state_at(&puzzle, &[(1_005, tilt(0, -100))], 1_020);
    assert_eq!((int(&state, "y"), int(&state, "vy")), (y0 - 840, -414));
    // a smaller tilt pushes less
    let state = state_at(&puzzle, &[(1_005, tilt(50, 0))], 1_010);
    assert_eq!(int(&state, "vx"), 72);
}

#[test]
fn the_tilt_is_held_to_100_either_way_and_a_negative_number_leaves_it_as_it_was() {
    let puzzle = make(1, json!({}));
    let state = state_at(&puzzle, &[(1_005, 999 + 999 * 1_000)], 1_010);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (100, 100));
    let state = state_at(&puzzle, &[(1_005, 0)], 1_010);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (-100, -100));
    let state = state_at(&puzzle, &[(1_005, tilt(20, -30)), (1_010, -1)], 1_015);
    assert_eq!((int(&state, "tx"), int(&state, "ty")), (20, -30));
}

#[test]
fn the_frame_sends_the_ball_back_at_half_its_speed_and_it_stays_in_the_board() {
    // a board with no wall, hole or gem. In thousandths of a unit: the frame (14 thick, half of it in the
    // board) keeps the ball's middle 37 units in, at 963,000. At 962,000 going 3,000 a tick, 2,880 after
    // friction, the ball is at 964,880, past it, which sends it to 961,120 the other way at 1,440
    let puzzle = make(2, json!({"holes": 0, "more": 0, "gems": 0}));
    let mut state = first_state(&puzzle);
    state["game"]["board"]["walls"] = json!([]);
    state["game"]["x"] = json!(962_000);
    state["game"]["vx"] = json!(3_000);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "x"), int(&after, "vx")), (961_120, -1_440));
    // held at a full tilt into a corner for a few seconds, it never leaves the board
    let state = state_at(&puzzle, &[(1_005, tilt(100, 100))], 6_000);
    let (x, y) = (int(&state, "x"), int(&state, "y"));
    let inner = (WALL / 2 + BALL_R) * 1_000;
    assert!((inner..=COLS * CELL * 1_000 - inner).contains(&x), "{x}");
    assert!((inner..=ROWS * CELL * 1_000 - inner).contains(&y), "{y}");
}

#[test]
fn a_wall_sends_the_ball_back_at_half_its_speed_a_slow_touch_is_no_bump_and_a_corner_turns_it() {
    let puzzle = make(2, json!({"holes": 0, "more": 0, "gems": 0}));
    let mut state = first_state(&puzzle);
    // one wall, 20 units thick, from (490, 600) to (510, 800); the ball's middle is kept 30 off it
    state["game"]["board"]["walls"] = json!([[490, 600, 510, 800]]);
    // at 458,000 going right at 3,000, 2,880 after friction: 460,880, 29,120 from the wall, which puts it back
    // at 460,000 and sends it left at half of 2,880
    let mut hit = state.clone();
    hit["game"]["x"] = json!(458_000);
    hit["game"]["y"] = json!(700_000);
    hit["game"]["vx"] = json!(3_000);
    let after = one_tick(&puzzle, &hit);
    assert_eq!(
        (int(&after, "x"), int(&after, "vx"), int(&after, "vy")),
        (460_000, -1_440, 0)
    );
    assert_eq!(int(&after, "bumps"), 1);
    // a slow touch (288 a tick) is none
    let mut slow = state.clone();
    slow["game"]["x"] = json!(460_500);
    slow["game"]["y"] = json!(700_000);
    slow["game"]["vx"] = json!(300);
    let after = one_tick(&puzzle, &slow);
    assert_eq!((int(&after, "x"), int(&after, "bumps")), (460_000, 0));
    // from above, onto its top face (y = 600): the same
    let mut top = state.clone();
    top["game"]["x"] = json!(500_000);
    top["game"]["y"] = json!(568_000);
    top["game"]["vy"] = json!(3_000);
    let after = one_tick(&puzzle, &top);
    assert_eq!(
        (int(&after, "y"), int(&after, "vy"), int(&after, "vx")),
        (570_000, -1_440, 0)
    );
    // a corner: the ball is put back 30 from it, along the way out, and slowed on both ways
    let mut corner = state.clone();
    corner["game"]["x"] = json!(466_000);
    corner["game"]["y"] = json!(580_000);
    corner["game"]["vx"] = json!(2_000);
    corner["game"]["vy"] = json!(2_000);
    let after = one_tick(&puzzle, &corner);
    let (dx, dy) = (int(&after, "x") - 490_000, int(&after, "y") - 600_000);
    let away = ((dx * dx + dy * dy) as f64).sqrt();
    assert!((29_990.0..=30_010.0).contains(&away), "{away}");
    assert!(int(&after, "vx") < 1_920 && int(&after, "vy") < 1_920);
    // it never goes through: rolled at a full tilt at a wall across the board, the ball stays on the near side
    let mut across = first_state(&puzzle);
    across["game"]["board"]["walls"] = json!([[490, 0, 510, 1_400]]);
    let mut run = ok(
        "tilt_lab.move",
        json!({"puzzle": puzzle, "state": ball_at(&across, 200, 700), "move": tilt(100, 0), "elapsed_ms": 1_005}),
    )["state"]
        .clone();
    for t in (1_010..4_000).step_by(5) {
        run = ok(
            "tilt_lab.move",
            json!({"puzzle": puzzle, "state": run, "move": null, "elapsed_ms": t}),
        )["state"]
            .clone();
    }
    assert!(int(&run["game"], "x") <= 460_001, "{}", run["game"]["x"]);
}

#[test]
fn a_ball_over_a_hole_falls_and_goes_back_to_the_start_at_rest() {
    let puzzle = make(5, json!({}));
    let start = first_state(&puzzle);
    let board = &start["game"]["board"];
    let path = places(&board["path"]);
    let (hx, hy) = places(&board["holes"])[0];
    // moving, 5 units off a hole's middle: in it
    let mut state = ball_at(&start, hx, hy + 5);
    state["game"]["vx"] = json!(500);
    state["game"]["vy"] = json!(-300);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "falls"), int(&after, "goals")), (1, 0));
    assert_eq!(
        (
            int(&after, "x"),
            int(&after, "y"),
            int(&after, "vx"),
            int(&after, "vy")
        ),
        (path[0].0 * 1_000, path[0].1 * 1_000, 0, 0)
    );
    // 60 units off it (its radius is 44), on a board with no wall: not in it
    assert!(HOLE_R < 60);
    let mut bare = ball_at(&start, hx, hy + if hy < 700 { 60 } else { -60 });
    bare["game"]["board"]["walls"] = json!([]);
    let after = one_tick(&puzzle, &bare);
    assert_eq!(int(&after, "falls"), 0);
}

#[test]
fn a_gem_is_taken_by_rolling_over_it_once() {
    let puzzle = make(4, json!({}));
    let start = first_state(&puzzle);
    let gems = places(&start["game"]["board"]["gems"]);
    let (gx, gy) = gems[0];
    let after = one_tick(&puzzle, &ball_at(&start, gx + 10, gy));
    assert_eq!((int(&after, "gems"), int(&after, "falls")), (1, 0));
    let left = places(&after["board"]["gems"]);
    assert_eq!(left.len(), 2);
    assert!(!left.contains(&(gx, gy)));
    // a gem stays taken when the ball goes on over the place, and the facts carry the gems
    let taken = ok(
        "tilt_lab.move",
        json!({"puzzle": puzzle, "state": ball_at(&start, gx + 10, gy), "move": null, "elapsed_ms": 1_005}),
    );
    let again = ok(
        "tilt_lab.move",
        json!({"puzzle": puzzle, "state": taken["state"], "move": null, "elapsed_ms": 1_100}),
    );
    assert_eq!(int(&again["state"]["game"], "gems"), 1);
    let facts = ok(
        "tilt_lab.result",
        json!({"puzzle": puzzle, "state": again["state"]}),
    );
    assert_eq!(
        (
            int(&facts, "goals"),
            int(&facts, "falls"),
            int(&facts, "gems")
        ),
        (0, 0, 1)
    );
    // no gems on ask
    let bare = make(4, json!({"gems": 0}));
    assert!(places(&first_state(&bare)["game"]["board"]["gems"]).is_empty());
}

#[test]
fn the_goal_scores_and_brings_a_new_board_with_a_hole_more() {
    let puzzle = make(7, json!({}));
    let start = first_state(&puzzle);
    let first = start["game"]["board"].clone();
    let path = places(&first["path"]);
    let (gx, gy) = path[path.len() - 1];
    let mut state = ball_at(&start, gx, gy);
    state["game"]["vx"] = json!(800);
    let after = one_tick(&puzzle, &state);
    assert_eq!((int(&after, "goals"), int(&after, "falls")), (1, 0));
    let board = &after["board"];
    assert_ne!(*board, first);
    let next = places(&board["path"]);
    assert_eq!(next[0].1, (ROWS - 1) * CELL + CELL / 2);
    assert_eq!(places(&board["holes"]).len(), 3);
    assert_eq!(places(&board["gems"]).len(), 3);
    // the ball is on the new board's start, at rest
    assert_eq!(
        (
            int(&after, "x"),
            int(&after, "y"),
            int(&after, "vx"),
            int(&after, "vy")
        ),
        (next[0].0 * 1_000, next[0].1 * 1_000, 0, 0)
    );
    // no hole on ask, and no wall knocked through: a maze closes 24 edges
    let bare = make(7, json!({"holes": 0, "more": 0, "open": 0}));
    let board = &first_state(&bare)["game"]["board"];
    assert!(places(&board["holes"]).is_empty());
    assert_eq!(closed_edges(&boxes(board)), 24);
}

#[test]
fn a_ball_nobody_tilts_stays_on_the_start_for_the_whole_play() {
    for seed in 1..=3 {
        let puzzle = make(seed, json!({}));
        let r = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": []}));
        assert_eq!(r["result"]["ended"], "time", "seed {seed}");
        assert_eq!(
            (int(&r["result"], "goals"), int(&r["result"], "falls")),
            (0, 0)
        );
        assert_eq!(r["state"]["game"]["x"], first_state(&puzzle)["game"]["x"]);
    }
}

#[test]
fn the_computer_rolls_through_board_after_board_along_the_maze_and_its_log_replays_to_the_same_end()
{
    for seed in 1..=12 {
        let puzzle = make(seed, json!({}));
        let solved = ok("tilt_lab.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let back = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": taps}));
        assert_eq!(back["result"], solved["result"], "seed {seed}");
        let r = &solved["result"];
        println!("seed {seed}: {r} ({} inputs)", taps.len());
        assert_eq!(r["ended"], "time", "seed {seed}: {r}");
        assert!(int(r, "goals") >= 10, "seed {seed}: {r}");
        // it keeps to the way: no hole
        assert_eq!(int(r, "falls"), 0, "seed {seed}: {r}");
        // a log of one input at most every 50 ms
        assert!(taps.len() <= 1_200, "seed {seed}: {} inputs", taps.len());
        // each board has a hole more than the one before, to as many as the places for them: a turn or a
        // straight of the way (its cells but the start and the goal) and each cell off it, 33 in all
        let board = &back["state"]["game"]["board"];
        assert_eq!(
            places(&board["holes"]).len() as i64,
            (2 + int(r, "goals")).min(33),
            "seed {seed}"
        );
    }
}

#[test]
fn a_phones_frames_of_the_computers_play_and_the_servers_replay_end_the_same() {
    let puzzle = make(2, json!({}));
    let solved = ok("tilt_lab.solve", json!({"puzzle": puzzle}));
    let taps = solved["taps"].as_array().unwrap();
    // a frame every 16 or 17 ms: each input of the play goes in at the first frame after its time
    let mut state = first_state(&puzzle);
    let (mut log, mut next, mut t) = (Vec::new(), 0, 0);
    loop {
        t += 16 + t / 16 % 2;
        let mv = taps
            .get(next)
            .filter(|tap| int(tap, "t_ms") <= t)
            .map(|tap| int(tap, "value"));
        next += usize::from(mv.is_some());
        let out = ok(
            "tilt_lab.move",
            json!({"puzzle": puzzle, "state": state, "move": mv, "elapsed_ms": t}),
        );
        state = out["state"].clone();
        if let Some(value) = mv {
            log.push(json!({"t_ms": t, "cell": 0, "value": value}));
        }
        if out["finished"] == true {
            break;
        }
    }
    let back = ok("tilt_lab.check", json!({"puzzle": puzzle, "taps": log}));
    assert_eq!(back["state"], state);
    assert_eq!(back["bad_log"], Value::Null);
}

#[test]
fn settings_out_of_range_are_held_to_what_plays_and_a_state_that_does_not_fit_is_refused() {
    let held = make(
        1,
        json!({"accel": 1, "holes": 99, "more": 99, "play_s": 1, "open": 99, "tighten": 99, "gems": 99}),
    );
    assert_eq!(
        (
            int(&held, "accel"),
            int(&held, "holes"),
            int(&held, "more"),
            int(&held, "play_s"),
            int(&held, "open"),
            int(&held, "tighten"),
            int(&held, "gems")
        ),
        (40, 20, 10, 10, 30, 10, 10)
    );
    let puzzle = make(1, json!({}));
    let move_with = |state: &Value| {
        call(&json!({"fn": "tilt_lab.move", "args": {"puzzle": puzzle, "state": state, "move": null, "elapsed_ms": 2_000}}).to_string())
    };
    let mut state = first_state(&puzzle);
    state["game"]["board"]["path"] = json!([[100, 100]]);
    assert!(move_with(&state).contains("\"error\""));
    // a wall far outside the board
    let mut state = first_state(&puzzle);
    state["game"]["board"]["walls"] = json!([[0, 0, 90_000, 20]]);
    assert!(move_with(&state).contains("\"error\""));
}
