declare function defineNuxtConfig(config: Record<string, unknown>): Record<string, unknown>
declare module '*?worker' {
  const WorkerFactory: new () => Worker
  export default WorkerFactory
}
declare module '*.css'
