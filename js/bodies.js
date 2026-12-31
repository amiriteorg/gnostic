// Ray-traced spheres and rounded cones, and skins made of triangles; deferred shading with shadow map and two-scale ambient occlusion.
import { HEAD } from './glsl.js';
import { M, V } from './gl.js';

const VS = (chunk, attrs, kind, shadow) => `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
${attrs}
uniform mat4 uProj; uniform mat4 uView; uniform float uPx; ${shadow ? '' : 'uniform mat4 uPrev; flat out vec2 vMv;'}
${kind === 'rock' ? 'flat out mat3 vTurn; flat out vec4 vForm; flat out float vLod; mat3 gTurn=mat3(1); vec4 gForm=vec4(1,0,0,0);' : ''}
flat out vec3 vA; flat out vec4 vAlb; flat out vec4 vMat; out vec3 vP; ${kind === 'cone' ? 'flat out vec3 vB; flat out vec2 vR;' : 'flat out float vR;'}
struct Body { vec3 a; float ra; vec3 b; float rb; vec3 color; float emit; float metal; vec3 was; };
${chunk}
void main(){
  Body B; B.b=vec3(0); B.rb=0.; B.color=vec3(.7); B.emit=0.; B.metal=0.; B.was=vec3(1e9); body(B);
  if(B.ra<=0.){ gl_Position=vec4(2.,2.,2.,1.); return; }
  vec3 a=(uView*vec4(B.a,1.)).xyz; float cov=1.;
  ${shadow ? '' : 'vMv=vec2(0); if(B.was.x<1e8){ vec4 q=uPrev*vec4(B.was,1.),r=uPrev*vec4(B.a,1.); vMv=(q.xy/q.w-r.xy/r.w)*.5; }'}
${kind === 'cone' ? `
  vec3 b=(uView*vec4(B.b,1.)).xyz; float ra=B.ra,rb=B.rb;
  ${shadow ? '' : 'float ma=uPx*max(-a.z,0.),mb=uPx*max(-b.z,0.); cov=sqrt(clamp((ra+rb)/(max(ra,ma)+max(rb,mb)),0.,1.)); ra=max(ra,ma); rb=max(rb,mb);'}
  vec3 d=b-a; float L=length(d); d=L>1e-6?d/L:vec3(0,1,0); vec3 s=normalize(abs(d.z)<.9?cross(d,vec3(0,0,1)):cross(d,vec3(1,0,0))),u=cross(s,d); float R=max(ra,rb);
  int i=gl_VertexID; const int T[36]=int[36](0,1,3,0,3,2,4,6,7,4,7,5,0,4,5,0,5,1,2,3,7,2,7,6,0,2,6,0,6,4,1,5,7,1,7,3); int c=T[i];
  float k=float(c&1)*2.-1.,m=float((c>>1)&1)*2.-1.; bool top=(c>>2)==1; vec3 p=top?b+d*rb+(s*k+u*m)*R:a-d*ra+(s*k+u*m)*R;
  vA=a; vB=b; vR=vec2(ra,rb); vP=p; gl_Position=uProj*vec4(p,1.);` : shadow ? `
  vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; vA=a; vR=B.ra; vP=a+vec3(q*B.ra,B.ra); gl_Position=uProj*vec4(vP,1.);` : `
  vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.; float r=B.ra,d2=dot(a,a);
  float mr=uPx*max(-a.z,0.); cov=min(1.,r/max(r,mr)); r=max(r,mr);
  if(a.z>-r*.2||d2<r*r*1.02){ gl_Position=vec4(2.,2.,2.,1.); return; }
  float d=sqrt(d2); vec3 n=a/d,s=normalize(cross(n,vec3(0,1,0))),u=cross(s,n); float k=r*d/sqrt(d2-r*r);
  vA=a; vR=r; vP=(a+(s*q.x+u*q.y)*k)*(1.-r/d); gl_Position=uProj*vec4(vP,1.);`}
${kind === 'rock' ? `  vTurn=transpose(mat3(uView)*gTurn); vForm=gForm; vLod=${shadow ? '1.' : 'uPx*max(-a.z,0.)/B.ra'};\n` : ''}  vAlb=vec4(B.color,cov); vMat=vec4(B.emit,B.metal,0.,0.);
}`;
const CONE = `
bool hit(vec3 ro,vec3 rd,vec3 pa,vec3 pb,float ra,float rb,out float t,out vec3 n){
  vec3 ba=pb-pa,oa=ro-pa,ob=ro-pb; float rr=ra-rb,m0=dot(ba,ba),m1=dot(ba,oa),m2=dot(ba,rd),m3=dot(rd,oa),m5=dot(oa,oa),m6=dot(ob,rd),m7=dot(ob,ob);
  float d2=m0-rr*rr,k2=d2-m2*m2,k1=d2*m3-m1*m2+m2*rr*ra,k0=d2*m5-m1*m1+m1*rr*ra*2.-m0*ra*ra,h=k1*k1-k0*k2;
  if(d2>0.&&h>=0.){ t=(-sqrt(h)-k1)/k2; float y=m1-ra*rr+t*m2; if(y>0.&&y<d2){ n=normalize(d2*(oa+t*rd)-ba*y); return t>0.; } }
  float h1=m3*m3-m5+ra*ra,h2=m6*m6-m7+rb*rb; t=1e20; if(h1>0.){ float s=-m3-sqrt(h1); if(s>0.){ t=s; n=(oa+t*rd)/ra; } } if(h2>0.){ float s=-m6-sqrt(h2); if(s>0.&&s<t){ t=s; n=(ob+t*rd)/rb; } }
  return t<1e19; }`;
// Rough blocks: the ray is followed in small steps down to a surface whose height over a ball is read from a map of all directions. vTurn turns and squeezes. Bodies come 1.3 times too large, to leave room for bumps, which reach out to 1.14 times.
const ROCK = `
uniform samplerCube uRock; flat in mat3 vTurn; flat in vec4 vForm; flat in float vLod; float pit;
float high(vec3 d,float l){ return dot(textureLod(uRock,d,l),vForm); }
bool rock(vec3 ro,vec3 rd,vec3 c,float R,out vec3 p,out vec3 n){ float k=R/1.3,b=dot(rd,c-ro),q0=dot(c-ro,c-ro),h=b*b-q0+R*R; pit=0.; if(h<0.) return false;
 if(vLod>.14){ h=b*b-q0+k*k; if(h<0.) return false; p=ro+rd*(b-sqrt(h)); n=(p-c)/k; vec3 d=normalize(vTurn*n); n=normalize(n+1.6*((textureLod(uRock,d,4.).xyz-.95)*vTurn)); return true; } // a few pixels across: a ball will do
 vec3 o=vTurn*(ro-c),w=vTurn*rd,x,d; float qa=dot(w,w),qb=dot(o,w),qc=qb*qb-qa*(dot(o,o)-1.3*k*k); if(qc<0.) return false; qc=sqrt(qc); float t=(-qb-qc)/qa,e=(qc-qb)/qa,l=0.,m=0.,lod=clamp(log2(vLod*165.),0.,5.); bool on=false; for(int i=0;i<STEPS;i++){ x=o+w*t; l=length(x); d=x/l; m=k*high(d,lod); if(l-m<.004*k){ on=true; break; } t+=max((l-m)*.62,.006*k); if(t>e) return false; } if(!on&&l>m*1.03) return false;
 p=ro+rd*t; vec3 a=normalize(abs(d.y)<.9?cross(d,vec3(0,1,0)):cross(d,vec3(1,0,0))),q=cross(d,a); float g=.012*exp2(lod*.7),h0=high(d,lod); n=normalize((d-(a*(high(normalize(d+a*g),lod)-h0)+q*(high(normalize(d+q*g),lod)-h0))/(g*h0))*vTurn); pit=clamp((high(d,3.5)-h0)*9.,-1.,1.); return true; }`;
// A skin is an ordinary mesh. The scene gives each point its place, direction and the thickness of the thread it belongs to, so that threads thinner than a pixel stay visible.
const SKIN = (chunk, attrs, shadow) => `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
${attrs}
uniform mat4 uProj; uniform mat4 uView; uniform float uPx; float fade=0.; out vec3 vO; out vec3 vN; out vec3 vP; out vec4 vAlb; out float vEmit;
${chunk}
void main(){ vec3 p,n,c; float r,e; skin(p,n,r,c,e); vec3 q=(uView*vec4(p,1.)).xyz,m=mat3(uView)*n; float mr=uPx*max(-q.z,0.); ${shadow ? '' : 'q+=m*max(0.,mr-r);'} vO=p; vN=m; vP=q; vAlb=vec4(c,r<=0.?0.:sqrt(min(1.,r/max(mr,1e-9)))*(1.-fade)); vEmit=e; gl_Position=r<=0.?vec4(2.,2.,2.,1.):uProj*vec4(q,1.); }`;
const SKINFS = shadow => HEAD + (shadow ? 'void main(){}' : `in vec3 vO,vN,vP; in vec4 vAlb; in float vEmit; uniform mat4 uView; uniform float uGrain,uPx; layout(location=0) out vec4 g0; layout(location=1) out vec4 g1; layout(location=2) out float g2; layout(location=3) out vec2 g3;
float h3(vec3 p){ p=fract(p*.3183+.1); p*=17.; return fract(p.x*p.y*p.z*(p.x+p.y+p.z)); }
float nz(vec3 x){ vec3 i=floor(x),f=fract(x); f=f*f*(3.-2.*f); return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x),mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x),f.y),mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x),mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x),f.y),f.z); }
void main(){ vec3 n=normalize(vN); float px=uPx*-vP.z; if(uGrain>0.){ vec3 e=vec3(0); float s=1.1,a=1.; for(int i=0;i<3;i++){ float k=a*clamp(1.-px*s*2.5,0.,1.); if(k>0.){ vec3 q=vO*s+float(i)*7.3; float c=nz(q); e+=k*(vec3(nz(q+vec3(.3,0,0)),nz(q+vec3(0,.3,0)),nz(q+vec3(0,0,.3)))-c); } s*=2.7; a*=.75; } n=normalize(n-uGrain*mat3(uView)*e); }
 g0=vAlb; g1=vec4(n,vEmit); g2=-vP.z; g3=vec2(0); }`);
// Quads sit on the near side of each sphere, so the depth written is never nearer than the quad. Where the browser lets us promise that, hidden atoms are skipped before any work is done.
const FS = (kind, shadow, early) => (early && kind !== 'cone' ? HEAD.replace('es\n', 'es\n#extension GL_EXT_conservative_depth : require\n') + 'layout(depth_greater) out highp float gl_FragDepth;\n' : HEAD) + `
flat in vec3 vA; flat in vec4 vAlb; flat in vec4 vMat; in vec3 vP; ${kind === 'cone' ? 'flat in vec3 vB; flat in vec2 vR;' : 'flat in float vR;'} uniform mat4 uProj;
${shadow ? '' : 'layout(location=0) out vec4 g0; layout(location=1) out vec4 g1; layout(location=2) out float g2; layout(location=3) out vec2 g3; flat in vec2 vMv;'}
${kind === 'cone' ? CONE : kind === 'rock' ? ROCK.replace('STEPS', shadow ? '10' : '22') : ''}
void main(){ vec3 p,n;
${kind === 'rock' ? (shadow ? 'if(!rock(vec3(vP.xy,vA.z+2.*vR),vec3(0,0,-1),vA,vR,p,n)) discard;' : 'if(!rock(vec3(0),normalize(vP),vA,vR,p,n)) discard;') : shadow ? (kind === 'cone' ? 'float t; if(!hit(vec3(vP.xy,vA.z+1e3),vec3(0,0,-1),vA,vB,vR.x,vR.y,t,n)) discard; p=vec3(vP.xy,vA.z+1e3-t);' : 'vec2 q=vP.xy-vA.xy; float h=vR*vR-dot(q,q); if(h<0.) discard; p=vec3(vP.xy,vA.z+sqrt(h));')
    : (kind === 'cone' ? 'float t; vec3 rd=normalize(vP); if(!hit(vec3(0),rd,vA,vB,vR.x,vR.y,t,n)) discard; p=rd*t;' : 'vec3 rd=normalize(vP); float b=dot(rd,vA),h=b*b-dot(vA,vA)+vR*vR; if(h<0.) discard; p=rd*(b-sqrt(h)); n=(p-vA)/vR;')}
 vec4 c=uProj*vec4(p,1.); gl_FragDepth=c.z/c.w*.5+.5;
${shadow ? '' : kind === 'rock' ? ' vec3 dirt=mix(vec3(1),vec3(.90,.82,.73),max(pit,0.))*(1.+.05*max(-pit,0.)); g0=vec4(vAlb.rgb*dirt,vAlb.a);' : ' g0=vAlb;'}${shadow ? '' : ' g1=vec4(n,vMat.y>0.?-vMat.y:vMat.x); g2=-p.z; g3=vMv;'} }`;

const PLAIN = `vec3 back(vec2 uv,out float d){ d=1e6; return bg(uv); } vec3 fill(vec3 n){ return mix(uGround,uSky,n.y*.5+.5)*uSkyK; }`; // what stands behind the bodies, and the soft light on a surface facing n
const SHADE = (pre, own) => HEAD + (pre ? '#define PRE\n' : '') + `
uniform sampler2D g0,g1,g2,gO; uniform float uBlur; uniform sampler2DShadow uShadow; uniform mat4 uLightVP; uniform mat3 uVM; uniform vec2 uRes,uShift,uJit; uniform float uTan,uFrame,uR1,uR2,uAO,uSoft,uRough,uSpec,uFog0,uFog1,uEasy,uKeyK,uSkyK,uEdge,uWrap,uOut; uniform vec3 uEye,uX,uY,uZ,uKey,uKeyC,uSky,uGround,uBg0,uBg1; uniform float uBgR;
#ifdef PRE
layout(location=0) out vec4 o; float od;
#else
layout(location=0) out vec4 o; layout(location=1) out float od;
#endif
vec3 bg(vec2 uv){ vec2 q=(uv-.5-uShift*.5)*vec2(uRes.x/uRes.y,1.); return mix(uBg0,uBg1,smoothstep(0.,1.,length(q-vec2(0,.05))*uBgR)); }
${own || PLAIN}
vec3 vpos(vec2 px,float z){ vec2 n=(px+uJit)/uRes*2.-1.-uShift; return vec3(n.x*uTan*uRes.x/uRes.y,n.y*uTan,-1.)*z; }
float ign(vec2 p){ return fract(52.9829189*fract(dot(p,vec2(.06711056,.00583715)))); }
float ao(vec3 P,vec3 N,float R,float ph,int n){ float rp=min(R*uRes.y*.5/(uTan*-P.z),uRes.y*.35),s=0.; float R2=R*R; if(rp<1.) return 1.;
 for(int i=0;i<n;i++){ float a=(float(i)+ph)/float(n),r=a*rp+1.,t=(float(i)+ph)*2.39996+ph*6.2832; vec2 q=gl_FragCoord.xy+r*vec2(cos(t),sin(t)); if(q.x<0.||q.y<0.||q.x>=uRes.x||q.y>=uRes.y) continue;
  float z=texelFetch(g2,ivec2(q),0).r; if(z<=0.) continue; vec3 v=vpos(floor(q)+.5,z)-P; float vv=dot(v,v),vn=dot(v,N); float f=max(R2-vv,0.); s+=f*f*f*max((vn-.012*R)/(vv+.01*R2),0.); }
 return max(0.,1.-s*6.5/(R2*R2*R*float(n))); }
void main(){ ivec2 p=ivec2(gl_FragCoord.xy); float z=texelFetch(g2,p,0).r; vec2 uv=gl_FragCoord.xy/uRes; vec4 a=texelFetch(g0,p,0); float far=1e6; vec3 B=vec3(0);
#ifndef PRE
 if(z<=0.||a.a<1.||z>uFog0) B=back(uv,far);
#endif
 if(z<=0.){ o=vec4(B,1.); od=far; return; }
 vec4 m=texelFetch(g1,p,0); vec3 N=normalize(m.xyz),P=vpos(gl_FragCoord.xy,z),W=normalize(-P); vec3 alb=a.rgb*a.rgb; float metal=m.w<0.?1.:0.,rough=m.w<0.?-m.w:uRough;
 int bx=(p.x^p.y)&3,by=p.y&3; float tile=float(((bx&1)<<3)|((by&1)<<2)|(bx&2)|(by>>1)); // 4x4 tile of 16 even steps, averaged exactly by the filter
 float ph=fract((uBlur>0.?(tile+.5)/16.:ign(gl_FragCoord.xy))+.61803399*mod(uFrame,64.));
 float A=1.,sh=0.; bool easy=z>uEasy;
#ifndef PRE
 if(uBlur>0.){ float w=0.; A=0.; for(int j=-2;j<2;j++) for(int i=-2;i<2;i++){ vec4 c=texelFetch(gO,clamp(p+ivec2(i,j),ivec2(0),ivec2(uRes)-1),0); float k=c.z<=0.?0.:exp(-abs(c.z-z)/uBlur); A+=c.x*k; sh+=c.y*k; w+=k; } A/=max(w,1e-4); sh/=max(w,1e-4); } else
#endif
 A=mix(1.,easy?ao(P,N,uR2,ph,8):ao(P,N,uR1,ph,9)*ao(P,N,uR2,fract(ph*7.13+.3),12),uAO); // what stands far behind gets fewer samples
 vec3 wn=N*uVM,wp=uEye+P*uVM; vec4 L=uLightVP*vec4(wp+wn*uSoft*.35,1.); vec3 l=L.xyz*.5+.5; float t0=ph*6.2832;
#ifndef PRE
 if(uBlur<=0.)
#endif
 if(all(greaterThan(l,vec3(0)))&&all(lessThan(l,vec3(1)))){ int ns=easy?4:12; float fs=float(ns); for(int i=0;i<ns;i++){ float r=sqrt((float(i)+.5)/fs),t=t0+2.39996*float(i); sh+=texture(uShadow,vec3(l.xy+r*vec2(cos(t),sin(t))*uSoft*.5*length(vec3(uLightVP[0][0],uLightVP[1][0],uLightVP[2][0])),l.z-.0006)); } sh/=fs; } else sh=uOut;
#ifdef PRE
 o=vec4(A,sh,z,1.); return;
#endif
 vec3 K=uVM*uKey,H=normalize(K+W); float nl=dot(N,K),d=max(0.,(nl+uWrap)/(1.+uWrap)),nv=max(dot(N,W),.02),nh=max(dot(N,H),0.),vh=max(dot(W,H),0.);
 float al=rough*rough,D=al*al/(PI*pow(nh*nh*(al*al-1.)+1.,2.)),k=al*.5,G=1./((max(nl,0.)*(1.-k)+k)*(nv*(1.-k)+k)*4.); vec3 F0=mix(vec3(.04)*uSpec,alb,metal),F=F0+(1.-F0)*pow(1.-vh,5.);
 vec3 amb=fill(wn); vec3 mb=max(vec3(A),((alb*2.0404-.3324)*A+(-4.7951*alb+.6417))*A*A+(2.7552*alb+.6903)*A*A); mb=mix(vec3(A),clamp(mb,0.,1.),.7);
 vec3 c=alb*(1.-metal)*(uKeyC*uKeyK*d*mix(vec3(sh),pow(vec3(sh),vec3(1.)-.35*alb),.6)+amb*mb);
 c+=D*G*F*max(nl,0.)*uKeyC*uKeyK*sh*PI*.5; vec3 Rf=reflect(-W,N)*uVM; vec3 env=mix(uGround,uSky,smoothstep(-.4,.6,Rf.y))*uSkyK; c+=env*(F0+(1.-F0)*pow(1.-nv,5.)*(1.-rough)*.7)*A*(metal>0.?1.2:.8);
 if(m.w>0.) c=mix(c,vec3(0),clamp(m.w,0.,1.)*.6)+a.rgb*a.rgb*m.w;
 if(uEdge>0.){ float e=0.; for(int i=0;i<4;i++){ ivec2 q=p+ivec2(i==0?1:i==1?-1:0,i==2?1:i==3?-1:0); float zz=texelFetch(g2,q,0).r; if(zz>0.) e+=smoothstep(uR1*.35,uR1*1.6,z-zz); } c*=1.-uEdge*min(e*.5,1.); }
 float fg=1.-exp(-max(0.,(z-uFog0)/(uFog1-uFog0))*1.6); c=mix(c,B,clamp(fg,0.,1.)*step(m.w,.5)); c=mix(B,c,a.a); o=vec4(c,1.); od=z; }`;

export class Bodies {
  constructor(g, own) { this.g = g; this.shade = g.prog(SHADE(false, own), undefined, 'shade'); this.occ = g.prog(SHADE(true, own), undefined, 'occlusion'); this.maps = {}; }
  kind(chunk, attrs, kind = 'sphere') {
    const g = this.g; if (kind === 'skin') return { kind, main: g.prog(SKINFS(false), SKIN(chunk, attrs, false), 'skin'), sh: g.prog(SKINFS(true), SKIN(chunk, attrs, true), 'skin shadow') }; return { kind, main: g.prog(FS(kind, false, g.early), VS(chunk, attrs, kind, false), 'body ' + kind), sh: g.prog(FS(kind, true, g.early), VS(chunk, attrs, kind, true), 'shadow ' + kind) };
  }
  size(w, h) { if (this.w === w && this.h === h) return; const g = this.g; g.free(this.gb); g.free(this.go); this.go = null; this.gb = g.target(w, h, ['RGBA8', 'RGBA16F', 'R32F', 'RG16F'], { depth: true, filter: 'NEAREST' }); this.w = w; this.h = h; }
  // The point in the scene under a spot on the screen (-1..1 each way), or null where there is nothing
  point(f, ndc) {
    const g = this.gb, { gl } = this.g; if (!g || !f.motion) return null; const px = new Float32Array(4), at = (v, n) => Math.max(0, Math.min(n - 1, Math.floor((v * .5 + .5) * n)));
    gl.bindFramebuffer(gl.FRAMEBUFFER, g.fb); gl.readBuffer(gl.COLOR_ATTACHMENT2); gl.readPixels(at(ndc[0], g.w), at(ndc[1], g.h), 1, 1, gl.RGBA, gl.FLOAT, px); gl.readBuffer(gl.COLOR_ATTACHMENT0); const z = px[0]; if (!(z > 0)) return null;
    const x = (ndc[0] - f.shift[0]) * f.tan * f.w / f.h * z, y = (ndc[1] - f.shift[1]) * f.tan * z; return [0, 1, 2].map(i => f.eye[i] + f.x[i] * x + f.y[i] * y - f.z[i] * z);
  }
  // items: [{kind, vao, n, u}]
  draw(f, items, out, L) {
    const g = this.g, gl = g.gl; this.size(out.w, out.h);
    const res = L.shadowRes || 2048; if (this.shadow !== (this.shadow = this.maps[res] ??= g.target(res, res, [], { shadow: true }))) this.haveShadow = false;
    const k = V.norm(L.key), s = V.norm(V.cross(Math.abs(k[1]) > .95 ? [1, 0, 0] : [0, 1, 0], k)), u = V.cross(k, s), R = L.radius, c = L.center || [0, 0, 0];
    const eye = V.add(c, V.mul(k, R * 2)), lv = M.view(eye, s, u, k), lp = M.ortho(-R, R, -R, R, 0, R * 4), lvp = M.mul(lp, lv);
    const run = (P, u2, it) => { g.use(P, { ...it.u, ...u2 }); gl.bindVertexArray(it.vao.v); it.kind.kind === 'skin' ? gl.drawElementsInstanced(gl.TRIANGLES, it.count, gl.UNSIGNED_INT, 0, it.n) : it.kind.kind === 'cone' ? gl.drawArraysInstanced(gl.TRIANGLES, 0, 36, it.n) : gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, it.n); };
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.depthMask(true); gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE);
    if (!L.keepShadow || !this.haveShadow) { g.bind(this.shadow); gl.clearDepth(1); gl.clear(gl.DEPTH_BUFFER_BIT); for (const it of items) if (it.shadow !== false && it.n) run(it.kind.sh, { uProj: lp, uView: lv, uPx: 0 }, it); this.haveShadow = true; }
    g.bind(this.gb); gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 0]); gl.clearBufferfv(gl.COLOR, 1, [0, 0, 0, 0]); gl.clearBufferfv(gl.COLOR, 2, [0, 0, 0, 0]); gl.clearBufferfv(gl.COLOR, 3, [0, 0, 0, 0]); gl.clear(gl.DEPTH_BUFFER_BIT);
    for (const it of items) if (it.n && !it.hide) { if (it.front) gl.clear(gl.DEPTH_BUFFER_BIT); gl[it.cull ? 'enable' : 'disable'](gl.CULL_FACE); run(it.kind.main, { uProj: f.projJ, uView: f.view, uPrev: f.prevVP, uPx: f.tan / out.h * (it.minPx ?? 1.1) }, it); } gl.disable(gl.CULL_FACE); // `front`: this and what follows covers all that was drawn before, however near that is
    const t = this.gb.tex; f.motion = t[3]; // how far each atom itself moved since the last frame, for the frame blending in post.js
    const u3 = { g0: t[0], g1: t[1], g2: t[2], uShadow: this.shadow.depth, uLightVP: lvp, uVM: new Float32Array([f.x[0], f.y[0], f.z[0], f.x[1], f.y[1], f.z[1], f.x[2], f.y[2], f.z[2]]), uRes: [out.w, out.h], uShift: f.shift, uJit: f.jit, uTan: f.tan, uFrame: f.frame, uEye: f.eye, uX: f.x, uY: f.y, uZ: f.z,
      uKey: k, uR1: L.r1, uR2: L.r2, uAO: L.ao ?? 1, uSoft: L.soft, uRough: L.rough ?? .45, uSpec: L.spec ?? 1, uFog0: L.fog0 ?? 1e6, uFog1: L.fog1 ?? 2e6, uEasy: L.easy ?? 1e6, uKeyC: L.keyC || [1, .95, .88], uKeyK: L.keyK ?? 2.4, uSkyK: L.skyK ?? 1, uSky: L.sky || [.75, .85, 1], uGround: L.ground || [.35, .3, .28], uBg0: L.bg0, uBg1: L.bg1, uBgR: L.bgR ?? 1, uEdge: L.edge ?? 0, uWrap: L.wrap ?? .25, uOut: L.outside ?? 1, ...L.own };
    if (L.blur) { this.go ??= g.target(out.w, out.h, ['RGBA16F'], { filter: 'NEAREST' }); g.pass(this.occ, this.go, { ...u3, uBlur: L.blur }); }
    g.pass(this.shade, out, { ...u3, uBlur: L.blur || 0, ...(this.go ? { gO: this.go.tex[0] } : {}) });
    gl.bindVertexArray(null);
  }
}
