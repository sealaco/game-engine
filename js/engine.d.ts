// The Rust engine compiled to JS by build-js.sh (wasm2js): its memory and three exports.
export const memory: { buffer: ArrayBuffer }
export function alloc(len: number): number
export function call_json(ptr: number, len: number): number
export function out_ptr(): number
