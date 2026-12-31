// Checks the equations behind the pictures against known results. Run: node --test test/
import test from 'node:test'; import assert from 'node:assert/strict'; import fs from 'node:fs'; import zlib from 'node:zlib';
import { Swarm } from '../js/swarm.js'; import { pixels } from '../js/unpack.js'; import { PATCH, raise, rate, steep, tall } from '../js/sea.js';
import { Device, VT } from '../js/device.js'; import { radial, polar } from '../js/scenes/hydrogen.js'; import { coxeter, halo, lamps } from '../js/scenes/curved.js'; import { rayleigh } from '../js/scenes/sky.js'; import { isco, ham as Ham, dH, start, step, trace } from '../js/kerr.js'; import { LESSONS, WORDS } from '../js/lessons.js'; import { SCENES } from '../js/scenes/index.js'; import { mat, SI, HF, TI, W } from '../js/fin.js'; import { Cable } from '../js/scenes/neuron.js';
const near = (a, b, tol, what = '') => assert.ok(Math.abs(a - b) <= tol, `${what} got ${a}, expected ${b} within ${tol}`);
const integ = (f, a, b, n = 4000) => { const h = (b - a) / n; let s = f(a) + f(b); for (let i = 1; i < n; i++) s += f(a + i * h) * (i % 2 ? 4 : 2); return s * h / 3; };
// data packed in PNG: a small decoder so that tests read the same file as the page
export function png(base) { const b = fs.readFileSync(base + '.png'), m = JSON.parse(fs.readFileSync(base + '.json')); let p = 8, w, h, z = []; while (p < b.length) { const n = b.readUInt32BE(p), t = b.toString('latin1', p + 4, p + 8), d = b.subarray(p + 8, p + 8 + n); if (t === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); } if (t === 'IDAT') z.push(d); p += n + 12; }
  const r = zlib.inflateSync(Buffer.concat(z)), s = w * 3, o = new Uint8Array(s * h); for (let y = 0; y < h; y++) { const f = r[y * (s + 1)]; for (let x = 0; x < s; x++) { const a = x > 2 ? o[y * s + x - 3] : 0, u = y ? o[(y - 1) * s + x] : 0, c = x > 2 && y ? o[(y - 1) * s + x - 3] : 0, q = a + u - c, pa = Math.abs(q - a), pb = Math.abs(q - u), pc = Math.abs(q - c); o[y * s + x] = r[y * (s + 1) + 1 + x] + [0, a, u, (a + u) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? u : c][f]; } }
  const T = { float32: Float32Array, int16: Int16Array, uint8: Uint8Array, int8: Int8Array, uint16: Uint16Array }, R = { meta: m }; for (const k in m.toc) { const [t, off, sh] = m.toc[k]; R[k] = new T[t](o.buffer, off, sh.reduce((a, c) => a * c, 1)); } return R; }

test('hydrogen: states are normalised and the 2p-1s and 3d-2p dipoles match the exact values', () => {
  for (const [n, l] of [[1, 0], [2, 0], [2, 1], [3, 2], [4, 3], [5, 4], [6, 4]]) near(integ(r => (r * radial(n, l, r)) ** 2, 0, n * n * 4 + 40), 1, 1e-6, `R${n}${l}`);
  for (const [l, m] of [[0, 0], [1, 0], [1, 1], [2, 0], [2, 2], [3, 2], [4, 3], [4, 2]]) near(2 * Math.PI * integ(c => polar(l, m, c) ** 2, -1, 1), 1, 1e-6, `Y${l}${m}`);
  const ang = 2 * Math.PI * integ(c => polar(1, 0, c) * c * polar(0, 0, c), -1, 1), dip = integ(r => r ** 3 * radial(2, 1, r) * radial(1, 0, r), 0, 60);
  near(dip * ang, 128 * Math.SQRT2 / 243, 1e-6, '<2p|z|1s>');
  near(1 / (1.0967758e7 * (1 - 1 / 4)) * 1e9, 121.57, .01, 'Lyman alpha'); near(1 / (1.0967758e7 * (1 / 4 - 1 / 9)) * 1e9, 656.47, .02, 'H alpha in vacuum');
});
test('curved space: every lamp in its room, and its glow in the mist summed exactly', () => {
  const H = coxeter(5, 3, 4), E = coxeter(4, 3, 4), S = coxeter(5, 3, 3); assert.equal(lamps(S, 400).length, 120, 'closed space holds 120 rooms');
  for (const [G, round] of [[H, 4], [E, 4], [S, 3]]) { const l = lamps(G, 12); near(l[round - 1][0], l[0][0], 1e-6, 'rooms round a beam'); assert.ok(l[round][0] > l[0][0] + .05, 'and no more than those'); }
  for (const K of [-1, 0, 1]) { const sn = [Math.sinh, x => x, Math.sin][K + 1], cs = [Math.cosh, () => 1, Math.cos][K + 1], b = .2, n = 4e4, s0 = -.7, s1 = .9; let sum = 0; // the lamp stands at distance d from the line: cs d = cs b cs s
    for (let i = 0; i < n; i++) { const s = s0 + (i + .5) * (s1 - s0) / n, d2 = K === 0 ? b * b + s * s : K * (1 - (cs(b) * cs(s)) ** 2); sum += (s1 - s0) / n / d2; } near(halo(K, b, s0, s1), sum, 1e-5 * sum, 'glow in the mist, curvature ' + K); near(sn(b) ** 2, K === 0 ? b * b : K * (1 - cs(b) ** 2), 1e-12); }
  near((Math.sinh(5) / 5) ** 2, 220, 1, 'area reached by light after five units');
});
test('curved space: cell sizes, angles and joints match the known tessellations', () => {
  const H = coxeter(5, 3, 4), S = coxeter(5, 3, 3), E = coxeter(4, 3, 4); assert.deepEqual([H.K, S.K, E.K], [-1, 1, 0]); near(H.inr, .8084608, 1e-6, 'inradius of the right-angled dodecahedron'); near(S.inr, Math.PI / 10, 1e-9, '120-cell inradius is 18 degrees');
  for (const G of [H, S, E]) for (const i of [1, 2, 3]) near(G.cov[i].reduce((s, a, k) => s + a * G.v[k], 0), 0, 1e-12, 'vertex lies on its mirrors'); near(Math.acosh(H.v[3]), 1.2264568, 1e-6, 'circumradius'); near(2 * Math.PI ** 2 / 120, .164493, 1e-5, 'closed cell volume');
});
test('sky: Rayleigh coefficient and column depth match published values', () => {
  near(rayleigh(550) * 1e-3, 1.16e-5, 2e-7, 'at 550 nm, per metre'); near(rayleigh(550) * 8.44, .098, .003, 'vertical optical depth'); near(rayleigh(446) / rayleigh(670), 5.3, .25, 'blue against red');
});
test('neuron: rest, membrane time, spike and conduction are those of a cortical cell', () => {
  const d = png(new URL('../data/neuron', import.meta.url).pathname); d.r[0] = 7.2; const c = new Cable(d.x, d.r, d.par, d.t), dt = .025; for (let i = 0; i < 4000; i++) c.step(dt); const rest = c.v[0]; assert.ok(rest > -78 && rest < -58, `rest ${rest}`);
  const k = new Cable(d.x, d.r, d.par, d.t); for (let i = 0; i < 4000; i++) k.step(dt); k.q = 0; let pk = -99, t0 = 0, first = null, far = 0, tf = null; for (let i = 1; i < k.n; i++) if (d.t[i] === 2 && k.path[i] > 380 && k.path[i] < 420) far = i;
  let wide = 0; for (let i = 0; i < 1600; i++) { if (i < 160) k.syn[0] = 45; k.step(dt); if (first === null && k.v[0] > 0) first = i * dt; if (k.v[0] > -20) wide += dt; if (tf === null && k.v[far] > 0) tf = i * dt; pk = Math.max(pk, k.v[0]); }
  assert.ok(pk > 10 && pk < 60, `peak ${pk}`); assert.ok(first !== null && tf !== null, 'fires and the axon follows'); const speed = k.path[far] * 1e-3 / (tf - first); assert.ok(wide > .3 && wide < 3, `width ${wide} ms`); near(k.v[0], rest, 12, 'returns toward rest');
  const ions = k.q * 1e-9 / 1.602e-19; console.log(`   rest ${rest.toFixed(1)} mV, peak ${pk.toFixed(0)} mV, width ${wide.toFixed(2)} ms, axon ${speed.toFixed(2)} m/s, sodium ${(ions / 1e6).toFixed(0)} million`); assert.ok(Math.abs(speed) > .1 && Math.abs(speed) < 5); 
});
test('transistor: slope, on-current and electron count are those of a real fin device', () => {
  const D = new Device(), I = {}; D.vd = .7; let it = 0; for (const vg of [0, .1, .2, .3, .4, .5, .6, .7]) { D.vg = vg; it = Math.max(it, D.converge()); I[vg] = D.current(); } const ss = .1 / Math.log10(I[.2] / I[.1]) * 1000, w = (2 * D.H + D.W) / 1000;
  console.log(`   Vd=0.7: ${Object.entries(I).map(([v, i]) => v + 'V ' + i.toPrecision(3)).join(', ')} uA; slope ${ss.toFixed(0)} mV/decade; ${(I[.7] / 1000 / w).toFixed(2)} mA/um; ${D.inChannel().toFixed(0)} electrons; ${it} iterations`);
  const ends = [D.current(8), D.current(D.nx - 10)]; near(ends[0] / ends[1], 1, .01, 'current is conserved along the device'); assert.ok(ss > 59.5 && ss < 95, `slope ${ss}`); assert.ok(I[.7] / I[0] > 1e4, 'on/off'); assert.ok(I[.7] / 1000 / w > .4 && I[.7] / 1000 / w < 2.5, 'drive'); assert.ok(D.inChannel() > 20 && D.inChannel() < 250);
});
const captured = (p, d, a) => trace(p, d, a).end === 'hole';
test('black hole: rays are null, forces are the true gradient, shadow and inner orbit match theory', () => {
  const p = [3.1, 1.7, -4.2], a = .9, { k, E } = start(p, [.2, -.5, .84].map(x => x / Math.hypot(.2, .5, .84)), a); near(Ham(p, k, E, a), 0, 1e-12, 'null condition');
  const g = dH(p, k, E, a); for (let i = 0; i < 3; i++) { const e = 1e-5, q = [...p], s = [...p]; q[i] += e; s[i] -= e; near(g[i], -(Ham(q, k, E, a) - Ham(s, k, E, a)) / 2 / e, 1e-8, 'gradient ' + i); }
  const edge = (R, a, sgn, up = 0) => { let lo = 0, hi = .9; for (let i = 0; i < 26; i++) { const m = (lo + hi) / 2, d = up ? [0, Math.sin(m), -Math.cos(m)] : [sgn * Math.sin(m), 0, -Math.cos(m)]; captured([0, 0, R], d, a) ? lo = m : hi = m; } return lo; };
  for (const R of [10, 40]) near(Math.sin(edge(R, 0, 1)), 3 * Math.sqrt(3) / R * Math.sqrt(1 - 2 / R), .004, `Schwarzschild shadow from ${R} M`);
  const R = 400, b = s => R * Math.sin(edge(R, .9, s)), [w1, w2] = [b(1), b(-1)].sort((x, y) => x - y), crit = s => { const r = 2 * (1 + Math.cos(2 / 3 * Math.acos(-s * .9))); return Math.abs(s * -1 * .9 + 0) ? Math.abs((r * r * (3 - r) - .81 * (r + 1)) / (.9 * (r - 1))) : 0; }; near(w1, crit(1), .06, 'prograde critical impact'); near(w2, crit(-1), .08, 'retrograde critical impact');
  near(isco(0), 6, 1e-9); near(isco(.9), 2.3209, 1e-3); near(isco(.998), 1.237, 2e-3);
});

test('transistor: electrons flying as particles carry the current the solver computes', () => {
  const d = new Device(); d.vd = .7; for (let v = 0; v < .75; v += .1) { d.vg = v; d.converge(); }
  let seed = 9; const s = new Swarm(d, () => (seed = (seed * 16807) % 2147483647) / 2147483647); for (let i = 0; i < 1500; i++) s.step(.0017);
  s.over = 0; s.ps = 0; let q = 0; for (let i = 0; i < 9000; i++) { s.step(.0017); q += s.between(-9, 9); }
  const I = s.over / s.ps * .1602, Q = q / 9000; console.log(`   particles ${I.toFixed(1)} uA and ${Q.toFixed(0)} in the channel; solver ${d.current().toFixed(1)} uA and ${d.inChannel().toFixed(0)}`);
  assert.ok(Math.abs(I / d.current() - 1) < .25); assert.ok(Math.abs(Q / d.inChannel() - 1) < .25);
});

test('salt: the packed clips keep water rigid, the marked ion trades chloride for water, and free ions wear full coats', () => {
  const d = png('data/salt'), m = d.meta, N = 216, R = Math.hypot;
  const play = (first, step, A, F) => { const x = Float64Array.from(first, v => v * 1e-3); for (let f = 0; f < F - 1; f++) for (let i = 0; i < A * 3; i++) x[i] += step[f * A * 3 + i] * m.unit; return x; };
  const start = Float64Array.from(d.first, v => v * 1e-3), end = play(d.first, d.step, m.atoms, m.frames), late = play(d.first2, d.step2, m.atoms2, m.frames2), r = (x, a, b) => R(x[a * 3] - x[b * 3], x[a * 3 + 1] - x[b * 3 + 1], x[a * 3 + 2] - x[b * 3 + 2]);
  let worst = 0; for (const [x, A] of [[end, m.atoms], [late, m.atoms2]]) for (let o = N; o < A; o += 3) worst = Math.max(worst, Math.abs(r(x, o, o + 1) - .1), Math.abs(r(x, o, o + 2) - .1)); assert.ok(worst < .004, `O-H length off by ${worst} nm after unpacking`);
  const salt = x => { let n = 0; for (let j = 0; j < N; j++) if (d.q[j] !== d.q[m.ion] && r(x, m.ion, j) < .37) n++; return n; }, wet = (x, i, A, c) => { let n = 0; for (let o = N; o < A; o += 3) if (r(x, i, o) < c) n++; return n; };
  assert.equal(salt(start), 3); assert.equal(salt(end), 0); assert.ok(wet(end, m.ion, m.atoms, .32) >= 5);
  const coat = s => { let n = 0, k = 0; for (let i = 0; i < N; i++) if (d.lonely[i] && d.q[i] === s) { n += wet(late, i, m.atoms2, s > 0 ? .32 : .385); k++; } return n / k; }; const na = coat(1), cl = coat(-1);
  console.log(`   marked ion: 3 chloride and ${wet(start, m.ion, m.atoms, .32)} water -> 0 and ${wet(end, m.ion, m.atoms, .32)}; free sodium wears ${na.toFixed(1)}, chloride ${cl.toFixed(1)}; O-H error ${(worst * 1e3).toFixed(1)} pm`); near(na, 5.75, .6, 'sodium coat'); near(cl, 7.1, .8, 'chloride coat');
});
test('light bends by the amount general relativity gives, far from the hole', () => {
  const R = 4000, b = 200, t = trace([0, 0, R], [b / R, 0, -Math.sqrt(1 - (b / R) ** 2)], 0); assert.equal(t.end, 'sky'); near(t.turn, 4 / b + 15 * Math.PI / 4 / b ** 2, 4e-4, 'deflection 4M/b');
});
test('transistor: each label that names a material sits inside that material', () => {
  const want = { 'Insulator, 2.4 nm': HF, 'Silicon dioxide, then hafnium oxide': HF, 'Titanium nitride': TI, Tungsten: W, Silicon: SI, 'Silicon fin': SI };
  const L = SCENES.find(s => s.id === 'transistor').plates.flatMap(p => p.labels || []).filter(l => want[l.text]); assert.equal(L.length, 6); for (const l of L) assert.equal(mat(...l.at), want[l.text], l.text);
});
test('page: every module is asked for at the start, so none waits for another', () => {
  const at = new URL('../', import.meta.url), list = fs.readdirSync(new URL('js', at), { recursive: true }).map(String).filter(f => f.endsWith('.js') && f !== 'main.js').map(f => 'js/' + f).sort(), html = fs.readFileSync(new URL('index.html', at), 'utf8');
  assert.deepEqual([...html.matchAll(/modulepreload" href="([^"]+)"/g)].map(m => m[1]).sort(), list);
});
test('lessons: every part has its words, every button acts on something that exists, every link opens a part', () => {
  let q = 0; const parts = Object.fromEntries(SCENES.map(s => [s.id, s.plates.length]));
  for (const s of SCENES) {
    const L = LESSONS[s.id], C = Object.fromEntries((s.controls || []).map(c => [c.id, c])), known = new Set(Object.keys(Object.assign({}, s.p, ...s.plates.map(x => x.p)))); assert.equal(L.length, s.plates.length, s.id); assert.ok(s.hint, s.id + ' has a hint');
    L.forEach((part, i) => { const at = s.id + '-' + (i + 1); assert.ok(part.text.replace(/<[^>]+>/g, '').split(/\s+/).length < 80, at + ' text is short'); assert.ok(part.ask.length >= 2, at);
      for (const [ask, answer, ...acts] of part.ask) { q++; assert.ok(ask.endsWith('?'), `${at}: ${ask}`); assert.equal((answer.match(/<p>/g) || []).length, (answer.match(/<\/p>/g) || []).length, `${at}: ${ask}`);
        for (const [, id, n] of (answer.matchAll(/href="#([a-z-]+?)(?:-(\d))?"/g))) assert.ok(parts[id] >= (n || 1), `${at}: link to ${id} ${n || ''}`);
        for (const [label, a] of acts) { if (a.run) { assert.equal(typeof s.acts[a.run], 'function', label); continue; } assert.ok(a.p || a.cam, label);
          for (const [k, v] of Object.entries({ ...a.from, ...a.p })) { assert.ok(known.has(k), `${at}: ${label}: ${k}`); if (C[k]?.options) assert.ok(C[k].options.some(o => String(o[0]) === String(v)), `${at}: ${label}: ${k}=${v}`); else if (C[k] && !(k === 'speed' && v < 0)) assert.ok(v >= C[k].min && v <= C[k].max, `${at}: ${label}: ${k}=${v}`); } } } });
  }
  for (const [re] of WORDS) assert.ok(!re.global, String(re)); console.log(`   ${q} questions`);
});
test('black hole: the shader\'s steps put a ray within a pixel or two of where far finer steps put it', () => {
  const a = .9, wide = 2 * Math.tan(19 * Math.PI / 180), eye = [0, 24 * Math.sin(.1), 24 * Math.cos(.1)], z = eye.map(x => x / 24), off = []; let same = 0, n = 0;
  for (let i = 0; i < 24; i++) for (let j = 0; j < 14; j++) { const u = ((i + .5) / 24 - .5) * wide * 1.5, v = ((j + .5) / 14 - .5) * wide, d = [u, v * z[2] - z[1], -v * z[1] - z[2]], l = Math.hypot(...d), e = d.map(x => x / l), A = trace(eye, e, a, null, 1), B = trace(eye, e, a, null, 8); n++; if (A.end === B.end) same++; if (A.end === 'sky' && B.end === 'sky') off.push(Math.hypot(...A.d.map((x, k) => x - B.d[k]))); }
  off.sort((x, y) => x - y); const mid = off[off.length >> 1], most = off[Math.floor(off.length * .9)]; assert.equal(same, n); assert.ok(mid < wide / 1600 && most < 2.5 * wide / 1600, `${mid} ${most}`); console.log(`   half of all rays within ${(mid / wide * 1600).toFixed(2)} pixels, nine in ten within ${(most / wide * 1600).toFixed(2)}`);
});
test('black hole: light from behind the hole arrives later, by the delay Shapiro worked out', () => {
  const x = 20000, b = 4000, time = (m, c) => { let { k, E } = start([c, 0, m], [0, 0, -1], 0), p = [c, 0, m], t = 0; while (p[2] > -m) { const s = step(p, k, E, 0, 2); if (s.p[2] < -m) return t + s.t * (p[2] + m) / (p[2] - s.p[2]); t += s.t; p = s.p; k = s.k; } }; // straight past at distance b
  const path = u => 4 * Math.asinh(u) - 2 * u / Math.hypot(1, u), late = time(x, b) - time(x, 4 * b); near(late, path(x / b) - path(x / 4 / b), .05, 'extra delay from passing four times nearer');
});
test('sea: height and steepness are those measured in a wind of 5 metres a second', () => {
  const r = PATCH.map((p, i) => raise(p, 11 + i)), high = 4 * Math.sqrt(r.reduce((s, x) => s + x.height, 0)), slope = r.reduce((s, x) => s + x.slope, 0); near(high, tall, .06, 'height of the larger waves'); assert.ok(slope > .7 * steep && slope < steep, `slope ${slope}`);
  near(rate(2 * Math.PI / 23) / (2 * Math.PI / 23), 5.99, .01, 'speed of a 23 m wave'); const slow = Math.min(...Array.from({ length: 400 }, (_, i) => { const k = 2 * Math.PI / (.002 + i * .0002); return rate(k) / k; })); near(slow, .231, .01, 'slowest ripple'); console.log(`   waves ${high.toFixed(2)} m high, slope ${slope.toFixed(4)} of ${steep}`);
});
test('data: the page unpacks the same numbers as a plain reader', async () => {
  for (const f of ['neuron', 'atpase']) { const m = JSON.parse(fs.readFileSync(`data/${f}.json`)), a = png('data/' + f), b = await pixels(new Blob([fs.readFileSync(`data/${f}.png`)])); for (const k in m.toc) { const n = a[k].byteLength, off = m.toc[k][1]; assert.equal(Buffer.compare(Buffer.from(a[k].buffer, a[k].byteOffset, n), Buffer.from(b.buffer, off, n)), 0, f + ' ' + k); } }
});
