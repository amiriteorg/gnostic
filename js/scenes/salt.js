// Table salt dissolving: molecular dynamics, played back. A clip with every water molecule, and a time-lapse of the ions alone.
import { unpack, clamp, smooth } from '../gl.js';
const BALL = `layout(location=0) in vec4 a; layout(location=1) in uvec2 m; uniform float uMark;
void body(inout Body B){ int k=int(m.x); B.a=a.xyz; B.ra=a.w; B.color=k==0?vec3(.96,.66,.30):k==1?vec3(.76,.86,.76):k==2?vec3(.22,.38,.50):vec3(.88,.91,.93); if(int(m.y)==1) B.color=mix(B.color,vec3(1.,.36,.12),uMark); }`;
const N = 216, R_NA = .102, R_CL = .181, R_O = .14, R_H = .085, PS = .5, FAST = 10; // picoseconds of clip per second on screen; time-lapse frames (10 ps each) per second
let X;
const mean = (a, b, u) => a + (b - a) * u;
export default {
  id: 'salt', name: 'Salt in water', field: 'Chemistry', mag: -8.77, unit: 1e-9, title: 'How salt disappears', loading: 'Loading 4,272 atoms and their motion', bg: '#dde6ea', pale: true, accent: '#d8541c', min: 1.2, max: 40,
  p: { speed: 1, slice: 0 }, look: { tone: 0, exposure: 1.04, bloom: .03, vignette: .25, aperture: .8, sharp: .35 },
  plates: [
    { title: 'Water takes a crystal apart', cam: { t: [0, 0, 0], yaw: .42, pitch: .26, dist: 9.2, fov: 28 }, p: {},
      text: `<p>A grain of table salt, six atoms along each side, in hot water. The amber balls are sodium, the green ones chloride. The white and blue ones are water, and each is a single molecule. The water in front has been removed.</p><p>Every ball is an atom or ion at its true size and spacing, moving as the forces between them dictate. Nothing is ever still. That restlessness is what heat is.</p><p>A real grain is about two hundred thousand times wider, and this happens all over it.</p>`,
      labels: [{ at: () => X?.pick(1), text: 'Chloride', a: 200, l: 120 }, { at: () => X?.pick(0), text: 'Sodium', a: 160, l: 120 }, { at: [1.5, -1.0, .1], text: 'Water', a: 35, l: 70 }] },
    { title: 'One ion is carried off', cam: { t: [0, 0, 0], yaw: .3, pitch: .1, dist: 4.4, fov: 28 }, p: {},
      text: `<p>Watch the marked sodium at the corner. Its neighbours in the crystal hold it by opposite charge, and a corner has only three.</p><p>Water is lopsided: its oxygen end is slightly negative, its hydrogen end slightly positive. Molecules turn their oxygen toward the sodium and pull. None is strong enough alone. Each time the ion wobbles outward another squeezes in behind it, until it has traded every neighbour for water. Here that takes eight trillionths of a second.</p>`,
      labels: [{ at: () => X?.ion, text: 'This sodium ion', a: -35, l: 90 }] },
    { title: 'Corners, then edges, then faces', cam: { t: [0, 0, 0], yaw: .42, pitch: .2, dist: 11.5, fov: 28, spin: .03 }, p: {},
      text: `<p>The same crystal, two hundred times faster, from the moment it met the water. The water is still there but hidden, since at this speed it is only a blur.</p><p>A corner ion is held by three neighbours, an edge ion by four, one in a flat face by five. That small difference decides everything. Every corner is gone in half a nanosecond and every edge by one and a half. The faces have only lost half their ions when our run stops at three.</p><p>A few that leave come back and stick. If the water already held enough salt, as many would return as leave, and the crystal would stay.</p>` },
    { title: 'What is left: ions wearing water', cam: { t: [.2, .1, 0], yaw: .42, pitch: .2, dist: 8.2, fov: 28 }, p: {},
      text: `<p>Here only the water touching the free ions is shown. Each ion wears a coat of it. Around sodium the blue oxygens face in, five or six at a time. Around chloride the white hydrogens do, from seven or so.</p><p>The coats hide the charges from each other, so the ions no longer pull together. The salt has not gone anywhere. It has been wrapped, one ion at a time, which is why you can still taste it.</p>` },
  ],
  controls: [{ id: 'speed', label: 'Speed', min: 0, max: 3, step: .01, fmt: v => v < .01 ? 'stopped' : v.toFixed(1) + '×' }, { id: 'slice', label: 'Water cut away', min: -1, max: 1, step: .01, fmt: v => v < -.35 ? 'none' : v > .5 ? 'most' : v < -.1 ? 'a little' : 'the front' }],
  clock: (p, i) => p.speed < .01 ? 'Stopped' : i === 2 ? `Slowed ${+(100 / FAST / p.speed).toPrecision(2)} billion times` : `Slowed ${+(1 / PS / p.speed).toPrecision(2)} trillion times`,
  facts: (p, i) => !X?.d ? [] : i === 2 ? [['Time since it touched water', (X.u * .01).toFixed(2) + ' ns'], ['Ions still in the crystal', `${X.d.solid[X.u | 0]} of 216`], ['Ions on their own', String(X.d.lone[X.u | 0])]] : i === 1 ? [['Time', (X.t * X.m.dt).toFixed(1) + ' ps'], ['Crystal neighbours it touches', String(X.salt)], ['Water molecules it touches', String(X.wet)]] : [['Time in the clip', (X.t * X.m.dt).toFixed(1) + ' ps'], ['Temperature', '87 °C']],
  real: `<p><b>Simulated:</b> 216 ions and 3,484 water molecules, with every pull and push between them worked out every one or two millionths of a billionth of a second (OpenMM; SPC/E water, Joung–Cheatham ions). We play back what happened. The marked ion was not steered. We searched the run for a moment when one left.</p><p><b>Chosen:</b> 87 °C, so that it dissolves fast enough to simulate. Colder water does the same, more slowly. The time-lapse stops where our run did, with half the crystal still standing.</p><p><b>Shown:</b> a ball of water 4.5 nm across from a box a little larger that repeats in every direction. In the time-lapse, ions that leave one side of the box come back on the other, and the finest shaking is smoothed.</p><p><b>False:</b> colour, and the hard edges. Ions are drawn at their standard radii, where neighbours touch. Water molecules are not really balls stuck together.</p>`,

  async init({ g, bodies }, on) {
    const d = await unpack('data/salt', n => on(n / 4e6 * .9)), m = d.meta; X = { d, m, vis: new Float32Array(N).fill(1), free: new Uint8Array(N), t: 0, u: 0, dim: 1, mode: null, salt: 3, wet: 0, ion: null, f: null }; const ball = bodies.kind(BALL, '', 'sphere');
    const clip = (first, step, A, F, ion) => { // steps of 1.5 pm added up into positions for every frame
      const P = new Float32Array(F * A * 3), cur = new Float64Array(A * 3), kind = new Uint8Array(A * 2), buf = new Float32Array(A * 4), nw = (A - N) / 3; for (let i = 0; i < A * 3; i++) P[i] = cur[i] = first[i] * 1e-3; for (let f = 1; f < F; f++) for (let i = 0, o = (f - 1) * A * 3, q = f * A * 3; i < A * 3; i++) P[q + i] = cur[i] += step[o + i] * m.unit;
      for (let i = 0; i < A; i++) kind[i * 2] = i < N ? d.q[i] > 0 ? 0 : 1 : (i - N) % 3 ? 3 : 2; if (ion >= 0) kind[ion * 2 + 1] = 1;
      return { P, A, F, nw, buf, c: new Float32Array(A * 3), show: new Float32Array(nw), ball: { kind: ball, n: A, vao: g.vao([{ data: buf, size: 4, loc: 0, div: 1, dynamic: true }, { data: kind, size: 2, int: true, loc: 1, div: 1 }]) } }; };
    X.clips = [clip(d.first, d.step, m.atoms, m.frames, m.ion), clip(d.first2, d.step2, m.atoms2, m.frames2, -1)]; X.c = X.clips[0].c; const { P, A, F } = X.clips[0];
    X.pick = s => { const f = X.f; if (!f) return null; let b = -9, k = 0; for (let i = 0; i < N; i++) if ((d.q[i] < 0) == s && !X.free[i]) { const c = X.c, v = c[i * 3] * (f.z[0] - f.x[0] * .5) + c[i * 3 + 1] * (f.z[1] + f.y[1] * (s ? -.35 : .5)) + c[i * 3 + 2] * (f.z[2] - f.x[2] * .5) + (i === X.held?.[+s] ? .12 : 0); if (v > b) { b = v; k = i; } } (X.held ??= [])[+s] = k; return [X.c[k * 3], X.c[k * 3 + 1], X.c[k * 3 + 2]]; };
    const l = i => [0, 1, 2].map(k => { let s = 0; for (let f = 0; f < F; f += 9) s += P[(f * A + i) * 3 + k]; return s / Math.ceil(F / 9); }), c = l(m.ion); this.plates[1].cam.t = [c[0] * .8, c[1] * .95, c[2]]; X.focus = c; on(1);
  },
  change(id, p, api) { if (id === '*' && X?.d && api.S.plate === 1 && X.mode === 0) X.wrap = true; },
  frame(f, p, api) {
    X.f = f; const plate = api.S.plate, mode = [0, 0, 1, 2][plate], { d, m } = X; if (X.mode == null) X.mode = mode;
    X.dim = clamp(X.dim + f.real * (mode !== X.mode || X.wrap ? -3 : 2.2)); if (X.dim === 0) { if (X.wrap || mode !== X.mode) X.t = X.u = 0; X.mode = mode; X.wrap = false; api.post.reset = true; }
    const cl = X.clips[X.mode === 2 ? 1 : 0], { P, A, F, buf, c } = cl; X.c = c;
    if (X.mode !== 1) { X.t = Math.min(F - 1.001, X.t + f.dt * p.speed * PS / m.dt); if (X.t > F - 6) X.wrap = true;
      const i1 = X.t | 0, u = X.t - i1, o = [Math.max(0, i1 - 1), i1, Math.min(F - 1, i1 + 1), Math.min(F - 1, i1 + 2)].map(k => k * A * 3), u2 = u * u, u3 = u2 * u, w0 = -.5 * u3 + u2 - .5 * u, w1 = 1.5 * u3 - 2.5 * u2 + 1, w2 = -1.5 * u3 + 2 * u2 + .5 * u, w3 = .5 * u3 - .5 * u2;
      for (let i = 0; i < A * 3; i++) c[i] = w0 * P[o[0] + i] + w1 * P[o[1] + i] + w2 * P[o[2] + i] + w3 * P[o[3] + i]; if (!X.mode) X.ion = [0, 1, 2].map(k => c[m.ion * 3 + k]);
    } else { X.u = Math.min(m.lapse - 1.001, X.u + f.dt * p.speed * FAST); if (X.u > m.lapse - 3) { X.hold = (X.hold || 0) + f.dt; if (X.hold > 3) { X.wrap = true; X.hold = 0; } } const k = X.u | 0, u = X.u - k, h = m.box / 2; for (let i = 0; i < N * 3; i++) { const a = d.lapse[k * N * 3 + i] * 1e-3, b = d.lapse[(k + 1) * N * 3 + i] * 1e-3; c[i] = Math.abs(a - b) > h ? (u < .5 ? a : b) : mean(a, b, u); } }
    const near = (i, r) => { let n = 0; const x = c[i * 3], y = c[i * 3 + 1], z = c[i * 3 + 2]; for (let j = 0; j < N; j++) if (d.q[j] !== d.q[i]) { const a = c[j * 3] - x, b = c[j * 3 + 1] - y, e = c[j * 3 + 2] - z; if (a * a + b * b + e * e < r * r) n++; } return n; };
    for (let i = 0; i < N; i++) { let r = d.q[i] > 0 ? R_NA : R_CL; if (X.mode === 1) { const e = m.box / 2 - Math.max(Math.abs(c[i * 3]), Math.abs(c[i * 3 + 1]), Math.abs(c[i * 3 + 2])); r *= clamp(e / .12 + .1); } else { X.free[i] = X.mode === 2 ? near(i, .37) === 0 || d.lonely[i] : near(i, .37) === 0; const T = f.target, x = c[i * 3], y = c[i * 3 + 1], w = c[i * 3 + 2], R = Math.hypot(x, y, w), out = X.mode === 2 ? X.free[i] && !d.lonely[i] : X.free[i] && i !== m.ion && (R > 2.15 || (x - T[0]) * f.z[0] + (y - T[1]) * f.z[1] + (w - T[2]) * f.z[2] > (plate ? .5 : 1.15)); X.vis[i] += ((out ? 0 : 1) - X.vis[i]) * (1 - Math.exp(-f.real * 7)); r *= X.vis[i] < .02 ? 0 : X.vis[i]; } buf[i * 4] = c[i * 3]; buf[i * 4 + 1] = c[i * 3 + 1]; buf[i * 4 + 2] = c[i * 3 + 2]; buf[i * 4 + 3] = r; }
    if (X.mode !== 1) { // which water to show: behind a plane that always faces the reader, or only the coats of free ions
      const T = f.target, z = f.z, cut = (plate === 1 ? .13 : .88) - (p.slice > 0 ? p.slice * 1.3 : p.slice * 5), k = 1 - Math.exp(-f.real * 14), I = m.ion; let wet = 0;
      for (let j = 0; j < cl.nw; j++) { const o = N + j * 3, x = c[o * 3], y = c[o * 3 + 1], w = c[o * 3 + 2]; let on = 0;
        if (X.mode === 2) { for (let i = 0; i < N; i++) if (d.lonely[i]) { const a = c[i * 3] - x, b = c[i * 3 + 1] - y, e = c[i * 3 + 2] - w, r = d.q[i] > 0 ? .32 : .385; if (a * a + b * b + e * e < r * r) { on = 1; break; } } }
        else { const q = plate === 1 && X.ion ? X.ion : [0, 0, 0]; on = (x - q[0]) * z[0] + (y - q[1]) * z[1] + (w - q[2]) * z[2] < cut + (cl.show[j] > .5 ? .07 : 0) ? 1 : 0; }
        if (plate === 1 && X.ion) { const a = X.ion[0] - x, b = X.ion[1] - y, e = X.ion[2] - w; if (a * a + b * b + e * e < .32 * .32) wet++; }
        const s = cl.show[j] += (on - cl.show[j]) * k, S = s < .3 ? 0 : (s - .3) / .7; for (let h = 0; h < 3; h++) { const q = o + h; buf[q * 4] = c[q * 3]; buf[q * 4 + 1] = c[q * 3 + 1]; buf[q * 4 + 2] = c[q * 3 + 2]; buf[q * 4 + 3] = (h ? R_H : R_O) * S; } }
      if (plate === 1) { X.wet = wet; X.salt = near(I, .37); } }
    const ball = cl.ball; ball.n = X.mode === 1 ? N : A; api.g.write(ball.vao, 0, buf); ball.u = { uMark: plate === 1 ? .85 : 0 }; X.dimE = smooth(X.dim);
    const bg0 = [.80, .865, .89], bg1 = [.50, .585, .63], q = X.dimE;
    api.bodies.draw(f, q > .02 ? [ball] : [], api.post.hdr, { key: [-.5, .8, .6], center: [0, 0, 0], radius: 3.6, r1: .09, r2: .55, soft: .07, ao: 1, blur: .035, rough: .38, spec: 1, keyK: 2.5 * q, skyK: 1.0 * q, keyC: [1, .96, .90], sky: [.82, .91, 1], ground: [.46, .47, .48], bg0, bg1, bgR: .95, fog0: mean(-2, f.dist + .4, q), fog1: mean(-1, f.dist + 9, q), edge: .25, wrap: .3 });
  },
};
