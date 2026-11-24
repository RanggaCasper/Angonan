declare function defineNuxtConfig(config: Record<string, unknown>): Record<string, unknown>
declare module '*?worker' {
  const WorkerFactory: new () => Worker
  export default WorkerFactory
}
declare module '*.svg' {
  const url: string
  export default url
}
declare module '*.png' {
  const url: string
  export default url
}
declare module '*.css'
