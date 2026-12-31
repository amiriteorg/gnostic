// The nerve cell against the formula for a plain cable, and against recordings of the real cell it was traced from. Run with: npm test
import test from 'node:test'; import assert from 'node:assert/strict'; import fs from 'node:fs';
import { Cable, cell, twig, FIT } from '../js/cable.js'; import { tree, fire, still, again } from '../tools/fit_neuron.mjs'; import { stretches, skin, spines } from '../js/skin.js'; import { rng, V } from '../js/gl.js';
const near = (a, b, d, what) => assert.ok(Math.abs(a - b) <= d, `${what}: ${a} is not within ${d} of ${b}`), rec = JSON.parse(fs.readFileSync(new URL('./recording.json', import.meta.url))).sweeps;
const d = await tree(), c = cell(d), S = still(c), rest = c.v[0];

test('neuron: along a plain cable the voltage fades as the formula says', () => {
  const n = 401, r = 1, P = { ...FIT, cm: 1, ra: 150, gl: .1, el: -70, gh: 0, na: 0, nad: 0, nas: 0, nax: 0, nap: 0, k: 0, kd: 0, ks: 0, kx: 0, m: 0, md: 0, soma: 0 }, x = new Float64Array(n * 3); for (let i = 0; i < n; i++) x[i * 3] = i * 4;
  const w = new Cable(x, new Float64Array(n).fill(r), Int32Array.from({ length: n }, (_, i) => Math.max(0, i - 1)), new Uint8Array(n).fill(3), P); w.rest(-70); w.inj[0] = 20; for (let i = 0; i < 4000; i++) w.step(.1);
  const lam = Math.sqrt(r * 1e-4 / (2 * 150 * .1e-3)) * 1e4, L = 1600, top = w.v[0] + 70; for (const i of [100, 200, 300, 400]) near((w.v[i] + 70) / top, Math.cosh((L - i * 4) / lam) / Math.cosh(L / lam), .004, `at ${i * 4} um`); // Rall's cable with a sealed end
});
test('neuron: it rests, answers and fires like the real cell', () => {
  near(rest, -74.5, 2, 'rest'); for (const s of [42, 44]) { again(c, S); c.inj[0] = rec[s].pA; for (let i = 0; i < 1980; i++) c.step(.5); near(c.v[0], rec[s].mV[99], 2.5, `at ${rec[s].pA} pA`); } c.inj[0] = 0; const out = [];
  for (const s of [51, 52, 54, 57]) { again(c, S); const o = fire(c, rec[s].pA), t = rec[s].spikes; out.push(`${rec[s].pA} pA ${o.T.length} (${t.length})`); near(o.T.length, t.length, Math.max(2.5, t.length * .15), `spikes at ${rec[s].pA} pA`); // 90 and 150 pA were not used in the fit
    if (s === 52) { const off = Math.sqrt(o.spike.reduce((a, v, i) => a + (v - rec[s].spike[i]) ** 2, 0) / 121); assert.ok(off < 7, `the spike's shape is off by ${off} mV`); near(o.top, 21.6, 5, 'height'); assert.ok(o.lead > .05 && o.lead < .8, `the axon fires first, by ${o.lead} ms`); const speed = .365 / (o.down + o.lead); assert.ok(speed > .15 && speed < 1.5, `speed ${speed}`); out.push(`shape off by ${off.toFixed(1)} mV, axon ${speed.toFixed(2)} m/s`); } }
  console.log('   spikes in a second, here and (in the real cell): ' + out.join(', '));
});
test('neuron: a few synapses fade away, many make it fire, and where they land matters', () => {
  const list = stretches(d, c.path, rng(4)), sp = spines(list, c.path); assert.ok(sp.n > 6500 && sp.n < 8000, `${sp.n} spines`);
  const run = ids => { again(c, S); c.live = 0; const s0 = c.in; ids.forEach(s => c.hit(sp.who[s * 4], s)); let top = -99, up = 0, n = 0; for (let i = 0; i < 2000; i++) { c.step(.025); top = Math.max(top, c.v[0]); if (!up && c.v[0] > -14) { up = 1; n++; } else if (c.v[0] < -40) up = 0; } return { top, n, in: c.in - s0 }; };
  const all = Array.from({ length: sp.n }, (_, i) => i).filter(i => c.path[sp.who[i * 4]] > 30 && c.path[sp.who[i * 4]] < 300), pick = (n, seed) => { const R = rng(seed); return Array.from({ length: n }, () => all[Math.floor(R() * all.length)]); }, one = [1, 2, 3, 4, 5, 6].reduce((a, k) => a + run(pick(1, k)).top - rest, 0) / 6;
  assert.ok(one > .1 && one < 1.2, `one lifts the body by ${one} mV`); for (const k of [1, 2, 3]) { assert.equal(run(pick(10, k)).n, 0, 'ten'); assert.ok(run(pick(50, k)).n > 0, 'fifty'); }
  const near = twig(d, c.path), side = Array.from({ length: sp.n }, (_, i) => i).filter(i => near.has(sp.who[i * 4])).slice(0, 15); assert.equal(side.length, 15); assert.ok(run(side).n > 0, 'fifteen side by side'); for (const k of [1, 2, 3]) assert.equal(run(pick(15, k)).n, 0, 'fifteen apart'); console.log(`   one synapse lifts the body by ${one.toFixed(2)} mV`);
});
test('neuron: the skin is whole and stays close to the traced branches', async () => {
  const list = stretches(d, c.path, rng(4)), o = await skin(list, [[0, 0, 0, 7], [.3, 5.2, 0, 5.2], [-.2, -2.6, .4, 6.3]], c.path, undefined, true); assert.ok(o.pos.every(Number.isFinite)); assert.ok(o.tri.every(i => i < o.n)); let worst = 0; const R = rng(2);
  for (let k = 0; k < 400; k++) { const i = Math.floor(R() * o.n), p = [...o.pos.subarray(i * 4, i * 4 + 3)], q = o.who[i * 3 + 1]; if (V.len(p) < 25) continue; const a = [d.x[q * 3], d.x[q * 3 + 1], d.x[q * 3 + 2]]; worst = Math.max(worst, V.len(V.sub(p, a))); } assert.ok(worst < 11, `a point lies ${worst} um from its piece`);
});
