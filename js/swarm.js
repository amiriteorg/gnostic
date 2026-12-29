// The conduction electrons of the fin, one particle each, moving in the solver's field.
// Free flight under the local force, interrupted by collisions that re-draw a thermal velocity. nm, ps, V.
// The solver assumes many collisions along the channel; these particles make only about two. SHIFT lowers the barrier for them
// by one fixed amount; particle current and charge then agree with the solver to within 15% from 0.3 to 0.7 V on the gate.
import { VT } from './device.js';
const QM = 6.765e5, SIG = Math.sqrt(VT * QM), CAP = 2600; // q/m* for m* = 0.26 m0, thermal speed per axis
export const END = 33, RES = 25, SHIFT = .0125;
const win = x => .5 * (Math.tanh((x + 10) / 1.5) - Math.tanh((x - 10) / 1.5));
export class Swarm {
  constructor(d, R) { this.d = d; this.R = R; this.n = 0; for (const k of ['x', 'y', 'z', 'u', 'v', 'w', 'tx', 'ty', 'tz', 'age']) this[k] = new Float32Array(CAP); this.fx = new Float64Array(d.n); this.fz = new Float64Array(d.n); this.tau = new Float64Array(d.n); this.field(); this.over = 0; this.ps = 0; this.fill(); }
  gauss() { const { R } = this; return Math.sqrt(-2 * Math.log(1 - R())) * Math.cos(2 * Math.PI * R()); }
  field() { const { d, fx, fz, tau } = this, { nx, nz, dx, dz, psi } = d; for (let i = 0; i < nx; i++) for (let k = 0; k < nz; k++) { const c = i * nz + k, a = i ? c - nz : c, b = i < nx - 1 ? c + nz : c, e = k ? c - 1 : c, f = k < nz - 1 ? c + 1 : c; const X = j => j * dx - d.ext; fx[c] = (psi[b] - psi[a] + SHIFT * (win(X(i < nx - 1 ? i + 1 : i)) - win(X(i ? i - 1 : i)))) / ((b - a) / nz * dx); fz[c] = (psi[f] - psi[e]) / ((f - e) * dz); const E = Math.abs(fx[c]) * 1e7; tau[c] = d.mu * 100 / QM / Math.sqrt(1 + (d.mu * E / d.vsat) ** 2); } }
  put(x, y, z, age = 1) { if (this.n >= CAP) return; const i = this.n++; this.x[i] = this.tx[i] = x; this.y[i] = this.ty[i] = y; this.z[i] = this.tz[i] = z; this.u[i] = SIG * this.gauss(); this.v[i] = SIG * this.gauss(); this.w[i] = SIG * this.gauss(); this.age[i] = age; }
  drop(i) { const j = --this.n; for (const k of ['x', 'y', 'z', 'u', 'v', 'w', 'tx', 'ty', 'tz', 'age']) this[k][i] = this[k][j]; }
  fill() { const { d, R } = this; let owe = 0; this.n = 0; for (let x = -END; x < END; x += .5) for (let z = -2.75; z < 3; z += .5) { owe += d.at(d.el, x + .25, z) * .25 * d.H; while (owe > R()) { owe--; this.put(x + .5 * R(), R() * d.H, z - .25 + .5 * R()); } } }
  step(dt) {
    const { d, R, x, y, z, u, v, w, tx, ty, tz, age } = this, h = dt * QM, kt = 1 - Math.exp(-dt / .010), W = d.W / 2, H = d.H; let L = 0, Q = 0; this.ps += dt;
    for (let i = this.n - 1; i >= 0; i--) {
      const inside = Math.abs(x[i]) < d.ext, a = Math.max(0, Math.min(d.nx - 1, Math.round((x[i] + d.ext) / d.dx))) * d.nz;
      if (inside) { const q = Math.max(0, Math.min(d.nz - 1.001, (z[i] + W) / d.dz)), k = q | 0, f = q - k; u[i] += h * (this.fx[a + k] * (1 - f) + this.fx[a + k + 1] * f); w[i] += h * (this.fz[a + k] * (1 - f) + this.fz[a + k + 1] * f); }
      const x0 = x[i]; x[i] += u[i] * dt; y[i] += v[i] * dt; z[i] += w[i] * dt; age[i] = Math.min(1, age[i] + dt * 40);
      if (x0 < 0 && x[i] >= 0) this.over++; else if (x0 >= 0 && x[i] < 0) this.over--;
      if (Math.abs(x[i]) > END) { x[i] = Math.sign(x[i]) * 2 * END - x[i]; u[i] = -u[i]; } if (Math.abs(z[i]) > W) { z[i] = Math.sign(z[i]) * 2 * W - z[i]; w[i] = -w[i]; } if (y[i] < 0) { y[i] = -y[i]; v[i] = -v[i]; } else if (y[i] > H) { y[i] = 2 * H - y[i]; v[i] = -v[i]; }
      if (R() < 1 - Math.exp(-dt / this.tau[a + (d.nz >> 1)])) { u[i] = SIG * this.gauss(); v[i] = SIG * this.gauss(); w[i] = SIG * this.gauss(); }
      tx[i] += (x[i] - tx[i]) * kt; ty[i] += (y[i] - ty[i]) * kt; tz[i] += (z[i] - tz[i]) * kt;
      if (x[i] < -RES) L++; else if (x[i] > RES) Q++;
    }
    const want = Math.round(d.Nd * d.W * d.H * (END - RES)); // the metal contacts hold the ends at the doping density
    for (; L < want; L++) this.put(-END + (END - RES) * R(), R() * H, (R() - .5) * d.W, 0); for (; Q < want; Q++) this.put(END - (END - RES) * R(), R() * H, (R() - .5) * d.W, 0);
    for (let i = this.n - 1; i >= 0 && (L > want || Q > want); i--) if (L > want && x[i] < -RES) { this.drop(i); L--; } else if (Q > want && x[i] > RES) { this.drop(i); Q--; }
  }
  between(a, b) { let s = 0; for (let i = 0; i < this.n; i++) if (this.x[i] > a && this.x[i] < b) s++; return s; }
  heat(i) { return (this.u[i] ** 2 + this.v[i] ** 2 + this.w[i] ** 2) / (2 * SIG * SIG); } // kinetic energy in kT
}
