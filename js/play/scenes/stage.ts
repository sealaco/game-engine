import * as THREE from 'three'
import type { Run } from '../../arcade'

/** A game's 3D scene: sized with the board, drawn with each frame's state. */
export interface Scene<S> {
  resize: (width: number, height: number) => void
  draw: (state: S) => void
  dispose: () => void
}

/** A scene made on `canvas` with its colours (`look`: the game's own, with an app's changes). */
export type SceneMaker<S, L = unknown> = (canvas: HTMLCanvasElement, look: L) => Scene<S>

/** What a scene draws: the engine's puzzle and state, and the game's clock (ms). */
export interface Frame<P, G> {
  puzzle: P
  run: Run<G>
  ms: number
}

/** A vertical gradient, `top` to `bottom`, for a scene's sky. */
function gradient(top: string, bottom: string): THREE.CanvasTexture {
  const canvas = document.createElement('canvas')
  canvas.width = 2
  canvas.height = 256
  const ctx = canvas.getContext('2d')
  if (ctx) {
    const fill = ctx.createLinearGradient(0, 0, 0, 256)
    fill.addColorStop(0, top)
    fill.addColorStop(1, bottom)
    ctx.fillStyle = fill
    ctx.fillRect(0, 0, 2, 256)
  }
  const texture = new THREE.CanvasTexture(canvas)
  texture.colorSpace = THREE.SRGBColorSpace
  return texture
}

/**
 * The renderer and a scene with its sky and its light: soft light all round and a sun high on
 * the right, so each face of a block has its own shade. `keep` registers what `dispose` frees.
 */
export function stage(canvas: HTMLCanvasElement, sky: [string, string]) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true })
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2))
  renderer.outputColorSpace = THREE.SRGBColorSpace
  const scene = new THREE.Scene()
  const background = gradient(sky[0], sky[1])
  scene.background = background
  scene.add(new THREE.HemisphereLight(0xffffff, 0x6b6290, 1.7))
  const sun = new THREE.DirectionalLight(0xffffff, 2.4)
  sun.position.set(5, 12, 7)
  scene.add(sun)
  const owned: { dispose: () => void }[] = [background]
  return {
    renderer,
    scene,
    sun,
    keep<T extends { dispose: () => void }>(thing: T): T {
      owned.push(thing)
      return thing
    },
    dispose() {
      for (const thing of owned) thing.dispose()
      renderer.dispose()
    },
  }
}

/**
 * An orthographic camera showing `tall` world units top to bottom on a board of `shape` (its height for a width of 1),
 * or a wider one; a taller board (a phone's screen) keeps the width and shows more above and below.
 */
export function flatCamera(tall: number, shape: number) {
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 400)
  const view = {
    camera,
    tall,
    aspect: 1,
    resize(width: number, height: number) {
      view.aspect = width / Math.max(1, height)
      view.fit()
    },
    /** The view made again after `tall` changed. */
    fit() {
      const tall = Math.max(view.tall, view.tall / (shape * view.aspect))
      camera.top = tall / 2
      camera.bottom = -tall / 2
      camera.left = (-tall * view.aspect) / 2
      camera.right = (tall * view.aspect) / 2
      camera.updateProjectionMatrix()
    },
  }
  return view
}

/**
 * A perspective camera sized to a `width` × `height` board: its vertical view `fov` (degrees) on a board of `shape`
 * (its height for a width of 1) or a wider one; a taller board keeps the width and shows more above and below.
 */
export function widen(camera: THREE.PerspectiveCamera, fov: number, shape: number, width: number, height: number) {
  camera.aspect = width / Math.max(1, height)
  const tall = 1 / camera.aspect
  camera.fov = tall > shape ? (360 / Math.PI) * Math.atan(Math.tan((fov * Math.PI) / 360) * (tall / shape)) : fov
  camera.updateProjectionMatrix()
}

/** A lambert (matte) material of `colour`. */
export const matte = (colour: THREE.ColorRepresentation) =>
  new THREE.MeshLambertMaterial({ color: colour })

/** A glossy material: a ball's shine. */
export const glossy = (colour: THREE.ColorRepresentation) =>
  new THREE.MeshStandardMaterial({ color: colour, roughness: 0.22, metalness: 0.05 })

/** `t` held to 0..1. */
export const unit = (t: number) => Math.max(0, Math.min(1, t))
