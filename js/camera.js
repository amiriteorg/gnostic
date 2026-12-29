import { V, M, clamp } from './gl.js';
const halton = (i, b) => { let f = 1, r = 0; while (i > 0) { f /= b; r += f * (i % b); i = Math.floor(i / b); } return r; };
export class Camera {
  constructor() { this.at = { t: [0, 0, 0], yaw: 0, pitch: 0, dist: 10, fov: 30 }; this.to = { ...this.at }; this.fly = null; this.spin = 0; this.min = .1; this.max = 1e4; this.n = 0; }
  set(c, jump) {
    const d = { t: [0, 0, 0], yaw: 0, pitch: 0, dist: 10, fov: 30, ...c }; this.spin = c.spin || 0;
    if (jump) { this.at = { ...d, t: [...d.t] }; this.to = { ...d, t: [...d.t] }; this.fly = null; return; }
    let y = this.at.yaw; while (d.yaw - y > Math.PI) y += 2 * Math.PI; while (d.yaw - y < -Math.PI) y -= 2 * Math.PI; this.at.yaw = y;
    this.fly = { a: { ...this.at }, b: d, s: 0 }; this.to = { ...d, t: [...d.t] };
  }
  drag(dx, dy) { this.fly = null; this.to.yaw -= dx * 5; this.to.pitch = clamp(this.to.pitch + dy * 4, -1.5, 1.5); this.spin = 0; }
  pan(dx, dy) { this.fly = null; const k = 2 * this.at.dist * Math.tan(this.at.fov * Math.PI / 360); this.to.t = V.add(this.to.t, V.add(V.mul(this.x, -dx * k), V.mul(this.y, dy * k))); }
  zoom(k) { this.fly = null; this.to.dist = clamp(this.to.dist * k, this.min, this.max); }
  step(dt) {
    if (this.fly) {
      const f = this.fly; f.s += dt / 2.2; const x = clamp(f.s), e = x < .5 ? 8 * x ** 4 : 1 - 8 * (1 - x) ** 4, a = f.a, b = f.b;
      this.at = { t: V.mix(a.t, b.t, e), yaw: a.yaw + (b.yaw - a.yaw) * e, pitch: a.pitch + (b.pitch - a.pitch) * e, dist: Math.exp(Math.log(a.dist) + (Math.log(b.dist) - Math.log(a.dist)) * e), fov: a.fov + (b.fov - a.fov) * e };
      if (x >= 1) this.fly = null;
    } else {
      this.to.yaw += this.spin * dt; const k = 1 - Math.exp(-dt * 9), a = this.at, b = this.to;
      this.at = { t: V.mix(a.t, b.t, k), yaw: a.yaw + (b.yaw - a.yaw) * k, pitch: a.pitch + (b.pitch - a.pitch) * k, dist: a.dist * (b.dist / a.dist) ** k, fov: a.fov + (b.fov - a.fov) * k };
    }
  }
  frame(w, h, shift, opt = {}, widen = 1) {
    const { t, yaw, pitch, dist, fov } = this.at, cp = Math.cos(pitch), z = [Math.sin(yaw) * cp, Math.sin(pitch), Math.cos(yaw) * cp], x = V.norm([Math.cos(yaw), 0, -Math.sin(yaw)]), y = V.cross(z, x);
    this.x = x; this.y = y; this.z = z; const eye = V.add(t, V.mul(z, dist)), tan = Math.tan(fov * Math.PI / 360) * widen;
    this.n++; const j = [halton(this.n % 16 + 1, 2) - .5, halton(this.n % 16 + 1, 3) - .5];
    const near = opt.near ?? dist * .02, far = opt.far ?? dist * 20, view = M.view(eye, x, y, z), proj = M.persp(tan, w / h, near, far, shift[0], shift[1]), projJ = M.persp(tan, w / h, near, far, shift[0] - 2 * j[0] / w, shift[1] - 2 * j[1] / h), vp = M.mul(proj, view);
    const f = { eye, x, y, z, tan, dist, target: t, shift, jit: j, view, proj, projJ, vp, prevVP: this.prev || vp, frame: this.n, w, h, yaw, pitch }; this.prev = vp; return f;
  }
}
