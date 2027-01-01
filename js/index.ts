/**
 * The games' rules from the Rust engine (src/), typed for the apps. Every call is synchronous:
 * JSON in, JSON out: through WebAssembly (`call.ts`), or on a phone through the app's native
 * module, the engine compiled natively (`call.native.ts`).
 *
 * The package ships the Mossgrid build (`build-js.sh`): of the calls below it has Mossgrid's own calls for its games (everything
 * outside `lapromo`) and, in `lapromo`, the ten games it plays by La Promo's rules: `arrowEscape`,
 * `lightToggle`, `mirrors`, `shapeFit` (since 0.4.0) and `loneTile`, `triples`, `missingPiece`,
 * `whatComesNext`, `equation`, `trace` (since 0.5.0), and `safeSweep`'s play (since 0.5.1: Mossgrid's boards
 * as the puzzle, La Promo's lives). Any other call there throws `no function`.
 */
import { callJson } from './call'

function call<T>(fn: string, args: object = {}): T {
  const answer = JSON.parse(callJson(JSON.stringify({ fn, args })))
  if ('error' in answer) throw new Error(`game-engine ${fn}: ${answer.error}`)
  return answer.ok as T
}

/** What an accepted move gives back (CONTRACT.md). */
export interface Moved<State, Answer> {
  state: State
  answer: Answer
  finished: boolean
  /** Milliseconds to take off the game's clock (an answer showing off the clock). */
  pause_ms: number
}

/** A move the rules refuse: the call worked, the move didn't. */
export interface Refused {
  error: { code: string; message: string }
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

/** La Promo's field names; what is left out takes La Promo's default. */
export interface BridgesSettings {
  size?: number
  islands?: number
  max_bridges?: number
}

export interface BridgesPuzzle extends Omit<BridgesLevel, 'par_s'> {
  /** The board has one solution (false: the best of the networks tried). */
  unique: boolean
  /** Bridges a pair of islands may share. */
  max_bridges: number
}

/** The bridges on each link (the answers a submit sends) and the taps made. */
export interface BridgesState {
  answers: number[]
  moves: number
}

export interface BridgesMarks {
  /** Islands with exactly their number. */
  done: number[]
  /** Islands over it. */
  over: number[]
  /** No two built bridges cross. */
  legal: boolean
  solved: boolean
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
    call<BridgesMarks>('bridges.check', { islands: b.islands, edges: b.edges, crosses: b.crosses, bridges: built }),
  // The contract's calls (CONTRACT.md): the same puzzle for the server and every app.
  make: (seed: number, settings: BridgesSettings = {}) => call<BridgesPuzzle>('bridges.make', { seed, settings }),
  start: (puzzle: BridgesPuzzle) => call<BridgesState>('bridges.start', { puzzle }),
  view: (puzzle: BridgesPuzzle, state: BridgesState) =>
    call<Pick<BridgesPuzzle, 'size' | 'islands' | 'edges' | 'crosses'> & { answers: number[] }>('bridges.view', { puzzle, state }),
  /** A tap on link `link`: refused (`invalid_move`, `blocked`, `game_finished`) or the new state with its marks. */
  move: (puzzle: BridgesPuzzle, state: BridgesState, link: number) =>
    call<Moved<BridgesState, BridgesMarks>>('bridges.move', { puzzle, state, move: { link } }),
  /** Whether the answers are a board of the puzzle's links (`valid`) and what they make. */
  checkAnswers: (puzzle: BridgesPuzzle, answers: number[]) =>
    call<BridgesMarks & { valid: boolean }>('bridges.check', { puzzle, answers }),
  result: (puzzle: BridgesPuzzle, state: BridgesState) =>
    call<{ valid: boolean; built: number; legal: boolean; solved: boolean; islands: number; islands_done: number; moves: number }>(
      'bridges.result', { puzzle, state }),
  /** The least a person takes at the puzzle: 600 ms an island. */
  timing: (puzzle: BridgesPuzzle, state?: BridgesState) => call<Timing>('bridges.timing', { puzzle, state }),
  /** A board that may have more than one solution (`not_unique`). */
  issues: (puzzle: BridgesPuzzle) => call<Issue[]>('bridges.issues', { puzzle }),
  reveal: (puzzle: BridgesPuzzle, state: BridgesState) => call<{ solution: number[] }>('bridges.reveal', { puzzle, state }),
  /** A solution found from the numbers, the taps it takes (the par) and whether it is the only one. */
  solve: (puzzle: BridgesPuzzle) =>
    call<{ solution: number[] | null; moves: number | null; unique: boolean }>('bridges.solve', { puzzle }),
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

export type SudokuDifficulty = 'easy' | 'medium' | 'hard' | 'expert'

export interface SudokuPuzzle {
  /** 9 × 9, row by row: 0 empty, else a locked number. */
  givens: number[]
  solution: number[]
  par_s: number
}

export const sudoku = {
  /** Puzzle `number` (from 1, without end) of a difficulty: the same on every phone. */
  puzzle: (difficulty: SudokuDifficulty, number: number) => call<SudokuPuzzle>('sudoku.puzzle', { difficulty, number }),
  /** Cells clashing in their row, column or box, and whether solved (0 empty). */
  check: (givens: number[], grid: number[]) => call<{ conflicts: number[]; solved: boolean }>('sudoku.check', { givens, grid }),
  stars: (par_s: number, ms: number) => call<Stars>('sudoku.stars', { par_s, ms }),
}

export interface ChessPuzzle {
  fen: string
  /** The other side's move first (`e2e4`, `e7e8q`), then the player's and theirs in turn; the player's is last. */
  moves: string[]
}

export interface ChessView {
  /** 64 letters, a8 to h1 row by row: white in capitals, `.` empty. */
  squares: string
  /** White is to move. */
  white: boolean
  /** Every legal move. */
  moves: string[]
  /** The square of the king in check. */
  check: number | null
  /** The last move's two squares. */
  last: [number, number] | null
}

export const chess = {
  /** The board after `at` of the puzzle's moves. */
  view: (puzzle: ChessPuzzle, at: number) => call<ChessView>('chess.view', { puzzle, at }),
  /** The player's move (a legal one) after `at` moves: right when it is the puzzle's, or mates another way. */
  move: (puzzle: ChessPuzzle, at: number, move: string) =>
    call<{ right: boolean; solved: boolean; view: ChessView }>('chess.move', { puzzle, at, move }),
  /** A new player's rating. */
  start: () => call<number>('chess.start'),
  /** The rating after a puzzle rated `puzzle`; `played`: the rated puzzles before it. */
  rated: (rating: number, played: number, puzzle: number, won: boolean) =>
    call<number>('chess.rated', { rating, played, puzzle, won }),
}

export interface GoPuzzle {
  size: number
  /** Row by row: `.` empty, `b` black, `w` white. */
  stones: string
  /** The point that can't be played now (a ko). */
  ko?: number | null
  /** One of the white stones to take. */
  target: number
  /** Black's moves left. */
  left: number
}

export interface GoPlayed {
  /** The rules allow the move. */
  legal: boolean
  /** It still takes the stones in time. */
  right: boolean
  solved: boolean
  /** The stones after it. */
  stones: string
  /** Where White answers; none when solved or White passes. */
  answer: number | null
  /** What is left to solve after the answer. */
  next: GoPuzzle
}

export const go = {
  play: (puzzle: GoPuzzle, at: number) => call<GoPlayed>('go.play', { puzzle, at }),
  /** A right point to play. */
  hint: (puzzle: GoPuzzle) => call<number | null>('go.hint', { puzzle }),
  /** Each wrong move or hint costs a star. */
  stars: (misses: number) => call<Stars>('go.stars', { misses }),
}

/** A game of Reversi: 64 squares row by row (`.`, `d` dark, `l` light) and whose move it is. Dark begins. */
export interface ReversiState {
  squares: string
  light: boolean
}
export interface ReversiView {
  state: ReversiState
  moves: { at: number; flips: number[] }[]
  dark: number
  light: number
  /** The side to move has just moved: the other had no move. */
  again: boolean
  over: 'light' | 'dark' | 'draw' | null
}

export const reversi = {
  start: () => call<ReversiView>('reversi.start'),
  view: (state: ReversiState) => call<ReversiView>('reversi.view', { state }),
  /** The game after a disc at one of the view's moves. */
  play: (state: ReversiState, at: number) => call<ReversiView>('reversi.play', { state, at }),
  /** The phone's move at `level` 0 to 3; `seed` chooses between moves as good. */
  reply: (state: ReversiState, level: number, seed: number) => call<number | null>('reversi.reply', { state, level, seed }),
}

/** A game of Checkers: 64 squares row by row (`.`, men `l` and `d`, kings `L` and `D`), whose move it is, and the moves with no jump and no man moved. */
export interface CheckersState {
  squares: string
  light: boolean
  quiet: number
}
/** The squares a piece goes through, from where it stands, and those it takes. */
export interface CheckersMove {
  path: number[]
  taken: number[]
}
export interface CheckersView {
  state: CheckersState
  /** Every move of the side to move: only the jumps when there is one. */
  moves: CheckersMove[]
  /** The side that won, or a draw; null while it goes on. */
  over: 'light' | 'dark' | 'draw' | null
}

export const checkers = {
  /** The light men move up the board. */
  start: (lightFirst: boolean) => call<CheckersView>('checkers.start', { light_first: lightFirst }),
  view: (state: CheckersState) => call<CheckersView>('checkers.view', { state }),
  /** The game after one of the view's moves. */
  play: (state: CheckersState, path: number[]) => call<CheckersView>('checkers.play', { state, path }),
  /** The phone's move at `level` 0 to 3; `seed` chooses between moves as good. */
  reply: (state: CheckersState, level: number, seed: number) => call<CheckersMove | null>('checkers.reply', { state, level, seed }),
}

/** One die played: a checker from a point to another in the mover's own numbering (24 down to 1; 25 the bar, 0 off the board). */
export interface TawlaStep {
  from: number
  to: number
  die: number
}

export interface TawlaBoard {
  /** The checkers on each point by player 0's numbering 1 to 24: positive his, negative the other's. */
  pts: number[]
  bar: [number, number]
  off: [number, number]
}

/** A match of Tawla as both phones keep it: made only from the seed and the turns played. */
export interface TawlaState {
  seed: number
  /** Who played first in game 0; the games after alternate. */
  first: 0 | 1
  /** Points that win the match (1, 3 or 5). */
  to: number
  /** Games finished. */
  game: number
  score: [number, number]
  turns: number
  turn: 0 | 1
  /** The turn's dice; 0 and 0 once the match is over. */
  dice: [number, number]
  board: TawlaBoard
  winner: 0 | 1 | null
  /** The game before: who won it and for how many points. */
  last: { by: 0 | 1; points: number } | null
}

/** A turn: the steps of its dice (empty when none can be played). */
export type TawlaMove = TawlaStep[]

export interface TawlaView {
  /** The board after the steps given. */
  board: TawlaBoard
  /** Each step that may come next; `hit` sends a lone checker of the other to the bar. */
  steps: (TawlaStep & { hit: boolean })[]
  /** The steps given are a whole turn. */
  done: boolean
  /** Nothing can be played: the turn is passed with an empty move. */
  pass: boolean
}

export type TawlaEvent =
  | { kind: 'step'; from: number; to: number; die: number; hit: boolean; player: 0 | 1; board: TawlaBoard }
  | { kind: 'pass'; player: 0 | 1 }
  | { kind: 'game'; by: 0 | 1; points: number; board: TawlaBoard }

export const tawla = {
  /** A match to 1, 3 or 5 points; `first` plays first in its first game. */
  start: (seed: number, first: 0 | 1, to: 1 | 3 | 5) => call<TawlaState>('tawla.start', { seed, first, to }),
  /** What the screen needs after `steps` of the turn (none at its start); throws for steps the rules don't allow. */
  view: (state: TawlaState, steps: TawlaStep[] = []) => call<TawlaView>('tawla.view', { state, steps }),
  /** The match after `player`'s whole turn, and what happened, for the screen to play back. */
  play: (state: TawlaState, player: 0 | 1, move: TawlaMove) => call<{ state: TawlaState; events: TawlaEvent[] }>('tawla.play', { state, player, move }),
}

/**
 * 8 Ball Pool: balls and table in 1/65536 mm (`PoolTable.fp` to the mm), x across the table and y down it, the break end at the bottom.
 * `x` and `y` hold balls 0 (cue) to 15; `down` has a bit for each ball potted.
 */
export interface PoolState {
  x: number[]
  y: number[]
  down: number
  turn: 0 | 1
  /** The player who has the solids, once decided. */
  solids: 0 | 1 | null
  /** The player to move may put the cue ball anywhere (behind the head string on the break). */
  hand: boolean
  breaking: boolean
  winner: 0 | 1 | null
  shots: number
}

/** Aim in hundredths of a degree (0 up the table, clockwise), strength 1 to 1000, spin [side, follow] (right and up, each -100 to 100, within a circle of 100), and where to put the cue ball when in hand. */
export interface PoolMove {
  angle: number
  strength: number
  spin: [number, number]
  place: [number, number] | null
}

/** The film of a shot, in 0.1 mm and ms: balls that moved, or touch something then (`[ball, x, y]`), knocks (`b` 255 is the cue stick) and rail bounces at a strength 1 to 100, pots (`pocket` 0 to 5). */
export type PoolEvent =
  | { k: 'f'; t: number; b: [number, number, number][] }
  | { k: 'knock'; t: number; a: number; b: number; s: number }
  | { k: 'rail'; t: number; a: number; s: number }
  | { k: 'pot'; t: number; ball: number; pocket: number }

export interface PoolView {
  state: PoolState
  turn: 0 | 1
  hand: boolean
  breaking: boolean
  over: 0 | 1 | null
  /** Each player's balls still up once decided (the 8 last). */
  left: [number[], number[]]
  groups: [('solids' | 'stripes') | null, ('solids' | 'stripes') | null]
}

export interface PoolTable {
  fp: number
  w: number
  l: number
  /** A ball's radius. */
  r: number
  /** The head string's y: the break is from behind it. */
  head: number
  jaw_r: number
  /** Pockets (x, y, radius) and the jaw tips (x, y). */
  pockets: [number, number, number][]
  tips: [number, number][]
  /** For the aim's lines and a ball that leaves at once: the slowest and the fastest shot and what sliding takes each ms (`fp` to the mm per ms), a full spin and what a knock keeps (per cent). */
  speed: [number, number]
  slide: number
  spin: number
  bounce: number
}

export const pool = {
  table: () => call<PoolTable>('pool.table'),
  /** A match: the balls racked (the seed mixes them), the cue ball on the head string, `first` to break. */
  start: (seed: number, first: 0 | 1) => call<PoolState>('pool.start', { seed, first }),
  view: (state: PoolState) => call<PoolView>('pool.view', { state }),
  /** The nearest place the cue ball may be put to (x, y). */
  place: (state: PoolState, x: number, y: number) => call<[number, number]>('pool.place', { state, x, y }),
  /** The match after `player`'s shot, its film, and the foul it was (if any). Throws for a move the rules don't allow. */
  play: (state: PoolState, player: 0 | 1, move: PoolMove) =>
    call<{ state: PoolState; events: PoolEvent[]; foul: string | null; potted: number[] }>('pool.play', { state, player, move }),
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

/** A direction as Mossgrid's calls name it. */
export type Dir = 'up' | 'down' | 'left' | 'right'

/** A level of Arrow Escape: La Promo's puzzle (`lapromo.arrowEscape` plays it), made from the level's seed and settings. */
export interface ArrowLevel {
  puzzle: ArrowEscapePuzzle
}

export const arrowEscape = {
  /** Level 1 to 50: 5 × 5 with half the cells holding an arrow up to 10 × 10 with four in five, fewer arrows free to tap at the start as it goes. */
  level: (level: number) => call<ArrowLevel>('arrow_escape.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<ArrowLevel>('arrow_escape.daily', { day, like }),
  /** 3 stars for a clear with no blocked tap (`result.mistakes`), a star off for each, one at the least. */
  stars: (mistakes: number) => call<Stars>('arrow_escape.stars', { mistakes }),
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

/** A level of Light Toggle: La Promo's puzzle (`lapromo.lightToggle` plays it, with its undo and restart), made from the level's seed and settings. */
export interface ToggleLevel {
  puzzle: LightTogglePuzzle
}

export const lightToggle = {
  /** Level 1 to 50: 3 × 3 lit by 3 taps up to 7 × 7 lit by 13; `puzzle.par` is the fewest taps that clear it. */
  level: (level: number) => call<ToggleLevel>('light_toggle.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<ToggleLevel>('light_toggle.daily', { day, like }),
  /** 3 stars for `taps` at the par or fewer, 2 within half again, else 1 (every tap counts, undone or not). */
  stars: (par: number, taps: number) => call<Stars>('light_toggle.stars', { par, taps }),
}

/** A level of Mirrors: La Promo's puzzle (`lapromo.mirrors` plays it), made from the level's seed and settings, and its par. */
export interface MirrorLevel {
  puzzle: MirrorsPuzzle
  /** The fewest taps from the start that light every target (the way in `puzzle.solution` may take more). */
  par: number
}

export const mirrors = {
  /** Level 1 to 50: 5 × 5 with one target and two mirrors on the beam's way up to 9 × 9 with three targets and eight. */
  level: (level: number) => call<MirrorLevel>('mirrors.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<MirrorLevel>('mirrors.daily', { day, like }),
  /**
   * The beam with each mirror at `tilts` (a tap turns one: 0 ↔ 1): the cells it crosses from the laser's, its
   * way at the end (0 up, 1 right, 2 down, 3 left: off the board or into a wall) and the targets it passes.
   */
  beam: (puzzle: MirrorsPuzzle, tilts: number[]) =>
    call<{ path: number[]; out: 0 | 1 | 2 | 3; hit: number[] }>('mirrors.beam', { puzzle, tilts }),
  /** 3 stars for `taps` at the par or fewer, 2 within half again, else 1. */
  stars: (par: number, taps: number) => call<Stars>('mirrors.stars', { par, taps }),
}

/** Where a piece lies: its quarter turns clockwise from the tray, and the corner of its turned box. */
export interface FitSpot {
  turns: number
  at: number
}

/** A level of Shape Fit: La Promo's puzzle (`lapromo.shapeFit` plays it), made from the level's seed and settings, and the seconds that earn 3 stars. */
export interface FitLevel {
  puzzle: ShapeFitPuzzle
  par_s: number
}

export const shapeFit = {
  /** Level 1 to 50: 3 pieces up to 8. */
  level: (level: number) => call<FitLevel>('shape_fit.level', { level }),
  /** The puzzle for a day (days since 1970), with as many pieces as level `like`. */
  daily: (day: number, like: number) => call<FitLevel>('shape_fit.daily', { day, like }),
  /** A piece turned a quarter clockwise `turns` times (never flipped), its top-left corner at [0, 0]. */
  turned: (piece: [number, number][], turns: number) => call<[number, number][]>('shape_fit.turned', { piece, turns }),
  stars: (par_s: number, ms: number) => call<Stars>('shape_fit.stars', { par_s, ms }),
}

/** A level of Lone Tile: La Promo's puzzle (`lapromo.loneTile` plays it), made from the level's seed and settings. */
export interface LoneTileLevel {
  puzzle: LoneTilePuzzle
  /** La Promo's clock for the game, in seconds: a level is lost when it runs out. */
  time_limit_s: number
}

export const loneTile = {
  /** Level 1 to 50: 3 rounds from 2 pairs (boards of 5, 7 and 9 tiles) up to 10 rounds from 6 pairs (the last board holds 31). A level is cleared when every round's lone tile is found. */
  level: (level: number) => call<LoneTileLevel>('lone_tile.level', { level }),
  /** The game for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<LoneTileLevel>('lone_tile.daily', { day, like }),
  /** 3 stars for a clear with no wrong tap (`result.misses`), a star off for each, one at the least. */
  stars: (misses: number) => call<Stars>('lone_tile.stars', { misses }),
}

/** A level of Triples: La Promo's puzzle (`lapromo.triples` plays it), made from the level's seed and settings. */
export interface TriplesLevel {
  puzzle: TriplesPuzzle
  /** The triples to find within the clock: the level is cleared at that many (`result.found`). */
  goal: number
  /** La Promo's clock for the game, in seconds (also `puzzle.time_limit_s`). */
  time_limit_s: number
}

export const triples = {
  /** Level 1 to 50: three features on 15, 12 and 9 cards (the count of triples shown at first), then four features on 15, 12 and 9; a goal of 4 triples up to 8. */
  level: (level: number) => call<TriplesLevel>('triples.level', { level }),
  /** The game for a day (days since 1970), as hard as level `like`'s. */
  daily: (day: number, like: number) => call<TriplesLevel>('triples.daily', { day, like }),
  /** 3 stars for a clear with no wrong pick and no hint (`result.wrong`, `result.hints`), a star off for each of either, one at the least. */
  stars: (wrong: number, hints: number) => call<Stars>('triples.stars', { wrong, hints }),
}

/** A level of Missing Piece: La Promo's puzzle (`lapromo.missingPiece` plays it), made from the level's seed and settings. */
export interface MissingPieceLevel {
  puzzle: MissingPiecePuzzle
  /** The right picks that clear the level (three in five of the puzzles): a wrong pick moves on, there is no second try. */
  need: number
  /** La Promo's clock for the game, in seconds. */
  time_limit_s: number
}

export const missingPiece = {
  /** Level 1 to 50: 3 puzzles with 3 tiles to pick from up to 10 puzzles with 6. */
  level: (level: number) => call<MissingPieceLevel>('missing_piece.level', { level }),
  /** The game for a day (days since 1970), as hard as level `like`'s. */
  daily: (day: number, like: number) => call<MissingPieceLevel>('missing_piece.daily', { day, like }),
  /** 3 stars for a clear with every pick right, a star off for each wrong one (`puzzles` and `right` of `result`), one at the least. */
  stars: (puzzles: number, right: number) => call<Stars>('missing_piece.stars', { puzzles, right }),
}

/** A level of What Comes Next: La Promo's puzzle (`lapromo.whatComesNext` plays it), made from the level's seed and settings. */
export interface WhatComesNextLevel {
  puzzle: WhatComesNextPuzzle
  /** The right answers that clear the level (three in five of the puzzles). */
  need: number
  /** La Promo's clock for the game, in seconds (also `puzzle.time_limit_s`; a puzzle has `puzzle.round_s`). */
  time_limit_s: number
}

export const whatComesNext = {
  /** Level 1 to 50: 3 puzzles with one rule, 3 figures and no intruder up to 8 puzzles with three rules, 8 figures and 40 in 100 of them spot the intruder. */
  level: (level: number) => call<WhatComesNextLevel>('what_comes_next.level', { level }),
  /** The game for a day (days since 1970), as hard as level `like`'s. */
  daily: (day: number, like: number) => call<WhatComesNextLevel>('what_comes_next.daily', { day, like }),
  /** 3 stars for a clear with every answer right, a star off for each wrong one or time out (`rounds` and `right` of `result`), one at the least. */
  stars: (rounds: number, right: number) => call<Stars>('what_comes_next.stars', { rounds, right }),
}

/** A level of Equation: La Promo's puzzle (`lapromo.equation` plays it), made from the level's seed and settings, with the equation drawn by the engine. */
export interface EquationLevel {
  puzzle: EquationPuzzle
  /** La Promo's clock for the game, in seconds. */
  time_limit_s: number
}

export const equation = {
  /** Level 1 to 50: 6 characters with a first guess played, `=` shown, + and − only and 8 tries, up to 8 characters with no first guess, `=` hidden, all four operations and 6 tries (La Promo's Monday to its Sunday). */
  level: (level: number) => call<EquationLevel>('equation.level', { level }),
  /** The game for a day (days since 1970), as hard as level `like`'s. */
  daily: (day: number, like: number) => call<EquationLevel>('equation.daily', { day, like }),
  /** 3 stars for a find within the first half of the tries, 2 with a try to spare, 1 on the last; a star off for each hint (`result.tries`, `puzzle.max_tries`, `result.hints.length`), one at the least. */
  stars: (tries: number, max_tries: number, hints: number) => call<Stars>('equation.stars', { tries, max_tries, hints }),
}

/** A level of Trace: La Promo's puzzle (`lapromo.trace` plays it), made from the level's seed and settings. */
export interface TraceLevel {
  puzzle: TracePuzzle
  /** La Promo's clock for a run, in seconds. */
  time_limit_s: number
}

export const trace = {
  /** Level 1 to 50: 5 paths on the 3 × 3 grid up to La Promo's hard run of 12 paths (bigger grids, loops, coal, twists, the hexagon). A level is cleared when every path is traced (`result.traced`) with a life left. */
  level: (level: number) => call<TraceLevel>('trace.level', { level }),
  /** The run for a day (days since 1970), as hard as level `like`'s. */
  daily: (day: number, like: number) => call<TraceLevel>('trace.daily', { day, like }),
  /** 3 stars for a clear with no life lost (`result.lost`), a star off for each, one at the least. */
  stars: (lost: number) => call<Stars>('trace.stars', { lost }),
  /**
   * How a stroke stands as the finger reaches each dot, by the very rules `lapromo.trace.move` judges it by: `round` is
   * the path as `lapromo.trace.view` serves it (it holds `path`, `hazards` and `back`), `trail` the dots passed, in order,
   * and the direction comes from the puzzle (a `{ direction }` will do). `done` (every line drawn once, from an end
   * allowed: both ends, or the first only for `order`, the last only for `reverse` or a `back` path), `hazard` (a red
   * dot), `start` (off the ends allowed), `wrong` (along no line left), `lifted` (lines left: a stroke so far) or
   * `extra` (dots after the last line).
   */
  judge: (puzzle: Pick<TracePuzzle, 'direction'>, round: TraceRound, trail: number[]) =>
    call<'done' | 'hazard' | 'start' | 'wrong' | 'lifted' | 'extra'>('trace.judge', { puzzle: { direction: puzzle.direction }, round, trail }),
}

/** What `solve` says of a board: how many solutions it has (2 for two or more), the first, and whether the search finished. */
export interface Solved<T> {
  count: number
  solution: T | null
  done: boolean
}

/**
 * A level of Train Tracks: one railway from the way in (the left side of row `entry`) to the way out (the bottom of
 * column `exit`). A cell's track is the sides it leaves by, added up: 1 up, 2 right, 4 down, 8 left (0: none).
 */
export interface TrainTracksLevel {
  size: number
  entry: number
  exit: number
  /** The cells the railway runs through in each row, and in each column. */
  row_counts: number[]
  col_counts: number[]
  /** The cells whose piece is shown (the first and the last always). */
  givens: number[]
  solution: number[]
  par_s: number
}

export const trainTracks = {
  /** Level 1 to 50: 5 × 5 up to 9 × 9. */
  level: (level: number) => call<TrainTracksLevel>('train_tracks.level', { level }),
  /** The board for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<TrainTracksLevel>('train_tracks.daily', { day, like }),
  /** Rows and columns with too much track, cells where it branches, the cells joined to the way in, and whether solved. */
  check: (b: Pick<TrainTracksLevel, 'size' | 'entry' | 'exit' | 'row_counts' | 'col_counts'>, tracks: number[]) =>
    call<{ rows_over: number[]; cols_over: number[]; branches: number[]; way: number[]; solved: boolean }>('train_tracks.check', {
      size: b.size,
      entry: b.entry,
      exit: b.exit,
      row_counts: b.row_counts,
      col_counts: b.col_counts,
      tracks,
    }),
  stars: (par_s: number, ms: number) => call<Stars>('train_tracks.stars', { par_s, ms }),
}

/**
 * A level of Pearls: one closed loop through the middles of cells and through every pearl. A cell's line is the sides it
 * leaves by, added up: 1 up, 2 right, 4 down, 8 left (0: none).
 */
export interface PearlsLevel {
  size: number
  /** Row by row: 0 none, 1 white (straight on, a turn before or after), 2 black (a turn, straight on before and after). */
  pearls: number[]
  solution: number[]
  par_s: number
}

export const pearls = {
  /** Level 1 to 50. */
  level: (level: number) => call<PearlsLevel>('pearls.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<PearlsLevel>('pearls.daily', { day, like }),
  /** Cells where it branches, pearls it goes wrong on, whether it is one closed loop, and whether solved. */
  check: (b: Pick<PearlsLevel, 'size' | 'pearls'>, loops: number[]) =>
    call<{ branches: number[]; wrong: number[]; closed: boolean; solved: boolean }>('pearls.check', { size: b.size, pearls: b.pearls, loops }),
}

/** A level of Battleships: the hidden fleet, by the parts of ships in each row and column. Ships never touch, corners too. */
export interface BattleshipsLevel {
  size: number
  /** The ships' lengths, the longest first. */
  fleet: number[]
  row_counts: number[]
  col_counts: number[]
  /** The cells shown. */
  givens: number[]
  /** Each cell: 0 water, 1 a ship of one, 2 a top end, 3 a bottom one, 4 a left one, 5 a right one, 6 a middle. */
  solution: number[]
  par_s: number
}

export const battleships = {
  /** Level 1 to 50. */
  level: (level: number) => call<BattleshipsLevel>('battleships.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<BattleshipsLevel>('battleships.daily', { day, like }),
  /** Lines with too many parts, parts that touch at a corner, the ships of the fleet afloat, and whether solved; `parts`: the cells with one. */
  check: (b: Pick<BattleshipsLevel, 'size' | 'fleet' | 'row_counts' | 'col_counts'>, parts: number[]) =>
    call<{ rows_over: number[]; cols_over: number[]; touching: number[]; afloat: boolean[]; solved: boolean }>('battleships.check', {
      size: b.size,
      fleet: b.fleet,
      row_counts: b.row_counts,
      col_counts: b.col_counts,
      parts,
    }),
}

/** A level of Galaxies: divide the board into pieces, one about each star, each the same turned half way round it. */
export interface GalaxiesLevel {
  size: number
  /** In half cells from the middle of the first one: even on a cell, odd on the line after it. */
  stars: { y: number; x: number }[]
  /** Each cell's star. */
  solution: number[]
  par_s: number
}

export const galaxies = {
  /** Level 1 to 50. */
  level: (level: number) => call<GalaxiesLevel>('galaxies.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<GalaxiesLevel>('galaxies.daily', { day, like }),
  /** The stars whose galaxy is whole in itself, the cells cut off from their star, and whether solved; `owner`: each cell's star, or null. */
  check: (b: Pick<GalaxiesLevel, 'size' | 'stars'>, owner: (number | null)[]) =>
    call<{ whole: boolean[]; cut: number[]; solved: boolean }>('galaxies.check', { size: b.size, stars: b.stars, owner }),
}

/** A level of Untangle: knots on a board of 1,000 × 1,000 units and the strings between them, to lay so that none cross. */
export interface UntangleLevel {
  knots: [number, number][]
  strings: [number, number][]
  /** One way with no crossing. */
  solution: [number, number][]
  par_s: number
}

export const untangle = {
  /** Level 1 to 50. */
  level: (level: number) => call<UntangleLevel>('untangle.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<UntangleLevel>('untangle.daily', { day, like }),
  /** The strings that cross another (their places in the list), and whether none do. */
  check: (strings: [number, number][], knots: [number, number][]) => call<{ crossed: number[]; solved: boolean }>('untangle.check', { strings, knots }),
}

/** A level of Four Colours: a map of `n` areas; paint them with four colours so that no two that touch share one. */
export interface FourColoursLevel {
  n: number
  /** The fine grid the map is drawn on, a row of text each: a character for the area of each cell (0-9, A-Z, a-z). */
  rows: string[]
  /** Pairs of areas that touch (share a border of some length; a corner alone is not touching). */
  edges: [number, number][]
  /** The paint each area comes with (0 to 3), or -1. */
  fixed: number[]
  solution: number[]
  /** The dearest rule logic needs to finish it: 0 a single possibility, 1 pairs, 2 two steps, 3 chains. */
  grade: number
  par_s: number
}

export const fourColours = {
  /** Level 1 to 100. */
  level: (level: number) => call<FourColoursLevel>('four_colours.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like` of 50 (twice that of the 100). */
  daily: (day: number, like: number) => call<FourColoursLevel>('four_colours.daily', { day, like }),
  /** The pairs that touch with one paint, whether every area is painted, and whether solved; `paint`: each area's, or -1. */
  check: (edges: [number, number][], paint: number[]) => call<{ clash: [number, number][]; full: boolean; solved: boolean }>('four_colours.check', { edges, paint }),
}

/** A level of Night Flight: cities on a map `w` wide and `h` tall (thousandths of its width). Open flights between them: a short one counts 1, one longer
 * than `long` counts 2; each city's number is the sum of its flights; all cities are linked, no flights cross, none passes over a city. */
export interface NightFlightLevel {
  w: number
  h: number
  /** A flight longer than this counts 2. */
  long: number
  pts: [number, number][]
  /** Each city's number. */
  need: number[]
  /** The flights that may be opened (the others pass over a city): its two cities and what it counts (1 or 2). */
  pairs: [number, number, number][]
  /** Which flights cross, as hex text: a bit for each two flights i < j (`pairs` places), row by row, 1 where they cross. */
  cross: string
  /** The stored answer (only for hints): its flights as pairs of cities. */
  solution: [number, number][]
  /** How hard: 0 the numbers settle it, 1 it takes looking ahead (trying a flight and seeing its clash). And the size of the search that proves one answer. */
  grade: number
  effort: number
  par_s: number
}

export const nightFlight = {
  /** Level 1 to 100. */
  level: (level: number) => call<NightFlightLevel>('night_flight.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like` of 50 (twice that of the 100). */
  daily: (day: number, like: number) => call<NightFlightLevel>('night_flight.daily', { day, like }),
  /** Each city's count, whether all are linked, the flights that cross another or pass over a city, and whether solved. `flights`: pairs of cities, each once. */
  check: (level: NightFlightLevel, flights: [number, number][]) =>
    call<{ sum: number[]; linked: boolean; clash: [number, number][]; solved: boolean }>('night_flight.check', { pts: level.pts, need: level.need, flights }),
  /** The next right step from any state: open that flight, or take it back (`open` false); null when solved. */
  hint: (level: NightFlightLevel, flights: [number, number][]) =>
    call<{ a: number; b: number; open: boolean } | null>('night_flight.hint', { pts: level.pts, need: level.need, solution: level.solution, flights }),
}

/** A level of Lighthouses: a coast of `w` × `h` cells (row by row, as cell numbers), each lighthouse's beam turned to one of eight directions. */
export interface LighthousesLevel {
  w: number
  h: number
  /** The cells with a rock: a beam stops there. */
  rocks: number[]
  /** Where the lighthouses stand (a beam stops at another one too). */
  towers: number[]
  /** Ships, to be lit, and houses, to be left dark. */
  ships: number[]
  houses: number[]
  /** Each lighthouse's direction in the answer and at the start: 0 up, then clockwise, 7 up and to the left. */
  solution: number[]
  start: number[]
  /** The dearest rule logic needs to finish it: 0 a house or a ship only one lighthouse reaches, 1 a direction that leaves a ship dark. */
  grade: number
  par_s: number
}

/** What a position of Lighthouses shows: each beam's lit cells (nearest first), what is lit, and whether it is solved. */
export interface LighthousesCheck {
  beams: number[][]
  ships_lit: boolean[]
  houses_lit: boolean[]
  solved: boolean
}

export const lighthouses = {
  /** Level 1 to 100. */
  level: (level: number) => call<LighthousesLevel>('lighthouses.level', { level }),
  /** `dirs`: each lighthouse's direction. */
  check: (level: LighthousesLevel, dirs: number[]) => call<LighthousesCheck>('lighthouses.check', { ...level, dirs }),
  /** The next lighthouse to point right (as logic settles them, not yet so in `dirs`), the direction, and the ships and houses (cells) that decide it. */
  hint: (level: LighthousesLevel, dirs: number[]) => call<{ tower: number; dir: number; cells: number[] } | null>('lighthouses.hint', { ...level, dirs }),
}

/** A level of Snakes: a board of snakes lying along their own bends; tap one, and it slithers out if nothing is in front of its head. */
export interface SnakesLevel {
  cols: number
  rows: number
  /** Cells the board leaves out (a picture's shape), as cell numbers (row * cols + column); a snake's way passes over them. */
  holes: number[]
  /** Each snake's cells, the head first; it looks along the line from its second cell to its first, and its way is that line to the edge. */
  snakes: number[][]
  /** How many snakes can leave at the start, and the longest chain of "this one first". */
  free: number
  depth: number
  par_s: number
}

/** What a board of Snakes holds: `gone` says for each snake whether it has left. */
export interface SnakesCheck {
  /** The snake each would bump into (the nearest in its way), or null: it is free, or has left. */
  by: (number | null)[]
  /** The empty cells before that snake (before the edge, for a free one): how far a tap runs. */
  reach: number[]
  /** The snakes that can leave now. */
  free: number[]
  solved: boolean
}

export const snakes = {
  /** Level 1 to 100. */
  level: (level: number) => call<SnakesLevel>('snakes.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like` of 50 (twice that of the 100). */
  daily: (day: number, like: number) => call<SnakesLevel>('snakes.daily', { day, like }),
  check: (level: SnakesLevel, gone: boolean[]) => call<SnakesCheck>('snakes.check', { ...level, gone }),
  /** A snake that can leave, the one at the head of the longest chain (from any state), or null when all have left. */
  hint: (level: SnakesLevel, gone: boolean[]) => call<number | null>('snakes.hint', { ...level, gone }),
  /** 3 stars for a clear with no heart lost and no hint, a star off for each of them, one at the least. */
  stars: (misses: number) => call<Stars>('snakes.stars', { misses }),
}

/**
 * A level of Cats: a lawn of `cols` × `rows` cells (row by row), some of them hedges no garden may cover. Each cat has a number: grow a
 * garden from every cat over neighbouring cells that holds the cat alone and exactly that many flowers, with no lawn left over. Any division
 * that keeps the rules wins; `solution` is one (each cell's cat, -1 under a hedge), read only for hints.
 */
export interface CatsLevel {
  cols: number
  rows: number
  walls: number[]
  /** Where each cat sits and its number. */
  cats: number[]
  need: number[]
  flowers: number[]
  solution: number[]
  par_s: number
}

/** What a position of Cats shows: the flowers in each cat's garden, the lawn cells no garden covers, and whether it is solved. */
export interface CatsCheck {
  counts: number[]
  grass: number
  solved: boolean
}

export const cats = {
  /** Level 1 to 100. */
  level: (level: number) => call<CatsLevel>('cats.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like` of 50 (twice that of the 100). */
  daily: (day: number, like: number) => call<CatsLevel>('cats.daily', { day, like }),
  /** `own`: each cell's garden (its cat's number), or -1 for lawn; cells that don't hang together with their cat count as lawn. */
  check: (level: CatsLevel, own: number[]) => call<CatsCheck>('cats.check', { ...level, own }),
  /** The next right step from any position: a cell to give back to the lawn (`garden` -1), else a cell the garden beside it takes; null when solved. */
  hint: (level: CatsLevel, own: number[]) => call<{ cell: number; garden: number } | null>('cats.hint', { ...level, own }),
}

/** A thing put in a Suitcase: which (an index into `things`), how many quarter turns (0 or 1), its left column and the row of its top where it came to rest. */
export interface SuitcasePut {
  thing: number
  turn: number
  x: number
  y: number
}

/**
 * A level of Suitcase: an upright case `w` × `h` squares seen from the front, and the `things` to pack (a kind each, 0 to 9: compass,
 * books, camera, binoculars, vase, boots, hat, duck, radio, teapot). Things are dropped in at a column and fall until they rest;
 * nothing may rest on a fragile one (compass, camera, vase, teapot); they must all be inside. Any packing that keeps the rules wins:
 * `solution` is one, in an order it can be dropped in.
 */
export interface SuitcaseLevel {
  w: number
  h: number
  things: number[]
  solution: SuitcasePut[]
  par_s: number
}

export type SuitcaseRefusal = 'placed' | 'turn' | 'beside' | 'lid' | 'fragile'

type SuitcaseGame = Pick<SuitcaseLevel, 'w' | 'h' | 'things'>

export const suitcase = {
  /** The ten kinds: the squares each covers (x across, y down) upright and turned a quarter (the same if it doesn't turn), whether nothing may rest on it, and whether it turns. */
  kinds: () => call<{ cells: [number, number][][]; fragile: boolean; turns: boolean }[]>('suitcase.kinds', {}),
  /** Level 1 to 100. */
  level: (level: number) => call<SuitcaseLevel>('suitcase.level', { level }),
  /** Where `thing` (turned `turn` quarters) dropped at column `x` comes to rest, or why not. */
  drop: (b: SuitcaseGame, puts: SuitcasePut[], thing: number, turn: number, x: number) => call<{ y: number } | { refused: SuitcaseRefusal }>('suitcase.drop', { w: b.w, h: b.h, things: b.things, puts, thing, turn, x }),
  /** `solved`: all inside; `free`: for each put, nothing rests on it (it may come out). `puts` are in the order they were dropped. */
  check: (b: SuitcaseGame, puts: SuitcasePut[]) => call<{ valid: boolean; solved: boolean; free: boolean[] }>('suitcase.check', { w: b.w, h: b.h, things: b.things, puts }),
  /** The next thing of a packing that still works from here with the squares resting on it, or, when none works, a thing to take out. */
  hint: (b: SuitcaseGame, puts: SuitcasePut[]) => call<{ put: SuitcasePut | null; carries: [number, number][]; take: number | null }>('suitcase.hint', { w: b.w, h: b.h, things: b.things, puts }),
}

/**
 * A level of City Cables: a city of `w` × `h` squares seen from above, `cells` row by row. Lay cable between neighbouring
 * squares (what each costs depends on the ground under it) and light every house for no more than `budget`.
 */
export interface CityCablesLevel {
  w: number
  h: number
  /** Ground: 0 street (costs 1), 1 park (3), 2 river (6), 3 another building (in the way), 4 house, 5 power station. */
  cells: number[]
  /** What each station (in cell order) can light; 0 for any number. */
  caps: number[]
  budget: number
  /** The least it can cost: proven, and the budget on the hardest levels. */
  best: number
  /** Cables (pairs of neighbouring squares) lighting every house for `best`. */
  solution: [number, number][]
  par_s: number
}

export const cityCables = {
  /** Level 1 to 50. */
  level: (level: number) => call<CityCablesLevel>('city_cables.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<CityCablesLevel>('city_cables.daily', { day, like }),
  /** What the cables laid cost, which squares are cabled to a station, which houses are lit, which stations carry too many, and whether solved. */
  check: (b: Pick<CityCablesLevel, 'w' | 'h' | 'cells' | 'caps' | 'budget'>, cables: [number, number][]) =>
    call<{ cost: number; powered: boolean[]; lit: boolean[]; over: boolean[]; solved: boolean }>('city_cables.check', { w: b.w, h: b.h, cells: b.cells, caps: b.caps, budget: b.budget, cables }),
}

/**
 * A level of Garden Water: a hillside of `cols` × `rows` terraces seen from above, `heights` row by row (0 to 8; the spring's is
 * 8). Dig at most `budget` squares: from the spring, and from each dug square, the water runs into every dug square or plant
 * beside it that is lower, sharing its drops equally (level ground doesn't flow); a drop that can't be shared stays as a puddle.
 * Each plant needs exactly its drops. There is one way.
 */
export interface GardenWaterLevel {
  cols: number
  rows: number
  heights: number[]
  spring: number
  /** The drops the spring gives. */
  drops: number
  /** The squares of the plants, and the drops each needs. */
  plants: number[]
  need: number[]
  budget: number
  /** The squares to dig. */
  solution: number[]
  par_s: number
}

/** One step of help: a dug square in the way (`lift`: fill it in), else a square to dig, and the plant (its place in `plants`) its water goes on to feed. */
export interface GardenWaterHint {
  cell: number
  lift: boolean
  plant: number
}

export const gardenWater = {
  /** Level 1 to 100. */
  level: (level: number) => call<GardenWaterLevel>('garden_water.level', { level }),
  /** The drops reaching each square, the puddle left in each, the drops each plant gets, and whether solved; `dug`: the squares dug. */
  check: (b: GardenWaterLevel, dug: number[]) => call<{ water: number[]; puddle: number[]; got: number[]; dug: number; solved: boolean }>('garden_water.check', { ...b, dug }),
  /** The next step toward the one way (null once solved). */
  hint: (b: GardenWaterLevel, dug: number[]) => call<GardenWaterHint | null>('garden_water.hint', { ...b, dug }),
}

/**
 * A level of Animal Rooms: a floor plan of `cols` × `rows` squares cut into rooms, and animals (6 kinds: cat, horse,
 * elephant, lion, bull, whale) to put in the rooms' places, all of them.
 */
export interface AnimalRoomsLevel {
  cols: number
  rows: number
  /** The room of each square of the plan, row by row. */
  room: number[]
  /** Places in each room. */
  caps: number[]
  /** Each room's features, a bit each: 1 window, 2 garden, 4 water. */
  feats: number[]
  /** How many animals of each kind. */
  counts: number[]
  /** The feature each kind needs in its room (0 window, 1 garden, 2 water), or -1. */
  need: number[]
  /** Kinds that can't share a room (a kind twice: no two of it together). */
  apart: [number, number][]
  /** Kinds that can't be in rooms that share a wall. */
  far: [number, number][]
  /** Animals in their places from the start: [room, kind]. */
  fixed: [number, number][]
  /** Rooms that share a wall. */
  next: [number, number][]
  /** How many of each kind end up in each room: the one answer. */
  solution: number[][]
  par_s: number
}

export const animalRooms = {
  /** Level 1 to 50. */
  level: (level: number) => call<AnimalRoomsLevel>('animal_rooms.level', { level }),
  /** The one for a day (days since 1970), as hard as level `like`. */
  daily: (day: number, like: number) => call<AnimalRoomsLevel>('animal_rooms.daily', { day, like }),
  /** The rooms that break a clue with `put[room][kind]` animals in them, and whether every animal is housed rightly. */
  check: (b: AnimalRoomsLevel, put: number[][]) =>
    call<{ bad: boolean[]; solved: boolean }>('animal_rooms.check', { cols: b.cols, rows: b.rows, room: b.room, caps: b.caps, feats: b.feats, counts: b.counts, need: b.need, apart: b.apart, far: b.far, fixed: b.fixed, next: b.next, put }),
}

/**
 * A level of Harbour: boats on a grid of water, stone and currents. A swipe sends a boat gliding until something stops it
 * (stone, the edge, another boat); a current it glides over turns it along the flow. Each boat has its own dock.
 * Cells are numbered row by row; directions are 0 up, 1 right, 2 down, 3 left.
 */
export interface HarbourLevel {
  cols: number
  rows: number
  /** Each cell: 0 water, 1 stone (quay or rock). */
  cells: number[]
  /** Each cell's current: a direction, or -1 for none. */
  flow: number[]
  /** Where each boat starts, and its dock. */
  boats: number[]
  docks: number[]
  /** The fewest swipes that bring every boat to its dock (proven by a search). */
  best: number
}

export const harbour = {
  /** Level 1 to 100. */
  level: (level: number) => call<HarbourLevel>('harbour.level', { level }),
  /** Boat `boat` of `boats` swiped towards `dir`: the cells it passes (first and last included), all the boats' places after it, and whether each is in its dock. Null when it can't move that way. */
  swipe: (b: HarbourLevel, boats: number[], boat: number, dir: number) =>
    call<{ path: number[]; boats: number[]; solved: boolean } | null>('harbour.swipe', { cols: b.cols, rows: b.rows, cells: b.cells, flow: b.flow, docks: b.docks, boats, boat, dir }),
  /** The next swipe of a shortest way to the docks, with the cell the boat comes to rest in; null when the boats are home or no way is left from here (undo). */
  hint: (b: HarbourLevel, boats: number[]) => call<{ boat: number; dir: number; rests: number } | null>('harbour.hint', { cols: b.cols, rows: b.rows, cells: b.cells, flow: b.flow, docks: b.docks, boats }),
  /** 3 stars at the fewest swipes, 2 within half as many again, else 1. */
  stars: (best: number, moves: number) => call<Stars>('harbour.stars', { best, moves }),
}

/** A crease of a Paper Fold sheet: the line before column (`vertical`) or row `at` of the table. */
export interface PaperFoldCrease {
  vertical: boolean
  at: number
}

/** A fold: along crease number `crease`, the paper on the higher numbered side (right of a vertical crease, below a horizontal one) turns over when `high`, else the other side. */
export interface PaperFoldFold {
  crease: number
  high: boolean
}

/**
 * A level of Paper Fold: a sheet of paper (cream on its front, another colour on its back) lies on a `cols` × `rows` table, with creases
 * at fixed lines. A fold turns the paper on one side of a crease over the line, on top of what lies on the other side; it must land on the
 * table, and leave paper behind. Fold until what is seen from above is the `target`: the look of each square (a number as in
 * `PaperFoldView.looks`), cropped to its bounding box and moved anywhere. Squares are numbered row by row.
 */
export interface PaperFoldLevel {
  cols: number
  rows: number
  /** Each square of the table: 0 for no paper, else 1 plus the mark printed on the cream side there (0 none, 1 dot, 2 leaf, 3 stripes). */
  paper: number[]
  creases: PaperFoldCrease[]
  target: { cols: number; rows: number; cells: number[] }
  /** The fewest folds that make the target (proven by a search). */
  best: number
}

/** What the table shows after some folds. */
export interface PaperFoldView {
  /** The top layer of each square, plus 1 (0: none): after taking 1, the low six bits are the square of the sheet it is, 64 means turned across a vertical crease and 128 across a horizontal one. */
  top: number[]
  /** What each square looks like from above: 0 none; else after taking 1, bit 0 is its back showing, bits 1-2 the mark printed there (cream side only), bit 3 a leaf turned half round. */
  looks: number[]
  /** How many layers lie on each square. */
  layers: number[]
  /** The table shows the target. */
  solved: boolean
}

export const paperFold = {
  /** Level 1 to 100. */
  level: (level: number) => call<PaperFoldLevel>('paper_fold.level', { level }),
  /** The table after `folds` made one by one from the start; null when one of them can't be made (no paper on a side, or paper that would land off the table). */
  play: (b: PaperFoldLevel, folds: PaperFoldFold[]) => call<PaperFoldView | null>('paper_fold.play', { cols: b.cols, rows: b.rows, paper: b.paper, creases: b.creases, target: b.target, folds }),
  /** The next fold of a shortest way to the target from the table after `folds`; null when it shows the target or no way is left (undo). */
  hint: (b: PaperFoldLevel, folds: PaperFoldFold[]) => call<PaperFoldFold | null>('paper_fold.hint', { cols: b.cols, rows: b.rows, paper: b.paper, creases: b.creases, target: b.target, folds }),
  /** 3 stars at the fewest folds, 2 within half as many again, else 1. */
  stars: (best: number, folds: number) => call<Stars>('paper_fold.stars', { best, moves: folds }),
}

/**
 * A level of Paper Colours: a sheet of coloured paper cut into areas. Choose a colour and tap an area: all of it (and the
 * neighbours of its colour that touch it) takes that colour and joins those that already have it. Make the sheet one colour in
 * the fewest taps. The sheet is a grid of squares (`kind` 0) or triangles (`kind` 1: `cols` of them in a row, an up one and a
 * down one in turn, the first row's first one up); `cells` says which area each cell belongs to, row by row.
 */
export interface PaperColoursLevel {
  kind: number
  cols: number
  rows: number
  cells: number[]
  /** The pairs of areas that touch along a side. */
  edges: [number, number][]
  /** Each area's colour at the start, 0 to `palette` - 1. */
  colours: number[]
  palette: number
  /** The fewest taps (proven by a search). */
  best: number
}

export const paperColours = {
  /** Level 1 to 100. */
  level: (level: number) => call<PaperColoursLevel>('paper_colours.level', { level }),
  /** `area` tapped with `colour`: all the sheet's colours after it, the areas that turned, and whether the sheet is one colour. Null when it already has that colour. */
  tap: (b: PaperColoursLevel, colours: number[], area: number, colour: number) =>
    call<{ colours: number[]; turned: number[]; solved: boolean } | null>('paper_colours.tap', { edges: b.edges, colours, palette: b.palette, area, colour }),
  /** The next tap of a shortest way: the area, its colour, and the areas that join it; null when the sheet is done or the search is too long. */
  hint: (b: PaperColoursLevel, colours: number[]) => call<{ area: number; colour: number; joins: number[] } | null>('paper_colours.hint', { edges: b.edges, colours, palette: b.palette }),
  /** 3 stars at the fewest taps, 2 within half as many again, else 1. */
  stars: (best: number, taps: number) => call<Stars>('paper_colours.stars', { best, taps }),
}

/**
 * A level of Rolling Block: a stone block, 1 × 1 × 2, on a floor of tiles with gaps. A swipe tips it over an edge (standing it
 * covers one tile, lying two); off the edge it falls and is back where it was. Bring it upright into the hole. Cells are
 * numbered row by row; directions are 0 up, 1 right, 2 down, 3 left.
 */
export interface RollingBlockLevel {
  cols: number
  rows: number
  /** Each tile: 0 gap, 1 stone, 2 weak (breaks under a standing block), 3 the hole, 4 a plate any touch presses, 5 a plate only a standing block presses, 6 a bridge tile. */
  cells: number[]
  /** The group, 0 or 1, of each plate and bridge tile: a plate raises or lowers its group's bridges. */
  group: number[]
  /** The tile the block starts standing on, and the hole. */
  start: number
  goal: number
  /** The groups raised at the start (a bit each). */
  up: number
  /** The fewest moves (proven by a search). */
  best: number
}

/** The block's place: [x, y of its first tile, how it lies (0 standing, 1 along x, 2 along y), the bridges raised as bits]. */
export type RollingBlockState = [number, number, number, number]

export const rollingBlock = {
  /** Level 1 to 100. */
  level: (level: number) => call<RollingBlockLevel>('rolling_block.level', { level }),
  /** The state the level starts in. */
  first: (b: RollingBlockLevel): RollingBlockState => [b.start % b.cols, Math.floor(b.start / b.cols), 0, b.up],
  /** The block tipped towards `dir`: where it lies (when it falls, where it tried to), why it fell (null: it didn't), and whether it stands in the hole. */
  step: (b: RollingBlockLevel, state: RollingBlockState, dir: number) =>
    call<{ to: RollingBlockState; fall: 'off' | 'weak' | null; solved: boolean }>('rolling_block.step', { cols: b.cols, rows: b.rows, cells: b.cells, group: b.group, start: b.start, goal: b.goal, up: b.up, state, dir }),
  /** The next tip of a shortest way into the hole; null when the block is home or no way is left (undo). */
  hint: (b: RollingBlockLevel, state: RollingBlockState) =>
    call<number | null>('rolling_block.hint', { cols: b.cols, rows: b.rows, cells: b.cells, group: b.group, start: b.start, goal: b.goal, up: b.up, state }),
  /** 3 stars at the fewest moves, 2 within half as many again, else 1. */
  stars: (best: number, moves: number) => call<Stars>('rolling_block.stars', { best, moves }),
}

/**
 * A level of Colour Light: a bed of `w` × `h` squares (`y * w + x`) with lamps. A lamp shines along its row or column until a
 * wall or another lamp stops it; give each lamp a colour so that every flower gets exactly the mix it needs. Lights mix as
 * a set of the primaries: red 1, blue 2, yellow 4 (purple 3, orange 5, green 6). One solution.
 */
export interface ColourLightLevel {
  w: number
  h: number
  /** Squares that are walls. */
  walls: number[]
  /** Each lamp's [x, y, dx, dy]: in the margin (x or y is -1, or the bed's size) or on a square of the bed, shining toward (dx, dy). */
  lamps: [number, number, number, number][]
  /** The squares each lamp lights, nearest first. */
  beams: number[][]
  /** Each flower's [square, the mix it needs]. */
  flowers: [number, number][]
  /** Lamps may stay dark (colour 0); else every lamp needs a colour 1 to 3 (red, blue, yellow). */
  off: boolean
  solution: number[]
  par_s: number
}

const colourLightArgs = (b: ColourLightLevel) => ({ w: b.w, h: b.h, walls: b.walls, lamps: b.lamps, flowers: b.flowers, off: b.off })

export const colourLight = {
  /** Level 1 to 100. */
  level: (level: number) => call<ColourLightLevel>('colour_light.level', { level }),
  /** What each square gets, whether each flower is open, and whether solved; `colours`: each lamp's, 0 (dark) to 3. */
  check: (b: ColourLightLevel, colours: number[]) => call<{ mix: number[]; open: boolean[]; solved: boolean }>('colour_light.check', { ...colourLightArgs(b), colours }),
  /** A lamp to set rightly, and the flower whose light settles it (when logic does); null when every lamp is right. */
  hint: (b: ColourLightLevel, colours: number[]) => call<{ lamp: number; colour: number; flower: number | null } | null>('colour_light.hint', { ...colourLightArgs(b), solution: b.solution, colours }),
}

/**
 * A level of Slitherlink: draw one closed loop along the lines of the grid; a number in a cell says how many of its
 * four sides the loop uses. A board is `size` × `size` cells with (`size` + 1)² dots, and its lines are numbered: the
 * horizontal line under dot row `r` between columns `c` and `c + 1` is `r * size + c` (`r` 0 to `size`, `c` 0 to
 * `size - 1`), the vertical line between dot rows `r` and `r + 1` in dot column `c` is
 * `(size + 1) * size + r * (size + 1) + c` (`r` 0 to `size - 1`, `c` 0 to `size`). One solution.
 */
export interface SlitherlinkLevel {
  size: number
  /** Row by row: the sides of the cell the loop uses (0 to 3), or null. */
  clues: (number | null)[]
  /** The loop's lines, in order of number. */
  solution: number[]
  par_s: number
}

export const slitherlink = {
  /** Level 1 to 50: 4 × 4 up to 8 × 8, the numbers thinning out as it goes. */
  level: (level: number) => call<SlitherlinkLevel>('slitherlink.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<SlitherlinkLevel>('slitherlink.daily', { day, like }),
  /** Cells with more of their sides drawn than the number says (`over`), cells with fewer (`short`: most of them until the loop is done), dots where three or four lines meet (`branches`), whether the lines make one closed loop, and whether solved. */
  check: (b: Pick<SlitherlinkLevel, 'size' | 'clues'>, lines: number[]) =>
    call<{ over: number[]; short: number[]; branches: number[]; closed: boolean; solved: boolean }>('slitherlink.check', {
      size: b.size,
      clues: b.clues,
      lines,
    }),
  /** The loops that fit the numbers (up to two are looked for), with the first. */
  solve: (b: Pick<SlitherlinkLevel, 'size' | 'clues'>) => call<Solved<number[]>>('slitherlink.solve', { size: b.size, clues: b.clues }),
  stars: (par_s: number, ms: number) => call<Stars>('slitherlink.stars', { par_s, ms }),
}

/**
 * A level of Nurikabe: shade cells so that each number sits in an unshaded island of that many cells, with one number
 * to an island, no two islands touching side by side, every shaded cell joined to the others and no 2 × 2 block shaded.
 * One solution.
 */
export interface NurikabeLevel {
  size: number
  /** Row by row: the cells the island holds where its number sits, or null. */
  clues: (number | null)[]
  /** The shaded cells, in order. */
  solution: number[]
  par_s: number
}

export const nurikabe = {
  /** Level 1 to 50: 5 × 5 up to 8 × 8, the islands growing bigger as it goes. */
  level: (level: number) => call<NurikabeLevel>('nurikabe.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<NurikabeLevel>('nurikabe.daily', { day, like }),
  /** Cells of an unshaded group holding two numbers or more cells than its number, and shaded numbers (`wrong`), cells of a shaded 2 × 2 block (`pools`), shaded cells cut off from the biggest shaded group (`cut_off`), and whether solved. */
  check: (b: Pick<NurikabeLevel, 'size' | 'clues'>, shaded: number[]) =>
    call<{ wrong: number[]; pools: number[]; cut_off: number[]; solved: boolean }>('nurikabe.check', { size: b.size, clues: b.clues, shaded }),
  /** The shadings that fit the numbers (up to two are looked for), with the first. */
  solve: (b: Pick<NurikabeLevel, 'size' | 'clues'>) => call<Solved<number[]>>('nurikabe.solve', { size: b.size, clues: b.clues }),
  stars: (par_s: number, ms: number) => call<Stars>('nurikabe.stars', { par_s, ms }),
}

/**
 * A level of Four Tiles: the board is cut into areas; in each, shade four squares that touch, in the shape of an L, an I, a T
 * or an S. All shaded squares join, none makes a 2 × 2 block, and two pieces of one shape never touch side by side. One
 * solution, found by reasoning alone.
 */
export interface FourTilesLevel {
  size: number
  /** The area of each square, row by row. */
  area: number[]
  /** The shaded squares, in order. */
  solution: number[]
  /** How much reasoning the level takes: more is harder. */
  grade: number
  par_s: number
}

/** One step toward the answer: the square, whether it is shaded, the rule that says so and the squares that show why. */
export interface FourTilesHint {
  cell: number
  shade: boolean
  why: 'only' | 'pool' | 'touch' | 'squeeze' | 'cut' | 'bridge' | 'what_if' | 'wrong'
  because: number[]
}

export const fourTiles = {
  /** The shape (0 L, 1 I, 2 T, 3 S, or -1) of each square of a finished piece, the squares that break a rule (`bad`: 2 × 2 blocks, same shapes touching, too many in an area), the squares cut off once every area has its piece, and whether solved. */
  check: (b: Pick<FourTilesLevel, 'size' | 'area'>, shaded: number[]) => call<{ shape: number[]; bad: number[]; cut_off: number[]; solved: boolean }>('four_tiles.check', { size: b.size, area: b.area, shaded }),
  /** The next step from what the player has (null once solved); `dots` are the squares marked as not shaded. */
  hint: (b: FourTilesLevel, shaded: number[], dots: number[]) => call<FourTilesHint | null>('four_tiles.hint', { size: b.size, area: b.area, solution: b.solution, shaded, dots }),
}

/**
 * A level of Fillomino: fill every cell with a number (1 to 9) so that each region of equal numbers side by side holds
 * as many cells as the number says, which keeps two regions of one size apart. Some numbers are given. One solution.
 */
export interface FillominoLevel {
  size: number
  /** Row by row: the number given, or 0. */
  givens: number[]
  /** Row by row: the number in every cell. */
  solution: number[]
  par_s: number
}

export const fillomino = {
  /** Level 1 to 50: 4 × 4 up to 9 × 9, the numbers given thinning out and the regions growing bigger as it goes. */
  level: (level: number) => call<FillominoLevel>('fillomino.level', { level }),
  /** The board for a day (days since 1970), as big as level `like`'s. */
  daily: (day: number, like: number) => call<FillominoLevel>('fillomino.daily', { day, like }),
  /** `grid` holds a number a cell, 0 for none yet. Cells in a region bigger than its number, or not the number given there (`wrong`), and whether solved. */
  check: (b: Pick<FillominoLevel, 'size' | 'givens'>, grid: number[]) =>
    call<{ wrong: number[]; solved: boolean }>('fillomino.check', { size: b.size, givens: b.givens, grid }),
  /** The fillings that fit the givens (up to two are looked for), with the first. */
  solve: (b: Pick<FillominoLevel, 'size' | 'givens'>) => call<Solved<number[]>>('fillomino.solve', { size: b.size, givens: b.givens }),
  stars: (par_s: number, ms: number) => call<Stars>('fillomino.stars', { par_s, ms }),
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
  side: Dir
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

// ---------------------------------------------------------------- games with the contract's calls (CONTRACT.md)

/** 1 to 25 (a submit game): La Promo's content as it is. */
export interface OneTo25Puzzle {
  size: number
  shuffle: boolean
  /** `layouts[k][cell]` is the number on that cell once `k` numbers are found. */
  layouts: number[][]
  tints: number[] | null
}

export interface OneTo25Marks {
  /** The answers are a list of the grid's cells (else they count as no taps). */
  valid: boolean
  /** Each tap: found the next number, didn't, or came after the last number. */
  taps: ('right' | 'wrong' | 'left_out')[]
  numbers: number
  found: number
  mistakes: number
  solved: boolean
}

export const oneTo25 = {
  make: (seed: number, settings: { size?: number; shuffle_on_tap?: boolean; colors?: boolean } = {}) =>
    call<OneTo25Puzzle>('one_to_25.make', { seed, settings }),
  start: (puzzle: OneTo25Puzzle) => call<{ answers: number[] }>('one_to_25.start', { puzzle }),
  view: (puzzle: OneTo25Puzzle, state: { answers: unknown }) => call<OneTo25Puzzle>('one_to_25.view', { puzzle, state }),
  /** The cells tapped, in order, marked one by one. */
  check: (puzzle: OneTo25Puzzle, answers: number[]) => call<OneTo25Marks>('one_to_25.check', { puzzle, answers }),
  /** The least a person takes at the grid: 200 ms a number. */
  timing: (puzzle: OneTo25Puzzle, state?: { answers: unknown }) => call<Timing>('one_to_25.timing', { puzzle, state }),
  result: (puzzle: OneTo25Puzzle, state: { answers: unknown }) =>
    call<Omit<OneTo25Marks, 'valid' | 'taps'>>('one_to_25.result', { puzzle, state }),
  /** The cells that solve the grid, in order. */
  solve: (puzzle: OneTo25Puzzle) => call<{ solution: number[]; moves: number }>('one_to_25.solve', { puzzle }),
}

export type FlipDir = 'up' | 'right' | 'down' | 'left'

export interface FlipArrowsPuzzle {
  arrows: { dir: FlipDir; yellow: boolean }[]
  time_limit_s: number
}

export interface FlipArrowsState {
  at: number
  streak: number
  best_streak: number
  right: number
  wrong: number
  /** Each answer: [the clock, 1 right | 0 wrong]. */
  log: [number, number][]
  finished: boolean
  end: 'arrows' | 'time' | null
}

export const flipArrows = {
  make: (seed: number, settings: { time_limit_s?: number; yellow_pct?: number } = {}) =>
    call<FlipArrowsPuzzle>('flip_arrows.make', { seed, settings }),
  start: (puzzle: FlipArrowsPuzzle) => call<FlipArrowsState>('flip_arrows.start', { puzzle }),
  view: (puzzle: FlipArrowsPuzzle, state: FlipArrowsState) =>
    call<Omit<FlipArrowsState, 'best_streak' | 'log'> & Pick<FlipArrowsPuzzle, 'arrows'>>('flip_arrows.view', { puzzle, state }),
  /** Answer the arrow `index`. A game the points end at 1,000 is over though `finished` says no. */
  move: (puzzle: FlipArrowsPuzzle, state: FlipArrowsState, move: { index: number; answer: FlipDir }, elapsedMs: number) =>
    call<Moved<FlipArrowsState, { index: number; result?: 'right' | 'wrong'; streak?: number; time_up?: true; end?: string }> | Refused>(
      'flip_arrows.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: FlipArrowsPuzzle, state: FlipArrowsState) =>
    call<{ right: number; wrong: number; answers: number; best_streak: number; end: string | null; log: [number, number][] }>(
      'flip_arrows.result', { puzzle, state }),
  /** No floor; `fast_play`: 40 answers or more under 200 ms apart on average. */
  timing: (puzzle: FlipArrowsPuzzle, state?: FlipArrowsState) => call<Timing>('flip_arrows.timing', { puzzle, state }),
  reveal: (puzzle: FlipArrowsPuzzle, state: FlipArrowsState) =>
    call<{ right: number; wrong: number; best_streak: number }>('flip_arrows.reveal', { puzzle, state }),
}

export interface LoneTile {
  shape: string
  color: string
  /** Degrees. */
  turn: number
  /** % of its cell. */
  size: number
}

export interface LoneTilePuzzle {
  rounds: { tiles: LoneTile[]; lone: number }[]
}

export interface LoneTileTap {
  round: number
  tile: number
  right: boolean
  /** Milliseconds since its round was served. */
  ms: number
}

export interface LoneTileState {
  at: number
  shown_ms: number
  taps: LoneTileTap[]
  finished: boolean
}

export interface LoneTileRound {
  index: number
  tiles: LoneTile[]
  /** The wrong taps so far on this board. */
  wrong: number[]
  shown_ms: number
}

const loneTileRules = {
  make: (seed: number, settings: { rounds?: number; first_pairs?: number } = {}) =>
    call<LoneTilePuzzle>('lone_tile.make', { seed, settings }),
  start: (puzzle: LoneTilePuzzle) => call<LoneTileState>('lone_tile.start', { puzzle }),
  view: (puzzle: LoneTilePuzzle, state: LoneTileState) =>
    call<{ count: number; position: number; round: LoneTileRound | null; misses: number; finished: boolean }>(
      'lone_tile.view', { puzzle, state }),
  /** A tap on tile `tile` of round `round`; a right one pauses the clock `pause_ms` while it flashes. */
  move: (puzzle: LoneTilePuzzle, state: LoneTileState, move: { round: number; tile: number }, elapsedMs: number) =>
    call<Moved<LoneTileState, LoneTileTap & { lone: number | null; finished: boolean; reveal_ms: number; next: LoneTileRound | null }> | Refused>(
      'lone_tile.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: LoneTilePuzzle, state: LoneTileState) =>
    call<{ rounds: number; found: number; misses: number; taps: LoneTileTap[] }>('lone_tile.result', { puzzle, state }),
  reveal: (puzzle: LoneTilePuzzle, state: LoneTileState) =>
    call<{ rounds: { index: number; tiles: number; lone: { shape: string; color: string }; found: boolean; misses: number }[] }>(
      'lone_tile.reveal', { puzzle, state }),
}

export interface ChainStep {
  /** `+`, `−`, `×` or `÷`. */
  op: string
  k: number
  /** The running total after it. */
  value: number
}

export interface NumberChainPuzzle {
  chains: { start: number; steps: ChainStep[]; answer: number }[]
  step_ms: number
  show_chain: boolean
  time_limit_s: number
}

export interface ChainAnswered {
  chain: number
  given: number
  right: boolean
  value: number
  ms: number
}

export interface NumberChainState {
  at: number
  showing: boolean
  shown_ms: number | null
  answered_ms: number | null
  log: ChainAnswered[]
  finished: boolean
  end: 'done' | 'time' | null
}

export const numberChain = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; rounds?: number; steps?: number; grow?: boolean; max_number?: number; ops?: string; step_ms?: number; show_chain?: boolean } = {},
  ) => call<NumberChainPuzzle>('number_chain.make', { seed, settings }),
  start: (puzzle: NumberChainPuzzle) => call<NumberChainState>('number_chain.start', { puzzle }),
  view: (puzzle: NumberChainPuzzle, state: NumberChainState) =>
    call<{ chains: number[]; at: number; chain: { index: number; steps: number } | null; answers: Omit<ChainAnswered, 'ms'>[]; step_ms: number; finished: boolean; end: string | null }>(
      'number_chain.view', { puzzle, state }),
  /** `{type: 'next'}` serves the next chain (its steps in the answer); `{chain, answer}` answers it. */
  move: (puzzle: NumberChainPuzzle, state: NumberChainState, move: { type: 'next' } | { chain: number; answer: string | number }, elapsedMs: number) =>
    call<Moved<NumberChainState, Record<string, unknown>> | Refused>('number_chain.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: NumberChainPuzzle, state: NumberChainState) =>
    call<{ chains: number; lengths: number[]; right: number; answers: ChainAnswered[]; end: string | null }>('number_chain.result', { puzzle, state }),
  reveal: (puzzle: NumberChainPuzzle, state: NumberChainState) => call<{ chains: Record<string, unknown>[] }>('number_chain.reveal', { puzzle, state }),
}

export interface TriplesPuzzle {
  /** The seed as text: a 64-bit number loses digits in a browser. */
  seed: string
  features: 3 | 4
  base: number
  deck: number[]
  hint_button: boolean
  show_count: boolean
  time_limit_s: number
}

export interface TriplesState {
  table: number[]
  deck: number[]
  reshuffles: number
  found: number
  wrong: number
  hints: number
  hint_level: number
  at_ms: number[]
  finished: boolean
  end: 'time' | null
}

const triplesRules = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; features?: 3 | 4; table?: 9 | 12 | 15; hint_button?: boolean; show_count?: boolean } = {},
  ) => call<TriplesPuzzle>('triples.make', { seed, settings }),
  start: (puzzle: TriplesPuzzle) => call<TriplesState>('triples.start', { puzzle }),
  view: (puzzle: TriplesPuzzle, state: TriplesState) =>
    call<{ features: number; base: number; table: number[]; deck_left: number; found: number; wrong: number; hints: number; lit: number[]; count: number | null; finished: boolean }>(
      'triples.view', { puzzle, state }),
  move: (puzzle: TriplesPuzzle, state: TriplesState, move: { type: 'pick'; slots: [number, number, number] } | { type: 'hint' }, elapsedMs: number) =>
    call<Moved<TriplesState, Record<string, unknown>> | Refused>('triples.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: TriplesPuzzle, state: TriplesState) =>
    call<{ found: number; wrong: number; hints: number; picks: number; at_ms: number[]; end: string | null }>('triples.result', { puzzle, state }),
  /** No floor; `fast_play`: three triples or more under 500 ms after the last. */
  timing: (puzzle: TriplesPuzzle, state?: TriplesState) => call<Timing>('triples.timing', { puzzle, state }),
  reveal: (puzzle: TriplesPuzzle, state: TriplesState) =>
    call<{ found: number; wrong: number; hints: number; fastest_ms: number | null; average_ms: number | null }>('triples.reveal', { puzzle, state }),
}

export interface OrderItem {
  label: string
  /** The value shown after the round ("1943"). */
  shown: string
  /** What the order sorts by. */
  key: number
}

/** One of the CRM's sets; a round takes `items` of them with the widest gaps. */
export interface OrderSet {
  id: string
  prompt: string
  category: string
  difficulty: string
  descending?: boolean
  items: OrderItem[]
}

export interface InOrderPuzzle {
  /** What the build gave up (`level`, `repeat`), from the day's content. */
  relaxed?: string[]
  rounds: {
    set_id: string
    prompt: string
    category: string
    difficulty: string
    /** In their right order. */
    items: OrderItem[]
    /** The right place of each item as it is shown. */
    order: number[]
    hint_slot: number
  }[]
  /** A round's clock, in seconds. */
  clock_s: number
}

export interface InOrderState {
  at: number
  shown_ms: number
  revealing: boolean
  answered_ms: number | null
  answers: { index: number; result: 'right' | 'partial' | 'timeout'; placed: number[] | null; right: number; ms: number }[]
  finished: boolean
  hints: { key: string; hint: { round: number; slot: number; item: number } }[]
}

export interface InOrderRound {
  index: number
  prompt: string
  /** The items as shown, never their order. */
  labels: string[]
  locked: { slot: number; item: number } | null
  shown_ms: number
}

export interface InOrderAnswered {
  index: number
  prompt: string
  result: 'right' | 'partial' | 'timeout'
  items: { label: string; shown: string; placed: number | null }[]
  right: number
  ms: number
}

export const inOrder = {
  /** `sets`: the day's sets, one a round, in the order the rounds play. */
  make: (seed: number, sets: OrderSet[], settings: { rounds?: number; items?: number; clock_s?: number } = {}) =>
    call<InOrderPuzzle>('in_order.make', { seed, settings, content: { sets } }),
  start: (puzzle: InOrderPuzzle) => call<InOrderState>('in_order.start', { puzzle }),
  view: (puzzle: InOrderPuzzle, state: InOrderState) =>
    call<{ count: number; position: number; round: InOrderRound | null; revealing: boolean; answered: InOrderAnswered[]; finished: boolean }>(
      'in_order.view', { puzzle, state }),
  /** `{order}`: the shown items' numbers by slot (null: the round's time ran out); `{type: 'next'}` ends the reveal. */
  move: (puzzle: InOrderPuzzle, state: InOrderState, move: { order: number[] | null } | { type: 'next' }, elapsedMs: number) =>
    call<Moved<InOrderState, InOrderAnswered & { correct?: boolean; finished?: boolean; round?: InOrderRound }> | Refused>(
      'in_order.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** `place_one`: one item of the round on screen in its right slot, locked. */
  hint: (puzzle: InOrderPuzzle, state: InOrderState, key: 'place_one') =>
    call<{ state: InOrderState; hint: { round: number; slot: number; item: number } } | Refused>('in_order.hint', { puzzle, state, key }),
  result: (puzzle: InOrderPuzzle, state: InOrderState) =>
    call<{ rounds: number; items: number; right: number; answers: { index: number; result: string; right: number; ms: number }[] }>(
      'in_order.result', { puzzle, state }),
  /** Which hints can be taken now (`elapsedMs` says when: a round's time runs out); `max` is the caller's most. */
  hints: (puzzle: InOrderPuzzle, state: InOrderState, elapsedMs: number, max?: number) =>
    call<HintsNow>('in_order.hints', { puzzle, state, elapsed_ms: elapsedMs, max }),
  /** One player's own copy of the day: the rounds in an order of their own, each round's items shown in a new order. */
  copy: (puzzle: InOrderPuzzle, seed: number) => call<InOrderPuzzle>('in_order.copy', { puzzle, seed }),
  /** The day's sets against the bank as it is now (`set_gone`, `set_changed`, `relaxed_*`). */
  issues: (puzzle: InOrderPuzzle, content?: { sets: { id: string; items: { label: string; shown: string; key: number }[] }[] }) =>
    call<Issue[]>('in_order.issues', { puzzle, content }),
  reveal: (puzzle: InOrderPuzzle, state: InOrderState) =>
    call<{ rounds: (InOrderAnswered & { category: string })[] }>('in_order.reveal', { puzzle, state }),
}

export type TraceKind = '3' | '4' | '5' | 'hex'

export interface TraceRound {
  kind: TraceKind
  /** The dots, in order. */
  path: number[]
  /** Red dots. */
  hazards: number[]
  turn: { deg: number; mirror: boolean } | null
  twists: string[]
  back: boolean
  ink: boolean
  gap_ms: number
  preview_ms: number
  show_ms: number
  limit_ms: number
}

export interface TracePuzzle {
  rounds: TraceRound[]
  /** For each place, the paths served after a miss. */
  spares: TraceRound[][]
  direction: 'either' | 'order' | 'reverse'
  lives: number
  coal_ends_run: boolean
}

export interface TraceState {
  at: number
  tries: number
  lost: number
  since_ms: number
  waived: boolean
  traced: number
  finished: boolean
  why: string | null
}

export type TraceServed = TraceRound & { index: number; try: number }

/** La Promo's field names, all optional (see its Trace settings). */
export type TraceSettings = Partial<{
  target: number; grid: string; grid_4_from: number; grid_5_from: number; hex_from: number; direction: string; revisit: boolean
  hazards: number; coal_ends_run: boolean; coal_near: boolean; lives: number; load_start: number; load_end: number
  stretch_paths: number; stretch_step: number; preview: string; preview_base_ms: number; preview_per_line_ms: number
  preview_per_line_end_ms: number; step_ms: number; turn: string; trace_base_s: number; trace_per_dot_ms: number
  trace_per_loop_ms: number; twist_from: number; twist_odds: number; twist_max: number; twist_two: number
  twist_quarter: boolean; twist_half: boolean; twist_mirror: boolean; twist_back: boolean; twist_ink: boolean
}>

const traceRules = {
  make: (seed: number, settings: TraceSettings = {}) => call<TracePuzzle>('trace.make', { seed, settings }),
  start: (puzzle: TracePuzzle) => call<TraceState>('trace.start', { puzzle }),
  view: (puzzle: TracePuzzle, state: TraceState) =>
    call<{ target: number; traced: number; lives: number; lost: number; round: TraceServed | null; finished: boolean }>('trace.view', { puzzle, state }),
  /** The stroke of the path on screen: the dots it passed, in order. */
  move: (puzzle: TracePuzzle, state: TraceState, move: { round: number; try: number; trail: number[] }, elapsedMs: number) =>
    call<Moved<TraceState,
      | { result: 'ok'; traced: number; next: TraceServed | null }
      | { result: 'fail'; why: string; traced: number; path: number[]; lives_left: number; next: TraceServed | null }> | Refused>(
      'trace.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: TracePuzzle, state: TraceState) =>
    call<{ rounds: number; traced: number; lost: number; why: string | null; lives: number }>('trace.result', { puzzle, state }),
  reveal: (puzzle: TracePuzzle, state: TraceState) => call<{ why: string | null; lost: number }>('trace.reveal', { puzzle, state }),
}

export interface LiftoffAnswer {
  en: string
  fr: string[]
  /** Other spellings. */
  aka: string[]
  /** `balloon`, `paper_plane`, `jet`, `stratosphere`, `satellite` or `space` (the day's gem). */
  tier: string
}

export interface LiftoffPrompt {
  id: string
  category: string
  en: string
  fr: string
  answers: LiftoffAnswer[]
}

export interface LiftoffPuzzle {
  prompts: LiftoffPrompt[]
  clock_s: number
}

export interface LiftoffState {
  at: number
  shown_ms: number
  revealing: boolean
  answered_ms: number | null
  answers: { index: number; typed: string | null; ms: number; result: string; answer: string | null; tier: string | null }[]
  finished: boolean
}

/** What the AI judge says of an answer off a prompt's list. */
export interface LiftoffVerdict {
  valid: boolean
  /** One of the five tiers under the gem. */
  tier?: string | null
  /** The listed answer it spells, if any. */
  matched?: string | null
}

export interface LiftoffAnswered {
  index: number
  /** `listed`, `judged`, `wrong`, `unchecked` or `timeout`. */
  result: string
  typed: string | null
  answer: string | null
  answer_fr: string | null
  tier: string | null
  gem: { en: string; fr: string }
}

export const liftoff = {
  /** `prompts`: the day's prompts (the first `rounds` play). */
  make: (prompts: LiftoffPrompt[], settings: { rounds?: number; clock_s?: number } = {}) =>
    call<LiftoffPuzzle>('liftoff.make', { seed: 0, settings, content: { prompts } }),
  start: (puzzle: LiftoffPuzzle) => call<LiftoffState>('liftoff.start', { puzzle }),
  view: (puzzle: LiftoffPuzzle, state: LiftoffState) =>
    call<{ count: number; position: number; prompt: { index: number; category: string; en: string; fr: string; shown_ms: number } | null; revealing: boolean; answered: LiftoffAnswered[]; finished: boolean }>(
      'liftoff.view', { puzzle, state }),
  /** The question for the judge when the move's answer isn't on the prompt's list; null when it needs none. */
  ask: (puzzle: LiftoffPuzzle, state: LiftoffState, move: object) =>
    call<{ game: string; item: string; answer: string; typed: string; question: string; known: [string, string][]; tiers: string[] } | null>(
      'liftoff.ask', { puzzle, state, move }),
  /** `{index, answer}`, `{index, timeout: true}` or `{type: 'next'}`; `verdict` is the judge's, for an answer off the list. */
  move: (puzzle: LiftoffPuzzle, state: LiftoffState, move: object, elapsedMs: number, verdict: LiftoffVerdict | null = null) =>
    call<Moved<LiftoffState, LiftoffAnswered & { finished?: boolean }> | Refused>('liftoff.move', { puzzle, state, move, elapsed_ms: elapsedMs, verdict }),
  result: (puzzle: LiftoffPuzzle, state: LiftoffState) =>
    call<{ prompts: number; right: number; answers: { index: number; result: string; tier: string | null; ms: number }[] }>('liftoff.result', { puzzle, state }),
  /** The day's prompts no longer on the list (`prompt_gone`); `content` is the list now. */
  issues: (puzzle: LiftoffPuzzle, content?: { prompts: { id: string }[] }) => call<Issue[]>('liftoff.issues', { puzzle, content }),
  reveal: (puzzle: LiftoffPuzzle, state: LiftoffState) => call<{ prompts: Record<string, unknown>[] }>('liftoff.reveal', { puzzle, state }),
}

/** The day's row of La Promo's weekday table. */
export interface LinkChainRow {
  links: number
  mode: 'tiles' | 'keys'
  decoys?: number
  first_letter?: boolean
}

export interface LinkChainPuzzle {
  /** The chain's tag in the bank (`prom`) and whether the day wants a Prom chain. */
  tag?: string
  prom_day?: boolean
  chain_id: string
  /** The first and last word are shown; the ones between are found. */
  words: string[]
  clues: (string | null)[]
  links: number
  mode: 'tiles' | 'keys'
  decoys: number
  first_letter: boolean
  tiles: string[][]
  decoy_letters: string[][]
  order: 'top' | 'any'
  show_compound: boolean
  passes: number
  wrong_per_link: number
}

export interface LinkChainState {
  outcomes: (string | null)[]
  wrong: number[]
  tried: string[][]
  passes: number
  done_ms: number | null
  finished: boolean
  hints: { key: string; hint: Record<string, unknown> }[]
}

export const linkChain = {
  /** The chain's words upper case, a clue for each word to find, the compound word list and the day's row. */
  make: (
    seed: number,
    content: { id?: string; words: string[]; clues?: (string | null)[]; compounds: [string, string][]; row: LinkChainRow },
    settings: { order?: 'top' | 'any'; show_compound?: boolean; passes?: number; wrong_per_link?: number } = {},
  ) => call<LinkChainPuzzle>('link_chain.make', { seed, settings, content }),
  /** Why a chain can't be played with this compound list (empty: it can). */
  problems: (words: string[], compounds: [string, string][]) => call<string[]>('link_chain.problems', { words, compounds }),
  start: (puzzle: LinkChainPuzzle) => call<LinkChainState>('link_chain.start', { puzzle }),
  view: (puzzle: LinkChainPuzzle, state: LinkChainState) => call<Record<string, unknown>>('link_chain.view', { puzzle, state }),
  /** `{word?, guess}` or `{word?, action: 'pass'}`. */
  move: (puzzle: LinkChainPuzzle, state: LinkChainState, move: { word?: number; guess?: string; action?: 'pass' }, elapsedMs: number) =>
    call<Moved<LinkChainState, Record<string, unknown>> | Refused>('link_chain.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** `first_letter`, `remove_decoys` or `clue`, for `word` (by default the first still to find). */
  hint: (puzzle: LinkChainPuzzle, state: LinkChainState, key: 'first_letter' | 'remove_decoys' | 'clue', word?: number) =>
    call<{ state: LinkChainState; hint: Record<string, unknown> } | Refused>('link_chain.hint', { puzzle, state, key, word }),
  result: (puzzle: LinkChainPuzzle, state: LinkChainState) =>
    call<{ links: number; found: number; passed: number; auto_passed: number; wrong: number; passes: number; done_ms: number | null; hints: number }>(
      'link_chain.result', { puzzle, state }),
  /** Which hints a day offers and which are used (`elapsedMs` is not read: no lock); `max` is the caller's most. */
  hints: (puzzle: LinkChainPuzzle, state: LinkChainState, max?: number) => call<HintsNow>('link_chain.hints', { puzzle, state, max }),
  /** The day's chain against the bank as it is now (`chain_gone`, `chain_changed`, `chain_unplayable`, `tiles_lay_other`, `no_prom_chain`). */
  issues: (puzzle: LinkChainPuzzle, content?: { chains: { id: string; words: string[] }[]; compounds: [string, string][] }) =>
    call<Issue[]>('link_chain.issues', { puzzle, content }),
  reveal: (puzzle: LinkChainPuzzle, state: LinkChainState) => call<{ chain: string[]; joined: string[] }>('link_chain.reveal', { puzzle, state }),
}

// ---------------------------------------------------------------- word and pattern games (CONTRACT.md)

export type Mark = 'right' | 'wrong_spot' | 'absent'

export interface MissingTile {
  shape: string
  color: string
  count: number
}

export interface MissingPiecePuzzle {
  puzzles: {
    rules: { shape: string; color: string; count: string }
    /** The eight tiles shown, row by row. */
    grid: MissingTile[]
    options: MissingTile[]
    answer: number
  }[]
}

export interface MissingPieceState {
  at: number
  shown_ms: number
  answers: { index: number; choice: number; result: 'right' | 'wrong'; ms: number }[]
  finished: boolean
}

export interface MissingPieceAnswered {
  index: number
  result: 'right' | 'wrong'
  choice: number
  correct_choice: number
  ms: number
}

export interface MissingPieceView {
  index: number
  grid: MissingTile[]
  options: MissingTile[]
  shown_ms: number
}

const missingPieceRules = {
  make: (seed: number, settings: { puzzles?: number; options?: number } = {}) =>
    call<MissingPiecePuzzle>('missing_piece.make', { seed, settings }),
  start: (puzzle: MissingPiecePuzzle) => call<MissingPieceState>('missing_piece.start', { puzzle }),
  view: (puzzle: MissingPiecePuzzle, state: MissingPieceState) =>
    call<{ count: number; position: number; puzzle: MissingPieceView | null; answered: MissingPieceAnswered[]; right: number; finished: boolean }>(
      'missing_piece.view', { puzzle, state }),
  /** A pick: the answer shows for `pause_ms`, off the clock; the next puzzle comes with it. */
  move: (puzzle: MissingPiecePuzzle, state: MissingPieceState, move: { index: number; choice: number }, elapsedMs: number) =>
    call<Moved<MissingPieceState, MissingPieceAnswered & { correct: boolean; finished: boolean; reveal_ms: number; puzzle: MissingPieceView | null }> | Refused>(
      'missing_piece.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: MissingPiecePuzzle, state: MissingPieceState) =>
    call<{ puzzles: number; right: number; answers: { index: number; choice: number; result: string; ms: number }[] }>('missing_piece.result', { puzzle, state }),
  reveal: (puzzle: MissingPiecePuzzle, state: MissingPieceState) =>
    call<{ puzzles: (MissingPieceView & { correct_choice: number; choice: number | null; result: string | null })[] }>('missing_piece.reveal', { puzzle, state }),
}

export type OddKind = 'mixed' | 'colour' | 'glyph' | 'emoji' | 'rotation'

export interface OddOneOutSettings {
  time_limit_s?: number
  start_grid?: number
  max_grid?: number
  kind?: OddKind
  curve?: 'gentle' | 'normal' | 'steep'
  step_back?: boolean
}

export interface OddOneOutPuzzle {
  /** The seed as text: every round is made from it and the round's number. */
  seed: string
  first: { n: number; kind: string }
  time_limit_s: number
  start_grid: number
  max_grid: number
  kind: OddKind
  curve: 'gentle' | 'normal' | 'steep'
  step_back: boolean
}

export interface OddOneOutState {
  serial: number
  level: number
  base: number
  shown_ms: number
  found: number
  wrong: number
  max_level: number
  max_grid: number
  took_ms: number[]
  finished: boolean
  end: 'time' | null
}

/** A round as the screen draws it: `cells` are colours (`hsl(…)`), texts or angles by `kind`. */
export interface OddRound {
  serial: number
  n: number
  kind: string
  cells: (string | number)[]
}

export const oddOneOut = {
  make: (seed: number, settings: OddOneOutSettings = {}) => call<OddOneOutPuzzle>('odd_one_out.make', { seed, settings }),
  start: (puzzle: OddOneOutPuzzle) => call<OddOneOutState>('odd_one_out.start', { puzzle }),
  view: (puzzle: OddOneOutPuzzle, state: OddOneOutState) =>
    call<{ round: OddRound | null; level: number; found: number; wrong: number; finished: boolean }>('odd_one_out.view', { puzzle, state }),
  /** A tap on the round on screen: `serial` names it, `tap` is the tile. */
  move: (puzzle: OddOneOutPuzzle, state: OddOneOutState, move: { serial: number; tap: number }, elapsedMs: number) =>
    call<Moved<OddOneOutState, { result?: 'right' | 'wrong'; took_ms?: number; cell?: number; found?: number; wrong?: number; round?: OddRound; time_up?: boolean }> | Refused>(
      'odd_one_out.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: OddOneOutPuzzle, state: OddOneOutState) =>
    call<{ found: number; wrong: number; took_ms: number[]; level: number; max_grid: number; end: string | null }>('odd_one_out.result', { puzzle, state }),
  /** No floor; `fast_play`: three finds or more under 250 ms. */
  timing: (puzzle: OddOneOutPuzzle, state?: OddOneOutState) => call<Timing>('odd_one_out.timing', { puzzle, state }),
  reveal: (puzzle: OddOneOutPuzzle, state: OddOneOutState) =>
    call<{ found: number; wrong: number; level: number; max_grid: number; fastest_ms: number | null; average_ms: number | null }>('odd_one_out.reveal', { puzzle, state }),
}

/** A figure: its features, each a small whole number. */
export interface MatrixFig {
  count: number
  size: number
  shape: number
  colour: number
  fill: number
  rot: number
}

export interface Matrix {
  kind: 'complete' | 'intruder'
  grid: MatrixFig[][]
  rules: { attr: string; type: 'prog' | 'dist'; text: string }[]
  answer?: number
  options?: MatrixFig[]
  cell?: number
  fix?: { attr: string; was: number; now: number }
}

export interface WhatComesNextPuzzle {
  puzzles: Matrix[]
  round_s: number
  show_rule: boolean
  time_limit_s: number
}

export interface WhatComesNextState {
  at: number
  phase: 'ask' | 'reveal'
  shown_ms: number
  answered_ms: number | null
  log: { index: number; outcome: 'right' | 'wrong' | 'timeout'; choice: number | null; ms: number }[]
  finished: boolean
  end: 'done' | 'time' | null
}

export interface WhatComesNextServed {
  index: number
  kind: 'complete' | 'intruder'
  round_ms: number
  shown_ms: number
  /** The nine figures; the last is null in a complete puzzle. */
  grid: (MatrixFig | null)[]
  options?: MatrixFig[]
}

export interface WhatComesNextVerdict {
  index: number
  kind: string
  outcome: string
  choice: number | null
  answer: number
  figure?: MatrixFig
  rules?: string[]
  fix?: string
}

const whatComesNextRules = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; rounds?: number; round_s?: number; rules?: number; options?: number; intruder_pct?: number; show_rule?: boolean } = {},
  ) => call<WhatComesNextPuzzle>('what_comes_next.make', { seed, settings }),
  start: (puzzle: WhatComesNextPuzzle) => call<WhatComesNextState>('what_comes_next.start', { puzzle }),
  view: (puzzle: WhatComesNextPuzzle, state: WhatComesNextState) =>
    call<{ rounds: number; at: number; puzzle: WhatComesNextServed | null; verdict: WhatComesNextVerdict | null; history: { index: number; outcome: string }[]; finished: boolean; end: string | null }>(
      'what_comes_next.view', { puzzle, state }),
  /** `{index, choice}` (complete) or `{index, cell}` (intruder), null for the time out; `{type: 'next'}` serves the next puzzle. */
  move: (
    puzzle: WhatComesNextPuzzle,
    state: WhatComesNextState,
    move: { index: number; choice: number | null } | { index: number; cell: number | null } | { type: 'next' },
    elapsedMs: number,
  ) =>
    call<Moved<WhatComesNextState, (WhatComesNextVerdict & { end: string | null }) | { puzzle: WhatComesNextServed } | { end: 'time' }> | Refused>(
      'what_comes_next.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: WhatComesNextPuzzle, state: WhatComesNextState) =>
    call<{ rounds: number; right: number; log: WhatComesNextState['log']; end: string | null }>('what_comes_next.result', { puzzle, state }),
  /** No floor; `fast_play`: an answer under 800 ms. */
  timing: (puzzle: WhatComesNextPuzzle, state?: WhatComesNextState) => call<Timing>('what_comes_next.timing', { puzzle, state }),
  reveal: (puzzle: WhatComesNextPuzzle, state: WhatComesNextState) =>
    call<{ puzzles: Record<string, unknown>[] }>('what_comes_next.reveal', { puzzle, state }),
}

export interface NerdlePuzzle {
  equation: string
  length: number
  max_tries: number
  fallback: boolean
  hard_mode: boolean
  commutative: boolean
  time_limit_s: number
}

export interface NerdleState {
  guesses: string[]
  marks: Mark[][]
  solved: boolean
  finished: boolean
}

export const nerdle = {
  make: (seed: number, settings: { time_limit_s?: number; length?: number; guesses?: number; ops?: '+-' | '+-*' | '+-*/'; commutative?: boolean; hard_mode?: boolean } = {}) =>
    call<NerdlePuzzle>('nerdle.make', { seed, settings }),
  start: (puzzle: NerdlePuzzle) => call<NerdleState>('nerdle.start', { puzzle }),
  view: (puzzle: NerdlePuzzle, state: NerdleState) =>
    call<{ length: number; max_tries: number; guesses: string[]; marks: Mark[][]; tries_left: number; solved: boolean; finished: boolean; locks: (string | null)[] | null; given_rows: 0 }>(
      'nerdle.view', { puzzle, state }),
  move: (puzzle: NerdlePuzzle, state: NerdleState, move: { guess: string }, elapsedMs: number) =>
    call<Moved<NerdleState, { marks: Mark[]; tries_left: number; solved: boolean; rearranged: boolean; finished: boolean }> | Refused>(
      'nerdle.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: NerdlePuzzle, state: NerdleState) => call<{ solved: boolean; tries: number; greens: number }>('nerdle.result', { puzzle, state }),
  /** Only the try being played (Nerdle has no hints). */
  hints: (puzzle: NerdlePuzzle, state: NerdleState) => call<HintsNow>('nerdle.hints', { puzzle, state }),
  /** A day that plays the plain equation (`fallback`). */
  issues: (puzzle: NerdlePuzzle) => call<Issue[]>('nerdle.issues', { puzzle }),
  reveal: (puzzle: NerdlePuzzle, state: NerdleState) => call<{ equation: string }>('nerdle.reveal', { puzzle, state }),
}

export interface EquationRow {
  length: 6 | 8
  starter: boolean
  show_eq: boolean
}

export interface EquationPuzzle {
  /** The team's equations the day's equation and first guess are (ids), whether the CRM picked the day's, and a promo year no equation could make. */
  mine_id?: string
  starter_id?: string
  picked?: boolean
  promo_skipped?: number
  length: number
  max_tries: number
  ops: string[]
  show_eq: boolean
  equation: string
  promo: number | null
  message: string | null
  starter: string | null
  accept_swapped: boolean
  keep_green: boolean
  show_yellow: boolean
}

export interface EquationState {
  guesses: string[]
  marks: Mark[][]
  hints_seen: number[]
  given: number
  solved: boolean
  finished: boolean
  hints: { key: string; hint: Record<string, unknown> }[]
}

const equationRules = {
  /** `content` (all optional): the weekday's `row`, the day's `equation`, a first guess (`starter`), equations to `avoid`, the `promo` year and a `message`. */
  make: (
    seed: number,
    content: { row?: EquationRow; equation?: string; starter?: string; avoid?: string[]; promo?: number; message?: string } = {},
    settings: { tries?: number; ops_allowed?: string[]; accept_swapped?: boolean; starter_mode?: 'given' | 'none'; keep_green?: boolean; show_yellow?: boolean; promo_message?: string } = {},
  ) => call<EquationPuzzle>('equation.make', { seed, settings, content }),
  start: (puzzle: EquationPuzzle) => call<EquationState>('equation.start', { puzzle }),
  view: (puzzle: EquationPuzzle, state: EquationState) =>
    call<{ length: number; max_tries: number; ops: string[]; guesses: string[]; marks: Mark[][]; given_rows: number; tries_left: number; locks: (string | null)[]; not_placed: string[]; solved: boolean; finished: boolean }>(
      'equation.view', { puzzle, state }),
  /** `guess` as the player types it (`9 × 3 = 27`). */
  move: (puzzle: EquationPuzzle, state: EquationState, move: { guess: string }, elapsedMs = 0) =>
    call<Moved<EquationState, { marks: Mark[]; tries_left: number; locks: (string | null)[]; not_placed: string[]; solved: boolean; finished: boolean }> | Refused>(
      'equation.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** `eq_spot`, `operation`, `result` or `place_char`; what each costs, and when, is the caller's. */
  hint: (puzzle: EquationPuzzle, state: EquationState, key: 'eq_spot' | 'operation' | 'result' | 'place_char') =>
    call<{ state: EquationState; hint: Record<string, unknown> } | Refused>('equation.hint', { puzzle, state, key }),
  result: (puzzle: EquationPuzzle, state: EquationState) =>
    call<{ solved: boolean; tries: number; given: number; hints: string[]; greens: number; yellows: number }>('equation.result', { puzzle, state }),
  /** Which hints can be taken now (`eq_spot` left out on a day that shows `=`); `max` is the caller's most. */
  hints: (puzzle: EquationPuzzle, state: EquationState, max?: number) => call<HintsNow>('equation.hints', { puzzle, state, max }),
  /** The day against the team's equations as they are now (`mine_removed`, `starter_removed`, `promo_skipped`). */
  issues: (puzzle: EquationPuzzle, content?: { equations: { id: string | number }[] }) => call<Issue[]>('equation.issues', { puzzle, content }),
  reveal: (puzzle: EquationPuzzle, state: EquationState) => call<{ equation: string; message?: string }>('equation.reveal', { puzzle, state }),
}

export interface HoneycombPuzzle {
  /** The fewest and most words the settings wanted. */
  target_min?: number
  target_max?: number
  center: string
  outer: string[]
  answers: string[]
  pangrams: string[]
  max_points: number
  min_len: number
  /** Words of the valid list the letters spell that aren't answers. */
  others: string[]
  time_limit_s: number
  show_count: boolean
  reveal: boolean
}

export interface HoneycombState {
  found: string[]
  finished: boolean
  end: 'all' | 'time' | null
}

export const honeycomb = {
  /** `content`: the word lists, lower case a-z: `common` (everyday words) and `valid` (every word a try may be). */
  make: (
    seed: number,
    content: { common: string[]; valid: string[] },
    settings: { time_limit_s?: number; min_len?: number; answer_list?: 'common' | 'all'; target_min?: number; target_max?: number; show_count?: boolean; reveal?: boolean } = {},
  ) => call<HoneycombPuzzle>('honeycomb.make', { seed, settings, content }),
  start: (puzzle: HoneycombPuzzle) => call<HoneycombState>('honeycomb.start', { puzzle }),
  view: (puzzle: HoneycombPuzzle, state: HoneycombState) =>
    call<{ center: string; outer: string[]; min_len: number; found: string[]; words: number | null; pangrams: number | null; finished: boolean }>('honeycomb.view', { puzzle, state }),
  move: (puzzle: HoneycombPuzzle, state: HoneycombState, move: { word: string }, elapsedMs: number) =>
    call<Moved<HoneycombState, { word?: string; result?: 'found' | 'already' | 'not_in_list' | 'not_a_word'; pangram?: boolean; found?: number; end: string | null; time_up?: boolean }> | Refused>(
      'honeycomb.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: HoneycombPuzzle, state: HoneycombState) =>
    call<{ found: string[]; words: number; pangrams: number; pangrams_found: number; end: string | null }>('honeycomb.result', { puzzle, state }),
  /** A day with more or fewer words than the settings wanted (`answers_count`). */
  issues: (puzzle: HoneycombPuzzle) => call<Issue[]>('honeycomb.issues', { puzzle }),
  reveal: (puzzle: HoneycombPuzzle, state: HoneycombState) => call<Record<string, unknown>>('honeycomb.reveal', { puzzle, state }),
}

export interface LetterCrossSlot {
  word: string
  row: number
  col: number
  dir: 'across' | 'down'
}

export interface LetterCrossPuzzle {
  base: string
  letters: string[]
  width: number
  height: number
  slots: LetterCrossSlot[]
  extra: string[]
  time_limit_s: number
}

export interface LetterCrossState {
  found: number[]
  bonus: string[]
  misses: number
  finished: boolean
  end: 'solved' | 'finish' | 'time' | null
}

export const letterCross = {
  /** `content.words`: the list's words of 3 to 6 letters, lower case. */
  make: (
    seed: number,
    content: { words: string[] },
    settings: { time_limit_s?: number; min_words?: number; max_words?: number; max_side?: number; points_bonus?: number; bonus_max?: number } = {},
  ) => call<LetterCrossPuzzle>('letter_cross.make', { seed, settings, content }),
  start: (puzzle: LetterCrossPuzzle) => call<LetterCrossState>('letter_cross.start', { puzzle }),
  view: (puzzle: LetterCrossPuzzle, state: LetterCrossState) => call<Record<string, unknown>>('letter_cross.view', { puzzle, state }),
  /** `{word}`, or `{type: 'finish'}` to end the game. */
  move: (puzzle: LetterCrossPuzzle, state: LetterCrossState, move: { word: string } | { type: 'finish' }, elapsedMs: number) =>
    call<Moved<LetterCrossState, { word?: string; result?: 'found' | 'bonus' | 'already' | 'not_a_word'; slot?: number; found?: number; bonus?: number; end: string | null }> | Refused>(
      'letter_cross.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: LetterCrossPuzzle, state: LetterCrossState) =>
    call<{ found: number; slots: number; bonus: number; misses: number; end: string | null }>('letter_cross.result', { puzzle, state }),
  reveal: (puzzle: LetterCrossPuzzle, state: LetterCrossState) => call<Record<string, unknown>>('letter_cross.reveal', { puzzle, state }),
}

export interface WafflePuzzle {
  n: 5 | 7
  rows: string[]
  cols: string[]
  /** The tiles when solved, row by row. */
  solution: string[]
  start: string[]
  optimal: number
  plan: [number, number][]
  extra_swaps: number
  show_yellow: boolean
  lock_greens: boolean
}

export interface WaffleState {
  letters: string[]
  used: number
  finished: boolean
  solved: boolean
  ended_ms?: number | null
}

export const waffle = {
  /** `content.words`: the list's words (the size's letters are used). */
  make: (
    seed: number,
    content: { words: string[] },
    settings: { size?: 5 | 7; strength?: 'light' | 'medium' | 'full'; extra_swaps?: number; show_yellow?: boolean; lock_greens?: boolean } = {},
  ) => call<WafflePuzzle>('waffle.make', { seed, settings, content }),
  start: (puzzle: WafflePuzzle) => call<WaffleState>('waffle.start', { puzzle }),
  view: (puzzle: WafflePuzzle, state: WaffleState) =>
    call<{ n: number; letters: string[]; marks: string; used: number; budget: number; optimal: number; finished: boolean }>('waffle.view', { puzzle, state }),
  /** `{swap: [i, j]}`, or `{type: 'give_up'}`. */
  move: (puzzle: WafflePuzzle, state: WaffleState, move: { swap: [number, number] } | { type: 'give_up' }, elapsedMs: number) =>
    call<Moved<WaffleState, { result: 'swapped' | 'solved' | 'out_of_swaps' | 'gave_up'; letters: string[]; marks: string; used: number; budget: number }> | Refused>(
      'waffle.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** A shortest list of swaps from the scramble to the solution. */
  solve: (puzzle: WafflePuzzle) => call<{ moves: number; plan: [number, number][] }>('waffle.solve', { puzzle }),
  result: (puzzle: WafflePuzzle, state: WaffleState) =>
    call<{ solved: boolean; finished: boolean; used: number; budget: number; optimal: number; wrong_at_start: number; wrong_now: number; ended_ms: number | null }>('waffle.result', { puzzle, state }),
  /** The least a person takes: 600 ms a swap of the fewest. */
  timing: (puzzle: WafflePuzzle, state?: WaffleState) => call<Timing>('waffle.timing', { puzzle, state }),
  reveal: (puzzle: WafflePuzzle, state: WaffleState) => call<{ rows: string[]; cols: string[]; solution: string[] }>('waffle.reveal', { puzzle, state }),
}

export interface WordSearchPuzzle {
  /** Bonus words the settings wanted hidden. */
  bonus_words?: number
  size: number
  /** The letters, row by row. */
  grid: string
  placed: { word: string; a: number; b: number; bonus: boolean }[]
  theme: string
  count: number
  hide_list: boolean
  time_limit_s: number
}

export interface WordSearchState {
  found: { word: string; a: number; b: number; bonus: boolean; ms: number }[]
  last_ms: number
  done_ms: number | null
  finished: boolean
  end: 'all' | 'time' | null
}

export const wordSearch = {
  /** `content.themes`: `{name, words}` each, the words upper case A-Z. */
  make: (
    seed: number,
    content: { themes: { name: string; words: string[] }[] },
    settings: { time_limit_s?: number; size?: number; count?: number; dirs?: 'straight' | 'diagonal' | 'all'; bonus_words?: number; theme_fill?: boolean; hide_list?: boolean } = {},
  ) => call<WordSearchPuzzle>('word_search.make', { seed, settings, content }),
  start: (puzzle: WordSearchPuzzle) => call<WordSearchState>('word_search.start', { puzzle }),
  view: (puzzle: WordSearchPuzzle, state: WordSearchState) =>
    call<{ size: number; grid: string[]; theme: string; count: number; words: string[] | null; bonus_total: number; found: { word: string; a: number; b: number; bonus: boolean }[]; finished: boolean }>(
      'word_search.view', { puzzle, state }),
  /** The line between the cells `a` and `b`. */
  move: (puzzle: WordSearchPuzzle, state: WordSearchState, move: { a: number; b: number }, elapsedMs: number) =>
    call<Moved<WordSearchState, { a?: number; b?: number; result: 'found' | 'already' | 'miss' | 'time_up'; word?: string; bonus?: boolean; found?: number; bonus_found?: number; end: string | null }> | Refused>(
      'word_search.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: WordSearchPuzzle, state: WordSearchState) =>
    call<{ listed: number; found: number; bonus_found: number; words: { word: string; bonus: boolean; ms: number }[]; done_ms: number | null; end: string | null }>('word_search.result', { puzzle, state }),
  /** 1.5 s a listed word; `fast_play`: a word under 400 ms after the last. */
  timing: (puzzle: WordSearchPuzzle, state?: WordSearchState) => call<Timing>('word_search.timing', { puzzle, state }),
  /** The words that did not fit the grid (`short_list`, `short_bonus`). */
  issues: (puzzle: WordSearchPuzzle) => call<Issue[]>('word_search.issues', { puzzle }),
  reveal: (puzzle: WordSearchPuzzle, state: WordSearchState) =>
    call<{ theme: string; words: { word: string; a: number; b: number; bonus: boolean; found: boolean }[] }>('word_search.reveal', { puzzle, state }),
}

// ---------------------------------------------------------------- the speed and memory games
// Time comes in as `elapsedMs` (the caller's clock, less the `pause_ms` of the moves before); the
// engine never reads one. A negative `pause_ms` puts time on the clock (Anagram Rush's skip).

/** Why a hint can't be taken now (CONTRACT.md, "Beyond play"): the game's own codes, or `max`. */
export interface HintWhy {
  code: string
  [key: string]: unknown
}

/** `<game>.hints`: which of a game's hints can be taken now. */
export interface HintsNow {
  /** The try being played (1 where a game has none). */
  try: number
  /** The game's own reason no hint can be given yet. */
  lock: HintWhy | null
  /** The hints the state holds. */
  given: number
  hints: { key: string; state: 'available' | 'used' | 'locked'; why: HintWhy | null }[]
}

/** `<game>.timing`: the least a person takes (0: no floor) and what was quicker than a person plays: `{kind: what was seen}`. */
export interface Timing {
  min_time_ms: number
  fast_play: Record<string, string>
}

/** One `issues` entry: what is wrong with a day's puzzle now. */
export interface Issue {
  code: string
  level: 'bad' | 'warn' | 'info'
  message: string
  field: string | null
}

export interface AnagramRushPuzzle {
  decks: Record<string, { word: string; tiles: string[]; anagrams: string[] }[]>
  draws: number[]
  time_limit_s: number
  min_len: number
  max_len: number
  increasing: boolean
  skip_s: number
}

export interface AnagramRushWord {
  index: number
  word: string
  result: 'solved' | 'skipped'
  guess: string | null
}

export interface AnagramRushState {
  at: number
  taken: Record<string, number>
  solved: number
  letters: number
  log: AnagramRushWord[]
  finished: boolean
  word: [number, number]
  word_at: number
  hints: { key: string; hint: { index: number; letter: string } }[]
}

export interface AnagramRushView {
  index: number
  length: number
  tiles: string[]
  first: string | null
}

export const anagramRush = {
  /** `content`: `answers` (the everyday words a day draws from) and `valid` (every word a guess may be), lower case a-z, by length: `{"5": [...]}`. */
  make: (
    seed: number,
    content: { answers: Record<string, string[]>; valid: Record<string, string[]> },
    settings: { time_limit_s?: number; min_len?: number; max_len?: number; increasing?: boolean; skip_s?: number } = {},
  ) => call<AnagramRushPuzzle>('anagram_rush.make', { seed, settings, content }),
  start: (puzzle: AnagramRushPuzzle) => call<AnagramRushState>('anagram_rush.start', { puzzle }),
  view: (puzzle: AnagramRushPuzzle, state: AnagramRushState) =>
    call<{ word: AnagramRushView | null; solved: number; skipped: number; letters: number; finished: boolean }>('anagram_rush.view', { puzzle, state }),
  /** `{index, guess}` or `{index, skip: true}`; a skip's `pause_ms` is negative: its seconds go on the clock. */
  move: (puzzle: AnagramRushPuzzle, state: AnagramRushState, move: { index: number; guess?: string; skip?: boolean }, elapsedMs: number) =>
    call<Moved<AnagramRushState, { result?: 'solved' | 'skipped'; answer?: string; guess?: string; letters: number; next?: AnagramRushView | null; time_up?: boolean; index?: number }> | Refused>(
      'anagram_rush.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** `first_letter`, once a word; what it costs and how many a run may take are the caller's. */
  hint: (puzzle: AnagramRushPuzzle, state: AnagramRushState, index?: number) =>
    call<{ state: AnagramRushState; hint: { index: number; letter: string } } | Refused>('anagram_rush.hint', { puzzle, state, key: 'first_letter', index }),
  /** Which hints can be taken now; `max` is the caller's most. */
  hints: (puzzle: AnagramRushPuzzle, state: AnagramRushState, max?: number) => call<HintsNow>('anagram_rush.hints', { puzzle, state, max }),
  result: (puzzle: AnagramRushPuzzle, state: AnagramRushState) =>
    call<{ solved: number; skipped: number; letters: number; words: AnagramRushWord[]; hints: number }>('anagram_rush.result', { puzzle, state }),
  reveal: (puzzle: AnagramRushPuzzle, state: AnagramRushState) =>
    call<{ words: { word: string; result: 'solved' | 'skipped' | 'open'; guess: string | null }[] }>('anagram_rush.reveal', { puzzle, state }),
}

export interface BacSprintQuestion {
  subject: 'math' | 'science' | 'geo' | 'vocab'
  key: string
  prompt: string
  options: string[]
  /** The right option's place. */
  answer: number
}

export interface BacSprintPuzzle {
  questions: BacSprintQuestion[]
  time_limit_s: number
}

export interface BacSprintAnswered {
  index: number
  choice: number
  right: boolean
  ms: number
}

export interface BacSprintState {
  at: number
  shown_ms: number
  log: BacSprintAnswered[]
  finished: boolean
}

export interface BacSprintBanks {
  elements?: [string, string, number, boolean][]
  units?: [string, string, string][]
  easy_capitals?: string[]
  vocab?: [string, string][]
  false_friends?: [string, string, string][]
  countries?: { name: string; capital: string; continent: string; mena: boolean; quiz: boolean }[]
}

export const bacSprint = {
  /** `content`: the banks of the subjects that are on (the maths needs none), or `{questions}`: a day's questions made elsewhere, played as they are. */
  make: (
    seed: number,
    content: BacSprintBanks | { questions: BacSprintQuestion[] } = {},
    settings: { time_limit_s?: number; math?: boolean; science?: boolean; geo?: boolean; vocab?: boolean; level?: 'easy' | 'medium' | 'hard'; choices?: number } = {},
  ) => call<BacSprintPuzzle>('bac_sprint.make', { seed, settings, content }),
  start: (puzzle: BacSprintPuzzle) => call<BacSprintState>('bac_sprint.start', { puzzle }),
  view: (puzzle: BacSprintPuzzle, state: BacSprintState) =>
    call<{ question: { index: number; subject: string; prompt: string; options: string[]; shown_ms: number } | null; right: number; wrong: number; finished: boolean }>(
      'bac_sprint.view', { puzzle, state }),
  move: (puzzle: BacSprintPuzzle, state: BacSprintState, move: { index: number; choice: number }, elapsedMs: number) =>
    call<Moved<BacSprintState, { question: Record<string, unknown> | null; right: number; wrong: number; finished: boolean; answered?: { index: number; right: boolean; correct_choice: number }; time_up?: boolean }> | Refused>(
      'bac_sprint.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** What was quicker than a person plays, from a finished game's state (none: `{min_time_ms: 0, fast_play: {}}`). */
  timing: (puzzle: BacSprintPuzzle, state?: BacSprintState) => call<Timing>('bac_sprint.timing', { puzzle, state }),
  /** One player's own copy of the day: the options of each question in an order of their own. */
  copy: (puzzle: BacSprintPuzzle, seed: number) => call<BacSprintPuzzle>('bac_sprint.copy', { puzzle, seed }),
  result: (puzzle: BacSprintPuzzle, state: BacSprintState) =>
    call<{ right: number; wrong: number; answered: number; questions: number; log: BacSprintAnswered[] }>('bac_sprint.result', { puzzle, state }),
  reveal: (puzzle: BacSprintPuzzle, state: BacSprintState) =>
    call<{ questions: { prompt: string; answer: string; given: string; right: boolean }[] }>('bac_sprint.reveal', { puzzle, state }),
}

export interface MemoryLaneLevel {
  tiles: number
  word: string | null
  meaning: string | null
  /** A layout a life: the cells of the tiles, tile 1 first. */
  layouts: number[][]
  look_ms: number | null
}

export interface MemoryLanePuzzle {
  cols: number
  rows: number
  mode: 'num' | 'down' | 'word'
  levels: MemoryLaneLevel[]
  end: Record<string, unknown> | null
  time_limit_s: number
  lives: number
  after_wrong: 'same' | 'back'
  hide_mode: 'tap' | 'timer'
}

export interface MemoryLaneState {
  level: number
  layout: number
  served: number[]
  shown_ms: number
  taken: number[]
  cleared: number
  lives_lost: number
  wrong_taps: number
  between: { result: 'cleared' | 'wrong'; level: number; cell: number | null; next: number; at_ms: number } | null
  first_tap_ms: number | null
  first_tap_n: number
  log: { level: number; layout: number; result: string; ms: number; tiles: number; look_ms: number | null; gap_taps: number; gap_ms: number | null }[]
  finished: boolean
  end: 'cleared' | 'lives' | 'time' | null
  hints: { key: string; hint: Record<string, unknown> }[]
}

export const memoryLane = {
  /** `content` (optional): `{mode, words: [{word, meaning}], end}`: what the tiles show (`num`, `down` or `word`), the words a word day picks from and the day's end message. */
  make: (
    seed: number,
    settings: { time_limit_s?: number; start_tiles?: number; max_tiles?: number; lives?: number; after_wrong?: 'same' | 'back'; grid_cols?: number; grid_rows?: number; hide_mode?: 'tap' | 'timer'; look_s_per_tile?: number } = {},
    content: { mode?: 'num' | 'down' | 'word'; words?: { word: string; meaning?: string | null }[]; end?: Record<string, unknown> | null } = {},
  ) => call<MemoryLanePuzzle>('chimp_test.make', { seed, settings, content }),
  start: (puzzle: MemoryLanePuzzle) => call<MemoryLaneState>('chimp_test.start', { puzzle }),
  view: (puzzle: MemoryLanePuzzle, state: MemoryLaneState) => call<Record<string, unknown>>('chimp_test.view', { puzzle, state }),
  /** `{type: 'taps', level, layout, taps}` (a batch of cells) or `{type: 'next'}` (its `pause_ms` is the level's end showing, up to 10 s). */
  move: (puzzle: MemoryLanePuzzle, state: MemoryLaneState, move: { type: 'taps'; level: number; layout: number; taps: number[] } | { type: 'next' }, elapsedMs: number) =>
    call<Moved<MemoryLaneState, Record<string, unknown>> | Refused>('chimp_test.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** `peek` or `next_tile`, once the tiles are hidden (`elapsedMs` says when, for a layout that hides after a look). */
  hint: (puzzle: MemoryLanePuzzle, state: MemoryLaneState, key: 'peek' | 'next_tile', elapsedMs: number) =>
    call<{ state: MemoryLaneState; hint: Record<string, unknown> } | Refused>('chimp_test.hint', { puzzle, state, key, elapsed_ms: elapsedMs }),
  /** Which hints can be taken now (`elapsedMs` says when, for a layout that hides after a look); `max` is the caller's most. */
  hints: (puzzle: MemoryLanePuzzle, state: MemoryLaneState, elapsedMs: number, max?: number) =>
    call<HintsNow>('chimp_test.hints', { puzzle, state, elapsed_ms: elapsedMs, max }),
  timing: (puzzle: MemoryLanePuzzle, state?: MemoryLaneState) => call<Timing>('chimp_test.timing', { puzzle, state }),
  /** The day checked against the words as they are now: `content.words` and `content.end`, the end message built now (compared with the day's). */
  issues: (puzzle: MemoryLanePuzzle, content: { words: { word: string; meaning?: string | null }[]; end?: Record<string, unknown> | null }) =>
    call<Issue[]>('chimp_test.issues', { puzzle, content }),
  result: (puzzle: MemoryLanePuzzle, state: MemoryLaneState) =>
    call<{ cleared: number; levels: number; tiles: number; all_cleared: boolean; lives_lost: number; wrong_taps: number; end: string | null; log: MemoryLaneState['log']; hints: number }>('chimp_test.result', { puzzle, state }),
  reveal: (puzzle: MemoryLanePuzzle, state: MemoryLaneState) => call<Record<string, unknown>>('chimp_test.reveal', { puzzle, state }),
}

export interface ColorClashCard {
  word: number
  ink: number
  rule: 'ink' | 'word'
  order: number[]
  label_ink: number[]
}

export interface ColorClashPuzzle {
  cards: ColorClashCard[]
  time_limit_s: number
  colors: number
  rule: 'ink' | 'word' | 'switch'
  buttons: 'swatch' | 'names' | 'tricky'
  speed_up: 'off' | 'gentle' | 'steep'
  penalty: 'none' | 'time' | 'points' | 'both'
}

export interface ColorClashState {
  at: number
  right: number
  wrong: number
  timeouts: number
  streak: number
  best_streak: number
  penalty_ms: number
  last_ms: number
  log: [number, 0 | 1][]
  finished: boolean
  end: 'cards' | 'time' | null
}

export const colorClash = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; colors?: number; rule?: 'ink' | 'word' | 'switch'; buttons?: 'swatch' | 'names' | 'tricky'; congruent?: number; speed_up?: 'off' | 'gentle' | 'steep'; shuffle_buttons?: boolean; penalty?: 'none' | 'time' | 'points' | 'both' } = {},
  ) => call<ColorClashPuzzle>('color_clash.make', { seed, settings }),
  start: (puzzle: ColorClashPuzzle) => call<ColorClashState>('color_clash.start', { puzzle }),
  view: (puzzle: ColorClashPuzzle, state: ColorClashState) =>
    call<{ colors: number; rule: string; buttons: string; cost_ms: number; at: number; cards: (ColorClashCard & { index: number; limit_ms: number | null })[]; right: number; wrong: number; streak: number; best_streak: number; timeouts: number; taken_ms: number; finished: boolean }>(
      'color_clash.view', { puzzle, state }),
  /** `{index, answer}` (`answer` null: the card's own time ran out) or `{index, action: 'ready'}`. A wrong answer's 2 s are in `state.penalty_ms`: the game's clock is the limit less it. */
  move: (puzzle: ColorClashPuzzle, state: ColorClashState, move: { index: number; answer?: number | null; action?: 'ready' }, elapsedMs: number) =>
    call<Moved<ColorClashState, { index: number; result?: 'right' | 'slow' | 'wrong'; answer?: number; penalty_ms?: number; right?: number; wrong?: number; next?: Record<string, unknown> | null; end?: string; ready?: boolean; time_up?: boolean }> | Refused>(
      'color_clash.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  timing: (puzzle: ColorClashPuzzle, state?: ColorClashState) => call<Timing>('color_clash.timing', { puzzle, state }),
  result: (puzzle: ColorClashPuzzle, state: ColorClashState) =>
    call<{ right: number; wrong: number; answers: number; timeouts: number; best_streak: number; penalty_ms: number; end: string | null; log: [number, 0 | 1][] }>('color_clash.result', { puzzle, state }),
  reveal: (puzzle: ColorClashPuzzle, state: ColorClashState) =>
    call<{ right: number; wrong: number; timeouts: number; best_streak: number; penalty_ms: number }>('color_clash.reveal', { puzzle, state }),
}

export interface GoNoGoShape {
  shape: string
  color: string
  x: number
  y: number
}

export interface GoNoGoPuzzle {
  trials: { go: boolean; shapes: GoNoGoShape[]; delay: number }[]
  time_limit_s: number
  display_ms: number
  decoys: 'easy' | 'shapes' | 'tricky'
  random_pos: boolean
}

export interface GoNoGoState {
  at: number
  served_at: number | null
  lead_ms: number
  hits: number
  misses: number
  stops: number
  commissions: number
  early: number
  /** `[clock, result, the server's reaction, the reaction its speed points use]`. */
  log: [number, 'hit' | 'miss' | 'stop' | 'commission', number, number][]
  finished: boolean
  end: 'trials' | 'time' | null
}

export const goNoGo = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; trials?: number; nogo_share?: number; min_delay?: number; max_delay?: number; display_ms?: number; decoys?: 'easy' | 'shapes' | 'tricky'; random_pos?: boolean; double_share?: number } = {},
  ) => call<GoNoGoPuzzle>('go_no_go.make', { seed, settings }),
  start: (puzzle: GoNoGoPuzzle) => call<GoNoGoState>('go_no_go.start', { puzzle }),
  view: (puzzle: GoNoGoPuzzle, state: GoNoGoState) => call<Record<string, unknown>>('go_no_go.view', { puzzle, state }),
  /** `ready` (re)starts the trial, `early` a tap in its wait, `tap` a tap while its shapes show (`target`: the shape tapped, null beside them; `rt`: the phone's reaction), `hold` no tap until they went. */
  move: (puzzle: GoNoGoPuzzle, state: GoNoGoState, move: { index: number; action: 'ready' | 'early' | 'tap' | 'hold'; target?: number | null; rt?: number }, elapsedMs: number) =>
    call<Moved<GoNoGoState, { index: number; result?: 'ready' | 'early' | 'hit' | 'miss' | 'stop' | 'commission'; next?: Record<string, unknown> | null; lead_ms?: number; streak?: number; end?: string; time_up?: boolean }> | Refused>(
      'go_no_go.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  timing: (puzzle: GoNoGoPuzzle, state?: GoNoGoState) => call<Timing>('go_no_go.timing', { puzzle, state }),
  /** `runs` are the lengths of the runs of right answers (a streak pays from the settings' nth), `hit_rts` each hit's reaction. */
  result: (puzzle: GoNoGoPuzzle, state: GoNoGoState) =>
    call<{ hits: number; misses: number; stops: number; commissions: number; early: number; trials: number; go_trials: number; nogo_trials: number; best_streak: number; runs: number[]; hit_rts: number[]; log: GoNoGoState['log']; end: string | null }>('go_no_go.result', { puzzle, state }),
  reveal: (puzzle: GoNoGoPuzzle, state: GoNoGoState) => call<Record<string, unknown>>('go_no_go.reveal', { puzzle, state }),
}

export interface KeepTrackPuzzle {
  board: number
  radius: number
  frame_ms: number
  reveal_ms: number
  rounds: { targets: number[]; speed: number; look_ms: number; move_ms: number; paths: [number, number][][] }[]
  time_limit_s: number
}

export interface KeepTrackState {
  round: number
  shown_ms: number
  results: { picks: number[]; hits: number; ms: number }[]
  finished: boolean
  end: 'rounds' | 'time' | null
}

export const keepTrack = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; look_s?: number; rounds?: { balls: number; targets: number; speed: number; seconds: number }[] } = {},
  ) => call<KeepTrackPuzzle>('keep_track.make', { seed, settings }),
  start: (puzzle: KeepTrackPuzzle) => call<KeepTrackState>('keep_track.start', { puzzle }),
  view: (puzzle: KeepTrackPuzzle, state: KeepTrackState) => call<Record<string, unknown>>('keep_track.view', { puzzle, state }),
  /** `{round, picks}`: as many balls as the round lit. The round's wait (its look and motion, and the result before it) comes off the clock: `pause_ms`. */
  move: (puzzle: KeepTrackPuzzle, state: KeepTrackState, move: { round: number; picks: number[] }, elapsedMs: number) =>
    call<Moved<KeepTrackState, { round: number; picks?: number[]; targets?: number[]; hits?: number; next?: Record<string, unknown>; end?: string; time_up?: boolean }> | Refused>(
      'keep_track.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** How much of the round on screen's wait has gone by at `elapsedMs` (the clock less what the moves already took off) and the time played. */
  waits: (puzzle: KeepTrackPuzzle, state: KeepTrackState, elapsedMs: number) =>
    call<{ waiting_ms: number; played_ms: number }>('keep_track.waits', { puzzle, state, elapsed_ms: elapsedMs }),
  result: (puzzle: KeepTrackPuzzle, state: KeepTrackState) =>
    call<{ rounds: number; played: number; lit: number; hits: number; results: KeepTrackState['results']; end: string | null }>('keep_track.result', { puzzle, state }),
  reveal: (puzzle: KeepTrackPuzzle, state: KeepTrackState) =>
    call<{ rounds: { targets: number[]; picks: number[]; hits: number }[] }>('keep_track.reveal', { puzzle, state }),
}

export interface MathSprintStep {
  to: number
  ops: ('+' | '−' | '×' | '÷')[]
  lo: number
  hi: number
  mul: number
  fast_window_s: number
}

export interface MathSprintQuestion {
  a: number
  op: string
  b: number
  answer: number
  step: number
}

export interface MathSprintPuzzle {
  steps: MathSprintStep[]
  questions?: MathSprintQuestion[]
  /** With the tracks split: a round for each of GS, LS, ES and LH. */
  tracks?: Record<string, MathSprintQuestion[]>
  time_limit_s: number
  after_wrong: 'next' | 'retry'
  allow_skip: boolean
}

export interface MathSprintState {
  /** Which round a player has (with the tracks split; set it to the student's before the first move). */
  track: string | null
  at: number
  shown_ms: number
  tries: number
  log: { index: number; given: number | null; result: 'right' | 'wrong' | 'skipped'; ms: number }[]
  finished: boolean
  end_ms: number | null
}

export const mathSprint = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; question_count?: number; after_wrong?: 'next' | 'retry'; allow_skip?: boolean; steps?: MathSprintStep[]; tracks_split?: boolean } = {},
  ) => call<MathSprintPuzzle>('math_sprint.make', { seed, settings }),
  start: (puzzle: MathSprintPuzzle) => call<MathSprintState>('math_sprint.start', { puzzle }),
  view: (puzzle: MathSprintPuzzle, state: MathSprintState) => call<Record<string, unknown>>('math_sprint.view', { puzzle, state }),
  /** `{index, answer}` (a number, or text of digits) or `{index, skip: true}`; an empty answer changes nothing (`ignored`). */
  move: (puzzle: MathSprintPuzzle, state: MathSprintState, move: { index: number; answer?: number | string | null; skip?: boolean }, elapsedMs: number) =>
    call<Moved<MathSprintState, Record<string, unknown>> | Refused>('math_sprint.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  timing: (puzzle: MathSprintPuzzle, state?: MathSprintState) => call<Timing>('math_sprint.timing', { puzzle, state }),
  /** Questions that come twice in a round (a step too small for its questions). */
  issues: (puzzle: MathSprintPuzzle) => call<Issue[]>('math_sprint.issues', { puzzle }),
  /** `seconds_left`: the whole seconds left when every question was over before the clock (a round counted as taking 800 ms a question at least), else null. */
  result: (puzzle: MathSprintPuzzle, state: MathSprintState) =>
    call<{ right: number; wrong: number; skipped: number; done: number; count: number; answers: MathSprintState['log']; end_ms: number | null; seconds_left: number | null }>('math_sprint.result', { puzzle, state }),
  reveal: (puzzle: MathSprintPuzzle, state: MathSprintState) =>
    call<{ questions: { index: number; a: number; op: string; b: number; answer: number }[] }>('math_sprint.reveal', { puzzle, state }),
}

export interface NBackPuzzle {
  pos: number[]
  let: string[]
  n: number
  trials: number
  interval: number
  /** How long a stimulus stays (never the whole interval). */
  show_ms: number
  stimuli: 'position' | 'letter' | 'dual'
  feedback: boolean
  time_limit_s: number
}

export interface NBackState {
  at: number
  served_at: number | null
  lead_ms: number
  tally: Record<string, { hits: number; misses: number; fa: number; cr: number }>
  log: [number, boolean, boolean][]
  finished: boolean
  end: 'trials' | 'time' | null
}

export const nBack = {
  make: (
    seed: number,
    settings: { time_limit_s?: number; n?: number; trials?: number; interval?: number; show_ms?: number; stimuli?: 'position' | 'letter' | 'dual'; match_share?: number; lures?: boolean; feedback?: boolean } = {},
  ) => call<NBackPuzzle>('n_back.make', { seed, settings }),
  start: (puzzle: NBackPuzzle) => call<NBackState>('n_back.start', { puzzle }),
  view: (puzzle: NBackPuzzle, state: NBackState) => call<Record<string, unknown>>('n_back.view', { puzzle, state }),
  /** `{index, action: 'ready'}` starts the stimulus on screen; `{index, pos, let}` ends it with its presses once its interval is over. */
  move: (puzzle: NBackPuzzle, state: NBackState, move: { index: number; action?: 'ready'; pos?: boolean; let?: boolean }, elapsedMs: number) =>
    call<Moved<NBackState, { index: number; verdicts?: Record<string, 'hits' | 'misses' | 'fa' | 'cr'>; next?: Record<string, unknown> | null; lead_ms?: number; end?: string; time_up?: boolean }> | Refused>(
      'n_back.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  result: (puzzle: NBackPuzzle, state: NBackState) =>
    call<{ n: number; trials: number; answered: number; channels: { channel: 'pos' | 'let'; hits: number; misses: number; false_alarms: number; correct_rejections: number; matches: number; non_matches: number }[]; end: string | null; log: NBackState['log'] }>('n_back.result', { puzzle, state }),
  reveal: (puzzle: NBackPuzzle, state: NBackState) => call<Record<string, unknown>>('n_back.reveal', { puzzle, state }),
}

export interface NumberRecallPuzzle {
  cards: { name: string; role: string; number: string; show_ms: number }[]
  time_limit_s: number
}

export interface NumberRecallState {
  at: number
  showing: boolean
  shown_ms: number | null
  answered_ms: number | null
  log: { card: number; typed: string; number: string; right: number; ms: number }[]
  finished: boolean
  end: 'done' | 'time' | null
}

export const numberRecall = {
  /** `content` (optional): `{first, last, roles}`, the names and trades the contacts are made of. */
  make: (
    seed: number,
    settings: { time_limit_s?: number; cards?: number[]; show_s_base?: number; show_s_per_digit?: number } = {},
    content: { first?: string[]; last?: string[]; roles?: string[] } = {},
  ) => call<NumberRecallPuzzle>('number_recall.make', { seed, settings, content }),
  start: (puzzle: NumberRecallPuzzle) => call<NumberRecallState>('number_recall.start', { puzzle }),
  view: (puzzle: NumberRecallPuzzle, state: NumberRecallState) => call<Record<string, unknown>>('number_recall.view', { puzzle, state }),
  /** `{type: 'next'}` serves the next card with its number (its `pause_ms` is the last answer showing, up to 10 s); `{card, typed}` answers the card on screen. */
  move: (puzzle: NumberRecallPuzzle, state: NumberRecallState, move: { type: 'next' } | { card: number; typed: string }, elapsedMs: number) =>
    call<Moved<NumberRecallState, Record<string, unknown>> | Refused>('number_recall.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  timing: (puzzle: NumberRecallPuzzle, state?: NumberRecallState) => call<Timing>('number_recall.timing', { puzzle, state }),
  result: (puzzle: NumberRecallPuzzle, state: NumberRecallState) =>
    call<{ cards: number; typed: number; whole: number; right_digits: number; answers: NumberRecallState['log']; end: string | null }>('number_recall.result', { puzzle, state }),
  reveal: (puzzle: NumberRecallPuzzle, state: NumberRecallState) =>
    call<{ cards: { name: string; role: string; number: string; typed: string | null; right: number }[] }>('number_recall.reveal', { puzzle, state }),
}

export interface SignalItem {
  n: string
  colour: string | null
  flash: boolean
  at: number
}

export interface SignalRound {
  rule: 'all' | 'colour' | 'flash' | 'except' | 'pick' | 'cue' | 'mix'
  colour: string | null
  backwards: boolean
  screens: { items: SignalItem[]; cue: string | null }[]
  screen_ms: number
  gap_ms: number
  cue_lead_ms: number
  /** The digits to type. */
  answer: string
}

export interface SignalPuzzle {
  level: 'easy' | 'medium' | 'hard'
  rule_ms: number
  reveal_ms: number
  rounds: SignalRound[]
  time_limit_s: number
}

export interface SignalState {
  round: number
  shown_ms: number
  results: { typed: string; right: number; ms: number; early: boolean }[]
  finished: boolean
  end: 'rounds' | 'time' | null
}

export const signal = {
  /** `settings.level` is the level the day plays (La Promo's weekday table is the caller's); `rounds` and `levels` are La Promo's rows. */
  make: (
    seed: number,
    settings: { time_limit_s?: number; rule_ms?: number; level?: 'easy' | 'medium' | 'hard'; rounds?: { rule: string; screens: number }[]; levels?: Record<string, number>[] } = {},
  ) => call<SignalPuzzle>('signal.make', { seed, settings }),
  start: (puzzle: SignalPuzzle) => call<SignalState>('signal.start', { puzzle }),
  view: (puzzle: SignalPuzzle, state: SignalState) => call<Record<string, unknown>>('signal.view', { puzzle, state }),
  /** `{round, typed}`: the digits typed for the round on screen. The round's wait (the result before it, its rule card and screens) comes off the clock: `pause_ms`. */
  move: (puzzle: SignalPuzzle, state: SignalState, move: { round: number; typed: string }, elapsedMs: number) =>
    call<Moved<SignalState, { round: number; typed?: string; answer?: string; right?: number; digits?: number; next?: Record<string, unknown>; end?: string; time_up?: boolean }> | Refused>(
      'signal.move', { puzzle, state, move, elapsed_ms: elapsedMs }),
  /** How much of the round on screen's wait has gone by at `elapsedMs` (the clock less what the moves already took off) and the time played. */
  waits: (puzzle: SignalPuzzle, state: SignalState, elapsedMs: number) =>
    call<{ waiting_ms: number; played_ms: number }>('signal.waits', { puzzle, state, elapsed_ms: elapsedMs }),
  timing: (puzzle: SignalPuzzle, state?: SignalState) => call<Timing>('signal.timing', { puzzle, state }),
  result: (puzzle: SignalPuzzle, state: SignalState) =>
    call<{ rounds: number; typed: number; whole: number; right_digits: number; results: SignalState['results']; end: string | null }>('signal.result', { puzzle, state }),
  reveal: (puzzle: SignalPuzzle, state: SignalState) =>
    call<{ rounds: { rule: string; colour: string | null; backwards: boolean; answer: string; typed: string | null; right: number }[] }>('signal.reveal', { puzzle, state }),
}

// ---------------------------------------------------------------- the quiz and content games

/** The state of a game that serves one item at a time and shows its answer off the clock until `next` (Emoji Says, Two Truths and a Lie, Ballpark, Guess the Year, Sound Guess, A Day As…, Guess the Place, Lebanon Guessr, Pin It, Quick-Fire). */
export interface RunState<Entry> {
  /** The item on screen (those before it are answered). */
  at: number
  shown_ms: number
  revealing: boolean
  answered_ms: number | null
  answers: Entry[]
  finished: boolean
  /** The hints given, `{key, hint}` each. */
  hints?: { key: string; hint: Record<string, unknown> }[]
  /** Sound Guess's listens of the sound on screen. */
  plays?: number
  /** Guess the Place's and Lebanon Guessr's: the photo is on screen. */
  loaded?: boolean
  /** A Day As…'s intro is showing. */
  intro?: boolean
}

type Rec = Record<string, unknown>

/** The calls every quiz game has; `move`'s answer says what the game shows of the move. */
function quizCalls<Puzzle, State, MoveArg = Rec>(game: string) {
  return {
    start: (puzzle: Puzzle) => call<State>(`${game}.start`, { puzzle }),
    view: (puzzle: Puzzle, state: State) => call<Rec>(`${game}.view`, { puzzle, state }),
    /** A move, or the code the rules refuse it with; `{type: 'next'}` ends an answer's reveal (its wait is `pause_ms`). */
    move: (puzzle: Puzzle, state: State, move: MoveArg, elapsedMs: number) =>
      call<Moved<State, Rec> | Refused>(`${game}.move`, { puzzle, state, move, elapsed_ms: elapsedMs }),
    /** Raw facts for the caller's points: rights, wrongs, times, `log`. */
    result: (puzzle: Puzzle, state: State) => call<Rec & { log?: unknown[] }>(`${game}.result`, { puzzle, state }),
    reveal: (puzzle: Puzzle, state: State) => call<Rec>(`${game}.reveal`, { puzzle, state }),
  }
}

/** The hint calls of a game with hints (what a hint costs and how many are allowed are the caller's). */
function hintCalls<Puzzle, State>(game: string) {
  return {
    hint: (puzzle: Puzzle, state: State, key: string, request: Rec = {}, elapsedMs = 0) =>
      call<{ state: State; hint: Rec } | Refused>(`${game}.hint`, { puzzle, state, key, elapsed_ms: elapsedMs, ...request }),
    hints: (puzzle: Puzzle, state: State, elapsedMs = 0, max?: number) =>
      call<HintsNow>(`${game}.hints`, { puzzle, state, elapsed_ms: elapsedMs, max }),
  }
}

/** A player's own copy of a day (the items in an order of their own; the same seed, the same copy), for the games that have one. */
function copyCall<Puzzle>(game: string) {
  return { copy: (puzzle: Puzzle, seed: number) => call<Puzzle>(`${game}.copy`, { puzzle, seed }) }
}

/** What is wrong with a day against what its content is made from now (`content`: the bank, as each game's row in STATUS.md says). */
function issuesCall<Puzzle>(game: string) {
  return { issues: (puzzle: Puzzle, content?: Rec) => call<Issue[]>(`${game}.issues`, { puzzle, content }) }
}

function timingCall<Puzzle, State>(game: string) {
  return { timing: (puzzle: Puzzle, state?: State) => call<Timing>(`${game}.timing`, { puzzle, state }) }
}

export interface PickEntry {
  index: number
  result: string
  choice: number | null
  ms: number
}

export interface EmojiSaysPuzzle {
  puzzles: { id: string; emoji: string; category: string; difficulty: string; choices: string[]; answer: number; fifty: number[] }[]
  relaxed: string[]
  clock_s: number
}
export type EmojiSaysState = RunState<PickEntry>
export const emojiSays = {
  /** `content`: the day as La Promo builds it, `{puzzles, relaxed}`. */
  make: (seed: number, content: { puzzles: EmojiSaysPuzzle['puzzles']; relaxed?: string[] }, settings: { clock_s?: number } = {}) =>
    call<EmojiSaysPuzzle>('emoji_says.make', { seed, settings, content }),
  ...quizCalls<EmojiSaysPuzzle, EmojiSaysState, { choice: number | null } | { type: 'next' }>('emoji_says'),
  /** `fifty`, once a puzzle. */
  ...hintCalls<EmojiSaysPuzzle, EmojiSaysState>('emoji_says'),
  ...copyCall<EmojiSaysPuzzle>('emoji_says'),
  /** `content.puzzles`: the bank's puzzles now `{id, emoji, answer, wrong, category}`; without it, only what the build gave up. */
  ...issuesCall<EmojiSaysPuzzle>('emoji_says'),
}

export interface TwoTruthsPuzzle {
  rounds: { id: string; category: string; difficulty: string; statements: string[]; lie: number; truth_hint: number; why: string; source?: string | null }[]
  relaxed: string[]
  clock_s: number
}
export type TwoTruthsState = RunState<PickEntry>
export const twoTruths = {
  make: (seed: number, content: { rounds: TwoTruthsPuzzle['rounds']; relaxed?: string[] }, settings: { clock_s?: number } = {}) =>
    call<TwoTruthsPuzzle>('two_truths.make', { seed, settings, content }),
  ...quizCalls<TwoTruthsPuzzle, TwoTruthsState, { choice: number | null } | { type: 'next' }>('two_truths'),
  /** `one_truth`, once a round. */
  ...hintCalls<TwoTruthsPuzzle, TwoTruthsState>('two_truths'),
  ...copyCall<TwoTruthsPuzzle>('two_truths'),
  /** `content.rounds`: the bank's rounds now `{id, truth_1, truth_2, lie, why, category}`. */
  ...issuesCall<TwoTruthsPuzzle>('two_truths'),
}

export interface BallparkPuzzle {
  numbers: { id: string; question: string; answer: string; unit: string; fact: string; category: string; difficulty: string }[]
  relaxed: string[]
  clock_s: number
  zero_at: number
}
export interface BallparkEntry {
  index: number
  result: 'spot' | 'close' | 'far' | 'timeout'
  guess: string | null
  direction: 'exact' | 'high' | 'low' | null
  /** How many times off, to two decimals. */
  times: number | null
  /** The share of the points the guess earns, in percent (La Promo's `zero_at` curve). */
  share: number
  ms: number
}
export type BallparkState = RunState<BallparkEntry>
export const ballpark = {
  make: (seed: number, content: { numbers: BallparkPuzzle['numbers']; relaxed?: string[] }, settings: { clock_s?: number; zero_at?: number } = {}) =>
    call<BallparkPuzzle>('ballpark.make', { seed, settings, content }),
  /** `{guess: '1234.5'}`: a whole number or text above 0 with 2 decimals at most (`invalid_guess` otherwise). */
  ...quizCalls<BallparkPuzzle, BallparkState, { guess: string | number | null } | { type: 'next' }>('ballpark'),
  ...copyCall<BallparkPuzzle>('ballpark'),
  /** `content.numbers`: the bank's numbers now (every field as text). */
  ...issuesCall<BallparkPuzzle>('ballpark'),
}

export interface GuessTheYearPuzzle {
  lo: number
  hi: number
  events: { id: string; category: string; year: number; text: string; fun: string; difficulty?: string }[]
  relaxed: string[]
  clock_s: number
  full_years: number
}
export interface GuessTheYearEntry {
  index: number
  result: 'answered' | 'timeout'
  year: number | null
  off: number
  ms: number
}
export type GuessTheYearState = RunState<GuessTheYearEntry>
export const guessTheYear = {
  /** `settings.clock_s` 0: no clock an event. */
  make: (
    seed: number,
    content: { lo: number; hi: number; events: GuessTheYearPuzzle['events']; relaxed?: string[] },
    settings: { clock_s?: number; full_years?: number } = {},
  ) => call<GuessTheYearPuzzle>('guess_the_year.make', { seed, settings, content }),
  ...quizCalls<GuessTheYearPuzzle, GuessTheYearState, { index: number; year: number } | { type: 'next' }>('guess_the_year'),
  /** `content.events`: the bank's events now. */
  ...issuesCall<GuessTheYearPuzzle>('guess_the_year'),
}

export interface SoundGuessPuzzle {
  sounds: { key: string; clip: string; url: string | null; choices: string[]; answer: number }[]
  listens: number
}
export interface SoundGuessEntry {
  index: number
  result: 'right' | 'wrong'
  choice: number
  plays: number
  ms: number
}
export type SoundGuessState = RunState<SoundGuessEntry>
export const soundGuess = {
  /** `content`: the day as La Promo builds it, `{sounds}`, or the game's sounds `{bank: [{key, answer, clip, url}]}` (the engine picks `settings.sounds` of them by the seed). */
  make: (
    seed: number,
    content: { sounds: SoundGuessPuzzle['sounds'] } | { bank: { key: string; answer: string; clip: string; url?: string | null }[] },
    settings: { sounds?: number; choices?: number; replays?: number } = {},
  ) => call<SoundGuessPuzzle>('sound_guess.make', { seed, settings, content }),
  /** `{type: 'play', index}` is a listen; `{index, choice}` the pick. */
  ...quizCalls<SoundGuessPuzzle, SoundGuessState, { type: 'play'; index: number } | { index: number; choice: number } | { type: 'next' }>('sound_guess'),
  ...copyCall<SoundGuessPuzzle>('sound_guess'),
  ...issuesCall<SoundGuessPuzzle>('sound_guess'),
}

export interface ADayAsPuzzle {
  story: { slug: string; job: string; emoji: string; field: string; level: string; difficulty: string; interests: string[]; majors: { slug: string; name: string }[]; teaser: string | null; intro: string; years: string | null; where: string | null; skill: string | null; universities: string[] }
  situations: { time: string; text: string; tip: string | null; options: { text: string; tier: 'best' | 'ok' | 'not_quite'; why: string }[] }[]
  seconds: number
  [key: string]: unknown
}
export type ADayAsState = RunState<PickEntry>
export const aDayAs = {
  /** `content`: the day as La Promo builds it, `{story, situations, tomorrow, rule, source, linked, ready, picked}`. */
  make: (seed: number, content: Rec, settings: { seconds?: number; show_real_life?: boolean; intro_screen?: boolean; end_numbers?: boolean; end_majors?: boolean; end_teaser?: boolean; situations?: number; options?: number; ready_explanations?: boolean; link_major?: boolean } = {}) =>
    call<ADayAsPuzzle>('a_day_as.make', { seed, settings, content }),
  /** `{type: 'begin'}` ends the intro (off the clock), `{choice}` answers, `{type: 'next'}` ends a reveal. */
  ...quizCalls<ADayAsPuzzle, ADayAsState, { choice: number | null } | { type: 'begin' | 'next' }>('a_day_as'),
  /** `colleague` (rules out a Not quite option) and `tip`, once a situation each. */
  ...hintCalls<ADayAsPuzzle, ADayAsState>('a_day_as'),
  /** `content: {stories, majors: {slug: name}, mystery}`: the bank now. */
  ...issuesCall<ADayAsPuzzle>('a_day_as'),
}

export interface PlaceEntry {
  index: number
  result: 'right' | 'wrong' | 'close' | 'far' | 'timeout'
  choice?: number | null
  tap: [number, number] | null
  /** The tap's distance to the place, to a tenth. */
  km: number | null
  ms: number
}
export interface GuessPlacePuzzle {
  answer: 'choice' | 'map'
  photos: Rec[]
  relaxed: string[]
  [key: string]: unknown
}
export type GuessPlaceState = RunState<PlaceEntry>
export const guessPlace = {
  /** `content`: the day as La Promo builds it, `{answer: 'choice' | 'map', photos, relaxed}`. A photo's address (`addressed`) is the caller's: the views carry `path` and `host` as the content has them. */
  make: (seed: number, content: Rec, settings: { clock?: 'per' | 'all'; clock_s?: number; show_fact?: boolean; reveal?: 'full' | 'zoom' | 'blur'; photos?: number; points_right?: number; speed_bonus_max?: number; speed_full_s?: number; map_full_km?: number; map_zero_km?: number } = {}) =>
    call<GuessPlacePuzzle>('guess_place.make', { seed, settings, content }),
  /** `{choice}` or `{tap: {lat, lng}}` (null: time ran out), `{type: 'shown', index}` (the photo loaded: its wait is `pause_ms`), `{type: 'next'}`. */
  ...quizCalls<GuessPlacePuzzle, GuessPlaceState, { choice: number | null } | { tap: { lat: number; lng: number } | null } | { type: 'shown'; index?: number } | { type: 'next' }>('guess_place'),
  /** `region`, `fifty` and `reveal`, once a photo each. */
  ...hintCalls<GuessPlacePuzzle, GuessPlaceState>('guess_place'),
  ...copyCall<GuessPlacePuzzle>('guess_place'),
  /** `content.photos`: `[{photo_id, place, map_point}]` as the bank has them now. */
  ...issuesCall<GuessPlacePuzzle>('guess_place'),
}

export interface LebanonGuessrPuzzle {
  photos: Rec[]
  relaxed: string[]
  clock_s: number
  [key: string]: unknown
}
export type LebanonGuessrState = RunState<PlaceEntry>
export const lebanonGuessr = {
  make: (seed: number, content: { photos: Rec[]; relaxed?: string[] }, settings: { clock_s?: number; points_photo?: number; full_km?: number; zero_km?: number } = {}) =>
    call<LebanonGuessrPuzzle>('lebanon_guessr.make', { seed, settings, content }),
  ...quizCalls<LebanonGuessrPuzzle, LebanonGuessrState, { tap: { lat: number; lng: number } | null } | { type: 'shown'; index?: number } | { type: 'next' }>('lebanon_guessr'),
  ...copyCall<LebanonGuessrPuzzle>('lebanon_guessr'),
  /** `content.photos`: `[{photo_id, place, map_point}]`. */
  ...issuesCall<LebanonGuessrPuzzle>('lebanon_guessr'),
}

export interface PinItPuzzle {
  places: Rec[]
  relaxed: string[]
  clock_s: number
  [key: string]: unknown
}
export type PinItState = RunState<Omit<PlaceEntry, 'choice'>>
export const pinIt = {
  make: (seed: number, content: { places: Rec[]; relaxed?: string[] }, settings: { clock_s?: number; full_km?: number; zero_km?: number; distance_points?: number; speed_bonus_max?: number; speed_full_s?: number } = {}) =>
    call<PinItPuzzle>('pin_it.make', { seed, settings, content }),
  ...quizCalls<PinItPuzzle, PinItState, { tap: { lat: number; lng: number } | null } | { type: 'next' }>('pin_it'),
  /** `region`, once a place. */
  ...hintCalls<PinItPuzzle, PinItState>('pin_it'),
  /** `content.places`: `[{place_id, place, map_point}]`. */
  ...issuesCall<PinItPuzzle>('pin_it'),
}

export interface QuickFirePuzzle {
  assignment: 'same' | 'own'
  count: number
  questions: { id: string; category: string; prompt: string; choices: string[]; correct_index: number; difficulty: string; keep_order: boolean; orig?: number; perm?: number[] }[]
  [key: string]: unknown
}
export type QuickFireState = RunState<PickEntry>
export const dailyQuiz = {
  /** `content`: the day as La Promo builds it. A player plays their own `copy` of it. */
  make: (seed: number, content: Rec, settings: { clock_mode?: 'per' | 'total'; time_s?: number; question_count?: number; max_per_category?: number; difficulty_mix?: { easy: number; medium: number; hard: number } } = {}) =>
    call<QuickFirePuzzle>('daily_quiz.make', { seed, settings, content }),
  ...quizCalls<QuickFirePuzzle, QuickFireState, { choice: number | null } | { type: 'next' }>('daily_quiz'),
  /** The player's own copy of the day: their questions (`orig`: the question's place in the day; `perm`: each choice's place in the day's) in an order of their own. */
  ...copyCall<QuickFirePuzzle>('daily_quiz'),
  ...timingCall<QuickFirePuzzle, QuickFireState>('daily_quiz'),
  /** `content.questions`: the bank's questions now. */
  ...issuesCall<QuickFirePuzzle>('daily_quiz'),
}

export interface ThisOrThatPuzzle {
  question: string | null
  types: { key: string; emoji: string; name: string }[]
  pairs: { left: Rec; right: Rec }[]
  [key: string]: unknown
}
export interface ThisOrThatState {
  at: number
  phase: 'choose' | 'quiz' | 'reveal' | 'done'
  shown_ms: number
  quiz_ms: number | null
  revealed_ms: number | null
  answers: Rec[]
  finished: boolean
}
export const thisOrThat = {
  make: (seed: number, content: Rec, settings: { choose_s?: number; quiz_on?: boolean; quiz_s?: number; show_explanation?: boolean; no_same_type?: boolean } = {}) =>
    call<ThisOrThatPuzzle>('this_or_that.make', { seed, settings, content }),
  /** `{type: 'pick', side}`, `{type: 'answer', answer}` (null: time ran out), `{type: 'next'}`. */
  ...quizCalls<ThisOrThatPuzzle, ThisOrThatState, { type: 'pick'; side: 0 | 1 | null } | { type: 'answer'; answer: boolean | null } | { type: 'next' }>('this_or_that'),
  /** `content: {cards, types}`: the bank now. */
  ...issuesCall<ThisOrThatPuzzle>('this_or_that'),
}

export interface HigherLowerPuzzle {
  pairs: { cat: string; a: [string, number]; b: [string, number] }[]
  categories: Record<string, Rec>
  lives: number
  time_per: number
  show_numbers: boolean
}
export interface HigherLowerState {
  at: number
  shown_ms: number
  lives: number
  answers: { index: number; up: boolean | null; result: 'right' | 'wrong' | 'timeout'; ms: number }[]
  finished: boolean
}
export const higherLower = {
  /** `content`: the themes and their things `{categories, items}` (the engine makes the pairs from the seed), or a day `{categories, pairs}`. */
  make: (seed: number, content: Rec, settings: { category?: string; rounds?: number; lives?: number; time_per?: number; show_numbers?: boolean; closeness?: 'easy' | 'mixed' | 'hard' } = {}) =>
    call<HigherLowerPuzzle>('higher_lower.make', { seed, settings, content }),
  ...quizCalls<HigherLowerPuzzle, HigherLowerState, { index: number; up: boolean | null }>('higher_lower'),
}

export interface GlobleCountry {
  name: string
  capital: string
  lat: number
  lon: number
  continent: string
  mena: boolean
  familiar: boolean
  aka: string[]
}
export interface GloblePuzzle {
  region: string
  targets: string[]
  countries: GlobleCountry[]
  max_guesses: number
  time_limit_s: number
  [key: string]: unknown
}
export interface GlobleState {
  round: number
  guesses: string[]
  over_ms: number | null
  rounds: { name: string; guesses: number; found: boolean }[]
  finished: boolean
}
export const globle = {
  /** `content`: the world's countries `{countries}` (the engine picks the mystery ones from the seed), or a day `{region, targets, countries}`. */
  make: (seed: number, content: Rec, settings: { region?: string; familiar_only?: boolean; rounds?: number; max_guesses?: number; arrow?: boolean; distance?: boolean; hint_after?: number; hint_type?: 'continent' | 'letter' | 'both'; time_limit_s?: number } = {}) =>
    call<GloblePuzzle>('globle.make', { seed, settings, content }),
  /** `{round, guess}`, `{round, give_up: true}`, `{type: 'next'}` (the answer's reading is `pause_ms`). */
  ...quizCalls<GloblePuzzle, GlobleState, { round: number; guess: string } | { round: number; give_up: true } | { type: 'next' }>('globle'),
  /** How much of the answer on screen's reading has gone by at `elapsedMs`. */
  waits: (puzzle: GloblePuzzle, state: GlobleState, elapsedMs: number) =>
    call<{ waiting_ms: number; played_ms: number }>('globle.waits', { puzzle, state, elapsed_ms: elapsedMs }),
  ...issuesCall<GloblePuzzle>('globle'),
}

export interface SpotDifferencePuzzle {
  size: number
  top: { e: string; rot: number; flip: boolean }[]
  bottom: { e: string; rot: number; flip: boolean }[]
  diffs: { at: number; kind: 'swap' | 'missing' | 'rotate' | 'recolour' }[]
  time_limit_s: number
}
export interface SpotDifferenceState {
  found: number[]
  wrong: number
  at_ms: number[]
  end_ms: number | null
  finished: boolean
  end: 'all' | 'time' | null
}
export const spotDifference = {
  /** No `content` needed: the grids are made from the seed (or give a day's `{size, top, bottom, diffs}`). */
  make: (seed: number, settings: { time_limit_s?: number; size?: number; diffs?: number; missing?: boolean; rotated?: boolean; recoloured?: boolean; hard?: boolean } = {}, content: Rec | null = null) =>
    call<SpotDifferencePuzzle>('spot_difference.make', { seed, settings, content }),
  ...quizCalls<SpotDifferencePuzzle, SpotDifferenceState, { tap: number }>('spot_difference'),
  ...timingCall<SpotDifferencePuzzle, SpotDifferenceState>('spot_difference'),
  ...issuesCall<SpotDifferencePuzzle>('spot_difference'),
}

export interface GroupsPuzzle {
  groups: { name: string; level: number; words: string[]; tiles: number[]; fact: string | null; kind: string | null }[]
  tiles: string[]
  red_herrings: { word: string; looks_like: number }[]
  [key: string]: unknown
}
export interface GroupsState {
  found: number[]
  guesses: number[][]
  mistakes: number
  done_ms: number | null
  finished: boolean
  hints: { key: string; hint: Rec }[]
}
export const groups = {
  /** `content`: the day as La Promo builds it (without `tiles` the engine shuffles the words by the seed). */
  make: (seed: number, content: Rec, settings: { mistakes_allowed?: number; one_away?: boolean; repeat_free?: boolean; level_colours?: boolean; show_facts?: boolean } = {}) =>
    call<GroupsPuzzle>('groups.make', { seed, settings, content }),
  /** `{tiles: [four tiles]}`. */
  ...quizCalls<GroupsPuzzle, GroupsState, { tiles: number[] }>('groups'),
  /** `topic`, `word` and `herring`, once each; `word` and `herring` take `selected`, the tiles picked. */
  ...hintCalls<GroupsPuzzle, GroupsState>('groups'),
  /** `content.puzzle`: the bank's puzzle now (null: gone). */
  ...issuesCall<GroupsPuzzle>('groups'),
}

export interface GuessMajorPuzzle {
  mystery: Rec
  majors: Rec[]
  tries: number
  clues: { key: string; orange: boolean; close_within: number }[]
  [key: string]: unknown
}
export interface GuessMajorState {
  guesses: string[]
  found: boolean
  found_ms: number | null
  finished: boolean
  hints: { key: string; hint: Rec }[]
}
export const guessMajor = {
  /** `content`: the day as La Promo builds it, `{mystery, majors, rule, theme, ready, fits, picked}`. */
  make: (seed: number, content: Rec, settings: Rec = {}) => call<GuessMajorPuzzle>('guess_major.make', { seed, settings, content }),
  /** `{guess: name or slug}`. */
  ...quizCalls<GuessMajorPuzzle, GuessMajorState, { guess: string }>('guess_major'),
  /** `day`, `famous`, `job` and `letter`, once each (`try` says which try is being played). */
  ...hintCalls<GuessMajorPuzzle, GuessMajorState>('guess_major'),
  /** `content.majors`: the bank's majors now. */
  ...issuesCall<GuessMajorPuzzle>('guess_major'),
}

export interface MysteryWordPuzzle {
  word: string
  length: number
  max_tries: number
  valid: string[]
  extra: string[]
  [key: string]: unknown
}
export interface MysteryWordState {
  guesses: string[]
  marks: ('right' | 'wrong_spot' | 'absent')[][]
  solved: boolean
  finished: boolean
  found_ms: number | null
  hints: { key: string; hint: Rec }[]
}
export const wordOfTheDay = {
  /** `content`: the day as La Promo builds it plus `valid`, the dictionary of that length, and `extra`, the bank's words (both are kept in the puzzle). */
  make: (seed: number, content: Rec, settings: { keep_green?: boolean; show_yellow?: boolean } = {}) =>
    call<MysteryWordPuzzle>('word_of_the_day.make', { seed, settings, content }),
  /** `{guess}`. */
  ...quizCalls<MysteryWordPuzzle, MysteryWordState, { guess: string }>('word_of_the_day'),
  /** `topic`, `emoji`, `riddle`, `place_letter`, `clear_keyboard`, in order. */
  ...hintCalls<MysteryWordPuzzle, MysteryWordState>('word_of_the_day'),
  /** `content: {words, used}`: the bank now and the words other days play within the year (their day as text). */
  ...issuesCall<MysteryWordPuzzle>('word_of_the_day'),
}

// ---------------------------------------------------------------- La Promo's own games (CONTRACT.md), by La Promo's key
// Each has the contract's calls under La Promo's key (`crowns` is Mossgrid's `seeds`, `pixel_art` its `nonogram`, `sun_moon` its
// `half_half`, `beirut_traffic` its `unjam`); Mossgrid's own calls stay in the objects above. Where a settings object is left
// out a game takes La Promo's defaults. `Rec` answers are La Promo's own views, answers and facts, as STATUS.md lists them.

/** A logic puzzle's tap log: `{t_ms, cell, value}` (Waterworks: `{t_ms, cell}`). */
export interface Tap {
  t_ms: number
  cell: number
  value?: number
}

function submitCalls<Puzzle, State>(game: string) {
  return {
    start: (puzzle: Puzzle) => call<State>(`${game}.start`, { puzzle }),
    view: (puzzle: Puzzle, state: State) => call<Rec>(`${game}.view`, { puzzle, state }),
    /** The answers handed in, marked (`valid`, `solved`, the facts the score reads). With a tap log (`taps`, `since_ms` the time since the start on the server's clock; `state`: the hints and the logs read before) it is read as La Promo's `take_moves` and `check_moves` read it, and the answer carries the `state` after it. */
    check: (puzzle: Puzzle, answers: unknown, extra: { taps?: Tap[]; since_ms?: number; state?: State } = {}) =>
      call<Rec & { solved: boolean; state?: State }>(`${game}.check`, { puzzle, answers, ...extra }),
    result: (puzzle: Puzzle, state: State) => call<Rec>(`${game}.result`, { puzzle, state }),
    reveal: (puzzle: Puzzle, state: State) => call<Rec | null>(`${game}.reveal`, { puzzle, state }),
  }
}

function solveCall<Puzzle>(game: string) {
  return { solve: (puzzle: Puzzle) => call<Rec>(`${game}.solve`, { puzzle }) }
}

export interface TubeSortPuzzle {
  levels: { colors: number; fast_s: number; tubes: number[][]; solution: [number, number][] }[]
}
export interface TubeSortState {
  level: number
  since_ms: number
  done: { level: number; ms: number }[]
  finished: boolean
}

export interface LightUpPuzzle {
  size: number
  cells: number[]
  solution: number[]
  fallback: boolean
}
export interface AnswersState {
  answers: unknown
  hints?: { key: string; hint: Rec; at_ms?: number }[]
  [key: string]: unknown
}

export interface TrailPuzzle {
  size: number
  numbers: number[]
  walls: [number, number][]
  fast_s: number
  solution: number[]
  unique: boolean
}

export interface SafeSweepPuzzle {
  rows: number
  cols: number
  asked: number
  mines: number[]
  start: number
  time_limit_s: number
  lives: number
  chording: boolean
}
export interface SafeSweepState {
  opened: number[]
  booms: number[]
  finished: boolean
  won: boolean
  won_ms?: number
}

export interface MiniGolfPuzzle {
  hole: Rec
  par: number
  max_shots: number
  ace: { angle: number; power: number }
}
export interface MiniGolfState {
  ball: { x: number; y: number }
  shots: Rec[]
  sunk: boolean
  finished: boolean
}

export interface CageMathsPuzzle {
  size: number
  cages: { cells: number[]; op: string; target: number }[]
  solution: number[]
  unique: boolean
}

export interface CodeBreakerPuzzle {
  secret: number[]
  length: number
  symbols: number
  repeats: boolean
  max_guesses: number
  time_limit_s: number
}
export interface CodeBreakerState {
  guesses: number[][]
  clues: [number, number][]
  finished: boolean
  won: boolean
  won_ms?: number
}

export interface Make24Puzzle {
  target: number
  promo_year: number | null
  puzzles: { numbers: number[]; difficulty: string; ways: number; answer: string; last: number | null }[]
  ops: string[]
  fractions: boolean
  skips_max: number
}
export interface Make24State {
  position: number
  shown_ms: number
  done: { position: number; outcome: 'solved' | 'skipped' | 'shown'; ms: number }[]
  skips: number
  wrong: number
  finished: boolean
  hints: { key: string; hint: Rec }[]
}

export interface PipePairsPuzzle {
  boards: { size: number; fast_s: number; dots: [number, number][]; solution: number[][] }[]
}
export interface PipePairsState {
  board: number
  since_ms: number
  done: { board: number; ms: number }[]
  finished: boolean
}

export interface Sprint2048Puzzle {
  /** As text: a 64-bit number loses digits in a browser. */
  seed: string
  size: number
  moves: number
  target: number
  undos: number
  four_pct: number
  board: number[]
  par: { score: number; bot: number; max: number }
  time_limit_s: number
}
export interface Sprint2048State {
  board: number[]
  spawns: number
  score: number
  used: number
  undos_left: number
  history: Rec[]
  finished: boolean
  end: 'moves' | 'stuck' | 'time' | 'stopped' | null
}

export interface WaterworksPuzzle {
  size: number
  fast_s: number
  tiles: number[]
  built: number[]
  route: number[]
}
export interface WaterworksState {
  turns: number[]
  bad_log?: 'no_log' | 'clock'
  hints: { key: string; hint: Rec }[]
}

export interface BeirutTrafficPuzzle {
  size: number
  exit_row: number
  /** `[across (1) or down (0), length, row or column]`. */
  vehicles: [number, number, number][]
  start: number[]
  walls: number[]
  optimal: number
  /** The way out as a log, in strings of 100 characters. */
  solution: string[]
  fallback: boolean
  undo: boolean
  show_optimal: boolean
  difficulty: string
}

export interface PixelArtPuzzle {
  size: number
  rows: number[][]
  cols: number[][]
  name: string | null
  picture: number[][]
  colours: (string | null)[][] | null
  show_mistakes: boolean
  lives: number
  auto_cross: boolean
}
export interface PixelArtState {
  cells: number[][]
  mistakes: number
  finished: boolean
  solved?: boolean
  ended_ms?: number
}

export interface CrownsPuzzle {
  size: number
  regions: number[]
  given: number[]
  shape: string
  fast_s: number
  auto_mark: 'off' | 'on' | 'choice'
  solution: number[]
  unique: boolean
  clash_cap: number
}
export interface CrownsState extends AnswersState {
  clashes: number
  auto_used: boolean
  bad_log?: 'no_log' | 'clock' | 'board'
}

export interface SunMoonPuzzle {
  size: number
  givens: (0 | 1 | null)[]
  signs: [number, number, '=' | 'x'][]
  fast_s: number
  solution: number[]
  extra_given: number
  signs_short: number
  theme: Rec
  break_cap: number
}
export interface SunMoonState extends AnswersState {
  board?: (0 | 1 | null)[]
  breaks: number
  bad_log?: 'no_log' | 'clock' | 'board'
}

export interface BrickJamPuzzle {
  rows: number
  cols: number
  gates: { side: number; at: number; span: number; color: number; opens: number }[]
  ice: { row: number; col: number; h: number; w: number; melts: number }[]
  bricks: { row: number; col: number; h: number; w: number; color: number; under: number; axis: number }[]
  layers: number
  solution: [number, number, number][]
  moves: number
  fallback: boolean
  time_limit_s: number
}
export interface BrickJamState {
  at: number[]
  layers: number[]
  moves: number
  solved: boolean
  finished: boolean
}

export interface ArrowEscapePuzzle {
  size: number
  /** Each cell: 0 up, 1 right, 2 down, 3 left, -1 none. */
  arrows: number[]
  count: number
  free: number
  most: number
  order: number[]
  fallback: boolean
  time_limit_s: number
}
export interface ArrowEscapeState {
  arrows: number[]
  mistakes: number
  solved: boolean
  finished: boolean
}

export interface LightTogglePuzzle {
  size: number
  lights: number[]
  par: number
  solution: number[]
  fallback: boolean
  time_limit_s: number
}
export interface LightToggleState {
  lights: number[]
  taps: number
  trail: number[]
  solved: boolean
  finished: boolean
}

export interface MirrorsPuzzle {
  size: number
  laser: number
  /** 0 up, 1 right, 2 down, 3 left. */
  dir: number
  walls: number[]
  targets: number[]
  mirrors: number[]
  /** A tilt for each mirror: 0 "/", 1 "\". */
  start: number[]
  solution: number[]
  path: number[]
  turns: number
  time_limit_s: number
}
export interface MirrorsState {
  tilts: number[]
  taps: number
  solved: boolean
  finished: boolean
}

export interface ShapeFitPuzzle {
  rows: number
  cols: number
  shape: number[]
  pieces: [number, number][][]
  solution: FitSpot[]
  time_limit_s: number
}
export interface ShapeFitState {
  placed: (FitSpot | null)[]
  solved: boolean
  finished: boolean
}

export const lapromo = {
  tubeSort: {
    make: (seed: number, settings: { levels?: { colors: number; fast_s: number }[] } = {}) =>
      call<TubeSortPuzzle>('tube_sort.make', { seed, settings }),
    /** `{level, pours: [[from, to], …]}`: the level on screen sorted by these pours. */
    ...quizCalls<TubeSortPuzzle, TubeSortState, { level: number; pours: [number, number][] }>('tube_sort'),
    /** Each level solved from its tubes by the solver. */
    ...solveCall<TubeSortPuzzle>('tube_sort'),
  },
  lightUp: {
    make: (seed: number, settings: { size?: number; density_pct?: number; numbered_pct?: number; symmetric?: boolean } = {}) =>
      call<LightUpPuzzle>('light_up.make', { seed, settings }),
    /** `answers`: the cells holding a bulb. */
    ...submitCalls<LightUpPuzzle, AnswersState>('light_up'),
    ...solveCall<LightUpPuzzle>('light_up'),
    ...timingCall<LightUpPuzzle, AnswersState>('light_up'),
    ...issuesCall<LightUpPuzzle>('light_up'),
  },
  trail: {
    /** `settings`: a weekday's row `{size, nums, walls, fast_s}`. */
    make: (seed: number, settings: { size?: number; nums?: number; walls?: number; fast_s?: number } = {}) =>
      call<TrailPuzzle>('trail.make', { seed, settings }),
    /** `answers`: the line, a cell after another. */
    ...submitCalls<TrailPuzzle, AnswersState>('trail'),
    /** `next_step`, `show_turn`, `check_line`, asked with `{answer: the line so far}`. */
    ...hintCalls<TrailPuzzle, AnswersState>('trail'),
    ...solveCall<TrailPuzzle>('trail'),
    ...timingCall<TrailPuzzle, AnswersState>('trail'),
    ...issuesCall<TrailPuzzle>('trail'),
  },
  safeSweep: {
    make: (seed: number, settings: { rows?: number; cols?: number; mines?: number; lives?: number; chording?: boolean; time_limit_s?: number } = {}) =>
      call<SafeSweepPuzzle>('safe_sweep.make', { seed, settings }),
    /** `{open: cell}` or `{chord: cell, flags: [cells]}`. */
    ...quizCalls<SafeSweepPuzzle, SafeSweepState, { open: number } | { chord: number; flags: number[] }>('safe_sweep'),
    ...issuesCall<SafeSweepPuzzle>('safe_sweep'),
  },
  miniGolf: {
    /** A `settings` object is what tells this call from Mossgrid's `mini_golf.make {seed, many}`. */
    make: (seed: number, settings: { par?: number; max_shots?: number; obstacles?: 'few' | 'many' } = {}) =>
      call<MiniGolfPuzzle>('mini_golf.make', { seed, settings }),
    /** A shot `{angle: degrees, power: 0 to 1}`; the ball's rolling time is `pause_ms`. */
    ...quizCalls<MiniGolfPuzzle, MiniGolfState, { angle: number; power: number }>('mini_golf'),
    ...solveCall<MiniGolfPuzzle>('mini_golf'),
  },
  cageMaths: {
    make: (seed: number, settings: { size?: number; ops?: 'add' | 'addsub' | 'all'; max_cage?: number } = {}) =>
      call<CageMathsPuzzle>('cage_maths.make', { seed, settings }),
    /** `answers`: the grid, a number a cell (0 empty); the hint-filled cells come in `state`. */
    ...submitCalls<CageMathsPuzzle, AnswersState>('cage_maths'),
    /** `fill_cell`, asked with `{answer, cell?}`, again and again. */
    ...hintCalls<CageMathsPuzzle, AnswersState>('cage_maths'),
    ...solveCall<CageMathsPuzzle>('cage_maths'),
    ...timingCall<CageMathsPuzzle, AnswersState>('cage_maths'),
    ...issuesCall<CageMathsPuzzle>('cage_maths'),
  },
  codeBreaker: {
    make: (seed: number, settings: { length?: number; symbols?: number; repeats?: boolean; max_guesses?: number; time_limit_s?: number } = {}) =>
      call<CodeBreakerPuzzle>('code_breaker.make', { seed, settings }),
    /** `{guess: [symbol, …]}`. */
    ...quizCalls<CodeBreakerPuzzle, CodeBreakerState, { guess: number[] }>('code_breaker'),
    /** No hints: `try` says the try being played. */
    hints: (puzzle: CodeBreakerPuzzle, state: CodeBreakerState) => call<HintsNow>('code_breaker.hints', { puzzle, state }),
  },
  make24: {
    make: (seed: number, settings: Rec = {}) => call<Make24Puzzle>('make_24.make', { seed, settings }),
    /** `{type: 'answer', expression}`, `{type: 'skip'}` or `{type: 'next'}` (after "Show answer"). A refused answer still counts: its `error.state` is the state to keep. */
    ...quizCalls<Make24Puzzle, Make24State, { type: 'answer'; expression: string } | { type: 'skip' | 'next' }>('make_24'),
    /** `first_step`, `last_number`, `show_answer`. */
    ...hintCalls<Make24Puzzle, Make24State>('make_24'),
    ...solveCall<Make24Puzzle>('make_24'),
    /** `content: {set_size, ramp}`: what the day asked for. */
    ...issuesCall<Make24Puzzle>('make_24'),
  },
  pipePairs: {
    make: (seed: number, settings: { boards?: { size: number; fast_s: number }[] } = {}) =>
      call<PipePairsPuzzle>('pipe_pairs.make', { seed, settings }),
    /** `{board, paths: [[cell, …], …]}`: a pipe a pair, in the pairs' order. */
    ...quizCalls<PipePairsPuzzle, PipePairsState, { board: number; paths: number[][] }>('pipe_pairs'),
  },
  sprint2048: {
    /** The same seed makes the very game La Promo's Python makes (the new tiles are drawn as Python draws them). */
    make: (seed: number, settings: Rec = {}) => call<Sprint2048Puzzle>('sprint_2048.make', { seed, settings }),
    /** `{dir}`, `{type: 'undo'}` or `{type: 'stop'}`. */
    ...quizCalls<Sprint2048Puzzle, Sprint2048State, { dir: 'up' | 'down' | 'left' | 'right' } | { type: 'undo' | 'stop' }>('sprint_2048'),
  },
  waterworks: {
    /** `settings`: a weekday's row `{size, fast_s}`. */
    make: (seed: number, settings: { size?: number; fast_s?: number } = {}) =>
      call<WaterworksPuzzle>('waterworks.make', { seed, settings }),
    /** The board is the tap log's (`taps`, each `{t_ms, cell}`): `answers` are not read. */
    ...submitCalls<WaterworksPuzzle, WaterworksState>('waterworks'),
    /** `turn_tile`, asked with `{answer: each tile's turns}`, again and again. */
    ...hintCalls<WaterworksPuzzle, WaterworksState>('waterworks'),
    ...solveCall<WaterworksPuzzle>('waterworks'),
    ...timingCall<WaterworksPuzzle, WaterworksState>('waterworks'),
  },
  beirutTraffic: {
    make: (seed: number, settings: Rec = {}) => call<BeirutTrafficPuzzle>('beirut_traffic.make', { seed, settings }),
    /** `answers`: the log (a list of strings: a vehicle's letter and where to; `-` undo, `*` reset); `state: {log, carried}` are the logs read before. */
    ...submitCalls<BeirutTrafficPuzzle, { log: string; carried: number }>('beirut_traffic'),
    ...solveCall<BeirutTrafficPuzzle>('beirut_traffic'),
    ...timingCall<BeirutTrafficPuzzle, { log: string; carried: number }>('beirut_traffic'),
    ...issuesCall<BeirutTrafficPuzzle>('beirut_traffic'),
  },
  pixelArt: {
    /** `content` (for `source: 'icons'`): `{icons: {"5": [{name, rows}], …}, palette, avoid}`. */
    make: (seed: number, settings: Rec = {}, content?: Rec) => call<PixelArtPuzzle>('pixel_art.make', { seed, settings, content }),
    /** `{from, to, cells: [[row, col], …]}` (0 empty, 1 filled, 2 ✕) or `{type: 'give_up'}`. */
    ...quizCalls<PixelArtPuzzle, PixelArtState, { from: number; to: number; cells: [number, number][] } | { type: 'give_up' }>('pixel_art'),
    ...solveCall<PixelArtPuzzle>('pixel_art'),
    ...timingCall<PixelArtPuzzle, PixelArtState>('pixel_art'),
  },
  crowns: {
    /** `settings`: a weekday's row `{size, shape, given, fast_s}`, `auto_mark` and the clash costs. */
    make: (seed: number, settings: Rec = {}) => call<CrownsPuzzle>('crowns.make', { seed, settings }),
    /** `answers`: the cedars; `taps`: `{t_ms, cell, value}` (0 empty, 1 ✕, 2 cedar; the cell after the board's last is the auto-mark switch). */
    ...submitCalls<CrownsPuzzle, CrownsState>('crowns'),
    /** `plant_cedar`, `check_cedars`, `show_colour`, asked with `{answer: the cedars}`. */
    ...hintCalls<CrownsPuzzle, CrownsState>('crowns'),
    ...solveCall<CrownsPuzzle>('crowns'),
    ...timingCall<CrownsPuzzle, CrownsState>('crowns'),
    ...issuesCall<CrownsPuzzle>('crowns'),
  },
  sunMoon: {
    /** `settings`: a weekday's row `{size, given, eq, x, fast_s}` and the break costs; `content: {theme}` is the day's theme. */
    make: (seed: number, settings: Rec = {}, content?: { theme: Rec }) => call<SunMoonPuzzle>('sun_moon.make', { seed, settings, content }),
    /** `answers`: the board (0, 1 or null a cell); `taps`: `{t_ms, cell, value}` (-1 empties a cell). */
    ...submitCalls<SunMoonPuzzle, SunMoonState>('sun_moon'),
    /** `fill_cell`, `show_mistake`, `next_step`, asked with `{answer: the board}`. */
    ...hintCalls<SunMoonPuzzle, SunMoonState>('sun_moon'),
    ...solveCall<SunMoonPuzzle>('sun_moon'),
    ...timingCall<SunMoonPuzzle, SunMoonState>('sun_moon'),
    /** `content: {default_theme_id, theme}`: the default theme's key and the theme the day would take now. */
    ...issuesCall<SunMoonPuzzle>('sun_moon'),
  },
  brickJam: {
    make: (seed: number, settings: Rec = {}) => call<BrickJamPuzzle>('brick_jam.make', { seed, settings }),
    /** `{brick, to: place}` or `{brick, out: place}`. */
    ...quizCalls<BrickJamPuzzle, BrickJamState, { brick: number; to: number } | { brick: number; out: number }>('brick_jam'),
    ...solveCall<BrickJamPuzzle>('brick_jam'),
    ...timingCall<BrickJamPuzzle, BrickJamState>('brick_jam'),
    ...issuesCall<BrickJamPuzzle>('brick_jam'),
  },
  arrowEscape: {
    make: (seed: number, settings: { size?: number; fill?: number; max_free_start?: number; time_limit_s?: number } = {}) =>
      call<ArrowEscapePuzzle>('arrow_escape.make', { seed, settings }),
    /** `{tap: cell}`. */
    ...quizCalls<ArrowEscapePuzzle, ArrowEscapeState, { tap: number }>('arrow_escape'),
    ...solveCall<ArrowEscapePuzzle>('arrow_escape'),
    ...timingCall<ArrowEscapePuzzle, ArrowEscapeState>('arrow_escape'),
    ...issuesCall<ArrowEscapePuzzle>('arrow_escape'),
  },
  lightToggle: {
    make: (seed: number, settings: { size?: number; taps?: number; time_limit_s?: number } = {}) =>
      call<LightTogglePuzzle>('light_toggle.make', { seed, settings }),
    /** `{tap: cell}`, `{type: 'undo'}` or `{type: 'restart'}`. */
    ...quizCalls<LightTogglePuzzle, LightToggleState, { tap: number } | { type: 'undo' | 'restart' }>('light_toggle'),
    ...solveCall<LightTogglePuzzle>('light_toggle'),
    ...issuesCall<LightTogglePuzzle>('light_toggle'),
  },
  mirrors: {
    make: (seed: number, settings: Rec = {}) => call<MirrorsPuzzle>('mirrors.make', { seed, settings }),
    /** `{turn: cell}`: turns the mirror on that cell. */
    ...quizCalls<MirrorsPuzzle, MirrorsState, { turn: number }>('mirrors'),
    ...timingCall<MirrorsPuzzle, MirrorsState>('mirrors'),
    ...issuesCall<MirrorsPuzzle>('mirrors'),
  },
  shapeFit: {
    make: (seed: number, settings: { pieces?: number; time_limit_s?: number } = {}) =>
      call<ShapeFitPuzzle>('shape_fit.make', { seed, settings }),
    /** `{place: piece, turns, at}` or `{lift: piece}`; a piece that doesn't fit is refused (`no_fit`). */
    ...quizCalls<ShapeFitPuzzle, ShapeFitState, { place: number; turns: number; at: number } | { lift: number }>('shape_fit'),
    ...timingCall<ShapeFitPuzzle, ShapeFitState>('shape_fit'),
  },
  loneTile: loneTileRules,
  triples: triplesRules,
  missingPiece: missingPieceRules,
  whatComesNext: whatComesNextRules,
  equation: equationRules,
  trace: traceRules,
}

/** A cup's place on the table (0.01 mm: x across from the middle, y along from the thrower's end). */
export type CupPongCup = [number, number]
/** A match of Cup Pong: the cups left at each side's end (the other side throws at them), whose turn and the throws left. */
export interface CupPongState {
  cups: [CupPongCup[], CupPongCup[]]
  /** `last`: the one who threw first has cleared the cups and the other has his last turn; `overtime`: one throw each. */
  phase: 'play' | 'last' | 'overtime'
  turn: 0 | 1
  left: number
  sunk: number
  first: 0 | 1
  round: number
  closed: [boolean, boolean]
  ot_first_in: boolean
  coin: 0 | 1
  winner: 0 | 1 | null
}
/** A throw: the sideways slope of its direction (-400 to 400, per mille of forward) and its strength (0 to 1000). */
export interface CupPongMove {
  aim: number
  power: number
  /** How steeply the ball leaves the hand: 15 (flat, to bounce off the table) to 65 degrees (a high lob). */
  loft: number
}
/** What a throw did, in order: the ball's places (x, y, z in 0.01 mm) every `step_ms`, knocks at a place, a cup it dropped into, the three cups closing up, the turn again, the end. */
export type CupPongEvent =
  | { kind: 'fly'; points: [number, number, number][]; step_ms: number }
  | { kind: 'knock'; at: number; on: 'table' | 'rim' | 'wall' | 'cup'; power: number }
  | { kind: 'sink'; cup: number }
  | { kind: 'close'; side: 0 | 1; cups: CupPongCup[] }
  | { kind: 'back' }
  | { kind: 'win'; side: 0 | 1 }
export interface CupPongView {
  /** Who throws; null when it is over. */
  turn: 0 | 1 | null
  left: number
  winner: 0 | 1 | null
  cups: [number, number]
}

export const cupPong = {
  /** `first` throws first. */
  start: (seed: number, first: 0 | 1) => call<CupPongState>('cup_pong.start', { seed, first }),
  view: (state: CupPongState) => call<CupPongView>('cup_pong.view', { state }),
  /** The match after `player`'s throw and the film of it; a throw that isn't allowed throws an error. */
  play: (state: CupPongState, player: 0 | 1, move: CupPongMove) => call<{ state: CupPongState; events: CupPongEvent[] }>('cup_pong.play', { state, player, move }),
}

/** What a player picks in secret (millimetres in the goal, 0 at the middle of the line and the grass): the shooter a place (x -4500 to 4500, y 0 to 3000) and a strength (0 to 1000), the keeper where his hands go (x within the posts, y up to the bar, `power` 0). */
export interface PenaltiesChoice {
  x: number
  y: number
  power: number
}
/** A shootout: five kicks each, then sudden death. A kick is four moves in order (shooter's hash, keeper's hash, shooter's choice, keeper's choice). `record` is each side's kicks, true for a goal. */
export interface PenaltiesState {
  seed: number
  first: 0 | 1
  kick: number
  record: [boolean[], boolean[]]
  hashes: [string | null, string | null]
  shown: [PenaltiesChoice | null, PenaltiesChoice | null]
  winner: 0 | 1 | null
}
export type PenaltiesMove = { commit: { hash: string } } | { reveal: { choice: PenaltiesChoice; salt: string } }
export type PenaltiesResult = 'goal' | 'saved' | 'post' | 'post_in' | 'wide' | 'over'
/** A kick's film: the ball's places (x across, depth from the spot, height) every `step_ms`, the keeper's hands from where they wait to where they got to in `ms`, how it ended and where the ball came to rest, the score, the end. */
export type PenaltiesEvent =
  | { kind: 'shot'; shooter: 0 | 1; ball: [number, number, number][]; step_ms: number }
  | { kind: 'dive'; keeper: 0 | 1; from: [number, number]; to: [number, number]; ms: number }
  | { kind: 'ended'; result: PenaltiesResult; at: [number, number]; rest: [number, number, number] }
  | { kind: 'score'; goals: [number, number] }
  | { kind: 'win'; side: 0 | 1 }
export interface PenaltiesView {
  /** Who moves next; null when it is over. */
  turn: 0 | 1 | null
  /** What that move is: `hash` (the hash of a choice and a salt) or `choice` (the choice itself, shown). */
  asks: 'hash' | 'choice'
  shooter: 0 | 1
  keeper: 0 | 1
  kick: number
  goals: [number, number]
  /** The kicks each side has taken. */
  taken: [number, number]
  sudden_death: boolean
  winner: 0 | 1 | null
}

export const penalties = {
  start: (seed: number, first: 0 | 1) => call<PenaltiesState>('penalties.start', { seed, first }),
  view: (state: PenaltiesState) => call<PenaltiesView>('penalties.view', { state }),
  /** The hash to send first for a choice and a salt (1 to 64 letters and digits). */
  commit: (choice: PenaltiesChoice, salt: string) => call<string>('penalties.commit', { choice, salt }),
  /** How far a shot of this strength may miss its place, across and up (mm): the harder, the wilder. */
  spread: (power: number) => call<[number, number]>('penalties.spread', { power }),
  /** The match after `player`'s move (and the film when it finished a kick); an out of order move, or a choice that isn't the one sent first, throws an error. */
  play: (state: PenaltiesState, player: 0 | 1, move: PenaltiesMove) => call<{ state: PenaltiesState; events: PenaltiesEvent[] }>('penalties.play', { state, player, move }),
}
