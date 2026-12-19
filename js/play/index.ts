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
  type Tap,
  type TimesUpPuzzle,
  type TimesUpState,
  brickBreaker,
  engineReady,
  knifeThrow,
  snake,
  timesUp,
  towerStack,
  zigZag,
} from '../arcade'
/** Each game: its rules and what a touch does (a tap, a swipe that turns, a drag that moves). */
const GAMES = {
  tower_stack: { rules: towerStack, touch: 'tap' },
  knife_throw: { rules: knifeThrow, touch: 'tap' },
  times_up: { rules: timesUp, touch: 'tap' },
  snake: { rules: snake, touch: 'swipe' },
  brick_breaker: { rules: brickBreaker, touch: 'drag' },
  zig_zag: { rules: zigZag, touch: 'tap' },
} as const

export type ArcadeKey = keyof typeof GAMES
/** A game's state in the engine. */
export type StateOf<K extends ArcadeKey> = (typeof GAMES)[K]['rules'] extends Arcade<any, infer G, any> ? G : never

/** The keys a game takes (`press`): Space and Enter tap; the arrows turn the snake and move the paddle. */
export const KEYS: Record<ArcadeKey, readonly string[]> = {
  tower_stack: [' ', 'Enter'],
  knife_throw: [' ', 'Enter'],
  times_up: [' ', 'Enter'],
  snake: ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'],
  brick_breaker: ['ArrowLeft', 'ArrowRight'],
  zig_zag: [' ', 'Enter'],
}

/** A swipe this long (CSS pixels) turns the snake. */
const SWIPE = 18
/** The paddle's place goes to the engine at most this often while dragging (the log's size). */
const SEND_MS = 40
/** An arrow key moves the paddle this many of the engine's steps. */
const KEY_STEPS = 12
/** A frame the page slept through (the app in the background) moves the player's own clock this much at most. */
const MOST_FRAME_MS = 1000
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
  tube: Tube | null
}

/** What the app's scene draws each frame: the puzzle and the frame played. */
export interface Frame<G = any> extends Played<G> {
  puzzle: unknown
}

/**
 * A game drawn on the canvas, the app's own: sized with it, drawn each frame, let go at the end. Brick Breaker's drag
 * reads the canvas's width as the field's (`BRICKS.W`): its scene draws the field that wide.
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
  /** Inputs made before (a reload): replayed first, so the game goes on where it was. */
  taps?: readonly Tap[]
  /** Each new input as it goes to the engine: the log a server replays. */
  onInput?: (tap: Tap) => void
  /** Each frame, on the page. */
  onFrame?: (played: Played<StateOf<K>>) => void
  /** A tap or a swipe that counted (the paddle's drag isn't one). */
  onTap?: () => void
  /** The game over: its last frame. */
  onEnd?: (played: Played<StateOf<K>>) => void
  /** Something broke (the game stops). */
  onError?: (error: unknown) => void
}

export interface Player {
  /** A key the app gives the game (one of its `KEYS`; it decides when keys are the game's). */
  press: (key: string) => void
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
  const touch = own.touch as 'tap' | 'swipe' | 'drag'
  let live: ReturnType<typeof rules.open> | null = null
  let scene: Scene<any> | null = null
  let run: Run<any> | null = null
  let ms = 0
  let last = performance.now()
  let paused = !!options.paused
  let done = false
  let frame = 0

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
    const dt = Math.min(now - last, MOST_FRAME_MS)
    last = now
    if (!paused) ms += dt
  }

  /** The game moved on to the clock with the input `move`, drawn and told; at its end, `onEnd`. */
  const step = (move: number | null) => {
    if (!live || done) return
    try {
      const at = Math.round(ms)
      if (move !== null) options.onInput?.({ t_ms: at, cell: 0, value: move })
      const out = live.step(move, at)
      run = out.state
      const tube = game === 'times_up' ? tubeOf(puzzle as TimesUpPuzzle, out.state.game as TimesUpState, at) : null
      const played = { run: out.state, ms: at, tube }
      scene?.draw({ ...played, puzzle })
      options.onFrame?.(played)
      if (!out.finished) return
      done = true
      cancelAnimationFrame(frame)
      options.onEnd?.(played)
    } catch (error) {
      fail(error)
    }
  }

  const loop = () => {
    advance()
    step(null)
    if (!done) frame = requestAnimationFrame(loop)
  }

  const input = (value: number, tapped: boolean) => {
    if (!live || done) return
    advance()
    if (tapped) options.onTap?.()
    step(value)
  }

  // The touches: a tap at once; a swipe turns the snake once it is long enough; a drag moves the paddle by as much as
  // the finger moves.
  let from = { x: 0, y: 0 }
  let grab = { x: 0, paddle: 0 }
  let held = false
  let sent = { value: -1, at: 0 }
  const paddleNow = () => (run?.game as { paddle?: number } | undefined)?.paddle ?? BRICKS.W / 2
  const paddleTo = (middle: number, force: boolean) => {
    const value = Math.max(0, Math.min(250, Math.round(middle / BRICKS.STEP)))
    const now = performance.now()
    if (value === sent.value || (!force && now - sent.at < SEND_MS)) return
    sent = { value, at: now }
    input(value, false)
  }
  const scale = () => canvas.clientWidth / BRICKS.W
  const down = (e: PointerEvent) => {
    e.preventDefault()
    held = true
    canvas.setPointerCapture?.(e.pointerId)
    from = { x: e.clientX, y: e.clientY }
    grab = { x: e.clientX, paddle: paddleNow() }
    if (touch === 'tap') input(0, true)
  }
  const move = (e: PointerEvent) => {
    if (!held) return
    if (touch === 'drag') return paddleTo(grab.paddle + (e.clientX - grab.x) / scale(), false)
    if (touch !== 'swipe') return
    const dx = e.clientX - from.x
    const dy = e.clientY - from.y
    if (Math.max(Math.abs(dx), Math.abs(dy)) < SWIPE) return
    from = { x: e.clientX, y: e.clientY }
    input(Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 1 : 3) : dy > 0 ? 2 : 0, true)
  }
  const up = (e: PointerEvent) => {
    if (!held) return
    held = false
    if (touch === 'drag') paddleTo(grab.paddle + (e.clientX - grab.x) / scale(), true)
  }
  canvas.style.touchAction = 'none'
  canvas.addEventListener('pointerdown', down)
  canvas.addEventListener('pointermove', move)
  canvas.addEventListener('pointerup', up)
  canvas.addEventListener('pointercancel', up)

  const fit = () => scene?.resize(Math.max(1, canvas.clientWidth), Math.max(1, canvas.clientHeight))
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
      live = rules.open(puzzle)
      run = live.first
      for (const tap of options.taps ?? []) {
        if (tap.cell !== 0) continue
        ms = Math.max(ms, tap.t_ms)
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
      if (touch === 'tap') return input(0, true)
      if (touch === 'swipe') return input(['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft'].indexOf(key), true)
      paddleTo(paddleNow() + (key === 'ArrowLeft' ? -1 : 1) * KEY_STEPS * BRICKS.STEP, true)
    },
    pause(on) {
      if (live) advance()
      paused = on
    },
    stop,
  }
}
