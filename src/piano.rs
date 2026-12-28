//! Piano, as Piano Tiles plays it: a song made into tiles. Each note of the song is a tile in one of
//! four lanes, placed in time with the song (a note's length is the rows it takes: a long note is a long
//! tile, a short one a tile and the rows of its rest), and the tiles scroll down at the song's tempo, so
//! tapping each tile as it comes plays the melody in its rhythm. Tiles are tapped in order: a tap on a
//! tile already tapped, or on one after the next, does nothing; a tap on the empty board, or a tile
//! slipping past the bottom, ends it. The first tile waits on the bottom row and the board moves from
//! its tap on, as in Piano Tiles. The song plays again, a little faster each time.
//! Endless (`endless`): no minute, the tempo climbs each time up to `ENDLESS_TOP` and the play goes on
//! until a miss (or `ENDLESS_S`, which nobody reaches).
//! A caller may give its own song (`Settings::song`): notes that ask for two tiles at once too, both to be tapped.
//! The field is 1,000 × 1,600 units (four rows high); the input is a tap's place, `x + y * 10_000` in
//! units (y down), judged where the rows are at the tap's clock. The state keeps only the rows still in
//! play, so a frame stays as small at the thousandth row as at the first.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const W: i64 = 1_000;
const H: i64 = 1_600;
const LANES: usize = 4;
/// A row's height: four rows fill the field.
const ROW_H: i64 = H / 4;
/// A note this many rows long or more is a long tile; a shorter one a one-row tile and rests.
const LONG: u8 = 3;
/// The longest tile, in rows (a longer note rests after it).
const LONGEST: u8 = 6;
/// Endless: the play's bound (s) and the top tempo (% of the song's).
pub const ENDLESS_S: i64 = 600;
pub const ENDLESS_TOP: i64 = 260;

/// A song: its tempo (rows a minute at 100%) and its notes, each a MIDI pitch and its length in rows.
struct Song {
    rows_a_minute: i64,
    notes: &'static [(u8, u8)],
}

/// A caller's own song: its tempo and its notes, each a MIDI pitch, its length in rows and its tiles (1, or 2 at once).
#[derive(Deserialize)]
pub struct Given {
    pub rows_a_minute: i64,
    pub notes: Vec<(u8, u8, u8)>,
}
/// The most notes and rows a given song may have.
const MOST_NOTES: usize = 2_000;
const MOST_REST: u8 = 32;
/// `song` of a play on a given song.
pub const GIVEN: u8 = 255;

/// The songs, all old enough to be free to play. A row is the song's shortest note.
#[rustfmt::skip]
const SONGS: [Song; 5] = [
    // Ode to Joy (Beethoven), a row a quarter note
    Song {
        rows_a_minute: 120,
        notes: &[
            (64, 1), (64, 1), (65, 1), (67, 1), (67, 1), (65, 1), (64, 1), (62, 1),
            (60, 1), (60, 1), (62, 1), (64, 1), (64, 1), (62, 1), (62, 2),
            (64, 1), (64, 1), (65, 1), (67, 1), (67, 1), (65, 1), (64, 1), (62, 1),
            (60, 1), (60, 1), (62, 1), (64, 1), (62, 1), (60, 1), (60, 2),
            (62, 1), (62, 1), (64, 1), (60, 1), (62, 1), (64, 1), (65, 1), (64, 1),
            (60, 1), (62, 1), (64, 1), (65, 1), (64, 1), (62, 1), (60, 1), (62, 1), (55, 2),
            (64, 1), (64, 1), (65, 1), (67, 1), (67, 1), (65, 1), (64, 1), (62, 1),
            (60, 1), (60, 1), (62, 1), (64, 1), (62, 1), (60, 1), (60, 2),
        ],
    },
    // Twinkle, Twinkle, Little Star, a row a quarter note
    Song {
        rows_a_minute: 110,
        notes: &[
            (60, 1), (60, 1), (67, 1), (67, 1), (69, 1), (69, 1), (67, 2),
            (65, 1), (65, 1), (64, 1), (64, 1), (62, 1), (62, 1), (60, 2),
            (67, 1), (67, 1), (65, 1), (65, 1), (64, 1), (64, 1), (62, 2),
            (67, 1), (67, 1), (65, 1), (65, 1), (64, 1), (64, 1), (62, 2),
            (60, 1), (60, 1), (67, 1), (67, 1), (69, 1), (69, 1), (67, 2),
            (65, 1), (65, 1), (64, 1), (64, 1), (62, 1), (62, 1), (60, 2),
        ],
    },
    // Jingle Bells, its chorus, a row a quarter note
    Song {
        rows_a_minute: 140,
        notes: &[
            (64, 1), (64, 1), (64, 2), (64, 1), (64, 1), (64, 2),
            (64, 1), (67, 1), (60, 1), (62, 1), (64, 4),
            (65, 1), (65, 1), (65, 1), (65, 1), (65, 1), (64, 1), (64, 1), (64, 1),
            (64, 1), (62, 1), (62, 1), (64, 1), (62, 2), (67, 2),
            (64, 1), (64, 1), (64, 2), (64, 1), (64, 1), (64, 2),
            (64, 1), (67, 1), (60, 1), (62, 1), (64, 4),
            (65, 1), (65, 1), (65, 1), (65, 1), (65, 1), (64, 1), (64, 1), (64, 1),
            (67, 1), (67, 1), (65, 1), (62, 1), (60, 4),
        ],
    },
    // Für Elise (Beethoven), its opening, a row a sixteenth note
    Song {
        rows_a_minute: 180,
        notes: &[
            (76, 1), (75, 1), (76, 1), (75, 1), (76, 1), (71, 1), (74, 1), (72, 1), (69, 3),
            (60, 1), (64, 1), (69, 1), (71, 3), (64, 1), (68, 1), (71, 1), (72, 3),
            (64, 1), (76, 1), (75, 1), (76, 1), (75, 1), (76, 1), (71, 1), (74, 1), (72, 1), (69, 3),
            (60, 1), (64, 1), (69, 1), (71, 3), (64, 1), (72, 1), (71, 1), (69, 3),
        ],
    },
    // Minuet in G (Petzold), a row an eighth note
    Song {
        rows_a_minute: 200,
        notes: &[
            (74, 2), (67, 1), (69, 1), (71, 1), (72, 1), (74, 2), (67, 2), (67, 2),
            (76, 2), (72, 1), (74, 1), (76, 1), (78, 1), (79, 2), (67, 2), (67, 2),
            (72, 2), (74, 1), (72, 1), (71, 1), (69, 1), (71, 2), (72, 1), (71, 1), (69, 1), (67, 1),
            (66, 2), (67, 1), (69, 1), (71, 1), (67, 1), (69, 6),
        ],
    },
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play_s: i64,
    /// The tempo the song starts at, what each time it plays again adds (% of that time's), and the
    /// most, all in % of the song's own tempo.
    pub tempo: i64,
    pub tempo_up: i64,
    pub max_tempo: i64,
    /// Endless: `play_s` and `max_tempo` give way to `ENDLESS_S` and `ENDLESS_TOP`.
    pub endless: bool,
    /// The song to play; none: one of ours, by the seed.
    pub song: Option<Given>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_s: 60,
            tempo: 100,
            tempo_up: 12,
            max_tempo: 200,
            endless: false,
            song: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub play_s: i64,
    pub endless: bool,
    /// The song played (its number), and its rows each time it plays.
    pub song: u8,
    pub loop_rows: i64,
    /// The scroll's speed each time the song plays, in units a second (the last one holds on).
    pub speeds: Vec<i64>,
    /// The field's size and a row's height, in units.
    pub w: i64,
    pub h: i64,
    pub row_h: i64,
    /// Each row, the first first: the lane bit of the tile that starts there (0: none, a rest or a long
    /// tile going on), the rows that tile takes (1, more for a long tile, 0 where none starts) and its
    /// note's MIDI pitch (0 where none starts).
    pub rows: Vec<u8>,
    pub lens: Vec<u8>,
    pub pitch: Vec<u8>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// How far the rows have scrolled, in thousandths of a unit: row `n`'s top is
    /// `h - row_h - n * row_h` units down at the start (row 0 the bottom row), and `pos` more now.
    pub pos: i64,
    /// The tiles tapped in the rows from `low` on (`ahead[0]` is row `low`'s; a bit for each lane):
    /// the rows below are all tapped, the rows past its end none yet.
    pub ahead: Vec<u8>,
    /// The first row with a tile left to tap.
    pub low: usize,
    pub tiles: i64,
    /// The row of the tile tapped last (its note is the one to play), -1 before any.
    pub last: i64,
    /// The tap that found no tile (its input).
    pub wrong: Option<i64>,
}

pub struct Piano;

impl Piano {
    /// Row `n`'s top, in thousandths of a unit.
    fn top(p: &Puzzle, s: &State, n: usize) -> i64 {
        (p.h - p.row_h - n as i64 * p.row_h) * 1_000 + s.pos
    }

    /// The tiles tapped in row `n` (every row below `low` is done).
    fn tapped(p: &Puzzle, s: &State, n: usize) -> u8 {
        if n < s.low {
            p.rows[n]
        } else {
            s.ahead.get(n - s.low).copied().unwrap_or(0)
        }
    }

    /// `low` moved past the rows with nothing left to tap (the rests too).
    fn settle(p: &Puzzle, s: &mut State) {
        while s.low < p.rows.len() && Piano::tapped(p, s, s.low) == p.rows[s.low] {
            if !s.ahead.is_empty() {
                s.ahead.remove(0);
            }
            s.low += 1;
        }
    }

    /// The row where the tile covering row `n` in lane bit `bit` starts, if one does.
    fn tile_at(p: &Puzzle, n: usize, bit: u8) -> Option<usize> {
        (n.saturating_sub(LONGEST as usize - 1)..=n)
            .rev()
            .find(|&m| p.rows[m] & bit != 0 && m + p.lens[m] as usize > n)
    }
}

/// The rows a song makes: a tile where each note starts, in a lane other than the last tile's; a long
/// tile for a long note, a one-row tile and rests for a shorter one.
struct Rows {
    rows: Vec<u8>,
    lens: Vec<u8>,
    pitch: Vec<u8>,
    lane: usize,
}

impl Rows {
    fn lay(&mut self, notes: &[(u8, u8, u8)], rng: &mut Rng) {
        for &(note, len, tiles) in notes {
            self.lane = (self.lane + 1 + rng.below(LANES - 1)) % LANES;
            let mut lanes = 1 << self.lane;
            if tiles > 1 {
                lanes |= 1 << ((self.lane + 1 + rng.below(LANES - 1)) % LANES);
            }
            self.rows.push(lanes);
            self.lens
                .push(if len >= LONG { len.min(LONGEST) } else { 1 });
            self.pitch.push(note);
            for _ in 1..len {
                self.rows.push(0);
                self.lens.push(0);
                self.pitch.push(0);
            }
        }
    }
}

impl Arcade for Piano {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let mut rng = Rng::new(part_seed(seed, "piano.rows", 0));
        let (number, rows_a_minute, notes) = match &s.song {
            Some(song) if !song.notes.is_empty() => (
                GIVEN,
                held(song.rows_a_minute, 30, 1_200),
                song.notes
                    .iter()
                    .take(MOST_NOTES)
                    .map(|&(note, len, tiles)| (note, len.clamp(1, MOST_REST), tiles))
                    .collect(),
            ),
            _ => {
                let number = rng.below(SONGS.len());
                let song = &SONGS[number];
                let notes: Vec<_> = song.notes.iter().map(|&(note, len)| (note, len, 1)).collect();
                (number as u8, song.rows_a_minute, notes)
            }
        };
        let (play_s, top) = if s.endless {
            (ENDLESS_S, ENDLESS_TOP)
        } else {
            (held(s.play_s, 10, 300), held(s.max_tempo, 50, 300))
        };
        let mut pct = held(s.tempo, 50, top);
        let tempo_up = held(s.tempo_up, 0, 50);
        let loop_rows: i64 = notes.iter().map(|&(_, len, _)| i64::from(len)).sum();
        // the song again and again, each time faster, until the play's time is filled; then once more,
        // for the rows above the field at the end
        let mut laid = Rows {
            rows: Vec::new(),
            lens: Vec::new(),
            pitch: Vec::new(),
            lane: rng.below(LANES),
        };
        let mut speeds = Vec::new();
        let mut ms = 0;
        while ms < play_s * 1_000 {
            let speed = (rows_a_minute * ROW_H * pct / 100 / 60).max(1);
            speeds.push(speed);
            laid.lay(&notes, &mut rng);
            ms += loop_rows * ROW_H * 1_000 / speed;
            pct = (pct + pct * tempo_up / 100).min(top);
        }
        laid.lay(&notes, &mut rng);
        Puzzle {
            seed,
            play_s,
            endless: s.endless,
            song: number,
            loop_rows,
            speeds,
            w: W,
            h: H,
            row_h: ROW_H,
            rows: laid.rows,
            lens: laid.lens,
            pitch: laid.pitch,
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        p.play_s * 1_000
    }

    fn start(_p: &Puzzle) -> State {
        State {
            pos: 0,
            ahead: Vec::new(),
            low: 0,
            tiles: 0,
            last: -1,
            wrong: None,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, _ms: i64) -> Option<&'static str> {
        // the board waits for the first tile's tap
        if s.tiles == 0 {
            return None;
        }
        // the speed of the time the song is playing now (by the rows scrolled), the last one after
        let time = (s.pos / (p.row_h * 1_000) / p.loop_rows) as usize;
        let speed = p.speeds.get(time).or(p.speeds.last()).copied().unwrap_or(1);
        s.pos += speed * TICK_MS;
        // the next tile has gone off the bottom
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
        let bit = 1u8 << (x * LANES as i64 / p.w);
        let Some(start) = usize::try_from(n)
            .ok()
            .filter(|&n| n < p.rows.len())
            .and_then(|n| Piano::tile_at(p, n, bit))
        else {
            s.wrong = Some(value);
            return Some("wrong");
        };
        // only the next tile counts; one tapped already, or one further on, is let be
        if start != s.low || Piano::tapped(p, s, start) & bit != 0 {
            return None;
        }
        if s.ahead.is_empty() {
            s.ahead.push(0);
        }
        s.ahead[0] |= bit;
        s.tiles += 1;
        s.last = start as i64;
        Piano::settle(p, s);
        None
    }

    fn bot(p: &Puzzle, s: &State, _ms: i64) -> Option<i64> {
        // the next tile, tapped in its first row's middle once that is below the field's middle
        let left = *p.rows.get(s.low)? & !Piano::tapped(p, s, s.low);
        if left == 0 {
            return None;
        }
        let middle = Piano::top(p, s, s.low) + p.row_h * 500;
        if middle < p.h * 500 {
            return None;
        }
        let lane = i64::from(left.trailing_zeros());
        let (x, y) = (
            lane * p.w / LANES as i64 + p.w / LANES as i64 / 2,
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
            && p.loop_rows > 0
            && !p.speeds.is_empty()
            && p.lens.len() == p.rows.len()
            && p.pitch.len() == p.rows.len()
            && s.pos >= 0
            && s.low <= p.rows.len()
            && s.ahead.len() <= p.rows.len() - s.low
            && s.ahead
                .iter()
                .zip(&p.rows[s.low..])
                .all(|(hit, row)| hit & !row == 0)
            && s.last < p.rows.len() as i64
    }
}
