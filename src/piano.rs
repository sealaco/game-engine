//! Piano: tiles scroll down four lanes, row by row, faster and faster. Tap each tile before it leaves
//! the bottom; a row may hold two tiles, both to be tapped. A tap on empty board, or a tile slipping
//! past the bottom, ends it. The field is 1,000 × 1,600 units (four rows high); the input is a tap's
//! place, `x + y * 10_000` in units (y down), judged where the rows are at the tap's clock.
//! The rows, from the seed, are each a mask of the lanes that hold a tile (bit 0 the left lane).
//! Endless (`endless`): no minute, the rows speed up to `ENDLESS_TOP` and the play goes on until a
//! miss (or `ENDLESS_S`, which nobody reaches). The state keeps only the rows still in play, so a
//! frame stays as small at the hundredth row as at the first.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const W: i64 = 1_000;
const H: i64 = 1_600;
const LANES: i64 = 4;
/// A row's height: four rows fill the field.
const ROW_H: i64 = H / 4;
/// Row 0's top at the start: two rows above the bottom.
const START_Y: i64 = H - 2 * ROW_H;
/// The first rows hold one tile each.
const SINGLES: usize = 3;
/// Endless: the play's bound (s) and the top speed the rows climb to (units a second).
pub const ENDLESS_S: i64 = 600;
pub const ENDLESS_TOP: i64 = 4_000;

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The rows' speed at the start, in units a second, and what each second adds.
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The share (%) of rows with two tiles.
    pub double: i64,
    /// Endless: `play_s` and `max_speed` give way to `ENDLESS_S` and `ENDLESS_TOP`.
    pub endless: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            speed: 600,
            speed_up: 20,
            max_speed: 1_800,
            double: 20,
            endless: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub speed: i64,
    pub speed_up: i64,
    pub max_speed: i64,
    /// The field's size and a row's height, in units.
    pub w: i64,
    pub h: i64,
    pub row_h: i64,
    /// Each row's tiles, the first row first: a bit for each lane that holds one.
    pub rows: Vec<u8>,
    #[serde(default)]
    pub endless: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// How far the rows have scrolled, in thousandths of a unit: row `n`'s top is
    /// `h - 2 * row_h - n * row_h` units down at the start, and `pos` more now.
    pub pos: i64,
    /// The tiles tapped in the rows from `low` on (`ahead[0]` is row `low`'s; a bit for each lane):
    /// the rows below are all tapped, the rows past its end none yet.
    pub ahead: Vec<u8>,
    /// The first row with a tile left to tap.
    pub low: usize,
    pub tiles: i64,
    /// The tap that found no tile (its input).
    pub wrong: Option<i64>,
}

pub struct Piano;

impl Piano {
    /// Row `n`'s top, in thousandths of a unit.
    fn top(p: &Puzzle, s: &State, n: usize) -> i64 {
        (p.h - 2 * p.row_h - n as i64 * p.row_h) * 1_000 + s.pos
    }

    /// The tiles tapped in row `n` (none below `low`'s are left).
    fn tapped(p: &Puzzle, s: &State, n: usize) -> u8 {
        if n < s.low {
            p.rows[n]
        } else {
            s.ahead.get(n - s.low).copied().unwrap_or(0)
        }
    }

    /// `low` moved past the rows with no tile left.
    fn settle(p: &Puzzle, s: &mut State) {
        let done = s
            .ahead
            .iter()
            .zip(&p.rows[s.low..])
            .take_while(|(hit, row)| hit == row)
            .count();
        s.ahead.drain(..done);
        s.low += done;
    }
}

impl Arcade for Piano {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let speed = held(s.speed, 100, 3_000);
        let speed_up = held(s.speed_up, 0, 200);
        let (play_s, max_speed) = if s.endless {
            (ENDLESS_S, ENDLESS_TOP.max(speed))
        } else {
            (held(s.play_s, 10, 300), held(s.max_speed, speed, 3_000))
        };
        let double = held(s.double, 0, 100);
        // rows enough for the whole play at the fastest, and the field above; endless: as far as the
        // rows go climbing to the top speed and holding it to the end
        let need = if s.endless {
            let climb = if speed_up > 0 {
                ((max_speed - speed) / speed_up).min(play_s)
            } else {
                play_s
            };
            let far = speed * climb + speed_up * climb * climb / 2 + max_speed * (play_s - climb);
            (START_Y + far) / ROW_H + 8
        } else {
            (START_Y + max_speed * play_s) / ROW_H + 8
        };
        let mut rng = Rng::new(part_seed(seed, "piano.rows", 0));
        let mut rows: Vec<u8> = Vec::new();
        let mut two = false;
        for i in 0..need as usize {
            let lane = rng.below(LANES as usize);
            let mut mask = 1u8 << lane;
            // a double row never follows another: four taps at once is too much
            two = i >= SINGLES && !two && (rng.below(100) as i64) < double;
            if two {
                let other = (lane + 1 + rng.below(LANES as usize - 1)) % LANES as usize;
                mask |= 1u8 << other;
            }
            rows.push(mask);
        }
        Puzzle {
            seed,
            play_s,
            speed,
            speed_up,
            max_speed,
            w: W,
            h: H,
            row_h: ROW_H,
            rows,
            endless: s.endless,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(p: &Puzzle) -> State {
        State {
            pos: 0,
            ahead: Vec::new(),
            low: 0,
            tiles: 0,
            wrong: None,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        let speed = (p.speed + p.speed_up * ms / 1_000).min(p.max_speed);
        s.pos += speed * TICK_MS;
        // the lowest tile left has gone off the bottom
        (s.low < p.rows.len() && Piano::top(p, s, s.low) >= p.h * 1_000).then_some("slip")
    }

    fn input(p: &Puzzle, s: &mut State, value: i64, _ms: i64) -> Option<&'static str> {
        if value < 0 {
            return None;
        }
        let (x, y) = (value % 10_000, value / 10_000);
        // a tap off the field isn't on the board
        if x >= p.w || y > p.h {
            return None;
        }
        // the row under the tap: its top at or above the tap, its bottom below it
        let row = p.row_h * 1_000;
        let n = (Piano::top(p, s, 0) - y * 1_000 + row - 1).div_euclid(row);
        let bit = 1u8 << (x * LANES / p.w);
        let tile = usize::try_from(n).ok().filter(|&i| {
            i < p.rows.len() && p.rows[i] & bit != 0 && Piano::tapped(p, s, i) & bit == 0
        });
        let Some(i) = tile else {
            s.wrong = Some(value);
            return Some("wrong");
        };
        let at = i - s.low;
        if s.ahead.len() <= at {
            s.ahead.resize(at + 1, 0);
        }
        s.ahead[at] |= bit;
        s.tiles += 1;
        Piano::settle(p, s);
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // the lowest tile left, tapped in its middle once that is below the field's middle
        let left = *p.rows.get(s.low)? & !Piano::tapped(p, s, s.low);
        if left == 0 {
            return None;
        }
        let middle = Piano::top(p, s, s.low) + p.row_h * 500;
        if middle < p.h * 500 {
            return None;
        }
        let lane = left.trailing_zeros() as i64;
        let (x, y) = (
            lane * p.w / LANES + p.w / LANES / 2,
            (middle / 1_000).min(p.h),
        );
        Some(x + y * 10_000)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"tiles": s.tiles})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        p.w > 0
            && p.row_h > 0
            && s.pos >= 0
            && s.low <= p.rows.len()
            && s.ahead.len() <= p.rows.len() - s.low
            && s.ahead
                .iter()
                .zip(&p.rows[s.low..])
                .all(|(hit, row)| hit & !row == 0)
    }
}
