// Water flowing past a rod as thick as a pencil, solved live (see ../stream.js), with dye carried along so the motion can be seen.
import { HEAD, RAY } from '../glsl.js';
import { clamp, turn, V } from '../gl.js';
import { CX, CY, OPP, FLIP, W, ROD, NU, RHO, TOP, speed, units } from '../stream.js';
const N = 20, WIDE = 12, LONG = 27, AHEAD = 6, H = WIDE * N, L = LONG * N, FINE = 3, RAKE = -5.4, DEEP = 3.2; // cells across the rod, tank in rods, dye texels per cell, where the dye comes in, depth of water shown
const Q = units(N), C0 = [AHEAD * N, (H - 1) / 2], fl = x => x.toFixed(12), pick = i => ['A', 'B', 'C'][i >> 2] + '|' + 'rgba'[i & 3], F = (i, at) => { const [t, c] = pick(i).split('|'); return `texelFetch(u${t},${at},0).${c}`; }, iv = (x, y) => `ivec2(${x},${y})`;
// One step for one cell. What arrives from the neighbours, what the wall sends back, then the water's own friction.
const ARRIVE = `
uniform sampler2D uA,uB,uC; uniform float uIn,uPush,uSpin; const ivec2 Z=${iv(L, H)}; const vec2 O=vec2(${fl(C0[0])},${fl(C0[1])}); const float R=${fl(N / 2)}; vec2 onRod;
float eq(float w,float c,float p,float s){ return w*(p+3.*c+4.5*c*c-1.5*s); }
bool arrive(ivec2 c,out float h[9]){ vec2 r=vec2(c)-O; float rr=dot(r,r); onRod=vec2(0); if(rr<R*R) return false; float w=${fl(W[0])}; h[0]=${F(0, 'c')};
 ${[1, 2, 3, 4, 5, 6, 7, 8].map(i => `h[${i}]=${CY[i] ? `c.y${CY[i] > 0 ? '==0' : '==Z.y-1'}?${F(FLIP[i], `c-${iv(CX[i], 0)}`)}:` : ''}${F(i, `c-${iv(CX[i], CY[i])}`)};`).join('\n ')}
 if(rr<(R+1.5)*(R+1.5)){ float q,m,f,b; vec2 g; ${[1, 2, 3, 4, 5, 6, 7, 8].map(i => { const j = OPP[i], a = CX[i] ** 2 + CY[i] ** 2; return `
  g=r-vec2(${CX[i]},${CY[i]}); if(dot(g,g)<R*R){ b=dot(r,vec2(${CX[j]},${CY[j]})); q=(-b-sqrt(max(b*b-${a}.*(rr-R*R),0.)))/${a}.; g=r+q*vec2(${CX[j]},${CY[j]}); m=${fl(6 * W[i])}*uSpin*(${CY[i]}.*g.x-(${CX[i]}.)*g.y); f=${F(j, 'c')};
   h[${i}]=q<.5?2.*q*f+(1.-2.*q)*${F(j, `c+${iv(CX[i], CY[i])}`)}+m:(f+(2.*q-1.)*${F(i, 'c')}+m)/(2.*q); onRod+=vec2(${CX[j]},${CY[j]})*(f+h[${i}]+${fl(2 * W[i])}); }`; }).join('')} }
 return true; }
void sums(float h[9],out float p,out vec2 u){ p=h[0]${[1, 2, 3, 4, 5, 6, 7, 8].map(i => `+h[${i}]`).join('')}; u=vec2(h[1]-h[3]+h[5]-h[6]-h[7]+h[8],h[2]-h[4]+h[5]+h[6]-h[7]-h[8]); }`;
const STEP = HEAD + ARRIVE + `
layout(location=0) out vec4 a; layout(location=1) out vec4 b; layout(location=2) out vec4 d;
void main(){ ivec2 g=ivec2(gl_FragCoord.xy); float h[9]; if(!arrive(ivec2(clamp(g.x,1,Z.x-2),g.y),h)){ a=b=d=vec4(0); return; } float p,s,t=0.,k=0.; vec2 u; sums(h,p,u); s=dot(u,u); float c,z;
 ${[1, 2, 3, 4, 5, 6, 7, 8].map(i => `c=${CX[i]}.*u.x+(${CY[i]}.)*u.y; z=h[${i}]-eq(${fl(W[i])},c,p,s); t+=${CX[i] ** 2 - CY[i] ** 2}.*z; k+=${CX[i] * CY[i]}.*z;`).join('\n ')}
 t*=${fl(Q.keep / 2)}; k*=${fl(Q.keep)}; if(g.x==0){ u=vec2(uIn,0); t=k=0.; } if(g.x==Z.x-1){ p=t=k=0.; } s=dot(u,u);
 ${W.map((w, i) => `c=${CX[i]}.*u.x+(${CY[i]}.)*u.y; ${'abd'[i >> 2]}.${'rgba'[i & 3]}=eq(${fl(w)},c,p,s)+${fl(4.5 * w)}*(${CX[i] ** 2 - CY[i] ** 2}.*t+(${2 * CX[i] * CY[i]}.)*k)+(${fl(3 * w * CX[i])})*uPush;`).join('\n ')}
 d.gba=vec3(p,u); }`;
// speed, pressure and turning, in a form that can be read between the cells
const FIELD = HEAD + `uniform sampler2D uC; uniform float uSpin; out vec4 o; const vec2 O=vec2(${fl(C0[0])},${fl(C0[1])}); const float R=${fl(N / 2)}; const ivec2 Z=${iv(L, H)};
vec3 at(ivec2 c){ c=clamp(c,ivec2(0),Z-1); vec2 r=vec2(c)-O; if(dot(r,r)<R*R){ vec2 n=normalize(r+1e-4); return vec3(texelFetch(uC,ivec2(round(O+n*(R+1.45))),0).g,uSpin*vec2(-r.y,r.x)); } return texelFetch(uC,c,0).gba; }
void main(){ ivec2 c=ivec2(gl_FragCoord.xy); vec3 m=at(c); o=vec4(m.yz,m.x,.5*(at(c+ivec2(1,0)).z-at(c-ivec2(1,0)).z-at(c+ivec2(0,1)).y+at(c-ivec2(0,1)).y)); }`;
// Each piece of water carries where it came in (across the stream) and how long ago, and whether it has touched the rod. Dye is drawn from these, so its edges stay sharp.
// The label at any point, blended by hand from the sixteen around it: the card's own blending rounds too coarsely to be repeated a thousand times.
const SOFT = `
vec4 soft(vec2 x){ vec2 s=(x+.5)*${FINE}.-.5,f=fract(s); ivec2 c=ivec2(floor(s)),e=ivec2(${L * FINE - 1},${H * FINE - 1}); vec4 X=vec4(f.x*(-.5+f.x*(1.-.5*f.x)),1.+f.x*f.x*(-2.5+1.5*f.x),f.x*(.5+f.x*(2.-1.5*f.x)),f.x*f.x*(-.5+.5*f.x)),Y=vec4(f.y*(-.5+f.y*(1.-.5*f.y)),1.+f.y*f.y*(-2.5+1.5*f.y),f.y*(.5+f.y*(2.-1.5*f.y)),f.y*f.y*(-.5+.5*f.y)),t=vec4(0),lo=vec4(1e9),hi=vec4(-1e9);
 for(int y=0;y<4;y++)for(int x=0;x<4;x++){ vec4 v=texelFetch(uM,clamp(c+ivec2(x-1,y-1),ivec2(0),e),0); t+=v*X[x]*Y[y]; if((x==1||x==2)&&(y==1||y==2)){ lo=min(lo,v); hi=max(hi,v); } } return clamp(t,lo,hi); }`;
const CARRY = HEAD + `uniform sampler2D uM,uV; uniform float uSteps,uDt,uGo; out vec4 o; const vec2 O=vec2(${fl(C0[0])},${fl(C0[1])}),Z=vec2(${L},${H}); const float R=${fl(N / 2)},K=${FINE}.;
vec2 vel(vec2 x){ return textureLod(uV,(x+.5)/Z,0.).xy; }
${SOFT}void main(){ vec2 x=gl_FragCoord.xy/K-.5,r=x-O; float l=length(r); if(l<R+.2) x=O+r/max(l,.01)*(R+.2); vec2 from=x-uSteps*vel(x-.5*uSteps*vel(x)); r=from-O; l=length(r); if(l<R+.2) from=O+r/max(l,.01)*(R+.2);
 if(from.x<O.x+${fl(RAKE * N)}){ o=vec4(0); return; } o=soft(from); o.x+=(from.y-x.y)/${N}.; o.y+=uDt; o.w+=uGo; o.z=clamp(o.z,0.,1.); r=x-O; if(length(r)<R+.75){ o.z=1.; o.x=(r.y>0.?.12:-.12)-r.y/${N}.; } }`;
// ---- the picture ----
const INK = `
vec3 G=vec3(.10,1.,.30),A=vec3(1.,.30,.035),B=vec3(.16,.42,1.); // fluorescein, rhodamine, quinine: what each gives back under a blue lamp
float fall(float a,float b,float x){ return 1.-smoothstep(a,b,x); } // 1 up to a, 0 from b on
// slope: change of the label over a pixel. pull: how far the water has been stretched
float band(float d,float w,float s){ return clamp((w-abs(d))/s+.5,0.,1.); }
// late: how many rods this water has fallen behind the free stream. A thread that has circled that long is mixed in, no longer a line
vec4 ink(vec4 m,float z,float late,float slope,vec2 pull,float now,vec3 show){ float y=z+m.x,s=max(slope,.004); vec3 side=mix(A,G,clamp(y/s+.5,0.,1.)); vec4 c=vec4(0);
 if(show.x>0.){ float k=band(mod(y,.5)-.25,.026,s)*step(abs(y),2.2)*mix(1.,.15,clamp((s-.06)*8.,0.,1.))*fall(3.5,8.,pull.x)*fall(4.,6.8,late),near=fall(.35,.95,abs(y)),f=k*mix(uThin,1.,near); vec3 l=mix(B,side,near); c+=show.x*vec4(l*f+side*m.z,f+m.z); }
 if(show.y>0.){ float t=now-m.y,q=fract(t/uBeat),e=max(fwidthT/uBeat,.01),k=clamp((.10-abs(q-.5))/e+.5,0.,1.)*step(abs(y),3.)*fall(.2,.6,e)*fall(2.5,5.5,pull.y); c+=show.y*vec4(mix(vec3(.55,.75,1.),side,fall(.5,1.3,abs(y)))*k*1.2,k); }
 return c; }`;
const DYE = HEAD + `uniform sampler2D uM; uniform float uNow,uBeat,uThin; uniform vec3 uShow; out vec4 o; float fwidthT;` + INK + `
void main(){ ivec2 p=ivec2(gl_FragCoord.xy),e=textureSize(uM,0)-1; vec4 m=texelFetch(uM,p,0),x=texelFetch(uM,min(p+ivec2(1,0),e),0)-texelFetch(uM,max(p-ivec2(1,0),ivec2(0)),0),y=texelFetch(uM,min(p+ivec2(0,1),e),0)-texelFetch(uM,max(p-ivec2(0,1),ivec2(0)),0);
 float h=${fl(1 / FINE / N)}; vec2 g=.5*vec2(x.x,y.x+2.*h); fwidthT=.5*length(vec2(x.y,y.y)); vec2 at=(gl_FragCoord.xy/${FINE}.-.5-vec2(${fl(C0[0])},${fl(C0[1])}))/${N}.; if(at.x<${fl(RAKE + .06)}||length(at)<.49){ o=vec4(0); return; }
 o=ink(m,at.y,m.w-at.x+${fl(RAKE)},length(g),vec2(length(g)/h,fwidthT/h/uBeat),uNow,uShow); o*=fall(${LONG - AHEAD - 5}.,${LONG - AHEAD}.,at.x); }`;
const FS = HEAD + RAY + `
uniform sampler2D uDye,uM,uV; uniform float uNow,uBeat,uThin,uSheet,uPress,uArrow,uRef,uLamp; uniform vec3 uShow; uniform vec2 uForce; uniform float uTurn; layout(location=0) out vec4 o; layout(location=1) out float od; float fwidthT;` + INK + `
const vec2 O=vec2(${fl(C0[0])},${fl(C0[1])}); const float D=${fl(DEEP)};
vec2 uv(vec2 x){ return (x*${N}.+O+.5)/vec2(${L},${H}); }
${SOFT}
vec4 lab(vec2 x){ return soft(x*${N}.+O); }
vec4 dye(vec2 x,float lod){ return textureLod(uDye,uv(x),lod); }
vec2 pull(vec2 x){ ivec2 c=ivec2((x*${N}.+O+.5)*${FINE}.); vec4 a=texelFetch(uM,c+ivec2(2,0),0)-texelFetch(uM,c-ivec2(2,0),0),b=texelFetch(uM,c+ivec2(0,2),0)-texelFetch(uM,c-ivec2(0,2),0); const float k=${fl(FINE * N / 4)}; return k*vec2(length(vec2(a.x,b.x+1./k)),length(vec2(a.y,b.y))/uBeat); }
vec3 heat(float p){ float a=min(abs(p),1.6); vec3 c=p>0.?mix(vec3(.05,.06,.08),vec3(1.6,.42,.10),a):mix(vec3(.05,.06,.08),vec3(.08,.50,1.5),a); return c*(.35+a); }
vec3 floorAt(vec2 x){ vec3 g=dye(x,4.5).rgb*.16+dye(x,6.).rgb*.22; vec2 q=x*.7,w=fwidth(q); vec2 l=1.-smoothstep(vec2(0),w*1.2+.006,abs(fract(q+.5)-.5)); float in_=step(abs(x.y),6.)*step(x.x,${LONG - AHEAD}.); // lines one centimetre apart
 vec3 c=vec3(.006,.009,.014)*uLamp*(1.+2.5*exp(-.06*dot(x-vec2(2,0),x-vec2(2,0)))); return c+g*(.5+.0*in_)+max(l.x,l.y)*(vec3(.010,.014,.020)*uLamp+g*.35)*in_; }
void main(){ vec3 rd=viewRay(gl_FragCoord.xy),ro=uEye,c=vec3(0); float T=1.,tf=rd.y<-1e-4?-ro.y/rd.y:1e5,far=tf,seen=0.; bool rod=false; vec3 n; float n0=ign(gl_FragCoord.xy);
 { float a=dot(rd.xz,rd.xz),b=dot(ro.xz,rd.xz),q=b*b-a*(dot(ro.xz,ro.xz)-.25); if(q>0.){ float t=(-b-sqrt(q))/a,y=ro.y+t*rd.y; if(t>0.&&y>0.&&y<D+.9&&t<far){ far=t; rod=true; n=vec3((ro+t*rd).xz*2.,0.).xzy; } else if(rd.y<0.){ float u=(D+.9-ro.y)/rd.y; vec2 w=(ro+u*rd).xz; if(u>0.&&dot(w,w)<.25&&u<far){ far=u; rod=true; n=vec3(0,1,0); } } } }
 vec3 p=ro+far*rd,back;
 if(rod){ vec3 r=reflect(rd,n); float fr=.55+.45*pow(1.-max(dot(-rd,n),0.),5.); float brushed=.9+.2*fract(sin(floor(p.y*90.)*12.9898)*43758.5453)*step(abs(n.y),.5); vec3 e=vec3(.020,.027,.040)*uLamp+vec3(.62,.80,1.)*uLamp*brushed*(mix(.30*smoothstep(.25,1.,r.y),.10+.05*sin(length(p.xz)*260.)+.06*dot(normalize(p.xz+1e-4),vec2(.6,-.8)),step(.5,n.y))+.55*smoothstep(.86,.985,dot(normalize(vec3(r.x,0.,r.z)+1e-4),normalize(vec3(-.75,0.,.66))))*step(abs(n.y),.5)+.10*smoothstep(.80,.98,dot(normalize(vec3(r.x,0.,r.z)+1e-4),normalize(vec3(.9,0.,.3))))*step(abs(n.y),.5)); vec2 h=normalize(r.xz+1e-5);
  float under=fall(D-.05,D+.05,p.y); e+=under*(dye(p.xz+h*.45,3.).rgb*.22+dye(p.xz+h*1.3,4.).rgb*.30+dye(p.xz+h*2.8,5.).rgb*.25)*exp(-.25*(D-p.y)); back=e*fr*vec3(.93,.96,1.); { vec2 m=vec2(cos(uTurn),sin(uTurn)); float s=n.y>.5?max(abs(dot(p.xz,vec2(-m.y,m.x)))-.028,-dot(p.xz,m)):(dot(n.xz,m)>0.?abs(dot(n.xz,vec2(-m.y,m.x)))*.5-.028:1.); back=mix(back,vec3(.60,.72,.85)*(n.y>.5?.55:.35+.65*max(dot(n,normalize(vec3(-.6,.2,.7))),0.)),fall(-.006,.006,s)); } back+=under*uSheet*(1.-uPress)*exp(-pow((p.y-D*.55)/.035,2.))*vec3(.5,.7,1.)*.35; }
 else { vec2 w=p.xz; back=floorAt(w); back*=1.-.75*exp(-dot(w,w)*1.6); }
 // dye through the whole depth: lit from above, each layer dims the light for those below it
 float t0=0.,t1=far; if(abs(rd.y)>1e-4){ float a=(D-ro.y)/rd.y,b=-ro.y/rd.y; t0=max(0.,min(a,b)); t1=min(far,max(a,b)); } else if(ro.y>D) t1=0.;
 { vec2 a=(vec2(${fl(RAKE)},-6.)-ro.xz)/rd.xz,b=(vec2(${LONG - AHEAD}.,6.)-ro.xz)/rd.xz; vec2 lo=min(a,b),hi=max(a,b); t0=max(t0,max(lo.x,lo.y)); t1=min(t1,min(hi.x,hi.y)); }
 float thick=1.-uSheet; if(thick>.003&&rd.y<-.02){ float t=(D-ro.y)/rd.y; vec2 x=(ro+t*rd).xz; if(t>0.&&t<far&&abs(x.y)<6.&&x.x>${fl(RAKE)}&&x.x<${LONG - AHEAD - 1}.){ vec4 m=lab(x); fwidthT=length(vec2(dFdx(m.y),dFdy(m.y))); vec4 k=ink(m,x.y,m.w-x.x+${fl(RAKE)},length(vec2(dFdx(m.x+x.y),dFdy(m.x+x.y)))*1.2,pull(x),uNow,uShow)*fall(${LONG - AHEAD - 5}.,${LONG - AHEAD}.,x.x)*thick; float a=min(k.a,1.)*.62; c+=k.rgb*1.05; T*=1.-a; if(a>.4) seen=t; } }
  if(thick>.003&&t1>t0){ float len=(t1-t0)*length(rd.xz),S=clamp(len*16.,24.,STEPS),dt=(t1-t0)/S,lod=clamp(log2(len/S*${FINE * N}.)-1.,0.,3.);
  for(float i=0.;i<S&&T>.02;i++){ float t=t0+(i+n0)*dt; vec3 x=ro+rd*t; vec4 k=dye(x.xz,lod); if(k.a<.004) continue; float deep=D-x.y,lamp=1.7*exp(-k.a*3.2*deep)+.55*exp(-(k.a*.35+.18)*deep),a=1.-exp(-k.a*thick*dt*4.2); vec3 e=k.rgb/max(k.a,.02)*lamp; c+=T*a*e; T*=1.-a; if(seen==0.&&T<.6) seen=t; } }
 // or a sheet of light through the middle of the water
 if(uSheet>.003){ float t=(D*.55-ro.y)/rd.y; vec2 x=(ro+t*rd).xz; if(t>0.&&t<far&&abs(x.y)<6.&&x.x>${fl(RAKE)}&&x.x<${LONG - AHEAD - 1}.){ vec4 m=lab(x); vec2 g=vec2(dFdx(m.x+x.y),dFdy(m.x+x.y)); fwidthT=length(vec2(dFdx(m.y),dFdy(m.y))); vec4 k=ink(m,x.y,m.w-x.x+${fl(RAKE)},length(g)*1.2,pull(x),uNow,uShow)*fall(${LONG - AHEAD - 5}.,${LONG - AHEAD}.,x.x); vec4 f=textureLod(uV,uv(x),0.);
   float P=f.z*uRef,li=fwidth(P*8.); vec3 h=heat(P)*(1.-.28*(1.-smoothstep(li*.6,li*1.6,abs(fract(P*8.+.5)-.5)))*step(.02,abs(P)));
   float rim=fall(4.6,6.,abs(x.y))*fall(${LONG - AHEAD - 5}.,${LONG - AHEAD - 1}.,x.x)*smoothstep(${fl(RAKE)},${fl(RAKE + 1.4)},x.x); vec3 e=mix(k.rgb*.95+vec3(.004,.007,.013)*rim,h*.55*rim,uPress); float a=mix(min(k.a,1.)*.9,.93*rim,uPress)*uSheet; c+=T*e*uSheet; T*=1.-a; if(a>.4) seen=t; } }
 c+=T*back; if(uArrow>.003){ float t=(D+.95-ro.y)/rd.y; vec2 x=(ro+t*rd).xz,d=uForce*uArrow; float l=length(d); if(t>0.&&l>.05){ d/=l; vec2 q=vec2(dot(x,d),abs(dot(x,vec2(-d.y,d.x)))); float w=fwidth(q.x)+fwidth(q.y),hd=min(.42,l*.6),s=max(max(-q.x,q.x-(l-hd)),q.y-.07),h=max(max(l-hd-q.x,q.x-l),q.y-(l-q.x)*.55); c=mix(c,vec3(1.,.93,.80)*.9,min(uArrow*4.,1.)*fall(0.,w,min(s,h))); } }
 o=vec4(max(c,0.),1.); od=min(seen>0.?seen:far,1e4); }`;
let X; const rad = Math.PI / 180, water = p => speed(p.re) * 100;
export default {
  id: 'flow', name: 'A stream', field: 'Fluid mechanics', mag: Math.log10(ROD), unit: ROD, title: 'Why a steady stream starts to swing', loading: 'Letting the water settle', bg: '#080c12', accent: '#4fe08a', min: 1.2, max: 60,
  p: { re: 100, spin: 0, sheet: 0, rate: 1, press: 0, arrow: 0, show: 'ink' }, look: { tone: 1, exposure: 1.5, bloom: .09, spread: .7, vignette: .3, sharp: .2, grain: .006, blend: .14 },
  plates: [
    { title: 'A rod in a slow stream', cam: { t: [5.4, .9, 0], yaw: -.36, pitch: .86, dist: 23, fov: 28 }, p: { re: 100, spin: 0, sheet: 0, press: 0, arrow: 0, show: 'ink', rate: 1 }, controls: ['re', 'show', 'rate'],
      labels: [{ at: [0, DEEP + .8, 0], text: 'Steel rod, as thick as a pencil', a: -60, l: 60 }, { at: [-4.2, DEEP, 1.2], text: 'Water comes in', a: -130, l: 46 }] },
    { title: 'Where the swing begins', cam: { t: [1.35, DEEP * .55, 0], yaw: -.12, pitch: 1.06, dist: 8.2, fov: 28 }, p: { sheet: 1, show: 'ink' }, controls: ['re', 'show', 'rate'],
      labels: [{ at: [-.5, DEEP * .55, 0], text: 'Water parts here', a: 200, l: 60 }, { at: [.12, DEEP * .55, -.5], text: 'Lets go of the rod', a: -70, l: 60 }] },
    { title: 'Slow enough, it stops', cam: { t: [2.6, DEEP * .55, 0], yaw: -.2, pitch: .95, dist: 12.5, fov: 28 }, p: { re: 30, sheet: 1, show: 'ink', rate: 3 }, controls: ['re', 'show', 'rate'], labels: [{ at: [1.2, DEEP * .55, .32], text: 'Trapped, turning water', a: 50, l: 70, when: p => p.re < 46 && p.re > 8 }] },
    { title: 'The stream pushes sideways', cam: { t: [2.1, DEEP * .7, 0], yaw: -.35, pitch: .8, dist: 13, fov: 28 }, p: { re: 100, sheet: 1, press: 1, arrow: 1, show: 'push', rate: 1 }, controls: ['re', 'show', 'rate'], labels: [{ at: () => X?.f ? [X.push[0] * .6, DEEP + .95, X.push[1]] : null, text: 'Push on the rod', a: -40, l: 60 }] },
    { title: 'Spin the rod', cam: { t: [3.6, 1.6, 0], yaw: -.34, pitch: .92, dist: 18, fov: 28 }, p: { re: 100, sheet: 0, press: 0, arrow: .42, show: 'ink', spin: 2.2, rate: 1 }, labels: [{ at: p => X?.f ? [X.push[0] * p.arrow, DEEP + .95, X.push[1] * p.arrow] : null, text: 'Push on the rod', a: -20, l: 50, when: p => p.arrow > .2 }], controls: ['spin', 're', 'show', 'rate'] },
  ],
  controls: [
    { id: 're', label: 'Speed of the stream', min: 4, max: TOP, step: 1, fmt: v => (speed(v) * 100).toFixed(2) + ' cm/s' },
    { id: 'spin', label: 'Speed of the rod’s surface', min: 0, max: 3, step: .02, fmt: v => v < .02 ? 'not turning' : v.toFixed(1) + ' × the stream' },
    { id: 'rate', label: 'Time', min: .1, max: 4, step: .05, fmt: v => Math.abs(v - 1) < .03 ? 'as it really runs' : v > 1 ? v.toFixed(1) + '× faster' : (1 / v).toFixed(1) + '× slower' },
    { id: 'show', label: 'Show', options: [['ink', 'Dye'], ['pulse', 'Pulses of dye'], ['push', 'Pressure']] },
  ],
  clock: p => { const r = p.rate * (X?.pace > .97 ? 1 : X?.pace ?? 1); return Math.abs(r - 1) < .05 ? 'Real time, real size' : r > 1 ? `${+r.toFixed(1)} times faster than real` : `${+(1 / r).toFixed(1)} times slower than real`; },
  facts: (p, i) => { if (!X?.f) return []; const w = [['Stream', water(p).toFixed(2) + ' cm/s'], ['Swings', X.beat ? `one every ${X.beat.toFixed(1)} s` : 'none']]; const u = v => v < 1e-6 ? (v * 1e9).toFixed(0) + ' nN' : (v * 1e6).toFixed(1) + ' µN';
    return i === 3 || i === 4 ? [...w, ['Push along the stream', u(Math.abs(X.F[0]) * ROD * DEEP)], ['Push to the side', u(Math.abs(X.F[1]) * ROD * DEEP)]] : i === 2 ? [...w, ['Reynolds number', String(Math.round(p.re))]] : w; },
  hint: 'Drag to turn, scroll to zoom. Click the water to see how fast it moves there.',
  what(ndc, p, api) {
    const d = api.ray(ndc), e = X.f.eye, hit = y => { const t = (y - e[1]) / d[1]; return t > 0 ? [e[0] + t * d[0], y, e[2] + t * d[2]] : null; }, a = d[0] ** 2 + d[2] ** 2, b = e[0] * d[0] + e[2] * d[2], q = b * b - a * (e[0] ** 2 + e[2] ** 2 - .25);
    if (q > 0) { const t = (-b - Math.sqrt(q)) / a, y = e[1] + t * d[1]; if (t > 0 && y > 0 && y < DEEP + .9) return { at: V.add(e, V.mul(d, t)), name: 'Steel rod, 7 millimetres thick', text: p.spin > .02 ? 'It turns, and drags the water touching it along.' : 'The water touching it does not move at all.' }; }
    const h = p.sheet > .5 ? DEEP * .55 : DEEP * .5, x = hit(h); if (!x || x[0] < RAKE || x[0] > LONG - AHEAD - 1 || Math.abs(x[2]) > 6) return null; X.at = [x[0], x[2]]; X.said = null;
    return { at: x, name: 'Water', text: () => { const s = X.spot; if (!s) return 'Measuring'; const v = Math.hypot(s[0], s[1]) * 100, turn = Math.atan2(-s[1], s[0]) / rad, way = v < water(p) * .04 ? 'Almost standing still.' : Math.abs(turn) > 110 ? 'Running back toward the rod.' : Math.abs(turn) > 35 ? 'Running across the stream.' : v > water(p) * 1.12 ? 'Faster than the stream, squeezed past the rod.' : v < water(p) * .8 ? 'Slower than the stream.' : 'About as fast as the stream.'; return `${v.toFixed(2)} cm/s. ${way}`; } };
  },
  real: `<p><b>Computed:</b> the motion of the water, from the equations of flow, in 130,000 cells and 740 steps for each second of real time. It is solved now, on your graphics card. Nothing tells it to swing. It agrees within a few per cent with published measurements and calculations: how often the wake swings, how hard it pushes, and how long the still water behind the rod is.</p><p><b>True to life:</b> the size of everything and, at the normal setting, the speed. The lines on the floor are one centimetre apart.</p><p><b>Assumed:</b> that all heights in the water move alike. For a long rod that is right up to the fastest stream offered here. A little faster, and real wakes break up along the rod. The stream is twelve rods wide with perfectly slippery sides, which makes it swing about 5% faster than in open water.</p><p><b>Chosen:</b> the dyes, three that glow under a blue lamp, and where they are let in. They are drawn sharper than a real dye would stay.</p><p><b>Left out:</b> the water’s surface and the bending of light in it, and the tank.</p>`,
  async init({ g, S }, on, rest) {
    const gl = g.gl, T = () => g.target(L, H, ['RGBA32F', 'RGBA32F', 'RGBA32F'], { filter: 'NEAREST' }), M = () => g.target(L * FINE, H * FINE, ['RGBA32F']), dye = g.target(L * FINE, H * FINE); gl.bindTexture(gl.TEXTURE_2D, dye.tex[0].t); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.generateMipmap(gl.TEXTURE_2D);
    X = { P: { step: g.prog(STEP, undefined, 'stream'), field: g.prog(FIELD, undefined, 'field'), carry: g.prog(CARRY, undefined, 'dye'), dye: g.prog(DYE, undefined, 'ink'), fs: g.prog(FS.replace('STEPS', '110.'), undefined, 'tank'), ask: g.prog(ASK, undefined, 'readings') }, a: T(), b: T(), v: g.target(L, H), m: M(), w: M(), dye, probe: g.target(3, 1, ['RGBA32F']), u: 0, spin: 0, left: 0, now: 0, push: [0, 0], F: [0, 0], at: [2, 0], beat: 0, turn: .6, turns: [], mean: 0, amp: 0, show: { ink: 1, pulse: 0 }, pbo: null };
    await g.linked(); await g.first(() => { this.flow(g, 1, 100, 0); g.pass(X.P.ask, X.probe, { uA: X.a.tex[0], uB: X.a.tex[1], uC: X.a.tex[2], uV: X.v.tex[0], uM: X.m.tex[0], uSpin: 0, uAt: X.at }); }); Object.assign(X, { now: 0, turn: .6 });
    for (const t of [X.a, X.b]) { const e = i => W[i] * (3 * CX[i] * Q.u(100) + (4.5 * CX[i] ** 2 - 1.5) * Q.u(100) ** 2); gl.bindFramebuffer(gl.FRAMEBUFFER, t.fb); for (const [k, v] of [[0, [0, 1, 2, 3].map(e)], [1, [4, 5, 6, 7].map(e)], [2, [e(8), 0, Q.u(100), 0]]]) gl.clearBufferfv(gl.COLOR, k, new Float32Array(v)); } X.u = Q.u(100);
    for (const t of [X.m, X.w]) { gl.bindFramebuffer(gl.FRAMEBUFFER, t.fb); gl.clearBufferfv(gl.COLOR, 0, new Float32Array(4)); }
    const pass = N / X.u, all = 46 * pass; let k = 0, t0 = 0; // until the swing is full grown and the dye has filled the tank; on a slow machine, while someone waits, for eight seconds at most
    const go = n => { for (; n > 0; n--, k += 24) this.flow(g, 24, 100, k < 5 * pass ? .8 * Math.sin(Math.PI * k / 5 / pass) : 0); }; X.pace = 1; let some = 3, was = performance.now(), usual = 17;
    while (k < all) { // as much for each frame as the card can do on the side; more of it while someone waits
      const t = performance.now(), here = S.scene === this, gap = t - was; was = t; if (here && !t0) t0 = t; if (here && t - t0 > 8000) break; if (gap < 100) usual += (Math.min(gap, usual * 1.1) - usual) * .1;
      some = gap > (here ? 45 : usual * 1.4) ? Math.max(1, some * .6) : here ? Math.min(20, some * 1.5) : Math.min(8, some + .1); go(Math.floor(some)); this.read(g); on(k / all); await rest(); await turn();
    }
    X.cost = 1; for (let i = 0; i < 2; i++) { const t = performance.now(), n = k; go(6); const f = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush(); do await turn(); while (gl.clientWaitSync(f, 0, 0) === gl.TIMEOUT_EXPIRED); gl.deleteSync(f); X.cost = Math.min(X.cost, (performance.now() - t) / (k - n)); }
  },
  // move the water on by n steps, then the dye by the same time
  flow(g, n, re, spin) {
    const { P } = X, want = Q.u(re); for (let i = 0; i < n; i++) { const u = X.u + (want - X.u) * .02, push = u - X.u; X.u = u; X.spin = spin * u / (N / 2); g.pass(P.step, X.b, { uA: X.a.tex[0], uB: X.a.tex[1], uC: X.a.tex[2], uIn: X.u, uPush: push, uSpin: X.spin });[X.a, X.b] = [X.b, X.a]; }
    g.pass(P.field, X.v, { uC: X.a.tex[2], uSpin: X.spin }); g.pass(P.carry, X.w, { uM: X.m.tex[0], uV: X.v.tex[0], uSteps: n, uDt: n * Q.dt, uGo: n * X.u / N });[X.m, X.w] = [X.w, X.m]; X.now += n * Q.dt; X.turn = (X.turn + X.spin * n) % (2 * Math.PI);
  },
  // readings come back a frame or two late, so nothing has to wait for them
  read(g) {
    const gl = g.gl; if (!X.pbo) { X.pbo = gl.createBuffer(); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, X.pbo); gl.bufferData(gl.PIXEL_PACK_BUFFER, 48, gl.STREAM_READ); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); X.got = new Float32Array(12); }
    if (X.fence) { if (gl.clientWaitSync(X.fence, 0, 0) === gl.TIMEOUT_EXPIRED) return; gl.deleteSync(X.fence); X.fence = null; gl.bindBuffer(gl.PIXEL_PACK_BUFFER, X.pbo); gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, X.got); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      const r = X.got, m = Q.dx / Q.dt, side = r[1] / (.5 * X.u ** 2 * N), t = X.asked; X.F = [r[0] * Q.force, r[1] * Q.force]; X.cd = r[0] / (.5 * X.u ** 2 * N); X.cl = side; X.spot = [r[4] * m, r[5] * m, r[6] * Q.pressure];
      const dt = Math.max(1e-4, t - (X.last ?? t)); X.last = t; const slow = 1 - Math.exp(-dt / 6); X.mean += (side - X.mean) * slow; X.amp += (Math.abs(side - X.mean) - X.amp) * slow; if (X.old < X.mean && side >= X.mean && X.amp > .012) { X.turns.push(t); if (X.turns.length > 4) X.turns.shift(); } X.old = side; const n = X.turns.length; X.beat = X.amp > .012 && n > 2 && t - X.turns[n - 1] < 30 ? (X.turns[n - 1] - X.turns[0]) / (n - 1) : 0; }
    g.pass(X.P.ask, X.probe, { uA: X.a.tex[0], uB: X.a.tex[1], uC: X.a.tex[2], uV: X.v.tex[0], uM: X.m.tex[0], uSpin: X.spin, uAt: X.at }); gl.bindFramebuffer(gl.FRAMEBUFFER, X.probe.fb); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, X.pbo); gl.readPixels(0, 0, 3, 1, gl.RGBA, gl.FLOAT, 0); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); X.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); X.asked = X.now;
  },
  change(id, p, api) { if (id === 'show') { const flat = p.show === 'push'; p.press = +flat; p.sheet = flat || [1, 2, 3].includes(api.S.plate) ? 1 : 0; } if (id === 're') X && (X.turns = []); },
  frame(f, p, api) {
    X.f = f; const { g } = api, { P } = X; const most = clamp(Math.floor(9 / X.cost), 3, 80), due = f.dt * p.rate / Q.dt; X.left += due; if (X.left > most) X.left = most; const n = Math.floor(X.left); if (due > 0) X.pace += (Math.min(1, most / due) - X.pace) * .05; if (n > 0) { X.left -= n; for (let k = n; k > 0; k -= 16) this.flow(g, Math.min(16, k), p.re, p.spin); this.read(g); }
    const ease = 1 - Math.exp(-f.real * 5), S = X.show; S.ink += ((p.show !== 'pulse') - S.ink) * ease; S.pulse += ((p.show === 'pulse') - S.pulse) * ease; const show = [S.ink > .01 ? S.ink : 0, S.pulse > .01 ? S.pulse : 0, 0], beat = .6 * ROD / speed(p.re);
    g.pass(P.dye, X.dye, { uM: X.m.tex[0], uNow: X.now, uBeat: X.hold ??= beat, uShow: show, uThin: .17 }); X.hold += (beat - X.hold) * ease; const gl = g.gl; gl.bindTexture(gl.TEXTURE_2D, X.dye.tex[0].t); gl.generateMipmap(gl.TEXTURE_2D);
    const arrow = [X.cd * 1.1, X.cl * 1.1].map((v, i) => X.push[i] + (v - X.push[i]) * (1 - Math.exp(-f.real * 14))); X.push = arrow.map(v => isFinite(v) ? v : 0);
    g.pass(P.fs, api.post.hdr, { uDye: X.dye.tex[0], uM: X.m.tex[0], uV: X.v.tex[0], uNow: X.now, uBeat: X.hold, uShow: show, uThin: .17 + .4 * p.sheet, uSheet: p.sheet, uPress: p.press, uArrow: p.arrow, uForce: X.push, uTurn: X.turn, uRef: 1 / 3 / (.5 * X.u ** 2), uLamp: 1, uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
  get state() { return X; },
};
const ASK = HEAD + ARRIVE + `uniform sampler2D uV,uM; uniform vec2 uAt; out vec4 o;
void main(){ int k=int(gl_FragCoord.x); vec2 uv=(uAt*${N}.+O+.5)/vec2(Z); if(k==1){ o=textureLod(uV,uv,0.); return; } if(k==2){ o=textureLod(uM,uv,0.); return; }
 vec2 s=vec2(0); float h[9]; for(int y=${Math.floor(C0[1] - N / 2 - 2)};y<=${Math.ceil(C0[1] + N / 2 + 2)};y++)for(int x=${C0[0] - N / 2 - 2};x<=${C0[0] + N / 2 + 2};x++) if(arrive(ivec2(x,y),h)) s+=onRod; o=vec4(s,0,0); }`;
