// Hydrogen: exact bound states of the Schrodinger equation, their superposition, and the dipole field it radiates.
import { HEAD, RAY } from '../glsl.js';
import { M } from '../gl.js';
const fact = n => n < 2 ? 1 : n * fact(n - 1);
export function radial(n, l, r) { // R_nl(r), a0 = 1
  const x = 2 * r / n, k = n - l - 1, a = 2 * l + 1; let L0 = 1, L1 = 1 + a - x, L = k === 0 ? 1 : L1; for (let i = 1; i < k; i++) { L = ((2 * i + 1 + a - x) * L1 - (i + a) * L0) / (i + 1); L0 = L1; L1 = L; }
  return Math.sqrt((2 / n) ** 3 * fact(k) / (2 * n * fact(n + l))) * Math.exp(-x / 2) * x ** l * L;
}
export function polar(l, m, c) { // normalised associated Legendre: Y_lm without exp(i m phi)
  const s = Math.sqrt(Math.max(0, 1 - c * c)); let p = 1; for (let i = 1; i <= m; i++) p *= -(2 * i - 1) * s; let q = p; if (l > m) { let a = p, b = c * (2 * m + 1) * p; for (let k = m + 2; k <= l; k++) [a, b] = [b, ((2 * k - 1) * c * b - (k + m - 1) * a) / (k - m)]; q = b; }
  return Math.sqrt((2 * l + 1) / (4 * Math.PI) * fact(l - m) / fact(l + m)) * q;
}
const NR = 384, NC = 129, HARTREE_S = 2.4188843265857e-17, A0 = 5.29177210903e-11;
const mean = (n, l) => (3 * n * n - l * (l + 1)) / 2, energy = n => -.5 / n / n * .99945568; // reduced mass
const LINES = { // upper, lower, colour of the light
  lya: { a: [2, 1, 0], b: [1, 0, 0], tint: [.62, .50, 1], nm: 121.6, name: 'ultraviolet, 121.6 nm' },
  ha: { a: [3, 2, 0], b: [2, 1, 0], tint: [1, .13, .06], nm: 656.3, name: 'red, 656.3 nm' },
  hac: { a: [3, 2, 2], b: [2, 1, 1], tint: [1, .13, .06], nm: 656.3, name: 'red, 656.3 nm' },
};
const STATES = { '1s': [1, 0, 0], '2s': [2, 0, 0], '2p': [2, 1, 0], '3d': [3, 2, 0], '3d2': [3, 2, 2], '4f': [4, 3, 2], '5g': [5, 4, 3], '6h': [6, 4, 2] };
const FS = HEAD + RAY + `
uniform sampler2D uPsi; uniform float uRmax,uCa,uCb,uMa,uMb,uPh,uK,uReal,uField,uLam,uWt,uCut,uCloud; uniform vec3 uTint,uL; uniform vec3 uPr,uPi; layout(location=0) out vec4 o; layout(location=1) out float od;
vec2 amp(vec3 p){ float r=length(p),u=sqrt(r/uRmax); if(u>=1.) return vec2(0); return texture(uPsi,vec2(u*(1.-1./${NR}.)+.5/${NR}.,(p.y/max(r,1e-5)*.5+.5)*(1.-1./${NC}.)+.5/${NC}.)).rg; }
vec2 psi(vec3 p){ vec2 a=amp(p); float f=atan(p.x,p.z); vec2 A=uReal>.5?vec2(cos(uMa*f)*(uMa>0.?1.41421:1.),0.):vec2(cos(uMa*f-uPh),sin(uMa*f-uPh)); if(uReal<.5&&uMa<.5) A=vec2(cos(uPh),-sin(uPh)); vec2 B=vec2(cos(uMb*f),sin(uMb*f)); return uCa*a.x*A+uCb*a.y*B; }
bool cut(vec3 p){ return uCut>.5&&p.x>0.&&p.z>0.&&p.y>-1e9; }
float dens(vec3 p){ if(cut(p)) return 0.; vec2 s=psi(p); return dot(s,s)*uK; }
vec3 tint(vec3 p){ vec2 s=psi(p); float c=s.x/max(length(s),1e-9); return mix(vec3(.24,.55,.95),vec3(1.,.66,.40),smoothstep(-.7,.7,c)); }
vec2 sph(vec3 ro,vec3 rd,float R){ float b=dot(ro,rd),h=b*b-dot(ro,ro)+R*R; if(h<0.) return vec2(1,-1); h=sqrt(h); return vec2(max(-b-h,0.),-b+h); }
float wave(vec3 p){ // |E|^2 r^2 of an oscillating point dipole, near field included, in units where the far crest is 1
 float r=length(p),kr=6.2831853*r/uLam; vec3 n=p/r; float c=cos(kr-uWt),s=sin(kr-uWt); vec3 tr=uPr-n*dot(n,uPr),ti=uPi-n*dot(n,uPi),qr=3.*n*dot(n,uPr)-uPr,qi=3.*n*dot(n,uPi)-uPi;
 float i1=1./kr,i2=i1*i1; vec3 re=tr+qr*i2+qi*i1,im=ti+qi*i2-qr*i1; vec3 E=re*c-im*s; return dot(E,E)/(1.+i2+2.5*i2*i2); }
void main(){ vec3 rd=viewRay(gl_FragCoord.xy),ro=uEye; float j=ign(gl_FragCoord.xy); vec3 col=vec3(0); float T=1.,dep=1e6;
 vec2 q=gl_FragCoord.xy/uRes-.5; col=vec3(0);
 if(uField>.003){ float R=uLam*4.6; vec2 h=sph(ro,rd,R); if(h.y>h.x){ dep=dot(-ro,-uZ); const int N=230; float dt=(h.y-h.x)/float(N); vec3 s=vec3(0); float tt=1.; vec3 zh=normalize(vec3(uZ.x,0.,uZ.z)); for(int i=0;i<N;i++){ vec3 p=ro+rd*(h.x+(float(i)+j)*dt); float r=length(p); if(r<uLam*.015) continue; float zz=dot(p,zh); if(zz>0.) continue;
    float w=min(wave(p),1.6),v=pow(w,5.)*smoothstep(R,R*.5,r); float face=exp(zz/(.05*uLam)); vec3 c=mix(uTint,vec3(1.,.62,.45),.5*smoothstep(.95,1.55,w)); float a=1.-exp(-(v*1.5+.02)*dt/uLam*1.6); s+=tt*(a*c*1.7+c*(pow(w,2.)*.9)*face*dt/uLam*9.*smoothstep(R,R*.5,r)); tt*=1.-a; } col+=s*uField*.16; } }
 if(uCloud>.003){ vec2 h=sph(ro,rd,uRmax*1.4); if(h.y>h.x) dep=dot(-ro,-uZ); h=sph(ro,rd,uRmax); if(h.y>h.x){ const int N=120; float dt=(h.y-h.x)/float(N); vec3 acc=vec3(0); for(int i=0;i<N;i++){ vec3 p=ro+rd*(h.x+(float(i)+j)*dt); float d=dens(p); if(d*dt>.0004){ float sh=0.,st=uRmax*.035; for(int k=0;k<6;k++){ float t=st*(float(k)+j*.7+.3); sh+=dens(p+uL*t)*st; st*=1.35; }
    float a=1.-exp(-d*dt); vec3 tn=tint(p); float mu=dot(rd,uL),hg=.35+.65*pow(1.45-mu*.9,-1.5)*.6; vec3 li=vec3(1.,.95,.88)*3.1*(exp(-sh*vec3(.8,1.,1.2))+.25*exp(-sh*.22))*hg+vec3(.16,.2,.28)*1.1; acc+=T*a*tn*li; T*=1.-a; if(T<.012) break; } }
  col=mix(col,col*T+acc,uCloud); } }
 o=vec4(col+vec3(.010,.0105,.012)*(1.-dot(q,q)*1.1),1.); od=dep; }`;
const PV = `#version 300 es
precision highp float; precision highp sampler2D; layout(location=0) in vec4 a; uniform sampler2D uPsi; uniform mat4 uVP; uniform float uRmax,uCa,uCb,uMa,uMb,uPh,uReal,uCut,uPt,uGain,uDist; out vec3 vC;
void main(){ vec3 p=a.xyz; float r=length(p),u=sqrt(r/uRmax); vec2 t=textureLod(uPsi,vec2(u*(1.-1./${NR}.)+.5/${NR}.,(p.y/max(r,1e-5)*.5+.5)*(1.-1./${NC}.)+.5/${NC}.),0.).rg; float f=atan(p.x,p.z);
 vec2 A=uReal>.5?vec2(cos(uMa*f)*(uMa>0.?1.41421:1.),0.):vec2(cos(uMa*f-uPh),sin(uMa*f-uPh)),B=vec2(cos(uMb*f),sin(uMb*f)); vec2 s=uCa*t.x*A+uCb*t.y*B; float w=dot(s,s)/max((t.x*t.x+t.y*t.y),1e-12);
 float on=smoothstep(a.w-.04,a.w+.04,w); if(uCut>.5&&p.x>0.&&p.z>0.) on=0.; float c=s.x/max(length(s),1e-9); vC=mix(vec3(.16,.50,1.),vec3(1.,.50,.20),smoothstep(-.6,.6,c))*on*uGain;
 gl_Position=on>.01?uVP*vec4(p,1.):vec4(2.,2.,2.,1.); gl_PointSize=clamp(uPt*uDist/max(gl_Position.w,.01),1.,6.*uPt); }`;
const PF = HEAD + `in vec3 vC; out vec4 o; void main(){ vec2 q=gl_PointCoord*2.-1.; float d=dot(q,q); if(d>1.) discard; o=vec4(vC*(1.-d)*2.,0.); }`;
const NP = 260000;
let X;
const sample = (A, B, R) => { // positions drawn from (|A|^2+|B|^2)/2, w = uniform threshold: a dot shows where the changing density exceeds it
  const cdf = (n, f, x0, x1) => { const c = new Float32Array(n + 1); for (let i = 0; i < n; i++) c[i + 1] = c[i] + f(x0 + (i + .5) / n * (x1 - x0)); return u => { u *= c[n]; let a = 0, b = n; while (b - a > 1) { const m = a + b >> 1; c[m] <= u ? a = m : b = m; } return x0 + (a + (u - c[a]) / (c[a + 1] - c[a] || 1)) / n * (x1 - x0); }; };
  const S = [A, B].map(q => [cdf(2000, r => (r * radial(q[0], q[1], r)) ** 2, 0, R), cdf(800, c => polar(q[1], q[2], c) ** 2, -1, 1)]), h = (i, b) => (i * b) % 1, o = new Float32Array(NP * 4);
  for (let i = 0; i < NP; i++) { const q = S[i & 1], r = q[0](Math.random()), c = q[1](Math.random()), t = Math.random() * 2 * Math.PI, s = Math.sqrt(1 - c * c); o.set([r * s * Math.sin(t), r * c, r * s * Math.cos(t), Math.random()], i * 4); } return o;
};
const setup = (g, p, plate) => {
  const line = LINES[p.line], single = plate === 0 ? STATES['1s'] : plate === 3 ? STATES[p.state] : null, A = single || line.a, B = single || line.b; X.A = A; X.B = B; X.single = !!single;
  X.rmax = single ? A[0] ** 2 * 1.9 + 9 : A[0] ** 2 * 1.9 + 8; const d = new Float32Array(NR * NC * 4);
  for (let i = 0; i < NR; i++) { const r = (i / (NR - 1)) ** 2 * X.rmax, a = radial(A[0], A[1], r), b = radial(B[0], B[1], r); for (let j = 0; j < NC; j++) { const c = j / (NC - 1) * 2 - 1, k = (j * NR + i) * 4; d[k] = a * polar(A[1], A[2], c) * 30; d[k + 1] = b * polar(B[1], B[2], c) * 30; } }
  g.update(X.tex, d); X.r2 = (single ? mean(A[0], A[1]) : (mean(A[0], A[1]) + mean(B[0], B[1])) / 2) ** 2; X.line = line; X.lam = line.nm * 1e-9 / A0; const pts = sample(A, B, X.rmax); if (X.vao) g.write(X.vao, 0, pts); else X.vao = g.vao([{ data: pts, size: 4, loc: 0, dynamic: true }]);
};
const SHOW = 2.6; // seconds of screen time for one beat
const period = () => X && X.line ? X.line.nm * 1e-9 / 299792458 : 1e-15;
export default {
  id: 'hydrogen', name: 'Hydrogen', field: 'Quantum physics', mag: -9.7, unit: A0, title: 'An atom making light', loading: 'Solving the hydrogen atom', bg: '#0c0c0e', accent: '#ff5a36', min: 2, max: 9e4,
  p: { line: 'ha', state: '4f', field: 0, dots: 1, mist: .8, cut: 0 }, look: { tone: 1, exposure: 1.5, bloom: .07, vignette: .2, sharp: .1, blend: .07, grain: .006 },
  plates: [
    { title: 'An atom at rest', cam: { t: [0, 0, 0], yaw: .5, pitch: .25, dist: 14, fov: 32 }, p: { field: 0, mist: .8 }, controls: ['dots', 'mist'],
      text: `<p>This is hydrogen, the commonest atom in the universe, in its lowest state. There is one electron in it, and this cloud is that electron. Nothing orbits. Nothing moves.</p><p>Each dot is one place a measurement could find it: 260,000 of them, spread as the laws of quantum mechanics say. There is no edge. The cloud thins by a factor of 7.4 for every 0.05 nanometres outward.</p><p>The proton is at the centre. At this size it is a sixty-thousandth as wide as the cloud, far too small for any screen to show.</p>`,
      labels: [{ at: [0, 0, 0], text: 'Proton, in here', a: -38, l: 150 }] },
    { title: 'Between two states', cam: { t: [0, 0, 0], yaw: .5, pitch: .16, dist: 78, fov: 32 }, p: { field: 0, mist: .8 }, controls: ['line', 'dots', 'mist'],
      text: `<p>Now the atom is part-way through dropping from one state to a lower one. During the change it is in both at once, and the two waves beat against each other.</p><p>So the charge sloshes. The rate is set only by the energy between the two states, and a sloshing charge makes light of exactly that rate. This is why each element has its own colours.</p><p>The atom swings like this millions of times before it settles.</p>` },
    { title: 'The light, at the same scale', cam: { t: [0, 0, 0], yaw: .5, pitch: .22, dist: 8.6e4, fov: 32 }, p: { field: 1, mist: .8 }, controls: ['line'],
      text: `<p>We have pulled back a thousand times. The atom is still at the centre, now about 600 times smaller than one wave of the light it is making.</p><p>Each bright shell is one push of the electron, travelling outward at the speed of light. Almost nothing goes out along the line the charge swings on.</p><p>The red wave is the real colour of this light, 656 nanometres. It is the red in photographs of nebulae. A single atom sends it out as one photon, which will be found in one place.</p>`,
      labels: [{ at: [0, 0, 0], text: 'The atom', a: -35, l: 70 }] },
    { title: 'Every shape it can hold', cam: { t: [0, 0, 0], yaw: .78, pitch: .3, dist: 125, fov: 32, spin: .06 }, p: { field: 0, mist: .8, cut: 0 }, controls: ['state', 'cut', 'mist'],
      text: `<p>An electron bound to a proton is a standing wave in three dimensions, like a note inside a bell. These are the notes. Higher ones are larger and have more still surfaces, where the electron is never found.</p><p>Orange and blue mark the wave’s crest and trough. Cut the cloud open to see the shells within shells.</p>` },
  ],
  controls: [
    { id: 'line', label: 'Which drop', options: [['ha', 'Red line'], ['hac', 'Red, circling'], ['lya', 'Ultraviolet']] },
    { id: 'state', label: 'State', options: Object.keys(STATES).map(k => [k, { '3d2': '3d, four-lobed', '3d': '3d', '6h': '6g' }[k] || k]) },
    { id: 'cut', label: 'Cut open', options: [[0, 'No'], [1, 'Yes']] },
    { id: 'dots', label: 'Detections shown', min: 0, max: 2.5, step: .01, fmt: v => v < .02 ? 'none' : v < .7 ? 'faint' : v < 1.5 ? 'normal' : 'bright' },
    { id: 'mist', label: 'Probability mist', min: 0, max: 12, step: .05, fmt: v => v < .02 ? 'off' : v < 2 ? 'thin' : v < 6 ? 'thick' : 'nearly solid' },
  ],
  clock: (p, i) => i === 0 || i === 3 ? 'Stationary: no motion to slow' : `Slowed ${(SHOW / period() / 1e15).toFixed(1)} million billion times`,
  facts: (p, i) => i === 0 ? [['Average distance out', '0.079 nm'], ['Energy to remove the electron', '13.6 eV']] : i === 3 ? [['Average distance out', (mean(X.A[0], X.A[1]) * A0 * 1e9).toFixed(2) + ' nm'], ['Energy to remove the electron', (13.598 / X.A[0] ** 2).toFixed(2) + ' eV']] : [['Light made', X.line.name], ['One swing takes', (period() * 1e15).toFixed(2) + ' fs'], ['Swings before it settles', (X.line.nm < 200 ? '3.9' : '7.1') + ' million'], ['Energy given up', (1239.84 / X.line.nm).toFixed(2) + ' eV']],
  real: `<p><b>Computed:</b> the exact solutions of the Schrödinger equation for hydrogen, combined and evolved in time. The dots are random draws from them. The light is the exact field of an oscillating dipole, near field included.</p><p><b>Chosen:</b> the moment. We hold the atom half-way through its change, when the swing is largest. In reality the swing grows and fades over nanoseconds.</p><p><b>False:</b> orange and blue stand for the wave’s phase. The light is drawn equally bright at every distance, without its natural fading, and the ultraviolet is drawn violet. An atom has no surface to light.</p><p><b>Left out:</b> electron spin and relativity, which shift these energies by about one part in 100,000.</p>`,
  async init({ g, S }, on) { X = { tex: g.tex({ w: NR, h: NC, fmt: 'RGBA16Fd' }), P: g.prog(FS, undefined, 'hydrogen'), D: g.prog(PF, PV, 'detections'), t: 0 }; setup(g, S.p, S.plate); on(1); },
  change(id, p, api) { if (X && !['mist', 'dots', 'cut'].includes(id)) setup(api.g, id === '*' ? p : api.S.p, api.S.plate); },
  frame(f, p, api) {
    X.t += f.dt / SHOW; const ph = 2 * Math.PI * X.t, s = X.single, m = X.A[2], c = Math.SQRT1_2, far = f.dist / X.rmax;
    const fade = Math.max(0, Math.min(1, 3 - far / 40)), u = { uPsi: X.tex, uRmax: X.rmax, uCa: s ? 1 : c, uCb: s ? 0 : c, uMa: m, uMb: X.B[2], uPh: s ? 0 : ph, uReal: s ? 1 : 0, uCut: +p.cut && api.S.plate === 3 ? 1 : 0 };
    api.g.pass(X.P, api.post.hdr, { ...u, uK: p.mist * X.r2 / 900, uL: [-.55, .62, .56], uCloud: fade, uField: p.field * Math.max(0, Math.min(1, (f.dist / X.lam - .8) / 2)), uLam: X.lam, uWt: ph, uTint: X.line.tint, uPr: m === 2 && !s ? [0, 0, 1] : [0, 1, 0], uPi: m === 2 && !s ? [1, 0, 0] : [0, 0, 0],
      uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
    if (fade > .01) { const { g } = api, { gl } = g, hdr = api.post.hdr; g.bind(hdr); gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.NONE]); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.disable(gl.DEPTH_TEST);
      g.use(X.D, { ...u, uVP: M.mul(f.projJ, f.view), uDist: f.dist, uPt: Math.max(1.15, f.h / 620), uGain: p.dots * fade * .34 }); gl.bindVertexArray(X.vao.v); gl.drawArrays(gl.POINTS, 0, NP); gl.disable(gl.BLEND); gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]); }
  },
};
