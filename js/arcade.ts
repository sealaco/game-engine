/**
 * The arcade games (src/arcade.rs), typed for the apps: Tower Stack, Knife Throw, Time's Up, Snake,
 * Brick Breaker, Zig Zag, Lane Rush, Rope Jump, Ramp Roll, Magnet Mess, Piano, Ninja Chop, Keep Up, Tilt Lab, Rhythm, Sword Balance, Trampbox, Slot Sprint, Jumpy, Marble Run, Sky Crane, Fruit Jar, Night Train, Bubble Shooter, Timber, Pinball, Garden Golf, Gem Mine and Soft Landing. A screen plays one live: `open` it, then `step` every frame (`null`, the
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
  /** The state it begins with: at the clock's 0, or as it was left. */
  first: Run<G>
  /** The game run on to `elapsedMs` (the game's clock), then the input `move` (null: none). */
  step: (move: number | null, elapsedMs: number) => { state: Run<G>; finished: boolean }
  /** Done with it (the engine keeps 16 at most, dropping the oldest). */
  close: () => void
}

/** One arcade game's calls. */
export interface Arcade<P, G, F> {
  /** `from`: a play left before, to go on with (it must be this puzzle's: else it throws). */
  open: (puzzle: P, from?: Run<G>) => Live<G>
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
    open: (puzzle, from) => {
      const { live, state } = call<{ live: number; state: Run<G> }>(`${key}.open`, { puzzle, state: from ?? null })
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
  /** A swipe turns the snake at once, not at its next step. */
  quick?: boolean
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
  /** Endless: no minute (`play_s` is `PIANO.ENDLESS_S`), the tempo climbs to `PIANO.ENDLESS_TOP` until a miss. */
  endless: boolean
  /** The song played (its number; 255 the caller's own, `settings.song`: `{rows_a_minute, notes: [pitch, rows, tiles (1 or 2 at once)][]}`), and its rows each time it plays. */
  song: number
  loop_rows: number
  /** The scroll's speed each time the song plays, in units a second (the last one holds on). */
  speeds: number[]
  /** The field and a row's height, in units: four lanes across, four rows high. */
  w: number
  h: number
  row_h: number
  /** Each row, the first first: the lane bit of the tile that starts there (bit 0 the left lane; 0: none, a rest or a
   * long tile going on), the rows that tile takes (1, more for a long tile) and its note's MIDI pitch (60 middle C). */
  rows: number[]
  lens: number[]
  pitch: number[]
}
/** Piano's endless play: its bound (s) and the top tempo (% of the song's). */
export const PIANO = { ENDLESS_S: 600, ENDLESS_TOP: 260 }
export interface PianoState {
  /** How far the rows have scrolled (thousandths of a unit): row `n`'s top is `h - row_h - n * row_h + pos / 1000`; it stays 0 until the first tile is tapped. */
  pos: number
  /** The tiles tapped in the rows from `low` on (`ahead[0]` is row `low`'s; a bit for each lane): the rows below are
   * all tapped, the rows past its end none yet. */
  ahead: number[]
  /** The first row with a tile left to tap. */
  low: number
  tiles: number
  /** The row of the tile tapped last (its note is the one to play), -1 before any. */
  last: number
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
  /** The blade's line through it when sliced, for the pieces to part along: its way `[x, y]` (units) and where it
   * passed, from the fruit's middle along the way turned a quarter, `(-y, x)` (units). */
  blade: [number, number, number]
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

/** A straight or a bend of Slot Sprint's track, from the start line: where it begins in a lap and how long it is (units). */
export interface SlotPart {
  at: number
  len: number
  /** 0 a straight, -1 a bend to the left, 1 a bend to the right (a quarter circle). */
  turn: number
  /** A bend's radius (units) and the fastest the car may go in it (units a second); 0 on a straight. */
  r: number
  limit: number
  /** A bend's braking point (units): how far before it the throttle must come off for a car at its top speed to arrive at its limit, braking all the way; 0 on a straight and where the limit is no less than the top speed. */
  brake: number
}
export interface SlotPuzzle {
  seed: number
  play_s: number
  /** The field (units) the track lies in, whole. */
  w: number
  h: number
  laps: number
  /** The car's fastest speed (units a second). */
  top: number
  /** A lap's length (units). */
  length: number
  /** The start line on the field (units) and the way the car sets off: 0 right, 1 down, 2 left, 3 up (the screen's, y down). */
  x: number
  y: number
  dir: number
  /** The track from the start line: the parts follow each other and end at the line again. */
  parts: SlotPart[]
}
export interface SlotState {
  /** How far the car has driven since the start line, laps on laps (thousandths of a unit). */
  dist: number
  /** Its speed (units a second). */
  v: number
  /** The input held: 1 the throttle, 0 the brake. */
  gas: number
  /** Ticks left before a crashed car is put back on the track (0: on it); `SLOT.OUT_TICKS` when it has just crashed. */
  out: number
  crashes: number
  /** The bends taken clean: the car's fastest speed in the bend above `SLOT.CLEAN_PCT` % of what it allows (its limit, or the top speed if lower), with no crash there. */
  clean: number
  /** The bend the car is in (its place among the parts, from 1; 0 on a straight) and its fastest speed there so far (-1 once it crashed there). */
  bend: number
  peak: number
  /** The play's ms the laps were done at; null while they are not. */
  done_ms: number | null
}
/** The field (units), a metre (units), the ticks a crashed car is out for, what the throttle gains and the brake loses a tick (units a second), and a clean bend's share (%) of its limit. */
export const SLOT = { W: 1_000, H: 1_300, METRE: 50, OUT_TICKS: 200, ACCEL: 3, BRAKE: 6, CLEAN_PCT: 85 }
export const slotSprint = arcade<
  SlotPuzzle,
  SlotState,
  { laps: number; metres: number; crashes: number; clean: number; finish_ms: number | null }
>('slot_sprint')

/** A Jumpy platform: its middle `x`, its top `y` (units, up from the first platform), its width and kind (`JUMPY.SOLID`, `MOVING`, `CRUMBLING`). A sliding one goes to and fro `amp` either side of `x`, `speed` units a second, `phase` units into its way at the play's start. A spring stands on it `spring` units across from its middle (null: none). */
export interface JumpyPlat {
  x: number
  y: number
  w: number
  kind: number
  amp: number
  speed: number
  phase: number
  spring: number | null
}
/** A Jumpy coin: its middle (units, up from the first platform). */
export interface JumpyCoin {
  x: number
  y: number
}
export interface JumpyPuzzle {
  seed: number
  play_s: number
  /** The field the screen fits whole (units): it wraps across, and `h` of the height shows. */
  w: number
  h: number
  /** How fast the player steers at most (units a second). */
  steer: number
  /** The platforms from the bottom (the first is as wide as the field), in order of height. */
  plats: JumpyPlat[]
  /** The coins, in order of height. */
  coins: JumpyCoin[]
}
export interface JumpyState {
  /** The player's feet: across the field and up it (thousandths of a unit). */
  x: number
  y: number
  /** Its speed sideways and up (units a second; left and down are below 0). */
  vx: number
  vy: number
  /** The input held: 0 none, 1 left, 2 right. */
  dir: number
  /** The screen's bottom (thousandths of a unit): it only climbs, easing after the player. */
  cam: number
  /** The highest the player has been (thousandths of a unit). */
  best: number
  /** The crumbling platforms already gone (their numbers in `plats`). */
  gone: number[]
  /** The coins taken (their numbers in `coins`) and how many. */
  taken: number[]
  coins: number
  /** The landings so far, the ones on a spring among them, and the platform of the last (its number in `plats`; -1: none yet). */
  bounces: number
  springs: number
  last: number
}
/** The field, the player's half width (units), the platforms' kinds, a metre (units), a spring's height and landing reach, and a coin's touch (units). */
export const JUMPY = {
  W: 1_000,
  H: 1_600,
  FOOT: 35,
  SOLID: 0,
  MOVING: 1,
  CRUMBLING: 2,
  METRE: 100,
  SPRING_H: 30,
  SPRING_R: 55,
  COIN_R: 70,
}
/** A platform's middle (units) at `ms` on the play's clock (`run.tick * TICK_MS - READY_MS`): where the engine has it. */
export function jumpyX(plat: JumpyPlat, ms: number): number {
  if (plat.amp <= 0) return plat.x
  const t = (plat.phase + Math.trunc((plat.speed * ms) / 1000)) % (4 * plat.amp)
  return plat.x + (t < 2 * plat.amp ? t - plat.amp : 3 * plat.amp - t)
}
export const jumpy = arcade<JumpyPuzzle, JumpyState, { height: number }>('jumpy')

export interface KeepUpPuzzle {
  seed: number
  play_s: number
  /** The field, the ball's radius, how far from its middle a tap still kicks it and a star's radius, in units. */
  w: number
  h: number
  r: number
  reach: number
  star_r: number
  /** Gravity at the start, what each second adds and its most (units a second squared). */
  gravity: number
  gravity_up: number
  max_gravity: number
  /** How high a kick sends the ball over where it was kicked (units), and the most a kick drifts sideways of itself (units a second). */
  apex: number
  drift: number
  /** Where the ball starts across the field and its height (units), how fast it goes sideways (units a second), and whether it starts tossed up. */
  x0: number
  y0: number
  vx0: number
  toss: boolean
  /** The stars in turn (units). */
  stars: { x: number; y: number }[]
}
export interface KeepUpState {
  /** The ball's place (thousandths of a unit, y down; above the field when negative) and its way (thousandths a tick). */
  x: number
  y: number
  vx: number
  vy: number
  /** Gravity now (thousandths of a unit a tick squared; 25 is 1,000 units a second squared). */
  g: number
  kicks: number
  /** The stars taken (the one in the air is the puzzle's next), and the play's ms of the last kick. */
  stars: number
  kicked_ms: number
}
export const keepUp = arcade<KeepUpPuzzle, KeepUpState, { kicks: number; stars: number }>('keep_up')

/**
 * A board: the middle of each cell of the way (units) from the ball's start (the first) to the goal (the last), the holes'
 * middles, the maze's walls as boxes `[x0, y0, x1, y1]` (units: the ball bounces off them) and the gems still to take.
 */
export interface TiltBoard {
  path: [number, number][]
  holes: [number, number][]
  walls: [number, number, number, number][]
  gems: [number, number][]
}
export interface TiltPuzzle {
  seed: number
  play_s: number
  /** The board, in units. */
  w: number
  h: number
  accel: number
  holes: number
  more: number
  /** The walls knocked through on the first board, and how many fewer each board after; the gems on each board. */
  open: number
  tighten: number
  gems: number
}
export interface TiltState {
  /** The ball's place (thousandths of a unit, y down) and its way (thousandths a tick). */
  x: number
  y: number
  vx: number
  vy: number
  /** The tilt now (-100 to 100): the ball is pushed toward +x and +y. */
  tx: number
  ty: number
  board: TiltBoard
  goals: number
  /** Falls into a hole (each sends the ball back to the start). */
  falls: number
  /** Gems taken, over all the boards. */
  gems: number
  /** Hard hits on a wall (the frame's or the maze's), over all the boards: each is a bump. */
  bumps: number
}
/**
 * The board in units: its cells, the ball's radius, a hole's, the goal's and a gem's (the ball falls, scores or takes the
 * gem when its middle is that near), and a wall's thickness (the frame's is as thick, half of it in the board).
 */
export const TILT = { W: 1_000, H: 1_400, CELL: 200, BALL_R: 30, HOLE_R: 44, GOAL_R: 56, GEM_R: 40, WALL: 14 }
export const tiltLab = arcade<TiltPuzzle, TiltState, { goals: number; falls: number; gems: number }>('tilt_lab')

/** A gust of wind: from `at_ms` for `len_ms` on the play's clock, `force` at its strongest (units a second squared, to the right positive). */
export interface SwordGust {
  at_ms: number
  len_ms: number
  force: number
}
export interface SwordPuzzle {
  seed: number
  play_s: number
  /** The field, in units. */
  w: number
  h: number
  /** How hard the lean pulls the sword over at the start and at the end of the play (it grows evenly), and how fast the fingertip slides (units a second). */
  pull_start: number
  pull: number
  steer: number
  /** How far the sword's top starts from the fingertip (units, left negative). */
  lean: number
  gusts: SwordGust[]
}
export interface SwordState {
  /** The fingertip's place across the field and where it slides to (units). */
  x: number
  to: number
  /** The sword's top across the field (millionths of a unit: the lean is `top / SWORD.FINE - x`) and its speed (millionths a tick). */
  top: number
  v: number
  /** The wind now (units a second squared, to the right positive). */
  wind: number
  /** Tenths of a second the sword has stood. */
  tenths: number
  /** Whole seconds the sword has stayed steady (within `SWORD.STEADY` of the fingertip) one after the other, banked; and the ms of the second now going (0 to 999: it starts over when the sword leans past). */
  steady: number
  calm: number
  /** The next gust, while it is within `SWORD.WARN_MS`: its side (-1 left, 1 right), the ms until it blows and its strength (units a second squared). All 0 when none is near. */
  warn_side: number
  warn_in: number
  warn_force: number
}
/** The field in units: how far down it the fingertip stands, the sword's length, how far to a side its top may lean before it falls, how far it may lean and be steady, the ms a gust is warned before it blows, and the millionths in a unit. */
export const SWORD = { W: 1_000, H: 1_400, TIP_Y: 1_100, LEN: 760, LIMIT: 460, STEADY: 50, WARN_MS: 1_200, FINE: 1_000_000 }
export const swordBalance = arcade<SwordPuzzle, SwordState, { tenths: number; steady: number }>('sword_balance')

/** A tile: its middle across the field and its width (units). */
export interface TrampBlock {
  x: number
  w: number
}
export interface TrampPuzzle {
  seed: number
  play_s: number
  /** The field, in units. */
  w: number
  h: number
  bounce_ms: number
  min_bounce_ms: number
  quicker_ms: number
  steer: number
  /** The tiles ahead, the one the ball starts on first. */
  blocks: TrampBlock[]
}
export interface TrampState {
  /** The ball's place across the field and where it slides to (units). */
  x: number
  to: number
  /** The hops made (the tiles landed on), the ticks into this hop and how many it takes. */
  bounces: number
  air: number
  flight: number
  /** The ball's height over the tiles (units). */
  y: number
  /** The Perfects, the Perfects in a row now and the most in a row. */
  perfects: number
  combo: number
  best: number
  /** The last landing: 0 none yet, 1 on the tile, 2 a Perfect. */
  landed: number
}
/** The field in units, a hop's arc, the ball's radius, a tile's thickness and the tiles straight ahead at the start. */
export const TRAMP = { W: 1_000, H: 1_400, ARC: 300, BALL: 45, THICK: 40, STRAIGHT: 3 }
export const trampbox = arcade<TrampPuzzle, TrampState, { bounces: number; perfects: number; best: number }>(
  'trampbox',
)

export interface RhythmPuzzle {
  seed: number
  play_s: number
  /** The field's size and a circle's radius, in units. */
  w: number
  h: number
  r: number
  /** The ring's way in (ms from a circle's beat to the moment its ring touches its edge), the Perfect and Good windows (ms) and the misses that end it. */
  ring_ms: number
  perfect_ms: number
  good_ms: number
  lives: number
  /** The circles in the order of their beats: the play's ms of the beat (the circle appears, its ring starts) and its place (units). */
  circles: { at: number; x: number; y: number }[]
  /** The music's kicks (the play's ms): one beat before the first circle's perfect moment, then each circle's; a hat sounds halfway between two kicks. */
  beats: number[]
}
/** Where and when a circle was settled (or a tap found none): a burst of `res` (`RHYTHM`), for a few hundred ms, and the combo it left. */
export interface RhythmMark {
  x: number
  y: number
  res: number
  ms: number
  combo: number
}
export interface RhythmState {
  /** The circles whose beat has come, and the first one not settled yet (they are settled in order). */
  shown: number
  low: number
  /** 3 for each Perfect, 1 for each Good, each times (10 + the combo, at most 20) / 10. */
  points: number
  perfects: number
  goods: number
  misses: number
  /** The hits in a row now (a miss ends them) and the most so far. */
  combo: number
  best: number
  /** The music's kicks and hats (`beats`) whose time has come. */
  beat: number
  hat: number
  marks: RhythmMark[]
}
/** How a circle was settled: Good, Perfect, or a miss (too early, off the circle, or left alone). */
export const RHYTHM = { GOOD: 1, PERFECT: 2, MISS: 3 }
export const rhythm = arcade<
  RhythmPuzzle,
  RhythmState,
  { points: number; perfects: number; goods: number; misses: number; best: number }
>('rhythm')

export interface MarblePuzzle {
  seed: number
  play_s: number
  /** The field, in units. */
  w: number
  h: number
  speed: number
  speed_up: number
  max_speed: number
  reload_ms: number
  /** The track, a point every `MARBLES.STEP` (thousandths of a unit): from above the field to the hole. */
  path: [number, number][]
  /** A level (1 to 50; the seed is not read), the most shots used for three and for two stars, the chain's marbles in the order they roll in (a colour 0 to 5, `MARBLES.STONE`, `MARBLES.BOMB`, or `MARBLES.ICE` + a colour), the stretches of the track under a tunnel (places along it, thousandths of a unit) and the shooter's place (units; `MARBLES.AT` when left out). Left out of the endless game's puzzle. */
  level?: number
  stars?: [number, number]
  chain?: number[]
  tunnels?: [number, number][]
  at?: [number, number]
}
export interface MarbleState {
  /** The chain, the last to come in first: each one's number, colour (0 to 5, or `MARBLES.STONE` or `MARBLES.BOMB`), place along the track (thousandths of a unit; below 0 not in yet) and speed rolling back; frozen (left out when not); for a stone, the sides whose neighbour has burst (1 the one nearer the track's start, 2 the other; left out when none). */
  marbles: { id: number; c: number; s: number; v: number; ice?: boolean; crack?: number }[]
  /** The marbles shot and not in the chain yet (thousandths of a unit). */
  shots: { id: number; c: number; x: number; y: number; vx: number; vy: number }[]
  /** The shooter's marble, the one after it, and where it last aimed (units). */
  now: number
  next: number
  aim: [number, number]
  cool: number
  waiting: number | null
  v: number
  points: number
  popped: number
  pops: number
  /** The pops of the last shot, one bringing on the next. */
  chain: number
  best_chain: number
  made: number
  /** The marbles given to the shooter. */
  dealt: number
  /** Ticks since the first marble was in the hole (0: none is). */
  lost: number
  /** The shots fired (a swap costs nothing), and the marbles rolled in (a level has `chain.length`). */
  used: number
  fed: number
}
/**
 * The shooter's place (units), a marble's width and the track's points apart (thousandths of a unit); what a marble is besides a colour:
 * a stone matches nothing and goes when both its neighbours have burst, a bomb blows up all around it when a shot lands beside it, and
 * ice (`ICE` + a colour in a level's `chain`; `ice` on the marble) takes no part until a burst beside it thaws it.
 * A level ends "clear" when the whole chain is gone, "hole" when it reaches the end of the track; the result's `used` (levels only) is the shots fired.
 */
export const MARBLES = { AT: [520, 760] as const, D: 64_000, STEP: 10_000, STONE: 6, BOMB: 7, ICE: 8 }
export const marbleRun = arcade<MarblePuzzle, MarbleState, { points: number; popped: number; best_chain: number; used?: number }>('marble_run')

export interface CranePuzzle {
  seed: number
  play_s: number
  lives: number
  perfect: number
  streak: number
  swing_ms: number
  quicker_ms: number
  min_swing_ms: number
  /**
   * A level (1 to `CRANE.LEVELS`, `settings.level`; the fields below are left out of the endless game's puzzle): a tower of `goal` floors to
   * build with at most `drops` blocks, the same everywhere (the seed is not read). A miss costs only its block (no lives). The play ends `clear`
   * (won) once the floor that reaches the goal has landed, or `out` (lost) when the last block is spent. `stars`: the most blocks used
   * (`CraneState.used`) for three stars and for two.
   */
  level?: number
  goal?: number
  drops?: number
  stars?: [number, number]
  /** The blocks in order, over and over: one letter each, `n` plain, `w` wide, `t` thin, `h` heavy, `g` golden (`CRANE.KINDS`, `CRANE.WIDTH`). */
  blocks?: string
  /** How near (units) to the top's middle a golden floor must land, else it falls away although it is on the roof. */
  gold?: number
  /** How much quicker (%) the rope swings on its right than on its left (and as much slower on its left); 0: evenly. */
  uneven?: number
  /** The wind: how far a falling block is pushed each tick (thousandths of a unit, below 0 to the left). */
  wind?: number
  /** The base, in a level: how far its middle is off the field's (thousandths), and how wide it is. */
  base_x?: number
  base_w?: number
  /** Floors already built on the base, bottom first: each one's middle off the base's (thousandths); they may lean. */
  start?: number[]
  /** A bird that crosses the field and knocks off a block falling through its lane: its speed (thousandths a tick, below 0 flying left), how long it is away between crossings (ms) and where in them the play's clock 0 is (ms). */
  bird?: { speed: number; gap_ms: number; phase_ms: number }
}
export interface CraneState {
  /** Each floor's middle on the tower standing still, the base first (thousandths of a unit, the field 1,000 units wide). */
  floors: number[]
  /** The floor on the rope or falling, and what the rope swings about. */
  x: number
  swing: number
  about: number
  /** Ticks since it was let go (0: on the rope; it lands after `CRANE.FALL`), and before the next is on the rope. */
  falling: number
  wait: number
  /** How far the tower's top sways, and how far off that puts it now. */
  lean: number
  sway: number
  off: number
  lives: number
  perfects: number
  streak: number
  best_streak: number
  /** The lives given back. */
  saved: number
  /** The floor lost last, and the play's ms (-1: none yet); the play's ms the last one landed at (-1: none yet). */
  lost_x: number
  lost_ms: number
  landed_ms: number
  /** The blocks let go (a level's stars count these). */
  used: number
  /**
   * In a level: the kind (`CRANE.KINDS`) of the block on the rope or falling (left out when plain), and of each floor, the base first. A heavy
   * floor sways the tower more when it lands.
   */
  kind?: number
  kinds?: number[]
  /** The falling tick (within `CRANE.LANE`) a bird knocked the lost block off at; left out when it fell off the tower at its landing. */
  lost_at?: number
  /** Where the bird is (thousandths across, outside the field as it comes and goes); left out while it is away or the level has none. */
  bird?: number
}
/**
 * A floor's width (thousandths of a unit), the ticks a drop takes, the levels there are, the kinds of block and each one's width, and the
 * falling ticks (first, last) a bird can knock a block off at.
 */
export const CRANE = {
  FLOOR: 200_000,
  FALL: 90,
  LEVELS: 50,
  KINDS: { PLAIN: 0, WIDE: 1, THIN: 2, HEAVY: 3, GOLD: 4 },
  WIDTH: [200_000, 300_000, 130_000, 200_000, 200_000] as const,
  LANE: [35, 65] as const,
}
/** A level's facts have `used` (the blocks let go), from which the app scores the stars against `CranePuzzle.stars`. */
export const skyCrane = arcade<CranePuzzle, CraneState, { floors: number; perfects: number; best_streak: number; used?: number }>('sky_crane')

export interface JarPuzzle {
  seed: number
  play_s: number
  /** The field, in units. */
  w: number
  h: number
  reload_ms: number
}
export interface JarFruit {
  id: number
  /** Its kind: an index of `JAR.SIZES`. */
  k: number
  /** Its middle and speed (thousandths of a unit), its skin's speed, and how far it has turned (millionths of a radian). */
  x: number
  y: number
  vx: number
  vy: number
  spin: number
  turn: number
  /** Ticks since it came, and over the rim. */
  age: number
  over: number
  /** Made of two (else let go by the hand). */
  made: boolean
}
export interface JarState {
  fruits: JarFruit[]
  /** The hand's place (units), its fruit and the next, and the ticks before it can let go. */
  x: number
  now: number
  next: number
  cool: number
  points: number
  merged: number
  biggest: number
  /** The pops of the run now, the longest run, and the play's ms of the last pop (-1: none yet). */
  run: number
  best_run: number
  pop_ms: number
  dealt: number
  ids: number
  /** The longest any fruit has been over the rim now, of `JAR.RIM_TICKS`. */
  over: number
}
/** The jar's inside and its rim, the hand's height, each kind's half width (units), and the ticks one made of two takes to grow from their size to its own. */
export const JAR = { GROW: 36, LEFT: 80, RIGHT: 920, FLOOR: 1_400, RIM: 360, HAND: 210, RIM_TICKS: 400, SIZES: [30, 40, 53, 64, 79, 95, 112, 132, 152, 176, 204] as const }
export const fruitJar = arcade<JarPuzzle, JarState, { points: number; merged: number; biggest: number; best_run: number }>('fruit_jar')

export interface TrainPuzzle {
  seed: number
  play_s: number
  lives: number
  speed: number
  faster: number
  max_speed: number
  wait_ms: number
  sooner_ms: number
  min_wait_ms: number
  /** The five stations, in the order they open: places in thousandths of a cell, and colours. */
  stations: { x: number; y: number; c: number }[]
}
export interface TrainState {
  /** The engine (thousandths of a cell), the way it goes (0 up, 1 right, 2 down, 3 left) and the one asked for at the next junction. */
  x: number
  y: number
  way: number
  turn: number | null
  /** The junctions it turned at, the last first. */
  bends: [number, number][]
  cars: { id: number; c: number }[]
  /** Those waiting: the ticks left, of how many. */
  waiting: { id: number; x: number; y: number; c: number; left: number; of: number }[]
  /** The stations open. */
  open: number
  lives: number
  points: number
  home: number
  best: number
  next: number
  safe: number
  made: number
  /** The last arrival: how many got off, at which station, the play's ms (-1: none yet). */
  got: number
  got_at: number
  got_ms: number
  /** The last life lost: where, why, the play's ms (-1: none yet). */
  lost: [number, number]
  lost_why: '' | 'late' | 'crash'
  lost_ms: number
}
/** The junctions across and down, a block's length and the cars' distance (thousandths of a cell). */
export const TRAIN = { COLS: 4, ROWS: 5, BLOCK: 3_000, CAR: 820 }
export const nightTrain = arcade<TrainPuzzle, TrainState, { points: number; home: number; best: number }>('night_train')

export interface BubblesPuzzle {
  seed: number
  play_s: number
  w: number
  h: number
  rows: number
  misses: number
  min_misses: number
  /**
   * A level (1 to 50, `settings.level`; left out of the endless game's puzzle): a fixed picture to clear, the same everywhere (the seed is
   * not read), with no new rows. A level ends `clear` (won) when nothing that must go is left (the chicks not freed in a level that has
   * chicks, else every bubble but the stones), `out` (lost) when its last shot has landed and some must still go, or `line` (lost).
   */
  level?: number
  /** A level's shots allowed (`BubblesState.used` counts them), and the most shots used for three stars and for two. */
  shots?: number
  stars?: [number, number]
  /** The chicks in a level (0: the whole picture must go). */
  chicks?: number
}
export interface BubblesState {
  /**
   * The rows from the ceiling: each place's kind, or null. A kind is a colour (0 to 5) or, only in a level, `BUBBLES.STONE` (no colour, never
   * bursts, falls with what holds it), `BOMB` (a shot that touches it blows up itself, the bomb and all around it, bombs and stones too),
   * `RAINBOW` (counts as any colour in a burst), `CHICK` (freed when a burst or blast is beside it, or when it falls) or `FROZEN` + a colour
   * (takes no part in a burst; thaws into that colour when a burst beside it happens). Row `i` is a short one, half a place in, when `i + turn` is odd.
   */
  rows: (number | null)[][]
  turn: number
  /** The bubble on its way (thousandths of a unit). */
  shot: { c: number; x: number; y: number; vx: number; vy: number } | null
  now: number
  next: number
  /** Where it aims (units). */
  aim: [number, number]
  /** Shots that burst nothing since the last row, and how many bring the next. */
  missed: number
  allowed: number
  points: number
  burst: number
  best: number
  dealt: number
  pushed: number
  /**
   * What the last shot took (units): each one's kind, whether it fell (nothing held it), and whether it was blown up; the colour and place of
   * each ice it thawed; and the play's ms of both. The play's ms of the last row pushed in (-1: none).
   */
  gone: { x: number; y: number; c: number; fell: boolean; blast: boolean }[]
  thawed: [number, number, number][]
  gone_ms: number
  push_ms: number
  /** Shots fired (a swap costs nothing), and the chicks freed so far. */
  used: number
  freed: number
}
/**
 * Bubbles in a full row, their width, the rows' distance and the shooter's place (units); the last row that is no loss; the kinds of bubble
 * besides the colours (`FROZEN` + a colour is a frozen one); the levels there are.
 */
export const BUBBLES = { COLS: 10, D: 100, ROW: 87, AT: [500, 1_340] as const, LAST: 13, STONE: 6, BOMB: 7, RAINBOW: 8, CHICK: 9, FROZEN: 10, LEVELS: 50 }
/** A level's facts have `used` (the shots fired), from which the app scores the stars against `BubblesPuzzle.stars`. */
export const bubbles = arcade<BubblesPuzzle, BubblesState, { points: number; burst: number; best: number; used?: number }>('bubbles')

export interface TimberPuzzle {
  seed: number
  play_s: number
  step_ms: number
  faster_ms: number
  min_step_ms: number
}
export interface TimberPiece {
  k: number
  turns: number
  x: number
  y: number
}
export interface TimberState {
  /** Row by row from the top: the kind of piece a block came from, or null. */
  board: (number | null)[]
  piece: TimberPiece
  next: number
  /** Ticks since the last step down, of how many; and at rest. */
  since: number
  step: number
  rest: number
  dealt: number
  rows: number
  points: number
  laid: number
  /** The rows sawn away last, what was in them, and the play's ms (-1: none yet). */
  sawn: number[]
  sawn_board: (number | null)[]
  sawn_ms: number
  laid_ms: number
  dropped: number
}
/** The field, and the pieces: their blocks as [column, row] about the first, which they turn about (a quarter: [-row, column]). */
export const TIMBER = {
  COLS: 8,
  ROWS: 13,
  PIECES: [
    [[0, 0], [-1, 0], [1, 0]],
    [[0, 0], [1, 0], [0, 1]],
    [[0, 0], [1, 0], [0, 1], [1, 1]],
    [[0, 0], [-1, 0], [1, 0], [0, 1]],
    [[0, 0], [0, -1], [0, 1], [1, 1]],
    [[0, 0], [0, -1], [0, 1], [-1, 1]],
    [[0, 0], [-1, 0], [1, 0], [0, 1], [0, -1]],
    [[0, 0], [1, 0], [-1, 0], [1, -1], [-1, -1]],
    [[0, 0], [1, 0], [2, 0], [0, 1], [0, 2]],
  ] as [number, number][][],
}
export const timber = arcade<TimberPuzzle, TimberState, { points: number; rows: number; laid: number }>('timber')

/** Gem Mine: how hard a mine is (ticks, and thousandths of a square a tick). */
export interface MineHard {
  /** The monsters that come in all, the most at once and the ticks between two. */
  monsters: number
  most: number
  gap: number
  /** A monster's speed along a tunnel, and how often (%) it takes the best way. */
  speed: number
  smart: number
  /** The ticks between two turns into a digger (0: never), how long it stays one and its speed through earth. */
  dig_every: number
  dig_for: number
  dig_speed: number
  /** The ticks before the cube can shoot again, and those the monsters flee (0: no fruit). */
  charge: number
  feast: number
  /** Only the cube's lamp lights the mine: for the screen. */
  dark: boolean
}
export interface MinePuzzle {
  seed: number
  play_s: number
  lives: number
  /**
   * A level (1 to `MINE.LEVELS`, `settings.level`; the fields below are left out of the endless game's puzzle): one drawn mine, the same
   * everywhere (the seed is not read). `goal` are its gems; it ends `clear` (won) with the last gem or the last monster, or `lives`. `stars`: the
   * most lives lost (`MineState.used`) for three stars and for two.
   */
  level?: number
  goal?: number
  stars?: [number, number]
  /** The mine as it starts, row by row: `MineState.cells`' letters, and `$` a sack, `C` the cube's start, `B` the burrow, `F` the fruit's place. */
  mine?: { cells: string; hard: MineHard }
}
/** Who walks: on the square (`c`, `r`), `far` of the way (`MINE.CELL`) to the next one `way` (0 up, 1 right, 2 down, 3 left), `v` its speed this tick. */
export interface MineWalk {
  c: number
  r: number
  way: number
  far: number
  v: number
}
export interface MineSack {
  id: number
  c: number
  r: number
  /** How far off its square's middle a push has it yet, and how far down to the next square it fell (thousandths of a square). */
  x: number
  y: number
  /** The ticks it wobbled (of `MINE.WOBBLE`), its fall's speed (0: it stands) and the squares it fell. */
  wobble: number
  v: number
  fell: number
}
export interface MineMonster {
  id: number
  at: MineWalk
  /** Ticks (of `MINE.RISE`) before it is out of the burrow. */
  rise: number
  /** Ticks before it next turns into a digger, those it stands before it does (of `MINE.WARN`), and those it is one yet. */
  calm: number
  warn: number
  dig: number
}
export interface MineState {
  /** The mine's number in the endless game, from 0. */
  map: number
  hard: MineHard
  /**
   * The mine now, `MINE.COLS` × `MINE.ROWS` letters row by row: `.` earth, `_` open, `*` a gem in the earth and `o` one on an open square, `#` stone,
   * `K` and `k` a key in the earth and on an open square, `D` a door, `O` a portal (two or none), `~` a pool of lava.
   */
  cells: string
  /** Where the cube starts, the burrow, and where the fruit comes. */
  home: [number, number]
  burrow: [number, number]
  spot: [number, number]
  cube: MineWalk
  /** Whether it was ever turned in this life: until then it stands. */
  awake: boolean
  pushing: boolean
  /** The turn asked (-1: none) and the ticks it is kept. */
  wish: number
  wish_left: number
  sacks: MineSack[]
  /** The gold of burst sacks, and the ticks it lies yet (of `MINE.GOLD`). */
  gold: { c: number; r: number; left: number }[]
  monsters: MineMonster[]
  /** Monsters that came out, the ticks before the next, and those gone for good. */
  out: number
  due: number
  killed: number
  shot: { x: number; y: number; way: number } | null
  /** Ticks before the next shot (0: ready; of `hard.charge`), the shots made and the taps that had nowhere to shoot. */
  charge: number
  shots: number
  dry: number
  /** The pools of lava: how many squares each fills yet, and the ticks it has bubbled (it runs from `MINE.SEEP`). */
  pools: { c: number; r: number; left: number; warm: number }[]
  /** The tunnels' squares under lava, and for how long (of `MINE.WET` ticks). */
  wet: { c: number; r: number; age: number }[]
  /** The fruit: 0 not yet, 1 there, 2 eaten; the ticks the monsters flee yet, and those eaten in this one. */
  fruit: number
  feast: number
  eaten: number
  /** The gems in a row (of `MINE.ROW`), the ticks before the row breaks, and the rows made. */
  row: number
  row_left: number
  rows: number
  /** The gems collected, in all. */
  gems: number
  /** The endless game's points; in a level its gems. */
  points: number
  lives: number
  /** The lives lost, and given. */
  used: number
  saved: number
  /** A pause (after which a life, a mine or the play is over): its ticks left, and why: `monster`, `sack`, `lava` or `clear`; else ''. */
  pause: number
  why: string
  dice: number
}
/** The mine's size in squares and a square's side, and the ticks of its clocks (`MineState` names each). */
export const MINE = { COLS: 11, ROWS: 16, CELL: 1_000, LEVELS: 50, ROW: 8, WOBBLE: 200, RISE: 120, WARN: 130, GOLD: 2_400, SEEP: 140, WET: 1_500, DYING: 280, WON: 260 }
export const gemMine = arcade<MinePuzzle, MineState, { points: number; gems: number; mines: number; used?: number }>('gem_mine')

export interface PinballPuzzle {
  seed: number
  play_s: number
  w: number
  h: number
  balls: number
  layout: number
  /** The table, in units: walls `[x1, y1, x2, y2]`, bumpers and rollovers `[x, y, r]`, slings and bricks as walls (their widths: `PINBALL.SLING_R`, `BRICK_R`). */
  walls: [number, number, number, number][]
  /** Flaps that let the ball up and not back down. */
  gates: [number, number, number, number][]
  bumpers: [number, number, number][]
  slings: [number, number, number, number][]
  bricks: [number, number, number, number][]
  rollovers: [number, number, number][]
  posts: [number, number, number][]
}
export interface PinballState {
  /** The ball, in places (`PINBALL.FP` to the unit), and its speed in places a step. */
  ball: { x: number; y: number; vx: number; vy: number }
  /** On the plunger, and how long it has been pulled (ticks, of `PINBALL.CHARGE`). */
  plunger: boolean
  charge: number
  /** The halves held: 1 left, 2 right. */
  held: number
  /** Each flipper's lift, 0 to `PINBALL.SWING` (thousandths of a radian). */
  flip: [number, number]
  lit: [boolean, boolean, boolean]
  mult: number
  points: number
  /** Balls left, the one in play included. */
  balls: number
  /** The play's ms the ball save ends (-1: none). */
  save_until: number
  /** Each brick: 0 there, else the play's ms it went; the play's ms the bank was last built again (-1: never). */
  bricks: number[]
  bank_ms: number
  /** The play's ms each bumper and sling was last hit, and the multiplier last went up (-1: never). */
  bumper_ms: number[]
  sling_ms: number[]
  mult_ms: number
  bumps: number
  rolls: number
  broken: number
  banks: number
  saves: number
  lost: number
  kicks: number
  launches: number
}
/** The table's size (units), a place's fixed point, the ball and what is on the table, the flippers (pivot, length, radii at pivot and tip, rest angle and swing in mrad). */
export const PINBALL = {
  W: 1_000,
  H: 1_900,
  FP: 65_536,
  BALL: 24,
  BUMPER_R: 48,
  BRICK_R: 15,
  SLING_R: 9,
  /** The arch over the top: its middle and its radius. */
  ARCH: [505, 520, 475] as const,
  LANE: [947, 1_766] as const,
  CHARGE: 120,
  FLIPPERS: [[300, 1_640], [644, 1_640]] as const,
  FLIPPER_LEN: 140,
  FLIPPER_R: [26, 13] as const,
  REST_ANGLE: 490,
  SWING: 980,
}
export const pinball = arcade<PinballPuzzle, PinballState, { points: number; bricks: number; banks: number; mult: number; balls: number }>('pinball')

export interface GardenGolfPuzzle {
  seed: number
  play_s: number
  /** The screen's field (units): the camera follows the ball, so a pull is a vector in these. */
  w: number
  h: number
  /** The strokes to start with; for a level, the strokes it allows. */
  strokes: number
  /**
   * The level (1 to 50, `settings.level`), one hole that is the same everywhere (the seed is not read): sinking it ends the run `sunk`
   * (won), no strokes left with the ball at rest ends it `out`. Left out for the endless course (level 0).
   */
  level?: number
  /** A level's stars: the most strokes used (`GardenGolfState.used`, water counted) for three stars and for two. */
  stars?: [number, number]
}
/** Something that moves on the clock: 0 a windmill (two blades about x,y), 1 a gate and 2 a barrow (a bar sliding `amp` either way along x). */
export interface GardenGolfMover {
  k: number
  x: number
  y: number
  len: number
  r: number
  amp: number
  period: number
  phase: number
}
/**
 * One hole: its grid (`rows`, `GARDEN_GOLF.COLS` letters each, from the top at `y0`), tee, cup (units) and moving parts. The letters:
 * `h` hedge, `f` flower bed, `r` bridge rail (walls); `.` grass, `s` sand, `p` stone path, `~` water, `=` bridge planks, `i` ice (hardly
 * slows), `^ v < >` a booster (a strip that pushes a rolling ball up, down, left or right), `N S W E` a slope (a steady push to the
 * north, south, west or east), `o` a bumper (round, `GARDEN_GOLF.BUMP` units of radius: it knocks the ball away faster than it came), `1` to
 * `6` a tunnel's mouth (the two with one number are a pair: in at one, out of the other at the same speed). A level's `par` is its three-star strokes.
 */
export interface GardenGolfHole {
  n: number
  par: number
  garden: number
  y0: number
  rows: string[]
  tee: [number, number]
  cup: [number, number]
  movers: GardenGolfMover[]
}
export interface GardenGolfState {
  /** The hole before (while the camera leaves it), this one (`at`) and the next. */
  holes: GardenGolfHole[]
  at: number
  /** The ball and its speed (1/`FP` units; a speed a sub-step, four to a tick) and where its last putt began. */
  ball: [number, number]
  vel: [number, number]
  spot: [number, number]
  roll: number
  /** Strokes left, and used on this hole (water counted: a level's `stars` count these). */
  strokes: number
  used: number
  putts: number
  holes_sunk: number
  /** A finger pulling: the pull (units) the ball would go by, [0, 0] for none. */
  aiming: boolean
  from: [number, number]
  pull: [number, number]
  /** The play's ms of the last hole sunk (-1: none) and where its cup was; of the last splash and where; of the last putt. */
  sunk_ms: number
  sunk_at: [number, number]
  splash_ms: number
  splash_at: [number, number]
  putt_ms: number
  wait: number
  /** The tunnel mouth the ball came out of, as its cell (row * COLS + col) + 1, 0 for none: it stays out of that one until it has left it. */
  warp: number
}
/** A cell's side and the grid's size (units, cells), the ball's, the cup's and a bumper's radius, the levels there are, the fixed point, a full pull (units), the sub-steps of a tick. */
export const GARDEN_GOLF = { CELL: 40, COLS: 15, ROWS: 26, GAP: 120, BALL: 18, CUP: 22, BUMP: 17, LEVELS: 50, FP: 4096, FULL: 240, SUB: 4 }
export const gardenGolf = arcade<GardenGolfPuzzle, GardenGolfState, { holes: number; putts: number; strokes: number; used?: number }>('garden_golf')

/** A pad of Soft Landing (`LANDING.PADS` are its kinds): the middle of its top, half its width; a moving one swings `dx`, `dy` to either side once in `every` ms. */
export interface LandingPad {
  x: number
  y: number
  half: number
  kind: number
  ice?: number
  dx?: number
  dy?: number
  every?: number
}
/** A piece of the world, `wide` units from `x0`, all places the world's, `y` up. */
export interface LandingPart {
  n: number
  x0: number
  wide: number
  tall: number
  /** An index of `LANDING.WORLDS`. */
  world: number
  /** The ground's line, left edge to right; a cave's roof the same way (at `tall` where the sky is open); islands, closed outlines. */
  ground: [number, number][]
  roof?: [number, number][]
  rocks?: [number, number][][]
  pads: LandingPad[]
  /** Fuel cans. */
  cans?: [number, number][]
  /** Falling rocks: each shakes at `top` for `LANDING.SHAKE_MS`, then falls to `bottom`, once in `every` ms. */
  drops?: { x: number; top: number; bottom: number; every: number; phase: number }[]
  /** Draughts: a box (its middle across, its foot) and how hard it pushes. */
  fans?: { x: number; y: number; w: number; h: number; ax: number; ay: number }[]
  /** Gates: a post over its foot that slides up once the button is landed on (no `every`), or is open for the second half of every `every` ms. */
  gates?: { x: number; y: number; w: number; h: number; every?: number; phase?: number }[]
  /** The wind's push to the right (below 0 to the left); with `gust` (ms) it swings to the other side and back in that time. */
  wind?: number
  gust?: number
}
export interface LandingPuzzle {
  seed: number
  play_s: number
  lives: number
  /** A full tank (ticks of engine). */
  tank: number
  /**
   * A level (1 to `LANDING.LEVELS`, `settings.level`; these are left out of the endless game's puzzle): one hand-drawn part, the same everywhere
   * (the seed is not read). Resting on the pad with the flag, every friend aboard, ends it `clear`; the last ship lost ends it `crash`, or `out`
   * with an empty tank on a pad. `stars`: the most fuel spent (`LandingState.used`) for three stars and for two.
   */
  level?: number
  stars?: [number, number]
  part?: LandingPart
  /** Where the ship begins in the air; left out when it begins on its first pad. */
  air?: [number, number]
}
/**
 * Soft Landing's play. The input is the keys held, added up (`LANDING.KEYS`; 0: none). Places are in millionths of a unit (`LANDING.FINE`), `y` up;
 * speeds in thousandths of a unit a second; the tilt and its speed in thousandths of a degree, clockwise.
 */
export interface LandingState {
  x: number
  y: number
  vx: number
  vy: number
  turn: number
  spin: number
  keys: number
  /** The engine burns now. */
  burns: boolean
  /** The fuel left and all that was burnt (ticks of engine). */
  fuel: number
  burnt: number
  /** A level's fuel spent, in tenths of a second of engine; a rough landing adds 10 and a crash 50 (the stars count this). */
  used: number
  lives: number
  /** The pad stood on, and the one the next ship starts from (a part's `n` * 100 + its place in `pads`), or -1. */
  on: number
  home: number
  /** In the air, waiting for the first key. */
  asleep: boolean
  /** The engine was held while landing: it does nothing until it is let go. */
  cut: boolean
  /** Ticks at rest on the pad (`LANDING.REST` make a landing), and with no fuel. */
  rest: number
  stuck: number
  /** Ticks left of a crash, or of the joy at the flag (`won`). */
  wait: number
  won: boolean
  /** The pads landed on, the cans taken and the friends aboard (ids as `on`). */
  done: number[]
  cans: number[]
  aboard: number[]
  /** The play's ms of the gates' opening, the last touchdown, bump and crash (-1: none yet); whether the last touchdown was soft; the last bump's place (units). */
  open_ms: number
  down_ms: number
  bump_ms: number
  crash_ms: number
  soft: boolean
  bump: [number, number]
  /** The landings that counted, the soft ones in a row, the ships given back, the points and the last pad's (the endless game). */
  landed: number
  streak: number
  saved: number
  points: number
  gain: number
  /** The endless game's parts around the ship, left to right. */
  parts?: LandingPart[]
}
/**
 * The ship's body and how far its feet are under its middle (units); what a pad takes, coming down, along it (thousandths of a unit a second) and
 * tilted (thousandths of a degree), as a soft landing and at all; each world's gravity, air and engine; the falling rocks.
 */
export const LANDING = {
  FINE: 1_000_000,
  BODY: 24,
  FOOT: 32,
  LEVELS: 50,
  KEYS: { LEFT: 1, RIGHT: 2, ENGINE: 4 },
  PADS: { PLAIN: 0, GOAL: 1, FUEL: 2, FRIEND: 3, BUTTON: 4 },
  SOFT: [52_000, 28_000, 10_000] as const,
  SAFE: [100_000, 60_000, 24_000] as const,
  /** Moon, desert, ice, green, heavy, lava: gravity, the air's drag (thousandths a second) and the engine's push (units a second, each second). */
  WORLDS: [[50, 0, 135], [68, 60, 165], [60, 0, 150], [84, 260, 200], [128, 140, 285], [92, 60, 215]] as const,
  REST: 90,
  ROCK: 20,
  ROCK_PULL: 260,
  SHAKE_MS: 1_100,
  GATE_MS: 700,
  WRECK: 300,
  CHEER: 260,
}
export const softLanding = arcade<LandingPuzzle, LandingState, { points: number; landed: number; used?: number }>('soft_landing')
