/**
 * The arcade games played on a web page: the engine's rules (real WebAssembly on the web), the game's clock and the
 * touches, all on the page, so nothing leaves it per frame. The app draws the game (`scene`, its own: each app its
 * look) from each frame, and hears back only what it shows around the board (`onFrame`), each input (the log a
 * server replays), each tap or swipe (a haptic) and the end. The rules, the touches and the clock are the same
 * everywhere: they are what the server replays.
 */
import {
  type Arcade,
  BRICKS,
  READY_MS,
  type Run,
  TICK_MS,
  type Tap,
  type TimesUpPuzzle,
  type TimesUpState,
  brickBreaker,
  bubbles,
  engineReady,
  fruitJar,
  gardenGolf,
  gemMine,
  jumpy,
  keepUp,
  knifeThrow,
  laneRush,
  magnetMess,
  marbleRun,
  nightTrain,
  ninjaChop,
  piano,
  pinball,
  rampRoll,
  rhythm,
  ropeJump,
  skyCrane,
  slotSprint,
  snake,
  softLanding,
  swordBalance,
  tiltLab,
  timber,
  timesUp,
  towerStack,
  trampbox,
  zigZag,
} from '../arcade'
/**
 * What a touch does, one line each:
 * - `tap`: a tap is the game's one input (0).
 * - `swipe`: a swipe turns (0 up, 1 right, 2 down, 3 left).
 * - `turn`: a swipe turns as `swipe` (a finger that stays down turns again only for a longer, clearer stroke), and a short tap is 4.
 * - `drag`: the paddle moves by as much as the finger, on a field as wide as the canvas (Brick Breaker, 0 to 250).
 * - `side`: a tap on the canvas's left half is 0, on its right half 1.
 * - `slide`: the piece's `x` moves by as much as the finger, in field units (the puzzle's `w`, `h`); the value is `x`.
 * - `steer`: the same in 2D, the piece's `x` and `y`; the value is `x + y * 10_000`.
 * - `point`: a tap at a place of the field; the value is `x + y * 10_000`.
 * - `drop`: a finger down holds the piece over its place (the value is `x`), and up lets it go there (`x + 10_000`).
 * - `aim`: a finger down points (`-(x + y * 10_000) - 1`), and up shoots there (`x + y * 10_000`).
 * - `nudge`: a tap turns the piece (0), a drag moves it a step at a time (1 left, 2 right), a flick down drops it (3).
 * - `slash`: a stroke through the field, a point every 40 ms and 8 px at least (`x + y * 10_000`), its first
 *   `-(x + y * 10_000) - 1`: a negative number starts a stroke.
 * - `hold`: a finger down anywhere is 1, up (or lost) is 0 (not a tap for haptics). Keys: Space or ArrowUp.
 * - `steer-hold`: a finger down on the canvas's left half is 1, on its right half 2, up is 0; moving across the middle
 *   switches. Keys: ArrowLeft (1) and ArrowRight (2).
 * - `flip`: each finger holds the half of the canvas it is on, as many fingers as there are: the value is the halves held
 *   (1 left, 2 right, 3 both, 0 none). Keys: ArrowLeft (1), ArrowRight (2), Space (both).
 * - `pilot`: each finger holds the part of the canvas it is on, as many fingers as there are: the value is what they hold added up (1 the left side,
 *   2 the right side, 4 the middle; the middle reaches a little into the sides, and a finger there holds both). Keys: ArrowLeft (1),
 *   ArrowRight (2), Space or ArrowUp (4).
 * - `tilt`: the tilt `tx`, `ty` (-100 to 100 each, x to the right, y down the screen) as `(tx + 100) + (ty + 100) * 1000`
 *   (100100 is level), at most every 50 ms and when it changed by 2 or more, and level when a drag ends. From the
 *   phone's motion sensor, else a drag (a quarter of the canvas's width is full tilt): `onTilt` says which. Keys: the
 *   arrows, held, are +-100 on their axis.
 * A game with a field has `w` and `h` (whole units, under 10,000) in its puzzle, and its scene fits the field with
 * `fieldFit`, as the touches do.
 */
export type Touch =
  | 'tap'
  | 'swipe'
  | 'turn'
  | 'drag'
  | 'side'
  | 'slide'
  | 'steer'
  | 'point'
  | 'drop'
  | 'aim'
  | 'nudge'
  | 'slash'
  | 'hold'
  | 'steer-hold'
  | 'flip'
  | 'pilot'
  | 'tilt'

/** A field of `w` × `h` units fitted whole into a canvas, centred: its scale (pixels a unit) and its top left corner. */
export function fieldFit(canvasWidth: number, canvasHeight: number, w: number, h: number) {
  const scale = Math.min(canvasWidth / w, canvasHeight / h)
  return { scale, left: (canvasWidth - w * scale) / 2, top: (canvasHeight - h * scale) / 2 }
}

/** Each game: its rules and what a touch does (`Touch`). */
const GAMES = {
  tower_stack: { rules: towerStack, touch: 'tap' },
  knife_throw: { rules: knifeThrow, touch: 'tap' },
  times_up: { rules: timesUp, touch: 'tap' },
  snake: { rules: snake, touch: 'swipe' },
  brick_breaker: { rules: brickBreaker, touch: 'drag' },
  zig_zag: { rules: zigZag, touch: 'tap' },
  ramp_roll: { rules: rampRoll, touch: 'slide' },
  magnet_mess: { rules: magnetMess, touch: 'steer' },
  lane_rush: { rules: laneRush, touch: 'side' },
  rope_jump: { rules: ropeJump, touch: 'tap' },
  piano: { rules: piano, touch: 'point' },
  ninja_chop: { rules: ninjaChop, touch: 'slash' },
  slot_sprint: { rules: slotSprint, touch: 'hold' },
  jumpy: { rules: jumpy, touch: 'steer-hold' },
  sword_balance: { rules: swordBalance, touch: 'slide' },
  trampbox: { rules: trampbox, touch: 'slide' },
  rhythm: { rules: rhythm, touch: 'point' },
  keep_up: { rules: keepUp, touch: 'point' },
  tilt_lab: { rules: tiltLab, touch: 'tilt' },
  marble_run: { rules: marbleRun, touch: 'point' },
  sky_crane: { rules: skyCrane, touch: 'tap' },
  fruit_jar: { rules: fruitJar, touch: 'drop' },
  night_train: { rules: nightTrain, touch: 'swipe' },
  bubbles: { rules: bubbles, touch: 'aim' },
  timber: { rules: timber, touch: 'nudge' },
  garden_golf: { rules: gardenGolf, touch: 'aim' },
  gem_mine: { rules: gemMine, touch: 'turn' },
  soft_landing: { rules: softLanding, touch: 'pilot' },
  pinball: { rules: pinball, touch: 'flip' },
} as const satisfies Record<string, { rules: unknown; touch: Touch }>

export type ArcadeKey = keyof typeof GAMES
/** A game's state in the engine. */
export type StateOf<K extends ArcadeKey> = (typeof GAMES)[K]['rules'] extends Arcade<any, infer G, any> ? G : never

/**
 * The keys a game takes (`press`, and `release` as one comes up): Space and Enter tap; the arrows turn the snake, take a
 * side, or move a paddle or piece. The games that hold take them held: Space or ArrowUp (`hold`), the left and right
 * arrows (`steer-hold`), the four arrows (`tilt`), the left and right arrows and Space or ArrowUp (`pilot`).
 */
export const KEYS: Record<ArcadeKey, readonly string[]> = {
  tower_stack: [' ', 'Enter'],
  knife_throw: [' ', 'Enter'],
  times_up: [' ', 'Enter'],
  snake: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  brick_breaker: ['ArrowLeft', 'ArrowRight'],
  zig_zag: [' ', 'Enter'],
  ramp_roll: ['ArrowLeft', 'ArrowRight'],
  magnet_mess: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  lane_rush: ['ArrowLeft', 'ArrowRight'],
  rope_jump: [' ', 'Enter'],
  piano: [],
  ninja_chop: [],
  slot_sprint: [' ', 'ArrowUp'],
  jumpy: ['ArrowLeft', 'ArrowRight'],
  sword_balance: ['ArrowLeft', 'ArrowRight'],
  trampbox: ['ArrowLeft', 'ArrowRight'],
  rhythm: [],
  keep_up: [],
  tilt_lab: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  marble_run: [],
  sky_crane: [' ', 'Enter'],
  fruit_jar: [],
  night_train: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  bubbles: [],
  timber: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  garden_golf: [],
  gem_mine: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft', ' '],
  soft_landing: ['ArrowLeft', 'ArrowRight', 'ArrowUp', ' '],
  pinball: ['ArrowLeft', 'ArrowRight', ' '],
}

/** A swipe this long (CSS pixels) turns the snake. */
const SWIPE = 10
/** `turn`: the same finger turns again after this far (CSS pixels), this much more one way than the other; a tap is shorter than this (ms). */
const AGAIN = 26
const CLEAR = 1.5
const TAP_MS = 350
/** A piece moves a step for each so many CSS pixels of a drag; a flick down is this long, this quick (ms). */
const NUDGE = 30
const FLICK = 60
const FLICK_MS = 260
/** The paddle's or piece's place goes to the engine at most this often while dragging (the log's size). */
const SEND_MS = 40
/** An arrow key moves the paddle this many of the engine's steps. */
const KEY_STEPS = 12
/** A stroke's next point goes at most this often, and only after the finger moved this far (CSS pixels). */
const SLASH_MS = 40
const SLASH_PX = 8
/** A place of the field as one number: `x + y * PLACE`. */
const PLACE = 10_000
/** An arrow key moves a slid or steered piece this share of the field: 1/20. */
const KEY_SHARE = 20
/** A frame this long after the last (ms) is one the page slept through (the app in the background): the player's own clock stood still. */
const SLEPT_MS = 400
/** A tilt goes to the engine at most this often (ms) and only once it changed by this much (of 100). */
const TILT_MS = 50
const TILT_STEP = 2
/** The phone tilted this many degrees from where it was first held, or a drag a quarter of the canvas's width, is full tilt. */
const TILT_DEG = 45
const TILT_DRAG = 4
/** `pilot`: the sides reach this far in from the canvas's edges, and the middle begins this far in (shares of its width): between the two a finger holds both. */
const PILOT = { side: 0.36, middle: 0.27 }
/** The tilt as the input: `(tx + 100) + (ty + 100) * 1000`; level is `LEVEL`. */
const tiltValue = (tx: number, ty: number) => tx + 100 + (ty + 100) * 1000
const LEVEL = tiltValue(0, 0)
/** A phone that sent no motion by now has none: a drag is its tilt (ms). */
const PROBE_MS = 600
/** Time's Up's round shown (1 first), the bar's level (1 at the line), whether it shows, and the last tap's offset. */
export interface Tube {
  round: number
  level: number
  showing: boolean
  /** The last tap's offset (ms, early below 0), null for a miss; undefined before a tap. */
  off: number | null | undefined
}

/** Time's Up's tube at `ms` on the game's clock. */
export function tubeOf(puzzle: TimesUpPuzzle, s: TimesUpState, ms: number): Tube {
  const done = s.done_ms !== null
  const index = done ? s.round - 1 : s.round
  const round = puzzle.rounds[Math.min(index, puzzle.rounds.length - 1)]
  const off = done ? s.offs[s.offs.length - 1] : undefined
  let level = 0
  let showing = true
  if (round && done) {
    level = off === null || off === undefined ? 1 : (round.fill_ms + off) / round.fill_ms
  } else if (round) {
    const into = ms - READY_MS - s.begun_ms - puzzle.lead_ms
    level = Math.max(0, into / round.fill_ms)
    showing = into < round.show_ms
  }
  return { round: Math.min(index + 1, puzzle.rounds.length), level, showing, off }
}

/** One frame played: the engine's state at `ms` on the game's clock, and Time's Up's tube. */
export interface Played<G = any> {
  run: Run<G>
  ms: number
  /** "Get ready": nothing moves yet, at the start or as a play left before goes on. */
  ready: boolean
  tube: Tube | null
}

/** What the app's scene draws each frame: the puzzle and the frame played. */
export interface Frame<G = any> extends Played<G> {
  puzzle: unknown
  /** `aim` games: where the finger is now while it is down (field units, not rounded). The engine hears of it only every
   * `SEND_MS`: an aim drawn from here follows the finger at every frame. */
  finger: { x: number; y: number } | null
}

/**
 * A game drawn on the canvas, the app's own: sized with it, drawn each frame, let go at the end. Brick Breaker's drag
 * reads the canvas's width as the field's (`BRICKS.W`): its scene draws the field that wide. A game with a field
 * (`w` × `h` in its puzzle) is touched by `fieldFit`'s map: its scene draws the field as `fieldFit` places it.
 */
export interface Scene<G = any> {
  resize: (width: number, height: number) => void
  draw: (frame: Frame<G>) => void
  dispose: () => void
}

/** Makes a game's scene on the canvas. */
export type SceneMaker<G = any> = (canvas: HTMLCanvasElement) => Scene<G>

export interface PlayOptions<K extends ArcadeKey = ArcadeKey> {
  game: K
  /** The engine's puzzle (its `make`). */
  puzzle: unknown
  /** The app's scene for the game: how it looks. */
  scene: SceneMaker<StateOf<K>>
  /**
   * The game's clock (ms since its start), the app's; it is read from the first frame. None: the player's own, which
   * starts with the first frame and stands still while `pause`d.
   */
  clock?: () => number
  /** The player's own clock held from the start (the rules open). */
  paused?: boolean
  /** A play left before, to go on with; it stands for `READY_MS` first. The log of its inputs is not kept: for a game no server replays. */
  from?: Run<StateOf<K>>
  /** Inputs made before (a reload): replayed first, so the game goes on where it was. */
  taps?: readonly Tap[]
  /** Each new input as it goes to the engine: the log a server replays. */
  onInput?: (tap: Tap) => void
  /** Each frame, on the page. */
  onFrame?: (played: Played<StateOf<K>>) => void
  /** A tap (a side, a point or a drop too) or a swipe that counted (a drag, slide, steer, slash, hold or tilt isn't one). */
  onTap?: () => void
  /** `tilt` games: where the tilt comes from, said as soon as it is known and again if it changes: the phone's motion or a drag. */
  onTilt?: (source: 'phone' | 'drag') => void
  /** The game over: its last frame. */
  onEnd?: (played: Played<StateOf<K>>) => void
  /** Something broke (the game stops). */
  onError?: (error: unknown) => void
}

export interface Player {
  /** A key the app gives the game (one of its `KEYS`; it decides when keys are the game's). */
  press: (key: string) => void
  /** A key the app gave (`press`) came up: it matters to the games that hold (`hold`, `steer-hold`, `tilt`). */
  release: (key: string) => void
  /** The player's own clock held (the rules open over the game), or going again. */
  pause: (on: boolean) => void
  /** Done: the loop, the touches, the scene and the engine's game let go. */
  stop: () => void
}

/**
 * Plays `game` on `canvas`, which takes its touches: once the engine has loaded, the inputs made before are replayed,
 * and each frame moves the game on to the clock in the engine (only the clock and an input go in) and draws it.
 */
export function play<K extends ArcadeKey>(canvas: HTMLCanvasElement, options: PlayOptions<K>): Player {
  const { game, puzzle } = options
  const own = GAMES[game]
  const rules = own.rules as Arcade<unknown, any, unknown>
  const touch = own.touch as Touch
  let live: ReturnType<typeof rules.open> | null = null
  let scene: Scene<any> | null = null
  let run: Run<any> | null = null
  let ms = (options.from?.tick ?? 0) * TICK_MS
  /** A play that goes on waits this long yet (ms). */
  let wait = options.from ? READY_MS : 0
  let last = performance.now()
  let paused = !!options.paused
  let done = false
  let frame = 0
  /** Held, and drawn since: nothing to draw until it goes on (or its canvas changes size). */
  let still = false

  const fail = (error: unknown) => {
    stop()
    options.onError?.(error)
  }

  /** The clock moved on to now: the app's, or the player's own unless held. It never goes back. */
  const advance = () => {
    if (options.clock) {
      ms = Math.max(ms, options.clock())
      return
    }
    const now = performance.now()
    const dt = now - last
    last = now
    if (paused || dt >= SLEPT_MS) return
    if (wait > 0) wait -= dt
    else ms += dt
  }

  /** Where the finger aims, for the scene (`Frame.finger`). */
  let aimed: Frame['finger'] = null
  /** The game moved on to the clock with the input `move`, drawn and told unless the next frame will (`seen`); at its end, `onEnd`. */
  const step = (move: number | null, seen = true) => {
    if (!live || done) return
    try {
      const at = Math.round(ms)
      if (move !== null) options.onInput?.({ t_ms: at, cell: 0, value: move })
      const out = live.step(move, at)
      run = out.state
      const tube = game === 'times_up' ? tubeOf(puzzle as TimesUpPuzzle, out.state.game as TimesUpState, at) : null
      const played = { run: out.state, ms: at, ready: ms < READY_MS || wait > 0, tube }
      if (seen || out.finished) {
        scene?.draw({ ...played, puzzle, finger: aimed })
        options.onFrame?.(played)
      }
      if (!out.finished) return
      done = true
      cancelAnimationFrame(frame)
      options.onEnd?.(played)
    } catch (error) {
      fail(error)
    }
  }

  // The touches that hold (`hold`, `steer-hold`, `tilt`) keep what the finger (or key, or phone) wants and what the engine
  // was last given: it is given the change at once, but not in "get ready" (the engine takes no input then): it goes in
  // with the first frame after.
  const holding = touch === 'hold' || touch === 'steer-hold' || touch === 'flip' || touch === 'pilot' || touch === 'tilt'
  const REST = touch === 'tilt' ? LEVEL : 0
  let given = REST
  let wanted = REST
  const due = () => wanted !== given && ms >= READY_MS + TICK_MS
  const hold = (value: number) => {
    wanted = value
    if (!live || done) return
    advance()
    if (!due()) return
    given = wanted
    step(wanted)
  }

  const loop = () => {
    if (paused && still && !options.clock) {
      frame = requestAnimationFrame(loop)
      return
    }
    still = paused
    advance()
    if (holding && due()) {
      given = wanted
      step(wanted)
    } else {
      step(null)
    }
    if (!done) frame = requestAnimationFrame(loop)
  }

  const input = (value: number, tapped: boolean) => {
    if (!live || done) return
    advance()
    if (wait > 0) return
    if (tapped) options.onTap?.()
    step(value)
  }

  // The touches (`Touch`): a tap at once; a swipe turns the snake once it is long enough; a drag moves the paddle by
  // as much as the finger moves, a slide or a steer a piece of the field; a side, a point and a slash read where the
  // finger is on the field (`fieldFit`).
  const { w: fieldW = 1, h: fieldH = 1 } = puzzle as { w?: number; h?: number }
  const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n))
  let from = { x: 0, y: 0 }
  let grab = { x: 0, y: 0, paddle: 0, piece: { x: 0, y: 0 } }
  let finger = { x: 0, y: 0 }
  let held = false
  /** The way this finger last swiped: going on the same way is no new swipe. */
  let swiped = -1
  /** When it went down, by the event's own clock: a slow frame makes no tap longer. */
  let downAt = 0
  let sent = { value: -1, at: 0 }
  /** The paddle's or a piece's value to the engine: only if it changed, and at most every `SEND_MS` unless forced. */
  const send = (value: number, force: boolean) => {
    const now = performance.now()
    if (value === sent.value || (!force && now - sent.at < SEND_MS)) return
    sent = { value, at: now }
    input(value, false)
  }
  const paddleNow = () => (run?.game as { paddle?: number } | undefined)?.paddle ?? BRICKS.W / 2
  const paddleTo = (middle: number, force: boolean) => send(clamp(Math.round(middle / BRICKS.STEP), 0, 250), force)
  const scale = () => canvas.clientWidth / BRICKS.W
  /** The field as it fits the canvas now. */
  const fieldNow = () => fieldFit(Math.max(1, canvas.clientWidth), Math.max(1, canvas.clientHeight), fieldW, fieldH)
  /** The field's place under a point of the page, held to the field. */
  const spotOf = (clientX: number, clientY: number) => {
    const rect = canvas.getBoundingClientRect()
    const field = fieldNow()
    return { x: clamp((clientX - rect.left - field.left) / field.scale, 0, fieldW - 1), y: clamp((clientY - rect.top - field.top) / field.scale, 0, fieldH - 1) }
  }
  /** The field's unit under a point of the page as one number (`x + y * PLACE`): rounded, held to the field. */
  const placeOf = (clientX: number, clientY: number) => {
    const { x, y } = spotOf(clientX, clientY)
    return Math.round(x) + Math.round(y) * PLACE
  }
  /** The piece the game keeps (`x`, `y` in field units). */
  const pieceNow = () => {
    const g = run?.game as { x?: number; y?: number } | undefined
    return { x: g?.x ?? fieldW / 2, y: g?.y ?? fieldH / 2 }
  }
  /** The piece at (`x`, `y`) in field units, as the input: its `x` (slide) or `x + y * PLACE` (steer). */
  const pieceTo = (x: number, y: number, force: boolean) => {
    const px = clamp(Math.round(x), 0, fieldW - 1)
    send(touch === 'slide' ? px : px + clamp(Math.round(y), 0, fieldH - 1) * PLACE, force)
  }
  /** The piece moved by as much as the finger has since it went down. */
  const follow = (force: boolean) => {
    const unit = fieldNow().scale
    pieceTo(grab.piece.x + (finger.x - grab.x) / unit, grab.piece.y + (finger.y - grab.y) / unit, force)
  }
  // A stroke: the last point sent, and where on the page and when.
  let stroke = { place: -1, x: 0, y: 0, at: 0 }
  const strokeTo = (place: number) => {
    stroke = { place, x: finger.x, y: finger.y, at: performance.now() }
    input(place, false)
  }
  // The finger that is down (a second one is no input to the touches that hold), and the side of the canvas it is on.
  let pointer = -1
  const sideOf = (clientX: number) => {
    const rect = canvas.getBoundingClientRect()
    return clientX - rect.left < rect.width / 2 ? 1 : 2
  }
  // The tilt: from the phone's motion (its first beta is level) or, with none, a drag; keys are +-100 on their axis.
  let tiltFrom: 'phone' | 'drag' | null = null
  let restBeta: number | null = null
  let tiltSent = { tx: 0, ty: 0, at: -Infinity }
  let tiltLater = { tx: 0, ty: 0 }
  let tiltTimer: ReturnType<typeof setTimeout> | undefined
  let probe: ReturnType<typeof setTimeout> | undefined
  /** `n` of `full` as a tilt: -100 to 100. */
  const percent = (n: number, full: number) => clamp(Math.round((n / full) * 100), -100, 100)
  const tiltIs = (source: 'phone' | 'drag') => {
    if (tiltFrom === source) return
    tiltFrom = source
    options.onTilt?.(source)
  }
  /** The tilt to the engine: at most every `TILT_MS`, once it changed by `TILT_STEP`; `force` sends a change at once. */
  const tiltTo = (tx: number, ty: number, force: boolean) => {
    tiltLater = { tx, ty }
    const moved = Math.max(Math.abs(tx - tiltSent.tx), Math.abs(ty - tiltSent.ty))
    if (moved === 0) return
    const wait = tiltSent.at + TILT_MS - performance.now()
    if (!force && (moved < TILT_STEP || wait > 0)) {
      // the last of a quick run of tilts still goes, once the wait is over
      if (moved >= TILT_STEP && tiltTimer === undefined) {
        tiltTimer = setTimeout(() => {
          tiltTimer = undefined
          tiltTo(tiltLater.tx, tiltLater.ty, false)
        }, wait)
      }
      return
    }
    tiltSent = { tx, ty, at: performance.now() }
    hold(tiltValue(tx, ty))
  }
  const motion = (e: DeviceOrientationEvent) => {
    if (e.gamma === null || e.beta === null) return
    tiltIs('phone')
    restBeta ??= e.beta
    tiltTo(percent(e.gamma, TILT_DEG), percent(e.beta - restBeta, TILT_DEG), false)
  }
  /** An iPhone asks before it gives its motion: this must be inside a touch. */
  let asked = 0
  let asking = false
  const motionApi = () => (globalThis as any).DeviceOrientationEvent as { requestPermission?: () => Promise<string> } | undefined
  const askMotion = () => {
    const sensor = motionApi()
    const ask = sensor?.requestPermission
    if (touch !== 'tilt' || typeof ask !== 'function' || asking || asked < 0 || asked > 1) return
    asked += 1
    asking = true
    ask
      .call(sensor)
      .then((answer) => {
        asking = false
        asked = -1
        if (answer !== 'granted') tiltIs('drag')
      })
      // not inside a touch the browser takes: it is asked again on the next one, then it is a drag
      .catch(() => {
        asking = false
        if (asked > 1) tiltIs('drag')
      })
  }
  const keysDown: string[] = []
  // `flip` and `pilot`: what each finger on the canvas holds, and what the keys hold, as one number
  const many = touch === 'flip' || touch === 'pilot'
  const fingers = new Map<number, number>()
  /** What a finger there holds: a half of the canvas (`flip`), or its sides and middle (`pilot`). */
  const heldAt = (clientX: number) => {
    if (touch === 'flip') return sideOf(clientX)
    const rect = canvas.getBoundingClientRect()
    const at = (clientX - rect.left) / Math.max(1, rect.width)
    const edge = Math.min(at, 1 - at)
    return (edge < PILOT.side ? (at < 0.5 ? 1 : 2) : 0) | (edge >= PILOT.middle ? 4 : 0)
  }
  const manyValue = () => {
    let value = keysDown.includes(' ') ? (touch === 'flip' ? 3 : 4) : 0
    if (keysDown.includes('ArrowUp')) value |= 4
    if (keysDown.includes('ArrowLeft')) value |= 1
    if (keysDown.includes('ArrowRight')) value |= 2
    for (const side of fingers.values()) value |= side
    return value
  }
  /** The held keys' wish: Space or ArrowUp (1), the last arrow of left and right (1, 2), the arrows' tilt. */
  const keysHold = () => {
    if (many) return hold(manyValue())
    if (held) return
    if (touch === 'hold') return hold(keysDown.length > 0 ? 1 : 0)
    if (touch === 'steer-hold') {
      const key = keysDown[keysDown.length - 1]
      return hold(key === 'ArrowLeft' ? 1 : key === 'ArrowRight' ? 2 : 0)
    }
    const axis = (minus: string, plus: string) => (keysDown.includes(plus) ? 100 : 0) - (keysDown.includes(minus) ? 100 : 0)
    tiltTo(axis('ArrowLeft', 'ArrowRight'), axis('ArrowUp', 'ArrowDown'), true)
  }
  /** A drag of a piece: whether it did something (then it is no tap), and since when this way down goes. */
  let nudged = { at: 0, done: false }
  const nudge = (e: PointerEvent) => {
    const [dx, dy] = [e.clientX - from.x, e.clientY - from.y]
    if (Math.abs(dx) >= NUDGE && Math.abs(dx) > Math.abs(dy)) {
      // one step for each so far, and on from there
      for (let far = Math.abs(dx); far >= NUDGE; far -= NUDGE) input(dx < 0 ? 1 : 2, false)
      from = { x: e.clientX, y: e.clientY }
      nudged = { at: performance.now(), done: true }
    } else if (dy >= FLICK) {
      if (performance.now() - nudged.at <= FLICK_MS) {
        input(3, true)
        // the next piece is another finger's
        held = false
      }
      from = { x: e.clientX, y: e.clientY }
      nudged = { at: performance.now(), done: true }
    } else if (Math.hypot(dx, dy) > SWIPE) nudged.done = true
  }
  const down = (e: PointerEvent) => {
    e.preventDefault()
    if (many) {
      canvas.setPointerCapture?.(e.pointerId)
      fingers.set(e.pointerId, heldAt(e.clientX))
      return hold(manyValue())
    }
    if (holding && held) return
    held = true
    swiped = -1
    downAt = e.timeStamp
    pointer = e.pointerId
    canvas.setPointerCapture?.(e.pointerId)
    from = { x: e.clientX, y: e.clientY }
    finger = from
    grab = { x: e.clientX, y: e.clientY, paddle: paddleNow(), piece: pieceNow() }
    if (touch === 'hold') hold(1)
    if (touch === 'steer-hold') hold(sideOf(e.clientX))
    if (touch === 'tilt') {
      askMotion()
      // no motion by the first touch, and none to ask for: a drag it is
      if (tiltFrom === null && asked === 0) tiltIs('drag')
    }
    if (touch === 'tap') input(0, true)
    if (touch === 'side') {
      const rect = canvas.getBoundingClientRect()
      input(e.clientX - rect.left < rect.width / 2 ? 0 : 1, true)
    }
    if (touch === 'point') input(placeOf(e.clientX, e.clientY), true)
    if (touch === 'drop') send(placeOf(e.clientX, e.clientY) % PLACE, true)
    if (touch === 'aim') {
      aimed = spotOf(e.clientX, e.clientY)
      send(-placeOf(e.clientX, e.clientY) - 1, true)
    }
    nudged = { at: performance.now(), done: false }
    if (touch === 'slash') {
      const place = placeOf(e.clientX, e.clientY)
      input(-place - 1, false)
      stroke = { place, x: e.clientX, y: e.clientY, at: performance.now() }
    }
  }
  const move = (e: PointerEvent) => {
    if (many) {
      if (!fingers.has(e.pointerId)) return
      fingers.set(e.pointerId, heldAt(e.clientX))
      return hold(manyValue())
    }
    if (!held || ((holding || touch === 'turn') && e.pointerId !== pointer)) return
    finger = { x: e.clientX, y: e.clientY }
    if (touch === 'steer-hold') return hold(sideOf(e.clientX))
    if (touch === 'tilt') {
      if (tiltFrom === 'phone') return
      const full = Math.max(1, canvas.clientWidth) / TILT_DRAG
      return tiltTo(percent(e.clientX - from.x, full), percent(e.clientY - from.y, full), false)
    }
    if (touch === 'drag') return paddleTo(grab.paddle + (e.clientX - grab.x) / scale(), false)
    if (touch === 'slide' || touch === 'steer') return follow(false)
    if (touch === 'drop') return send(placeOf(e.clientX, e.clientY) % PLACE, false)
    if (touch === 'aim') {
      // drawn from the finger by the next frame, not here too
      aimed = spotOf(e.clientX, e.clientY)
      const value = -placeOf(e.clientX, e.clientY) - 1
      const now = performance.now()
      if (value === sent.value || now - sent.at < SEND_MS) return
      sent = { value, at: now }
      advance()
      return step(value, false)
    }
    if (touch === 'nudge') return nudge(e)
    if (touch === 'slash') {
      const far = Math.hypot(e.clientX - stroke.x, e.clientY - stroke.y) >= SLASH_PX
      if (far && performance.now() - stroke.at >= SLASH_MS) strokeTo(placeOf(e.clientX, e.clientY))
      return
    }
    if (touch !== 'swipe' && touch !== 'turn') return
    const dx = e.clientX - from.x
    const dy = e.clientY - from.y
    const [far, near] = Math.abs(dx) > Math.abs(dy) ? [Math.abs(dx), Math.abs(dy)] : [Math.abs(dy), Math.abs(dx)]
    const again = touch === 'turn' && swiped >= 0
    if (far < (again ? AGAIN : SWIPE)) return
    from = { x: e.clientX, y: e.clientY }
    if (again && far < near * CLEAR) return
    const way = Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 1 : 3) : dy > 0 ? 2 : 0
    if (way === swiped) return
    swiped = way
    input(way, true)
  }
  const up = (e: PointerEvent) => {
    if (many) {
      fingers.delete(e.pointerId)
      return hold(manyValue())
    }
    if (!held || ((holding || touch === 'turn') && e.pointerId !== pointer)) return
    held = false
    aimed = null
    if (touch === 'turn' && swiped < 0 && e.type === 'pointerup' && e.timeStamp - downAt < TAP_MS) input(4, true)
    if (touch === 'hold' || touch === 'steer-hold') hold(0)
    if (touch === 'tilt') {
      askMotion()
      if (tiltFrom !== 'phone') tiltTo(0, 0, true)
    }
    if (touch === 'drag') paddleTo(grab.paddle + (e.clientX - grab.x) / scale(), true)
    if (touch === 'slide' || touch === 'steer') follow(true)
    // a finger the phone took away (a call, the notifications) lets nothing go
    if (touch === 'drop' && e.type === 'pointerup') input((placeOf(e.clientX, e.clientY) % PLACE) + PLACE, true)
    if (touch === 'aim' && e.type === 'pointerup') input(placeOf(e.clientX, e.clientY), true)
    // a finger the phone took away puts the pull away: a place off the field
    if (touch === 'aim' && e.type !== 'pointerup') input(PLACE - 1, true)
    if (touch === 'nudge' && e.type === 'pointerup' && !nudged.done) input(0, true)
    if (touch === 'slash') {
      const place = placeOf(finger.x, finger.y)
      if (place !== stroke.place) strokeTo(place)
    }
  }
  canvas.style.touchAction = 'none'
  canvas.addEventListener('pointerdown', down)
  canvas.addEventListener('pointermove', move)
  canvas.addEventListener('pointerup', up)
  canvas.addEventListener('pointercancel', up)
  if (touch === 'tilt') {
    window.addEventListener('deviceorientation', motion)
    // The phone's tilt only once its motion arrives (an iPhone's once allowed, at a touch; a laptop's
    // Chrome asks too, with no sensor): until then, and with none, a drag is the tilt.
    probe = setTimeout(() => {
      if (tiltFrom === null) tiltIs('drag')
    }, PROBE_MS)
  }

  const fit = () => {
    still = false
    scene?.resize(Math.max(1, canvas.clientWidth), Math.max(1, canvas.clientHeight))
  }
  const sized = new ResizeObserver(fit)

  let stopped = false
  function stop() {
    if (stopped) return
    stopped = true
    done = true
    cancelAnimationFrame(frame)
    sized.disconnect()
    canvas.removeEventListener('pointerdown', down)
    canvas.removeEventListener('pointermove', move)
    canvas.removeEventListener('pointerup', up)
    canvas.removeEventListener('pointercancel', up)
    window.removeEventListener('deviceorientation', motion)
    clearTimeout(probe)
    clearTimeout(tiltTimer)
    scene?.dispose()
    scene = null
    live?.close()
    live = null
  }

  engineReady
    .then(() => {
      if (stopped) return
      scene = options.scene(canvas)
      fit()
      sized.observe(canvas)
      live = rules.open(puzzle, options.from)
      run = live.first
      for (const tap of options.taps ?? []) {
        if (tap.cell !== 0) continue
        ms = Math.max(ms, tap.t_ms)
        given = tap.value
        if (live.step(tap.value, tap.t_ms).finished) break
      }
      last = performance.now()
      advance()
      step(null)
      if (!done) frame = requestAnimationFrame(loop)
    })
    .catch(fail)

  return {
    press(key) {
      if (!KEYS[game].includes(key)) return
      if (holding) {
        if (!keysDown.includes(key)) keysDown.push(key)
        return keysHold()
      }
      if (touch === 'tap') return input(0, true)
      if (touch === 'turn' && key === ' ') return input(4, true)
      if (touch === 'swipe' || touch === 'turn') return input(['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'].indexOf(key), true)
      if (touch === 'nudge') return input([0, 2, 3, 1][['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'].indexOf(key)]!, true)
      if (touch === 'side') return input(key === 'ArrowLeft' ? 0 : 1, true)
      if (touch === 'slide' || touch === 'steer') {
        // a step of the field's 1/20 along the arrow
        const piece = pieceNow()
        const step = (size: number) => Math.max(1, Math.round(size / KEY_SHARE))
        const dx = key === 'ArrowLeft' ? -1 : key === 'ArrowRight' ? 1 : 0
        const dy = key === 'ArrowUp' ? -1 : key === 'ArrowDown' ? 1 : 0
        return pieceTo(piece.x + dx * step(fieldW), piece.y + dy * step(fieldH), true)
      }
      if (touch === 'drag') paddleTo(paddleNow() + (key === 'ArrowLeft' ? -1 : 1) * KEY_STEPS * BRICKS.STEP, true)
    },
    release(key) {
      const at = keysDown.indexOf(key)
      if (!holding || at < 0) return
      keysDown.splice(at, 1)
      keysHold()
    },
    pause(on) {
      if (live) advance()
      last = performance.now()
      paused = on
      still = false
    },
    stop,
  }
}
