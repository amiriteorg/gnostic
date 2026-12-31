// A patch of Saturn's ring, solved in the background (see ../ring.js) and repeated to the horizon, with Saturn behind it.
import { HEAD, NOISE } from '../glsl.js';
import { bytes, clamp, M, V } from '../gl.js';
import { Bodies } from '../bodies.js';
import { Ring, serve, lap, omega, SATURN, ICE, HEAVY } from '../ring.js';
const L = 244, A = 1.3e8, UP = 26.7 * Math.PI / 180, GRID = 256; // patch and usual distance in metres, height of the sun over the ring in the summer of 2017, squares of the map from above
// ---- the blocks ----
const BLOCK = `layout(location=0) in vec4 a; layout(location=1) in float r; layout(location=2) in vec4 a0; layout(location=3) in float mark; uniform vec4 uTile; uniform float uTurn,uPaint; uniform vec3 uCut;
float h1(float n){ return fract(sin(n*12.9898)*43758.5453); }
void body(inout Body B){ float id=float(gl_InstanceID),k=h1(id+.3); B.a=vec3(a.y+uTile.x,a.z,a.x+uTile.y); vec3 d=a0.xyz-a.xyz; if(dot(d,d)<400.) B.was=vec3(a0.y+uTile.z,a0.z,a0.x+uTile.w); B.ra=r*1.3*(1.-smoothstep(-1.,2.,dot(B.a.xz,uCut.xy)-uCut.z));
 vec3 ax=normalize(vec3(h1(id+1.7),h1(id+5.1),h1(id+9.2))-.5+1e-3); float an=6.2832*h1(id+3.3)+uTurn*(.5+1.5*h1(id+7.7)),c=cos(an),s=sin(an),q=1.-c;
 gTurn=mat3(ax.x*ax.x*q+c,ax.x*ax.y*q+ax.z*s,ax.x*ax.z*q-ax.y*s,ax.x*ax.y*q-ax.z*s,ax.y*ax.y*q+c,ax.y*ax.z*q+ax.x*s,ax.x*ax.z*q+ax.y*s,ax.y*ax.z*q-ax.x*s,ax.z*ax.z*q+c);
 vec3 e=1./(vec3(1.13,.98,.88)+.12*(vec3(h1(id+11.),h1(id+12.),h1(id+13.))-.5)); gTurn=gTurn*mat3(e.x,0,0,0,e.y,0,0,0,e.z);
 vec4 w=vec4(h1(id+2.1),h1(id+4.9),h1(id+6.3),h1(id+8.8)); w=w*w*w*w*vec4(.5,1.4,1.3,.6)+1e-3; gForm=w/dot(w,vec4(1));
 B.color=mix(vec3(.96,.94,.91),vec3(.88,.80,.70),k*k)*(.86+.14*h1(id+21.)); if(mark>0.) B.color=mix(B.color,mark>1.5?vec3(.35,.66,.98):vec3(1.,.50,.16),uPaint); }`;
// Four rough shapes, as the height over a ball in every direction: three heaps of rubble and one with flat faces
const SHAPES = HEAD + NOISE + `uniform float uFace; out vec4 o;
vec3 h33(vec3 p){ return vec3(h31(p),h31(p+31.7),h31(p+73.3)); }
float lumps(vec3 p){ vec3 i=floor(p),f=fract(p); float m=0.; for(int x=-1;x<2;x++)for(int y=-1;y<2;y++)for(int z=-1;z<2;z++){ vec3 g=vec3(x,y,z),d=g+h33(i+g)*.8+.1-f; float r=.55+.45*h31(i+g+7.); m=max(m,sqrt(max(r*r-dot(d,d),0.))); } return m; }
float chips(vec3 p){ vec3 i=floor(p),f=fract(p),at=vec3(0),c=i; float m=9.; for(int x=-1;x<2;x++)for(int y=-1;y<2;y++)for(int z=-1;z<2;z++){ vec3 g=vec3(x,y,z),d=g+h33(i+g)*.9+.05-f; float e=dot(d,d); if(e<m){ m=e; at=d; c=i+g; } } return dot(at,h33(c+13.)*2.-1.)+.55*(h31(c+5.)-.5); } // broken off along flat faces, each tilted its own way
float grit(vec3 d,float s){ return .16*chips(d*2.6+s)+.075*chips(d*6.1+s*1.7)+.034*chips(d*14.+s)+.05*(vn(d*9.+s)-.5)+.03*(vn(d*34.+s)-.5); }
float heap(vec3 d,float s){ return .92+.55*(vn(d*1.3+s)-.5)+.12*(lumps(d*2.1+s*1.3)-.5)+.8*grit(d,s); }
float faces(vec3 d,float s,float w){ float m=9.; for(int i=0;i<11;i++){ float k=float(i)+s; vec3 n=normalize(h33(vec3(k,3.+k,k*1.7))-.5); m=min(m,(.62+.36*h31(vec3(k,1.,9.)))/max(dot(d,n),.02)); } return m+.12*(vn(d*2.1+s)-.5)+w*grit(d,s+3.); }
void main(){ vec2 q=gl_FragCoord.xy/128.-1.; int f=int(uFace); vec3 d=normalize(f==0?vec3(1,-q.y,-q.x):f==1?vec3(-1,-q.y,q.x):f==2?vec3(q.x,1,q.y):f==3?vec3(q.x,-1,-q.y):f==4?vec3(q.x,-q.y,1):vec3(-q.x,-q.y,-1)); o=clamp(vec4(heap(d,3.),faces(d,0.,.55),faces(d,50.,1.),heap(d.zxy,41.)),.3,1.5); o=1.14-log(1.+exp((1.11-o)*16.))/16.; o=max(o,.5); }`;
// Seen from above: how much of each square metre is covered. Stands in for the blocks far away.
const DOT = `#version 300 es
layout(location=0) in vec4 a; layout(location=1) in float r; flat out float w; void main(){ float s=max(2.*r*${(GRID / L).toFixed(6)},1.); w=min(1.,${(Math.PI * (GRID / L) ** 2).toFixed(6)}*r*r); gl_PointSize=s; gl_Position=vec4(a.xy*${(2 / L).toFixed(8)},0.,1.); }`;
const DOTS = HEAD + `flat in float w; out vec4 o; void main(){ vec2 q=gl_PointCoord*2.-1.; if(w>=1.&&dot(q,q)>1.) discard; o=vec4(w); }`;
// ---- what stands behind them, and the light that comes from there ----
const SKY = `uniform sampler2D uMap; uniform vec4 uPatch; uniform vec2 uFar,uOff; // slip, distance from Saturn in its radii, sun shown, brightness of Saturn
float depth(float r){ return r<1.239||r>2.269?0.:r<1.526?.1:r<1.95?1.8:r<2.027?.12:r>2.214&&r<2.2195?0.:.55; } // how much each ring dims the light behind it: C, B, the Cassini Division, A with Encke's gap
vec3 saturn(vec3 rd,out float on){ vec3 s=vec3(1.,1.1087,1.),o=vec3(0,0,uPatch.y)*s,d=rd*s; float a=dot(d,d),b=dot(o,d),h=b*b-a*(dot(o,o)-1.); on=0.; if(h<=0.||b>0.) return vec3(0); on=1.; vec3 q=o+d*(-b-sqrt(h))/a,p=q/s,n=normalize(q*s); float l=asin(clamp(n.y,-1.,1.)),al=abs(l);
 float belt=.5+.30*sin(l*23.+1.7*sin(l*9.))+.17*sin(l*51.+2.*sin(l*13.))+.07*sin(l*137.); belt=smoothstep(.05,.95,belt); vec3 c=mix(vec3(.93,.80,.55),vec3(.74,.55,.33),belt); c=mix(vec3(1.,.90,.68),c,smoothstep(.09,.24,al)); c=mix(c,vec3(.62,.53,.38),.7*smoothstep(.9,1.4,al)); c*=c;
 float m0=dot(n,uKey),m=max(dot(n,-rd),0.),i=pow(max(m0+.015,0.),1.05)*pow(max(m,.03),.22); if(p.y*uKey.y<0.){ vec3 e=p-uKey*(p.y/uKey.y); i*=exp(-depth(length(e))/abs(uKey.y)); } return c*i*.80*uPatch.w; }
vec3 back(vec2 uv,out float d){ vec2 n=(gl_FragCoord.xy+uJit)/uRes*2.-1.-uShift; vec3 rd=normalize(uX*n.x*uTan*uRes.x/uRes.y+uY*n.y*uTan-uZ); d=1e6; float on; vec3 c=saturn(rd,on)*uKeyK; float px=2.*uTan/uRes.y;
 if(on<.5){ float s=length(cross(rd,uKey)),w=max(px*.75,.0006); if(dot(rd,uKey)>0.) c+=vec3(1.,.97,.92)*uPatch.z*(90.*exp(-s*s/(w*w))+.035*exp(-s*22.)); }
 if(rd.y*uEye.y<0.){ float t=-uEye.y/rd.y,k=smoothstep(uFar.x,uFar.y,t); if(k>0.){ vec3 P=uEye+rd*t+vec3(uOff.x,0.,uOff.y); float i=floor(P.z/${L}.+.5),mu=abs(rd.y),m0=abs(uKey.y); vec2 q=vec2(P.z/${L}.,(P.x+i*uPatch.x)/${L}.)+.5; float lod=log2(max(1.,t*px/sqrt(mu)*${(GRID / L).toFixed(4)})),tau=textureLod(uMap,q,min(lod,8.)).r;
  float ca=clamp(dot(uKey,-rd),-1.,1.),al=acos(ca),ph=.8488*(sin(al)+(PI-al)*ca)*.25,see=1.-exp(-tau/mu); float I=uEye.y*uKey.y>0.?ph*m0/(m0+mu)*(1.-exp(-tau*(1./mu+1./m0))):ph*m0/(mu-m0+1e-4)*(exp(-tau/mu)-exp(-tau/m0)); // light thrown back by a layer of rough balls
  c=c*(1.-k*see)+k*vec3(.80,.73,.64)*uKeyK*(I+.05*see); if(k*see>.5) d=t; } } return c; }
vec3 fill(vec3 n){ return uKeyK*(vec3(.62,.46,.27)*.17*(.5+.5*uKey.z)*uPatch.w*max(0.,.3-.7*n.z)+vec3(.72,.62,.52)*.055*(1.-.45*n.y*sign(uKey.y))); } // from Saturn, and from all the other blocks`;
let X; const deg = Math.PI / 180, far = p => p.a * 1e6, hours = s => (s / 3600).toFixed(1);
const heading = t => [-Math.sin(t) * Math.cos(UP), Math.sin(UP), Math.cos(t) * Math.cos(UP)]; // toward the sun, seen from the patch, when it has gone that far round Saturn since noon
export default {
  id: 'ring', name: 'Saturn’s ring', field: 'Planetary science', mag: .3, unit: 1, title: 'Why the ring never became a moon', loading: 'Loading 8,085 blocks of ice', bg: '#08080a', accent: '#f0b45c', min: 12, max: 700,
  p: { a: 130, rate: 600, pull: 'on', loss: 'ice', day: 1, sun: 62, paint: 0, cut: 0, follow: 0 }, look: { tone: 1, exposure: .8, bloom: .05, spread: .7, vignette: .22, sharp: .25, blend: .1 },
  plates: [
    { title: 'Inside the ring', cam: { t: [0, 7, 0], yaw: .2, pitch: .1, dist: 74, fov: 50 }, p: { a: 130, rate: 600, day: 1, pull: 'on', loss: 'ice', paint: 0, cut: 0, follow: 0 }, controls: ['rate'],
      labels: [{ at: () => X?.house(), text: 'Loose ice, as big as a house', a: -50, l: 70 }, { at: [-900, 620, -3000], text: 'Saturn', a: 160, l: 60 }] },
    { title: 'Clumps that never last', cam: { t: [0, 0, 0], yaw: .15, pitch: 1.08, dist: 330, fov: 34 }, p: { rate: 2400, day: 0, sun: 35, cut: 0, follow: 0 }, controls: ['pull', 'rate'],
      labels: [{ at: [20, 6, -108], text: 'Saturn is this way', a: -30, l: 40 }] },
    { title: 'The inside lane is faster', cam: { t: [0, 0, 0], yaw: .1, pitch: .95, dist: 380, fov: 36 }, p: { rate: 1500, day: 0, sun: 35, paint: 1, cut: 0, follow: 0 }, controls: ['rate'],
      labels: [{ at: [-70, 8, -95], text: 'Nearer Saturn: pulls ahead', a: 200, l: 60 }, { at: [-20, 8, 95], text: 'Farther out: falls behind', a: 30, l: 60 }] },
    { title: 'Why it is so flat', cam: { t: [0, 0, 0], yaw: .5, pitch: .07, dist: 330, fov: 34 }, p: { rate: 4800, day: 0, sun: 55, paint: 0, cut: 1, loss: 'ice', follow: 0 }, controls: ['loss', 'rate'] },
    { title: 'Farther out, a moon grows', cam: { t: [0, 0, 0], yaw: .3, pitch: .62, dist: 300, fov: 34 }, p: { a: 180, rate: 6000, day: 0, sun: 48, cut: 0, follow: 1, loss: 'ice', pull: 'on' }, controls: ['a', 'rate'],
      labels: [{ at: () => X?.clump.k >= 0 ? X.spot(X.clump.k) : [0, 0, 0], text: 'Largest clump', a: -40, l: 80 }] },
  ],
  controls: [
    { id: 'a', label: 'Distance from Saturn’s centre', min: 90, max: 190, step: 1, fmt: v => Math.round(v) + ',000 km' },
    { id: 'pull', label: 'Gravity between the blocks', options: [['on', 'On'], ['off', 'Off']] },
    { id: 'loss', label: 'When two blocks hit', options: [['ice', 'Bounce like ice'], ['none', 'Bounce perfectly']] },
    { id: 'rate', label: 'Time', min: 1, max: 6000, step: 1, fmt: v => v < 1.5 ? 'as it really runs' : Math.round(v / 10) * 10 + '× faster' },
  ],
  clock: p => { const r = p.rate * (X?.pace > .93 ? 1 : X?.pace ?? 1); return r < 1.5 ? 'Real time, real size' : `${(r < 20 ? Math.round(r) : Math.round(r / 10) * 10).toLocaleString('en-US')} times faster than real`; },
  facts: (p, i) => { if (!X?.R) return []; const a = far(p), o = [['Once round Saturn', hours(lap(a)) + ' hours'], ['Speed round Saturn', (omega(a) * a / 1000).toFixed(1) + ' km/s'], ['Speed past each other', (X.speed * 1000).toFixed(1) + ' mm/s']]; return i === 3 ? [['Thickness', X.thick.toFixed(0) + ' m'], o[2]] : i === 4 ? [o[0], ['Largest clump', `${X.clump.wide.toFixed(0)} m, ${(X.clump.mass / 1e6).toFixed(1)} thousand tonnes`]] : o; },
  hint: 'Drag to turn, scroll to zoom. Click a block to weigh it.',
  what(ndc, p, api) {
    const at = X.B.point(X.f, ndc), b = X.now; if (!at) return null; const P = [at[0] + X.off[0], at[1], at[2] + X.off[1]], row = Math.round(P[2] / L), x = P[2] - row * L; let y = P[0] + row * X.slip; y -= L * Math.round(y / L); let best = 1.5, k = -1;
    for (let i = 0; i < X.n; i++) { let dy = Math.abs(b[i * 4 + 1] - y); dy = Math.min(dy, L - dy); const e = Math.abs(Math.hypot(b[i * 4] - x, dy, b[i * 4 + 2] - P[1]) - X.r[i]) - .1 * X.r[i]; if (e < best) { best = e; k = i; } } if (k < 0) return null;
    const m = 4 / 3 * Math.PI * ICE * X.r[k] ** 3, kg = m < 1000 ? Math.round(m / 10) * 10 + ' kg' : m < 1e4 ? (m / 1000).toFixed(1) + ' tonnes' : Math.round(m / 1000) + ' tonnes';
    return { at: () => X.spot(k, at), name: `Ice, ${(2 * X.r[k]).toFixed(1)} metres across`, text: () => `Weighs about ${kg} on Earth. Passes its neighbours at ${(X.now[k * 4 + 3] * 1000).toFixed(1)} mm per second.` };
  },
  real: `<p><b>Computed:</b> the motion of 8,085 blocks in a square of 244 metres. Each one circles Saturn, pulls on all the others and bounces off those it meets. It is solved now, on your computer. Blocks far apart pull on each other in groups, which gets the pull right to within a few per cent.</p><p><b>True to life:</b> all sizes and speeds, how the blocks divide into large and small, Saturn’s size in the sky, the shadow of its rings on it, and the height of the sun, which is that of 2017.</p><p><b>Assumed:</b> that 400 kilograms of ice lie on each square metre, that the blocks are loose inside and weigh less than half as much as solid ice, and that they hit like smooth, round balls. The real ring varies from place to place.</p><p><b>Chosen:</b> the shape, tint and spin of every block, which nobody has seen, and the exact pattern of Saturn’s bands. In most parts the sun is held still. In the fourth the near half of the ring is cut away.</p><p><b>Repeated:</b> the same square, over and over, as far as you can see.</p><p><b>Left out:</b> pieces less than 90 centimetres across, though the ring has them down to the size of a pea, and the stars, which would be too faint beside ice in full sun.</p>`,
  acts: { stir() { X.ask.stir = .003; }, line() { X.wantLine = true; } },
  async init({ g }, on) {
    const gl = g.gl, o = await (await bytes('data/ring.bin', n => on(n / 97020 * .8))).arrayBuffer(), rest = new Int16Array(o), R = new Ring({ a: A, size: L, rest }), n = R.n, r = Float32Array.from(R.r);
    const zero = new Float32Array(n * 4), B = new Bodies(g, SKY), rock = B.kind(BLOCK, '', 'rock'), vao = g.vao([{ data: zero, size: 4, loc: 0, div: 1, dynamic: true }, { data: r, size: 1, loc: 1, div: 1 }, { data: zero, size: 4, loc: 2, div: 1, dynamic: true }, { data: new Float32Array(n), size: 1, loc: 3, div: 1, dynamic: true }]);
    // the shapes, drawn once
    const cube = { t: gl.createTexture(), target: gl.TEXTURE_CUBE_MAP }, P = g.prog(SHAPES, undefined, 'shapes'), fb = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_CUBE_MAP, cube.t); gl.texStorage2D(gl.TEXTURE_CUBE_MAP, 7, gl.RGBA16F, 256, 256); gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(gl.TEXTURE_CUBE_MAP, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    await g.linked(); for (let i = 0; i < 6; i++) { gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_CUBE_MAP_POSITIVE_X + i, cube.t, 0); g.pass(P, { fb, w: 256, h: 256 }, { uFace: i }); } gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.deleteFramebuffer(fb); gl.bindTexture(gl.TEXTURE_CUBE_MAP, cube.t); gl.generateMipmap(gl.TEXTURE_CUBE_MAP);
    const map = g.target(GRID, GRID); gl.bindTexture(gl.TEXTURE_2D, map.tex[0].t); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.REPEAT]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    const dots = { v: gl.createVertexArray() }; gl.bindVertexArray(dots.v); [[0, 4], [1, 1]].forEach(([l, s]) => { gl.bindBuffer(gl.ARRAY_BUFFER, vao.bufs[l]); gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, s, gl.FLOAT, false, 0, 0); }); gl.bindVertexArray(null);
    X = { R, n, r, rest, B, rock, vao, cube, map, dots, dot: g.prog(DOTS, DOT, 'from above'), now: zero.slice(), old: zero.slice(), spare: [zero.slice()], slip: 0, slip0: 0, turn: 62 * deg, spun: 0, due: 0, pace: 1, cost: 6, thick: 17, speed: .002, clump: { wide: 0, mass: 0, k: 0 }, off: [0, 0], off0: [0, 0], shown: 0, ask: {}, mark: new Float32Array(n), f: null };
    X.raw = (k, y0 = X.off[0], x0 = X.off[1]) => { const b = X.now, i = Math.round((x0 - b[k * 4]) / L), y = b[k * 4 + 1] - i * X.slip; return [y + L * Math.round((y0 - y) / L), b[k * 4 + 2], b[k * 4] + i * L]; }; // the copy of a block nearest to a place
    X.spot = (k, near = [0, 0, 0]) => { const [y, z, x] = X.raw(k, near[0] + X.off[0], near[2] + X.off[1]); return [y - X.off[0], z, x - X.off[1]]; };
    X.house = () => { const far = k => { const p = X.spot(k, [12, 0, 6]); return Math.hypot(p[0] - 12, p[2] - 6); }; if (far(X.shown) > 45) { let best = 1e9; for (let k = 0; k < 14; k++) { const d = far(k); if (d < best) { best = d; X.shown = k; } } } return X.spot(X.shown, [12, 0, 6]); };
    const took = q => { X.spare.push(X.old); X.old = q.fresh ? q.buf : X.now; X.now = q.buf; if (q.fresh) { X.old = q.buf.slice(); X.wantLine ||= X.line; } X.slip0 = q.fresh ? q.slip : X.slip; X.slip = q.slip; X.thick = q.thick; X.busy = false; X.news = true; if (q.steps) X.cost += (q.ms / q.steps - X.cost) * .1; X.spun += q.time; X.turn += X.day * q.time * omega(X.a); };
    const plain = () => { X.send = q => setTimeout(() => took(serve(R, q))); X.busy = false; }; // without a background worker the page does it itself
    try { const w = new Worker(new URL('../ring.js', import.meta.url), { type: 'module' }); w.onmessage = e => took(e.data); w.onerror = plain; w.postMessage({ make: { a: A, size: L, rest } }); X.send = q => w.postMessage(q, [q.buf.buffer]); } catch { plain(); }
    X.a = A; X.day = 1; this.move(g, { a: 130, pull: 'on', loss: 'ice' }, 0); for (let t = 0; X.busy && t < 100; t++) await new Promise(r => setTimeout(r, 20)); on(1);
  },
  move(g, p, time) { X.busy = true; const q = X.ask; X.ask = {}; X.a = far(p); X.send({ ...q, a: X.a, pull: +(p.pull === 'on'), loss: +(p.loss === 'ice'), time, buf: X.spare.pop() || new Float32Array(X.n * 4) }); },
  // a part begins: put the ring back as it was if the last part changed it for good
  change(id, p, api) {
    if (!X?.R) return; if (id === '*') this.enter(api.S.plate);
  },
  enter(i) { if (i === X.plate) return; if (X.plate > 2 || i === 4) X.ask.load = X.rest; X.off = [0, 0]; X.off0 = [0, 0]; X.plate = i; if (i === 3) X.ask.stir = .003; X.line = X.wantLine = i === 2; },
  frame(f, p, api) {
    X.f = f; const { g } = api, { gl } = g; X.day = p.day > .5 ? 1 : 0; this.enter(api.S.plate);
    const dt = lap(far(p)) / 900, most = clamp(Math.floor(13 / X.cost), 1, 4) * dt, want = f.dt * p.rate; X.due += want; if (X.due > most) X.due = most; if (want > 0) X.pace += (Math.min(1, most / Math.max(want, X.due)) - X.pace) * .03;
    if (!X.busy && (X.due > 0 || X.ask.load || X.ask.stir)) { this.move(g, p, X.due); X.due = 0; }
    if (!X.day) { let d = (p.sun * deg - X.turn) % (2 * Math.PI); if (d > Math.PI) d -= 2 * Math.PI; if (d < -Math.PI) d += 2 * Math.PI; X.turn += d * (1 - Math.exp(-f.real * 2.5)); }
    if (X.news) { if (X.wantLine) { X.wantLine = false; for (let i = 0; i < X.n; i++) X.mark[i] = Math.abs(X.now[i * 4 + 1]) < 13 ? 1 : 0; g.write(X.vao, 3, X.mark); X.lineT = X.spun; } g.write(X.vao, 0, X.now); g.write(X.vao, 2, X.old); X.fresh = true;
      if (!(X.count = (X.count || 0) + 1 & 15)) this.weigh(); } else if (X.fresh) { g.write(X.vao, 2, X.now); X.slip0 = X.slip; X.fresh = false; } X.news = false;
    if (X.line && X.spun - X.lineT > lap(A) * .42) X.wantLine = true;
    // the view from above, for the distance
    gl.bindFramebuffer(gl.FRAMEBUFFER, X.map.fb); gl.viewport(0, 0, GRID, GRID); gl.disable(gl.DEPTH_TEST); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); g.use(X.dot); gl.bindVertexArray(X.dots.v); gl.drawArrays(gl.POINTS, 0, X.n); gl.disable(gl.BLEND); gl.bindVertexArray(null); gl.bindTexture(gl.TEXTURE_2D, X.map.tex[0].t); gl.generateMipmap(gl.TEXTURE_2D);
    // follow the clump that grows
    X.off0 = X.off.slice(); if (p.follow > .5 && X.clump.k >= 0) { const a = X.raw(X.clump.k), k = 1 - Math.exp(-f.real * 1.4); X.off = [X.off[0] + (a[0] - X.off[0]) * k, X.off[1] + (a[2] - X.off[1]) * k]; }
    // which copies of the patch are in sight, and how small a block still counts there
    const eye = f.eye, reach = clamp(f.dist * 3.2, 620, 1300), rows = Math.ceil(reach / L) + 1, half = Math.hypot(f.tan, f.tan * f.w / f.h) * (1 + Math.abs(f.shift[0])), wide = Math.atan(half), sun = heading(X.turn), focus = f.target, R = clamp(f.dist * .85, 95, 330), items = [], [oy, ox] = X.off, c0 = Math.round((eye[2] + ox) / L);
    const ch = Math.hypot(f.z[0], f.z[2]) || 1, cz = [f.z[0] / ch, f.z[2] / ch], cut = [cz[0], cz[1], focus[0] * cz[0] + focus[2] * cz[1] + (1 - p.cut) * f.dist * 1.6 + (p.cut > 0 ? 0 : 1e5)]; // the ring cut open along a line across the view
    for (let i = c0 - rows; i <= c0 + rows; i++) { const s = i * X.slip, c1 = Math.round((eye[0] + oy + s) / L); for (let j = c1 - rows; j <= c1 + rows; j++) {
      const c = [j * L - s - oy, 0, i * L - ox], v = V.sub(c, eye), d = Math.hypot(...v), near = Math.max(0, d - L * .72); if (near > reach) continue; const seen = d < L || Math.acos(clamp(-V.dot(v, f.z) / d, -1, 1)) < wide + Math.asin(Math.min(1, L * .76 / d)), shade = Math.abs(c[0] - focus[0]) < R + L * .7 && Math.abs(c[2] - focus[2]) < R + L * .7; if (!seen && !shade) continue;
      const least = near * f.tan / f.h * .8; let a = 0, b = X.n; while (a < b) { const m = a + b >> 1; X.r[m] > least ? a = m + 1 : b = m; } if (!a) continue;
      items.push({ far: d, kind: X.rock, vao: X.vao, n: a, shadow: shade, hide: !seen, minPx: .9, u: { uTile: [c[0], c[2], j * L - i * X.slip0 - X.off0[0], i * L - X.off0[1]], uTurn: X.spun * omega(X.a), uPaint: p.paint, uCut: cut, uRock: X.cube } }); } }
    items.sort((p, q) => p.far - q.far); X.B.draw(f, items, api.post.hdr, { key: sun, shadowRes: 4096, center: [focus[0], 0, focus[2]], radius: R, outside: .72, r1: .7, r2: 6, soft: (.10 + R * .0009), ao: .5, blur: .9, rough: .75, spec: .35, keyK: 2.6, keyC: [1, .98, .95], wrap: .06, bg0: [0, 0, 0], bg1: [0, 0, 0], fog0: reach * .55, fog1: reach * .92,
      own: { uMap: X.map.tex[0], uPatch: [X.slip, X.a / SATURN, 1, 1], uFar: [reach * .5, reach * .95], uOff: X.off } });
  },
  // the heaviest clump: squares of four metres that hold much more ice than the ring does on average, joined to their neighbours
  weigh() {
    const N = 61, h = L / N, m = new Float64Array(N * N), top = new Int32Array(N * N).fill(-1), cell = new Int16Array(X.n), b = X.now, k = 4 / 3 * Math.PI * ICE; let s = 0; for (let i = 0; i < X.n; i++) { const q = cell[i] = Math.min(N - 1, (b[i * 4] / h + N / 2) | 0) * N + Math.min(N - 1, (b[i * 4 + 1] / h + N / 2) | 0); m[q] += k * X.r[i] ** 3; if (top[q] < 0) top[q] = i; s += b[i * 4 + 3]; } X.speed += (s / X.n - X.speed) * .3;
    const over = Math.round(X.slip / h), cut = 4 * HEAVY * h * h, group = new Int16Array(N * N), all = [{ mass: 0, core: -1 }]; for (let q = 0; q < N * N; q++) if (!group[q] && m[q] > cut) { const w = [q], c = { mass: 0, core: q }, id = all.push(c) - 1; group[q] = id; while (w.length) { const e = w.pop(), x = e / N | 0, y = e % N; c.mass += m[e]; if (m[e] > m[c.core]) c.core = e; for (const [u, v] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { let x1 = x + u, y1 = y + v; if (x1 < 0) { x1 += N; y1 -= over; } else if (x1 >= N) { x1 -= N; y1 += over; } const f = x1 * N + (y1 % N + N) % N; if (!group[f] && m[f] > cut) { group[f] = id; w.push(f); } } } }
    const best = all.reduce((a, c) => c.mass > a.mass ? c : a), k0 = X.clump.k, old = k0 >= 0 ? all[group[cell[k0]]] : all[0], c = old.mass > .6 * best.mass ? old : best, mass = c.mass; // stay with one clump until another is clearly larger
    X.clump = { k: c.mass ? c === old ? k0 : top[c.core] : -1, mass, wide: 2 * Math.cbrt(mass / (4 / 3 * Math.PI * ICE * .62)) };
  },
  get state() { return X; },
};
