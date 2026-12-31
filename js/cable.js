// One nerve cell as a branching cable: the voltage of every piece of membrane, the gates in it, and the synapses on its spines.
// Lengths in micrometres, voltages in millivolts, times in milliseconds, currents in picoamperes, conductances in nanosiemens, charges in femtocoulombs.
const vtrap = (x, y) => Math.abs(x / y) < 1e-4 ? y * (1 - x / y / 2) : x / (Math.exp(x / y) - 1), sig = x => 1 / (1 + Math.exp(-x));
export const E = { na: 55, k: -90, h: -45, gaba: -75 };
// The gates, the leaks and the capacity are fitted to recordings of this very cell (tools/fit_neuron.mjs, test/recording.json). Conductances in mS/cm2, capacity in uF/cm2: about half
// of what textbooks give, as Eyal and others found in human cells in 2016. The branches are held to low densities, because recordings at the body say little about them.
export const FIT = { cm: 0.4221, gl: 0.004604, el: -73.41, gh: 0.01043, vh: -106.7, nap: 0.06823, ra: 169.3, m: 1.802, md: 0.05012, tm: 4.132, na: 54.07, nad: 7.516, nas: 400.9, nax: 91.52, k: 126.8, kd: 3.608, ks: 846.6, kx: 610.7, vt: -58.66, ax: 1.212, q: 0.6862, qk: 0.5519, soma: 7.2 };
const LO = -130, PER = 4, ROWS = 880, W = 12; // table of gate speeds: every quarter of a millivolt from -130 to 90
export function gates(P, dt) {
  const T = new Float64Array((ROWS + 1) * W);
  for (let i = 0; i <= ROWS; i++) { const v = LO + i / PER, u = v - P.vt, o = i * W, put = (k, a, b, q) => { const s = (a + b) * q; T[o + k] = a / (a + b); T[o + k + 1] = 1 - Math.exp(-dt * s); };
    put(0, .32 * vtrap(-(u - 13), 4), .28 * vtrap(u - 40, 5), P.q); put(2, .128 * Math.exp(-(u - 17) / 18), 4 * sig((u - 40) / 5), P.q); put(4, .032 * vtrap(-(u - 15), 5), .5 * Math.exp(-(u - 10) / 40), P.qk); // fast sodium and potassium, Pospischil and others 2008
    T[o + 6] = sig((v + 35) / 10); T[o + 7] = 1 - Math.exp(-dt * P.tm * (3.3 * Math.exp((v + 35) / 20) + Math.exp(-(v + 35) / 20)) / 1000); // slow potassium
    const a = .00643 * vtrap(v + 154.9 + (-90 - P.vh), 11.9), b = .193 * Math.exp(v / 33.1); T[o + 8] = sig(-(v - P.vh) / 8); T[o + 9] = 1 - Math.exp(-dt * (a + b)); // the current that wakes when the cell is too negative, Kole and others 2006
    T[o + 10] = sig((v + 53) / 5); } // sodium that lingers
  return T;
}
// Synapses as measured in human cortex (Eyal and others 2018): an exciting one opens a fast part, 0.88 nS at its peak, and a slow part, 1.31 nS, which magnesium
// blocks until the voltage has risen. Both act in the head of a spine, behind a neck of 65 megohms. A calming one opens 1 nS straight on the branch, a usual value.
const peak = (up, down) => { const t = up * down / (down - up) * Math.log(down / up); return 1 / (Math.exp(-t / down) - Math.exp(-t / up)); };
export const SYN = { fast: [.88 * peak(.3, 1.8), .3, 1.8], slow: [1.31 * peak(8.02, 34.99), 8.02, 34.99], calm: [1 * peak(.5, 8), .5, 8], neck: .065, most: 6000 }, free = v => 1 / (1 + Math.exp(-.0771 * v) / 3.57);
export class Cable {
  // x: places, r: radii, par: parent of each piece, t: 1 body, 2 axon, 3 and 4 branches. more: membrane of the spines on each piece, in um2
  constructor(x, r, par, t, P = FIT, more) {
    const n = this.n = r.length, f = () => new Float64Array(n); this.P = P; this.par = Int32Array.from(par); this.t = t;
    for (const k of ['v', 'm', 'h', 'k', 'w', 'q', 'area', 'g', 'c', 'gl', 'gna', 'gk', 'gm', 'gh', 'gp', 'd', 'b', 'path', 'gs', 'is', 'inj']) this[k] = f(); this.sh = new Float64Array(n); this.in = 0; this.live = 0; const M = SYN.most; this.on = new Int32Array(M); this.spine = new Int32Array(M); this.st = new Float64Array(M * 5);
    for (let i = 1; i < n; i++) { const p = par[i], L = Math.max(.5, Math.hypot(x[i * 3] - x[p * 3], x[i * 3 + 1] - x[p * 3 + 1], x[i * 3 + 2] - x[p * 3 + 2])), a = p === 0 ? r[i] : .5 * (r[i] + r[p]), A = 2 * Math.PI * a * L; this.area[i] += A / 2; this.area[p] += A / 2; this.path[i] = this.path[p] + L; this.g[i] = Math.PI * a * a / (P.ra * L) * 1e5; } // nS
    this.area[0] += 4 * Math.PI * P.soma * P.soma;
    for (let i = 0; i < n; i++) { const ax = t[i] === 2, start = ax && this.path[i] < 45, S = this.area[i], M = S + (more ? more[i] : 0), far = Math.min(1, this.path[i] / 500), of = (b, d, s, a) => (i === 0 ? b : start ? s : ax ? a : d) * S * .01; // mS/cm2 on um2 is .01 nS
      this.c[i] = P.cm * M * .01; this.gl[i] = P.gl * M * .01; this.gna[i] = of(P.na, P.nad, P.nas, P.nax); this.gk[i] = of(P.k, P.kd, P.ks, P.kx); this.gm[i] = of(P.m, P.md, P.m, 0); this.gp[i] = of(P.nap, 0, P.nap * 6, 0); this.gh[i] = ax ? 0 : P.gh * M * .01 * (1 + 6 * far); this.sh[i] = ax ? P.ax : 0; } // pF, nS
    this.rest(-75);
  }
  rest(v) { this.table(.025); const T = this.T; for (let i = 0; i < this.n; i++) { this.v[i] = v; const a = Math.round((v - LO) * PER) * W, s = Math.round((v + this.sh[i] - LO) * PER) * W; this.m[i] = T[s]; this.h[i] = T[s + 2]; this.k[i] = T[s + 4]; this.w[i] = T[a + 6]; this.q[i] = T[a + 8]; } this.live = 0; this.gs.fill(0); this.is.fill(0); }
  table(dt) { if (this.dt === dt) return; this.dt = dt; this.T = (this.tables ??= new Map()).get(dt) ?? gates(this.P, dt); this.tables.set(dt, this.T); }
  // A synapse opens on piece i: on spine number `spine`, or a calming one if that is negative
  hit(i, spine = 0) { if (this.live >= SYN.most) return; const e = this.live++, o = e * 5; this.on[e] = i; this.spine[e] = spine; this.st.fill(1, o, o + 4); this.st[o + 4] = this.v[i]; }
  sparks(dt) {
    const { st, on, spine, gs, is, v } = this, { fast: A, slow: B, calm: C, neck } = SYN, k = [A[1], A[2], B[1], B[2], C[1], C[2]].map(t => Math.exp(-dt / t));
    for (let e = 0; e < this.live; e++) { let o = e * 5; const i = on[e];
      if (spine[e] < 0) { const a = st[o] *= k[4], b = st[o + 1] *= k[5], g = C[0] * (b - a); gs[i] += g; is[i] += g * E.gaba; if (b > .01) continue; }
      else { const a = st[o] *= k[0], b = st[o + 1] *= k[1], c = st[o + 2] *= k[2], d = st[o + 3] *= k[3], g = A[0] * (b - a) + B[0] * (d - c) * free(st[o + 4]), n = 1 + g * neck; gs[i] += g / n; st[o + 4] = v[i] / n; if (d > .02) continue; }
      const l = --this.live, q = l * 5; on[e] = on[l]; spine[e] = spine[l]; st.copyWithin(o, q, q + 5); e--; } // spent: the last one takes its place
  }
  step(dt) {
    this.table(dt); const { n, T, v, m, h, k, w, q, g, c, gl, gna, gk, gm, gh, gp, d, b, par, sh, gs, is, inj } = this, EL = this.P.el, D = 1 / dt; let na = 0; if (this.live) this.sparks(dt);
    for (let i = 0; i < n; i++) {
      const V = v[i], y = (V - LO) * PER, j = y | 0, f = y - j, a = j * W, z = a + W, mn = gm[i], hc = gh[i]; let s = a, F = f, S = z; if (sh[i]) { const Y = (V + sh[i] - LO) * PER, J = Y | 0; F = Y - J; s = J * W; S = s + W; }
      let e = T[s], M = m[i], H = h[i], K = k[i]; M += (e + (T[S] - e) * F - M) * ((e = T[s + 1]) + (T[S + 1] - e) * F); H += ((e = T[s + 2]) + (T[S + 2] - e) * F - H) * ((e = T[s + 3]) + (T[S + 3] - e) * F); K += ((e = T[s + 4]) + (T[S + 4] - e) * F - K) * ((e = T[s + 5]) + (T[S + 5] - e) * F); m[i] = M; h[i] = H; k[i] = K;
      const N = gna[i] * M * M * M * H + (gp[i] ? gp[i] * ((e = T[a + 10]) + (T[z + 10] - e) * f) : 0); let KK = gk[i] * K * K * K * K, Q = 0;
      if (mn) { const u = w[i] += ((e = T[a + 6]) + (T[z + 6] - e) * f - w[i]) * ((e = T[a + 7]) + (T[z + 7] - e) * f); KK += mn * u; } if (hc) Q = hc * (q[i] += ((e = T[a + 8]) + (T[z + 8] - e) * f - q[i]) * ((e = T[a + 9]) + (T[z + 9] - e) * f));
      const C = c[i] * D; na += N * (55 - V); d[i] = C + N + KK + Q + gl[i] + gs[i]; b[i] = C * V + N * 55 - KK * 90 - Q * 45 + gl[i] * EL + is[i] + inj[i]; gs[i] = is[i] = 0;
    }
    for (let i = n - 1; i > 0; i--) { const p = par[i], G = g[i], f = G / (d[i] += G); d[p] += G - G * f; b[p] += b[i] * f; }
    v[0] = b[0] / d[0]; for (let i = 1; i < n; i++) v[i] = (b[i] + g[i] * v[par[i]]) / d[i];
    this.in += na * dt; // sodium let in
  }
}
// The traced cell with its spines: 1.18 of them on each micrometre of branch, 3.9 um2 of membrane each. The start of the axon,
// where spikes begin, was traced as a mere thread; it is given the 1.2 um of width usual for large pyramidal cells.
export function cell({ x, r, par, t }, P = FIT) {
  const n = r.length, R = new Float64Array(n), more = new Float64Array(n), path = new Float64Array(n); R[0] = r[0];
  for (let i = 1; i < n; i++) { const p = par[i], L = Math.max(.5, Math.hypot(x[i * 3] - x[p * 3], x[i * 3 + 1] - x[p * 3 + 1], x[i * 3 + 2] - x[p * 3 + 2])), s = path[i] = path[p] + L; if (t[i] > 2 && s > 18) more[i] = L * 1.18 * 3.9; R[i] = t[i] > 2 ? r[i] : Math.max(r[i], .6 * Math.min(1, Math.max(0, (62 - s) / 17))); }
  return new Cable(x, R, par, t, P, more);
}
// 24 um near the end of one of the lower branches: the pieces that a cluster of synapses lands on
export function twig({ par, t }, path) { const n = par.length, kids = new Uint8Array(n), o = new Set(); for (let i = 1; i < n; i++) kids[par[i]]++; let k = path.findIndex((s, i) => !kids[i] && t[i] === 3 && s > 170 && s < 260); for (const end = path[k]; end - path[k] < 62; k = par[k]) if (end - path[k] > 38) o.add(k); return o; }
