// Kerr black hole: every pixel is a light ray integrated backwards through curved spacetime (Kerr-Schild coordinates, G = c = M = 1).
import { HEAD, RAY, NOISE } from '../glsl.js';
import { image } from '../gl.js';
const FS = HEAD + RAY + NOISE + `
uniform sampler2D uSky; uniform float uGain,uA,uRin,uHor,uTpk,uDoppler,uBend,uDisk,uRout,uClock,uSkyK,uGrid; layout(location=0) out vec4 o; layout(location=1) out float od;
float kr(vec3 p){ float a2=uA*uA,b=dot(p,p)-a2; return sqrt(.5*(b+sqrt(b*b+4.*a2*p.y*p.y))); } // spin axis is y
// Rays run from eye to source, so spacetime is time-reversed: spin and gas velocity change sign, and rays cross the horizon smoothly.
// l: null vector, f: Kerr-Schild scalar
void ks(vec3 p,out float f,out vec3 l,out float r){ float a=uA; r=kr(p); float r2=r*r,d=r2+a*a; f=2.*r2*r/(r2*r2+a*a*p.y*p.y)*uBend; l=vec3((r*p.x+a*p.z)/d,p.y/r,(r*p.z-a*p.x)/d); }
float Hm(vec3 p,vec3 k,float E){ float f,r; vec3 l; ks(p,f,l,r); float P=E+dot(l,k); return .5*(dot(k,k)-E*E-f*P*P); }
vec3 dH(vec3 p,vec3 k,float E){ // -dH/dx, analytic
 float a=uA,r=kr(p),r2=r*r,d=r2+a*a,y2=p.y*p.y,S=r2*r2+a*a*y2; vec3 gr=vec3(p.x*r*r2,p.y*r*d,p.z*r*r2)/S; // grad r
 float f=2.*r2*r/S*uBend; vec3 gf=uBend*(6.*r2*gr/S-2.*r2*r/(S*S)*(4.*r2*r*gr+vec3(0,2.*a*a*p.y,0)));
 vec3 l=vec3((r*p.x+a*p.z)/d,p.y/r,(r*p.z-a*p.x)/d); float P=E+dot(l,k);
 vec3 gl=gr*(p.x*k.x/d+p.z*k.z/d-2.*r/d*(l.x*k.x+l.z*k.z)-p.y/r2*k.y)+vec3((r*k.x-a*k.z)/d,k.y/r,(r*k.z+a*k.x)/d); // grad(l.k)
 return .5*gf*P*P+f*P*gl; }
vec3 dX(vec3 p,vec3 k,float E){ float f,r; vec3 l; ks(p,f,l,r); return k-f*(E+dot(l,k))*l; }
vec3 bb(float T){ // blackbody chromaticity (linear sRGB), unit luminance
 T=clamp(T,900.,40000.); float x=T<4000.?(-.2661239e9/T/T/T-.2343589e6/T/T+.8776956e3/T+.17991):(-3.0258469e9/T/T/T+2.1070379e6/T/T+.2226347e3/T+.24039);
 float y=T<2222.?((-1.1063814*x-1.3481102)*x+2.18555832)*x-.20219683:T<4000.?((-.9549476*x-1.37418593)*x+2.09137015)*x-.16748867:((3.081758*x-5.8733867)*x+3.75112997)*x-.37001483;
 vec3 X=vec3(x/y,1.,(1.-x-y)/y); return max(mat3(3.2404542,-.969266,.0556434,-1.5371385,1.8760108,-.2040259,-.4985314,.041556,1.0572252)*X,0.); }
float lum(float T){ return exp(-24000.*(1./T-1./6000.))*(T<900.?0.:1.); } // visible-band brightness of a blackbody (Wien, 600 nm)
float flux(float r){ // relativistic thin-disc profile, normalised near its peak
 float x=sqrt(r),x0=sqrt(uRin); return max(1.-x0/x,0.)/(r*r*r); }
vec4 disk(vec3 p,vec3 k,float E,float fr){ float r=sqrt(max(p.x*p.x+p.z*p.z-uA*uA,0.)); if(r<uRin||r>uRout) return vec4(0);
 float Om=1./(r*sqrt(r)+uA); // prograde orbit
 // photon 4-momentum against the emitter's 4-velocity, u = ut (1, Om x phi)
 vec3 v=Om*vec3(p.z,0.,-p.x); float f,rr; vec3 l; ks(p,f,l,rr); float lv=1.-dot(l,v),q=1.-dot(v,v)-f*lv*lv; if(q<=0.) return vec4(0); float ut=1./sqrt(q);
 float g=1./(ut*(1.+dot(k,v)/E)); g=mix(1.,abs(g),uDoppler);
 float pk=uRin*1.36,T=uTpk*pow(flux(r)/flux(pk),.25);
 float ph=atan(p.z,p.x),n=0.,w=0.; // gas pattern carried round by the orbital shear, two overlapping generations
 for(int i=0;i<2;i++){ float c=uClock/90.+float(i)*.5,age=(fract(c)-.5)*90.,s=floor(c)+float(i)*7.3,a=ph+age*Om; float ww=1.-abs(fract(c)*2.-1.); vec3 q=vec3(cos(a),sin(a),0.)*(2.2+log(r)*1.2); float z=log(r)*9.;
  float t=fbm(vec3(q.xy*1.7,z+s*17.))*.65+fbm(vec3(q.xy*4.3+3.,z*3.1+s*9.))*.45; n+=ww*t; w+=ww; } n/=w;
 float m=smoothstep(.22,.82,n),edge=smoothstep(uRout,uRout*.55,r)*smoothstep(uRin,uRin*1.04,r); T*=.86+.28*m; float To=T*g; float a=edge*mix(.35,1.,m);
 return vec4(bb(To)*lum(To)/lum(uTpk)*(.35+1.3*m)*uGain,a); }
vec3 sky(vec3 d){ vec2 uv=vec2(atan(d.z,d.x)/6.2831853+.5,acos(clamp(d.y,-1.,1.))/PI); vec3 c=textureLod(uSky,uv,0.).rgb; c=max(4.*c*c-.006,0.); return c*uSkyK; }
void main(){ vec3 d=viewRay(gl_FragCoord.xy),p=uEye; float f0,r0; vec3 l0; ks(p,f0,l0,r0);
 // local direction d of an observer at rest -> null momentum
 vec3 v=d-(1.-sqrt(max(1.-f0,0.)))*dot(d,l0)*l0; float b=dot(l0,v),A=1.-f0,vv=dot(v,v),tau=(f0*b+sqrt(max(f0*f0*b*b+A*(vv+f0*b*b),0.)))/A,P0=tau+b; vec3 k=v+f0*P0*l0; float E=tau-f0*P0;
 vec3 col=vec3(0); float tr=1.,depth=1e6,dither=ign(gl_FragCoord.xy); bool in_=false; float R0=length(uEye);
 for(int i=0;i<320;i++){ float r=kr(p); if(r<uHor*1.015){ in_=true; break; } float rr=length(p); if(rr>max(R0*1.3,60.)&&dot(p,k)>0.) break;
  float h=clamp(.085*(r-uHor*.72)*(1.+.02*r),.012,7.)/max(length(k)/E,.6)/E; h=min(h,max(abs(p.y)*.7,.11*r)/E); if(i==0) h*=dither;
  vec3 v1=dX(p,k,E),a1=dH(p,k,E),pm=p+.5*h*v1,km=k+.5*h*a1,v2=dX(pm,km,E),a2=dH(pm,km,E),q=p+h*v2; vec3 kq=k+h*a2;
  if(uDisk>0.&&p.y*q.y<0.){ float t=p.y/(p.y-q.y); vec3 c=mix(p,q,t),kc=mix(k,kq,t); vec4 s=disk(c,kc,E,0.); s*=uDisk; if(s.a>0.){ col+=tr*s.rgb*s.a; tr*=1.-s.a*.96; if(depth>1e5) depth=dot(c-uEye,-uZ); } if(tr<.01) break; }
  p=q; k=kq; }
 if(length(p)<8.&&!in_) in_=true;
 if(!in_&&tr>.01){ vec3 v=normalize(dX(p,k,E)); col+=tr*sky(v); }
 o=vec4(col,1.); od=max(depth,.1); }`;
let X; const isco = a => { const z1 = 1 + Math.cbrt(1 - a * a) * (Math.cbrt(1 + a) + Math.cbrt(1 - a)), z2 = Math.sqrt(3 * a * a + z1 * z1); return 3 + z2 - Math.sqrt((3 - z1) * (3 + z1 + 2 * z2)); };
export { isco };
const M = 4.297e6 * 1476.625, TM = 4.297e6 * 4.925491e-6, RATE = 9; // metres and seconds per GM; GM of time per screen second
const v2 = (r, a) => { const O = 1 / (r ** 1.5 + a), D = r * r - 2 * r + a * a, A = (r * r + a * a) ** 2 - a * a * D, w = 2 * a * r / A; return A * (O - w) / (r * r * Math.sqrt(D)); };
export default {
  id: 'black-hole', name: 'Black hole', field: 'Astrophysics', mag: 11.05, unit: M, title: 'Light that goes round the back', loading: 'Loading the real night sky',
  bg: '#0b0a0a', accent: '#ff7a3c', min: 7, max: 220, cost: .9,
  p: { spin: .9, disk: 1, doppler: 1, bend: 1, temp: 8000, sky: 1 }, look: { tone: 1, exposure: 1.25, bloom: .09, spread: .68, vignette: .2, sharp: .15, blend: .1, grain: .008 },
  plates: [
    { title: 'What you would see', cam: { t: [0, 0, 0], yaw: .6, pitch: .13, dist: 52, fov: 36 }, p: { disk: 1, doppler: 1, bend: 1, spin: .9 },
      text: `<p>A black hole of four million suns, the mass of the one at the centre of our galaxy, circled by a flat disc of glowing gas. There is only one disc here and it is as thin as a record.</p><p>The arch over the top is the <i>far side</i> of that disc. Light leaving it upward is bent over the hole and down into your eye. The strip underneath is the far side again, seen from below.</p>`,
      labels: [{ at: [0, 5.3, 0], text: 'Back of the disc, bent into view', a: -40, l: 70 }] },
    { title: 'One side is brighter', cam: { t: [0, 0, 0], yaw: .6, pitch: .22, dist: 26, fov: 38 }, p: { disk: 1, doppler: 1 },
      text: `<p>The gas at the inner edge orbits at more than half the speed of light. On the side coming toward you, its light is crowded together: brighter and bluer. On the side going away it is stretched: dimmer and redder.</p><p>All of it is reddened again by climbing out of the hole’s gravity. Turn the effect off to see the gas as it looks to itself.</p>` },
    { title: 'The bare hole', cam: { t: [0, 0, 0], yaw: 3.2, pitch: .06, dist: 34, fov: 44, spin: .02 }, p: { disk: 0, spin: .9, sky: 3.6 },
      text: `<p>With no gas, there is nothing to see but the sky behind it, and all of it is there, including the part directly behind the hole.</p><p>The dark disc is not the hole itself. It is every line of sight that ends inside, and it looks more than twice as wide as the horizon. Just outside it, light has circled the hole once, twice, or more before reaching you, so the whole sky repeats in thinner and thinner rings.</p>`,
      controls: ['spin', 'bend'] },
    { title: 'Spin drags space', cam: { t: [0, 0, 0], yaw: .6, pitch: .06, dist: 24, fov: 38 }, p: { disk: 1, spin: .998, doppler: 1, sky: 1 },
      text: `<p>A spinning hole pulls space around with it. Light travelling with the spin can skim closer than light going against it, so the shadow is flattened on one side.</p><p>Slide the spin down and watch the inner edge of the disc retreat. That edge is the last place anything can orbit. Inside it, gas falls in whatever it does.</p>` },
  ],
  controls: [
    { id: 'spin', label: 'Spin', min: 0, max: .998, step: .002, fmt: v => (v * 100).toFixed(1) + '% of maximum' },
    { id: 'temp', label: 'Hottest gas', min: 2500, max: 14000, step: 50, fmt: v => (Math.round(v / 50) * 50).toLocaleString('en-US') + ' K' },
    { id: 'doppler', label: 'Motion and gravity shift the light', options: [[1, 'Yes'], [0, 'No']] },
    { id: 'bend', label: 'Gravity bends light', options: [[1, 'Yes'], [0, 'No']] },
  ],
  clock: `Sped up ${Math.round(RATE * TM)} times`,
  facts: p => { const r = isco(p.spin); return p.disk > .5 ? [['Inner edge of the disc', Math.round(r * M / 1e9) + ' million km'], ['Gas speed there', Math.round(v2(r, p.spin) * 100) + '% of light'], ['One orbit there', Math.round(2 * Math.PI * (r ** 1.5 + p.spin) * TM / 60) + ' minutes']] : [['Horizon, across', Math.round(2 * (1 + Math.sqrt(1 - p.spin ** 2)) * M / 1e9) + ' million km'], ['Mass', '4.3 million suns']]; },
  real: `<p><b>Computed:</b> each pixel is a ray of light traced backwards through the Kerr solution of Einstein’s equations, live on your graphics chip. The shadow, the rings, the disc’s inner edge and its colour shifts all come out of that. Colours are those of a glowing body at the shifted temperature.</p><p><b>Measured:</b> the sky is NASA’s <a href="https://svs.gsfc.nasa.gov/4851">Deep Star Maps</a>, built from the positions and colours of 1.7 billion stars. It is the sky seen from Earth.</p><p><b>Chosen:</b> the disc. The real hole at our galaxy’s centre has only a faint, puffy one. A bright disc would also be hotter, near 100,000 K, and uniformly blue-white. This one is cool enough for your eye to see the shifts.</p><p><b>Invented:</b> the streaks in the gas, which are carried round at the correct orbital speed for each radius. Light-travel delay across the disc is ignored.</p>`,
  async init({ g }, on) { const b = await image('data/sky.jpg', n => on(n / 1.62e6 * .9)); X = { P: g.prog(FS, undefined, 'kerr'), sky: g.tex({ w: b.width, h: b.height, fmt: 'RGBA8', data: b, wrap: 'REPEAT', wrapT: 'CLAMP_TO_EDGE' }), t: 40 }; on(1); },
  frame(f, p, api) {
    X.t += f.dt * RATE; const a = Math.min(p.spin, .998);
    api.g.pass(X.P, api.post.hdr, { uSky: X.sky, uA: a, uRin: isco(a), uHor: 1 + Math.sqrt(1 - a * a), uTpk: p.temp, uDoppler: +p.doppler, uBend: +p.bend, uDisk: +p.disk, uRout: 26, uClock: X.t, uSkyK: 1.0 * p.sky, uGain: 3.2, uRes: [f.w, f.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uFrame: f.frame, uTime: f.time });
  },
};
