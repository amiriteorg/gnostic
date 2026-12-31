// The surface of a wind sea: every wave the wind raises, from 150 metres down to 4 centimetres, added up afresh for each picture.
// Three square patches of different size carry three bands of waves. Each is a sum of 65,536 waves, done with a fast Fourier transform.
// Heights: Pierson and Moskowitz 1964, a sea fully raised by a steady wind. Total steepness: Cox and Munk 1954, measured from sun glitter.
import { HEAD } from './glsl.js';
import { rng } from './gl.js';
export const WIND = 5, N = 256; // metres per second, ten metres up; waves along each side of a patch
const G = 9.81, ALPHA = .0081, U = 1.026 * WIND, B = .74 * G * G / U ** 4;
export const PATCH = [{ side: 149, from: 149, to: 2.4, turn: 0 }, { side: 19.3, from: 2.4, to: .3, turn: .55 }, { side: 2.7, from: .3, to: .042, turn: -.8 }]; // metres; the patches lie at different angles so that no pattern repeats
export const roll = k => ALPHA / 2 / k ** 3 * Math.exp(-B / k / k); // variance of height for each unit of k
export const tall = .21 * U * U / G, steep = .003 + .00512 * WIND; // expected height of the larger waves, and mean square slope
const PEAK = Math.sqrt(B / 1.5); // where most of the height is
export const rate = k => Math.sqrt(G * k + 7.3e-5 * k ** 3); // how fast each wave swings: gravity, and surface tension for the small ones
// share of the waves of one length going each way, relative to the wind: long ones run with it, short ones nearly every way
const share = (k, a) => { const x = Math.min(1, Math.log(Math.max(1, k / PEAK)) / Math.log(40)), across = .85 - .7 * x, back = .04 + .4 * x; return (1 + across * Math.cos(2 * a)) / 2 / Math.PI * (Math.cos(a) > 0 ? 2 - back : back); };
// One patch: for every wave, its size and starting phase and those of the wave running the opposite way
export function raise({ side, from, to, turn }, seed) {
  const R = rng(seed), dk = 2 * Math.PI / side, c = new Float32Array(N * N * 2), o = new Float32Array(N * N * 4), lo = 2 * Math.PI / from, hi = 2 * Math.PI / to; let height = 0, slope = 0;
  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
    const x = (i < N / 2 ? i : i - N) * dk, z = (j < N / 2 ? j : j - N) * dk, k = Math.hypot(x, z), g = Math.sqrt(-2 * Math.log(1 - R())), f = 2 * Math.PI * R(); if (k < lo * .999 || k >= hi) continue;
    const a = Math.sqrt(roll(k) / k * share(k, Math.atan2(z, x) - WAY - turn) * dk * dk), n = (j * N + i) * 2; c[n] = a * g * Math.cos(f); c[n + 1] = a * g * Math.sin(f); const e = (c[n] ** 2 + c[n + 1] ** 2) / 2; height += e; slope += e * k * k;
  }
  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) { const n = (j * N + i), m = ((N - j) % N * N + (N - i) % N) * 2; o[n * 4] = c[n * 2] / 2; o[n * 4 + 1] = c[n * 2 + 1] / 2; o[n * 4 + 2] = c[m] / 2; o[n * 4 + 3] = -c[m + 1] / 2; }
  return { waves: o, height, slope };
}
const WAY = 1.05; // the wind blows towards the viewer and to the right
const START = HEAD + `uniform sampler2D uA,uB,uC; uniform float uT; uniform vec3 uSide; out vec4 o[3];
vec4 at(vec4 h,vec2 n,float side){ vec2 k=6.2831853*n/side; float q=length(k),w=sqrt(9.81*q+7.3e-5*q*q*q)*uT,c=cos(w),s=sin(w); vec2 H=vec2(h.x*c+h.y*s,h.y*c-h.x*s)+vec2(h.z*c-h.w*s,h.w*c+h.z*s); return vec4(H*(1.-k.x),k.y*vec2(-H.y,H.x)); }
void main(){ ivec2 p=ivec2(gl_FragCoord.xy); vec2 n=vec2(p)-${N}.*step(${N / 2}.,vec2(p)); o[0]=at(texelFetch(uA,p,0),n,uSide.x); o[1]=at(texelFetch(uB,p,0),n,uSide.y); o[2]=at(texelFetch(uC,p,0),n,uSide.z); }`;
const FOLD = HEAD + `uniform sampler2D uA,uB,uC; uniform float uSpan; uniform bool uDown; out vec4 o[3];
vec4 pair(vec4 a,vec4 b,vec2 w){ return a+vec4(b.x*w.x-b.y*w.y,b.x*w.y+b.y*w.x,b.z*w.x-b.w*w.y,b.z*w.y+b.w*w.x); }
void main(){ ivec2 p=ivec2(gl_FragCoord.xy); float i=float(uDown?p.y:p.x),e=floor(i/uSpan)*uSpan*.5+mod(i,uSpan*.5),a=6.2831853*i/uSpan; ivec2 q=uDown?ivec2(p.x,e):ivec2(e,p.y),r=q+(uDown?ivec2(0,${N / 2}):ivec2(${N / 2},0)); vec2 w=vec2(cos(a),sin(a));
 o[0]=pair(texelFetch(uA,q,0),texelFetch(uA,r,0),w); o[1]=pair(texelFetch(uB,q,0),texelFetch(uB,r,0),w); o[2]=pair(texelFetch(uC,q,0),texelFetch(uC,r,0),w); }`;
const DONE = HEAD + `uniform sampler2D uA,uB,uC; out vec4 o[3]; vec4 s(vec4 a){ return vec4(a.xyz,dot(a.yz,a.yz)); } void main(){ ivec2 p=ivec2(gl_FragCoord.xy); o[0]=s(texelFetch(uA,p,0)); o[1]=s(texelFetch(uB,p,0)); o[2]=s(texelFetch(uC,p,0)); }`; // height, slope each way, slope squared
// For a shader: height of the surface, and its slope over an area with the steepness that area averages away
export const SEA = `uniform sampler2D uSea0,uSea1,uSea2; const float REST=${(steep - ALPHA / 4 * (Math.log((2 * Math.PI / PATCH[2].to) ** 2 / B) - .5772)).toFixed(5)};
const mat2 R1=mat2(${rot(PATCH[1].turn)}),R2=mat2(${rot(PATCH[2].turn)});
float level(vec2 p,float width){ return textureLod(uSea0,p/${PATCH[0].side}.,max(log2(width/${(PATCH[0].side / N).toFixed(4)}),0.)).x+textureLod(uSea1,R1*p/${PATCH[1].side},max(log2(width/${(PATCH[1].side / N).toFixed(4)}),0.)).x; }
vec3 slope(vec2 p,vec2 a,vec2 b){ vec3 x=textureGrad(uSea0,p/${PATCH[0].side}.,a/${PATCH[0].side}.,b/${PATCH[0].side}.).yzw,y=textureGrad(uSea1,R1*p/${PATCH[1].side},R1*a/${PATCH[1].side},R1*b/${PATCH[1].side}).yzw,z=textureGrad(uSea2,R2*p/${PATCH[2].side},R2*a/${PATCH[2].side},R2*b/${PATCH[2].side}).yzw;
 return vec3(x.xy+y.xy*R1+z.xy*R2,REST+max(x.z-dot(x.xy,x.xy),0.)+max(y.z-dot(y.xy,y.xy),0.)+max(z.z-dot(z.xy,z.xy),0.)); }`;
function rot(a) { const c = Math.cos(a).toFixed(6), s = Math.sin(a).toFixed(6); return `${c},${s},-${s},${c}`.replace('--', ''); }

export class Sea {
  static async make(g, rest) { const first = []; for (const [i, p] of PATCH.entries()) { first.push(raise(p, 11 + i).waves); await rest(); } return new Sea(g, first); }
  constructor(g, first) {
    const { gl } = g, fine = gl.getExtension('EXT_texture_filter_anisotropic'); this.g = g; this.P = { start: g.prog(START, undefined, 'waves'), fold: g.prog(FOLD, undefined, 'sum of waves'), done: g.prog(DONE, undefined, 'sea') };
    this.first = first.map(data => g.tex({ w: N, h: N, fmt: 'RGBA32F', filter: 'NEAREST', data })); const three = f => g.target(N, N, [f, f, f], { filter: 'NEAREST' }); this.a = three('RGBA32F'); this.b = three('RGBA32F'); this.out = three('RGBA16F'); this.t = null;
    for (const t of this.out.tex) { gl.bindTexture(gl.TEXTURE_2D, t.t); gl.generateMipmap(gl.TEXTURE_2D); for (const [k, v] of [['MIN_FILTER', 'LINEAR_MIPMAP_LINEAR'], ['MAG_FILTER', 'LINEAR'], ['WRAP_S', 'REPEAT'], ['WRAP_T', 'REPEAT']]) gl.texParameteri(gl.TEXTURE_2D, gl['TEXTURE_' + k], gl[v]); if (fine) gl.texParameterf(gl.TEXTURE_2D, fine.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(16, gl.getParameter(fine.MAX_TEXTURE_MAX_ANISOTROPY_EXT))); }
  }
  // the surface at time t, in seconds
  at(t) {
    if (t === this.t) return; this.t = t; const { g, P } = this, { gl } = g, three = T => ({ uA: T[0], uB: T[1], uC: T[2] });
    g.pass(P.start, this.a, { ...three(this.first), uT: t, uSide: PATCH.map(p => p.side) });
    for (const uDown of [false, true]) for (let uSpan = 2; uSpan <= N; uSpan *= 2) { g.pass(P.fold, this.b, { ...three(this.a.tex), uSpan, uDown }); [this.a, this.b] = [this.b, this.a]; }
    g.pass(P.done, this.out, three(this.a.tex)); for (const x of this.out.tex) { gl.bindTexture(gl.TEXTURE_2D, x.t); gl.generateMipmap(gl.TEXTURE_2D); }
  }
  get use() { return { uSea0: this.out.tex[0], uSea1: this.out.tex[1], uSea2: this.out.tex[2] }; }
}
