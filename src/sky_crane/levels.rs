//! Sky Crane's levels: each a tower of `goal` floors to build with at most `drops` blocks, the same everywhere. `blocks` are the
//! kinds in their order, over and over (`n` plain, `w` wide, `t` thin, `h` heavy, `g` golden); `swing` is the rope's ms for a swing at
//! first, how much less with each floor and its least; `uneven` is how much quicker (%) it goes on the right than on the left;
//! `wind` pushes a falling block (thousandths of a unit a tick, below 0 to the left); `gold` is how near (units) to the top's middle a golden floor must land; `base` is
//! where the base's middle is (units off the middle) and how wide it is; `start` are floors already built, each one's middle (units)
//! off the base's. `stars` are the most blocks used for three stars and for two; the tests' bot builds every level with
//! `goal - start.len()` blocks, and `the_numbers` (ignored) shows how a player who lets go a moment early or late fares.

use super::{Bird, Puzzle, FLOOR};

pub struct Level {
    pub goal: i64,
    pub drops: i64,
    pub stars: [i64; 2],
    pub blocks: &'static str,
    pub swing: [i64; 3],
    pub uneven: i64,
    pub wind: i64,
    pub gold: i64,
    pub base: [i64; 2],
    pub start: &'static [i64],
    pub bird: Option<Bird>,
}

impl Level {
    /// Level `n`'s puzzle (the seed is only kept).
    pub fn puzzle(&self, n: i64, seed: u64, play_s: i64) -> Puzzle {
        let [swing_ms, quicker_ms, min_swing_ms] = self.swing;
        Puzzle {
            seed,
            play_s,
            perfect: 16,
            streak: 5,
            swing_ms,
            quicker_ms,
            min_swing_ms,
            level: n,
            goal: self.goal,
            drops: self.drops,
            stars: Some(self.stars),
            blocks: self.blocks.into(),
            gold: self.gold,
            uneven: self.uneven,
            wind: self.wind,
            base_x: self.base[0] * 1_000,
            base_w: self.base[1] * 1_000,
            start: self.start.iter().map(|off| off * 1_000).collect(),
            bird: self.bird.clone(),
            ..Puzzle::default()
        }
    }
}

const PLAIN: Level = Level {
    goal: 0,
    drops: 0,
    stars: [0, 0],
    blocks: "n",
    swing: [2_900, 24, 1_050],
    uneven: 0,
    wind: 0,
    gold: 0,
    base: [0, FLOOR / 1_000],
    start: &[],
    bird: None,
};

pub const ALL: [Level; 50] = [
    // 1 to 3: plain, slow
    Level { goal: 5, drops: 11, stars: [7, 9], swing: [3_400, 0, 3_400], ..PLAIN },
    Level { goal: 7, drops: 13, stars: [9, 11], swing: [3_200, 0, 3_200], ..PLAIN },
    Level { goal: 9, drops: 15, stars: [11, 13], swing: [3_000, 10, 2_600], ..PLAIN },
    // 4 to 6: wide and thin blocks
    Level { goal: 8, drops: 14, stars: [10, 12], blocks: "nwnnwn", swing: [3_000, 10, 2_600], ..PLAIN },
    Level { goal: 10, drops: 16, stars: [12, 14], blocks: "nntnwn", swing: [2_800, 10, 2_400], ..PLAIN },
    Level { goal: 12, drops: 18, stars: [14, 16], blocks: "twntwn", swing: [2_600, 12, 2_000], ..PLAIN },
    // 7 to 9: a faster, an uneven swing
    Level { goal: 10, drops: 14, stars: [11, 13], swing: [2_000, 25, 1_300], ..PLAIN },
    Level { goal: 11, drops: 15, stars: [12, 14], swing: [2_100, 20, 1_400], uneven: 50, ..PLAIN },
    Level { goal: 14, drops: 18, stars: [15, 17], blocks: "nwtn", swing: [1_900, 22, 1_250], uneven: 40, ..PLAIN },
    // 10 to 12: wind
    Level { goal: 8, drops: 12, stars: [9, 11], swing: [2_600, 15, 2_000], wind: 300, ..PLAIN },
    Level { goal: 10, drops: 14, stars: [11, 13], swing: [2_400, 18, 1_800], wind: -700, ..PLAIN },
    Level { goal: 13, drops: 17, stars: [14, 16], blocks: "nwtn", swing: [2_100, 20, 1_500], wind: 600, ..PLAIN },
    // 13 to 15: a narrow or off-centre base, floors already built
    Level { goal: 8, drops: 12, stars: [9, 11], base: [0, 110], swing: [2_600, 15, 2_000], ..PLAIN },
    Level { goal: 12, drops: 13, stars: [10, 12], base: [110, 150], start: &[25, 55, 90], swing: [2_600, 15, 2_000], ..PLAIN },
    Level { goal: 14, drops: 15, stars: [12, 14], blocks: "ntn", base: [-90, 160], start: &[-30, -70, -110], swing: [2_200, 20, 1_600], wind: 500, ..PLAIN },
    // 16 to 18: heavy blocks
    Level { goal: 9, drops: 13, stars: [10, 12], blocks: "nnh", swing: [2_400, 20, 1_700], ..PLAIN },
    Level { goal: 12, drops: 16, stars: [13, 15], blocks: "nhnh", swing: [2_200, 20, 1_500], ..PLAIN },
    Level { goal: 14, drops: 18, stars: [15, 17], blocks: "hnht", swing: [2_000, 22, 1_400], wind: -500, ..PLAIN },
    // 19 to 21: golden floors
    Level { goal: 10, drops: 15, stars: [12, 14], blocks: "nnnnng", gold: 36, swing: [2_400, 15, 1_800], ..PLAIN },
    Level { goal: 12, drops: 17, stars: [14, 16], blocks: "nngnnn", gold: 30, swing: [2_200, 20, 1_500], ..PLAIN },
    Level { goal: 14, drops: 19, stars: [16, 18], blocks: "gthnnn", gold: 28, swing: [2_000, 22, 1_400], ..PLAIN },
    // 22 to 24: a bird
    Level { goal: 8, drops: 13, stars: [10, 12], swing: [2_600, 15, 2_000], bird: Some(Bird { speed: 1_500, gap_ms: 2_500, phase_ms: 0 }), ..PLAIN },
    Level { goal: 12, drops: 17, stars: [14, 16], swing: [2_300, 18, 1_600], bird: Some(Bird { speed: -2_600, gap_ms: 1_200, phase_ms: 900 }), ..PLAIN },
    Level { goal: 14, drops: 19, stars: [16, 18], blocks: "nnngnn", gold: 32, swing: [2_200, 20, 1_500], wind: 400, bird: Some(Bird { speed: 2_200, gap_ms: 1_000, phase_ms: 400 }), ..PLAIN },
    // 25 to 30: all of it, hard
    Level { goal: 18, drops: 24, stars: [20, 22], blocks: "ntwnt", swing: [1_700, 22, 1_100], uneven: 30, wind: 600, ..PLAIN },
    Level { goal: 18, drops: 24, stars: [20, 22], blocks: "nhn", swing: [1_800, 20, 1_150], uneven: 30, wind: -600, bird: Some(Bird { speed: -3_000, gap_ms: 800, phase_ms: 0 }), ..PLAIN },
    Level { goal: 20, drops: 24, stars: [20, 22], blocks: "hntngh", gold: 26, base: [80, 140], start: &[20, 50], swing: [1_900, 20, 1_200], ..PLAIN },
    Level { goal: 22, drops: 29, stars: [24, 26], blocks: "nhtngn", gold: 28, swing: [1_800, 20, 1_150], wind: 500, bird: Some(Bird { speed: 3_200, gap_ms: 900, phase_ms: 300 }), ..PLAIN },
    Level { goal: 24, drops: 28, stars: [23, 25], blocks: "thgwn", gold: 28, base: [-70, 130], start: &[-20, -50, -90], swing: [1_800, 20, 1_150], uneven: 30, wind: -500, bird: Some(Bird { speed: -3_400, gap_ms: 800, phase_ms: 0 }), ..PLAIN },
    Level { goal: 30, drops: 34, stars: [28, 30], blocks: "gthntwhn", gold: 24, base: [60, 120], start: &[30, 70, 100], swing: [1_600, 20, 1_050], uneven: 35, wind: 600, bird: Some(Bird { speed: 3_600, gap_ms: 600, phase_ms: 200 }), ..PLAIN },
    // 31 to 50: the same things in new mixes, from the first hard ones on with a breath now and then (a wide block, a slow rope, no weather)
    // 31 to 33: narrow bases, thin blocks and a golden floor on a leaning start
    Level { goal: 16, drops: 22, stars: [18, 20], blocks: "wwnw", swing: [2_200, 20, 1_500], wind: 300, ..PLAIN },
    Level { goal: 14, drops: 20, stars: [16, 18], blocks: "ntnt", base: [0, 110], swing: [2_000, 22, 1_300], ..PLAIN },
    Level { goal: 16, drops: 19, stars: [15, 17], blocks: "ngnn", gold: 30, start: &[20, 40, 60], swing: [2_000, 20, 1_300], ..PLAIN },
    // 34 to 36: a gale, heavy and wide blocks together, a bird in a thin gap
    Level { goal: 18, drops: 24, stars: [20, 22], blocks: "nwn", wind: 900, swing: [2_000, 20, 1_300], ..PLAIN },
    Level { goal: 16, drops: 22, stars: [18, 20], blocks: "hwhn", wind: -400, swing: [1_900, 20, 1_200], ..PLAIN },
    Level { goal: 16, drops: 22, stars: [18, 20], blocks: "nnt", swing: [1_900, 20, 1_250], bird: Some(Bird { speed: 2_400, gap_ms: 700, phase_ms: 0 }), ..PLAIN },
    // 37: a breath, tall and slow
    Level { goal: 20, drops: 26, stars: [22, 24], blocks: "nwwn", swing: [2_300, 15, 1_600], ..PLAIN },
    // 38 to 40: an uneven rope on an off-centre start, gold in a gale, heavy blocks under a bird
    Level { goal: 18, drops: 22, stars: [18, 20], blocks: "ntw", base: [-100, 140], start: &[-20, -50], swing: [1_800, 20, 1_150], uneven: 60, ..PLAIN },
    Level { goal: 18, drops: 24, stars: [20, 22], blocks: "nngnnw", gold: 26, wind: -800, swing: [1_800, 20, 1_150], ..PLAIN },
    Level { goal: 18, drops: 25, stars: [20, 22], blocks: "hhnh", wind: 300, swing: [1_800, 20, 1_150], bird: Some(Bird { speed: -2_800, gap_ms: 700, phase_ms: 500 }), ..PLAIN },
    // 41: a breath, the tallest tower on a slow rope
    Level { goal: 24, drops: 30, stars: [26, 28], blocks: "wnwn", swing: [2_400, 12, 1_900], ..PLAIN },
    // 42 to 44: a needle of a base, a golden spire in the wind, a crowded sky
    Level { goal: 16, drops: 22, stars: [18, 20], blocks: "tnt", base: [0, 100], uneven: 30, swing: [1_900, 20, 1_250], ..PLAIN },
    Level { goal: 22, drops: 29, stars: [24, 26], blocks: "gnwnnt", gold: 30, wind: 300, swing: [1_700, 20, 1_100], ..PLAIN },
    Level { goal: 22, drops: 29, stars: [24, 26], blocks: "ntwh", uneven: 40, wind: 400, swing: [1_700, 20, 1_100], bird: Some(Bird { speed: 3_200, gap_ms: 600, phase_ms: 100 }), ..PLAIN },
    // 45: a breath, a wide base with floors already up
    Level { goal: 18, drops: 22, stars: [18, 20], blocks: "nnwn", base: [60, 160], start: &[10, 30], swing: [2_100, 18, 1_500], ..PLAIN },
    // 46 to 48: gold and heavy under a lopsided rope, a storm with a bird, a leaning start with all the kinds
    Level { goal: 24, drops: 31, stars: [26, 28], blocks: "hgnhnn", gold: 32, uneven: 30, wind: -400, swing: [1_650, 20, 1_050], ..PLAIN },
    Level { goal: 24, drops: 31, stars: [26, 28], blocks: "nhtn", uneven: 30, wind: 800, swing: [1_650, 20, 1_050], bird: Some(Bird { speed: -3_600, gap_ms: 500, phase_ms: 300 }), ..PLAIN },
    Level { goal: 26, drops: 29, stars: [24, 26], blocks: "tgnhwn", gold: 26, base: [-110, 120], start: &[-30, -60, -100, -130], uneven: 30, wind: 500, swing: [1_600, 18, 1_000], ..PLAIN },
    // 49 and 50: everything, as high as it goes
    Level { goal: 30, drops: 34, stars: [29, 31], blocks: "gnhnwtnh", gold: 30, base: [70, 120], start: &[30, 70, 110], uneven: 35, wind: -400, swing: [1_600, 20, 1_050], bird: Some(Bird { speed: 3_600, gap_ms: 600, phase_ms: 0 }), ..PLAIN },
    Level { goal: 36, drops: 41, stars: [36, 38], blocks: "hgtnwhtn", gold: 24, base: [-60, 130], start: &[-30, -50], uneven: 40, wind: 700, swing: [1_500, 20, 1_000], bird: Some(Bird { speed: -3_800, gap_ms: 500, phase_ms: 200 }), ..PLAIN },
];
