// ATP synthase of E. coli: three measured rotational states, driven round by protons ten to the turn.
import { unpack, clamp, smooth } from '../gl.js';
const D = Math.PI / 180, SEQ = [0, 2, 1, 0], GA = [0, 121.2, 250, 360].map(x => x * D), RI = [0, 132, 244.5, 360].map(x => x * D), TURN = 13; // seconds on screen per turn; 1/30 s in the cell
const PROT = `
layout(location=0) in vec3 p0; layout(location=1) in vec3 p1; layout(location=2) in vec3 p2; layout(location=3) in uvec4 m;
uniform vec3 uW,uW0,uEyeP,uFwd; uniform float uClip; uniform float uG,uR,uG0,uR0,uHideA,uKeyRes,uDim; uniform float uHide[6];
vec3 ry(vec3 p,float t){ float c=cos(t),s=sin(t); return vec3(c*p.x+s*p.z,p.y,-s*p.x+c*p.z); }
const vec3 COL[8]=vec3[8](vec3(.93,.875,.78),vec3(.90,.60,.47),vec3(.17,.44,.56),vec3(.40,.70,.70),vec3(.77,.70,.82),vec3(.62,.55,.70),vec3(.88,.70,.36),vec3(.30,.58,.70));
vec3 place(vec3 w,float g,float r){ vec3 p=(w.x*p0+w.y*p1+w.z*p2)*.001; uint k=m.x; return k==2u||k==3u?ry(p,g):k==7u?ry(p,r):p; }
void body(inout Body B){ vec3 p=place(uW,uG,uR); int role=int(m.x),el=int(m.y),ch=int(m.z); B.was=place(uW0,uG0,uR0);
 float r=el==0?.185:el==1?.165:el==2?.155:.19; if(role<2) r*=1.-uHide[ch]; if(role==6) r*=1.-uHideA*step(.5,1.-float(m.w));
 vec3 c=COL[role]; if(role==7&&(ch&1)==0) c=vec3(.38,.66,.76); if(role==5&&ch==9) c*=.86; c*=el==2?vec3(1.03,.93,.9):el==1?vec3(.95,.97,1.05):el==3?vec3(1.05,1.02,.7):vec3(1.);
 if(m.w==1u) { c=mix(c,vec3(.95,.25,.12),uKeyRes); r*=1.+.25*uKeyRes; } if(m.w==2u){ c=mix(c,vec3(.25,.25,.95),uKeyRes); r*=1.+.2*uKeyRes; }
 c=mix(c,vec3(dot(c,vec3(.33)))*1.02+.05,uDim*.62);
 if(dot(p-uEyeP,uFwd)<uClip) r=0.;
 B.a=p; B.ra=r; B.color=c; }`;
const LIP = `
layout(location=0) in vec3 p0; layout(location=1) in vec2 c0; layout(location=2) in uvec2 m; uniform float uCut,uT;
void body(inout Body B){ int el=int(m.x); float id=float(m.y); vec3 p=p0*.001; float r=el==0?.185:el==1?.165:el==2?.155:.19;
 float edge=uCut>0.?smoothstep(0.,.35,c0.y-mix(13.,-.2+.35*c0.x*.0,uCut)):0.; r*=1.-step(.5,edge); float up=p.y>0.?1.:0.;
 vec3 tail=mix(vec3(.80,.77,.70),vec3(.86,.83,.75),fract(id*.618)); vec3 c=el==0?tail:el==1?vec3(.62,.70,.86):el==2?vec3(.86,.60,.52):vec3(.93,.66,.30); if(el==0&&abs(p.y)>1.55) c*=vec3(.93,.88,.86);
 B.a=p; B.ra=r; B.color=c; }`;
const LIG = `
layout(location=0) in vec3 p0; layout(location=1) in uvec4 m; uniform vec3 uW; uniform float uGlow; uniform float uHide[6];
void body(inout Body B){ float w=m.x==0u?uW.x:m.x==1u?uW.y:uW.z; int el=int(m.z); bool beta=m.y>2u; B.a=p0*.001; B.ra=(el==0?.17:el==4?.2:el==5?.16:.155)*smoothstep(.35,.75,w)*(1.-uHide[int(m.y)]);
 vec3 c=m.w==3u?vec3(1.,.55,.1):el==4?vec3(1.,.62,.12):el==2?vec3(.95,.30,.18):el==1?vec3(.35,.45,.95):el==5?vec3(.4,.85,.45):vec3(.32,.30,.28); if(!beta) c=mix(c,vec3(.55,.5,.45),.6); B.color=c; }`;
const DOT = `layout(location=0) in vec4 a; void body(inout Body B){ B.a=a.xyz; B.ra=a.w; B.color=vec3(1.,.42,.16); B.emit=1.6; }`;

const PART = [['alpha protein', 'One of three that hold the head together. They do not make ATP themselves.'], ['catalytic protein (β)', 'One of three. Its pocket is where ATP is made.'], ['shaft (γ)', 'Turns inside the head and forces its pockets open and shut.'], ['epsilon protein, on the shaft', 'A brake. It can swing up and stop the motor from wasting ATP in reverse.'], ['delta protein, at the top', 'Ties the stalk to the head.'], ['stalk (b)', 'Two long proteins that stop the head from turning with the shaft.'], ['channel protein (a)', 'Holds the two half-channels that let protons in and out.'], ['ring (c)', 'One of ten. Each carries one proton round.']];
const EL = ['Carbon', 'Nitrogen', 'Oxygen', 'Sulfur', 'Phosphorus', 'Magnesium'], turned = (p, t) => { const c = Math.cos(t), s = Math.sin(t); return [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]]; };
let X;
const phase = p => { // ring angle steps by 36 degrees per proton
  const n = X.turn * 10, k = Math.floor(n), R = 36 * D * (k + smooth((n - k - .25) / .6)), r = ((R % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  let i = 0; while (i < 2 && r >= RI[i + 1]) i++; const u = (r - RI[i]) / (RI[i + 1] - RI[i]), e = smooth(u), w = [0, 0, 0]; w[SEQ[i]] += 1 - e; w[SEQ[i + 1]] += e;
  return { R: r, G: GA[i] + (GA[i + 1] - GA[i]) * u, w };
};
export default {
  id: 'atp-synthase', name: 'ATP synthase', field: 'Biochemistry', mag: -7.7, unit: 1e-9, home: true,
  title: 'A motor made of protein', loading: 'Placing 112,000 atoms',
  bg: '#e4e0d8', pale: true, accent: '#d9431e', min: 3, max: 120,
  p: { speed: 1, cut: 0, open: 0, hideA: 0, key: 0, slice: 0 },
  look: { tone: 0, exposure: 1.02, bloom: .025, vignette: .28, aperture: .9, sharp: .35 },
  lookAt: p => ({ aperture: 1.1 }),
  plates: [
    { title: 'The whole machine', cam: { t: [.6, 6.7, 0], yaw: .5, pitch: .1, dist: 54, fov: 30 }, p: { speed: 1, cut: 0, open: 0, key: 0 },
      labels: [{ at: [1.29, 12.5, 4.22], text: 'Head: makes ATP', a: 195, l: 170 }, { at: [5.2, 9, 1.2], text: 'Stalk: stops the head turning', a: 12, l: 60 }, { at: [-1.2, 5.4, 1.6], text: 'Shaft', a: 200, l: 80 }, { at: [-7, 2.1, 7.5], text: 'Membrane, 4 nm thick', a: 150, l: 40 }] },
    { title: 'Protons turn the ring', cam: { t: [1.2, .2, 0], yaw: .12, pitch: .1, dist: 23, fov: 30 }, p: { speed: .5, cut: 1, open: 0, key: 1, hideA: 0 },
      labels: [{ at: p => X && X.site(X.near()), text: 'Aspartate 61, carrying a proton', a: 215, l: 110 }, { at: [3.2, -3.6, .4], text: 'Protons enter', a: 40, l: 50 }, { at: [3.2, 3.9, -.3], text: 'Protons leave', a: -20, l: 60 }] },
    { title: 'The shaft pries the head open', cam: { t: [.2, 11, 0], yaw: .25, pitch: .16, dist: 25, fov: 30 }, p: { speed: 1, cut: 0, open: 1, key: 0 },
      labels: [{ at: [0, 9.2, .8], text: 'Shaft (γ)', a: 205, l: 90 }, { at: [-3.6, 13, 0], text: 'Catalytic protein (β)', a: 215, l: 50 }] },
    { title: 'Where ATP is made', cam: { t: [0, 0, 0], yaw: 0, pitch: .1, dist: 11.5, fov: 24 }, p: { speed: .25, cut: 0, open: 0, key: 0, slice: 1 },
      labels: [{ at: p => X && X.lig.pi, text: 'Phosphate', a: -40, l: 60 }, { at: p => X && X.lig.adp, text: 'ADP', a: 150, l: 60 }] },
  ],
  controls: [{ id: 'speed', label: 'Speed of the motor', min: 0, max: 3, step: .01, fmt: v => Math.abs(v) < .01 ? 'stopped' : Math.round(30 * Math.abs(v)) + ' turns a second' + (v < 0 ? ', backwards' : '') }],
  clock: p => Math.abs(p.speed) < .01 ? 'Stopped' : `Slowed ${Math.round(TURN * 30).toLocaleString('en-US')} times`,
  facts: p => p.speed < -.01 ? [['Turned backwards', X.back.toFixed(1)], ['Protons pumped out', String(Math.floor(X.back * 10))], ['ATP used up', String(Math.floor(X.back * 3))]] : [['Turned so far', X.fore.toFixed(1)], ['Protons through', String(Math.floor(X.fore * 10))], ['ATP made', String(Math.floor(X.fore * 3))]],
  real: `<p><b>Measured:</b> every protein atom, from three cryo-electron microscopy structures at about 3 Å resolution (PDB <a href="https://www.rcsb.org/structure/6OQR">6OQR</a>, <a href="https://www.rcsb.org/structure/6OQV">6OQV</a>, <a href="https://www.rcsb.org/structure/6OQW">6OQW</a>; Sobti et al., 2020). Atoms are drawn at their van der Waals radii.</p><p><b>Simulated:</b> the membrane, an equilibrated bilayer of PE lipid, the main lipid of this membrane, tiled around the protein.</p><p><b>Assumed:</b> the path between the three measured positions, the ten equal steps per turn, and the exact route of the protons. Thirty turns a second is a typical full rate.</p><p><b>Left out:</b> water, which would fill every gap, and thermal shaking, which is far too fast to show at this speed.</p><p><b>False:</b> colour. Atoms are smaller than light waves and have none. Proton markers are drawn about 130,000 times too large.</p>`,

  hint: 'Drag to turn, scroll to zoom. Click any atom to see which part it belongs to.',
  what(ndc, p, api) {
    const P = api.point(ndc); if (!P) return null; const { d } = X, off = (x, y, z, r) => Math.abs(Math.hypot(P[0] - x, P[1] - y, P[2] - z) - r); let best = .035, hit = null;
    for (let i = 0; i < X.dot.n; i++) { const e = off(X.dots[i * 4], X.dots[i * 4 + 1], X.dots[i * 4 + 2], X.dots[i * 4 + 3]); if (e < best) { best = e; hit = { at: () => [...X.dots.subarray(i * 4, i * 4 + 3)], name: 'A proton', text: 'Riding on the acid of one ring protein. A real proton is far too small to draw.' }; } } if (hit) return hit;
    const w = X.f.w, atom = i => { const v = [0, 1, 2].map(j => (X.f.w[0] * d.p0[i * 3 + j] + X.f.w[1] * d.p1[i * 3 + j] + X.f.w[2] * d.p2[i * 3 + j]) / 1000), r = d.m[i * 4]; return r === 2 || r === 3 ? turned(v, X.f.G) : r === 7 ? turned(v, X.f.R) : v; }, size = [.185, .165, .155, .19]; let k = -1;
    for (let i = 0; i < X.prot.n; i++) { const v = atom(i), e = off(v[0], v[1], v[2], size[d.m[i * 4 + 1]] * (d.m[i * 4 + 3] && p.key ? 1.22 : 1)); if (e < best) { best = e; k = i; } }
    if (k >= 0) { const [role, el, ch, key] = d.m.subarray(k * 4, k * 4 + 4), [part, says] = PART[role]; hit = { at: () => atom(k), name: key === 1 ? 'Aspartate 61, on the ring' : key === 2 ? 'Arginine 210, on the channel protein' : `${EL[el]} atom in the ${part}`, text: key === 1 ? 'The acid each proton sits on. Charged when empty, neutral when full.' : key === 2 ? 'Positively charged. It keeps protons from slipping past without turning the ring.' : says }; }
    const s = w.indexOf(Math.max(...w)); for (let i = 0; i < X.ligand.n; i++) { const [st, ch, el, kind] = d.lm.subarray(i * 4, i * 4 + 4); if (st !== s) continue; const v = [0, 1, 2].map(j => d.lig[i * 3 + j] / 1000), e = off(...v, el === 0 ? .17 : el === 4 ? .2 : el === 5 ? .16 : .155); if (e < best) { best = e; hit = { at: v, name: ['ATP', 'ADP', 'Magnesium ion, charge +2', 'Phosphate'][kind] + (kind === 2 ? '' : `: ${EL[el].toLowerCase()} atom`), text: [ch > 2 ? 'Freshly made, held in its pocket.' : 'Held here as part of the structure. It is not used up.', ch > 2 ? 'Waiting to be joined to a phosphate.' : 'Held here as part of the structure.', 'Sits between the phosphates and cancels part of their charge.', 'The piece that will become the last third of ATP’s tail.'][kind] }; } }
    if (hit && k >= 0 && best < .012) return hit;
    for (let i = 0; i < X.lipid.n; i++) { const el = d.le[i * 2], v = [d.lip[i * 3] / 1000, d.lip[i * 3 + 1] / 1000, d.lip[i * 3 + 2] / 1000], e = off(...v, size[el] ?? .19); if (e < best) { best = e; hit = { at: v, name: el === 0 && Math.abs(v[1]) < 1.55 ? 'Membrane fat: oily tail' : 'Membrane fat: head', text: el === 0 && Math.abs(v[1]) < 1.55 ? 'Oil keeps charged things out. That is what holds the protons back.' : 'Heads face the water, tails hide from it. That is how a membrane builds itself.' }; } }
    return hit; },
  async init({ g, bodies }, on) {
    const d = await unpack('data/atpase', n => on(n / 1.06e6 * .8)); X = { turn: .02, fore: .02, back: 0, d };
    X.prot = { kind: bodies.kind(PROT, '', 'sphere'), n: d.m.length / 4, vao: g.vao([{ data: d.p0, size: 3, loc: 0 }, { data: d.p1, size: 3, loc: 1 }, { data: d.p2, size: 3, loc: 2 }, { data: d.m, size: 4, int: true, loc: 3 }].map(a => ({ ...a, div: 1 }))) };
    const n = d.le.length / 2, cen = new Float32Array(n * 2); for (let i = 0; i < n; i += 49) { let x = 0, z = 0; for (let j = i; j < i + 49; j++) { x += d.lip[j * 3]; z += d.lip[j * 3 + 2]; } for (let j = i; j < i + 49; j++) { cen[j * 2] = x / 49000; cen[j * 2 + 1] = z / 49000; } }
    X.lipid = { kind: bodies.kind(LIP, '', 'sphere'), n, vao: g.vao([{ data: d.lip, size: 3, loc: 0, div: 1 }, { data: cen, size: 2, loc: 1, div: 1 }, { data: d.le, size: 2, int: true, loc: 2, div: 1 }]) };
    X.ligand = { kind: bodies.kind(LIG, '', 'sphere'), n: d.lm.length / 4, vao: g.vao([{ data: d.lig, size: 3, loc: 0, div: 1 }, { data: d.lm, size: 4, int: true, loc: 1, div: 1 }]) };
    X.dots = new Float32Array(64 * 4); X.dot = { kind: bodies.kind(DOT, '', 'sphere'), n: 0, shadow: false, vao: g.vao([{ data: X.dots, size: 4, loc: 0, div: 1, dynamic: true }]) };
    // carboxylate of aspartate 61 on each ring segment
    const s = {}; for (let i = 0; i < X.prot.n; i++) if (d.m[i * 4 + 3] === 1 && d.m[i * 4 + 1] === 2) { const k = d.m[i * 4 + 2], q = s[k] ??= [0, 0, 0, 0]; for (let j = 0; j < 3; j++) q[j] += d.p0[i * 3 + j] / 1000; q[3]++; }
    X.sites = Object.values(s).map(q => { const x = q[0] / q[3], y = q[1] / q[3], z = q[2] / q[3]; return { r: Math.hypot(x, z), y, a: Math.atan2(-z, x) }; }).sort((a, b) => a.a - b.a);
    X.near = () => { let b = -9, k = 0; X.sites.forEach((q, i) => { const t = q.a + X.f.R, v = -Math.sin(t) * .86 - Math.cos(t) * .5; if (v > b) { b = v; k = i; } }); return k; };
    X.site = i => { const q = X.sites[i], t = q.a + X.f.R; return [q.r * Math.cos(t), q.y, -q.r * Math.sin(t)]; };
    // which head proteins face the viewer, and where the ligands sit
    X.cen = [...Array(6)].map((_, c) => { let v = [0, 0, 0], k = 0; for (let i = 0; i < X.prot.n; i += 5) if (d.m[i * 4 + 2] === c) { for (let j = 0; j < 3; j++) v[j] += d.p0[i * 3 + j] / 1000; k++; } return v.map(x => x / k); });
    X.front = [...Array(6).keys()].sort((a, b) => X.cen[b][2] + X.cen[b][0] * .3 - X.cen[a][2] - X.cen[a][0] * .3).slice(0, 2);
    const grp = (st, ch, kd, el) => { let v = [0, 0, 0], k = 0; for (let i = 0; i < d.lm.length / 4; i++) if (d.lm[i * 4] === st && d.lm[i * 4 + 1] === ch && d.lm[i * 4 + 3] === kd && (el == null || d.lm[i * 4 + 2] === el)) { for (let j = 0; j < 3; j++) v[j] += d.lig[i * 3 + j] / 1000; k++; } return k ? v.map(x => x / k) : null; };
    X.lig = { pi: grp(0, 3, 3), adp: grp(0, 3, 1) }; on(1); X.f = phase();
    const c = this.plates[3].cam; c.t = X.lig.pi.map((x, i) => (x + X.lig.adp[i]) / 2); c.yaw = -120 * D; c.pitch = .35;
  },
  change(id, p) { if (id === '*' && X && this.api?.S.plate === 3) X.turn = Math.floor(X.turn) + 1; },
  frame(f, p, api) {
    this.api = api; const go_ = f.dt * p.speed / TURN; X.turn += go_; if (go_ < 0) X.back -= go_; else X.fore += go_; const was = X.f, q = X.f = phase(), t = X.sites; let k = 0;
    for (const s of t) { // proton on every site that is away from the a-subunit
      const a = s.a + q.R, ps = ((a / D) % 360 + 360) % 360, on = [s.r * Math.cos(a), s.y, -s.r * Math.sin(a)], mix = (u, w) => u.map((x, i) => x + (w[i] - x) * 1); let at = on, r = .11;
      const go = (A, B, u) => A.map((x, i) => x + (B[i] - x) * smooth(u));
      if (ps < 22) at = go([3.3, -4.2, .3], on, ps / 22); else if (ps > 338) at = go(on, [3.3, 4.4, -.2], (ps - 338) / 22);
      X.dots.set([...at, r * p.key], 4 * k++);
    }
    X.dot.n = p.key > .02 ? k : 0; api.g.write(X.dot.vao, 0, X.dots);
    const hide = [0, 0, 0, 0, 0, 0]; const H = api.S.plate === 3 ? [] : X.front; H.forEach(i => hide[i] = p.open);
    const u = { uW: q.w, uG: q.G, uR: q.R, uW0: was.w, uG0: was.G, uR0: was.R, uHide: hide, uHideA: p.hideA, uKeyRes: p.key, uDim: p.slice, uCut: p.cut, uT: f.time, uEyeP: f.eye, uFwd: f.z.map(x => -x), uClip: p.slice > .01 ? f.dist - 6 * (1 - p.slice) - .3 : -1 };
    X.prot.u = X.lipid.u = X.ligand.u = u; X.dot.u = {};
    api.bodies.draw(f, [X.prot, X.lipid, X.ligand, X.dot], api.post.hdr, { key: [-.55, .75, .65], shadowRes: 1024, center: [0, 6.5, 0], radius: 15.5, r1: .55, r2: 3.2, soft: .55, ao: 1, blur: .25, rough: .5, spec: .8, keyK: 2.5, skyK: .95, keyC: [1, .955, .89], sky: [.80, .87, 1], ground: [.50, .44, .38], bg0: [.80, .765, .70], bg1: [.50, .47, .42], bgR: .95, fog0: f.dist + 6, fog1: f.dist + 45, edge: .35, wrap: .3 });
  },
};
