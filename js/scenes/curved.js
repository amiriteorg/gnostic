// The inside of hyperbolic, flat and spherical space. Rays follow exact geodesics; each is folded back into one cell by the mirrors
// of a Coxeter group, so the pattern is endless and never loses precision.
import { HEAD, RAY, NOISE } from '../glsl.js';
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
// The metal, in units of the thickness of a beam: ball at each joint, sleeve on each beam end and how far it reaches
const BALL = 2.15, SLEEVE = 1.32, SLEEVED = 5.2, BULB = .055, LAMPS = 12;
const sn = (K, t) => K < 0 ? Math.sinh(t) : K > 0 ? Math.sin(t) : t, cs = (K, t) => K < 0 ? Math.cosh(t) : K > 0 ? Math.cos(t) : 1, tn = (K, t) => sn(K, t) / cs(K, t);
// The lamps nearest to a beam: reflect the one of this room in the mirrors, over and over, and sort what comes out
export function lamps(G, most) {
  const { K, n, cov, v } = G, ip = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + K * a[3] * b[3], far = (a, b) => K === 0 ? Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) : K < 0 ? Math.acosh(Math.max(1, -ip(a, b))) : Math.acos(clamp(ip(a, b), -1, 1));
  const turn = (p, i) => { const d = cov[i].reduce((s, c, k) => s + c * p[k], 0); return p.map((x, k) => x - 2 * d * n[i][k]); }, all = [[0, 0, 0, 1]];
  for (let i = 0; i < all.length && all.length < 400; i++) for (let m = 0; m < 4; m++) { const q = turn(all[i], m); if (all.every(p => far(p, q) > 1e-3)) all.push(q); }
  const w = turn(v, 0), mid = v.map((x, k) => x + w[k]), l = K === 0 ? 2 : Math.sqrt(Math.abs(ip(mid, mid))), at = v.map((x, k) => x + mid[k] / l), s = K === 0 ? 2 : Math.sqrt(Math.abs(ip(at, at))), here = at.map(x => x / s); // halfway between a joint and the middle of its beam
  return all.map(p => [far(p, here), p]).sort((a, b) => a[0] - b[0]).slice(0, most);
}
// Light that mist scatters toward you out of a lamp's glow, along a straight line that passes the lamp at distance b, from s0 to s1 past the nearest point.
// A lamp's light thins out as 1 / sn², the area it has spread over, and that sum has the same closed form in all three spaces.
export const halo = (K, b, s0, s1) => (Math.atan(tn(K, s1) / sn(K, b)) - Math.atan(tn(K, s0) / sn(K, b))) / sn(K, b);
const FS = HEAD + RAY + NOISE + `#define LAMPS ${LAMPS}
uniform mat4 uCam; uniform vec4 uN[4],uC[4],uV; uniform vec4 uLamp[LAMPS]; uniform float uK,uG,uInr,uHaze,uLight,uRest,uBeyond; uniform vec2 uTube,uBall,uSleeve,uEnd,uBulb; layout(location=0) out vec4 o; layout(location=1) out float od;
const vec3 WARM=vec3(1.,.80,.56),THIN=vec3(.72,1.,1.36),BRASS=vec3(.91,.66,.34),STEEL=vec3(.43,.44,.46); const vec4 O=vec4(0,0,0,1);
float ip(vec4 a,vec4 b){ return dot(a.xyz,b.xyz)+uK*a.w*b.w; }
float atn(float u){ return uK<-.5?atanh(min(u,.9999999)):uK>.5?atan(u):u; } float asn(float x){ return uK<-.5?asinh(x):uK>.5?asin(clamp(x,-1.,1.)):x; } float sn(float t){ return uK<-.5?sinh(t):uK>.5?sin(t):t; }
void fold(inout vec4 p,inout vec4 v,inout vec4 w){ for(int k=0;k<14;k++){ bool c=false; for(int i=0;i<4;i++){ float d=dot(uC[i],p); if(d<0.){ p-=2.*d*uN[i]; v-=2.*dot(uC[i],v)*uN[i]; w-=2.*dot(uC[i],w)*uN[i]; c=true; } } if(!c) break; } }
// rounding errors grow along a line as neighbouring lines drift apart; this puts the point back into the space and the direction along it
void exact(inout vec4 p,inout vec4 v){ if(uK!=0.){ p/=sqrt(abs(ip(p,p))); v-=uK*ip(v,p)*p; } v/=sqrt(max(ip(v,v),1e-9)); }
float inside(float e){ return uK<-.5?min(e,.9999):e; }
// Along a straight line p+u v (u is the tangent of the distance) both the tube round a beam and the ball round a joint are quadratics in u.
bool cut(float a,float b,float c,out vec2 r){ a=max(a,1e-6); float D=b*b-a*c; if(D<0.) return false; D=sqrt(D); r=vec2(-b-D,-b+D)/a; return r.y>0.; }
bool ball(vec4 p,vec4 v,float R,out vec2 r){ if(uK==0.){ vec3 d=p.xyz-uV.xyz; return cut(1.,dot(d,v.xyz),dot(d,d)-R,r); } float A=ip(p,uV),B=ip(v,uV); return cut(-uK*(B*B-uK*R),-uK*A*B,-uK*(A*A-R),r); }
// the first metal before u=e: 1 beam, 2 ball, 3 sleeve, 4 the end of a sleeve
int meet(vec4 p,vec4 v,float e,out float u){
 float a=dot(uC[2],p),b=dot(uC[3],p),c=dot(uC[2],v),d=dot(uC[3],v),q=1./(1.-uG*uG),pp=(a*a+b*b+2.*uG*a*b)*q,pv=(a*c+b*d+uG*(a*d+b*c))*q,vv=(c*c+d*d+2.*uG*c*d)*q; vec2 r,s; int k=0; u=e;
 if(cut(vv-uK*uTube.x,pv,pp-uTube.x,r)&&r.x>-1e-4&&r.x<=u){ u=r.x; k=1; }
 if(ball(p,v,uEnd.x,s)&&s.x<=u){ if(cut(vv-uK*uSleeve.x,pv,pp-uSleeve.x,r)){ float i=max(r.x,s.x); if(i>-1e-4&&i<=min(u,min(r.y,s.y))){ u=i; k=r.x>s.x?3:4; } } if(ball(p,v,uBall.x,s)&&s.x>-1e-4&&s.x<=u){ u=s.x; k=2; } }
 u=max(u,0.); return k; }
vec4 normal(vec4 p,int k){ vec4 n; if(k==2||k==4) n=uK==0.?vec4(p.xyz-uV.xyz,0):p-uV; else { float a=dot(uC[2],p),b=dot(uC[3],p); n=(a+uG*b)*uN[2]+(b+uG*a)*uN[3]; if(uK==0.) n.w=0.; } if(uK!=0.) n-=uK*ip(n,p)*p; return n/sqrt(max(ip(n,n),1e-12)); }
// where the lamp of this room stands to the line: x how far past the nearest point (as a tangent), y the least distance squared
vec2 past(vec4 p,vec4 v){ float d=dot(p.xyz,v.xyz); return uK==0.?vec2(d,dot(p.xyz,p.xyz)-d*d):vec2(d/(p.w*p.w),dot(p.xyz,p.xyz)-v.w*v.w); }
// Follows a straight line from room to room. Each of the small cells between mirrors is crossed in one exact step. Returns the light picked up on the way; k is what it ends on.
vec3 walk(inout vec4 p,inout vec4 v,int most,float far,float px,inout float t,inout float left,out int k){
 vec3 c=vec3(0); float hz=uHaze/uInr,t0=t; vec2 in_=past(p,v); k=0;
 for(int i=0;i<most;i++){
  float e=1e9,u; int m=0; for(int j=0;j<4;j++){ float b=dot(uC[j],v); if(b<0.){ float w=max(dot(uC[j],p),0.)/-b; if(w<e){ e=w; m=j; } } }
  e=inside(e); k=meet(p,v,e,u); float z=inversesqrt(1.+uK*u*u); vec4 q=z*(p+u*v); v=z*(v-uK*u*p); p=q; t+=atn(u);
  if(k>0||m==3||t>far){ // the end of the stretch through this room: its lamp, the halo round it, and light already scattered many times
   float x=past(p,v).x,b=sqrt(max(in_.y,1e-8)),near=clamp(t0-atn(clamp(in_.x,-.999999,1e6)),t0,t),f=max(b,uBulb.y*.8); vec3 T=exp(-hz*THIN*near);
   c+=left*T*WARM*THIN*hz*uLight*(atan(x/f)-atan(in_.x/f))/f*.0795775;
   c+=left*vec3(.0032,.0036,.0042)*(exp(-hz*t0)-exp(-hz*t));
   if(px>0.&&in_.x<0.&&x>0.){ float w=px*sn(uK>.5?min(near,PI-.05):near)+1e-5,R=max(uBulb.y,w*.6),a=clamp((R-b)/w+.5,0.,1.)*uBulb.y*uBulb.y/(R*R),h=b/uBulb.y;
    c+=left*T*a*WARM*uLight/(PI*uBulb.y*uBulb.y)*(.62+.38*sqrt(max(1.-h*h,0.))); left*=1.-a; if(left<.02){ t=near; k=9; return c; } }
   if(k>0||t>far) return c; }
  p-=2.*dot(uC[m],p)*uN[m]; v-=2.*dot(uC[m],v)*uN[m]; if(m==3){ exact(p,v); in_=past(p,v); t0=t; } }
 return c; }
// a lamp at L lights metal at p
vec3 shine(vec4 L,vec4 p,vec4 n,vec4 V,vec3 F0,float rough){ vec4 l; float s; if(uK==0.){ l=vec4(L.xyz-p.xyz,0); s=length(l.xyz); } else { l=L-uK*ip(L,p)*p; s=sqrt(max(ip(l,l),1e-9)); } l/=max(s,1e-4); float nl=ip(n,l); if(nl<=0.) return vec3(0);
 vec4 H=l+V; H/=sqrt(max(ip(H,H),1e-9)); float nh=max(ip(n,H),0.),nv=max(ip(n,V),.03),a=rough*rough+.25*uBulb.x/max(asn(s),.01),D=a*a/(PI*pow(nh*nh*(a*a-1.)+1.,2.)),g=.5/(nl*sqrt(nv*nv*(1.-a*a)+a*a)+nv*sqrt(nl*nl*(1.-a*a)+a*a)); vec3 F=F0+(1.-F0)*pow(1.-max(ip(l,H),0.),5.);
 return WARM*uLight/(s*s)*nl*(F*D*g+F0*.05); }
vec3 metal(int k){ return k==1?STEEL:BRASS; }
vec3 lit(vec4 p,vec4 n,vec4 V,vec3 F0,float rough){ vec3 c=vec3(0); for(int i=0;i<LAMPS;i++) c+=shine(uLamp[i],p,n,V,F0,rough); return c; }
void main(){ vec3 r=viewRay(gl_FragCoord.xy); vec4 p=uCam*O,v=uCam*vec4(r,0.),w=vec4(0); fold(p,v,w); exact(p,v); float px=uTan*2./uRes.y,far=uK>.5?6.2:uK<-.5?8.:30.,t=0.,left=1.,hz=uHaze/uInr; int k; vec3 c=walk(p,v,uK>.5?150:120,far,px,t,left,k); float dep=min(t,far); if(k==0) c+=left*exp(-hz*THIN*t)*WARM*uBeyond; // everything further than the line was followed
 if(k>0&&k<9){ vec4 n=normal(p,k); vec3 F0=metal(k),T=left*exp(-hz*THIN*t); float worn=vn(p.xyz/uInr*7.)*.65+vn(p.xyz/uInr*23.)*.35,rough=.2+.1*worn,ao=1.; F0*=.93+.1*worn;
  { float s=uK==0.?length(p.xyz-uV.xyz):sqrt(max(ip(p-uV,p-uV),0.)); ao=k==1?mix(.45,1.,smoothstep(uEnd.y,uEnd.y*1.3,s)):k==3?mix(.6,1.,smoothstep(uBall.y,uBall.y*1.5,s)):.85; }
  float up=1.-max(-ip(v,n),0.); c+=T*ao*(lit(p,n,-v,F0,rough)+(F0+(1.-F0)*pow(up,5.)*.5)*WARM*uRest); }

 if(!(c.x+c.y+c.z<1e5)) c=vec3(0); o=vec4(min(c,vec3(60.)),1.); float nz=dot(r,-uZ); od=(uK<-.5?tanh(dep):uK>.5?tan(min(dep,1.5)):dep)*nz; }`;
// camera is a 4x4 matrix: columns are right, up, back, position
const I4 = () => new Float64Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
const mul = (a, b) => { const o = new Float64Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; } return o; };
const inv = (m, K) => { const o = new Float64Array(16); if (K === 0) { for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) o[c * 4 + r] = m[r * 4 + c]; for (let r = 0; r < 3; r++) o[12 + r] = -(m[r * 4] * m[12] + m[r * 4 + 1] * m[13] + m[r * 4 + 2] * m[14]); o[15] = 1; return o; } const g = [1, 1, 1, K]; for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) o[c * 4 + r] = g[r] * m[r * 4 + c] * g[c]; return o; };
const move = (K, d, t) => { const m = I4(), c = K < 0 ? Math.cosh(t) : K > 0 ? Math.cos(t) : 1, s = K < 0 ? Math.sinh(t) : K > 0 ? Math.sin(t) : t; if (K === 0) { for (let i = 0; i < 3; i++) m[12 + i] = d[i] * t; return m; } for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) m[j * 4 + i] += (c - 1) * d[i] * d[j]; m[12 + i] = s * d[i]; m[i * 4 + 3] = -K * s * d[i]; } m[15] = c; return m; };
const rot = (ax, t) => { const m = I4(), c = Math.cos(t), s = Math.sin(t), [i, j] = ax === 0 ? [1, 2] : ax === 1 ? [2, 0] : [0, 1]; m[i * 4 + i] = c; m[j * 4 + j] = c; m[i * 4 + j] = s; m[j * 4 + i] = -s; return m; };
const UNDER = .3; // you travel a little below the line of lamps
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
    this.pos = P; const cam = mul(mul(P, move(K, [0, -1, 0], UNDER * this.G.inr)), mul(rot(1, Math.PI + this.look[0]), rot(0, this.look[1]))), tan = Math.tan(this.fov * Math.PI / 360) * widen ** .5; this.n++;
    const hl = (i, b) => { let f = 1, r = 0; while (i) { f /= b; r += f * (i % b); i = Math.floor(i / b); } return r; }, proj = M.persp(tan, w / h, .01, 100, shift[0], shift[1]), L = this.prev ? mul(inv(this.prev, K), cam) : I4(); this.prev = cam;
    return { eye: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1], tan, dist: 1, shift, jit: [hl(this.n % 32 + 1, 2) - .5, hl(this.n % 32 + 1, 3) - .5], vp: proj, prevVP: M.mul(proj, new Float32Array(L)), frame: this.n, w, h, cam };
  }
}
// Every lamp has the same strength. Each shell of rooms further out sends as much light as the one before, in all three spaces, because the number of
// lamps grows just as fast as their light thins out. What ends the sum is the beams, the mist and, in
// closed space, the end of the rooms. uRest is the light of all the rooms past the nearest twelve, taken at a quarter so that shapes stay easy to read.
const light = (G, p) => { const uLight = .9 * sn(G.K, G.inr) ** 2, W = .042 * G.inr, [edges, long] = { '-1': [7.5, 1.0613], 0: [3, 1.6], 1: [10, .2709] }[G.K], block = p.haze / G.inr + edges * long * 2 * W * Math.PI / 4 / VOL[G.K], near = Math.cbrt(LAMPS * VOL[G.K] * 3 / 4 / Math.PI); const all = uLight / VOL[G.K] / block; return { uLight, uBeyond: G.K > 0 ? 0 : all, uRest: .25 * all * (Math.exp(-block * near) - (G.K > 0 ? Math.exp(-block * Math.PI) : 0)) }; };
let X; const SPACES = { h: [5, 3, 4], e: [4, 3, 4], s: [5, 3, 3] };
const reach = (K, R) => (K < 0 ? Math.PI * (Math.sinh(2 * R) - 2 * R) : K > 0 ? Math.PI * (2 * Math.min(R, Math.PI) - Math.sin(2 * Math.min(R, Math.PI))) : 4 / 3 * Math.PI * R ** 3) / VOL[K];
const big = n => n < 1e4 ? Math.round(n).toLocaleString('en-US') : n < 1e6 ? Math.round(n / 1e3) + ' thousand' : n < 1e9 ? (n / 1e6).toPrecision(3) + ' million' : n < 1e12 ? (n / 1e9).toPrecision(3) + ' billion' : (n / 1e12).toPrecision(3) + ' trillion';
export default {
  id: 'curved-space', name: 'Curved space', field: 'Mathematics', mag: null, unit: 1, title: 'A room where the corners are square', loading: 'Building the mirrors', bg: '#0c0a08', accent: '#f0a14e', camera: new Traveller(),
  p: { space: 'h', speed: .22, haze: .16, reach: 4 }, look: { tone: 1, exposure: 1.05, bloom: .11, spread: .68, vignette: .25, sharp: .2, blend: .1, grain: .006 },
  plates: [
    { title: 'Space with too much room', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 'h', speed: .22, haze: .16 }, controls: ['space', 'speed', 'reach'] },
    { title: 'Flat space, for comparison', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 'e', speed: .22, haze: .085 }, controls: ['space', 'speed', 'reach'] },
    { title: 'Space that closes up', cam: { yaw: -.42, pitch: .2, fov: 74 }, p: { space: 's', speed: .3, haze: .03 }, controls: ['space', 'speed', 'reach'] },
    { title: 'How fast room grows', cam: { yaw: .5, pitch: -.35, fov: 92 }, p: { space: 'h', speed: .1, haze: .15, reach: 6 }, controls: ['reach', 'space', 'speed'] },
  ],
  controls: [
    { id: 'space', label: 'Curvature', options: [['h', 'Hyperbolic'], ['e', 'Flat'], ['s', 'Closed']] },
    { id: 'speed', label: 'Drift', min: 0, max: 1.2, step: .01, fmt: v => v < .01 ? 'still' : v < .15 ? 'slow' : v < .5 ? 'walking' : 'fast' },
    { id: 'reach', label: 'Walk this far in any direction', min: .5, max: 14, step: .1, fmt: v => v.toFixed(1) },
  ],
  clock: 'No metres here. Lengths are in units of the curvature',
  facts: p => { const G = X.G[p.space]; return [['Rooms within that walk', p.space === 's' && p.reach >= Math.PI ? 'all 120' : big(reach(G.K, p.reach))], ['Angle between walls', { h: '90°, four round a beam', e: '90°, four round a beam', s: '120°, three round a beam' }[p.space]], ['Rooms at each joint', { h: '8', e: '8', s: '4' }[p.space]]]; },
  metresPerPixel: () => NaN,
  real: `<p><b>Exact:</b> the geometry. Each pixel follows a straight line (a geodesic) in a space of constant curvature until it meets metal or a lamp. The pattern is generated by four mirrors and goes on for ever, or closes after 120 rooms.</p><p><b>Also exact:</b> how light spreads. A lamp’s light thins out as the area it has reached, which grows faster in hyperbolic space than at home, and the glow in the mist is summed along the whole line of sight.</p><p><b>Chosen:</b> the steel, the brass, the mist, and a lamp floating in the middle of every room. You travel a little below the lamps. The twelve nearest light each piece of metal in full, though without shadows; all the others together count as an even, dimmed glow. Without the mist, the far rooms would crowd into one bright wall.</p><p><b>Is our universe like this?</b> Measured on the largest scales, real space is flat to within about 0.2 percent. If it curves, it does so over distances far larger than we can see.</p>`,
  hint: 'Drag to look around, scroll to move forward or back.',
  async init({ g, start }, on) { const { p } = start(this); X = { G: Object.fromEntries(Object.entries(SPACES).map(([k, v]) => { const G = coxeter(...v), W = .042 * G.inr, tube = r => [sn(G.K, r) ** 2, r], ball = r => [G.K ? cs(G.K, r) ** 2 : r * r, r], b = BULB * G.inr; return [k, { ...G, metal: { uTube: tube(W), uSleeve: tube(W * SLEEVE), uBall: ball(W * BALL), uEnd: ball(W * SLEEVED), uBulb: [b, sn(G.K, b)], uLamp: new Float32Array(lamps(G, LAMPS).flatMap(l => l[1])) } }]; })), P: g.prog(FS, undefined, 'curved space') }; this.camera.space(X.G[p.space]); X.cur = p.space; on(1); },
  frame(f, p, api) {
    const c = this.camera; if (X.cur !== p.space) { X.cur = p.space; c.space(X.G[p.space]); api.post.reset = true; } c.vel = api.S.paused ? 0 : p.speed; const G = X.G[p.space], pack = a => new Float32Array(a.flat());
    api.g.pass(X.P, api.post.hdr, { uCam: new Float32Array(f.cam), uN: pack(G.n), uC: pack(G.cov), uV: G.v, uK: G.K, uG: G.g, ...G.metal, uInr: G.inr, uHaze: p.haze, ...light(G, p),
      uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
};
