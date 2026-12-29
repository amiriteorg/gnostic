export const HEAD = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D; precision highp sampler2DShadow;
#define PI 3.14159265358979
`;
// ray from pixel, shared by every full-screen scene; principal point is shifted so the subject clears the text
export const RAY = `
uniform vec2 uRes, uShift, uJit; uniform float uTan; uniform vec3 uEye, uX, uY, uZ; uniform float uFrame, uTime;
vec3 viewRay(vec2 frag){ vec2 n=(frag+uJit)/uRes*2.-1.; n-=uShift; return normalize(uX*n.x*uTan*uRes.x/uRes.y+uY*n.y*uTan-uZ); }
float ign(vec2 p){ p+=5.588238*mod(uFrame,64.); return fract(52.9829189*fract(dot(p,vec2(.06711056,.00583715)))); }
`;
export const NOISE = `
float h11(float n){ return fract(sin(n)*43758.5453123); }
float h31(vec3 p){ p=fract(p*.1031); p+=dot(p,p.zyx+31.32); return fract((p.x+p.y)*p.z); }
float h21(vec2 p){ vec3 q=fract(vec3(p.xyx)*.1031); q+=dot(q,q.yzx+33.33); return fract((q.x+q.y)*q.z); }
float vn(vec3 p){ vec3 i=floor(p),f=fract(p); f=f*f*f*(f*(f*6.-15.)+10.);
 return mix(mix(mix(h31(i),h31(i+vec3(1,0,0)),f.x),mix(h31(i+vec3(0,1,0)),h31(i+vec3(1,1,0)),f.x),f.y),
  mix(mix(h31(i+vec3(0,0,1)),h31(i+vec3(1,0,1)),f.x),mix(h31(i+vec3(0,1,1)),h31(i+vec3(1,1,1)),f.x),f.y),f.z); }
float fbm(vec3 p){ float a=.5,s=0.; for(int i=0;i<5;i++){ s+=a*vn(p); p=p*2.03+vec3(7.1,3.7,1.3); a*=.5; } return s; }
`;
