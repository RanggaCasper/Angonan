// Public API that is safe inside Web Workers: no Vue, no DOM.
export { RealtimeSocket } from './src/realtime'
export type { RealtimeEndpoint } from './generated/shell-app'
