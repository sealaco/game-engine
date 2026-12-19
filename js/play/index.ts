/**
 * The arcade games played on a web page: the engine's rules (real WebAssembly on the web), the game's clock, the
 * touches and the 3D scene, all on the page, so nothing leaves it per frame. An app shows a game in a web view
 * (Mossgrid: an Expo DOM component) or on its own page, and hears back only what it shows around the board
 * (`onFrame`, on the page), each tap or swipe (a haptic) and the end. Needs three.js.
 */
import {
  BRICKS,
  READY_MS,
  type Run,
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
import { brickScene } from './scenes/brick'
import { knifeScene } from './scenes/knife'
import { snakeScene } from './scenes/snake'
import type { Scene } from './scenes/stage'
import { timesScene } from './scenes/times'
import { towerScene } from './scenes/tower'
import { zigScene } from './scenes/zig'

/** Each game: its rules, its scene and what a touch does (a tap, a swipe that turns, a drag that moves). */
const GAMES = {
  tower_stack: { rules: towerStack, scene: towerScene, touch: 'tap' },
  knife_throw: { rules: knifeThrow, scene: knifeScene, touch: 'tap' },
  times_up: { rules: timesUp, scene: timesScene, touch: 'tap' },
  snake: { rules: snake, scene: snakeScene, touch: 'swipe' },
  brick_breaker: { rules: brickBreaker, scene: brickScene, touch: 'drag' },
  zig_zag: { rules: zigZag, scene: zigScene, touch: 'tap' },
} as const

export type ArcadeKey = keyof typeof GAMES

/** A swipe this long (CSS pixels) turns the snake. */
const SWIPE = 18
/** The paddle's place goes to the engine at most this often while dragging (the log's size). */
const SEND_MS = 40
/** A frame the page slept through (the app in the background) moves the clock this much at most. */
const MOST_FRAME_MS = 1000
/** Time's Up: a tap this close to the line is on time, unless the app says otherwise (`near`). */
const SPOT_ON_MS = 30

/** Time's Up's round shown (1 first), the bar's level (1 at the line), whether it shows, and the last tap's offset. */
export interface Tube {
  round: number
  level: number
  showing: boolean
  /** The last tap's offset (ms, early below 0), null for a miss; none before a tap. */
  off?: number | null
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
export interface Played {
  run: Run<any>
  ms: number
  tube: Tube | null
}

export interface PlayOptions {
  game: ArcadeKey
  /** The engine's puzzle (its `make`). */
  puzzle: unknown
  /** Time's Up's bar: `accent` before a tap, then `good` on time (within `near` ms), `warn` off, `bad` a miss. */
  colours: { accent: string; good: string; warn: string; bad: string }
  near?: number
  /** The clock held from the start (the rules open). */
  paused?: boolean
  /** Each frame, on the page. */
  onFrame?: (played: Played) => void
  /** A tap or a swipe that counted (the paddle's drag isn't one). */
  onTap?: () => void
  /** The game over: its last frame. */
  onEnd?: (played: Played) => void
  /** Something broke (the game stops). */
  onError?: (error: unknown) => void
}

export interface Player {
  /** The clock held (the rules open over the game), or going again. */
  pause: (on: boolean) => void
  /** Done: the loop, the touches, the scene and the engine's game let go. */
  stop: () => void
}

/**
 * Plays `game` on `canvas`, which takes its touches: the clock starts once the engine has loaded, and each frame
 * moves the game on to it in the engine (only the clock and an input go in) and draws it.
 */
export function play(canvas: HTMLCanvasElement, options: PlayOptions): Player {
  const { game, puzzle, colours, near = SPOT_ON_MS } = options
  const { rules, scene: makeScene, touch } = GAMES[game]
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

  /** The clock moved on to now, unless held. */
  const advance = () => {
    const now = performance.now()
    const dt = Math.min(now - last, MOST_FRAME_MS)
    last = now
    if (!paused) ms += dt
  }

  const colourOf = (off: number | null | undefined) =>
    off === undefined ? colours.accent : off === null ? colours.bad : Math.abs(off) <= near ? colours.good : colours.warn

  /** The game moved on to the clock with the input `move`, drawn and told; at its end, `onEnd`. */
  const step = (move: number | null) => {
    if (!live || done) return
    try {
      const at = Math.round(ms)
      const out = live.step(move, at)
      run = out.state
      const tube = game === 'times_up' ? tubeOf(puzzle as TimesUpPuzzle, out.state.game as TimesUpState, at) : null
      const played = { run: out.state, ms: at, tube }
      scene?.draw(
        tube
          ? { puzzle, run: out.state, ms: at, level: tube.level, shown: tube.showing, colour: colourOf(tube.off) }
          : { puzzle, run: out.state, ms: at },
      )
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
    grab = { x: e.clientX, paddle: (run?.game as { paddle?: number } | undefined)?.paddle ?? BRICKS.W / 2 }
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
      scene = makeScene(canvas) as Scene<any>
      fit()
      sized.observe(canvas)
      live = rules.open(puzzle as never)
      run = live.first
      last = performance.now()
      step(null)
      if (!done) frame = requestAnimationFrame(loop)
    })
    .catch(fail)

  return {
    pause(on) {
      if (live) advance()
      paused = on
    },
    stop,
  }
}
