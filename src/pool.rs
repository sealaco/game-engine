//! 8 Ball Pool for two, on one table seen from above (x across, y down the long way). All in whole numbers: the
//! balls and the table are in 1/65536 mm, and a shot is simulated in steps of one millisecond with no float in it that
//! could differ between phones. A move is the aim, the strength, a little spin (side and follow or draw) and, when the
//! cue ball is in hand, where it is put; the answer is the film of the shot: the places of the balls that moved every
//! 16 ms and of those that touch something at that moment, each knock, bounce off a cushion and pot.
//!
//! A ball moves as a real one: struck, it slides until the cloth has it rolling (at 5/7 of its speed, if it did not
//! spin), and rolls to a stop at a steady rate. Its spin stays with it through a knock, which is what follow and draw
//! are; side spin shows at the cushions.
//!
//! The house rules: solids (1-7) and stripes (9-15) are decided by the first legal pot after the break; a foul
//! (no ball hit, the wrong ball first, the cue ball potted) gives the other player the cue ball in hand; potting
//! one's own ball keeps the turn; the 8 is last, and potted early, or with a foul, loses. The 8 potted on the break is put back.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const FP: i64 = 1 << 16;
/// The cloth, 1270 × 2540 mm; ball centres stay `R` from the cushions.
pub const W: i64 = 1270 * FP;
pub const L: i64 = 2540 * FP;
/// A ball's radius: 92 mm across, half as big again as a real ball so that it reads on a phone (the pockets are as wide for it as in a pub).
pub const R: i64 = 46 * FP;
const D: i64 = 2 * R;
/// The head string: on the break the cue ball goes behind it.
pub const HEAD: i64 = L / 4;
/// The foot spot, the top of the rack.
const FOOT: i64 = L / 4 * 3;
const BALLS: usize = 16;

/// Corner pockets' mouths: the cushion ends this far from the corner (mm); the side pockets' half-mouth.
const CORNER_MOUTH: i64 = 134 * FP;
const SIDE_MOUTH: i64 = 96 * FP;
/// The jaws' tips are round, this wide.
const JAW_R: i64 = 10 * FP;
/// A pocket takes a ball whose centre comes within (x, y, radius), all outside the cushions' line.
const POCKETS: [(i64, i64, i64); 6] = [
    (-5 * FP, -5 * FP, 86 * FP),
    (W + 5 * FP, -5 * FP, 86 * FP),
    (-30 * FP, L / 2, 66 * FP),
    (W + 30 * FP, L / 2, 66 * FP),
    (-5 * FP, L + 5 * FP, 86 * FP),
    (W + 5 * FP, L + 5 * FP, 86 * FP),
];
/// The twelve jaw tips.
const TIPS: [(i64, i64); 12] = [
    (CORNER_MOUTH, 0),
    (0, CORNER_MOUTH),
    (W - CORNER_MOUTH, 0),
    (W, CORNER_MOUTH),
    (CORNER_MOUTH, L),
    (0, L - CORNER_MOUTH),
    (W - CORNER_MOUTH, L),
    (W, L - CORNER_MOUTH),
    (0, L / 2 - SIDE_MOUTH),
    (0, L / 2 + SIDE_MOUTH),
    (W, L / 2 - SIDE_MOUTH),
    (W, L / 2 + SIDE_MOUTH),
];

/// Speeds are finer than places, in 1/256 of 1/65536 mm per ms (m/s is `MS`): a slow ball then keeps its way.
const FINE: i64 = 256;
const MS: i64 = FP * FINE;
/// The fastest shot and the slowest.
const SPEED_MAX: i64 = 8 * MS;
const SPEED_MIN: i64 = MS / 4;
/// What the cloth takes of a sliding ball's speed each ms (0.2 g), and of a rolling one's (0.022 g: a slow cloth, for a quick game).
const SLIDE: i64 = 128 * FINE;
const ROLL: i64 = 14 * FINE;
/// What it takes of the side spin each ms.
const SIDE_LOSS: i64 = 20 * FINE;
/// What a ball keeps (per cent) of its speed into a ball.
const BALL_BOUNCE: i64 = 95;
/// The same off a cushion: a soft touch, and how much less for each m/s.
const CUSHION_BOUNCE: i64 = 84;
const CUSHION_HARD: i64 = 2;
/// The cushion's grip along itself: at most this share (per cent) of its push.
const CUSHION_GRIP: i64 = 15;
/// The spin of a full one (per cent of the shot's speed, at the ball's surface): the cue half a radius off the middle.
const SPIN: i64 = 125;
const SPIN_MAX: i32 = 100;
/// Each ms is one step; the film has a place every `SAMPLE` ms; a shot that still rolls after `MAX_MS` is stopped.
const SAMPLE: u32 = 16;
const MAX_MS: u32 = 40_000;
/// Rounds of sorting out balls against each other and the cushions in a step: a pile of them doesn't stay overlapped.
const PASSES: usize = 3;
/// A knock's strength 1 to 100 is the speed it was made at, out of this.
const KNOCK_MAX: i64 = 6 * MS;
const CUE: u8 = 0;
const EIGHT: u8 = 8;
/// The `b` of a cue's strike on the cue ball in a film's knock.
pub const STICK: u8 = 255;

/// The balls up and where, a bit each in `down` for the potted ones.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct State {
    pub x: [i64; BALLS],
    pub y: [i64; BALLS],
    pub down: u16,
    /// Whose turn: 0 is the host.
    pub turn: u8,
    /// The player who has the solids, once decided.
    pub solids: Option<u8>,
    /// The player to move may put the cue ball anywhere (behind the head string on the break).
    pub hand: bool,
    pub breaking: bool,
    pub winner: Option<u8>,
    pub shots: u32,
}

/// Aim in hundredths of a degree (0 up the table, clockwise), strength 1 to 1000, spin `[side, follow]` (right, up: each -100 to 100, within a circle of 100)
/// and, when the cue ball is in hand, where to put it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Move {
    pub angle: i32,
    pub strength: i32,
    pub spin: [i32; 2],
    pub place: Option<[i64; 2]>,
}

/// The film of a shot, in 0.1 mm and ms.
#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "k")]
pub enum Event {
    /// The balls that moved since the last frame, or that touch something now: `[ball, x, y]`.
    #[serde(rename = "f")]
    Frame { t: u32, b: Vec<[i32; 3]> },
    /// Two balls, or the cue (`b` = `STICK`), knocked at a strength 1 to 100.
    #[serde(rename = "knock")]
    Knock { t: u32, a: u8, b: u8, s: u8 },
    #[serde(rename = "rail")]
    Rail { t: u32, a: u8, s: u8 },
    #[serde(rename = "pot")]
    Pot { t: u32, ball: u8, pocket: u8 },
}

#[derive(Serialize, Debug)]
pub struct Played {
    pub state: State,
    pub events: Vec<Event>,
    /// Why the shot was a foul, if it was.
    pub foul: Option<&'static str>,
    /// The balls potted, in order.
    pub potted: Vec<u8>,
}

#[derive(Serialize)]
pub struct View {
    pub state: State,
    pub turn: u8,
    pub hand: bool,
    pub breaking: bool,
    /// The winner; none while it goes on.
    pub over: Option<u8>,
    /// Each player's balls still on the table once decided (the 8 last, when the others are down).
    pub left: [Vec<u8>; 2],
    /// Each player's group: `solids` or `stripes`, once decided.
    pub groups: [Option<&'static str>; 2],
}

/// The table, for drawing it: sizes, the pockets (x, y, radius) and the jaw tips; and what a shot's first moments need, for the aim's
/// lines and the ball to leave at once: the slowest and the fastest shot and what sliding takes each ms (1/65536 mm per ms), a full spin
/// and what a knock keeps (per cent).
#[derive(Serialize)]
pub struct Table {
    pub fp: i64,
    pub w: i64,
    pub l: i64,
    pub r: i64,
    pub head: i64,
    pub jaw_r: i64,
    pub pockets: Vec<[i64; 3]>,
    pub tips: Vec<[i64; 2]>,
    pub speed: [i64; 2],
    pub slide: i64,
    pub spin: i64,
    pub bounce: i64,
}

pub fn table() -> Table {
    Table {
        fp: FP,
        w: W,
        l: L,
        r: R,
        head: HEAD,
        jaw_r: JAW_R,
        pockets: POCKETS.iter().map(|&(x, y, r)| [x, y, r]).collect(),
        tips: TIPS.iter().map(|&(x, y)| [x, y]).collect(),
        speed: [SPEED_MIN / FINE, SPEED_MAX / FINE],
        slide: SLIDE / FINE,
        spin: SPIN,
        bounce: BALL_BOUNCE,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// whole-number maths

/// The floor of the square root.
fn isqrt(n: i64) -> i64 {
    let mut r = (n as f64).sqrt() as i64; // IEEE square root: the same on every phone; the loops fix the rounding
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n {
        r += 1;
    }
    r
}

/// sin of an angle 0 to 9000 hundredths of a degree, in 2^30: the series to x^11 (error under 1e-7).
fn sin_quarter(a: i64) -> i64 {
    const ONE: i128 = 1 << 30;
    const PI: i128 = 3_373_259_426; // pi in 2^30
    let x = a as i128 * PI / 18_000;
    let x2 = x * x >> 30;
    let (mut term, mut sum) = (x, x);
    for k in 1..6 {
        term = -(term * x2 >> 30) / ((2 * k) * (2 * k + 1));
        sum += term;
    }
    sum.clamp(-ONE, ONE) as i64
}

/// The unit vector (2^30) of an aim: 0 up the table (-y), turning clockwise.
fn heading(angle: i32) -> (i64, i64) {
    let a = angle.rem_euclid(36_000) as i64;
    let (q, r) = (a / 9_000, a % 9_000);
    let (s, c) = (sin_quarter(r), sin_quarter(9_000 - r));
    let (sin, cos) = match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    (sin, -cos)
}

fn len(x: i64, y: i64) -> i64 {
    isqrt(x * x + y * y)
}

/// Which way a ball goes, 1/65536 of a unit vector, from a to b: `None` when they are on the same spot.
fn unit(dx: i64, dy: i64) -> Option<(i64, i64, i64)> {
    let dist = len(dx, dy);
    (dist > 0).then(|| (dx * FP / dist, dy * FP / dist, dist))
}

// ---------------------------------------------------------------------------------------------------------------
// the simulation

#[derive(Clone, Copy)]
struct Ball {
    x: i64,
    y: i64,
    vx: i64,
    vy: i64,
    /// Its spin, as the speed it would roll at, and the side spin (clockwise seen from above) as its rim's speed.
    rx: i64,
    ry: i64,
    side: i64,
}

impl Ball {
    /// Goes on for `time` (1/65536 ms; back if negative).
    fn go(&mut self, time: i64) {
        self.x += self.vx * time / MS;
        self.y += self.vy * time / MS;
    }

    fn still(&self) -> bool {
        [self.vx, self.vy, self.rx, self.ry] == [0; 4]
    }

    /// The cloth, for a ms: it pulls a sliding ball's way and spin together, and takes a little of a rolling one.
    fn cloth(&mut self) {
        let (ux, uy) = (self.vx - self.rx, self.vy - self.ry);
        let slip = len(ux, uy);
        if slip > SLIDE * 7 / 2 {
            self.vx -= SLIDE * ux / slip;
            self.vy -= SLIDE * uy / slip;
            self.rx += SLIDE * 5 / 2 * ux / slip;
            self.ry += SLIDE * 5 / 2 * uy / slip;
        } else {
            let (vx, vy) = (self.vx - 2 * ux / 7, self.vy - 2 * uy / 7);
            let speed = len(vx, vy);
            let left = (speed - ROLL).max(0);
            (self.vx, self.vy) = if left == 0 { (0, 0) } else { (vx * left / speed, vy * left / speed) };
            (self.rx, self.ry) = (self.vx, self.vy);
        }
        self.side -= self.side.clamp(-SIDE_LOSS, SIDE_LOSS);
    }
}

/// A shot being simulated, one millisecond at a time.
pub struct Sim {
    balls: [Ball; BALLS],
    up: u16,
    pub t: u32,
    pub events: Vec<Event>,
    /// The first ball the cue ball touched.
    pub first: Option<u8>,
    pub potted: Vec<u8>,
    sampled: [(i64, i64); BALLS],
    /// The balls that touched something in this step, where they did.
    touched: Vec<[i32; 3]>,
}

impl Sim {
    pub fn new(s: &State) -> Sim {
        let balls = std::array::from_fn(|i| Ball { x: s.x[i], y: s.y[i], vx: 0, vy: 0, rx: 0, ry: 0, side: 0 });
        Sim { balls, up: !s.down, t: 0, events: vec![], first: None, potted: vec![], sampled: std::array::from_fn(|i| (s.x[i], s.y[i])), touched: vec![] }
    }

    /// The cue ball struck: aim, strength and spin of a move that has been checked.
    pub fn strike(&mut self, m: &Move) {
        let (hx, hy) = heading(m.angle);
        let s = m.strength as i64;
        let speed = SPEED_MIN + (SPEED_MAX - SPEED_MIN) * s * s / 1_000_000;
        let cue = &mut self.balls[CUE as usize];
        (cue.vx, cue.vy) = (speed * hx >> 30, speed * hy >> 30);
        let [side, follow] = m.spin.map(|s| s as i64 * SPIN);
        (cue.rx, cue.ry) = (cue.vx * follow / 10_000, cue.vy * follow / 10_000);
        // struck on its right a ball turns to the left
        cue.side = -speed * side / 10_000;
        self.events.push(Event::Knock { t: 0, a: CUE, b: STICK, s: (100 * s / 1000).max(1) as u8 });
    }

    pub fn is_up(&self, i: usize) -> bool {
        self.up >> i & 1 == 1
    }

    fn moving(&self, i: usize) -> bool {
        self.is_up(i) && !self.balls[i].still()
    }

    pub fn at_rest(&self) -> bool {
        (0..BALLS).all(|i| !self.moving(i))
    }

    /// The balls' places (x, y) in 1/65536 mm.
    pub fn place(&self, i: usize) -> (i64, i64) {
        (self.balls[i].x, self.balls[i].y)
    }

    /// What the balls hold of motion, their spin too: twice the energy, in (m/s)² / 2^40.
    pub fn energy(&self) -> i64 {
        let of = |b: &Ball| b.vx * b.vx + b.vy * b.vy + (b.rx * b.rx + b.ry * b.ry + b.side * b.side) / 5 * 2;
        (0..BALLS).filter(|&i| self.is_up(i)).map(|i| of(&self.balls[i]) >> 8).sum()
    }

    /// The smallest gap between two balls' centres, as a share of their diameter's room (negative when they overlap).
    pub fn closest(&self) -> i64 {
        let up: Vec<usize> = (0..BALLS).filter(|&i| self.is_up(i)).collect();
        let mut least = i64::MAX;
        for (k, &i) in up.iter().enumerate() {
            for &j in &up[k + 1..] {
                let (dx, dy) = (self.balls[j].x - self.balls[i].x, self.balls[j].y - self.balls[i].y);
                least = least.min(len(dx, dy) - D);
            }
        }
        least
    }

    pub fn step(&mut self) {
        self.t += 1;
        for i in 0..BALLS {
            if self.moving(i) {
                self.balls[i].go(FP);
            }
        }
        for _ in 0..PASSES {
            self.knock_all();
            self.cushions();
        }
        for i in 0..BALLS {
            if self.moving(i) {
                self.balls[i].cloth();
            }
        }
        self.pots();
        if !self.touched.is_empty() {
            let b = std::mem::take(&mut self.touched);
            self.events.push(Event::Frame { t: self.t, b });
        }
    }

    /// Ball `i` touches something: the film has its place at that moment, the first of this step.
    fn touch(&mut self, i: usize) {
        if self.touched.iter().all(|b| b[0] != i as i32) {
            let at = (self.balls[i].x, self.balls[i].y);
            self.sampled[i] = at;
            self.touched.push([i as i32, tenth(at.0), tenth(at.1)]);
        }
    }

    fn knock_all(&mut self) {
        for i in 0..BALLS {
            if !self.is_up(i) {
                continue;
            }
            for j in i + 1..BALLS {
                if self.is_up(j) && (self.moving(i) || self.moving(j)) {
                    self.knock(i, j);
                }
            }
        }
    }

    fn near(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.balls[i], &self.balls[j]);
        (b.x - a.x).abs() < D && (b.y - a.y).abs() < D
    }

    /// Two balls that overlap. Coming together, they are taken back to the moment they touched, bounced, and go on from there;
    /// else they are only pushed apart.
    fn knock(&mut self, i: usize, j: usize) {
        if !self.near(i, j) {
            return;
        }
        let (a, b) = (self.balls[i], self.balls[j]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let apart2 = dx * dx + dy * dy;
        if apart2 >= D * D {
            return;
        }
        // how fast a comes at b, and how far along that way b still is
        let (wx, wy) = (a.vx - b.vx, a.vy - b.vy);
        let speed = len(wx, wy);
        let along = if speed == 0 { 0 } else { (dx * wx + dy * wy) / speed };
        if along <= 0 {
            let (nx, ny, dist) = unit(dx, dy).unwrap_or((FP, 0, 0));
            let gap = (D - dist + 1) / 2;
            let (px, py) = (nx * gap / FP, ny * gap / FP);
            self.balls[i].x -= px;
            self.balls[i].y -= py;
            self.balls[j].x += px;
            self.balls[j].y += py;
            return;
        }
        let since = ((isqrt(D * D - apart2 + along * along) - along) * MS / speed).clamp(0, FP);
        for k in [i, j] {
            self.balls[k].go(-since);
            self.touch(k);
        }
        let [a, b] = [i, j].map(|k| (self.balls[k].x, self.balls[k].y));
        let (nx, ny, _) = unit(b.0 - a.0, b.1 - a.1).unwrap_or((FP, 0, 0));
        let toward = ((wx * nx + wy * ny) / FP).max(0);
        let share = toward * (100 + BALL_BOUNCE) / 200;
        let (ix, iy) = (share * nx / FP, share * ny / FP);
        self.balls[i].vx -= ix;
        self.balls[i].vy -= iy;
        self.balls[j].vx += ix;
        self.balls[j].vy += iy;
        for k in [i, j] {
            self.balls[k].go(since);
        }
        let s = (100 * toward / KNOCK_MAX).clamp(1, 100) as u8;
        self.events.push(Event::Knock { t: self.t, a: i as u8, b: j as u8, s });
        if i == CUE as usize {
            self.first.get_or_insert(j as u8);
        }
    }

    /// Cushions and jaws, for every ball that moves.
    fn cushions(&mut self) {
        for i in 0..BALLS {
            if !self.moving(i) {
                continue;
            }
            self.jaws(i);
            self.rails(i);
        }
    }

    fn jaws(&mut self, i: usize) {
        let reach = R + JAW_R;
        for &(tx, ty) in &TIPS {
            let b = self.balls[i];
            let (dx, dy) = (b.x - tx, b.y - ty);
            if dx.abs() >= reach || dy.abs() >= reach || dx * dx + dy * dy >= reach * reach {
                continue;
            }
            let (nx, ny, _) = unit(dx, dy).unwrap_or((FP, 0, 0));
            (self.balls[i].x, self.balls[i].y) = (tx + nx * reach / FP, ty + ny * reach / FP);
            self.bounce(i, nx, ny, 0);
        }
    }

    /// The four cushions (not across a pocket's mouth).
    fn rails(&mut self, i: usize) {
        let b = self.balls[i];
        let across = |p: i64| (CORNER_MOUTH..=L / 2 - SIDE_MOUTH).contains(&p) || (L / 2 + SIDE_MOUTH..=L - CORNER_MOUTH).contains(&p);
        let along = |p: i64| (CORNER_MOUTH..=W - CORNER_MOUTH).contains(&p);
        for (out, nx, ny) in [(R - b.x, FP, 0), (b.x - (W - R), -FP, 0), (R - b.y, 0, FP), (b.y - (L - R), 0, -FP)] {
            if out > 0 && if ny == 0 { across(b.y) } else { along(b.x) } {
                let ball = &mut self.balls[i];
                (ball.x, ball.y) = (ball.x + nx / FP * out, ball.y + ny / FP * out);
                self.bounce(i, nx, ny, out);
            }
        }
    }

    /// A ball put back at a cushion or a jaw it had gone `out` past is sent back if it was going on; (nx, ny) is the way into the table.
    /// The cushion holds the ball's side a little: a ball at a slant comes off turning, and one that turns kicks to a side.
    fn bounce(&mut self, i: usize, nx: i64, ny: i64, out: i64) {
        let b = self.balls[i];
        let toward = -(b.vx * nx + b.vy * ny) / FP;
        if toward <= 0 {
            return;
        }
        self.touch(i);
        let back = toward * (CUSHION_BOUNCE - CUSHION_HARD * toward / MS) / 100;
        // along the cushion: (-ny, nx)
        let along = (b.vy * nx - b.vx * ny) / FP;
        let most = (toward + back) * CUSHION_GRIP / 100;
        let held = ((along - b.side) * 2 / 7).clamp(-most, most);
        // the nose is above the ball's middle: it turns most of the roll round
        let roll = (b.ry * nx - b.rx * ny) / FP;
        let ball = &mut self.balls[i];
        (ball.vx, ball.vy) = ((back * nx - (along - held) * ny) / FP, (back * ny + (along - held) * nx) / FP);
        (ball.rx, ball.ry) = ((back / 2 * nx - roll * ny) / FP, (back / 2 * ny + roll * nx) / FP);
        ball.side += held * 5 / 2;
        ball.x += nx / FP * (out * back / toward);
        ball.y += ny / FP * (out * back / toward);
        let s = (100 * toward / KNOCK_MAX).clamp(1, 100) as u8;
        self.events.push(Event::Rail { t: self.t, a: i as u8, s });
    }

    fn pots(&mut self) {
        for i in 0..BALLS {
            if !self.moving(i) {
                continue;
            }
            let b = self.balls[i];
            let inside = |&(px, py, pr): &(i64, i64, i64)| (b.x - px).pow(2) + (b.y - py).pow(2) < pr * pr;
            let out = b.x < 0 || b.x > W || b.y < 0 || b.y > L;
            let pocket = POCKETS.iter().position(inside).or_else(|| {
                out.then(|| (0..6).min_by_key(|&k| (b.x - POCKETS[k].0).pow(2) + (b.y - POCKETS[k].1).pow(2)).unwrap_or(0))
            });
            if let Some(k) = pocket {
                self.up &= !(1 << i);
                self.potted.push(i as u8);
                self.events.push(Event::Pot { t: self.t, ball: i as u8, pocket: k as u8 });
            }
        }
    }

    /// A frame of the balls that moved since the last one.
    fn frame(&mut self) {
        let mut b = vec![];
        for i in 0..BALLS {
            let at = (self.balls[i].x, self.balls[i].y);
            if self.is_up(i) && at != self.sampled[i] {
                self.sampled[i] = at;
                b.push([i as i32, tenth(at.0), tenth(at.1)]);
            }
        }
        if !b.is_empty() {
            self.events.push(Event::Frame { t: self.t, b });
        }
    }

    /// Runs the shot to the end: every ball still, or `MAX_MS`.
    pub fn run(&mut self) {
        while self.t < MAX_MS {
            self.step();
            if self.t % SAMPLE == 0 {
                self.frame();
            }
            if self.at_rest() {
                break;
            }
        }
        self.frame();
    }
}

/// A place in 1/65536 mm as 0.1 mm.
fn tenth(p: i64) -> i32 {
    ((p * 10 + FP / 2) / FP) as i32
}

// ---------------------------------------------------------------------------------------------------------------
// the match

fn group_of(ball: u8) -> Option<u8> {
    match ball {
        1..=7 => Some(0),
        9..=15 => Some(1),
        _ => None,
    }
}

impl State {
    fn up(&self, i: usize) -> bool {
        self.down >> i & 1 == 0
    }

    /// 0 solids, 1 stripes: the group of the player, once decided.
    fn group(&self, player: u8) -> Option<u8> {
        self.solids.map(|s| if s == player { 0 } else { 1 })
    }

    fn group_up(&self, group: u8) -> bool {
        (1..BALLS).any(|i| group_of(i as u8) == Some(group) && self.up(i))
    }

    /// Whether `ball` is one the player to move may hit first.
    fn may_hit(&self, ball: u8) -> bool {
        match self.group(self.turn) {
            None => ball != EIGHT,
            Some(g) => group_of(ball) == Some(g) || (ball == EIGHT && !self.group_up(g)),
        }
    }

    /// Whether the cue ball may stand at (x, y): on the cloth, clear of the other balls, the jaws and the pockets, and behind the head string on the break.
    fn free(&self, x: i64, y: i64, ignore: usize) -> bool {
        let ymax = if self.breaking { HEAD } else { L - R };
        (R..=W - R).contains(&x)
            && (R..=ymax).contains(&y)
            && (0..BALLS).all(|i| i == ignore || !self.up(i) || (self.x[i] - x).pow(2) + (self.y[i] - y).pow(2) >= D * D)
            && TIPS.iter().all(|&(tx, ty)| (tx - x).pow(2) + (ty - y).pow(2) >= (R + JAW_R).pow(2))
            && POCKETS.iter().all(|&(px, py, pr)| (px - x).pow(2) + (py - y).pow(2) > pr * pr)
    }
}

/// The nearest place to (x, y) the cue ball may be put at (the search is in steps of half a ball).
pub fn placed(s: &State, x: i64, y: i64) -> [i64; 2] {
    let ymax = if s.breaking { HEAD } else { L - R };
    let (x, y) = (x.clamp(R, W - R), y.clamp(R, ymax));
    if s.free(x, y, CUE as usize) {
        return [x, y];
    }
    let step = R / 2;
    let mut best = (i64::MAX, [x, y]);
    for gy in -40..=40 {
        for gx in -40..=40 {
            let (cx, cy) = (x + gx * step, y + gy * step);
            let dist = (cx - x).pow(2) + (cy - y).pow(2);
            if dist < best.0 && s.free(cx, cy, CUE as usize) {
                best = (dist, [cx, cy]);
            }
        }
    }
    best.1
}

/// A new match: the balls racked with the 8 in the middle and a solid and a stripe in the back corners (the rest by `seed`),
/// the cue ball on the head string, and `first` to break.
pub fn start(seed: u64, first: u8) -> State {
    let mut rng = Rng::new(seed);
    let mut solids: Vec<u8> = (1..=7).collect();
    let mut stripes: Vec<u8> = (9..=15).collect();
    rng.shuffle(&mut solids);
    rng.shuffle(&mut stripes);
    let mut order: Vec<u8> = Vec::with_capacity(15);
    let mut back = [solids.pop().unwrap_or(1), stripes.pop().unwrap_or(9)];
    rng.shuffle(&mut back);
    let mut rest: Vec<u8> = solids.into_iter().chain(stripes).collect();
    rng.shuffle(&mut rest);
    // rack places row by row from the top; the middle of the third row is the 8, the ends of the fifth the corners
    for place in 0..15 {
        order.push(match place {
            4 => EIGHT,
            10 => back[0],
            14 => back[1],
            _ => rest.pop().unwrap_or(1),
        });
    }
    let mut s = State { x: [W / 2; BALLS], y: [HEAD; BALLS], down: 0, turn: first.min(1), solids: None, hand: true, breaking: true, winner: None, shots: 0 };
    let row_gap = isqrt(D * D - (D / 2) * (D / 2)) + 1;
    let mut place = 0;
    for row in 0..5i64 {
        for k in 0..=row {
            let ball = order[place] as usize;
            s.x[ball] = W / 2 + (2 * k - row) * (D / 2 + 1);
            s.y[ball] = FOOT + row * row_gap;
            place += 1;
        }
    }
    s
}

pub fn view(s: &State) -> View {
    let left = |p: u8| -> Vec<u8> {
        let Some(g) = s.group(p) else { return vec![] };
        let mut balls: Vec<u8> = (1..BALLS as u8).filter(|&b| group_of(b) == Some(g) && s.up(b as usize)).collect();
        if balls.is_empty() && s.up(EIGHT as usize) {
            balls.push(EIGHT);
        }
        balls
    };
    let name = |p: u8| s.group(p).map(|g| if g == 0 { "solids" } else { "stripes" });
    View { state: s.clone(), turn: s.turn, hand: s.hand, breaking: s.breaking, over: s.winner, left: [left(0), left(1)], groups: [name(0), name(1)] }
}

fn check(s: &State, player: u8, m: &Move) -> Result<(), String> {
    if s.winner.is_some() {
        return Err("the match is over".into());
    }
    if player != s.turn {
        return Err("not this player's turn".into());
    }
    if !(1..=1000).contains(&m.strength) {
        return Err("`strength` is 1 to 1000".into());
    }
    if !(0..36_000).contains(&m.angle) {
        return Err("`angle` is 0 to 35999".into());
    }
    if m.spin.iter().any(|v| v.abs() > SPIN_MAX) || m.spin[0].pow(2) + m.spin[1].pow(2) > SPIN_MAX.pow(2) {
        return Err("`spin` is within a circle of 100".into());
    }
    match m.place {
        Some([x, y]) if !s.hand || !s.free(x, y, CUE as usize) => Err("the cue ball can't be put there".into()),
        _ => Ok(()),
    }
}

/// The match after a shot, from what the shot did.
fn settle(before: &State, mut s: State, sim: &Sim) -> (State, Option<&'static str>) {
    let me = before.turn;
    let foe = 1 - me;
    let scratch = sim.potted.contains(&CUE);
    let foul = if scratch {
        Some("the cue ball was potted")
    } else {
        match sim.first {
            None => Some("no ball was hit"),
            Some(b) if !before.may_hit(b) => Some("the wrong ball was hit first"),
            _ => None,
        }
    };
    for i in 0..BALLS {
        let (x, y) = sim.place(i);
        (s.x[i], s.y[i]) = (x, y);
    }
    for &b in sim.potted.iter().filter(|&&b| b != CUE) {
        s.down |= 1 << b;
    }
    s.shots += 1;
    s.breaking = false;
    s.hand = false;
    if sim.potted.contains(&EIGHT) {
        if before.breaking {
            s.down &= !(1 << EIGHT);
            let [x, y] = respot(&s, W / 2, FOOT);
            (s.x[EIGHT as usize], s.y[EIGHT as usize]) = (x, y);
        } else {
            let clear = before.group(me).is_some_and(|g| !before.group_up(g));
            s.winner = Some(if foul.is_none() && clear { me } else { foe });
            return (s, foul);
        }
    }
    let objects: Vec<u8> = sim.potted.iter().copied().filter(|&b| b != CUE && b != EIGHT).collect();
    if s.solids.is_none() && !before.breaking && foul.is_none() {
        if let Some(g) = objects.first().and_then(|&b| group_of(b)) {
            s.solids = Some(if g == 0 { me } else { foe });
        }
    }
    let mine = |b: u8| s.group(me).is_none_or(|g| group_of(b) == Some(g));
    let keeps = foul.is_none() && objects.iter().any(|&b| mine(b));
    if scratch {
        let [x, y] = respot(&s, W / 2, HEAD);
        (s.x[CUE as usize], s.y[CUE as usize]) = (x, y);
    }
    s.hand = foul.is_some();
    s.turn = if keeps { me } else { foe };
    (s, foul)
}

/// A free place for a ball put back, nearest to (x, y).
fn respot(s: &State, x: i64, y: i64) -> [i64; 2] {
    let mut free = s.clone();
    free.breaking = false;
    free.down |= 1 << CUE; // the cue ball is not in the way
    placed(&free, x, y)
}

/// A shot: the match after it, and its film.
pub fn play(s: &State, player: u8, m: &Move) -> Result<Played, String> {
    check(s, player, m)?;
    let mut start = s.clone();
    if let Some([x, y]) = m.place {
        (start.x[CUE as usize], start.y[CUE as usize]) = (x, y);
    }
    let mut sim = Sim::new(&start);
    if let Some([x, y]) = m.place {
        sim.events.push(Event::Frame { t: 0, b: vec![[CUE as i32, tenth(x), tenth(y)]] });
    }
    sim.strike(m);
    sim.run();
    let (state, foul) = settle(s, start, &sim);
    Ok(Played { state, events: std::mem::take(&mut sim.events), foul, potted: sim.potted })
}
