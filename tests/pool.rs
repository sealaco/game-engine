//! 8 Ball Pool (src/pool.rs): matches end, the same moves give the same film, balls never overlap or gain motion, the
//! pockets take what they should, and the house rules are kept.

use game_engine::pool::{self, Event, FP, HEAD, L, Move, R, Sim, State, W};
use std::time::Instant;

/// A small seeded generator (the engine's own is private).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 11
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as usize) as i64
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const SHOT: Move = Move { angle: 0, strength: 500, spin: [0, 0], place: None };

/// A table with only the balls named up (and the cue ball), at the given places in mm.
fn table(up: &[(usize, f64, f64)]) -> State {
    let mut s = pool::start(1, 0);
    s.down = u16::MAX;
    s.breaking = false;
    s.hand = false;
    s.turn = 0;
    for &(i, x, y) in up {
        s.down &= !(1 << i);
        (s.x[i], s.y[i]) = ((x * FP as f64) as i64, (y * FP as f64) as i64);
    }
    s
}

/// The aim from (ax, ay) to (bx, by), in hundredths of a degree.
fn aim(ax: i64, ay: i64, bx: i64, by: i64) -> i32 {
    let a = ((bx - ax) as f64).atan2(-(by - ay) as f64).to_degrees() * 100.0;
    (a.round() as i32).rem_euclid(36_000)
}

/// A bot: the best-placed ball it may hit to the nearest pocket's ghost ball, with a wobble.
fn bot(s: &State, rng: &mut Rng) -> Move {
    let v = pool::view(s);
    let mine = &v.left[s.turn as usize];
    let targets: Vec<usize> = if v.groups[s.turn as usize].is_some() {
        mine.iter().map(|&b| b as usize).collect()
    } else {
        (1..16).filter(|&b| b != 8 && s.down >> b & 1 == 0).collect()
    };
    let place = s.hand.then(|| pool::placed(s, rng.between(R, W - R), rng.between(R, HEAD)));
    let [cx, cy] = place.unwrap_or([s.x[0], s.y[0]]);
    let t = *rng.pick(&targets);
    let t = targets.iter().copied().min_by_key(|&b| ((s.x[b] - cx).pow(2) + (s.y[b] - cy).pow(2)) / FP / FP + rng.below(900_000) as i64).unwrap_or(t);
    let table = pool::table();
    let pocket = table.pockets.iter().min_by_key(|p| (p[0] - s.x[t]).pow(2) + (p[1] - s.y[t]).pow(2)).unwrap();
    let (dx, dy) = ((pocket[0] - s.x[t]) as f64, (pocket[1] - s.y[t]) as f64);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let ghost = (s.x[t] - (dx / len * 2.0 * R as f64) as i64, s.y[t] - (dy / len * 2.0 * R as f64) as i64);
    let angle = aim(cx, cy, ghost.0, ghost.1) + rng.between(-40, 40) as i32;
    Move { angle: angle.rem_euclid(36_000), strength: rng.between(250, 800) as i32, spin: [rng.between(-30, 30) as i32, rng.between(-40, 40) as i32], place }
}

fn match_of(seed: u64) -> (State, usize) {
    let mut rng = Rng::new(seed ^ 0xabcd);
    let mut s = pool::start(seed, (seed % 2) as u8);
    let mut shots = 0;
    while s.winner.is_none() && shots < 400 {
        let m = bot(&s, &mut rng);
        s = pool::play(&s, s.turn, &m).expect("the bot's move is allowed").state;
        shots += 1;
    }
    (s, shots)
}

#[test]
fn a_thousand_matches_end() {
    let began = Instant::now();
    let mut total = 0;
    for seed in 0..1000 {
        let (s, shots) = match_of(seed);
        assert!(s.winner.is_some(), "match {seed} went on after {shots} shots");
        total += shots;
    }
    println!("1000 matches, {total} shots, {:?}", began.elapsed());
}

#[test]
fn the_same_moves_give_the_same_film() {
    let (mut a, mut b) = (pool::start(7, 0), pool::start(7, 0));
    let mut rng = Rng::new(3);
    for _ in 0..12 {
        let m = bot(&a, &mut rng);
        let (pa, pb) = (pool::play(&a, a.turn, &m).unwrap(), pool::play(&b, b.turn, &m).unwrap());
        assert_eq!((&pa.state, &pa.events), (&pb.state, &pb.events));
        (a, b) = (pa.state, pb.state);
        if a.winner.is_some() {
            break;
        }
    }
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
}

#[test]
fn balls_never_overlap_or_gain_motion() {
    let mut rng = Rng::new(11);
    let mut s = pool::start(5, 1);
    let (mut worst_gap, mut steps) = (0, 0);
    for _ in 0..60 {
        let m = bot(&s, &mut rng);
        let mut start = s.clone();
        if let Some([x, y]) = m.place {
            (start.x[0], start.y[0]) = (x, y);
        }
        let mut sim = Sim::new(&start);
        sim.strike(&m);
        let mut last = sim.energy();
        while sim.t < 40_000 {
            sim.step();
            steps += 1;
            let now = sim.energy();
            assert!(now <= last + last / 1_000_000 + 4096, "motion grew from {last} to {now} at {} ms", sim.t);
            last = now;
            worst_gap = worst_gap.min(sim.closest());
            if sim.at_rest() {
                break;
            }
        }
        for i in 0..16 {
            if sim.is_up(i) {
                let (x, y) = sim.place(i);
                assert!((0..=W).contains(&x) && (0..=L).contains(&y), "ball {i} left the cloth: {x} {y}");
            }
        }
        s = pool::play(&s, s.turn, &m).unwrap().state;
        if s.winner.is_some() {
            s = pool::start(rng.next_u64(), 0);
        }
    }
    // pushed together a little at most (1 mm in 76)
    assert!(worst_gap > -FP, "balls overlapped by {} mm", -worst_gap as f64 / FP as f64);
    println!("{steps} steps, worst overlap {} mm", -worst_gap as f64 / FP as f64);
}

#[test]
fn a_ball_rolls_to_a_stop() {
    let s = table(&[(0, 635.0, 1500.0)]);
    let m = Move { strength: 1000, spin: [60, 60], angle: 3000, ..SHOT };
    let mut sim = Sim::new(&s);
    sim.strike(&m);
    sim.run();
    assert!(sim.t < 40_000 && sim.at_rest(), "still rolling at {} ms", sim.t);
}

/// The cue ball alone on the table, struck down the middle: its speed (mm a ms) each ms until it rests or comes near the far cushion.
fn speeds(strength: i32, follow: i32) -> Vec<f64> {
    let mut sim = Sim::new(&table(&[(0, 635.0, 200.0)]));
    sim.strike(&Move { angle: 18_000, strength, spin: [0, follow], place: None });
    let mut out = vec![];
    let mut y = sim.place(0).1;
    while !sim.at_rest() && y < L - 2 * R {
        sim.step();
        let now = sim.place(0).1;
        out.push((now - y) as f64 / FP as f64);
        y = now;
    }
    out
}

#[test]
fn a_struck_ball_slides_then_rolls_steadily() {
    let v = speeds(400, 0);
    let losses: Vec<f64> = v.windows(2).map(|w| w[0] - w[1]).collect();
    // sliding takes nine times what rolling does; between them the ball has 5/7 of its first speed
    let rolls = losses.iter().position(|&l| l < 0.001).expect("it rolls before the cushion");
    assert!((v[rolls] / v[0] - 5.0 / 7.0).abs() < 0.01, "rolls at {} of its first speed", v[rolls] / v[0]);
    // the same loss fast and slow: no creeping at the end
    let soft = speeds(250, 0);
    let end = soft.iter().rev().take_while(|&&v| v < 0.05).count();
    assert!(end < 300, "{end} ms below 5 cm/s");
    assert!(losses[rolls + 2..].iter().all(|l| (l - losses[rolls + 2]).abs() < 0.0001));
}

#[test]
fn spin_follows_draws_and_turns() {
    // a ball potted straight into a corner: how far the cue ball ends from where it touched, on along its way or back
    let after = |follow: i32| {
        let s = table(&[(0, 600.0, 600.0), (1, 300.0, 300.0)]);
        let p = pool::play(&s, 0, &Move { angle: 31_500, strength: 500, spin: [0, follow], place: None }).unwrap();
        assert_eq!(p.potted.first(), Some(&1));
        // (the cue ball may go in after it)
        if p.potted.len() > 1 { 1000 } else { (300 + 65 - p.state.x[0] / FP) * 1414 / 1000 }
    };
    let (draw, stun, follow) = (after(-100), after(0), after(60));
    assert!(draw < -300 && (0..300).contains(&stun) && follow > stun + 100, "draw {draw}, none {stun}, follow {follow} mm");
    // straight at the cushion with right side (to the left of the page's x, going down it): it comes off that way
    let kick = |side: i32| {
        let p = pool::play(&table(&[(0, 635.0, 2000.0)]), 0, &Move { angle: 18_000, strength: 300, spin: [side, 0], place: None }).unwrap();
        (p.state.x[0] - W / 2) / FP
    };
    assert!(kick(100) < -40 && kick(0) == 0 && kick(-100) == -kick(100), "side kicks {} and {} mm", kick(100), kick(-100));
}

/// The film shows two balls that knock touching at that moment, so that neither is seen to turn before or after it.
#[test]
fn the_film_has_the_moment_of_a_knock() {
    let s = table(&[(0, 500.0, 1000.0), (1, 560.0, 1500.0)]);
    let p = pool::play(&s, 0, &Move { angle: 18_000, strength: 800, ..SHOT }).unwrap();
    let t = p.events.iter().find_map(|e| matches!(e, Event::Knock { a: 0, b: 1, .. }).then(|| if let Event::Knock { t, .. } = e { *t } else { 0 })).unwrap();
    let b = p.events.iter().find_map(|e| if let Event::Frame { t: at, b } = e { (*at == t && b.len() == 2).then(|| b.clone()) } else { None }).expect("a frame then");
    let apart = ((b[0][1] - b[1][1]) as f64).hypot((b[0][2] - b[1][2]) as f64) / 10.0;
    assert!((apart - 2.0 * (R / FP) as f64).abs() < 0.3, "{apart} mm apart");
}

#[test]
fn the_break_is_quick() {
    let s = pool::start(9, 0);
    let began = Instant::now();
    let m = Move { strength: 1000, ..SHOT };
    let p = pool::play(&s, s.turn, &m).unwrap();
    println!("break: {:?}, {} events", began.elapsed(), p.events.len());
    assert!(p.events.iter().any(|e| matches!(e, Event::Knock { b, .. } if *b != pool::STICK)));
}

/// A ball put in front of each pocket and the cue ball behind it, in line: the ball is potted there.
#[test]
fn every_pocket_takes_a_ball_in_line() {
    // (the pocket, the ball's place, the aim of the shot from the cue ball) in mm
    let cases = [
        (0, (200.0, 200.0), (350.0, 350.0)),
        (1, (1070.0, 200.0), (920.0, 350.0)),
        (2, (200.0, 1270.0), (400.0, 1270.0)),
        (3, (1070.0, 1270.0), (870.0, 1270.0)),
        (4, (200.0, 2340.0), (350.0, 2190.0)),
        (5, (1070.0, 2340.0), (920.0, 2190.0)),
    ];
    for (pocket, (bx, by), (cx, cy)) in cases {
        let s = table(&[(0, cx, cy), (1, bx, by), (9, 635.0, 800.0)]);
        let angle = aim(s.x[0], s.y[0], s.x[1], s.y[1]);
        let p = pool::play(&s, 0, &Move { angle, strength: 400, ..SHOT }).unwrap();
        assert!(p.potted.contains(&1), "pocket {pocket}: ball 1 not potted: {:?}", p.potted);
        assert!(p.events.iter().any(|e| matches!(e, Event::Pot { ball: 1, pocket: k, .. } if *k as usize == pocket)), "pocket {pocket}");
    }
}

#[test]
fn the_rules() {
    let hit = |s: &State, angle| pool::play(s, 0, &Move { angle, strength: 300, ..SHOT }).unwrap();

    // a clean pot of a solid on an open table: the table is decided, the turn goes on
    let s = table(&[(0, 300.0, 300.0), (3, 150.0, 150.0), (9, 900.0, 1500.0), (8, 600.0, 2200.0)]);
    let p = hit(&s, aim(s.x[0], s.y[0], s.x[3], s.y[3]));
    assert!(p.potted.contains(&3) && p.foul.is_none(), "{:?}", p.potted);
    assert_eq!((p.state.solids, p.state.turn, p.state.hand), (Some(0), 0, false));

    // hitting the 8 first on an open table is a foul: the other player has the ball in hand
    let s = table(&[(0, 600.0, 1000.0), (8, 600.0, 1400.0), (3, 200.0, 2000.0), (9, 900.0, 300.0)]);
    let p = hit(&s, 0);
    assert!(p.foul.is_some() && p.state.turn == 1 && p.state.hand);

    // hitting nothing is a foul
    let s = table(&[(0, 600.0, 1000.0), (3, 200.0, 2000.0), (9, 900.0, 300.0)]);
    let p = hit(&s, 18_000);
    assert_eq!(p.foul, Some("no ball was hit"));

    // the 8 potted last wins; the 8 potted early loses
    let mut s = table(&[(0, 300.0, 300.0), (8, 150.0, 150.0), (9, 900.0, 1500.0)]);
    s.solids = Some(0);
    let p = hit(&s, aim(s.x[0], s.y[0], s.x[8], s.y[8]));
    assert_eq!(p.state.winner, Some(0), "the 8 with the solids all down");
    let mut s = table(&[(0, 300.0, 300.0), (8, 150.0, 150.0), (3, 900.0, 1500.0)]);
    s.solids = Some(0);
    let p = hit(&s, aim(s.x[0], s.y[0], s.x[8], s.y[8]));
    assert_eq!(p.state.winner, Some(1), "the 8 with a solid still up");
}

#[test]
fn moves_that_are_not_allowed() {
    let s = pool::start(2, 1);
    let (me, other) = (s.turn, 1 - s.turn);
    assert!(pool::play(&s, other, &SHOT).is_err(), "the other player");
    assert!(pool::play(&s, me, &Move { strength: 0, ..SHOT }).is_err());
    assert!(pool::play(&s, me, &Move { angle: 36_000, ..SHOT }).is_err());
    assert!(pool::play(&s, me, &Move { spin: [90, 90], ..SHOT }).is_err());
    assert!(pool::play(&s, me, &Move { place: Some([W / 2, HEAD + 5 * R]), ..SHOT }).is_err(), "past the head string on the break");
    assert!(pool::play(&s, me, &Move { place: Some([W / 2, HEAD - 2 * R]), ..SHOT }).is_ok());
    let mut s = table(&[(0, 600.0, 1000.0), (3, 200.0, 2000.0)]);
    s.hand = false;
    assert!(pool::play(&s, 0, &Move { place: Some([R, R + 400 * FP]), ..SHOT }).is_err(), "placing without the ball in hand");
    s.winner = Some(0);
    assert!(pool::play(&s, 0, &SHOT).is_err(), "after the end");
}
