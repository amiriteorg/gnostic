// Saturn's ring: free motion, collisions and gravity against exact answers, then what the whole patch does.
import test from 'node:test'; import assert from 'node:assert/strict'; import fs from 'node:fs';
import { Ring, serve, bounce, lap, omega, clumps, G, HEAVY, ICE } from '../js/ring.js';
const near = (a, b, tol, what) => assert.ok(Math.abs(a - b) <= tol, `${what}: got ${a}, expected ${b} within ${tol}`);
const file = fs.readFileSync(new URL('../data/ring.bin', import.meta.url)), rest = new Int16Array(file.buffer.slice(file.byteOffset, file.byteOffset + file.length)), saved = a => new Ring({ a, rest });
// how unevenly the ice lies: spread of the mass over squares of 12 metres, divided by the mean
const uneven = R => { const N = 20, m = new Float64Array(N * N); for (let i = 0; i < R.n; i++) m[Math.min(N - 1, ((R.x[i] / R.L + .5) * N) | 0) * N + Math.min(N - 1, ((R.y[i] / R.L + .5) * N) | 0)] += R.m[i]; const a = m.reduce((p, q) => p + q) / m.length; return Math.sqrt(m.reduce((p, q) => p + (q - a) ** 2, 0) / m.length) / a; };
const heaviest = (R, wide = 16) => { let best = 0; for (let i = 0; i < 400; i++) { let s = 0; for (let j = 0; j < R.n; j++) { let dx = Math.abs(R.x[j] - R.x[i]), dy = Math.abs(R.y[j] - R.y[i]); if (dx > R.L / 2) continue; dy = Math.min(dy, R.L - dy); if (dx * dx + dy * dy + (R.z[j] - R.z[i]) ** 2 < wide * wide) s += R.m[j]; } best = Math.max(best, s); } return best; };
const buf = new Float32Array(8085 * 4), run = (R, orbits, q) => { const a = q.a ?? R.a, T = lap(a), k = Math.round(orbits * 300); for (let i = 0; i < k; i++) serve(R, { a, pull: 1, loss: 1, time: T / 300, buf, ...q, stir: i ? 0 : q.stir }); return R; };
test('ring: orbits, and how the blocks are shared out', () => {
  near(lap(1.3e8) / 3600, 13.29, .02, 'hours for one orbit at 130,000 km'); near(omega(1.3e8) * 1.3e8, 17082, 10, 'metres per second'); near(clumps(1.3e8), 61.1, .3, 'distance between clumps'); near(bounce(2e-3), .467, .003, 'ice at 2 mm/s'); assert.equal(bounce(5e-5), 1);
  const R = saved(1.3e8); assert.equal(R.n, 8085); near(R.m.reduce((a, b) => a + b) / R.L ** 2, HEAVY, 4, 'mass on a square metre'); near(R.r[0], 4.5, .1, 'largest'); near(R.r[R.n - 1], .45, .001, 'smallest'); const at = r => R.r.reduce((c, q) => c + (q > r), 0); near(at(.9) / at(1.8), (.9 ** -2 - 4.5 ** -2) / (1.8 ** -2 - 4.5 ** -2), .4, 'numbers fall with the cube of the size');
});
test('ring: free motion is exact, whatever the step', () => {
  const R = new Ring({ size: 60, pull: 0 }), o = R.om; R.x.fill(0); R.y.fill(0); R.z.fill(0); R.u.fill(0); R.v.fill(0); R.w.fill(0); R.x[0] = 3; R.u[0] = 1e-4; R.v[0] = -1.5 * o * 3 + 2e-4; R.w[0] = 1e-4; R.x[1] = 3; R.v[1] = -4.5 * o; // one block swings about its lane, one keeps to it
  const E = i => (R.u[i] ** 2 + R.v[i] ** 2 + R.w[i] ** 2 - 3 * o * o * R.x[i] ** 2 + o * o * R.z[i] ** 2) / 2, J = i => R.v[i] + 2 * o * R.x[i], e = E(0), j = J(0); R.L = 1e9; for (const dt of [50, 700, 9000, 30000]) { R.drift(dt); near(E(0) / e, 1, 1e-9, 'energy'); near(J(0) / j, 1, 1e-9, 'turning'); near(R.x[1], 3, 1e-9, 'a lane is kept'); }
  near(R.y[1], -4.5 * o * 39750, 1e-6, 'a lane farther out falls behind');
});
test('ring: blocks that hit keep their joint motion and lose what ice loses', () => {
  const R = new Ring({ size: 60, pull: 0 }); R.x.forEach((_, i) => { R.x[i] = (i % 6) * 10 - 25; R.y[i] = (Math.floor(i / 6) % 6) * 10 - 25; R.z[i] = 100 * Math.floor(i / 36) + 1000; R.u[i] = R.v[i] = R.w[i] = 0; }); const s = R.r[0] + R.r[1]; Object.assign(R, { slip: 0 }); R.x[0] = R.y[0] = R.y[1] = R.z[0] = R.z[1] = 0; R.x[1] = s - .001; R.u[0] = 1e-3; R.u[1] = -1e-3; const p = R.m[0] * R.u[0] + R.m[1] * R.u[1];
  R.collide(); assert.equal(R.np, 1); near(R.u[1] - R.u[0], 2e-3 * bounce(2e-3), 1e-9, 'speed apart'); near((R.m[0] * R.u[0] + R.m[1] * R.u[1]) / p, 1, 1e-9, 'joint motion');
  const Q = saved(1.3e8), sum = c => Q[c].reduce((a, q, i) => a + q * Q.m[i], 0), size = Q.u.reduce((a, q, i) => a + Math.abs(q) * Q.m[i], 0), b = ['u', 'v', 'w'].map(sum); Q.drift(200); const c = ['u', 'v', 'w'].map(sum); Q.collide(); ['u', 'v', 'w'].forEach((k, i) => near((sum(k) - c[i]) / size, 0, 1e-12, 'all collisions together')); assert.ok(Q.np > 1000 && b.length);
});
test('ring: gravity agrees with adding up every block, flat, puffed up and with a small moon', () => {
  const wrong = R => { R.next = 0; R.gravity(1); let e = 0, t = 0; const o = R.L / 2; for (let i = 5; i < R.n; i += 41) { let gx = 0, gy = 0, gz = 0; for (let j = 0; j < R.n; j++) { if (j === i) continue; let dx = R.x[j] - R.x[i], dy = R.y[j] - R.y[i]; if (dx > o) { dx -= R.L; dy += R.slip; } else if (dx < -o) { dx += R.L; dy -= R.slip; } dy -= R.L * Math.round(dy / R.L); const h = Math.hypot(dx, dy), dz = R.z[j] - R.z[i], s = Math.max(h * h + dz * dz, (R.r[i] + R.r[j]) ** 2); if (h > o) continue; const f = G * R.m[j] / s ** 1.5 * Math.min(1, 4 * (1 - h / o)); gx += f * dx; gy += f * dy; gz += f * dz; } e += R.m[i] * ((gx - R.ax[i]) ** 2 + (gy - R.ay[i]) ** 2 + (gz - R.az[i]) ** 2); t += R.m[i] * (gx * gx + gy * gy + gz * gz); } return Math.sqrt(e / t); };
  const R = saved(1.3e8); near(wrong(R), 0, .03, 'share that is wrong'); run(R, .3, {}); near(wrong(R), 0, .03, 'neighbours moved on'); R.stir(.003); near(wrong(R), 0, .06, 'puffed up'); near(wrong(run(saved(1.3e8), 1.3, { a: 1.8e8 })), 0, .03, 'with clumps');
});
test('ring: streaks need gravity, and the sheet stays about 16 metres thick', () => {
  const on = run(saved(1.3e8), 1, {}), off = run(saved(1.3e8), 1, { pull: 0 }); near(on.state().thick, 17.5, 3, 'thickness'); assert.ok(uneven(on) > 1.3 * uneven(off), `uneven with ${uneven(on)}, without ${uneven(off)}`);
});
test('ring: puffed up, it settles if blocks bounce like ice and swells if they bounce perfectly', () => {
  const ice = run(saved(1.3e8), .02, { stir: .003 }), t = ice.state().thick; run(ice, 2, {}); assert.ok(t > 70 && ice.state().thick < .55 * t, `${t} to ${ice.state().thick}`); const perfect = run(saved(1.3e8), 1.5, { loss: 0 }); assert.ok(perfect.state().thick > 28, `perfect ${perfect.state().thick}`);
});
test('ring: a small moon grows at 180,000 km and is torn apart at 130,000 km', () => {
  const R = saved(1.3e8), a = heaviest(R); run(R, 2, { a: 1.8e8 }); const b = heaviest(R); run(R, 1.2, { a: 1.3e8 }); const c = heaviest(R); assert.ok(b > 2 * a, `grew from ${a} to ${b}`); assert.ok(c < .55 * b, `torn from ${b} to ${c}`); assert.ok(ICE < 500);
});
