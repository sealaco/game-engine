/**
 * How the arcade games reach the engine on the web (Metro takes this file for the web, and for an Expo DOM component):
 * the arcade games alone as WebAssembly (`arcade-wasm.ts`). It loads once in the background (`engineReady`); a game
 * waits for it.
 */
import { WASM } from './arcade-wasm'
import { bytesOf, caller } from './wasm'

let engine: ((request: string) => string) | null = null

/** The engine loaded. */
export const engineReady: Promise<void> = WebAssembly.instantiate(bytesOf(WASM), {}).then(({ instance }) => {
  engine = caller(instance)
})

/** One call: a JSON request in, a JSON answer out. */
export function callJson(request: string): string {
  if (!engine) throw new Error('game-engine: still loading (wait for engineReady)')
  return engine(request)
}
