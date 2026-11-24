// R1 spike: N concurrent VideoDecoders in Edge (same engine as WebView2).
import { chromium } from 'playwright-core'
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import { execSync } from 'node:child_process'
const dir = import.meta.dirname
const srv = http.createServer((q, r) => { const f = path.join(dir, q.url === '/' ? 'index.html' : path.basename(q.url)); r.setHeader('content-type', f.endsWith('.js') ? 'text/javascript' : 'text/html'); r.end(fs.existsSync(f) ? fs.readFileSync(f) : '') }).listen(0)
const url = `http://localhost:${srv.address().port}/`
const procs = () => JSON.parse(execSync(`powershell -NoProfile -Command "Get-CimInstance Win32_Process -Filter \\"name='msedge.exe'\\" | Where-Object { $_.CommandLine -like '*angonan-spike*' } | ForEach-Object { [pscustomobject]@{ cpu=($_.KernelModeTime+$_.UserModeTime)/1e7; ws=$_.WorkingSetSize } } | ConvertTo-Json -Compress -AsArray:$false"`.replace(' -AsArray:$false', '')).toString() || '[]')
const sum = a => [].concat(a).reduce((s, p) => ({ cpu: s.cpu + p.cpu, ws: s.ws + p.ws }), { cpu: 0, ws: 0 })
const out = []
for (const accel of ['prefer-hardware', 'prefer-software']) for (const n of [10, 20, 40, 60]) {
  const ctx = await chromium.launchPersistentContext(path.join(process.env.TEMP, 'angonan-spike'), { channel: 'msedge', headless: false, viewport: { width: 1400, height: 800 } })
  const page = ctx.pages()[0]; await page.goto(url)
  const setup = await page.evaluate(async ({ n, accel, W }) => {
    const chunks = []
    const enc = new VideoEncoder({ output: c => { const d = new Uint8Array(c.byteLength); c.copyTo(d); chunks.push({ type: c.type, data: d }) }, error: e => { throw e } })
    enc.configure({ codec: 'avc1.42e01f', width: 168, height: 360, bitrate: 400000, framerate: 15, avc: { format: 'annexb' }, latencyMode: 'realtime' })
    const c = new OffscreenCanvas(168, 360), x = c.getContext('2d')
    for (let i = 0; i < 30; i++) { for (let y = 0; y < 18; y++) { x.fillStyle = `hsl(${(i * 12 + y * 20) % 360} 70% 50%)`; x.fillRect(0, (y * 20 + i * 8) % 360, 168, 20) } x.fillStyle = '#fff'; x.fillText('frame ' + i, 20, 100); const f = new VideoFrame(c, { timestamp: i * 66666 }); enc.encode(f, { keyFrame: i === 0 }); f.close() }
    await enc.flush()
    const cfg = { codec: 'avc1.42e01f', optimizeForLatency: true, hardwareAcceleration: accel }
    const support = await VideoDecoder.isConfigSupported(cfg)
    const ws = window.ws = []
    for (let i = 0; i < W; i++) { const w = new Worker('worker.js'); w.postMessage({ t: 'init', chunks, cfg }); ws.push(w) }
    for (let i = 0; i < n; i++) { const cv = document.createElement('canvas'); cv.width = 112; cv.height = 240; document.body.append(cv); const o = cv.transferControlToOffscreen(); ws[i % W].postMessage({ t: 'add', canvas: o }, [o]) }
    await new Promise(r => setTimeout(r, 1500)); ws.forEach(w => w.postMessage({ t: 'run', fps: 15 }))
    return support.supported
  }, { n, accel, W: 3 })
  await page.waitForTimeout(3000)
  await page.evaluate(() => ws.forEach(w => w.postMessage({ t: 'reset' })))
  const a = sum(procs()), t0 = Date.now(); await page.waitForTimeout(8000)
  const st = await page.evaluate(() => Promise.all(ws.map(w => new Promise(r => { w.onmessage = e => r(e.data); w.postMessage({ t: 'stats' }) }))))
  const b = sum(procs()), dt = (Date.now() - t0) / 1000
  const lat = st.flatMap(s => s.lat).sort((x, y) => x - y)
  out.push({ accel, n, supported: setup, fpsPerTile: +(st.reduce((s, x) => s + x.decoded, 0) / n / dt).toFixed(1), dropped: st.reduce((s, x) => s + x.dropped, 0), dead: st.reduce((s, x) => s + x.dead, 0), p50: +(lat[lat.length >> 1] ?? -1).toFixed(1), p95: +(lat[Math.floor(lat.length * .95)] ?? -1).toFixed(1), cpuCores: +((b.cpu - a.cpu) / dt).toFixed(2), ramMB: Math.round(b.ws / 1e6), err: [...new Set(st.flatMap(s => s.errors))].slice(0, 2) })
  console.log(JSON.stringify(out.at(-1))); await ctx.close()
}
srv.close(); fs.writeFileSync(path.join(dir, '../../docs/reports/spike-r1-result.json'), JSON.stringify(out, null, 1))
