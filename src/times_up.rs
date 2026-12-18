//! Time's Up: a bar fills toward a line, steadily, and vanishes part way; tap when it would reach the
//! line. Each round's fill time is the seed's, and the bar hides sooner round after round. A tap
//! is off by its ms (early is negative); no tap by `miss_ms` past the line is a miss. A tap while
//! no bar is filling (between rounds) changes nothing.

use crate::arcade::{Arcade, TICK_MS, held, part_seed};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rounds: i64,
    /// A round's fill time, from the line's start to the line: between these (ms).
    pub fill_min_ms: i64,
    pub fill_max_ms: i64,
    /// How much of the fill shows, in %: in the first round, down to the last's.
    pub show_first: i64,
    pub show_last: i64,
    /// A round's wait before its bar starts.
    pub lead_ms: i64,
    /// No tap this long past the line: a miss.
    pub miss_ms: i64,
    /// After a round, before the next one's wait.
    pub next_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rounds: 8,
            fill_min_ms: 1_200,
            fill_max_ms: 2_600,
            show_first: 60,
            show_last: 30,
            lead_ms: 700,
            miss_ms: 800,
            next_ms: 1_000,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Round {
    /// From the bar's start to the line.
    pub fill_ms: i64,
    /// From the bar's start until it vanishes.
    pub show_ms: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Puzzle {
    pub seed: u64,
    pub rounds: Vec<Round>,
    pub lead_ms: i64,
    pub miss_ms: i64,
    pub next_ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The round being played (0 first); the rounds' count once all are played.
    pub round: usize,
    /// When this round's wait began (the play's ms).
    pub begun_ms: i64,
    /// Each round played: how far off the tap was (ms, early negative), or null for a miss.
    pub offs: Vec<Option<i64>>,
    /// When the round just played ended (its verdict shows until the next begins); null while one plays.
    pub done_ms: Option<i64>,
}

pub struct TimesUp;

impl TimesUp {
    /// The play's ms the current round's bar reaches the line.
    fn line_ms(p: &Puzzle, s: &State) -> i64 {
        s.begun_ms + p.lead_ms + p.rounds[s.round].fill_ms
    }
}

impl Arcade for TimesUp {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings) -> Puzzle {
        let count = held(s.rounds, 1, 30);
        let lo = held(s.fill_min_ms, 300, 10_000);
        let hi = held(s.fill_max_ms, lo, 10_000);
        let (first, last) = (held(s.show_first, 5, 95), held(s.show_last, 5, 95));
        let mut rng = Rng::new(part_seed(seed, "times_up.rounds", 0));
        let rounds = (0..count)
            .map(|r| {
                // whole ticks, so the line falls on a tick
                let fill_ms = rng.between(lo, hi) / TICK_MS * TICK_MS;
                let share = if count > 1 {
                    first + (last - first) * r / (count - 1)
                } else {
                    first
                };
                Round {
                    fill_ms,
                    show_ms: fill_ms * share / 100,
                }
            })
            .collect();
        Puzzle {
            seed,
            rounds,
            lead_ms: held(s.lead_ms, 0, 5_000),
            miss_ms: held(s.miss_ms, 100, 5_000),
            next_ms: held(s.next_ms, 0, 5_000),
        }
    }

    fn play_ms(p: &Puzzle) -> i64 {
        // every round played to its miss
        p.rounds
            .iter()
            .map(|r| p.lead_ms + r.fill_ms + p.miss_ms + p.next_ms)
            .sum::<i64>()
            + TICK_MS
    }

    fn start(_p: &Puzzle) -> State {
        State {
            round: 0,
            begun_ms: 0,
            offs: Vec::new(),
            done_ms: None,
        }
    }

    fn tick(p: &Puzzle, s: &mut State, ms: i64) -> Option<&'static str> {
        if let Some(done) = s.done_ms {
            if ms >= done + p.next_ms {
                if s.round >= p.rounds.len() {
                    return Some("done");
                }
                s.done_ms = None;
                s.begun_ms = ms;
            }
            return None;
        }
        if ms > TimesUp::line_ms(p, s) + p.miss_ms {
            s.offs.push(None);
            s.round += 1;
            s.done_ms = Some(ms);
        }
        None
    }

    fn input(p: &Puzzle, s: &mut State, _value: i64, ms: i64) -> Option<&'static str> {
        if s.done_ms.is_some() || ms < s.begun_ms + p.lead_ms {
            return None;
        }
        s.offs.push(Some(ms - TimesUp::line_ms(p, s)));
        s.round += 1;
        s.done_ms = Some(ms);
        None
    }

    fn bot(p: &Puzzle, s: &State, ms: i64) -> Option<i64> {
        // tap as the bar reaches the line
        (s.done_ms.is_none() && ms >= TimesUp::line_ms(p, s)).then_some(0)
    }

    fn facts(_p: &Puzzle, s: &State) -> Value {
        json!({"offs": s.offs, "rounds": s.offs.len()})
    }

    fn fits(p: &Puzzle, s: &State) -> bool {
        !p.rounds.is_empty()
            && s.round <= p.rounds.len()
            && (s.round < p.rounds.len() || s.done_ms.is_some())
    }
}
