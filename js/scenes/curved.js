// The inside of hyperbolic, flat and spherical space. Rays follow exact geodesics; each is folded back into one cell by the mirrors
// of a Coxeter group, so the pattern is endless and never loses precision.
import { HEAD, RAY } from '../glsl.js';
import { M, V, clamp } from '../gl.js';
const cosPi = n => Math.cos(Math.PI / n);
export function coxeter(p, q, r) { // mirrors of the [p,q,r] group around a cell centred at (0,0,0,1)
  const s1 = Math.sin(Math.PI / p), n0 = [1, 0, 0, 0], n1 = [-cosPi(p), s1, 0, 0], y = -cosPi(q) / s1, c = Math.sqrt(1 - y * y), n2 = [0, y, c, 0], z = -cosPi(r) / c, d2 = 1 - z * z, K = Math.abs(d2) < 1e-9 ? 0 : Math.sign(d2), w = K === 0 ? 0 : Math.sqrt(Math.abs(d2)), flat = .8;
  const n3 = [0, 0, z, K === 0 ? 0 : K > 0 ? w : -w], cov = [n0, n1, n2, n3].map(n => [n[0], n[1], n[2], K * n[3]]); if (K === 0) cov[3][3] = flat;
  const inr = K === 0 ? flat : K < 0 ? Math.atanh(w / -z) : Math.atan(w / -z);
  // vertex: the point on mirrors 1, 2 and 3
  const y1 = 1, x1 = s1 / cosPi(p), z1 = -y / c, t = -(cov[3][2] * z1) / cov[3][3], v = [x1, y1, z1, t], nn = K === 0 ? t : Math.sqrt(Math.abs(x1 * x1 + y1 * y1 + z1 * z1 + K * t * t));
  return { K, n: [n0, n1, n2, n3], cov, inr, g: cosPi(r), v: v.map(a => a / nn) };
}
const VOL = { '-1': 4.306208, 0: 8 * .8 ** 3, 1: 2 * Math.PI ** 2 / 120 };
const FS = HEAD + RAY + `
uniform mat4 uCam; uniform vec4 uN[4],uC[4],uV; uniform float uK,uG,uW,uInr,uHaze,uLampK; uniform vec3 uFog,uMetal; layout(location=0) out vec4 o; layout(location=1) out float od;
float ip(vec4 a,vec4 b){ return dot(a.xyz,b.xyz)+uK*a.w*b.w; }
float cs(float t){ return uK<-.5?cosh(t):uK>.5?cos(t):1.; } float sn(float t){ return uK<-.5?sinh(t):uK>.5?sin(t):t; } float asn(float x){ return uK<-.5?asinh(x):uK>.5?asin(clamp(x,-1.,1.)):x; }
void fold(inout vec4 p,inout vec4 v,inout vec4 w){ for(int k=0;k<14;k++){ bool c=false; for(int i=0;i<4;i++){ float d=dot(uC[i],p); if(d<0.){ p-=2.*d*uN[i]; v-=2.*dot(uC[i],v)*uN[i]; w-=2.*dot(uC[i],w)*uN[i]; c=true; } } if(!c) break; } }
void fold1(inout vec4 p){ vec4 a=vec4(0),b=vec4(0); fold(p,a,b); }
// distance to the nearest beam (a tube round the line shared by mirrors 2 and 3) and joint
vec2 perp(vec4 p,out vec4 u){ float a=dot(uC[2],p),b=dot(uC[3],p),q=1./(1.-uG*uG),x=(a+uG*b)*q,y=(b+uG*a)*q; u=x*uN[2]+y*uN[3]; return vec2(asn(sqrt(max(a*a+b*b+2.*uG*a*b,0.)*q)),0.); }
float toV(vec4 p){ if(uK==0.) return length(p.xyz-uV.xyz); vec4 d=p-uV; float s=sqrt(max(ip(d,d),0.)); return uK<0.?2.*asinh(s*.5):2.*asin(min(s*.5,1.)); }
float sdf(vec4 p){ vec4 u; float e=perp(p,u).x-uW,v=toV(p)-uW*2.05; float h=clamp(.5+.5*(v-e)/(uW*.7),0.,1.); return mix(v,e,h)-uW*.7*h*(1.-h); }
vec4 along(vec4 p,vec4 v,float t){ return cs(t)*p+sn(t)*v; }
vec3 env(vec3 d){ return mix(uFog*.55,uFog*1.1,smoothstep(-.8,.9,d.y)); }
void main(){ vec3 r=viewRay(gl_FragCoord.xy); vec4 p=uCam*vec4(0,0,0,1),v=uCam*vec4(r,0.),w=vec4(0); float t=0.,far=uK>.5?6.2:uK<-.5?7.6:26.,j=ign(gl_FragCoord.xy); fold(p,v,w); float px=uTan*2./uRes.y,cov=0.; bool hit=false; float glow=0.;
 for(int i=0;i<150;i++){ float d=sdf(p); float eps=max(.0006,px*.6*sn(min(t,uK>.5?1.57:t))); 
  if(d<eps){ hit=true; break; } d=min(d*.94,uInr*.9); vec4 q=along(p,v,d); v=uK==0.?v:-uK*sn(d)*p+cs(d)*v; p=q; fold(p,v,w); t+=d; if(t>far) break; }
 float hz=uHaze/uInr; vec3 c=uFog; float dep=1e6; float e0=exp(-t*hz);
 if(hit){ vec4 u; float de=perp(p,u).x-uW,dv=toV(p)-uW*2.05; float h=clamp(.5+.5*(dv-de)/(uW*.7),0.,1.); vec4 nv=uK==0.?vec4(p.xyz-uV.xyz,0.):p-uV; u.w=uK==0.?0.:u.w; if(uK!=0.){ u-=uK*ip(u,p)*p; nv-=uK*ip(nv,p)*p; } u/=max(sqrt(max(ip(u,u),1e-9)),1e-5); nv/=max(sqrt(max(ip(nv,nv),1e-9)),1e-5); vec4 n=mix(nv,u,h); n/=sqrt(max(ip(n,n),1e-9));
  float ao=1.; for(int i=1;i<=4;i++){ float s=uInr*.055*float(i*i); vec4 q=along(p,n,s); fold1(q); ao-=max(s-sdf(q),0.)*.34/(uInr*.2)/float(i); } ao=clamp(ao,.05,1.);
  vec3 col=vec3(0); vec4 V=-v; float nvw=max(ip(n,V),.02);
  // lamps: the centre of this cell and of the neighbours reached through mirror 3
  for(int i=0;i<3;i++){ vec4 L=vec4(0,0,0,1); if(i>0){ L-=2.*dot(uC[3],L)*uN[3]; } if(i>1){ L-=2.*dot(uC[2],L)*uN[2]; L-=2.*dot(uC[3],L)*uN[3]; }
   vec4 l; float dist; if(uK==0.){ l=vec4(L.xyz-p.xyz,0.); dist=length(l.xyz); l/=dist; } else { l=L-uK*ip(L,p)*p; float s=sqrt(max(ip(l,l),1e-9)); dist=asn(s); l/=max(s,1e-4); } float s=sn(dist)/uInr,I=uLampK/(s*s+.12)*(i==0?1.:.75); float nl=ip(n,l); vec4 H=l+V; H/=sqrt(max(ip(H,H),1e-9)); float nh=max(ip(n,H),0.),a2=.055,D=a2*a2/(PI*pow(nh*nh*(a2*a2-1.)+1.,2.)); a2=.30; D=a2*a2/(PI*pow(nh*nh*(a2*a2-1.)+1.,2.)); vec3 F=uMetal+(1.-uMetal)*pow(1.-max(ip(l,H),0.),5.); col+=I*vec3(1.,.86,.68)*(F*D*.55*max(nl,0.)/(nvw+.25)+uMetal*.06*max(nl*.7+.3,0.))*mix(1.,ao,.6); }
  float fr=pow(1.-nvw,5.); col+=env((uInr*n).xyz/max(length(n.xyz),1e-3))*(uMetal*.30+fr*.6)*ao*ao; c=mix(uFog,col,e0); }
 // lamp glow: distance of closest approach to the first lamp ahead
 if(!(c.x+c.y+c.z<1e4)) c=uFog; o=vec4(min(c,vec3(12.)),1.); float nz=dot(r,-uZ); float hd=min(t,far); od=(uK<-.5?tanh(hd):uK>.5?tan(min(hd,1.5)):hd)*nz; }`;
// camera is a 4x4 matrix: columns are right, up, back, position
const I4 = () => new Float64Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
const mul = (a, b) => { const o = new Float64Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; } return o; };
const inv = (m, K) => { const o = new Float64Array(16); if (K === 0) { for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) o[c * 4 + r] = m[r * 4 + c]; for (let r = 0; r < 3; r++) o[12 + r] = -(m[r * 4] * m[12] + m[r * 4 + 1] * m[13] + m[r * 4 + 2] * m[14]); o[15] = 1; return o; } const g = [1, 1, 1, K]; for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) o[c * 4 + r] = g[r] * m[r * 4 + c] * g[c]; return o; };
const move = (K, d, t) => { const m = I4(), c = K < 0 ? Math.cosh(t) : K > 0 ? Math.cos(t) : 1, s = K < 0 ? Math.sinh(t) : K > 0 ? Math.sin(t) : t; if (K === 0) { for (let i = 0; i < 3; i++) m[12 + i] = d[i] * t; return m; } for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) m[j * 4 + i] += (c - 1) * d[i] * d[j]; m[12 + i] = s * d[i]; m[i * 4 + 3] = -K * s * d[i]; } m[15] = c; return m; };
const rot = (ax, t) => { const m = I4(), c = Math.cos(t), s = Math.sin(t), [i, j] = ax === 0 ? [1, 2] : ax === 1 ? [2, 0] : [0, 1]; m[i * 4 + i] = c; m[j * 4 + j] = c; m[i * 4 + j] = s; m[j * 4 + i] = -s; return m; };
class Traveller {
  constructor() { this.vel = 0; this.push = 0; this.n = 0; this.look = [0, 0]; this.to = [0, 0]; this.fov = 74; }
  space(G) { this.G = G; this.pos = I4(); this.prev = null; this.dir = [0, 0, 1]; this.travel = 0; }
  set(c, jump) { this.to = [c.yaw || 0, c.pitch || 0]; this.fov = c.fov || 74; if (jump) this.look = [...this.to]; }
  drag(dx, dy) { this.to[0] += dx * 1.5; this.to[1] = clamp(this.to[1] + dy * 1.5, -1.5, 1.5); }
  zoom(k) { this.push += -Math.log(k) * 1.2; }
  step(dt) { const k = 1 - Math.exp(-dt * 9); for (const i of [0, 1]) this.look[i] += (this.to[i] - this.look[i]) * k; this.d = this.vel * dt * this.G.inr + this.push * k * this.G.inr; this.push *= 1 - k; }
  frame(w, h, shift, o, widen) {
    const { K, cov, n } = this.G; let P = mul(this.pos, move(K, this.dir, this.d || 0)); this.travel += Math.abs(this.d || 0);
    // through a face: carry the traveller back by reflection plus inversion, a symmetry of the whole pattern that keeps left and right
    const S = m => { const Q = mul(m, I4()); for (let c = 0; c < 4; c++) { const e = c * 4, dd = this.fn[0] * Q[e] + this.fn[1] * Q[e + 1] + this.fn[2] * Q[e + 2] + this.fn[3] * Q[e + 3]; for (let i = 0; i < 4; i++) Q[e + i] -= 2 * dd * this.fv[i]; for (let i = 0; i < 3; i++) Q[e + i] *= -1; } return Q; };
    if (!this.fn || this.key !== K) { this.key = K; this.fn = cov[3]; this.fv = n[3]; this.prev = null; }
    const at = this.fn[2] * P[14] + this.fn[3] * P[15]; if (at < 0) { P = S(P); this.dir = [this.dir[0], this.dir[1], this.dir[2]]; if (this.prev) this.prev = S(this.prev); }
    this.pos = P; const cam = mul(P, mul(rot(1, Math.PI + this.look[0]), rot(0, this.look[1]))), tan = Math.tan(this.fov * Math.PI / 360) * widen ** .5; this.n++;
    const hl = (i, b) => { let f = 1, r = 0; while (i) { f /= b; r += f * (i % b); i = Math.floor(i / b); } return r; }, proj = M.persp(tan, w / h, .01, 100, shift[0], shift[1]), L = this.prev ? mul(inv(this.prev, K), cam) : I4(); this.prev = cam;
    return { eye: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1], tan, dist: 1, shift, jit: [hl(this.n % 16 + 1, 2) - .5, hl(this.n % 16 + 1, 3) - .5], vp: proj, prevVP: M.mul(proj, new Float32Array(L)), frame: this.n, w, h, cam };
  }
}
let X; const SPACES = { h: [5, 3, 4], e: [4, 3, 4], s: [5, 3, 3] };
const reach = (K, R) => (K < 0 ? Math.PI * (Math.sinh(2 * R) - 2 * R) : K > 0 ? Math.PI * (2 * Math.min(R, Math.PI) - Math.sin(2 * Math.min(R, Math.PI))) : 4 / 3 * Math.PI * R ** 3) / VOL[K];
const big = n => n < 1e4 ? Math.round(n).toLocaleString('en-US') : n < 1e6 ? Math.round(n / 1e3) + ' thousand' : n < 1e9 ? (n / 1e6).toPrecision(3) + ' million' : n < 1e12 ? (n / 1e9).toPrecision(3) + ' billion' : (n / 1e12).toPrecision(3) + ' trillion';
export default {
  id: 'curved-space', name: 'Curved space', field: 'Mathematics', mag: null, unit: 1, title: 'A room where the corners are square', loading: 'Building the mirrors', bg: '#dfe6e3', pale: true, accent: '#c2451d', cost: 1, camera: new Traveller(),
  p: { space: 'h', speed: .22, haze: .21, beam: .05, reach: 4 }, look: { tone: 0, exposure: 1.0, bloom: .05, vignette: .22, sharp: .25, blend: .1, grain: .004 },
  plates: [
    { title: 'Space with too much room', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 'h', speed: .22, haze: .21 }, controls: ['space', 'speed', 'reach'],
      text: `<p>These rooms are regular dodecahedra: twelve pentagons each. In ordinary space their walls meet at 116.6 degrees, and you can never pack them without gaps.</p><p>Here they meet at exactly 90 degrees, four round every beam, eight at every joint. Nothing is squashed. Every beam is perfectly straight and every room is identical. It is space itself that is different: it has more room in it than ours.</p><p>This is hyperbolic space, and you are seeing what light would show you inside it.</p>` },
    { title: 'Flat space, for comparison', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 'e', speed: .22, haze: .11 }, controls: ['space', 'speed', 'reach'],
      text: `<p>This is the space you know, packed with cubes. Parallel beams stay the same distance apart for ever, and seem to meet at a point far away.</p><p>Go twice as far and you can reach eight times as many rooms. Keep that number in mind for the next view.</p>` },
    { title: 'Space that closes up', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 's', speed: .3, haze: .035 }, controls: ['space', 'speed', 'reach'],
      text: `<p>Curve space the other way and it runs out. Here 120 dodecahedra, three round every beam, fill the entire universe. There is no wall and no outside.</p><p>Things shrink with distance only up to a quarter of the way round. Past that they look <i>larger</i> again, because light rays that spread apart are drawn back together. Fly straight for long enough and you return to where you began, from behind.</p>` },
    { title: 'How fast room grows', cam: { yaw: .5, pitch: -.35, fov: 92 }, p: { space: 'h', speed: .1, haze: .15, reach: 8 }, controls: ['reach', 'space', 'speed'],
      text: `<p>In hyperbolic space the number of rooms you can reach does not grow by powers of the distance. It grows exponentially, by about 7.4 times for each further unit of distance.</p><p>Get lost here and you will not find your way back by wandering. It is also why maps of networks, family trees and the web are often drawn in this space: branching things fit in it naturally.</p>` },
  ],
  controls: [
    { id: 'space', label: 'Curvature', options: [['h', 'Hyperbolic'], ['e', 'Flat'], ['s', 'Closed']] },
    { id: 'speed', label: 'Drift', min: 0, max: 1.2, step: .01, fmt: v => v < .01 ? 'still' : v < .15 ? 'slow' : v < .5 ? 'walking' : 'fast' },
    { id: 'reach', label: 'Walk this far in any direction', min: .5, max: 14, step: .1, fmt: v => v.toFixed(1) },
  ],
  clock: 'No metres here. Lengths are in units of the curvature',
  facts: p => { const G = X.G[p.space]; return [['Rooms within that walk', p.space === 's' && p.reach >= Math.PI ? 'all 120' : big(reach(G.K, p.reach))], ['Angle between walls', { h: '90°, four round a beam', e: '90°, four round a beam', s: '120°, three round a beam' }[p.space]], ['Rooms at each joint', { h: '8', e: '8', s: '4' }[p.space]]]; },
  metresPerPixel: () => NaN,
  real: `<p><b>Exact:</b> the geometry. Each pixel follows a straight line (a geodesic) in a space of constant curvature until it meets a beam. The pattern is generated by four mirrors and goes on for ever, or closes after 120 rooms.</p><p><b>Chosen:</b> the brass, the lamps at the centre of each room, and the mist. The mist is needed: without it, hyperbolic space would fill your view with infinitely many beams.</p><p><b>Is our universe like this?</b> Measured on the largest scales, real space is flat to within about 0.2 percent. If it curves, it does so over distances far larger than we can see.</p>`,
  async init({ g, S }, on) { X = { G: Object.fromEntries(Object.entries(SPACES).map(([k, v]) => [k, coxeter(...v)])), P: g.prog(FS, undefined, 'curved space') }; this.camera.space(X.G[S.p.space]); X.cur = S.p.space; on(1); },
  frame(f, p, api) {
    const c = this.camera; if (X.cur !== p.space) { X.cur = p.space; c.space(X.G[p.space]); api.post.reset = true; } c.vel = api.S.paused ? 0 : p.speed; const G = X.G[p.space], pack = a => new Float32Array(a.flat());
    api.g.pass(X.P, api.post.hdr, { uCam: new Float32Array(f.cam), uN: pack(G.n), uC: pack(G.cov), uV: G.v, uK: G.K, uG: G.g, uW: p.beam * G.inr, uInr: G.inr, uHaze: p.haze, uLampK: .85, uFog: [.74, .81, .785], uMetal: [.80, .50, .27],
      uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
};
