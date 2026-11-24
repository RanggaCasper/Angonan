// One worker owns many decoders, exactly like the planned decoder.worker.ts
let chunks, cfg; const decs = []
let decoded = 0, dropped = 0, lat = [], errors = []
onmessage = async ({ data: m }) => {
  if (m.t === 'init') { chunks = m.chunks; cfg = m.cfg }
  if (m.t === 'add') {
    const ctx = m.canvas.getContext('2d', { alpha: false })
    const sent = new Map()
    const s = { i: 0, dec: null, dead: false }
    s.dec = new VideoDecoder({
      output: f => { const t = sent.get(f.timestamp); if (t) { lat.push(performance.now() - t); sent.delete(f.timestamp) } ctx.drawImage(f, 0, 0, m.canvas.width, m.canvas.height); f.close(); decoded++ },
      error: e => { s.dead = true; errors.push(String(e)) }
    })
    try { s.dec.configure(cfg) } catch (e) { s.dead = true; errors.push(String(e)) }
    s.sent = sent; decs.push(s)
  }
  if (m.t === 'run') {
    const period = 1000 / m.fps
    decs.forEach((s, k) => setTimeout(() => setInterval(() => {
      if (s.dead) return
      if (s.dec.decodeQueueSize > 4) { dropped++; return }
      const c = chunks[s.i % chunks.length]; const ts = s.i * 66666; s.i++
      s.sent.set(ts, performance.now())
      s.dec.decode(new EncodedVideoChunk({ type: c.type, timestamp: ts, data: c.data }))
    }, period), k * period / decs.length))
  }
  if (m.t === 'reset') { decoded = dropped = 0; lat = [] }
  if (m.t === 'stats') postMessage({ decoded, dropped, lat, errors, dead: decs.filter(d => d.dead).length })
}
