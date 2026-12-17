//! Shape Fit, by La Promo's rules (CONTRACT.md; Mossgrid plays them too): fill an outlined shape with a tray
//! of pieces of 3 to 5 squares. The shape is a 0/1 mask the size of its box, grown at random from pieces
//! laid one beside another (no hole), so the cut always fits. Pieces turn a quarter at a time (never flip);
//! a piece is placed by the corner of its turned box (`at`), refused when it leaves the shape or lies on
//! another (`no_fit`), taken back with `lift`; every piece down wins.
//!
//! La Promo's puzzle has no par; Mossgrid's own calls follow the contract's: a level's pieces from a ramp, a
//! seed from the level, and the par seconds of its band.

use crate::game::{arg, made};
use crate::rng::level_seed;
use serde_json::{Value, json};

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

    /// Every `shape_fit.*` call of the contract.
    pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
        serve::<ShapeFit>(name, args)
    }

    /// `turned {piece, turns}`: a piece turned `turns` quarter turns clockwise (never flipped), its
    /// top-left corner at [0, 0], as a tray piece is drawn (Mossgrid draws it).
    pub fn turned_call(args: &Value) -> Result<Value, String> {
        let piece: Vec<[i64; 2]> = crate::game::arg(args, "piece")?;
        let turns: usize = crate::game::arg(args, "turns")?;
        if piece.len() > 25 || piece.iter().flatten().any(|v| !(0..20).contains(v)) {
            return Err("a piece is 25 squares at most, on a 20 × 20".into());
        }
        let cells: Vec<Cell> = piece.iter().map(|p| (p[0], p[1])).collect();
        Ok(json!(
            turn(&cells, turns)
                .into_iter()
                .map(|(r, c)| [r, c])
                .collect::<Vec<_>>()
        ))
    }
}

// ---------------------------------------------------------------- Mossgrid's levels

/// A level's (pieces, par seconds), from 1: 3 pieces up to 8 (La Promo's easy is 4, its hard 8).
fn level_row(level: u32) -> (usize, u32) {
    let (count, _, par) = crate::ramp(
        level,
        &[
            (6, 3, 45),
            (14, 4, 60),
            (24, 5, 90),
            (34, 6, 120),
            (42, 7, 160),
            (50, 8, 200),
        ],
    );
    (count, par)
}

fn board((pieces, par_s): (usize, u32), seed: u64) -> Result<Value, String> {
    // a clock the game never reaches: Mossgrid's screens keep their own and send no time
    let settings = contract::Settings {
        time_limit_s: 900,
        pieces,
    };
    Ok(json!({"puzzle": made::<contract::ShapeFit>(seed, &settings)?, "par_s": par_s}))
}

/// Stars for a fill in `ms`: 3 within the par, 2 within twice the par, else 1.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}

/// Every `shape_fit.*` call: Mossgrid's `level`, `daily`, `turned` and `stars`, and the contract's.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "level" => {
            crate::level_arg(args).and_then(|n| board(level_row(n), level_seed("shape_fit", n)))
        }
        "daily" => crate::like_arg(args).and_then(|like| {
            board(
                level_row(like),
                level_seed("shape_fit.daily", arg(args, "day")?),
            )
        }),
        "turned" => contract::turned_call(args),
        "stars" => arg(args, "par_s").and_then(|par| Ok(json!(stars(par, arg(args, "ms")?)))),
        _ => return contract::call(name, args),
    })
}
