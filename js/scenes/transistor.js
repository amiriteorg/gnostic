// One fin transistor, atom by atom, with every conduction electron in the fin moving in the solved field.
import { rng, clamp, smooth } from '../gl.js';
import { Device, VT } from '../device.js';
import { Swarm } from '../swarm.js';
import { grow } from '../fin.js';
const FS_PER_S = 100, SLOW = 1e15 / FS_PER_S; // femtoseconds in the device per second on screen
const SHARE = [[0, 5], [1, 4], [2, 3]]; // which lattices each worker builds
async function stack(dev, on) {
  const dop = Float32Array.from({ length: 134 }, (_, i) => { const x = i / 2 - 33; return (Math.abs(x) < dev.ext ? dev.at(dev.dop, x, 0) : dev.Nd) / 50; }); let k = 0;
  const parts = await Promise.all(SHARE.map(which => new Promise(done => { const plain = () => done(grow(which, dop)); try { const w = new Worker(new URL('../fin.js', import.meta.url), { type: 'module' }); w.onmessage = e => { w.terminate(); done(e.data); }; w.onerror = () => { w.terminate(); plain(); }; w.postMessage({ which, dop }); } catch { plain(); } }).then(r => { on(++k / SHARE.length); return r; })));
  return [0, 1, 2].map(c => { const n = parts.reduce((s, p) => s + p[c].length, 0), o = new Int16Array(n); let i = 0; for (const p of parts) { o.set(p[c], i); i += p[c].length; } return o; });
}
const ATOM = `layout(location=0) in ivec4 q; uniform float uLo,uHi,uTint; uniform sampler2D uPsi; uniform vec3 uGrid;
const vec3 C[12]=vec3[12](vec3(0),vec3(.33,.385,.47),vec3(1.,.47,.08),vec3(.60,.72,.82),vec3(.76,.87,.95),vec3(.93,.90,.84),vec3(.80,.77,.71),vec3(1.,.80,.42),vec3(.90,.67,.30),vec3(.88,.89,.92),vec3(.33,.50,.50),vec3(.25,.41,.43));
const float RR[12]=float[12](0.,.152,.25,.12,.145,.165,.14,.15,.13,.158,.135,.135);
void body(inout Body B){ vec3 p=vec3(q.xyz)/500.; int s=q.w; B.a=p; B.ra=(p.y>uLo&&p.y<=uHi)?RR[s]:0.; vec3 c=C[s]; if(p.y<=0.&&s>2) c*=.70;
 if(s==1&&p.y>0.&&abs(p.z)<3.2&&uTint>0.){ ivec2 g=ivec2(clamp(vec2((p.x+uGrid.x)/uGrid.y,(p.z+3.)/uGrid.z)+.5,vec2(0),vec2(textureSize(uPsi,0))-1.)); float h=clamp(texelFetch(uPsi,g,0).r/.42,-1.,1.); c=mix(c,h>0.?mix(c,vec3(.36,.05,.10),h):mix(c,vec3(.24,.42,.58),-h*.8),uTint); }
 B.color=c; if(s==2) B.emit=.55; if(s==9) B.metal=.46; if(s==7||s==8) B.metal=.46; }`;
const ELEC = `layout(location=0) in vec4 a; layout(location=1) in vec4 b; uniform float uFade,uR;
void body(inout Body B){ B.a=a.xyz; B.b=b.xyz; B.ra=a.w*uR*(1.-uFade*smoothstep(4.,8.,a.x)); B.rb=B.ra*.10; float h=smoothstep(2.5,9.,b.w); B.color=mix(vec3(.42,.88,1.),vec3(1.,.90,.62),h); B.emit=2.6; }`;
const PART = [, ['Silicon atom', 'Every electron it has for sharing is busy in a bond, so it carries no current by itself.'], ['Phosphorus atom', 'It brought one electron more than the crystal needs. That one wandered off and can carry current.'], ['Silicon, in glass', 'Silicon dioxide. It keeps current from leaking.'], ['Oxygen, in glass', 'Silicon dioxide. It keeps current from leaking.'], ['Hafnium, in the insulator', 'Hafnium oxide passes on the gate’s pull but stops its electrons.'], ['Oxygen, in the insulator', 'Hafnium oxide passes on the gate’s pull but stops its electrons.'], ['Titanium, in the gate', 'Titanium nitride. It sets how many volts it takes to switch.'], ['Nitrogen, in the gate', 'Titanium nitride. It sets how many volts it takes to switch.'], ['Tungsten atom', 'The metal that brings the voltage in.'], ['Silicon, in the spacer', 'Silicon nitride. It keeps the gate from touching the source and drain.'], ['Nitrogen, in the spacer', 'Silicon nitride. It keeps the gate from touching the source and drain.']], RAD = [0, .152, .25, .12, .145, .165, .14, .15, .13, .158, .135, .135];
let X; const cutOf = i => [0, 1, 1, 2][i];
const two = v => String(+v.toPrecision(2)), unit = (v, L) => { const q = L.find(k => v >= k[0]) || L[L.length - 1]; return two(v / q[0]) + ' ' + q[1]; };
const span = v => v > 1 ? 'over a second' : unit(v, [[1e-3, 'ms'], [1e-6, 'µs'], [1e-9, 'ns'], [1e-12, 'ps'], [1e-15, 'fs']]), amps = v => unit(v, [[1, 'µA'], [1e-3, 'nA'], [1e-6, 'pA']]);
export default {
  id: 'transistor', name: 'Transistor', field: 'Electrical engineering', mag: -7.18, unit: 1e-9, title: 'A switch smaller than a virus', loading: 'Stacking atoms', bg: '#14161b', accent: '#56cdf2', min: 9, max: 420,
  p: { vg: 0, vd: .7, tint: 0 }, look: { tone: 0, exposure: 1.08, bloom: .07, spread: .55, vignette: .3, sharp: .35, aperture: .6 },
  plates: [
    { title: 'The parts', cam: { t: [1, 27, 2], yaw: .62, pitch: .30, dist: 172, fov: 30 }, p: { vg: .7, vd: .7, tint: 0 },
      labels: [{ at: [-24, 58, 8], text: 'Source', a: 205, l: 50 }, { at: [0, 62, 6], text: 'Gate', a: -75, l: 48 }, { at: [27, 57, -2], text: 'Drain', a: -25, l: 56 }, { at: [24, 14, -2], text: 'Silicon fin', a: 25, l: 60 }, { at: [18, 0, 11], text: 'Glass', a: 40, l: 40 }] },
    { title: 'Off', cam: { t: [0, 27.5, 0], yaw: .13, pitch: .07, dist: 158, fov: 30 }, p: { vg: 0, vd: .7, tint: 1 },
      labels: [{ at: [0, 24, -2], text: 'No free electrons here', a: 90, l: 84 }, { at: [-24, 36, -2], text: 'Source', a: 215, l: 56 }, { at: [26, 36, -2], text: 'Drain, +0.7 V', a: -32, l: 62 }] },
    { title: 'On', cam: { t: [0, 27.5, 0], yaw: .13, pitch: .07, dist: 158, fov: 30 }, p: { vg: .7, vd: .7, tint: 1 },
      labels: [{ at: [0, 46.2, -2], text: 'Insulator, 2.4 nm', a: -145, l: 80 }] },
    { title: 'Wrapped on three sides', cam: { t: [0, 34, 0], yaw: 1.33, pitch: .13, dist: 118, fov: 30 }, p: { vg: .7, vd: .7, tint: 1 },
      labels: [{ at: [0, 30, 0], text: 'Silicon', a: 160, l: 100 }, { at: [0, 46.2, 0], text: 'Silicon dioxide, then hafnium oxide', a: -140, l: 100 }, { at: [0, 49.6, -1], text: 'Titanium nitride', a: -50, l: 90 }, { at: [0, 57, -6], text: 'Tungsten', a: -28, l: 60 }] },
  ],
  controls: [{ id: 'vg', label: 'Gate voltage', min: 0, max: .8, step: .005, fmt: v => v.toFixed(2) + ' V' }, { id: 'vd', label: 'Drain voltage', min: 0, max: .8, step: .005, fmt: v => v.toFixed(2) + ' V' }],
  clock: () => 'Slowed 10 trillion times',
  facts: () => X.dev && X.I != null ? [['Current', amps(Math.max(0, X.I))], ['One electron crosses every', X.I > 1e-9 ? span(1.602e-13 / X.I) : 'none'], ['Height of the hill', X.hill < .002 ? 'none' : X.hill.toFixed(2) + ' eV, ' + (X.hill / VT).toFixed(X.hill < .1 ? 1 : 0) + ' × thermal'], ['Free electrons in the channel', X.Q < .95 ? X.Q < .01 ? 'none' : X.Q.toFixed(2) + ' on average' : String(Math.round(X.Q))]] : [],
  real: `<p><b>Real proportions:</b> a generic device of the “7 nanometre” generation, sized from published cross-sections: gate 18 nm long, fin 6 nm wide and 45 nm tall. No part of it measures 7 nm; the name is only a label.</p><p><b>Real structure:</b> silicon, tungsten and titanium nitride have their true crystal lattices and spacings. The glasses are distorted crystals of the right density and bonding.</p><p><b>Computed:</b> voltage, electron density and current, by solving Poisson’s equation together with electron drift and diffusion on a slice through the fin, again each time you move a slider. A real device of this size carries a similar current.</p><p><b>Simulated:</b> every electron, as a particle flying and scattering in that field. One 12 millivolt correction makes their flow match the computed current to about 15%.</p><p><b>Left out:</b> glass around the device, thin liners, and electrons in the wider parts of the source and drain. Modern devices are doped about ten times more heavily.</p><p><b>False:</b> an electron is not a dot. At room temperature it is a wave about 8 nm long, wider than the fin. Colours follow the look of each bulk material; atoms have none.</p>`,

  hint: 'Drag to turn, scroll to zoom. Click an atom or an electron to see what it is.',
  what(ndc, p, api) {
    const P = api.point(ndc); if (!P) return null; const s = X.sw, d = X.raw[X.cur]; let best = .34, k = -1;
    for (let i = 0; i < s.n; i++) { const a = [s.x[i], s.y[i], s.z[i]], b = [s.tx[i] - a[0], s.ty[i] - a[1], s.tz[i] - a[2]], q = [P[0] - a[0], P[1] - a[1], P[2] - a[2]], t = clamp((q[0] * b[0] + q[1] * b[1] + q[2] * b[2]) / (b[0] ** 2 + b[1] ** 2 + b[2] ** 2 + 1e-9)), e = Math.hypot(q[0] - b[0] * t, q[1] - b[1] * t, q[2] - b[2] * t); if (e < best) { best = e; k = i; } }
    if (k >= 0) return { at: () => [s.x[k], s.y[k], s.z[k]], name: 'A free electron', text: () => `Moving at ${Math.round(Math.hypot(s.u[k], s.v[k], s.w[k]))} kilometres a second, until it bounces.` };
    best = .06; for (let i = 0; i < d.length; i += 4) { const x = d[i] / 500 - P[0]; if (x > .3 || x < -.3) continue; const e = Math.abs(Math.hypot(x, d[i + 1] / 500 - P[1], d[i + 2] / 500 - P[2]) - RAD[d[i + 3]]); if (e < best) { best = e; k = i; } }
    return k < 0 ? null : { at: [d[k] / 500, d[k + 1] / 500, d[k + 2] / 500], name: PART[d[k + 3]][0], text: PART[d[k + 3]][1] }; },
  async init({ g, bodies }, on, rest) {
    const dev = new Device(); dev.vg = 0; dev.vd = .7; for (let i = 0; i < 400 && dev.iterate() > 1e-5; i++) await rest(); X = { cur: null, wipe: 1 };
    const sets = await stack(dev, f => on(f * .96)); X.K = bodies.kind(ATOM, '', 'sphere');
    X.raw = sets; X.sets = []; for (const d of sets) { X.sets.push({ kind: X.K, n: d.length / 4, vao: g.vao([{ data: d, size: 4, int: true, loc: 0, div: 1 }]) }); await rest(); }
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
