// A traced human neuron with the cable equation and Hodgkin-Huxley channels solved live along all of its branches.
import { unpack, rng, V, M } from '../gl.js';
const CONE = `layout(location=0) in vec4 a; layout(location=1) in vec4 b; layout(location=2) in vec2 id; uniform sampler2D uVm; uniform float uFat,uGlow; uniform vec3 uBase;
float vm(float i){ int k=int(i); return texelFetch(uVm,ivec2(k&63,k>>6),0).r; }
vec3 heat(float v){ float x=clamp((v+66.)/100.,0.,1.); return mix(mix(vec3(.05,.10,.30),vec3(.95,.22,.05),smoothstep(.06,.42,x)),vec3(1.,.86,.55),smoothstep(.42,.95,x)); }
void body(inout Body B){ B.a=a.xyz; B.b=b.xyz; B.ra=a.w*uFat; B.rb=b.w*uFat; float v=mix(vm(id.x),vm(id.y),.5),x=clamp((v+64.)/84.,0.,1.); B.color=mix(uBase,heat(v),smoothstep(.02,.45,x)); B.emit=uGlow*smoothstep(.10,.95,x); }`;
const E_L = -70, E_NA = 55, E_K = -90, CM = 1, RA = 150; // mV, mV, mV, uF/cm2, ohm cm
const vtrap = (x, y) => Math.abs(x / y) < 1e-4 ? y * (1 - x / y / 2) : x / (Math.exp(x / y) - 1);
export class Cable { // implicit (Hines) solver on the branching tree; lengths um, conductances mS/cm2
  constructor(x, r, par, t) {
    const n = this.n = r.length; this.par = par; this.t = t; this.v = new Float64Array(n).fill(E_L); this.m = new Float64Array(n); this.h = new Float64Array(n); this.nn = new Float64Array(n); this.w = new Float64Array(n); this.area = new Float64Array(n); this.g = new Float64Array(n); this.gna = new Float64Array(n); this.gk = new Float64Array(n); this.gm = new Float64Array(n); this.gl = new Float64Array(n); this.syn = new Float64Array(n); this.d = new Float64Array(n); this.b = new Float64Array(n); this.path = new Float64Array(n); this.q = 0;
    for (let i = 1; i < n; i++) { const p = par[i], L = Math.max(.5, Math.hypot(x[i * 3] - x[p * 3], x[i * 3 + 1] - x[p * 3 + 1], x[i * 3 + 2] - x[p * 3 + 2])), a = p === 0 ? r[i] : .5 * (r[i] + r[p]), A = 2 * Math.PI * a * L; this.area[i] += A / 2; this.area[p] += A / 2; this.path[i] = this.path[p] + L; this.g[i] = Math.PI * a * a / (RA * L) * 100; } // um2/(ohm cm um) -> 1e-6 S*... in uS*1e-... see below
    this.area[0] += 4 * Math.PI * r[0] * r[0];
    for (let i = 0; i < n; i++) { const ax = t[i] === 2, s = this.path[i], ais = ax && s < 45; const spine = !ax && i && s > 30 ? 1.9 : 1; this.area[i] *= 1; this.gl[i] = .027 * spine; this.cm ??= new Float64Array(n); this.cm[i] = CM * spine; this.gna[i] = i === 0 ? 300 : ais ? 1600 : ax ? 300 : 30; this.gk[i] = this.gna[i] * .5; this.gm[i] = i === 0 ? .10 : ax ? 0 : .04; }
    for (let i = 0; i < n; i++) { const [am, bm, ah, bh, an, bn] = this.rates(this.v[i]); this.m[i] = am / (am + bm); this.h[i] = ah / (ah + bh); this.nn[i] = an / (an + bn); }
  }
  rates(v) { const VT = -58, u = v - VT; return [.32 * vtrap(-(u - 13), 4), .28 * vtrap(u - 40, 5), .128 * Math.exp(-(u - 17) / 18), 4 / (1 + Math.exp(-(u - 40) / 5)), .032 * vtrap(-(u - 15), 5), .5 * Math.exp(-(u - 10) / 40)]; } // cortical pyramidal kinetics, Pospischil et al. 2008
  step(dt) { // ms
    const { n, v, m, h, nn, w, area, g, par, d, b, syn } = this, Q = 2.2; let na = 0;
    for (let i = 0; i < n; i++) {
      const [am, bm, ah, bh, an, bn] = this.rates(v[i]), sm = (am + bm) * Q, sh = (ah + bh) * Q, sn = (an + bn) * Q; m[i] += (am * Q / sm - m[i]) * (1 - Math.exp(-dt * sm)); h[i] += (ah * Q / sh - h[i]) * (1 - Math.exp(-dt * sh)); nn[i] += (an * Q / sn - nn[i]) * (1 - Math.exp(-dt * sn));
      const wi = 1 / (1 + Math.exp(-(v[i] + 35) / 10)), tw = 1000 / (3.3 * Math.exp((v[i] + 35) / 20) + Math.exp(-(v[i] + 35) / 20)); w[i] += (wi - w[i]) * dt / tw;
      const GN = this.gna[i] * m[i] ** 3 * h[i], GK = this.gk[i] * nn[i] ** 4 + this.gm[i] * w[i], A = area[i] * 1e-8, S = syn[i] * 1e-6; // cm2; nS -> mS
      na += GN * A * (E_NA - v[i]) * dt; d[i] = A * (this.cm[i] / dt + GN + GK + this.gl[i]) + S; b[i] = A * (this.cm[i] / dt * v[i] + GN * E_NA + GK * E_K + this.gl[i] * E_L); syn[i] *= Math.exp(-dt / 2);
    }
    for (let i = n - 1; i > 0; i--) { const p = par[i], G = g[i] * 1e-3; d[i] += G; const f = G / d[i]; d[p] += G - G * f; b[p] += b[i] * f; }
    v[0] = b[0] / d[0]; for (let i = 1; i < n; i++) v[i] = (b[i] + g[i] * 1e-3 * v[par[i]]) / d[i];
    this.q += na; // mS mV ms = nC... accumulated sodium charge, uA ms
  }
}
let X; const RATE = [.55, .55, 1.2, .55]; // ms of cell time per screen second
export default {
  id: 'neuron', name: 'Neuron', field: 'Neuroscience', mag: -2.68, unit: 1e-6, title: 'A thought is a wave of charge', loading: 'Loading a traced human neuron', bg: '#0b0d10', accent: '#ff7b45', min: 25, max: 6000,
  p: { drive: 1, fat: 1, rate: 1 }, look: { tone: 1, exposure: 1.15, bloom: .12, spread: .66, vignette: .25, sharp: .2, blend: .12 },
  plates: [
    { title: 'One cell, two millimetres tall', cam: { t: [30, 560, 40], yaw: .25, pitch: .02, dist: 4450, fov: 30, spin: .03 }, p: { drive: 1 },
      text: `<p>This is a real cell from the temporal lobe of a 34-year-old. It was filled with dye, traced under a microscope and is drawn here at its true proportions, 2.1 millimetres from top to bottom.</p><p>The thick branches gather signals from about ten thousand other cells. The hair-thin ones, the axon, pass the answer on. The body, where they meet, is only a hundredth of a millimetre across.</p><p>The light is voltage, solved live along every branch.</p>`,
      labels: [{ at: [0, 0, 0], text: 'Cell body', a: 160, l: 90 }, { at: p => X && X.apex, text: 'Dendrite tip, 1.6 mm up', a: -20, l: 60 }, { at: p => X && X.axend, text: 'Axon', a: 30, l: 50 }] },
    { title: 'Many whispers, one shout', cam: { t: [0, 60, 10], yaw: .3, pitch: .1, dist: 620, fov: 30 }, p: { drive: 1 },
      text: `<p>Each flicker on a branch is one synapse opening for two thousandths of a second. It lifts the voltage by a few millivolts, and most of that leaks away before it arrives.</p><p>Enough of them together bring the start of the axon to about −50 millivolts. There, gates in the membrane open, sodium rushes in, that opens more gates, and the whole thing runs away. The spike is all or nothing.</p><p>Click any branch to fire a burst of synapses there.</p>`,
      labels: [{ at: p => X && X.ais, text: 'The spike starts here', a: 25, l: 70 }] },
    { title: 'The body, close up', cam: { t: [0, 6, 0], yaw: .5, pitch: .12, dist: 135, fov: 30 }, p: { drive: 1 },
      text: `<p>At this distance you can see the spines, thousands of tiny knobs along the dendrites. Almost every one is where another cell makes contact.</p><p>A spike lasts about one millisecond. It lets in about two billion sodium ions, which sounds like a flood. The cell already holds some three hundred potassium ions for every one of them. The signal is a change of voltage across a membrane five nanometres thick, with very little moving.</p>` },
  ],
  controls: [{ id: 'drive', label: 'Input from other cells', min: 0, max: 3, step: .01, fmt: v => v < .02 ? 'silent' : Math.round(X ? X.hz(v) : 0).toLocaleString('en-US') + ' synapses a second' }],
  clock: (p, i) => `Slowed ${(Math.round(1000 / RATE[i] / 100) * 100).toLocaleString('en-US')} times`,
  facts: () => [['Voltage at the body', X.c.v[0].toFixed(0).replace('-', '−') + ' mV'], ['Time in the cell', X.ms.toFixed(1) + ' ms'], ['Spikes so far', String(X.spikes)], ...(X.ions ? [['Sodium ions let in, last spike', (X.ions / 1e6).toFixed(0) + ' million']] : [])],
  real: `<p><b>Measured:</b> the shape and thickness of every branch, from the <a href="https://celltypes.brain-map.org/experiment/morphology/562381210">Allen Cell Types Database</a> of the Allen Institute for Brain Science, specimen 562381210. It is a layer 5 pyramidal cell in the human middle temporal gyrus. Tissue came from surgery. The axon was cut at the edge of the slice; in life it runs on for much further.</p><p><b>Computed:</b> the cable equation with voltage-gated sodium and potassium channels on 2,763 joined pieces, every 0.02 milliseconds. Channel behaviour follows published recordings of cortical cells (Pospischil et al., 2008).</p><p><b>Assumed:</b> how densely channels are packed along the branches, and when and where inputs arrive. They are set high here, so that the cell fires close to its fastest. In life it is usually silent for far longer between spikes.</p><p><b>Modelled:</b> the spines, placed at random at a typical density. The tracing did not record them.</p><p><b>False:</b> colour and glow. In the full view most branches are thinner than one pixel and are drawn one pixel wide. Around this cell the real tissue is packed solid with others; this picture leaves out every neighbour.</p>`,
  async init({ g, bodies }, on) {
    const d = await unpack('data/neuron', n => on(n / 4.4e4 * .5)), { x, r, par, t } = d, n = r.length, R = rng(7); r[0] = 7.2; const c = new Cable(x, r, par, t);
    const P = i => [x[i * 3], x[i * 3 + 1], x[i * 3 + 2]], seg = [], push = (a, ra, b, rb, i, j) => seg.push([a, ra, b, rb, i, j]);
    for (let i = 1; i < n; i++) { const p = par[i]; if (p === 0) { const e = P(i), L = V.len(e), u = V.norm(e), base = t[i] === 2 ? 1.6 : Math.min(5.2, 2.6 + r[i] * 2.2); push(V.mul(u, 1.5), base, V.mul(u, Math.max(L, 13)), Math.max(r[i], .3), 0, i); if (L < 13) continue; push(V.mul(u, Math.min(L, 13)), r[i], e, r[i], 0, i); } else push(P(p), r[p], P(i), r[i], p, i); }
    push([0, 0, 0], 7.2, [.3, 5.2, 0], 5.4, 0, 0); push([0, 0, 0], 7.2, [-.2, -2.6, .4], 6.4, 0, 0); X = { spN: 0 }; const body = seg.length;
    for (let i = 1; i < n; i++) if (t[i] !== 2 && par[i] > 0 && c.path[i] > 18) { const a = P(par[i]), b = P(i), D = V.sub(b, a), L = V.len(D), u = V.norm(D); for (let k = R() * .8; k < L; k += -Math.log(1 - R()) * .85) { const q = V.add(a, V.mul(u, k)), rr = r[par[i]] + (r[i] - r[par[i]]) * k / L; let s = V.norm(V.cross(u, [R() - .5, R() - .5, R() - .5])); const l = .5 + R() * 1.1, h = .16 + R() * .2, e = V.add(q, V.mul(s, rr + l)); push(V.add(q, V.mul(s, rr * .8)), .07, e, h, par[i], i); } }
    const N = seg.length, A = new Float32Array(N * 4), B = new Float32Array(N * 4), I = new Float32Array(N * 2); seg.forEach(([a, ra, b, rb, i, j], k) => { A.set([...a, ra], k * 4); B.set([...b, rb], k * 4); I.set([i, j], k * 2); });
    const K = bodies.kind(CONE, '', 'cone'), mk = (s, e) => ({ kind: K, n: e - s, vao: g.vao([{ data: A.subarray(s * 4, e * 4), size: 4, loc: 0, div: 1 }, { data: B.subarray(s * 4, e * 4), size: 4, loc: 1, div: 1 }, { data: I.subarray(s * 2, e * 2), size: 2, loc: 2, div: 1 }]) });
    const dend = []; for (let i = 1; i < n; i++) if (t[i] !== 2) dend.push(i); let far = 1, ax = 1, ais = 1; for (let i = 1; i < n; i++) { if (t[i] === 4 && x[i * 3 + 1] > x[far * 3 + 1]) far = i; if (t[i] === 2 && c.path[i] > c.path[ax] && x[i * 3 + 1] < 0) ax = i; if (t[i] === 2 && Math.abs(c.path[i] - 28) < Math.abs(c.path[ais] - 28)) ais = i; }
    Object.assign(X, { c, x, t, par, n, dend, tree: mk(0, body), spines: mk(body, N), vm: g.tex({ w: 64, h: Math.ceil(n / 64), fmt: 'R32F', filter: 'NEAREST' }), buf: new Float32Array(64 * Math.ceil(n / 64)), ms: 0, spikes: 0, up: false, R, apex: P(far), axend: P(ax), ais: P(ais), acc: 0, spineCount: N - body, hz: v => v * 9000 });
    for (let i = 0; i < 400; i++) c.step(.05); X.R = rng(7); for (let i = 0; i < 445; i++) this.tick(1); c.q0 = c.q; on(1); // stops one millisecond before the first spike
  },
  tick(drive) { const c = X.c, dt = .02, ev = X.hz(drive) * dt / 1000; let m = Math.floor(ev) + (X.R() < ev % 1 ? 1 : 0); while (m--) c.syn[X.dend[Math.floor(X.R() * X.dend.length)]] += 1.3; c.step(dt); X.ms += dt; },
  click(ndc, p, api) { // nearest dendrite to the pointer gets a burst
    let best = 1e9, k = -1; const f = X.f; for (const i of X.dend) { const q = M.apply(f.vp, [X.x[i * 3], X.x[i * 3 + 1], X.x[i * 3 + 2]]); if (q[3] <= 0) continue; const dx = (q[0] / q[3] - ndc[0]) * f.w / f.h, dy = q[1] / q[3] - ndc[1], d = dx * dx + dy * dy; if (d < best) { best = d; k = i; } } if (k > 0 && best < .02) X.c.syn[k] += 60;
  },
  frame(f, p, api) {
    X.f = f; const c = X.c, dt = .02; X.acc += f.dt * RATE[api.S.plate] * p.rate; let k = 0;
    while (X.acc > dt && k++ < 60) { X.acc -= dt; this.tick(p.drive);
      if (!X.up && c.v[0] > 0) { X.up = true; X.spikes++; X.q0 = c.q0 ?? 0; X.tEnd = X.ms + 6; } if (X.up && c.v[0] < -45) X.up = false; if (!X.up && c.v[0] < -45 && X.tEnd == null) c.q0 = c.q; if (X.tEnd && X.ms > X.tEnd) { X.ions = (c.q - X.q0) * 1e-9 / 1.602e-19; X.tEnd = null; } }
    for (let i = 0; i < X.n; i++) X.buf[i] = c.v[i]; api.g.update(X.vm, X.buf);
    const u = { uVm: X.vm, uFat: p.fat, uBase: f.dist > 1400 ? [.62, .74, .88] : [.44, .53, .62], uGlow: f.dist > 1400 ? 5 : 1.5 }; X.tree.u = u; X.spines.u = u; X.tree.minPx = 1.25; X.spines.minPx = .35; const near = f.dist < 1400;
    api.bodies.draw(f, near ? [X.tree, X.spines] : [X.tree], api.post.hdr, { key: [-.5, .7, .6], center: f.target, radius: Math.min(1400, f.dist * .55), r1: f.dist * .008, r2: f.dist * .05, soft: f.dist * .004, ao: 1, rough: .42, spec: 1, keyK: 2.2, skyK: .8, keyC: [1, .93, .84], sky: [.45, .62, .95], ground: [.16, .14, .18], bg0: [.030, .036, .046], bg1: [.006, .007, .009], bgR: .95, fog0: f.dist * 1.05, fog1: f.dist * 1.9, wrap: .3 });
  },
};
