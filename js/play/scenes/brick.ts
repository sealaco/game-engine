import * as THREE from 'three'
import { BRICKS, type BrickPuzzle, type BrickState } from '../../arcade'
import { type Frame, type SceneMaker, glossy, matte, stage, widen } from './stage'

/** The engine's board (1,000,000 × 1,400,000) is 10 × 14 world units, its depth on the floor. */
const SCALE = 10 / 1_000_000
const MOST = 14 * 9
const HIGH = 0.55

/** Brick Breaker's colours: the sky (top, bottom), the board's floor and rails, each row's bricks, the paddle, the ball. */
export const brickLook = {
  sky: ['#2B1D6B', '#120C33'] as [string, string],
  floor: '#22306B',
  rails: '#5B6FD6',
  rows: ['#FF5A5F', '#FFB400', '#3DDC97', '#4D96FF', '#B15CFF', '#FF7AB6', '#00C2D1', '#FF8A3D', '#9BE15D'],
  paddle: '#FF8A3D',
  ball: '#FFFFFF',
}
export type BrickLook = typeof brickLook

/**
 * Brick Breaker in 3D: the board lies on the floor seen from behind the paddle, the wall of bricks
 * at its far end. The engine's `x` is the world's `x`, its `y` the world's depth (`z`).
 */
export const brickScene: SceneMaker<Frame<BrickPuzzle, BrickState>, BrickLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const rows = look.rows.length ? look.rows : brickLook.rows
  const camera = new THREE.PerspectiveCamera(42, 1, 0.1, 200)
  camera.position.set(5, 15.5, 20.5)
  camera.lookAt(5, 0, 7.3)

  const floor = new THREE.Mesh(
    st.keep(new THREE.BoxGeometry(10.6, 0.4, 14.8)),
    st.keep(matte(look.floor)),
  )
  floor.position.set(5, -0.45, 7.2)
  const railMaterial = st.keep(matte(look.rails))
  const side = st.keep(new THREE.BoxGeometry(0.3, 0.8, 14.8))
  const left = new THREE.Mesh(side, railMaterial)
  left.position.set(-0.15, 0, 7.2)
  const right = new THREE.Mesh(side, railMaterial)
  right.position.set(10.15, 0, 7.2)
  const back = new THREE.Mesh(st.keep(new THREE.BoxGeometry(10.6, 0.8, 0.3)), railMaterial)
  back.position.set(5, 0, -0.15)
  st.scene.add(floor, left, right, back)

  const box = st.keep(new THREE.BoxGeometry(1, 1, 1))
  const colours = rows.map((c) => st.keep(matte(c)))
  const tough = rows.map((c) =>
    st.keep(
      new THREE.MeshStandardMaterial({
        color: new THREE.Color(c).lerp(new THREE.Color(0xffffff), 0.45),
        metalness: 0.55,
        roughness: 0.3,
      }),
    ),
  )
  const bricks = Array.from({ length: MOST }, () => {
    const mesh = new THREE.Mesh<THREE.BoxGeometry, THREE.Material>(box, colours[0])
    st.scene.add(mesh)
    return mesh
  })
  const paddle = new THREE.Mesh(new THREE.BufferGeometry(), st.keep(glossy(look.paddle)))
  paddle.rotation.z = Math.PI / 2
  let paddleWidth = 0
  const ball = new THREE.Mesh(
    st.keep(new THREE.SphereGeometry(BRICKS.R * SCALE * 1.25, 24, 18)),
    st.keep(glossy(look.ball)),
  )
  const shadow = new THREE.Mesh(
    st.keep(new THREE.CircleGeometry(BRICKS.R * SCALE * 1.4, 20)),
    st.keep(new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.3 })),
  )
  shadow.rotation.x = -Math.PI / 2
  st.scene.add(paddle, ball, shadow)

  return {
    resize: (width, height) => {
      st.renderer.setSize(width, height, false)
      widen(camera, 42, 1.4, width, height)
    },
    draw: ({ puzzle, run }) => {
      const s = run.game
      const cols = puzzle.cols
      const bw = (BRICKS.W - 2 * BRICKS.SIDE - (cols - 1) * BRICKS.GAP) / cols
      bricks.forEach((mesh, i) => {
        const hits = s.bricks[i] ?? 0
        mesh.visible = hits > 0
        if (!hits) return
        const row = Math.floor(i / cols)
        mesh.material = (hits > 1 ? tough : colours)[row % rows.length] ?? colours[0]!
        mesh.scale.set(bw * SCALE, HIGH, BRICKS.BRICK_H * SCALE)
        mesh.position.set(
          (BRICKS.SIDE + (i % cols) * (bw + BRICKS.GAP) + bw / 2) * SCALE,
          HIGH / 2 - 0.25,
          (BRICKS.TOP + row * (BRICKS.BRICK_H + BRICKS.GAP) + BRICKS.BRICK_H / 2) * SCALE,
        )
      })
      const width = puzzle.paddle * 1000 * SCALE
      if (width !== paddleWidth) {
        paddleWidth = width
        paddle.geometry.dispose()
        paddle.geometry = new THREE.CapsuleGeometry(0.22, Math.max(0.1, width - 0.44), 8, 16)
      }
      paddle.position.set(s.paddle * SCALE, 0, (BRICKS.PADDLE_Y + 22_000) * SCALE)
      ball.visible = !run.ended
      shadow.visible = !run.ended
      ball.position.set(s.x * SCALE, 0.05, s.y * SCALE)
      shadow.position.set(s.x * SCALE + 0.06, -0.24, s.y * SCALE + 0.06)
      st.renderer.render(st.scene, camera)
    },
    dispose: () => {
      paddle.geometry.dispose()
      st.dispose()
    },
  }
}
