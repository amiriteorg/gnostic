// One fin transistor, atom by atom, with every conduction electron in the fin moving in the solved field.
import { rng, clamp, smooth } from '../gl.js';
import { Device, VT } from '../device.js';
import { Swarm } from '../swarm.js';
const FS_PER_S = 100, SLOW = 1e15 / FS_PER_S; // femtoseconds in the device per second on screen
const H = 45, ZC = -2, SI = 1, P = 2, OX = 3, HF = 5, TI = 7, W = 9, SN = 10;
// ---- which material fills a point; x along the channel, y up, z across the fin (nm) ----
const mat = (x, y, z) => {
  const ax = Math.abs(x), az = Math.abs(z); if (ax > 33 || az > 14) return 0; if (y < 0) return y < -9 ? 0 : az < 3 ? SI : OX;
  if (ax < 15) {
    if (y > 62) return 0; const d = Math.hypot(Math.max(az - 3, 0), Math.max(y - H, 0)); if (d === 0) return SI; if (d < .7) return OX; if (ax > 9) return SN;
    const e = Math.min(d - .7, 9 - ax, y); return e < 1.7 ? HF : e < 4.7 ? TI : W; }
  if (y < 48 && az < 3 + Math.max(0, Math.min(6.5, (y - 9) * .708, (50 - y) * .708))) return SI; // epitaxial source and drain with 54.7 degree facets
  if (ax > 19.5 && y >= 48 && y < 62 && az < 8) return ax < 20.5 || az > 7 || y < 49 ? TI : W; return 0; };
const CUT = [(x, y, z) => y > 0 && x > 0 && z > ZC, (x, y, z) => y > 0 && z > ZC, (x, y) => y > 0 && x > 0];
// ---- lattices: [material, cell, basis [x, y, z, species], jitter, bounds] ----
const a = .5431, t = a / Math.SQRT2, fcc = [[0, 0, 0], [0, .5, .5], [.5, 0, .5], [.5, .5, 0]], cr = .716, dia = [...fcc, ...fcc.map(q => q.map(v => v + .25))];
const LAT = [
  [SI, [t, a, t], [[0, 0, 0, SI], [.5, .5, .5, SI], [.5, .25, 0, SI], [0, .75, .5, SI]], 0, [-33, -9, -9.6, 33, 48, 9.6]],
  [OX, [cr, cr, cr], [...dia.map(q => [...q, OX]), ...fcc.flatMap(q => [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]].map(d => [...q.map((v, i) => v + d[i] / 8), OX + 1]))], .055, [-33, -9, -14, 33, 46, 14]],
  [HF, [.508, .508, .508], [...fcc.map(q => [...q, HF]), ...[0, 1, 2, 3, 4, 5, 6, 7].map(i => [.25 + .5 * (i & 1), .25 + .5 * (i >> 1 & 1), .25 + .5 * (i >> 2), HF + 1])], .03, [-9, 0, -14, 9, 62, 14]],
  [TI, [.424, .424, .424], [...fcc.map(q => [...q, TI]), ...fcc.map(q => [q[0] + .5, q[1], q[2], TI + 1])], .008, [-33, 0, -14, 33, 62, 14]],
  [W, [.3165, .3165, .3165], [[0, 0, 0, W], [.5, .5, .5, W]], .006, [-33, 0, -14, 33, 62, 14]],
  [SN, [.442, .442, .442], [0, 1, 2, 3, 4, 5, 6, 7].map(i => [.5 * (i & 1), .5 * (i >> 1 & 1), .5 * (i >> 2), [0, 3, 5].includes(i) ? SN : SN + 1]), .06, [-15, 0, -14, 15, 62, 14]],
];
const N6 = d => [[d, 0, 0], [-d, 0, 0], [0, d, 0], [0, -d, 0], [0, 0, d], [0, 0, -d]], NEAR = N6(.5), FAR = N6(1.25);
async function grow(dev, on) {
  const out = [[], [], []], R = rng(11), tick = () => new Promise(r => setTimeout(r)); let k = 0;
  for (const [m, c, basis, jit, b] of LAT) {
    const n = [0, 1, 2].map(i => Math.ceil((b[i + 3] - b[i]) / c[i])), o = [0, 1, 2].map(i => (b[i] + b[i + 3] - n[i] * c[i]) / 2);
    for (let i = 0; i < n[0]; i++) { if (i % 24 === 23) await tick(); for (let j = 0; j < n[1]; j++) for (let l = 0; l < n[2]; l++) {
      const X0 = o[0] + (i + .5) * c[0], Y0 = o[1] + (j + .5) * c[1], Z0 = o[2] + (l + .5) * c[2], open = [0, 0, 0]; let any = false;
      for (const d of FAR) { const x = X0 + d[0], y = Y0 + d[1], z = Z0 + d[2], v = !mat(x, y, z); for (let q = 0; q < 3; q++) if (v || CUT[q](x, y, z)) open[q] = 1, any = true; } if (!any) continue;
      for (const e of basis) {
        const x = o[0] + (i + e[0]) * c[0] + (R() - .5) * 2 * jit, y = o[1] + (j + e[1]) * c[1] + (R() - .5) * 2 * jit, z = o[2] + (l + e[2]) * c[2] + (R() - .5) * 2 * jit; if (mat(x, y, z) !== m) continue;
        const vis = [0, 0, 0]; for (const d of NEAR) { const u = x + d[0], v = y + d[1], w = z + d[2], g = !mat(u, v, w) && v > -9; for (let q = 0; q < 3; q++) if (open[q] && !vis[q] && (g || CUT[q](u, v, w)) && !CUT[q](x, y, z)) vis[q] = 1; }
        if (!vis[0] && !vis[1] && !vis[2]) continue; let s = e[3]; if (s === SI && y > 0 && R() < (Math.abs(x) < dev.ext ? dev.at(dev.dop, x, 0) : dev.Nd) / 50) s = P;
        const q = [Math.round(x * 500), Math.round(y * 500), Math.round(z * 500), s]; for (let h = 0; h < 3; h++) if (vis[h]) out[h].push(...q); } } }
    on(++k / LAT.length); await tick(); }
  return out.map(v => new Int16Array(v)); }
const ATOM = `layout(location=0) in ivec4 q; uniform float uLo,uHi,uTint; uniform sampler2D uPsi; uniform vec3 uGrid;
const vec3 C[12]=vec3[12](vec3(0),vec3(.33,.385,.47),vec3(1.,.47,.08),vec3(.60,.72,.82),vec3(.76,.87,.95),vec3(.93,.90,.84),vec3(.80,.77,.71),vec3(1.,.80,.42),vec3(.90,.67,.30),vec3(.88,.89,.92),vec3(.33,.50,.50),vec3(.25,.41,.43));
const float RR[12]=float[12](0.,.152,.25,.12,.145,.165,.14,.15,.13,.158,.135,.135);
void body(inout Body B){ vec3 p=vec3(q.xyz)/500.; int s=q.w; B.a=p; B.ra=(p.y>uLo&&p.y<=uHi)?RR[s]:0.; vec3 c=C[s]; if(p.y<=0.&&s>2) c*=.70;
 if(s==1&&p.y>0.&&abs(p.z)<3.2&&uTint>0.){ ivec2 g=ivec2(clamp(vec2((p.x+uGrid.x)/uGrid.y,(p.z+3.)/uGrid.z)+.5,vec2(0),vec2(textureSize(uPsi,0))-1.)); float h=clamp(texelFetch(uPsi,g,0).r/.42,-1.,1.); c=mix(c,h>0.?mix(c,vec3(.36,.05,.10),h):mix(c,vec3(.24,.42,.58),-h*.8),uTint); }
 B.color=c; if(s==2) B.emit=.55; if(s==9) B.metal=.46; if(s==7||s==8) B.metal=.46; }`;
const ELEC = `layout(location=0) in vec4 a; layout(location=1) in vec4 b; uniform float uFade,uR;
void body(inout Body B){ B.a=a.xyz; B.b=b.xyz; B.ra=a.w*uR*(1.-uFade*smoothstep(4.,8.,a.x)); B.rb=B.ra*.10; float h=smoothstep(2.5,9.,b.w); B.color=mix(vec3(.42,.88,1.),vec3(1.,.90,.62),h); B.emit=2.6; }`;
let X; const cutOf = i => [0, 1, 1, 2][i];
const two = v => String(+v.toPrecision(2)), unit = (v, L) => { const q = L.find(k => v >= k[0]) || L[L.length - 1]; return two(v / q[0]) + ' ' + q[1]; };
const span = v => v > 1 ? 'over a second' : unit(v, [[1e-3, 'ms'], [1e-6, 'µs'], [1e-9, 'ns'], [1e-12, 'ps'], [1e-15, 'fs']]), amps = v => unit(v, [[1, 'µA'], [1e-3, 'nA'], [1e-6, 'pA']]);
export default {
  id: 'transistor', name: 'Transistor', field: 'Electrical engineering', mag: -7.18, unit: 1e-9, title: 'A switch smaller than a virus', loading: 'Stacking atoms', bg: '#14161b', accent: '#56cdf2', min: 9, max: 420,
  p: { vg: 0, vd: .7, tint: 0 }, look: { tone: 0, exposure: 1.08, bloom: .07, spread: .55, vignette: .3, sharp: .35, aperture: .6 },
  plates: [
    { title: 'The parts', cam: { t: [1, 27, 2], yaw: .62, pitch: .30, dist: 172, fov: 30 }, p: { vg: .7, vd: .7, tint: 0 },
      text: `<p>One transistor from a modern chip, built atom by atom. Twelve hundred of these laid end to end would cross a human hair. A phone’s processor holds about twenty billion.</p><p>A fin of silicon, thirty atoms thick, stands up from a bed of glass. A wall of tungsten and titanium nitride, the gate, straddles it. One corner is cut away to show the fin inside.</p><p>The orange atoms are phosphorus, one for every 500 silicon atoms. Each gave up one electron that now wanders freely. Those are the blue sparks.</p>`,
      labels: [{ at: [-24, 58, 8], text: 'Source', a: 205, l: 50 }, { at: [0, 62, 6], text: 'Gate', a: -75, l: 48 }, { at: [27, 57, -2], text: 'Drain', a: -25, l: 56 }, { at: [24, 14, -2], text: 'Silicon fin', a: 25, l: 60 }, { at: [18, 0, 11], text: 'Glass', a: 40, l: 40 }] },
    { title: 'Off', cam: { t: [0, 27.5, 0], yaw: .13, pitch: .07, dist: 158, fov: 30 }, p: { vg: 0, vd: .7, tint: 1 },
      text: `<p>The front is sliced away so you can see inside the fin. There are about a thousand free electrons at the two ends, and 0.7 volts pulling them to the right. None get through.</p><p>With the gate at zero volts, its field makes the middle of the fin a hill, shaded dark red here. An electron needs about fourteen times its thermal energy to climb over. It happens once in a nanosecond or so.</p><p>At the speed shown, you would wait three hours to see it.</p>`,
      labels: [{ at: [0, 24, -2], text: 'No free electrons here', a: 90, l: 84 }, { at: [-24, 36, -2], text: 'Source', a: 215, l: 56 }, { at: [26, 36, -2], text: 'Drain, +0.7 V', a: -32, l: 62 }] },
    { title: 'On', cam: { t: [0, 27.5, 0], yaw: .13, pitch: .07, dist: 158, fov: 30 }, p: { vg: .7, vd: .7, tint: 1 },
      text: `<p>Put 0.7 volts on the gate and the hill drops. Electrons spill in from the source, and about a hundred are now in the channel at any moment.</p><p>Each one flies a few nanometres, bounces off a vibration of the crystal or a stray atom, and flies again. The field only biases a chaotic walk. Crossing takes a fifth of a trillionth of a second.</p><p>One reaches the drain every two femtoseconds. Each arrives with energy to spare and shakes it into the silicon. That is why processors get hot.</p>`,
      labels: [{ at: [0, 48.5, -2], text: 'Insulator, 2.4 nm', a: -145, l: 80 }] },
    { title: 'Wrapped on three sides', cam: { t: [0, 34, 0], yaw: 1.33, pitch: .13, dist: 118, fov: 30 }, p: { vg: .7, vd: .7, tint: 1 },
      text: `<p>Now cut across the channel and look along it. The fin is six nanometres wide with the gate folded over it, so nowhere in the silicon is more than three nanometres from the metal. That grip is what lets the gate shut the current off.</p><p>Between metal and silicon there are 0.7 nanometres of silicon dioxide, only a few atoms, and 1.7 of hafnium oxide. Any thinner and electrons would leak straight through the wall, which quantum mechanics allows.</p>`,
      labels: [{ at: [0, 30, 0], text: 'Silicon', a: 160, l: 100 }, { at: [0, 47.4, 0], text: 'Silicon dioxide, then hafnium oxide', a: -140, l: 100 }, { at: [0, 49.6, -1], text: 'Titanium nitride', a: -50, l: 90 }, { at: [0, 57, -6], text: 'Tungsten', a: -28, l: 60 }] },
  ],
  controls: [{ id: 'vg', label: 'Gate voltage', min: 0, max: .8, step: .005, fmt: v => v.toFixed(2) + ' V' }, { id: 'vd', label: 'Drain voltage', min: 0, max: .8, step: .005, fmt: v => v.toFixed(2) + ' V' }],
  clock: () => 'Slowed 10 trillion times',
  facts: () => X.dev && X.I != null ? [['Current', amps(Math.max(0, X.I))], ['One electron crosses every', X.I > 1e-9 ? span(1.602e-13 / X.I) : 'none'], ['Height of the hill', X.hill < .002 ? 'none' : X.hill.toFixed(2) + ' eV, ' + (X.hill / VT).toFixed(X.hill < .1 ? 1 : 0) + ' × thermal'], ['Free electrons in the channel', X.Q < .95 ? X.Q < .01 ? 'none' : X.Q.toFixed(2) + ' on average' : String(Math.round(X.Q))]] : [],
  real: `<p><b>Real proportions:</b> a generic device of the “7 nanometre” generation, sized from published cross-sections: gate 18 nm long, fin 6 nm wide and 45 nm tall. No part of it measures 7 nm; the name is only a label.</p><p><b>Real structure:</b> silicon, tungsten and titanium nitride have their true crystal lattices and spacings. The glasses are distorted crystals of the right density and bonding.</p><p><b>Computed:</b> voltage, electron density and current, by solving Poisson’s equation together with electron drift and diffusion on a slice through the fin, again each time you move a slider. A real device of this size carries a similar current.</p><p><b>Simulated:</b> every electron, as a particle flying and scattering in that field. One 12 millivolt correction makes their flow match the computed current to about 15%.</p><p><b>Left out:</b> glass around the device, thin liners, and electrons in the wider parts of the source and drain. Modern devices are doped about ten times more heavily.</p><p><b>False:</b> an electron is not a dot. At room temperature it is a wave about 8 nm long, wider than the fin. Colours follow the look of each bulk material; atoms have none.</p>`,

  async init({ g, bodies }, on) {
    const dev = new Device(); dev.vg = 0; dev.vd = .7; dev.converge(); X = { cur: null, wipe: 1 };
    const sets = await grow(dev, f => on(f * .96)); X.K = bodies.kind(ATOM, '', 'sphere');
    X.sets = sets.map(d => ({ kind: X.K, n: d.length / 4, vao: g.vao([{ data: d, size: 4, int: true, loc: 0, div: 1 }]) }));
    X.psi = g.tex({ w: dev.nx, h: dev.nz, fmt: 'R32F', filter: 'NEAREST' }); X.pb = new Float32Array(dev.n); X.dev = dev; X.sw = new Swarm(dev, rng(5)); X.live = true; X.need = 60;
    X.ea = new Float32Array(2600 * 4); X.eb = new Float32Array(2600 * 4); X.el = { kind: bodies.kind(ELEC, '', 'cone'), n: 0, shadow: false, minPx: 1.1, vao: g.vao([{ data: X.ea, size: 4, loc: 0, div: 1, dynamic: true }, { data: X.eb, size: 4, loc: 1, div: 1, dynamic: true }]) }; on(1);
  },
  leave() { if (X) X.shadow = null; },
  solve(p, api, k) {
    const d = X.dev; if (Math.abs(p.vg - d.vg) > 1e-6 || Math.abs(p.vd - d.vd) > 1e-6) { d.vg = p.vg; d.vd = p.vd; X.need = 80; }
    if (X.need > 0) { for (let i = 0; i < k && X.need > 0; i++) { X.need--; if (d.iterate() < 2e-5) X.need = 0; } X.sw.field(); for (let i = 0; i < d.nx; i++) for (let j = 0; j < d.nz; j++) X.pb[j * d.nx + i] = d.vbi - d.psi[i * d.nz + j]; api.g.update(X.psi, X.pb);
      X.I = d.vd < 1e-4 ? 0 : d.current(); X.Q = d.inChannel(); let lo = 9; for (let i = 0; i < d.nx; i++) { let hi = -9; for (let j = 0; j < d.nz; j++) hi = Math.max(hi, d.psi[i * d.nz + j]); lo = Math.min(lo, hi); } X.hill = Math.max(0, d.vbi - lo); }
  },
  frame(f, p, api) {
    const want = cutOf(api.S.plate); if (X.cur == null) X.cur = want; if (want !== X.cur && X.wipe >= 1) { X.old = X.cur; X.cur = want; X.wipe = 0; }
    this.solve(p, api, 2); const s = X.sw, dt = f.dt * FS_PER_S / 1000, n = Math.max(1, Math.ceil(dt / .002)); if (dt > 0) for (let i = 0; i < n; i++) s.step(dt / n);
    const cross = X.cur === 2; for (let i = 0; i < s.n; i++) { const r = .3 * s.age[i]; X.ea[i * 4] = s.x[i]; X.ea[i * 4 + 1] = s.y[i]; X.ea[i * 4 + 2] = s.z[i]; X.ea[i * 4 + 3] = r; X.eb[i * 4] = s.tx[i]; X.eb[i * 4 + 1] = s.ty[i]; X.eb[i * 4 + 2] = s.tz[i]; X.eb[i * 4 + 3] = s.heat(i); }
    api.g.write(X.el.vao, 0, X.ea); api.g.write(X.el.vao, 1, X.eb); X.el.n = s.n; X.el.u = { uFade: cross ? smooth(X.wipe) : 0, uR: cross ? .62 : 1 };
    const moving = X.wipe < 1; if (moving) X.wipe = Math.min(1, X.wipe + f.real / 1.5); const y = 64 - 66 * smooth(X.wipe), d = X.dev, u = { uTint: p.tint, uPsi: X.psi, uGrid: [d.ext, d.dx, d.dz] };
    const items = [{ ...X.sets[X.cur], u: { ...u, uLo: X.wipe < 1 ? y : -99, uHi: 99 }, minPx: .7 }]; if (X.wipe < 1) items.push({ ...X.sets[X.old], u: { ...u, uLo: -99, uHi: y }, minPx: .7 }); items.push(X.el);
    const keep = !moving && X.shadow === X.cur; X.shadow = moving ? null : X.cur;
    api.bodies.draw(f, items, api.post.hdr, { keepShadow: keep, key: cross ? [.75, .62, .35] : [-.42, .62, .78], center: [0, 26, 0], radius: 52, r1: .5, r2: 6, soft: .8, ao: 1, rough: .5, spec: .8, keyK: 2.7, skyK: 1, keyC: [1, .95, .88], sky: [.74, .85, 1], ground: [.42, .37, .36], bg0: [.052, .060, .078], bg1: [.012, .014, .019], bgR: .9, fog0: f.dist + 30, fog1: f.dist + 260, wrap: .25 });
  },
};
