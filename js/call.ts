/** One call to the engine built to plain JS (`build-js.sh`): a JSON request in, a JSON answer out, through its memory. */
import * as wasm from './engine.js'

const encoder = new TextEncoder()
const decoder = new TextDecoder()

export function callJson(request: string): string {
  const bytes = encoder.encode(request)
  const ptr = wasm.alloc(bytes.length)
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes)
  const len = wasm.call_json(ptr, bytes.length)
  return decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.out_ptr(), len))
}
