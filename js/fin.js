// Places every visible atom of the transistor. Runs in workers, one share of the lattices each.
import { rng } from './gl.js';
export const H = 45, ZC = -2, SI = 1, P = 2, OX = 3, HF = 5, TI = 7, W = 9, SN = 10;
// ---- which material fills a point; x along the channel, y up, z across the fin (nm) ----
export const mat = (x, y, z) => {
  const ax = Math.abs(x), az = Math.abs(z); if (ax > 33 || az > 14) return 0; if (y < 0) return y < -9 ? 0 : az < 3 ? SI : OX;
  if (ax < 15) {
    if (y > 62) return 0; const d = Math.hypot(Math.max(az - 3, 0), Math.max(y - H, 0)); if (d === 0) return SI; if (d < .7) return OX; if (ax > 9) return SN;
    const e = Math.min(d - .7, 9 - ax, y); return e < 1.7 ? HF : e < 4.7 ? TI : W; }
  if (y < 48 && az < 3 + Math.max(0, Math.min(6.5, (y - 9) * .708, (50 - y) * .708))) return SI; // epitaxial source and drain with 54.7 degree facets
  if (ax > 19.5 && y >= 48 && y < 62 && az < 8) return ax < 20.5 || az > 7 || y < 49 ? TI : W; return 0; };
export const CUT = [(x, y, z) => y > 0 && x > 0 && z > ZC, (x, y, z) => y > 0 && z > ZC, (x, y) => y > 0 && x > 0];
// ---- lattices: [material, cell, basis [x, y, z, species], jitter, bounds] ----
const a = .5431, t = a / Math.SQRT2, fcc = [[0, 0, 0], [0, .5, .5], [.5, 0, .5], [.5, .5, 0]], cr = .716, dia = [...fcc, ...fcc.map(q => q.map(v => v + .25))];
const METAL = [[-9.5, 0, -14, 9.5, 62, 14], [19, 47.5, -8.5, 33, 62, 8.5], [-33, 47.5, -8.5, -19, 62, 8.5]]; // gate, two contacts
const LAT = [
  [SI, [t, a, t], [[0, 0, 0, SI], [.5, .5, .5, SI], [.5, .25, 0, SI], [0, .75, .5, SI]], 0, [-33, -9, -9.6, 33, 48, 9.6]],
  [OX, [cr, cr, cr], [...dia.map(q => [...q, OX]), ...fcc.flatMap(q => [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]].map(d => [...q.map((v, i) => v + d[i] / 8), OX + 1]))], .055, [-33, -9, -14, 33, 46, 14]],
  [HF, [.508, .508, .508], [...fcc.map(q => [...q, HF]), ...[0, 1, 2, 3, 4, 5, 6, 7].map(i => [.25 + .5 * (i & 1), .25 + .5 * (i >> 1 & 1), .25 + .5 * (i >> 2), HF + 1])], .03, [-9, 0, -14, 9, 62, 14]],
  [TI, [.424, .424, .424], [...fcc.map(q => [...q, TI]), ...fcc.map(q => [q[0] + .5, q[1], q[2], TI + 1])], .008, [-33, 0, -14, 33, 62, 14], METAL],
  [W, [.3165, .3165, .3165], [[0, 0, 0, W], [.5, .5, .5, W]], .006, [-33, 0, -14, 33, 62, 14], METAL],
  [SN, [.442, .442, .442], [0, 1, 2, 3, 4, 5, 6, 7].map(i => [.5 * (i & 1), .5 * (i >> 1 & 1), .5 * (i >> 2), [0, 3, 5].includes(i) ? SN : SN + 1]), .06, [-15, 0, -14, 15, 62, 14]],
];
const N6 = d => [[d, 0, 0], [-d, 0, 0], [0, d, 0], [0, -d, 0], [0, 0, d], [0, 0, -d]], NEAR = N6(.5), FAR = N6(1.25);

// dop: chance that a silicon atom at x is phosphorus, sampled every 0.5 nm from -33
export function grow(which, dop) {
  const out = [[], [], []];
  for (const li of which) {
    const [m, c, basis, jit, b, parts = [b]] = LAT[li], R = rng(11 + li), n = [0, 1, 2].map(i => Math.ceil((b[i + 3] - b[i]) / c[i])), o = [0, 1, 2].map(i => (b[i] + b[i + 3] - n[i] * c[i]) / 2), far = 1.25, B = 6;
    for (const w of parts) { const lo = [0, 1, 2].map(q => Math.max(0, Math.floor((w[q] - o[q]) / c[q]))), hi = [0, 1, 2].map(q => Math.min(n[q], Math.ceil((w[q + 3] - o[q]) / c[q])));
      for (let I = lo[0]; I < hi[0]; I += B) for (let J = lo[1]; J < hi[1]; J += B) for (let L = lo[2]; L < hi[2]; L += B) {
        const i1 = Math.min(I + B, hi[0]), j1 = Math.min(J + B, hi[1]), l1 = Math.min(L + B, hi[2]); let deep = true; // a block with no surface or cut near it holds nothing you could see
        for (let q = 0; q < 8 && deep; q++) { const x = o[0] + (q & 1 ? i1 * c[0] + far : I * c[0] - far), y = o[1] + (q & 2 ? j1 * c[1] + far : J * c[1] - far), z = o[2] + (q & 4 ? l1 * c[2] + far : L * c[2] - far); if (!mat(x, y, z) || CUT[0](x, y, z) || CUT[1](x, y, z) || CUT[2](x, y, z)) deep = false; } if (deep) continue;
        for (let i = I; i < i1; i++) for (let j = J; j < j1; j++) for (let l = L; l < l1; l++) {
          const X0 = o[0] + (i + .5) * c[0], Y0 = o[1] + (j + .5) * c[1], Z0 = o[2] + (l + .5) * c[2]; let open = 0;
          for (const d of FAR) { const x = X0 + d[0], y = Y0 + d[1], z = Z0 + d[2]; if (!mat(x, y, z)) { open = 7; break; } for (let q = 0; q < 3; q++) if (CUT[q](x, y, z)) open |= 1 << q; } if (!open) continue;
          for (const e of basis) {
            const x = o[0] + (i + e[0]) * c[0] + (R() - .5) * 2 * jit, y = o[1] + (j + e[1]) * c[1] + (R() - .5) * 2 * jit, z = o[2] + (l + e[2]) * c[2] + (R() - .5) * 2 * jit; if (mat(x, y, z) !== m) continue;
            let vis = 0; for (let k = 0; k < 6 && vis !== 7; k++) { const d = NEAR[k], u = x + d[0], v = y + d[1], s = z + d[2], g = v > -9 && !mat(u, v, s); for (let q = 0; q < 3; q++) if (open >> q & 1 && (g || CUT[q](u, v, s)) && !CUT[q](x, y, z)) vis |= 1 << q; }
            if (!vis) continue; let s = e[3]; if (s === SI && y > 0 && R() < dop[Math.round((x + 33) * 2)]) s = P;
            for (let q = 0; q < 3; q++) if (vis >> q & 1) out[q].push(Math.round(x * 500), Math.round(y * 500), Math.round(z * 500), s); } } } } }
  return out.map(v => new Int16Array(v));
}
if (typeof WorkerGlobalScope !== 'undefined') onmessage = e => { const r = grow(e.data.which, e.data.dop); postMessage(r, r.map(v => v.buffer)); };
