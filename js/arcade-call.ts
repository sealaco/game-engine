/**
 * How the arcade games (`arcade.ts`) reach the engine. Here (Node, the type checker): the JS build, as every call
 * (`call.ts`). Metro takes `arcade-call.native.ts` on a phone (the native engine) and `arcade-call.web.ts` on the web
 * (the arcade games alone as real WebAssembly, which loads in the background).
 */
export { callJson } from './call'

/** The engine loaded: at once here. */
export const engineReady: Promise<void> = Promise.resolve()
