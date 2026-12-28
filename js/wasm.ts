/** The engine as WebAssembly (`build-js.sh`), as the web and Node reach it: a JSON request in, a JSON answer out, through its memory. */
interface Exports {
  memory: WebAssembly.Memory
  alloc: (len: number) => number
  call_json: (ptr: number, len: number) => number
  out_ptr: () => number
}

const encoder = new TextEncoder()
const decoder = new TextDecoder()

export function bytesOf(base64: string): BufferSource {
  const text = atob(base64)
  const bytes = new Uint8Array(text.length)
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i)
  return bytes as BufferSource
}

/** The calls of an engine that has loaded. */
export function caller(instance: WebAssembly.Instance) {
  const engine = instance.exports as unknown as Exports
  return (request: string): string => {
    const bytes = encoder.encode(request)
    const ptr = engine.alloc(bytes.length)
    // the memory is read afresh each time: it may grow
    new Uint8Array(engine.memory.buffer, ptr, bytes.length).set(bytes)
    const len = engine.call_json(ptr, bytes.length)
    return decoder.decode(new Uint8Array(engine.memory.buffer, engine.out_ptr(), len))
  }
}
