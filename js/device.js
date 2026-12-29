// Self-consistent Poisson + drift-diffusion solver for a double-gate slice of a fin transistor (x along the channel, z across the fin).
// Lengths nm, potentials V, densities per nm^3, current uA.
const Q_EPS = 18.0951; // q/eps0 in V nm (1 electron per nm^3 -> V/nm^2)
export const VT = .025852, NI = 1.0e-11, EPS_SI = 11.7, EPS_OX = 3.9;
export class Device {
  constructor({ L = 18, W = 6, H = 45, ext = 24, eot = .9, Nd = .1, mu = 260, vsat = 1.07e7, phi = .43 } = {}) {
    Object.assign(this, { L, W, H, ext, eot, Nd, mu, vsat, phi }); this.dx = .75; this.dz = .5; this.nx = Math.round(2 * ext / this.dx) + 1; this.nz = Math.round(W / this.dz) + 1; const n = this.n = this.nx * this.nz;
    this.dop = new Float64Array(n); this.psi = new Float64Array(n); this.el = new Float64Array(n); this.fn = new Float64Array(n); this.gate = new Uint8Array(this.nx); this.vg = 0; this.vd = .7;
    const edge = L / 2 + 2.2, s = 1.1; for (let i = 0; i < this.nx; i++) { const x = i * this.dx - ext; this.gate[i] = Math.abs(x) <= L / 2 + 1e-9 ? 1 : 0; for (let k = 0; k < this.nz; k++) this.dop[i * this.nz + k] = Nd / (1 + Math.exp((edge - Math.abs(x)) / s)); }
    this.vbi = VT * Math.log(Nd / NI); for (let i = 0; i < n; i++) { this.psi[i] = VT * Math.log(Math.max(this.dop[i], 1e-9) / NI); this.el[i] = this.dop[i]; }
    this.bw = this.nz; this.A = new Float64Array(n * (2 * this.bw + 1)); this.r = new Float64Array(n);
  }
  solve() { // banded Gaussian elimination, diagonally dominant so no pivoting
    const { A, r, n, bw } = this, w = 2 * bw + 1;
    for (let i = 0; i < n; i++) { const d = A[i * w + bw]; for (let j = 1; j <= bw && i + j < n; j++) { const f = A[(i + j) * w + bw - j] / d; if (f) { for (let k = 1; k <= bw; k++) A[(i + j) * w + bw - j + k] -= f * A[i * w + bw + k]; r[i + j] -= f * r[i]; } } }
    for (let i = n - 1; i >= 0; i--) { let s = r[i]; for (let k = 1; k <= bw && i + k < n; k++) s -= A[i * w + bw + k] * r[i + k]; r[i] = s / A[i * w + bw]; }
  }
  poisson() { // one damped Newton step at fixed quasi-Fermi level
    const { nx, nz, dx, dz, psi, el, dop, A, r, bw, gate } = this, w = 2 * bw + 1, cox = EPS_OX / this.eot / EPS_SI; A.fill(0); let worst = 0;
    for (let i = 0; i < nx; i++) for (let k = 0; k < nz; k++) { const c = i * nz + k, o = c * w + bw; if (i === 0 || i === nx - 1) { A[o] = 1; r[c] = this.vbi + (i ? this.vd : 0) - psi[c]; continue; }
      const hz = k === 0 || k === nz - 1 ? .5 : 1, gx = dz * hz / dx, gz = dx / dz; let f = 0, d = 0; for (const [q, g] of [[c - nz, gx], [c + nz, gx], [k ? c - 1 : -1, gz], [k < nz - 1 ? c + 1 : -1, gz]]) if (q >= 0) { f += g * (psi[q] - psi[c]); d -= g; A[o + q - c] += g; }
      if (hz === .5 && gate[i]) { const g = cox * dx; f += g * (this.vg + this.vbi - this.phi - psi[c]); d -= g; } const v = dx * dz * hz * Q_EPS / EPS_SI; f += v * (dop[c] - el[c]); d -= v * el[c] / VT; A[o] += d; r[c] = -f; }
    this.solve(); for (let c = 0; c < this.n; c++) { let u = r[c]; worst = Math.max(worst, Math.abs(u)); u = Math.max(-.1, Math.min(.1, u)); psi[c] += u; el[c] *= Math.exp(u / VT); } return worst;
  }
  static B(x) { return Math.abs(x) < 1e-3 ? 1 - x / 2 + x * x / 12 : x / (Math.exp(x) - 1); }
  mob(a, b, d) { const E = Math.abs(this.psi[a] - this.psi[b]) / d * 1e7; const m = this.mu; return m / Math.sqrt(1 + (m * E / this.vsat) ** 2); }
  continuity() { // Scharfetter-Gummel
    const { nx, nz, dx, dz, psi, el, A, r, bw } = this, w = 2 * bw + 1; A.fill(0);
    for (let i = 0; i < nx; i++) for (let k = 0; k < nz; k++) { const c = i * nz + k, o = c * w + bw; if (i === 0 || i === nx - 1) { A[o] = 1; r[c] = this.Nd; continue; } const hz = k === 0 || k === nz - 1 ? .5 : 1; r[c] = 0;
      for (const [q, g, h] of [[c - nz, dz * hz / dx, dx], [c + nz, dz * hz / dx, dx], [k ? c - 1 : -1, dx / dz, dz], [k < nz - 1 ? c + 1 : -1, dx / dz, dz]]) if (q >= 0) { const m = this.mob(c, q, h) / this.mu, u = (psi[q] - psi[c]) / VT; A[o + q - c] += m * g * Device.B(-u) * 1; A[o] -= m * g * Device.B(u); } }
    // flux c->q of electrons ~ n_c B(-(psi_q-psi_c)/VT)... signs follow el = exp(psi) equilibrium: n_q B(u) = n_c B(-u)
    for (let i = 1; i < nx - 1; i++) for (let k = 0; k < nz; k++) { const c = i * nz + k, o = c * w + bw; let d = 0; for (const q of [c - nz, c + nz, k ? c - 1 : -1, k < nz - 1 ? c + 1 : -1]) if (q >= 0) { const hz = k === 0 || k === nz - 1 ? .5 : 1, X = Math.abs(q - c) === nz, g = X ? dz * hz / dx : dx / dz, m = this.mob(c, q, X ? dx : dz) / this.mu, u = (psi[q] - psi[c]) / VT; A[o + q - c] = m * g * Device.B(u); d -= m * g * Device.B(-u); } A[o] = d; }
    this.solve(); for (let c = 0; c < this.n; c++) el[c] = Math.max(r[c], 1e-24);
  }
  iterate(k = 1) { let w = 0; for (let i = 0; i < k; i++) { w = this.poisson(); this.poisson(); this.continuity(); } return w; }
  converge(tol = 1e-5, max = 400) { let i = 0; while (this.iterate() > tol && i < max) i++; return i; }
  current(i = this.nx >> 1) { const { nz, dz, dx, psi, el } = this; let s = 0; for (let k = 0; k < nz; k++) { const a = i * nz + k, b = a + nz, hz = k === 0 || k === nz - 1 ? .5 : 1, u = (psi[b] - psi[a]) / VT, D = this.mob(a, b, dx) * VT; s += D * hz * dz / dx * (el[a] * Device.B(-u) - el[b] * Device.B(u)); } return s * this.H * 1.602177e-19 * 1e14 * 1e6; } // cm2/s -> nm2/s, then uA
  inChannel() { let s = 0; for (let i = 0; i < this.nx; i++) if (this.gate[i]) for (let k = 0; k < this.nz; k++) s += this.el[i * this.nz + k] * (k === 0 || k === this.nz - 1 ? .5 : 1); return s * this.dx * this.dz * this.H; }
  at(A, x, z) { const u = Math.max(0, Math.min(this.nx - 1.001, (x + this.ext) / this.dx)), v = Math.max(0, Math.min(this.nz - 1.001, (z + this.W / 2) / this.dz)), i = u | 0, k = v | 0, a = u - i, b = v - k, c = i * this.nz + k; return (A[c] * (1 - b) + A[c + 1] * b) * (1 - a) + (A[c + this.nz] * (1 - b) + A[c + this.nz + 1] * b) * a; }
}
