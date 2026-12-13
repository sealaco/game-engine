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
  if ('error' in answer) throw new Error(`games-engine ${fn}: ${answer.error}`)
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
    call<{ done: number[]; over: number[]; solved: boolean }>('bridges.check', { islands: b.islands, edges: b.edges, crosses: b.crosses, bridges: built }),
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
