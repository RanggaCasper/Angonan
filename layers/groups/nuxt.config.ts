// Auto-import stays off: every cross-layer use must be a visible import from #layers/*.
export default defineNuxtConfig({
  $meta: { name: 'groups' },
  srcDir: '.',
  imports: { scan: false },
  components: { dirs: [] },
})
