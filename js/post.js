// Shared finishing chain: temporal anti-aliasing -> depth of field -> bloom -> tone map.
import { HEAD } from './glsl.js';
const TAA = HEAD + `
uniform sampler2D uCur,uHist,uDep; uniform mat4 uPrev; uniform vec2 uRes,uShift,uJit; uniform float uTan,uReset,uBlend; uniform vec3 uEye,uX,uY,uZ; out vec4 o;
vec3 yc(vec3 c){ return vec3(dot(c,vec3(.25,.5,.25)),dot(c,vec3(.5,0,-.5)),dot(c,vec3(-.25,.5,-.25))); }
vec3 cy(vec3 c){ return vec3(c.x+c.y-c.z,c.x+c.z,c.x-c.y-c.z); }
vec3 tm(vec3 c){ c=c.x+c.y+c.z<1e6?max(c,vec3(0)):vec3(0); return c/(1.+max(c.r,max(c.g,c.b))); } vec3 it(vec3 c){ return c/max(1e-4,1.-max(c.r,max(c.g,c.b))); }
vec4 hist(vec2 uv){ vec2 s=uv*uRes,c=floor(s-.5)+.5,f=s-c,w0=f*(-.5+f*(1.-.5*f)),w1=1.+f*f*(-2.5+1.5*f),w2=f*(.5+f*(2.-1.5*f)),w3=f*f*(-.5+.5*f),w12=w1+w2,t0=(c-1.)/uRes,t3=(c+2.)/uRes,t12=(c+w2/w12)/uRes;
 vec4 r=texture(uHist,vec2(t12.x,t0.y))*w12.x*w0.y+texture(uHist,vec2(t0.x,t12.y))*w0.x*w12.y+texture(uHist,t12)*w12.x*w12.y+texture(uHist,vec2(t3.x,t12.y))*w3.x*w12.y+texture(uHist,vec2(t12.x,t3.y))*w12.x*w3.y;
 float w=w12.x*w0.y+w0.x*w12.y+w12.x*w12.y+w3.x*w12.y+w12.x*w3.y; return max(r/w,0.); }
void main(){ ivec2 p=ivec2(gl_FragCoord.xy); vec3 m1=vec3(0),m2=vec3(0),cur=vec3(0); float d=1e30,cw=0.; ivec2 mx=ivec2(uRes)-1;
 for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){ ivec2 q=clamp(p+ivec2(x,y),ivec2(0),mx); vec3 c=yc(tm(texelFetch(uCur,q,0).rgb)); m1+=c; m2+=c*c; d=min(d,texelFetch(uDep,q,0).r);
  vec2 e=vec2(x,y)+uJit; float w=exp(-2.2*dot(e,e)); cur+=c*w; cw+=w; }
 cur/=cw; m1/=9.; m2/=9.; vec3 sg=sqrt(max(m2-m1*m1,0.));
 vec2 n=gl_FragCoord.xy/uRes*2.-1.-uShift; vec3 r=uX*n.x*uTan*uRes.x/uRes.y+uY*n.y*uTan-uZ; d=min(d,1e7); vec4 c=uPrev*vec4(uEye+r*d,1.); vec2 uv=c.xy/c.w*.5+.5;
 float a=uBlend; if(uReset>.5||c.w<=0.||any(lessThan(uv,vec2(0)))||any(greaterThan(uv,vec2(1)))){ o=vec4(it(cy(cur)),d); return; }
 vec3 h=yc(tm(hist(uv).rgb)); vec3 e=1.35*sg+1e-4,dv=(h-m1)/e; float k=max(abs(dv.x),max(abs(dv.y),abs(dv.z))); if(k>1.) h=m1+(h-m1)/k;
 o=vec4(it(cy(mix(h,cur,a))),d); }`;
const DOF = HEAD + `
uniform sampler2D uTex,uDep; uniform vec2 uRes; uniform float uFocus,uAper,uFrame,uMaxR; out vec4 o;
float dz(vec2 q){ return texelFetch(uDep,clamp(ivec2(q),ivec2(0),ivec2(uRes)-1),0).r; }
float coc(float d){ return clamp(uAper*(d-uFocus)/d,-1.,1.)*uMaxR; }
void main(){ vec4 c=texelFetch(uTex,ivec2(gl_FragCoord.xy),0); float R=coc(dz(gl_FragCoord.xy)); vec3 s=c.rgb; float w=1.;
 float a0=6.2832*fract(52.9829189*fract(dot(gl_FragCoord.xy+5.588238*mod(uFrame,64.),vec2(.06711056,.00583715))));
 for(int i=1;i<44;i++){ float r=sqrt(float(i)/44.)*uMaxR,a=a0+2.39996*float(i); vec2 q=gl_FragCoord.xy+r*vec2(cos(a),sin(a)); vec4 t=textureLod(uTex,q/uRes,0.); float k=coc(dz(q));
  if(k>0.&&k>R) k=min(k,max(R,0.)*1.0+0.); float ww=smoothstep(r-1.,r+1.,abs(k))/(1.+.12*k*k)*(1.+.12*R*R); s+=min(t.rgb,vec3(24.))*ww; w+=ww; }
 o=vec4(s/w,1.); }`;
const DOWN = HEAD + `uniform sampler2D uTex; uniform vec2 uPx; uniform float uFirst; out vec4 o;
vec3 g(vec2 u){ vec3 c=texture(uTex,u).rgb; if(uFirst>.5){ float m=max(c.r,max(c.g,c.b)); c*=1./(1.+m*.02); } return c; }
void main(){ vec2 u=gl_FragCoord.xy*uPx*2.; vec2 p=uPx; vec3 a=g(u+p*vec2(-1,-1))+g(u+p*vec2(1,-1))+g(u+p*vec2(-1,1))+g(u+p*vec2(1,1)); vec3 b=g(u+p*vec2(-2,0))+g(u+p*vec2(2,0))+g(u+p*vec2(0,-2))+g(u+p*vec2(0,2)); vec3 c=g(u+p*vec2(-2,-2))+g(u+p*vec2(2,-2))+g(u+p*vec2(-2,2))+g(u+p*vec2(2,2)); o=vec4(a*.125+g(u)*.125+b*.0625+c*.03125,1.); }`;
const UP = HEAD + `uniform sampler2D uTex,uBase; uniform vec2 uPx; uniform float uMix; out vec4 o;
void main(){ vec2 u=gl_FragCoord.xy*uPx*.5; vec2 p=uPx; vec3 s=texture(uTex,u).rgb*4.; s+=2.*(texture(uTex,u+vec2(p.x,0)).rgb+texture(uTex,u-vec2(p.x,0)).rgb+texture(uTex,u+vec2(0,p.y)).rgb+texture(uTex,u-vec2(0,p.y)).rgb); s+=texture(uTex,u+p).rgb+texture(uTex,u-p).rgb+texture(uTex,u+vec2(p.x,-p.y)).rgb+texture(uTex,u+vec2(-p.x,p.y)).rgb; o=vec4(mix(texelFetch(uBase,ivec2(gl_FragCoord.xy),0).rgb,s/16.,uMix),1.); }`;
const OUT = HEAD + `
uniform sampler2D uTex,uBloom; uniform vec2 uRes,uSrc; uniform float uExp,uBloomK,uTone,uGrain,uVig,uFrame,uSharp,uFade; out vec4 o;
vec3 agx(vec3 v){ const mat3 A=mat3(.842479062253094,.0423282422610123,.0423756549057051,.0784335999999992,.878468636469772,.0784336,.0792237451477643,.0791661274605434,.879142973793104);
 const mat3 B=mat3(1.19687900512017,-.0528968517574562,-.0529716355144438,-.0980208811401368,1.15190312990417,-.0980434501171241,-.0990297440797205,-.0989611768448433,1.15107367264116);
 v=A*max(v,1e-10); v=clamp((log2(v)+12.47393)/(4.026069+12.47393),0.,1.); vec3 x2=v*v,x4=x2*x2; v=15.5*x4*x2-40.14*x4*v+31.96*x4-6.868*x2*v+.4298*x2+.1191*v-.00232;
 float l=dot(v,vec3(.2126,.7152,.0722)); v=l+1.25*(pow(max(v,0.),vec3(1.18))-l); return pow(max(B*v,0.),vec3(2.2)); }
vec3 neutral(vec3 c){ float x=min(c.r,min(c.g,c.b)),f=x<.08?x-6.25*x*x:.04; c-=f; float p=max(c.r,max(c.g,c.b)); if(p<.76) return c; float d=.24,n=1.-d*d/(p+d-.76); c*=n/p; return mix(c,vec3(n),1.-1./(.15*(p-n)+1.)); }
vec3 enc(vec3 c){ c=clamp(c,0.,1.); return mix(12.92*c,1.055*pow(c,vec3(1./2.4))-.055,step(.0031308,c)); }
void main(){ vec2 uv=gl_FragCoord.xy/uRes; vec2 p=1./uSrc; vec3 c=texture(uTex,uv).rgb;
 if(uSharp>0.){ vec3 a=texture(uTex,uv+vec2(p.x,0)).rgb,b=texture(uTex,uv-vec2(p.x,0)).rgb,d=texture(uTex,uv+vec2(0,p.y)).rgb,e=texture(uTex,uv-vec2(0,p.y)).rgb; vec3 mn=min(c,min(min(a,b),min(d,e))),mx=max(c,max(max(a,b),max(d,e))); c=clamp(c+uSharp*(c-.25*(a+b+d+e)),mn,mx); }
 c=mix(c,texture(uBloom,uv).rgb,uBloomK)*uExp; vec2 q=uv-.5; c*=1.-uVig*dot(q,q)*1.6; c=uTone>.5?agx(c):neutral(c); c=enc(c)*uFade;
 float g=fract(52.9829189*fract(dot(gl_FragCoord.xy+5.588238*mod(uFrame,64.),vec2(.06711056,.00583715))))-.5; o=vec4(c+g*(1./255.+uGrain),1.); }`;

export class Post {
  constructor(g) { this.g = g; this.P = { taa: g.prog(TAA, undefined, 'taa'), dof: g.prog(DOF, undefined, 'dof'), down: g.prog(DOWN, undefined, 'down'), up: g.prog(UP, undefined, 'up'), out: g.prog(OUT, undefined, 'out') }; }
  size(w, h) {
    const g = this.g; if (this.w === w && this.h === h) return false;
    for (const k of ['hdr', 'a', 'b', 'c']) g.free(this[k]); (this.dn || []).forEach(t => g.free(t)); (this.upT || []).forEach(t => g.free(t));
    this.w = w; this.h = h;
    this.hdr = g.target(w, h, ['RGBA16F', 'R32F'], { depth: true }); this.a = g.target(w, h); this.b = g.target(w, h); this.c = g.target(w, h);
    this.dn = []; this.upT = []; let W = w, H = h;
    for (let i = 0; i < 6 && Math.min(W, H) > 8; i++) { W = W >> 1; H = H >> 1; this.dn.push(g.target(W, H, ['R11'])); if (i < 5) this.upT.push(g.target(W, H, ['R11'])); }
    this.reset = true; return true;
  }
  run(f, look, cw, ch) {
    const g = this.g, { P } = this, res = [this.w, this.h];
    let cur = this.hdr.tex[0];
    if (look.aperture > 0) { g.pass(P.dof, this.c, { uTex: cur, uDep: this.hdr.tex[1], uRes: res, uFocus: look.focus ?? f.dist, uAper: look.aperture, uMaxR: this.h * .016, uFrame: f.frame }); cur = this.c.tex[0]; }
    g.pass(P.taa, this.b, { uCur: cur, uDep: this.hdr.tex[1], uHist: this.a.tex[0], uPrev: f.prevVP, uRes: res, uShift: f.shift, uJit: f.jit, uTan: f.tan, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z, uReset: this.reset ? 1 : 0, uBlend: look.blend ?? .08 });
    [this.a, this.b] = [this.b, this.a]; this.reset = false; const src = this.a.tex[0];
    let t = src; this.dn.forEach((d, i) => { g.pass(P.down, d, { uTex: t, uPx: [1 / t.w, 1 / t.h], uFirst: i ? 0 : 1 }); t = d.tex[0]; });
    for (let i = this.dn.length - 2; i >= 0; i--) { const d = this.upT[i]; g.pass(P.up, d, { uTex: t, uBase: this.dn[i].tex[0], uPx: [1 / t.w, 1 / t.h], uMix: look.spread ?? .6 }); t = d.tex[0]; }
    g.pass(P.out, null, { uTex: src, uBloom: t, uRes: [cw, ch], uSrc: res, uExp: look.exposure ?? 1, uBloomK: look.bloom ?? .04, uTone: look.tone ?? 1, uGrain: look.grain ?? .006, uVig: look.vignette ?? .25, uSharp: look.sharp ?? .25, uFrame: f.frame, uFade: f.fade }, cw, ch);
  }
}
