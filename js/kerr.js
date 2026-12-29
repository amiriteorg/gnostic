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
// Follows the ray that arrives at p from direction d. disk: [inner, outer] radius of a thin disc in the plane y = 0, or null.
// Returns where it came from ('hole', 'disk' or 'sky') and how far it turned on the way, in radians.
export function trace(p, d, a, disk = null) {
  let { k, E } = start(p, d, a), turn = 0, was = d; const hor = 1 + Math.sqrt(1 - a * a), R0 = Math.hypot(...p);
  const vel = (q, m) => { const { f, l } = ks(q, a), P = E + dot(l, m); return m.map((x, i) => x - f * P * l[i]); };
  for (let i = 0; i < 6000; i++) {
    const { r } = ks(p, a); if (r < hor * 1.01) return { end: 'hole', turn }; if (Math.hypot(...p) > R0 * 1.2) return { end: 'sky', turn, d: was };
    const h = Math.min(.02 * r, Math.max(1, R0 / 200)) / E, v = vel(p, k), g = dH(p, k, E, a), q = p.map((x, j) => x + h / 2 * v[j]), m = k.map((x, j) => x + h / 2 * g[j]), v2 = vel(q, m), g2 = dH(q, m, E, a), to = p.map((x, j) => x + h * v2[j]);
    const n = Math.hypot(...v2), now = v2.map(x => x / n); if (r > hor * 1.2) turn += Math.acos(Math.min(1, dot(was, now))); was = now;
    if (disk && p[1] * to[1] < 0) { const t = p[1] / (p[1] - to[1]), at = p.map((x, j) => x + (to[j] - x) * t), R = Math.sqrt(Math.max(0, at[0] ** 2 + at[2] ** 2 - a * a)); if (R > disk[0] && R < disk[1]) return { end: 'disk', turn, r: R, at, above: p[1] > 0 }; }
    p = to; k = k.map((x, j) => x + h * g2[j]);
  }
  return { end: 'hole', turn };
}
