//! Cup Pong (src/cup_pong.rs), the contract of design/NEARBY.md: every match ends, the same throws give the same film, what
//! isn't allowed is refused, and the rules of the cups (drop in, three close up, balls back, the last turn, overtime) hold.

use game_engine::cup_pong::{self, Cup, Event, Move, Phase, State};

/// A throw that drops into one of `cups`, found by trying aims and strengths.
fn hit(cups: &[Cup]) -> Move {
    (-60..=60)
        .step_by(3)
        .flat_map(|aim| (300..=1000).step_by(4).map(move |power| Move { aim, power, loft: 42 }))
        .find(|mv| cup_pong::flight(cups, mv).sunk.is_some())
        .expect("a throw that sinks the cup")
}

/// A throw that goes nowhere near: it lands short of the cups.
const SHORT: Move = Move { aim: 0, power: 0, loft: 42 };

fn sink(s: &State, player: u8) -> cup_pong::Played {
    let cups = &s.cups[1 - player as usize];
    cup_pong::play(s, player, &hit(cups)).unwrap()
}

fn with_cups(first: u8, target: u8, cups: &[Cup]) -> State {
    let mut s = cup_pong::start(7, first);
    s.cups[target as usize] = cups.to_vec();
    s
}

const BACK: Cup = [0, 225_000];

#[test]
fn a_ball_that_drops_in_takes_its_cup_and_one_that_misses_does_not() {
    let s = cup_pong::start(1, 0);
    let before = s.cups[1].len();
    let played = sink(&s, 0);
    assert_eq!(played.state.cups[1].len(), before - 1);
    assert!(played.events.iter().any(|e| matches!(e, Event::Sink { .. })));
    assert_eq!(played.state.left, 1, "one of its two throws is used");

    let missed = cup_pong::play(&s, 0, &SHORT).unwrap();
    assert_eq!(missed.state.cups[1].len(), before);
    assert!(missed.events.iter().any(|e| matches!(e, Event::Knock { on: "table", .. })));
}

#[test]
fn two_in_a_turn_give_the_balls_back() {
    let s = cup_pong::start(1, 0);
    let one = sink(&s, 0).state;
    let two = sink(&one, 0);
    assert!(two.events.contains(&Event::Back));
    assert_eq!((two.state.turn, two.state.left), (0, 2), "the same player throws again");
    // one in and one out passes the turn
    let one = sink(&s, 0).state;
    let passed = cup_pong::play(&one, 0, &SHORT).unwrap().state;
    assert_eq!((passed.turn, passed.left), (1, 2));
}

#[test]
fn three_cups_left_close_up_once() {
    let four = [[-5_000, 216_300], [5_000, 216_300], [0, 207_600], [0, 225_000]];
    let s = with_cups(0, 1, &four);
    let played = sink(&s, 0);
    assert_eq!(played.state.cups[1].len(), 3);
    assert!(played.events.iter().any(|e| matches!(e, Event::Close { side: 1, .. })));
    assert!(played.state.closed[1]);
    // the cups' places changed: they stand closer together
    let width = |c: &[Cup]| c.iter().map(|p| p[0]).max().unwrap() - c.iter().map(|p| p[0]).min().unwrap();
    assert!(width(&played.state.cups[1]) < width(&four));
    // a side closed up before does not close again at three
    let mut again = with_cups(0, 1, &four);
    again.closed[1] = true;
    assert!(!sink(&again, 0).events.iter().any(|e| matches!(e, Event::Close { .. })));
}

#[test]
fn the_first_to_clear_wins_but_the_one_who_threw_first_gives_the_other_a_last_turn() {
    // the second player clears at once: he wins
    let mut s = with_cups(0, 0, &[BACK]);
    s.turn = 1;
    let won = sink(&s, 1);
    assert_eq!(won.state.winner, Some(1));
    assert!(won.events.contains(&Event::Win { side: 1 }));

    // the one who threw first clears: the other has his last turn, and loses when he doesn't clear
    let s = with_cups(0, 1, &[BACK]);
    let last = sink(&s, 0).state;
    assert_eq!((last.phase, last.turn, last.left, last.winner), (Phase::Last, 1, 2, None));
    let a = cup_pong::play(&last, 1, &SHORT).unwrap().state;
    let lost = cup_pong::play(&a, 1, &SHORT).unwrap().state;
    assert_eq!(lost.winner, Some(0));
    assert_eq!(cup_pong::view(&lost).turn, None);

    // and he clears his own: a tie, settled by one throw each
    let mut last = last;
    last.cups[0] = vec![BACK];
    let tie = sink(&last, 1).state;
    assert_eq!((tie.phase, tie.turn, tie.left, tie.winner), (Phase::Overtime, 0, 1, None));
    assert_eq!((tie.cups[0].len(), tie.cups[1].len()), (1, 1));
}

#[test]
fn overtime_is_one_throw_each_until_one_side_alone_sinks_it() {
    let mut s = with_cups(0, 1, &[BACK]);
    s.phase = Phase::Overtime;
    s.cups[0] = vec![BACK];
    s.left = 1;
    // both miss: another round, the same first thrower
    let a = cup_pong::play(&s, 0, &SHORT).unwrap().state;
    let b = cup_pong::play(&a, 1, &SHORT).unwrap().state;
    assert_eq!((b.winner, b.turn, b.round), (None, 0, s.round + 1));
    // the first sinks and the second misses: the first wins
    let a = sink(&s, 0).state;
    assert_eq!((a.turn, a.winner), (1, None));
    let b = cup_pong::play(&a, 1, &SHORT).unwrap().state;
    assert_eq!(b.winner, Some(0));
    // both sink: another round
    let a = sink(&s, 0).state;
    let b = sink(&a, 1).state;
    assert_eq!((b.winner, b.turn, b.cups[0].len(), b.cups[1].len()), (None, 0, 1, 1));
}

#[test]
fn what_is_not_allowed_is_refused() {
    let s = cup_pong::start(3, 0);
    assert!(cup_pong::play(&s, 1, &SHORT).is_err(), "not his turn");
    assert!(cup_pong::play(&s, 0, &Move { aim: 401, ..SHORT }).is_err());
    assert!(cup_pong::play(&s, 0, &Move { aim: -401, ..SHORT }).is_err());
    assert!(cup_pong::play(&s, 0, &Move { power: 1001, ..SHORT }).is_err());
    assert!(cup_pong::play(&s, 0, &Move { power: -1, ..SHORT }).is_err());
    assert!(cup_pong::play(&s, 0, &Move { loft: 14, ..SHORT }).is_err());
    assert!(cup_pong::play(&s, 0, &Move { loft: 66, ..SHORT }).is_err());
    let mut over = s.clone();
    over.winner = Some(0);
    assert!(cup_pong::play(&over, 0, &SHORT).is_err(), "after the end");
}

#[test]
fn a_ball_in_a_cup_settles_on_its_bottom_and_never_leaves_it() {
    let cups = cup_pong::start(1, 0).cups[1].clone();
    let mut seen = 0;
    for (loft, aim) in (15..=65).step_by(5).flat_map(|loft| (-70..=70).step_by(4).map(move |aim| (loft, aim))) {
        for power in (100..=1000).step_by(15) {
            let f = cup_pong::flight(&cups, &Move { aim, power, loft });
            let Some(i) = f.sunk else { continue };
            seen += 1;
            let c = cups[i];
            let inside = f.points.iter().rposition(|p| p[2] > 10_000).unwrap() + 1;
            for p in &f.points[inside..] {
                assert!(((p[0] - c[0]).pow(2) + (p[1] - c[1]).pow(2)) < 4_500 * 4_500, "aim {aim} power {power}: out through the wall {p:?}");
            }
            let last = f.points.last().unwrap();
            assert!(last[2] < 3_500, "aim {aim} power {power}: still in the air {last:?}");
            assert!(f.points.len() - inside < 60, "aim {aim} power {power}: {} places to settle", f.points.len() - inside);
        }
    }
    assert!(seen > 500, "{seen} throws went in");
}

/// Where a throw with no cups in the way comes down through the height of the rims, after `bounces` on the table.
fn comes_down(power: i32, loft: i32, bounces: usize) -> Option<i32> {
    let f = cup_pong::flight(&[], &Move { aim: 0, power, loft });
    let from = if bounces == 0 { 0 } else { f.knocks.get(bounces - 1)?.0 + 1 };
    (from + 1..f.points.len()).find(|&i| f.points[i - 1][2] >= 12_000 && f.points[i][2] < 12_000).map(|i| f.points[i][1])
}

#[test]
#[ignore = "numbers to tune by"]
fn numbers() {
    let cups = cup_pong::start(1, 0).cups[1].clone();
    for loft in (15..=65).step_by(5) {
        for bounces in [0, 1] {
            let reach = |y: i32| (0..=1000).find(|&p| comes_down(p, loft, bounces).is_some_and(|at| at >= y));
            let (Some(weak), Some(strong)) = (reach(198_000), reach(232_000)) else { println!("loft {loft} bounces {bounces}: out of reach"); continue };
            let (mut all, mut clean, mut lucky) = (0, 0, 0);
            for aim in (-60..=60).step_by(4) {
                for k in 0..60 {
                    let f = cup_pong::flight(&cups, &Move { aim, power: weak + (strong - weak) * k / 59, loft });
                    all += 1;
                    let rims = f.knocks.iter().filter(|k| k.1 == "rim" || k.1 == "wall").count();
                    match f.sunk {
                        Some(_) if rims == 0 => clean += 1,
                        Some(_) => lucky += 1,
                        None => {}
                    }
                }
            }
            println!("loft {loft} bounces {bounces}: power {weak} to {strong}, straight in {}%, off a rim in {}%", 100 * clean / all, 100 * lucky / all);
        }
    }
}

/// A small generator for the tests' own throws.
fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// A random throw, and now and then one aimed at a cup so that matches do get cleared.
fn random(s: &State, seed: &mut u64) -> Move {
    if next(seed) % 8 == 0 {
        let target = &s.cups[1 - s.turn as usize];
        if let Some(found) = (0..25).map(|_| Move { aim: (next(seed) % 121) as i32 - 60, power: (next(seed) % 1001) as i32, loft: 15 + (next(seed) % 51) as i32 }).find(|m| cup_pong::flight(target, m).sunk.is_some()) {
            return found;
        }
    }
    Move { aim: (next(seed) % 801) as i32 - 400, power: (next(seed) % 1001) as i32, loft: 15 + (next(seed) % 51) as i32 }
}

fn whole(seed: u64) -> (State, Vec<Move>) {
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut s = cup_pong::start(seed, (seed % 2) as u8);
    let mut moves = vec![];
    for _ in 0..2_000 {
        if s.winner.is_some() {
            return (s, moves);
        }
        let mv = random(&s, &mut rng);
        s = cup_pong::play(&s, s.turn, &mv).expect("a legal throw").state;
        moves.push(mv);
    }
    panic!("a match went on for 2,000 throws");
}

#[test]
fn a_thousand_matches_end_and_the_same_throws_give_the_same_matches() {
    for seed in 0..1_000 {
        let (end, moves) = whole(seed);
        assert!(end.winner.is_some(), "seed {seed}");
        if seed % 50 == 0 {
            // replayed from the throws alone: the same match, the same films
            let mut s = cup_pong::start(seed, (seed % 2) as u8);
            for mv in &moves {
                let (a, b) = (cup_pong::play(&s, s.turn, mv).unwrap(), cup_pong::play(&s, s.turn, mv).unwrap());
                assert_eq!(a.events, b.events);
                s = a.state;
            }
            assert_eq!(serde_json::to_string(&s).unwrap(), serde_json::to_string(&end).unwrap());
        }
    }
}

#[test]
fn the_call_answers_by_name() {
    let answer = game_engine::call(r#"{"fn":"cup_pong.start","args":{"seed":5,"first":1}}"#);
    let state: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(state["ok"]["turn"], 1);
    let played = game_engine::call(&format!(r#"{{"fn":"cup_pong.play","args":{{"state":{},"player":1,"move":{{"aim":0,"power":300,"loft":42}}}}}}"#, state["ok"]));
    assert!(played.contains(r#""kind":"fly""#), "{played}");
    let refused = game_engine::call(&format!(r#"{{"fn":"cup_pong.play","args":{{"state":{},"player":0,"move":{{"aim":0,"power":300,"loft":42}}}}}}"#, state["ok"]));
    assert!(refused.contains("error"), "{refused}");
}
