/**
 * The arcade games (src/arcade.rs), typed for the apps: Tower Stack, Knife Throw, Time's Up, Snake,
 * Brick Breaker, Zig Zag, Lane Rush, Rope Jump, Ramp Roll, Magnet Mess, Piano and Ninja Chop. A screen plays one live: `open` it, then `step` every frame (`null`, the
 * clock moving on) and at each input (its number), keeping each input with its time in a log that
 * the server replays with `check`; the game's puzzle and state stay in the engine, so a frame sends
 * only the clock and the input. `start` and `move` do the same with the state sent each time. Every call is synchronous: JSON in, JSON out, through
 * `arcade-call` (the JS build on a phone, real WebAssembly on the web, which loads first: `engineReady`).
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

/** A cut in Ramp Roll's road: a hole across `x..x + w` for `len` from `at`; a gap: the road cut from `at` (its lip), the ramp across `x..x + w`. */
export interface RampCut {
  at: number
  len: number
  x: number
  w: number
}
export interface RampPuzzle {
  seed: number
  play_s: number
  /** The field (the road's width and the height shown), in units. */
  w: number
  h: number
  speed: number
  speed_up: number
  max_speed: number
  steer: number
  holes: RampCut[]
  gaps: RampCut[]
}
export interface RampState {
  /** How far the car has driven (thousandths of a unit), where it is across the road and where it slides to. */
  dist: number
  x: number
  to: number
  jumps: number
}
/** The road in units: the field (the road's width, the height shown), how far down it the car stands, its half width, a metre, a ramp's length, and how far past a gap the car lands. In the air over a gap `at <= dist / 1000 < at + len + LAND`. */
export const RAMP = { W: 1_000, H: 1_400, CAR_Y: 1_150, CAR: 65, METRE: 50, RAMP_LEN: 220, LAND: 120 }
export const rampRoll = arcade<RampPuzzle, RampState, { metres: number; jumps: number }>('ramp_roll')

export interface MagnetPuzzle {
  seed: number
  play_s: number
  /** The field, in units. */
  w: number
  h: number
  /** The nuts at the start. */
  nuts: number
  speed: number
  speed_up: number
  max_speed: number
  /** The rivals in the order they come in: when, where and the way they set off (units a tick). */
  rivals: { at_ms: number; x: number; y: number; vx: number; vy: number }[]
}
export interface MagnetState {
  /** The magnet's place and where it is going. */
  x: number
  y: number
  to_x: number
  to_y: number
  /** The chain's nuts, the one by the magnet first: [x, y]. */
  nuts: [number, number][]
  lost: number
  /** A rival's place, its way (units a tick) and the ticks it is still harmless for. */
  rivals: { x: number; y: number; vx: number; vy: number; cool: number }[]
}
/** The field, the radii of the magnet, a nut and a rival (units), how far apart the nuts hang, and a rival's ticks of grace. */
export const MAGNETS = { W: 10_000, H: 12_000, MAGNET_R: 300, NUT_R: 120, RIVAL_R: 400, LINK: 220, COOL_TICKS: 200 }
export const magnetMess = arcade<MagnetPuzzle, MagnetState, { nuts: number; lost: number }>('magnet_mess')

export interface LanePuzzle {
  seed: number
  play_s: number
  speed: number
  speed_up: number
  max_speed: number
  /** The waves on the road, the nearest first: where they stand and what is in each lane (0 nothing, 1 a car, 2 a van). */
  waves: { at: number; lanes: number[] }[]
}
export interface LaneState {
  /** How far the car has driven, and where it is across the road (from the left edge), in millimetres. */
  dist: number
  x: number
  /** The lane it is headed for (0 left to 2 right). */
  lane: number
  /** Its speed, in millimetres a second. */
  speed: number
}
/** The road in millimetres: a lane and the road's width, and the half width and half length of the player's car, a car and a van. */
export const ROAD = {
  LANE: 3_000,
  W: 9_000,
  YOU: { hw: 700, hl: 1_900 },
  CAR: { hw: 800, hl: 2_100 },
  VAN: { hw: 900, hl: 2_900 },
}
export const laneRush = arcade<LanePuzzle, LaneState, { metres: number }>('lane_rush')

export interface RopePuzzle {
  seed: number
  play_s: number
  /** A jump's length. */
  air_ms: number
  /** The rope's speeds, leg by leg: ticks it lasts and the speed it goes to (thousandths of a degree a tick). */
  legs: { ticks: number; speed: number }[]
}
export interface RopeState {
  /** How far the rope is in its turn (thousandths of a degree; 0 at the feet) and its speed (a tick's turn). */
  rot: number
  v: number
  leg: number
  left: number
  /** Ticks since the jump began (0: on the ground) and the height off the ground (`ROPE.TOP` at the top). */
  air: number
  h: number
  jumps: number
}
/** The rope's turn, the jump's top and the height that clears the rope. */
export const ROPE = { TURN: 360_000, TOP: 1_000, CLEAR: 400 }
export const ropeJump = arcade<RopePuzzle, RopeState, { jumps: number }>('rope_jump')

export interface PianoPuzzle {
  seed: number
  play_s: number
  speed: number
  speed_up: number
  max_speed: number
  /** The field and a row's height, in units: four lanes across, four rows high. */
  w: number
  h: number
  row_h: number
  /** Each row's tiles, the first row first: a bit for each lane that holds one (bit 0 the left lane). */
  rows: number[]
}
export interface PianoState {
  /** How far the rows have scrolled (thousandths of a unit): row `n`'s top is `h - 2 * row_h - n * row_h + pos / 1000`. */
  pos: number
  /** The tiles tapped in each row (a bit for each lane). */
  hit: number[]
  /** The first row with a tile left to tap. */
  low: number
  tiles: number
  /** The tap that found no tile (its input, `x + y * 10_000`). */
  wrong: number | null
}
export const piano = arcade<PianoPuzzle, PianoState, { tiles: number }>('piano')

export interface NinjaPuzzle {
  seed: number
  play_s: number
  /** The field's size and a fruit's radius, in units. */
  w: number
  h: number
  r: number
  /** Fruits falling away whole that end the game. */
  misses: number
  [key: string]: number
}
export interface NinjaFruit {
  /** Its number, in the order tossed. */
  id: number
  /** Its look (0 to `NINJA.FRUITS` - 1), or `NINJA.BOMB`. */
  kind: number
  /** Its place (thousandths of a unit, y down) and its way (thousandths a tick). */
  x: number
  y: number
  vx: number
  vy: number
  /** Its gravity (thousandths a tick squared). */
  g: number
  /** The play's ms when it was sliced (0: whole); a cut fruit flies on until it is out. */
  cut: number
}
export interface NinjaState {
  fruits: NinjaFruit[]
  /** The tosses made, and the play's ms of the next. */
  wave: number
  next_ms: number
  thrown: number
  sliced: number
  bonus: number
  /** Fruits that fell away whole. */
  misses: number
  /** The latest stroke's last points: x, y (units) and the play's ms. */
  trail: [number, number, number][]
  combo: number
  combo_ms: number
}
/** The fruit looks, and the look after them: a bomb. */
export const NINJA = { FRUITS: 5, BOMB: 5 }
export const ninjaChop = arcade<NinjaPuzzle, NinjaState, { fruits: number; bonus: number; misses: number }>(
  'ninja_chop',
)
