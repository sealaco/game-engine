/**
 * How the arcade games reach the engine on the web (Metro takes this file for the web, and for an Expo DOM component):
 * the arcade games alone as real WebAssembly, which the browser compiles to near-native speed (`build-js.sh wasm`:
 * base64 in `arcade-wasm.ts`). It loads once in the background (`engineReady`); a game waits for it.
 */
import { WASM } from './arcade-wasm'

interface Exports {
  memory: WebAssembly.Memory
  alloc: (len: number) => number
  call_json: (ptr: number, len: number) => number
  out_ptr: () => number
}

let engine: Exports | null = null
const encoder = new TextEncoder()
const decoder = new TextDecoder()

function bytesOf(base64: string): Uint8Array {
  const text = atob(base64)
  const bytes = new Uint8Array(text.length)
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i)
  return bytes
}

/** The engine loaded. */
export const engineReady: Promise<void> = WebAssembly.instantiate(bytesOf(WASM) as BufferSource, {}).then(
  ({ instance }) => {
    engine = instance.exports as unknown as Exports
  },
)

/** One call: a JSON request in, a JSON answer out, through the engine's memory (read afresh: it may grow). */
export function callJson(request: string): string {
  if (!engine) throw new Error('game-engine: still loading (wait for engineReady)')
  const bytes = encoder.encode(request)
  const ptr = engine.alloc(bytes.length)
  new Uint8Array(engine.memory.buffer, ptr, bytes.length).set(bytes)
  const len = engine.call_json(ptr, bytes.length)
  return decoder.decode(new Uint8Array(engine.memory.buffer, engine.out_ptr(), len))
}
