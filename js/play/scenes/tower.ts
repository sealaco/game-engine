import * as THREE from 'three'
import { READY_MS, type TowerPuzzle, type TowerState } from '../../arcade'
import { type Frame, type SceneMaker, flatCamera, matte, stage, unit } from './stage'

/** The engine's board (1,000,000 wide) is 10 world units. */
const SCALE = 10 / 1_000_000
const SLAB = 0.55
const FALL_MS = 700
const FLASH_MS = 450
/** Where the camera looks from, around what it looks at. */
const EYE = new THREE.Vector3(9, 8, 11)

/** Tower Stack's colours: the sky (top, bottom), the base, the clouds, a perfect drop's flash, and the floors'. */
export const towerLook = {
  sky: ['#4FC3F7', '#D7F3FF'] as [string, string],
  base: '#F3E3C3',
  clouds: '#FFFFFF',
  flash: '#FFFFFF',
  /** The first floor's hue (0 to 1) and its turn with each floor, at this saturation and lightness. */
  floors: { hue: 0.02, turn: 0.05, saturation: 0.78, lightness: 0.56 },
}
export type TowerLook = typeof towerLook

/**
 * Tower Stack in 3D: slabs on a tall base against the sky, the camera rising with the tower; a
 * piece cut off falls away, a perfect drop flashes.
 */
export const towerScene: SceneMaker<Frame<TowerPuzzle, TowerState>, TowerLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const f = look.floors
  /** Each floor's colour: the hue turns a little with each floor. */
  const hue = (floor: number) => new THREE.Color().setHSL((f.hue + floor * f.turn) % 1, f.saturation, f.lightness)
  const view = flatCamera(16, 1.3)
  const box = st.keep(new THREE.BoxGeometry(1, 1, 1))
  const materials: THREE.MeshLambertMaterial[] = []
  const colourOf = (floor: number) => {
    materials[floor] ??= st.keep(matte(hue(floor)))
    return materials[floor]
  }
  const plinth = st.keep(matte(look.base))
  const floors: THREE.Mesh[] = []
  const block = new THREE.Mesh(box, colourOf(1))
  const fallMaterial = st.keep(new THREE.MeshLambertMaterial({ transparent: true }))
  const fall = new THREE.Mesh(box, fallMaterial)
  const flashMaterial = st.keep(new THREE.LineBasicMaterial({ color: look.flash, transparent: true }))
  const flash = new THREE.LineSegments(st.keep(new THREE.EdgesGeometry(box)), flashMaterial)
  st.scene.add(block, fall, flash)

  // Clouds far behind, a few white puffs each, drifting slowly.
  const puff = st.keep(new THREE.SphereGeometry(1, 16, 12))
  const white = st.keep(matte(look.clouds))
  const spots: [number, number, number][] = [
    [-6, 3, 1.4],
    [9, 7, 1],
    [-2, 11, 1.2],
    [12, 15, 1.5],
    [-8, 19, 1],
  ]
  const clouds = spots.map(([x, y, size]) => {
    const cloud = new THREE.Group()
    for (const [dx, dy, r] of [
      [0, 0, 1],
      [1.1, -0.2, 0.8],
      [-1.1, -0.25, 0.75],
      [0.4, 0.45, 0.7],
    ] as const) {
      const ball = new THREE.Mesh(puff, white)
      ball.position.set(dx, dy, 0)
      ball.scale.set(r, r * 0.75, r * 0.6)
      cloud.add(ball)
    }
    cloud.scale.setScalar(size)
    cloud.position.set(x, y, -14)
    st.scene.add(cloud)
    return { cloud, x, y }
  })

  let camY = 0
  const place = (mesh: THREE.Object3D, x: number, w: number, floor: number, depth: number) => {
    mesh.scale.set(w * SCALE, SLAB, depth)
    mesh.position.set((x + w / 2) * SCALE, (floor - 0.5) * SLAB, 0)
  }
  return {
    resize: (width, height) => {
      st.renderer.setSize(width, height, false)
      view.resize(width, height)
    },
    draw: ({ puzzle, run, ms }) => {
      const s = run.game
      const depth = puzzle.width * 1000 * SCALE
      const top = s.floors.length - 1
      while (floors.length < s.floors.length) {
        const mesh = new THREE.Mesh(box, floors.length ? colourOf(floors.length) : plinth)
        floors.push(mesh)
        st.scene.add(mesh)
      }
      s.floors.forEach((f, i) => {
        const mesh = floors[i]
        if (!mesh) return
        place(mesh, f.x, f.w, i, depth)
        if (i === 0) {
          // the base: a tall plinth down out of sight
          mesh.scale.y = 9
          mesh.position.y = -4.5
        }
      })
      block.visible = !run.ended && s.wait === 0
      block.material = colourOf(top + 1)
      place(block, s.block.x, s.block.w, top + 1, depth)

      const since = ms - READY_MS - s.cut_ms
      const falling = s.cut !== null && since < FALL_MS
      fall.visible = falling
      if (s.cut && falling) {
        const row = run.ended === 'miss' ? top + 1 : top
        place(fall, s.cut.x, s.cut.w, row, depth)
        const t = since / 1000
        fall.position.y -= 14 * t * t
        fall.rotation.z = (s.cut.x < s.floors[top]!.x ? 1 : -1) * t * 1.6
        fallMaterial.color.copy(hue(row))
        fallMaterial.opacity = 1 - unit(since / FALL_MS)
      }
      const flashing = top > 0 && s.cut === null && s.streak > 0 && since < FLASH_MS
      flash.visible = flashing
      if (flashing) {
        const f = s.floors[top]!
        place(flash, f.x, f.w, top, depth)
        const grow = 1 + 0.25 * unit(since / FLASH_MS)
        flash.scale.set(f.w * SCALE * grow, SLAB * grow, depth * grow)
        flashMaterial.opacity = 1 - unit(since / FLASH_MS)
      }

      const goal = Math.max(2.5, top * SLAB - 1)
      camY += (goal - camY) * 0.12
      const look = new THREE.Vector3(5, camY, 0)
      view.camera.position.copy(look).add(EYE)
      view.camera.lookAt(look)
      for (const c of clouds) {
        c.cloud.position.x = c.x + (((ms / 1000) * 0.25) % 30) - 6
        c.cloud.position.y = c.y + camY * 0.7
      }
      st.renderer.render(st.scene, view.camera)
    },
    dispose: () => st.dispose(),
  }
}
