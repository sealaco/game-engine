/** How the arcade games reach the engine on a phone (Metro takes this file for Android and iOS): natively, at once. */
export { callJson } from './call.native'

/** The engine loaded: at once on a phone. */
export const engineReady: Promise<void> = Promise.resolve()
