// Minimal WebGL2 layer: programs with reflected uniforms, textures, targets.
import { pixels } from './unpack.js';
export const TRI = `#version 300 es
void main(){ vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2); gl_Position=vec4(p*2.-1.,0.,1.); }`;

export class GPU {
  constructor(canvas) {
    const gl = this.gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance', preserveDrawingBuffer: false });
    if (!gl) throw new Error('This browser has no WebGL2.');
    if (!gl.getExtension('EXT_color_buffer_float')) throw new Error('This graphics driver cannot render to floating-point textures.');
    gl.getExtension('OES_texture_float_linear'); this.early = !!gl.getExtension('EXT_conservative_depth');
    this.side = gl.getExtension('KHR_parallel_shader_compile'); this.fresh = [];
    this.empty = gl.createVertexArray();
  }
  prog(fs, vs = TRI, name = '') {
    const { gl } = this, p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const sh = gl.createShader(t); gl.shaderSource(sh, s.trim()); gl.compileShader(sh); gl.attachShader(p, sh); (p.sh ??= []).push(sh);
    }
    gl.linkProgram(p);
    const P = { p, name, u: null }; this.fresh.push(P); return P;
  }
  // Waits until the driver has finished every program asked for so far, without holding up the page
  async linked() {
    const { gl, side } = this, list = this.fresh.splice(0);
    for (const P of list) { while (!P.u && side && !gl.getProgramParameter(P.p, side.COMPLETION_STATUS_KHR)) await turn(); if (!P.u) this.#reflect(P); }
  }
  // Runs `draw` until everything it draws with has been used once. The driver builds a program at its first use, which can take a tenth of a second
  // during which nothing moves, so each run draws with only one program that is new, and the page gets a few frames in between.
  async first(draw, go = () => true) {
    const { gl } = this, how = ['drawArrays', 'drawArraysInstanced', 'drawElements', 'drawElementsInstanced'];
    for (let more = true; more;) {
      if (!go()) return false; let one = null; more = false;
      for (const d of how) gl[d] = (...a) => { const P = this.now; if (P.drawn) return; if (one && one !== P) { more = true; return; } one = P; WebGL2RenderingContext.prototype[d].apply(gl, a); };
      try { draw(); } finally { for (const d of how) delete gl[d]; } if (one) one.drawn = true; for (let i = 0; i < 4; i++) await turn();
    }
    return go();
  }
  #reflect(P) {
    const { gl } = this;
    if (!gl.getProgramParameter(P.p, gl.LINK_STATUS)) {
      const logs = P.p.sh.map(s => gl.getShaderInfoLog(s)).filter(Boolean).join('\n');
      throw new Error(`shader ${P.name}: ${logs || gl.getProgramInfoLog(P.p)}`);
    }
    P.u = {}; let unit = 0;
    for (let i = 0; i < gl.getProgramParameter(P.p, gl.ACTIVE_UNIFORMS); i++) {
      const a = gl.getActiveUniform(P.p, i), n = a.name.replace('[0]', '');
      const U = { loc: gl.getUniformLocation(P.p, a.name), type: a.type, size: a.size };
      if ([gl.SAMPLER_2D, gl.SAMPLER_3D, gl.SAMPLER_2D_SHADOW, gl.INT_SAMPLER_2D, gl.UNSIGNED_INT_SAMPLER_2D, gl.SAMPLER_2D_ARRAY, gl.SAMPLER_CUBE].includes(a.type)) { U.unit = unit; unit += a.size; }
      P.u[n] = U;
    }
  }
  use(P, vals = {}) {
    const { gl } = this; if (!P.u) this.#reflect(P);
    gl.useProgram(P.p); this.now = P;
    for (const k in vals) {
      const U = P.u[k]; if (!U) continue; const v = vals[k], l = U.loc;
      if (U.unit !== undefined) { gl.activeTexture(gl.TEXTURE0 + U.unit); gl.bindTexture(v.target, v.t); gl.uniform1i(l, U.unit); continue; }
      switch (U.type) {
        case gl.FLOAT: U.size > 1 ? gl.uniform1fv(l, v) : gl.uniform1f(l, v); break;
        case gl.FLOAT_VEC2: gl.uniform2fv(l, v); break;
        case gl.FLOAT_VEC3: gl.uniform3fv(l, v); break;
        case gl.FLOAT_VEC4: gl.uniform4fv(l, v); break;
        case gl.FLOAT_MAT2x4: gl.uniformMatrix2x4fv(l, false, v); break;
        case gl.FLOAT_MAT3: gl.uniformMatrix3fv(l, false, v); break;
        case gl.FLOAT_MAT4: gl.uniformMatrix4fv(l, false, v); break;
        default: gl.uniform1i(l, v);
      }
    }
  }
  tex({ w, h, fmt = 'RGBA16F', filter = 'LINEAR', wrap = 'CLAMP_TO_EDGE', wrapT, data = null, mips = false }) {
    const { gl } = this, F = {
      RGBA16F: [gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT], RGBA32F: [gl.RGBA32F, gl.RGBA, gl.FLOAT], R32F: [gl.R32F, gl.RED, gl.FLOAT], R16F: [gl.R16F, gl.RED, gl.FLOAT],
      RG32F: [gl.RG32F, gl.RG, gl.FLOAT], RG16F: [gl.RG16F, gl.RG, gl.FLOAT], RGBA8: [gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE], R8: [gl.R8, gl.RED, gl.UNSIGNED_BYTE], R11: [gl.R11F_G11F_B10F, gl.RGB, gl.FLOAT],
      SRGB8: [gl.SRGB8_ALPHA8, gl.RGBA, gl.UNSIGNED_BYTE], DEPTH: [gl.DEPTH_COMPONENT32F, gl.DEPTH_COMPONENT, gl.FLOAT], RGBA16Fd: [gl.RGBA16F, gl.RGBA, gl.FLOAT],
    }[fmt];
    const t = gl.createTexture(), T = { t, w, h, fmt, target: gl.TEXTURE_2D, F };
    gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    if (data && data.nodeName || data instanceof ImageBitmap) gl.texImage2D(gl.TEXTURE_2D, 0, F[0], F[1], F[2], data);
    else gl.texImage2D(gl.TEXTURE_2D, 0, F[0], w, h, 0, F[1], F[2], data);
    if (mips) gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mips ? gl.LINEAR_MIPMAP_LINEAR : gl[filter]);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl[filter]);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl[wrap]); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl[wrapT || wrap]);
    return T;
  }
  // A large picture, handed to the graphics card a strip at a time
  async picture(b, { wrap = 'CLAMP_TO_EDGE', mips = false } = {}, rest) {
    const { gl } = this, t = gl.createTexture(), T = { t, w: b.width, h: b.height, fmt: 'RGBA8', target: gl.TEXTURE_2D }, set = (k, v) => gl.texParameteri(gl.TEXTURE_2D, gl['TEXTURE_' + k], gl[v]); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, mips ? 1 + Math.floor(Math.log2(Math.max(b.width, b.height))) : 1, gl.RGBA8, b.width, b.height);
    set('MIN_FILTER', mips ? 'LINEAR_MIPMAP_LINEAR' : 'LINEAR'); set('MAG_FILTER', 'LINEAR'); set('WRAP_S', wrap); set('WRAP_T', 'CLAMP_TO_EDGE');
    for (let y = 0; y < b.height; y += 256) { gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_SKIP_ROWS, y); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, y, b.width, Math.min(256, b.height - y), gl.RGBA, gl.UNSIGNED_BYTE, b); gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 0); await (rest.most() < 5 ? turn() : rest()); }
    if (mips) { gl.bindTexture(gl.TEXTURE_2D, t); gl.generateMipmap(gl.TEXTURE_2D); } b.close(); return T;
  }
  update(T, data) { const { gl } = this; gl.bindTexture(gl.TEXTURE_2D, T.t); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, T.w, T.h, T.F[1], T.F[2], data); }
  target(w, h, fmts = ['RGBA16F'], { depth = false, filter = 'LINEAR', shadow = false } = {}) {
    const { gl } = this, fb = gl.createFramebuffer(), R = { fb, w, h, tex: [] };
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    fmts.forEach((f, i) => { const t = this.tex({ w, h, fmt: f, filter: /32F/.test(f) ? 'NEAREST' : filter }); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, t.t, 0); R.tex.push(t); });
    gl.drawBuffers(fmts.map((_, i) => gl.COLOR_ATTACHMENT0 + i));
    if (depth || shadow) {
      const t = R.depth = this.tex({ w, h, fmt: 'DEPTH', filter: shadow ? 'LINEAR' : 'NEAREST' });
      if (shadow) { gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL); }
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, t.t, 0);
    }
    const s = gl.checkFramebufferStatus(gl.FRAMEBUFFER); if (s !== gl.FRAMEBUFFER_COMPLETE) throw new Error('framebuffer incomplete ' + fmts + ' ' + s.toString(16));
    return R;
  }
  free(R) { if (!R) return; const { gl } = this; if (R.fb) { R.tex.forEach(t => gl.deleteTexture(t.t)); if (R.depth) gl.deleteTexture(R.depth.t); gl.deleteFramebuffer(R.fb); } else if (R.t) gl.deleteTexture(R.t); }
  bind(R, w, h) { const { gl } = this; gl.bindFramebuffer(gl.FRAMEBUFFER, R ? R.fb : null); gl.viewport(0, 0, R ? R.w : w, R ? R.h : h); }
  pass(P, R, vals, w, h) { const { gl } = this; this.bind(R, w, h); gl.disable(gl.DEPTH_TEST); gl.disable(gl.BLEND); gl.disable(gl.CULL_FACE); this.use(P, vals); gl.bindVertexArray(this.empty); gl.drawArrays(gl.TRIANGLES, 0, 3); }
  // attrs: [{data, size, type?, norm?, int?, div?, loc}]
  vao(attrs, index) {
    const { gl } = this, v = gl.createVertexArray(), bufs = []; gl.bindVertexArray(v);
    for (const a of attrs) {
      const b = gl.createBuffer(); bufs.push(b); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, a.data, a.dynamic ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW);
      const T = new Map([[Float32Array, gl.FLOAT], [Int16Array, gl.SHORT], [Uint8Array, gl.UNSIGNED_BYTE], [Uint16Array, gl.UNSIGNED_SHORT], [Int8Array, gl.BYTE]]).get(a.data.constructor);
      gl.enableVertexAttribArray(a.loc);
      if (a.int) gl.vertexAttribIPointer(a.loc, a.size, T, 0, 0); else gl.vertexAttribPointer(a.loc, a.size, T, !!a.norm, a.stride || 0, a.offset || 0);
      gl.vertexAttribDivisor(a.loc, a.div ?? 0);
    }
    if (index) { const b = gl.createBuffer(); bufs.push(b); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW); }
    gl.bindVertexArray(null); return { v, bufs };
  }
  write(V, i, data) { const { gl } = this; gl.bindBuffer(gl.ARRAY_BUFFER, V.bufs[i]); gl.bufferSubData(gl.ARRAY_BUFFER, 0, data); }
}

// ---- long work in slices ---------------------------------------------------------------------------------------
export const turn = () => new Promise(r => requestAnimationFrame(() => setTimeout(r))); // until the next frame has been drawn
// `await rest()` between the steps of long work: it returns at once until `most()` milliseconds are used up, then lets a frame pass
export function slices(most) { let t = performance.now(); const rest = async () => { if (performance.now() - t < most()) return; await turn(); t = performance.now(); }; rest.most = most; return rest; }

// ---- data: bytes stored in the RGB channels of a lossless PNG -------------------------------------------------
const CT = { float32: Float32Array, int16: Int16Array, uint16: Uint16Array, uint8: Uint8Array, int8: Int8Array, int32: Int32Array };
const inWorker = blob => new Promise(done => {
  let w; const plain = () => { w?.terminate(); done(pixels(blob)); };
  try { w = new Worker(new URL('./unpack.js', import.meta.url), { type: 'module' }); w.onmessage = e => { if (!e.data) return plain(); w.terminate(); done(e.data); }; w.onerror = plain; w.postMessage(blob); } catch { plain(); }
});
export async function unpack(base, onBytes) {
  const [meta, blob] = await Promise.all([bytes(base + '.json').then(b => b.text()).then(JSON.parse), bytes(base + '.png', onBytes)]);
  const out = await inWorker(blob);
  const r = { meta };
  for (const k in meta.toc) { const [t, off, shape] = meta.toc[k]; r[k] = new CT[t](out.buffer, off, shape.reduce((a, b) => a * b, 1)); }
  return r;
}
// A download that goes quiet for eight seconds is dropped and asked for again, twice, before giving up.
export async function bytes(url, onBytes) {
  for (let left = 2; ; left--) {
    const stop = new AbortController(); let timer; const alive = () => { clearTimeout(timer); timer = setTimeout(() => stop.abort(), 8000); };
    try {
      alive(); const r = await fetch(url, { signal: stop.signal, cache: left < 2 ? 'reload' : 'default' }); if (!r.ok) throw new Error(String(r.status));
      const rd = r.body.getReader(), parts = []; let n = 0; for (;;) { alive(); const { done, value } = await rd.read(); if (done) break; parts.push(value); n += value.length; onBytes?.(n); }
      return new Blob(parts, { type: r.headers.get('content-type') || 'image/png' });
    } catch (e) { if (!left) throw new Error('a file did not arrive. Check the connection and reload.'); } finally { clearTimeout(timer); }
  }
}
export async function image(url, onBytes) { return createImageBitmap(await bytes(url, onBytes), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' }); }

// ---- small vector maths (column-major mat4) --------------------------------------------------------------------
export const V = {
  add: (a, b) => a.map((x, i) => x + b[i]), sub: (a, b) => a.map((x, i) => x - b[i]), mul: (a, s) => a.map(x => x * s), dot: (a, b) => a.reduce((s, x, i) => s + x * b[i], 0),
  cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], len: a => Math.hypot(...a), norm: a => { const l = Math.hypot(...a) || 1; return a.map(x => x / l); },
  mix: (a, b, t) => a.map((x, i) => x + (b[i] - x) * t),
};
export const M = {
  mul(a, b) { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; } return o; },
  view(eye, x, y, z) { return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -V.dot(x, eye), -V.dot(y, eye), -V.dot(z, eye), 1]); },
  // sx, sy: principal point shift in NDC
  persp(tan, asp, n, f, sx = 0, sy = 0) { return new Float32Array([1 / (tan * asp), 0, 0, 0, 0, 1 / tan, 0, 0, -sx, -sy, -(f + n) / (f - n), -1, 0, 0, -2 * f * n / (f - n), 0]); },
  ortho(l, r, b, t, n, f) { return new Float32Array([2 / (r - l), 0, 0, 0, 0, 2 / (t - b), 0, 0, 0, 0, -2 / (f - n), 0, -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1]); },
  apply(m, v) { const o = [0, 0, 0, 0]; for (let r = 0; r < 4; r++) o[r] = m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r]; return o; },
};
export const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const smooth = x => { x = clamp(x); return x * x * x * (x * (6 * x - 15) + 10); };
export function rng(seed = 1) { let s = seed >>> 0; return () => { s = (s + 0x6D2B79F5) >>> 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }
