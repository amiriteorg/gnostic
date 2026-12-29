// Opens the rebuilt prototype and records check(chapter, stop) for all 52 stops at a fixed viewport and phase.
import { createRequire } from 'node:module'
import { createHash } from 'node:crypto'
import { mkdir, writeFile } from 'node:fs/promises'
const require = createRequire(process.env.PLAYWRIGHT ?? import.meta.url)
const { chromium } = require('playwright-core')
const [html, out, pass] = process.argv.slice(2)
await mkdir(out, { recursive: true })
const b = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu'] })
const requests = []
const one = async (chapters) => {
  const c = await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, offline: true })
  const p = await c.newPage(); const logs = []
  p.on('console', (m) => logs.push(m.text())); p.on('pageerror', (e) => logs.push('error: ' + e.message))
  p.on('request', (r) => { if (!/^(file|data|blob):/.test(r.url())) requests.push(r.url()) })
  await p.goto('file://' + html); await p.waitForFunction('window.check')
  const rows = []
  for (const k of chapters) for (let j = 0; j < 4; j++) {
    await p.evaluate(([k, j]) => window.check(k, j), [k, j])
    await p.waitForTimeout(140)
    const t = await p.evaluate(() => Object.fromEntries(['kind', 'read', 'depth', 'clock', 'units'].map((i) => [i, document.getElementById(i).textContent]).concat([['title', document.querySelector('h1').textContent], ['phase', +document.getElementById('time').value / 10000], ['error', document.getElementById('error').textContent]])))
    const png = await p.screenshot()
    if (pass === 'keep') await writeFile(`${out}/${String(k).padStart(2, '0')}-${j}.jpg`, await p.screenshot({ type: 'jpeg', quality: 82 }))
    rows.push({ chapter: k, stop: j, ...t, png_sha256: createHash('sha256').update(png).digest('hex') })
  }
  await c.close(); return { rows, logs }
}
const parts = await Promise.all([[0, 1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]].map(one))
const rows = parts.flatMap((p) => p.rows)
await writeFile(`${out}/capture-${pass}.json`, JSON.stringify({ browser: b.version(), viewport: [1280, 800], ratio: 1, phase: 0.32, network_requests: requests, console: [...new Set(parts.flatMap((p) => p.logs))], rows }, null, 1))
console.log(pass, rows.length, 'stops', new Set(rows.map((r) => r.png_sha256)).size, 'distinct images, network requests', requests.length, 'console', parts.flatMap((p) => p.logs).slice(0, 5))
await b.close()
