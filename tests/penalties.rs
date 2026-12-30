//! Penalty Shootout (src/penalties.rs), the contract of design/NEARBY.md: every match ends, the same moves give the same film, what
//! isn't allowed (out of order, a choice that is not the one sent first) is refused, and the shot's strength and the keeper's reach
//! fight.

use game_engine::penalties::{self, Choice, Event, Kind, Move, Played, State};

const CORNER: Choice = Choice { x: 3000, y: 2000, power: 100 };
const HARD_CORNER: Choice = Choice { x: 3000, y: 2000, power: 1000 };
const OTHER_CORNER: Choice = Choice { x: -3000, y: 2000, power: 0 };
const GUESS: Choice = Choice { x: 3000, y: 2000, power: 0 };
/// A shot far outside the post: wide on every seed.
const WIDE: Choice = Choice { x: 4500, y: 1000, power: 0 };
const MIDDLE: Choice = Choice { x: 0, y: 1100, power: 0 };

/// One kick's four moves, in the order the match asks for them: the shooter's hash, the keeper's, then their choices.
fn moves_of(s: &State, shot: Choice, dive: Choice) -> [(u8, Move); 4] {
    let v = penalties::view(s);
    let (a, b) = (penalties::commit(&shot, "shotsalt1").unwrap(), penalties::commit(&dive, "divesalt2").unwrap());
    [
        (v.shooter, Move::Commit { hash: a }),
        (v.keeper, Move::Commit { hash: b }),
        (v.shooter, Move::Reveal { choice: shot, salt: "shotsalt1".into() }),
        (v.keeper, Move::Reveal { choice: dive, salt: "divesalt2".into() }),
    ]
}

/// A whole kick played: the match after it and the film of its last move.
fn kick(s: &State, shot: Choice, dive: Choice) -> Played {
    let mut played = Played { state: s.clone(), events: vec![] };
    for (player, mv) in moves_of(s, shot, dive) {
        played = penalties::play(&played.state, player, &mv).unwrap_or_else(|e| panic!("{mv:?}: {e}"));
    }
    played
}

fn result(p: &Played) -> Kind {
    p.events.iter().find_map(|e| if let Event::Ended { result, .. } = e { Some(*result) } else { None }).expect("an end")
}

#[test]
fn the_hash_is_sha256_of_the_choice_and_its_salt() {
    let hash = penalties::commit(&Choice { x: 1, y: 2, power: 3 }, "abc").unwrap();
    assert_eq!(hash, "7e620ca5b15792205046f383080f4ce2ad56d2c40787e6e41ca959f1fba421d0");
    assert!(penalties::commit(&MIDDLE, "").is_err());
    assert!(penalties::commit(&MIDDLE, "a:b").is_err());
}

#[test]
fn the_moves_go_in_order_and_a_changed_secret_is_refused() {
    let s = penalties::start(9, 1);
    let v = penalties::view(&s);
    assert_eq!((v.turn, v.asks, v.shooter), (Some(1), "hash", 1));
    let hash = penalties::commit(&CORNER, "saltsalt").unwrap();
    let commit = Move::Commit { hash: hash.clone() };
    assert!(penalties::play(&s, 0, &commit).is_err(), "the keeper may not send first");
    let s = penalties::play(&s, 1, &commit).unwrap().state;
    assert!(penalties::play(&s, 1, &commit).is_err(), "not twice");
    let reveal = Move::Reveal { choice: CORNER, salt: "saltsalt".into() };
    assert!(penalties::play(&s, 0, &reveal).is_err(), "a choice before both hashes");
    let s = penalties::play(&s, 0, &Move::Commit { hash: penalties::commit(&GUESS, "keepsalt").unwrap() }).unwrap().state;
    assert_eq!((penalties::view(&s).turn, penalties::view(&s).asks), (Some(1), "choice"));
    assert!(penalties::play(&s, 1, &Move::Commit { hash }).is_err(), "a hash when a choice is asked");
    // another place, another strength, another salt than the ones sent
    for cheat in [
        Move::Reveal { choice: Choice { x: -3000, ..CORNER }, salt: "saltsalt".into() },
        Move::Reveal { choice: Choice { power: 101, ..CORNER }, salt: "saltsalt".into() },
        Move::Reveal { choice: CORNER, salt: "saltsal2".into() },
    ] {
        assert!(penalties::play(&s, 1, &cheat).is_err(), "{cheat:?}");
    }
    let s = penalties::play(&s, 1, &reveal).unwrap().state;
    assert_eq!(penalties::view(&s).turn, Some(0));
    assert!(penalties::play(&s, 0, &Move::Reveal { choice: Choice { x: 3001, ..GUESS }, salt: "keepsalt".into() }).is_err());
    let done = penalties::play(&s, 0, &Move::Reveal { choice: GUESS, salt: "keepsalt".into() }).unwrap();
    assert_eq!(done.state.kick, 1);
    assert_eq!(penalties::view(&done.state).shooter, 0, "the sides swap");
}

#[test]
fn a_choice_outside_what_the_role_allows_is_refused() {
    let s = penalties::start(2, 0);
    let bad_shot = Choice { x: 4501, y: 100, power: 0 };
    let hash = |c: &Choice| Move::Commit { hash: penalties::commit(c, "somesalt").unwrap() };
    let s1 = penalties::play(&s, 0, &hash(&bad_shot)).unwrap().state;
    let s2 = penalties::play(&s1, 1, &hash(&GUESS)).unwrap().state;
    assert!(penalties::play(&s2, 0, &Move::Reveal { choice: bad_shot, salt: "somesalt".into() }).is_err());
    // the keeper's hands may not be sent beyond the post, and carry no strength
    let s1 = penalties::play(&s, 0, &hash(&CORNER)).unwrap().state;
    for bad in [Choice { x: 3661, y: 100, power: 0 }, Choice { x: 0, y: 2441, power: 0 }, Choice { x: 0, y: 100, power: 5 }] {
        let s2 = penalties::play(&s1, 1, &hash(&bad)).unwrap().state;
        let s3 = penalties::play(&s2, 0, &Move::Reveal { choice: CORNER, salt: "somesalt".into() }).unwrap().state;
        assert!(penalties::play(&s3, 1, &Move::Reveal { choice: bad, salt: "somesalt".into() }).is_err(), "{bad:?}");
    }
    assert!(penalties::play(&s, 0, &Move::Commit { hash: "nothex".into() }).is_err());
}

#[test]
fn five_kicks_each_then_sudden_death() {
    // every kick scores: 5-5 after ten, and it goes on
    let mut s = penalties::start(1, 0);
    for _ in 0..10 {
        assert_eq!(s.winner, None);
        let goal = kick(&s, CORNER, OTHER_CORNER);
        assert_eq!(result(&goal), Kind::Goal);
        s = goal.state;
    }
    assert_eq!((penalties::view(&s).goals, s.winner, penalties::view(&s).sudden_death), ([5, 5], None, true));
}

#[test]
fn sudden_death_ends_when_a_pair_of_kicks_differs() {
    let mut s = penalties::start(1, 0);
    // regulation: both side's kicks all miss, 0-0 after ten
    for _ in 0..10 {
        let missed = kick(&s, WIDE, MIDDLE);
        assert_eq!(result(&missed), Kind::Wide);
        s = missed.state;
    }
    assert_eq!((s.winner, s.kick, penalties::view(&s).sudden_death), (None, 10, true));
    // a goal and a miss: the one who shot first is a goal up, but the other still has his kick
    s = kick(&s, CORNER, OTHER_CORNER).state;
    assert_eq!(s.winner, None);
    let end = kick(&s, WIDE, MIDDLE);
    assert_eq!(end.state.winner, Some(0));
    assert!(end.events.contains(&Event::Win { side: 0 }));
    assert!(penalties::play(&end.state, 0, &Move::Commit { hash: "0".repeat(64) }).is_err(), "after the end");
}

#[test]
fn a_match_is_over_early_when_the_other_cannot_catch_up() {
    // side 0 scores, side 1 misses, kick after kick
    let mut s = penalties::start(1, 0);
    for _ in 0..2 {
        s = kick(&s, CORNER, OTHER_CORNER).state;
        s = kick(&s, WIDE, MIDDLE).state;
    }
    s = kick(&s, CORNER, OTHER_CORNER).state;
    assert_eq!((penalties::view(&s).goals, s.winner), ([3, 0], None), "side 1 still has three kicks to make up three");
    s = kick(&s, WIDE, MIDDLE).state;
    assert_eq!(s.winner, Some(0), "two kicks left cannot make up three");
}

#[test]
fn a_hard_shot_beats_a_dive_that_a_soft_one_does_not() {
    // the keeper guessed the corner: a soft shot is always saved...
    for number in 0..50 {
        let out = penalties::kick(7, number, &CORNER, &GUESS);
        assert_eq!(out.kind, Kind::Saved, "kick {number}");
    }
    // ...a hard one almost never (his hands do not get there in time: only a wild one lands near them)
    let hard: Vec<Kind> = (0..200).map(|n| penalties::kick(7, n, &HARD_CORNER, &GUESS).kind).collect();
    assert!(hard.iter().filter(|&&k| k == Kind::Saved).count() < 40, "of {} hard shots", hard.len());
    for wild in [Kind::Goal, Kind::Wide, Kind::Over] {
        assert!(hard.contains(&wild), "{wild:?} among {} hard shots", hard.len());
    }
    // a soft shot into the corner the keeper did not choose is a goal
    assert!((0..50).all(|n| penalties::kick(7, n, &CORNER, &OTHER_CORNER).kind == Kind::Goal));
    // and a shot down the middle against a keeper who stays is saved
    assert_eq!(penalties::kick(7, 0, &Choice { power: 300, ..MIDDLE }, &MIDDLE).kind, Kind::Saved);
}

/// A small generator for the tests' own choices.
fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn random_choice(shooter: bool, rng: &mut u64) -> Choice {
    if shooter {
        Choice { x: (next(rng) % 9001) as i32 - 4500, y: (next(rng) % 3001) as i32, power: (next(rng) % 1001) as i32 }
    } else {
        Choice { x: (next(rng) % 7321) as i32 - 3660, y: (next(rng) % 2441) as i32, power: 0 }
    }
}

/// A whole match of random choices: its end and the list of its moves.
fn whole(seed: u64) -> (State, Vec<(u8, Move)>) {
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut s = penalties::start(seed, (seed % 2) as u8);
    let mut list = vec![];
    for _ in 0..1_000 {
        if s.winner.is_some() {
            return (s, list);
        }
        let shooter = random_choice(true, &mut rng);
        let keeper = random_choice(false, &mut rng);
        for (player, mv) in moves_of(&s, shooter, keeper) {
            s = penalties::play(&s, player, &mv).expect("a legal move").state;
            list.push((player, mv));
        }
    }
    panic!("a match went on for 1,000 kicks");
}

#[test]
fn a_thousand_matches_end_and_the_same_moves_give_the_same_match() {
    for seed in 0..1_000 {
        let (end, list) = whole(seed);
        let winner = end.winner.expect("it ended");
        assert!(penalties::view(&end).goals[winner as usize] > penalties::view(&end).goals[1 - winner as usize], "seed {seed}");
        if seed % 50 == 0 {
            let mut s = penalties::start(seed, (seed % 2) as u8);
            for (player, mv) in &list {
                s = penalties::play(&s, *player, mv).unwrap().state;
            }
            assert_eq!(serde_json::to_string(&s).unwrap(), serde_json::to_string(&end).unwrap());
        }
    }
}

#[test]
fn the_call_answers_by_name() {
    let state = game_engine::call(r#"{"fn":"penalties.start","args":{"seed":5,"first":1}}"#);
    let state: serde_json::Value = serde_json::from_str(&state).unwrap();
    let hash = game_engine::call(r#"{"fn":"penalties.commit","args":{"choice":{"x":1,"y":2,"power":3},"salt":"abc"}}"#);
    assert!(hash.contains("7e620ca5"), "{hash}");
    let sent = game_engine::call(&format!(r#"{{"fn":"penalties.play","args":{{"state":{},"player":1,"move":{{"commit":{{"hash":"{}"}}}}}}}}"#, state["ok"], "0".repeat(64)));
    assert!(sent.contains(r#""ok""#), "{sent}");
    let refused = game_engine::call(&format!(r#"{{"fn":"penalties.play","args":{{"state":{},"player":0,"move":{{"commit":{{"hash":"{}"}}}}}}}}"#, state["ok"], "0".repeat(64)));
    assert!(refused.contains("error"), "{refused}");
}
