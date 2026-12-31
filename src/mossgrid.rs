//! Mossgrid's own calls: each game's `level`, `daily`, `stars` and the moves and checks its screens
//! make on a board they hold (`tube_sort.pour`, `light_up.check`, `bridges.toggle`…), by the name
//! `<game>.<call>`. The contract's calls (CONTRACT.md) are `contract_call` in `lib.rs`. Mossgrid's answers never
//! change (`tests/mossgrid_snapshot.rs`).

use crate::game::arg;
use crate::rng::Rng;
use crate::*;
use crate::{level_arg, like_arg};
use serde_json::{Value, json};

fn cables_json(p: city_cables::Puzzle, par_s: u32) -> Value {
    json!({"w": p.w, "h": p.h, "cells": p.cells, "caps": p.caps, "budget": p.budget, "best": p.best, "solution": p.solution, "par_s": par_s})
}

/// A City Cables level back from the request (what a screen holds of one).
fn cables_arg(args: &Value) -> Result<city_cables::Puzzle, String> {
    let (w, h): (usize, usize) = (arg(args, "w")?, arg(args, "h")?);
    let cells: Vec<u8> = arg(args, "cells")?;
    let caps: Vec<u32> = arg(args, "caps")?;
    if !(1..=20).contains(&w) || !(1..=20).contains(&h) || cells.len() != w * h || cells.iter().any(|&c| c > city_cables::STATION) || caps.len() != cells.iter().filter(|&&c| c == city_cables::STATION).count() {
        return Err("`cells` is w × h squares of ground 0 to 5, and `caps` a number for each station".into());
    }
    Ok(city_cables::Puzzle { w, h, cells, caps, budget: arg(args, "budget")?, best: 0, solution: vec![] })
}

fn water_json(p: garden_water::Puzzle, par_s: u32) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "heights": p.heights, "spring": p.spring, "drops": p.drops, "plants": p.plants, "need": p.need, "budget": p.budget, "solution": p.solution, "par_s": par_s})
}

/// A Garden Water level back from the request.
fn water_arg(args: &Value) -> Result<garden_water::Puzzle, String> {
    let p = garden_water::Puzzle {
        cols: arg(args, "cols")?,
        rows: arg(args, "rows")?,
        heights: arg(args, "heights")?,
        spring: arg(args, "spring")?,
        drops: arg(args, "drops")?,
        plants: arg(args, "plants")?,
        need: arg(args, "need")?,
        budget: arg(args, "budget")?,
        solution: arg(args, "solution")?,
        fallback: false,
    };
    let cells = p.cols * p.rows;
    if cells == 0 || cells > 64 || p.heights.len() != cells || p.heights.iter().any(|&h| h > garden_water::SPRING_HEIGHT) || p.spring >= cells || p.need.len() != p.plants.len() || p.plants.iter().chain(&p.solution).any(|&c| c >= cells) {
        return Err("a hill of at most 64 squares with a height 0 to 8 for each, a spring, and a need for each plant".into());
    }
    Ok(p)
}

fn rooms_json(p: animal_rooms::Puzzle, par_s: u32) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "room": p.room, "caps": p.caps, "feats": p.feats, "counts": p.counts, "need": p.need, "apart": p.apart, "far": p.far, "fixed": p.fixed, "next": p.next, "solution": p.solution, "par_s": par_s})
}

fn harbour_json(p: harbour::Puzzle) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "cells": p.cells, "flow": p.flow, "boats": p.boats, "docks": p.docks, "best": p.best})
}

/// A Harbour level back from the request (what a screen holds of one), and the boats' positions it asks about.
fn harbour_arg(args: &Value) -> Result<(harbour::Puzzle, Vec<usize>), String> {
    let p = harbour::Puzzle { cols: arg(args, "cols")?, rows: arg(args, "rows")?, cells: arg(args, "cells")?, flow: arg(args, "flow")?, boats: vec![], docks: arg(args, "docks")?, best: 0 };
    let n = p.cols.checked_mul(p.rows).unwrap_or(0);
    let boats: Vec<usize> = arg(args, "boats")?;
    let distinct = |l: &[usize]| l.iter().all(|&c| c < n) && l.iter().enumerate().all(|(i, c)| !l[..i].contains(c));
    if n == 0 || n > harbour::MAX_CELLS || p.cells.len() != n || p.cells.iter().any(|&c| c > harbour::STONE) || p.flow.len() != n || p.flow.iter().any(|&f| !(harbour::STILL..4).contains(&f)) {
        return Err("a grid of at most 64 cells, and for each cell its `cells` kind 0 or 1 and its `flow` -1 to 3".into());
    }
    if !(1..=4).contains(&boats.len()) || p.docks.len() != boats.len() || !distinct(&boats) || !distinct(&p.docks) || boats.iter().chain(&p.docks).any(|&c| p.cells[c] != harbour::WATER) {
        return Err("1 to 4 `boats` and as many `docks`, each on its own water cell".into());
    }
    Ok((p, boats))
}

/// A Paper Colours sheet back from the request: its touching pairs, its areas' colours and how many colours there are.
fn paper_arg(args: &Value) -> Result<(Vec<[u8; 2]>, Vec<u8>, u8), String> {
    let (edges, colours, palette): (Vec<[u8; 2]>, Vec<u8>, u8) = (arg(args, "edges")?, arg(args, "colours")?, arg(args, "palette")?);
    let n = colours.len();
    if !(1..=paper_colours::MAX_AREAS).contains(&n) || !(2..=paper_colours::MAX_COLOURS as u8).contains(&palette) || colours.iter().any(|&c| c >= palette) || edges.iter().any(|e| e.iter().any(|&a| a as usize >= n)) {
        return Err("1 to 21 `colours` each below `palette` (2 to 5), and `edges` between areas".into());
    }
    Ok((edges, colours, palette))
}

fn paper_fold_json(p: paper_fold::Puzzle) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "paper": p.paper, "creases": p.creases, "target": p.target, "best": p.best})
}

/// A Paper Fold level back from the request (what a screen holds of one), and the folds made so far.
fn paper_fold_arg(args: &Value) -> Result<(paper_fold::Puzzle, Vec<paper_fold::Fold>), String> {
    let p = paper_fold::Puzzle { cols: arg(args, "cols")?, rows: arg(args, "rows")?, paper: arg(args, "paper")?, creases: arg(args, "creases")?, target: arg(args, "target")?, best: 0 };
    let n = p.cols.checked_mul(p.rows).unwrap_or(0);
    let t = &p.target;
    let folds: Vec<paper_fold::Fold> = arg(args, "folds")?;
    if n == 0 || n > paper_fold::MAX_CELLS || p.paper.len() != n || p.paper.iter().any(|&c| c > 1 + paper_fold::STRIPES) {
        return Err("a table of at most 36 squares, and for each `paper` 0 to 4".into());
    }
    if p.creases.len() > 8 || p.creases.iter().any(|c| c.at == 0 || c.at >= if c.vertical { p.cols } else { p.rows }) {
        return Err("at most 8 `creases`, each inside the table".into());
    }
    if t.cols > p.cols || t.rows > p.rows || t.cells.len() != t.cols * t.rows || folds.len() > 64 {
        return Err("a `target` that fits the table, and at most 64 `folds`".into());
    }
    Ok((p, folds))
}

fn block_json(p: rolling_block::Puzzle) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "cells": p.cells, "group": p.group, "start": p.start, "goal": p.goal, "up": p.up, "best": p.best})
}

/// A Rolling Block level back from the request, and the block's position it asks about (x, y, how it lies, the bridges raised).
fn block_arg(args: &Value) -> Result<(rolling_block::Puzzle, rolling_block::State), String> {
    let p = rolling_block::Puzzle { cols: arg(args, "cols")?, rows: arg(args, "rows")?, cells: arg(args, "cells")?, group: arg(args, "group")?, start: arg(args, "start")?, goal: arg(args, "goal")?, up: arg(args, "up")?, best: 0 };
    let n = p.cols.checked_mul(p.rows).unwrap_or(0);
    if n == 0 || p.cols > 16 || p.rows > 16 || p.cells.len() != n || p.group.len() != n || p.cells.iter().any(|&c| c > rolling_block::BRIDGE) || p.group.iter().any(|&g| g as usize >= rolling_block::GROUPS) || p.start >= n || p.goal >= n || p.up >> rolling_block::GROUPS != 0 {
        return Err("a floor of at most 16 × 16 tiles, with for each its `cells` kind 0 to 6 and its `group` 0 or 1".into());
    }
    let at: Vec<i32> = arg(args, "state")?;
    let [x, y, o, mask] = at[..] else { return Err("`state` is [x, y, how it lies 0 to 2, bridges raised]".into()) };
    if !(0..p.cols as i32).contains(&x) || !(0..p.rows as i32).contains(&y) || !(0..3).contains(&o) || mask < 0 || mask >> rolling_block::GROUPS != 0 {
        return Err("`state` is [x, y, how it lies 0 to 2, bridges raised] on the floor".into());
    }
    Ok((p, rolling_block::State { x, y, o: o as u8, mask: mask as u8 }))
}

/// An Animal Rooms level back from the request.
fn rooms_arg(args: &Value) -> Result<animal_rooms::Puzzle, String> {
    let k = animal_rooms::KINDS;
    let p = animal_rooms::Puzzle {
        cols: arg(args, "cols")?,
        rows: arg(args, "rows")?,
        room: arg(args, "room")?,
        caps: arg(args, "caps")?,
        feats: arg(args, "feats")?,
        counts: arg(args, "counts")?,
        need: arg(args, "need")?,
        apart: arg(args, "apart")?,
        far: arg(args, "far")?,
        fixed: arg(args, "fixed")?,
        next: arg(args, "next")?,
        solution: vec![],
    };
    let rooms = p.caps.len();
    let kinds = |l: &[[usize; 2]]| l.iter().all(|a| a[0] < k && a[1] < k);
    if p.room.len() != p.cols * p.rows || p.room.iter().any(|&r| r >= rooms) || p.feats.len() != rooms || p.counts.len() != k || p.need.len() != k || p.need.iter().any(|&n| !(-1..animal_rooms::FEATURES as i32).contains(&n)) {
        return Err("a floor plan of rooms, each with places and features, and a count and need for each of the 6 kinds".into());
    }
    if !kinds(&p.apart) || !kinds(&p.far) || p.fixed.iter().any(|f| f[0] >= rooms || f[1] >= k) || p.next.iter().any(|n| n[0] >= rooms || n[1] >= rooms) {
        return Err("clues name rooms and kinds that exist".into());
    }
    Ok(p)
}

fn suitcase_json(p: suitcase::Puzzle, par_s: u32) -> Value {
    json!({"w": p.w, "h": p.h, "things": p.things, "solution": p.solution, "par_s": par_s})
}

/// A Suitcase level back from the request (its size and things), and the things put in so far.
fn suitcase_arg(args: &Value) -> Result<(suitcase::Puzzle, Vec<suitcase::Put>), String> {
    let p = suitcase::Puzzle { w: arg(args, "w")?, h: arg(args, "h")?, things: arg(args, "things")?, solution: vec![] };
    if !(1..=8).contains(&p.w) || !(1..=8).contains(&p.h) || p.things.len() > 16 || p.things.iter().any(|&k| k >= suitcase::KINDS.len()) {
        return Err("a case 1 to 8 squares each way, and at most 16 things of the 10 kinds".into());
    }
    Ok((p, arg(args, "puts")?))
}

fn four_json(p: four_colours::Puzzle, par_s: u32) -> Value {
    json!({"n": p.n, "rows": four_colours::rows(&p), "edges": p.edges, "fixed": p.fixed, "solution": p.solution, "grade": p.grade, "par_s": par_s})
}

/// A Night Flight level for the board: the map's size and the length that makes a flight long, the cities, the flights that may be opened
/// (`pairs`: the two cities and what it counts) and which of them cross (`cross`: hex text, a bit for each two flights, `night_flight::cross_hex`).
fn night_json(p: night_flight::Puzzle, par_s: u32) -> Value {
    let pairs: Vec<[usize; 3]> = p.pairs.iter().map(|q| [q.a, q.b, q.worth as usize]).collect();
    let answer: Vec<[usize; 2]> = p.solution.iter().map(|&i| [p.pairs[i].a, p.pairs[i].b]).collect();
    json!({"w": night_flight::W, "h": night_flight::H, "long": night_flight::LONG, "pts": p.pts, "need": p.need, "pairs": pairs, "cross": night_flight::cross_hex(&p), "solution": answer, "grade": p.grade, "effort": p.effort, "par_s": par_s})
}

/// A Night Flight level back from the request (the cities and their numbers), and the flights open.
fn night_arg(args: &Value) -> Result<(Vec<[i64; 2]>, Vec<u8>, Vec<[usize; 2]>), String> {
    let (pts, need): (Vec<[i64; 2]>, Vec<u8>) = (arg(args, "pts")?, arg(args, "need")?);
    let flights: Vec<[usize; 2]> = arg(args, "flights")?;
    let n = pts.len();
    if !(2..=20).contains(&n) || need.len() != n || need.iter().any(|&v| v > 40) || pts.iter().any(|p| !(0..=night_flight::W).contains(&p[0]) || !(0..=night_flight::H).contains(&p[1])) {
        return Err("2 to 20 cities on the map, and a number 0 to 40 for each".into());
    }
    if flights.len() > n * (n - 1) / 2 || flights.iter().any(|&[a, b]| a >= n || b >= n || a == b) || (0..flights.len()).any(|i| (0..i).any(|j| flights[i] == flights[j] || flights[i] == [flights[j][1], flights[j][0]])) {
        return Err("`flights` are pairs of two different cities, each pair once".into());
    }
    Ok((pts, need, flights))
}

fn cats_json(p: cats::Puzzle, par_s: u32) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "walls": p.walls, "cats": p.cats, "need": p.need, "flowers": p.flowers, "solution": p.solution, "par_s": par_s})
}

/// A Cats level back from the request (what a screen holds of one) and the gardens the player has (`own`); `solution` is read only for a hint.
fn cats_arg(args: &Value, with_solution: bool) -> Result<(cats::Puzzle, Vec<i8>), String> {
    let p = cats::Puzzle {
        cols: arg(args, "cols")?,
        rows: arg(args, "rows")?,
        walls: arg(args, "walls")?,
        cats: arg(args, "cats")?,
        need: arg(args, "need")?,
        flowers: arg(args, "flowers")?,
        solution: if with_solution { arg(args, "solution")? } else { vec![] },
    };
    let own: Vec<i8> = arg(args, "own")?;
    let cells = p.cols * p.rows;
    if !(1..=20).contains(&p.cols) || !(1..=20).contains(&p.rows) || !(1..=cats::MAX_CATS).contains(&p.cats.len()) || p.need.len() != p.cats.len() {
        return Err("a lawn up to 20 × 20 with 1 to 16 cats, and a number for each cat".into());
    }
    let mut taken = vec![false; cells];
    for &c in p.walls.iter().chain(&p.cats).chain(&p.flowers) {
        if c >= cells || std::mem::replace(&mut taken[c], true) {
            return Err("hedges, cats and flowers are different cells of the lawn".into());
        }
    }
    let gardens = -1..p.cats.len() as i8;
    if own.len() != cells || own.iter().any(|g| !gardens.contains(g)) || (with_solution && (p.solution.len() != cells || p.solution.iter().any(|g| !gardens.contains(g)))) {
        return Err("`own` (and `solution`) say for each cell its cat's number, or -1".into());
    }
    Ok((p, own))
}

fn snakes_json(p: snakes::Puzzle, par_s: u32) -> Value {
    json!({"cols": p.cols, "rows": p.rows, "holes": p.holes, "snakes": p.snakes, "free": p.free, "depth": p.depth, "par_s": par_s})
}

/// A Snakes level back from the request (what a screen holds of one), and which snakes have left.
fn snakes_arg(args: &Value) -> Result<(snakes::Puzzle, Vec<bool>), String> {
    let p = snakes::Puzzle { cols: arg(args, "cols")?, rows: arg(args, "rows")?, holes: vec![], snakes: arg(args, "snakes")?, free: 0, depth: 0 };
    let gone: Vec<bool> = arg(args, "gone")?;
    let side = |c: usize, d: usize| (c / p.cols).abs_diff(d / p.cols) + (c % p.cols).abs_diff(d % p.cols) == 1;
    if !(1..=20).contains(&p.cols) || !(1..=20).contains(&p.rows) || p.snakes.len() > 80 || gone.len() != p.snakes.len() {
        return Err("a board up to 20 × 20, up to 80 snakes, and `gone` says for each whether it has left".into());
    }
    if p.snakes.iter().any(|s| s.len() < 2 || s.iter().any(|&c| c >= p.cols * p.rows) || s.windows(2).any(|w| !side(w[0], w[1]))) {
        return Err("each snake is two or more cells of the board, one touching the next".into());
    }
    Ok((p, gone))
}

fn light_json(p: colour_light::Puzzle, par_s: u32) -> Value {
    let lamps: Vec<[i32; 4]> = p.lamps.iter().map(|l| [l.x, l.y, l.dx, l.dy]).collect();
    json!({"w": p.w, "h": p.h, "walls": p.walls, "lamps": lamps, "beams": colour_light::beams(&p), "flowers": p.flowers, "off": p.off, "solution": p.solution, "par_s": par_s})
}

/// A Colour Light level back from the request (what a screen holds of one); `solution` is read only for a hint.
fn light_arg(args: &Value, with_solution: bool) -> Result<colour_light::Puzzle, String> {
    let (w, h): (usize, usize) = (arg(args, "w")?, arg(args, "h")?);
    let lamps: Vec<[i32; 4]> = arg(args, "lamps")?;
    let p = colour_light::Puzzle {
        w,
        h,
        walls: arg(args, "walls")?,
        lamps: lamps.iter().map(|&[x, y, dx, dy]| colour_light::Lamp { x, y, dx, dy }).collect(),
        flowers: arg(args, "flowers")?,
        off: arg(args, "off")?,
        solution: if with_solution { arg(args, "solution")? } else { vec![] },
    };
    let cells = w * h;
    let on_bed = |l: &colour_light::Lamp| (0..w as i32).contains(&l.x) && (0..h as i32).contains(&l.y);
    let margin = |l: &colour_light::Lamp| (-1..=w as i32).contains(&l.x) && (-1..=h as i32).contains(&l.y);
    if !(1..=20).contains(&w) || !(1..=20).contains(&h) || p.walls.iter().any(|&c| c >= cells) || p.flowers.iter().any(|&(c, need)| c >= cells || !(1..7).contains(&need)) {
        return Err("a bed of w × h squares, walls and flowers on it, and a mix 1 to 6 for each flower".into());
    }
    if p.lamps.iter().any(|l| !(on_bed(l) || margin(l)) || l.dx.abs() + l.dy.abs() != 1) || (with_solution && (p.solution.len() != p.lamps.len() || p.solution.iter().any(|&c| c >= colour_light::COLOURS as u8))) {
        return Err("lamps on the bed or in its margin, each facing along a row or column".into());
    }
    Ok(p)
}

/// A Colour Light player's colours: one 0 to 3 for each lamp.
fn light_colours(args: &Value, lamps: usize) -> Result<Vec<u8>, String> {
    let colours: Vec<u8> = arg(args, "colours")?;
    if colours.len() != lamps || colours.iter().any(|&c| c >= colour_light::COLOURS as u8) {
        return Err("`colours` is a number 0 to 3 for each lamp".into());
    }
    Ok(colours)
}

fn lighthouses_json(p: lighthouses::Puzzle, par_s: u32) -> Value {
    json!({"w": p.w, "h": p.h, "rocks": p.rocks, "towers": p.towers, "ships": p.ships, "houses": p.houses, "solution": p.solution, "start": p.start, "grade": p.grade, "par_s": par_s})
}

/// A Lighthouses level back from the request, with the lighthouses' directions: all that a check or a hint needs.
fn lighthouses_arg(args: &Value) -> Result<(lighthouses::Puzzle, Vec<u8>), String> {
    let p = lighthouses::Puzzle {
        w: arg(args, "w")?,
        h: arg(args, "h")?,
        rocks: arg(args, "rocks")?,
        towers: arg(args, "towers")?,
        ships: arg(args, "ships")?,
        houses: arg(args, "houses")?,
        solution: vec![],
        start: vec![],
        grade: 0,
    };
    let dirs: Vec<u8> = arg(args, "dirs")?;
    if !(1..=20).contains(&p.w) || !(1..=20).contains(&p.h) || p.ships.len() > 32 || p.houses.len() > 32 || dirs.len() != p.towers.len() || dirs.iter().any(|&d| d > 7) {
        return Err("a board up to 20 × 20, up to 32 ships and 32 houses, and a direction 0 to 7 for each lighthouse".into());
    }
    if [&p.rocks, &p.towers, &p.ships, &p.houses].into_iter().flatten().any(|&c| c >= p.w * p.h) {
        return Err("rocks, lighthouses, ships and houses are cells of the board".into());
    }
    Ok((p, dirs))
}

fn nut_json((bolts, capacity, par): (nut_sort::Bolts, usize, usize)) -> Value {
    json!({"bolts": bolts, "capacity": capacity, "par": par})
}

fn kakuro_json(p: kakuro::Puzzle, par_s: u32) -> Value {
    json!({"rows": p.rows, "cols": p.cols, "cells": p.cells, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

fn dominoes_json(p: dominoes::Puzzle, par_s: u32) -> Value {
    json!({"rows": p.rows, "cols": p.cols, "numbers": p.numbers, "max_pip": p.max_pip, "solution": p.solution, "par_s": par_s})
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

fn train_tracks_json(p: train_tracks::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "entry": p.entry, "exit": p.exit, "row_counts": p.row_counts, "col_counts": p.col_counts, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

fn mosaic_json(p: mosaic::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "clues": p.clues, "solution": p.solution, "par_s": par_s})
}

fn slitherlink_json(p: slitherlink::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "clues": p.clues, "solution": p.solution, "par_s": par_s})
}

fn nurikabe_json(p: nurikabe::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "clues": p.clues, "solution": p.solution, "par_s": par_s})
}

/// A Four Tiles board from the request: its side and each square's area.
fn tiles_arg(args: &Value) -> Result<(usize, Vec<usize>), String> {
    let n = size_arg(args, 12)?;
    let area: Vec<usize> = arg(args, "area")?;
    if area.len() != n * n || area.iter().any(|&a| a >= n * n) {
        return Err("`area` is a number for each square, below size × size".into());
    }
    Ok((n, area))
}

fn fillomino_json(p: fillomino::Puzzle, par_s: u32) -> Value {
    json!({"size": p.size, "givens": p.givens, "solution": p.solution, "par_s": par_s})
}

/// The answer of a `solve`: how many solutions there are (`count`, 2 for two or more), the first, and whether
/// the search finished (it does for every puzzle the engine makes).
fn solved_json<T: serde::Serialize>(found: &[T], done: bool) -> Value {
    json!({"count": found.len(), "solution": found.first(), "done": done})
}

/// Solver steps a `solve` call may take.
const SOLVE_NODES: usize = 200_000;

/// A puzzle's numbers from the request: one per cell of a board of `n` × `n`, each null or 0 to `most`.
fn clues_arg(args: &Value, n: usize, most: u8) -> Result<Vec<Option<u8>>, String> {
    let clues: Vec<Option<u8>> = arg(args, "clues")?;
    if clues.len() != n * n || clues.iter().flatten().any(|&v| v > most) {
        return Err(format!(
            "clues must be size × size, each null or 0 to {most}"
        ));
    }
    Ok(clues)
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

/// One of Mossgrid's calls; an error for a name it doesn't know.
pub(crate) fn run(name: &str, args: &Value) -> Result<Value, String> {
    Ok(match name {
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
        "sudoku.puzzle" => {
            let number: u32 = arg(args, "number")?;
            json!(sudoku::puzzle(arg(args, "difficulty")?, number))
        }
        "sudoku.check" => {
            let givens: Vec<u8> = list_arg(args, "givens", 81, 9)?;
            json!(sudoku::check(&givens, &list_arg(args, "grid", 81, 9)?))
        }
        "sudoku.stars" => json!(sudoku::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "chess.view" => json!(chess::view_at(&arg(args, "puzzle")?, arg(args, "at")?)?),
        "chess.move" => {
            let text: String = arg(args, "move")?;
            json!(chess::play(&arg(args, "puzzle")?, arg(args, "at")?, &text)?)
        }
        "chess.start" => json!(chess::START),
        "chess.rated" => json!(chess::rated(
            arg(args, "rating")?,
            arg(args, "played")?,
            arg(args, "puzzle")?,
            arg(args, "won")?
        )),
        "cup_pong.start" => json!(cup_pong::start(arg(args, "seed")?, arg(args, "first")?)),
        "cup_pong.view" => json!(cup_pong::view(&arg(args, "state")?)),
        "cup_pong.play" => json!(cup_pong::play(&arg(args, "state")?, arg(args, "player")?, &arg(args, "move")?)?),
        "penalties.start" => json!(penalties::start(arg(args, "seed")?, arg(args, "first")?)),
        "penalties.view" => json!(penalties::view(&arg(args, "state")?)),
        "penalties.commit" => json!(penalties::commit(&arg(args, "choice")?, &arg::<String>(args, "salt")?)?),
        "penalties.spread" => json!(penalties::spread(arg(args, "power")?)),
        "penalties.play" => json!(penalties::play(&arg(args, "state")?, arg(args, "player")?, &arg(args, "move")?)?),
        "checkers.start" => json!(checkers::start(arg(args, "light_first")?)),
        "checkers.view" => json!(checkers::view(&arg(args, "state")?)?),
        "checkers.play" => json!(checkers::play(&arg(args, "state")?, &arg::<Vec<u8>>(args, "path")?)?),
        "checkers.reply" => json!(checkers::reply(&arg(args, "state")?, arg(args, "level")?, arg(args, "seed")?)?),
        "tawla.start" => json!(tawla::start(arg(args, "seed")?, arg(args, "first")?, arg(args, "to")?)?),
        "tawla.view" => json!(tawla::view(&arg(args, "state")?, &arg::<Vec<tawla::Step>>(args, "steps")?)?),
        "tawla.play" => json!(tawla::play(&arg(args, "state")?, arg(args, "player")?, &arg::<tawla::Move>(args, "move")?)?),
        "pool.table" => json!(pool::table()),
        "pool.start" => json!(pool::start(arg(args, "seed")?, arg(args, "first")?)),
        "pool.view" => json!(pool::view(&arg(args, "state")?)),
        "pool.place" => json!(pool::placed(&arg(args, "state")?, arg(args, "x")?, arg(args, "y")?)),
        "pool.play" => json!(pool::play(&arg(args, "state")?, arg(args, "player")?, &arg::<pool::Move>(args, "move")?)?),
        "go.play" => json!(go::play(&arg(args, "puzzle")?, arg(args, "at")?)?),
        "go.hint" => json!(go::hint(&arg(args, "puzzle")?)?),
        "go.stars" => json!(go::stars(arg(args, "misses")?)),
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
        "pearls.level" => {
            let (p, par_s) = pearls::level(level_arg(args)?);
            json!({"size": p.size, "pearls": p.pearls, "solution": p.solution, "par_s": par_s})
        }
        "pearls.daily" => {
            let (p, par_s) = pearls::daily(arg(args, "day")?, like_arg(args)?);
            json!({"size": p.size, "pearls": p.pearls, "solution": p.solution, "par_s": par_s})
        }
        "pearls.check" => {
            let n = size_arg(args, 12)?;
            json!(pearls::check(n, &list_arg(args, "pearls", n * n, 2u8)?, &list_arg(args, "loops", n * n, 15u8)?))
        }
        "battleships.level" => {
            let (p, par_s) = battleships::level(level_arg(args)?);
            json!({"size": p.size, "fleet": p.fleet, "row_counts": p.row_counts, "col_counts": p.col_counts, "givens": p.givens, "solution": p.solution, "par_s": par_s})
        }
        "battleships.daily" => {
            let (p, par_s) = battleships::daily(arg(args, "day")?, like_arg(args)?);
            json!({"size": p.size, "fleet": p.fleet, "row_counts": p.row_counts, "col_counts": p.col_counts, "givens": p.givens, "solution": p.solution, "par_s": par_s})
        }
        "battleships.check" => {
            let n = size_arg(args, 12)?;
            let (rows, cols) = (list_arg(args, "row_counts", n, n as u8)?, list_arg(args, "col_counts", n, n as u8)?);
            json!(battleships::check(n, &arg::<Vec<usize>>(args, "fleet")?, &rows, &cols, &cells_arg(args, "parts", n * n)?))
        }
        "galaxies.level" => {
            let (p, par_s) = galaxies::level(level_arg(args)?);
            json!({"size": p.size, "stars": p.stars, "solution": p.solution, "par_s": par_s})
        }
        "galaxies.daily" => {
            let (p, par_s) = galaxies::daily(arg(args, "day")?, like_arg(args)?);
            json!({"size": p.size, "stars": p.stars, "solution": p.solution, "par_s": par_s})
        }
        "galaxies.check" => {
            let n = size_arg(args, 12)?;
            let stars: Vec<galaxies::Star> = arg(args, "stars")?;
            let owner: Vec<Option<usize>> = arg(args, "owner")?;
            if owner.len() != n * n || owner.iter().flatten().any(|&s| s >= stars.len()) || stars.iter().any(|s| s.y > 2 * n - 2 || s.x > 2 * n - 2) {
                return Err("stars on the board, and a star or null for each cell".into());
            }
            json!(galaxies::check(n, &stars, &owner))
        }
        "four_colours.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = four_colours::level(level);
            four_json(p, par_s)
        }
        "four_colours.daily" => {
            let (p, par_s) = four_colours::daily(arg(args, "day")?, like_arg(args)?);
            four_json(p, par_s)
        }
        "four_colours.check" => {
            let edges: Vec<[usize; 2]> = arg(args, "edges")?;
            let paint: Vec<i8> = arg(args, "paint")?;
            if edges.iter().any(|e| e[0] >= paint.len() || e[1] >= paint.len()) || paint.iter().any(|&c| !(-1..4).contains(&c)) {
                return Err("edges between areas that exist, and a paint 0 to 3 (or -1) for each".into());
            }
            let c = four_colours::check(&edges, &paint);
            json!({"clash": c.clash, "full": c.full, "solved": c.solved})
        }
        "night_flight.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = night_flight::level(level);
            night_json(p, par_s)
        }
        "night_flight.daily" => {
            let (p, par_s) = night_flight::daily(arg(args, "day")?, like_arg(args)?);
            night_json(p, par_s)
        }
        "night_flight.check" => {
            let (pts, need, flights) = night_arg(args)?;
            let c = night_flight::check(&pts, &need, &flights);
            json!({"sum": c.sum, "linked": c.linked, "clash": c.clash, "solved": c.solved})
        }
        "night_flight.hint" => {
            let (pts, need, flights) = night_arg(args)?;
            let solution: Vec<[usize; 2]> = arg(args, "solution")?;
            if solution.iter().any(|&[a, b]| a >= pts.len() || b >= pts.len()) {
                return Err("the stored answer's flights are between cities that exist".into());
            }
            json!(night_flight::hint(&pts, &need, &solution, &flights).map(|h| json!({"a": h.a, "b": h.b, "open": h.open})))
        }
        "untangle.level" => {
            let (p, par_s) = untangle::level(level_arg(args)?);
            json!({"knots": p.knots, "strings": p.strings, "solution": p.solution, "par_s": par_s})
        }
        "untangle.daily" => {
            let (p, par_s) = untangle::daily(arg(args, "day")?, like_arg(args)?);
            json!({"knots": p.knots, "strings": p.strings, "solution": p.solution, "par_s": par_s})
        }
        "untangle.check" => {
            let knots: Vec<[i64; 2]> = arg(args, "knots")?;
            let strings: Vec<[usize; 2]> = arg(args, "strings")?;
            if knots.iter().flatten().any(|v| !(0..=untangle::SIDE).contains(v)) || strings.iter().any(|s| s[0] == s[1] || s.iter().any(|&k| k >= knots.len())) {
                return Err("knots are on the board, and a string joins two of them".into());
            }
            json!(untangle::check(&knots, &strings))
        }
        "city_cables.level" => {
            let (p, par_s) = city_cables::level(level_arg(args)?);
            cables_json(p, par_s)
        }
        "city_cables.daily" => {
            let (p, par_s) = city_cables::daily(arg(args, "day")?, like_arg(args)?);
            cables_json(p, par_s)
        }
        "city_cables.check" => {
            let p = cables_arg(args)?;
            let laid: Vec<[usize; 2]> = arg(args, "cables")?;
            json!(city_cables::check(&p, &laid))
        }
        "animal_rooms.level" => {
            let (p, par_s) = animal_rooms::level(level_arg(args)?);
            rooms_json(p, par_s)
        }
        "animal_rooms.daily" => {
            let (p, par_s) = animal_rooms::daily(arg(args, "day")?, like_arg(args)?);
            rooms_json(p, par_s)
        }
        "garden_water.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = garden_water::level(level);
            water_json(p, par_s)
        }
        "garden_water.check" => json!(garden_water::check(&water_arg(args)?, &arg::<Vec<usize>>(args, "dug")?)),
        "garden_water.hint" => json!(garden_water::hint(&water_arg(args)?, &arg::<Vec<usize>>(args, "dug")?)),
        "suitcase.kinds" => json!(suitcase::KINDS.iter().enumerate().map(|(i, k)| json!({"cells": [suitcase::shape(i, 0), suitcase::shape(i, 1)], "fragile": k.fragile, "turns": k.turns})).collect::<Vec<_>>()),
        "suitcase.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = suitcase::level(level);
            suitcase_json(p, par_s)
        }
        "suitcase.drop" => {
            let (p, puts) = suitcase_arg(args)?;
            if !suitcase::check(&p, &puts).valid {
                return Err("`puts` is a game that could be played".into());
            }
            match suitcase::drop(&p, &puts, arg(args, "thing")?, arg(args, "turn")?, arg(args, "x")?) {
                Ok(y) => json!({"y": y}),
                Err(why) => json!({"refused": why}),
            }
        }
        "suitcase.check" => {
            let (p, puts) = suitcase_arg(args)?;
            json!(suitcase::check(&p, &puts))
        }
        "suitcase.hint" => {
            let (p, puts) = suitcase_arg(args)?;
            if !suitcase::check(&p, &puts).valid {
                return Err("`puts` is a game that could be played".into());
            }
            json!(suitcase::hint(&p, &puts))
        }
        "animal_rooms.check" => {
            let p = rooms_arg(args)?;
            let put: Vec<Vec<usize>> = arg(args, "put")?;
            if put.len() != p.caps.len() || put.iter().any(|r| r.len() != animal_rooms::KINDS) {
                return Err("`put` is a list of numbers for each kind, for each room".into());
            }
            json!(animal_rooms::check(&p, &put))
        }
        "harbour.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            harbour_json(harbour::level(level))
        }
        "harbour.swipe" => {
            let (p, boats) = harbour_arg(args)?;
            let (boat, dir): (usize, usize) = (arg(args, "boat")?, arg(args, "dir")?);
            if boat >= boats.len() || dir > 3 {
                return Err("`boat` is one of the boats and `dir` 0 to 3".into());
            }
            match harbour::swipe(&p, &boats, boat, dir) {
                Some(m) => json!({"path": m.path, "boats": m.boats, "solved": m.solved}),
                None => Value::Null,
            }
        }
        "harbour.hint" => {
            let (p, boats) = harbour_arg(args)?;
            json!(harbour::hint(&p, &boats).map(|(boat, dir, rests)| json!({"boat": boat, "dir": dir, "rests": rests})))
        }
        "harbour.stars" => json!(tube_sort::stars(arg(args, "best")?, arg(args, "moves")?)),
        "rolling_block.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            block_json(rolling_block::level(level))
        }
        "rolling_block.step" => {
            let (p, s) = block_arg(args)?;
            let dir: usize = arg(args, "dir")?;
            if dir > 3 {
                return Err("`dir` is 0 to 3".into());
            }
            let m = rolling_block::step(&p, &s, dir);
            let fall = m.fall.map(|f| if f == rolling_block::Fall::Weak { "weak" } else { "off" });
            json!({"to": [m.to.x, m.to.y, m.to.o, m.to.mask], "fall": fall, "solved": m.solved})
        }
        "rolling_block.hint" => {
            let (p, s) = block_arg(args)?;
            json!(rolling_block::hint(&p, &s))
        }
        "rolling_block.stars" => json!(rolling_block::stars(arg(args, "best")?, arg(args, "moves")?)),
        "paper_fold.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            paper_fold_json(paper_fold::level(level))
        }
        "paper_fold.play" => {
            let (p, folds) = paper_fold_arg(args)?;
            json!(paper_fold::play(&p, &folds))
        }
        "paper_fold.hint" => {
            let (p, folds) = paper_fold_arg(args)?;
            json!(paper_fold::hint(&p, &folds))
        }
        "paper_fold.stars" => json!(tube_sort::stars(arg(args, "best")?, arg(args, "moves")?)),
        "paper_colours.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            json!(paper_colours::level(level))
        }
        "paper_colours.tap" => {
            let (edges, colours, palette) = paper_arg(args)?;
            json!(paper_colours::tap(&edges, &colours, palette, arg(args, "area")?, arg(args, "colour")?))
        }
        "paper_colours.hint" => {
            let (edges, colours, palette) = paper_arg(args)?;
            json!(paper_colours::hint(&edges, &colours, palette))
        }
        "paper_colours.stars" => json!(paper_colours::stars(arg(args, "best")?, arg(args, "taps")?)),
        "colour_light.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = colour_light::level(level);
            light_json(p, par_s)
        }
        "colour_light.check" => {
            let p = light_arg(args, false)?;
            let c = colour_light::check(&p, &light_colours(args, p.lamps.len())?);
            json!({"mix": c.mix, "open": c.open, "solved": c.solved})
        }
        "colour_light.hint" => {
            let p = light_arg(args, true)?;
            let colours = light_colours(args, p.lamps.len())?;
            json!(colour_light::hint(&p, &colours).map(|h| json!({"lamp": h.lamp, "colour": h.colour, "flower": h.flower})))
        }
        "lighthouses.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = lighthouses::level(level);
            lighthouses_json(p, par_s)
        }
        "lighthouses.check" => {
            let (p, dirs) = lighthouses_arg(args)?;
            let c = lighthouses::check(p.w, p.h, &p.rocks, &p.towers, &p.ships, &p.houses, &dirs);
            json!({"beams": c.beams, "ships_lit": c.ships_lit, "houses_lit": c.houses_lit, "solved": c.solved})
        }
        "lighthouses.hint" => {
            let (p, dirs) = lighthouses_arg(args)?;
            json!(lighthouses::hint(&p, &dirs).map(|f| json!({"tower": f.tower, "dir": f.dir, "cells": f.cells})))
        }
        "snakes.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = snakes::level(level);
            snakes_json(p, par_s)
        }
        "snakes.daily" => {
            let (p, par_s) = snakes::daily(arg(args, "day")?, like_arg(args)?);
            snakes_json(p, par_s)
        }
        "snakes.check" => {
            let (p, gone) = snakes_arg(args)?;
            let c = snakes::check(&p, &gone);
            json!({"by": c.by, "reach": c.reach, "free": c.free, "solved": c.solved})
        }
        "snakes.hint" => {
            let (p, gone) = snakes_arg(args)?;
            json!(snakes::hint(&p, &gone))
        }
        "snakes.stars" => json!(snakes::stars(arg(args, "misses")?)),
        "cats.level" => {
            let level: u32 = arg(args, "level")?;
            if !(1..=100).contains(&level) {
                return Err("level is 1 to 100".into());
            }
            let (p, par_s) = cats::level(level);
            cats_json(p, par_s)
        }
        "cats.daily" => {
            let (p, par_s) = cats::daily(arg(args, "day")?, like_arg(args)?);
            cats_json(p, par_s)
        }
        "cats.check" => {
            let (p, own) = cats_arg(args, false)?;
            let c = cats::check(&p, &own);
            json!({"counts": c.counts, "grass": c.grass, "solved": c.solved})
        }
        "cats.hint" => {
            let (p, own) = cats_arg(args, true)?;
            json!(cats::hint(&p, &own).map(|s| json!({"cell": s.cell, "garden": s.garden})))
        }
        "reversi.start" => json!(reversi::start()),
        "reversi.view" => json!(reversi::view(&arg(args, "state")?)?),
        "reversi.play" => json!(reversi::play(&arg(args, "state")?, arg(args, "at")?)?),
        "reversi.reply" => json!(reversi::reply(&arg(args, "state")?, arg(args, "level")?, arg(args, "seed")?)?),
        "train_tracks.level" => {
            let (p, par_s) = train_tracks::level(level_arg(args)?);
            train_tracks_json(p, par_s)
        }
        "train_tracks.daily" => {
            let (p, par_s) = train_tracks::daily(arg(args, "day")?, like_arg(args)?);
            train_tracks_json(p, par_s)
        }
        "train_tracks.check" => {
            let n = size_arg(args, 12)?;
            let p = train_tracks::Puzzle {
                size: n,
                entry: arg(args, "entry")?,
                exit: arg(args, "exit")?,
                row_counts: list_arg(args, "row_counts", n, n as u8)?,
                col_counts: list_arg(args, "col_counts", n, n as u8)?,
                givens: vec![],
                solution: vec![],
            };
            if p.entry >= n || p.exit >= n {
                return Err("entry is a row and exit a column of the board".into());
            }
            json!(train_tracks::check(&p, &list_arg(args, "tracks", n * n, 15u8)?))
        }
        "train_tracks.stars" => json!(train_tracks::stars(arg(args, "par_s")?, arg(args, "ms")?)),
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
        "slitherlink.level" => {
            let (p, par_s) = slitherlink::level(level_arg(args)?);
            slitherlink_json(p, par_s)
        }
        "slitherlink.daily" => {
            let (p, par_s) = slitherlink::daily(arg(args, "day")?, like_arg(args)?);
            slitherlink_json(p, par_s)
        }
        "slitherlink.check" => {
            let n = size_arg(args, 12)?;
            let clues = clues_arg(args, n, 3)?;
            let lines: Vec<usize> = arg(args, "lines")?;
            if !lines.iter().all(|&e| slitherlink::on_board(n, e)) {
                return Err("`lines` must be lines of the board".into());
            }
            json!(slitherlink::check(n, &clues, &lines))
        }
        "slitherlink.solve" => {
            let n = size_arg(args, 12)?;
            let (found, done) = slitherlink::solve(n, &clues_arg(args, n, 3)?, 2, SOLVE_NODES);
            solved_json(&found, done)
        }
        "slitherlink.stars" => json!(slitherlink::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "nurikabe.level" => {
            let (p, par_s) = nurikabe::level(level_arg(args)?);
            nurikabe_json(p, par_s)
        }
        "nurikabe.daily" => {
            let (p, par_s) = nurikabe::daily(arg(args, "day")?, like_arg(args)?);
            nurikabe_json(p, par_s)
        }
        "nurikabe.check" => {
            let n = size_arg(args, 12)?;
            let clues = clues_arg(args, n, 99)?;
            json!(nurikabe::check(
                n,
                &clues,
                &cells_arg(args, "shaded", n * n)?
            ))
        }
        "nurikabe.solve" => {
            let n = size_arg(args, 12)?;
            let (found, done) = nurikabe::solve(n, &clues_arg(args, n, 99)?, 2, SOLVE_NODES);
            // each shading as the shaded cells
            let shadings: Vec<Vec<usize>> = found
                .iter()
                .map(|v| (0..v.len()).filter(|&k| v[k] == 2).collect())
                .collect();
            solved_json(&shadings, done)
        }
        "nurikabe.stars" => json!(nurikabe::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "four_tiles.check" => {
            let (n, area) = tiles_arg(args)?;
            json!(four_tiles::check(n, &area, &cells_arg(args, "shaded", n * n)?))
        }
        "four_tiles.hint" => {
            let (n, area) = tiles_arg(args)?;
            let (solution, shaded, dots) = (cells_arg(args, "solution", n * n)?, cells_arg(args, "shaded", n * n)?, cells_arg(args, "dots", n * n)?);
            json!(four_tiles::hint(n, &area, &solution, &shaded, &dots))
        }
        "fillomino.level" => {
            let (p, par_s) = fillomino::level(level_arg(args)?);
            fillomino_json(p, par_s)
        }
        "fillomino.daily" => {
            let (p, par_s) = fillomino::daily(arg(args, "day")?, like_arg(args)?);
            fillomino_json(p, par_s)
        }
        "fillomino.check" => {
            let n = size_arg(args, 12)?;
            let top = fillomino::TOP as u8;
            let givens = list_arg(args, "givens", n * n, top)?;
            json!(fillomino::check(
                n,
                &givens,
                &list_arg(args, "grid", n * n, top)?
            ))
        }
        "fillomino.solve" => {
            let n = size_arg(args, 12)?;
            let (found, done) = fillomino::solve(
                n,
                &list_arg(args, "givens", n * n, fillomino::TOP as u8)?,
                2,
                SOLVE_NODES,
            );
            solved_json(&found, done)
        }
        "fillomino.stars" => json!(fillomino::stars(arg(args, "par_s")?, arg(args, "ms")?)),
        "trace.judge" => {
            // How a stroke so far stands, by the rules `trace.move` judges it by: the round as `view` serves it,
            // the dots the finger passed, and the direction of the puzzle (which may be sent without its rounds).
            let round: trace::Round = arg(args, "round")?;
            let trail: Vec<usize> = arg(args, "trail")?;
            let direction = args["puzzle"]["direction"].as_str().unwrap_or("either");
            if !trace::round_fits(&round) || trail.len() > 200 {
                return Err("round must be a path of its grid, trail at most 200 dots".into());
            }
            if !["either", "order", "reverse"].contains(&direction) {
                return Err("direction is either, order or reverse".into());
            }
            json!(trace::judge(direction, &round, &trail))
        }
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
