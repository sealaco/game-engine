/**
 * One call on a phone (Metro takes this file for Android and iOS): the engine compiled natively
 * (`scripts/build-android.sh`), through the app's `GameEngine` module (Mossgrid's `modules/game-engine`). No JS build
 * of the engine is loaded.
 */
type Native = { call: (request: string) => string }

const native = (globalThis as { expo?: { modules?: { GameEngine?: Native } } }).expo?.modules?.GameEngine

export function callJson(request: string): string {
  if (!native) throw new Error('game-engine: this app has no GameEngine native module')
  return native.call(request)
}
