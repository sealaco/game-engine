//! Tawla (src/tawla.rs): matches end and replay the same, the rules' corner cases hold, and wrong turns are refused.

use game_engine::call;
use game_engine::tawla::{self, Board, State, Step};
use serde_json::{Value, json};

const fn step(from: u8, to: u8, die: u8) -> Step {
    Step { from, to, die }
}

/// A small seeded generator (the engine's own is private).
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

/// A turn for player 0 on a board made of (own point, checkers) for him and (own point, checkers) for the other.
fn position(mine: &[(usize, i8)], theirs: &[(usize, i8)], bar: u8, off: u8, dice: [u8; 2]) -> State {
    let mut s = tawla::start(7, 0, 1).unwrap();
    s.board = Board { pts: [0; 24], bar: [bar, 0], off: [off, 0] };
    for &(q, n) in mine {
        s.board.pts[q - 1] = n;
    }
    for &(q, n) in theirs {
        s.board.pts[q - 1] = -n;
    }
    s.turn = 0;
    s.dice = dice;
    s
}

/// What a bot's turn is: any whole turn, chosen at random, the next step offered one by one as the screen does.
fn random_turn(s: &State, rng: &mut Rng) -> Vec<Step> {
    let mut mv = vec![];
    loop {
        let v = tawla::view(s, &mv).unwrap();
        if v.steps.is_empty() {
            assert!(v.done);
            return mv;
        }
        mv.push(v.steps[rng.below(v.steps.len())].step);
    }
}

fn checkers(b: &Board, p: usize) -> i32 {
    let on: i32 = b.pts.iter().map(|&n| if p == 0 { n.max(0) } else { (-n).max(0) } as i32).sum();
    on + i32::from(b.bar[p]) + i32::from(b.off[p])
}

fn play_out(seed: u64, to: u8) -> State {
    let mut rng = Rng::new(seed);
    let mut s = tawla::start(seed, (seed % 2) as u8, to).unwrap();
    for _ in 0..5_000 {
        if s.winner.is_some() {
            return s;
        }
        let mv = random_turn(&s, &mut rng);
        s = tawla::play(&s, s.turn, &mv).unwrap().state;
        assert!((0..2).all(|p| checkers(&s.board, p) == 15), "every side keeps 15 checkers");
    }
    panic!("seed {seed} did not end");
}

#[test]
fn a_thousand_matches_end_and_replay_the_same() {
    for seed in 0..1000 {
        let s = play_out(seed, if seed % 10 == 0 { 3 } else { 1 });
        let w = usize::from(s.winner.unwrap());
        assert!(s.score[w] >= s.to && s.board.off[w] == 15);
    }
    assert_eq!(serde_json::to_string(&play_out(5, 3)).unwrap(), serde_json::to_string(&play_out(5, 3)).unwrap());
    assert_ne!(play_out(5, 3).turns, play_out(6, 3).turns);
}

#[test]
fn wrong_turns_are_refused() {
    let s = tawla::start(3, 1, 1).unwrap();
    let mut rng = Rng::new(1);
    let mv = random_turn(&s, &mut rng);
    assert!(tawla::play(&s, 1 - s.turn, &mv).is_err(), "the other player's turn");
    assert!(tawla::play(&s, s.turn, &mv[..mv.len() - 1]).is_err(), "a dice left unplayed");
    assert!(tawla::play(&s, s.turn, &[]).is_err(), "a pass with moves to make");
    assert!(tawla::play(&s, s.turn, &[step(24, 24 - s.dice[0] - 20, s.dice[0])]).is_err());
    assert!(tawla::view(&s, &[step(1, 0, 6)]).is_err());
    let done = play_out(3, 1);
    assert!(tawla::play(&done, done.turn, &[]).is_err(), "after the end");
}

#[test]
fn both_dice_are_played_and_the_larger_if_only_one_can() {
    // one checker on 10: after the 2 (to 8) the 6 meets the shut point 2, after the 6 (to 4) the 2 does
    let s = position(&[(10, 1)], &[(2, 2)], 0, 14, [2, 6]);
    let v = tawla::view(&s, &[]).unwrap();
    assert_eq!(v.steps.iter().map(|o| o.step).collect::<Vec<_>>(), vec![step(10, 4, 6)]);
    assert!(tawla::play(&s, 0, &[step(10, 8, 2)]).is_err());
    // the other way round: a die first only if the second can follow it
    let s = position(&[(10, 1)], &[(4, 2)], 0, 14, [2, 6]);
    let v = tawla::view(&s, &[]).unwrap();
    assert_eq!(v.steps.iter().map(|o| o.step).collect::<Vec<_>>(), vec![step(10, 8, 2)]);
    assert_eq!(tawla::view(&s, &[step(10, 8, 2)]).unwrap().steps.iter().map(|o| o.step).collect::<Vec<_>>(), vec![step(8, 2, 6)]);
}

#[test]
fn doubles_are_played_four_times() {
    let s = position(&[(24, 4)], &[], 0, 11, [3, 3]);
    let mut mv = vec![];
    for _ in 0..4 {
        let v = tawla::view(&s, &mv).unwrap();
        assert!(!v.done);
        mv.push(v.steps[0].step);
    }
    assert!(tawla::view(&s, &mv).unwrap().done);
    let pips: i32 = tawla::view(&s, &mv).unwrap().board.pts.iter().enumerate().map(|(k, &n)| (k as i32 + 1) * i32::from(n)).sum();
    assert_eq!(pips, 4 * 24 - 12);
}

#[test]
fn a_checker_on_the_bar_enters_first() {
    // the 3 enters on 22, which the other holds: only the 5 may enter (on 20), then the 3 goes with any checker
    let s = position(&[(13, 2)], &[(22, 2)], 1, 12, [3, 5]);
    let v = tawla::view(&s, &[]).unwrap();
    assert_eq!(v.steps.iter().map(|o| o.step).collect::<Vec<_>>(), vec![step(25, 20, 5)]);
    let v = tawla::view(&s, &[step(25, 20, 5)]).unwrap();
    assert!(v.steps.iter().all(|o| o.step.die == 3) && v.steps.len() == 2);
    // both ways in shut: the turn passes
    let s = position(&[(13, 2)], &[(22, 2), (20, 2)], 1, 12, [3, 5]);
    let v = tawla::view(&s, &[]).unwrap();
    assert!(v.pass && v.done);
    let next = tawla::play(&s, 0, &[]).unwrap().state;
    assert_eq!((next.turn, next.turns), (1, s.turns + 1));
}

#[test]
fn a_lone_checker_is_hit_and_two_shut_a_point() {
    let s = position(&[(13, 2), (6, 1)], &[(10, 1), (9, 2)], 0, 12, [3, 4]);
    let v = tawla::view(&s, &[]).unwrap();
    let from13: Vec<_> = v.steps.iter().filter(|o| o.step.from == 13).map(|o| (o.step.to, o.hit)).collect();
    assert_eq!(from13, vec![(10, true)], "the 3 hits, the 4 meets the shut 9");
    let after = tawla::play(&s, 0, &[step(13, 10, 3), step(10, 6, 4)]).unwrap();
    assert_eq!(after.state.board.bar[1], 1);
    assert!(matches!(after.events[0], tawla::Event::Step { hit: true, .. }));
}

#[test]
fn bearing_off_with_a_higher_die_only_from_the_farthest_checker() {
    // checkers on 5 and 2 only: a 6 takes the 5 off, never the 2 while the 5 is there
    let s = position(&[(5, 1), (2, 1)], &[], 0, 13, [6, 1]);
    let v = tawla::view(&s, &[]).unwrap();
    let sixes: Vec<_> = v.steps.iter().filter(|o| o.step.die == 6).map(|o| o.step).collect();
    assert_eq!(sixes, vec![step(5, 0, 6)]);
    // with one checker still outside the home board nothing bears off
    let s = position(&[(7, 1), (2, 1)], &[], 0, 13, [6, 1]);
    assert!(tawla::view(&s, &[]).unwrap().steps.iter().all(|o| o.step.to != 0 || o.step.die == 2));
    // the exact die takes a checker off even when a farther one stays
    let s = position(&[(5, 1), (2, 1)], &[], 0, 13, [2, 1]);
    assert!(tawla::view(&s, &[]).unwrap().steps.iter().any(|o| o.step == step(2, 0, 2)));
}

#[test]
fn a_gammon_counts_two_and_a_match_runs_to_its_points() {
    let mut s = position(&[(1, 1)], &[(5, 15)], 0, 14, [1, 1]);
    s.to = 3;
    let won = tawla::play(&s, 0, &[step(1, 0, 1)]).unwrap();
    assert_eq!((won.state.score, won.state.winner, won.state.game), ([2, 0], None, 1));
    assert!(matches!(won.events.last(), Some(tawla::Event::Game { by: 0, points: 2, .. })));
    assert_eq!(won.state.board, Board::start());
    // not a gammon when the other has borne one off
    s.board.off[1] = 1;
    s.board.pts[4] = -14;
    let won = tawla::play(&s, 0, &[step(1, 0, 1)]).unwrap();
    assert_eq!(won.state.score, [1, 0]);
}

#[test]
fn the_calls_speak_json() {
    let ask = |name: &str, args: Value| -> Value { serde_json::from_str(&call(&json!({"fn": name, "args": args}).to_string())).unwrap() };
    let start = ask("tawla.start", json!({"seed": 42, "first": 1, "to": 3}));
    let state = start["ok"].clone();
    let view = ask("tawla.view", json!({"state": state, "steps": []}));
    let first = view["ok"]["steps"][0].clone();
    let step = json!({"from": first["from"], "to": first["to"], "die": first["die"]});
    assert!(ask("tawla.view", json!({"state": state, "steps": [step]}))["ok"].is_object());
    assert!(ask("tawla.play", json!({"state": state, "player": 1 - state["turn"].as_u64().unwrap(), "move": []}))["error"].is_string());
    assert!(ask("tawla.start", json!({"seed": 1, "first": 0, "to": 2}))["error"].is_string());
}
