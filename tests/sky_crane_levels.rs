//! Sky Crane's 50 levels (src/sky_crane.rs, src/sky_crane/levels.rs): each is well made, the computer builds every one with
//! the fewest blocks and its log replays to the same end, a miss costs only its block, and every new thing does what it says.
//! `the_numbers` (ignored) prints how hard each level is for a player who lets go a little early or late.
#![cfg(feature = "arcade")]

use game_engine::arcade::{Arcade, READY_MS, Run, TICK_MS, begin, input_at, run_to};
use game_engine::call;
use game_engine::sky_crane::levels::ALL;
use game_engine::sky_crane::{FALL, GOLD, HEAVY, KINDS, LANE, LEVELS, Puzzle, SkyCrane as G, State, bird_at};
use serde_json::{Value, json};

fn ok(name: &str, args: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap();
    assert!(answer.get("ok").is_some(), "{name}: {answer}");
    answer["ok"].clone()
}

fn level(n: i64) -> Puzzle {
    G::make(1, &serde_json::from_value(json!({"level": n})).unwrap())
}

/// The blocks the computer needs: the goal less the floors already built.
fn fewest(p: &Puzzle) -> i64 {
    p.goal - p.start.len() as i64
}

/// A play of level `n` at its clock's 2nd tick, the block on the rope.
fn begun(n: i64) -> (Puzzle, Run<State>) {
    let p = level(n);
    let mut run = begin::<G>(&p);
    run_to::<G>(&p, &mut run, READY_MS + 2 * TICK_MS);
    (p, run)
}

/// The play run on `ticks` ticks.
fn pass(p: &Puzzle, run: &mut Run<State>, ticks: i64) {
    let to = (run.tick + ticks) * TICK_MS;
    run_to::<G>(p, run, to);
}

/// The block let go at `x` (thousandths) and the play run on `ticks` ticks.
fn drop_x(p: &Puzzle, run: &mut Run<State>, x: i64, ticks: i64) {
    run.game.x = x;
    let now = run.tick * TICK_MS;
    input_at::<G>(p, run, 0, now);
    pass(p, run, ticks);
}

/// The same, `off` off the tower's top.
fn drop_at(p: &Puzzle, run: &mut Run<State>, off: i64, ticks: i64) {
    let x = top(run) + off;
    drop_x(p, run, x, ticks);
}

/// The tower's top (thousandths), standing still.
fn top(run: &Run<State>) -> i64 {
    *run.game.floors.last().unwrap()
}

fn letters(p: &Puzzle) -> String {
    let has = |c: char| p.blocks.contains(c);
    let mut names = vec![];
    for (name, there) in [
        ("wide", has('w')),
        ("thin", has('t')),
        ("heavy", has('h')),
        ("gold", has('g')),
        ("uneven", p.uneven != 0),
        ("wind", p.wind != 0),
        ("base", p.base_w != 200_000 || p.base_x != 0),
        ("built", !p.start.is_empty()),
        ("bird", p.bird.is_some()),
    ] {
        if there {
            names.push(name);
        }
    }
    names.join(" ")
}

#[test]
fn the_levels_are_well_made() {
    assert_eq!(ALL.len(), 50);
    assert_eq!(LEVELS, 50);
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let m = fewest(&p);
        let [three, two] = p.stars.unwrap();
        assert_eq!(p.level, n);
        assert!(m >= 4 && m <= three && three < two && two <= p.drops, "level {n}: the stars and the blocks must be in order");
        assert!(p.blocks.chars().all(|c| KINDS.iter().any(|k| k.0 == c)), "level {n}: a block that is not a kind");
        assert_eq!(p.blocks.contains('g'), p.gold > 0, "level {n}: gold says how near a golden floor must land");
        assert!(p.gold == 0 || (p.perfect + 4..=40).contains(&p.gold), "level {n}: a golden floor can be put right by a person");
        // the base is on the field, and each built floor stands on the one under it
        assert!(p.base_x.abs() + p.base_w / 2 <= 250_000 && p.base_w >= 100_000, "level {n}: base");
        let mut below = 0;
        for &off in &p.start {
            assert!((off - below).abs() <= 60_000, "level {n}: a built floor that leans too far");
            below = off;
        }
        assert!(p.bird.as_ref().is_none_or(|b| b.speed.abs() >= 1_000 && b.gap_ms >= 400), "level {n}: bird");
        // the same everywhere: the seed is not read
        let other = G::make(99, &serde_json::from_value(json!({"level": n})).unwrap());
        assert_eq!(json!(Puzzle { seed: 1, ..other }), json!(p));
        assert_eq!(json!(begin::<G>(&p)), json!(begin::<G>(&level(n))));
    }
    // the endless game's puzzle says nothing of levels, and a level that is not there is the last one
    let endless = ok("sky_crane.make", json!({"seed": 7, "settings": {}}));
    let mut keys: Vec<&String> = endless.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["lives", "min_swing_ms", "perfect", "play_s", "quicker_ms", "seed", "streak", "swing_ms"]);
    assert_eq!(level(51).level, 50);
    assert_eq!(G::make(1, &serde_json::from_value(json!({"play_s": 90_000})).unwrap()).play_s, 90_000);
    assert_eq!(G::make(1, &serde_json::from_value(json!({"play_s": 900_000})).unwrap()).play_s, 100_000);
}

/// The computer builds every level with the fewest blocks, and the log it makes replays to the same end.
#[test]
fn the_computer_clears_every_level() {
    println!("level  goal  blocks  three  two  allowed  seconds  things");
    let mut failed = vec![];
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let puzzle = ok("sky_crane.make", json!({"seed": 1, "settings": {"level": n}}));
        let solved = ok("sky_crane.solve", json!({"puzzle": puzzle}));
        let used = solved["result"]["used"].as_i64().unwrap();
        let [three, two] = p.stars.unwrap();
        println!("{n:5} {:5} {used:7} {three:6} {two:4} {:8} {:8}  {}", p.goal, p.drops, solved["result"]["ms"].as_i64().unwrap() / 1_000, letters(&p));
        if solved["result"]["ended"] != "clear" || used != fewest(&p) {
            failed.push(format!("level {n}: {} after {used} blocks, {} wanted", solved["result"]["ended"], fewest(&p)));
        }
        let checked = ok("sky_crane.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
        assert_eq!(checked["result"], solved["result"], "level {n}");
        assert_eq!(checked["bad_log"], Value::Null, "level {n}");
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A miss costs only its block: no lives are lost, the tower stays, the play goes on; the last block used ends it `out`, and a
/// level is `clear` the moment its top floor has landed.
#[test]
fn a_miss_costs_a_block_and_the_goal_or_the_last_block_ends_the_level() {
    let (p, mut run) = begun(1);
    let top0 = top(&run);
    drop_at(&p, &mut run, 150_000, FALL + 3);
    assert_eq!((run.game.used, run.game.floors.len(), run.game.lives, run.game.lost_x), (1, 1, 0, top0 + 150_000));
    assert_eq!(run.ended, None);
    // the next block is on the rope after its wait
    pass(&p, &mut run, 160);
    assert!(run.game.wait == 0 && run.game.falling == 0 && run.ended.is_none());

    // out of blocks with the goal still ahead
    let (p, mut run) = begun(1);
    run.game.used = p.drops - 1;
    drop_at(&p, &mut run, 150_000, FALL + 3 + 150);
    assert_eq!(run.ended.as_deref(), Some("out"));
    // the floor that reaches the goal: clear once it has landed
    let (p, mut run) = begun(1);
    let mut floors = vec![top(&run); p.goal as usize];
    floors.push(top(&run));
    run.game.kinds = vec![0; floors.len()];
    run.game.floors = floors;
    run.game.about = top(&run);
    drop_at(&p, &mut run, 0, FALL - 1);
    assert_eq!(run.ended, None);
    pass(&p, &mut run, 60);
    assert_eq!((run.ended.as_deref(), run.game.floors.len() as i64 - 1), (Some("clear"), p.goal + 1));
}

/// Wide and thin: a floor is as wide as its kind, and the next block must land with its middle over it.
#[test]
fn a_thin_top_is_a_narrower_mark_and_a_wide_one_a_wider() {
    let p = level(5);
    let land = |kind: i64, off: i64| {
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + 2 * TICK_MS);
        run.game.floors.push(top(&run));
        run.game.kinds = vec![0, kind];
        run.game.about = top(&run);
        let before = run.game.floors.len();
        drop_at(&p, &mut run, off, FALL + 3);
        run.game.floors.len() > before
    };
    // 80 units off the middle: on a plain floor (100 each way) and a wide one (150), past the edge of a thin one (65)
    assert!(land(0, 80_000) && land(1, 80_000) && !land(2, 80_000));
    assert!(land(1, 140_000) && !land(0, 140_000) && land(2, 60_000));
    // a narrow base is the same
    let mut run = begin::<G>(&level(13));
    let base = level(13);
    assert_eq!(base.base_w, 110_000);
    run_to::<G>(&base, &mut run, READY_MS + 2 * TICK_MS);
    drop_at(&base, &mut run, 70_000, FALL + 3);
    assert_eq!(run.game.floors.len(), 1, "a floor 70 units off a base 110 wide is lost");
}

/// A golden floor that is not put nearly right falls away although it lands on the roof; a heavy floor sways the tower more.
#[test]
fn a_golden_floor_must_land_close_and_a_heavy_one_sways_the_tower() {
    let p = level(19);
    let gold = |off: i64| {
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + 2 * TICK_MS);
        run.game.kind = GOLD;
        drop_at(&p, &mut run, off, FALL + 3);
        (run.game.floors.len(), run.game.kinds.clone())
    };
    assert_eq!(gold(30_000), (2, vec![0, GOLD]));
    assert_eq!(gold(50_000).0, 1, "50 units is on the roof but not near enough");
    let p = level(16);
    let sway = |kind: i64| {
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + 2 * TICK_MS);
        run.game.kind = kind;
        drop_at(&p, &mut run, 0, FALL + 3);
        run.game.lean
    };
    assert!(sway(HEAVY) > sway(0) + 30_000, "{} {}", sway(HEAVY), sway(0));
}

/// Wind pushes a falling block steadily; an uneven swing is quicker on its right.
#[test]
fn the_wind_pushes_a_falling_block_and_an_uneven_swing_hurries_on_one_side() {
    let (p, mut run) = begun(11);
    assert_eq!(p.wind, -700);
    let x = top(&run) + 40_000;
    drop_at(&p, &mut run, 40_000, FALL - 1);
    assert_eq!(run.game.x, x + 89 * p.wind);
    let p = level(8);
    let step = |swing: i64| {
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + 2 * TICK_MS);
        run.game.swing = swing;
        pass(&p, &mut run, 1);
        run.game.swing - swing
    };
    // quicker by `uneven` % on the first half, slower by as much on the second (whole numbers: a little off)
    let (quick, slow) = (step(1_000_000), step(3_000_000));
    assert!(quick > slow * 2 && (quick * (100 - p.uneven)).abs_diff(slow * (100 + p.uneven)) < 1_000, "{quick} {slow}");
}

/// A bird knocks off a block that falls through its lane while it is there, and not one that falls while it is away.
#[test]
fn a_bird_knocks_off_a_block_in_its_lane() {
    let p = level(22);
    let bird = p.bird.clone().unwrap();
    let mid = LANE.0 + 5;
    let in_lane = |r: i64| (LANE.0..=LANE.1).any(|f| bird_at(&bird, r + (f - 1) * TICK_MS).is_some());
    let fall = |r: i64, x: i64| {
        let mut run = begin::<G>(&p);
        run_to::<G>(&p, &mut run, READY_MS + r);
        drop_x(&p, &mut run, x, FALL + 3);
        run.game
    };
    // let go where the bird will be, and when it will not be there at all
    let r = (1..).map(|k| k * 100).find(|&r| bird_at(&bird, r + (mid - 1) * TICK_MS).is_some()).unwrap();
    let hit = fall(r, bird_at(&bird, r + (mid - 1) * TICK_MS).unwrap());
    assert!((LANE.0..=LANE.1).contains(&hit.lost_at), "{}", hit.lost_at);
    assert_eq!((hit.floors.len(), hit.used, hit.lives, hit.wait > 0), (1, 1, 0, true));
    let r = (1..).map(|k| k * 100).find(|&r| !in_lane(r)).unwrap();
    let clear = fall(r, 500_000);
    assert_eq!((clear.lost_at, clear.floors.len()), (0, 2));
    // a bird to either side of the block lets it through
    let r = (1..).map(|k| k * 100).find(|&r| bird_at(&bird, r + (mid - 1) * TICK_MS).is_some()).unwrap();
    let off = fall(r, bird_at(&bird, r + (mid - 1) * TICK_MS).unwrap() + 260_000);
    assert_eq!(off.lost_at, 0);
}

/// A base off the middle, floors built on it already (some leaning), and the kinds of block in the level's order.
#[test]
fn a_level_starts_on_its_base_and_gives_its_blocks_in_order() {
    let run = begin::<G>(&level(14));
    assert_eq!(run.game.floors, [610_000, 635_000, 665_000, 700_000]);
    assert_eq!(run.game.kinds, [0, 0, 0, 0]);
    // level 19 gives five plain blocks and a golden one, over and over
    let puzzle = ok("sky_crane.make", json!({"seed": 1, "settings": {"level": 19}}));
    let solved = ok("sky_crane.solve", json!({"puzzle": puzzle}));
    let checked = ok("sky_crane.check", json!({"puzzle": puzzle, "taps": solved["taps"]}));
    assert_eq!(checked["state"]["game"]["kinds"], json!([0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0]));
}

/// Whether a bird would knock off a block let go `ahead` ticks from now (`ms` the play's clock).
fn knocked(p: &Puzzle, g: &State, ms: i64, ahead: i64) -> bool {
    let mut copy = g.clone();
    for k in 1..=ahead {
        G::tick(p, &mut copy, ms + k * TICK_MS);
    }
    G::input(p, &mut copy, 0, ms + ahead * TICK_MS);
    for k in 1..=FALL {
        G::tick(p, &mut copy, ms + (ahead + k) * TICK_MS);
    }
    copy.lost_at != 0
}

/// How many ticks from now a player who lets go up to `slop` ticks early or late of the computer's moment does it; one who sees
/// a bird in the way waits until it is out of it.
fn moment(p: &Puzzle, g: &State, ms: i64, slop: i64, rng: &mut u64) -> i64 {
    let mut copy = g.clone();
    let mut best = 0;
    while G::bot(p, &copy, ms + best * TICK_MS).is_none() && best < 3_000 {
        best += 1;
        G::tick(p, &mut copy, ms + best * TICK_MS);
    }
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    let mut ahead = (best + (*rng % (2 * slop as u64 + 1)) as i64 - slop).max(0);
    while p.bird.is_some() && knocked(p, g, ms, ahead) && ahead < best + 400 {
        ahead += 1;
    }
    ahead
}

/// A player who lets go about `slop` ticks early or late: the blocks used and whether it cleared.
fn sloppy(p: &Puzzle, slop: i64, rng: &mut u64) -> (i64, bool) {
    let mut run = begin::<G>(p);
    let last = (READY_MS + G::play_ms(p)) / TICK_MS;
    let mut at = None;
    while run.ended.is_none() && run.tick < last {
        if run.ms() > 0 && run.game.wait == 0 && run.game.falling == 0 {
            let tick = *at.get_or_insert_with(|| run.tick + moment(p, &run.game, run.ms(), slop, rng));
            if tick <= run.tick {
                let now = run.tick * TICK_MS;
                input_at::<G>(p, &mut run, 0, now);
                at = None;
            }
        }
        pass(p, &mut run, 1);
    }
    (run.game.used, run.ended.as_deref() == Some("clear"))
}

/// `cargo test --profile fast-test --test sky_crane_levels the_numbers -- --ignored --nocapture`: for each level, how many of 30
/// players who let go up to 8 ticks (40 ms) and up to 16 ticks (80 ms) early or late clear it, and how many of the first use
/// no more blocks than its three stars and its two allow.
#[test]
#[ignore]
fn the_numbers() {
    println!("level  goal  blocks  stars   ±40ms: clear 3star 2star   ±80ms: clear 3star   things");
    for n in 1..=LEVELS as i64 {
        let p = level(n);
        let [three, two] = p.stars.unwrap();
        let mut rng = 0x9e37_79b9_7f4a_7c15 ^ n as u64;
        let runs = |slop: i64, rng: &mut u64| -> Vec<(i64, bool)> { (0..30).map(|_| sloppy(&p, slop, rng)).collect() };
        let pct = |list: &[(i64, bool)], most: i64| list.iter().filter(|(used, won)| *won && *used <= most).count() * 100 / list.len();
        let (a, b) = (runs(8, &mut rng), runs(16, &mut rng));
        println!(
            "{n:5} {:5} {:7} {three:2}/{two:2}  {:15}% {:5}% {:5}%  {:12}% {:5}%   {}",
            p.goal,
            fewest(&p),
            pct(&a, p.drops),
            pct(&a, three),
            pct(&a, two),
            pct(&b, p.drops),
            pct(&b, three),
            letters(&p)
        );
    }
}
