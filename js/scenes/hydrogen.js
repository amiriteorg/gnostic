// Hydrogen: exact bound states of the Schrodinger equation, their superposition, and the dipole field it radiates.
import { HEAD, RAY } from '../glsl.js';
import { M, V, clamp } from '../gl.js';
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
// The wave of the electron: two radial shapes from a table, each turned round the axis m times, their phases drifting apart as time runs
const PSI = `uniform sampler2D uPsi; uniform float uRmax,uCa,uCb,uMa,uMb,uReal,uCut; uniform vec2 uPh; // uPh: cosine and sine of the phase between the two
vec2 wind(vec2 e,float m){ return m<.5?vec2(1,0):m<1.5?e:m<2.5?vec2(e.x*e.x-e.y*e.y,2.*e.x*e.y):vec2(e.x*(e.x*e.x-3.*e.y*e.y),e.y*(3.*e.x*e.x-e.y*e.y)); } // e to the power m, as an angle multiplied
vec2 amp(vec3 p){ float r=length(p),u=sqrt(r/uRmax); if(u>=1.) return vec2(0); return textureLod(uPsi,vec2(u*(1.-1./${NR}.)+.5/${NR}.,(p.y/max(r,1e-5)*.5+.5)*(1.-1./${NC}.)+.5/${NC}.),0.).rg; }
vec2 psi(vec3 p){ if(uCut>.5&&p.x>0.&&p.z>0.) return vec2(0); vec2 a=amp(p),e=p.zx/max(length(p.xz),1e-6),A=wind(e,uMa); A=uReal>.5?vec2(A.x*(uMa>0.?1.41421:1.),0.):vec2(dot(A,uPh),A.y*uPh.x-A.x*uPh.y); return uCa*a.x*A+uCb*a.y*wind(e,uMb); }`;
const DEEP = 64; // how much of the cloud lies between each spot and the lamp, worked out for a block of 64 x 64 x 64 spots, four layers at a time
const SHADE = HEAD + PSI + `uniform float uLayer,uK; uniform vec3 uL; out vec4 o[4];
vec4 shade(float i){ vec3 p=(vec3(gl_FragCoord.xy,uLayer+i+.5)/${DEEP}.*2.-1.)*uRmax; float b=dot(p,uL),t=-b+sqrt(max(b*b-dot(p,p)+uRmax*uRmax,0.)),s=0.; for(int k=0;k<18;k++){ float u=(float(k)+.5)/18.; vec2 a=psi(p+uL*t*u*u); s+=dot(a,a)*u; } return vec4(s*t*uK/9.); }
void main(){ o[0]=shade(0.); o[1]=shade(1.); o[2]=shade(2.); o[3]=shade(3.); }`;
const FS = HEAD + 'precision highp sampler3D;' + RAY + PSI + `
uniform sampler3D uShade; uniform float uK,uReach,uField,uLam,uWt,uCloud; uniform vec3 uTint,uL; uniform vec3 uPr,uPi; layout(location=0) out vec4 o; layout(location=1) out float od;
vec3 tint(vec2 s){ float c=s.x/max(length(s),1e-9); return mix(vec3(.24,.55,.95),vec3(1.,.66,.40),smoothstep(-.7,.7,c)); }
vec2 sph(vec3 ro,vec3 rd,float R){ float b=dot(ro,rd),h=b*b-dot(ro,ro)+R*R; if(h<0.) return vec2(1,-1); h=sqrt(h); return vec2(max(-b-h,0.),-b+h); }
float wave(vec3 p){ // |E|^2 r^2 of an oscillating point dipole, near field included, in units where the far crest is 1
 float r=length(p),kr=6.2831853*r/uLam; vec3 n=p/r; float c=cos(kr-uWt),s=sin(kr-uWt); vec3 tr=uPr-n*dot(n,uPr),ti=uPi-n*dot(n,uPi),qr=3.*n*dot(n,uPr)-uPr,qi=3.*n*dot(n,uPi)-uPi;
 float i1=1./kr,i2=i1*i1; vec3 re=tr+qr*i2+qi*i1,im=ti+qi*i2-qr*i1; vec3 E=re*c-im*s; return dot(E,E)/(1.+i2+2.5*i2*i2); }
void main(){ vec3 rd=viewRay(gl_FragCoord.xy),ro=uEye; float j=ign(gl_FragCoord.xy); vec3 col=vec3(0); float T=1.,dep=1e6;
 vec2 q=gl_FragCoord.xy/uRes-.5; col=vec3(0);
 if(uField>.003){ float R=uLam*4.6; vec2 h=sph(ro,rd,R); if(h.y>h.x){ dep=dot(-ro,-uZ); float dt=(h.y-h.x)/230.; vec3 s=vec3(0); float tt=1.; vec3 zh=normalize(vec3(uZ.x,0.,uZ.z)); float za=dot(ro,zh),zb=dot(rd,zh); h.x=zb<0.?max(h.x,-za/zb):1e9; for(int i=0;i<230;i++){ float t=h.x+(float(i)+j)*dt; if(t>h.y||tt<.01) break; vec3 p=ro+rd*t; float r=length(p); if(r<uLam*.015) continue; float zz=dot(p,zh); // only the half behind a cut facing you is drawn
    float w=min(wave(p),1.6),w2=w*w,rim=smoothstep(R,R*.5,r),v=w2*w2*w*rim; float face=exp(zz/(.05*uLam)); vec3 c=mix(uTint,vec3(1.,.62,.45),.5*smoothstep(.95,1.55,w)); float a=1.-exp(-(v*1.5+.02)*dt/uLam*1.6); s+=tt*(a*c*1.7+c*(w2*.9)*face*dt/uLam*9.*rim); tt*=1.-a; } col+=s*uField*.16; } }
 if(uCloud>.003){ vec2 h=sph(ro,rd,uRmax*1.4); if(h.y>h.x) dep=dot(-ro,-uZ); h=sph(ro,rd,uReach); if(h.y>h.x){ const int N=72; float dt=(h.y-h.x)/float(N); vec3 acc=vec3(0); float mu=dot(rd,uL),hg=.35+.65*pow(1.45-mu*.9,-1.5)*.6; for(int i=0;i<N;i++){ vec3 p=ro+rd*(h.x+(float(i)+j)*dt); vec2 w=psi(p); float d=dot(w,w)*uK; if(d*uRmax>.024){ float sh=texture(uShade,p/uRmax*.5+.5).r;
    float a=1.-exp(-d*dt); vec3 tn=tint(w); vec3 li=vec3(1.,.95,.88)*3.1*(exp(-sh*vec3(.8,1.,1.2))+.25*exp(-sh*.22))*hg+vec3(.16,.2,.28)*1.1; acc+=T*a*tn*li; T*=1.-a; if(T<.012) break; } }
  col=mix(col,col*T+acc,uCloud); } }
 o=vec4(col+vec3(.010,.0105,.012)*(1.-dot(q,q)*1.1),1.); od=dep; }`;
const PV = HEAD + PSI + `layout(location=0) in vec4 a; uniform mat4 uVP; uniform float uPt,uGain,uDist; out vec3 vC;
void main(){ vec3 p=a.xyz; vec2 t=amp(p),s=psi(p); float w=dot(s,s)/max((t.x*t.x+t.y*t.y),1e-12);
 float on=smoothstep(a.w-.04,a.w+.04,w),c=s.x/max(length(s),1e-9); vC=mix(vec3(.16,.50,1.),vec3(1.,.50,.20),smoothstep(-.6,.6,c))*on*uGain;
 gl_Position=on>.01?uVP*vec4(p,1.):vec4(2.,2.,2.,1.); gl_PointSize=clamp(uPt*uDist/max(gl_Position.w,.01),1.,6.*uPt); }`;
const PF = HEAD + `in vec3 vC; out vec4 o; void main(){ vec2 q=gl_PointCoord*2.-1.; float d=dot(q,q); if(d>1.) discard; o=vec4(vC*(1.-d)*2.,0.); }`;
const NP = 260000, LAMP = V.norm([-.55, .62, .56]);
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
  X.peak = Float32Array.from({ length: NR }, (_, i) => { let m = 0; for (let j = 0; j < NC; j++) { const k = (j * NR + i) * 4; m = Math.max(m, single ? 2 * d[k] ** 2 : (Math.abs(d[k]) + Math.abs(d[k + 1])) ** 2 / 2); } return m; });
  g.update(X.tex, d); X.r2 = (single ? mean(A[0], A[1]) : (mean(A[0], A[1]) + mean(B[0], B[1])) / 2) ** 2; X.line = line; X.lam = line.nm * 1e-9 / A0; const pts = sample(A, B, X.rmax); if (X.vao) g.write(X.vao, 0, pts); else X.vao = g.vao([{ data: pts, size: 4, loc: 0, dynamic: true }]);
};
const SHOW = 2.6; // seconds of screen time for one beat
const period = () => X && X.line ? X.line.nm * 1e-9 / 299792458 : 1e-15;
export default {
  id: 'hydrogen', name: 'Hydrogen', field: 'Quantum physics', mag: -9.7, unit: A0, title: 'An atom making light', loading: 'Solving the hydrogen atom', bg: '#0c0c0e', accent: '#ff5a36', min: 2, max: 9e4,
  p: { line: 'ha', state: '4f', field: 0, dots: 1, mist: .8, cut: 0, finds: Math.log10(NP) }, look: { tone: 1, exposure: 1.5, bloom: .07, vignette: .2, sharp: .1, blend: .07, grain: .006 },
  plates: [
    { title: 'An atom at rest', cam: { t: [0, 0, 0], yaw: .5, pitch: .25, dist: 14, fov: 32 }, p: { field: 0, mist: .8 }, controls: ['dots', 'mist'],
      labels: [{ at: [0, 0, 0], text: 'Proton, in here', a: -38, l: 150 }] },
    { title: 'Between two states', cam: { t: [0, 0, 0], yaw: .5, pitch: .16, dist: 78, fov: 32 }, p: { field: 0, mist: .8 }, controls: ['line', 'dots', 'mist'] },
    { title: 'The light, at the same scale', cam: { t: [0, 0, 0], yaw: .5, pitch: .22, dist: 8.6e4, fov: 32 }, p: { field: 1, mist: .8 }, controls: ['line'],
      labels: [{ at: [0, 0, 0], text: 'The atom', a: -35, l: 70 }] },
    { title: 'Every shape it can hold', cam: { t: [0, 0, 0], yaw: .78, pitch: .3, dist: 125, fov: 32, spin: .06 }, p: { field: 0, mist: .8, cut: 0 }, controls: ['state', 'cut', 'mist'] },
  ],
  controls: [
    { id: 'line', label: 'Which drop', options: [['ha', 'Red line'], ['hac', 'Red, circling'], ['lya', 'Ultraviolet']] },
    { id: 'state', label: 'State', options: Object.keys(STATES).map(k => [k, { '3d2': '3d, four-lobed', '3d': '3d', '6h': '6g' }[k] || k]) },
    { id: 'cut', label: 'Cut open', options: [[0, 'No'], [1, 'Yes']] },
    { id: 'dots', label: 'Detections shown', min: 0, max: 2.5, step: .01, fmt: v => v < .02 ? 'none' : v < .7 ? 'faint' : v < 1.5 ? 'normal' : 'bright' },
    { id: 'mist', label: 'Probability mist', min: 0, max: 12, step: .05, fmt: v => v < .02 ? 'off' : v < 2 ? 'thin' : v < 6 ? 'thick' : 'nearly solid' },
  ],
  clock: (p, i) => i === 0 || i === 3 ? 'Stationary: no motion to slow' : `Slowed ${(SHOW / period() / 1e15).toFixed(1)} million billion times`,
  facts: (p, i) => i === 0 ? [['Finds shown', Math.min(NP, Math.round(10 ** p.finds)).toLocaleString('en-US')], ['Average distance out', '0.079 nm'], ['Energy to remove the electron', '13.6 eV']] : i === 3 ? [['Average distance out', (mean(X.A[0], X.A[1]) * A0 * 1e9).toFixed(2) + ' nm'], ['Energy to remove the electron', (13.598 / X.A[0] ** 2).toFixed(2) + ' eV']] : [['Light made', X.line.name], ['One swing takes', (period() * 1e15).toFixed(2) + ' fs'], ['Swings before it settles', (X.line.nm < 200 ? '3.9' : '7.1') + ' million'], ['Energy given up', (1239.84 / X.line.nm).toFixed(2) + ' eV']],
  real: `<p><b>Computed:</b> the exact solutions of the Schrödinger equation for hydrogen, combined and evolved in time. The dots are random draws from them. The light is the exact field of an oscillating dipole, near field included.</p><p><b>Chosen:</b> the moment. We hold the atom half-way through its change, when the swing is largest. In reality the swing grows and fades over nanoseconds.</p><p><b>False:</b> orange and blue stand for the wave’s phase. The light is drawn equally bright at every distance, without its natural fading, and the ultraviolet is drawn violet. An atom has no surface to light.</p><p><b>Left out:</b> electron spin and relativity, which shift these energies by about one part in 100,000.</p>`,
  hint: 'Drag to turn, scroll to zoom. Click the cloud to see how likely the electron is to be there.',
  what(ndc, p, api) { // the point on the line of sight that passes nearest the proton
    if (api.S.plate) return null; const f = api.S.f, d = api.ray(ndc), t = -V.dot(f.eye, d), at = V.add(f.eye, V.mul(d, t)), r = V.len(at), in_ = 1 - Math.exp(-2 * r) * (1 + 2 * r + 2 * r * r);
    return { at, name: `${(r * A0 * 1e9).toFixed(r < .2 ? 3 : 2)} nanometres out`, text: in_ < .005 ? 'Right at the proton. The cloud is thickest here.' : in_ > .995 ? 'The electron is almost never this far out, but it can be.' : `The electron turns up closer in than this ${Math.round(in_ * 100)}% of the time.` }; },
  rest: (i, p) => i === 0, // the lowest state does not change at all
  async init({ g, start }, on) { const { p, plate } = start(this), gl = g.gl, vol = { t: gl.createTexture(), target: gl.TEXTURE_3D }; gl.bindTexture(gl.TEXTURE_3D, vol.t); gl.texStorage3D(gl.TEXTURE_3D, 1, gl.R16F, DEEP, DEEP, DEEP); for (const k of ['WRAP_S', 'WRAP_T', 'WRAP_R']) gl.texParameteri(gl.TEXTURE_3D, gl['TEXTURE_' + k], gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    const layers = Array.from({ length: DEEP / 4 }, (_, i) => { const fb = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, fb); for (let k = 0; k < 4; k++) gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + k, vol.t, 0, i * 4 + k); gl.drawBuffers([0, 1, 2, 3].map(k => gl.COLOR_ATTACHMENT0 + k)); return { fb, w: DEEP, h: DEEP }; });
    X = { vol, layers, S: g.prog(SHADE, undefined, 'shade of the cloud'), tex: g.tex({ w: NR, h: NC, fmt: 'RGBA16Fd' }), P: g.prog(FS, undefined, 'hydrogen'), D: g.prog(PF, PV, 'detections'), t: 0 }; setup(g, p, plate); on(1); },
  change(id, p, api) { if (X && !['mist', 'dots', 'cut'].includes(id)) setup(api.g, id === '*' ? p : api.S.p, api.S.plate); },
  frame(f, p, api) {
    X.t += f.dt / SHOW; const ph = 2 * Math.PI * X.t, s = X.single, m = X.A[2], c = Math.SQRT1_2, far = f.dist / X.rmax;
    const fade = Math.max(0, Math.min(1, 3 - far / 40)), u = { uPsi: X.tex, uRmax: X.rmax, uCa: s ? 1 : c, uCb: s ? 0 : c, uMa: m, uMb: X.B[2], uPh: s ? [1, 0] : [Math.cos(ph), Math.sin(ph)], uReal: s ? 1 : 0, uCut: +p.cut && api.S.plate === 3 ? 1 : 0 };
    const faint = .024 / X.rmax / (p.mist * X.r2 / 900 || 1e-9); let edge = NR - 1; while (edge > 0 && X.peak[edge] < faint) edge--; // beyond this the cloud is too thin to see
    const mist = { ...u, uReach: (Math.min(NR - 1, edge + 1) / (NR - 1)) ** 2 * X.rmax * (edge ? 1 : 0), uK: p.mist * X.r2 / 900, uL: LAMP }; if (fade > .003 && edge) X.layers.forEach((l, i) => api.g.pass(X.S, l, i ? { uLayer: i * 4 } : { ...mist, uLayer: 0 }));
    api.g.pass(X.P, api.post.hdr, { ...mist, uShade: X.vol, uCloud: fade, uField: p.field * Math.max(0, Math.min(1, (f.dist / X.lam - .8) / 2)), uLam: X.lam, uWt: ph, uTint: X.line.tint, uPr: m === 2 && !s ? [0, 0, 1] : [0, 1, 0], uPi: m === 2 && !s ? [1, 0, 0] : [0, 0, 0],
      uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
    const few = clamp(1 - p.finds / Math.log10(NP)); // with only a few finds on show, each is drawn larger
    if (fade > .01) { const { g } = api, { gl } = g, hdr = api.post.hdr; g.bind(hdr); gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.NONE]); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.disable(gl.DEPTH_TEST);
      g.use(X.D, { ...u, uVP: M.mul(f.projJ, f.view), uDist: f.dist, uPt: Math.max(1.15, f.h / 620) * (1 + 2.6 * few), uGain: p.dots * fade * .34 * (1 + 7 * few) }); gl.bindVertexArray(X.vao.v); gl.drawArrays(gl.POINTS, 0, Math.min(NP, Math.round(10 ** p.finds))); gl.disable(gl.BLEND); gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]); }
  },
};
