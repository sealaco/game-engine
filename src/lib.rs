//! The games' rules, written once: pure functions, no clock, no network, no screen. Every caller
//! (the app through WebAssembly, later the server through Python) uses one JSON call:
//! `{"fn": "tube_sort.level", "args": {...}}` → `{"ok": ...}` or `{"error": "..."}`.

pub mod a_day_as;
pub mod anagram_rush;
pub mod arith;
pub mod arrow_escape;
pub mod bac_sprint;
pub mod ballpark;
pub mod block_fill;
pub mod brick_jam;
pub mod bridges;
pub mod cage_maths;
pub mod chimp_test;
pub mod code_breaker;
pub mod color_clash;
pub mod daily_quiz;
pub mod dominoes;
pub mod emoji_says;
pub mod equation;
pub mod flip_arrows;
pub mod futoshiki;
pub mod game;
pub mod globle;
pub mod go_no_go;
pub mod groups;
pub mod guess_major;
pub mod guess_place;
pub mod guess_the_year;
pub mod half_half;
pub mod higher_lower;
pub mod hitori;
pub mod honeycomb;
pub mod in_order;
pub mod kakuro;
pub mod keep_track;
pub mod lebanon_guessr;
pub mod letter_cross;
pub mod liftoff;
pub mod light_toggle;
pub mod light_up;
pub mod link_chain;
pub mod lone_tile;
pub mod make_24;
pub mod marks;
pub mod math_sprint;
pub mod mini_golf;
pub mod mirrors;
pub mod missing_piece;
pub mod mosaic;
pub mod n_back;
pub mod nerdle;
pub mod nonogram;
pub mod number_chain;
pub mod number_recall;
pub mod nut_sort;
pub mod odd_one_out;
pub mod one_to_25;
pub mod pin_it;
pub mod pipe_pairs;
mod pyrandom;
#[cfg(feature = "python")]
mod python;
mod quiz;
pub mod rectangles;
mod rng;
pub mod safe_sweep;
pub mod seeds;
pub mod shape_fit;
pub mod signal;
pub mod skyscrapers;
pub mod sound_guess;
pub mod spot_difference;
pub mod sprint_2048;
pub mod sudoku;
pub mod tents;
pub mod this_or_that;
pub mod trace;
pub mod trail;
pub mod triples;
pub mod tube_sort;
pub mod two_truths;
pub mod unjam;
pub mod waffle;
pub mod waterworks;
pub mod what_comes_next;
pub mod word_of_the_day;
pub mod word_search;

use rng::Rng;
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
fn like_arg(args: &Value) -> Result<u32, String> {
    let like: u32 = arg(args, "like")?;
    if (1..=LEVELS).contains(&like) {
        Ok(like)
    } else {
        Err(format!("like is 1 to {LEVELS}"))
    }
}

fn sudoku_json(p: sudoku::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "box_rows": p.box_rows, "box_cols": p.box_cols, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

fn nut_json((bolts, capacity, par): (nut_sort::Bolts, usize, usize)) -> Value {
    json!({"bolts": bolts, "capacity": capacity, "par": par})
}

fn arrow_json(b: arrow_escape::Board, par_s: u32) -> Value {
    json!({"rows": b.rows, "cols": b.cols, "arrows": b.arrows, "par_s": par_s})
}

fn kakuro_json(p: kakuro::Puzzle, par_s: u32) -> Value {
    json!({"rows": p.rows, "cols": p.cols, "cells": p.cells, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

fn dominoes_json(p: dominoes::Puzzle, par_s: u32) -> Value {
    json!({"rows": p.rows, "cols": p.cols, "numbers": p.numbers, "max_pip": p.max_pip, "solution": p.solution, "par_s": par_s})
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

fn futoshiki_json(p: futoshiki::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "givens": p.givens, "right": p.right, "down": p.down, "solution": p.solution, "par_s": par_s})
}

fn skyscrapers_json(p: skyscrapers::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "top": p.top, "bottom": p.bottom, "left": p.left, "right": p.right, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

fn hitori_json(p: hitori::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "numbers": p.numbers, "solution": p.solution, "par_s": par_s})
}

fn rectangles_json(p: rectangles::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "numbers": p.numbers, "solution": p.solution, "par_s": par_s})
}

fn tents_json(p: tents::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "trees": p.trees, "row_counts": p.row_counts, "col_counts": p.col_counts, "solution": p.solution, "par_s": par_s})
}

fn mosaic_json(p: mosaic::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "clues": p.clues, "solution": p.solution, "par_s": par_s})
}

/// A board side from the request, 1 to `most`.
fn size_arg(args: &Value, most: usize) -> Result<usize, String> {
    let size: usize = arg(args, "size")?;
    if (1..=most).contains(&size) {
        Ok(size)
    } else {
        Err(format!("size is 1 to {most}"))
    }
}

/// A list from the request of exactly `len` numbers, each at most `most`.
fn list_arg<T>(args: &Value, key: &str, len: usize, most: T) -> Result<Vec<T>, String>
where
    T: serde::de::DeserializeOwned + PartialOrd + std::fmt::Display + Copy,
{
    let list: Vec<T> = arg(args, key)?;
    if list.len() != len || list.iter().any(|&v| v > most) {
        return Err(format!("`{key}` needs {len} numbers, each at most {most}"));
    }
    Ok(list)
}

/// Cells from the request, each on a board of `cells` cells.
fn cells_arg(args: &Value, key: &str, cells: usize) -> Result<Vec<usize>, String> {
    let list: Vec<usize> = arg(args, key)?;
    if list.iter().any(|&k| k >= cells) {
        return Err(format!("`{key}` must be cells of the board"));
    }
    Ok(list)
}

/// A board size from the request: rows and columns, 1 to 20 each.
fn dims(args: &Value) -> Result<(usize, usize), String> {
    let (rows, cols): (usize, usize) = (arg(args, "rows")?, arg(args, "cols")?);
    if (1..=20).contains(&rows) && (1..=20).contains(&cols) {
        Ok((rows, cols))
    } else {
        Err("rows and cols are 1 to 20".into())
    }
}

fn block_state(args: &Value) -> Result<block_fill::State, String> {
    let state: block_fill::State = arg(args, "state")?;
    if block_fill::valid(&state) {
        Ok(state)
    } else {
        Err("state needs 64 squares of 0 or 1 and three hand slots".into())
    }
}

fn check_pipes(dots: &[[usize; 2]], pipes: &pipe_pairs::Pipes) -> Result<(), String> {
    if dots.len() == pipes.len() {
        Ok(())
    } else {
        Err("one pipe per pair".into())
    }
}

/// An Unjam board from the request: side 4 to 8, the red car first (across, 2 long), every
/// vehicle and roadblock on the board, one place per vehicle (`places_key`).
fn unjam_board(
    args: &Value,
    places_key: &str,
) -> Result<(usize, Vec<unjam::Vehicle>, Vec<usize>, Vec<usize>), String> {
    let n: usize = arg(args, "size")?;
    let vs: Vec<unjam::Vehicle> = arg(args, "vehicles")?;
    let walls: Vec<usize> = arg(args, "walls")?;
    let pos: Vec<usize> = arg(args, places_key)?;
    let ok = (4..=8).contains(&n)
        && (1..=unjam::MAX_VEHICLES).contains(&vs.len())
        && vs[0].across
        && vs[0].len == 2
        && pos.len() == vs.len()
        && vs
            .iter()
            .zip(&pos)
            .all(|(v, &p)| (1..=n).contains(&v.len) && v.line < n && p + v.len <= n)
        && walls.iter().all(|&w| w < n * n);
    if ok {
        Ok((n, vs, walls, pos))
    } else {
        Err("size 4 to 8, the red car first (across, 2 long), every vehicle and roadblock on the board".into())
    }
}

fn waterworks_tiles(args: &Value) -> Result<(usize, Vec<u8>, Vec<usize>), String> {
    let size: usize = arg(args, "size")?;
    let tiles: Vec<u8> = arg(args, "tiles")?;
    let turns: Vec<usize> = arg(args, "turns")?;
    if (2..=12).contains(&size)
        && tiles.len() == size * size
        && turns.len() == tiles.len()
        && tiles.iter().all(|&t| t < 16)
    {
        Ok((size, tiles, turns))
    } else {
        Err("tiles and turns must be size × size (2 to 12), tiles 0 to 15".into())
    }
}

/// 2048's size, seed and chance of a 4 from the request.
fn sprint_game(args: &Value) -> Result<(usize, u32, u32), String> {
    let (size, seed, four_pct): (usize, u32, u32) = (
        arg(args, "size")?,
        arg(args, "seed")?,
        arg(args, "four_pct")?,
    );
    if (2..=8).contains(&size) && four_pct <= 100 {
        Ok((size, seed, four_pct))
    } else {
        Err("size is 2 to 8, four_pct 0 to 100".into())
    }
}

fn make_24_rules(args: &Value) -> Result<(Vec<i64>, make_24::Rules), String> {
    let numbers: Vec<i64> = arg(args, "numbers")?;
    let target: i64 = arg(args, "target")?;
    let ops: Vec<char> = arg(args, "ops")?;
    if !(1..=4).contains(&numbers.len())
        || numbers.iter().any(|n| !(0..=100).contains(n))
        || !(-10_000..=10_000).contains(&target)
        || ops.iter().any(|o| !make_24::OPS.contains(o))
    {
        return Err("1 to 4 numbers of 0 to 100, a target within 10000, ops of + - * /".into());
    }
    Ok((
        numbers,
        make_24::Rules::of(target, &ops, arg(args, "fractions")?),
    ))
}

/// A code's length (1 to 6), symbols (2 to 10) and repeats from the request.
fn code_rules(args: &Value) -> Result<(usize, usize, bool), String> {
    let (length, symbols, repeats): (usize, usize, bool) = (
        arg(args, "length")?,
        arg(args, "symbols")?,
        arg(args, "repeats")?,
    );
    if (1..=6).contains(&length) && (2..=10).contains(&symbols) && (repeats || length <= symbols) {
        Ok((length, symbols, repeats))
    } else {
        Err("length 1 to 6, symbols 2 to 10 (at least length without repeats)".into())
    }
}

fn golf_hole(args: &Value) -> Result<mini_golf::Hole, String> {
    let hole: mini_golf::Hole = arg(args, "hole")?;
    let inside = |x: f64, y: f64| (0.0..=100.0).contains(&x) && (0.0..=140.0).contains(&y);
    if hole.walls.len() + hole.sand.len() + hole.trees.len() <= 30
        && inside(hole.tee.x, hole.tee.y)
        && inside(hole.cup.x, hole.cup.y)
    {
        Ok(hole)
    } else {
        Err("a hole has its tee and cup on the course, 30 obstacles at most".into())
    }
}

fn toggle_json((size, lights, best): (usize, Vec<bool>, Vec<usize>)) -> Value {
    json!({"size": size, "lights": lights, "par": best.len(), "solution": best})
}

/// A Light Toggle board from the request: side 1 to 11, its lights row by row.
fn toggle_lights(args: &Value) -> Result<(usize, Vec<bool>), String> {
    let n = size_arg(args, light_toggle::MAX_SIZE)?;
    let lights: Vec<bool> = arg(args, "lights")?;
    if lights.len() == n * n {
        Ok((n, lights))
    } else {
        Err("lights must be size × size".into())
    }
}

fn mirrors_json(l: mirrors::Level) -> Value {
    let b = l.board;
    json!({"size": b.size, "laser": b.laser, "targets": b.targets, "walls": b.walls, "mirrors": b.mirrors,
           "start": l.start, "par": mirrors::turns_between(&l.start, &l.solution), "solution": l.solution})
}

/// A Mirrors board and its slants from the request: side 3 to 12, every piece on the board, up
/// to 16 targets, one slant (0 or 1) a mirror.
fn mirrors_board(args: &Value) -> Result<(mirrors::Board, Vec<mirrors::Slant>), String> {
    let n = size_arg(args, 12)?;
    let laser: mirrors::Laser = arg(args, "laser")?;
    let targets = cells_arg(args, "targets", n * n)?;
    let cells = cells_arg(args, "mirrors", n * n)?;
    let slants = list_arg(args, "slants", cells.len(), 1u8)?;
    if n < 3 || laser.cell >= n * n || targets.len() > 16 {
        return Err("size 3 to 12, the laser on the board, 16 targets at most".into());
    }
    let board = mirrors::Board {
        size: n,
        laser,
        targets,
        walls: cells_arg(args, "walls", n * n)?,
        mirrors: cells,
    };
    Ok((board, slants))
}

fn shape_json(p: shape_fit::Puzzle, par_s: u32) -> Value {
    json!({"rows": p.rows, "cols": p.cols, "shape": p.shape, "pieces": p.pieces, "solution": p.solution, "par_s": par_s})
}

/// A Shape Fit board and where its pieces lie from the request.
fn shape_board(args: &Value) -> Result<(shape_fit::Puzzle, Vec<Option<shape_fit::Spot>>), String> {
    let (rows, cols) = dims(args)?;
    let pieces: Vec<shape_fit::Piece> = arg(args, "pieces")?;
    let placed: Vec<Option<shape_fit::Spot>> = arg(args, "placed")?;
    let mut shape = cells_arg(args, "shape", rows * cols)?;
    shape.sort();
    if placed.len() != pieces.len()
        || pieces.len() > 64
        || placed.iter().flatten().any(|s| s.cell >= rows * cols)
        || pieces
            .iter()
            .any(|p| !(1..=25).contains(&p.len()) || p.iter().flatten().any(|&v| v >= 20))
    {
        return Err("one place on the board (or null) a piece, 64 pieces of 1 to 25 squares on a 20 × 20 at most".into());
    }
    let p = shape_fit::Puzzle {
        rows,
        cols,
        shape,
        pieces,
        solution: vec![],
    };
    Ok((p, placed))
}

/// A Brick Jam board, its bricks and how many are out, from the request.
fn jam_board(args: &Value) -> Result<(brick_jam::Board, Vec<brick_jam::Brick>, u32), String> {
    let (rows, cols) = dims(args)?;
    let b = brick_jam::Board {
        rows,
        cols,
        gates: arg(args, "gates")?,
        ice: arg(args, "ice")?,
    };
    let bricks: Vec<brick_jam::Brick> = arg(args, "bricks")?;
    let out: u32 = arg(args, "out")?;
    if brick_jam::valid(&b, &bricks, out) {
        Ok((b, bricks, out))
    } else {
        Err("rows and cols 2 to 8; every brick, gate and ice block inside the board; bricks never overlapping each other or ice; colours 0 to 7; 20 bricks, 16 gates and 8 ice blocks at most".into())
    }
}

/// The games that follow CONTRACT.md: each one's calls, by the game's name.
fn contract_call(game: &str, call: &str, args: &Value) -> Option<Result<Value, String>> {
    match game {
        "a_day_as" => game::serve::<a_day_as::ADayAs>(call, args),
        "anagram_rush" => game::serve::<anagram_rush::AnagramRush>(call, args),
        "arrow_escape" => arrow_escape::contract::call(call, args),
        "bac_sprint" => game::serve::<bac_sprint::BacSprint>(call, args),
        "ballpark" => game::serve::<ballpark::Ballpark>(call, args),
        "beirut_traffic" => unjam::call(call, args),
        "brick_jam" => brick_jam::contract::call(call, args),
        "bridges" => bridges::call(call, args),
        "cage_maths" => cage_maths::call(call, args),
        "chimp_test" => game::serve::<chimp_test::MemoryLane>(call, args),
        "code_breaker" => code_breaker::call(call, args),
        "color_clash" => game::serve::<color_clash::ColorClash>(call, args),
        "crowns" => seeds::call(call, args),
        "daily_quiz" => game::serve::<daily_quiz::QuickFire>(call, args),
        "emoji_says" => game::serve::<emoji_says::EmojiSays>(call, args),
        "equation" => game::serve::<equation::Equation>(call, args),
        "flip_arrows" => game::serve::<flip_arrows::FlipArrows>(call, args),
        "globle" => game::serve::<globle::Globle>(call, args),
        "go_no_go" => game::serve::<go_no_go::GoNoGo>(call, args),
        "groups" => game::serve::<groups::StudyGroups>(call, args),
        "guess_major" => game::serve::<guess_major::GuessMajor>(call, args),
        "guess_place" => game::serve::<guess_place::GuessPlace>(call, args),
        "guess_the_year" => game::serve::<guess_the_year::GuessTheYear>(call, args),
        "higher_lower" => game::serve::<higher_lower::HigherLower>(call, args),
        "honeycomb" => game::serve::<honeycomb::Honeycomb>(call, args),
        "in_order" => game::serve::<in_order::InOrder>(call, args),
        "keep_track" => game::serve::<keep_track::KeepTrack>(call, args),
        "lebanon_guessr" => game::serve::<lebanon_guessr::LebanonGuessr>(call, args),
        "letter_cross" => game::serve::<letter_cross::LetterCross>(call, args),
        "liftoff" => liftoff::call(call, args),
        "light_toggle" => light_toggle::contract::call(call, args),
        "light_up" => light_up::call(call, args),
        "link_chain" => link_chain::call(call, args),
        "lone_tile" => game::serve::<lone_tile::LoneTile>(call, args),
        "make_24" => make_24::call(call, args),
        "math_sprint" => game::serve::<math_sprint::MathSprint>(call, args),
        "mini_golf" => mini_golf::call(call, args),
        "mirrors" => mirrors::contract::call(call, args),
        "missing_piece" => game::serve::<missing_piece::MissingPiece>(call, args),
        "n_back" => game::serve::<n_back::NBack>(call, args),
        "nerdle" => game::serve::<nerdle::Nerdle>(call, args),
        "number_chain" => game::serve::<number_chain::NumberChain>(call, args),
        "number_recall" => game::serve::<number_recall::NumberRecall>(call, args),
        "odd_one_out" => game::serve::<odd_one_out::OddOneOut>(call, args),
        "one_to_25" => game::serve::<one_to_25::OneTo25>(call, args),
        "pin_it" => game::serve::<pin_it::PinIt>(call, args),
        "pixel_art" => nonogram::call(call, args),
        "safe_sweep" => safe_sweep::call(call, args),
        "pipe_pairs" => pipe_pairs::call(call, args),
        "shape_fit" => shape_fit::contract::call(call, args),
        "signal" => game::serve::<signal::Signal>(call, args),
        "sound_guess" => game::serve::<sound_guess::SoundGuess>(call, args),
        "spot_difference" => game::serve::<spot_difference::SpotDifference>(call, args),
        "sprint_2048" => sprint_2048::call(call, args),
        "sun_moon" => half_half::call(call, args),
        "this_or_that" => game::serve::<this_or_that::ThisOrThat>(call, args),
        "trace" => game::serve::<trace::Trace>(call, args),
        "trail" => trail::call(call, args),
        "tube_sort" => tube_sort::call(call, args),
        "triples" => game::serve::<triples::Triples>(call, args),
        "two_truths" => game::serve::<two_truths::TwoTruths>(call, args),
        "waterworks" => waterworks::call(call, args),
        "waffle" => game::serve::<waffle::Waffle>(call, args),
        "what_comes_next" => game::serve::<what_comes_next::WhatComesNext>(call, args),
        "word_of_the_day" => game::serve::<word_of_the_day::MysteryWord>(call, args),
        "word_search" => game::serve::<word_search::WordSearch>(call, args),
        _ => None,
    }
}

fn run(name: &str, args: &Value) -> Result<Value, String> {
    if let Some((game, call)) = name.split_once('.') {
        if let Some(answer) = contract_call(game, call, args) {
            return answer;
        }
    }
    Ok(match name {
        "levels" => json!(LEVELS),
        "tube_sort.level" => {
            let (tubes, par) = tube_sort::level(level_arg(args)?);
            json!({"tubes": tubes, "capacity": tube_sort::CAPACITY, "par": par})
        }
        "tube_sort.daily" => {
            let (tubes, par) = tube_sort::daily(arg(args, "day")?, arg(args, "colors")?);
            json!({"tubes": tubes, "capacity": tube_sort::CAPACITY, "par": par})
        }
        "tube_sort.deal" => {
            // A day's levels from one seed, each its colours: the server's `generate`.
            let colors: Vec<usize> = arg(args, "colors")?;
            if colors.is_empty() || colors.len() > 5 || colors.iter().any(|c| !(2..=7).contains(c))
            {
                return Err("1 to 5 levels of 2 to 7 colours".into());
            }
            let mut rng = Rng::new(arg(args, "seed")?);
            let levels: Vec<Value> = colors
                .iter()
                .map(|&c| {
                    let (tubes, solution) = tube_sort::make_level(&mut rng, c);
                    json!({"tubes": tubes, "solution": solution})
                })
                .collect();
            json!(levels)
        }
        "tube_sort.replay" => {
            // Pours played from a deal: where the first refused one is (`bad`, null if none),
            // the tubes then, and whether they are sorted.
            let mut tubes: tube_sort::Tubes = arg(args, "tubes")?;
            let pours: Vec<[usize; 2]> = arg(args, "pours")?;
            if pours.iter().flatten().any(|&t| t >= tubes.len()) {
                return Err("a pour must name tubes of the level".into());
            }
            let mut bad = None;
            for (n, &[a, b]) in pours.iter().enumerate() {
                match tube_sort::pour(&tubes, a, b) {
                    Some(after) => tubes = after,
                    None => {
                        bad = Some(n);
                        break;
                    }
                }
            }
            let sorted = bad.is_none() && tube_sort::is_sorted(&tubes);
            json!({"bad": bad, "tubes": tubes, "sorted": sorted})
        }
        "tube_sort.solve" => {
            // The solver's pours (null when not found within the positions it may look at).
            let (solution, used) = tube_sort::solve(&arg(args, "tubes")?, {
                let budget: usize = arg(args, "budget")?;
                budget.min(1_000_000)
            });
            json!({"solution": solution, "used": used})
        }
        "tube_sort.pour" => {
            let tubes: tube_sort::Tubes = arg(args, "tubes")?;
            json!(tube_sort::pour(
                &tubes,
                arg(args, "from")?,
                arg(args, "to")?
            ))
        }
        "tube_sort.is_sorted" => json!(tube_sort::is_sorted(&arg(args, "tubes")?)),
        "tube_sort.stars" => json!(tube_sort::stars(arg(args, "par")?, arg(args, "pours")?)),
        "light_up.level" => {
            let (board, par_s) = light_up::level(level_arg(args)?);
            json!({"size": board.size, "cells": board.cells, "par_s": par_s})
        }
        "half_half.level" => {
            let (p, par_s) = half_half::level(level_arg(args)?);
            json!({"size": p.size, "givens": p.givens, "signs": p.signs, "solution": p.solution, "par_s": par_s})
        }
        "half_half.daily" => {
            let (p, par_s) = half_half::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": p.size, "givens": p.givens, "signs": p.signs, "solution": p.solution, "par_s": par_s})
        }
        "half_half.check" => {
            let size: usize = arg(args, "size")?;
            let board: Vec<i8> = arg(args, "board")?;
            let givens: Vec<i8> = arg(args, "givens")?;
            if board.len() != size * size || givens.len() != size * size {
                return Err("board and givens must be size × size".into());
            }
            let signs: Vec<half_half::Sign> = arg(args, "signs")?;
            json!(half_half::check(size, &givens, &signs, &board))
        }
        "half_half.stars" => json!(half_half::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "seeds.level" => {
            let (p, par_s) = seeds::level(level_arg(args)?);
            json!({"size": p.size, "regions": p.regions, "given": p.given, "solution": p.solution, "par_s": par_s})
        }
        "seeds.daily" => {
            let (p, par_s) = seeds::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": p.size, "regions": p.regions, "given": p.given, "solution": p.solution, "par_s": par_s})
        }
        "seeds.check" => {
            let size: usize = arg(args, "size")?;
            let regions: Vec<usize> = arg(args, "regions")?;
            let placed: Vec<usize> = arg(args, "seeds")?;
            if regions.len() != size * size || placed.iter().any(|&k| k >= size * size) {
                return Err("regions must be size × size, seeds on the board".into());
            }
            json!(seeds::check(size, &regions, &placed))
        }
        "seeds.stars" => json!(seeds::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "pipe_pairs.level" => {
            let (b, par_s) = pipe_pairs::level(level_arg(args)?);
            json!({"size": b.size, "dots": b.dots, "solution": b.solution, "par_s": par_s})
        }
        "pipe_pairs.daily" => {
            let (b, par_s) = pipe_pairs::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": b.size, "dots": b.dots, "solution": b.solution, "par_s": par_s})
        }
        "pipe_pairs.is_filled" => {
            let dots: Vec<[usize; 2]> = arg(args, "dots")?;
            json!(pipe_pairs::is_filled(
                arg(args, "size")?,
                &dots,
                &arg::<Vec<Vec<usize>>>(args, "paths")?
            ))
        }
        "pipe_pairs.press" => {
            let dots: Vec<[usize; 2]> = arg(args, "dots")?;
            let pipes: pipe_pairs::Pipes = arg(args, "pipes")?;
            check_pipes(&dots, &pipes)?;
            let (pipes, active) = pipe_pairs::press(
                arg(args, "size")?,
                &dots,
                &pipes,
                arg(args, "active")?,
                arg(args, "cell")?,
            );
            json!({"pipes": pipes, "active": active})
        }
        "pipe_pairs.drag" => {
            let dots: Vec<[usize; 2]> = arg(args, "dots")?;
            let pipes: pipe_pairs::Pipes = arg(args, "pipes")?;
            check_pipes(&dots, &pipes)?;
            let pair: usize = arg(args, "pair")?;
            if pair >= dots.len() {
                return Err("no such pair".into());
            }
            json!(pipe_pairs::drag(
                arg(args, "size")?,
                &dots,
                &pipes,
                pair,
                arg(args, "cell")?
            ))
        }
        "trail.level" => {
            let (p, par_s) = trail::level(level_arg(args)?);
            json!({"size": p.size, "numbers": p.numbers, "walls": p.walls, "solution": p.solution, "par_s": par_s})
        }
        "trail.daily" => {
            let (p, par_s) = trail::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": p.size, "numbers": p.numbers, "walls": p.walls, "solution": p.solution, "par_s": par_s})
        }
        "trail.step" => {
            let numbers: Vec<usize> = arg(args, "numbers")?;
            let walls: Vec<[usize; 2]> = arg(args, "walls")?;
            if numbers.len() < 2 {
                return Err("a trail has two numbers at least".into());
            }
            json!(trail::step(
                arg(args, "size")?,
                &numbers,
                &walls,
                &arg::<Vec<usize>>(args, "line")?,
                arg(args, "cell")?
            ))
        }
        "trail.is_solved" => {
            let numbers: Vec<usize> = arg(args, "numbers")?;
            let walls: Vec<[usize; 2]> = arg(args, "walls")?;
            json!(trail::is_solved(
                arg(args, "size")?,
                &numbers,
                &walls,
                &arg::<Vec<usize>>(args, "line")?
            ))
        }
        "nonogram.level" => {
            let (p, par_s) = nonogram::level(level_arg(args)?);
            json!({"size": p.size, "rows": p.rows, "cols": p.cols, "picture": p.picture, "par_s": par_s})
        }
        "nonogram.daily" => {
            let (p, par_s) = nonogram::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": p.size, "rows": p.rows, "cols": p.cols, "picture": p.picture, "par_s": par_s})
        }
        "nonogram.check" => {
            let rows: Vec<Vec<usize>> = arg(args, "rows")?;
            let cols: Vec<Vec<usize>> = arg(args, "cols")?;
            let grid: Vec<Vec<i8>> = arg(args, "grid")?;
            if grid.len() != rows.len() || grid.iter().any(|r| r.len() != cols.len()) {
                return Err("grid must be rows × columns".into());
            }
            json!(nonogram::check(&rows, &cols, &grid))
        }
        "cage_maths.level" => {
            let (p, par_s) = cage_maths::level(level_arg(args)?);
            json!({"size": p.size, "cages": p.cages, "solution": p.solution, "par_s": par_s})
        }
        "cage_maths.daily" => {
            let (p, par_s) = cage_maths::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": p.size, "cages": p.cages, "solution": p.solution, "par_s": par_s})
        }
        "cage_maths.check" => {
            let size: usize = arg(args, "size")?;
            let cages: Vec<cage_maths::Cage> = arg(args, "cages")?;
            let grid: Vec<u8> = arg(args, "grid")?;
            if grid.len() != size * size
                || cages
                    .iter()
                    .flat_map(|c| &c.cells)
                    .any(|&k| k >= size * size)
                || cages.iter().any(|c| c.cells.is_empty())
            {
                return Err("grid must be size × size, cages on it".into());
            }
            json!(cage_maths::check(size, &cages, &grid))
        }
        "safe_sweep.level" => {
            let (b, par_s) = safe_sweep::level(level_arg(args)?);
            json!({"rows": b.rows, "cols": b.cols, "start": b.start, "mines": b.mines, "par_s": par_s})
        }
        "safe_sweep.daily" => {
            let (b, par_s) = safe_sweep::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"rows": b.rows, "cols": b.cols, "start": b.start, "mines": b.mines, "par_s": par_s})
        }
        "safe_sweep.open" => {
            let (rows, cols): (usize, usize) = (arg(args, "rows")?, arg(args, "cols")?);
            let mines: Vec<usize> = arg(args, "mines")?;
            let opened: Vec<usize> = arg(args, "opened")?;
            let cell: usize = arg(args, "cell")?;
            if cell >= rows * cols || mines.iter().chain(&opened).any(|&k| k >= rows * cols) {
                return Err("cells must be on the board".into());
            }
            json!(safe_sweep::open(rows, cols, &mines, &opened, cell))
        }
        "light_up.daily" => {
            let (board, par_s) = light_up::daily(
                arg(args, "day")?,
                arg(args, "size")?,
                arg(args, "numbered")?,
            );
            json!({"size": board.size, "cells": board.cells, "par_s": par_s})
        }
        "light_up.check" => {
            let cells: Vec<i8> = arg(args, "cells")?;
            let size: usize = arg(args, "size")?;
            if cells.len() != size * size {
                return Err("cells must be size × size".into());
            }
            json!(light_up::check(
                size,
                &cells,
                &arg::<Vec<usize>>(args, "bulbs")?
            ))
        }
        "light_up.stars" => json!(light_up::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "sudoku.level" => {
            let (p, par_s) = sudoku::level(level_arg(args)?);
            sudoku_json(p, par_s)
        }
        "sudoku.daily" => {
            let (p, par_s) = sudoku::daily(arg(args, "day")?, like_arg(args)?);
            sudoku_json(p, par_s)
        }
        "sudoku.check" => {
            let size: usize = arg(args, "size")?;
            let (br, bc): (usize, usize) = (arg(args, "box_rows")?, arg(args, "box_cols")?);
            let givens: Vec<u8> = arg(args, "givens")?;
            let grid: Vec<u8> = arg(args, "grid")?;
            if !(1..=9).contains(&size) || br * bc != size || size % br != 0 {
                return Err("size is box_rows × box_cols, at most 9".into());
            }
            let n = size * size;
            if givens.len() != n
                || grid.len() != n
                || grid.iter().chain(&givens).any(|&v| v as usize > size)
            {
                return Err("givens and grid must be size × size of 0 to size".into());
            }
            json!(sudoku::check(size, br, bc, &givens, &grid))
        }
        "sudoku.stars" => json!(sudoku::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "nut_sort.level" => nut_json(nut_sort::level(level_arg(args)?)),
        "nut_sort.daily" => nut_json(nut_sort::daily(arg(args, "day")?, like_arg(args)?)),
        "nut_sort.move" => {
            let bolts: nut_sort::Bolts = arg(args, "bolts")?;
            let capacity: usize = arg(args, "capacity")?;
            if capacity == 0 || bolts.iter().any(|b| b.len() > capacity) {
                return Err("a bolt holds at most capacity nuts".into());
            }
            json!(nut_sort::move_nuts(
                &bolts,
                capacity,
                arg(args, "from")?,
                arg(args, "to")?
            ))
        }
        "nut_sort.is_sorted" => json!(nut_sort::is_sorted(
            &arg(args, "bolts")?,
            arg(args, "capacity")?
        )),
        "nut_sort.stars" => json!(nut_sort::stars(arg(args, "par")?, arg(args, "moves")?)),
        "arrow_escape.level" => {
            let (b, par_s) = arrow_escape::level(level_arg(args)?);
            arrow_json(b, par_s)
        }
        "arrow_escape.daily" => {
            let (b, par_s) = arrow_escape::daily(arg(args, "day")?, like_arg(args)?);
            arrow_json(b, par_s)
        }
        "arrow_escape.tap" => {
            let (rows, cols) = dims(args)?;
            let arrows: Vec<arrow_escape::Arrow> = arg(args, "arrows")?;
            if arrows.iter().any(|a| a.cell >= rows * cols) {
                return Err("arrows must be on the board".into());
            }
            json!(
                arrow_escape::tap(rows, cols, &arrows, arg(args, "cell")?)
                    .ok_or("no arrow on that cell")?
            )
        }
        "arrow_escape.stars" => json!(arrow_escape::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "block_fill.pieces" => json!(block_fill::pieces()),
        "block_fill.new_game" => json!(block_fill::new_game(arg(args, "seed")?)),
        "block_fill.place" => {
            let state = block_state(args)?;
            json!(block_fill::place(
                &state,
                arg(args, "hand_index")?,
                arg(args, "cell")?
            )?)
        }
        "block_fill.game_over" => json!(block_fill::game_over(&block_state(args)?)),
        "block_fill.level" => {
            let (seed, target) = block_fill::level(level_arg(args)?);
            json!({"seed": seed, "target": target})
        }
        "block_fill.daily" => {
            let (seed, target) = block_fill::daily(arg(args, "day")?, like_arg(args)?);
            json!({"seed": seed, "target": target})
        }
        "kakuro.level" => {
            let (p, par_s) = kakuro::level(level_arg(args)?);
            kakuro_json(p, par_s)
        }
        "kakuro.daily" => {
            let (p, par_s) = kakuro::daily(arg(args, "day")?, like_arg(args)?);
            kakuro_json(p, par_s)
        }
        "kakuro.check" => {
            let (rows, cols) = dims(args)?;
            let cells: Vec<kakuro::Cell> = arg(args, "cells")?;
            let givens: Vec<u8> = arg(args, "givens")?;
            let grid: Vec<u8> = arg(args, "grid")?;
            let n = rows * cols;
            if cells.len() != n
                || givens.len() != n
                || grid.len() != n
                || grid.iter().chain(&givens).any(|&v| v > 9)
            {
                return Err("cells, givens and grid must be rows × cols, numbers 0 to 9".into());
            }
            json!(kakuro::check(rows, cols, &cells, &givens, &grid))
        }
        "kakuro.stars" => json!(kakuro::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "dominoes.level" => {
            let (p, par_s) = dominoes::level(level_arg(args)?);
            dominoes_json(p, par_s)
        }
        "dominoes.daily" => {
            let (p, par_s) = dominoes::daily(arg(args, "day")?, like_arg(args)?);
            dominoes_json(p, par_s)
        }
        "dominoes.check" => {
            let (rows, cols) = dims(args)?;
            let numbers: Vec<u8> = arg(args, "numbers")?;
            let max_pip: u8 = arg(args, "max_pip")?;
            let placed: Vec<[usize; 2]> = arg(args, "placed")?;
            if max_pip > 9 || numbers.len() != rows * cols || numbers.iter().any(|&v| v > max_pip) {
                return Err("numbers must be rows × cols, 0 to max_pip (at most 9)".into());
            }
            if !placed.iter().all(|&d| dominoes::is_domino(rows, cols, d)) {
                return Err("each domino is two side-by-side cells".into());
            }
            json!(dominoes::check(rows, cols, &numbers, max_pip, &placed))
        }
        "dominoes.stars" => json!(dominoes::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "futoshiki.level" => {
            let (p, par_s) = futoshiki::level(level_arg(args)?);
            futoshiki_json(p, par_s)
        }
        "futoshiki.daily" => {
            let (p, par_s) = futoshiki::daily(arg(args, "day")?, like_arg(args)?);
            futoshiki_json(p, par_s)
        }
        "futoshiki.check" => {
            let n = size_arg(args, 9)?;
            let size = n as u8;
            json!(futoshiki::check(
                n,
                &list_arg(args, "givens", n * n, size)?,
                &list_arg(args, "right", n * n, 2u8)?,
                &list_arg(args, "down", n * n, 2u8)?,
                &list_arg(args, "grid", n * n, size)?
            ))
        }
        "futoshiki.stars" => json!(futoshiki::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "skyscrapers.level" => {
            let (p, par_s) = skyscrapers::level(level_arg(args)?);
            skyscrapers_json(p, par_s)
        }
        "skyscrapers.daily" => {
            let (p, par_s) = skyscrapers::daily(arg(args, "day")?, like_arg(args)?);
            skyscrapers_json(p, par_s)
        }
        "skyscrapers.check" => {
            let n = size_arg(args, 9)?;
            let size = n as u8;
            let p = skyscrapers::Puzzle {
                size: n,
                top: list_arg(args, "top", n, size)?,
                bottom: list_arg(args, "bottom", n, size)?,
                left: list_arg(args, "left", n, size)?,
                right: list_arg(args, "right", n, size)?,
                givens: list_arg(args, "givens", n * n, size)?,
                solution: vec![],
            };
            json!(skyscrapers::check(
                &p,
                &list_arg(args, "grid", n * n, size)?
            ))
        }
        "skyscrapers.stars" => json!(skyscrapers::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "hitori.level" => {
            let (p, par_s) = hitori::level(level_arg(args)?);
            hitori_json(p, par_s)
        }
        "hitori.daily" => {
            let (p, par_s) = hitori::daily(arg(args, "day")?, like_arg(args)?);
            hitori_json(p, par_s)
        }
        "hitori.check" => {
            let n = size_arg(args, 20)?;
            let numbers = list_arg(args, "numbers", n * n, u8::MAX)?;
            json!(hitori::check(
                n,
                &numbers,
                &cells_arg(args, "shaded", n * n)?
            ))
        }
        "hitori.stars" => json!(hitori::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "rectangles.level" => {
            let (p, par_s) = rectangles::level(level_arg(args)?);
            rectangles_json(p, par_s)
        }
        "rectangles.daily" => {
            let (p, par_s) = rectangles::daily(arg(args, "day")?, like_arg(args)?);
            rectangles_json(p, par_s)
        }
        "rectangles.check" => {
            let n = size_arg(args, 11)?;
            let numbers = list_arg(args, "numbers", n * n, u8::MAX)?;
            let rects: Vec<rectangles::Rect> = arg(args, "rects")?;
            if !rects.iter().all(|r| rectangles::on_board(n, r)) {
                return Err("each rectangle must lie on the board".into());
            }
            json!(rectangles::check(n, &numbers, &rects))
        }
        "rectangles.stars" => json!(rectangles::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "tents.level" => {
            let (p, par_s) = tents::level(level_arg(args)?);
            tents_json(p, par_s)
        }
        "tents.daily" => {
            let (p, par_s) = tents::daily(arg(args, "day")?, like_arg(args)?);
            tents_json(p, par_s)
        }
        "tents.check" => {
            let n = size_arg(args, 20)?;
            let p = tents::Puzzle {
                size: n,
                trees: cells_arg(args, "trees", n * n)?,
                row_counts: list_arg(args, "row_counts", n, n as u8)?,
                col_counts: list_arg(args, "col_counts", n, n as u8)?,
                solution: vec![],
            };
            json!(tents::check(&p, &cells_arg(args, "tents", n * n)?))
        }
        "tents.stars" => json!(tents::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "mosaic.level" => {
            let (p, par_s) = mosaic::level(level_arg(args)?);
            mosaic_json(p, par_s)
        }
        "mosaic.daily" => {
            let (p, par_s) = mosaic::daily(arg(args, "day")?, like_arg(args)?);
            mosaic_json(p, par_s)
        }
        "mosaic.check" => {
            let n = size_arg(args, 20)?;
            let clues: Vec<Option<u8>> = arg(args, "clues")?;
            if clues.len() != n * n || clues.iter().flatten().any(|&v| v > 9) {
                return Err("clues must be size × size, each null or 0 to 9".into());
            }
            json!(mosaic::check(
                n,
                &clues,
                &list_arg(args, "grid", n * n, 2u8)?
            ))
        }
        "mosaic.stars" => json!(mosaic::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "unjam.level" => json!(unjam::level(level_arg(args)?)),
        "unjam.daily" => json!(unjam::daily(arg(args, "day")?, like_arg(args)?)),
        "unjam.range" => {
            let (n, vs, walls, pos) = unjam_board(args, "pos")?;
            let i: usize = arg(args, "vehicle")?;
            if i >= vs.len() {
                return Err("no such vehicle".into());
            }
            let (lo, hi) =
                unjam::slide_range(n, &vs, &pos, i, &unjam::occupied(n, &vs, &pos, &walls));
            json!([lo, hi])
        }
        "unjam.slide" => {
            let (n, vs, walls, pos) = unjam_board(args, "pos")?;
            json!(unjam::slide(
                n,
                &vs,
                &walls,
                &pos,
                arg(args, "vehicle")?,
                arg(args, "to")?
            ))
        }
        "unjam.replay" => {
            let (n, vs, walls, start) = unjam_board(args, "start")?;
            json!(unjam::replay(
                n,
                &vs,
                &walls,
                &start,
                &arg::<String>(args, "log")?,
                true
            ))
        }
        "unjam.solve" => {
            let (n, vs, walls, pos) = unjam_board(args, "pos")?;
            json!(unjam::solve(n, &vs, &walls, &pos, 200_000))
        }
        "unjam.stars" => json!(unjam::stars(arg(args, "optimal")?, arg(args, "moves")?)),
        "waterworks.level" => {
            let (b, par_s) = waterworks::level(level_arg(args)?);
            json!({"size": b.size, "tiles": b.tiles, "built": b.built, "route": b.route, "par_s": par_s})
        }
        "waterworks.daily" => {
            let (b, par_s) = waterworks::daily(arg(args, "day")?, like_arg(args)?);
            json!({"size": b.size, "tiles": b.tiles, "built": b.built, "route": b.route, "par_s": par_s})
        }
        "waterworks.check" => {
            let (size, tiles, turns) = waterworks_tiles(args)?;
            json!(waterworks::check(size, &tiles, &turns))
        }
        "waterworks.hint" => {
            let (size, tiles, turns) = waterworks_tiles(args)?;
            let built: Vec<u8> = arg(args, "built")?;
            let route: Vec<usize> = arg(args, "route")?;
            if built.len() != tiles.len() || route.iter().any(|&c| c >= tiles.len()) {
                return Err("built must be size × size, the route on the board".into());
            }
            json!(waterworks::hint(
                &waterworks::Board {
                    size,
                    tiles,
                    built,
                    route
                },
                &turns
            ))
        }
        "waterworks.stars" => json!(waterworks::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "sprint_2048.level" => json!(sprint_2048::level(level_arg(args)?)),
        "sprint_2048.daily" => json!(sprint_2048::daily(arg(args, "day")?, like_arg(args)?)),
        "sprint_2048.new_game" => {
            let (size, seed, four_pct) = sprint_game(args)?;
            json!(sprint_2048::new_game(size, seed, four_pct))
        }
        "sprint_2048.play" => {
            let (size, seed, four_pct) = sprint_game(args)?;
            let state: sprint_2048::State = arg(args, "state")?;
            let dir = sprint_2048::dir_index(&arg::<String>(args, "dir")?)
                .ok_or("dir is up, down, left or right")?;
            if state.board.len() != size * size
                || state
                    .board
                    .iter()
                    .any(|&v| v > 1 << 24 || v & v.wrapping_sub(1) != 0)
            {
                return Err("board must be size × size of 0 or powers of 2".into());
            }
            json!(sprint_2048::play(size, seed, four_pct, &state, dir))
        }
        "sprint_2048.stars" => json!(sprint_2048::stars(arg(args, "par")?, arg(args, "moves")?)),
        "make_24.level" => json!(make_24::level(level_arg(args)?)),
        "make_24.daily" => json!(make_24::daily(arg(args, "day")?, like_arg(args)?)),
        "make_24.solve" => {
            let (numbers, rules) = make_24_rules(args)?;
            json!(make_24::Solver::new(rules).solve(&numbers))
        }
        "make_24.check" => {
            let (numbers, rules) = make_24_rules(args)?;
            match make_24::check(&arg::<String>(args, "answer")?, &numbers, &rules) {
                Ok(steps) => json!({"solved": true, "steps": steps, "code": null, "message": null}),
                Err(e) => {
                    json!({"solved": false, "steps": [], "code": e.code, "message": e.message})
                }
            }
        }
        "make_24.stars" => json!(make_24::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "code_breaker.level" => json!(code_breaker::level(level_arg(args)?)),
        "code_breaker.daily" => json!(code_breaker::daily(arg(args, "day")?, like_arg(args)?)),
        "code_breaker.clue" => {
            let (length, symbols, repeats) = code_rules(args)?;
            let secret: Vec<usize> = arg(args, "secret")?;
            let guess: Vec<usize> = arg(args, "guess")?;
            if !code_breaker::valid_guess(length, symbols, true, &secret) {
                return Err("the secret must be length symbols".into());
            }
            if !code_breaker::valid_guess(length, symbols, true, &guess) {
                return Err(format!("Fill all {length} slots."));
            }
            if !code_breaker::valid_guess(length, symbols, repeats, &guess) {
                return Err("Each symbol at most once: this code has no repeats.".into());
            }
            json!(code_breaker::clue(&secret, &guess))
        }
        "code_breaker.codes_left" => {
            let (length, symbols, repeats) = code_rules(args)?;
            let guesses: Vec<Vec<usize>> = arg(args, "guesses")?;
            let clues: Vec<[usize; 2]> = arg(args, "clues")?;
            if guesses.len() != clues.len()
                || !guesses
                    .iter()
                    .all(|g| code_breaker::valid_guess(length, symbols, true, g))
            {
                return Err("one clue per guess, each guess length symbols".into());
            }
            json!(code_breaker::codes_left(
                length, symbols, repeats, &guesses, &clues
            ))
        }
        "code_breaker.stars" => json!(code_breaker::stars(
            arg(args, "par")?,
            arg(args, "guesses")?
        )),
        "mini_golf.level" => json!(mini_golf::level(level_arg(args)?)),
        "mini_golf.daily" => json!(mini_golf::daily(arg(args, "day")?, like_arg(args)?)),
        "mini_golf.make" => {
            // A day's hole from a seed with an ace on it (null when none came): the server's.
            let made = mini_golf::make_hole(&mut Rng::new(arg(args, "seed")?), arg(args, "many")?);
            json!(made.map(|(hole, ace)| json!({"hole": hole, "ace": ace})))
        }
        "mini_golf.shot" => {
            let hole = golf_hole(args)?;
            let ball: mini_golf::Point = arg(args, "ball")?;
            if !((0.0..=100.0).contains(&ball.x) && (0.0..=140.0).contains(&ball.y)) {
                return Err("the ball must be on the course".into());
            }
            let (tenths, pct) = mini_golf::shot_of(arg(args, "angle")?, arg(args, "power")?);
            let mut out = json!(mini_golf::roll(&hole, ball.x, ball.y, tenths, pct));
            out["angle"] = json!(tenths as f64 / 10.0);
            out["power"] = json!(pct as f64 / 100.0);
            out
        }
        "mini_golf.outcome" => json!(mini_golf::outcome(
            arg(args, "shots")?,
            arg(args, "par")?,
            arg(args, "sunk")?
        )),
        "mini_golf.stars" => json!(mini_golf::stars(arg(args, "par")?, arg(args, "shots")?)),
        "light_toggle.level" => toggle_json(light_toggle::level(level_arg(args)?)),
        "light_toggle.daily" => {
            toggle_json(light_toggle::daily(arg(args, "day")?, like_arg(args)?))
        }
        "light_toggle.tap" => {
            let (n, lights) = toggle_lights(args)?;
            let cell: usize = arg(args, "cell")?;
            if cell >= n * n {
                return Err("cell must be on the board".into());
            }
            let after = light_toggle::tap(n, &lights, cell);
            json!({"solved": light_toggle::is_off(&after), "lights": after})
        }
        "light_toggle.solve" => {
            let (n, lights) = toggle_lights(args)?;
            json!(light_toggle::solve(n, &lights))
        }
        "light_toggle.stars" => json!(light_toggle::stars(arg(args, "par")?, arg(args, "taps")?)),
        "mirrors.level" => mirrors_json(mirrors::level(level_arg(args)?)),
        "mirrors.daily" => mirrors_json(mirrors::daily(arg(args, "day")?, like_arg(args)?)),
        "mirrors.beam" => {
            let (board, slants) = mirrors_board(args)?;
            json!(mirrors::beam(&board, &slants))
        }
        "mirrors.solve" => {
            let (board, slants) = mirrors_board(args)?;
            json!(mirrors::solve(&board, &slants))
        }
        "mirrors.stars" => json!(mirrors::stars(arg(args, "par")?, arg(args, "taps")?)),
        "shape_fit.level" => {
            let (p, par_s) = shape_fit::level(level_arg(args)?);
            shape_json(p, par_s)
        }
        "shape_fit.daily" => {
            let (p, par_s) = shape_fit::daily(arg(args, "day")?, like_arg(args)?);
            shape_json(p, par_s)
        }
        "shape_fit.turned" => {
            let piece: shape_fit::Piece = arg(args, "piece")?;
            if piece.len() > 25 || piece.iter().flatten().any(|&v| v >= 20) {
                return Err("a piece is 25 squares at most, on a 20 × 20".into());
            }
            json!(shape_fit::turned(&piece, arg(args, "turns")?))
        }
        "shape_fit.place" => {
            let (p, placed) = shape_board(args)?;
            let i: usize = arg(args, "piece")?;
            let spot: shape_fit::Spot = arg(args, "spot")?;
            if i >= p.pieces.len() || spot.cell >= p.rows * p.cols {
                return Err("no such piece, or a spot off the board".into());
            }
            json!(shape_fit::place(&p, &placed, i, spot))
        }
        "shape_fit.check" => {
            let (p, placed) = shape_board(args)?;
            json!(shape_fit::check(&p, &placed))
        }
        "shape_fit.stars" => json!(shape_fit::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "brick_jam.level" => json!(brick_jam::level(level_arg(args)?)),
        "brick_jam.daily" => json!(brick_jam::daily(arg(args, "day")?, like_arg(args)?)),
        "brick_jam.reach" => {
            let (b, bricks, out) = jam_board(args)?;
            json!(
                brick_jam::reach(&b, &bricks, out, arg(args, "brick")?)
                    .ok_or("no such brick on the board")?
            )
        }
        "brick_jam.slide" => {
            let (b, bricks, out) = jam_board(args)?;
            json!(brick_jam::slide(&b, &bricks, out, arg(args, "move")?))
        }
        "brick_jam.stars" => json!(brick_jam::stars(arg(args, "par")?, arg(args, "moves")?)),
        _ => return Err(format!("no function `{name}`")),
    })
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
