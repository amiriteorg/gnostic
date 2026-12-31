// Sunlight through a true-size atmosphere: Rayleigh + aerosol scattering, ozone absorption, multiple scattering, at eight wavelengths.
import { HEAD, RAY, NOISE } from '../glsl.js';
import { image, clamp, V, M } from '../gl.js';
import { Sea, SEA } from '../sea.js';
export const LAM = [412, 446, 481, 515, 550, 584, 619, 670], SUN = [1.73, 1.95, 2.05, 1.84, 1.87, 1.83, 1.70, 1.52]; // nm, W/m2/nm above the air
export const rayleigh = l => { const u = l / 1000, x = u < .55 ? .389 * u + .09426 / u - .3228 : .04; return 4.02e-28 / u ** (4 + x) * 2.546899e19 * 1e5; }; // 1/km at sea level
const O3 = [.02, .15, .70, 1.55, 3.4, 4.8, 3.9, 1.7].map(s => s * 1e-21 * 5.38e17), MIE = LAM.map(l => .0040 * (550 / l) ** .8);
const gs = (x, m, a, b) => Math.exp(-.5 * ((x - m) / (x < m ? a : b)) ** 2), CMF = LAM.map(l => [1.056 * gs(l, 599.8, 37.9, 31) + .362 * gs(l, 442, 16, 26.7) - .065 * gs(l, 501.1, 20.4, 26.2), .821 * gs(l, 568.8, 46.9, 40.5) + .286 * gs(l, 530.9, 16.3, 31.1), 1.217 * gs(l, 437, 11.8, 36) + .681 * gs(l, 459, 26, 13.8)]);
export const TO_RGB = (() => { const W = LAM.map((l, i) => { const [x, y, z] = CMF[i].map(v => v * SUN[i]); return [3.2404542 * x - 1.5371385 * y - .4985314 * z, -.969266 * x + 1.8760108 * y + .041556 * z, .0556434 * x - .2040259 * y + 1.0572252 * z]; }), s = [0, 1, 2].map(k => W.reduce((a, w) => a + w[k], 0)); return W.map(w => w.map((v, k) => v / s[k])); })(); // sunlight in space is white, luminance 1
const Rg = 6371, Rt = 6471;
const COMMON = HEAD + `
#define S mat2x4
const float Rg=${Rg}.,Rt=${Rt}.; uniform S uRay,uMie,uOz; uniform vec3 uTurb; // air, aerosol, ozone multipliers
S ex(S a){ return S(exp(a[0]),exp(a[1])); } S cm(S a,S b){ return matrixCompMult(a,b); }
vec3 prof(float h){ return vec3(exp(-h/8.44),exp(-h/1.2),max(0.,1.-abs(h-25.)/15.))*uTurb; }
S ext(vec3 d){ return uRay*d.x+uMie*(d.y*1.11)+uOz*d.z; }
float top(float r,float mu){ return max(0.,-r*mu+sqrt(max(r*r*(mu*mu-1.)+Rt*Rt,0.))); }
const float HH=sqrt(Rt*Rt-Rg*Rg);
vec2 tuv(float h,float mu){ float r=Rg+h,rho=sqrt(max(h*(2.*Rg+h),0.)),d=top(r,mu),a=Rt-r,b=rho+HH; return vec2((d-a)/(b-a),rho/HH); }`;
const LOOK = `uniform sampler2D uT0,uT1,uM0,uM1;
S trans(float h,float mu){ vec2 u=tuv(clamp(h,0.,99.9),mu); u=u*vec2(255./256.,63./64.)+vec2(.5/256.,.5/64.); return S(texture(uT0,u),texture(uT1,u)); }
float lit(float h,float mu){ float r=Rg+h,c=-sqrt(max(h*(2.*Rg+h),0.))/r; return smoothstep(-.0047,.0047,mu-c); }
S multi(float h,float mu){ vec2 u=vec2(mu*.5+.5,h/100.)*31./32.+.5/32.; return S(texture(uM0,u),texture(uM1,u)); }`;
const TR = COMMON + `layout(location=0) out vec4 a; layout(location=1) out vec4 b; void main(){ vec2 u=(gl_FragCoord.xy-.5)/vec2(255.,63.); float rho=u.y*HH,r=sqrt(rho*rho+Rg*Rg),dn=Rt-r,dx=rho+HH,d=dn+u.x*(dx-dn),mu=d==0.?1.:clamp((HH*HH-rho*rho-d*d)/(2.*r*d),-1.,1.); S o=S(0); const int N=80; for(int i=0;i<N;i++){ float t=(float(i)+.5)/float(N)*d,h=sqrt(r*r+t*t+2.*r*mu*t)-Rg; o+=ext(prof(max(h,0.)))*(d/float(N)); } o=ex(-1.*o); a=o[0]; b=o[1]; }`;
const MS = COMMON + LOOK.replace(',uM0,uM1', '').replace(/S multi.*\n?.*$/m, '') + `layout(location=0) out vec4 a; layout(location=1) out vec4 b;
void main(){ vec2 u=(gl_FragCoord.xy-.5)/31.; float mus=u.x*2.-1.,h0=max(u.y*100.,.01),r=Rg+h0; vec3 sun=vec3(sqrt(1.-mus*mus),mus,0.); S L=S(0),F=S(0); const int ND=8,N=24;
 for(int i=0;i<ND;i++)for(int j=0;j<ND;j++){ float ct=1.-2.*(float(i)+.5)/float(ND),ph=6.2831853*(float(j)+.5)/float(ND),st=sqrt(1.-ct*ct); vec3 d=vec3(st*cos(ph),ct,st*sin(ph)); float disc=r*r*ct*ct-h0*(2.*Rg+h0); bool gr=ct<0.&&disc>0.; float tm=gr?h0*(2.*Rg+h0)/(-r*ct+sqrt(disc)):top(r,ct); S T=S(vec4(1),vec4(1));
  for(int k=0;k<N;k++){ float dt=tm/float(N),t=(float(k)+.4)*dt; vec3 p=vec3(0,r,0)+d*t; float rr=length(p),h=max(rr-Rg,0.),ms=dot(p,sun)/rr; vec3 q=prof(h); S sc=uRay*q.x+uMie*q.y,e=ext(q),st2=ex(-dt*e); S w=cm(T,S(sc[0]*(1.-st2[0])/max(e[0],1e-9),sc[1]*(1.-st2[1])/max(e[1],1e-9))); L+=cm(w,trans(h,ms))*lit(h,ms)*(1./(4.*PI)); F+=w; T=cm(T,st2); }
  if(gr){ vec3 p=vec3(0,r,0)+d*tm; float ms=dot(p,sun)/Rg; L+=cm(T,trans(0.,ms))*(max(ms,0.)*.08/PI); } }
 float k=1./float(ND*ND); L*=k; F*=k; F=S(min(F[0],.95),min(F[1],.95)); a=L[0]/(1.-F[0]); b=L[1]/(1.-F[1]); }`;
const AIR = `uniform vec3 uSun;
float pr(float c){ return 3./(16.*PI)*(1.+c*c); } float pm(float c){ const float g=.8; return 3./(8.*PI)*(1.-g*g)*(1.+c*c)/((2.+g*g)*pow(max(1.+g*g-2.*g*c,1e-4),1.5)); }
struct Hit{ float t; bool ground; };
Hit ground(float h,float mu){ float r=Rg+h,q=h*(2.*Rg+h),D=r*r*mu*mu-q; if(mu<0.&&D>0.) return Hit(q/(-r*mu+sqrt(D)),true); return Hit(1e9,false); }
// in-scattered light along a ray; second result is the part beyond distance tc
void air(float h0,vec3 rd,float tmax,int N,float j,float tc,out S near,out S far,out S T){ near=S(0); far=S(0); T=S(vec4(1),vec4(1)); float r=Rg+h0,mu=rd.y,t0=0.,t1; if(h0>100.){ float D=r*r*(mu*mu-1.)+Rt*Rt; if(D<=0.||mu>0.) return; t0=-r*mu-sqrt(D); t1=-r*mu+sqrt(D); } else t1=top(r,mu); t1=min(t1,tmax); if(t1<=t0) return;
 float c=dot(rd,uSun),fr=pr(c),fm=pm(c),pt=t0; bool q=h0<100.; for(int i=0;i<N;i++){ float x1=(float(i)+1.)/float(N),x=(float(i)+j)/float(N); float e1=q?x1*x1:x1,e=q?x*x:x,t=t0+(t1-t0)*e,tn=t0+(t1-t0)*e1,dt=tn-pt; pt=tn; float r2=r*r+2.*r*mu*t+t*t,rr=sqrt(r2),h=max((h0*(2.*Rg+h0)+2.*r*mu*t+t*t)/(rr+Rg),0.),ms=(r*uSun.y+t*c)/rr; vec3 d=prof(h); S e2=ext(d),st=ex(-dt*e2),sr=uRay*d.x,sm=uMie*d.y; S sT=trans(h,ms)*lit(h,ms);
  S src=cm(sr*fr+sm*fm,sT)+cm(sr+sm,multi(h,ms)); S I=S(src[0]*(1.-st[0])/max(e2[0],1e-9),src[1]*(1.-st[1])/max(e2[1],1e-9)); S add=cm(T,I); if(t<tc) near+=add; else far+=add; T=cm(T,st); } }
`;
// The clear sky seen from one height, worked out once for every direction instead of again for every pixel: across, the angle from the sun's side; up, the angle above the horizon, finest near it.
// The right half is the same for an eye at the water's surface, for what the waves mirror. Two pictures hold the light from nearer than the high cloud, two the light from beyond it.
const WIDE = 224, TALL = 144, HIGH = 7;
const DOME = COMMON + LOOK + AIR + `uniform float uEye0; layout(location=0) out vec4 a; layout(location=1) out vec4 b; layout(location=2) out vec4 c; layout(location=3) out vec4 d;
void main(){ bool sea=gl_FragCoord.x>${WIDE}.; float uH=sea?.001:uEye0; vec2 u=(gl_FragCoord.xy-vec2(sea?${WIDE}.5:.5,.5))/vec2(${WIDE - 1}.,${TALL - 1}.); float r=Rg+uH,low=-asin(sqrt(uH*(2.*Rg+uH))/r),e=low+u.y*u.y*(PI*.5-low)+1e-5,z=PI*u.x*u.x; float mu=sin(min(e,PI*.5)),tc=uH<${HIGH}.?-r*mu+sqrt(r*r*mu*mu+(${HIGH}.-uH)*(2.*Rg+${HIGH}.+uH)):1e9; S n,f,T; air(uH,vec3(cos(e)*sin(z),mu,-cos(e)*cos(z)),1e9,64,.5,tc,n,f,T); a=n[0]; b=n[1]; c=f[0]; d=f[1]; }`;
const FS = COMMON + LOOK + AIR + RAY + NOISE + SEA + `
uniform sampler2D uD0,uD1,uD2,uD3;
vec2 dome(vec3 d,float h,float side){ float r=Rg+h,low=-asin(sqrt(h*(2.*Rg+h))/r),e=asin(clamp(d.y,-1.,1.)); vec2 q=d.xz/max(length(d.xz),1e-6); float z=2.*asin(clamp(.5*length(q-vec2(0,-1)),0.,1.)); return (vec2(sqrt(z/PI),sqrt(max(e-low,0.)/(PI*.5-low)))*vec2(${WIDE - 1}.,${TALL - 1}.)+vec2(.5+side*${WIDE}.,.5))/vec2(${WIDE * 2}.,${TALL}.); }
uniform sampler2D uEarth,uNight,uClouds,uStars; uniform float uH,uExpo,uCloud,uSeaT,uFar; uniform vec4 uRGB[8]; uniform mat3 uGeo; layout(location=0) out vec4 o; layout(location=1) out float od;
vec3 rgb(S s){ vec3 c=vec3(0); for(int i=0;i<4;i++) c+=uRGB[i].rgb*s[0][i]+uRGB[i+4].rgb*s[1][i]; return c; }
vec3 stars(vec3 d){ d=uGeo*d; vec2 uv=vec2(atan(d.z,d.x)/6.2831853+.5,acos(clamp(d.y,-1.,1.))/PI); vec3 c=textureLod(uStars,uv,0.).rgb; return max(4.*c*c-.006,0.); }
float cl(vec2 p){ float w=fbm(vec3(p*.018,2.)); vec2 q=p*vec2(.11,.045)+w*2.6; float a=fbm(vec3(q,uSeaT*.0015)),b=fbm(vec3(q*4.7+9.,1.+uSeaT*.002)); float bank=smoothstep(.36,.68,fbm(vec3(p*.013+4.,7.))); return clamp((a*.7+b*.38-mix(.72,.38,uCloud)-.12*(1.-bank))*2.4,0.,1.)*bank; }
S skyOnly(vec3 rd){ vec2 u=dome(rd,.001,1.); return S(texture(uD0,u)+texture(uD2,u),texture(uD1,u)+texture(uD3,u)); }
void main(){ vec3 rd=viewRay(gl_FragCoord.xy); float j=ign(gl_FragCoord.xy),mu=rd.y,r=Rg+uH; Hit g=ground(uH,mu); bool space=uH>40.; float px=uTan*2./uRes.y;
 float tc=1e9,ca=0.; const float HC=${HIGH}.; float ch=0.,ms=0.; if(uH<HC&&!g.ground&&uCloud>.01){ tc=-r*mu+sqrt(r*r*mu*mu+(HC-uH)*(2.*Rg+HC+uH)); vec2 q=rd.xz*tc; ca=cl(q)*exp(-tc/420.); ms=(r*uSun.y+tc*dot(rd,uSun))/(Rg+HC); }
 S near,far,T; if(!g.ground&&uH<40.){ vec2 u=dome(rd,uH,0.); near=S(texture(uD0,u),texture(uD1,u)); far=S(texture(uD2,u),texture(uD3,u)); T=trans(uH,mu); } else air(uH,rd,g.ground?g.t:1e9,g.ground&&uH<.1?10:uH<40.?22:36,j,tc,near,far,T); S L; S surf=S(0); vec3 add=vec3(0);
 if(g.ground){ float t=g.t; vec3 P=vec3(0,r,0)+rd*t,N=P/length(P); 
  if(!space||uFar<.999){ vec2 p=rd.xz*t*1000.; float foot=t*1000.*px; if(t<.6){ float y0=uH*1000.,s=max((y0-.62)/-rd.y,.2),e=(y0+.62)/-rd.y; for(int i=0;i<16;i++){ float y=y0+rd.y*s,f=y-level(rd.xz*s,s*px*2.); if(f<.004*s) break; s+=max(f*.6,.004*s); if(s>e) break; } p=rd.xz*s; foot=s*px; } // where the line of sight meets the waves
   vec2 way=rd.xz/max(length(rd.xz),1e-4); vec3 w=slope(p,vec2(way.y,-way.x)*foot,way*foot/max(-mu+t/(2.*Rg),.004)); vec3 n=normalize(vec3(-w.x,1.,-w.y)); float ro2=.0004+w.z; vec3 Vv=-rd; float nv=dot(n,Vv); if(nv<.02){ n=normalize(n+Vv*(.02-nv)); nv=.02; } vec3 R=reflect(rd,n); R.y=abs(R.y)+sqrt(ro2)*.35; R=normalize(R); float F=.02+.98*pow(1.-max(nv,sqrt(ro2)*.55),5.)/(1.+18.*ro2);
   S sk=skyOnly(R); vec3 H=normalize(Vv+uSun); float nh=max(dot(n,H),1e-3),t2=(1.-nh*nh)/(nh*nh),D=exp(-t2/ro2)/(PI*ro2*nh*nh*nh*nh),Fh=.02+.98*pow(1.-max(dot(H,Vv),0.),5.); S sT=trans(0.,uSun.y)*lit(0.0005,uSun.y); S up=S(vec4(.020,.026,.026,.016),vec4(.0085,.0035,.0012,.0004)); S E=sT*max(uSun.y,0.)+multi(0.,uSun.y)*PI;
   surf=sk*F+sT*min(D*Fh/(4.*max(nv,.06)*max(uSun.y,.06))*max(uSun.y,0.),300.)+cm(up,E)*(1./PI)*(1.-F)*1.6; }
  if(space){ vec3 q=uGeo*N; vec2 uv=vec2(atan(q.x,q.z)/6.2831853+.5,acos(clamp(q.y,-1.,1.))/PI); vec2 dx=vec2(t*px/40000./max(dot(N,-rd),.05)); vec3 land=textureGrad(uEarth,uv,vec2(dx.x,0),vec2(0,dx.x)).rgb; land=land*land*1.05; float ci=textureGrad(uClouds,uv,vec2(dx.x,0),vec2(0,dx.x)).r; float det=fbm(q*190.)*.6+fbm(q*760.)*.4; ci=smoothstep(.10,.80,ci+(det-.47)*.55*smoothstep(.02,.3,ci)); bool water=land.b>land.r*1.35&&land.b>land.g*1.02; float mm=dot(N,uSun);
   S sT=trans(0.,mm)*lit(.001,mm); float eL=max(mm,0.); vec3 E=rgb(sT)*eL+rgb(multi(0.,mm))*PI; vec3 alb=mix(water?land*.55+vec3(.0,.004,.012):land,vec3(.80),ci); vec3 c=alb*E/PI; if(water){ vec3 H=normalize(uSun-rd); float nh=max(dot(N,H),0.),t2=(1.-nh*nh)/(nh*nh+1e-6); c+=(1.-ci)*rgb(sT)*exp(-t2/.045)/(PI*.045)*(.02+.98*pow(1.-max(dot(H,-rd),0.),5.))/(4.*max(dot(N,-rd),.12)); }
   float nl=texture(uNight,uv).r; nl=max(nl-.10,0.); c+=vec3(1.,.62,.28)*nl*nl*3.2e-6*2.2*smoothstep(.02,-.12,mm)*(1.-.75*ci)*exp2(12.)*.55; vec3 v=vec3(dot(T[0],vec4(.25)),dot(T[1],vec4(.5,.5,0,0)),dot(T[1],vec4(0,0,.5,.5))); add=c*v.zyx; surf=S(0); }
  L=near+far+cm(T,surf);
 } else { float s=dot(rd,uSun),a=acos(clamp(s,-1.,1.)); S disk=S(0); if(a<.0052){ float x=min(a/.00465,1.),l=1.-.6*(1.-sqrt(max(1.-x*x,0.))); disk=T*(l*smoothstep(.0049,.0045,a)*1.47e4); } 
  if(ca>0.){ S sT=trans(HC,ms)*lit(HC,ms); float ph=.55*pm(s*.92)+.45/(4.*PI)*1.6; S c=sT*(ph*1.25*(1.-.45*ca)+.05)+multi(HC,ms)*2.2; float r7=Rg+HC; S Tc=T; { S a1=trans(uH,mu),a2=trans(HC,(r*mu+tc)/r7); Tc=S(min(a1[0]/max(a2[0],1e-5),1.),min(a1[1]/max(a2[1],1e-5),1.)); } L=near+(far+disk)*(1.-ca)+cm(Tc,c)*ca; } else L=near+far+disk;
  add=stars(rd)*8e-7*dot(T[1],vec4(.25)); }
 vec3 c=max(rgb(L),0.)+add; o=vec4(min(c*uExpo,vec3(6e3)),1.); od=1e6; }`;
class SkyCam {
  constructor() { this.at = { yaw: 0, pitch: 0, h: 3, fov: 50 }; this.to = { ...this.at }; this.n = 0; }
  set(c, jump) { this.to = { yaw: 0, pitch: 0, h: 3, fov: 50, ...c }; if (jump) this.at = { ...this.to }; this.k = jump ? 9 : 1.6; }
  drag(dx, dy) { const s = this.at.fov / 50; this.to.yaw += dx * .9 * s; this.to.pitch = clamp(this.to.pitch + dy * .9 * s, -1.4, 1.4); this.k = 9; }
  zoom(k) { this.to.h = clamp(this.to.h * k ** 2, 2, 5e7); this.k = 5; }
  step(dt) { const k = 1 - Math.exp(-dt * this.k), a = this.at, b = this.to; for (const i of ['yaw', 'pitch', 'fov']) a[i] += (b[i] - a[i]) * k; a.h = Math.exp(Math.log(a.h) + Math.log(b.h / a.h) * k); }
  frame(w, h, shift, o, widen) {
    const { yaw, pitch, fov } = this.at, H = this.at.h / 1000, dip = Math.acos(Rg / (Rg + H)), p = pitch - dip, cp = Math.cos(p), z = [Math.sin(yaw) * cp, -Math.sin(p), Math.cos(yaw) * cp], x = [Math.cos(yaw), 0, -Math.sin(yaw)], y = V.cross(z, x), tan = Math.tan(fov * Math.PI / 360) * widen ** .6;
    this.n++; const hl = (i, b) => { let f = 1, r = 0; while (i) { f /= b; r += f * (i % b); i = Math.floor(i / b); } return r; }, vp = M.mul(M.persp(tan, w / h, .1, 1e7, shift[0], shift[1]), M.view([0, 0, 0], x, y, z));
    const f = { eye: [0, 0, 0], x, y, z, tan, dist: 1, shift, jit: [hl(this.n % 32 + 1, 2) - .5, hl(this.n % 32 + 1, 3) - .5], vp, prevVP: this.prev || vp, frame: this.n, w, h, H, dip, horizon: Math.sqrt(H * (2 * Rg + H)) }; this.prev = vp; return f;
  }
}
let X; const mat = a => new Float32Array(a), rad = Math.PI / 180;
const geo = (lat, lon, head) => { const [a, b, h] = [lat, lon, head].map(v => v * rad), up = [Math.cos(a) * Math.sin(b), Math.sin(a), Math.cos(a) * Math.cos(b)], e = [Math.cos(b), 0, -Math.sin(b)], n = V.cross(up, e), f = V.add(V.mul(n, Math.cos(h)), V.mul(e, Math.sin(h))), r = V.cross(f, up); return new Float32Array([...r, ...up, ...V.mul(f, -1)]); };
export default {
  id: 'sky', name: 'The sky', field: 'Earth science', mag: 4.3, unit: 1, title: 'Where the blue comes from', loading: 'Solving the atmosphere', bg: '#11151a', accent: '#ff8a4c', camera: new SkyCam(),
  p: { sun: 1.1, ozone: 1, dust: 1, air: 1, cloud: .55, lat: 35.5, lon: 18, head: 285 }, look: { tone: 1, exposure: 1, bloom: .07, spread: .7, vignette: .15, sharp: .15, blend: .09, grain: .005 },
  plates: [
    { title: 'Sunset', cam: { yaw: -.16, pitch: .035, h: 4, fov: 44 }, p: { sun: 1.1, ozone: 1, dust: 1.6, air: 1, cloud: .55 }, controls: ['sun', 'dust', 'cloud', 'air'] },
    { title: 'Midday', cam: { yaw: 2.4, pitch: .2, h: 4, fov: 58 }, p: { sun: 48, ozone: 1, cloud: .72, air: 1, dust: 1 }, controls: ['sun', 'air', 'dust', 'cloud'] },
    { title: 'The blue hour', cam: { yaw: -.35, pitch: .24, h: 4, fov: 64 }, p: { sun: -5.5, ozone: 1, cloud: .3, air: 1, dust: 1 }, controls: ['ozone', 'sun'] },
    { title: 'How thin it is', cam: { yaw: -.13, pitch: -.02, h: 4.08e5, fov: 26 }, p: { sun: -17.5, ozone: 1, cloud: .5, air: 1, dust: 1, lat: 35.5, lon: 14, head: 285 }, controls: ['sun', 'ozone'] },
    { title: 'Where day ends', cam: { yaw: .0, pitch: -.30, h: 1.5e7, fov: 44 }, p: { sun: 2, ozone: 1, cloud: .5, air: 1, dust: 1, lat: 22, lon: 26, head: 275 }, controls: ['sun', 'air'] },
  ],
  controls: [
    { id: 'sun', label: 'Sun above the horizon', min: -18, max: 90, step: .1, fmt: v => v.toFixed(1) + '°' },
    { id: 'air', label: 'Amount of air', min: 0, max: 6, step: .02, fmt: v => v < .02 ? 'none' : v.toFixed(1) + ' × Earth' },
    { id: 'dust', label: 'Haze and sea salt', min: 0, max: 8, step: .05, fmt: v => v.toFixed(1) + ' × clean air' },
    { id: 'cloud', label: 'Clouds', min: 0, max: 1, step: .01, fmt: v => v < .02 ? 'none' : Math.round(v * 100) + '%' },
    { id: 'ozone', label: 'Ozone layer', options: [[1, 'Present'], [0, 'Removed']] },
  ],
  clock: (p, i) => i > 2 ? 'Scale bar is at the edge of the Earth' : 'Real time. Scale bar is at the horizon',
  facts: p => { const s = p.sun, m = s > -1 ? 1 / (Math.sin(s * rad) + .50572 * (s + 6.07995) ** -1.6364) : 0, h = X.cam.at.h; return [['Eye height', api_len(h)], ['Distance to the horizon', api_len(X.f.horizon * 1000)], ...(m ? [['Air crossed, against overhead', m.toFixed(1) + ' ×']] : [])]; },
  hint: 'Drag to look around, scroll to rise. Click anywhere to see how much air you are looking through.',
  what(ndc, p, api) {
    const f = X.f, d = api.ray(ndc), up = Math.asin(clamp(d[1], -1, 1)) / rad, at = V.mul(d, 9), R = Rg + f.H, low = d[1] < 0 ? R * Math.sqrt(1 - d[1] ** 2) - Rg : f.H; // lowest height the line of sight reaches
    if (f.H < 15) { if (up < -f.dip / rad) return { at, name: `The sea, ${api_len(f.H * 1000 / Math.tan(-up * rad))} away`, text: 'Its colour is mostly the sky, reflected.' }; const e = Math.max(up, 0), m = 1 / (Math.sin(e * rad) + .50572 * (e + 6.07995) ** -1.6364); if (Math.abs(up - p.sun) < 1 && Math.abs(Math.atan2(d[0], -d[2])) < 1 * rad) return { at, name: 'The sun', text: `Its light has crossed ${m.toFixed(1)} times as much air as from straight overhead.` };
      return { at, name: `Sky, ${up.toFixed(0)}° above the horizon`, text: m < 1.05 ? 'Straight up: the least air there is to look through.' : `You are looking through ${m < 10 ? m.toFixed(1) : Math.round(m)} times as much air as straight up.` }; }
    if (low < 0) return { at, name: 'The Earth', text: 'Light from here has crossed the whole atmosphere on its way out.' }; if (low > 100) return { at, name: 'Space', text: 'Almost no air in the way.' };
    return { at, name: `Air, ${low < 10 ? low.toFixed(1) : Math.round(low)} kilometres up`, text: `About ${low < 1 ? 'a tenth or less' : low > 38 ? 'all but a hundredth' : Math.round((1 - 2 ** (-low / 5.5)) * 100) + '%'} of the atmosphere lies below this line.` }; },
  metresPerPixel: (f, h) => 2 * f.tan * f.horizon * 1000 / h,
  real: `<p><b>Computed:</b> light at eight wavelengths, scattered by air and haze, absorbed by ozone, and scattered again, through an atmosphere of measured density on a sphere of 6,371 km radius. It is converted to colour the way the human eye does it. Exposure adapts like a camera. The sea is a sum of about 100,000 waves at once, each running at the speed its length gives it.</p><p><b>Measured:</b> sunlight above the air, the scattering strength of air, ozone’s absorption, the ground and city lights (NASA Blue Marble and Black Marble), the stars, and how high and how steep the waves are in a wind of 5 metres a second.</p><p><b>Modelled:</b> the high cloud, which is patterned noise lit correctly.</p><p><b>Left out:</b> refraction, which really lifts the setting sun by about its own width.</p>`,
  async init({ g }, on, rest) {
    const pr = {}, tick = k => n => { pr[k] = n; on(Object.values(pr).reduce((a, b) => a + b, 0) / 3.9e6 * .9); }; const [e, n, c, s] = await Promise.all(['earth', 'night', 'clouds', 'sky'].map(k => image(`data/${k}.jpg`, tick(k))));
    const M = []; for (const [b, mips] of [[e, true], [n, true], [c, true], [s, false]]) M.push(await g.picture(b, { wrap: 'REPEAT', mips }, rest));
    X = { cam: this.camera, tr: g.target(256, 64, ['RGBA16F', 'RGBA16F']), ms: g.target(32, 32, ['RGBA16F', 'RGBA16F']), P: { tr: g.prog(TR, undefined, 'transmittance'), ms: g.prog(MS, undefined, 'multiple scattering'), dome: g.prog(DOME, undefined, 'dome'), fs: g.prog(FS, undefined, 'sky') }, sea: await Sea.make(g, rest), above: g.target(WIDE * 2, TALL, ['RGBA16F', 'RGBA16F', 'RGBA16F', 'RGBA16F']), e: M[0], n: M[1], c: M[2], s: M[3], key: '', exp: 1, buf: new Float32Array(4 * 4096), f: { horizon: 1 } }; on(1);
  },
  frame(f, p, api) {
    const { g, post } = api, gl = g.gl; X.f = f; const co = { uRay: mat(LAM.map(rayleigh)), uMie: mat(MIE), uOz: mat(O3), uTurb: [p.air, p.dust * .75 * Math.min(1, p.air * 4), +p.ozone * Math.min(1, p.air * 4)] }, key = co.uTurb.join();
    if (key !== X.key) { X.key = key; g.pass(X.P.tr, X.tr, co); g.pass(X.P.ms, X.ms, { ...co, uT0: X.tr.tex[0], uT1: X.tr.tex[1] }); }
    this.meter(gl, post.dn[4], f, p, api);
    const sel = p.sun * rad, SU = [0, Math.sin(sel), -Math.cos(sel)], look = { ...co, uT0: X.tr.tex[0], uT1: X.tr.tex[1], uM0: X.ms.tex[0], uM1: X.ms.tex[1], uSun: SU }, sky = `${key} ${p.sun} `;
    if (f.H < 40) { X.sea.at(f.time); if (X.at !== sky + f.H) { X.at = sky + f.H; g.pass(X.P.dome, X.above, { ...look, uEye0: f.H }); } }
    g.pass(X.P.fs, post.hdr, { ...look, ...X.sea.use, uD0: X.above.tex[0], uD1: X.above.tex[1], uD2: X.above.tex[2], uD3: X.above.tex[3], uEarth: X.e, uNight: X.n, uClouds: X.c, uStars: X.s, uH: f.H, uExpo: X.exp, uCloud: p.cloud, uSeaT: f.time, uFar: 1, uRGB: new Float32Array(TO_RGB.flatMap(w => [...w, 0])), uGeo: geo(p.lat, p.lon, p.head),
      uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
  // camera-style metering from the smallest bloom picture, read a few frames late so that nothing waits; in daylight never brighter than a camera set for direct sun
  meter(gl, d, f, p, api) {
    if (!d) return; const n4 = Math.min(4096, d.w * d.h);
    if (X.fence) { if (gl.clientWaitSync(X.fence, 0, 0) === gl.TIMEOUT_EXPIRED) return; gl.deleteSync(X.fence); X.fence = null; gl.bindBuffer(gl.PIXEL_PACK_BUFFER, X.pbo); gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, X.buf, 0, X.read[0] * X.read[1] * 4); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      const [w, h, was] = X.read, V_ = []; let s = 0; for (let i = 0; i < w * h; i++) { if (i % w < w * (innerWidth > 1000 ? .3 : 0)) continue; const l = .2126 * X.buf[i * 4] + .7152 * X.buf[i * 4 + 1] + .0722 * X.buf[i * 4 + 2]; if (isFinite(l)) V_.push(Math.max(l / was, 1e-9)); }
      const n = V_.length; V_.sort((a, b) => a - b); const dark = V_[Math.floor(n * .9)] * .1; for (const l of V_) s += Math.log(Math.max(l, dark)); // blackness does not count as something to expose for
      if (n) { const avg = Math.exp(s / n), key2 = f.H > 5000 ? .06 : f.H > 40 ? .022 : .20 * clamp(1 + p.sun / 7, .16, 1), lamp = f.H < 40 && p.sun > 0 ? 5 / Math.sin(p.sun * rad) : 4e5, want = clamp(Math.min(key2 / avg, lamp), .4, f.H > 40 ? 60 : 4e5), first = X.warm !== true; X.exp *= (want / X.exp) ** (first || S_fast(api) ? .9 : .12); if (f.frame > 12) X.warm = true; } }
    if (f.frame % 4 || d.w * d.h > n4 || !X.shown) { X.shown = X.exp; return; }
    X.pbo ??= (() => { const b = gl.createBuffer(); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, b); gl.bufferData(gl.PIXEL_PACK_BUFFER, 65536, gl.STREAM_READ); return b; })(); gl.bindFramebuffer(gl.FRAMEBUFFER, d.fb); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, X.pbo); gl.readPixels(0, 0, d.w, d.h, gl.RGBA, gl.FLOAT, 0); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); X.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); X.read = [d.w, d.h, X.shown]; X.shown = X.exp; gl.flush();
  },
  change(id) { if (id === '*' && X) X.fast = performance.now(); },
  leave() { if (X) { Object.assign(X, { key: '', at: null, shown: 0 }); X.sea.t = null; X.fence = null; } }, // every table is drawn anew on the next visit, and the light metered anew
};
const S_fast = () => X.fast && performance.now() - X.fast < 2500;
const api_len = m => m >= 1e6 ? (Math.round(m / 1e3 / 100) * 100).toLocaleString('en-US') + ' km' : m >= 1e4 ? Math.round(m / 1e3) + ' km' : m >= 1e3 ? (m / 1e3).toFixed(1) + ' km' : m.toFixed(m < 10 ? 1 : 0) + ' m';
