//! Gem Mine (src/gem_mine.rs): its 50 levels are well made and each is won by the computer, the endless game never makes a mine that can't be
//! cleared, the same log ends the same way, and every rule does what it says. `the_numbers` and `the_endless_numbers` (ignored) print how a
//! good, an average and a careless player fare.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, READY_MS, Run, TICK_MS, begin, input_at, run_to};
use game_engine::call;
use game_engine::gem_mine::{COLS, GemMine as G, LEVELS, Puzzle, ROW, ROWS, SEEP, SHOOT, Skill, State, WARN, WET, WOBBLE, maps, think};
use serde_json::{Value, json};

const UP: i64 = 0;
const RIGHT: i64 = 1;
const DOWN: i64 = 2;
const LEFT: i64 = 3;

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn level(n: i64) -> Puzzle {
    G::make(1, &serde_json::from_value(json!({"level": n})).unwrap())
}

/// A level of our own: its first rows (earth under them, and a gem in the last corner), with no monster unless `hard` changes it.
fn own(rows: &[&str], hard: Value) -> Puzzle {
    let mut cells: String = rows.concat();
    cells += &".".repeat((COLS * ROWS) as usize - cells.len() - 1);
    cells += "*";
    let mut numbers = json!({"monsters": 0, "most": 4, "gap": 200, "speed": 16, "smart": 100, "dig_every": 0, "dig_for": 800, "dig_speed": 10, "charge": 600, "feast": 0, "dark": false});
    for (name, value) in hard.as_object().unwrap() {
        numbers[name] = value.clone();
    }
    serde_json::from_value(json!({"seed": 1, "play_s": 600, "lives": 3, "level": 1, "goal": 1, "stars": [0, 1], "mine": {"cells": cells, "hard": numbers}})).unwrap()
}

struct Play {
    p: Puzzle,
    run: Run<State>,
}

impl Play {
    fn new(rows: &[&str], hard: Value) -> Play {
        let p = own(rows, hard);
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + TICK_MS);
        Play { p, run }
    }
    fn pass(&mut self, ticks: i64) -> &State {
        let to = (self.run.tick + ticks) * TICK_MS;
        run_to::<G>(&self.p, &mut self.run, to);
        &self.run.game
    }
    fn give(&mut self, value: i64, ticks: i64) -> &State {
        let now = self.run.tick * TICK_MS;
        input_at::<G>(&self.p, &mut self.run, value, now);
        self.pass(ticks)
    }
    /// Run on until `done`; the ticks it took.
    fn until(&mut self, most: i64, done: impl Fn(&State) -> bool) -> i64 {
        for t in 0..most {
            if done(&self.run.game) {
                return t;
            }
            self.pass(1);
        }
        panic!("not within {most} ticks");
    }
    fn cell(&self, c: i64, r: i64) -> char {
        self.run.game.cells.as_bytes()[(r * COLS + c) as usize] as char
    }
}

fn things(p: &Puzzle) -> String {
    let (cells, hard) = (&p.mine.as_ref().unwrap().cells, &p.mine.as_ref().unwrap().hard);
    let count = |c: char| cells.matches(c).count();
    let mut names = vec![format!("{} gems", p.goal), format!("{} monsters", hard.monsters)];
    for (name, n) in [("sacks", count('$')), ("stone", count('#')), ("doors", count('D')), ("portals", count('O')), ("lava", count('~')), ("diggers", (hard.dig_every > 0) as usize), ("dark", hard.dark as usize)] {
        if n > 0 {
            names.push(if n > 1 { format!("{n} {name}") } else { name.into() });
        }
    }
    names.join(", ")
}

#[test]
fn the_levels_are_well_made() {
    assert_eq!(LEVELS, 50);
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let mine = p.mine.as_ref().unwrap();
        let cells = mine.cells.as_bytes();
        let at = |c: i64, r: i64| if (0..COLS).contains(&c) && (0..ROWS).contains(&r) { cells[(r * COLS + c) as usize] } else { b'#' };
        let open = |c: i64, r: i64| matches!(at(c, r), b'_' | b'C' | b'B' | b'o' | b'O' | b'F');
        assert_eq!(cells.len() as i64, COLS * ROWS, "level {n}");
        assert!(cells.iter().all(|c| b"._*o#$KDO~CBF".contains(c)), "level {n}: a letter that is none");
        assert!(maps::whole(cells), "level {n}: something in it can't be reached");
        assert!(p.goal >= 12, "level {n}: {} gems", p.goal);
        assert_eq!(mine.cells.contains('B'), mine.hard.monsters > 0, "level {n}: a burrow for its monsters");
        assert_eq!(mine.cells.contains('D'), mine.cells.contains('K'), "level {n}: a key for its doors");
        for (i, &cell) in cells.iter().enumerate() {
            let (c, r) = (i as i64 % COLS, i as i64 / COLS);
            match cell {
                b'$' => assert!(!open(c, r + 1), "level {n}: the sack at {c}, {r} stands on nothing"),
                b'~' => assert!(!open(c, r + 1) && !open(c - 1, r) && !open(c + 1, r), "level {n}: the lava at {c}, {r} runs out at once"),
                _ => {}
            }
        }
        // the same everywhere: the seed is not read
        let other = G::make(99, &serde_json::from_value(json!({"level": n})).unwrap());
        assert_eq!(json!(Puzzle { seed: 1, ..other }), json!(p));
        assert_eq!(json!(begin::<G>(&p)), json!(begin::<G>(&level(n))));
    }
    let endless = ok("gem_mine.make", json!({"seed": 7, "settings": {}}));
    let mut keys: Vec<&String> = endless.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["lives", "play_s", "seed"]);
    assert_eq!(level(51).level, 50);
}

/// The computer wins every level, and the log it makes replays to the same end.
#[test]
fn the_computer_clears_every_level() {
    println!("level  lost  seconds  things");
    let mut failed = vec![];
    for n in 1..=LEVELS as i64 {
        let puzzle = ok("gem_mine.make", json!({"seed": 1, "settings": {"level": n}}));
        let solved = ok("gem_mine.solve", json!({"puzzle": puzzle}));
        let result = &solved["result"];
        println!("{n:5} {:5} {:8}  {}", result["used"], result["ms"].as_i64().unwrap() / 1_000, things(&level(n)));
        if result["ended"] != "clear" {
            failed.push(format!("level {n}: {result}"));
        }
        let checked = ok("gem_mine.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
        assert_eq!(&checked["result"], result, "level {n}");
        assert_eq!(checked["bad_log"], Value::Null, "level {n}");
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Every mine of the endless game can be cleared whole, and plays on from mine to mine.
#[test]
fn the_endless_game_never_makes_an_impossible_mine() {
    for seed in 0..60 {
        for n in 0..40 {
            let mine = maps::endless(seed, n);
            let cells = mine.cells.as_bytes();
            assert!(maps::whole(cells), "seed {seed}, mine {n}");
            let gems = mine.cells.matches('*').count();
            assert!((16..=56).contains(&gems), "seed {seed}, mine {n}: {gems} gems");
            assert!(mine.cells.matches('$').count() >= 2, "seed {seed}, mine {n}: sacks");
            for (i, _) in cells.iter().enumerate().filter(|(_, c)| **c == b'~') {
                let (c, r) = (i as i64 % COLS, i as i64 / COLS);
                let dry = |c: i64, r: i64| !(0..COLS).contains(&c) || cells[(r * COLS + c) as usize] != b'_';
                assert!(dry(c - 1, r) && dry(c + 1, r) && dry(c, r + 1), "seed {seed}, mine {n}: lava runs out at once");
            }
            assert_eq!(json!(mine), json!(maps::endless(seed, n)));
        }
    }
    let p = G::make(3, &serde_json::from_value(json!({"play_s": 400})).unwrap());
    let (run, _) = play(&p, &Skill::GOOD, 0, 3);
    assert!(run.game.map >= 2, "{}", run.game.map);
    assert!(run.game.points > 2_000);
}

// ---------------------------------------------------------------- the rules, one by one

#[test]
fn the_cube_digs_on_and_remembers_a_turn() {
    let mut play = Play::new(&["...........", "..C........", "...........", "..........."], json!({}));
    assert_eq!(play.pass(300).cube.v, 0, "it stands until it is turned");
    let g = play.give(RIGHT, 60);
    assert!(g.cube.c > 2 && g.cube.r == 1);
    assert_eq!(play.cell(3, 1), '_');
    // a turn asked between two squares waits for the next one's middle
    play.until(100, |g| g.cube.far > 600);
    let c = play.run.game.cube.c;
    play.give(DOWN, 40);
    assert_eq!((play.run.game.cube.c, play.run.game.cube.way), (c + 1, DOWN as usize));
    // one asked just past a middle turns at that middle
    play.give(RIGHT, 1);
    play.until(200, |g| g.cube.way == RIGHT as usize && (100..200).contains(&g.cube.far));
    let (c, r) = (play.run.game.cube.c, play.run.game.cube.r);
    play.give(DOWN, 30);
    assert_eq!((play.run.game.cube.c, play.run.game.cube.way), (c, DOWN as usize));
    assert!(play.run.game.cube.r >= r);
    // and back at once
    let y = play.run.game.cube.y();
    assert!(play.give(UP, 4).cube.y() < y);
}

#[test]
fn stone_is_never_dug() {
    let mut play = Play::new(&["...........", "..C.#......", "...........", "..........."], json!({}));
    let g = play.give(RIGHT, 400);
    assert_eq!((g.cube.c, g.cube.r, g.cube.v), (3, 1, 0));
    assert_eq!(play.give(DOWN, 80).cube.c, 3);
    assert_eq!(play.cell(4, 1), '#');
}

#[test]
fn eight_gems_without_a_pause_fill_the_shot() {
    let mut play = Play::new(&["...........", ".C********.", "...........", "..........."], json!({}));
    play.run.game.charge = 5_000;
    let g = play.give(RIGHT, 600);
    assert_eq!((g.gems, g.rows, g.charge), (ROW, 1, 0));
    // a level counts its gems, no points
    assert_eq!(g.points, ROW);
    // two squares without one are no pause, three are
    for (squares, row) in [(".C***..****", 7), (".C***...***", 3)] {
        let mut play = Play::new(&["...........", squares, "...........", "..........."], json!({}));
        assert_eq!(play.give(RIGHT, 640).row, row);
    }
}

#[test]
fn a_sack_wobbles_then_falls_and_bursts() {
    // dug under: a second's wobble, then it falls three squares and bursts
    let rows = ["....$......", ".....______", "...._......", "...._......", "..........."];
    let mut play = Play::new(&[rows[0], ".C..._.....", rows[2], rows[3], rows[4]], json!({}));
    play.give(RIGHT, 1);
    play.until(400, |g| g.sacks[0].wobble == 1);
    let c = play.run.game.cube.c;
    assert!(c >= 3);
    assert_eq!(play.until(400, |g| g.sacks[0].v > 0), WOBBLE - 1);
    assert!(play.run.game.cube.x() > 5_000, "the cube had the time to go on");
    play.until(400, |g| g.sacks.is_empty());
    let gold = &play.run.game.gold[0];
    assert_eq!((gold.c, gold.r), (4, 3));
    // one square only: it stays a sack
    let mut play = Play::new(&["....$......", ".C.........", "...........", "..........."], json!({}));
    play.give(RIGHT, 700);
    assert_eq!((play.run.game.sacks[0].r, play.run.game.gold.len()), (1, 0));
    // the gold fills the shot
    let mut play = Play::new(&["....$......", ".C.........", "...._......", "..........."], json!({}));
    play.give(RIGHT, 90);
    play.until(600, |g| !g.gold.is_empty());
    play.run.game.charge = 5_000;
    play.give(LEFT, 1);
    play.until(900, |g| g.cube.c == 4 && g.cube.far < 100);
    play.give(DOWN, 200);
    assert!(play.run.game.gold.is_empty() && play.run.game.charge < 5_000 - 1_100);
}

#[test]
fn a_falling_sack_crushes_the_cube_and_monsters() {
    // the cube stands in the hole under it
    let mut play = Play::new(&["....$......", "...........", "....C......", "..........."], json!({}));
    play.give(UP, 1);
    play.until(600, |g| g.pause > 0);
    assert_eq!((play.run.game.why.as_str(), play.run.game.lives, play.run.game.used), ("sack", 2, 1));
    // a monster in the tunnel under it
    let mut play = Play::new(&["....$......", "__________B", "...........", "C.........."], json!({"monsters": 2}));
    while play.run.game.monsters.first().is_none_or(|m| m.at.x() > 4_300) {
        play.run.game.sacks[0].wobble = 0;
        play.pass(1);
    }
    play.run.game.sacks[0].wobble = WOBBLE;
    play.until(100, |g| g.killed > 0);
    assert_eq!(play.run.game.lives, 3);
}

#[test]
fn a_sack_is_pushed_sideways_and_tips_over_a_hole() {
    let mut play = Play::new(&["...........", ".C.$.......", "......_....", "......_....", "......_....", "..........."], json!({}));
    play.give(RIGHT, 1);
    play.until(1_000, |g| g.sacks.first().is_none_or(|s| s.v > 0));
    assert_eq!(play.run.game.sacks[0].c, 6);
    play.until(200, |g| g.sacks.is_empty());
    assert_eq!(play.run.game.gold[0].r, 4);
    assert_eq!(play.run.game.lives, 3);
    // not into stone, nor up
    let mut play = Play::new(&["...$.......", ".C.$#......", "...........", "..........."], json!({}));
    assert_eq!(play.give(RIGHT, 300).cube.c, 2);
    assert_eq!(play.run.game.sacks[1].c, 3);
}

#[test]
fn a_sack_is_never_at_rest_on_a_gem() {
    let mut play = Play::new(&["....$......", ".C..*......", "....*......", "....#......"], json!({}));
    play.run.game.cells.replace_range(26..=26, "o");
    play.give(RIGHT, 800);
    assert!(play.run.game.sacks.is_empty());
    assert_eq!((play.run.game.gold[0].r, play.cell(4, 2)), (2, 'o'));
}

#[test]
fn a_shot_goes_straight_on_and_then_recharges() {
    let mut play = Play::new(&["...........", "C_________B", "...........", "..........."], json!({"monsters": 1}));
    play.until(600, |g| g.monsters.first().is_some_and(|m| m.rise == 0));
    play.give(SHOOT, 1);
    assert!(play.run.game.shot.is_some());
    play.until(300, |g| g.killed == 1);
    // the last monster gone clears the mine
    assert_eq!(play.run.game.why, "clear");
    play.until(400, |g| g.pause == 0);
    assert_eq!(play.run.ended.as_deref(), Some("clear"));
    // no second shot until it is full, and none into the earth
    let mut play = Play::new(&["...........", "C___.......", "...........", "..........."], json!({}));
    play.give(SHOOT, 100);
    play.give(SHOOT, 1);
    assert_eq!((play.run.game.shots, play.run.game.shot.is_none()), (1, true));
    play.pass(600);
    play.give(RIGHT, 120);
    play.pass(50);
    play.give(SHOOT, 1);
    assert_eq!((play.run.game.shots, play.run.game.dry, play.run.game.charge), (1, 1, 0));
    // a sack shot bursts
    let mut play = Play::new(&["...........", "C___$......", "...........", "..........."], json!({}));
    play.give(SHOOT, 100);
    assert!(play.run.game.sacks.is_empty() && play.run.game.gold[0].c == 4);
}

#[test]
fn a_monster_follows_the_tunnels_and_takes_a_life() {
    let mut play = Play::new(&["B..........", "__________.", ".........C.", "..........."], json!({"monsters": 2}));
    play.until(3_000, |g| g.pause > 0);
    let g = &play.run.game;
    assert_eq!((g.why.as_str(), g.lives, g.out), ("monster", 2, g.out));
    play.until(600, |g| g.pause == 0);
    let g = &play.run.game;
    assert!(g.monsters.is_empty() && g.out == 0 && !g.awake, "they are back, the cube at its start");
    assert_eq!((g.cube.c, g.cube.r), (9, 2));
    // three lives
    play.until(20_000, |g| g.lives == 0);
    play.pass(400);
    assert_eq!(play.run.ended.as_deref(), Some("lives"));
}

#[test]
fn no_monster_comes_out_on_the_cube() {
    let mut play = Play::new(&["B_C........", "...........", "...........", "..........."], json!({"monsters": 2}));
    assert_eq!(play.pass(2_000).out, 0);
    play.give(RIGHT, 300);
    assert!(play.run.game.out > 0);
}

#[test]
fn a_digger_warns_then_goes_through_earth() {
    let mut play = Play::new(&["B..........", "...........", "...........", ".........C."], json!({"monsters": 1, "dig_every": 300}));
    play.until(1_000, |g| g.monsters.first().is_some_and(|m| m.warn > 0));
    let t = play.until(1_000, |g| g.monsters[0].dig > 0);
    assert!((WARN - 1..=WARN).contains(&t), "{t}");
    play.pass(400);
    let m = &play.run.game.monsters[0];
    assert!(m.at.c + m.at.r > 2);
    play.until(4_000, |g| g.pause > 0);
}

#[test]
fn the_fruit_turns_the_chase_round() {
    let mut play = Play::new(&["B_________.", "_........._", "_____C_____", "..........."], json!({"monsters": 2, "feast": 1_600, "speed": 1}));
    play.until(2_000, |g| g.fruit == 1);
    play.run.game.spot = [8, 2];
    play.give(RIGHT, 1);
    play.until(200, |g| g.fruit == 2);
    assert!(play.run.game.feast > 1_590);
    // put in their way, they are eaten
    for i in 0..2 {
        let cube = play.run.game.cube;
        play.run.game.monsters[0].at = cube;
        play.pass(1);
        assert_eq!((play.run.game.eaten, play.run.game.killed, play.run.game.lives), (i + 1, i + 1, 3));
    }
    assert_eq!(play.run.game.why, "clear");
}

#[test]
fn each_eaten_is_worth_twice_the_one_before() {
    let mut p = own(&["B_________.", "..........C"], json!({"monsters": 4, "gap": 130, "feast": 1_600, "speed": 1}));
    (p.level, p.goal) = (0, 0);
    let mut run = begin::<G>(&p);
    run_to::<G>(&p, &mut run, READY_MS + 1_200 * TICK_MS);
    assert_eq!(run.game.monsters.len(), 4);
    run.game.feast = 1_000;
    let mut points = vec![];
    for t in 1..=3 {
        let was = run.game.points;
        run.game.monsters[0].at = run.game.cube;
        run_to::<G>(&p, &mut run, READY_MS + (1_200 + t) * TICK_MS);
        points.push(run.game.points - was);
    }
    assert_eq!(points, [200, 400, 800]);
}

#[test]
fn the_key_opens_every_door() {
    let mut play = Play::new(&["...........", ".C.D.......", ".K.D.......", "..........."], json!({}));
    assert_eq!(play.give(RIGHT, 200).cube.c, 2);
    play.give(LEFT, 20);
    play.give(DOWN, 120);
    assert_eq!((play.cell(1, 2), play.cell(3, 1), play.cell(3, 2)), ('_', '_', '_'));
}

#[test]
fn a_portal_leads_to_the_other_one_the_same_way_on() {
    let mut play = Play::new(&["...........", ".C.O.......", "...........", "......O....", "..........."], json!({}));
    play.give(RIGHT, 1);
    play.until(200, |g| g.cube.r == 3);
    assert_eq!(play.run.game.cube.way, RIGHT as usize);
    play.pass(60);
    assert_eq!(play.cell(7, 3), '_');
}

#[test]
fn lava_runs_out_down_first_burns_and_dries() {
    let mut play = Play::new(&["....~......", "...........", "...........", "C.........."], json!({}));
    for r in 1..3 {
        play.run.game.cells.replace_range(r * COLS as usize + 2..=r * COLS as usize + 6, "_____");
    }
    let warned = play.until(1_000, |g| !g.wet.is_empty());
    assert!((SEEP - 1..=SEEP).contains(&warned));
    assert_eq!((play.run.game.wet[0].c, play.run.game.wet[0].r), (4, 1));
    play.until(1_000, |g| g.wet.len() == 4);
    assert!(play.run.game.wet[1..].iter().all(|w| w.r == 2), "down first, then along the bottom");
    // a pool run dry is stone, and the tunnel is dry again
    assert_eq!(play.cell(4, 0), '#');
    play.pass(WET);
    assert!(play.run.game.wet.is_empty());
    // the cube in its way
    let mut play = Play::new(&["....~......", "....C......", "...........", "..........."], json!({}));
    play.until(1_000, |g| g.pause > 0);
    assert_eq!(play.run.game.why, "lava");
}

#[test]
fn a_kept_play_goes_on_the_same() {
    for settings in [json!({}), json!({"level": 29})] {
        let puzzle = ok("gem_mine.make", json!({"seed": 5, "settings": settings}));
        let solved = ok("gem_mine.solve", json!({"puzzle": puzzle}));
        let taps = solved["taps"].as_array().unwrap();
        let mut whole = ok("gem_mine.start", json!({"puzzle": puzzle}));
        let mut live = ok("gem_mine.open", json!({"puzzle": puzzle}))["live"].clone();
        for (i, tap) in taps.iter().take(60).enumerate() {
            let now = json!({"move": tap["value"], "elapsed_ms": tap["t_ms"]});
            whole = ok("gem_mine.move", json!({"puzzle": puzzle, "state": whole, "move": now["move"], "elapsed_ms": now["elapsed_ms"]}))["state"].clone();
            let stepped = ok("arcade.step", json!({"live": live, "move": now["move"], "elapsed_ms": now["elapsed_ms"]}));
            assert_eq!(stepped["state"], whole);
            // left and opened again from its state
            if i % 20 == 19 {
                ok("arcade.close", json!({"live": live}));
                live = ok("gem_mine.open", json!({"puzzle": puzzle, "state": whole}))["live"].clone();
            }
        }
    }
}

// ---------------------------------------------------------------- the numbers

/// A play by a computer of this `skill` whose turns come up to `slow` ticks late; `again` another one of the same.
fn play(p: &Puzzle, skill: &Skill, slow: u64, again: u64) -> (Run<State>, i64) {
    let mut run = begin::<G>(p);
    let last = (READY_MS + G::play_ms(p)) / TICK_MS;
    let mut rng = 0x9e37_79b9_7f4a_7c15u64 ^ (again + 1).wrapping_mul(0x1234_5678_9abc_def1);
    run.game = serde_json::from_value({
        // each play meets other monsters
        let mut g = json!(run.game);
        g["dice"] = json!(1 + (rng % 2_000_000_000) as i64);
        g
    })
    .unwrap();
    let mut due: Option<(i64, i64)> = None;
    let mut inputs = 0;
    while run.ended.is_none() && run.tick < last {
        if run.ms() > 0 {
            if due.is_none() {
                if let Some(value) = think(p, &run.game, run.ms(), skill) {
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    due = Some((run.tick + (rng % (slow + 1)) as i64, value));
                }
            }
            if let Some((tick, value)) = due.filter(|d| d.0 <= run.tick) {
                let _ = tick;
                let now = run.tick * TICK_MS;
                input_at::<G>(p, &mut run, value, now);
                inputs += 1;
                due = None;
            }
        }
        let to = (run.tick + 1) * TICK_MS;
        run_to::<G>(p, &mut run, to);
    }
    (run, inputs)
}

const PLAYERS: [(&str, Skill, u64); 3] = [("good", Skill { sight: 320, dull: 2 }, 12), ("average", Skill { sight: 150, dull: 14 }, 40), ("careless", Skill { sight: 50, dull: 35 }, 70)];

/// `cargo test --profile fast-test --test gem_mine the_numbers -- --ignored --nocapture`: how many of 12 plays of each player win each level,
/// how many without losing a life, and the seconds a win takes.
#[test]
#[ignore]
fn the_numbers() {
    println!("level   good: won 3star  s   average: won 3star  s   careless: won 3star  s   things");
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let mut line = format!("{n:5}");
        for (_, skill, slow) in &PLAYERS {
            let runs: Vec<_> = (0..12).map(|k| play(&p, skill, *slow, k).0).collect();
            let won: Vec<_> = runs.iter().filter(|r| r.ended.as_deref() == Some("clear")).collect();
            let clean = won.iter().filter(|r| r.game.used == 0).count();
            let time = won.iter().map(|r| r.ms() / 1_000).sum::<i64>() / won.len().max(1) as i64;
            line += &format!("  {:10}% {:3}% {time:4}", won.len() * 100 / 12, clean * 100 / 12);
        }
        println!("{line}   {}", things(&p));
    }
}

/// The same for the endless game: how many mines each player clears and the points, over 20 plays.
#[test]
#[ignore]
fn the_endless_numbers() {
    for (name, skill, slow) in &PLAYERS {
        let mut runs: Vec<_> = (0..20).map(|k| play(&G::make(k, &serde_json::from_value(json!({"play_s": 1_500})).unwrap()), skill, *slow, k).0).collect();
        runs.sort_by_key(|r| r.game.points);
        let mines: Vec<i64> = runs.iter().map(|r| r.game.map).collect();
        println!("{name}: mines {mines:?}, points in the middle {}, seconds {}", runs[10].game.points, runs[10].ms() / 1_000);
    }
}
