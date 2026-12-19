import * as THREE from 'three'
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js'
import { READY_MS, type SnakePuzzle, type SnakeState } from '../../arcade'
import { type Frame, type SceneMaker, flatCamera, glossy, matte, stage, unit } from './stage'

/** The headings' steps on the board: up, right, down, left (row, column). */
const STEPS = [
  [-1, 0],
  [0, 1],
  [1, 0],
  [0, -1],
] as const

/** Snake's colours: the sky (top, bottom), the lawn's two checks, its dirt and hedge, the snake, its eyes, the apple. */
export const snakeLook = {
  sky: ['#7FD3FF', '#C9F0FF'] as [string, string],
  lawn: ['#AADF56', '#9BD34A'] as [string, string],
  dirt: '#7A5A33',
  hedge: '#2F7D32',
  body: '#4E7CF6',
  head: '#3A63E0',
  eyes: '#FFFFFF',
  pupils: '#1B1B2B',
  apple: '#E8333A',
  stem: '#5B3A1E',
  leaf: '#3FAE3A',
}
export type SnakeLook = typeof snakeLook

/** A checked lawn of `n` × `n` cells. */
function lawn(n: number, [light, dark]: [string, string]): THREE.CanvasTexture {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = n * 8
  const ctx = canvas.getContext('2d')
  if (ctx) {
    for (let r = 0; r < n; r++)
      for (let c = 0; c < n; c++) {
        ctx.fillStyle = (r + c) % 2 ? dark : light
        ctx.fillRect(c * 8, r * 8, 8, 8)
      }
  }
  const texture = new THREE.CanvasTexture(canvas)
  texture.colorSpace = THREE.SRGBColorSpace
  texture.magFilter = THREE.NearestFilter
  texture.minFilter = THREE.NearestFilter
  return texture
}

/**
 * Snake in 3D: a checked lawn in a hedge, the snake's rounded blocks gliding from cell to cell
 * between two of the engine's steps, its head with eyes, a red apple bobbing.
 */
export const snakeScene: SceneMaker<Frame<SnakePuzzle, SnakeState>, SnakeLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const view = flatCamera(10, 1)
  const part = st.keep(new RoundedBoxGeometry(0.86, 0.62, 0.86, 3, 0.2))
  const body = st.keep(matte(look.body))
  const head = st.keep(matte(look.head))
  const eyeWhite = st.keep(matte(look.eyes))
  const pupil = st.keep(matte(look.pupils))
  const eye = st.keep(new THREE.SphereGeometry(0.12, 12, 10))
  const dot = st.keep(new THREE.SphereGeometry(0.06, 10, 8))
  const parts: THREE.Mesh[] = []
  const eyes = new THREE.Group()
  for (const side of [-1, 1]) {
    const white = new THREE.Mesh(eye, eyeWhite)
    white.position.set(side * 0.2, 0.32, -0.3)
    const black = new THREE.Mesh(dot, pupil)
    black.position.set(side * 0.2, 0.36, -0.4)
    eyes.add(white, black)
  }
  const apple = new THREE.Group()
  const fruit = new THREE.Mesh(
    st.keep(new THREE.SphereGeometry(0.36, 24, 18)),
    st.keep(glossy(look.apple)),
  )
  const stem = new THREE.Mesh(
    st.keep(new THREE.CylinderGeometry(0.03, 0.03, 0.22, 6)),
    st.keep(matte(look.stem)),
  )
  stem.position.y = 0.4
  const leaf = new THREE.Mesh(
    st.keep(new THREE.SphereGeometry(0.12, 10, 8)),
    st.keep(matte(look.leaf)),
  )
  leaf.scale.set(1.4, 0.4, 0.7)
  leaf.position.set(0.14, 0.45, 0)
  apple.add(fruit, stem, leaf)
  st.scene.add(eyes, apple)

  let ground: THREE.Mesh | null = null
  let size = 0
  let last: number[] = []
  let from: number[] = []
  let movedAt = 0
  const at = (cell: number) => {
    const c = cell % size
    const r = Math.floor(cell / size)
    return new THREE.Vector3(c - size / 2 + 0.5, 0, r - size / 2 + 0.5)
  }
  return {
    resize: (width, height) => {
      st.renderer.setSize(width, height, false)
      view.resize(width, height)
    },
    draw: ({ puzzle, run, ms }) => {
      const s = run.game
      if (size !== puzzle.size) {
        size = puzzle.size
        if (ground) st.scene.remove(ground)
        const top = st.keep(new THREE.MeshLambertMaterial({ map: st.keep(lawn(size, look.lawn)) }))
        const dirt = st.keep(matte(look.dirt))
        ground = new THREE.Mesh(st.keep(new THREE.BoxGeometry(size, 0.4, size)), [
          dirt,
          dirt,
          top,
          dirt,
          dirt,
          dirt,
        ])
        ground.position.y = -0.51
        // a hedge round the lawn, a little lower
        const hedge = new THREE.Mesh(
          st.keep(new THREE.BoxGeometry(size + 1, 0.7, size + 1)),
          st.keep(matte(look.hedge)),
        )
        hedge.position.y = -0.25
        ground.add(hedge)
        st.scene.add(ground)
        view.tall = size * 1.1
        view.fit()
        view.camera.position.set(0, size * 1.2, size * 1.1)
        view.camera.lookAt(0, -0.6, 0.2)
      }
      if (s.body[0] !== last[0] || s.body.length !== last.length) {
        from = last
        last = [...s.body]
        movedAt = ms
      }
      // between two steps, each block glides from its last cell to its new one
      const glide = unit((ms - movedAt) / Math.max(1, s.next_ms + READY_MS - movedAt))
      while (parts.length < s.body.length) {
        const mesh = new THREE.Mesh(part, body)
        parts.push(mesh)
        st.scene.add(mesh)
      }
      parts.forEach((mesh, i) => {
        const cell = s.body[i]
        mesh.visible = cell !== undefined
        if (cell === undefined) return
        const was = from[i]
        const spot = was === undefined ? at(cell) : at(was).lerp(at(cell), glide)
        mesh.position.set(spot.x, 0.31, spot.z)
        mesh.material = i === 0 ? head : body
        const taper = 1 - Math.min(0.3, i * 0.012)
        mesh.scale.set(taper, 1, taper)
      })
      const first = parts[0]
      if (first) {
        eyes.position.copy(first.position)
        const [dr, dc] = STEPS[s.dir] ?? STEPS[1]
        eyes.rotation.y = Math.atan2(-dc, -dr)
        eyes.visible = !run.ended || run.ended === 'time'
      }
      apple.position.copy(at(s.apple))
      apple.position.y = 0.36 + Math.sin(ms / 260) * 0.06
      apple.rotation.y = ms / 900
      st.renderer.render(st.scene, view.camera)
    },
    dispose: () => st.dispose(),
  }
}
