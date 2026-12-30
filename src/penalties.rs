//! Penalty Shootout for two, phone to phone (NEARBY.md): five kicks each, then sudden death. Each kick the shooter picks a place in
//! the goal and a strength, the keeper picks where to dive, both in secret: each sends the hash of (choice + salt) first, then the
//! choice, which `play` checks against it, so no phone can peek or wait for the other. The moves go in a fixed order (shooter's
//! hash, keeper's hash, shooter's choice, keeper's choice), so a match's list of moves is the same on both phones.
//!
//! The fight: a hard shot is fast, so the keeper's dive falls short, but it is wild (wide, over the bar, off the post); a soft one is
//! true but gives him time to reach any corner he guessed. All whole numbers, in millimetres and milliseconds; the one chance in a
//! kick (the shot's error, a rebound off the post) comes from the seed and the kick's number.
//!
//! The goal is seen from the penalty spot: x across from the middle, y up from the grass, depth along from the spot.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// The goal, the ball, and how far the goal line is from the penalty spot.
const HALF_GOAL: i32 = 3660;
const BAR: i32 = 2440;
const BALL_R: i32 = 110;
const LINE: i32 = 11_000;
/// A shot may be aimed this far outside the frame (the swipe can end beside the post).
const AIM_X: i32 = 4500;
const AIM_Y: i32 = 3000;
pub const MAX_POWER: i32 = 1000;
/// The ball's flight, ms: from the softest to the hardest shot.
const SLOWEST_MS: i32 = 600;
const FASTEST_MS: i32 = 300;
/// The keeper's hands start here, wait this long, then go at this speed (mm per ms); a hand reaches this far (mm) round its place.
const REST: [i32; 2] = [0, 1100];
const REACTION_MS: i32 = 100;
const DIVE_SPEED: i32 = 7500;
const SAVE_R: i32 = 700;
/// How wild a shot is at strength 0 and 1000 (mm either way across and up), and how much higher a hard one flies.
const SPREAD_X: [i32; 2] = [100, 1500];
const SPREAD_Y: [i32; 2] = [80, 980];
const LIFT_HARD: i32 = 350;
/// Kicks each side takes before sudden death.
const KICKS: u8 = 5;
/// The ball's places in the film, every this many ms.
const STEP_MS: i32 = 16;
const SALT_MAX: usize = 64;

/// What a player picks in secret: the shooter a place in the goal and a strength, the keeper where his hands go (`power` 0).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Choice {
    pub x: i32,
    pub y: i32,
    pub power: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    pub seed: u64,
    pub first: u8,
    /// The kicks taken so far (both sides'), and each side's, in order: true for a goal.
    pub kick: u32,
    pub record: [Vec<bool>; 2],
    /// The hash each side sent for this kick, and the choice it then showed.
    pub hashes: [Option<String>; 2],
    pub shown: [Option<Choice>; 2],
    pub winner: Option<u8>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    /// The hash of the choice and a salt: `commit` makes it.
    Commit { hash: String },
    Reveal { choice: Choice, salt: String },
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Goal,
    Saved,
    /// Off the post or the bar and out.
    Post,
    /// Off the post or the bar and in.
    PostIn,
    Wide,
    Over,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// The kick: who shot, the ball's places (x, depth, y) every `step_ms` from the spot to the goal's line.
    Shot { shooter: u8, ball: Vec<[i32; 3]>, step_ms: i32 },
    /// The keeper's hands (x, y) from where they wait to where they got to by the time the ball arrived, taking `ms`.
    Dive { keeper: u8, from: [i32; 2], to: [i32; 2], ms: i32 },
    /// How it ended, where the ball touched (x, y) and where it came to rest (x, depth, y).
    Ended { result: Kind, at: [i32; 2], rest: [i32; 3] },
    Score { goals: [u8; 2] },
    Win { side: u8 },
}

#[derive(Serialize)]
pub struct Played {
    pub state: State,
    pub events: Vec<Event>,
}

/// What a kick came to.
pub struct Outcome {
    pub kind: Kind,
    /// Where the ball arrived (x, y) after its error, and the flight's time.
    pub at: [i32; 2],
    pub ms: i32,
    /// Where the keeper's hands got to.
    pub hands: [i32; 2],
    pub rest: [i32; 3],
}

#[derive(Serialize)]
pub struct View {
    /// Who moves next (the order is fixed); none when it is over.
    pub turn: Option<u8>,
    /// `hash` or `choice`: what that move is.
    pub asks: &'static str,
    pub shooter: u8,
    pub keeper: u8,
    pub kick: u32,
    pub goals: [u8; 2],
    /// The kicks each side has taken.
    pub taken: [u8; 2],
    pub sudden_death: bool,
    pub winner: Option<u8>,
}

pub fn start(seed: u64, first: u8) -> State {
    State { seed, first, kick: 0, record: [vec![], vec![]], hashes: [None, None], shown: [None, None], winner: None }
}

/// Who shoots in kick number `kick`.
fn shooter_of(s: &State, kick: u32) -> u8 {
    s.first ^ (kick % 2) as u8
}

/// Each side's goals.
fn goals(s: &State) -> [u8; 2] {
    s.record.each_ref().map(|r| r.iter().filter(|&&g| g).count() as u8)
}

/// The kicks each side has taken.
fn taken(s: &State) -> [u8; 2] {
    s.record.each_ref().map(|r| r.len() as u8)
}

pub fn view(s: &State) -> View {
    let (shooter, keeper) = (shooter_of(s, s.kick), 1 - shooter_of(s, s.kick));
    let t = taken(s);
    let (sh, ke) = (shooter as usize, keeper as usize);
    let (turn, asks) = if s.winner.is_some() {
        (None, "hash")
    } else if s.hashes[sh].is_none() {
        (Some(shooter), "hash")
    } else if s.hashes[ke].is_none() {
        (Some(keeper), "hash")
    } else if s.shown[sh].is_none() {
        (Some(shooter), "choice")
    } else {
        (Some(keeper), "choice")
    };
    View { turn, asks, shooter, keeper, kick: s.kick, goals: goals(s), taken: t, sudden_death: t[0] >= KICKS && t[1] >= KICKS, winner: s.winner }
}

/// The hash a player sends for his choice: SHA-256 of `x:y:power:salt`, in hex.
pub fn commit(choice: &Choice, salt: &str) -> Result<String, String> {
    if salt.is_empty() || salt.len() > SALT_MAX || !salt.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(format!("a salt is 1 to {SALT_MAX} letters and digits"));
    }
    Ok(sha256_hex(format!("{}:{}:{}:{salt}", choice.x, choice.y, choice.power).as_bytes()))
}

fn allowed(choice: &Choice, shooter: bool) -> bool {
    if shooter {
        choice.x.abs() <= AIM_X && (0..=AIM_Y).contains(&choice.y) && (0..=MAX_POWER).contains(&choice.power)
    } else {
        choice.x.abs() <= HALF_GOAL && (0..=BAR).contains(&choice.y) && choice.power == 0
    }
}

/// How hard a shot of this strength is, 0 to 1000: the harder, the more it counts.
fn hardness(power: i32) -> i32 {
    (power as i64 * power as i64 / 1000) as i32
}

/// How far a shot of this strength may miss its place, across and up (mm): the screen shows it round the aim.
pub fn spread(power: i32) -> [i32; 2] {
    let hard = hardness(power.clamp(0, MAX_POWER));
    [SPREAD_X, SPREAD_Y].map(|r| r[0] + (r[1] - r[0]) * hard / 1000)
}

/// The kick of shooter `shot` against keeper `dive`, with its chance from the seed and the kick's number.
pub fn kick(seed: u64, number: u32, shot: &Choice, dive: &Choice) -> Outcome {
    let mut rng = Rng::new(seed ^ (number as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let [sx, sy] = spread(shot.power);
    let at = [
        shot.x + rng.between(-sx as i64, sx as i64) as i32,
        shot.y + rng.between(-sy as i64, sy as i64) as i32 + LIFT_HARD * hardness(shot.power) / 1000,
    ];
    let ms = SLOWEST_MS - (SLOWEST_MS - FASTEST_MS) * shot.power / MAX_POWER;
    // the hands go straight at the place they were sent, as far as they get in the time the ball takes
    let (dx, dy) = (dive.x - REST[0], dive.y - REST[1]);
    let way = isqrt(dx as i64 * dx as i64 + dy as i64 * dy as i64);
    let reach = ((ms - REACTION_MS).max(0) as i64 * DIVE_SPEED as i64 / 1000).min(way);
    let hands = if way == 0 { REST } else { [REST[0] + (dx as i64 * reach / way) as i32, REST[1] + (dy as i64 * reach / way) as i32] };
    let near = |a: [i32; 2], b: [i32; 2], r: i32| {
        let (x, y) = ((a[0] - b[0]) as i64, (a[1] - b[1]) as i64);
        x * x + y * y <= r as i64 * r as i64
    };
    let rebound = rng.below(2) == 0;
    let (kind, rest) = if at[0].abs() > HALF_GOAL + BALL_R {
        (Kind::Wide, [at[0].signum() * (HALF_GOAL + 1500), LINE + 3000, 110])
    } else if at[1] > BAR + BALL_R {
        (Kind::Over, [at[0], LINE + 3000, BAR + 1500])
    } else if near(at, hands, SAVE_R) {
        (Kind::Saved, [hands[0] + rng.between(-1500, 1500) as i32, LINE - 1500, 110])
    } else if at[0].abs() > HALF_GOAL - BALL_R || at[1] > BAR - BALL_R {
        if rebound {
            (Kind::PostIn, [at[0] * 3 / 4, LINE + 1000, 110])
        } else {
            (Kind::Post, [at[0].signum() * (HALF_GOAL - 500), LINE - 2500, 110])
        }
    } else {
        (Kind::Goal, [at[0], LINE + 1200, (at[1] / 2).max(110)])
    };
    Outcome { kind, at, ms, hands, rest }
}

/// The ball's places from the spot to where it arrived, every `STEP_MS`: straight across and along, rising to the height it
/// reaches in an arc that is lower the harder the shot.
fn flight(at: [i32; 2], ms: i32, power: i32) -> Vec<[i32; 3]> {
    let hump = 200 + (MAX_POWER - power) * 6 / 10;
    let steps = (ms / STEP_MS).max(1);
    (0..=steps)
        .map(|i| {
            let (num, den) = (i as i64, steps as i64);
            let arc = (4 * num * (den - num) * hump as i64 / (den * den)) as i32;
            [(at[0] as i64 * num / den) as i32, (LINE as i64 * num / den) as i32, BALL_R + ((at[1] - BALL_R) as i64 * num / den) as i32 + arc]
        })
        .collect()
}

fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The match after `player`'s move, and the film when it finished a kick.
pub fn play(s: &State, player: u8, mv: &Move) -> Result<Played, String> {
    let v = view(s);
    if s.winner.is_some() {
        return Err("the match is over".into());
    }
    if v.turn != Some(player) {
        return Err(format!("it is player {}'s move", v.turn.unwrap_or(2)));
    }
    let mut s = s.clone();
    let me = player as usize;
    match (mv, v.asks) {
        (Move::Commit { hash }, "hash") => {
            if !is_hash(hash) {
                return Err("a hash is 64 hex digits".into());
            }
            s.hashes[me] = Some(hash.clone());
        }
        (Move::Reveal { choice, salt }, "choice") => {
            if !allowed(choice, player == v.shooter) {
                return Err("that choice is not in the goal".into());
            }
            if s.hashes[me].as_deref() != Some(commit(choice, salt)?.as_str()) {
                return Err("the choice is not what was sent first".into());
            }
            s.shown[me] = Some(*choice);
        }
        (Move::Commit { .. }, _) => return Err("a choice is asked for now, not a hash".into()),
        (Move::Reveal { .. }, _) => return Err("a hash is asked for now, not a choice".into()),
    }
    let mut events = vec![];
    if let [Some(a), Some(b)] = s.shown {
        let (shot, dive) = if v.shooter == 0 { (a, b) } else { (b, a) };
        finish(&mut s, v.shooter, &shot, &dive, &mut events);
    }
    Ok(Played { state: s, events })
}

/// A kick is over: its film, the score, and whether the match is.
fn finish(s: &mut State, shooter: u8, shot: &Choice, dive: &Choice, events: &mut Vec<Event>) {
    let out = kick(s.seed, s.kick, shot, dive);
    events.push(Event::Shot { shooter, ball: flight(out.at, out.ms, shot.power), step_ms: STEP_MS });
    events.push(Event::Dive { keeper: 1 - shooter, from: REST, to: out.hands, ms: out.ms });
    events.push(Event::Ended { result: out.kind, at: out.at, rest: out.rest });
    s.record[shooter as usize].push(matches!(out.kind, Kind::Goal | Kind::PostIn));
    events.push(Event::Score { goals: goals(s) });
    s.kick += 1;
    s.hashes = [None, None];
    s.shown = [None, None];
    s.winner = decided(s);
    if let Some(side) = s.winner {
        events.push(Event::Win { side });
    }
}

/// Who has won after the kicks so far: when the other can no longer catch up with the kicks he has left, or when sudden death
/// has had equal kicks and one is ahead.
fn decided(s: &State) -> Option<u8> {
    let t = taken(s);
    let left = |side: usize| KICKS.saturating_sub(t[side]);
    let [a, b] = goals(s);
    if t[0] >= KICKS && t[1] >= KICKS {
        return (t[0] == t[1] && a != b).then_some(if a > b { 0 } else { 1 });
    }
    if a > b + left(1) {
        Some(0)
    } else if b > a + left(0) {
        Some(1)
    } else {
        None
    }
}

fn isqrt(n: i64) -> i64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 of `data`, in lower-case hex (FIPS 180-4).
fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend((data.len() as u64 * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
