// One light ray traced back through a spinning black hole, in plain JavaScript: the shader's equations, for tests and for naming what you click.
// Kerr-Schild coordinates, spin axis y, G = c = M = 1.
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const isco = a => { const z1 = 1 + Math.cbrt(1 - a * a) * (Math.cbrt(1 + a) + Math.cbrt(1 - a)), z2 = Math.sqrt(3 * a * a + z1 * z1); return 3 + z2 - Math.sqrt((3 - z1) * (3 + z1 + 2 * z2)); };
export const ks = (p, a) => { const [x, y, z] = p, b = x * x + y * y + z * z - a * a, r = Math.sqrt(.5 * (b + Math.sqrt(b * b + 4 * a * a * y * y))), d = r * r + a * a; return { r, f: 2 * r ** 3 / (r ** 4 + a * a * y * y), l: [(r * x + a * z) / d, y / r, (r * z - a * x) / d] }; };
export const ham = (p, k, E, a) => { const { f, l } = ks(p, a), P = E + dot(l, k); return .5 * (dot(k, k) - E * E - f * P * P); };
export const dH = (p, k, E, a) => {
  const { r, l } = ks(p, a), r2 = r * r, d = r2 + a * a, S = r2 * r2 + a * a * p[1] ** 2, gr = [p[0] * r * r2 / S, p[1] * r * d / S, p[2] * r * r2 / S], f = 2 * r2 * r / S, P = E + dot(l, k);
  const gf = gr.map((g, i) => 6 * r2 * g / S - 2 * r2 * r / S / S * (4 * r2 * r * g + (i === 1 ? 2 * a * a * p[1] : 0))), c = p[0] * k[0] / d + p[2] * k[2] / d - 2 * r / d * (l[0] * k[0] + l[2] * k[2]) - p[1] / r2 * k[1], q = [(r * k[0] - a * k[2]) / d, k[1] / r, (r * k[2] + a * k[0]) / d];
  return gr.map((g, i) => .5 * gf[i] * P * P + f * P * (g * c + q[i]));
};
export const start = (p, d, a) => { const { f, l } = ks(p, a), v = d.map((x, i) => x - (1 - Math.sqrt(1 - f)) * dot(d, l) * l[i]), b = dot(l, v), A = 1 - f, vv = dot(v, v), t = (f * b + Math.sqrt(f * f * b * b + A * (vv + f * b * b))) / A, P = t + b; return { k: v.map((x, i) => x + f * P * l[i]), E: t - f * P }; };
const vel = (p, k, E, a) => { const { f, l } = ks(p, a), P = E + dot(l, k); return { v: k.map((x, i) => x - f * P * l[i]), g: dH(p, k, E, a), w: E + f * P }; }, go = (p, h, v) => p.map((x, i) => x + h * v[i]);
// One step of the shader: four looks at the slope of spacetime, weighed as Runge and Kutta did
export function step(p, k, E, a, fine = 1) {
  const { r } = ks(p, a), hor = 1 + Math.sqrt(1 - a * a), far = Math.max(21, Math.hypot(...p) / 60), h = Math.min(Math.min(far, Math.max(.012, .26 * (r - hor * .72) * (1 + .02 * r))) / Math.max(Math.hypot(...k) / E, .6) / E, Math.max(Math.abs(p[1]) * 1.2, .28 * r) / E) / fine;
  const A = vel(p, k, E, a), B = vel(go(p, h / 2, A.v), go(k, h / 2, A.g), E, a), C = vel(go(p, h / 2, B.v), go(k, h / 2, B.g), E, a), D = vel(go(p, h, C.v), go(k, h, C.g), E, a), mean = q => A[q].map((x, i) => (x + 2 * B[q][i] + 2 * C[q][i] + D[q][i]) / 6);
  return { p: go(p, h, mean('v')), k: go(k, h, mean('g')), v: mean('v'), t: h * (A.w + 2 * B.w + 2 * C.w + D.w) / 6 };
}
// Follows the ray that arrives at p from direction d. disk: [inner, outer] radius of a thin disc in the plane y = 0, or null.
// Returns where it came from ('hole', 'disk' or 'sky') and how far it turned on the way, in radians.
// fine: how many times shorter the steps are than those of the shader. late: the time the light was under way.
export function trace(p, d, a, disk = null, fine = 4) {
  let { k, E } = start(p, d, a), turn = 0, was = d, late = 0; const hor = 1 + Math.sqrt(1 - a * a), R0 = Math.hypot(...p);
  for (let i = 0; i < 6000; i++) {
    const { r } = ks(p, a); if (r < hor * 1.01) return { end: 'hole', turn }; if (Math.hypot(...p) > R0 * 1.2) return { end: 'sky', turn, d: was };
    const s = step(p, k, E, a, fine), n = Math.hypot(...s.v), now = s.v.map(x => x / n); if (r > hor * 1.2) turn += Math.acos(Math.min(1, dot(was, now))); was = now;
    if (disk && p[1] * s.p[1] < 0) { const t = p[1] / (p[1] - s.p[1]), at = p.map((x, j) => x + (s.p[j] - x) * t), R = Math.sqrt(Math.max(0, at[0] ** 2 + at[2] ** 2 - a * a)); if (R > disk[0] && R < disk[1]) return { end: 'disk', turn, r: R, at, above: p[1] > 0, late: late + s.t * t }; }
    p = s.p; k = s.k; late += s.t;
  }
  return { end: 'hole', turn };
}
