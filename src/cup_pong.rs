//! Cup Pong for two, phone to phone (NEARBY.md): a long table, each side's cups in a triangle at its far end. A throw is
//! a direction, a strength and a height (flat to steep); the ball flies in an arc, bounces off the table and the cups' rims, and a ball that drops
//! in takes that cup away. Two throws a turn, both in gives the turn again. Three cups left close up once. The first to
//! clear the other's cups wins, but when the one who throws first clears them the other has his last turn; if he clears
//! his too, or after `MAX_ROUNDS`, a tie of cups goes to one throw each until one side alone sinks it.
//!
//! The physics is a real ball's (a table tennis ball: 40 mm, 2.7 g): gravity, the air that slows it by the square of its
//! speed, a bounce that keeps 85% and grips the table, so that it loses speed along it and starts to spin. It is in whole
//! numbers (ticks of 4 ms, places of 0.01 mm kept `FINE` times finer inside) with no clock or random: the same throw gives
//! the same film on both phones. Table: x across (0 in the middle), y along from the thrower's end, z up from the table.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A tick, and every how many ticks the film gets a place.
const TICK_MS: u32 = 4;
const SAMPLE_EVERY: usize = 3;
const MAX_TICKS: usize = 1500;
/// Beyond here and low, a tick is taken in this many parts.
const CUPS_FROM: i64 = 180_000 * FINE;
const PARTS: i64 = 6;
/// Gravity per tick², from 9.81 m/s².
const FINE: i64 = 100;
const GRAVITY: i64 = 1570;
/// The air: a tick takes this part of (speed × speed), from a drag of 3.8e-4 kg/m on 2.7 g.
const AIR: i64 = 71_000_000;
const BALL: i64 = 2000 * FINE;
const HALF_WIDTH: i64 = 30_000 * FINE;
const LENGTH: i64 = 240_000 * FINE;
const CUP_R: i64 = 4500 * FINE;
const CUP_H: i64 = 12_000 * FINE;
/// The hand at the throw: a little behind the table's end, above it.
const HAND: [i64; 3] = [0, -2000 * FINE, 25_000 * FINE];
/// What a throw may be asked for: the sideways slope (per mille of the way forward) and the strength.
pub const MAX_AIM: i32 = 400;
pub const MAX_POWER: i32 = 1000;
/// How steeply the ball may leave the hand (degrees up): flat enough to bounce off the table into a cup, or a high lob.
pub const MIN_LOFT: i32 = 15;
pub const MAX_LOFT: i32 = 65;
/// The cosine and the sine of each of those degrees (per mille).
const COS: [i64; 51] = [
    966, 961, 956, 951, 946, 940, 934, 927, 921, 914, 906, 899, 891, 883, 875, 866, 857,
    848, 839, 829, 819, 809, 799, 788, 777, 766, 755, 743, 731, 719, 707, 695, 682, 669,
    656, 643, 629, 616, 602, 588, 574, 559, 545, 530, 515, 500, 485, 469, 454, 438, 423,
];
const SIN: [i64; 51] = [
    259, 276, 292, 309, 326, 342, 358, 375, 391, 407, 423, 438, 454, 469, 485, 500, 515,
    530, 545, 559, 574, 588, 602, 616, 629, 643, 656, 669, 682, 695, 707, 719, 731, 743,
    755, 766, 777, 788, 799, 809, 819, 829, 839, 848, 857, 866, 875, 883, 891, 899, 906,
];
/// Its speed runs from `SPEED_MIN` with the strength (mm/s).
const SPEED_MIN: i64 = 2500;
const SPEED_PER_POWER_TENTH: i64 = 45;
/// What is kept (per mille) of the speed into the table, a rim, a cup's wall, and of the rolling each tick.
const TABLE_E: i64 = 850;
/// The table's friction (per mille of the knock).
const FRICTION: i64 = 300;
/// A cup is light and soft: it takes most of a knock, so a ball on the rim hops and often falls in.
const RIM_E: i64 = 450;
const WALL_E: i64 = 350;
/// What is left of the ball's whole speed after a cup has given way to it.
const CUP_GRIP: i64 = 700;
/// Inside a cup: it narrows to its base, and the ball knocks about in it until it lies on the bottom.
const BASE_R: i64 = 3300 * FINE;
const INSIDE_E: i64 = 400;
const BOTTOM_E: i64 = 450;
const FLOOR: i64 = BALL + 300 * FINE;
/// The longest a ball is seen settling in a cup.
const SETTLE_TICKS: usize = 150;
const ROLL: i64 = 994;
/// A bounce this soft is rolling.
const ROLL_BELOW: i64 = 3 * GRAVITY;
const REST_TICKS: usize = 50;
/// A ball that missed is watched this long after its first knock, no more (it may lie on the cups).
const WATCH_TICKS: usize = 400;
const MAX_ROUNDS: u32 = 30;
const OVERTIME_ROUNDS: u32 = 10;

/// A cup's place on the table.
pub type Cup = [i32; 2];

/// Six cups in a triangle (three across at the back) with 1 cm between them, and the three that close up.
const FAR: i32 = 225_000;
const ROW: i32 = 8_700;
const SIX: [Cup; 6] = [[-10_000, FAR], [0, FAR], [10_000, FAR], [-5_000, FAR - ROW], [5_000, FAR - ROW], [0, FAR - 2 * ROW]];
const THREE: [Cup; 3] = [[-4_500, FAR], [4_500, FAR], [0, FAR - 7_800]];
const ONE: [Cup; 1] = [[0, FAR]];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Play,
    /// The one who threw first has cleared the cups: the other's last turn.
    Last,
    /// One throw each until one side sinks it and the other doesn't.
    Overtime,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The cups left on each side's end of the table: the other side throws at them.
    pub cups: [Vec<Cup>; 2],
    pub phase: Phase,
    /// Who throws, how many throws he has left, and how many of this turn's have gone in.
    pub turn: u8,
    pub left: u8,
    pub sunk: u8,
    /// Who threw first, and the rounds played (a round ends with the other's turn).
    pub first: u8,
    pub round: u32,
    /// Each side has closed up its three cups.
    pub closed: [bool; 2],
    /// Overtime: the first thrower's ball of this round went in.
    pub ot_first_in: bool,
    /// The coin that ends a long overtime.
    pub coin: u8,
    pub winner: Option<u8>,
}

/// A throw: the sideways slope of its direction (-400 left to 400 right, per mille of forward), its strength (0 to 1000) and how steeply it goes up (degrees).
#[derive(Deserialize, Serialize, Clone, Copy, Debug)]
pub struct Move {
    pub aim: i32,
    pub power: i32,
    pub loft: i32,
}

/// What the screen plays back, in order.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// The ball's places from the hand, one every `step_ms`.
    Fly { points: Vec<[i32; 3]>, step_ms: u32 },
    /// A knock at place `at`: on the `table`, a cup's `rim` or `wall`, or inside the `cup` it fell into; `power` 0 to 100.
    Knock { at: usize, on: &'static str, power: u32 },
    /// The ball dropped into cup number `cup` of the other side's list.
    Sink { cup: usize },
    /// A side's three cups closed up.
    Close { side: u8, cups: Vec<Cup> },
    /// Both balls went in: the same player throws again.
    Back,
    Win { side: u8 },
}

#[derive(Serialize)]
pub struct Played {
    pub state: State,
    pub events: Vec<Event>,
}

#[derive(Serialize)]
pub struct View {
    /// Who throws now; none when it is over.
    pub turn: Option<u8>,
    pub left: u8,
    pub winner: Option<u8>,
    /// The cups each side still has.
    pub cups: [usize; 2],
}

/// A match with `first` throwing first; `seed` draws the coin that ends a very long overtime.
pub fn start(seed: u64, first: u8) -> State {
    let coin = Rng::new(seed).below(2) as u8;
    State {
        cups: [SIX.to_vec(), SIX.to_vec()],
        phase: Phase::Play,
        turn: first,
        left: 2,
        sunk: 0,
        first,
        round: 1,
        closed: [false; 2],
        ot_first_in: false,
        coin,
        winner: None,
    }
}

pub fn view(s: &State) -> View {
    View { turn: s.winner.is_none().then_some(s.turn), left: s.left, winner: s.winner, cups: [s.cups[0].len(), s.cups[1].len()] }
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

struct Ball {
    p: [i64; 3],
    v: [i64; 3],
    /// Its spin, as the speed (across, along) at which it would roll.
    roll: [i64; 2],
}

impl Ball {
    /// Its place in the film's units.
    fn place(&self) -> [i32; 3] {
        self.p.map(|v| (v / FINE) as i32)
    }

    /// A tick of gravity and air.
    fn fall(&mut self) {
        let speed = isqrt(self.v.iter().map(|v| v * v).sum());
        self.v = self.v.map(|v| v - v * speed / AIR);
        self.v[2] -= GRAVITY;
    }

    /// The table: it throws the ball back up and grips it, until the ball rolls as fast as it goes or the friction can no more. A hollow ball
    /// gains one and a half times in spin what it loses in speed. How fast it came down.
    fn bounce_up(&mut self) -> i64 {
        let fall = -self.v[2];
        self.v[2] = fall * TABLE_E / 1000;
        let most = FRICTION * (fall + self.v[2]) / 1000;
        let slip = [self.v[0] - self.roll[0], self.v[1] - self.roll[1]];
        let all = isqrt(slip[0] * slip[0] + slip[1] * slip[1]) * 2 / 5;
        for i in 0..2 {
            let grip = if all > most { slip[i] * 2 / 5 * most / all } else { slip[i] * 2 / 5 };
            self.v[i] -= grip;
            self.roll[i] += grip * 3 / 2;
        }
        fall
    }
}

/// What a throw did.
pub struct Flight {
    pub points: Vec<[i32; 3]>,
    /// (place in `points`, what it hit, power 0 to 100)
    pub knocks: Vec<(usize, &'static str, u32)>,
    /// The cup it dropped into.
    pub sunk: Option<usize>,
}

fn launch(mv: &Move) -> Ball {
    let speed = (SPEED_MIN + mv.power as i64 * SPEED_PER_POWER_TENTH / 10) * 4 * FINE / 10; // mm/s to units a tick
    let aim = mv.aim as i64;
    let norm = isqrt(aim * aim + 1_000_000);
    let way = (mv.loft - MIN_LOFT) as usize;
    let flat = speed * COS[way] / 1000;
    Ball { p: HAND, v: [flat * aim / norm, flat * 1000 / norm, speed * SIN[way] / 1000], roll: [0, 0] }
}

fn on_table(b: &Ball) -> bool {
    b.p[0].abs() <= HALF_WIDTH && (0..=LENGTH).contains(&b.p[1])
}

/// The ball back off a surface whose normal is `n` (per mille), keeping `e` per mille of what it came in with.
fn bounce(b: &mut Ball, n: [i64; 3], e: i64) -> i64 {
    let into = (0..3).map(|i| b.v[i] * n[i]).sum::<i64>() / 1000;
    if into >= 0 {
        return 0;
    }
    for i in 0..3 {
        b.v[i] -= (1000 + e) * into * n[i] / 1_000_000;
    }
    -into
}

/// The ball against a cup: the wall below the rim, and the rim as a ring. Gives what it hit and how fast.
fn touch(b: &mut Ball, c: Cup) -> Option<(&'static str, i64)> {
    let (cx, cy) = (c[0] as i64 * FINE, c[1] as i64 * FINE);
    let (dx, dy) = (b.p[0] - cx, b.p[1] - cy);
    // far from this cup: no need for the roots
    if dx.abs() > CUP_R + BALL || dy.abs() > CUP_R + BALL {
        return None;
    }
    let d = isqrt(dx * dx + dy * dy);
    if d == 0 {
        return None;
    }
    if b.p[2] < CUP_H && d > CUP_R && d < CUP_R + BALL {
        let n = [dx * 1000 / d, dy * 1000 / d, 0];
        let hit = bounce(b, n, WALL_E);
        if hit > 0 {
            b.v = b.v.map(|v| v * CUP_GRIP / 1000);
            b.p[0] = cx + dx * (CUP_R + BALL) / d;
            b.p[1] = cy + dy * (CUP_R + BALL) / d;
            return Some(("wall", hit));
        }
    }
    let to = [dx - dx * CUP_R / d, dy - dy * CUP_R / d, b.p[2] - CUP_H];
    let dist = isqrt(to.iter().map(|t| t * t).sum());
    if dist == 0 || dist >= BALL {
        return None;
    }
    let n = to.map(|t| t * 1000 / dist);
    let hit = bounce(b, n, RIM_E);
    if hit > 0 {
        b.v = b.v.map(|v| v * CUP_GRIP / 1000);
    }
    let ring = [cx + dx * CUP_R / d, cy + dy * CUP_R / d, CUP_H];
    for i in 0..3 {
        b.p[i] = ring[i] + n[i] * BALL / 1000;
    }
    (hit > 0).then_some(("rim", hit))
}

/// How loud a knock at this speed (units a tick) sounds, 0 to 100.
fn loudness(speed: i64) -> u32 {
    (speed / (15 * FINE)).clamp(0, 100) as u32
}

/// The ball's flight over a table with `cups` on it, from the hand to where it drops in, falls off or lies still.
pub fn flight(cups: &[Cup], mv: &Move) -> Flight {
    let mut b = launch(mv);
    let mut out = Flight { points: vec![], knocks: vec![], sunk: None };
    let mut still = 0;
    let mut first = MAX_TICKS;
    for tick in 0..MAX_TICKS {
        if first == MAX_TICKS && !out.knocks.is_empty() {
            first = tick;
        }
        if tick % SAMPLE_EVERY == 0 {
            out.points.push(b.place());
        }
        let at = out.points.len().saturating_sub(1);
        b.fall();
        let mut rolling = false;
        // low over the cups' end a tick goes in parts: a fast ball would pass a cup's wall in one
        let parts = if b.p[1] > CUPS_FROM && b.p[2] < CUP_H + 2 * BALL { PARTS } else { 1 };
        for part in 1..=parts {
            for i in 0..3 {
                b.p[i] += b.v[i] * part / parts - b.v[i] * (part - 1) / parts;
            }
            if on_table(&b) && b.p[2] < BALL && b.v[2] < 0 {
                b.p[2] = BALL;
                let fall = b.bounce_up();
                if b.v[2] < ROLL_BELOW {
                    b.v[2] = 0;
                    rolling = true;
                } else {
                    out.knocks.push((at, "table", loudness(fall)));
                }
            }
            for (i, &c) in cups.iter().enumerate() {
                let (dx, dy) = (b.p[0] - c[0] as i64 * FINE, b.p[1] - c[1] as i64 * FINE);
                if b.p[2] <= CUP_H - BALL && dx * dx + dy * dy < CUP_R * CUP_R {
                    out.sunk = Some(i);
                    settle(&mut b, c, tick, &mut out);
                    return out;
                }
                if let Some((on, speed)) = touch(&mut b, c) {
                    out.knocks.push((at, on, loudness(speed)));
                }
            }
        }
        if rolling || (on_table(&b) && b.p[2] == BALL && b.v[2] == 0) {
            b.v[0] = b.v[0] * ROLL / 1000;
            b.v[1] = b.v[1] * ROLL / 1000;
        }
        let slow = b.v[0].abs() + b.v[1].abs() < 3 * FINE && b.v[2] == 0;
        still = if slow { still + 1 } else { 0 };
        if still > REST_TICKS || b.p[2] < -20_000 * FINE || tick > first + WATCH_TICKS {
            break;
        }
    }
    out.points.push(b.place());
    out
}

/// The ball inside cup `c`, from where it came under the rim to the bottom: it knocks on the walls and the base, softer each time.
fn settle(b: &mut Ball, c: Cup, from: usize, out: &mut Flight) {
    let (cx, cy) = (c[0] as i64 * FINE, c[1] as i64 * FINE);
    for tick in from + 1..from + SETTLE_TICKS {
        if tick % SAMPLE_EVERY == 0 {
            out.points.push(b.place());
        }
        let at = out.points.len() - 1;
        b.fall();
        for i in 0..3 {
            b.p[i] += b.v[i];
        }
        if b.p[2] <= FLOOR && b.v[2] < 0 {
            let fall = -b.v[2];
            b.p[2] = FLOOR;
            b.v = [b.v[0] * 7 / 10, b.v[1] * 7 / 10, fall * BOTTOM_E / 1000];
            if b.v[2] < ROLL_BELOW {
                break;
            }
            out.knocks.push((at, "cup", loudness(fall)));
        }
        // the wall, which leans in towards the base: how far out the ball's middle may be at this height
        let room = BASE_R + (CUP_R - BASE_R) * b.p[2].clamp(0, CUP_H) / CUP_H - BALL;
        let (dx, dy) = (b.p[0] - cx, b.p[1] - cy);
        let d = isqrt(dx * dx + dy * dy);
        if d > room {
            let hit = bounce(b, [-dx * 1000 / d, -dy * 1000 / d, 0], INSIDE_E);
            b.p[0] = cx + dx * room / d;
            b.p[1] = cy + dy * room / d;
            // never back out over the rim
            b.v[2] = b.v[2].min(0);
            if loudness(hit) > 5 {
                out.knocks.push((at, "cup", loudness(hit)));
            }
        }
    }
    out.points.push(b.place());
}

/// Whether `mv` is a throw the screen can make.
fn allowed(mv: &Move) -> bool {
    mv.aim.abs() <= MAX_AIM && (0..=MAX_POWER).contains(&mv.power) && (MIN_LOFT..=MAX_LOFT).contains(&mv.loft)
}

/// The side whose turn is over has cleared fewer cups than the other: who is ahead on cups, or none when level.
fn ahead(s: &State) -> Option<u8> {
    use std::cmp::Ordering::*;
    match s.cups[0].len().cmp(&s.cups[1].len()) {
        Less => Some(1),
        Greater => Some(0),
        Equal => None,
    }
}

/// The turn is over: whose is next, or the match is.
fn end_turn(s: &mut State, events: &mut Vec<Event>) {
    let other = 1 - s.turn;
    let second_done = s.turn != s.first;
    s.sunk = 0;
    match s.phase {
        Phase::Play | Phase::Last if second_done => {
            s.round += 1;
            if s.phase == Phase::Last {
                s.winner = Some(s.first);
            } else if s.round > MAX_ROUNDS {
                match ahead(s) {
                    Some(w) => s.winner = Some(w),
                    None => start_overtime(s),
                }
            }
        }
        Phase::Overtime if second_done => {
            let second_in = s.cups[1 - s.turn as usize].is_empty();
            if s.ot_first_in != second_in {
                s.winner = Some(if s.ot_first_in { s.first } else { s.turn });
            } else if s.round > OVERTIME_ROUNDS {
                s.winner = Some(s.coin);
            }
            s.ot_first_in = false;
            if s.winner.is_none() {
                s.cups = [ONE.to_vec(), ONE.to_vec()];
            }
            s.round += 1;
        }
        _ => {}
    }
    s.turn = other;
    s.left = if s.phase == Phase::Overtime { 1 } else { 2 };
    if let Some(side) = s.winner {
        events.push(Event::Win { side });
    }
}

fn start_overtime(s: &mut State) {
    s.phase = Phase::Overtime;
    s.round = 1;
    s.cups = [ONE.to_vec(), ONE.to_vec()];
}

/// A cup is gone: the three left close up, once; and with none left the turn's owner has cleared the end.
fn after_sink(s: &mut State, target: usize, events: &mut Vec<Event>) {
    if s.cups[target].len() == 3 && !s.closed[target] && s.phase != Phase::Overtime {
        s.closed[target] = true;
        s.cups[target] = THREE.to_vec();
        events.push(Event::Close { side: target as u8, cups: THREE.to_vec() });
    }
}

/// The match after `player` throws `mv`, and what the screen plays back.
pub fn play(s: &State, player: u8, mv: &Move) -> Result<Played, String> {
    if s.winner.is_some() {
        return Err("the match is over".into());
    }
    if player != s.turn {
        return Err(format!("it is player {}'s turn", s.turn));
    }
    if !allowed(mv) {
        return Err(format!("a throw has an aim of {} at most either way, a strength of 0 to {} and a loft of {} to {}", MAX_AIM, MAX_POWER, MIN_LOFT, MAX_LOFT));
    }
    let mut s = s.clone();
    let target = 1 - player as usize;
    let fly = flight(&s.cups[target], mv);
    let mut events = vec![Event::Fly { points: fly.points, step_ms: TICK_MS * SAMPLE_EVERY as u32 }];
    events.extend(fly.knocks.into_iter().map(|(at, on, power)| Event::Knock { at, on, power }));
    s.left -= 1;
    if let Some(cup) = fly.sunk {
        events.push(Event::Sink { cup });
        s.cups[target].remove(cup);
        s.sunk += 1;
        after_sink(&mut s, target, &mut events);
    }
    if s.cups[target].is_empty() {
        cleared(&mut s, player, &mut events);
    } else if s.left == 0 {
        if s.sunk == 2 && s.phase != Phase::Overtime {
            s.left = 2;
            s.sunk = 0;
            events.push(Event::Back);
        } else {
            end_turn(&mut s, &mut events);
        }
    }
    Ok(Played { state: s, events })
}

/// `player` has no cups left to throw at.
fn cleared(s: &mut State, player: u8, events: &mut Vec<Event>) {
    match s.phase {
        Phase::Overtime => {
            if player == s.first {
                s.ot_first_in = true;
            }
            end_turn(s, events);
        }
        Phase::Last => start_overtime_from_tie(s, events),
        Phase::Play if player == s.first => {
            s.phase = Phase::Last;
            s.turn = 1 - player;
            s.left = 2;
            s.sunk = 0;
        }
        Phase::Play => {
            s.winner = Some(player);
            events.push(Event::Win { side: player });
        }
    }
}

fn start_overtime_from_tie(s: &mut State, events: &mut Vec<Event>) {
    start_overtime(s);
    s.turn = s.first;
    s.left = 1;
    s.sunk = 0;
    events.push(Event::Back);
}
