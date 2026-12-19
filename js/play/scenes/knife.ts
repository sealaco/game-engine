import * as THREE from 'three'
import { TICK_MS, type KnifePuzzle, type KnifeState } from '../../arcade'
import { type Frame, type SceneMaker, stage, unit, widen } from './stage'

const LOG_Y = 2.2
const R = 1.7
/** How deep a knife's tip goes into the log. */
const BITE = 0.28
/** The waiting knife's tip. */
const REST_Y = -3.1
const MOST = 40

/** Knife Throw's colours: the sky (top, bottom), the log (its face, rings, heart and bark), the knives' steel and
 * guard, and their handles: thrown this game, stuck in the log from its start, the next. */
export const knifeLook = {
  sky: ['#4D9BFF', '#1C46A8'] as [string, string],
  wood: '#E9B97F',
  rings: '#C98E55',
  heart: '#B87A42',
  bark: '#8B5A2B',
  steel: '#DFE6EF',
  guard: '#2B2B35',
  thrown: '#D2452E',
  stuck: '#8A8F9C',
  next: '#FFB21F',
}
export type KnifeLook = typeof knifeLook

/** The log's face: light wood with rings. */
function woodFace(look: KnifeLook): THREE.CanvasTexture {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 256
  const ctx = canvas.getContext('2d')
  if (ctx) {
    ctx.fillStyle = look.wood
    ctx.fillRect(0, 0, 256, 256)
    ctx.strokeStyle = look.rings
    for (let r = 14; r < 128; r += 15) {
      ctx.lineWidth = 3 + (r % 3)
      ctx.beginPath()
      ctx.arc(128 + (r % 5) - 2, 128, r, 0, Math.PI * 2)
      ctx.stroke()
    }
    ctx.fillStyle = look.heart
    ctx.beginPath()
    ctx.arc(128, 128, 6, 0, Math.PI * 2)
    ctx.fill()
  }
  const texture = new THREE.CanvasTexture(canvas)
  texture.colorSpace = THREE.SRGBColorSpace
  return texture
}

/**
 * Knife Throw in 3D: a wooden log spins, knives stand out of it; the next knife waits below and
 * flies up on a tap. A knife is built tip at its origin, pointing down, its handle up.
 */
export const knifeScene: SceneMaker<Frame<KnifePuzzle, KnifeState>, KnifeLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const camera = new THREE.PerspectiveCamera(32, 1, 0.1, 100)
  camera.position.set(0, 0.3, 20)
  camera.lookAt(0, 0.3, 0)

  const fade = <M extends THREE.Material>(m: M) => {
    m.transparent = true
    return st.keep(m)
  }
  const steel = fade(
    new THREE.MeshStandardMaterial({ color: look.steel, metalness: 0.85, roughness: 0.25 }),
  )
  const guard = fade(
    new THREE.MeshStandardMaterial({ color: look.guard, metalness: 0.4, roughness: 0.5 }),
  )
  const handles = {
    mine: fade(new THREE.MeshLambertMaterial({ color: look.thrown })),
    old: fade(new THREE.MeshLambertMaterial({ color: look.stuck })),
    next: fade(new THREE.MeshLambertMaterial({ color: look.next })),
  }
  const blade = st.keep(new THREE.BoxGeometry(0.18, 1.05, 0.05))
  const tip = st.keep(new THREE.ConeGeometry(0.09, 0.3, 4))
  const bar = st.keep(new THREE.BoxGeometry(0.42, 0.09, 0.12))
  const grip = st.keep(new THREE.CylinderGeometry(0.1, 0.12, 0.8, 12))
  const knife = (handle: THREE.Material) => {
    const k = new THREE.Group()
    const point = new THREE.Mesh(tip, steel)
    point.rotation.z = Math.PI
    point.position.y = 0.15
    const edge = new THREE.Mesh(blade, steel)
    edge.position.y = 0.3 + 0.52
    const cross = new THREE.Mesh(bar, guard)
    cross.position.y = 1.4
    const hold = new THREE.Mesh(grip, handle)
    hold.position.y = 1.85
    k.add(point, edge, cross, hold)
    return k
  }

  const log = new THREE.Group()
  log.position.y = LOG_Y
  const bark = fade(new THREE.MeshLambertMaterial({ color: look.bark }))
  const face = fade(new THREE.MeshLambertMaterial({ map: st.keep(woodFace(look)) }))
  const trunk = new THREE.Mesh(st.keep(new THREE.CylinderGeometry(R, R, 1, 64)), [bark, face, face])
  trunk.rotation.x = Math.PI / 2
  log.add(trunk)
  // A pivot a knife: turned to its angle, the knife standing on the log's edge.
  const pivots = Array.from({ length: MOST }, () => {
    const pivot = new THREE.Group()
    const mine = knife(handles.mine)
    const old = knife(handles.old)
    for (const k of [mine, old]) k.position.y = R - BITE
    pivot.add(mine, old)
    log.add(pivot)
    return { pivot, mine, old }
  })
  const next = knife(handles.next)
  next.rotation.z = Math.PI
  const bounced = knife(handles.next)
  st.scene.add(log, next, bounced)

  let endedAt: number | null = null
  return {
    resize: (width, height) => {
      st.renderer.setSize(width, height, false)
      widen(camera, 32, 1.25, width, height)
    },
    draw: ({ puzzle, run, ms }) => {
      const s = run.game
      log.rotation.z = (-s.rot / 1000) * (Math.PI / 180)
      pivots.forEach(({ pivot, mine, old }, i) => {
        const angle = s.knives[i]
        pivot.visible = angle !== undefined
        if (angle === undefined) return
        pivot.rotation.z = (-angle / 1000) * (Math.PI / 180)
        mine.visible = i >= s.came_with
        old.visible = !mine.visible
      })
      // The log done: it swells and fades; a new one comes in from a little smaller.
      const breakMs = Math.max(1, puzzle.break_ms)
      const going = s.pause > 0 ? 1 - (s.pause * TICK_MS) / breakMs : 0
      const coming = s.pause === 0 ? unit((s.age * TICK_MS) / 160) : 1
      log.scale.setScalar(s.pause > 0 ? 1 + 0.35 * going : 0.85 + 0.15 * coming)
      for (const m of [bark, face, steel, guard, handles.mine, handles.old]) m.opacity = 1 - going

      if (run.ended === 'clash') endedAt ??= ms
      else endedAt = null
      const flying = s.flying > 0 ? 1 - (s.flying * TICK_MS) / Math.max(1, puzzle.flight_ms) : 0
      next.visible = !run.ended && s.pause === 0 && s.left > 0
      next.position.y = REST_Y + (LOG_Y - R + BITE - REST_Y) * flying
      bounced.visible = endedAt !== null
      if (endedAt !== null) {
        const t = (ms - endedAt) / 1000
        bounced.position.set(1.2 * t, LOG_Y - R - 8 * t * t, 0)
        bounced.rotation.z = Math.PI + 7 * t
      }
      st.renderer.render(st.scene, camera)
    },
    dispose: () => st.dispose(),
  }
}
