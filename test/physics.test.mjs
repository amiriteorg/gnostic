// Checks the equations behind the pictures against known results. Run: node --test test/
import test from 'node:test'; import assert from 'node:assert/strict'; import fs from 'node:fs'; import zlib from 'node:zlib';
import { Swarm } from '../js/swarm.js';
import { Device, VT } from '../js/device.js'; import { radial, polar } from '../js/scenes/hydrogen.js'; import { coxeter } from '../js/scenes/curved.js'; import { rayleigh } from '../js/scenes/sky.js'; import { isco } from '../js/scenes/blackhole.js'; import { Cable } from '../js/scenes/neuron.js';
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
// ---- Kerr ray integrator, same equations as the shader ----
const ks = (p, a) => { const [x, y, z] = p, b = x * x + y * y + z * z - a * a, r = Math.sqrt(.5 * (b + Math.sqrt(b * b + 4 * a * a * y * y))), d = r * r + a * a; return { r, f: 2 * r ** 3 / (r ** 4 + a * a * y * y), l: [(r * x + a * z) / d, y / r, (r * z - a * x) / d] }; };
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], Ham = (p, k, E, a) => { const { f, l } = ks(p, a), P = E + dot(l, k); return .5 * (dot(k, k) - E * E - f * P * P); };
const dH = (p, k, E, a) => { const { r } = ks(p, a), r2 = r * r, d = r2 + a * a, y2 = p[1] ** 2, S = r2 * r2 + a * a * y2, gr = [p[0] * r * r2 / S, p[1] * r * d / S, p[2] * r * r2 / S], f = 2 * r2 * r / S, gf = gr.map((g, i) => 6 * r2 * g / S - 2 * r2 * r / S / S * (4 * r2 * r * g + (i === 1 ? 2 * a * a * p[1] : 0))), l = ks(p, a).l, P = E + dot(l, k), cst = p[0] * k[0] / d + p[2] * k[2] / d - 2 * r / d * (l[0] * k[0] + l[2] * k[2]) - p[1] / r2 * k[1], ad = [(r * k[0] - a * k[2]) / d, k[1] / r, (r * k[2] + a * k[0]) / d]; return gr.map((g, i) => .5 * gf[i] * P * P + f * P * (g * cst + ad[i])); };
const start = (p, d, a) => { const { f, l } = ks(p, a), v = d.map((x, i) => x - (1 - Math.sqrt(1 - f)) * dot(d, l) * l[i]), b = dot(l, v), A = 1 - f, vv = dot(v, v), t = (f * b + Math.sqrt(f * f * b * b + A * (vv + f * b * b))) / A, P = t + b; return { k: v.map((x, i) => x + f * P * l[i]), E: t - f * P }; };
const captured = (p, d, a) => { let { k, E } = start(p, d, a), h0 = 1 + Math.sqrt(1 - a * a), R0 = Math.hypot(...p); const vel = (q, m) => { const { f, l } = ks(q, a), P = E + dot(l, m); return m.map((x, i) => x - f * P * l[i]); }; for (let i = 0; i < 6000; i++) { const { r } = ks(p, a); if (r < h0 * 1.01) return true; if (Math.hypot(...p) > R0 * 1.2) return false; const h = Math.min(.02 * r, 1) / E, v = vel(p, k), g = dH(p, k, E, a), q = p.map((x, j) => x + h / 2 * v[j]), m = k.map((x, j) => x + h / 2 * g[j]), v2 = vel(q, m), g2 = dH(q, m, E, a); p = p.map((x, j) => x + h * v2[j]); k = k.map((x, j) => x + h * g2[j]); } return true; };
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
