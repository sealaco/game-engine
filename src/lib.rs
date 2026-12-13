//! The games' rules, written once: pure functions, no clock, no network, no screen. Every caller
//! (the app through WebAssembly, later the server through Python) uses one JSON call:
//! `{"fn": "tube_sort.level", "args": {...}}` → `{"ok": ...}` or `{"error": "..."}`.

pub mod bridges;
pub mod cage_maths;
pub mod half_half;
pub mod light_up;
pub mod nonogram;
pub mod pipe_pairs;
mod rng;
pub mod safe_sweep;
pub mod seeds;
pub mod trail;
pub mod tube_sort;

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

fn level_arg(args: &Value) -> Result<u32, String> {
    let level: u32 = arg(args, "level")?;
    if (1..=LEVELS).contains(&level) {
        Ok(level)
    } else {
        Err(format!("level is 1 to {LEVELS}"))
    }
}

fn check_pipes(dots: &[[usize; 2]], pipes: &pipe_pairs::Pipes) -> Result<(), String> {
    if dots.len() == pipes.len() {
        Ok(())
    } else {
        Err("one pipe per pair".into())
    }
}

fn run(name: &str, args: &Value) -> Result<Value, String> {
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
        "bridges.level" => {
            let (b, par_s) = bridges::level(level_arg(args)?);
            json!({"size": b.size, "islands": b.islands, "edges": b.edges, "crosses": b.crosses, "solution": b.solution, "par_s": par_s})
        }
        "bridges.daily" => {
            let (b, par_s) = bridges::daily(arg(args, "day")?, arg(args, "like")?);
            json!({"size": b.size, "islands": b.islands, "edges": b.edges, "crosses": b.crosses, "solution": b.solution, "par_s": par_s})
        }
        "bridges.toggle" => {
            let crosses: Vec<[usize; 2]> = arg(args, "crosses")?;
            let built: Vec<usize> = arg(args, "bridges")?;
            let link: usize = arg(args, "link")?;
            if link >= built.len() || crosses.iter().flatten().any(|&e| e >= built.len()) {
                return Err("no such link".into());
            }
            json!(bridges::toggle(&crosses, &built, link, 2))
        }
        "bridges.check" => {
            let islands: Vec<[usize; 3]> = arg(args, "islands")?;
            let edges: Vec<[usize; 2]> = arg(args, "edges")?;
            let crosses: Vec<[usize; 2]> = arg(args, "crosses")?;
            let built: Vec<usize> = arg(args, "bridges")?;
            if built.len() != edges.len()
                || edges.iter().flatten().any(|&i| i >= islands.len())
                || islands.is_empty()
            {
                return Err("one count per link".into());
            }
            json!(bridges::check(&islands, &edges, &crosses, &built))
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
