import * as THREE from 'three'
import type { ZigPuzzle, ZigState } from '../../arcade'
import { type Frame, type SceneMaker, flatCamera, glossy, matte, stage } from './stage'

const BEHIND = 14
const AHEAD = 46
const BALL = 0.27
/** Where the camera looks from, and how far ahead of the ball it looks. */
const EYE = new THREE.Vector3(10, 12, 10)
const LEAD = 1.6

/** Zig Zag's colours: the sky (top, bottom), the path, the tiles passed, the ball. */
export const zigLook = {
  sky: ['#8D6BFF', '#4B2FC4'] as [string, string],
  path: '#FFD23F',
  passed: '#FFB21F',
  ball: '#FF3B5C',
}
export type ZigLook = typeof zigLook

/** Each tile's `x` along the path (its `y` is its index less that), from the path's runs. */
export function tilesOf(runs: readonly number[]): number[] {
  const xs = [0]
  let x = 0
  runs.forEach((run, i) => {
    for (let k = 0; k < run; k++) {
      if (i % 2 === 0) x += 1
      xs.push(x)
    }
  })
  return xs
}

/**
 * Zig Zag in 3D: a raised yellow path on purple, the ball rolling on it, the camera following.
 * The engine's `x` runs up to the right of the screen and `y` up to the left: tile (x, y) stands at
 * world (-y, -x). Tiles left behind sink away; off the path, the ball drops.
 */
export const zigScene: SceneMaker<Frame<ZigPuzzle, ZigState>, ZigLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const view = flatCamera(12, 1.35)
  const column = st.keep(new THREE.BoxGeometry(1, 4, 1))
  const yellow = st.keep(matte(look.path))
  const passed = st.keep(matte(look.passed))
  const tiles = Array.from({ length: BEHIND + AHEAD }, () => {
    const mesh = new THREE.Mesh(column, yellow)
    st.scene.add(mesh)
    return mesh
  })
  const ball = new THREE.Mesh(
    st.keep(new THREE.SphereGeometry(BALL, 32, 24)),
    st.keep(glossy(look.ball)),
  )
  const shadow = new THREE.Mesh(
    st.keep(new THREE.CircleGeometry(BALL * 1.1, 24)),
    st.keep(new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.22 })),
  )
  shadow.rotation.x = -Math.PI / 2
  st.scene.add(ball, shadow)
  let xs: number[] = []
  let runs: readonly number[] | null = null
  let fellAt: number | null = null
  return {
    resize: (width, height) => {
      st.renderer.setSize(width, height, false)
      view.resize(width, height)
    },
    draw: ({ puzzle, run, ms }) => {
      if (runs !== puzzle.runs) {
        runs = puzzle.runs
        xs = tilesOf(puzzle.runs)
      }
      const s = run.game
      const bx = s.x / 1000
      const by = s.y / 1000
      const here = Math.floor(bx) + Math.floor(by)
      tiles.forEach((mesh, i) => {
        const k = here - BEHIND + i
        const tx = xs[k]
        mesh.visible = k >= 0 && tx !== undefined
        if (tx === undefined) return
        const sink = k < here - 2 ? (here - 2 - k) ** 2 * 0.35 : 0
        mesh.position.set(-(k - tx + 0.5), -2 - sink, -(tx + 0.5))
        mesh.material = k <= s.tiles ? passed : yellow
      })
      if (run.ended === 'fall') fellAt ??= ms
      else fellAt = null
      const t = fellAt === null ? 0 : (ms - fellAt) / 1000
      ball.position.set(-by, BALL - 9 * t * t, -bx)
      ball.rotation.set(-bx * 3.5, 0, by * 3.5)
      shadow.visible = fellAt === null
      shadow.position.set(-by, 0.01, -bx)
      const look = new THREE.Vector3(-by - LEAD, 0, -bx - LEAD)
      view.camera.position.copy(look).add(EYE)
      view.camera.lookAt(look)
      st.renderer.render(st.scene, view.camera)
    },
    dispose: () => st.dispose(),
  }
}
