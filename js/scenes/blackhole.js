// Kerr black hole: every pixel is a light ray integrated backwards through curved spacetime (Kerr-Schild coordinates, G = c = M = 1).
import { HEAD, RAY, NOISE } from '../glsl.js';
import { image, V } from '../gl.js';
import { isco, trace } from '../kerr.js';
const AROUND = 2048, OUT = 1024, LAST = 3.4; // the pattern in the gas: texels round the hole and outwards, and the logarithm of the largest radius
const GAS = HEAD + NOISE + `out vec4 o; float streaks(float a,float x,float s){ vec3 q=vec3(cos(a),sin(a),0.)*(2.2+x*1.2); float z=x*9.; return fbm(vec3(q.xy*1.7,z+s*17.))*.65+fbm(vec3(q.xy*4.3+3.,z*3.1+s*9.))*.45; }
void main(){ vec2 u=gl_FragCoord.xy/vec2(${AROUND}.,${OUT}.); float a=u.x*6.2831853,x=u.y*${LAST}; o=vec4(streaks(a,x,0.),streaks(a,x,7.3),0.,1.); }`;
const FS = HEAD + RAY + `
uniform sampler2D uSky,uGas; uniform float uFar,uGain,uA,uRin,uHor,uTpk,uDoppler,uBend,uDisk,uRout,uClock,uSkyK,uGrid; layout(location=0) out vec4 o; layout(location=1) out float od;
float kr(vec3 p){ float a2=uA*uA,b=dot(p,p)-a2; return sqrt(.5*(b+sqrt(b*b+4.*a2*p.y*p.y))); } // spin axis is y
// Rays run from eye to source, so spacetime is time-reversed: spin and gas velocity change sign, and rays cross the horizon smoothly.
// l: null vector, f: Kerr-Schild scalar
void ks(vec3 p,out float f,out vec3 l,out float r){ float a=uA; r=kr(p); float r2=r*r,d=r2+a*a; f=2.*r2*r/(r2*r2+a*a*p.y*p.y)*uBend; l=vec3((r*p.x+a*p.z)/d,p.y/r,(r*p.z-a*p.x)/d); }
// How a ray moves on: v is the change of place, a the change of momentum, w the time that passes for someone far away
void on(vec3 p,vec3 k,float E,out vec3 v,out vec3 a,out float w){ float A=uA,r=kr(p),r2=r*r,d=r2+A*A,S=r2*r2+A*A*p.y*p.y; vec3 gr=vec3(p.x*r*r2,p.y*r*d,p.z*r*r2)/S; // grad r
 float f=2.*r2*r/S*uBend; vec3 gf=uBend*(6.*r2*gr/S-2.*r2*r/(S*S)*(4.*r2*r*gr+vec3(0,2.*A*A*p.y,0)));
 vec3 l=vec3((r*p.x+A*p.z)/d,p.y/r,(r*p.z-A*p.x)/d); float P=E+dot(l,k); v=k-f*P*l; w=E+f*P;
 vec3 gl=gr*(p.x*k.x/d+p.z*k.z/d-2.*r/d*(l.x*k.x+l.z*k.z)-p.y/r2*k.y)+vec3((r*k.x-A*k.z)/d,k.y/r,(r*k.z+A*k.x)/d); // grad(l.k)
 a=.5*gf*P*P+f*P*gl; }
vec3 bb(float T){ // blackbody chromaticity (linear sRGB), unit luminance
 T=clamp(T,900.,40000.); float x=T<4000.?(-.2661239e9/T/T/T-.2343589e6/T/T+.8776956e3/T+.17991):(-3.0258469e9/T/T/T+2.1070379e6/T/T+.2226347e3/T+.24039);
 float y=T<2222.?((-1.1063814*x-1.3481102)*x+2.18555832)*x-.20219683:T<4000.?((-.9549476*x-1.37418593)*x+2.09137015)*x-.16748867:((3.081758*x-5.8733867)*x+3.75112997)*x-.37001483;
 vec3 X=vec3(x/y,1.,(1.-x-y)/y); return max(mat3(3.2404542,-.969266,.0556434,-1.5371385,1.8760108,-.2040259,-.4985314,.041556,1.0572252)*X,0.); }
float lum(float T){ return exp(-24000.*(1./T-1./6000.))*(T<900.?0.:1.); } // visible-band brightness of a blackbody (Wien, 600 nm)
float flux(float r){ // relativistic thin-disc profile, normalised near its peak
 float x=sqrt(r),x0=sqrt(uRin); return max(1.-x0/x,0.)/(r*r*r); }
vec4 disk(vec3 p,vec3 k,float E,float late,float wide){ float r=sqrt(max(p.x*p.x+p.z*p.z-uA*uA,0.)); if(r<uRin||r>uRout) return vec4(0);
 float Om=1./(r*sqrt(r)+uA); // prograde orbit
 // photon 4-momentum against the emitter's 4-velocity, u = ut (1, Om x phi)
 vec3 v=Om*vec3(p.z,0.,-p.x); float f,rr; vec3 l; ks(p,f,l,rr); float lv=1.-dot(l,v),q=1.-dot(v,v)-f*lv*lv; if(q<=0.) return vec4(0); float ut=1./sqrt(q);
 float g=1./(ut*(1.+dot(k,v)/E)); g=mix(1.,abs(g),uDoppler);
 float pk=uRin*1.36,T=uTpk*pow(flux(r)/flux(pk),.25);
 // The pattern is carried round at each radius's own speed and winds up, so two generations of it take turns. Light from the far side set out earlier, so it shows the gas as it was then.
 float ph=atan(p.z,p.x)/6.2831853,x=log(r),n=0.,w=0.,lod=log2(max(wide/r*${(OUT / LAST).toFixed(1)},1.)); for(int i=0;i<2;i++){ float c=(uClock-late)/90.+float(i)*.5,s=floor(c),b=c-s,ww=1.-abs(b*2.-1.); vec4 g=textureLod(uGas,vec2(ph+(b-.5)*90.*Om/6.2831853+s*.381966,x/${LAST}),lod); n+=ww*(i==0?g.r:g.g); w+=ww; } n/=w;
 float m=smoothstep(.22,.82,n),edge=smoothstep(uRout,uRout*.55,r)*smoothstep(uRin,uRin*1.04,r); T*=.86+.28*m; float To=T*g; float a=edge*mix(.35,1.,m);
 return vec4(bb(To)*lum(To)/lum(uTpk)*(.35+1.3*m)*uGain,a); }
vec3 sky(vec3 d){ vec2 uv=vec2(atan(d.z,d.x)/6.2831853+.5,acos(clamp(d.y,-1.,1.))/PI); vec3 c=textureLod(uSky,uv,0.).rgb; c=max(4.*c*c-.006,0.); return c*uSkyK; }
void main(){ vec3 d=viewRay(gl_FragCoord.xy),p=uEye; float f0,r0; vec3 l0; ks(p,f0,l0,r0);
 // local direction d of an observer at rest -> null momentum
 vec3 v=d-(1.-sqrt(max(1.-f0,0.)))*dot(d,l0)*l0; float b=dot(l0,v),A=1.-f0,vv=dot(v,v),tau=(f0*b+sqrt(max(f0*f0*b*b+A*(vv+f0*b*b),0.)))/A,P0=tau+b; vec3 k=v+f0*P0*l0; float E=tau-f0*P0;
 vec3 col=vec3(0); float tr=1.,depth=1e6,dither=ign(gl_FragCoord.xy); bool in_=false; float R0=length(uEye);
 float past=0.,px=uTan*2./uRes.y; // time since the light left, and the width of a pixel at distance 1
 for(int i=0;i<160;i++){ float r=kr(p); if(r<uHor*1.015){ in_=true; break; } float rr=length(p); if(rr>max(R0*1.3,60.)&&dot(p,k)>0.) break;
  float h=clamp(.26*(r-uHor*.72)*(1.+.02*r),.012,21.)/max(length(k)/E,.6)/E; h=min(h,max(abs(p.y)*1.2,.28*r)/E); if(i==0) h*=dither;
  vec3 v1,v2,v3,v4,a1,a2,a3,a4; float w1,w2,w3,w4; on(p,k,E,v1,a1,w1); on(p+.5*h*v1,k+.5*h*a1,E,v2,a2,w2); on(p+.5*h*v2,k+.5*h*a2,E,v3,a3,w3); on(p+h*v3,k+h*a3,E,v4,a4,w4); // four looks ahead for each step
  vec3 q=p+h/6.*(v1+2.*v2+2.*v3+v4),kq=k+h/6.*(a1+2.*a2+2.*a3+a4); float dt=h/6.*(w1+2.*w2+2.*w3+w4);
  if(uDisk>0.&&p.y*q.y<0.){ float t=p.y/(p.y-q.y); vec3 A=2.*(p-q)+h*(v1+v4),B=3.*(q-p)-h*(2.*v1+v4); for(int n=0;n<2;n++) t-=(((A.y*t+B.y)*t+h*v1.y)*t+p.y)/((3.*A.y*t+2.*B.y)*t+h*v1.y); t=clamp(t,0.,1.); // where the curved path meets the disc
   vec3 c=((A*t+B)*t+h*v1)*t+p,kc=mix(k,kq,t); vec4 s=disk(c,kc,E,past+dt*t-uFar,length(c-uEye)*px); s*=uDisk; if(s.a>0.){ col+=tr*s.rgb*s.a; tr*=1.-s.a*.96; if(depth>1e5) depth=dot(c-uEye,-uZ); } if(tr<.01) break; }
  p=q; k=kq; past+=dt; }
 if(length(p)<8.&&!in_) in_=true;
 if(!in_&&tr>.01){ vec3 v,a; float w; on(p,k,E,v,a,w); col+=tr*sky(normalize(v)); }
 o=vec4(col,1.); od=max(depth,.1); }`;
let X;
const M = 4.297e6 * 1476.625, TM = 4.297e6 * 4.925491e-6, RATE = 9; // metres and seconds per GM; GM of time per screen second
const v2 = (r, a) => { const O = 1 / (r ** 1.5 + a), D = r * r - 2 * r + a * a, A = (r * r + a * a) ** 2 - a * a * D, w = 2 * a * r / A; return A * (O - w) / (r * r * Math.sqrt(D)); };
export default {
  id: 'black-hole', name: 'Black hole', field: 'Astrophysics', mag: 11.05, unit: M, title: 'Light that goes round the back', loading: 'Loading the real night sky',
  bg: '#0b0a0a', accent: '#ff7a3c', min: 7, max: 220,
  p: { spin: .9, disk: 1, doppler: 1, bend: 1, temp: 8000, sky: 1 }, look: { tone: 1, exposure: 1.25, bloom: .09, spread: .68, vignette: .2, sharp: .15, blend: .1, grain: .008 },
  plates: [
    { title: 'What you would see', cam: { t: [0, 0, 0], yaw: .6, pitch: .13, dist: 52, fov: 36 }, p: { disk: 1, doppler: 1, bend: 1, spin: .9 },
      labels: [{ at: [0, 5.3, 0], text: 'Back of the disc, bent into view', a: -40, l: 70, when: p => p.bend > .9 }] },
    { title: 'One side is brighter', cam: { t: [0, 0, 0], yaw: .6, pitch: .22, dist: 26, fov: 38 }, p: { disk: 1, doppler: 1 } },
    { title: 'The bare hole', cam: { t: [0, 0, 0], yaw: 3.2, pitch: .06, dist: 34, fov: 44, spin: .02 }, p: { disk: 0, spin: .9, sky: 3.6 },
      controls: ['spin', 'bend'] },
    { title: 'Spin drags space', cam: { t: [0, 0, 0], yaw: .6, pitch: .06, dist: 24, fov: 38 }, p: { disk: 1, spin: .998, doppler: 1, sky: 1 } },
  ],
  controls: [
    { id: 'spin', label: 'Spin', min: 0, max: .998, step: .002, fmt: v => (v * 100).toFixed(1) + '% of maximum' },
    { id: 'temp', label: 'Hottest gas', min: 2500, max: 14000, step: 50, fmt: v => (Math.round(v / 50) * 50).toLocaleString('en-US') + ' K' },
    { id: 'doppler', label: 'Motion and gravity shift the light', options: [[1, 'Yes'], [0, 'No']] },
    { id: 'bend', label: 'Gravity bends light', options: [[1, 'Yes'], [0, 'No']] },
  ],
  clock: `Sped up ${Math.round(RATE * TM)} times`,
  facts: p => { const r = isco(p.spin); return p.disk > .5 ? [['Inner edge of the disc', Math.round(r * M / 1e9) + ' million km'], ['Gas speed there', Math.round(v2(r, p.spin) * 100) + '% of light'], ['One orbit there', Math.round(2 * Math.PI * (r ** 1.5 + p.spin) * TM / 60) + ' minutes']] : [['Horizon, across', Math.round(2 * (1 + Math.sqrt(1 - p.spin ** 2)) * M / 1e9) + ' million km'], ['Mass', '4.3 million suns']]; },
  real: `<p><b>Computed:</b> each pixel is a ray of light traced backwards through the Kerr solution of Einstein’s equations, live on your graphics chip. The shadow, the rings, the disc’s inner edge and its colour shifts all come out of that. Colours are those of a glowing body at the shifted temperature.</p><p><b>Measured:</b> the sky is NASA’s <a href="https://svs.gsfc.nasa.gov/4851">Deep Star Maps</a>, built from the positions and colours of 1.7 billion stars. It is the sky seen from Earth.</p><p><b>Chosen:</b> the disc. The real hole at our galaxy’s centre has only a faint, puffy one. A bright disc would also be hotter, near 100,000 K, and uniformly blue-white. This one is cool enough for your eye to see the shifts.</p><p><b>Invented:</b> the streaks in the gas. They are carried round at the correct orbital speed for each radius, and each is shown where it was when its light set out.</p>`,
  hint: 'Drag to turn, scroll to zoom. Click anywhere to trace that light back to where it came from.',
  what(ndc, p, api) {
    const f = api.S.f, d = api.ray(ndc), at = V.add(f.eye, V.mul(d, f.dist)), a = Math.min(p.spin, .998); if (+p.bend < .5) return null; const t = trace(f.eye, d, a, p.disk > .5 ? [isco(a), 26] : null), deg = Math.round(t.turn * 180 / Math.PI), bent = deg < 1 ? 'It came to you almost straight.' : `It bent by ${deg}° on its way to you${deg > 300 ? ', right round the hole' : ''}.`;
    if (t.end === 'hole') return { at, name: 'Darkness', text: 'Followed back, this line of sight ends inside the hole. No light can come from there.' }; if (t.end === 'sky') return { at, name: 'Starlight', text: bent };
    const far = V.dot(t.at, f.z) < 0; return { at, name: `Gas ${Math.round(t.r * M / 1e9)} million kilometres from the centre`, text: `On the ${far ? 'far' : 'near'} side, seen from ${t.above === f.eye[1] > 0 ? 'above' : 'below'}, moving at ${Math.round(v2(t.r, a) * 100)}% of the speed of light. ${bent}` }; },
  async init({ g }, on, rest) { const b = await g.picture(await image('data/sky.jpg', n => on(n / 1.62e6 * .9)), { wrap: 'REPEAT' }, rest); const gl = g.gl, gas = g.target(AROUND, OUT, ['RGBA8']), draw = g.prog(GAS, undefined, 'gas'); await g.linked(); g.pass(draw, gas); gl.bindTexture(gl.TEXTURE_2D, gas.tex[0].t); gl.generateMipmap(gl.TEXTURE_2D); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT); X = { P: g.prog(FS, undefined, 'kerr'), gas: gas.tex[0], sky: b, t: 40 }; on(1); },
  frame(f, p, api) {
    X.t += f.dt * RATE; const a = Math.min(p.spin, .998);
    api.g.pass(X.P, api.post.hdr, { uSky: X.sky, uGas: X.gas, uFar: f.dist, uA: a, uRin: isco(a), uHor: 1 + Math.sqrt(1 - a * a), uTpk: p.temp, uDoppler: +p.doppler, uBend: +p.bend, uDisk: +p.disk, uRout: 26, uClock: X.t, uSkyK: 1.0 * p.sky, uGain: 3.2, uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
};
