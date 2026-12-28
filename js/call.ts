/**
 * One call to the engine on the web and in Node: a JSON request in, a JSON answer out (a phone: `call.native.ts`). It
 * loads at once, at the first call, so nothing waits for it.
 */
import { WASM } from './engine-wasm'
import { bytesOf, caller } from './wasm'

let engine: ((request: string) => string) | null = null

export function callJson(request: string): string {
  engine ??= caller(new WebAssembly.Instance(new WebAssembly.Module(bytesOf(WASM))))
  return engine(request)
}
