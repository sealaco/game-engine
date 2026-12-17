//! Shape Fit: fill an outlined shape with a tray of pieces of 3 to 5 squares. Pieces turn a
//! quarter at a time (never flip) and may not overlap or leave the shape. A shape is grown at
//! random and cut into the pieces, so the cut always fits; any exact fill wins.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// A piece's squares as [row, column] from its top-left corner.
pub type Piece = Vec<[usize; 2]>;

const CUTS: usize = 40; // cuts tried on one shape before growing another

/// Where a piece lies: its quarter turns clockwise from the tray, and its top-left cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub turns: u8,
    pub cell: usize,
}

#[derive(Debug, PartialEq)]
pub struct Puzzle {
    pub rows: usize,
    pub cols: usize,
    /// The shape's cells, row by row.
    pub shape: Vec<usize>,
    /// The tray: each piece as dealt.
    pub pieces: Vec<Piece>,
    /// One fill: where each piece goes.
    pub solution: Vec<Spot>,
}

/// `piece` turned a quarter clockwise `turns` times, its top-left corner at [0, 0].
pub fn turned(piece: &[[usize; 2]], turns: u8) -> Piece {
    let mut squares = piece.to_vec();
    for _ in 0..turns % 4 {
        let h = squares.iter().map(|s| s[0]).max().unwrap_or(0);
        squares = squares.iter().map(|&[r, c]| [c, h - r]).collect();
    }
    squares.sort();
    squares
}

/// The board cells a piece covers at `spot`, or None when it runs off the board.
fn cover(p: &Puzzle, piece: &[[usize; 2]], spot: Spot) -> Option<Vec<usize>> {
    let (r0, c0) = (spot.cell / p.cols, spot.cell % p.cols);
    turned(piece, spot.turns)
        .iter()
        .map(|&[r, c]| (r0 + r < p.rows && c0 + c < p.cols).then(|| (r0 + r) * p.cols + c0 + c))
        .collect()
}

/// How many pieces cover each cell, leaving piece `skip` out; None when a piece runs off the board.
fn counts(p: &Puzzle, placed: &[Option<Spot>], skip: usize) -> Option<Vec<u8>> {
    let mut count = vec![0u8; p.rows * p.cols];
    for (i, spot) in placed.iter().enumerate() {
        if let (Some(spot), true) = (spot, i != skip) {
            cover(p, &p.pieces[i], *spot)?
                .iter()
                .for_each(|&k| count[k] += 1);
        }
    }
    Some(count)
}

/// The pieces after laying piece `i` at `spot` (moved if it was down), or None when it leaves
/// the shape or overlaps another piece.
pub fn place(
    p: &Puzzle,
    placed: &[Option<Spot>],
    i: usize,
    spot: Spot,
) -> Option<Vec<Option<Spot>>> {
    let count = counts(p, placed, i)?;
    let fits = cover(p, &p.pieces[i], spot)?
        .iter()
        .all(|&k| count[k] == 0 && p.shape.binary_search(&k).is_ok());
    fits.then(|| {
        let mut out = placed.to_vec();
        out[i] = Some(spot);
        out
    })
}

/// The cells the pieces cover, and whether they fill the shape exactly.
#[derive(Debug, Serialize)]
pub struct Check {
    pub covered: Vec<usize>,
    pub solved: bool,
}

pub fn check(p: &Puzzle, placed: &[Option<Spot>]) -> Check {
    let Some(count) = counts(p, placed, usize::MAX) else {
        return Check {
            covered: vec![],
            solved: false,
        };
    };
    let in_shape = |k: usize| p.shape.binary_search(&k).is_ok();
    Check {
        covered: (0..count.len()).filter(|&k| count[k] > 0).collect(),
        solved: (0..count.len()).all(|k| count[k] == in_shape(k) as u8),
    }
}

// ---------------------------------------------------------------- making puzzles

fn neighbours(rows: usize, cols: usize, k: usize) -> impl Iterator<Item = usize> {
    let (r, c) = (k / cols, k % cols);
    [
        (r > 0).then(|| k - cols),
        (r + 1 < rows).then(|| k + cols),
        (c > 0).then(|| k - 1),
        (c + 1 < cols).then(|| k + 1),
    ]
    .into_iter()
    .flatten()
}

/// One of `items`, each as likely as its weight.
fn pick(rng: &mut Rng, items: &[(usize, usize)]) -> usize {
    let mut at = rng.below(items.iter().map(|w| w.1).sum::<usize>().max(1));
    for &(item, w) in items {
        if at < w {
            return item;
        }
        at -= w;
    }
    items[0].0
}

/// A connected shape of `size` cells grown from the middle of a `frame` × `frame` square, each
/// new cell weighted by the square of the sides it shares with the shape, so it grows as a blob.
fn grow_shape(rng: &mut Rng, frame: usize, size: usize) -> Vec<bool> {
    let mut on = vec![false; frame * frame];
    on[(frame / 2) * frame + frame / 2] = true;
    for _ in 1..size {
        let edge: Vec<(usize, usize)> = (0..on.len())
            .filter(|&k| !on[k])
            .map(|k| (k, neighbours(frame, frame, k).filter(|&o| on[o]).count()))
            .filter(|&(_, sides)| sides > 0)
            .map(|(k, sides)| (k, sides * sides))
            .collect();
        on[pick(rng, &edge)] = true;
    }
    on
}

/// The shape cut into `count` connected pieces of 3 to 5 cells, or None when the cut corners
/// itself. Each piece starts on the free cell with fewest free neighbours (so none is stranded)
/// and grows the same way; what is left must still split into the pieces to come.
fn cut(
    rng: &mut Rng,
    rows: usize,
    cols: usize,
    shape: &[bool],
    count: usize,
) -> Option<Vec<Vec<usize>>> {
    let mut free = shape.to_vec();
    let free_sides =
        |free: &[bool], k: usize| neighbours(rows, cols, k).filter(|&o| free[o]).count();
    let mut pieces = vec![];
    for made in 0..count {
        let (left, cells) = (count - made - 1, free.iter().filter(|&&f| f).count());
        let lo = 3.max(cells.saturating_sub(5 * left));
        let hi = 5.min(cells.checked_sub(3 * left)?);
        if lo > hi {
            return None;
        }
        let size = lo + rng.below(hi - lo + 1);
        let open: Vec<usize> = (0..free.len()).filter(|&k| free[k]).collect();
        let fewest = open.iter().map(|&k| free_sides(&free, k)).min()?;
        let seeds: Vec<usize> = open
            .into_iter()
            .filter(|&k| free_sides(&free, k) == fewest)
            .collect();
        let mut piece = vec![seeds[rng.below(seeds.len())]];
        free[piece[0]] = false;
        while piece.len() < size {
            let mut edge: Vec<(usize, usize)> = piece
                .iter()
                .flat_map(|&k| neighbours(rows, cols, k))
                .filter(|&o| free[o])
                .map(|o| (o, 5 - free_sides(&free, o)))
                .collect();
            edge.sort();
            edge.dedup();
            if edge.is_empty() {
                return None;
            }
            let k = pick(rng, &edge);
            free[k] = false;
            piece.push(k);
        }
        pieces.push(piece);
        // Every free patch must hold at least one piece, and the patches the pieces left.
        let (mut least, mut most) = (0, 0);
        let mut seen = vec![false; free.len()];
        for k in 0..free.len() {
            if !free[k] || seen[k] {
                continue;
            }
            let (mut patch, mut todo) = (0usize, vec![k]);
            seen[k] = true;
            while let Some(x) = todo.pop() {
                patch += 1;
                for o in neighbours(rows, cols, x) {
                    if free[o] && !seen[o] {
                        seen[o] = true;
                        todo.push(o);
                    }
                }
            }
            least += patch.div_ceil(5);
            most += patch / 3;
        }
        if least > left || most < left {
            return None;
        }
    }
    Some(pieces)
}

/// A puzzle of `count` pieces: a shape of 20 to 30 cells (as the pieces allow) cut into them,
/// the tray shuffled and each piece turned at random.
pub fn make_puzzle(rng: &mut Rng, count: usize) -> Puzzle {
    let lo = 20.max(3 * count);
    let size = lo + rng.below(30.min(5 * count).max(lo) - lo + 1);
    let frame = if size <= 24 { 6 } else { 7 };
    let (shape, cut_up) = loop {
        let shape = grow_shape(rng, frame, size);
        if let Some(pieces) = (0..CUTS).find_map(|_| cut(rng, frame, frame, &shape, count)) {
            break (shape, pieces);
        }
    };
    // Crop the frame to the shape.
    let on: Vec<usize> = (0..shape.len()).filter(|&k| shape[k]).collect();
    let (top, left) = (
        on.iter().map(|k| k / frame).min().unwrap(),
        on.iter().map(|k| k % frame).min().unwrap(),
    );
    let rows = on.iter().map(|k| k / frame).max().unwrap() - top + 1;
    let cols = on.iter().map(|k| k % frame).max().unwrap() - left + 1;
    let at = |k: usize| [k / frame - top, k % frame - left];
    let mut tray: Vec<(Piece, Spot)> = cut_up
        .iter()
        .map(|cells| {
            let squares: Vec<[usize; 2]> = cells.iter().map(|&k| at(k)).collect();
            let (r0, c0) = (
                squares.iter().map(|s| s[0]).min().unwrap(),
                squares.iter().map(|s| s[1]).min().unwrap(),
            );
            let piece = turned(
                &squares
                    .iter()
                    .map(|&[r, c]| [r - r0, c - c0])
                    .collect::<Piece>(),
                0,
            );
            let dealt = rng.below(4) as u8;
            (
                turned(&piece, dealt),
                Spot {
                    turns: (4 - dealt) % 4,
                    cell: r0 * cols + c0,
                },
            )
        })
        .collect();
    rng.shuffle(&mut tray);
    let mut cells: Vec<usize> = on
        .iter()
        .map(|&k| at(k))
        .map(|[r, c]| r * cols + c)
        .collect();
    cells.sort();
    Puzzle {
        rows,
        cols,
        shape: cells,
        pieces: tray.iter().map(|t| t.0.clone()).collect(),
        solution: tray.iter().map(|t| t.1).collect(),
    }
}

// ---------------------------------------------------------------- levels

/// A level's (pieces, par seconds), from 1: 4 pieces up to 8.
fn level_row(level: u32) -> (usize, u32) {
    let (count, _, par) = crate::ramp(
        level,
        &[
            (8, 4, 60),
            (17, 5, 90),
            (26, 6, 120),
            (38, 7, 160),
            (50, 8, 200),
        ],
    );
    (count, par)
}

pub fn level(level: u32) -> (Puzzle, u32) {
    let (count, par) = level_row(level);
    (
        make_puzzle(&mut Rng::for_level("shape_fit", level), count),
        par,
    )
}

/// The daily puzzle (days since 1970) with as many pieces as level `like`.
pub fn daily(day: u32, like: u32) -> (Puzzle, u32) {
    let (count, par) = level_row(like);
    (
        make_puzzle(&mut Rng::for_level("shape_fit.daily", day), count),
        par,
    )
}

/// Stars for a fill in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}

// ---------------------------------------------------------------- the contract's calls
// (La Promo's Shape Fit. It was built apart from Mossgrid's: the shape is a 0/1 mask the size of
// its box, a piece is placed by the corner of its turned box (`at`), a placing that doesn't fit is
// refused (`no_fit`) and the game is won when every piece is down; the engine's own puzzle and
// rules above are Mossgrid's and stay as they are.)

pub mod contract {
    use crate::game::{Game, Moved, Step, floor, playing, refuse, serve, whole};
    use crate::rng::Rng;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};

    /// Squares a piece has, fewest and most.
    const SMALLEST: usize = 3;
    const LARGEST: usize = 5;
    /// Shapes tried before the day is left empty.
    const ATTEMPTS: usize = 200;
    /// The least time a person takes to drag a piece in (La Promo's `MS_PER_PIECE`).
    const MS_PER_PIECE: i64 = 1_500;

    type Cell = (i64, i64);

    /// A piece turned `turns` quarter turns clockwise, moved to the top-left corner, in order.
    fn turn(cells: &[Cell], turns: usize) -> Vec<Cell> {
        let mut out = cells.to_vec();
        for _ in 0..turns % 4 {
            out = out.iter().map(|&(r, c)| (c, -r)).collect();
        }
        let r0 = out.iter().map(|p| p.0).min().unwrap_or(0);
        let c0 = out.iter().map(|p| p.1).min().unwrap_or(0);
        let mut moved: Vec<Cell> = out.iter().map(|&(r, c)| (r - r0, c - c0)).collect();
        moved.sort();
        moved
    }

    /// The side of the square the shape grows in: room for about one and a half times its squares.
    fn board_side(pieces: usize) -> usize {
        let need = pieces * 6;
        let root = (0..).find(|s| s * s >= need).unwrap_or(4);
        root.max(4)
    }

    fn near(side: usize, k: usize) -> Vec<usize> {
        let (r, c) = ((k / side) as isize, (k % side) as isize);
        [(r - 1, c), (r + 1, c), (r, c - 1), (r, c + 1)]
            .into_iter()
            .filter(|&(y, x)| (0..side as isize).contains(&y) && (0..side as isize).contains(&x))
            .map(|(y, x)| y as usize * side + x as usize)
            .collect()
    }

    /// Piece `p`: `size` free squares grown at random from `start` (false: no room).
    fn grow(
        rng: &mut Rng,
        owner: &mut [i32],
        side: usize,
        start: usize,
        size: usize,
        p: i32,
    ) -> bool {
        let mut cells = vec![start];
        owner[start] = p;
        while cells.len() < size {
            let mut room: Vec<usize> = cells
                .iter()
                .flat_map(|&k| near(side, k))
                .filter(|&m| owner[m] == -1)
                .collect();
            room.sort();
            room.dedup();
            if room.is_empty() {
                return false;
            }
            let pick = room[rng.below(room.len())];
            owner[pick] = p;
            cells.push(pick);
        }
        true
    }

    /// An empty square the shape closes in (unreachable from the square's border).
    fn has_hole(owner: &[i32], side: usize) -> bool {
        let mut seen = vec![false; side * side];
        let mut stack: Vec<usize> = (0..side * side)
            .filter(|&k| {
                (k / side == 0 || k / side == side - 1 || k % side == 0 || k % side == side - 1)
                    && owner[k] == -1
            })
            .collect();
        stack.iter().for_each(|&k| seen[k] = true);
        while let Some(k) = stack.pop() {
            for m in near(side, k) {
                if owner[m] == -1 && !seen[m] {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
        (0..side * side).any(|k| owner[k] == -1 && !seen[k])
    }

    /// A placed piece: its quarter turns and the corner of its turned box.
    #[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
    pub struct Put {
        pub turns: usize,
        pub at: usize,
    }

    /// La Promo's settings the rules read (its points and `par_s` stay with the caller).
    #[derive(Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub time_limit_s: i64,
        pub pieces: usize,
    }

    impl Default for Settings {
        fn default() -> Self {
            Settings {
                time_limit_s: 180,
                pieces: 6,
            }
        }
    }

    /// The day's shape as La Promo's content has it: its box (`rows` × `cols`), the `shape` mask,
    /// the tray's `pieces` (squares as `[row, col]`, turned as dealt) and the cut as the
    /// `solution`; with the clock.
    #[derive(Serialize, Deserialize)]
    pub struct Day {
        pub rows: usize,
        pub cols: usize,
        pub shape: Vec<u8>,
        pub pieces: Vec<Vec<[i64; 2]>>,
        pub solution: Vec<Put>,
        pub time_limit_s: i64,
    }

    /// Where each piece lies (null: in the tray), whether the shape is filled (and when, on the
    /// clock).
    #[derive(Serialize, Deserialize, Clone)]
    pub struct State {
        pub placed: Vec<Option<Put>>,
        pub solved: bool,
        pub finished: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solved_ms: Option<i64>,
    }

    pub struct ShapeFit;

    /// The squares piece `i` covers turned `turns` with its corner on `at`, or None when a square
    /// is off the board.
    fn piece_cells(d: &Day, i: usize, turns: usize, at: usize) -> Option<Vec<usize>> {
        let (r0, c0) = ((at / d.cols) as i64, (at % d.cols) as i64);
        let piece: Vec<Cell> = d.pieces[i].iter().map(|p| (p[0], p[1])).collect();
        turn(&piece, turns)
            .into_iter()
            .map(|(r, c)| {
                (r0 + r < d.rows as i64 && c0 + c < d.cols as i64)
                    .then(|| ((r0 + r) * d.cols as i64 + c0 + c) as usize)
            })
            .collect()
    }

    /// The squares the placed pieces cover.
    fn covered(d: &Day, placed: &[Option<Put>]) -> usize {
        placed
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_some())
            .map(|(i, _)| d.pieces[i].len())
            .sum()
    }

    fn numbers(d: &Day, s: &State) -> Value {
        json!({"placed": s.placed, "covered": covered(d, &s.placed), "solved": s.solved,
               "finished": s.finished})
    }

    impl Game for ShapeFit {
        type Settings = Settings;
        type Puzzle = Day;
        type State = State;

        fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Day, String> {
            if !(10..=900).contains(&s.time_limit_s) || !(2..=10).contains(&s.pieces) {
                return Err("pieces 2 to 10".into());
            }
            let mut rng = Rng::new(seed);
            let (pieces, side) = (s.pieces, board_side(s.pieces));
            for _ in 0..ATTEMPTS {
                let mut owner = vec![-1i32; side * side];
                let mut grown = 0;
                for p in 0..pieces {
                    let start = if p == 0 {
                        (side / 2) * side + side / 2
                    } else {
                        let edge: Vec<usize> = (0..side * side)
                            .filter(|&k| {
                                owner[k] == -1 && near(side, k).iter().any(|&m| owner[m] >= 0)
                            })
                            .collect();
                        if edge.is_empty() {
                            break;
                        }
                        edge[rng.below(edge.len())]
                    };
                    let size = SMALLEST + rng.below(LARGEST - SMALLEST + 1);
                    if !grow(&mut rng, &mut owner, side, start, size, p as i32) {
                        break;
                    }
                    grown += 1;
                }
                if grown < pieces || has_hole(&owner, side) {
                    continue;
                }
                let used: Vec<(usize, usize)> = (0..side * side)
                    .filter(|&k| owner[k] >= 0)
                    .map(|k| (k / side, k % side))
                    .collect();
                let top = used.iter().map(|u| u.0).min().unwrap();
                let left = used.iter().map(|u| u.1).min().unwrap();
                let rows = used.iter().map(|u| u.0).max().unwrap() - top + 1;
                let cols = used.iter().map(|u| u.1).max().unwrap() - left + 1;
                let mut shape = vec![0u8; rows * cols];
                let mut cut: Vec<Vec<Cell>> = vec![vec![]; pieces];
                for &(r, c) in &used {
                    shape[(r - top) * cols + c - left] = 1;
                    cut[owner[r * side + c] as usize].push(((r - top) as i64, (c - left) as i64));
                }
                let mut order: Vec<usize> = (0..pieces).collect();
                rng.shuffle(&mut order);
                let (mut tray, mut solution) = (vec![], vec![]);
                for p in order {
                    let corner_r = cut[p].iter().map(|c| c.0).min().unwrap() as usize;
                    let corner_c = cut[p].iter().map(|c| c.1).min().unwrap() as usize;
                    let turned = rng.below(4);
                    tray.push(
                        turn(&cut[p], turned)
                            .into_iter()
                            .map(|(r, c)| [r, c])
                            .collect(),
                    );
                    solution.push(Put {
                        turns: (4 - turned) % 4,
                        at: corner_r * cols + corner_c,
                    });
                }
                return Ok(Day {
                    rows,
                    cols,
                    shape,
                    pieces: tray,
                    solution,
                    time_limit_s: s.time_limit_s,
                });
            }
            Err("No shape came from this seed.".into())
        }

        fn fits(d: &Day, state: Option<&State>) -> bool {
            let area = d.rows * d.cols;
            (1..=20).contains(&d.rows)
                && (1..=20).contains(&d.cols)
                && d.shape.len() == area
                && d.shape.iter().all(|&v| v <= 1)
                && !d.pieces.is_empty()
                && d.pieces.len() <= 64
                && d.pieces.iter().all(|p| {
                    (1..=25).contains(&p.len()) && p.iter().flatten().all(|v| (0..20).contains(v))
                })
                && d.solution.len() == d.pieces.len()
                && d.solution.iter().all(|p| p.turns < 4 && p.at < area)
                && state.is_none_or(|s| {
                    s.placed.len() == d.pieces.len()
                        && s.placed
                            .iter()
                            .flatten()
                            .all(|p| p.turns < 4 && p.at < area)
                })
        }

        fn start(d: &Day) -> State {
            State {
                placed: vec![None; d.pieces.len()],
                solved: false,
                finished: false,
                solved_ms: None,
            }
        }

        fn view(d: &Day, s: &State) -> Value {
            let mut out = numbers(d, s);
            out["rows"] = json!(d.rows);
            out["cols"] = json!(d.cols);
            out["shape"] = json!(d.shape);
            out["pieces"] = json!(d.pieces);
            out
        }

        /// `{place: i, turns: t, at: k}` puts piece `i` turned `t` quarter turns with its corner on
        /// square `k` (moving it if it was placed); `{lift: i}` takes it back to the tray. A piece
        /// that leaves the shape or lies on another is refused (`no_fit`). Every piece down ends
        /// the game on the clock (`solved_ms`); a move at or past the clock counts, then it ends.
        fn step(
            d: &Day,
            s: &State,
            mv: &Value,
            elapsed_ms: i64,
            _args: &Value,
        ) -> Option<Moved<State>> {
            Some((|| {
                playing(s.finished)?;
                let count = d.pieces.len() as i64;
                let mut placed = s.placed.clone();
                if let Some(i) = whole(mv.get("lift"), 0, count - 1) {
                    placed[i as usize] = None;
                } else {
                    let (i, t, at) = (
                        whole(mv.get("place"), 0, count - 1),
                        whole(mv.get("turns"), 0, 3),
                        whole(mv.get("at"), 0, (d.rows * d.cols) as i64 - 1),
                    );
                    let (Some(i), Some(t), Some(at)) = (i, t, at) else {
                        return Err(refuse("invalid_move", "Drag a piece into the shape."));
                    };
                    let (i, t, at) = (i as usize, t as usize, at as usize);
                    let cells = piece_cells(d, i, t, at);
                    let taken: Vec<usize> = placed
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .filter_map(|(j, p)| Some((j, p.as_ref()?)))
                        .flat_map(|(j, p)| piece_cells(d, j, p.turns, p.at).unwrap_or_default())
                        .collect();
                    let fits = cells
                        .as_ref()
                        .is_some_and(|c| c.iter().all(|&k| d.shape[k] != 0 && !taken.contains(&k)));
                    if !fits {
                        return Err(refuse("no_fit", "That piece doesn't fit there."));
                    }
                    placed[i] = Some(Put { turns: t, at });
                }
                let solved = placed.iter().all(Option::is_some);
                let next = State {
                    placed,
                    solved,
                    finished: solved || elapsed_ms >= d.time_limit_s * 1000,
                    solved_ms: if solved {
                        Some(elapsed_ms)
                    } else {
                        s.solved_ms
                    },
                };
                Ok(Step {
                    answer: numbers(d, &next),
                    finished: next.finished,
                    state: next,
                    pause_ms: 0,
                })
            })())
        }

        /// Whether it was `solved` (and when, `solved_ms`), the squares `covered` of the shape's
        /// `area` and the pieces `placed` of all.
        fn result(d: &Day, s: &State) -> Value {
            json!({"solved": s.solved, "solved_ms": s.solved_ms,
                   "covered": covered(d, &s.placed),
                   "area": d.shape.iter().map(|&v| usize::from(v)).sum::<usize>(),
                   "placed": s.placed.iter().filter(|p| p.is_some()).count(),
                   "pieces": d.pieces.len(), "finished": s.finished})
        }

        fn reveal(d: &Day, _s: &State) -> Value {
            json!({"solution": d.solution})
        }

        /// `min_time_ms`: 1.5 s a piece.
        fn timing(d: &Day, _s: Option<&State>) -> Option<Value> {
            Some(floor(d.pieces.len() as i64 * MS_PER_PIECE))
        }
    }

    /// Every `shape_fit.*` call of the contract (Mossgrid's `place`, `check`, `turned`, `level`,
    /// `daily` and `stars`: `place` and `check` take no puzzle).
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        if name == "check" && args.get("puzzle").is_none() {
            return None;
        }
        serve::<ShapeFit>(name, args)
    }
}
