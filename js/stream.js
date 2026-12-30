// Water flowing past a round rod, solved by the lattice Boltzmann method: nine directions, incompressible form, stresses filtered at every step.
// The scene runs these same rules on the graphics card. This copy runs on the processor, for the tests.
export const CX = [0, 1, 0, -1, 0, 1, -1, -1, 1], CY = [0, 0, 1, 0, -1, 1, 1, -1, -1], OPP = [0, 3, 4, 1, 2, 7, 8, 5, 6], FLIP = [0, 1, 4, 3, 2, 8, 7, 6, 5], W = [4 / 9, ...Array(4).fill(1 / 9), ...Array(4).fill(1 / 36)];
export const ROD = .007, NU = 1.004e-6, RHO = 998.2; // rod in metres; water at 20 degrees: m2/s, kg/m3
export const TOP = 180, FASTEST = .1; // highest Reynolds number offered, and how many cells the stream moves in one step at it
export const speed = re => re * NU / ROD; // m/s
// n: cells across the rod. One step always lasts the same time, so the stream can be made faster or slower while it flows.
export const units = (n, fastest = FASTEST) => { const nu = fastest * n / TOP, dx = ROD / n, dt = nu * dx * dx / NU; return { n, nu, dx, dt, keep: 1 - 1 / (3 * nu + .5), u: re => re * nu / n, force: RHO * dx ** 3 / dt ** 2, pressure: RHO * (dx / dt) ** 2 / 3 }; }; // force: newtons on each metre of rod, for one unit
// how far away the wall is along one link, as a share of that link
export const reach = (x, y, cx, cy, r) => { const a = cx * cx + cy * cy, b = x * cx + y * cy; return (-b - Math.sqrt(Math.max(b * b - a * (x * x + y * y - r * r), 0))) / a; };
const eq = (i, p, u, v) => { const c = CX[i] * u + CY[i] * v; return W[i] * (p + 3 * c + 4.5 * c * c - 1.5 * (u * u + v * v)); };

export class Stream {
  constructor(n, wide = 12, long = 28, ahead = 7, fastest = FASTEST) {
    Object.assign(this, units(n, fastest)); const w = this.w = wide * n, l = this.l = long * n, N = w * l, r = this.r = n / 2, cx = this.cx = ahead * n, cy = this.cy = (w - 1) / 2, F = () => new Float64Array(N * 9);
    this.f = F(); this.g = F(); for (const k of ['p', 'ux', 'uy']) this[k] = new Float64Array(N); this.kind = new Uint8Array(N); this.spin = this.u0 = this.want = 0; // spin: angle per step
    for (let y = 0; y < w; y++) for (let x = 0; x < l; x++) { const d = Math.hypot(x - cx, y - cy); this.kind[y * l + x] = d < r ? 2 : d < r + 1.5 ? 1 : 0; } // inside the rod, beside it, open water
  }
  start(re) { this.u0 = this.want = this.u(re); for (let k = 0; k < this.kind.length; k++) for (let i = 0; i < 9; i++) this.f[k * 9 + i] = this.kind[k] === 2 ? 0 : eq(i, 0, this.u0, 0); return this; }
  step() {
    const { w, l, f, g, cx, cy, r, kind, keep, spin, p: P, ux: U, uy: V } = this, push = this.want - this.u0, h = new Float64Array(9); let fx = 0, fy = 0; this.u0 = this.want;
    for (let y = 0; y < w; y++) for (let x = 0; x < l; x++) {
      const at = y * l + x, k = y * l + Math.min(l - 2, Math.max(1, x)), X = k - y * l; if (kind[k] === 2) continue; let p = 0, u = 0, v = 0, a = 0, b = 0, d = 0;
      for (let i = 0; i < 9; i++) {
        const sy = y - CY[i], s = k - CY[i] * l - CX[i], j = OPP[i];
        if (sy < 0 || sy >= w) h[i] = f[(k - CX[i]) * 9 + FLIP[i]]; // the sides let water slide along them
        else if (kind[k] && kind[s] === 2) { // what left for the wall comes back, from where the wall really is
          const x0 = X - cx, y0 = y - cy, q = reach(x0, y0, CX[j], CY[j], r), m = 6 * W[i] * spin * (CY[i] * (x0 + q * CX[j]) - CX[i] * (y0 + q * CY[j]));
          h[i] = q < .5 ? 2 * q * f[k * 9 + j] + (1 - 2 * q) * f[(k + CY[i] * l + CX[i]) * 9 + j] + m : (f[k * 9 + j] + (2 * q - 1) * f[k * 9 + i] + m) / (2 * q);
          const e = f[k * 9 + j] + h[i] + 2 * W[i]; if (x === X) { fx += CX[j] * e; fy += CY[j] * e; }
        } else h[i] = f[s * 9 + i];
        p += h[i]; u += CX[i] * h[i]; v += CY[i] * h[i];
      }
      for (let i = 1; i < 9; i++) { const z = h[i] - eq(i, p, u, v); a += CX[i] * CX[i] * z; b += CY[i] * CY[i] * z; d += CX[i] * CY[i] * z; }
      a = (a - b) / 2 * keep; d *= keep; // the part of the stress that stretches; the part that squeezes is let go, which quiets sound
      if (x === 0) { u = this.u0; v = a = d = 0; } if (x === l - 1) p = a = d = 0; P[at] = p; U[at] = u; V[at] = v;
      for (let i = 0; i < 9; i++) g[at * 9 + i] = eq(i, p, u, v) + 4.5 * W[i] * ((CX[i] * CX[i] - CY[i] * CY[i]) * a + 2 * CX[i] * CY[i] * d) + 3 * W[i] * CX[i] * push;
    }
    this.f = g; this.g = f; this.fx = fx; this.fy = fy;
  }
  // push on the rod, as a share of the stream's own pressure on its width: along the stream and to the side
  get drag() { return this.fx / (.5 * this.u0 ** 2 * this.n); } get lift() { return this.fy / (.5 * this.u0 ** 2 * this.n); }
}
