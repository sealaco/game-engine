/**
 * The arcade games (src/arcade.rs), typed for the apps: Tower Stack, Knife Throw, Time's Up, Snake,
 * Brick Breaker and Zig Zag. A screen plays one live: `open` it, then `step` every frame (`null`, the
 * clock moving on) and at each input (its number), keeping each input with its time in a log that
 * the server replays with `check`; the game's puzzle and state stay in the engine, so a frame sends
 * only the clock and the input. `start` and `move` do the same with the state sent each time. Every call is synchronous: JSON in, JSON out, through
 * `arcade-call` (the native engine on a phone, real WebAssembly on the web, which loads first: `engineReady`).
 */
import { callJson } from './arcade-call'

export { engineReady } from './arcade-call'

function call<T>(fn: string, args: object = {}): T {
  const answer = JSON.parse(callJson(JSON.stringify({ fn, args })))
  if ('error' in answer) throw new Error(`game-engine ${fn}: ${answer.error}`)
  return answer.ok as T
}

/** The rules move once a tick. */
export const TICK_MS = 5
/** The clock's first ms: "get ready", nothing moves. */
export const READY_MS = 1000

/** One input of the log, as La Promo's tap log: `cell` 0 an input (`value` its number), 1 the end. */
export interface Tap {
  t_ms: number
  cell: 0 | 1
  value: number
}

/** A game's state: the ticks run, why it ended (null while it runs) and the game's own. */
export interface Run<G> {
  tick: number
  ended: string | null
  game: G
}

export type Moved<G> =
  | { state: Run<G>; answer: Record<string, never>; finished: boolean; pause_ms: number }
  | { error: { code: string; message: string } }

/** What the replay of a log gives: the facts to score, the state, and what was wrong with the log. */
export interface Checked<G, F> {
  state: Run<G>
  result: F & { ended: string | null; ms: number }
  bad_log: 'clock' | 'no_log' | null
}

/** A game played live: its puzzle and state stay in the engine between frames. */
export interface Live<G> {
  /** The state at the clock's 0. */
  first: Run<G>
  /** The game run on to `elapsedMs` (the game's clock), then the input `move` (null: none). */
  step: (move: number | null, elapsedMs: number) => { state: Run<G>; finished: boolean }
  /** Done with it (the engine keeps 16 at most, dropping the oldest). */
  close: () => void
}

/** One arcade game's calls. */
export interface Arcade<P, G, F> {
  open: (puzzle: P) => Live<G>
  make: (seed: number, settings?: object) => P
  start: (puzzle: P) => Run<G>
  /** The game run on to `elapsedMs` (the game's clock), then the input `move` (null: none). */
  move: (puzzle: P, state: Run<G>, move: number | null, elapsedMs: number) => Moved<G>
  check: (puzzle: P, taps: readonly Tap[], sinceMs?: number) => Checked<G, F>
  result: (puzzle: P, state: Run<G>) => F & { ended: string | null; ms: number }
  /** A computer's play of the day. */
  solve: (puzzle: P) => { taps: Tap[]; result: F & { ended: string | null; ms: number } }
}

function arcade<P, G, F>(key: string): Arcade<P, G, F> {
  return {
    open: (puzzle) => {
      const { live, state } = call<{ live: number; state: Run<G> }>(`${key}.open`, { puzzle })
      return {
        first: state,
        step: (move, elapsedMs) =>
          call('arcade.step', { live, move, elapsed_ms: Math.max(0, Math.round(elapsedMs)) }),
        close: () => {
          call('arcade.close', { live })
        },
      }
    },
    make: (seed, settings = {}) => call(`${key}.make`, { seed, settings }),
    start: (puzzle) => call(`${key}.start`, { puzzle }),
    move: (puzzle, state, move, elapsedMs) =>
      call(`${key}.move`, { puzzle, state, move, elapsed_ms: Math.max(0, Math.round(elapsedMs)) }),
    check: (puzzle, taps, sinceMs) =>
      call(`${key}.check`, { puzzle, taps, since_ms: sinceMs ?? null }),
    result: (puzzle, state) => call(`${key}.result`, { puzzle, state }),
    solve: (puzzle) => call(`${key}.solve`, { puzzle }),
  }
}

/** A span of the board: its left edge and width (thousandths of a unit). */
export interface Span {
  x: number
  w: number
}

export interface TowerPuzzle {
  seed: number
  play_s: number
  width: number
  speed: number
  speed_up: number
  max_speed: number
  perfect: number
  spawn_ms: number
}
export interface TowerState {
  /** The tower, the base first; the board is 1,000,000 wide. */
  floors: Span[]
  block: Span
  v: number
  /** Ticks before the next block comes in. */
  wait: number
  perfects: number
  streak: number
  best_streak: number
  cut: Span | null
  cut_ms: number
}
export const towerStack = arcade<TowerPuzzle, TowerState, { floors: number; perfects: number; best_streak: number }>(
  'tower_stack',
)

export interface KnifePuzzle {
  seed: number
  play_s: number
  gap: number
  flight_ms: number
  break_ms: number
  [key: string]: number
}
export interface KnifeState {
  logs: number
  /** How far the log has turned (thousandths of a degree). */
  rot: number
  spin: { kind: number; dir: number; speed: number; period: number }
  age: number
  /** The knives in the log, as angles in its own turn (a knife lands at 180°, the bottom). */
  knives: number[]
  came_with: number
  left: number
  /** Ticks before the knife in flight lands. */
  flying: number
  /** Ticks before the next log. */
  pause: number
  thrown: number
  clash: number | null
}
export const knifeThrow = arcade<KnifePuzzle, KnifeState, { knives: number; logs: number }>('knife_throw')

export interface TimesUpPuzzle {
  seed: number
  rounds: { fill_ms: number; show_ms: number }[]
  lead_ms: number
  miss_ms: number
  next_ms: number
}
export interface TimesUpState {
  round: number
  /** When this round's wait began (the play's ms: the clock less READY_MS). */
  begun_ms: number
  /** Each round played: ms off (early negative), null a miss. */
  offs: (number | null)[]
  done_ms: number | null
}
export const timesUp = arcade<TimesUpPuzzle, TimesUpState, { offs: (number | null)[]; rounds: number }>('times_up')

export interface SnakePuzzle {
  seed: number
  play_s: number
  size: number
  length: number
  step_ms: number
  faster_ms: number
  min_step_ms: number
}
export interface SnakeState {
  /** Cells (row by row), the head first. */
  body: number[]
  /** 0 up, 1 right, 2 down, 3 left. */
  dir: number
  queue: number[]
  apple: number
  apples: number
  next_ms: number
}
export const snake = arcade<SnakePuzzle, SnakeState, { apples: number; length: number }>('snake')

export interface BrickPuzzle {
  seed: number
  play_s: number
  cols: number
  rows: number
  lives: number
  paddle: number
  [key: string]: number
}
export interface BrickState {
  rows: number
  /** Each brick's hits left, row by row (0: broken). */
  bricks: number[]
  walls: number
  broken: number
  lives: number
  paddle: number
  x: number
  y: number
  vx: number
  vy: number
  resting: number
  launches: number
}
/** The board: 1,000,000 × 1,400,000; the paddle's top, the ball's radius and the bricks' boxes. */
export const BRICKS = {
  W: 1_000_000,
  H: 1_400_000,
  PADDLE_Y: 1_300_000,
  R: 12_000,
  TOP: 220_000,
  SIDE: 24_000,
  GAP: 8_000,
  BRICK_H: 44_000,
  /** The paddle's input: its middle ÷ this (0 to 250). */
  STEP: 4_000,
}
export const brickBreaker = arcade<BrickPuzzle, BrickState, { bricks: number; walls: number; lives: number }>(
  'brick_breaker',
)

export interface ZigPuzzle {
  seed: number
  play_s: number
  speed: number
  speed_up: number
  max_speed: number
  /** The path's runs, starting `x`. */
  runs: number[]
}
export interface ZigState {
  /** The ball's place, in thousandths of a tile. */
  x: number
  y: number
  dir: number
  tiles: number
  turns: number
}
export const zigZag = arcade<ZigPuzzle, ZigState, { tiles: number; turns: number }>('zig_zag')
