//! Rhythm: a circle appears on each beat at a place of the field, a ring closing in on it; tap the circle
//! just as the ring touches its edge. A tap within `perfect_ms` of that moment is Perfect (3 points), within
//! `good_ms` Good (1); each is worth its points times (10 + the hits in a row, at most 20) / 10, whole numbers
//! (the combo). A tap too early, a tap off the circle and a circle left alone each cost a life and end the
//! combo, and the last life ends it. The beat comes quicker and quicker. The circles are settled in order: a
//! tap is for the first circle left, once its beat has come. The field is 1,000 × 1,600 units; the input is a
//! tap's place, `x + y * 10_000` in units (y down). The beats and the places are from the seed.
//! The music is the rules' too: a kick at each circle's perfect moment (after one beat in) and a hat halfway
//! between two kicks, so it speeds up with the game and the taps land on it.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const W: i64 = 1_000;
const H: i64 = 1_600;
/// A circle's radius, and the room kept between circles shown together (units).
const R: i64 = 120;
const GAP: i64 = 40;
/// A circle's whole disc is in the field, this far from its edge (units).
const MARGIN: i64 = R + 20;
/// A circle is this far at most from the one before (units), and clear of the four before it.
const FAR: i64 = 700;
const CLEAR_OF: usize = 4;
/// A circle's place is one of the field's points this far apart (units).
const STEP: usize = 20;
/// The hits in a row that top the combo's bonus: a hit's points are its base times (10 + the combo, at most
/// this) / 10.
const COMBO_TOP: i64 = 20;
/// How a circle was settled.
const GOOD: u8 = 1;
const PERFECT: u8 = 2;
const MISS: u8 = 3;
/// How long a mark stays in the state (play ms): the scene's burst where a circle was settled.
const MARK_MS: i64 = 400;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The beat's length at the start and the shortest it gets (ms), and what each second takes off it.
    pub beat_ms: i64,
    pub min_beat_ms: i64,
    pub speed_up: i64,
    /// A ring's way in: from its circle's beat to the perfect moment (ms).
    pub ring_ms: i64,
    /// A tap this close (ms) to the perfect moment is Perfect, this close Good.
    pub perfect_ms: i64,
    pub good_ms: i64,
    /// The misses that end it.
    pub lives: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            beat_ms: 800,
            min_beat_ms: 450,
            speed_up: 6,
            ring_ms: 800,
            perfect_ms: 80,
            good_ms: 180,
            lives: 3,
        }
    }
}

/// A circle: the play's ms of its beat (it appears and its ring starts) and its place (units).
#[derive(Serialize, Deserialize, Clone)]
pub struct Circle {
    pub at: i64,
    pub x: i64,
    pub y: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    /// The field's size and a circle's radius, in units.
    pub w: i64,
    pub h: i64,
    pub r: i64,
    /// The ring's way in, the two windows (ms) and the misses that end it.
    pub ring_ms: i64,
    pub perfect_ms: i64,
    pub good_ms: i64,
    pub lives: i64,
    /// The circles, in the order of their beats.
    pub circles: Vec<Circle>,
    /// The music's kicks (the play's ms): one beat before the first circle's perfect moment, then each
    /// circle's. A hat sounds halfway between two kicks.
    pub beats: Vec<i64>,
}

/// Where and when a circle was settled, for the scene: a burst of `res` (1 Good, 2 Perfect, 3 miss), and the
/// combo it left.
#[derive(Serialize, Deserialize, Clone)]
pub struct Mark {
    pub x: i64,
    pub y: i64,
    pub res: u8,
    pub ms: i64,
    pub combo: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The circles whose beat has come, and the first one not settled yet.
    pub shown: usize,
    pub low: usize,
    /// 3 for each Perfect, 1 for each Good, each times the combo's bonus.
    pub points: i64,
    pub perfects: i64,
    pub goods: i64,
    pub misses: i64,
    /// The hits in a row now (a miss ends them) and the most so far.
    pub combo: i64,
    pub best: i64,
    /// The music's kicks and hats whose time has come.
    pub beat: usize,
    pub hat: usize,
    /// What was settled in the last `MARK_MS`: a circle's place, or a tap's that found none.
    pub marks: Vec<Mark>,
}

pub struct Rhythm;

/// `ms` held to a whole number of ticks.
fn ticks(ms: i64) -> i64 {
    ms / TICK_MS * TICK_MS
}

/// A circle's place: one of the field's points that is clear of the circles before it and not too far from
/// the one before, picked from the seed. Where no point is both (the ones before crowd the near field), a
/// point that is clear is taken: circles never overlap.
fn place(rng: &mut Rng, circles: &[Circle]) -> (i64, i64) {
    let apart = (2 * R + GAP).pow(2);
    let d2 = |c: &Circle, x: i64, y: i64| (c.x - x).pow(2) + (c.y - y).pow(2);
    let (mut near, mut clear) = (Vec::new(), Vec::new());
    for x in (MARGIN..=W - MARGIN).step_by(STEP) {
        for y in (MARGIN..=H - MARGIN).step_by(STEP) {
            if circles
                .iter()
                .rev()
                .take(CLEAR_OF)
                .all(|c| d2(c, x, y) >= apart)
            {
                let close = circles.last().is_none_or(|c| d2(c, x, y) <= FAR * FAR);
                let spots = if close { &mut near } else { &mut clear };
                spots.push((x, y));
            }
        }
    }
    let spots = if near.is_empty() { clear } else { near };
    // four circles never cover the field: there is always a clear point
    spots
        .get(rng.below(spots.len().max(1)))
        .copied()
        .unwrap_or((W / 2, H / 2))
}

impl Rhythm {
    /// The play's ms when circle `n`'s ring touches its edge.
    fn hit(p: &Puzzle, n: usize) -> i64 {
        p.circles[n].at + p.ring_ms
    }

    /// The play's ms of the hat after kick `n`: halfway to the next.
    fn hat(p: &Puzzle, n: usize) -> i64 {
        ticks((p.beats[n] + p.beats[n + 1]) / 2)
    }

    /// Something settled as `res` at `ms`, at (`x`, `y`): its points and a hit more in a row, or a life lost
    /// and the combo ended.
    fn settle(
        p: &Puzzle,
        s: &mut State,
        (x, y): (i64, i64),
        res: u8,
        ms: i64,
    ) -> Option<&'static str> {
        let out = if res == MISS {
            s.combo = 0;
            s.misses += 1;
            (s.misses >= p.lives).then_some("out")
        } else {
            s.combo += 1;
            s.best = s.best.max(s.combo);
            let base = if res == PERFECT { 3 } else { 1 };
            s.points += base * (10 + s.combo.min(COMBO_TOP)) / 10;
            if res == PERFECT {
                s.perfects += 1;
            } else {
                s.goods += 1;
            }
            None
        };
        s.marks.push(Mark {
            x,
            y,
            res,
            ms,
            combo: s.combo,
        });
        out
    }
}

impl Arcade for Rhythm {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let play_s = held(s.play_s, 10, 300);
        let beat_ms = ticks(held(s.beat_ms, 300, 3_000));
        let min_beat_ms = ticks(held(s.min_beat_ms, 200, beat_ms));
        let ring_ms = ticks(held(s.ring_ms, 300, 3_000));
        let perfect_ms = ticks(held(s.perfect_ms, 5, 300));
        let good_ms = ticks(held(s.good_ms, perfect_ms, 500));
        let speed_up = held(s.speed_up, 0, 50);
        let mut rng = Rng::new(part_seed(seed, "rhythm.circles", 0));
        let mut circles: Vec<Circle> = Vec::new();
        // the first beat is a beat in; circles come while the last one can still be settled before the play ends
        let beat = |at: i64| ticks((beat_ms - speed_up * at / 1_000).max(min_beat_ms));
        let mut at = beat_ms;
        let mut beats = vec![at + ring_ms - beat(at)];
        while at + ring_ms + good_ms < play_s * 1_000 {
            let (x, y) = place(&mut rng, &circles);
            circles.push(Circle { at, x, y });
            beats.push(at + ring_ms);
            at += beat(at);
        }
        Puzzle {
            seed,
            play_s,
            w: W,
            h: H,
            r: R,
            ring_ms,
            perfect_ms,
            good_ms,
            lives: held(s.lives, 1, 9),
            circles,
            beats,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            shown: 0,
            low: 0,
            points: 0,
            perfects: 0,
            goods: 0,
            misses: 0,
            combo: 0,
            best: 0,
            beat: 0,
            hat: 0,
            marks: Vec::new(),
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        while s.shown < p.circles.len() && p.circles[s.shown].at <= ms {
            s.shown += 1;
        }
        while s.beat < p.beats.len() && p.beats[s.beat] <= ms {
            s.beat += 1;
        }
        while s.hat + 1 < p.beats.len() && Rhythm::hat(p, s.hat) <= ms {
            s.hat += 1;
        }
        s.marks.retain(|m| ms - m.ms < MARK_MS);
        // the first circle left is past its Good window: missed
        while s.low < s.shown && ms > Rhythm::hit(p, s.low) + p.good_ms {
            let c = &p.circles[s.low];
            s.low += 1;
            if let Some(why) = Rhythm::settle(p, s, (c.x, c.y), MISS, ms) {
                return Some(why);
            }
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, ms: i64) -> Option<&'static str> {
        if value < 0 {
            return None;
        }
        let (x, y) = (value % 10_000, value / 10_000);
        // a tap off the field isn't on the board
        if x >= p.w || y >= p.h {
            return None;
        }
        // the first circle left, once its beat has come, takes a tap that lands inside it; any other tap is a miss
        let inside = p
            .circles
            .get(s.low)
            .filter(|c| s.low < s.shown && (c.x - x).pow(2) + (c.y - y).pow(2) <= p.r * p.r);
        let Some(c) = inside else {
            return Rhythm::settle(p, s, (x, y), MISS, ms);
        };
        let off = (ms - Rhythm::hit(p, s.low)).abs();
        let res = if off <= p.perfect_ms {
            PERFECT
        } else if off <= p.good_ms {
            GOOD
        } else {
            MISS
        };
        s.low += 1;
        Rhythm::settle(p, s, (c.x, c.y), res, ms)
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // the first circle left, at its perfect moment, in its middle
        let c = p.circles.get(s.low).filter(|_| s.low < s.shown)?;
        (ms >= Rhythm::hit(p, s.low)).then_some(c.x + c.y * 10_000)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({
            "points": s.points,
            "perfects": s.perfects,
            "goods": s.goods,
            "misses": s.misses,
            "best": s.best,
        })
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        p.w > 0
            && p.h > 0
            && p.r > 0
            && s.low <= s.shown
            && s.shown <= p.circles.len()
            && s.beat <= p.beats.len()
            && s.hat <= p.beats.len()
            && (0..=s.best).contains(&s.combo)
            && s.best <= p.circles.len() as i64
    }
}
