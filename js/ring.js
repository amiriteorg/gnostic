// A patch of Saturn's ring: blocks of ice that orbit, pull on each other and collide. Runs in a worker, and in the tests.
// The patch rides along its orbit. x points away from Saturn, y ahead along the orbit, z out of the ring. Metres, kilograms, seconds.
import { rng } from './gl.js';
export const GM = 3.7931e16, G = 6.6743e-11, SATURN = 60268e3, ICE = 450, HEAVY = 400; // Saturn's pull and radius, density of the porous blocks, mass on each square metre of ring
export const omega = a => Math.sqrt(GM / a ** 3), lap = a => 2 * Math.PI / omega(a), clumps = (a, s = HEAVY) => 4 * Math.PI ** 2 * G * s / omega(a) ** 2; // turning rate, time of one orbit, and Toomre's length: how far apart clumps form
export const bounce = v => v > 7.7e-5 ? (v / 7.7e-5) ** -.234 : 1; // share of the speed ice keeps when it hits ice, measured by Bridges, Hatzes and Lin (1984)

export class Ring {
  constructor({ a = 1.3e8, size = 244, heavy = HEAVY, ice = ICE, small = .45, large = 4.5, seed = 7, pull = 1, thick = 3, loss = 1, rest = null } = {}) {
    Object.assign(this, { L: size, heavy, ice, pull, loss, t: 0, turn: 0, slip: 0 }); this.orbit(a); const rnd = rng(seed), r = []; let m = 0; const all = heavy * size * size, k = 4 / 3 * Math.PI * ice;
    while (m < all) { const u = rnd(), q = 1 / Math.sqrt(1 / small ** 2 + u * (1 / large ** 2 - 1 / small ** 2)); r.push(q); m += k * q ** 3; } // many small, few large: numbers fall with the cube of the size, as radio signals sent through the ring showed
    r.sort((p, q) => q - p); const n = this.n = r.length; this.r = Float64Array.from(r); this.m = this.r.map(q => k * q ** 3); for (const c of ['x', 'y', 'z', 'u', 'v', 'w', 'ax', 'ay', 'az']) this[c] = new Float64Array(n);
    if (rest) this.load(rest); else this.scatter(rnd, thick);
    this.grids = []; for (let i = 0; i < n;) { const top = this.r[i]; let j = i; while (j < n && this.r[j] > top / 2) j++; const N = Math.max(1, Math.floor(size / (2 * top + .02))); this.grids.push({ from: i, to: j, top, N, h: size / N, head: new Int32Array(N * N + 1), list: new Int32Array(j - i) }); i = j; }
    this.tree = []; for (let K = 32; K >= 4; K /= 2) { const c = K ** 3; this.tree.push({ K, h: size / K, m: new Float64Array(c), x: new Float64Array(c), y: new Float64Array(c), z: new Float64Array(c) }); } this.first = new Int32Array(32 ** 3 + 1); this.list = new Int32Array(n); this.set = new Int32Array(n); this.near = new Float64Array(5 * n * 2); this.wide = new Float64Array(4 * 8192); this.box = new Float64Array(9); this.todo = new Float64Array(6 * 4096); this.nw = 0; // cubes of 7.6 m, and cubes of cubes
    this.at = new Int32Array(n); this.next = 0; this.pi = new Int32Array(1 << 16); this.pj = new Int32Array(1 << 16); this.ox = new Float64Array(1 << 16); this.oy = new Float64Array(1 << 16);
    if (pull) this.gravity(1);
  }
  // from the largest down, each block goes where it touches no other
  scatter(rnd, up) {
    const { n, L: size } = this, g = 9, C = Math.ceil(size / g), cell = Array.from({ length: C * C }, () => []); 
    for (let i = 0; i < n; i++) { let x, y, z, ok = false; for (let t = 0; !ok; t++) { if (t > 60) { up *= 1.15; t = 0; } x = rnd() * size; y = rnd() * size; z = up * (rnd() + rnd() + rnd() - 1.5) * 1.6; ok = true; const cx = Math.floor(x / g), cy = Math.floor(y / g);
      for (let a = -1; a < 2 && ok; a++) for (let b = -1; b < 2 && ok; b++) for (const j of cell[(cx + a + C) % C * C + (cy + b + C) % C]) { let dx = Math.abs(this.x[j] - x), dy = Math.abs(this.y[j] - y); dx = Math.min(dx, size - dx); dy = Math.min(dy, size - dy); if (dx * dx + dy * dy + (this.z[j] - z) ** 2 < (this.r[i] + this.r[j]) ** 2) { ok = false; break; } } }
      this.x[i] = x; this.y[i] = y; this.z[i] = z; cell[Math.floor(x / g) * C + Math.floor(y / g)].push(i); }
    for (let i = 0; i < n; i++) { this.x[i] -= size / 2; this.y[i] -= size / 2; const c = this.om * .8; this.u[i] = c * (rnd() + rnd() - 1) * 2; this.v[i] = -1.5 * this.om * this.x[i] + c * (rnd() + rnd() - 1); this.w[i] = c * (rnd() + rnd() - 1); }
  }
  // a saved state, taken when the neighbouring patches stand level (slip 0): places, and speeds beyond the plain drift, as whole numbers
  save() { const { n, x, y, z, u, v, w, om, L } = this, o = new Int16Array(6 * n), q = (a, k) => Math.max(-32767, Math.min(32767, Math.round(a * k))); for (let i = 0; i < n; i++) o.set([q(x[i], 65534 / L), q(y[i], 65534 / L), q(z[i], 256), q(u[i], 1e6), q(v[i] + 1.5 * om * x[i], 1e6), q(w[i], 1e6)], 6 * i); return o; }
  load(o) { const { n, x, y, z, u, v, w, om, L } = this; for (let i = 0; i < n; i++) { const k = 6 * i; x[i] = o[k] * L / 65534; y[i] = o[k + 1] * L / 65534; z[i] = o[k + 2] / 256; u[i] = o[k + 3] / 1e6; v[i] = o[k + 4] / 1e6 - 1.5 * om * x[i]; w[i] = o[k + 5] / 1e6; } this.slip = this.next = 0; }
  // move the whole patch to another distance from Saturn; the blocks keep their small random speeds
  orbit(a) { const o = omega(a); if (this.x) for (let i = 0; i < this.n; i++) this.v[i] += 1.5 * (this.om - o) * this.x[i]; this.a = a; this.om = o; this.shear = 1.5 * o * this.L; }
  // Free motion round Saturn, exact for any length of step (Hill's equations)
  drift(dt) {
    const { n, x, y, z, u, v, w, om, L } = this, c = Math.cos(om * dt), s = Math.sin(om * dt), h = L / 2, a1 = 4 - 3 * c, a2 = s / om, a3 = 2 / om * (1 - c), b1 = 6 * (s - om * dt), b3 = (4 * s - 3 * om * dt) / om, c1 = 3 * om * s, d1 = 6 * om * (c - 1), d3 = 4 * c - 3;
    this.t += dt; this.turn += om * dt; this.slip = (this.slip + this.shear * dt) % L; const sl = this.slip, sh = this.shear;
    for (let i = 0; i < n; i++) { const X = x[i], U = u[i], V = v[i], Z = z[i], W = w[i]; let nx = a1 * X + a2 * U + a3 * V, ny = y[i] + b1 * X - a3 * U + b3 * V, nv = d1 * X - 2 * s * U + d3 * V; u[i] = c1 * X + c * U + 2 * s * V;
      z[i] = c * Z + a2 * W; w[i] = -om * s * Z + c * W;
      if (nx >= h) { nx -= L; ny += sl; nv += sh; } else if (nx < -h) { nx += L; ny -= sl; nv -= sh; } // the next patch inward or outward slides past at the speed its orbit gives it
      ny -= L * Math.floor((ny + h) / L); x[i] = nx; y[i] = ny; v[i] = nv; }
  }
  sort(g, from, to, N, h) { // which blocks stand in which square
    const { x, y, at, L } = this, { head, list } = g, o = L / 2; head.fill(0); for (let i = from; i < to; i++) { let a = (x[i] + o) / h | 0, b = (y[i] + o) / h | 0; if (a >= N) a = N - 1; if (b >= N) b = N - 1; const c = a * N + b; at[i] = c; head[c + 1]++; }
    for (let c = 0; c < N * N; c++) head[c + 1] += head[c]; for (let i = to - 1; i >= from; i--) list[--head[at[i] + 1]] = i; for (let c = 0; c < N * N; c++) head[c] = head[c + 1]; head[N * N] = to - from;
  }
  // The pull of all blocks on one share of them. Near blocks count one by one, distant ones as cubes with their mass at its centre; the farther away, the larger the cubes. It fades out between 91 and 122 metres.
  gravity(share, open = .8) {
    const { n, x, y, z, m, r, ax, ay, az, L, slip, tree, first, list, at, near: P, wide: W } = this, o = L / 2, g = G * this.pull, T0 = tree[0], K = T0.K, h = T0.h, cl = v => v < 0 ? 0 : v >= K ? K - 1 : v | 0;
    first.fill(0); for (const t of tree) { t.m.fill(0); t.x.fill(0); t.y.fill(0); t.z.fill(0); }
    for (let i = 0; i < n; i++) { const c = (cl((x[i] + o) / h) * K + cl((y[i] + o) / h)) * K + cl(z[i] / h + K / 2), q = m[i]; at[i] = c; first[c + 1]++; T0.m[c] += q; T0.x[c] += q * x[i]; T0.y[c] += q * y[i]; T0.z[c] += q * z[i]; }
    for (let c = 0; c < K ** 3; c++) first[c + 1] += first[c]; for (let i = n - 1; i >= 0; i--) list[--first[at[i] + 1]] = i; for (let c = 0; c < K ** 3; c++) first[c] = first[c + 1]; first[K ** 3] = n;
    for (let l = 0; l < tree.length; l++) { const t = tree[l], u = tree[l + 1], k = t.K, e = k >> 1; for (let a = 0, c = 0; a < k; a++) for (let b = 0; b < k; b++) for (let d = 0; d < k; d++, c++) { const q = t.m[c]; if (!q) continue; if (u) { const f = ((a >> 1) * e + (b >> 1)) * e + (d >> 1); u.m[f] += q; u.x[f] += t.x[c]; u.y[f] += t.y[c]; u.z[f] += t.z[c]; } t.x[c] /= q; t.y[c] /= q; t.z[c] /= q; } }
    // neighbours share one list of what to count: all blocks in a cube of 15 metres
    const B = this.box, E = tree[1], e = E.K, S = this.set, D = [0, 1, K, K + 1, K * K, K * K + 1, K * K + K, K * K + K + 1]; for (let a = 0, u = 0, turn = 0; a < e; a++) for (let b = 0; b < e; b++) for (let d = 0; d < e; d++, u++) { if (!E.m[u] || turn++ % share !== this.next) continue; const c = ((2 * a) * K + 2 * b) * K + 2 * d; let ns = 0, x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9, z0 = 1e9, z1 = -1e9;
      for (const q of D) for (let k = first[c + q]; k < first[c + q + 1]; k++) { const i = list[k], X = x[i], Y = y[i], Z = z[i]; S[ns++] = i; if (X < x0) x0 = X; if (X > x1) x1 = X; if (Y < y0) y0 = Y; if (Y > y1) y1 = Y; if (Z < z0) z0 = Z; if (Z > z1) z1 = Z; }
      B[0] = x0; B[1] = x1; B[2] = y0; B[3] = y1; B[4] = z0; B[5] = z1; const np = gather(this, open), nw = this.nw; for (let k = 0; k < ns; k++) { const i = S[k]; attract(x[i], y[i], z[i], r[i], P, np, W, nw, o, B); ax[i] = g * B[6]; ay[i] = g * B[7]; az[i] = g * B[8]; } }
    this.next = (this.next + 1) % share;
  }
  pairs() { // every two blocks that touch
    const { x, y, z, r, L, slip } = this, o = L / 2; let n = 0; for (const g of this.grids) this.sort(g, g.from, g.to, g.N, g.h);
    for (let e = 0; e < this.grids.length; e++) for (let f = e; f < this.grids.length; f++) { const E = this.grids[e], g = this.grids[f], { N, h, head, list } = g, same = e === f; // the larger looks for the smaller
      for (let i = E.from; i < E.to; i++) { const R = r[i] + g.top, xi = x[i], yi = y[i], zi = z[i], ri = r[i]; let a0 = Math.floor((xi - R + o) / h), a1 = Math.floor((xi + R + o) / h); if (a1 - a0 >= N) a1 = a0 + N - 1;
        for (let a = a0; a <= a1; a++) { let p = a, sx = 0, sy = 0; if (a < 0) { p += N; sx = -L; sy = slip; } else if (a >= N) { p -= N; sx = L; sy = -slip; } const X = xi - sx, Y = yi - sy, b0 = Math.floor((Y - R + o) / h); let b1 = Math.floor((Y + R + o) / h); if (b1 - b0 >= N) b1 = b0 + N - 1;
          for (let b = b0; b <= b1; b++) { const w = Math.floor(b / N), q = p * N + b - w * N, yy = Y - w * L; for (let k = head[q]; k < head[q + 1]; k++) { const j = list[k]; if (same && j <= i) continue; const dx = x[j] - X, dy = y[j] - yy, dz = z[j] - zi, s = ri + r[j]; if (dx * dx + dy * dy + dz * dz < s * s && n < this.pi.length) { this.pi[n] = i; this.pj[n] = j; this.ox[n] = xi - X; this.oy[n++] = yi - yy; } } } } } }
    return this.np = n;
  }
  collide() { // blocks that touch and still approach bounce, and lose part of their speed; blocks that rest on each other stay apart
    const { x, y, z, u, v, w, m, r, pi, pj, ox, oy, shear, L } = this, n = this.pairs();
    for (let turn = 0; turn < 3; turn++) for (let k = 0; k < n; k++) { const i = pi[k], j = pj[k], sv = ox[k] > 1 ? -shear : ox[k] < -1 ? shear : 0; let dx = x[j] + ox[k] - x[i], dy = y[j] + oy[k] - y[i], dz = z[j] - z[i]; const d = Math.sqrt(dx * dx + dy * dy + dz * dz) || 1e-9; dx /= d; dy /= d; dz /= d;
      const a = (u[j] - u[i]) * dx + (v[j] + sv - v[i]) * dy + (w[j] - w[i]) * dz, mi = m[i], mj = m[j], M = 1 / (mi + mj);
      if (a < 0) { const e = turn ? 0 : this.loss === 1 ? bounce(-a) : 1, J = -(1 + e) * a * M, p = J * mj, q = J * mi; u[i] -= p * dx; v[i] -= p * dy; w[i] -= p * dz; u[j] += q * dx; v[j] += q * dy; w[j] += q * dz; }
      const lap = r[i] + r[j] - d; if (turn === 2 && lap > 0) { const s = .3 * lap * M, p = s * mj, q = s * mi; x[i] -= p * dx; y[i] -= p * dy; z[i] -= p * dz; x[j] += q * dx; y[j] += q * dy; z[j] += q * dz; } }
  }
  step(dt, share = 8) { const { n, u, v, w, ax, ay, az } = this; this.drift(dt); if (this.pull) { this.gravity(share); for (let i = 0; i < n; i++) { u[i] += ax[i] * dt; v[i] += ay[i] * dt; w[i] += az[i] * dt; } } this.collide(); }
  stir(speed, seed = 3) { const rnd = rng(seed), g = () => (rnd() + rnd() + rnd() - 1.5) * 2; for (let i = 0; i < this.n; i++) { this.w[i] += speed * g(); this.z[i] += speed / this.om * g(); } } // puff the ring up: tilt each orbit a little, each its own way
  // typical sideways and up-and-down speed, and thickness: twice the distance that two thirds of the mass keep to, times 1.7 for an even slab of the same spread
  state() { const { n, x, z, u, v, w, m, om } = this; let M = 0, a = 0, b = 0, c = 0, h = 0, z0 = 0; for (let i = 0; i < n; i++) { M += m[i]; a += m[i] * u[i] ** 2; b += m[i] * (v[i] + 1.5 * om * x[i]) ** 2; c += m[i] * w[i] ** 2; h += m[i] * z[i] ** 2; z0 += m[i] * z[i]; } z0 /= M; return { u: Math.sqrt(a / M), v: Math.sqrt(b / M), w: Math.sqrt(c / M), thick: Math.sqrt(12 * (h / M - z0 * z0)), mass: M }; }
}
// For the blocks inside a box: which others to count one by one, and which cubes to take whole because they look small from there
function gather(R, open) {
  const { tree, first, list, x, y, z, m, r, near: P, wide: W, todo: S, box: B, L, slip } = R, o = L / 2, k2 = 1 / open ** 2, x0 = B[0], x1 = B[1], y0 = B[2], y1 = B[3], z0 = B[4], z1 = B[5], top = tree.length - 1, H = tree[top].h, N = tree[top].K; let np = 0, nw = 0, ns = 0;
  for (let p = -1; p < 2; p++) for (let a = 0; a < N; a++) { const X = a * H - o + p * L; if (X > x1 + o || X + H < x0 - o) continue; for (let b = 0; b < N; b++) { const Y = b * H - o - p * slip; for (let q = Math.ceil((y0 - o - Y - H) / L); Y + q * L <= y1 + o; q++) for (let d = 0; d < N; d++) { if (!tree[top].m[(a * N + b) * N + d]) continue; S[ns++] = top; S[ns++] = a; S[ns++] = b; S[ns++] = d; S[ns++] = p * L; S[ns++] = q * L - p * slip; } } }
  while (ns) { const sy = S[--ns], sx = S[--ns], d = S[--ns], b = S[--ns], a = S[--ns], l = S[--ns], t = tree[l], K = t.K, h = t.h, c = (a * K + b) * K + d, X = t.x[c] + sx, Y = t.y[c] + sy, Z = t.z[c], dx = X < x0 ? x0 - X : X > x1 ? X - x1 : 0, dy = Y < y0 ? y0 - Y : Y > y1 ? Y - y1 : 0, dz = Z < z0 ? z0 - Z : Z > z1 ? Z - z1 : 0, e = dx * dx + dy * dy;
    if (e > (o + 1.42 * h) ** 2) continue; if (e + dz * dz > h * h * k2) { if (e < o * o) { W[nw++] = X; W[nw++] = Y; W[nw++] = Z; W[nw++] = t.m[c]; } continue; }
    if (l) { const u = tree[l - 1], k = u.K, M = u.m; for (let i = 0; i < 8; i++) { const A = 2 * a + (i >> 2), C = 2 * b + (i >> 1 & 1), D = 2 * d + (i & 1); if (!M[(A * k + C) * k + D]) continue; S[ns++] = l - 1; S[ns++] = A; S[ns++] = C; S[ns++] = D; S[ns++] = sx; S[ns++] = sy; } }
    else for (let k = first[c]; k < first[c + 1]; k++) { const j = list[k]; P[np++] = x[j] + sx; P[np++] = y[j] + sy; P[np++] = z[j]; P[np++] = m[j]; P[np++] = r[j]; } }
  R.nw = nw; return np;
}
function attract(X, Y, Z, r, P, np, W, nw, o, out) {
  let fx = 0, fy = 0, fz = 0; const F = .75 * o, F2 = F * F, o2 = o * o, inv = 1 / (o - F); for (let e = 0; e < np; e += 5) { const dx = P[e] - X, dy = P[e + 1] - Y, dz = P[e + 2] - Z, t = r + P[e + 4], t2 = t * t, d2 = dx * dx + dy * dy + dz * dz, s = d2 > t2 ? d2 : t2, f = P[e + 3] / (s * Math.sqrt(s)); fx += f * dx; fy += f * dy; fz += f * dz; }
  for (let e = 0; e < nw; e += 4) { const dx = W[e] - X, dy = W[e + 1] - Y, dz = W[e + 2] - Z, a = dx * dx + dy * dy; if (a >= o2) continue; const s = a + dz * dz; let f = W[e + 3] / (s * Math.sqrt(s)); if (a > F2) f *= (o - Math.sqrt(a)) * inv; fx += f * dx; fy += f * dy; fz += f * dz; }
  out[6] = fx; out[7] = fy; out[8] = fz;
}
// In a worker: hold one patch and move it on whenever the page asks. Places go back and forth in the same two buffers.
if (typeof WorkerGlobalScope !== 'undefined') { let R; onmessage = ({ data: q }) => { if (q.make) R = new Ring(q.make); else { const r = serve(R, q); postMessage(r, [r.buf.buffer]); } }; }
export function serve(R, q) {
  if (q.load) { R.orbit(q.a); R.load(q.load); } else if (q.a !== R.a) R.orbit(q.a); if (q.stir) R.stir(q.stir); R.pull = q.pull; R.loss = q.loss;
  const t0 = performance.now(), k = q.time > 0 ? Math.max(1, Math.ceil(q.time / (lap(R.a) / 900) - .01)) : 0; for (let i = 0; i < k; i++) R.step(q.time / k, 6);
  const { n, x, y, z, u, v, w, om } = R, b = q.buf; for (let i = 0, j = 0; i < n; i++) { b[j++] = x[i]; b[j++] = y[i]; b[j++] = z[i]; b[j++] = Math.sqrt(u[i] ** 2 + (v[i] + 1.5 * om * x[i]) ** 2 + w[i] ** 2); }
  return { buf: b, slip: R.slip, time: q.time, steps: k, ms: performance.now() - t0, thick: R.state().thick, fresh: !!q.load };
}
