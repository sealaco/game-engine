/**
 * The games' rules from the Rust engine (src/), typed for the apps. Every call is synchronous:
 * JSON in, JSON out, through the engine's memory.
 */
import * as wasm from './engine.js'

const encoder = new TextEncoder()
const decoder = new TextDecoder()

function call<T>(fn: string, args: object = {}): T {
  const bytes = encoder.encode(JSON.stringify({ fn, args }))
  const ptr = wasm.alloc(bytes.length)
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes)
  const len = wasm.call_json(ptr, bytes.length)
  const answer = JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.out_ptr(), len)))
  if ('error' in answer) throw new Error(`game-engine ${fn}: ${answer.error}`)
  return answer.ok as T
}

/** A tube lists its layers (colours 0..6) from the bottom. */
export type Tubes = number[][]
export type Stars = 1 | 2 | 3

export interface TubeLevel {
  tubes: Tubes
  capacity: number
  /** The solver's pours: at or under it earns 3 stars. */
  par: number
}

export interface LightLevel {
  size: number
  /** Row by row: -1 white, 0..4 a numbered black cell, 5 a plain black cell. */
  cells: number[]
  par_s: number
}

export interface LightCheck {
  lit: number[]
  /** Bulbs that see another bulb. */
  clashes: number[]
  /** Numbers touched by too many bulbs. */
  over: number[]
  solved: boolean
}

/** Levels each game has. */
export const LEVELS = call<number>('levels')

export const tubeSort = {
  level: (level: number) => call<TubeLevel>('tube_sort.level', { level }),
  /** The puzzle for a day (days since 1970), the same on every phone. */
  daily: (day: number, colors: number) => call<TubeLevel>('tube_sort.daily', { day, colors }),
  /** The tubes after pouring `from` into `to`, or null when it isn't allowed. */
  pour: (tubes: Tubes, from: number, to: number) =>
    call<Tubes | null>('tube_sort.pour', { tubes, from, to }),
  isSorted: (tubes: Tubes) => call<boolean>('tube_sort.is_sorted', { tubes }),
  stars: (par: number, pours: number) => call<Stars>('tube_sort.stars', { par, pours }),
}

/** A sign between side-by-side cells `a < b`: `same` for "=", else "×". */
export interface HalfSign {
  a: number
  b: number
  same: boolean
}

export interface HalfLevel {
  size: number
  /** Row by row: -1 empty, 0 the first icon, 1 the second; given cells are locked. */
  givens: number[]
  signs: HalfSign[]
  solution: number[]
  par_s: number
}

export const halfHalf = {
  level: (level: number) => call<HalfLevel>('half_half.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<HalfLevel>('half_half.daily', { day, like }),
  /** The cells breaking a rule, and whether the board is solved. */
  check: (p: Pick<HalfLevel, 'size' | 'givens' | 'signs'>, board: number[]) =>
    call<{ breaks: number[]; solved: boolean }>('half_half.check', { ...p, board }),
  stars: (par_s: number, ms: number) => call<Stars>('half_half.stars', { par_s, ms }),
}

export interface SeedsLevel {
  size: number
  /** Each cell's colour, 0 to size − 1, row by row. */
  regions: number[]
  /** Seeds shown from the start. */
  given: number[]
  solution: number[]
  par_s: number
}

export const seeds = {
  level: (level: number) => call<SeedsLevel>('seeds.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<SeedsLevel>('seeds.daily', { day, like }),
  /** The seeds breaking a rule, and whether the board is solved. */
  check: (p: Pick<SeedsLevel, 'size' | 'regions'>, placed: number[]) =>
    call<{ breaks: number[]; solved: boolean }>('seeds.check', { size: p.size, regions: p.regions, seeds: placed }),
  stars: (par_s: number, ms: number) => call<Stars>('seeds.stars', { par_s, ms }),
}

/** One pipe a pair, in the pairs' order: its cells from where it was started (empty: none). */
export type Pipes = number[][]

export interface PipeLevel {
  size: number
  /** Each pair's two dots. */
  dots: [number, number][]
  solution: Pipes
  par_s: number
}

export const pipePairs = {
  level: (level: number) => call<PipeLevel>('pipe_pairs.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<PipeLevel>('pipe_pairs.daily', { day, like }),
  /** A touch on `cell`: the pipes, and the pair now being drawn (null: none). */
  press: (b: Pick<PipeLevel, 'size' | 'dots'>, pipes: Pipes, active: number | null, cell: number) =>
    call<{ pipes: Pipes; active: number | null }>('pipe_pairs.press', { size: b.size, dots: b.dots, pipes, active, cell }),
  /** A drag of `pair`'s pipe onto `cell`. */
  drag: (b: Pick<PipeLevel, 'size' | 'dots'>, pipes: Pipes, pair: number, cell: number) =>
    call<Pipes>('pipe_pairs.drag', { size: b.size, dots: b.dots, pipes, pair, cell }),
  isFilled: (b: Pick<PipeLevel, 'size' | 'dots'>, paths: Pipes) =>
    call<boolean>('pipe_pairs.is_filled', { size: b.size, dots: b.dots, paths }),
}

export interface TrailLevel {
  size: number
  /** The numbered cells, 1 first. */
  numbers: number[]
  /** Sides the line can't cross, as pairs of cells. */
  walls: [number, number][]
  solution: number[]
  par_s: number
}

export const trail = {
  level: (level: number) => call<TrailLevel>('trail.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<TrailLevel>('trail.daily', { day, like }),
  /** The line after a touch or drag onto `cell`. */
  step: (t: Pick<TrailLevel, 'size' | 'numbers' | 'walls'>, line: number[], cell: number) =>
    call<number[]>('trail.step', { size: t.size, numbers: t.numbers, walls: t.walls, line, cell }),
  isSolved: (t: Pick<TrailLevel, 'size' | 'numbers' | 'walls'>, line: number[]) =>
    call<boolean>('trail.is_solved', { size: t.size, numbers: t.numbers, walls: t.walls, line }),
}

export interface NonogramLevel {
  size: number
  /** Each row's runs of filled squares, top to bottom; each column's, left to right. */
  rows: number[][]
  cols: number[][]
  picture: number[][]
  par_s: number
}

export const nonogram = {
  level: (level: number) => call<NonogramLevel>('nonogram.level', { level }),
  /** The puzzle for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<NonogramLevel>('nonogram.daily', { day, like }),
  /** Which clues the filled squares (1) match, and whether all do. */
  check: (p: Pick<NonogramLevel, 'rows' | 'cols'>, grid: number[][]) =>
    call<{ rows_done: boolean[]; cols_done: boolean[]; solved: boolean }>('nonogram.check', { rows: p.rows, cols: p.cols, grid }),
}

export interface BridgesLevel {
  size: number
  /** [row, column, bridges it needs]. */
  islands: [number, number, number][]
  /** The links that can be built, as pairs of islands. */
  edges: [number, number][]
  /** Pairs of links that cross (never both built). */
  crosses: [number, number][]
  solution: number[]
  par_s: number
}

export const bridges = {
  level: (level: number) => call<BridgesLevel>('bridges.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<BridgesLevel>('bridges.daily', { day, like }),
  /** A tap on a link: 0 → 1 → 2 → 0 bridges; blocked by a crossing bridge. */
  toggle: (b: Pick<BridgesLevel, 'crosses'>, built: number[], link: number) =>
    call<number[]>('bridges.toggle', { crosses: b.crosses, bridges: built, link }),
  /** Islands with exactly their number, islands over it, and whether solved. */
  check: (b: Pick<BridgesLevel, 'islands' | 'edges' | 'crosses'>, built: number[]) =>
    call<{ done: number[]; over: number[]; legal: boolean; solved: boolean }>('bridges.check', { islands: b.islands, edges: b.edges, crosses: b.crosses, bridges: built }),
}

export interface Cage {
  cells: number[]
  /** "=", "+", "-", "×" or "÷". */
  op: string
  target: number
}

export interface CageLevel {
  size: number
  cages: Cage[]
  solution: number[]
  par_s: number
}

export const cageMaths = {
  level: (level: number) => call<CageLevel>('cage_maths.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<CageLevel>('cage_maths.daily', { day, like }),
  /** Cells repeating a number in their line, full cages off target, and whether solved (0 empty). */
  check: (p: Pick<CageLevel, 'size' | 'cages'>, grid: number[]) =>
    call<{ repeats: number[]; wrong_cages: number[]; solved: boolean }>('cage_maths.check', { size: p.size, cages: p.cages, grid }),
}

export interface SweepLevel {
  rows: number
  cols: number
  /** The marked first cell: always safe, and logic clears the board from it. */
  start: number
  mines: number[]
  par_s: number
}

export const safeSweep = {
  level: (level: number) => call<SweepLevel>('safe_sweep.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<SweepLevel>('safe_sweep.daily', { day, like }),
  /** The open cells after a tap on `cell` (zeros open their neighbours). */
  open: (b: Pick<SweepLevel, 'rows' | 'cols' | 'mines'>, opened: number[], cell: number) =>
    call<number[]>('safe_sweep.open', { rows: b.rows, cols: b.cols, mines: b.mines, opened, cell }),
}

export const lightUp = {
  level: (level: number) => call<LightLevel>('light_up.level', { level }),
  /** The puzzle for a day (days since 1970); `numbered`: the share of walls with a number. */
  daily: (day: number, size: number, numbered: number) =>
    call<LightLevel>('light_up.daily', { day, size, numbered }),
  check: (size: number, cells: number[], bulbs: number[]) =>
    call<LightCheck>('light_up.check', { size, cells, bulbs }),
  stars: (par_s: number, ms: number) => call<Stars>('light_up.stars', { par_s, ms }),
}

export interface SudokuLevel {
  size: number
  box_rows: number
  box_cols: number
  /** Row by row: 0 empty, else a locked number. */
  givens: number[]
  solution: number[]
  par_s: number
}

export const sudoku = {
  level: (level: number) => call<SudokuLevel>('sudoku.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<SudokuLevel>('sudoku.daily', { day, like }),
  /** Cells clashing in their row, column or box, and whether solved (0 empty). */
  check: (p: Pick<SudokuLevel, 'size' | 'box_rows' | 'box_cols' | 'givens'>, grid: number[]) =>
    call<{ conflicts: number[]; solved: boolean }>('sudoku.check', {
      size: p.size,
      box_rows: p.box_rows,
      box_cols: p.box_cols,
      givens: p.givens,
      grid,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('sudoku.stars', { par_s, ms }),
}

/** A bolt lists its nuts (colours 0..8) from the bottom. */
export type Bolts = number[][]

export interface NutLevel {
  bolts: Bolts
  /** Nuts a bolt holds: 4, then 5. */
  capacity: number
  /** The solver's moves: at or under it earns 3 stars. */
  par: number
}

export const nutSort = {
  level: (level: number) => call<NutLevel>('nut_sort.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<NutLevel>('nut_sort.daily', { day, like }),
  /** The bolts after moving the top nuts of `from` onto `to`, or null when it isn't allowed. */
  move: (bolts: Bolts, capacity: number, from: number, to: number) =>
    call<Bolts | null>('nut_sort.move', { bolts, capacity, from, to }),
  isSorted: (bolts: Bolts, capacity: number) => call<boolean>('nut_sort.is_sorted', { bolts, capacity }),
  stars: (par: number, moves: number) => call<Stars>('nut_sort.stars', { par, moves }),
}

export interface Arrow {
  cell: number
  dir: 'up' | 'down' | 'left' | 'right'
}

export interface ArrowLevel {
  rows: number
  cols: number
  arrows: Arrow[]
  par_s: number
}

export const arrowEscape = {
  level: (level: number) => call<ArrowLevel>('arrow_escape.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<ArrowLevel>('arrow_escape.daily', { day, like }),
  /** A tap on the arrow on `cell`: it leaves when its way is clear, else it's blocked (a mistake). Cleared when no arrows are left. */
  tap: (b: Pick<ArrowLevel, 'rows' | 'cols'>, arrows: Arrow[], cell: number) =>
    call<{ arrows: Arrow[]; escaped: boolean }>('arrow_escape.tap', { rows: b.rows, cols: b.cols, arrows, cell }),
  stars: (par_s: number, ms: number) => call<Stars>('arrow_escape.stars', { par_s, ms }),
}

export interface BlockState {
  /** 64 squares row by row: 0 empty, 1 filled. */
  board: number[]
  /** Three slots of piece ids (indexes into `blockFill.pieces()`); null once placed. */
  hand: (number | null)[]
  score: number
  next_index: number
  seed: number
}

export const blockFill = {
  /** Every piece's squares as [row, column] from its top-left corner. */
  pieces: () => call<[number, number][][]>('block_fill.pieces'),
  newGame: (seed: number) => call<BlockState>('block_fill.new_game', { seed }),
  /** The game after placing hand slot `hand_index` with its top-left corner on `cell`; throws when it doesn't fit. */
  place: (state: BlockState, hand_index: number, cell: number) =>
    call<BlockState>('block_fill.place', { state, hand_index, cell }),
  /** True when no piece in the hand fits anywhere. */
  gameOver: (state: BlockState) => call<boolean>('block_fill.game_over', { state }),
  /** A level: reach `target` from `seed`. */
  level: (level: number) => call<{ seed: number; target: number }>('block_fill.level', { level }),
  /** The game for a day (days since 1970), with level `like`'s target. */
  daily: (day: number, like: number) => call<{ seed: number; target: number }>('block_fill.daily', { day, like }),
}

/** A black cell with the sums of the runs right of it and below it, or a white cell. */
export interface KakuroCell {
  black: boolean
  across?: number
  down?: number
}

export interface KakuroLevel {
  rows: number
  cols: number
  cells: KakuroCell[]
  /** Row by row: 0 empty, else a locked number. */
  givens: number[]
  /** Row by row: 0 on black cells. */
  solution: number[]
  par_s: number
}

export const kakuro = {
  level: (level: number) => call<KakuroLevel>('kakuro.level', { level }),
  /** The puzzle for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<KakuroLevel>('kakuro.daily', { day, like }),
  /** Full runs off their sum (by clue cell and direction), cells repeating in a run, and whether solved (0 empty). */
  check: (p: Pick<KakuroLevel, 'rows' | 'cols' | 'cells' | 'givens'>, grid: number[]) =>
    call<{ wrong_runs: { clue: number; across: boolean }[]; repeats: number[]; solved: boolean }>('kakuro.check', {
      rows: p.rows,
      cols: p.cols,
      cells: p.cells,
      givens: p.givens,
      grid,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('kakuro.stars', { par_s, ms }),
}

export interface DominoLevel {
  rows: number
  cols: number
  /** Row by row: the half-domino's number, 0 to max_pip. */
  numbers: number[]
  /** The set: double-`max_pip`. */
  max_pip: number
  /** Each domino as its two cells. */
  solution: [number, number][]
  par_s: number
}

export const dominoes = {
  level: (level: number) => call<DominoLevel>('dominoes.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<DominoLevel>('dominoes.daily', { day, like }),
  /** Placed dominoes (by index) repeating a pair of numbers, those overlapping another, and whether solved. Each must be two side-by-side cells. */
  check: (b: Pick<DominoLevel, 'rows' | 'cols' | 'numbers' | 'max_pip'>, placed: [number, number][]) =>
    call<{ duplicates: number[]; overlaps: number[]; solved: boolean }>('dominoes.check', {
      rows: b.rows,
      cols: b.cols,
      numbers: b.numbers,
      max_pip: b.max_pip,
      placed,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('dominoes.stars', { par_s, ms }),
}

export interface FutoshikiLevel {
  size: number
  /** Row by row: 0 empty, else a locked number. */
  givens: number[]
  /** Row by row, the sign between a cell and the one to its right: 0 none, 1 the cell is smaller (<), 2 larger (>). */
  right: number[]
  /** Row by row, the sign between a cell and the one below it: 0 none, 1 the cell is smaller, 2 larger. */
  down: number[]
  solution: number[]
  par_s: number
}

export const futoshiki = {
  level: (level: number) => call<FutoshikiLevel>('futoshiki.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<FutoshikiLevel>('futoshiki.daily', { day, like }),
  /** Cells repeating a number in their row or column, cells on a sign they break, and whether solved (0 empty). */
  check: (p: Pick<FutoshikiLevel, 'size' | 'givens' | 'right' | 'down'>, grid: number[]) =>
    call<{ conflicts: number[]; broken: number[]; solved: boolean }>('futoshiki.check', {
      size: p.size,
      givens: p.givens,
      right: p.right,
      down: p.down,
      grid,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('futoshiki.stars', { par_s, ms }),
}

export interface SkyscrapersLevel {
  size: number
  /** Each column's clue seen from the top, and from the bottom: 0 none. */
  top: number[]
  bottom: number[]
  /** Each row's clue seen from the left, and from the right: 0 none. */
  left: number[]
  right: number[]
  /** Row by row: 0 empty, else a locked number. */
  givens: number[]
  solution: number[]
  par_s: number
}

export type SkyscraperSide = 'top' | 'bottom' | 'left' | 'right'

export const skyscrapers = {
  level: (level: number) => call<SkyscrapersLevel>('skyscrapers.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<SkyscrapersLevel>('skyscrapers.daily', { day, like }),
  /** Cells repeating a number in their row or column, clues their full line misses (by side and column or row), and whether solved (0 empty). */
  check: (p: Omit<SkyscrapersLevel, 'solution' | 'par_s'>, grid: number[]) =>
    call<{ conflicts: number[]; wrong_clues: { side: SkyscraperSide; index: number }[]; solved: boolean }>(
      'skyscrapers.check',
      { size: p.size, top: p.top, bottom: p.bottom, left: p.left, right: p.right, givens: p.givens, grid },
    ),
  stars: (par_s: number, ms: number) => call<Stars>('skyscrapers.stars', { par_s, ms }),
}

export interface HitoriLevel {
  size: number
  /** Row by row, 1 to size. */
  numbers: number[]
  /** The shaded cells, in order. */
  solution: number[]
  par_s: number
}

export const hitori = {
  level: (level: number) => call<HitoriLevel>('hitori.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<HitoriLevel>('hitori.daily', { day, like }),
  /** White cells repeating a number in their row or column, shaded cells touching another, white cells cut off from the biggest white group, and whether solved. */
  check: (b: Pick<HitoriLevel, 'size' | 'numbers'>, shaded: number[]) =>
    call<{ repeats: number[]; touching: number[]; cut_off: number[]; solved: boolean }>('hitori.check', {
      size: b.size,
      numbers: b.numbers,
      shaded,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('hitori.stars', { par_s, ms }),
}

/** A rectangle by its top-left cell and its size in cells. */
export interface Rect {
  row: number
  col: number
  height: number
  width: number
}

export interface RectanglesLevel {
  size: number
  /** Row by row: 0 none, else a rectangle's number of cells. */
  numbers: number[]
  /** The rectangles, top to bottom. */
  solution: Rect[]
  par_s: number
}

export const rectangles = {
  level: (level: number) => call<RectanglesLevel>('rectangles.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<RectanglesLevel>('rectangles.daily', { day, like }),
  /** Rectangles (by index) not holding exactly one number equal to their size, those overlapping another, and whether solved. Each must lie on the board. */
  check: (b: Pick<RectanglesLevel, 'size' | 'numbers'>, rects: Rect[]) =>
    call<{ wrong: number[]; overlaps: number[]; solved: boolean }>('rectangles.check', {
      size: b.size,
      numbers: b.numbers,
      rects,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('rectangles.stars', { par_s, ms }),
}

export interface TentsLevel {
  size: number
  /** The tree cells, in order. */
  trees: number[]
  /** Tents in each row, and in each column. */
  row_counts: number[]
  col_counts: number[]
  /** The tent cells, in order. */
  solution: number[]
  par_s: number
}

export const tents = {
  level: (level: number) => call<TentsLevel>('tents.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<TentsLevel>('tents.daily', { day, like }),
  /** Tents touching another (corners too), tents with no tree beside them, rows and columns with too many tents, and whether solved. */
  check: (b: Pick<TentsLevel, 'size' | 'trees' | 'row_counts' | 'col_counts'>, tents: number[]) =>
    call<{ touching: number[]; lonely: number[]; rows_over: number[]; cols_over: number[]; solved: boolean }>(
      'tents.check',
      { size: b.size, trees: b.trees, row_counts: b.row_counts, col_counts: b.col_counts, tents },
    ),
  stars: (par_s: number, ms: number) => call<Stars>('tents.stars', { par_s, ms }),
}

export interface MosaicLevel {
  size: number
  /** Row by row: the filled cells in that cell's 3 × 3 square (itself included), or null when not shown. */
  clues: (number | null)[]
  /** Row by row: true filled. */
  solution: boolean[]
  par_s: number
}

export const mosaic = {
  level: (level: number) => call<MosaicLevel>('mosaic.level', { level }),
  /** The puzzle for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<MosaicLevel>('mosaic.daily', { day, like }),
  /** Numbers that can no longer be met (too many filled around, or too few cells left), and whether solved. `grid` row by row: 0 not played, 1 filled, 2 marked empty. */
  check: (p: Pick<MosaicLevel, 'size' | 'clues'>, grid: number[]) =>
    call<{ wrong: number[]; solved: boolean }>('mosaic.check', { size: p.size, clues: p.clues, grid }),
  stars: (par_s: number, ms: number) => call<Stars>('mosaic.stars', { par_s, ms }),
}

/** A vehicle: across (else down), its length, and its row (across) or column (down). */
export interface Vehicle {
  across: boolean
  len: number
  line: number
}

export interface UnjamLevel {
  size: number
  /** The red car's row; it leaves on the right. */
  exit_row: number
  /** The red car first. */
  vehicles: Vehicle[]
  /** Each vehicle's place along its lane (column across, row down). */
  start: number[]
  /** Roadblocks' cells. */
  walls: number[]
  /** The fewest moves: at or under it earns 3 stars. */
  optimal: number
  /** [vehicle, to] slides that take the fewest moves. */
  solution: [number, number][]
  fallback: boolean
}

type UnjamBoard = Pick<UnjamLevel, 'size' | 'vehicles' | 'walls'>
const unjamBoard = (b: UnjamBoard) => ({ size: b.size, vehicles: b.vehicles, walls: b.walls })

export const unjam = {
  level: (level: number) => call<UnjamLevel>('unjam.level', { level }),
  /** The board for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<UnjamLevel>('unjam.daily', { day, like }),
  /** The places vehicle `vehicle` can slide to, [lo, hi]: a drag's limits. */
  range: (b: UnjamBoard, pos: number[], vehicle: number) =>
    call<[number, number]>('unjam.range', { ...unjamBoard(b), pos, vehicle }),
  /** The places after sliding `vehicle` to `to`, or null when it can't get there. */
  slide: (b: UnjamBoard, pos: number[], vehicle: number, to: number) =>
    call<number[] | null>('unjam.slide', { ...unjamBoard(b), pos, vehicle, to }),
  /**
   * The log played from the start: a slide is the vehicle's letter (a = the red car) and where to
   * ("b3"), "-" an undo, "*" a reset. Sliding the vehicle just moved again is the same move; undo
   * and reset never give one back. Null when a step is illegal.
   */
  replay: (b: UnjamBoard & Pick<UnjamLevel, 'start'>, log: string) =>
    call<{ pos: number[]; out: boolean; moves: number } | null>('unjam.replay', { ...unjamBoard(b), start: b.start, log }),
  /** The fewest [vehicle, to] slides out from `pos` (a hint), or null. */
  solve: (b: UnjamBoard, pos: number[]) => call<[number, number][] | null>('unjam.solve', { ...unjamBoard(b), pos }),
  stars: (optimal: number, moves: number) => call<Stars>('unjam.stars', { optimal, moves }),
}

export interface WaterLevel {
  size: number
  /** Row by row, each tile's openings: N 1, E 2, S 4, W 8. Water enters the top-left tile from the west and leaves the bottom-right one east. */
  tiles: number[]
  /** The tiles as built (solved). */
  built: number[]
  /** The built pipe's cells from the tank to the tap. */
  route: number[]
  par_s: number
}

export const waterworks = {
  level: (level: number) => call<WaterLevel>('waterworks.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<WaterLevel>('waterworks.daily', { day, like }),
  /** With each tile turned `turns[k]` quarters clockwise (a tap adds one): the wet tiles, and whether the water reaches the tap. */
  check: (b: Pick<WaterLevel, 'size' | 'tiles'>, turns: number[]) =>
    call<{ wet: number[]; solved: boolean }>('waterworks.check', { size: b.size, tiles: b.tiles, turns }),
  /** "Turn a tile": the first route tile not as built, as [cell, its turns from the start]; null when none. */
  hint: (b: Omit<WaterLevel, 'par_s'>, turns: number[]) =>
    call<[number, number] | null>('waterworks.hint', { size: b.size, tiles: b.tiles, built: b.built, route: b.route, turns }),
  stars: (par_s: number, ms: number) => call<Stars>('waterworks.stars', { par_s, ms }),
}

export type SwipeDir = 'up' | 'down' | 'left' | 'right'

export interface SprintState {
  /** Row by row: 0 empty, else the tile. */
  board: number[]
  /** New tiles made so far (the next one's number). */
  spawns: number
  /** Merge points. */
  score: number
  /** Moves made. */
  used: number
}

export interface SprintLevel {
  size: number
  seed: number
  four_pct: number
  /** Build this tile within `moves` moves. */
  target: number
  moves: number
  /** The bot's moves to the target: at or under it earns 3 stars. */
  par: number
  board: number[]
  /** The bot's swipes (0 up, 1 down, 2 left, 3 right). */
  solution: number[]
}

type SprintGame = Pick<SprintLevel, 'size' | 'seed' | 'four_pct'>
const sprintGame = (g: SprintGame) => ({ size: g.size, seed: g.seed, four_pct: g.four_pct })

export const sprint2048 = {
  level: (level: number) => call<SprintLevel>('sprint_2048.level', { level }),
  /** The game for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<SprintLevel>('sprint_2048.daily', { day, like }),
  newGame: (g: SprintGame) => call<SprintState>('sprint_2048.new_game', sprintGame(g)),
  /** A swipe: the merge, then the next tile (the same for a move taken back: undo keeps the old state). Nothing moved: not a move. */
  play: (g: SprintGame, state: SprintState, dir: SwipeDir) =>
    call<{
      state: SprintState
      moved: boolean
      gained: number
      merged: number[]
      /** The new tile's cell. */
      fresh: number | null
      /** False: stuck, the game is over. */
      can_move: boolean
    }>('sprint_2048.play', { ...sprintGame(g), state, dir }),
  stars: (par: number, moves: number) => call<Stars>('sprint_2048.stars', { par, moves }),
}

export type MakeOp = '+' | '-' | '*' | '/'
/** A whole number, or a fraction as text ("8/3"). */
export type Exact = number | string

export interface MakePuzzle {
  numbers: number[]
  difficulty: 'easy' | 'medium' | 'hard'
  /** Ways to reach the target (the same terms in another order or grouping are one way). */
  ways: number
  /** The plainest way, with + - * / and parentheses ("(13-10+1)*6"). */
  answer: string
  /** The number its last step joins (the "Last number" hint); null when it joins two pairs. */
  last: number | null
}

export interface MakeLevel {
  target: number
  ops: MakeOp[]
  fractions: boolean
  /** Five puzzles, easiest first. */
  puzzles: MakePuzzle[]
  par_s: number
}

type MakeRules = Pick<MakeLevel, 'target' | 'ops' | 'fractions'>
const makeRules = (r: MakeRules) => ({ target: r.target, ops: r.ops, fractions: r.fractions })

export const make24 = {
  level: (level: number) => call<MakeLevel>('make_24.level', { level }),
  /** The set for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<MakeLevel>('make_24.daily', { day, like }),
  /** How the numbers reach the target, or null. */
  solve: (r: MakeRules, numbers: number[]) =>
    call<{ ways: number; answer: string; last: number | null } | null>('make_24.solve', { ...makeRules(r), numbers }),
  /**
   * An answer's steps when it uses each number once and reaches the target by the rules (the
   * first step: the "First step" hint); else why not (`code`: invalid_answer, operation_off,
   * negative_step, divide_by_zero, fraction_step, not_target; `message` for the player).
   */
  check: (r: MakeRules, numbers: number[], answer: string) =>
    call<{
      solved: boolean
      steps: { a: Exact; op: MakeOp; b: Exact; result: Exact }[]
      code: string | null
      message: string | null
    }>('make_24.check', { ...makeRules(r), numbers, answer }),
  stars: (par_s: number, ms: number) => call<Stars>('make_24.stars', { par_s, ms }),
}

export interface CodeLevel {
  length: number
  /** Symbols are 0 to symbols − 1 (colours or digits). */
  symbols: number
  repeats: boolean
  max_guesses: number
  /** At or under it earns 3 stars. */
  par: number
  secret: number[]
}

type CodeRules = Pick<CodeLevel, 'length' | 'symbols' | 'repeats'>
const codeRules = (c: CodeRules) => ({ length: c.length, symbols: c.symbols, repeats: c.repeats })

export const codeBreaker = {
  level: (level: number) => call<CodeLevel>('code_breaker.level', { level }),
  /** The code for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<CodeLevel>('code_breaker.daily', { day, like }),
  /** [right and in place, right but in the wrong place]; throws for a guess the code's rules refuse (not full, a repeat). */
  clue: (c: CodeRules & Pick<CodeLevel, 'secret'>, guess: number[]) =>
    call<[number, number]>('code_breaker.clue', { ...codeRules(c), secret: c.secret, guess }),
  /** How many codes still fit every clue (the assist). */
  codesLeft: (c: CodeRules, guesses: number[][], clues: [number, number][]) =>
    call<number>('code_breaker.codes_left', { ...codeRules(c), guesses, clues }),
  stars: (par: number, guesses: number) => call<Stars>('code_breaker.stars', { par, guesses }),
}

export interface GolfPoint {
  x: number
  y: number
}

/** Course units: 100 wide, 140 tall, y down. */
export interface GolfHole {
  tee: GolfPoint
  cup: GolfPoint
  walls: { x: number; y: number; w: number; h: number }[]
  sand: { x: number; y: number; r: number }[]
  trees: { x: number; y: number; r: number }[]
}

export interface GolfLevel {
  hole: GolfHole
  /** At or under it earns 3 stars. */
  par: number
  max_shots: number
  /** A hole in one from the tee. */
  ace: { angle: number; power: number }
}

export interface GolfShot {
  /** Where the ball stopped (the cup's centre when sunk). */
  x: number
  y: number
  sunk: boolean
  steps: number
  /** How long it rolls: the path's animation. */
  ms: number
  /** How near the cup it came. */
  closest: number
  /** The start, a point every 1000 / 60 ms, the stop. */
  path: [number, number][]
  /** The shot as played: to a tenth of a degree, a hundredth of power (at least 0.05). */
  angle: number
  power: number
}

export type GolfOutcome = 'ace' | 'albatross' | 'eagle' | 'birdie' | 'par' | 'bogey' | 'double_bogey' | 'over' | 'out'

export const miniGolf = {
  level: (level: number) => call<GolfLevel>('mini_golf.level', { level }),
  /** The hole for a day (days since 1970), as crowded as level `like`'s. */
  daily: (day: number, like: number) => call<GolfLevel>('mini_golf.daily', { day, like }),
  /** A shot from `ball`: `angle` in degrees (0 aims right, 270 up), `power` 0 to 1. */
  shot: (hole: GolfHole, ball: GolfPoint, angle: number, power: number) =>
    call<GolfShot>('mini_golf.shot', { hole, ball, angle, power }),
  /** The hole's name for `shots` (out when not sunk). */
  outcome: (shots: number, par: number, sunk: boolean) => call<GolfOutcome>('mini_golf.outcome', { shots, par, sunk }),
  stars: (par: number, shots: number) => call<Stars>('mini_golf.stars', { par, shots }),
}

export interface ToggleLevel {
  size: number
  /** Row by row: true on. */
  lights: boolean[]
  /** The fewest taps that turn every light off. */
  solution: number[]
  /** Their count: at or under it earns 3 stars. */
  par: number
}

export const lightToggle = {
  level: (level: number) => call<ToggleLevel>('light_toggle.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<ToggleLevel>('light_toggle.daily', { day, like }),
  /** A tap on `cell`: it and the lights beside it (not at a corner) flip. Solved once every light is off. */
  tap: (b: Pick<ToggleLevel, 'size'>, lights: boolean[], cell: number) =>
    call<{ lights: boolean[]; solved: boolean }>('light_toggle.tap', { size: b.size, lights, cell }),
  /** The fewest taps that turn every light off, or null when none do. */
  solve: (b: Pick<ToggleLevel, 'size'>, lights: boolean[]) => call<number[] | null>('light_toggle.solve', { size: b.size, lights }),
  stars: (par: number, taps: number) => call<Stars>('light_toggle.stars', { par, taps }),
}

export interface MirrorLevel {
  size: number
  /** The laser's edge cell, and the way it shoots (into the board). */
  laser: { cell: number; dir: Arrow['dir'] }
  targets: number[]
  walls: number[]
  /** The mirrors' cells, in order. */
  mirrors: number[]
  /** Each mirror's slant at the start: 0 "/", 1 "\". */
  start: number[]
  /** Each mirror's slant after the fewest turns. */
  solution: number[]
  /** The fewest turns: at or under it earns 3 stars. */
  par: number
}

type MirrorBoard = Pick<MirrorLevel, 'size' | 'laser' | 'targets' | 'walls' | 'mirrors'>
const mirrorBoard = (b: MirrorBoard) => ({ size: b.size, laser: b.laser, targets: b.targets, walls: b.walls, mirrors: b.mirrors })

export const mirrors = {
  level: (level: number) => call<MirrorLevel>('mirrors.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<MirrorLevel>('mirrors.daily', { day, like }),
  /**
   * The beam with each mirror at `slants` (a tap turns one: 0 ↔ 1): the cells it crosses from
   * the laser's, its way at the end (off the board or into a wall), the targets it passes, and
   * whether it passes them all.
   */
  beam: (b: MirrorBoard, slants: number[]) =>
    call<{ path: number[]; out: Arrow['dir']; hit: number[]; solved: boolean }>('mirrors.beam', { ...mirrorBoard(b), slants }),
  /** The slants after the fewest turns from `slants` that solve the board, or null. */
  solve: (b: MirrorBoard, slants: number[]) => call<number[] | null>('mirrors.solve', { ...mirrorBoard(b), slants }),
  stars: (par: number, taps: number) => call<Stars>('mirrors.stars', { par, taps }),
}

/** Where a piece lies: its quarter turns clockwise from the tray, and its top-left cell. */
export interface FitSpot {
  turns: number
  cell: number
}

export interface FitLevel {
  rows: number
  cols: number
  /** The shape's cells, row by row. */
  shape: number[]
  /** The tray: each piece's squares as [row, column] from its top-left corner, as dealt. */
  pieces: [number, number][][]
  /** One fill (any exact fill wins). */
  solution: FitSpot[]
  par_s: number
}

type FitBoard = Pick<FitLevel, 'rows' | 'cols' | 'shape' | 'pieces'>
const fitBoard = (b: FitBoard) => ({ rows: b.rows, cols: b.cols, shape: b.shape, pieces: b.pieces })

export const shapeFit = {
  level: (level: number) => call<FitLevel>('shape_fit.level', { level }),
  /** The puzzle for a day (days since 1970), with as many pieces as level `like`. */
  daily: (day: number, like: number) => call<FitLevel>('shape_fit.daily', { day, like }),
  /** A piece turned a quarter clockwise `turns` times (never flipped), its top-left corner at [0, 0]. */
  turned: (piece: [number, number][], turns: number) => call<[number, number][]>('shape_fit.turned', { piece, turns }),
  /** The pieces after laying piece `piece` at `spot` (moved if it was down), or null when it leaves the shape or overlaps another. */
  place: (b: FitBoard, placed: (FitSpot | null)[], piece: number, spot: FitSpot) =>
    call<(FitSpot | null)[] | null>('shape_fit.place', { ...fitBoard(b), placed, piece, spot }),
  /** The cells the pieces cover, and whether they fill the shape exactly. */
  check: (b: FitBoard, placed: (FitSpot | null)[]) =>
    call<{ covered: number[]; solved: boolean }>('shape_fit.check', { ...fitBoard(b), placed }),
  stars: (par_s: number, ms: number) => call<Stars>('shape_fit.stars', { par_s, ms }),
}

/** A Brick Jam brick: its top-left cell and size, its colour (0..7), a stacked top layer's colour, an arrow's axis. */
export interface JamBrick {
  r: number
  c: number
  h: number
  w: number
  color: number
  /** The layer on top: the brick's colour until it leaves. */
  top?: number
  /** An arrow brick moves only along its row (`across`) or its column (`down`). */
  arrow?: 'across' | 'down'
  /** Out of the board. */
  gone?: boolean
}

/** A gate in the frame (the rest is wall): its side, first cell along it and length. */
export interface JamGate {
  side: Arrow['dir']
  at: number
  len: number
  color: number
  /** Shut until this many layers are out. */
  frozen?: number
}

/** An ice block: a wall inside the board until `melt` layers are out. */
export interface JamIce {
  r: number
  c: number
  h: number
  w: number
  melt: number
}

/**
 * One drag: brick `brick` to the place `to`, anywhere it can get to a cell at a time over free cells
 * (an arrow brick along its arrow only), or out of the board from the place `out` through the gate
 * it meets there. A place is a top-left cell: row × cols + column.
 */
export type JamMove = { brick: number; to: number } | { brick: number; out: number }

export interface JamLevel {
  rows: number
  cols: number
  gates: JamGate[]
  ice: JamIce[]
  bricks: JamBrick[]
  /** The fewest moves: at or under it earns 3 stars. */
  par: number
  solution: JamMove[]
}

/** Where a brick can go in one drag: the places it can get to (not its own) and those it can leave from. */
export interface JamReach {
  to: number[]
  out: number[]
}

export interface JamSlid {
  bricks: JamBrick[]
  /** Layers out so far. */
  out: number
  /** This move took the brick (or its top layer) out. */
  exited: boolean
  won: boolean
}

type JamBoard = Pick<JamLevel, 'rows' | 'cols' | 'gates' | 'ice'>
const jamBoard = (b: JamBoard) => ({ rows: b.rows, cols: b.cols, gates: b.gates, ice: b.ice })

export const brickJam = {
  level: (level: number) => call<JamLevel>('brick_jam.level', { level }),
  /** The board for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<JamLevel>('brick_jam.daily', { day, like }),
  /** Where brick `brick` can go with `out` layers out. */
  reach: (b: JamBoard, bricks: JamBrick[], out: number, brick: number) =>
    call<JamReach>('brick_jam.reach', { ...jamBoard(b), bricks, out, brick }),
  /** The board after a move, or null when it isn't allowed. */
  slide: (b: JamBoard, bricks: JamBrick[], out: number, move: JamMove) =>
    call<JamSlid | null>('brick_jam.slide', { ...jamBoard(b), bricks, out, move }),
  stars: (par: number, moves: number) => call<Stars>('brick_jam.stars', { par, moves }),
}
