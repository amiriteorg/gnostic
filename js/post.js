// Shared finishing chain: depth of field at half size -> temporal upsampling -> bloom -> tone map.
// Scenes are drawn small and shifted by part of a pixel each frame; the history buffer, at screen size, adds those frames up into a sharp picture.
import { HEAD } from './glsl.js';
const TAA = HEAD + `
uniform sampler2D uCur,uHist,uDep,uMot; uniform float uMoves; uniform mat4 uPrev; uniform vec2 uRes,uOut,uShift,uJit; uniform float uTan,uReset,uBlend; uniform vec3 uEye,uX,uY,uZ; out vec4 o;
vec3 yc(vec3 c){ return vec3(dot(c,vec3(.25,.5,.25)),dot(c,vec3(.5,0,-.5)),dot(c,vec3(-.25,.5,-.25))); }
vec3 cy(vec3 c){ return vec3(c.x+c.y-c.z,c.x+c.z,c.x-c.y-c.z); }
vec3 tm(vec3 c){ c=c.x+c.y+c.z<1e6?max(c,vec3(0)):vec3(0); return c/(1.+max(c.r,max(c.g,c.b))); } vec3 it(vec3 c){ return c/max(1e-4,1.-max(c.r,max(c.g,c.b))); }
vec4 hist(vec2 uv){ vec2 s=uv*uOut,c=floor(s-.5)+.5,f=s-c,w0=f*(-.5+f*(1.-.5*f)),w1=1.+f*f*(-2.5+1.5*f),w2=f*(.5+f*(2.-1.5*f)),w3=f*f*(-.5+.5*f),w12=w1+w2,t0=(c-1.)/uOut,t3=(c+2.)/uOut,t12=(c+w2/w12)/uOut;
 vec4 r=texture(uHist,vec2(t12.x,t0.y))*w12.x*w0.y+texture(uHist,vec2(t0.x,t12.y))*w0.x*w12.y+texture(uHist,t12)*w12.x*w12.y+texture(uHist,vec2(t3.x,t12.y))*w3.x*w12.y+texture(uHist,vec2(t12.x,t3.y))*w12.x*w3.y;
 float w=w12.x*w0.y+w0.x*w12.y+w12.x*w12.y+w3.x*w12.y+w12.x*w3.y; return max(r/w,0.); }
void main(){ vec2 s=gl_FragCoord.xy/uOut*uRes; ivec2 p=ivec2(s); vec3 m1=vec3(0),m2=vec3(0),cur=vec3(0),easy=vec3(0); float d=1e30,cw=0.,ew=0.,wm=0.,K=2.2*min(uOut.y*uOut.y/(uRes.y*uRes.y),3.2); ivec2 mx=ivec2(uRes)-1,near=clamp(p,ivec2(0),mx);
 for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){ ivec2 q=clamp(p+ivec2(x,y),ivec2(0),mx); vec3 c=yc(tm(texelFetch(uCur,q,0).rgb)); m1+=c; m2+=c*c; float z=texelFetch(uDep,q,0).r; if(z<d){ d=z; near=q; }
  vec2 e=vec2(p+ivec2(x,y))+.5+uJit-s; float w=exp(-K*dot(e,e)); wm=max(wm,w); cur+=c*w; cw+=w; w=exp(-1.15*dot(e,e)); easy+=c*w; ew+=w; }
 cur/=cw; easy/=ew; m1/=9.; m2/=9.; vec3 sg=sqrt(max(m2-m1*m1,0.));
 vec2 n=gl_FragCoord.xy/uOut*2.-1.-uShift; vec3 r=uX*n.x*uTan*uRes.x/uRes.y+uY*n.y*uTan-uZ; d=min(d,1e7); vec4 c=uPrev*vec4(uEye+r*d,1.); vec2 uv=c.xy/c.w*.5+.5; if(uMoves>.5) uv+=texelFetch(uMot,near,0).rg;
 if(uReset>.5||c.w<=0.||any(lessThan(uv,vec2(0)))||any(greaterThan(uv,vec2(1)))){ o=vec4(it(cy(easy)),d); return; }
 float a=uBlend*mix(1.,clamp(wm*1.7,.12,1.),step(1.02,uOut.y/uRes.y)); // a frame counts for little where none of its samples fell near this pixel
 vec3 h=yc(tm(hist(uv).rgb)); vec3 e=1.35*sg+1e-4,dv=(h-m1)/e; float k=max(abs(dv.x),max(abs(dv.y),abs(dv.z))); if(k>1.) h=m1+(h-m1)/k;
 float lost=smoothstep(1.,2.2,k)*step(1.02,uOut.y/uRes.y); // where something moved, the past is no help: lean on this frame, smoothly filtered
 o=vec4(it(cy(mix(h,mix(cur,easy,lost),mix(a,.45,lost)))),d); }`;
const COC = `uniform float uFocus,uAper,uMaxR; float coc(float d){ return clamp(uAper*(d-uFocus)/d,-1.,1.)*uMaxR; }`; // blur radius in scene pixels, negative in front of the focus
const DOF0 = HEAD + COC + `
uniform sampler2D uTex,uDep; uniform vec2 uRes; out vec4 o;
void main(){ ivec2 p=ivec2(gl_FragCoord.xy)*2,mx=ivec2(uRes)-1; vec3 s=vec3(0); float w=0.,R=0.; vec4 k; for(int i=0;i<4;i++){ k[i]=coc(texelFetch(uDep,min(p+ivec2(i&1,i>>1),mx),0).r); if(i==0||abs(k[i])>abs(R)) R=k[i]; }
 // only what is as blurred as the most blurred of the four: light of a sharp edge in here would be spread as widely as what is far behind it
 for(int i=0;i<4;i++){ vec3 c=min(texelFetch(uTex,min(p+ivec2(i&1,i>>1),mx),0).rgb,vec3(24.)); float a=.02+smoothstep(.5,.8,abs(k[i])/max(abs(R),.01)); s+=c*a; w+=a; } o=vec4(s/w,R*.5); }`;
const DOF1 = HEAD + `
uniform sampler2D uTex; uniform float uMaxR,uFrame; out vec4 o;
void main(){ ivec2 z=textureSize(uTex,0); vec4 c=texelFetch(uTex,ivec2(gl_FragCoord.xy),0); float R=c.a; vec3 s=c.rgb; float w=1.,nr=0.;
 float a0=6.2832*fract(52.9829189*fract(dot(gl_FragCoord.xy+5.588238*mod(uFrame,64.),vec2(.06711056,.00583715))));
 for(int i=1;i<26;i++){ float r=sqrt(float(i)/26.)*uMaxR,a=a0+2.39996*float(i); vec4 t=texelFetch(uTex,clamp(ivec2(gl_FragCoord.xy+r*vec2(cos(a),sin(a))),ivec2(0),z-1),0); float k=t.a;
  if(k>0.&&k>R) k=min(k,max(R,0.)); float on=smoothstep(r-1.,r+1.,abs(k)),ww=on/(1.+.48*k*k)*(1.+.48*R*R); s+=t.rgb*ww; w+=ww; if(k<-1.) nr+=on; }
 o=vec4(s/w,min(nr/9.,1.)); }`;
const DOF2 = HEAD + COC + `
uniform sampler2D uTex,uDep,uSoft; uniform vec2 uRes; out vec4 o;
void main(){ ivec2 p=ivec2(gl_FragCoord.xy); vec3 c=texelFetch(uTex,p,0).rgb; float R=abs(coc(texelFetch(uDep,p,0).r)); vec4 b=textureLod(uSoft,gl_FragCoord.xy/uRes,0.); o=vec4(mix(c,b.rgb,max(smoothstep(.9,3.,R),b.a)),1.); }`;
const DOWN = HEAD + `uniform sampler2D uTex; uniform vec2 uPx; uniform float uFirst; out vec4 o;
vec3 g(vec2 u){ vec3 c=texture(uTex,u).rgb; if(uFirst>.5){ float m=max(c.r,max(c.g,c.b)); c*=1./(1.+m*.02); } return c; }
void main(){ vec2 u=gl_FragCoord.xy*uPx*2.; vec2 p=uPx; vec3 a=g(u+p*vec2(-1,-1))+g(u+p*vec2(1,-1))+g(u+p*vec2(-1,1))+g(u+p*vec2(1,1)); vec3 b=g(u+p*vec2(-2,0))+g(u+p*vec2(2,0))+g(u+p*vec2(0,-2))+g(u+p*vec2(0,2)); vec3 c=g(u+p*vec2(-2,-2))+g(u+p*vec2(2,-2))+g(u+p*vec2(-2,2))+g(u+p*vec2(2,2)); o=vec4(a*.125+g(u)*.125+b*.0625+c*.03125,1.); }`;
const UP = HEAD + `uniform sampler2D uTex,uBase; uniform vec2 uPx; uniform float uMix; out vec4 o;
void main(){ vec2 u=gl_FragCoord.xy*uPx*.5; vec2 p=uPx; vec3 s=texture(uTex,u).rgb*4.; s+=2.*(texture(uTex,u+vec2(p.x,0)).rgb+texture(uTex,u-vec2(p.x,0)).rgb+texture(uTex,u+vec2(0,p.y)).rgb+texture(uTex,u-vec2(0,p.y)).rgb); s+=texture(uTex,u+p).rgb+texture(uTex,u-p).rgb+texture(uTex,u+vec2(p.x,-p.y)).rgb+texture(uTex,u+vec2(-p.x,p.y)).rgb; o=vec4(mix(texelFetch(uBase,ivec2(gl_FragCoord.xy),0).rgb,s/16.,uMix),1.); }`;
// The last picture of the scene just left. On the way to larger things it shrinks into the middle of the new scene; on the way to smaller ones
// it grows until the new scene, small at first, has come out of its middle. uJourney: size of the old picture, size of the new one, share of the old, streaking.
const GONE = `uniform sampler2D uOld; uniform vec4 uJourney; uniform vec2 uMid;
float oval(vec2 q,float size){ vec2 e=min(q,1.-q); float t=smoothstep(0.,.3,1.-size); return smoothstep(0.,clamp(1.4*(1.-size),.0001,.2),min(e.x,e.y))*(1.-smoothstep(mix(1.42,.3,t),mix(2.4,1.,t),length((q-uMid)/max(uMid,1.-uMid)))); }
vec3 before(vec2 uv,float n,out float in1){ vec3 s=vec3(0); in1=0.; for(int i=0;i<9;i++){ float z=uJourney.x*exp2(uJourney.w*((float(i)+n)/9.-.5)); vec2 q=uMid+(uv-uMid)/z; float a=oval(q,uJourney.x); s+=texture(uOld,q).rgb*a; in1+=a; } s/=max(in1,1e-4); in1/=9.; return s; }
float grain(vec2 p){ return fract(52.9829189*fract(dot(p,vec2(.06711056,.00583715)))); }`;
const LEFT = HEAD + GONE + `uniform vec2 uRes; uniform vec3 uBack; out vec4 o; void main(){ float k; vec3 c=before(gl_FragCoord.xy/uRes,grain(gl_FragCoord.xy),k); o=vec4(mix(uBack,c,k),1.); }`;
const OUT = HEAD + GONE + `
uniform sampler2D uTex,uBloom; uniform vec2 uRes,uSrc; uniform float uExp,uBloomK,uTone,uGrain,uVig,uFrame,uSharp,uFade; out vec4 o;
vec3 agx(vec3 v){ const mat3 A=mat3(.842479062253094,.0423282422610123,.0423756549057051,.0784335999999992,.878468636469772,.0784336,.0792237451477643,.0791661274605434,.879142973793104);
 const mat3 B=mat3(1.19687900512017,-.0528968517574562,-.0529716355144438,-.0980208811401368,1.15190312990417,-.0980434501171241,-.0990297440797205,-.0989611768448433,1.15107367264116);
 v=A*max(v,1e-10); v=clamp((log2(v)+12.47393)/(4.026069+12.47393),0.,1.); vec3 x2=v*v,x4=x2*x2; v=15.5*x4*x2-40.14*x4*v+31.96*x4-6.868*x2*v+.4298*x2+.1191*v-.00232;
 float l=dot(v,vec3(.2126,.7152,.0722)); v=l+1.25*(pow(max(v,0.),vec3(1.18))-l); return pow(max(B*v,0.),vec3(2.2)); }
vec3 neutral(vec3 c){ float x=min(c.r,min(c.g,c.b)),f=x<.08?x-6.25*x*x:.04; c-=f; float p=max(c.r,max(c.g,c.b)); if(p<.76) return c; float d=.24,n=1.-d*d/(p+d-.76); c*=n/p; return mix(c,vec3(n),1.-1./(.15*(p-n)+1.)); }
vec3 enc(vec3 c){ c=clamp(c,0.,1.); return mix(12.92*c,1.055*pow(c,vec3(1./2.4))-.055,step(.0031308,c)); }
void main(){ vec2 at=gl_FragCoord.xy/uRes,uv=at; if(uJourney.z>0.) uv=clamp(uMid+(at-uMid)/uJourney.y,0.,1.); vec2 p=1./uSrc; vec3 c=texture(uTex,uv).rgb;
 if(uSharp>0.){ vec3 a=texture(uTex,uv+vec2(p.x,0)).rgb,b=texture(uTex,uv-vec2(p.x,0)).rgb,d=texture(uTex,uv+vec2(0,p.y)).rgb,e=texture(uTex,uv-vec2(0,p.y)).rgb; vec3 mn=min(c,min(min(a,b),min(d,e))),mx=max(c,max(max(a,b),max(d,e))); c=clamp(c+uSharp*(c-.25*(a+b+d+e)),mn,mx); }
 c=mix(c,texture(uBloom,uv).rgb,uBloomK)*uExp; vec2 q=uv-.5; c*=1.-uVig*dot(q,q)*1.6; c=uTone>.5?agx(c):neutral(c); c=enc(c)*uFade;
 if(uJourney.z>0.){ float k; vec3 b=before(at,grain(gl_FragCoord.xy),k); float mine=oval(uMid+(at-uMid)/uJourney.y,uJourney.y); c=mix(c,b,k*mix(1.,uJourney.z,mine)); }
 float g=fract(52.9829189*fract(dot(gl_FragCoord.xy+5.588238*mod(uFrame,64.),vec2(.06711056,.00583715))))-.5; o=vec4(c+g*(1./255.+uGrain),1.); }`;

export class Post {
  constructor(g) { this.g = g; this.P = { taa: g.prog(TAA, undefined, 'taa'), dof0: g.prog(DOF0, undefined, 'dof 0'), dof1: g.prog(DOF1, undefined, 'dof 1'), dof2: g.prog(DOF2, undefined, 'dof 2'), down: g.prog(DOWN, undefined, 'down'), up: g.prog(UP, undefined, 'up'), out: g.prog(OUT, undefined, 'out'), left: g.prog(LEFT, undefined, 'left behind') }; this.last = null; this.old = null; }
  // w, h: size a scene is drawn at. W, H: size of the finished picture. Changing only the first keeps the history, so the switch is invisible.
  size(w, h, W, H) {
    const g = this.g;
    if (this.w !== w || this.h !== h) { for (const k of ['hdr', 'c', 'h0', 'h1']) { g.free(this[k]); this[k] = null; } this.w = w; this.h = h; this.hdr = g.target(w, h, ['RGBA16F', 'R32F'], { depth: true }); }
    if (this.W === W && this.H === H) return;
    for (const k of ['a', 'b']) g.free(this[k]); (this.dn || []).forEach(t => g.free(t)); (this.upT || []).forEach(t => g.free(t));
    this.W = W; this.H = H; this.a = g.target(W, H); this.b = g.target(W, H); this.dn = []; this.upT = [];
    for (let i = 0; i < 6 && Math.min(W, H) > 8; i++) { W = W >> 1; H = H >> 1; this.dn.push(g.target(W, H, ['R11'])); if (i < 5) this.upT.push(g.target(W, H, ['R11'])); }
    this.reset = true;
  }
  run(f, look, cw, ch, trip) {
    const g = this.g, { P } = this, res = [this.w, this.h];
    let cur = this.hdr.tex[0];
    if (look.aperture > 0) {
      const hw = this.w + 1 >> 1, hh = this.h + 1 >> 1, R = this.h * .016, L = { uDep: this.hdr.tex[1], uRes: res, uFocus: look.focus ?? f.dist, uAper: look.aperture, uMaxR: R }; this.h0 ??= g.target(hw, hh); this.h1 ??= g.target(hw, hh); this.c ??= g.target(this.w, this.h);
      g.pass(P.dof0, this.h0, { ...L, uTex: cur }); g.pass(P.dof1, this.h1, { uTex: this.h0.tex[0], uMaxR: R / 2, uFrame: f.frame }); g.pass(P.dof2, this.c, { ...L, uTex: cur, uSoft: this.h1.tex[0] }); cur = this.c.tex[0];
    }
    g.pass(P.taa, this.b, { uCur: cur, uDep: this.hdr.tex[1], uHist: this.a.tex[0], uMot: f.motion || cur, uMoves: f.motion ? 1 : 0, uPrev: f.prevVP, uRes: res, uOut: [this.W, this.H], uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uReset: this.reset ? 1 : 0, uBlend: look.blend ?? .08 });
    [this.a, this.b] = [this.b, this.a]; this.reset = false; const src = this.a.tex[0];
    let t = src; this.dn.forEach((d, i) => { g.pass(P.down, d, { uTex: t, uPx: [1 / t.w, 1 / t.h], uFirst: i ? 0 : 1 }); t = d.tex[0]; });
    for (let i = this.dn.length - 2; i >= 0; i--) { const d = this.upT[i]; g.pass(P.up, d, { uTex: t, uBase: this.dn[i].tex[0], uPx: [1 / t.w, 1 / t.h], uMix: look.spread ?? .6 }); t = d.tex[0]; }
    this.show(P.out, { uTex: src, uBloom: t, uRes: [cw, ch], uSrc: [this.W, this.H], uExp: look.exposure ?? 1, uBloomK: look.bloom ?? .04, uTone: look.tone ?? 1, uGrain: look.grain ?? .006, uVig: look.vignette ?? .25, uSharp: look.sharp ?? .25, uFrame: f.frame, uFade: f.fade, ...this.way(trip) }, cw, ch);
  }
  show(P, vals, cw, ch) { this.last = [P, vals]; this.g.pass(P, null, vals, cw, ch); }
  way(trip) { return trip && this.old ? { uOld: this.old.tex[0], uJourney: trip.now, uMid: trip.mid } : { uOld: (this.old || this.a).tex[0], uJourney: [1, 1, 0, 0] }; }
  // Holds on to the picture now on screen, whatever it is made of, so that the next scene can come out of it
  keep(cw, ch) {
    if (!this.last || cw < 2) return false; const { g } = this, { gl } = g, [P, vals] = this.last, T = g.target(cw, ch, ['RGBA8']); g.pass(P, T, vals); g.free(this.old); this.old = T;
    gl.bindTexture(gl.TEXTURE_2D, T.tex[0].t); gl.generateMipmap(gl.TEXTURE_2D); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); this.last = [this.P.left, { ...this.way({ now: [1, 1, 1, 0], mid: [.5, .5] }), uRes: [cw, ch], uBack: [0, 0, 0] }]; return true;
  }
  // The new scene is not ready yet: only the old picture, already on its way
  wait(trip, back, cw, ch) { this.show(this.P.left, { ...this.way(trip), uRes: [cw, ch], uBack: back }, cw, ch); }
  arrived() { this.g.free(this.old); this.old = null; }
}
