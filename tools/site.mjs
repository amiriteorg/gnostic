// Puts the public files in dist/, and with "deploy" also publishes them.
// Code and styles go in v/<version>/, so files from two versions can never mix and browsers may keep them for good.
// A new version spreads over Cloudflare's machines slowly and unevenly. So its files are published first, under the old front page.
// Once every one of them answers everywhere, the front page is switched over. Visitors get the old site or the new one, whole.
// engine/ holds the bench, a page of its own that is built on the branch "engine" by tools/build-bench.sh; it is published in the same two steps.
import fs from 'node:fs'; import path from 'node:path'; import { createHash } from 'node:crypto'; import { spawnSync } from 'node:child_process';
process.chdir(path.join(import.meta.dirname, '..')); if (fs.existsSync('.env')) process.loadEnvFile('.env');
const files = d => fs.readdirSync(d, { recursive: true, withFileTypes: true }).filter(e => e.isFile() && e.name !== '.DS_Store').map(e => path.join(e.parentPath, e.name)).sort(), code = [...files('js'), ...files('css')];
const hash = createHash('sha256'); for (const f of code) hash.update(f).update(fs.readFileSync(f)); const v = 'v/' + hash.digest('hex').slice(0, 10), page = fs.readFileSync('index.html', 'utf8').replace(/(href|src)="(js|css)\//g, `$1="${v}/$2/`);
const site = 'https://' + fs.readFileSync('wrangler.jsonc', 'utf8').match(/"pattern": "([^"]+)"/)[1], live = process.argv[2] === 'deploy' ? await fetch(site + '/?' + Date.now()).then(r => r.ok ? r.text() : null, () => null) : null;
const keep = live ? new Set([...live.matchAll(/(?:href|src)="(v\/\w+|js|css)\//g)].map(m => m[1])) : new Set(); // what the page now online still needs; without a page online nothing is thrown away
fs.mkdirSync('dist/v', { recursive: true }); for (const d of ['js', 'css', ...fs.readdirSync('dist/v').map(x => 'v/' + x)]) if (live && d !== v && !keep.has(d)) fs.rmSync('dist/' + d, { recursive: true, force: true });
for (const [, f] of (live || '').matchAll(/(?:href|src)="((?:v\/\w+\/)?(?:js|css)\/[^"]+)"/g)) if (!fs.existsSync('dist/' + f)) { const r = await fetch(`${site}/${f}`); if (r.ok) { fs.mkdirSync(path.dirname('dist/' + f), { recursive: true }); fs.writeFileSync('dist/' + f, Buffer.from(await r.arrayBuffer())); } } // published from another machine
for (const f of code) { fs.mkdirSync(path.dirname(`dist/${v}/${f}`), { recursive: true }); fs.copyFileSync(f, `dist/${v}/${f}`); }
for (const d of ['data', 'assets']) { fs.rmSync('dist/' + d, { recursive: true, force: true }); for (const f of files(d)) { fs.mkdirSync(path.dirname('dist/' + f), { recursive: true }); fs.copyFileSync(f, 'dist/' + f); } }
const forever = d => `${d}/*\n  Cache-Control: public, max-age=31536000, immutable\n`; fs.writeFileSync('dist/_headers', forever('/v') + forever('/engine/v')); fs.writeFileSync('dist/index.html', page); console.log('dist/ holds version', v);
const bench = fs.readFileSync('engine/index.html', 'utf8'), parts = files('engine/v'), was = live ? await fetch(`${site}/engine/?${Date.now()}`).then(r => r.ok ? r.text() : null, () => null) : null, old = was?.match(/"(v\/\w+)\//)?.[1];
fs.mkdirSync('dist/engine/v', { recursive: true }); for (const d of fs.readdirSync('dist/engine/v')) if (live && 'v/' + d !== old) fs.rmSync('dist/engine/v/' + d, { recursive: true, force: true });
if (old) for (const f of parts.map(f => f.replace(/v\/\w+/, old))) if (!fs.existsSync('dist/' + f)) { const r = await fetch(`${site}/${f}`); if (r.ok) { fs.mkdirSync(path.dirname('dist/' + f), { recursive: true }); fs.writeFileSync('dist/' + f, Buffer.from(await r.arrayBuffer())); } }
for (const f of parts) { fs.mkdirSync(path.dirname('dist/' + f), { recursive: true }); fs.copyFileSync(f, 'dist/' + f); } fs.writeFileSync('dist/engine/index.html', bench);

if (process.argv[2] === 'deploy') {
  const publish = () => { const r = spawnSync('npx', ['wrangler@4', 'deploy'], { stdio: ['ignore', 'ignore', 'inherit'] }); if (r.status) process.exit(r.status); };
  const settled = async (what, list) => { // three clean rounds in a row
    for (let good = 0, t = Date.now(); good < 3;) { const ok = await Promise.all(list.map(([u, body]) => fetch(`${site}/${u}?${Math.random()}`).then(async r => r.ok && Buffer.compare(Buffer.from(await r.arrayBuffer()), body) === 0, () => false))), n = ok.filter(x => !x).length;
      good = n ? 0 : good + 1; if (n) console.log(`  ${what}: waiting for ${n} of ${list.length}`); if (Date.now() - t > 300000) { console.error(`${what} did not settle in five minutes. The front page was ${what === 'front page' ? '' : 'not '}switched.`); process.exit(1); } if (good < 3) await new Promise(r => setTimeout(r, 1500)); } };
  if (live && (!live.includes(v + '/') || was !== bench)) { fs.writeFileSync('dist/index.html', live); if (was) fs.writeFileSync('dist/engine/index.html', was); else fs.rmSync('dist/engine/index.html'); publish();
    await settled('new files', [...code.map(f => [`${v}/${f}`, fs.readFileSync(f)]), ...parts.map(f => [f, fs.readFileSync(f)])]); fs.writeFileSync('dist/index.html', page); fs.writeFileSync('dist/engine/index.html', bench); }
  publish(); await settled('front page', [['', Buffer.from(page)], ['engine/', Buffer.from(bench)]]); console.log('live at', site);
}
