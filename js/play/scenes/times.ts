import * as THREE from 'three'
import type { TimesUpPuzzle, TimesUpState } from '../../arcade'
import { type Frame, type SceneMaker, glossy, matte, stage, widen } from './stage'

/** The tube: its bottom, where the line is above it, and how far it reaches past the line. */
const FLOOR = -3.2
const LINE = 5.2
const OVER = 0.3

/**
 * Time's Up's colours: the sky (top, bottom), the glass, its stand and rim, the line (a gold ring), and the bar: its
 * own before a tap, then `good` on time, `warn` off, `bad` a miss.
 */
export const timesLook = {
  sky: ['#FFA26B', '#FF5E86'] as [string, string],
  glass: '#FFFFFF',
  stand: '#3A2A5C',
  rim: '#FFFFFF',
  line: '#FFC83D',
  bar: '#3DDCFF',
  good: '#3DDC97',
  warn: '#FFB400',
  bad: '#FF5A5F',
}
export type TimesLook = typeof timesLook

/** What a scene of Time's Up shows: the bar's level (1: the line), whether it shows, its colour. */
export interface TubeFrame extends Frame<TimesUpPuzzle, TimesUpState> {
  level: number
  shown: boolean
  colour: string
}

/**
 * Time's Up in 3D: a glass tube on a stand, the liquid rising toward a gold ring (the line); it
 * vanishes part way up, and after a tap shows where it really was.
 */
export const timesScene: SceneMaker<TubeFrame, TimesLook> = (canvas, look) => {
  const st = stage(canvas, look.sky)
  const camera = new THREE.PerspectiveCamera(30, 1, 0.1, 100)
  camera.position.set(0, 2.2, 16.5)
  camera.lookAt(0, -0.1, 0)

  const height = LINE * (1 + OVER)
  const glass = new THREE.Mesh(
    st.keep(new THREE.CylinderGeometry(1.05, 1.05, height, 48, 1, true)),
    st.keep(
      new THREE.MeshStandardMaterial({
        color: look.glass,
        transparent: true,
        opacity: 0.22,
        roughness: 0.05,
        metalness: 0.1,
        side: THREE.DoubleSide,
      }),
    ),
  )
  glass.position.y = FLOOR + height / 2
  const stand = new THREE.Mesh(
    st.keep(new THREE.CylinderGeometry(1.6, 1.8, 0.6, 48)),
    st.keep(matte(look.stand)),
  )
  stand.position.y = FLOOR - 0.3
  const rim = new THREE.Mesh(
    st.keep(new THREE.TorusGeometry(1.05, 0.06, 12, 48)),
    st.keep(matte(look.rim)),
  )
  rim.rotation.x = Math.PI / 2
  rim.position.y = FLOOR + height
  const ring = new THREE.Mesh(
    st.keep(new THREE.TorusGeometry(1.16, 0.09, 16, 64)),
    st.keep(new THREE.MeshStandardMaterial({ color: look.line, metalness: 0.7, roughness: 0.25 })),
  )
  ring.rotation.x = Math.PI / 2
  ring.position.y = FLOOR + LINE
  const liquidMaterial = st.keep(glossy(look.bar))
  const liquid = new THREE.Mesh(
    st.keep(new THREE.CylinderGeometry(0.95, 0.95, 1, 48)),
    liquidMaterial,
  )
  st.scene.add(stand, liquid, glass, rim, ring)

  return {
    resize: (width, h) => {
      st.renderer.setSize(width, h, false)
      widen(camera, 30, 1.1, width, h)
    },
    draw: ({ level, shown, colour }) => {
      const tall = Math.min(height, LINE * Math.max(0, level))
      liquid.visible = shown && tall > 0.02
      liquid.scale.y = Math.max(0.02, tall)
      liquid.position.y = FLOOR + tall / 2
      liquidMaterial.color.set(colour)
      st.renderer.render(st.scene, camera)
    },
    dispose: () => st.dispose(),
  }
}
