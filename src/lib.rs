//! The games' rules, written once: pure functions, no clock, no network, no screen. Every caller
//! (the app through WebAssembly, later the server through Python) uses one JSON call:
//! `{"fn": "tube_sort.level", "args": {...}}` → `{"ok": ...}` or `{"error": "..."}`.

#[cfg(feature = "promo")]
pub mod a_day_as;
#[cfg(feature = "android")]
mod android;
#[cfg(feature = "arcade")]
pub mod arcade;
#[cfg(feature = "promo")]
pub mod anagram_rush;
pub mod arith;
pub mod arrow_escape;
#[cfg(feature = "promo")]
pub mod bac_sprint;
#[cfg(feature = "promo")]
pub mod ballpark;
#[cfg(feature = "mossgrid")]
pub mod battleships;
#[cfg(feature = "mossgrid")]
pub mod block_fill;
#[cfg(feature = "arcade")]
pub mod brick_breaker;
#[cfg(feature = "arcade")]
pub mod bubbles;
pub mod brick_jam;
pub mod bridges;
pub mod cage_maths;
#[cfg(feature = "mossgrid")]
pub mod chess;
#[cfg(feature = "mossgrid")]
pub mod checkers;
#[cfg(feature = "mossgrid")]
pub mod cup_pong;
#[cfg(feature = "mossgrid")]
pub mod penalties;
#[cfg(feature = "promo")]
pub mod chimp_test;
pub mod code_breaker;
#[cfg(feature = "promo")]
pub mod color_clash;
#[cfg(feature = "promo")]
pub mod daily_quiz;
pub mod dir;
#[cfg(feature = "mossgrid")]
pub mod dominoes;
#[cfg(feature = "promo")]
pub mod emoji_says;
pub mod equation;
#[cfg(feature = "mossgrid")]
pub mod fillomino;
#[cfg(feature = "promo")]
pub mod flip_arrows;
#[cfg(feature = "arcade")]
pub mod fruit_jar;
#[cfg(feature = "mossgrid")]
pub mod cats;
#[cfg(feature = "mossgrid")]
pub mod four_colours;
#[cfg(feature = "mossgrid")]
pub mod galaxies;
#[cfg(feature = "arcade")]
pub mod garden_golf;
#[cfg(feature = "arcade")]
pub mod gem_mine;
#[cfg(feature = "mossgrid")]
pub mod futoshiki;
pub mod game;
#[cfg(feature = "promo")]
pub mod globle;
#[cfg(feature = "mossgrid")]
pub mod go;
#[cfg(feature = "promo")]
pub mod go_no_go;
#[cfg(feature = "promo")]
pub mod groups;
#[cfg(feature = "promo")]
pub mod guess_major;
#[cfg(feature = "promo")]
pub mod guess_place;
#[cfg(feature = "promo")]
pub mod guess_the_year;
pub mod half_half;
#[cfg(feature = "promo")]
pub mod higher_lower;
#[cfg(feature = "mossgrid")]
pub mod hitori;
#[cfg(feature = "promo")]
pub mod honeycomb;
#[cfg(feature = "promo")]
pub mod in_order;
#[cfg(feature = "arcade")]
pub mod jumpy;
#[cfg(feature = "mossgrid")]
pub mod kakuro;
#[cfg(feature = "promo")]
pub mod keep_track;
#[cfg(feature = "arcade")]
pub mod keep_up;
#[cfg(feature = "arcade")]
pub mod knife_throw;
#[cfg(feature = "arcade")]
pub mod lane_rush;
#[cfg(feature = "promo")]
pub mod lebanon_guessr;
#[cfg(feature = "promo")]
pub mod letter_cross;
#[cfg(feature = "promo")]
pub mod liftoff;
pub mod light_toggle;
pub mod light_up;
#[cfg(feature = "promo")]
pub mod link_chain;
pub mod lone_tile;
#[cfg(feature = "arcade")]
pub mod magnet_mess;
pub mod make_24;
#[cfg(feature = "arcade")]
pub mod marble_run;
pub mod marks;
#[cfg(feature = "promo")]
pub mod math_sprint;
pub mod mini_golf;
pub mod mirrors;
pub mod missing_piece;
#[cfg(feature = "mossgrid")]
pub mod mosaic;
#[cfg(feature = "mossgrid")]
mod mossgrid;
#[cfg(feature = "promo")]
pub mod n_back;
#[cfg(feature = "promo")]
pub mod nerdle;
#[cfg(feature = "arcade")]
pub mod night_train;
#[cfg(feature = "arcade")]
pub mod ninja_chop;
pub mod nonogram;
#[cfg(feature = "promo")]
pub mod number_chain;
#[cfg(feature = "promo")]
pub mod number_recall;
#[cfg(feature = "mossgrid")]
pub mod night_flight;
#[cfg(feature = "mossgrid")]
pub mod nurikabe;
#[cfg(feature = "mossgrid")]
pub mod four_tiles;
#[cfg(feature = "mossgrid")]
pub mod nut_sort;
#[cfg(feature = "promo")]
pub mod odd_one_out;
#[cfg(feature = "mossgrid")]
pub mod pearls;
#[cfg(feature = "promo")]
pub mod one_to_25;
#[cfg(feature = "arcade")]
pub mod piano;
#[cfg(feature = "arcade")]
pub mod pinball;
#[cfg(feature = "mossgrid")]
pub mod pool;
#[cfg(feature = "promo")]
pub mod pin_it;
pub mod pipe_pairs;
mod pyrandom;
#[cfg(feature = "python")]
mod python;
mod quiz;
#[cfg(feature = "arcade")]
pub mod ramp_roll;
#[cfg(feature = "mossgrid")]
pub mod rectangles;
#[cfg(feature = "mossgrid")]
pub mod reversi;
#[cfg(feature = "arcade")]
pub mod rhythm;
mod rng;
#[cfg(feature = "arcade")]
pub mod rope_jump;
pub mod safe_sweep;
pub mod seeds;
pub mod shape_fit;
#[cfg(feature = "promo")]
pub mod signal;
#[cfg(feature = "arcade")]
pub mod snake;
#[cfg(feature = "mossgrid")]
pub mod snakes;
#[cfg(feature = "arcade")]
pub mod soft_landing;
#[cfg(feature = "arcade")]
pub mod sky_crane;
#[cfg(feature = "mossgrid")]
pub mod skyscrapers;
#[cfg(feature = "mossgrid")]
pub mod slitherlink;
#[cfg(feature = "arcade")]
pub mod slot_sprint;
#[cfg(feature = "promo")]
pub mod sound_guess;
#[cfg(feature = "promo")]
pub mod spot_difference;
pub mod sprint_2048;
#[cfg(feature = "mossgrid")]
pub mod sudoku;
#[cfg(feature = "arcade")]
pub mod sword_balance;
#[cfg(feature = "mossgrid")]
pub mod tawla;
#[cfg(feature = "mossgrid")]
pub mod tents;
#[cfg(feature = "mossgrid")]
pub mod train_tracks;
#[cfg(feature = "promo")]
pub mod this_or_that;
#[cfg(feature = "arcade")]
pub mod tilt_lab;
#[cfg(feature = "arcade")]
pub mod timber;
#[cfg(feature = "arcade")]
pub mod times_up;
#[cfg(feature = "arcade")]
pub mod tower_stack;
pub mod trace;
pub mod trail;
#[cfg(feature = "arcade")]
pub mod trampbox;
pub mod triples;
pub mod tube_sort;
#[cfg(feature = "promo")]
pub mod two_truths;
pub mod unjam;
#[cfg(feature = "mossgrid")]
pub mod union_find;
#[cfg(feature = "mossgrid")]
pub mod untangle;
#[cfg(feature = "mossgrid")]
pub mod city_cables;
#[cfg(feature = "mossgrid")]
pub mod animal_rooms;
#[cfg(feature = "mossgrid")]
pub mod suitcase;
#[cfg(feature = "mossgrid")]
pub mod garden_water;
#[cfg(feature = "mossgrid")]
pub mod lighthouses;
#[cfg(feature = "mossgrid")]
pub mod colour_light;
#[cfg(feature = "mossgrid")]
pub mod harbour;
#[cfg(feature = "mossgrid")]
pub mod rolling_block;
#[cfg(feature = "mossgrid")]
pub mod paper_fold;
#[cfg(feature = "mossgrid")]
pub mod paper_colours;
#[cfg(feature = "promo")]
pub mod waffle;
pub mod waterworks;
pub mod what_comes_next;
#[cfg(feature = "promo")]
pub mod word_of_the_day;
#[cfg(feature = "promo")]
pub mod word_search;
#[cfg(feature = "arcade")]
pub mod zig_zag;

use serde::Deserialize;
use serde_json::{Value, json};

/// Levels each game has in Pocket Puzzles.
pub const LEVELS: u32 = 50;

#[derive(Deserialize)]
struct Request {
    #[serde(rename = "fn")]
    name: String,
    #[serde(default)]
    args: Value,
}

fn arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("bad `{key}`: {e}"))
}

pub(crate) fn level_arg(args: &Value) -> Result<u32, String> {
    let level: u32 = arg(args, "level")?;
    if (1..=LEVELS).contains(&level) {
        Ok(level)
    } else {
        Err(format!("level is 1 to {LEVELS}"))
    }
}

/// A level or daily `like` argument, 1 to LEVELS.
pub(crate) fn like_arg(args: &Value) -> Result<u32, String> {
    let like: u32 = arg(args, "like")?;
    if (1..=LEVELS).contains(&like) {
        Ok(like)
    } else {
        Err(format!("like is 1 to {LEVELS}"))
    }
}

/// How far up the 50 levels a level is: 0 for the first, 1 for the last.
pub(crate) fn climb(level: u32) -> f64 {
    (level.clamp(1, LEVELS) - 1) as f64 / (LEVELS - 1) as f64
}

/// A level's place on a ramp of (last level, size, par seconds) bands: its band's size, how far
/// through the band it is (0 to 1), and the band's par.
pub(crate) fn ramp(level: u32, bands: &[(u32, usize, u32)]) -> (usize, f64, u32) {
    let level = level.clamp(1, LEVELS);
    let mut first = 1;
    for &(last, size, par) in bands {
        if level <= last {
            let t = if last > first {
                (level - first) as f64 / (last - first) as f64
            } else {
                1.0
            };
            return (size, t, par);
        }
        first = last + 1;
    }
    bands
        .last()
        .map_or((1, 1.0, 0), |&(_, size, par)| (size, 1.0, par))
}

/// The games that follow CONTRACT.md: each one's calls, by the game's name.
fn contract_call(game: &str, call: &str, args: &Value) -> Option<Result<Value, String>> {
    match game {
        #[cfg(feature = "promo")]
        "a_day_as" => game::serve::<a_day_as::ADayAs>(call, args),
        #[cfg(feature = "promo")]
        "anagram_rush" => game::serve::<anagram_rush::AnagramRush>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "arrow_escape" => arrow_escape::call(call, args),
        #[cfg(feature = "promo")]
        "bac_sprint" => game::serve::<bac_sprint::BacSprint>(call, args),
        #[cfg(feature = "promo")]
        "ballpark" => game::serve::<ballpark::Ballpark>(call, args),
        #[cfg(feature = "promo")]
        "beirut_traffic" => unjam::call(call, args),
        #[cfg(feature = "promo")]
        "brick_jam" => brick_jam::contract::call(call, args),
        #[cfg(feature = "arcade")]
        "arcade" => arcade::live_call(call, args),
        #[cfg(feature = "arcade")]
        "brick_breaker" => arcade::serve::<brick_breaker::BrickBreaker>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "bridges" => bridges::call(call, args),
        #[cfg(feature = "promo")]
        "cage_maths" => cage_maths::call(call, args),
        #[cfg(feature = "promo")]
        "chimp_test" => game::serve::<chimp_test::MemoryLane>(call, args),
        #[cfg(feature = "promo")]
        "code_breaker" => code_breaker::call(call, args),
        #[cfg(feature = "promo")]
        "color_clash" => game::serve::<color_clash::ColorClash>(call, args),
        #[cfg(feature = "promo")]
        "crowns" => seeds::call(call, args),
        #[cfg(feature = "promo")]
        "daily_quiz" => game::serve::<daily_quiz::QuickFire>(call, args),
        #[cfg(feature = "promo")]
        "emoji_says" => game::serve::<emoji_says::EmojiSays>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "equation" => equation::call(call, args),
        #[cfg(feature = "promo")]
        "flip_arrows" => game::serve::<flip_arrows::FlipArrows>(call, args),
        #[cfg(feature = "promo")]
        "globle" => game::serve::<globle::Globle>(call, args),
        #[cfg(feature = "promo")]
        "go_no_go" => game::serve::<go_no_go::GoNoGo>(call, args),
        #[cfg(feature = "promo")]
        "groups" => game::serve::<groups::StudyGroups>(call, args),
        #[cfg(feature = "promo")]
        "guess_major" => game::serve::<guess_major::GuessMajor>(call, args),
        #[cfg(feature = "promo")]
        "guess_place" => game::serve::<guess_place::GuessPlace>(call, args),
        #[cfg(feature = "promo")]
        "guess_the_year" => game::serve::<guess_the_year::GuessTheYear>(call, args),
        #[cfg(feature = "promo")]
        "higher_lower" => game::serve::<higher_lower::HigherLower>(call, args),
        #[cfg(feature = "promo")]
        "honeycomb" => game::serve::<honeycomb::Honeycomb>(call, args),
        #[cfg(feature = "promo")]
        "in_order" => game::serve::<in_order::InOrder>(call, args),
        #[cfg(feature = "arcade")]
        "jumpy" => arcade::serve::<jumpy::Jumpy>(call, args),
        #[cfg(feature = "promo")]
        "keep_track" => game::serve::<keep_track::KeepTrack>(call, args),
        #[cfg(feature = "arcade")]
        "keep_up" => arcade::serve::<keep_up::KeepUp>(call, args),
        #[cfg(feature = "arcade")]
        "knife_throw" => arcade::serve::<knife_throw::KnifeThrow>(call, args),
        #[cfg(feature = "arcade")]
        "lane_rush" => arcade::serve::<lane_rush::LaneRush>(call, args),
        #[cfg(feature = "promo")]
        "lebanon_guessr" => game::serve::<lebanon_guessr::LebanonGuessr>(call, args),
        #[cfg(feature = "promo")]
        "letter_cross" => game::serve::<letter_cross::LetterCross>(call, args),
        #[cfg(feature = "promo")]
        "liftoff" => liftoff::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "light_toggle" => light_toggle::call(call, args),
        #[cfg(feature = "promo")]
        "light_up" => light_up::call(call, args),
        #[cfg(feature = "promo")]
        "link_chain" => link_chain::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "lone_tile" => lone_tile::call(call, args),
        #[cfg(feature = "arcade")]
        "magnet_mess" => arcade::serve::<magnet_mess::MagnetMess>(call, args),
        #[cfg(feature = "promo")]
        "make_24" => make_24::call(call, args),
        #[cfg(feature = "arcade")]
        "marble_run" => arcade::serve::<marble_run::MarbleRun>(call, args),
        #[cfg(feature = "arcade")]
        "sky_crane" => arcade::serve::<sky_crane::SkyCrane>(call, args),
        "fruit_jar" => arcade::serve::<fruit_jar::FruitJar>(call, args),
        "night_train" => arcade::serve::<night_train::NightTrain>(call, args),
        "bubbles" => arcade::serve::<bubbles::Bubbles>(call, args),
        "timber" => arcade::serve::<timber::Timber>(call, args),
        #[cfg(feature = "arcade")]
        "garden_golf" => arcade::serve::<garden_golf::GardenGolf>(call, args),
        #[cfg(feature = "arcade")]
        "soft_landing" => arcade::serve::<soft_landing::SoftLanding>(call, args),
        #[cfg(feature = "arcade")]
        "gem_mine" => arcade::serve::<gem_mine::GemMine>(call, args),
        "pinball" => arcade::serve::<pinball::Pinball>(call, args),
        #[cfg(feature = "promo")]
        "math_sprint" => game::serve::<math_sprint::MathSprint>(call, args),
        #[cfg(feature = "promo")]
        "mini_golf" => mini_golf::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "mirrors" => mirrors::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "missing_piece" => missing_piece::call(call, args),
        #[cfg(feature = "promo")]
        "n_back" => game::serve::<n_back::NBack>(call, args),
        #[cfg(feature = "promo")]
        "nerdle" => game::serve::<nerdle::Nerdle>(call, args),
        #[cfg(feature = "arcade")]
        "ninja_chop" => arcade::serve::<ninja_chop::NinjaChop>(call, args),
        #[cfg(feature = "promo")]
        "number_chain" => game::serve::<number_chain::NumberChain>(call, args),
        #[cfg(feature = "promo")]
        "number_recall" => game::serve::<number_recall::NumberRecall>(call, args),
        #[cfg(feature = "promo")]
        "odd_one_out" => game::serve::<odd_one_out::OddOneOut>(call, args),
        #[cfg(feature = "promo")]
        "one_to_25" => game::serve::<one_to_25::OneTo25>(call, args),
        #[cfg(feature = "arcade")]
        "piano" => arcade::serve::<piano::Piano>(call, args),
        #[cfg(feature = "promo")]
        "pin_it" => game::serve::<pin_it::PinIt>(call, args),
        #[cfg(feature = "promo")]
        "pixel_art" => nonogram::call(call, args),
        #[cfg(feature = "arcade")]
        "ramp_roll" => arcade::serve::<ramp_roll::RampRoll>(call, args),
        #[cfg(feature = "arcade")]
        "rhythm" => arcade::serve::<rhythm::Rhythm>(call, args),
        #[cfg(feature = "arcade")]
        "rope_jump" => arcade::serve::<rope_jump::RopeJump>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "safe_sweep" => safe_sweep::call(call, args),
        #[cfg(feature = "promo")]
        "pipe_pairs" => pipe_pairs::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "shape_fit" => shape_fit::call(call, args),
        #[cfg(feature = "promo")]
        "signal" => game::serve::<signal::Signal>(call, args),
        #[cfg(feature = "arcade")]
        "slot_sprint" => arcade::serve::<slot_sprint::SlotSprint>(call, args),
        #[cfg(feature = "arcade")]
        "snake" => arcade::serve::<snake::Snake>(call, args),
        #[cfg(feature = "promo")]
        "sound_guess" => game::serve::<sound_guess::SoundGuess>(call, args),
        #[cfg(feature = "promo")]
        "spot_difference" => game::serve::<spot_difference::SpotDifference>(call, args),
        #[cfg(feature = "promo")]
        "sprint_2048" => sprint_2048::call(call, args),
        #[cfg(feature = "promo")]
        "sun_moon" => half_half::call(call, args),
        #[cfg(feature = "arcade")]
        "sword_balance" => arcade::serve::<sword_balance::SwordBalance>(call, args),
        #[cfg(feature = "promo")]
        "this_or_that" => game::serve::<this_or_that::ThisOrThat>(call, args),
        #[cfg(feature = "arcade")]
        "tilt_lab" => arcade::serve::<tilt_lab::TiltLab>(call, args),
        #[cfg(feature = "arcade")]
        "times_up" => arcade::serve::<times_up::TimesUp>(call, args),
        #[cfg(feature = "arcade")]
        "tower_stack" => arcade::serve::<tower_stack::TowerStack>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "trace" => trace::call(call, args),
        #[cfg(feature = "promo")]
        "trail" => trail::call(call, args),
        #[cfg(feature = "arcade")]
        "trampbox" => arcade::serve::<trampbox::Trampbox>(call, args),
        #[cfg(feature = "promo")]
        "tube_sort" => tube_sort::call(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "triples" => triples::call(call, args),
        #[cfg(feature = "promo")]
        "two_truths" => game::serve::<two_truths::TwoTruths>(call, args),
        #[cfg(feature = "promo")]
        "waterworks" => waterworks::call(call, args),
        #[cfg(feature = "promo")]
        "waffle" => game::serve::<waffle::Waffle>(call, args),
        #[cfg(any(feature = "mossgrid", feature = "promo"))]
        "what_comes_next" => what_comes_next::call(call, args),
        #[cfg(feature = "promo")]
        "word_of_the_day" => game::serve::<word_of_the_day::MysteryWord>(call, args),
        #[cfg(feature = "promo")]
        "word_search" => game::serve::<word_search::WordSearch>(call, args),
        #[cfg(feature = "arcade")]
        "zig_zag" => arcade::serve::<zig_zag::ZigZag>(call, args),
        _ => None,
    }
}

/// Mossgrid's own calls, in the builds that hold them.
#[cfg(feature = "mossgrid")]
fn own(name: &str, args: &Value) -> Result<Value, String> {
    mossgrid::run(name, args)
}

#[cfg(not(feature = "mossgrid"))]
fn own(name: &str, _args: &Value) -> Result<Value, String> {
    Err(format!("no function `{name}`"))
}

fn run(name: &str, args: &Value) -> Result<Value, String> {
    if name == "levels" {
        return Ok(json!(LEVELS));
    }
    if let Some((game, call)) = name.split_once('.') {
        if let Some(answer) = contract_call(game, call, args) {
            return answer;
        }
    }
    own(name, args)
}
/// One call: a JSON request in, a JSON answer out.
pub fn call(request: &str) -> String {
    let answer = match serde_json::from_str::<Request>(request) {
        Ok(req) => match run(&req.name, &req.args) {
            Ok(value) => json!({"ok": value}),
            Err(error) => json!({"error": error}),
        },
        Err(e) => json!({"error": format!("bad request: {e}")}),
    };
    answer.to_string()
}

// ---------------------------------------------------------------- WebAssembly

/// The JS side writes the request into memory from `alloc`, calls `call_json`, then reads the
/// answer at `out_ptr` for the returned length.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::cell::RefCell;

    thread_local!(static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) });

    #[unsafe(no_mangle)]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        let mut buf = Vec::<u8>::with_capacity(len);
        let ptr = buf.as_mut_ptr();
        std::mem::forget(buf);
        ptr
    }

    /// # Safety
    /// `ptr` and `len` come from `alloc`, holding UTF-8 the JS side wrote; it is freed here.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn call_json(ptr: *mut u8, len: usize) -> usize {
        let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
        let answer = super::call(&String::from_utf8_lossy(&bytes)).into_bytes();
        let n = answer.len();
        OUT.with(|out| *out.borrow_mut() = answer);
        n
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn out_ptr() -> *const u8 {
        OUT.with(|out| out.borrow().as_ptr())
    }
}
